struct Params {
    width: u32,
    height: u32,
    r_bins: u32,
    g_bins: u32,
    b_bins: u32,
    max_groups: u32,
    min_coverage: f32,
    origin_x: f32,
    origin_y: f32,
    scale_x: f32,
    scale_y: f32,
};

struct Cell {
    count: atomic<u32>,
    sum_r: atomic<u32>,
    sum_g: atomic<u32>,
    sum_b: atomic<u32>,
    sum_x: atomic<u32>,
    sum_y: atomic<u32>,
    sum_dist: atomic<u32>,
};

struct Group {
    l: f32,
    a: f32,
    b: f32,
    coverage: f32,
    focal_x: f32,
    focal_y: f32,
    spread: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var input_tex: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> cells: array<Cell>;
@group(0) @binding(3) var<storage, read_write> total_count: atomic<u32>;
@group(0) @binding(4) var<storage, read_write> group_count: atomic<u32>;
@group(0) @binding(5) var<storage, read_write> groups: array<Group>;
@group(0) @binding(6) var<storage, read_write> bin_indices: array<u32>;

const SCALE: f32 = 10000.0;
const INV_SQRT_2: f32 = 0.7071067811865476;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let cutoff = c <= vec3<f32>(0.04045);
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, cutoff);
}

fn linear_srgb_to_oklab(rgb: vec3<f32>) -> vec3<f32> {
    let l = 0.4122214708 * rgb.r + 0.5363325363 * rgb.g + 0.0514459929 * rgb.b;
    let m = 0.2119034982 * rgb.r + 0.6806995451 * rgb.g + 0.1073969566 * rgb.b;
    let s = 0.0883024619 * rgb.r + 0.2817188376 * rgb.g + 0.6299787005 * rgb.b;

    let l_ = pow(l, 1.0 / 3.0);
    let m_ = pow(m, 1.0 / 3.0);
    let s_ = pow(s, 1.0 / 3.0);

    return vec3<f32>(
        0.2104542553 * l_ + 0.7936177850 * m_ - 0.0040720468 * s_,
        1.9779984951 * l_ - 2.4285922050 * m_ + 0.4505937099 * s_,
        0.0259040371 * l_ + 0.7827717662 * m_ - 0.8086757660 * s_,
    );
}

fn bin_index(rgb: vec3<f32>) -> u32 {
    let ri = min(
        u32(clamp(rgb.r, 0.0, 1.0) * f32(params.r_bins)),
        params.r_bins - 1u,
    );
    let gi = min(
        u32(clamp(rgb.g, 0.0, 1.0) * f32(params.g_bins)),
        params.g_bins - 1u,
    );
    let bi = min(
        u32(clamp(rgb.b, 0.0, 1.0) * f32(params.b_bins)),
        params.b_bins - 1u,
    );

    return (ri * params.g_bins + gi) * params.b_bins + bi;
}

@compute @workgroup_size(8, 8)
fn accumulate(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let texel = textureLoad(input_tex, vec2<i32>(gid.xy), 0);
    if (texel.a < 0.5) {
        return;
    }

    let rgb = clamp(texel.rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    let index = bin_index(rgb);
    bin_indices[gid.y * params.width + gid.x] = index;

    atomicAdd(&cells[index].count, 1u);
    atomicAdd(&cells[index].sum_r, u32(rgb.r * 255.0 + 0.5));
    atomicAdd(&cells[index].sum_g, u32(rgb.g * 255.0 + 0.5));
    atomicAdd(&cells[index].sum_b, u32(rgb.b * 255.0 + 0.5));
    atomicAdd(&cells[index].sum_x, gid.x);
    atomicAdd(&cells[index].sum_y, gid.y);
    atomicAdd(&total_count, 1u);
}

@compute @workgroup_size(8, 8)
fn spread(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let texel = textureLoad(input_tex, vec2<i32>(gid.xy), 0);
    if (texel.a < 0.5) {
        return;
    }

    let index = bin_indices[gid.y * params.width + gid.x];

    let weight = f32(atomicLoad(&cells[index].count));
    let focal_x = f32(atomicLoad(&cells[index].sum_x)) / weight;
    let focal_y = f32(atomicLoad(&cells[index].sum_y)) / weight;
    let dx = (f32(gid.x) - focal_x) / params.scale_x;
    let dy = (f32(gid.y) - focal_y) / params.scale_y;
    let distance = sqrt(dx * dx + dy * dy) * INV_SQRT_2;

    atomicAdd(&cells[index].sum_dist, u32(distance * SCALE));
}

@compute @workgroup_size(64)
fn compact(@builtin(global_invocation_id) gid: vec3<u32>) {
    let cell_count = params.r_bins * params.g_bins * params.b_bins;
    let index = gid.x;
    if (index >= cell_count) {
        return;
    }

    let count = atomicLoad(&cells[index].count);
    let total = atomicLoad(&total_count);
    if (total == 0u || count == 0u) {
        return;
    }

    let weight = f32(count);
    let coverage = f32(count) / f32(total);
    if (coverage < params.min_coverage) {
        return;
    }

    let slot = atomicAdd(&group_count, 1u);
    if (slot >= params.max_groups) {
        return;
    }

    let rgb = vec3<f32>(
        f32(atomicLoad(&cells[index].sum_r)) / weight / 255.0,
        f32(atomicLoad(&cells[index].sum_g)) / weight / 255.0,
        f32(atomicLoad(&cells[index].sum_b)) / weight / 255.0,
    );
    let lab = linear_srgb_to_oklab(srgb_to_linear(rgb));
    groups[slot].l = lab.x;
    groups[slot].a = lab.y;
    groups[slot].b = lab.z;
    groups[slot].coverage = coverage;
    groups[slot].focal_x =
        (f32(atomicLoad(&cells[index].sum_x)) / weight - params.origin_x) / params.scale_x;
    groups[slot].focal_y =
        (f32(atomicLoad(&cells[index].sum_y)) / weight - params.origin_y) / params.scale_y;
    groups[slot].spread = f32(atomicLoad(&cells[index].sum_dist)) / weight / SCALE;
}

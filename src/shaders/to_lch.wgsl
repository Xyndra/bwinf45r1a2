struct Params {
    width: u32,
    height: u32,
    l_bins: u32,
    c_bins: u32,
    h_bins: u32,
    max_groups: u32,
    min_coverage: f32,
};

struct Cell {
    count: atomic<u32>,
    sum_l: atomic<u32>,
    sum_a: atomic<u32>,
    sum_b: atomic<u32>,
    sum_x: atomic<u32>,
    sum_y: atomic<u32>,
};

struct Group {
    l: f32,
    a: f32,
    b: f32,
    coverage: f32,
    focal_x: f32,
    focal_y: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var input_tex: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> cells: array<Cell>;
@group(0) @binding(3) var<storage, read_write> total_count: atomic<u32>;
@group(0) @binding(4) var<storage, read_write> group_count: atomic<u32>;
@group(0) @binding(5) var<storage, read_write> groups: array<Group>;

const CHROMA_MAX: f32 = 0.4;
const GRAY_CHROMA: f32 = 0.02;
const TAU: f32 = 6.28318530718;
const SCALE: f32 = 10000.0;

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

@compute @workgroup_size(8, 8)
fn accumulate(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let texel = textureLoad(input_tex, vec2<i32>(gid.xy), 0);
    if (texel.a < 0.5) {
        return;
    }

    let lab = linear_srgb_to_oklab(srgb_to_linear(texel.rgb));
    let chroma = length(lab.yz);
    var hue = atan2(lab.z, lab.y);
    if (hue < 0.0) {
        hue = hue + TAU;
    }

    let li = min(
        u32(clamp(lab.x, 0.0, 1.0) * f32(params.l_bins)),
        params.l_bins - 1u,
    );
    let ci = min(
        u32(clamp(chroma / CHROMA_MAX, 0.0, 1.0) * f32(params.c_bins)),
        params.c_bins - 1u,
    );
    var hi = 0u;
    if (chroma >= GRAY_CHROMA) {
        hi = min(
            u32(hue / TAU * f32(params.h_bins)),
            params.h_bins - 1u,
        );
    }

    let index = (li * params.c_bins + ci) * params.h_bins + hi;

    atomicAdd(&cells[index].count, 1u);
    atomicAdd(
        &cells[index].sum_l,
        u32(clamp(lab.x, 0.0, 1.0) * SCALE),
    );
    atomicAdd(
        &cells[index].sum_a,
        u32(clamp(lab.y + 0.5, 0.0, 1.0) * SCALE),
    );
    atomicAdd(
        &cells[index].sum_b,
        u32(clamp(lab.z + 0.5, 0.0, 1.0) * SCALE),
    );
    atomicAdd(&cells[index].sum_x, gid.x);
    atomicAdd(&cells[index].sum_y, gid.y);
    atomicAdd(&total_count, 1u);
}

@compute @workgroup_size(64)
fn compact(@builtin(global_invocation_id) gid: vec3<u32>) {
    let cell_count = params.l_bins * params.c_bins * params.h_bins;
    let index = gid.x;
    if (index >= cell_count) {
        return;
    }

    let count = atomicLoad(&cells[index].count);
    let total = atomicLoad(&total_count);
    if (total == 0u || count == 0u) {
        return;
    }

    let coverage = f32(count) / f32(total);
    if (coverage < params.min_coverage) {
        return;
    }

    let slot = atomicAdd(&group_count, 1u);
    if (slot >= params.max_groups) {
        return;
    }

    let weight = f32(count);
    groups[slot].l = f32(atomicLoad(&cells[index].sum_l)) / weight / SCALE;
    groups[slot].a = f32(atomicLoad(&cells[index].sum_a)) / weight / SCALE - 0.5;
    groups[slot].b = f32(atomicLoad(&cells[index].sum_b)) / weight / SCALE - 0.5;
    groups[slot].coverage = coverage;
    groups[slot].focal_x =
        f32(atomicLoad(&cells[index].sum_x)) / weight / f32(params.width);
    groups[slot].focal_y =
        f32(atomicLoad(&cells[index].sum_y)) / weight / f32(params.height);
}

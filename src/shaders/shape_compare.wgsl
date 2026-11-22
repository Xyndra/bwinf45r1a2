struct Params {
    width: u32,
    height: u32,
    layers: u32,
    pair_count: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var edges: texture_2d_array<f32>;
@group(0) @binding(2) var<storage, read_write> sums: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> totals: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> scores: array<f32>;

const ROTATIONS: u32 = 4u;
const ROTATION_PENALTY: f32 = 0.15;

var<workgroup> partial: array<u32, 64>;

// Enumerates pairs left to right: (0,1), (0,2), ..., (1,2), (1,3), ...
fn pair_layers(index: u32) -> vec2<u32> {
    var left = 0u;
    var first = 0u;
    loop {
        let next_first = first + params.layers - left - 1u;
        if (index < next_first) {
            break;
        }
        first = next_first;
        left = left + 1u;
    }
    return vec2<u32>(left, left + 1u + index - first);
}

fn reduce_partial(index: u32) -> u32 {
    workgroupBarrier();

    var stride = 32u;
    loop {
        if (stride == 0u) {
            break;
        }
        if (index < stride) {
            partial[index] = partial[index] + partial[index + stride];
        }
        workgroupBarrier();
        stride = stride / 2u;
    }

    return partial[0];
}

@compute @workgroup_size(8, 8)
fn layer_totals(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let layer = wid.z;
    let base_x = wid.x * 32u + lid.x * 4u;
    let base_y = wid.y * 32u + lid.y * 4u;
    var sum = 0u;

    for (var dy = 0u; dy < 4u; dy = dy + 1u) {
        for (var dx = 0u; dx < 4u; dx = dx + 1u) {
            let x = base_x + dx;
            let y = base_y + dy;
            if (x < params.width && y < params.height) {
                let p = vec2<i32>(i32(x), i32(y));
                let edge = textureLoad(edges, p, i32(layer), 0).r;
                sum = sum + u32(edge * 255.0 + 0.5);
            }
        }
    }

    let index = lid.y * 8u + lid.x;
    partial[index] = sum;
    let total = reduce_partial(index);

    if (index == 0u) {
        atomicAdd(&totals[layer], total);
    }
}

// Rotates normalized coordinates on the square shape canvas.
fn rotated_uv(uv: vec2<f32>, rotation: u32) -> vec2<f32> {
    switch rotation {
        case 1u: {
            return vec2<f32>(uv.y, 1.0 - uv.x);
        }
        case 2u: {
            return vec2<f32>(1.0 - uv.x, 1.0 - uv.y);
        }
        case 3u: {
            return vec2<f32>(1.0 - uv.y, uv.x);
        }
        default: {
            return uv;
        }
    }
}

fn edge_at(layer: u32, p: vec2<f32>) -> f32 {
    let max_p = vec2<f32>(f32(params.width - 1u), f32(params.height - 1u));
    let q = clamp(p, vec2<f32>(0.0), max_p);
    let lo = vec2<i32>(floor(q));
    let hi = min(lo + vec2<i32>(1, 1), vec2<i32>(i32(max_p.x), i32(max_p.y)));
    let frac = q - vec2<f32>(lo);

    let v00 = textureLoad(edges, lo, i32(layer), 0).r;
    let v10 = textureLoad(edges, vec2<i32>(hi.x, lo.y), i32(layer), 0).r;
    let v01 = textureLoad(edges, vec2<i32>(lo.x, hi.y), i32(layer), 0).r;
    let v11 = textureLoad(edges, hi, i32(layer), 0).r;

    return mix(mix(v00, v10, frac.x), mix(v01, v11, frac.x), frac.y);
}

@compute @workgroup_size(8, 8)
fn compare(
    @builtin(workgroup_id) wid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let pair = wid.z;
    if (pair >= params.pair_count) {
        return;
    }

    let layers = pair_layers(pair);

    let base_x = wid.x * 32u + lid.x * 4u;
    let base_y = wid.y * 32u + lid.y * 4u;
    var sums_local: array<u32, 4>;
    for (var r = 0u; r < ROTATIONS; r = r + 1u) {
        sums_local[r] = 0u;
    }

    for (var dy = 0u; dy < 4u; dy = dy + 1u) {
        for (var dx = 0u; dx < 4u; dx = dx + 1u) {
            let x = base_x + dx;
            let y = base_y + dy;
            if (x < params.width && y < params.height) {
                let p = vec2<i32>(i32(x), i32(y));
                let a = textureLoad(edges, p, i32(layers.x), 0).r;
                let uv = vec2<f32>(
                    f32(x) / f32(params.width - 1u),
                    f32(y) / f32(params.height - 1u),
                );
                let max_p = vec2<f32>(f32(params.width - 1u), f32(params.height - 1u));

                for (var r = 0u; r < ROTATIONS; r = r + 1u) {
                    var b: f32;
                    if (r == 0u) {
                        b = textureLoad(edges, p, i32(layers.y), 0).r;
                    } else {
                        b = edge_at(layers.y, rotated_uv(uv, r) * max_p);
                    }
                    sums_local[r] = sums_local[r] + u32(abs(a - b) * 255.0 + 0.5);
                }
            }
        }
    }

    let index = lid.y * 8u + lid.x;
    for (var r = 0u; r < ROTATIONS; r = r + 1u) {
        partial[index] = sums_local[r];
        let total = reduce_partial(index);
        if (index == 0u) {
            atomicAdd(&sums[pair * ROTATIONS + r], total);
        }
    }
}

@compute @workgroup_size(64)
fn normalize(@builtin(global_invocation_id) gid: vec3<u32>) {
    let pair = gid.x;
    if (pair >= params.pair_count) {
        return;
    }

    let layers = pair_layers(pair);
    let total = atomicLoad(&totals[layers.x]) + atomicLoad(&totals[layers.y]);

    if (total > 0u) {
        for (var r = 0u; r < ROTATIONS; r = r + 1u) {
            let difference = atomicLoad(&sums[pair * ROTATIONS + r]);
            var candidate = 1.0 - f32(difference) / f32(total);
            if (r > 0u) {
                candidate = candidate - ROTATION_PENALTY;
            }
            scores[pair * ROTATIONS + r] = clamp(candidate, 0.0, 1.0);
        }
    } else {
        for (var r = 0u; r < ROTATIONS; r = r + 1u) {
            scores[pair * ROTATIONS + r] = 1.0;
        }
    }
}

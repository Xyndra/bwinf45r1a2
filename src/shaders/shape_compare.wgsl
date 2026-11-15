struct Params {
    width: u32,
    height: u32,
    layers: u32,
    pair_count: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var edges: texture_2d_array<f32>;
@group(0) @binding(2) var<storage, read_write> sums: array<atomic<u32>>;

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
    var sum = 0u;

    for (var dy = 0u; dy < 4u; dy = dy + 1u) {
        for (var dx = 0u; dx < 4u; dx = dx + 1u) {
            let x = base_x + dx;
            let y = base_y + dy;
            if (x < params.width && y < params.height) {
                let p = vec2<i32>(i32(x), i32(y));
                let a = textureLoad(edges, p, i32(layers.x), 0).r;
                let b = textureLoad(edges, p, i32(layers.y), 0).r;
                sum = sum + u32(abs(a - b) * 255.0 + 0.5);
            }
        }
    }

    let index = lid.y * 8u + lid.x;
    partial[index] = sum;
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

    if (index == 0u) {
        atomicAdd(&sums[pair], partial[0]);
    }
}

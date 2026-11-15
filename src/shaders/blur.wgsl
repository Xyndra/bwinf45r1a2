struct Params {
    width: u32,
    height: u32,
    radius: u32,
    layer: u32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var sobel_tex: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> temp: array<u32>;
@group(0) @binding(3) var edges_tex: texture_storage_2d_array<rgba8unorm, write>;

fn sample_at(tex: texture_2d<f32>, p: vec2<i32>) -> vec3<f32> {
    let max_p = vec2<i32>(i32(params.width) - 1, i32(params.height) - 1);
    return textureLoad(tex, clamp(p, vec2<i32>(0, 0), max_p), 0).rgb;
}

@compute @workgroup_size(8, 8)
fn blur_horizontal(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let p = vec2<i32>(gid.xy);
    let radius = i32(params.radius);
    var sum = vec3<f32>(0.0);

    for (var d = -radius; d <= radius; d = d + 1) {
        sum = sum + sample_at(sobel_tex, p + vec2<i32>(d, 0));
    }

    temp[gid.y * params.width + gid.x] = pack4x8unorm(vec4<f32>(sum / f32(radius * 2 + 1), 1.0));
}

@compute @workgroup_size(8, 8)
fn blur_vertical(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let radius = i32(params.radius);
    var sum = vec3<f32>(0.0);

    for (var d = -radius; d <= radius; d = d + 1) {
        let y = u32(clamp(i32(gid.y) + d, 0, i32(params.height) - 1));
        sum = sum + unpack4x8unorm(temp[y * params.width + gid.x]).rgb;
    }

    let blurred = sum / f32(radius * 2 + 1);
    textureStore(edges_tex, gid.xy, i32(params.layer), vec4<f32>(blurred, 1.0));
}

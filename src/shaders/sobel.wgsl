struct Params {
    width: u32,
    height: u32,
    input_width: u32,
    input_height: u32,
    origin_x: f32,
    origin_y: f32,
    scale_x: f32,
    scale_y: f32,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var input_tex: texture_2d<f32>;
@group(0) @binding(2) var output_tex: texture_storage_2d<rgba8unorm, write>;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let cutoff = c <= vec3<f32>(0.04045);
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, cutoff);
}

fn luma_of(rgb: vec3<f32>) -> f32 {
    return dot(srgb_to_linear(rgb), vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn texel(p: vec2<i32>) -> vec3<f32> {
    let max_p = vec2<i32>(i32(params.input_width) - 1, i32(params.input_height) - 1);
    return textureLoad(input_tex, clamp(p, vec2<i32>(0, 0), max_p), 0).rgb;
}

// Maps an output pixel onto the input's opaque bounding box.
fn source_at(p: vec2<i32>) -> vec2<f32> {
    let max_p = vec2<f32>(f32(params.width - 1u), f32(params.height - 1u));
    let q = clamp(vec2<f32>(f32(p.x), f32(p.y)), vec2<f32>(0.0), max_p);
    return vec2<f32>(params.origin_x, params.origin_y)
        + q * vec2<f32>(params.scale_x, params.scale_y);
}

fn luma_at(p: vec2<f32>) -> f32 {
    let max_p = vec2<f32>(f32(params.input_width - 1u), f32(params.input_height - 1u));
    let q = clamp(p, vec2<f32>(0.0), max_p);
    let base = vec2<i32>(floor(q));
    let frac = q - floor(q);

    let l00 = luma_of(texel(base));
    let l10 = luma_of(texel(base + vec2<i32>(1, 0)));
    let l01 = luma_of(texel(base + vec2<i32>(0, 1)));
    let l11 = luma_of(texel(base + vec2<i32>(1, 1)));

    return mix(mix(l00, l10, frac.x), mix(l01, l11, frac.x), frac.y);
}

@compute @workgroup_size(8, 8)
fn sobel(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.width || gid.y >= params.height) {
        return;
    }

    let p = vec2<i32>(gid.xy);

    let tl = luma_at(source_at(p + vec2<i32>(-1, -1)));
    let t  = luma_at(source_at(p + vec2<i32>( 0, -1)));
    let tr = luma_at(source_at(p + vec2<i32>( 1, -1)));
    let l  = luma_at(source_at(p + vec2<i32>(-1,  0)));
    let r  = luma_at(source_at(p + vec2<i32>( 1,  0)));
    let bl = luma_at(source_at(p + vec2<i32>(-1,  1)));
    let b  = luma_at(source_at(p + vec2<i32>( 0,  1)));
    let br = luma_at(source_at(p + vec2<i32>( 1,  1)));

    let gx = -tl - 2.0 * l - bl + tr + 2.0 * r + br;
    let gy = -tl - 2.0 * t - tr + bl + 2.0 * b + br;

    let magnitude = clamp(length(vec2<f32>(gx, gy)) * 0.5, 0.0, 1.0);
    textureStore(
        output_tex,
        vec2<i32>(gid.xy),
        vec4<f32>(magnitude, magnitude, magnitude, 1.0),
    );
}

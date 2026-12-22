struct Params { strength: f32, a: f32, b: f32, c: f32 };
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

// Keeps what is bright and coloured, so snow and clouds stay crisp.
fn bright(uv: vec2<f32>) -> vec3<f32> {
    let c = textureSampleLevel(image, smooth_sampler, uv, 0.0).rgb;
    let top = max(c.r, max(c.g, c.b));
    let colour = (top - min(c.r, min(c.g, c.b))) / max(top, 0.001);
    return c * smoothstep(0.45, 0.95, top) * (0.15 + 0.85 * colour);
}

@fragment fn extract(in: Out) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(image));
    let sum = bright(in.uv + px * vec2<f32>(-1.0, -1.0)) + bright(in.uv + px * vec2<f32>(1.0, -1.0))
        + bright(in.uv + px * vec2<f32>(-1.0, 1.0)) + bright(in.uv + px * vec2<f32>(1.0, 1.0));
    return vec4<f32>(sum * 0.25, 1.0);
}

// Golden-angle disc: 20 taps cover a wide soft halo in one pass.
@fragment fn spread(in: Out) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(image));
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 20; i++) {
        let r = sqrt((f32(i) + 0.5) / 20.0);
        let a = f32(i) * 2.39996;
        let w = exp(-r * r * 2.5);
        sum += textureSampleLevel(image, smooth_sampler, in.uv + px * vec2<f32>(cos(a), sin(a)) * r * 9.0, 0.0).rgb * w;
        total += w;
    }
    return vec4<f32>(sum / total * params.strength, 0.0);
}

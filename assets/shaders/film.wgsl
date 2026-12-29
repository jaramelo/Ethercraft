// The scene is drawn in open-ended light (Rgba16Float). Here what is brighter
// than white spills into a halo, and one filmic curve turns it into a picture.
struct Params { halo: f32, exposure: f32, a: f32, b: f32 };
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var<uniform> params: Params;
@group(1) @binding(0) var halo: texture_2d<f32>;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

// Coloured glow spills early; white must be far past paper white, so snow and
// clouds stay crisp. The cap keeps one hot pixel from flooding the screen.
fn bright(uv: vec2<f32>) -> vec3<f32> {
    let c = clamp(textureSampleLevel(image, smooth_sampler, uv, 0.0).rgb, vec3<f32>(0.0), vec3<f32>(6.0));
    let top = max(c.r, max(c.g, c.b));
    let colour = (top - min(c.r, min(c.g, c.b))) / max(top, 0.001);
    return c * max(smoothstep(0.6, 1.5, top) * colour, smoothstep(1.7, 3.2, top));
}

@fragment fn extract(in: Out) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(image));
    let sum = bright(in.uv + px * vec2<f32>(-1.0, -1.0)) + bright(in.uv + px * vec2<f32>(1.0, -1.0))
        + bright(in.uv + px * vec2<f32>(-1.0, 1.0)) + bright(in.uv + px * vec2<f32>(1.0, 1.0));
    return vec4<f32>(sum * 0.25, 1.0);
}

// Golden-angle disc: 24 taps cover a wide soft halo in one pass.
@fragment fn spread(in: Out) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(image));
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 24; i++) {
        let r = sqrt((f32(i) + 0.5) / 24.0);
        let a = f32(i) * 2.39996;
        let w = exp(-r * r * 2.5);
        sum += textureSampleLevel(image, smooth_sampler, in.uv + px * vec2<f32>(cos(a), sin(a)) * r * 10.0, 0.0).rgb * w;
        total += w;
    }
    return vec4<f32>(sum / total, 1.0);
}

// ACES filmic curve, Narkowicz's fit.
fn aces(x: vec3<f32>) -> vec3<f32> {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment fn develop(in: Out) -> @location(0) vec4<f32> {
    let scene = max(textureLoad(image, vec2<i32>(in.clip.xy), 0).rgb, vec3<f32>(0.0));
    let glow = textureSampleLevel(halo, smooth_sampler, in.uv, 0.0).rgb * params.halo;
    let color = aces((scene + glow) * params.exposure);
    // Half a step of noise: dusk skies would show bands in 8 bits.
    let grain = fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    return vec4<f32>(color + grain * sqrt(max(color, vec3<f32>(0.0004))) * 0.008, 1.0);
}

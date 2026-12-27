// needs sunlight.wgsl
// Sunbeams: the eye ray is marched through the sun shadow map, so light shows
// in the air only where nothing stands between it and the sun.
struct Rays {
    inverse: mat4x4<f32>,
    // x = strength.
    power: vec4<f32>,
};
@group(1) @binding(0) var<uniform> rays: Rays;
@group(0) @binding(1) var beams: texture_2d<f32>;
@group(0) @binding(2) var beam_sampler: sampler;

const REACH: f32 = 58.0;
const STEPS: i32 = 18;

struct Out { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return Out(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

fn sight(ndc: vec2<f32>) -> vec3<f32> {
    let p = rays.inverse * vec4<f32>(ndc, 0.99, 1.0);
    return normalize(p.xyz / p.w - camera.eye_day.xyz);
}

fn lit(world: vec3<f32>) -> f32 {
    let p = (shadow.m * vec4<f32>(world, 1.0)).xyz;
    if max(abs(p.x), abs(p.y)) > 1.0 || p.z <= 0.0 || p.z >= 1.0 { return 1.0; }
    return textureSampleCompareLevel(shadow_map, shadow_sampler, vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5), p.z - 0.0008);
}

@fragment fn march(in: Out) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(opaque_depth));
    let z = textureLoad(opaque_depth, vec2<i32>(min(in.uv * size, size - 1.0)), 0);
    let dir = sight(vec2<f32>(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0));
    let far = min(depth_metres(z) / max(dot(dir, sight(vec2<f32>(0.0))), 0.1), REACH);
    // Interleaved gradient noise hides the steps; the second pass blurs it.
    let grain = fract(52.9829189 * fract(dot(floor(in.clip.xy), vec2<f32>(0.06711056, 0.00583715))));
    var sum = 0.0;
    for (var i = 0; i < STEPS; i++) {
        sum += lit(camera.eye_day.xyz + dir * far * (f32(i) + grain) / f32(STEPS));
    }
    let toward = max(dot(dir, normalize(camera.sun_dir.xyz)), 0.0);
    let phase = 0.10 + 0.55 * pow(toward, 5.0) + 0.35 * pow(toward, 24.0);
    let air = 1.0 - exp(-far * 0.022);
    let light = sum / f32(STEPS) * air * phase * rays.power.x * cloud_light(camera.eye_day.xyz + dir * far * 0.5);
    return vec4<f32>(camera.sun_tint.rgb * camera.sun_dir.w * light, 1.0);
}

@fragment fn lay(in: Out) -> @location(0) vec4<f32> {
    let px = 1.0 / vec2<f32>(textureDimensions(beams));
    var sum = vec3<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            sum += textureSampleLevel(beams, beam_sampler, in.uv + px * vec2<f32>(f32(x), f32(y)) * 1.3, 0.0).rgb;
        }
    }
    return vec4<f32>(sum / 9.0, 0.0);
}

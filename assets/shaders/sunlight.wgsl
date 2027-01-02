// Shared by every shader that needs the sun: camera, shadow map, clouds and
// scene depth. Prepended to the files that start with `// needs sunlight.wgsl`.
struct Camera {
    view_proj: mat4x4<f32>,
    haze: vec4<f32>,
    eye_day: vec4<f32>,
    // Local camera axes expressed in planet axes (east, up, north).
    axis_e: vec4<f32>,
    axis_u: vec4<f32>,
    axis_n: vec4<f32>,
    // Render origin modulo 4096 m, planet axes.
    origin_mod: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_light: vec4<f32>,
    sun_tint: vec4<f32>,
    // Strongest living light nearby: position and strength, then colour.
    exo_lamp: vec4<f32>,
    // w = cloud clock (s), the same one clouds.wgsl drifts by.
    exo_tint: vec4<f32>,
    // Fires, blasts and lamps: place and strength, then colour, eight times.
    lights: array<vec4<f32>, 16>,
};
@group(0) @binding(0) var<uniform> camera: Camera;

@group(2) @binding(0) var opaque_depth: texture_depth_2d;
@group(2) @binding(1) var<uniform> water_planes: vec4<f32>;

// The picture before liquids, for what is seen through them.
@group(2) @binding(2) var behind: texture_2d<f32>;
@group(2) @binding(3) var behind_sampler: sampler;
struct ShadowParams { m: mat4x4<f32>, p: vec4<f32> };
@group(3) @binding(0) var shadow_map: texture_depth_2d;
@group(3) @binding(1) var shadow_sampler: sampler_comparison;
@group(3) @binding(2) var<uniform> shadow: ShadowParams;

/// 1 in full sun, 0 in full shadow. 3x3 PCF; fades to lit at the map edge so
/// the shadowed square never shows a hard border.
fn sun_visibility(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if shadow.p.x < 0.5 { return 1.0; }
    // Normal offset keeps a face from shadowing itself.
    let lp = shadow.m * vec4<f32>(world + normal * 0.06, 1.0);
    let ndc = lp.xyz / lp.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let edge = max(abs(ndc.x), abs(ndc.y));
    if edge > 1.0 || ndc.z <= 0.0 || ndc.z >= 1.0 { return 1.0; }
    var lit = 0.0;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let o = vec2<f32>(f32(dx), f32(dy)) * shadow.p.y;
            lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + o, ndc.z - 0.0008);
        }
    }
    let fade = smoothstep(0.80, 1.0, edge);
    return mix(lit / 9.0, 1.0, fade);
}

fn cloud_hash(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn cloud_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let o = vec2<f32>(0.0, 1.0);
    let low = mix(mix(cloud_hash(i), cloud_hash(i + o.yxx), u.x), mix(cloud_hash(i + o.xyx), cloud_hash(i + o.yyx), u.x), u.y);
    let high = mix(mix(cloud_hash(i + o.xxy), cloud_hash(i + o.yxy), u.x), mix(cloud_hash(i + o.xyy), cloud_hash(i + o.yyy), u.x), u.y);
    return mix(low, high, u.z);
}

/// Cloud met on the way from `world` along `dir`, 0 to 1: same field, drift
/// and coverage as clouds.wgsl, with 3 octaves of its 5.
fn cloud_cover(world: vec3<f32>, dir: vec3<f32>) -> f32 {
    let coverage = shadow.p.z;
    if coverage <= 0.0 { return 0.0; }
    let climb = max(shadow.p.w + 130.0 - world.y, 0.0) / max(dir.y, 0.15);
    let drift = vec3<f32>(6.0, 0.0, 2.5) * camera.exo_tint.w;
    var q = (world + dir * climb + drift) / vec3<f32>(1300.0, 500.0, 1300.0);
    var amplitude = 0.5;
    var n = 0.0;
    for (var i = 0; i < 3; i++) {
        n += amplitude * cloud_noise(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        amplitude *= 0.5;
    }
    return clamp((n / 0.875 - (1.0 - coverage)) * 3.2, 0.0, 1.0);
}

/// Sunlight left under the cloud that stands between `world` and the sun.
fn cloud_light(world: vec3<f32>) -> f32 {
    // A closed sky already dims the sun as a whole: no patches on top of it.
    return 1.0 - cloud_cover(world, normalize(camera.sun_dir.xyz)) * 0.6 * (1.0 - smoothstep(0.6, 0.85, shadow.p.z));
}

fn depth_metres(z: f32) -> f32 {
    // Farther half: the horizon, planes of `horizon_view.rs`.
    let distant = z >= 0.5;
    let near = select(water_planes.x, 1.0, distant);
    let far = select(water_planes.y, 40000.0, distant);
    return near * far / max(far - (z * 2.0 - select(0.0, 1.0, distant)) * (far - near), 0.0001);
}

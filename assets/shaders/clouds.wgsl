// Volumetric cloud layer over the Rayleigh/Mie sky.
//
// A slab [base, base + thickness] above the render origin (local Y = planet
// up) is ray-marched with 5-octave value-noise fBm. Each sample takes one
// shadow probe toward the sun (Beer–Lambert), giving bright tops and grey
// bellies. Coverage follows the weather; the layer fades with distance so the
// horizon merges into the sky instead of aliasing.
struct Params {
    view_proj_inv: mat4x4<f32>,
    sun_time: vec4<f32>,     // xyz sun direction (local), w time (s)
    eye_base: vec4<f32>,     // xyz camera (local), w cloud base (local Y)
    shape: vec4<f32>,        // x thickness, y coverage 0..1, z daylight
};
@group(0) @binding(0) var<uniform> clouds: Params;

fn hash3(p: vec3<f32>) -> f32 {
    let q = fract(p * 0.1031);
    let r = q + dot(q, q.yzx + 33.33);
    return fract((r.x + r.y) * r.z);
}

fn noise3(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash3(i);
    let b = hash3(i + vec3<f32>(1.0, 0.0, 0.0));
    let c = hash3(i + vec3<f32>(0.0, 1.0, 0.0));
    let d = hash3(i + vec3<f32>(1.0, 1.0, 0.0));
    let e = hash3(i + vec3<f32>(0.0, 0.0, 1.0));
    let f2 = hash3(i + vec3<f32>(1.0, 0.0, 1.0));
    let g = hash3(i + vec3<f32>(0.0, 1.0, 1.0));
    let h = hash3(i + vec3<f32>(1.0, 1.0, 1.0));
    return mix(mix(mix(a, b, u.x), mix(c, d, u.x), u.y),
               mix(mix(e, f2, u.x), mix(g, h, u.x), u.y), u.z);
}

fn fbm(p: vec3<f32>) -> f32 {
    var q = p;
    var amplitude = 0.5;
    var sum = 0.0;
    for (var i = 0; i < 5; i++) {
        sum += amplitude * noise3(q);
        q = q * 2.03 + vec3<f32>(1.7, 9.2, 3.1);
        amplitude *= 0.5;
    }
    return sum / 0.96875;
}

fn density(p: vec3<f32>) -> f32 {
    let base = clouds.eye_base.w;
    let thickness = clouds.shape.x;
    let h = (p.y - base) / thickness;
    if h < 0.0 || h > 1.0 {
        return 0.0;
    }
    // Flat-ish bottoms, rounded tops.
    let profile = smoothstep(0.0, 0.15, h) * smoothstep(1.0, 0.45, h);
    let wind = vec3<f32>(clouds.sun_time.w * 6.0, 0.0, clouds.sun_time.w * 2.5);
    let n = fbm((p + wind) * vec3<f32>(1.0 / 1300.0, 1.0 / 500.0, 1.0 / 1300.0));
    let coverage = clouds.shape.y;
    return clamp((n - (1.0 - coverage)) * 3.2, 0.0, 1.0) * profile;
}

struct SkyVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) id: u32) -> SkyVertex {
    var p = vec2(-1.0, -1.0);
    if id == 1u {
        p = vec2(3.0, -1.0);
    }
    if id == 2u {
        p = vec2(-1.0, 3.0);
    }
    var out: SkyVertex;
    out.position = vec4(p, 0.99999, 1.0);
    out.ndc = p;
    return out;
}

@fragment
fn fs(input: SkyVertex) -> @location(0) vec4<f32> {
    let inv = clouds.view_proj_inv;
    let near_point = inv * vec4(input.ndc, 0.0, 1.0);
    let far_point = inv * vec4(input.ndc, 0.999, 1.0);
    let eye = clouds.eye_base.xyz;
    let ray = normalize(far_point.xyz / far_point.w - near_point.xyz / near_point.w);

    let base = clouds.eye_base.w;
    let top = base + clouds.shape.x;
    // Only rays leaving upward through the slab (camera stays below it).
    if ray.y <= 0.01 || eye.y >= top {
        return vec4<f32>(0.0);
    }
    let t0 = max((base - eye.y) / ray.y, 0.0);
    let t1 = min((top - eye.y) / ray.y, 30000.0);
    if t1 <= t0 {
        return vec4<f32>(0.0);
    }
    let steps = 32;
    let step = (t1 - t0) / f32(steps);
    // Per-pixel jitter hides banding between march slices.
    let jitter = hash3(vec3<f32>(input.position.xy, clouds.sun_time.w));
    let sun = normalize(clouds.sun_time.xyz);
    let day = clouds.shape.z;
    let lit = vec3<f32>(1.0, 0.97, 0.92) * (0.015 + 1.05 * day);
    let shade = vec3<f32>(0.50, 0.55, 0.64) * (0.01 + 0.55 * day);
    var transmittance = 1.0;
    var color = vec3<f32>(0.0);
    for (var i = 0; i < steps; i++) {
        let t = t0 + (f32(i) + jitter) * step;
        let p = eye + ray * t;
        let d = density(p);
        if d > 0.002 {
            let occlusion = density(p + sun * 90.0) + density(p + sun * 220.0);
            let light = exp(-occlusion * 1.6);
            let alpha = 1.0 - exp(-d * step * 0.012);
            color += transmittance * alpha * mix(shade, lit, light);
            transmittance *= 1.0 - alpha;
            if transmittance < 0.03 {
                break;
            }
        }
    }
    // Distance fade toward the horizon.
    let fade = exp(-t0 / 16000.0) * smoothstep(0.02,0.08,ray.y)
        * (1.0-smoothstep(18000.0,30000.0,t0));
    let alpha = (1.0 - transmittance) * fade;
    if alpha <= 0.001 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(color / max(1.0 - transmittance, 1e-4), alpha);
}

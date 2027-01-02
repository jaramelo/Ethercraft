struct Camera {
    view_proj: mat4x4<f32>,
    haze: vec4<f32>,
    eye_day: vec4<f32>,
    axis_e: vec4<f32>,
    axis_u: vec4<f32>,
    axis_n: vec4<f32>,
    origin_mod: vec4<f32>,
    sun_dir: vec4<f32>,
    sky_light: vec4<f32>,
    sun_tint: vec4<f32>,
    exo_lamp: vec4<f32>,
    exo_tint: vec4<f32>,
    // Fires, blasts and lamps: place and strength, then colour, eight times.
    lights: array<vec4<f32>, 16>,
};
@group(0) @binding(0) var<uniform> camera: Camera;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) uv_pat: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) world_pos: vec3<f32>,
    @location(2) uv_pat: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = camera.view_proj * vec4<f32>(input.position, 1.0);
    out.color = input.color;
    out.world_pos = input.position;
    out.uv_pat = input.uv_pat;
    return out;
}

fn tex_hash(p: vec2<f32>, seed: f32) -> f32 {
    return fract(sin(dot(p + vec2<f32>(seed * 17.3, seed * 31.7), vec2<f32>(127.1, 311.7))) * 43758.5453);
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let across = cross(dpdx(input.world_pos), dpdy(input.world_pos));
    let dist = distance(input.world_pos, camera.eye_day.xyz);
    var fog = 1.0 - exp(-dist * camera.haze.w);
    if camera.axis_e.w > 0.0 {
        fog = max(fog, smoothstep(camera.axis_e.w * 0.35, camera.axis_e.w, dist));
    }
    var albedo = input.color;
    // Below -1: a titan. Its light is packed as -1 - w; it is larger than the
    // loaded terrain, so the curtain never hides it.
    let giant = input.uv_pat.w <= -1.0;
    var emissive = select(input.uv_pat.w, -1.0 - input.uv_pat.w, giant);
    if input.uv_pat.z >= 16.0 {
        let code = u32(floor(input.uv_pat.z));
        let seed = fract(input.uv_pat.z);
        let surface = code / 16u;
        let pattern = code % 16u;
        // Crisp 20-texel-per-meter pixel-art creature skin coordinates.
        let px = floor(input.uv_pat.xy * 20.0);
        let h = tex_hash(px, seed);
        var grain = 1.0;
        if surface == 1u {
            // Fur: directional short pelage streaks.
            let streak = tex_hash(vec2<f32>(px.x, floor(px.y * 0.5)), seed);
            grain = 0.90 + streak * 0.16 + (h - 0.5) * 0.05;
        } else if surface == 2u {
            // Scales: staggered overlapping reptile/fish scutes.
            let row = floor(px.y * 0.65);
            let col = floor(px.x * 0.65 + (row % 2.0) * 0.5);
            let edge = fract(px.x * 0.65 + (row % 2.0) * 0.5);
            let vedge = fract(px.y * 0.65);
            let border = select(1.04, 0.80, edge < 0.18 || vedge < 0.20);
            grain = border * (0.93 + tex_hash(vec2<f32>(col, row), seed) * 0.14);
        } else if surface == 3u {
            // Chitin: segmented glossy arthropod plates.
            let seg = abs(fract(px.y * 0.22) - 0.5);
            grain = select(0.96 + h * 0.10, 0.74, seg > 0.40);
            grain = select(grain, 1.15, seg < 0.08);
        } else if surface == 4u {
            // Plumage: layered feather barbs.
            let barb = fract((px.y + abs(fract(px.x * 0.5) - 0.5) * 1.5) * 0.45);
            grain = select(0.92 + h * 0.12, 1.10, barb > 0.72);
        } else if surface == 5u {
            // Smooth amphibian/cephalopod skin with soft pores.
            let pore = tex_hash(floor(px * 0.5), seed);
            grain = 0.92 + pore * 0.15;
        } else if surface == 7u {
            // Plasma: two crossing noise waves flicker through the texels.
            let t = camera.sun_tint.w;
            let wave = tex_hash(floor(px * 0.5) + floor(vec2<f32>(t * 9.0, t * 7.0)), seed);
            let arc = 0.5 + 0.5 * sin(t * 13.0 + px.y * 0.7 + wave * 5.0);
            grain = 0.75 + wave * 0.35 + arc * 0.35;
            emissive = emissive * (0.75 + 0.45 * arc);
        } else if surface == 8u {
            // Ice, wings and membranes: light bleeds through thin parts.
            let vein = abs(fract(px.x * 0.13 + h * 0.08) - 0.5);
            grain = 0.94 + h * 0.10 + select(0.0, 0.14, vein < 0.06);
            let through = pow(max(dot(normalize(input.world_pos - camera.eye_day.xyz), camera.sun_dir.xyz), 0.0), 3.0);
            emissive = max(emissive, through * 0.8 * camera.eye_day.w);
        } else {
            // Mineral / volcanic hide for golems and magma beasts.
            let crag = tex_hash(floor(px * 0.45), seed);
            grain = 0.82 + crag * 0.30;
        }
        // Macro coat markings across the part surface.
        let cell2 = floor(px * 0.45);
        let mh = tex_hash(cell2, seed + 0.37);
        var mark = 1.0;
        if pattern == 1u {
            // Spotted / dappled coat
            mark = select(1.0, select(0.72, 1.24, mh > 0.89), mh > 0.76);
        } else if pattern == 2u {
            // Transverse stripes
            let band = sin((px.y + (mh - 0.5) * 1.6) * 1.35);
            mark = select(1.0, 0.70, band > 0.52);
        } else if pattern == 3u {
            // Saddled dorsal mantle
            mark = select(1.0, 0.80, input.uv_pat.y > 0.08 && mh > 0.35);
        } else if pattern == 4u {
            // Banded rings
            let ring = floor(abs(px.y) * 0.4) % 2.0;
            mark = select(1.04, 0.78, ring < 0.5);
        } else if pattern == 5u {
            // Piebald rustic patches
            let spot_patch = tex_hash(floor(px * 0.22), seed + 0.71);
            mark = select(1.0, 1.26, spot_patch > 0.66);
        } else if pattern == 6u {
            // Bioluminescent photophore spots
            if mh > 0.80 {
                mark = 1.30;
                emissive = max(emissive, 0.78);
            }
        }
        albedo = clamp(albedo * grain * mark, vec3<f32>(0.0), vec3<f32>(1.25));
    }
    // Powered cabin lights stay on independently of planetary night; emissive
    // eyes, photophores and magma cracks glow directly through darkness.
    let cabin = select(0.0, 0.65, camera.sky_light.w > 0.5);
    let ambient = max(cabin, 0.06 + camera.eye_day.w * 0.94);
    let to_lamp = camera.exo_lamp.xyz - input.world_pos;
    let lamp = camera.exo_tint.rgb * camera.exo_lamp.w / (1.0 + dot(to_lamp, to_lamp) * 0.12) * (1.0 - camera.eye_day.w * 0.7);
    var fires = vec3<f32>(0.0);
    for (var i = 0; i < 16; i += 2) {
        if camera.lights[i].w <= 0.0 { break; }
        let to = camera.lights[i].xyz - input.world_pos;
        fires += camera.lights[i + 1].rgb * camera.lights[i].w / (1.0 + dot(to, to) * 0.12);
    }
    fires *= 1.0 - camera.eye_day.w * 0.55;
    // Outdoors the sun gives them a warm and a cool side, like the ground.
    var day = vec3<f32>(ambient);
    if cabin == 0.0 {
        let n = across / max(length(across), 1e-12);
        let facing = select(-n, n, dot(n, camera.eye_day.xyz - input.world_pos) > 0.0);
        day = ambient * (vec3<f32>(0.78) + camera.sun_tint.rgb * camera.sun_dir.w * max(dot(facing, camera.sun_dir.xyz), 0.0) * 0.42);
    }
    // Living light and plasma go past white, for the halo to catch.
    let lit = albedo * (max(day, vec3<f32>(emissive * (1.0 + smoothstep(0.7, 1.2, emissive) * 0.9))) + lamp + fires);
    if giant {
        // Scale fog: distance washes a giant out but keeps its outline. Its
        // feet sink in the same mist as the ground they stand on.
        let high = smoothstep(-10.0, 110.0, input.world_pos.y - camera.eye_day.y);
        let veil = mix(fog, min(1.0 - exp(-dist * camera.haze.w * 0.10), 0.62), high);
        return vec4<f32>(mix(lit, camera.haze.rgb, veil), 1.0);
    }
    // Emissive 2 = a light on the horizon: thin haze, never cut by the curtain.
    if input.uv_pat.w >= 2.0 {
        return vec4<f32>(mix(lit, camera.haze.rgb, min(fog, 0.45)), 1.0);
    }
    let color = mix(lit, camera.haze.rgb, fog);
    if camera.axis_e.w>0.0 {
        let fade=smoothstep(camera.axis_e.w*0.65,camera.axis_e.w,dist);
        var pattern=array<f32,16>(0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5);
        let i=u32(input.position.x)%4u+(u32(input.position.y)%4u)*4u;
        if fade>(pattern[i]+0.5)/16.0 {discard;}
    }
    return vec4<f32>(color, 1.0);
}

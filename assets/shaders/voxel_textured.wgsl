// needs sunlight.wgsl
// Textured voxel pipeline: texture array per material, cold directional light,
// hemispherical ambient and per-vertex ambient occlusion.
//
// Per-block variation: greedy quads carry global cell coordinates in their UVs
// and the fragment hashes the cell it belongs to into a small
// brightness shift and a texture rotation/mirror. Greedy quads stay merged on
// the CPU while every 1 m block still looks individually placed, which breaks
// the obvious tiling of a single 1 m texture.
@group(1) @binding(0) var terrain_textures: texture_2d_array<f32>;
@group(1) @binding(1) var tex_sampler: sampler;
@group(1) @binding(2) var surface_normals: texture_2d_array<f32>;
struct Materials { values: array<vec4<f32>,2048>, };
@group(1) @binding(3) var<uniform> materials: Materials;
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) @interpolate(flat) texture_index: u32,
    @location(4) ao_light: f32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) texture_index: u32,
    @location(3) ao_light: f32,
    @location(4) world_pos: vec3<f32>,
    // x = sky darkness, y = block light, both 0..1 and constant per face.
    @location(5) @interpolate(flat) light: vec2<f32>,
    @location(6) @interpolate(flat) hue: vec3<f32>,
    // Horizon only: 1 = hidden where voxels are on screen.
    @location(7) @interpolate(flat) masked: f32,
    // Horizon only: mean colour of the land around, square root; 0 = none.
    @location(8) soft: vec3<f32>,
};

struct Horizon {
    view_proj: mat4x4<f32>,
    // Chunk column of a point: dot(xyz, point) + w, one row per axis.
    across: vec4<f32>,
    along: vec4<f32>,
    // x = where the last tile ends, metres.
    reach: vec4<f32>,
    // One bit per chunk column whose voxels are on screen, 32 x 32.
    shown: array<vec4<u32>, 8>,
};
@group(2) @binding(4) var<uniform> horizon: Horizon;


@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    return vertex(input);
}

fn vertex(input: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.position = camera.view_proj * vec4<f32>(input.position, 1.0);
    out.normal = input.normal;
    out.uv = input.uv;
    out.texture_index = input.texture_index & 0xffffu;
    out.light = vec2<f32>(
        f32((input.texture_index >> 16u) & 15u),
        f32((input.texture_index >> 20u) & 15u),
    ) / 15.0;
    let hue = input.texture_index >> 24u;
    out.hue = vec3<f32>(f32(hue >> 5u) / 7.0, f32((hue >> 2u) & 7u) / 7.0, f32(hue & 3u) / 3.0);
    out.ao_light = input.ao_light;
    out.world_pos = input.position;
    out.masked = 0.0;
    out.soft = vec3<f32>(0.0);
    return out;
}

// Tiles keep planet axes around their centre; `place` brings them to the eye.
@vertex
fn vs_horizon(
    @location(0) spot: vec4<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) uv: vec2<u32>,
    @location(3) texture_index: u32,
    @location(5) place: vec4<f32>,
) -> VertexOutput {
    var turned: VertexInput;
    turned.position = to_local(spot.xyz * abs(place.w) + place.xyz);
    turned.normal = to_local(normal.xyz);
    turned.uv = vec2<f32>(uv);
    turned.texture_index = texture_index & 0xffffu;
    turned.ao_light = spot.w;
    var out = vertex(turned);
    out.position = horizon.view_proj * vec4<f32>(turned.position, 1.0);
    out.masked = step(0.0, place.w);
    let soft = texture_index >> 16u;
    out.soft = vec3<f32>(f32(soft >> 11u) / 31.0, f32((soft >> 5u) & 63u) / 63.0, f32(soft & 31u) / 31.0);
    return out;
}

fn to_local(v: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(dot(camera.axis_e.xyz, v), dot(camera.axis_u.xyz, v), dot(camera.axis_n.xyz, v));
}

fn to_planet(v: vec3<f32>) -> vec3<f32> {
    return camera.axis_e.xyz * v.x + camera.axis_u.xyz * v.y + camera.axis_n.xyz * v.z;
}

fn hash_cell(c: vec3<f32>) -> u32 {
    let m = vec3<u32>(vec3<i32>(c) & vec3<i32>(4095));
    var h = ((m.x * 73856093u) ^ (m.y * 19349663u)) ^ (m.z * 83492791u);
    h = (h ^ (h >> 13u)) * 1274126177u;
    return h ^ (h >> 16u);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let color = shade(in, in.uv);
    // Leaf textures carry holes; opaque blocks always have alpha 1.
    if color.a < 0.5 || outside_visibility(in.world_pos,in.position.xy) { discard; }
    return vec4<f32>(color.rgb, 1.0);
}

// The distant land. Leaves are solid here: their holes are below a pixel.
@fragment
fn fs_horizon(in: VertexOutput) -> @location(0) vec4<f32> {
    if in.masked > 0.5 {
        // A wall belongs to the column behind it, not to the border it stands on.
        let at = to_planet(in.world_pos - in.normal * 0.05);
        let c = vec2<i32>(floor(vec2<f32>(dot(horizon.across.xyz, at) + horizon.across.w, dot(horizon.along.xyz, at) + horizon.along.w)));
        if all(c >= vec2<i32>(0)) && all(c < vec2<i32>(32)) {
            let word = horizon.shown[c.y / 4][c.y % 4];
            if ((word >> u32(c.x)) & 1u) == 1u { discard; }
        }
    }
    let away = distance(in.world_pos, camera.eye_day.xyz);
    let paint = shade(in, in.uv);
    // Nothing stands behind these columns: what glass lets through is pale air,
    // not the black its texture keeps under a hole.
    var color = mix(camera.haze.rgb, paint.rgb, paint.a);
    let material = materials.values[in.texture_index];
    if material.y < 0.1 && material.w > 0.0 && material.w < 0.85 {
        // Open water: one deep colour under the sky it mirrors, as in `fs_liquid`.
        let view = (camera.eye_day.xyz - in.world_pos) / away;
        let own = textureSampleLevel(terrain_textures, tex_sampler, vec2<f32>(0.5), in.texture_index, 5.0).rgb * vec3<f32>(0.62, 0.86, 0.92);
        let sun = camera.sun_tint.rgb * max(camera.sun_dir.y, 0.0) * camera.sun_dir.w * 0.85 * cloud_light(in.world_pos);
        let mirror = mix(camera.haze.rgb, camera.sky_light.rgb * 0.75, smoothstep(0.05, 0.7, view.y)) * (0.6 + camera.eye_day.w * 0.4);
        let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(view.y, 0.0, 1.0), 5.0);
        let low = valley_fog(in.world_pos);
        color = mix(own * (camera.sky_light.rgb + sun), camera.haze.rgb, max(1.0 - exp(-away * camera.haze.w), low));
        color = mix(mix(color, mirror, fresnel * 0.85), camera.haze.rgb, low);
    }
    else if dot(in.soft, in.soft) > 0.0 {
        // Patches smaller than a cell blend into the colour of the land.
        let own = max(textureSampleLevel(terrain_textures, tex_sampler, vec2<f32>(0.5), in.texture_index, 9.0).rgb, vec3<f32>(0.0));
        let clear = exp(-away * camera.haze.w);
        let lean = 0.95 * smoothstep(120.0, 600.0, away);
        // The light on the cell, read off what it did to its own colour. A
        // colour with next to none of one channel says little about that one.
        let lit = max(color - camera.haze.rgb * (1.0 - clear), vec3<f32>(0.0));
        let gray = vec3<f32>(0.2126, 0.7152, 0.0722);
        let level = dot(lit, gray) / max(dot(own, gray), 0.004);
        let light = (lit + 0.06 * level) / (own + 0.06);
        color = mix(color, in.soft * in.soft * light + camera.haze.rgb * (1.0 - clear), lean);
    }
    // The last tiles dissolve into the air instead of ending at an edge.
    return vec4<f32>(mix(color, camera.haze.rgb, smoothstep(horizon.reach.x * 0.7, horizon.reach.x, away)), 1.0);
}

fn outside_visibility(world:vec3<f32>, pixel:vec2<f32>) -> bool {
    let end=camera.axis_e.w;
    if end<=0.0 { return false; }
    // Fully remove outer geometry, rather than leaving a fog-coloured
    // polygon silhouette against a different part of the sky.
    let fade=smoothstep(end*0.85,end,distance(world,camera.eye_day.xyz));
    var pattern=array<f32,16>(0,8,2,10,12,4,14,6,3,11,1,9,15,7,13,5);
    let i=u32(pixel.x)%4u+(u32(pixel.y)%4u)*4u;
    return fade>(pattern[i]+0.5)/16.0;
}

// Ground fog pooling in valleys: terrain well below the camera fades into
// the haze, strongest at dawn and dusk, light at noon; nothing near the eye.
// Local Y is up around the camera, and the sun direction is local too.
fn valley_fog(world: vec3<f32>) -> f32 {
    let dist = distance(world, camera.eye_day.xyz);
    let below = camera.eye_day.y - world.y;
    let low = smoothstep(3.0, 28.0, below);
    let dawn = 1.0 - smoothstep(0.08, 0.5, camera.sun_dir.y);
    let strength = mix(0.10, 0.42, dawn) * (0.45 + 0.55 * camera.eye_day.w);
    return low * strength * smoothstep(12.0, 90.0, dist);
}

// Translucent pass: slow drifting surface, opacity from the material table.
@fragment
fn fs_liquid(in: VertexOutput) -> @location(0) vec4<f32> {
    // Looking from inside water: attenuation is already applied by the
    // underwater camera haze. Do not lay a second opaque blue film over it.
    if water_planes.z > 0.5 || outside_visibility(in.world_pos,in.position.xy) { discard; }
    var drifted = in;
    let t = camera.sun_tint.w;
    drifted.uv += vec2<f32>(t * 0.05, sin(t * 0.25) * 0.08);
    let dims = vec2<i32>(textureDimensions(opaque_depth));
    let pixel = clamp(vec2<i32>(in.position.xy), vec2<i32>(0), dims - vec2<i32>(1));
    let bed_z = textureLoad(opaque_depth, pixel, 0);
    // Both depths are in view metres; correct the optical path at grazing
    // angles to estimate vertical thickness near the shore.
    let path = max(0.0, depth_metres(bed_z) - depth_metres(in.position.z));
    let view = normalize(camera.eye_day.xyz - in.world_pos);
    let normal = normalize(in.normal);
    // The horizon's sea lies level with this one: no bed there, just deep.
    let thickness = select(min(path * max(abs(dot(view, normal)), 0.08), 40.0), 40.0, bed_z >= 0.5);
    let material = materials.values[in.texture_index];
    // Opaque/emissive liquids (lava, tar) retain their authored appearance.
    let watery = material.y < 0.1 && material.w < 0.85;
    let base = shade(drifted, in.uv).rgb;
    if !watery { return vec4(base, material.w); }
    // Clear sea water: ~0.12 per metre, so a 3 m reef stays readable and only
    // depths past ~15 m close to the deep tint.
    let absorption = 1.0 - exp(-thickness * 0.12);
    // Small waves tilt the mirror: three trains in planet coordinates.
    let planet = to_planet(in.world_pos) + camera.origin_mod.xyz;
    let from_eye = in.world_pos - camera.eye_day.xyz;
    var tilt = vec3<f32>(0.0);
    if normal.y > 0.5 {
        let k1 = vec3(1.9, -1.1, 1.4); let k2 = vec3(-2.7, 1.6, 2.2); let k3 = vec3(4.6, 3.9, -4.1);
        let g = k1 * cos(dot(planet, k1) + t * 1.3) * 0.022 + k2 * cos(dot(planet, k2) - t * 1.7) * 0.014
            + k3 * cos(dot(planet, k3) + t * 2.9) * 0.006;
        // Far waves are smaller than a pixel: they would only sparkle.
        tilt = vec3(dot(g, camera.axis_e.xyz), 0.0, dot(g, camera.axis_n.xyz)) / (1.0 + length(from_eye) * 0.03);
    }
    let facet = normalize(normal + tilt);
    let fresnel = 0.02 + 0.98 * pow(1.0 - abs(dot(view, facet)), 5.0);
    let mirrored = reflect(-view, facet);
    // Horizon haze below, open sky above.
    var reflected = mix(camera.haze.rgb, camera.sky_light.rgb * 0.75, smoothstep(0.05, 0.7, mirrored.y)) * (0.6 + camera.eye_day.w * 0.4);
    let cloud = cloud_cover(in.world_pos, mirrored) * smoothstep(0.03, 0.25, mirrored.y);
    reflected = mix(reflected, vec3(0.86, 0.88, 0.92) * camera.eye_day.w, cloud * 0.7);
    // The bed, bent by the waves; less where the bent ray would leave the
    // water, so the bank does not smear into it.
    let size = vec2<f32>(dims);
    let bend = tilt.xz * min(thickness, 3.0) * 0.6 / (1.0 + length(from_eye) * 0.12);
    let straight = in.position.xy / size;
    var seen = straight + bend;
    let bent_z = textureLoad(opaque_depth, clamp(vec2<i32>(seen * size), vec2<i32>(0), dims - vec2<i32>(1)), 0);
    let under = depth_metres(bent_z) - depth_metres(in.position.z);
    seen = straight + bend * smoothstep(0.1, 1.6, under);
    // Beer-Lambert: each colour fades at its own rate, the liquid's own last.
    let own = base / max(max(base.r, max(base.g, base.b)), 0.001);
    let bed_light = textureSampleLevel(behind, behind_sampler, seen, 0.0).rgb * exp(-thickness * (vec3(0.05) + (1.0 - own) * 0.32));
    var color = bed_light * (1.0 - absorption * 0.35) + base * vec3(0.62, 0.86, 0.92) * absorption;
    // Shoreline contact foam, only on upward-facing water surfaces. Animated
    // in planet coordinates so origin rebases do not move the pattern.
    let ripple = sin(dot(planet, vec3(1.7, 0.8, 1.1)) + t * 1.8)
        * cos(dot(planet, vec3(-0.9, 1.3, 0.7)) - t * 1.2);
    // Broken into the 1/16 m grain of the blocks: a smooth band looked like
    // paint against a vertical bank.
    let grain = fract(sin(dot(floor(in.uv * 16.0), vec2(12.9898, 78.233))) * 43758.547);
    // f32 leaves the grain in steps of 1/256, so one in 256 is exactly zero:
    // without the margin deep water had a speck on every block.
    let foam = step(grain + 0.005, (1.0 - smoothstep(0.02, 0.28, thickness)) * smoothstep(-0.3, 0.55, ripple) * 0.8)
        * step(0.5, normal.y)
        * step(in.position.z + 0.000001, bed_z);
    // Caustics on the bed, seen through the water: the bed lies on the same
    // eye ray.
    let bed = camera.eye_day.xyz + from_eye * depth_metres(bed_z) / max(depth_metres(in.position.z), 0.01);
    let near = 1.0 - smoothstep(25.0, 60.0, length(from_eye));
    if near > 0.0 && normal.y > 0.5 && thickness < 12.0 {
        let c = to_planet(bed) + camera.origin_mod.xyz;
        let warp = sin(dot(c, vec3(1.3, -0.9, 1.1)) + t * 0.9);
        let web = sin(dot(c, vec3(2.3, 1.7, -1.9)) + warp * 1.6 + t * 1.3)
            + sin(dot(c, vec3(-1.8, 2.4, 2.1)) - warp * 1.4 - t * 1.1);
        let lines = pow(1.0 - min(abs(web), 1.0), 4.0);
        let sunlit = camera.sun_tint.rgb * camera.sun_dir.w * sun_visibility(bed, normal) * cloud_light(bed);
        color += lines * near * smoothstep(0.1, 0.6, thickness) * exp(-thickness * 0.35) * 0.22 * sunlit;
    }
    color = mix(color, reflected, fresnel * 0.85);
    let gleam = max(dot(mirrored, normalize(camera.sun_dir.xyz)), 0.0);
    let glint = (pow(gleam, 260.0) * 4.0 + pow(gleam, 36.0) * 0.10) * step(0.5, normal.y);
    if glint > 0.002 {
        color += camera.sun_tint.rgb * camera.sun_dir.w * glint * sun_visibility(in.world_pos, normal) * cloud_light(in.world_pos);
    }
    color = mix(color, vec3(0.75, 0.82, 0.80) * (0.25 + camera.eye_day.w * 0.75), foam * 0.6);
    color = mix(color, camera.haze.rgb, valley_fog(in.world_pos));
    return vec4(color, 1.0);
}

/// Several taps along the stretched axis: ground seen at a grazing angle keeps
/// its texels instead of melting into one smooth sheet.
fn crisp(uv: vec2<f32>, layer: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let wide = dot(dx, dx) > dot(dy, dy);
    let major = select(dy, dx, wide);
    let minor = select(dx, dy, wide);
    let taps = i32(clamp(ceil(length(major) / max(length(minor), 1e-6)), 1.0, 5.0));
    let part = major / f32(taps);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < taps; i++) {
        sum += textureSampleGrad(terrain_textures, tex_sampler, uv + part * (f32(i) + 0.5 - f32(taps) * 0.5), layer, part, minor);
    }
    return sum / f32(taps);
}

/// Height of a blade in the turf texture: how bright it is next to the mean.
/// Petals are far brighter than any blade and stay at mid height, unstretched.
fn blade(uv: vec2<f32>, layer: u32, mean: f32) -> f32 {
    let c = textureSampleLevel(terrain_textures, tex_sampler, uv, layer, 0.0).rgb;
    let h = dot(c, vec3(0.33)) / mean * 0.5;
    return mix(clamp(h, 0.0, 1.0), 0.5, smoothstep(1.0, 1.3, h));
}

fn shade(in: VertexOutput, grid_uv: vec2<f32>) -> vec4<f32> {
    let face_normal = normalize(in.normal);
    var normal = face_normal;
    // UVs hold global cubesphere cells, so each block hashes on its own.
    let h = hash_cell(vec3<f32>(floor(grid_uv), 0.0));

    // Rotate/mirror inside the block. Faces facing the sky get any of 4
    // rotations; walls only mirror so layered strata stay horizontal.
    let block = floor(in.uv);
    var local_uv = in.uv - block;
    var dx = dpdx(in.uv);
    var dy = dpdy(in.uv);
    if abs(normal.y) > 0.7 {
        let r = h & 3u;
        if r == 1u {
            local_uv = vec2<f32>(local_uv.y, 1.0 - local_uv.x);
            dx = vec2<f32>(dx.y, -dx.x);
            dy = vec2<f32>(dy.y, -dy.x);
        } else if r == 2u {
            local_uv = vec2<f32>(1.0) - local_uv;
            dx = -dx;
            dy = -dy;
        } else if r == 3u {
            local_uv = vec2<f32>(1.0 - local_uv.y, local_uv.x);
            dx = vec2<f32>(-dx.y, dx.x);
            dy = vec2<f32>(-dy.y, dy.x);
        }
    } else if (h & 1u) == 1u {
        local_uv.x = 1.0 - local_uv.x;
        dx.x = -dx.x;
        dy.x = -dy.x;
    }
    let material = materials.values[in.texture_index];
    // Material w: 2 = turf, 3 = soil, sand or snow, -2 = leaves. They drink the
    // rain; everything else keeps a film of water.
    let turf = material.w > 1.5 && material.w < 2.5;
    let soaks = abs(material.w) > 1.5;
    let eye_distance = distance(in.world_pos, camera.eye_day.xyz);
    let view_dir = normalize(camera.eye_day.xyz-in.world_pos);
    // Derivatives recover the tangent frame after tile rotations and mirrors.
    let dp1 = dpdx(in.world_pos); let dp2 = dpdy(in.world_pos);
    let p2 = cross(dp2,face_normal); let p1 = cross(face_normal,dp1);
    let tangent = p2*dx.x+p1*dy.x; let bitangent = p2*dx.y+p1*dy.y;
    let scale = inverseSqrt(max(max(dot(tangent,tangent),dot(bitangent,bitangent)),1e-10));
    // Turf has depth: walk the eye ray down between the blades.
    var roots = 1.0;
    let relief = 1.0 - smoothstep(9.0, 17.0, eye_distance);
    if turf && face_normal.y > 0.7 && relief > 0.0 {
        let mean = max(dot(textureSampleLevel(terrain_textures, tex_sampler, vec2(0.5), in.texture_index, 5.0).rgb, vec3(0.33)), 0.01);
        let slope = vec2(dot(view_dir, tangent), dot(view_dir, bitangent)) * scale / max(dot(view_dir, face_normal), 0.4);
        let stride = -slope * 0.05 * relief / 7.0;
        var height = 0.0;
        for (var i = 0; i < 7; i++) {
            height = blade(block + local_uv, in.texture_index, mean);
            if height >= 1.0 - f32(i) / 7.0 { break; }
            local_uv += stride;
        }
        roots = mix(1.0, 0.58 + 0.62 * height, relief);
    }
    var tex_color: vec4<f32>;
    if material.w > -1.5 && eye_distance < 110.0 {
        tex_color = crisp(block + local_uv, in.texture_index, dx, dy);
    } else {
        tex_color = textureSampleGrad(terrain_textures, tex_sampler, block + local_uv, in.texture_index, dx, dy);
    }
    // Broad patches in the planet's accent hue break up worlds of one brown.
    // Only dull ground changes: grass, ores and bright blocks keep their own.
    let accent = camera.axis_n.w;
    if accent > 0.0 {
        // Whole waves per 4096 m, so the wrap of `origin_mod` leaves no seam.
        let at = (to_planet(in.world_pos) + camera.origin_mod.xyz) * 0.00153398;
        let broad = sin(dot(at, vec3(46.0, 35.0, 57.0))) * sin(dot(at, vec3(-28.0, 59.0, 24.0)))
            + 0.35 * sin(dot(at, vec3(131.0, -97.0, 113.0)));
        let hue = clamp(abs(fract(accent + vec3(0.0, 2.0 / 3.0, 1.0 / 3.0)) * 6.0 - 3.0) - 1.0, vec3(0.0), vec3(1.0));
        let soft = mix(vec3(1.0), hue, 0.6);
        let weights = vec3(0.2126, 0.7152, 0.0722);
        let spread = max(tex_color.r, max(tex_color.g, tex_color.b)) - min(tex_color.r, min(tex_color.g, tex_color.b));
        let amount = 0.34 * smoothstep(0.15, 0.6, broad) * (1.0 - smoothstep(0.12, 0.35, spread));
        tex_color = vec4(mix(tex_color.rgb, soft * dot(tex_color.rgb, weights) / dot(soft, weights), amount), tex_color.a);
    }
    var tint = 0.92 + f32((h >> 8u) & 255u) / 255.0 * 0.14;
    // Low-frequency patches (~8 m) break the repeated-block carpet.
    let patch_h = hash_cell(vec3<f32>(floor(grid_uv / 8.0), 7.0));
    tint *= 0.95 + f32((patch_h >> 4u) & 255u) / 255.0 * 0.10;
    // Below a pixel the same chequer only sparkles.
    tint = mix(tint, 0.99, smoothstep(80.0, 300.0, eye_distance));

    // Normal mapping without increasing the voxel vertex stride.
    let surface = textureSampleGrad(surface_normals, tex_sampler, block+local_uv,in.texture_index,dx,dy);
    let detail_fade = 1.0-smoothstep(35.0,120.0,eye_distance);
    let bump = vec3((surface.xy*2.0-1.0)*material.z*detail_fade,max(surface.z*2.0-1.0,0.1));
    normal = normalize(tangent*scale*bump.x+bitangent*scale*bump.y+face_normal*bump.z);
    let light_dir = normalize(camera.sun_dir.xyz);
    let halfway = normalize(light_dir+view_dir);
    var nl = max(dot(normal,light_dir),0.0); let nv = max(dot(normal,view_dir),0.02);
    let nh = max(dot(normal,halfway),0.0); let vh = max(dot(view_dir,halfway),0.0);
    // Rain wets what the sky reaches: darker, smoother, glossier, mostly on
    // upward faces. `origin_mod.w` carries the wetness (0 dry .. 1 soaked).
    let wet = camera.origin_mod.w * smoothstep(0.3, 0.8, pow(1.0-in.light.x,1.3))
        * (0.5 + 0.5 * max(face_normal.y, 0.0));
    // Grass and soil only darken: no polished sheet of water on them.
    let film = select(wet, 0.0, soaks);
    let rough = mix(clamp(surface.a,0.14,1.0), 0.24, film * 0.8); let a2 = pow(rough,4.0);
    let denom = nh*nh*(a2-1.0)+1.0;
    let distribution = a2/(3.14159265*denom*denom);
    let k = (rough+1.0)*(rough+1.0)/8.0;
    let geometry = nv/(nv*(1.0-k)+k)*nl/(nl*(1.0-k)+k);
    // Negative metallic = ore layer: the polished (low-roughness) texels are
    // the vein; only they are metallic and self-lit, the host rock is not.
    let ore = material.x < 0.0;
    let vein = select(1.0, 1.0 - smoothstep(0.42, 0.55, rough), ore);
    let metallic = select(abs(material.x) * vein, 0.0, soaks);
    let f0 = mix(vec3(0.04),tex_color.rgb,metallic);
    let fresnel = f0+(vec3(1.0)-f0)*pow(1.0-vh,5.0);
    let specular = distribution*geometry*fresnel/max(4.0*nv*nl,0.01);
    let ambient = camera.sky_light.rgb*mix(0.55,1.0,face_normal.y*0.5+0.5);
    // Geometric face normal, not the normal-map perturbation. Local Y is
    // radial up, including the +X planetary spawn.
    var face_shade = select(mix(0.8,1.0,face_normal.y),mix(0.8,0.5,-face_normal.y),face_normal.y < 0.0);
    // Sky occlusion is soft: a face under a canopy still receives diffuse
    // skylight. Without this floor, dense forests render as black silhouettes
    // at noon and the terrain reads as missing geometry.
    let sky_reach = pow(1.0-in.light.x,1.3);
    let glow = pow(in.light.y,1.5);
    // Cast shadows from the sun map; geometric normal for the offset so a
    // bumped texel cannot self-shadow its own face.
    let clear_sky = cloud_light(in.world_pos);
    let sun_seen = sun_visibility(in.world_pos, face_normal) * clear_sky;
    // Distant open-sky staircases: 1 m risers alternate bright tops and dark
    // walls into horizontal stripes. Fade wall shading toward the slope's
    // average with distance (cave walls keep their contrast).
    let step_fade = smoothstep(0.0, 30.0, distance(in.world_pos, camera.eye_day.xyz)) * sky_reach * step(abs(face_normal.y), 0.5);
    face_shade = mix(face_shade, 0.97, step_fade);
    nl = mix(nl, max(dot(normalize(mix(normal, vec3(0.0,1.0,0.0), 0.85)), light_dir), 0.0), step_fade);
    // Ambient floor fades out where no sky reaches: caves go truly dark
    // (forest canopy keeps most of it) instead of a flat grey veil.
    let ambient_floor = 0.05 + 0.25 * smoothstep(0.0, 0.25, sky_reach);
    var color = tex_color.rgb*tint*(ambient*(ambient_floor+sky_reach*0.70)+camera.sun_tint.rgb*nl*camera.sun_dir.w*0.85*sky_reach*sun_seen)*in.ao_light*face_shade*roots;
    // Suit lamp: warm point light at the eye, only where the sky is hidden.
    let to_eye = camera.eye_day.xyz - in.world_pos;
    let drone = camera.axis_u.w;
    let lamp = (1.0 - sky_reach) * exp(-length(to_eye) * (0.11 - 0.06 * drone)) * max(dot(face_normal, normalize(to_eye)), 0.0) * (0.85 + 0.75 * drone);
    color += tex_color.rgb*tint*lamp*vec3(1.0, 0.9, 0.76)*in.ao_light;
    let to_lamp = camera.exo_lamp.xyz - in.world_pos;
    let reach = camera.exo_lamp.w / (1.0 + dot(to_lamp, to_lamp) * 0.10);
    color += tex_color.rgb*tint*camera.exo_tint.rgb*reach*(0.25+0.75*max(dot(face_normal, normalize(to_lamp + vec3(0.0, 0.001, 0.0))), 0.0))*(1.0 - camera.eye_day.w*sky_reach*0.75)*in.ao_light;
    for (var i = 0; i < 16; i += 2) {
        if camera.lights[i].w <= 0.0 { break; }
        let to = camera.lights[i].xyz - in.world_pos;
        let near = camera.lights[i].w / (1.0 + dot(to, to) * 0.12);
        color += tex_color.rgb*tint*camera.lights[i + 1].rgb*near*(0.3+0.7*max(dot(face_normal, normalize(to + vec3(0.0, 0.001, 0.0))), 0.0))*(1.0 - camera.eye_day.w*sky_reach*0.55)*in.ao_light;
    }
    // Ice: sunlight scatters inside and leaves blue on the shaded faces,
    // strongest when looking towards the sun.
    // Leaves: the same, but only against the sun, in their own colour warmed.
    if material.w < 0.0 {
        let leaf = material.w < -1.5;
        let through = pow(max(dot(-view_dir, light_dir), 0.0), 3.0);
        color += clear_sky*tex_color.rgb*select(vec3(0.45,0.80,1.0), vec3(1.10,1.15,0.55), leaf)*camera.sun_tint.rgb*camera.sun_dir.w*(1.0-nl)*(select(0.18, 0.0, leaf)+0.55*through)*sky_reach*in.ao_light;
    }
    color *= 1.0 - wet * select(0.22, 0.30, soaks);
    // Wet surfaces mirror the sky a little.
    color += camera.haze.rgb * film * 0.10 * pow(1.0 - max(dot(normal, view_dir), 0.0), 3.0);
    color += tex_color.rgb*tint*glow*in.hue*1.55*in.ao_light;
    // Bounce: sunlit ground throws warm light onto walls and overhangs.
    let bounce = camera.sun_tint.rgb*camera.sun_dir.w*0.16*(1.0-abs(face_normal.y))*sky_reach;
    color += tex_color.rgb*tint*bounce*in.ao_light;
    // Specular only where it belongs: metal/ore veins or wet surfaces.
    color += specular*clamp(metallic + film * 0.7, 0.0, 1.0)*camera.sun_tint.rgb*nl*camera.sun_dir.w*0.6*sky_reach*sun_seen;
    let peak = max(tex_color.r, max(tex_color.g, tex_color.b));
    let night_boost = 1.0 - camera.eye_day.w * 0.68;
    let bio = smoothstep(0.45, 0.82, peak) * step(1.15, material.y) * night_boost;
    let hot = max(bio, smoothstep(0.4,0.88,tex_color.r)*smoothstep(0.12,0.4,tex_color.r-tex_color.b));
    color += tex_color.rgb*min(material.y,0.85)*select(hot, vein, ore)*2.6;
    // Gentle vibrance: lift saturation where colour is muted, so grass, sand
    // and flowers read vivid without clipping already saturated texels.
    let luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    let chroma = max(color.r, max(color.g, color.b)) - min(color.r, min(color.g, color.b));
    color = max(mix(vec3(luma), color, 1.0 + 0.12 * (1.0 - smoothstep(0.0, 0.6, chroma))), vec3(0.0));

    // Aerial perspective: exponential haze toward the sky colour.
    let dist = distance(in.world_pos, camera.eye_day.xyz);
    let atmospheric_fog = 1.0 - exp(-dist * camera.haze.w);
    // A finite visibility curtain closes before the coarse outer LOD. Unlike
    // exponential weather haze it reaches complete opacity at the limit.
    let visibility_end = camera.axis_e.w;
    var distance_fog = 0.0;
    if visibility_end > 0.0 {
        distance_fog = smoothstep(visibility_end * 0.6, visibility_end, dist);
    }
    let fog = max(max(atmospheric_fog, distance_fog), valley_fog(in.world_pos));
    // Enclosed rock fogs toward darkness, not the sky colour.
    let fog_color = camera.haze.rgb * mix(0.06, 1.0, smoothstep(0.0, 0.3, sky_reach));
    color = mix(color, fog_color, fog);
    return vec4<f32>(color, tex_color.a);
}

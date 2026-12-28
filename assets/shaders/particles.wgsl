struct Particle { position: vec4<f32>, velocity: vec4<f32>, tint: vec4<f32> };
struct Params { mvp: mat4x4<f32>, right: vec4<f32>, up: vec4<f32>, gravity_dt: vec4<f32> };
@group(0) @binding(0) var<storage, read_write> particles: array<Particle>;
@group(0) @binding(1) var<uniform> params: Params;
@compute @workgroup_size(64)
fn simulate(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&particles) { return; }
    var p = particles[id.x];
    if p.position.w <= 0.0 { return; }
    p.position.w = max(0.0, p.position.w - params.gravity_dt.w);
    // Kinds 9-11 = living ambience: pollen drifts, leaves zigzag down,
    // embers rise flickering.
    if p.velocity.w > 8.5 {
        let k = p.velocity.w;
        let t = p.position.w;
        if k < 9.5 {
            p.velocity = vec4(vec3(sin(t*0.7+p.position.z)*0.22, sin(t*0.5+p.position.x)*0.07, cos(t*0.6+p.position.y)*0.22), k);
        } else if k < 10.5 {
            p.velocity = vec4(vec3(sin(t*2.6+p.position.z)*0.85, -0.6, cos(t*2.1+p.position.x)*0.45), k);
        } else {
            p.velocity = vec4(vec3(sin(t*3.1+p.position.x)*0.25, 0.85, cos(t*2.7+p.position.z)*0.25), k);
        }
    // Kinds 5-8 = weather: constant fall set at spawn; snow and dust sway.
    } else if p.velocity.w > 4.5 {
        if p.velocity.w > 6.5 {
            let t = p.position.w * 1.9 + p.position.x * 0.3;
            p.position = vec4(p.position.xyz + vec3(sin(t), 0.0, cos(t * 0.8)) * 0.6 * params.gravity_dt.w, p.position.w);
        }
    } else if p.velocity.w > 3.5 {
        // Kind 4 = firefly: hovers on erratic curves, never rises like a plume.
        let t = p.position.w;
        let wander = vec3(sin(t*1.7+p.position.x),sin(t*1.1+p.position.y)*0.5,cos(t*1.3+p.position.z));
        p.velocity = vec4(wander*0.35,p.velocity.w);
    } else if p.velocity.w > 2.5 {
        p.velocity = vec4(p.velocity.x, 0.55, p.velocity.z, p.velocity.w);
    } else if p.velocity.w < 0.5 {
        p.velocity = vec4<f32>(p.velocity.xyz + params.gravity_dt.xyz * params.gravity_dt.w, p.velocity.w);
    } else {
        let drift = vec3(sin(p.position.z*0.7+p.position.w),cos(p.position.x*0.5+p.position.w)*0.3,cos(p.position.y+p.position.w));
        p.velocity = vec4(mix(p.velocity.xyz,drift*0.08,min(params.gravity_dt.w,1.0)),p.velocity.w);
    }
    p.position = vec4<f32>(p.position.xyz + p.velocity.xyz * params.gravity_dt.w, p.position.w);
    particles[id.x] = p;
}
// Separate read-only binding declaration for the rendering pipeline.
@group(1) @binding(0) var<storage, read> visible: array<Particle>;
struct Output { @builtin(position) clip: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) life: f32, @location(2) @interpolate(flat) kind: f32, @location(3) @interpolate(flat) tint: vec3<f32> };
@vertex fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Output {
    var c: vec2<f32>;
    switch v {
        case 0u: { c = vec2<f32>(-1.0, -1.0); }
        case 1u: { c = vec2<f32>( 1.0, -1.0); }
        case 2u: { c = vec2<f32>( 1.0,  1.0); }
        case 3u: { c = vec2<f32>(-1.0, -1.0); }
        case 4u: { c = vec2<f32>( 1.0,  1.0); }
        default: { c = vec2<f32>(-1.0,  1.0); }
    }
    let p = visible[i];
    var out: Output;
    var size = select(select(0.05,0.025,p.velocity.w>0.5),0.2+(2.4-p.position.w)*0.22,p.velocity.w>2.5);
    // Breath leaves the mouth a hand wide; steam of a spring is metres wide.
    if p.velocity.w > 3.1 { size = 0.03+max(1.2-p.position.w,0.0)*0.07; }
    if p.velocity.w > 3.5 { size = 0.045; }
    var offset = (params.right.xyz*c.x + params.up.xyz*c.y)*size;
    if p.velocity.w > 9.5 && p.velocity.w < 10.5 {
        // Leaf: spins and flips (one axis squashes) as it flutters down.
        let a = p.position.w * 3.1;
        let flip = 0.25 + 0.75 * abs(sin(p.position.w * 1.7));
        let r = vec2(c.x*cos(a) - c.y*sin(a), c.x*sin(a) + c.y*cos(a));
        offset = (params.right.xyz*r.x*flip + params.up.xyz*r.y)*0.075;
    } else if p.velocity.w > 11.5 {
        // The trail thins out as it cools.
        offset = (params.right.xyz*c.x + params.up.xyz*c.y)*(0.8+4.2*clamp(p.position.w,0.0,1.4));
    } else if p.velocity.w > 8.5 {
        offset = (params.right.xyz*c.x + params.up.xyz*c.y)*select(0.022, 0.03, p.velocity.w > 10.5);
    } else if p.velocity.w > 4.5 && p.velocity.w < 6.5 {
        // Rain streak: thin across, stretched along the fall direction.
        let fall = normalize(p.velocity.xyz);
        offset = params.right.xyz*c.x*0.011 + fall*c.y*0.34;
    } else if p.velocity.w > 7.5 {
        offset = (params.right.xyz*c.x + params.up.xyz*c.y)*0.02;
    } else if p.velocity.w > 6.5 {
        offset = (params.right.xyz*c.x + params.up.xyz*c.y)*0.035;
    }
    out.clip = params.mvp * vec4(p.position.xyz + offset, 1.);
    out.uv = c*0.5+0.5;
    out.life = clamp(p.position.w,0.,1.);
    if p.velocity.w > 0.5 && p.velocity.w < 4.5 { out.life *= 1.0-smoothstep(6.0,7.0,p.position.w); }
    // Fireflies need the raw clock to blink; the branch below fades them.
    if p.velocity.w > 3.5 { out.life = p.position.w; }
    // params.right.w is the scene brightness, so fragments do not glow at night.
    // Fireflies carry their own light, so darkness must not dim them.
    // Only fireflies (kind 4) carry their own light; weather is lit by the scene.
    let self_lit = (p.velocity.w > 3.5 && p.velocity.w < 4.5) || p.velocity.w > 10.5 || p.tint.w > 1.5;
    out.tint = select(p.tint.rgb * params.right.w, p.tint.rgb, self_lit);
    out.kind = p.velocity.w;
    return out;
}
@fragment fn fs(input: Output) -> @location(0) vec4<f32> {
    if input.kind > 8.5 {
        // `life` is the raw remaining time here (kinds > 3.5 keep the clock).
        let fade = min(input.life, 1.0);
        let d = input.uv * 2.0 - 1.0;
        if input.kind < 9.5 {
            let glow = max(0.0, 1.0 - length(d));
            return vec4(input.tint, glow * glow * fade * 0.55);
        }
        if input.kind < 10.5 {
            // A small diamond leaf with a darker midrib.
            if abs(d.x) + abs(d.y) > 1.0 { discard; }
            let rib = select(1.0, 0.72, abs(d.x - d.y) < 0.12);
            return vec4(input.tint * rib, fade);
        }
        let glow = max(0.0, 1.0 - length(d));
        if input.kind > 11.5 {
            let heat = clamp(input.life,0.0,1.0);
            let core = smoothstep(0.55,0.9,glow)*heat;
            return vec4(mix(input.tint*vec3(1.6,heat*1.6,heat*1.6),vec3(4.0,3.4,2.4),core),min(glow*glow*heat*1.8,1.0));
        }
        let flicker = 0.6 + 0.4 * sin(input.life * 23.0);
        return vec4(input.tint * 1.6, glow * glow * fade * flicker);
    }
    if input.kind > 4.5 {
        let fade = min(input.life * 3.0, 1.0);
        if input.kind < 6.5 {
            // Rain: soft across the streak, brightest in the middle.
            let across = 1.0 - abs(input.uv.x * 2.0 - 1.0);
            let along = 1.0 - abs(input.uv.y * 2.0 - 1.0);
            return vec4(input.tint, across * sqrt(along) * fade * 0.55);
        }
        let glow = max(0.0, 1.0 - length(input.uv * 2.0 - 1.0));
        let alpha = select(0.85, 0.35, input.kind > 7.5);
        return vec4(input.tint, smoothstep(0.0, 0.5, glow) * fade * alpha);
    }
    if input.kind > 3.5 {
        // Soft blink of 2 to 4 s, each insect out of phase with the rest.
        let glow = max(0.0,1.0-length(input.uv*2.0-1.0));
        let blink = pow(max(sin(input.life*5.0),0.0),3.0);
        let fade = smoothstep(0.0,0.8,input.life)*(1.0-smoothstep(6.2,7.0,input.life));
        return vec4(input.tint,glow*glow*blink*fade*0.9);
    }
    if input.kind > 2.5 {
        let glow = max(0.0,1.0-length(input.uv*2.0-1.0));
        return vec4(input.tint,glow*glow*min(input.life*2.0,1.0)*0.18);
    }
    if input.kind > 0.5 {
        let glow = max(0.0,1.0-length(input.uv*2.0-1.0));
        let tint = select(vec3(0.65,0.85,0.50),vec3(0.65,0.55,0.95),input.kind>1.5);
        return vec4(tint,glow*glow*input.life*0.45);
    }
    // A solid chip of the broken block that fades only at the very end.
    return vec4(input.tint, min(input.life*5.0,1.0));
}

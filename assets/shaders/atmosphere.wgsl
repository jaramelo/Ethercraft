// Planetary atmosphere with a shared moving sun, seeded stars and twilight.
// Eight view samples with an analytic light-column approximation replace the
// old 16x8 nested march. Star coordinates are in planet axes, not screen space.
struct Atmosphere {
    inverse_vp: mat4x4<f32>,
    center_radius: vec4<f32>, eye_outer: vec4<f32>, sun_power: vec4<f32>,
    rayleigh_height: vec4<f32>, mie_height: vec4<f32>,
    zenith_day: vec4<f32>, horizon_pressure: vec4<f32>, night_seed: vec4<f32>,
    axis_e: vec4<f32>, axis_u: vec4<f32>, axis_n: vec4<f32>,
    solar: vec4<f32>, // elevation, time, weather opacity, space flag
    stellar: vec4<f32>,
    // v10: companion suns (dir+brightness, tint), comet head/tail, misc.
    sun_b: vec4<f32>, tint_b: vec4<f32>, sun_c: vec4<f32>, tint_c: vec4<f32>,
    comet_head: vec4<f32>, comet_tail: vec4<f32>, extra: vec4<f32>,
    ring_normal: vec4<f32>, ring_span: vec4<f32>,
    moon: vec4<f32>, // direction, apparent radius (0: none)
};
@group(0) @binding(0) var<uniform> air: Atmosphere;
fn sphere(p: vec3<f32>, d: vec3<f32>, r: f32) -> vec2<f32> {
    let b = dot(p,d); let disc = b*b-dot(p,p)+r*r;
    if disc < 0.0 { return vec2(1e20,-1e20); }
    return vec2(-b-sqrt(disc),-b+sqrt(disc));
}
fn density(p: vec3<f32>) -> vec2<f32> {
    let h = max(length(p)-air.center_radius.w,0.0);
    return exp(-vec2(h)/vec2(air.rayleigh_height.w,air.mie_height.w));
}
fn hash(p: vec3<f32>) -> f32 {
    let q = fract(p*0.1031 + air.night_seed.w*0.00017);
    let r = q+dot(q,q.yzx+33.33);
    return fract((r.x+r.y)*r.z);
}
fn starfield(direction: vec3<f32>) -> vec3<f32> {
    let d = air.axis_e.xyz*direction.x+air.axis_u.xyz*direction.y+air.axis_n.xyz*direction.z;
    let a = abs(d);
    var uv = d.xy/max(a.z,0.001); var face = select(0.0,1.0,d.z>0.0);
    if a.x >= a.y && a.x >= a.z { uv = d.yz/a.x; face = select(2.0,3.0,d.x>0.0); }
    else if a.y >= a.z { uv = d.xz/a.y; face = select(4.0,5.0,d.y>0.0); }
    let grid = (uv*0.5+0.5)*360.0;
    let cell = floor(grid); let h = hash(vec3(cell,face));
    let offset = vec2(hash(vec3(cell,face+9.0)),hash(vec3(cell,face+21.0)))*0.6+0.2;
    let radius = mix(0.08,0.27,h);
    let aa = max(length(fwidth(grid))*0.4,0.03);
    let disk = 1.0-smoothstep(max(radius-aa,0.0),radius+aa,length(fract(grid)-offset));
    let intensity = select(0.0,0.6+h*1.8,h>0.985);
    let tint = mix(vec3(0.56,0.72,1.0),vec3(1.0,0.78,0.52),hash(vec3(cell,face+17.0)));
    let twinkle = 0.94+0.06*sin(air.solar.y*0.6+h*100.0);
    let band = exp(-abs(dot(d,normalize(vec3(0.35,0.76,0.54))))*24.0);
    // A mottled galactic band and dark dust lanes, fixed in planet axes.
    let cloud = 0.55 + 0.22*sin(d.x*31.0+d.y*17.0)*sin(d.z*23.0-d.y*11.0)
        + 0.14*sin(d.x*83.0+d.z*41.0);
    let lane = smoothstep(0.0,0.20,abs(dot(d,normalize(vec3(0.35,0.76,0.54)))+0.025*sin(d.z*28.0)));
    let milky = vec3(0.035,0.031,0.047)*band*cloud*(0.25+0.75*lane);
    return tint*disk*intensity*twinkle+milky;
}
// Shooting star: in each 9 s window there is a ~45% chance of one streak of
// 0.8 s across the local sky, bright head and fading tail.
// Night aurora: folded curtains of green fading to violet with height. A
// per-planet hash stands in for magnetic field strength; weak worlds get none.
fn companion(direction: vec3<f32>, body: vec4<f32>, tint: vec3<f32>) -> vec3<f32> {
    if body.w <= 0.0 { return vec3(0.0); }
    let c = dot(direction, normalize(body.xyz));
    let disk = smoothstep(0.99996, 0.99999, c);
    let glow = pow(max(c, 0.0), 900.0) * 0.35;
    return tint * (disk * 2.5 + glow) * body.w;
}
// Planetary ring seen from the surface: ray/plane hit between the inner and
// outer radii (in planet radii), hidden behind the planet itself.
fn ring_band(origin: vec3<f32>, direction: vec3<f32>, sun: vec3<f32>, day: f32) -> vec4<f32> {
    let opacity = air.ring_normal.w;
    if opacity <= 0.0 { return vec4(0.0); }
    let n = normalize(air.ring_normal.xyz);
    let denom = dot(direction, n);
    if abs(denom) < 1e-5 { return vec4(0.0); }
    let t = -dot(origin, n) / denom;
    if t <= 0.0 { return vec4(0.0); }
    let r = length(origin + direction * t) / air.center_radius.w;
    if r < air.ring_span.x || r > air.ring_span.y { return vec4(0.0); }
    let planet = sphere(origin, direction, air.center_radius.w);
    if planet.x > 0.0 && planet.x < t { return vec4(0.0); }
    let k = (r - air.ring_span.x) / (air.ring_span.y - air.ring_span.x);
    let lanes = 0.65 + 0.35 * sin(r * 140.0) * sin(r * 37.0);
    let gap = smoothstep(0.02, 0.05, abs(k - 0.62));
    let alpha = opacity * lanes * gap * (1.0 - k * 0.4);
    let base = select(vec3(0.62, 0.5, 0.4), vec3(0.86, 0.84, 0.8), air.ring_span.z > 0.5);
    let lit = base * (0.08 + 0.92 * max(day, 0.0) + 0.25 * max(dot(sun, n) * sign(dot(origin, n)), 0.0));
    return vec4(lit, alpha);
}
fn comet(direction: vec3<f32>) -> vec3<f32> {
    let s = air.comet_head.w;
    if s <= 0.0 { return vec3(0.0); }
    let head = normalize(air.comet_head.xyz);
    let tail = normalize(air.comet_tail.xyz);
    let ab = tail * air.comet_tail.w;
    let ap = direction - head;
    let k = clamp(dot(ap, ab) / max(dot(ab, ab), 1e-7), 0.0, 1.0);
    let dist = length(ap - ab * k);
    let width = 0.0015 + 0.012 * k;
    let body = (1.0 - smoothstep(0.0, width, dist)) * (1.0 - k) * 0.9;
    let core = smoothstep(0.99997, 1.0, dot(direction, head)) * 2.0;
    return vec3(0.72, 0.86, 1.0) * (body + core) * s;
}
fn aurora(direction: vec3<f32>, up: vec3<f32>, t: f32) -> vec3<f32> {
    var strength = fract(sin(air.night_seed.w * 0.000123 + 1.7) * 43758.5453);
    if air.extra.x >= 0.0 { strength = 0.35 + air.extra.x * 0.65; }
    let v = dot(direction, up);
    if strength < 0.35 || v < 0.03 { return vec3(0.0); }
    let reference = select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(up.z) > 0.9);
    let right = normalize(cross(up, reference));
    let ahead = cross(right, up);
    let az = atan2(dot(direction, right), dot(direction, ahead));
    let wave = az * 3.0 + sin(az * 7.0 + t * 0.21) * 0.6 + sin(az * 13.0 - t * 0.13) * 0.25;
    let fold = 0.5 + 0.5 * sin(wave * 2.0 + t * 0.35);
    let rays = 0.6 + 0.4 * sin(az * 90.0 + sin(az * 11.0 + t * 0.5) * 4.0);
    let center = 0.32 + 0.08 * sin(az * 2.0 + t * 0.05);
    let band = exp(-pow((v - center) / 0.13, 2.0)) * smoothstep(0.03, 0.18, v);
    let tint = mix(vec3(0.15, 0.95, 0.45), vec3(0.55, 0.25, 0.9), smoothstep(center, center + 0.22, v));
    return tint * band * fold * fold * rays * (strength - 0.35) * 1.2;
}
fn meteor(direction: vec3<f32>, up: vec3<f32>, t: f32, period: f32) -> f32 {
    let slot = floor(t / period);
    let h1 = fract(sin(slot * 12.9898) * 43758.5453);
    let h2 = fract(sin(slot * 78.233) * 43758.5453);
    let h3 = fract(sin(slot * 39.425) * 43758.5453);
    let local = t - slot * period;
    let dur = 0.8;
    if h3 > 0.45 || local > dur { return 0.0; }
    let p = local / dur;
    let east = normalize(cross(up, select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(up.z) > 0.9)));
    let north = cross(east, up);
    let az = h1 * 6.2831853;
    let el = mix(0.35, 1.1, h2);
    let start = normalize(up * sin(el) + (east * cos(az) + north * sin(az)) * cos(el));
    let side = select(1.0, -1.0, h1 > 0.5);
    let heading = normalize(cross(start, up) * side - up * 0.35);
    let tail = start + heading * 0.20 * max(p - 0.35, 0.0);
    let head = start + heading * 0.20 * p;
    let ab = head - tail;
    let ap = direction - tail;
    let k = clamp(dot(ap, ab) / max(dot(ab, ab), 1e-7), 0.0, 1.0);
    let dist = length(ap - ab * k);
    let core = 1.0 - smoothstep(0.0, 0.0016, dist);
    return core * k * (1.0 - p * 0.7) * 2.2;
}
// The brightest moon: lit from the sun's side, dark in front of it.
fn moon_disc(direction: vec3<f32>, sun: vec3<f32>) -> vec4<f32> {
    let size = air.moon.w;
    if size <= 0.0 { return vec4(0.0); }
    let m = normalize(air.moon.xyz);
    let c = dot(direction, m);
    let sine = length(cross(direction, m));
    let aa = max(fwidth(sine), 0.0002);
    let cover = (1.0 - smoothstep(size - aa, size + aa, sine)) * step(0.0, c);
    if cover <= 0.0 { return vec4(0.0); }
    let across = (direction - m * c) / size;
    let n = normalize(across - m * sqrt(max(1.0 - dot(across, across), 0.0)));
    let lit = smoothstep(-0.05, 0.25, dot(n, sun));
    let cell = floor(n * 6.0);
    let seas = 0.78 + 0.22 * hash(cell + vec3(7.0));
    var face = vec3(0.86, 0.87, 0.84) * seas;
    if air.extra.w > 0.5 {
        // A gas giant: bands of cloud across it.
        let pole = normalize(cross(m, vec3(0.31, 0.92, 0.24)));
        let y = dot(n, pole) * 9.0 + 0.25 * sin(dot(n, cross(pole, m)) * 7.0);
        let band = 0.5 + 0.5 * sin(y) * cos(y * 0.37 + air.night_seed.w * 0.001);
        face = mix(vec3(0.74, 0.55, 0.40), vec3(0.93, 0.86, 0.74), band);
    }
    return vec4(face * lit, cover);
}
struct Output { @builtin(position) position: vec4<f32>, @location(0) clip: vec2<f32> };
@vertex fn vs(@builtin(vertex_index) id: u32) -> Output {
    var p = vec2(-1.0,-1.0);
    if id == 1u { p=vec2(3.0,-1.0); } if id == 2u { p=vec2(-1.0,3.0); }
    var out: Output; out.position=vec4(p,1.0,1.0); out.clip=p; return out;
}
@fragment fn fs(input: Output) -> @location(0) vec4<f32> {
    // `inverse_vp` is rotation-only (camera at 0): subtracting a large eye
    // position in f32 smeared the stars into streaks far from the origin.
    let far = air.inverse_vp*vec4(input.clip,0.99,1.0);
    let direction = normalize(far.xyz/far.w);
    let origin = air.eye_outer.xyz-air.center_radius.xyz;
    let sun = normalize(air.sun_power.xyz);
    let mu = dot(direction,sun);
    var stars = starfield(direction);
    let space = air.solar.w>0.5;
    let pressure = air.horizon_pressure.w;
    let day = air.zenith_day.w;
    let up = normalize(origin);
    let elevation = air.solar.x;
    let vertical = dot(direction,up);
    let dusk = exp(-elevation*elevation/0.025);
    let sun_tint = air.stellar.rgb;
    let sun_reference = select(vec3(0.0,1.0,0.0),vec3(1.0,0.0,0.0),abs(sun.y)>0.95);
    let sun_right = normalize(cross(sun_reference,sun));
    let sun_up = cross(sun,sun_right);
    let sun_uv = vec2(dot(direction,sun_right),dot(direction,sun_up));
    let edge = max(abs(sun_uv.x),abs(sun_uv.y));
    let aa = max(fwidth(edge),0.00001);
    let moon = moon_disc(direction, sun);
    let sun_disk = (1.0-moon.a)*(1.0-smoothstep(0.004-aa,0.004+aa,edge))*step(0.0,mu)*sun_tint*3.0;
    let suns = companion(direction, air.sun_b, air.tint_b.rgb) + companion(direction, air.sun_c, air.tint_c.rgb);
    let ring = ring_band(origin, direction, sun, max(day, 0.15));
    // Nothing shines through its dark side.
    stars *= 1.0-moon.a;
    if space || pressure < 0.002 { return vec4(mix(stars+sun_disk+suns+comet(direction)+moon.rgb*moon.a, ring.rgb, ring.a),1.0); }
    let covered = smoothstep(0.6, 0.92, air.extra.y);
    let night_visibility = max(1.0-smoothstep(-0.12,0.04,elevation), covered)*(1.0-air.solar.z*0.85);
    let airless = 1.0-smoothstep(0.002,0.03,pressure);
    let star_visibility = max(night_visibility,airless)*smoothstep(-0.03,0.12,vertical);
    let horizon_weight = pow(1.0-max(vertical,0.0),3.0);
    let sky_gradient = mix(air.zenith_day.rgb,air.horizon_pressure.rgb,horizon_weight);
    var color = sky_gradient*(sqrt(day)*0.65+dusk*0.075)*min(pressure*2.0,1.0);
    color += air.night_seed.rgb+stars*star_visibility;
    var streaks = meteor(direction, up, air.solar.y, 9.0);
    if air.extra.z > 0.5 {
        for (var i = 0; i < 5; i++) {
            let k = f32(i);
            streaks += meteor(direction, up, air.solar.y + 100.0 + k * 37.3, 1.3 + k * 0.37);
        }
    }
    color += vec3(0.88, 0.94, 1.0) * streaks * star_visibility;
    color += aurora(direction, up, air.solar.y) * night_visibility * min(pressure * 4.0, 1.0) * 0.6;
    color += vec3(0.58,0.13,0.025)*dusk*pow(max(mu,0.0),6.0)*exp(-abs(vertical)*5.0)*min(pressure,1.0);
    let segment = sphere(origin,direction,air.eye_outer.w);
    let start = max(segment.x,0.0); var end = segment.y;
    let ground = sphere(origin,direction,air.center_radius.w);
    if ground.x>0.0 { end=min(end,ground.x); }
    if end>start && pressure>0.01 {
        let step = (end-start)/8.0;
        var optical = vec2(0.0); var scatter = vec3(0.0);
        for (var i=0;i<8;i++) {
            let point = origin+direction*(start+(f32(i)+0.5)*step);
            let local = density(point)*step;
            optical += local*0.5;
            if sphere(point,sun,air.center_radius.w).x<=0.0 {
                let cos_sun = dot(normalize(point),sun);
                let light_depth = density(point)*vec2(air.rayleigh_height.w,air.mie_height.w)/max(cos_sun,0.09);
                let depth = optical+light_depth;
                let extinction = air.rayleigh_height.xyz*depth.x+air.mie_height.xyz*depth.y;
                let phase_r = 0.0596831*(1.0+mu*mu);
                let phase_m = 0.0187/pow(max(1.5776-1.52*mu,0.05),1.5);
                scatter += exp(-extinction)*(local.x*air.rayleigh_height.xyz*phase_r+local.y*air.mie_height.xyz*phase_m);
            }
            optical += local*0.5;
        }
        color += (vec3(1.0)-exp(-scatter*air.sun_power.w))*sun_tint;
    }
    color += sun_disk*smoothstep(-0.02,0.02,vertical)*(0.35+0.65*day);
    color += (suns*(0.35+0.65*day)+comet(direction)*star_visibility)*smoothstep(-0.02,0.02,vertical);
    if air.extra.y > 0.0 && air.moon.w > 0.0 {
        // The air in front of the disc lies in its shadow, and at totality
        // the crown of the sun stands round it.
        color *= 1.0 - 0.88*moon.a*smoothstep(0.0,0.45,air.extra.y);
        let m = normalize(air.moon.xyz);
        let past = acos(clamp(dot(direction,m),-1.0,1.0)) - air.moon.w;
        let crown = exp(-max(past,0.0)/(air.moon.w*0.22))*(1.0-moon.a);
        color += sun_tint*crown*covered*0.55*smoothstep(-0.02,0.02,vertical);
    }
    // By day the lit part shows through the blue.
    let faint = mix(1.0, 0.35, clamp(day * 2.0, 0.0, 1.0));
    color += moon.rgb * faint * moon.a * smoothstep(-0.02, 0.02, vertical);
    let weather_color = mix(air.horizon_pressure.rgb,vec3(0.25),0.5)*(day*0.35+0.008);
    color = mix(color, ring.rgb, ring.a * smoothstep(-0.02, 0.06, vertical));
    color = mix(color,weather_color,air.solar.z*0.65);
    // Minecraft-style horizon: the sky band where distant terrain would sit
    // takes the terrain fog colour, so the visibility curtain has no edge.
    if air.stellar.w > 0.5 {
        let fog_rgb = vec3(air.axis_e.w,air.axis_u.w,air.axis_n.w);
        let band = 1.0-smoothstep(-0.02,0.14,vertical);
        color = mix(color,fog_rgb,band);
        // Under a liquid: as thick as the fog on the terrain, along the way
        // up to the surface.
        if air.stellar.w > 1.0 {
            let path = (air.stellar.w-1.0)/max(vertical,0.05);
            color = mix(fog_rgb,color,exp(-0.035*path));
        }
    }
    return vec4(color,1.0);
}

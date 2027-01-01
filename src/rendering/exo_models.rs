//! Draws exobiology: the sculpted body grid (`universe::exobio_body`) plus
//! the parts that move. Small animals and kilometre titans share the code.
use super::{
    scene::{local, Mesh, Vertex},
    ship_art::{sector_at, SECTOR_GROUND},
};
use crate::{
    game::{Game, Mode},
    simulation::{
        exobio::{figure, Creature, State},
        flocks::Bird,
        flutter::Insect,
        titans::{Titan, Worm},
    },
    universe::{
        exobio::{self, look::*, Act, Phylum, Plan},
        exobio_body::{self, Body, DARK, EYE, GLOWS, GREEN, HARD, LIGHT},
    },
};
use glam::{DVec3, Vec3};

type Basis = (DVec3, DVec3, DVec3);

/// Unit space of one animal placed in camera space.
#[derive(Clone, Copy)]
struct Frame {
    base: Vec3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
    size: f32,
}
impl Frame {
    fn new(base: DVec3, right: DVec3, up: DVec3, forward: DVec3, size: f64, origin: DVec3, basis: Basis) -> Self {
        let turn = |v: DVec3| Vec3::new(v.dot(basis.0) as f32, v.dot(basis.1) as f32, v.dot(basis.2) as f32);
        Self { base: local(base, origin, basis), x: turn(right), y: turn(up), z: turn(forward), size: size as f32 }
    }
    fn at(&self, p: Vec3) -> Vec3 {
        self.base + (self.x * p.x + self.y * p.y + self.z * p.z) * self.size
    }
    /// The same frame rolled around its middle, for balls and rings.
    fn spun(mut self, axis: Vec3, angle: f32) -> Self {
        let q = glam::Quat::from_axis_angle((self.x * axis.x + self.y * axis.y + self.z * axis.z).normalize(), angle);
        let mid = self.at(Vec3::new(0.0, 0.5, 0.0));
        (self.x, self.y, self.z) = (q * self.x, q * self.y, q * self.z);
        self.base = mid - self.y * 0.5 * self.size;
        self
    }
}

/// Colours and surface codes of one animal.
#[derive(Clone, Copy)]
struct Skin {
    main: Vec3,
    code: f32,
    glow_code: f32,
    metal: bool,
    /// Titans skip the terrain curtain: see `voxel_render.wgsl`.
    giant: bool,
    /// Extra light: hurt flash or an attack being charged.
    flash: f32,
}
impl Skin {
    fn of(p: &Phylum, giant: bool, flash: f32) -> Self {
        let surface = if p.has(ICE) {
            8.0
        } else if p.has(FUR) {
            1.0
        } else if p.has(ROCK) || p.has(METAL) {
            6.0
        } else if p.has(SHELL) {
            3.0
        } else if matches!(p.plan, Plan::Dragon | Plan::Walker(_) | Plan::Serpent) {
            2.0
        } else {
            5.0
        };
        let plasma = matches!(p.plan, Plan::Helix | Plan::Ghost | Plan::Motes) || matches!(p.home, exobio::Home::Storm | exobio::Home::Anomaly);
        let seed = f32::from(p.rgb[0] ^ p.rgb[2]) / 256.0 * 0.9;
        Self {
            // The table holds display colours; the shader works in linear light.
            main: Vec3::from(p.rgb.map(|c| (f32::from(c) / 255.0).powf(2.2))),
            code: surface * 16.0 + seed,
            glow_code: if plasma { 7.0 * 16.0 } else { 5.0 * 16.0 } + seed,
            metal: p.has(METAL),
            giant,
            flash,
        }
    }
    /// Colour, pattern code and packed emissive of a palette slot.
    fn paint(&self, slot: u8) -> ([f32; 3], f32, f32) {
        let (color, code, light) = match slot {
            DARK => (self.main * 0.62, self.code, 0.0),
            LIGHT => (self.main.lerp(Vec3::ONE, 0.16), self.code, 0.0),
            GLOWS => (self.main.lerp(Vec3::ONE, 0.10) * 1.5, self.glow_code, 1.0),
            EYE => (Vec3::new(1.0, 0.84, 0.34), 0.0, 0.9),
            GREEN => (Vec3::new(0.07, 0.20, 0.04), 16.0, 0.0),
            HARD if self.metal => (Vec3::new(0.32, 0.35, 0.40), 6.0 * 16.0, 0.0),
            HARD => (Vec3::new(0.60, 0.54, 0.40), 6.0 * 16.0, 0.0),
            _ => (self.main, self.code, 0.0),
        };
        let light = (light + self.flash).min(1.6);
        let color = color.lerp(Vec3::ONE, (self.flash * 0.35).min(0.5));
        (color.to_array(), code, if self.giant { -1.0 - light } else { light })
    }
}

fn shade(axis: usize, side: f32) -> f32 {
    match (axis, side > 0.0) {
        (0, false) => 0.72,
        (0, true) => 0.80,
        (1, false) => 0.56,
        (1, true) => 1.02,
        (_, false) => 0.68,
        _ => 0.90,
    }
}

/// With an `eye`, faces turned away from it are left out: about half.
fn body(mesh: &mut Mesh, shape: &Body, f: &Frame, skin: &Skin, eye: Option<Vec3>) {
    let paints: [_; 8] = std::array::from_fn(|slot| skin.paint(slot as u8));
    for face in shape.faces().iter() {
        // Slack for the camera's bob.
        let out = [f.x, f.y, f.z][face.axis] * face.side;
        if eye.is_some_and(|eye| (f.at(face.corners[0]) - eye).dot(out) > 0.3) {
            continue;
        }
        let (color, code, light) = paints[usize::from(face.slot).min(7)];
        let k = shade(face.axis, face.side);
        let (u, v) = ((face.axis + 1) % 3, (face.axis + 2) % 3);
        let start = mesh.vertices.len() as u32;
        for p in face.corners {
            mesh.vertices.push(Vertex {
                position: f.at(p).to_array(),
                color: color.map(|c| c * k),
                // Eight texels per body voxel at every scale.
                uv_pat: [p[u] / shape.cell * 0.4, p[v] / shape.cell * 0.4, code, light],
            });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
    }
}

/// A box from `a` to `b` (camera space), `w` thick.
fn bone(mesh: &mut Mesh, a: Vec3, b: Vec3, w: f32, paint: ([f32; 3], f32, f32)) {
    let d = b - a;
    let len = d.length().max(1e-4);
    let y = d / len;
    let x = y.any_orthonormal_vector();
    let z = x.cross(y);
    let mid = (a + b) * 0.5;
    // Texels keep their size on small limbs and grow with giant ones.
    let grain = (w * 0.5).max(1.0);
    mesh.creature_block(Vec3::ZERO, Vec3::new(w, len, w) / grain, paint.0, paint.1, paint.2, |p| mid + (x * p.x + y * p.y + z * p.z) * grain);
}

fn cube(mesh: &mut Mesh, at: Vec3, size: f32, paint: ([f32; 3], f32, f32)) {
    mesh.creature_block(Vec3::ZERO, Vec3::splat(size), paint.0, paint.1, paint.2, |p| at + p);
}

/// Moving parts in unit space. `open` is the jaw/petal angle, `gait` the
/// distance walked in body lengths.
fn limbs(mesh: &mut Mesh, p: &Phylum, shape: &Body, f: &Frame, skin: &Skin, time: f32, gait: f32, stride: f32, open: f32) {
    let main = skin.paint(exobio_body::MAIN);
    let light = skin.paint(LIGHT);
    let glow = skin.paint(if p.has(GLOW) { GLOWS } else { LIGHT });
    let hard = skin.paint(HARD);
    let s = f.size;
    if p.has(exobio::look::STREAMERS) && p.plan != Plan::Serpent {
        for i in 0..5 {
            let x = (i as f32 - 2.0) * 0.045;
            let mut last = Vec3::new(x, 0.44, -0.05);
            for k in 1..=6 {
                let u = k as f32 / 6.0;
                let wave = (time * 1.7 - u * 4.0 + i as f32 * 1.3).sin() * 0.06 * u;
                let next = Vec3::new(x * (1.0 + u * 2.0) + wave, 0.44 - u * (0.16 + (i % 2) as f32 * 0.12) + wave * 0.5, -0.05 - u * 0.75);
                bone(mesh, f.at(last), f.at(next), 0.016 * s, if k % 3 == 0 { glow } else { light });
                last = next;
            }
        }
    }
    match p.plan {
        Plan::Walker(_) | Plan::Golem if !skin.giant => {
            let thick = if p.has(LONG) { 0.045 } else { 0.075 } * if shape.hips.len() >= 6 { 0.65 } else { 1.0 };
            for (i, hip) in shape.hips.iter().enumerate() {
                let phase = gait * 9.0 + (i % 2) as f32 * std::f32::consts::PI + (i / 2) as f32 * 1.9;
                // The planted foot goes back as fast as the body goes on.
                let (swing, lift) = (phase.sin() * 0.13 * stride, phase.cos().max(0.0) * 0.07 * stride);
                let splay = if shape.hips.len() >= 6 { 1.9 } else { 1.05 };
                if p.jointed() {
                    let stubby = p.has(exobio::look::PLUMP) && !p.has(exobio::look::RINGS);
                    let (reach, fan, thick) = if stubby { (0.07, 0.1, 0.07) } else if shape.hips.len() >= 12 { (0.12, 0.0, 0.022) } else { (0.20, 1.1, 0.032) };
                    let out = Vec3::new(hip.x.signum() * reach, 0.0, (hip.z + 0.03) * fan);
                    let foot = Vec3::new(hip.x, lift, hip.z + swing) + out;
                    let knee = *hip + out * 0.55 + Vec3::Y * if stubby { -0.04 } else { reach * 0.45 + lift };
                    bone(mesh, f.at(*hip), f.at(knee), thick * s * 1.2, main);
                    bone(mesh, f.at(knee), f.at(foot), thick * s, skin.paint(DARK));
                    continue;
                }
                let foot = Vec3::new(hip.x * splay, lift, hip.z + swing);
                let knee = if shape.hips.len() >= 6 {
                    Vec3::new(hip.x * 1.55, hip.y * 1.35, (hip.z + foot.z) * 0.5)
                } else {
                    Vec3::new(hip.x * 1.04, hip.y * 0.52, (hip.z + foot.z) * 0.5 + 0.02)
                };
                bone(mesh, f.at(*hip), f.at(knee), thick * s * 1.15, main);
                bone(mesh, f.at(knee), f.at(foot), thick * s, skin.paint(DARK));
            }
        }
        Plan::Flyer | Plan::Dragon | Plan::Bird | Plan::Slug => {
            let insect = p.has(exobio::look::RINGS);
            let (root, h, span) = if p.plan == Plan::Dragon { (0.07, 0.49, 0.44) } else if insect { (0.07, 0.55, 0.40) } else if p.plan == Plan::Bird { (0.07, 0.53, 0.42) } else if p.plan == Plan::Slug { (0.06, 0.50, 0.27) } else { (0.27, 0.5, 0.20) };
            // Long wings: half as deep and half as far again.
            let slim = p.has(exobio::look::FITTED) && p.has(LONG);
            let span = if slim { span * 1.5 } else { span };
            let beat = (time * (5.0 / s.sqrt().max(0.6))).sin();
            for side in [-1.0, 1.0] {
                let tip = |u: f32| Vec3::new(side * (root + span * u), h + beat * 0.24 * u * u + 0.04 * u, 0.0);
                for i in 0..5 {
                    let (a, b) = (tip(i as f32 / 5.0), tip((i + 1) as f32 / 5.0));
                    let chord = if p.plan == Plan::Dragon || insect || matches!(p.plan, Plan::Bird | Plan::Slug) { 0.24 } else { 0.10 } * (1.0 - i as f32 * 0.15) * if slim { 0.55 } else { 1.0 };
                    let (sweep_a, sweep_b) = (-0.03 * i as f32, -0.03 * (i + 1) as f32);
                    let z = Vec3::Z;
                    // Surface 8: the sun shines through the skin of the wing.
                    let thin = |(color, code, lit): ([f32; 3], f32, f32)| (color, 8.0 * 16.0 + code.fract(), lit);
                    let paint = if i == 4 { glow } else { thin(if i % 2 == 0 { main } else { light }) };
                    let quad = [a + z * (0.05 + sweep_a), b + z * (0.05 + sweep_b), b + z * (0.05 + sweep_b - chord), a + z * (0.05 + sweep_a - chord)];
                    membrane(mesh, quad.map(|q| f.at(q)), paint);
                    bone(mesh, f.at(a + z * (0.05 + sweep_a)), f.at(b + z * (0.05 + sweep_b)), 0.022 * s, hard);
                }
            }
        }
        Plan::Jelly => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let mut last = Vec3::new(a.cos() * 0.22, 0.58, a.sin() * 0.22);
                for k in 1..=5 {
                    let u = k as f32 / 5.0;
                    let sway = (time * 1.3 + u * 4.0 + i as f32).sin() * 0.05 * u;
                    // The kraken's arms rise out of the water instead of hanging.
                    let next = if p.has(SHELL) && skin.giant {
                        let r = 0.22 + 0.5 * u;
                        Vec3::new(a.cos() * r + sway, 0.70 + 0.28 * (u * 2.7).sin(), a.sin() * r + sway)
                    } else {
                        Vec3::new(a.cos() * (0.22 + sway), 0.58 - u * 0.56, a.sin() * (0.22 + sway) + sway)
                    };
                    bone(mesh, f.at(last), f.at(next), (0.05 - u * 0.028) * s, if k == 5 { glow } else { light });
                    last = next;
                }
            }
        }
        Plan::Fish => {
            // The tail sweeps from side to side.
            let sweep = |u: f32| (time * 5.0 / s.sqrt().max(0.7) - u * 1.6).sin() * 0.10 * u;
            let (root, tip) = (Vec3::new(sweep(0.4), 0.5, -0.20), Vec3::new(sweep(1.4), 0.5, -0.47));
            bone(mesh, f.at(root), f.at(root.lerp(tip, 0.4)), 0.07 * s, main);
            for side in [-1.0, 1.0] {
                let up = Vec3::Y * side;
                membrane(mesh, [root + up * 0.02, tip + up * 0.20, tip + up * 0.07, root.lerp(tip, 0.55)].map(|q| f.at(q)), glow);
                bone(mesh, f.at(root), f.at(tip + up * 0.20), 0.02 * s, hard);
            }
        }
        Plan::Squid => {
            for i in 0..10 {
                let a = i as f32 * std::f32::consts::TAU / 10.0;
                // Two of them reach far beyond the rest.
                let far = if i % 5 == 0 { 0.34 } else { 0.20 };
                let mut last = Vec3::new(a.cos() * 0.05, 0.5 + a.sin() * 0.05, 0.17);
                for k in 1..=4 {
                    let u = k as f32 / 4.0;
                    let open = 0.05 + 0.09 * u * (0.6 + 0.4 * (time * 1.6).sin());
                    let next = Vec3::new(a.cos() * open, 0.5 + a.sin() * open + (time * 2.0 + u * 3.0 + i as f32).sin() * 0.02, 0.17 + far * u);
                    bone(mesh, f.at(last), f.at(next), (0.036 - u * 0.018) * s, if k == 4 { glow } else { light });
                    last = next;
                }
            }
        }
        Plan::Shrimp => {
            for i in 0..5 {
                for side in [-1.0, 1.0] {
                    let z = 0.20 - i as f32 * 0.09;
                    let hip = Vec3::new(side * 0.05, 0.44, z);
                    let row = (time * 7.0 - i as f32 * 0.9).sin() * 0.07;
                    bone(mesh, f.at(hip), f.at(hip + Vec3::new(side * 0.05, -0.13, row - 0.03)), 0.028 * s, light);
                }
            }
        }
        Plan::Weaver => {
            for i in 0..8 {
                let (side, row) = (if i % 2 == 0 { -1.0 } else { 1.0 }, (i / 2) as f32);
                let sway = (time * 1.1 + i as f32 * 0.8).sin() * 0.03;
                let hip = Vec3::new(side * 0.06, 0.48, 0.18 - row * 0.05);
                let knee = Vec3::new(side * 0.24, 0.60 + sway, 0.34 - row * 0.20);
                bone(mesh, f.at(hip), f.at(knee), 0.036 * s, main);
                bone(mesh, f.at(knee), f.at(Vec3::new(side * 0.33, 0.33 + sway, 0.40 - row * 0.26)), 0.026 * s, skin.paint(DARK));
            }
        }
        Plan::Rotifer => {
            // The cilia of the two wheels turn against each other.
            let wide = 0.11 * if p.has(PLUMP) { 1.5 } else if p.has(LONG) { 0.72 } else { 1.0 };
            let rim = 0.02 + 0.22 * if p.has(LONG) { 1.2 } else { 1.0 };
            for side in [-1.0, 1.0] {
                for i in 0..8 {
                    let a = i as f32 * std::f32::consts::TAU / 8.0 + time * 4.0 * side;
                    let hub = Vec3::new(side * wide, 0.5, rim);
                    let out = Vec3::new(a.cos(), a.sin(), 0.0);
                    bone(mesh, f.at(hub + out * 0.09), f.at(hub + out * 0.16 + Vec3::Z * 0.05), 0.02 * s, glow);
                }
            }
        }
        Plan::Serpent => {
            // The body trails the head along the path it has just taken.
            let joints = if skin.giant { 26 } else { 14 };
            let at = |k: f32| {
                let wave = gait * 6.0 - k * 7.0;
                let lift = if p.flies() { (wave * 0.6).cos() * 0.05 + 0.1 } else { 0.05 };
                Vec3::new(wave.sin() * 0.07 * (0.3 + k), lift + if k < 0.12 { 0.05 } else { 0.0 }, 0.5 - k)
            };
            for i in 0..joints {
                let (a, b) = (i as f32 / joints as f32, (i + 1) as f32 / joints as f32);
                let mut thick = (0.095 * (1.0 - a * 0.7)).max(0.02) * if i == 0 { 1.25 } else { 1.0 };
                if p.has(FITTED) {
                    thick *= if p.has(PLUMP) { 1.7 } else if p.has(LONG) { 0.6 } else { 1.0 };
                    // A chain of buds, one behind the other.
                    thick *= if !p.has(RINGS) { 1.0 } else if i % 3 == 0 { 1.6 } else { 0.55 };
                    let mid = at(a).lerp(at(b), 0.5);
                    for side in [-1.0, 1.0] {
                        let out = Vec3::X * side;
                        if p.has(WING) && i > 0 && i < joints - 1 {
                            let row = (time * 4.0 - i as f32 * 0.7).sin() * 0.03;
                            let far = mid + out * (thick * 0.5 + 0.10 * (1.0 - a * 0.6)) + Vec3::Y * row;
                            membrane(mesh, [at(a) + out * thick * 0.4, far + Vec3::Z * 0.012, far - Vec3::Z * 0.02, at(b) + out * thick * 0.4].map(|q| f.at(q)), glow);
                        }
                        if i == 0 && p.has(HORN | TUSK) {
                            let rise = if p.has(HORN) { 0.13 } else { -0.05 };
                            bone(mesh, f.at(at(0.0) + out * 0.03), f.at(at(0.0) + Vec3::new(side * 0.08, rise, 0.07)), 0.022 * s, hard);
                        }
                        if p.has(SAILS) && i % 4 == 1 {
                            let root = mid + Vec3::Y * thick * 0.4;
                            let tip = root + Vec3::new(side * 0.10, 0.17, -0.03);
                            membrane(mesh, [root + Vec3::Z * 0.03, tip + Vec3::Z * 0.02, tip - Vec3::Z * 0.03, root - Vec3::Z * 0.04].map(|q| f.at(q)), light);
                        }
                        if p.has(BALEEN) && i == 0 {
                            for k in 0..3 {
                                let fan = Vec3::new(side * (0.04 + 0.05 * k as f32), 0.10 - 0.035 * k as f32, 0.10);
                                bone(mesh, f.at(at(0.0)), f.at(at(0.0) + fan), 0.02 * s, hard);
                            }
                        }
                    }
                    let back = mid + Vec3::Y * thick * 0.5;
                    if p.has(SHELL) && i > 0 && i % 2 == 0 {
                        cube(mesh, f.at(back), thick * 1.15 * s, hard);
                    }
                    if p.has(GARDEN) && i % 3 == 1 {
                        cube(mesh, f.at(back + Vec3::Y * 0.02), 0.075 * s, skin.paint(GREEN));
                    }
                    if p.has(CRYSTAL) && i % 3 == 2 {
                        bone(mesh, f.at(back), f.at(back + Vec3::new(0.02, 0.11, -0.03)), 0.03 * s, glow);
                    }
                    if p.has(FUNGI) && i % 3 == 0 && i > 0 {
                        bone(mesh, f.at(back), f.at(back + Vec3::Y * 0.07), 0.018 * s, light);
                        cube(mesh, f.at(back + Vec3::Y * 0.08), 0.055 * s, glow);
                    }
                    if p.has(STREAMERS) && i % 2 == 1 {
                        let sway = (time * 1.5 + i as f32).sin() * 0.03;
                        bone(mesh, f.at(mid), f.at(mid + Vec3::new(sway, -0.16 + 0.04 * (i % 3) as f32, -0.03)), 0.014 * s, light);
                    }
                }
                let paint = if i % 4 == 2 { glow } else if i % 2 == 0 { main } else { skin.paint(DARK) };
                bone(mesh, f.at(at(a)), f.at(at(b)), thick * s, paint);
                if p.has(SPINE) && i > 0 {
                    let top = at(a) + Vec3::Y * thick * 0.5;
                    bone(mesh, f.at(top), f.at(top + Vec3::Y * 0.05), 0.012 * s, hard);
                }
            }
            if p.has(FITTED) {
                let (head, end) = (at(0.0), at(1.0));
                if p.has(LURE) {
                    let top = head + Vec3::new(0.0, 0.17, 0.02);
                    bone(mesh, f.at(head), f.at(top), 0.016 * s, skin.paint(DARK));
                    bone(mesh, f.at(top), f.at(top + Vec3::new(0.0, -0.03, 0.09)), 0.016 * s, skin.paint(DARK));
                    cube(mesh, f.at(top + Vec3::new(0.0, -0.05, 0.10)), 0.05 * s, skin.paint(GLOWS));
                }
                if p.has(SAC) {
                    for (up, wide) in [(0.09, 0.09), (0.16, 0.13), (0.23, 0.08)] {
                        cube(mesh, f.at(head + Vec3::Y * up), wide * s, glow);
                    }
                }
                if p.has(TAIL) {
                    for side in [-1.0, 1.0] {
                        let tip = end + Vec3::new(0.0, side * 0.08 + 0.01, -0.07);
                        membrane(mesh, [at(0.86), tip, end - Vec3::Z * 0.02, end].map(|q| f.at(q)), glow);
                    }
                }
            }
            for side in [-1.0, 1.0] {
                cube(mesh, f.at(at(0.02) + Vec3::new(side * 0.04, 0.045, 0.02)), 0.024 * s, skin.paint(EYE));
            }
        }
        Plan::Helix => {
            for i in 0..18 {
                let u = i as f32 / 18.0;
                let a = time * 3.2 + u * 9.0;
                for turn in [0.0, std::f32::consts::PI] {
                    let q = Vec3::new((a + turn).cos() * 0.17, 0.05 + u * 0.9, (a + turn).sin() * 0.17);
                    cube(mesh, f.at(q), (0.075 - (u - 0.5).abs() * 0.06) * s, glow);
                }
            }
            cube(mesh, f.at(Vec3::new(0.0, 0.5, 0.0)), 0.11 * s * (1.0 + 0.2 * (time * 11.0).sin()), glow);
        }
        Plan::Swarm | Plan::Motes => {
            let grain = if p.plan == Plan::Swarm { 0.09 } else { 0.05 } * s.sqrt() * 0.6;
            for i in 0..42 {
                let k = i as f32 * 2.399;
                let r = 0.12 + 0.36 * (i as f32 * 0.618).fract();
                let a = k + time * (0.4 + (i % 5) as f32 * 0.15) * if i % 2 == 0 { 1.0 } else { -1.0 };
                let q = Vec3::new(a.cos() * r, 0.25 + 0.35 * (i as f32 * 0.37).fract() + 0.05 * (time * 1.7 + k).sin(), a.sin() * r);
                cube(mesh, f.at(q), grain, if i % 3 == 0 { glow } else { main });
            }
        }
        Plan::Jaw if !skin.giant => {
            // Two shells hinged on the stem, teeth inside.
            let hinge = Vec3::new(0.0, if p.has(GARDEN) { 0.55 } else { 0.34 }, 0.0);
            for side in [-1.0_f32, 1.0] {
                let a = 0.12 + open * 1.15;
                let dir = Vec3::new(side * a.sin(), a.cos(), 0.0);
                for (i, w) in [(1, 0.30), (2, 0.36), (3, 0.28)] {
                    let d = i as f32 * 0.13;
                    let c = hinge + dir * d;
                    bone(mesh, f.at(c - Vec3::Z * w), f.at(c + Vec3::Z * w), 0.115 * s, if i == 2 { light } else { main });
                }
                for t in -3..=3 {
                    let foot = hinge + dir * 0.45 + Vec3::Z * t as f32 * 0.075;
                    bone(mesh, f.at(foot), f.at(foot + Vec3::new(-side * 0.09, 0.05, 0.0)), 0.022 * s, hard);
                }
            }
        }
        Plan::Vine => {
            for i in 0..5 {
                let a = i as f32 * 1.257;
                let mut last = Vec3::new(a.cos() * 0.05, 0.05, a.sin() * 0.05);
                for k in 1..=7 {
                    let u = k as f32 / 7.0;
                    let sway = (time * 1.1 + u * 3.0 + a).sin() * 0.07 * u;
                    let next = Vec3::new(a.cos() * (0.05 + 0.16 * u) + sway, 0.05 + 0.85 * u * (1.0 - 0.15 * (i % 3) as f32), a.sin() * (0.05 + 0.16 * u) + sway);
                    bone(mesh, f.at(last), f.at(next), (0.035 - u * 0.02) * s, if k == 7 { glow } else if p.has(GARDEN) && k % 2 == 0 { skin.paint(GREEN) } else { main });
                    last = next;
                }
            }
        }
        _ => {}
    }
}

/// A thin sheet seen from both sides.
fn membrane(mesh: &mut Mesh, q: [Vec3; 4], paint: ([f32; 3], f32, f32)) {
    for (order, k) in [([0, 1, 2, 3], 1.0), ([3, 2, 1, 0], 0.66)] {
        let start = mesh.vertices.len() as u32;
        for (i, c) in order.into_iter().enumerate() {
            let (u, v) = ([0.0, 1.0, 1.0, 0.0][i], [0.0, 0.0, 1.0, 1.0][i]);
            mesh.vertices.push(Vertex { position: q[c].to_array(), color: paint.0.map(|x| x * k), uv_pat: [u, v, paint.1, paint.2] });
        }
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| start + i));
    }
}

fn creature(mesh: &mut Mesh, c: &Creature, time: f32, eye: Option<Vec3>, origin: DVec3, basis: Basis) {
    let p = c.phylum();
    let distance = c.position.distance(origin);
    if distance > 110.0 + c.size * 14.0 {
        return;
    }
    let up = c.position.normalize();
    let forward = (c.heading - up * c.heading.dot(up)).normalize_or(up.any_orthonormal_vector());
    let charge = match c.state {
        State::Alert => 0.35 + 0.35 * (time * 22.0).sin().abs(),
        State::Strike if matches!(p.act, Act::Breath(_)) => 0.6,
        _ => 0.0,
    };
    let mut skin = Skin::of(p, false, (c.flash as f32 * 5.0).max(charge));
    if let Some(tint) = c.tint {
        // The block palette holds display colours too.
        skin.main = Vec3::from(tint).powf(2.2);
    }
    let quiver = if c.state == State::Alert { (time * 60.0).sin() * 0.012 } else { 0.0 };
    // Flyers' grids hang around mid height; the others stand on it.
    let drop = if p.flies() { c.size * 0.45 } else { 0.0 };
    let right = up.cross(forward);
    let lean = glam::DQuat::from_axis_angle(forward, -c.tilt.1) * glam::DQuat::from_axis_angle(right, -c.tilt.0);
    let mut f = Frame::new(c.position - up * drop, lean * right, lean * up, lean * forward, c.size, origin, basis);
    f.base += f.x * quiver * f.size;
    let gait = (c.gait / c.size) as f32;
    match p.plan {
        Plan::Ball if !p.rooted() && p.act != Act::Burst => f = f.spun(Vec3::X, gait * 2.0),
        Plan::Rings => f = f.spun(Vec3::new(0.3, 1.0, 0.0), time * 0.9),
        _ => {}
    }
    let shape = exobio_body::body(c.id, c.key >> 4, distance > 26.0 + c.size * 3.5);
    body(mesh, &shape, &f, &skin, eye);
    if c.pupa > 0.0 {
        // Shut in: the limbs are tucked in and the case glows faintly.
        cube(mesh, f.at(Vec3::Y * shape.stance.max(0.2)), f.size * 0.4, skin.paint(LIGHT));
        return;
    }
    limbs(mesh, p, &shape, &f, &skin, time, gait, (c.velocity.length() as f32 * 1.5).min(1.0), c.open() as f32);
    let trail = |mesh: &mut Mesh, at: DVec3, k: f32| {
        for i in 0..9 {
            let a = i as f32 * 2.4 + time * 7.0;
            let q = at + up * (0.3 + 0.2 * f64::from(i)) + forward * f64::from(a.cos()) * 0.5 + up.cross(forward) * f64::from(a.sin()) * 0.5;
            cube(mesh, local(q, origin, basis), 0.13 * k, ([0.66, 0.42, 1.0], 7.0 * 16.0, 1.0));
        }
    };
    // Phase beings: residue where they left, shimmer where they will land.
    if let Some((at, left)) = c.ghost {
        trail(mesh, at, left as f32);
    }
    if p.act == Act::Blink && c.state == State::Alert {
        trail(mesh, c.aim(), 0.8);
    }
    // The noose of a pulling plant.
    if p.act == Act::Pull && c.state == State::Strike {
        bone(mesh, f.at(Vec3::new(0.0, 0.3, 0.0)), local(origin - up * 0.6, origin, basis), 0.09, skin.paint(exobio_body::MAIN));
    }
}

fn titan(mesh: &mut Mesh, t: &Titan, time: f32, origin: DVec3, basis: Basis) {
    let p = exobio::get(t.id);
    let skin = Skin::of(p, true, 0.0);
    let pose = &t.pose;
    let f = Frame::new(pose.base, pose.right, pose.up, pose.forward, t.size, origin, basis);
    let far = pose.base.distance(origin) > t.size * 3.0 + 600.0;
    let shape = if far { exobio_body::body(t.id, t.slot.hash, true) } else { t.body.clone() };
    body(mesh, &shape, &f, &skin, None);
    let thick = t.leg_radius() as f32 * 2.0;
    for leg in &pose.legs {
        let [hip, knee, foot] = [leg.hip, leg.knee, leg.foot].map(|q| local(q, origin, basis));
        for (a, b, k0, k1) in [(hip, knee, 1.25, 0.95), (knee, foot, 1.05, 0.8)] {
            for i in 0..5 {
                let (u, v) = (i as f32 / 5.0, (i + 1) as f32 / 5.0);
                let slot = if i % 2 == 0 { exobio_body::MAIN } else { DARK };
                bone(mesh, a.lerp(b, u), a.lerp(b, v), thick * (k0 + (k1 - k0) * u), skin.paint(slot));
            }
        }
        cube(mesh, foot + f.y * thick * 0.2, thick * 1.5, skin.paint(HARD));
    }
    limbs(mesh, p, &shape, &f, &skin, time, time * 0.012, 1.0, 0.8);
}

fn worm(mesh: &mut Mesh, w: &Worm, origin: DVec3, basis: Basis) {
    let skin = Skin::of(exobio::get(w.id), true, 0.0);
    let parts = w.segments();
    for (i, pair) in parts.windows(2).enumerate() {
        let (a, b) = (local(pair[0].0, origin, basis), local(pair[1].0, origin, basis));
        let slot = if i % 3 == 1 { if exobio::get(w.id).has(GLOW) { GLOWS } else { LIGHT } } else if i % 2 == 0 { exobio_body::MAIN } else { DARK };
        bone(mesh, a, b, pair[0].1 as f32 * 2.0, skin.paint(slot));
    }
    // A ring of teeth around the mouth.
    if let [(head, r), (neck, _), ..] = parts[..] {
        let d = (head - neck).normalize_or_zero();
        let x = d.any_orthonormal_vector();
        for i in 0..12 {
            let a = f64::from(i) * 0.5236;
            let side = x * a.cos() + d.cross(x) * a.sin();
            let foot = local(head + side * r * 0.8, origin, basis);
            bone(mesh, foot, local(head + side * r * 0.35 + d * r * 0.9, origin, basis), r as f32 * 0.16, skin.paint(HARD));
        }
    }
}

/// Body, tail and two wings that bend at the wrist.
fn bird(mesh: &mut Mesh, b: &Bird, span: f64, rgb: [f32; 3], origin: DVec3, basis: Basis) {
    let up = b.at.normalize();
    let forward = b.velocity.normalize_or(up.any_orthonormal_vector());
    let right = up.cross(forward).normalize_or(forward.any_orthonormal_vector());
    let f = Frame::new(b.at, right, forward.cross(right), forward, span, origin, basis);
    let paint = |k: f32| (rgb.map(|c| c * k), 0.0, 0.0);
    bone(mesh, f.at(Vec3::Z * -0.16), f.at(Vec3::Z * 0.22), 0.10 * f.size, paint(1.0));
    membrane(mesh, [Vec3::new(-0.03, 0.0, -0.14), Vec3::new(0.03, 0.0, -0.14), Vec3::new(0.08, 0.0, -0.32), Vec3::new(-0.08, 0.0, -0.32)].map(|q| f.at(q)), paint(0.7));
    let beat = b.beat.sin() as f32;
    // The hand follows the arm a moment later.
    let hand = (b.beat - 0.9).sin() as f32;
    for side in [-1.0, 1.0] {
        let wrist = Vec3::new(side * 0.24, beat * 0.13, 0.05);
        let tip = wrist + Vec3::new(side * 0.26, hand * 0.17, -0.10);
        let chord = Vec3::Z * 0.17;
        membrane(mesh, [Vec3::new(side * 0.03, 0.02, 0.10), wrist + Vec3::Z * 0.04, wrist - chord * 0.8, Vec3::new(side * 0.03, 0.02, -0.08)].map(|q| f.at(q)), paint(0.95));
        membrane(mesh, [wrist + Vec3::Z * 0.04, tip, tip - chord * 0.3, wrist - chord * 0.8].map(|q| f.at(q)), paint(0.75));
    }
}

/// Four wings on a thin body: broad and slow, or narrow and a blur.
fn insect(mesh: &mut Mesh, i: &Insect, origin: DVec3, basis: Basis) {
    let up = i.at.normalize();
    let flat = i.velocity - up * i.velocity.dot(up);
    // At rest it keeps some heading of its own.
    let forward = flat.normalize_or(up.any_orthonormal_vector());
    let right = up.cross(forward);
    let f = Frame::new(i.at, right, up, forward, if i.dragonfly { 0.42 } else { 0.30 }, origin, basis);
    let paint = |k: f32| (i.rgb.map(|c| c * k), 0.0, 0.0);
    let dark = ([0.05, 0.05, 0.06], 0.0, 0.0);
    let lift = i.beat.sin() as f32 * if i.dragonfly { 0.12 } else { 0.40 } + if i.dragonfly { 0.05 } else { 0.30 };
    let tail = if i.dragonfly { -0.62 } else { -0.14 };
    bone(mesh, f.at(Vec3::Z * tail), f.at(Vec3::Z * 0.16), 0.055 * f.size, if i.dragonfly { paint(0.9) } else { dark });
    for side in [-1.0, 1.0] {
        let wing = |mesh: &mut Mesh, front: f32, back: f32, reach: f32, colour| {
            let tip = |z: f32| Vec3::new(side * reach, lift * reach * 1.6, z);
            membrane(mesh, [Vec3::new(side * 0.02, 0.02, front), tip(front + 0.10), tip(back), Vec3::new(side * 0.02, 0.02, back)].map(|q| f.at(q)), colour);
        };
        if i.dragonfly {
            wing(mesh, 0.10, 0.03, 0.62, ([0.72, 0.80, 0.86], 0.0, 0.0));
            wing(mesh, -0.02, -0.10, 0.56, ([0.66, 0.74, 0.82], 0.0, 0.0));
        } else {
            wing(mesh, 0.12, -0.02, 0.52, paint(1.0));
            wing(mesh, -0.02, -0.24, 0.38, paint(0.6));
        }
    }
}

/// Whether a body near `at` can reach the screen. In third person the camera
/// orbits the player, so everything may.
pub fn in_view(game: &Game, at: DVec3, size: f64) -> bool {
    if !game.first_person {
        return true;
    }
    sighted(at - game.eye_position(), game.forward_direction(), f64::from(game.fov_deg) + 6.0, 10.0 + size * 2.0)
}

/// Cone around the screen's corners, for screens up to 21:9.
fn sighted(to: DVec3, forward: DVec3, fov_deg: f64, margin: f64) -> bool {
    let corner = (fov_deg.to_radians() * 0.5).tan() * 1.0_f64.hypot(21.0 / 9.0);
    let ahead = to.dot(forward);
    let aside = (to - forward * ahead).length();
    aside <= ahead.max(0.0) * corner + margin * 1.0_f64.hypot(corner) && ahead >= -margin
}

/// The colonies of the ship's biosphere, small behind their glass.
fn vivarium(mesh: &mut Mesh, game: &Game, time: f32, eye: Option<Vec3>, origin: DVec3, basis: Basis) {
    let dome = &game.ship_systems.dome;
    let Some(grid) = game.mothership.as_ref().filter(|_| game.mode == Mode::Mothership && dome.installed) else { return };
    let ground = f64::from((-grid.half_sizes[1] + 1) as f32 + SECTOR_GROUND);
    for (i, sector) in dome.sectors.iter().enumerate() {
        let [x, z] = sector_at(i).map(f64::from);
        if !in_view(game, grid.to_world(DVec3::new(x, ground + 1.0, z)), 2.0) {
            continue;
        }
        for (j, c) in sector.colonies.iter().enumerate() {
            let p = exobio::get(c.id);
            for k in 0..1 + usize::from(c.n > 0.5) {
                let spot = j * 2 + k;
                let phase = f64::from(time) * 0.25 + spot as f64 * 1.7;
                let roam = if p.rooted() { 0.0 } else { 0.18 };
                let height = if p.flies() || p.swims() { 0.95 + 0.12 * (phase * 1.3).sin() } else { 0.0 };
                let at = DVec3::new(
                    x - 0.6 + (spot % 3) as f64 * 0.6 + roam * phase.cos(),
                    ground + height,
                    z - 1.0 + (spot / 3) as f64 * 0.66 + roam * phase.sin(),
                );
                let heading = grid.frame.2 * phase.cos() - grid.frame.0 * phase.sin();
                // Small kinds are shown larger than life.
                let size = (0.30 + 0.12 * f64::from(p.size)) * (0.55 + 0.45 * c.n);
                let mut body = figure(c.id, (spot as u64 + 1) << 4, grid.to_world(at), heading, size);
                body.gait = f64::from(time) * roam * 0.25;
                creature(mesh, &body, time, eye, origin, basis);
            }
        }
    }
}

pub fn add(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: Basis) {
    let time = (game.environment.time_s % 3600.0) as f32;
    // Rebuilt every frame: only what the camera sees.
    let eye = game.first_person.then(|| local(game.eye_position(), origin, basis));
    for c in game.exo.creatures.iter().filter(|c| in_view(game, c.position, c.size)) {
        creature(mesh, c, time, eye, origin, basis);
    }
    vivarium(mesh, game, time, eye, origin, basis);
    for flock in &game.flocks.flocks {
        for b in &flock.birds {
            bird(mesh, b, flock.span, flock.rgb, origin, basis);
        }
    }
    for i in &game.flutter.insects {
        insect(mesh, i, origin, basis);
    }
    for t in game.exo.titans.iter().filter(|t| t.pose.up != DVec3::ZERO) {
        titan(mesh, t, time, origin, basis);
    }
    for w in &game.exo.worms {
        worm(mesh, w, origin, basis);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::megaslots::{Slot, Use};

    #[test]
    fn only_bodies_off_the_screen_are_skipped() {
        let f = DVec3::Z;
        for (to, seen) in [
            (DVec3::new(0.0, 0.0, 90.0), true),
            (DVec3::new(0.0, 0.0, -10.0), true),
            (DVec3::new(0.0, 0.0, -40.0), false),
            // 16:9 at 70 degrees: the side edge lies 51 degrees off the middle.
            (DVec3::new(60.0, 0.0, 50.0), true),
            (DVec3::new(90.0, 0.0, 5.0), false),
        ] {
            assert_eq!(sighted(to, f, 70.0, 14.0), seen, "{to}");
        }
    }

    #[test]
    fn every_phylum_draws_a_finite_mesh_within_budget() {
        let basis = (DVec3::X, DVec3::Y, DVec3::Z);
        let origin = DVec3::Y * 1e6;
        let (mut worst, mut kept) = ((0, ""), [0; 2]);
        for id in 0..exobio::COUNT as exobio::Id {
            let p = exobio::get(id);
            if p.plan == Plan::Tree {
                continue;
            }
            let mut mesh = Mesh::default();
            if p.act == Act::Titan {
                let mut t = Titan::new(Slot { hash: 5, center: origin, phylum: id, kind: if p.flies() { Use::Sky } else { Use::Basin }, floor: 0.0 });
                t.advance(10.0, 1e6, |_| 1e6);
                titan(&mut mesh, &t, 3.0, origin, basis);
            } else if p.act != Act::Worm {
                let mut life = crate::simulation::exobio::Life::default();
                life.place_one(id, origin + DVec3::X * 3.0);
                creature(&mut mesh, &life.creatures[0], 3.0, None, origin, basis);
                // Every face shows from one of six sides, and no side sees all.
                let sides = [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z, -Vec3::Z].map(|side| {
                    let mut seen = Mesh::default();
                    creature(&mut seen, &life.creatures[0], 3.0, Some(Vec3::X * 3.0 + side * 40.0), origin, basis);
                    seen.vertices.len()
                });
                assert!(sides.iter().sum::<usize>() >= mesh.vertices.len(), "{} loses faces", p.latin);
                kept = [kept[0] + sides[0], kept[1] + mesh.vertices.len()];
            } else {
                continue;
            }
            assert!(mesh.vertices.len() > 24, "{} is invisible", p.latin);
            assert!(mesh.vertices.iter().all(|v| v.position.iter().chain(&v.uv_pat).all(|x| x.is_finite())), "{}", p.latin);
            worst = worst.max((mesh.vertices.len(), p.latin));
        }
        assert!(worst.0 < 60_000, "{worst:?}");
        assert!(kept[0] * 10 < kept[1] * 7, "{kept:?}");
    }
}

/// A still of a kind standing on its own, for the catalogue: unit size, seen
/// from the front and a little above, `x` to the right and `z` towards the eye.
pub(super) fn portrait(id: exobio::Id) -> Mesh {
    let mut mesh = Mesh::default();
    let ground = DVec3::Y * 1_000.0;
    let mut body = figure(id, 1 << 4, ground, DVec3::new(0.62, 0.0, 0.78), 1.0);
    // Mid-step: the legs are told apart.
    body.gait = 0.2;
    // Seen from 18° above.
    let (sin, cos) = 0.314_f64.sin_cos();
    creature(&mut mesh, &body, 0.0, None, ground, (DVec3::X, DVec3::new(0.0, cos, -sin), DVec3::new(0.0, sin, cos)));
    mesh
}

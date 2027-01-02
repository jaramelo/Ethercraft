//! Drawing of bodies made of blocks, whatever their size: far away, tiles of
//! their faces that grow with the distance; within reach, the blocks
//! themselves, one by one, from a small cache of bricks.
use super::scene::{local, voxel_color, Mesh, Vertex};
use crate::{
    arsenal,
    game::Game,
    simulation::colossus::{Colossus, Part, Skin},
};
use glam::{DVec3, IVec3, Vec3};
use std::{cell::RefCell, collections::HashMap};

type Basis = (DVec3, DVec3, DVec3);
const BRICK: i32 = 8;
/// Real blocks are drawn this close.
const NEAR_M: f64 = 21.0;
const ROCK: f32 = 96.0;

/// Corner cell, axis, side and colour of one visible face.
struct Face {
    at: [f32; 3],
    axis: usize,
    far: bool,
    color: [f32; 3],
    glow: f32,
}

type Key = (u64, usize, IVec3);
thread_local!(static BRICKS: RefCell<HashMap<Key, (u32, Vec<Face>)>> = Default::default());

fn shade(axis: usize, far: bool) -> f32 {
    [[0.74, 0.82], [0.56, 1.02], [0.68, 0.90]][axis][usize::from(far)]
}

fn glow_of(id: u16) -> f32 {
    if (crate::rendering::building_blocks::LAMP_FIRST..crate::rendering::building_blocks::LAMP_FIRST + 16).contains(&id) { 1.1 } else { 0.0 }
}

fn brick(part: &Part, lo: IVec3) -> Vec<Face> {
    let mut out = Vec::new();
    for c in (0..BRICK.pow(3)).map(|i| lo + IVec3::new(i % BRICK, i / BRICK % BRICK, i / (BRICK * BRICK))) {
        if !part.block(c) {
            continue;
        }
        let mut look = None;
        for (axis, far) in (0..3).flat_map(|a| [(a, false), (a, true)]) {
            let mut n = c;
            n[axis] += if far { 1 } else { -1 };
            if !part.block(n) {
                let (color, glow) = *look.get_or_insert_with(|| {
                    let id = part.material(c);
                    (voxel_color(id), glow_of(id))
                });
                out.push(Face { at: c.as_vec3().to_array(), axis, far, color, glow });
            }
        }
    }
    out
}

/// Mean colour of a skin seen from afar.
fn mean(skin: Skin) -> ([f32; 3], f32) {
    match skin {
        Skin::Stone => ([0.20, 0.20, 0.22], 0.0),
        Skin::Iron => ([0.26, 0.24, 0.24], 0.0),
        Skin::Moss => ([0.16, 0.24, 0.10], 0.0),
        Skin::Marble => ([0.56, 0.56, 0.53], 0.0),
        Skin::Scale => ([0.07, 0.13, 0.27], 0.0),
        Skin::Bone => ([0.66, 0.62, 0.50], 0.0),
        Skin::Leaf => ([0.10, 0.22, 0.06], 0.0),
        Skin::Bark => ([0.16, 0.10, 0.06], 0.0),
        Skin::Glow => ([1.0, 0.62, 0.20], 1.4),
    }
}

struct Draw<'a> {
    mesh: &'a mut Mesh,
    part: &'a Part,
    eye: DVec3,
    place: &'a dyn Fn(DVec3) -> Vec3,
}

impl Draw<'_> {
    fn quad(&mut self, points: [DVec3; 4], color: [f32; 3], glow: f32, code: f32) {
        let start = self.mesh.vertices.len() as u32;
        for (p, uv) in points.into_iter().zip([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]) {
            self.mesh.vertices.push(Vertex { position: (self.place)(p).to_array(), color, uv_pat: [uv[0], uv[1], code, -1.0 - glow] });
        }
        self.mesh.indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }

    /// One square of a face: splits while it looks large.
    fn tile(&mut self, axis: usize, far: bool, a: [i32; 2], b: [i32; 2]) {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let plane = f64::from(if far { self.part.hi[axis] } else { self.part.lo[axis] });
        let point = |x: f64, y: f64| {
            let mut p = DVec3::ZERO;
            (p[axis], p[u], p[v]) = (plane, x, y);
            p
        };
        let near = point(self.eye[u].clamp(a[0].into(), b[0].into()), self.eye[v].clamp(a[1].into(), b[1].into()));
        let far_off = near.distance(self.eye);
        let size = (b[0] - a[0]).max(b[1] - a[1]);
        let pierced = self.part.holes.iter().any(|(c, r)| {
            (c[axis] - plane).abs() < *r && c[u] + r > a[0].into() && c[u] - r < b[0].into() && c[v] + r > a[1].into() && c[v] - r < b[1].into()
        });
        if size > BRICK && (f64::from(size) > far_off * 0.45 || pierced && f64::from(size) > far_off * 0.06) {
            // Halves that keep to the lattice of the bricks.
            let cut = |lo: i32, hi: i32| if hi - lo <= BRICK { hi } else { ((lo + (hi - lo) / 2).div_euclid(BRICK) * BRICK).max(lo.div_euclid(BRICK) * BRICK + BRICK) };
            let (m, n) = (cut(a[0], b[0]), cut(a[1], b[1]));
            for (x0, x1) in [(a[0], m), (m, b[0])] {
                for (y0, y1) in [(a[1], n), (n, b[1])] {
                    if x0 < x1 && y0 < y1 {
                        self.tile(axis, far, [x0, y0], [x1, y1]);
                    }
                }
            }
            return;
        }
        if size <= BRICK && far_off < NEAR_M - 1.0 {
            return;
        }
        let (base, glow) = mean(self.part.skin);
        // Panels of fixed size, so that nothing swims as one walks.
        let patch = |n: i32, k: u64| {
            let h = crate::core::seed::spatial_seed(0x5041_4e45, k ^ axis as u64, a[0].div_euclid(n).into(), a[1].div_euclid(n).into(), far.into());
            (h % 1000) as f32 / 1000.0 - 0.5
        };
        let mut tone = shade(axis, far) * (1.0 + patch(256, 1) * 0.16 + patch(64, 2) * 0.16 + if size <= 16 { patch(8, 3) * 0.12 } else { 0.0 });
        let corners = [[a[0], a[1]], [b[0], a[1]], [b[0], b[1]], [a[0], b[1]]].map(|c| {
            let p = point(c[0].into(), c[1].into());
            if !pierced {
                return p;
            }
            // A crater: the corner sinks to the far side of the ball.
            let mut deep: f64 = 0.0;
            for (m, r) in &self.part.holes {
                let d2 = (m[u] - p[u]).powi(2) + (m[v] - p[v]).powi(2);
                if d2 < r * r {
                    let inward = if far { plane - m[axis] } else { m[axis] - plane };
                    deep = deep.max(inward + (r * r - d2).sqrt());
                }
            }
            tone *= 1.0 - (deep * 0.004).clamp(0.0, 0.12) as f32;
            let mut q = p;
            q[axis] += if far { -deep } else { deep };
            q
        });
        if !pierced && far_off < 2.0 * NEAR_M {
            // Floor of the pits, one block down: seen from the last real
            // blocks through the notch where these faces begin.
            let floor = corners.map(|mut p| {
                p[axis] += if far { -1.0 } else { 1.0 };
                p
            });
            self.quad(floor, base.map(|c| c * tone * 0.9), glow, 0.0);
        }
        self.quad(corners, base.map(|c| c * tone), glow, 0.0);
    }

    fn bricks(&mut self, body: u64, index: usize) {
        let n = (NEAR_M / f64::from(BRICK)).ceil() as i32;
        let middle = self.eye.floor().as_ivec3().div_euclid(IVec3::splat(BRICK));
        for d in (-n..=n).flat_map(|x| (-n..=n).flat_map(move |y| (-n..=n).map(move |z| IVec3::new(x, y, z)))) {
            let lo = (middle + d) * BRICK;
            let hi = lo + BRICK;
            if lo.cmpge(self.part.hi).any() || hi.cmple(self.part.lo).any() {
                continue;
            }
            let close = self.eye.clamp(lo.as_dvec3(), hi.as_dvec3()).distance(self.eye);
            if close > NEAR_M {
                continue;
            }
            BRICKS.with(|known| {
                let mut known = known.borrow_mut();
                if known.len() > 1500 {
                    known.clear();
                }
                let made = known.entry((body, index, lo)).or_insert_with(|| (self.part.revision, brick(self.part, lo)));
                if made.0 != self.part.revision {
                    *made = (self.part.revision, brick(self.part, lo));
                }
                for f in &made.1 {
                    let at = DVec3::new(f.at[0].into(), f.at[1].into(), f.at[2].into());
                    let front = at[f.axis] + f64::from(u8::from(f.far));
                    // Faces turned away are never seen.
                    if if f.far { self.eye[f.axis] < front - 3.0 } else { self.eye[f.axis] > front + 3.0 } {
                        continue;
                    }
                    let (u, v) = ((f.axis + 1) % 3, (f.axis + 2) % 3);
                    let corner = |x: f64, y: f64| {
                        let mut p = at;
                        p[f.axis] = front;
                        p[u] += x;
                        p[v] += y;
                        p
                    };
                    let light = shade(f.axis, f.far);
                    self.quad([corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], f.color.map(|c| c * light), f.glow, if f.glow > 0.0 { 0.0 } else { ROCK });
                }
            });
        }
    }
}

fn body(mesh: &mut Mesh, c: &Colossus, eye: DVec3, origin: DVec3, basis: Basis) {
    for (i, part) in c.parts.iter().enumerate() {
        let frame = part.frame;
        let base = local(frame.at, origin, basis).as_dvec3();
        let turn = frame.axes.map(|v| DVec3::new(v.dot(basis.0), v.dot(basis.1), v.dot(basis.2)));
        let place = |p: DVec3| (base + turn[0] * p.x + turn[1] * p.y + turn[2] * p.z).as_vec3();
        let mut draw = Draw { mesh, part, eye: frame.local(eye), place: &place };
        for axis in 0..3 {
            for far in [false, true] {
                let plane = f64::from(if far { part.hi[axis] } else { part.lo[axis] });
                // Ten metres of slack: the camera may stand behind the body.
                if if far { draw.eye[axis] < plane - 10.0 } else { draw.eye[axis] > plane + 10.0 } {
                    continue;
                }
                let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                draw.tile(axis, far, [part.lo[u], part.lo[v]], [part.hi[u], part.hi[v]]);
            }
        }
        draw.bricks(c.key, i);
    }
}

pub fn add(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: Basis) {
    for c in &game.colossi {
        body(mesh, c, game.astronaut, origin, basis);
    }
    for d in &game.wild.debris {
        if d.at.distance_squared(origin) < 160.0 * 160.0 {
            mesh.block(Vec3::ZERO, Vec3::splat(0.8), voxel_color(d.block.id), |p| local(d.at + p.as_dvec3(), origin, basis));
        }
    }
    for f in &game.wild.falls {
        for (at, block) in &f.blocks {
            let up = at.normalize();
            let (east, north) = crate::universe::v10::frame(up);
            mesh.block(Vec3::ZERO, Vec3::splat(0.99), voxel_color(block.id), |p| {
                local(*at - up * f.down + east * f64::from(p.x) + up * f64::from(p.y) + north * f64::from(p.z), origin, basis)
            });
        }
    }
    for p in &game.war.pools {
        if p.at.distance_squared(origin) > 300.0 * 300.0 {
            continue;
        }
        let up = p.at.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        // A disc in strips, drying from the rim inwards.
        let r = (p.radius * (p.left / 20.0).min(1.0)) as f32;
        for k in -3..=3 {
            let z = k as f32 * r * 2.0 / 7.0;
            let wide = (r * r - z * z).max(0.0).sqrt() * 2.0;
            mesh.creature_block(Vec3::new(0.0, 0.04, z), Vec3::new(wide, 0.05, r * 2.0 / 7.0), crate::game::warfare::BLOOD, 0.0, 0.12, |q| {
                local(p.at + east * f64::from(q.x) + up * f64::from(q.y) + north * f64::from(q.z), origin, basis)
            });
        }
    }
    for (at, size) in &game.heavens.rocks {
        let up = at.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let s = *size as f32 * 0.8;
        for (turn, k) in [(0.4_f32, 1.0_f32), (1.3, 0.85)] {
            let spin = glam::Quat::from_euler(glam::EulerRot::XYZ, turn, turn * 2.0, turn * 0.7);
            mesh.creature_block(Vec3::ZERO, Vec3::splat(s * k), [0.95, 0.62, 0.34], 0.0, 0.75, |q| {
                let q = spin * q;
                local(*at + east * f64::from(q.x) + up * f64::from(q.y) + north * f64::from(q.z), origin, basis)
            });
        }
    }
    for r in &game.war.rockets {
        use crate::game::warfare::Load;
        let ahead = r.vel.normalize_or_zero();
        let up = r.at.normalize();
        let side = ahead.cross(up).try_normalize().unwrap_or_else(|| ahead.any_orthonormal_vector());
        let top = side.cross(ahead);
        let place = |q: Vec3| local(r.at + side * f64::from(q.x) + top * f64::from(q.y) + ahead * f64::from(q.z), origin, basis);
        match r.load {
            Load::Charge(arsenal::LAVA) => mesh.creature_block(Vec3::ZERO, Vec3::splat(0.9), [1.0, 0.36, 0.08], 0.0, 0.95, place),
            Load::Charge(k) => {
                let tint = arsenal::CHARGES[k].tint;
                let w = if r.mine { 0.16 } else { 0.12 };
                mesh.creature_block(Vec3::ZERO, Vec3::new(w, w, w * 5.0), [0.78, 0.80, 0.80], 0.0, 0.0, place);
                mesh.creature_block(Vec3::Z * w * 2.9, Vec3::new(w * 0.7, w * 0.7, w), tint, 0.0, 0.3, place);
                mesh.creature_block(Vec3::Z * w * -2.2, Vec3::new(w * 2.6, w * 0.25, w), tint, 0.0, 0.0, place);
                mesh.creature_block(Vec3::Z * w * -2.2, Vec3::new(w * 0.25, w * 2.6, w), tint, 0.0, 0.0, place);
            }
            Load::Frost => mesh.creature_block(Vec3::ZERO, Vec3::new(0.22, 0.22, 0.6), [0.6, 0.9, 1.0], 0.0, 0.95, place),
            Load::Fire => {}
        }
    }
    for t in &game.wild.thrown {
        let up = t.at.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let (tint, size) = match t.kind {
            k if k >= 100 => (arsenal::element((k - 100) as u8).flame, [0.28, 0.75]),
            arsenal::NUCLEAR => (arsenal::CHARGES[t.kind].tint, [0.9, 1.9]),
            k => (arsenal::CHARGES[k].tint, [0.42, 0.55]),
        };
        let blink = if t.kind < 100 && (t.fuse * 6.0).sin() > 0.0 { 1.2 } else { 0.0 };
        for (y, w, h, color, glow) in [(0.45, 1.0, 0.9, tint, 0.0), (0.45, 1.06, 0.18, [0.07, 0.07, 0.08], 0.0), (0.98, 0.4, 0.14, [1.0, 0.35, 0.15], blink)] {
            mesh.creature_block(Vec3::new(0.0, y * size[1], 0.0), Vec3::new(w * size[0], h * size[1], w * size[0]), color, 0.0, glow, |p| {
                local(t.at - up * 0.2 + east * f64::from(p.x) + up * f64::from(p.y) + north * f64::from(p.z), origin, basis)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulation::colossus::KINDS;

    #[test]
    fn the_largest_body_stays_a_small_mesh_near_and_far() {
        for kind in KINDS {
            let c = Colossus::new(kind, 3, DVec3::X * 4.0e6, DVec3::Y, 4.0e6);
            let basis = (DVec3::Y, DVec3::X, DVec3::Z);
            let leg = &c.parts[c.parts.len() - 2];
            for far in [3.0, 60.0, 6000.0] {
                let eye = leg.frame.world((leg.lo + leg.hi).as_dvec3() * 0.5 + DVec3::Z * (f64::from(leg.hi.z - leg.lo.z) * 0.5 + far));
                let mut mesh = Mesh::default();
                body(&mut mesh, &c, eye, eye, basis);
                let t = std::time::Instant::now();
                let mut mesh2 = Mesh::default();
                body(&mut mesh2, &c, eye, eye, basis);
                println!("BODY {kind:?} at {far} m: {} quads, {:.2} ms", mesh.vertices.len() / 4, t.elapsed().as_secs_f64() * 1000.0);
                assert!(mesh.vertices.len() / 4 > 20 && mesh.vertices.len() / 4 < 40_000);
                assert!(mesh.vertices.iter().all(|v| v.position.iter().all(|x| x.is_finite())));
            }
        }
    }
}

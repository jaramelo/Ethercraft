//! Shared box-vs-voxel collision for the astronaut and fauna (the Horizon
//! `VoxelShape`/`move_entity` idea adapted to a spherical world).
//!
//! A body is an upright box in the local tangent frame `(axis_a, up, axis_b)`.
//! Voxels are 1 m cells, so sampling the box with a lattice whose spacing is
//! at most `MAX_SPACING_M` and that always includes the faces hits every cell
//! the box overlaps. Movement resolves per tangent axis (largest first) so a
//! blocked diagonal slides along the wall instead of stopping dead.
use glam::DVec3;

/// Sample spacing; must stay below the 1 m voxel size.
const MAX_SPACING_M: f64 = 0.45;
/// Skin kept off faces so standing flush against a wall/floor is not a hit.
const SKIN_M: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Half extent along both tangent axes.
    pub half_width: f64,
    pub height: f64,
}

/// Local tangent frame at a position on the sphere.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub up: DVec3,
    pub a: DVec3,
    pub b: DVec3,
}

impl Frame {
    pub fn at(position: DVec3, axis_a: DVec3, axis_b: DVec3) -> Self {
        let up = position.normalize();
        // Re-orthogonalise so the box stays square on any cube face.
        let a = (axis_a - up * axis_a.dot(up)).normalize_or_zero();
        let b = up.cross(a).normalize_or_zero();
        let b = if b.dot(axis_b) < 0.0 { -b } else { b };
        Self { up, a, b }
    }
}

fn lattice(lo: f64, hi: f64) -> impl Iterator<Item = f64> {
    let span = (hi - lo).max(0.0);
    let n = (span / MAX_SPACING_M).ceil().max(1.0) as usize;
    (0..=n).map(move |i| lo + span * i as f64 / n as f64)
}

impl Body {
    /// Does the box whose feet centre is `feet` (with `lift` metres raised)
    /// overlap any solid cell?
    pub fn overlaps(&self, feet: DVec3, frame: Frame, solid: &impl Fn(DVec3) -> bool) -> bool {
        let w = self.half_width - SKIN_M;
        for h in lattice(SKIN_M, self.height - SKIN_M) {
            for x in lattice(-w, w) {
                for z in lattice(-w, w) {
                    if solid(feet + frame.up * h + frame.a * x + frame.b * z) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Moves the feet by a tangent displacement, axis by axis (larger
    /// component first), returning the furthest free position. `step_up`
    /// allows climbing a ledge of that height when an axis is blocked.
    pub fn slide(
        &self,
        feet: DVec3,
        frame: Frame,
        delta: DVec3,
        step_up: f64,
        solid: &impl Fn(DVec3) -> bool,
    ) -> DVec3 {
        let da = frame.a * delta.dot(frame.a);
        let db = frame.b * delta.dot(frame.b);
        let order = if da.length_squared() >= db.length_squared() {
            [da, db]
        } else {
            [db, da]
        };
        let mut at = feet;
        for part in order {
            if part.length_squared() < 1e-14 {
                continue;
            }
            let moved = at + part;
            if !self.overlaps(moved, frame, solid) {
                at = moved;
            } else if step_up > 0.0 && !self.overlaps(moved + frame.up * step_up, frame, solid) {
                at = moved + frame.up * step_up;
            }
        }
        at
    }
}

/// What one step of `Body::walk` ran into.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Contact {
    pub grounded: bool,
    /// A wall too tall to hop stopped it.
    pub blocked: bool,
}

/// Apex of an animal's hop: clears one block at any gravity.
const HOP_M: f64 = 1.25;

impl Body {
    /// One step of a legged animal: slides along walls, hops one-block
    /// ledges and falls. `fall` is its vertical speed (up is positive).
    pub fn walk(&self, feet: &mut DVec3, fall: &mut f64, frame: Frame, velocity: DVec3, gravity: f64, dt: f64, solid: &impl Fn(DVec3) -> bool) -> Contact {
        if self.overlaps(*feet, frame, solid) {
            // Spawned or walled into blocks: the nearest free spot.
            let free = (0..=5).flat_map(|h| (0..9).map(move |i| (h, i))).find_map(|(h, i)| {
                let (sin, cos) = (f64::from(i) * std::f64::consts::FRAC_PI_4).sin_cos();
                let side = if i == 8 { 0.0 } else { 0.6 };
                let at = *feet + frame.up * (f64::from(h) * 0.5) + (frame.a * cos + frame.b * sin) * side;
                (!self.overlaps(at, frame, solid)).then_some(at)
            });
            match free {
                Some(at) => *feet = at,
                None => return Contact { grounded: true, blocked: true },
            }
        }
        let floor = |feet: DVec3, drop: f64| {
            // The whole sole, as wide as `overlaps` sees it: an edge left out
            // would sink beside a ledge.
            let w = self.half_width - SKIN_M;
            lattice(-w, w)
                .flat_map(|x| lattice(-w, w).map(move |z| (x, z)))
                .filter_map(|(x, z)| {
                    let foot = (feet + frame.a * x + frame.b * z).normalize();
                    // A corner already inside a block is a wall, not a floor.
                    let from = feet.length() + 0.05;
                    (!solid(foot * from)).then(|| ground_top(foot, from, from - drop - 0.3, solid)).flatten()
                })
                .fold(None, |best: Option<f64>, r| Some(best.map_or(r, |b| b.max(r))))
        };
        let stands = |feet: DVec3| floor(feet, 0.06).is_some_and(|r| r >= feet.length() - 0.06);
        let grounded = *fall <= 0.0 && stands(*feet);
        let delta = velocity * dt;
        let moved = self.slide(*feet, frame, delta, if grounded { 0.55 } else { 0.0 }, solid);
        let mut contact = Contact::default();
        if delta.length() > 1e-4 && (moved - *feet).dot(delta) < delta.length_squared() * 0.5 {
            let high = *feet + frame.up * 1.06;
            let ahead = high + delta.normalize() * 0.5;
            if grounded && !self.overlaps(high, frame, solid) && !self.overlaps(ahead, frame, solid) {
                *fall = (2.0 * gravity * HOP_M).sqrt();
            } else {
                contact.blocked = grounded;
            }
        }
        *feet = moved;
        if grounded && *fall <= 0.0 && stands(moved) {
            *fall = 0.0;
        } else {
            let rise = (*fall - gravity * dt * 0.5) * dt;
            *fall = (*fall - gravity * dt).max(-50.0);
            let r = moved.length();
            if rise > 0.0 {
                if self.overlaps(moved + frame.up * rise, frame, solid) {
                    *fall = 0.0;
                } else {
                    *feet = moved + frame.up * rise;
                }
            } else {
                match floor(moved, -rise) {
                    Some(top) if top >= r + rise => {
                        *feet = moved.normalize() * (top + 0.02);
                        *fall = 0.0;
                    }
                    _ => *feet = moved + frame.up * rise,
                }
            }
        }
        contact.grounded = *fall == 0.0;
        contact
    }

    /// Can it go that way: level, one block up, or a drop of up to `drop`
    /// metres that does not end in liquid?
    pub fn passable(&self, feet: DVec3, frame: Frame, direction: DVec3, drop: f64, solid: &impl Fn(DVec3) -> bool, liquid: &impl Fn(DVec3) -> bool) -> bool {
        let probe = feet + direction * (self.half_width + 0.6);
        let step = if !self.overlaps(probe, frame, solid) {
            0.0
        } else if !self.overlaps(probe + frame.up * 1.06, frame, solid) {
            1.06
        } else {
            return false;
        };
        let r = feet.length() + step;
        ground_top(probe.normalize(), r + 0.05, r - step - drop, solid)
            .is_some_and(|top| !liquid(probe.normalize() * (top + 0.2)))
    }

    /// `direction`, or the closest turn off it that is passable. `side`
    /// (+1/-1) is the flank tried first, so it does not dither at a wall.
    pub fn detour(&self, feet: DVec3, frame: Frame, direction: DVec3, side: f64, drop: f64, solid: &impl Fn(DVec3) -> bool, liquid: &impl Fn(DVec3) -> bool) -> Option<DVec3> {
        [0.0, 0.7, -0.7, 1.4, -1.4, 2.2, -2.2, std::f64::consts::PI]
            .into_iter()
            .map(|a| glam::DQuat::from_axis_angle(frame.up, a * side) * direction)
            .find(|d| self.passable(feet, frame, *d, drop, solid, liquid))
    }
}

impl Frame {
    /// Square to the blocks: on a cube face they turn up to 45 degrees
    /// against east/north, and a turned box catches on flat walls.
    pub fn on_grid(grid: crate::voxel::cubesphere::Grid, position: DVec3) -> Self {
        let cell = grid.locate(position);
        let origin = grid.direction(cell.face, cell.a, cell.b);
        Self::at(position, grid.direction(cell.face, cell.a + 1.0, cell.b) - origin, grid.direction(cell.face, cell.a, cell.b + 1.0) - origin)
    }
}

/// Exact-ish top of the solid column under `direction`, refining a coarse
/// radial scan by bisection to a few centimetres.
pub fn ground_top(
    direction: DVec3,
    from_r: f64,
    to_r: f64,
    solid: &impl Fn(DVec3) -> bool,
) -> Option<f64> {
    let mut r = from_r;
    while r >= to_r {
        if solid(direction * r) {
            let (mut lo, mut hi) = (r, r + 0.25);
            for _ in 0..4 {
                let mid = (lo + hi) * 0.5;
                if solid(direction * mid) {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some(hi);
        }
        r -= 0.25;
    }
    None
}

/// Soft separation between two upright cylinders on the ground plane:
/// returns how far `a` must move (tangentially) to stop overlapping `b`.
pub fn separation(a: DVec3, a_radius: f64, b: DVec3, b_radius: f64) -> DVec3 {
    let up = a.normalize();
    let d = a - b;
    let flat = d - up * d.dot(up);
    let gap = a_radius + b_radius - flat.length();
    if gap <= 0.0 || d.dot(up).abs() > 2.0 {
        return DVec3::ZERO;
    }
    flat.try_normalize()
        .unwrap_or_else(|| up.any_orthonormal_vector())
        * gap
}

#[cfg(test)]
mod tests {
    use super::*;

    // Flat world: "up" is +Y near (0, R, 0); a wall of solid x >= 2.
    const R: f64 = 1000.0;
    fn frame() -> Frame {
        Frame::at(DVec3::new(0.0, R, 0.0), DVec3::X, DVec3::Z)
    }
    fn wall(p: DVec3) -> bool {
        p.y < R || p.x >= 2.0
    }
    const BODY: Body = Body {
        half_width: 0.3,
        height: 1.8,
    };

    #[test]
    fn standing_on_a_floor_is_not_an_overlap() {
        assert!(!BODY.overlaps(DVec3::new(0.0, R, 0.0), frame(), &wall));
    }

    #[test]
    fn thin_corner_contact_is_detected() {
        // Only the box's edge (x = 1.7 + 0.3) reaches the wall cell.
        assert!(BODY.overlaps(DVec3::new(1.75, R, 0.0), frame(), &wall));
        assert!(!BODY.overlaps(DVec3::new(1.65, R, 0.0), frame(), &wall));
    }

    #[test]
    fn diagonal_into_wall_slides_along_it() {
        let start = DVec3::new(1.6, R, 0.0);
        let end = BODY.slide(start, frame(), DVec3::new(0.5, 0.0, 0.5), 0.0, &wall);
        assert!(end.x < 1.7, "must not enter the wall");
        assert!((end.z - 0.5).abs() < 1e-9, "must keep sliding along z");
    }

    #[test]
    fn step_up_climbs_a_half_block() {
        let slab = |p: DVec3| p.y < R || (p.x >= 1.0 && p.y < R + 0.5);
        let end = BODY.slide(
            DVec3::new(0.6, R, 0.0),
            frame(),
            DVec3::X * 0.3,
            0.55,
            &slab,
        );
        assert!(end.y > R + 0.5 && end.x > 0.85);
    }

    #[test]
    fn ground_top_is_refined() {
        let floor = |p: DVec3| p.length() < R + 0.6;
        let top = ground_top(DVec3::Y, R + 2.0, R - 2.0, &floor).unwrap();
        assert!((top - (R + 0.6)).abs() < 0.02, "{top}");
    }

    fn stroll(secs: f64, start: DVec3, gravity: f64, solid: impl Fn(DVec3) -> bool) -> (DVec3, f64, f64) {
        let (mut feet, mut fall, mut worst, mut top) = (start, 0.0, 0.0_f64, 0.0_f64);
        for _ in 0..(secs * 20.0) as usize {
            let before = feet.length();
            let square = Frame::at(feet, DVec3::X, DVec3::Z);
            BODY.walk(&mut feet, &mut fall, square, DVec3::X * 1.5, gravity, 0.05, &solid);
            assert!(!BODY.overlaps(feet, Frame::at(feet, DVec3::X, DVec3::Z), &solid), "inside a block at {feet}");
            worst = worst.max(before - feet.length());
            top = top.max(feet.length() - R);
        }
        (feet, worst, top)
    }

    #[test]
    fn walkers_hop_one_block_stop_at_two_and_fall_by_gravity() {
        let start = DVec3::new(0.0, R, 0.0);
        for gravity in [5.0, 32.0, 70.0] {
            let ledge = |p: DVec3| p.length() < R + f64::from(u8::from(p.x >= 2.0));
            let (at, _, top) = stroll(6.0, start, gravity, ledge);
            assert!(at.x > 3.0 && at.length() > R + 0.9 && top < 1.4, "g {gravity}: {at} {top}");
            let (at, ..) = stroll(6.0, start, gravity, |p| p.length() < R + 2.0 * f64::from(u8::from(p.x >= 2.0)));
            assert!(at.x < 1.8 && at.y < R + 0.1, "g {gravity}: climbed a wall {at}");
        }
        // Off a 6 m cliff: it falls over many steps instead of teleporting.
        let (at, worst, _) = stroll(8.0, start, 32.0, |p| p.length() < R - 6.0 * f64::from(u8::from(p.x >= 2.0)));
        assert!(at.y < R - 5.8 && worst < 1.2, "{at} {worst}");
    }

    #[test]
    fn detours_go_round_walls_and_never_off_cliffs_or_into_water() {
        let at = DVec3::new(1.3, R, 0.0);
        let dry = |_: DVec3| false;
        let go = |solid: &dyn Fn(DVec3) -> bool, wet: &dyn Fn(DVec3) -> bool| BODY.detour(at, frame(), DVec3::X, 1.0, 2.2, &|p| solid(p), &|p| wet(p));
        assert!(go(&wall, &dry).is_some_and(|d| d.x < 0.3));
        assert!(go(&|p| p.y < R && p.x < 1.9, &dry).is_some_and(|d| d.x < 0.3));
        assert!(go(&|p| p.y < R - f64::from(u8::from(p.x > 1.9)), &|p| p.x > 1.9 && p.y < R).is_some_and(|d| d.x < 0.3));
        assert_eq!(go(&|p| p.y < R, &dry), Some(DVec3::X));
    }

    #[test]
    fn a_body_walled_into_blocks_gets_out() {
        let solid = |p: DVec3| p.y < R || p.x > 0.1 && p.y < R + 2.0;
        let (mut feet, mut fall) = (DVec3::new(0.0, R, 0.0), 0.0);
        BODY.walk(&mut feet, &mut fall, frame(), DVec3::ZERO, 32.0, 0.05, &solid);
        assert!(!BODY.overlaps(feet, frame(), &solid));
    }

    #[test]
    fn overlapping_bodies_push_apart() {
        let a = DVec3::new(0.2, R, 0.0);
        let push = separation(a, 0.3, DVec3::new(0.0, R, 0.0), 0.4);
        assert!(push.x > 0.0 && (push.length() - 0.5).abs() < 1e-6);
        assert_eq!(
            separation(a, 0.3, DVec3::new(5.0, R, 0.0), 0.4),
            DVec3::ZERO
        );
    }
}

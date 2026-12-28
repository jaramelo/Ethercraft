//! Sound in closed places: rays walked through the real voxels, bouncing off
//! the walls, and the notes a room holds. Knows nothing of the game.
use crate::core::seed::{mix64, unit_float};
use glam::DVec3;

/// Metres between two looks along a ray.
const STEP: f64 = 0.4;
const MAX_BOUNCES: u8 = 6;
/// Farthest wall a room is measured to.
pub const FAR_M: f64 = 60.0;

/// One straight run of a ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub from: DVec3,
    pub to: DVec3,
    /// Metres walked before this run.
    pub path: f64,
    pub bounces: u8,
    /// It ended on a wall rather than dying out.
    pub hit: bool,
}

impl Run {
    pub fn length(&self) -> f64 {
        self.from.distance(self.to)
    }

    /// Distance walked when passing closest to `p`, and how close that is.
    pub fn nearest(&self, p: DVec3) -> (f64, f64) {
        let d = self.to - self.from;
        let t = ((p - self.from).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        (self.path + t * d.length(), p.distance(self.from + d * t))
    }
}

/// Metres free ahead, up to `most`. `wall` answers None where nothing is known,
/// which stops the sound without an echo.
fn free(from: DVec3, way: DVec3, most: f64, wall: &impl Fn(DVec3) -> Option<bool>) -> (f64, bool) {
    let mut walked = 0.0;
    while walked < most {
        let next = (walked + STEP).min(most);
        match wall(from + way * next) {
            Some(false) => walked = next,
            Some(true) => return (walked, true),
            None => return (walked, false),
        }
    }
    (most, false)
}

/// Like `free`, to the centimetre: the note of a room hangs on its size.
fn measure(from: DVec3, way: DVec3, most: f64, wall: &impl Fn(DVec3) -> Option<bool>) -> (f64, bool) {
    let (mut open, hit) = free(from, way, most, wall);
    if !hit {
        return (open, false);
    }
    let mut shut = open + STEP;
    while shut - open > 0.01 {
        let half = (open + shut) * 0.5;
        if wall(from + way * half) == Some(false) { open = half } else { shut = half }
    }
    (open, true)
}

/// Follows ray `i` of `of`, spread evenly, for `reach` metres of path.
pub fn follow(from: DVec3, i: u32, of: u32, reach: f64, salt: u64, wall: &impl Fn(DVec3) -> Option<bool>) -> Vec<Run> {
    let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / f64::from(of);
    let turn = f64::from(i) * 2.399_963;
    let flat = (1.0 - z * z).sqrt();
    let mut way = DVec3::new(flat * turn.cos(), flat * turn.sin(), z);
    let (mut at, mut path) = (from, 0.0);
    let mut runs = Vec::new();
    for bounces in 0..=MAX_BOUNCES {
        let (length, hit) = free(at, way, reach - path, wall);
        let to = at + way * length;
        runs.push(Run { from: at, to, path, bounces, hit });
        path += length;
        if !hit || path >= reach - STEP {
            break;
        }
        // The side the rock is on, from the cells around the point of impact.
        let mut normal = DVec3::ZERO;
        for n in 0..14_u32 {
            let d = if n < 6 {
                [DVec3::X, DVec3::NEG_X, DVec3::Y, DVec3::NEG_Y, DVec3::Z, DVec3::NEG_Z][n as usize]
            } else {
                let sign = |b: u32| if (n - 6) >> b & 1 == 0 { 1.0 } else { -1.0 };
                DVec3::new(sign(0), sign(1), sign(2)).normalize()
            };
            if wall(to + d * 0.8) == Some(false) {
                normal += d;
            }
        }
        let normal = normal.try_normalize().unwrap_or(-way);
        // Rough rock: half mirror, half scatter.
        let dice = |k: u64| unit_float(mix64(salt ^ u64::from(i) << 8 ^ u64::from(bounces) << 4 ^ k)) - 0.5;
        let scatter = DVec3::new(dice(1), dice(2), dice(3));
        let mirror = way - normal * 2.0 * way.dot(normal);
        way = (mirror + scatter * 0.8).normalize_or(normal);
        if way.dot(normal) < 0.05 {
            way = (way + normal * (0.1 - way.dot(normal))).normalize_or(normal);
        }
        at = to;
    }
    runs
}

/// Room around a listener: its height and its longest and shortest width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub sizes: [f64; 3],
}

impl Room {
    /// None in the open, where the sound goes away.
    pub fn around(at: DVec3, up: DVec3, wall: &impl Fn(DVec3) -> Option<bool>) -> Option<Self> {
        let (a, b) = up.any_orthonormal_pair();
        let across = |d: DVec3| {
            let ((x, near), (y, far)) = (measure(at, d, FAR_M, wall), measure(at, -d, FAR_M, wall));
            (x + y, near && far)
        };
        let (height, roofed) = across(up);
        if !roofed {
            return None;
        }
        let mut widths: Vec<f64> = (0..6)
            .filter_map(|i| {
                let turn = f64::from(i) * std::f64::consts::PI / 6.0;
                let (m, closed) = across(a * turn.cos() + b * turn.sin());
                closed.then_some(m)
            })
            .collect();
        widths.sort_by(f64::total_cmp);
        // Open on most sides: an arch or a ledge, not a room.
        (widths.len() >= 3).then(|| Self { sizes: [height.max(1.0), widths[widths.len() - 1].max(1.0), widths[0].max(1.0)] })
    }

    /// Notes held between opposite walls, Hz: one for each size, c / 2L.
    pub fn notes(&self, sound_m_s: f64) -> [f64; 3] {
        self.sizes.map(|l| sound_m_s / (2.0 * l))
    }

    /// The note of the room closest to `hz` that a player of notes within
    /// `span` can reach, and the way to it in semitones. A room too large for
    /// it answers in an octave of its note; None when it is too small.
    pub fn closest(&self, hz: f64, sound_m_s: f64, span: (f64, f64)) -> Option<(f64, f64)> {
        self.notes(sound_m_s)
            .into_iter()
            .map(|n| n * 2.0_f64.powf((span.0 / n).log2().ceil().max(0.0)))
            .filter(|n| *n <= span.1)
            .map(|n| (n, 12.0 * (n / hz).log2()))
            .min_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
    }
}

/// Is `to` out of sight from `from`?
pub fn hidden(from: DVec3, to: DVec3, wall: &impl Fn(DVec3) -> Option<bool>) -> bool {
    let d = to - from;
    free(from, d.normalize_or_zero(), (d.length() - STEP).max(0.0), wall).1
}

/// The longest run in a place that cannot be seen from `from`: where to go.
pub fn hidden_way(from: DVec3, runs: &[Run], least: f64, wall: &impl Fn(DVec3) -> Option<bool>) -> Option<DVec3> {
    let mut best: Vec<&Run> = runs.iter().filter(|r| r.bounces > 0 && r.length() >= least).collect();
    best.sort_by(|a, b| b.length().total_cmp(&a.length()));
    best.into_iter().take(80).map(|r| (r.from + r.to) * 0.5).find(|p| p.distance(from) > least && hidden(from, *p, wall))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 12 x 8 x 6 room and, behind a door in its east wall and round a
    /// corner, a gallery 30 m long.
    fn cave(p: DVec3) -> Option<bool> {
        let inside = |lo: [f64; 3], hi: [f64; 3]| (0..3).all(|i| (lo[i]..hi[i]).contains(&p[i]));
        let open = inside([-6.0, -4.0, 0.0], [6.0, 4.0, 6.0]) || inside([5.9, -1.5, 0.0], [12.0, 1.5, 3.0]) || inside([9.0, -1.5, 0.0], [12.0, 30.0, 4.0]);
        Some(!open)
    }

    fn at() -> DVec3 {
        DVec3::new(-2.0, 2.5, 1.5)
    }

    #[test]
    fn a_room_holds_the_notes_of_its_sizes() {
        let room = Room::around(at(), DVec3::Z, &cave).unwrap();
        let [height, long, short] = room.sizes;
        assert!((5.0..=6.4).contains(&height) && (11.0..=16.0).contains(&long) && (7.0..=9.0).contains(&short), "{room:?}");
        let notes = room.notes(340.0);
        assert!((notes[0] - 340.0 / (2.0 * height)).abs() < 1e-9);
        let span = (5.0, 80.0);
        assert!(room.closest(notes[1], 340.0, span).unwrap().1.abs() < 1e-9);
        assert!(room.closest(notes[1] * 0.8, 340.0, span).unwrap().1 > 0.0, "the room is higher");
        // Too large, it answers an octave up; too small, not at all.
        assert_eq!(Room { sizes: [68.0; 3] }.closest(5.0, 340.0, span), Some((5.0, 0.0)));
        assert_eq!(Room { sizes: [40.0; 3] }.closest(8.5, 340.0, span), Some((8.5, 0.0)));
        assert_eq!(Room { sizes: [1.0; 3] }.closest(20.0, 340.0, span), None);
        // A hand's breadth aside, still the same room to a tenth of a semitone.
        for i in 0..40 {
            let moved = Room::around(at() + DVec3::new(0.02, 0.01, 0.0) * f64::from(i), DVec3::Z, &cave).unwrap();
            assert!((12.0 * (moved.sizes[0] / height).log2()).abs() < 0.1, "{moved:?}");
        }
        assert!(Room::around(at(), DVec3::Z, &|p: DVec3| Some(p.z < 0.0)).is_none(), "no echo in the open");
        assert!(Room::around(at(), DVec3::Z, &|_| None).is_none());
    }

    #[test]
    fn echoes_never_pass_through_rock_and_find_the_gallery() {
        let all = |reach: f64| (0..900).flat_map(|i| follow(at(), i, 900, reach, 7, &cave)).collect::<Vec<_>>();
        let (weak, strong) = (all(22.0), all(80.0));
        for r in &strong {
            // It may graze an edge between two looks, never cross a wall.
            let inside = (0..=200).filter(|k| cave(r.from.lerp(r.to, f64::from(*k) / 200.0)) == Some(true)).count();
            assert!(inside as f64 / 200.0 * r.length() < STEP, "{r:?}");
            assert!(r.path + r.length() <= 80.0 + 1e-6);
        }
        let deep = |runs: &[Run]| runs.iter().filter(|r| r.hit && r.to.y > 12.0).count();
        assert!(deep(&strong) > 10 && deep(&weak) == 0, "{} {}", deep(&strong), deep(&weak));
        let way = hidden_way(at(), &strong, 8.0, &cave).unwrap();
        assert!(way.x > 8.9 && way.y > 1.5, "{way}");
        assert_eq!(strong, all(80.0), "the same shout, the same echo");
    }

    #[test]
    fn a_run_knows_what_it_passes() {
        let r = Run { from: DVec3::ZERO, to: DVec3::X * 10.0, path: 5.0, bounces: 1, hit: true };
        assert_eq!(r.nearest(DVec3::new(4.0, 1.0, 0.0)), (9.0, 1.0));
        assert_eq!(r.nearest(DVec3::new(20.0, 0.0, 0.0)), (15.0, 10.0));
    }
}

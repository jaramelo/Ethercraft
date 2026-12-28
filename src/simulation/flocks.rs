//! Flocks that cross the sky: a wedge passing high, or a cloud of small birds
//! wheeling low. Scenery only: never saved, sent to other players or hit.
use crate::{core::seed::mix64, universe::{airtide::STRONG, v10::{frame, unit}}};
use glam::DVec3;

const MAX_FLOCKS: usize = 3;
const LEAVE_M: f64 = 330.0;

pub struct Bird {
    pub at: DVec3,
    pub velocity: DVec3,
    /// Wing beat, radians.
    pub beat: f64,
}

pub struct Flock {
    pub birds: Vec<Bird>,
    /// The first bird leads a V; otherwise everybody follows neighbours.
    pub wedge: bool,
    /// Wingspan, metres.
    pub span: f64,
    pub rgb: [f32; 3],
    /// What a cloud of birds wheels around.
    home: DVec3,
    age: f64,
    floor: f64,
    look: f64,
    /// Where a scare came from and the seconds it lasts.
    scare: Option<(DVec3, f64)>,
}

/// What the sky is like this frame.
pub struct Sky {
    pub player: DVec3,
    pub seed: u64,
    /// Calm daylight on a living world with air.
    pub open: bool,
    /// Noises: place and how far each carries.
    pub noises: Vec<(DVec3, f64)>,
    /// A strong magnetic source close by: birds that steer by the field
    /// end up wheeling over it.
    pub pole: Option<DVec3>,
    /// Wind of the tide: travellers ride it.
    pub wind: DVec3,
    /// The pressure falls: insects keep low, and small birds after them.
    pub low: bool,
}

#[derive(Default)]
pub struct Flocks {
    pub flocks: Vec<Flock>,
    wait: f64,
    count: u64,
}

impl Flocks {
    /// `floor(p)` is the radius of the land or sea under a point.
    pub fn tick(&mut self, dt: f64, sky: &Sky, floor: impl Fn(DVec3) -> f64) {
        self.wait -= dt;
        if self.wait <= 0.0 && sky.open && self.flocks.len() < MAX_FLOCKS {
            self.count += 1;
            let hash = mix64(sky.seed ^ self.count.wrapping_mul(0x4249_5244));
            let rush = if sky.wind.length() >= STRONG { 0.5 } else { 1.0 };
            self.wait = (12.0 + unit(hash, 1) * 25.0) * rush;
            self.flocks.push(Flock::new(hash, sky, &floor));
        }
        for f in &mut self.flocks {
            f.tick(dt, sky, &floor);
        }
        self.flocks.retain(|f| f.birds[0].at.distance(sky.player) < LEAVE_M);
    }
}

impl Flock {
    fn new(hash: u64, sky: &Sky, floor: &impl Fn(DVec3) -> f64) -> Self {
        let up = sky.player.normalize();
        let (east, north) = frame(up);
        let wedge = unit(hash, 2) < 0.45;
        let a = unit(hash, 3) * std::f64::consts::TAU;
        let mut away = east * a.cos() + north * a.sin();
        let ridden = wedge && sky.wind.length() >= STRONG;
        if ridden {
            away = -(sky.wind - up * sky.wind.dot(up)).normalize_or(-away);
        }
        let side = up.cross(away);
        let from = sky.player + away * if wedge { 280.0 } else { 170.0 };
        let home = sky.pole.unwrap_or(sky.player + away * 55.0 + side * (unit(hash, 4) - 0.5) * 80.0);
        let ground = floor(from);
        let start = from.normalize() * (ground + if wedge { 62.0 } else { 30.0 });
        // A wedge passes beside the astronaut and goes on.
        let course = if wedge { (side * (unit(hash, 5) - 0.5) * 0.5 - away).normalize() } else { -away };
        let shade = 0.10 + unit(mix64(sky.seed), 6) as f32 * 0.5;
        let tint = unit(mix64(sky.seed), 7) as f32 * 0.12;
        let count = if wedge { 7 + hash % 7 } else { 18 + hash % 13 };
        let birds = (0..count).map(|i| {
            let spread = |k: u64| (unit(hash, 30 + i * 3 + k) - 0.5) * 16.0;
            Bird { at: start + away * spread(0) + side * spread(1) + up * spread(2) * 0.4, velocity: course * 10.0, beat: unit(hash, 200 + i) * 6.0 }
        });
        Self {
            birds: birds.collect(),
            wedge,
            span: if wedge { 1.9 } else { 0.8 },
            rgb: [shade + tint, shade, (shade - tint * 0.5).max(0.03)],
            home,
            age: unit(hash, 8) * 50.0,
            floor: ground,
            look: 0.0,
            scare: None,
        }
    }

    fn tick(&mut self, dt: f64, sky: &Sky, floor: &impl Fn(DVec3) -> f64) {
        self.age += dt;
        let n = self.birds.len() as f64;
        let mid = self.birds.iter().map(|b| b.at).sum::<DVec3>() / n;
        let up = mid.normalize();
        self.look -= dt;
        if self.look <= 0.0 {
            // The land here and where they will be: they clear a hill in time.
            self.look = 0.5;
            self.floor = floor(mid).max(floor(mid + self.birds[0].velocity * 4.0));
        }
        let near = |at: DVec3, reach: f64| self.birds.iter().any(|b| b.at.distance(at) < reach);
        let heard = sky.noises.iter().find(|(at, reach)| near(*at, *reach)).map(|n| n.0);
        self.scare = match heard.or_else(|| near(sky.player, 9.0).then_some(sky.player)) {
            Some(at) => Some((at, 4.0)),
            None => self.scare.map(|(at, left)| (at, left - dt)).filter(|s| s.1 > 0.0),
        };
        let height = if self.wedge { 58.0 } else { let (level, sweep) = if sky.low { (14.0, 3.0) } else { (27.0, 7.0) }; level + (self.age * 0.21).sin() * sweep };
        let (east, north) = frame(up);
        let goal = if sky.open {
            let a = self.age * 0.16;
            self.home + (east * a.cos() + north * (a * 1.7).sin()) * 45.0
        } else {
            // Night or a storm: they leave.
            mid + (mid - sky.player) * 4.0
        };
        let flat = |v: DVec3| v - up * v.dot(up);
        let old: Vec<(DVec3, DVec3)> = self.birds.iter().map(|b| (b.at, b.velocity)).collect();
        let course = flat(old[0].1).normalize_or(east);
        for (i, b) in self.birds.iter_mut().enumerate() {
            let climb = ((self.floor + height - b.at.length()) * 0.35).clamp(-4.0, 6.0);
            let mut apart = DVec3::ZERO;
            let (mut sum, mut pace, mut mates) = (DVec3::ZERO, DVec3::ZERO, 0.0);
            for (j, (at, velocity)) in old.iter().enumerate().filter(|(j, _)| *j != i) {
                let gap = b.at - *at;
                let d = gap.length();
                let personal = self.span * 1.8;
                if d < personal {
                    // Two on the same spot part by their order.
                    apart += gap.normalize_or(if i > j { east } else { -east }) * (personal - d);
                }
                if d < 11.0 {
                    (sum, pace, mates) = (sum + *at, pace + *velocity, mates + 1.0);
                }
            }
            let (wish, top) = if let Some((from, left)) = self.scare {
                // Out and up, each its own way.
                let own = (i as f64 * 2.4).cos() * east + (i as f64 * 2.4).sin() * north;
                (flat(b.at - from).normalize_or(own) * 15.0 + own * 5.0 + up * left * 1.6, 17.0)
            } else if self.wedge {
                let lead = course * 11.0 + up * climb;
                if i == 0 {
                    (lead, 13.0)
                } else {
                    let row = i.div_ceil(2) as f64;
                    let side = up.cross(course) * if i % 2 == 0 { 1.0 } else { -1.0 };
                    let slot = old[0].0 - course * row * self.span * 1.3 + side * row * self.span * 1.15;
                    (old[0].1 + (slot - b.at) * 1.4, 16.0)
                }
            } else {
                let mates = f64::max(mates, 1.0);
                let toward = if sum == DVec3::ZERO { mid - b.at } else { sum / mates - b.at };
                let along = if pace == DVec3::ZERO { b.velocity } else { pace / mates };
                let pull = flat(goal - b.at).clamp_length_max(30.0) * 0.18;
                (along * 0.75 + toward * 0.5 + pull + (mid - b.at) * 0.12 + up * climb, 12.5)
            };
            let wish = (wish + apart * 3.0).clamp_length(7.0, top);
            b.velocity += (wish - b.velocity) * (1.0 - (-dt * 2.6).exp());
            b.at += (b.velocity + if self.wedge { sky.wind * 5.0 } else { DVec3::ZERO }) * dt;
            // Climbing takes strokes; going down they glide.
            let effort = (1.0 + b.velocity.dot(up) * 0.16).clamp(0.25, 1.9);
            b.beat += dt * effort * if self.wedge { 7.0 } else { 15.0 };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: f64 = 500_000.0;

    fn sky(open: bool, noise: f64) -> Sky {
        let player = DVec3::Y * R;
        Sky { player, seed: 7, open, noises: if noise > 0.0 { vec![(player, noise)] } else { vec![] }, pole: None, wind: DVec3::ZERO, low: false }
    }
    fn flock(wedge: bool) -> Flock {
        (0..99).map(|i| Flock::new(mix64(i), &sky(true, 0.0), &|_| R)).find(|f| f.wedge == wedge).unwrap()
    }
    fn spread(f: &Flock) -> f64 {
        let mid = f.birds.iter().map(|b| b.at).sum::<DVec3>() / f.birds.len() as f64;
        f.birds.iter().map(|b| b.at.distance(mid)).sum::<f64>() / f.birds.len() as f64
    }

    #[test]
    fn a_flock_keeps_together_apart_and_over_the_hills() {
        let hills = |p: DVec3| R + 30.0 * (p.x / 90.0).sin().max(0.0);
        for wedge in [false, true] {
            let mut f = flock(wedge);
            for i in 0..60 * 24 {
                f.tick(1.0 / 60.0, &sky(true, 0.0), &hills);
                if i < 300 {
                    continue;
                }
                assert!(spread(&f) < 24.0, "{wedge} {:.0}", spread(&f));
                for (k, b) in f.birds.iter().enumerate() {
                    assert!(b.at.is_finite() && b.at.length() > hills(b.at) + 5.0, "into the hill");
                    assert!(f.birds[..k].iter().all(|o| o.at.distance(b.at) > 0.15), "{wedge} {k} on top of another");
                }
            }
        }
    }

    #[test]
    fn travellers_ride_the_wind_and_small_birds_come_down_with_the_pressure() {
        let gale = Sky { wind: DVec3::X * 0.9, ..sky(true, 0.0) };
        let mut f = (0..99).map(|i| Flock::new(mix64(i), &gale, &|_| R)).find(|f| f.wedge).unwrap();
        assert!(f.birds[0].velocity.normalize().x > 0.7 && f.birds[0].at.x < 0.0, "comes from upwind");
        let from = f.birds[0].at.x;
        (0..60 * 10).for_each(|_| f.tick(1.0 / 60.0, &gale, &|_| R));
        assert!(f.birds[0].at.x - from > 120.0);
        let level = |low: bool| {
            let mut f = flock(false);
            let sky = Sky { low, ..sky(true, 0.0) };
            (0..60 * 25).for_each(|_| f.tick(1.0 / 60.0, &sky, &|_| R));
            f.birds.iter().map(|b| b.at.length() - R).sum::<f64>() / f.birds.len() as f64
        };
        assert!(level(true) + 6.0 < level(false), "{} {}", level(true), level(false));
    }

    #[test]
    fn a_wedge_flies_as_a_v() {
        let mut f = flock(true);
        for _ in 0..60 * 12 {
            f.tick(1.0 / 60.0, &sky(true, 0.0), &|_| R);
        }
        let lead = &f.birds[0];
        let up = lead.at.normalize();
        let d = lead.velocity.normalize();
        let sides: Vec<f64> = f.birds[1..].iter().map(|b| (b.at - lead.at).dot(up.cross(d))).collect();
        assert!(f.birds[1..].iter().all(|b| (b.at - lead.at).dot(d) < -1.0), "someone passed the leader");
        assert!(sides.iter().step_by(2).all(|s| *s < 0.0) && sides.iter().skip(1).step_by(2).all(|s| *s > 0.0), "{sides:?}");
    }

    #[test]
    fn noise_scatters_a_flock_and_night_empties_the_sky() {
        let mut f = flock(false);
        let run = |f: &mut Flock, s: &Sky, secs: usize| (0..60 * secs).for_each(|_| f.tick(1.0 / 60.0, s, &|_| R));
        run(&mut f, &sky(true, 0.0), 12);
        let (calm, before) = (spread(&f), f.birds[0].at.distance(DVec3::Y * R));
        run(&mut f, &sky(true, 400.0), 3);
        assert!(spread(&f) > calm * 1.3 && f.birds[0].at.distance(DVec3::Y * R) > before + 10.0);

        let mut all = Flocks::default();
        (0..60 * 60).for_each(|_| all.tick(1.0 / 60.0, &sky(true, 0.0), |_| R));
        assert!(!all.flocks.is_empty() && all.flocks.len() <= MAX_FLOCKS);
        (0..60 * 60).for_each(|_| all.tick(1.0 / 60.0, &sky(false, 0.0), |_| R));
        assert!(all.flocks.is_empty());
    }
}

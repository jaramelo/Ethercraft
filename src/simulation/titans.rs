//! Giants. A titan's place is a pure function of the world clock: it walks a
//! closed migration route around its slot with an exact number of strides, so
//! footprints repeat and nothing about it needs saving. Worms are the
//! opposite: they lie quiet until the ground shakes.
use crate::universe::{
    exobio::{self, Id, Plan},
    exobio_body::{self, Body},
    megaslots::{Slot, Use},
    v10::{frame, unit},
};
use glam::{DVec3, Vec3};
use std::{collections::HashMap, f64::consts::TAU, sync::Arc};

/// Share of a stride during which the foot is on the ground.
const STANCE: f64 = 0.75;

#[derive(Clone, Copy, Debug, Default)]
pub struct Leg {
    pub hip: DVec3,
    pub knee: DVec3,
    pub foot: DVec3,
    /// Which stride the foot is on; a change means it has just landed.
    stride: i64,
    #[cfg(test)]
    planted: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Pose {
    pub base: DVec3,
    pub right: DVec3,
    pub up: DVec3,
    pub forward: DVec3,
    pub legs: Vec<Leg>,
}

pub struct Titan {
    pub slot: Slot,
    pub id: Id,
    /// Largest dimension, metres.
    pub size: f64,
    pub body: Arc<Body>,
    pub pose: Pose,
    last: Option<Pose>,
    /// Blows that still yield something on this visit.
    pub yield_left: u32,
    ground: HashMap<(u8, i64), f64>,
}

/// What the astronaut meets when moving next to a titan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    Free,
    /// Standing height available: radius of the deck under the feet.
    Deck(f64),
    /// Holding on: climb, drifting this far sideways per metre so the grip
    /// follows a leaning leg.
    Rise(DVec3),
    /// Under an overhang: slide this way to get around it.
    Around(DVec3),
}

/// A foot that has just come down.
#[derive(Clone, Copy, Debug)]
pub struct Stomp {
    pub at: DVec3,
    pub radius: f64,
    pub size: f64,
    /// Radius of the print pressed into the ground.
    pub dent: f64,
    pub freezes: bool,
}

impl Titan {
    pub fn new(slot: Slot) -> Self {
        Self {
            id: slot.phylum,
            size: exobio::grown(slot.phylum, slot.hash),
            body: exobio_body::body(slot.phylum, slot.hash, false),
            slot,
            pose: Pose::default(),
            last: None,
            yield_left: 40,
            ground: HashMap::new(),
        }
    }

    /// Route radius and pace. Still giants (mountains, canyons) return 0.
    fn route(&self) -> (f64, f64) {
        match (self.slot.kind, exobio::get(self.id).plan) {
            (Use::Sky, _) => (900.0, 11.0),
            (Use::Sea, Plan::Hill) => (380.0, 1.2),
            (_, Plan::Walker(_) | Plan::Golem | Plan::Monolith) => (330.0, 2.5 + self.size * 0.005),
            _ => (0.0, 0.0),
        }
    }

    /// Body axes at route angle `a`; the height is filled in by the caller.
    fn axes(&self, radius_m: f64, a: f64) -> (DVec3, DVec3, DVec3, DVec3) {
        let (r, _) = self.route();
        let (east, north) = frame(self.slot.center.normalize());
        let up = (self.slot.center + (east * a.cos() + north * a.sin()) * r).normalize();
        let ahead = north * a.cos() - east * a.sin();
        let forward = (ahead - up * ahead.dot(up)).normalize();
        (up * radius_m, up.cross(forward).normalize(), up, forward)
    }

    fn sample(&mut self, key: (u8, i64), dir: DVec3, ground: &impl Fn(DVec3) -> f64) -> f64 {
        *self.ground.entry(key).or_insert_with(|| ground(dir))
    }

    /// Moves to world time `t` and reports the feet that landed since the
    /// last call. `ground` gives the relief radius along a direction.
    pub fn advance(&mut self, t: f64, radius_m: f64, ground: impl Fn(DVec3) -> f64) -> Vec<Stomp> {
        let (route, pace) = self.route();
        let hips = self.body.hips.clone();
        let lap = TAU * route;
        // A whole number of strides per lap: each foot lands on its old prints.
        let strides = (lap / (self.size * 0.17)).round().max(8.0);
        let offset = unit(self.slot.hash, 41) * TAU;
        let lap_at = if route > 0.0 { (t * pace / lap).rem_euclid(1.0) } else { 0.0 };
        let a = offset + lap_at * TAU;
        let (flat, right, up, forward) = self.axes(radius_m, a);
        let height = match self.slot.kind {
            Use::Sky => radius_m + self.slot.floor.max(0.0) + 230.0 + unit(self.slot.hash, 42) * 220.0 + (t * 0.05).sin() * 18.0,
            Use::Sea => {
                let draught = match exobio::get(self.id).plan {
                    Plan::Jelly => 0.80,
                    _ if exobio::get(self.id).latin == "Insulazoa" => 0.06,
                    _ => 0.02,
                };
                radius_m + self.slot.floor - self.size * draught + (t * 0.21).sin() * 1.2
            }
            _ if route == 0.0 => radius_m + self.slot.floor - self.size * 0.012,
            // Mean relief under the body, eased between 48 stations a lap.
            _ => {
                let s = lap_at * 48.0;
                let (i, f) = (s.floor() as i64, s.fract());
                let mut station = |k: i64| {
                    let k = k.rem_euclid(48);
                    if let Some(h) = self.ground.get(&(255, k)) {
                        return *h;
                    }
                    let (p, right, _, forward) = self.axes(radius_m, offset + k as f64 / 48.0 * TAU);
                    let w = self.size * 0.16;
                    let mean = [DVec3::ZERO, right * w, -right * w, forward * w, -forward * w]
                        .iter()
                        .map(|d| ground((p + *d).normalize()))
                        .sum::<f64>()
                        / 5.0;
                    self.ground.insert((255, k), mean);
                    mean
                };
                let (h0, h1) = (station(i), station(i + 1));
                h0 + (h1 - h0) * f * f * (3.0 - 2.0 * f)
            }
        };
        let base = flat.normalize() * height;
        let mut stomps = Vec::new();
        let mut legs = Vec::with_capacity(hips.len());
        for (i, hip) in hips.iter().enumerate() {
            let hip = hip.as_dvec3() * self.size;
            let world_hip = base + right * hip.x + up * hip.y + forward * hip.z;
            // Neighbours in a row and rows in a column step in turn.
            let gait = lap_at * strides + (i % 2) as f64 * 0.5 + (i / 2) as f64 * 0.31;
            let (k, f) = (gait.floor() as i64, gait.fract());
            let mut print = |k: i64| {
                let mid = (k as f64 + STANCE * 0.5 - (i % 2) as f64 * 0.5 - (i / 2) as f64 * 0.31) / strides;
                let (p, right, _, forward) = self.axes(radius_m, offset + mid * TAU);
                let splay = 1.0 + 0.5 * f64::from(self.body.stance);
                let dir = (p + right * hip.x * splay + forward * hip.z).normalize();
                dir * self.sample((i as u8, k.rem_euclid(strides as i64)), dir, &ground)
            };
            let planted = f < STANCE || route == 0.0;
            let foot = if planted {
                print(k)
            } else {
                let s = (f - STANCE) / (1.0 - STANCE);
                let e = s * s * (3.0 - 2.0 * s);
                let (from, to) = (print(k), print(k + 1));
                from + (to - from) * e + up * (s * std::f64::consts::PI).sin() * hip.y * 0.28
            };
            // The knee rises above the hip on splayed legs, bends forward on pillars.
            let out = (world_hip - base - up * (world_hip - base).dot(up)).normalize_or_zero();
            let knee = (world_hip + foot) * 0.5
                + if hips.len() >= 6 { out * hip.y * 0.34 + up * hip.y * 0.62 } else { forward * hip.y * 0.05 };
            let landed = self.pose.legs.get(i).is_some_and(|l: &Leg| l.stride != k);
            if landed {
                stomps.push(Stomp { at: foot, radius: self.leg_radius() * 1.5, size: self.size, dent: f64::from(exobio::profile(self.id, 0).terrain_deformation_radius), freezes: exobio::get(self.id).latin == "Glacier-Behemoth" });
            }
            legs.push(Leg { hip: world_hip, knee, foot, stride: k, #[cfg(test)] planted });
        }
        let next = Pose { base, right, up, forward, legs };
        self.last = (self.pose.up != DVec3::ZERO).then(|| std::mem::replace(&mut self.pose, next.clone()));
        self.pose = next;
        stomps
    }

    pub fn leg_radius(&self) -> f64 {
        self.size * if exobio::get(self.id).has(exobio::look::LONG) { 0.021 } else { 0.034 }
    }

    pub fn to_unit(&self, p: DVec3) -> Vec3 {
        let d = p - self.pose.base;
        (DVec3::new(d.dot(self.pose.right), d.dot(self.pose.up), d.dot(self.pose.forward)) / self.size).as_vec3()
    }

    fn near(&self, p: DVec3) -> bool {
        p.distance(self.pose.base) < self.size * 1.3 + 40.0
    }

    pub fn solid(&self, p: DVec3) -> bool {
        self.body.solid(self.to_unit(p)) || self.bone_at(p).is_some_and(|(d, _)| d < self.leg_radius())
    }

    /// Distance to the nearest leg bone and its direction, pointing up.
    fn bone_at(&self, p: DVec3) -> Option<(f64, DVec3)> {
        self.pose
            .legs
            .iter()
            .flat_map(|l| [(l.hip, l.knee), (l.knee, l.foot)])
            .map(|(a, b)| {
                let d = a - b;
                let near = b + d * ((p - b).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                (p.distance(near), d)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn rise(&self, p: DVec3) -> Contact {
        let up = p.normalize();
        let lean = self.bone_at(p).filter(|(d, _)| *d < self.leg_radius() + 2.5).map_or(DVec3::ZERO, |(_, d)| {
            let climb = d.dot(up);
            // Past 60 degrees it is a beam, not a trunk: climb straight.
            if climb.abs() < d.length() * 0.5 { DVec3::ZERO } else { (d - up * climb) / climb }
        });
        Contact::Rise(lean)
    }

    /// Where the feet at `feet` can go. `ahead` is the horizontal push of the
    /// controls (zero when idle).
    pub fn contact(&self, feet: DVec3, ahead: DVec3) -> Contact {
        if !self.near(feet) {
            return Contact::Free;
        }
        let up = feet.normalize();
        let chest = feet + up * 0.7;
        if self.solid(chest) {
            return self.rise(chest);
        }
        if ahead != DVec3::ZERO {
            let reach = ahead.normalize() * 1.6;
            let grip = self.solid(chest + reach) || self.solid(chest + reach + up * 2.4);
            if self.solid(feet + up * 2.6) {
                // Always to the flank: the short way out from under a body.
                return Contact::Around(self.pose.right * (feet - self.pose.base).dot(self.pose.right).signum());
            }
            if grip {
                return self.rise(chest);
            }
        }
        let u = self.to_unit(feet + up * 0.6);
        match self.body.top_below(u) {
            Some(top) => {
                let lift = (f64::from(top) * self.size) - (feet - self.pose.base).dot(self.pose.up);
                Contact::Deck(feet.length() + lift)
            }
            None => Contact::Free,
        }
    }

    /// The top of the body over its centre.
    pub fn back(&self) -> Option<DVec3> {
        let top = self.body.top_below(Vec3::new(0.0, 9.0, 0.0))?;
        Some(self.pose.base + self.pose.up * f64::from(top) * self.size)
    }

    /// Where a point fixed to the body has moved since the last frame.
    pub fn carry(&self, p: DVec3) -> DVec3 {
        let Some(old) = &self.last else { return p };
        let d = p - old.base;
        let (x, y, z) = (d.dot(old.right), d.dot(old.up), d.dot(old.forward));
        self.pose.base + self.pose.right * x + self.pose.up * y + self.pose.forward * z
    }

    /// First solid point along a ray and what it is made of.
    pub fn struck(&self, eye: DVec3, forward: DVec3, reach: f64) -> Option<(DVec3, u8)> {
        if !self.near(eye) {
            return None;
        }
        (0..=(reach * 4.0) as i32).map(|i| eye + forward * f64::from(i) * 0.25).find(|p| self.solid(*p)).map(|p| {
            let u = self.to_unit(p);
            (p, self.body.slot_at(u))
        })
    }

    /// Does the titan stand between `p` and the sun?
    pub fn shades(&self, p: DVec3, sun: DVec3) -> bool {
        let reach = self.size * 1.5;
        self.near(p) || p.distance(self.pose.base) < self.size * 3.0
            && (0..48).any(|i| self.body.solid(self.to_unit(p + sun * (f64::from(i) + 0.5) / 48.0 * reach * 2.0)))
    }

    /// Eight points of the migration route, for the map.
    pub fn trail(&self, radius_m: f64) -> Vec<DVec3> {
        if self.route().0 == 0.0 {
            return vec![self.pose.base];
        }
        (0..8).map(|i| self.axes(radius_m, f64::from(i) * TAU / 8.0).0).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WormState {
    Quiet,
    /// The ground trembles at `at`: seconds left before it breaks.
    Rumble { left: f64, at: DVec3 },
    /// Arching over the ground: seconds since it broke through.
    Breach { t: f64, from: DVec3, dir: DVec3 },
}

pub struct Worm {
    pub slot: Slot,
    pub id: Id,
    pub size: f64,
    pub state: WormState,
    /// Accumulated vibration; the worm answers at `WAKE`.
    pub noise: f64,
    rest: f64,
    pub yield_left: u32,
}

const WAKE: f64 = 7.0;
pub const RUMBLE_S: f64 = 3.2;
pub const BREACH_S: f64 = 6.5;
pub const SEGMENTS: usize = 26;
/// Hunting ground around the nest.
pub const TERRITORY_M: f64 = 700.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WormEvent {
    None,
    Rumble(DVec3),
    /// It broke the surface here; dig the crater.
    Broke(DVec3),
}

impl Worm {
    pub fn new(slot: Slot) -> Self {
        Self { id: slot.phylum, size: exobio::grown(slot.phylum, slot.hash), slot, state: WormState::Quiet, noise: 0.0, rest: 0.0, yield_left: 24 }
    }
    /// Wakes it under `at`, with the usual warning.
    pub fn call(&mut self, at: DVec3) {
        self.state = WormState::Rumble { left: RUMBLE_S, at };
    }
    pub fn girth(&self) -> f64 {
        (self.size * 0.022).clamp(1.4, 6.0)
    }

    /// `vibration` is 0 for a still or sneaking astronaut, 1 walking, 3
    /// sprinting, 5 drilling. `feet` is on the ground.
    pub fn tick(&mut self, dt: f64, feet: DVec3, vibration: f64) -> WormEvent {
        self.rest = (self.rest - dt).max(0.0);
        match self.state {
            WormState::Quiet => {
                let home = feet.normalize().distance(self.slot.center.normalize()) * feet.length() < TERRITORY_M;
                let heard = if home && self.rest <= 0.0 { vibration } else { 0.0 };
                self.noise = (self.noise + (heard - 0.8) * dt * 0.5).clamp(0.0, WAKE);
                if self.noise >= WAKE {
                    self.noise = 0.0;
                    self.state = WormState::Rumble { left: RUMBLE_S, at: feet };
                    return WormEvent::Rumble(feet);
                }
            }
            WormState::Rumble { left, at } => {
                if left - dt > 0.0 {
                    self.state = WormState::Rumble { left: left - dt, at };
                } else {
                    let (east, north) = frame(at.normalize());
                    let a = unit(self.slot.hash, (at.x * 7.0) as i64 as u64) * TAU;
                    self.state = WormState::Breach { t: 0.0, from: at, dir: east * a.cos() + north * a.sin() };
                    return WormEvent::Broke(at);
                }
            }
            WormState::Breach { t, from, dir } => {
                if t + dt < BREACH_S {
                    self.state = WormState::Breach { t: t + dt, from, dir };
                } else {
                    self.state = WormState::Quiet;
                    self.rest = 35.0;
                }
            }
        }
        WormEvent::None
    }

    /// Visible segments, head first: centre and radius.
    pub fn segments(&self) -> Vec<(DVec3, f64)> {
        let WormState::Breach { t, from, dir } = self.state else {
            return Vec::new();
        };
        let up = from.normalize();
        let (span, apex) = ((self.size * 0.45).min(110.0), (self.size * 0.22).min(48.0));
        (0..SEGMENTS)
            .filter_map(|k| {
                let back = k as f64 / SEGMENTS as f64;
                let u = t / BREACH_S * 1.9 - back * 0.9;
                (0.0..=1.0).contains(&u).then(|| {
                    let p = from + dir * span * u + up * (4.0 * apex * u * (1.0 - u) - self.girth());
                    (p, self.girth() * (1.0 - back * 0.6) * if k == 0 { 0.85 } else { 1.0 })
                })
            })
            .collect()
    }
    pub fn touches(&self, p: DVec3, slack: f64) -> bool {
        self.segments().iter().any(|(c, r)| c.distance(p) < r + slack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 1_000_000.0;
    fn slot(name: &str, kind: Use) -> Slot {
        Slot { hash: 99, center: DVec3::Y * R, phylum: exobio::find(name), kind, floor: 50.0 }
    }

    #[test]
    fn planted_feet_never_slide_and_prints_repeat_every_lap() {
        let mut titan = Titan::new(slot("Kilopodia", Use::Basin));
        let bumpy = |d: DVec3| R + 50.0 + (d.x * 20_000.0).sin() * 6.0;
        let (mut landed, mut last): (usize, Option<Vec<Leg>>) = (0, None);
        for i in 0..6000 {
            landed += titan.advance(f64::from(i) * 0.1, R, bumpy).len();
            if let Some(last) = &last {
                for (a, b) in last.iter().zip(&titan.pose.legs) {
                    if a.planted && b.planted && a.stride == b.stride {
                        assert!(a.foot.distance(b.foot) < 1e-6, "sliding foot");
                    }
                    assert!(a.foot.distance(b.foot) < 25.0, "foot teleported");
                }
            }
            last = Some(titan.pose.legs.clone());
        }
        assert!(last.unwrap().iter().any(|l| l.planted), "never touches the ground");
        assert!(landed > 12, "{landed} footfalls in ten minutes");
        let prints = titan.ground.len();
        for i in 0..4000 {
            titan.advance(f64::from(i) * 0.5, R, bumpy);
        }
        let laps = titan.ground.len();
        titan.advance(1e7, R, bumpy);
        assert!(laps >= prints && laps < 400, "{laps} cached heights");
    }

    #[test]
    fn a_titan_can_be_climbed_and_carries_its_rider() {
        let mut titan = Titan::new(slot("Titanosuchus", Use::Basin));
        let flat = |_: DVec3| R + 50.0;
        titan.advance(0.0, R, flat);
        // Walk into a leg and hold forward until standing on the back.
        let leg = titan.pose.legs[0];
        let out = -titan.pose.right;
        let mut feet = leg.foot + out * (titan.leg_radius() + 1.0);
        let mut top = None;
        for _ in 0..40_000 {
            let up = feet.normalize();
            match titan.contact(feet, -out) {
                Contact::Rise(lean) => feet += (up + lean) * 0.1,
                Contact::Around(d) => feet += d * 0.1,
                Contact::Deck(r) if r > R + 50.0 + titan.size * 0.3 => {
                    top = Some(up * r);
                    break;
                }
                _ => feet -= out * 0.1,
            }
        }
        let rider = top.expect("never reached the back");
        assert!(matches!(titan.contact(rider, DVec3::ZERO), Contact::Deck(r) if (r - rider.length()).abs() < 0.01));
        let before = titan.to_unit(rider);
        titan.advance(3.0, R, flat);
        let after = titan.to_unit(titan.carry(rider));
        assert!((before - after).length() < 1e-4 && titan.carry(rider).distance(rider) > 1.0);
    }

    #[test]
    fn a_worm_answers_vibration_with_a_warning_first() {
        let mut worm = Worm::new(slot("Shai-Hulud-Mega", Use::Nest));
        let feet = DVec3::Y * R + DVec3::X * 100.0;
        for _ in 0..6000 {
            assert_eq!(worm.tick(0.05, feet, 0.0), WormEvent::None, "woken by silence");
        }
        let mut log = Vec::new();
        for i in 0..1200 {
            let e = worm.tick(0.05, feet, 5.0);
            if e != WormEvent::None {
                log.push((f64::from(i) * 0.05, e));
            }
            if matches!(worm.state, WormState::Breach { t, .. } if (1.0..6.0).contains(&t)) {
                assert!(!worm.segments().is_empty());
            }
        }
        assert!(matches!(log[0].1, WormEvent::Rumble(_)) && matches!(log[1].1, WormEvent::Broke(_)));
        assert!(log[1].0 - log[0].0 >= RUMBLE_S - 0.1, "no time to run");
        let far = feet + DVec3::X * 3000.0;
        let mut calm = Worm::new(slot("Shai-Hulud-Mega", Use::Nest));
        assert!((0..2000).all(|_| calm.tick(0.05, far, 5.0) == WormEvent::None), "heard outside its territory");
    }
}

//! Giants made of blocks. A body is a set of boxes of whole blocks that move
//! on their own; every block of them can be stood on, climbed and dug, though
//! only the ones near the player are ever worked out. The tallest measures
//! ten thousand blocks.
use crate::core::seed::{mix64, spatial_seed};
use glam::{DVec3, IVec3};
use std::collections::HashSet;

/// Radians a leg swings to each side.
const SWING: f64 = 0.28;
pub const SEGMENT: i32 = 50;
const SEGMENTS: i32 = 20;
/// Radius of the ring a serpent swims, metres.
const RING: f64 = 420.0;
/// How long the remains stay, seconds.
const REMAINS_S: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sentinel,
    Bearer,
    Garden,
    Atlas,
    Leviathan,
}

pub const KINDS: [Kind; 5] = [Kind::Sentinel, Kind::Bearer, Kind::Garden, Kind::Atlas, Kind::Leviathan];

impl Kind {
    pub fn name(self) -> &'static str {
        ["Sentinela de Basalto", "Portador de Ferro", "Jardim Andante", "Atlas-Zero", "Leviatã Milenar"][self as usize]
    }

    /// Blocks from foot to crown, or from nose to tail.
    pub fn size(self) -> i32 {
        [60, 250, 1200, 10_000, SEGMENT * SEGMENTS][self as usize]
    }

    /// Life of one leg; the core has half of it.
    fn toughness(self) -> f64 {
        [300.0, 1400.0, 5000.0, 24_000.0, 6000.0][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Role {
    Body,
    /// Swings around its pivot, this far behind the first one.
    Limb { phase: f64, leg: bool },
    Core,
    /// Moves with this segment of a serpent.
    Segment(i32),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub at: DVec3,
    /// Right, up and forward of the part.
    pub axes: [DVec3; 3],
}

impl Frame {
    pub fn world(&self, p: DVec3) -> DVec3 {
        self.at + self.axes[0] * p.x + self.axes[1] * p.y + self.axes[2] * p.z
    }

    pub fn local(&self, p: DVec3) -> DVec3 {
        let d = p - self.at;
        DVec3::new(d.dot(self.axes[0]), d.dot(self.axes[1]), d.dot(self.axes[2]))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    Stone,
    Iron,
    Moss,
    Marble,
    Scale,
    Bone,
    Leaf,
    Bark,
    Glow,
}

pub struct Part {
    /// First block and the one past the last.
    pub lo: IVec3,
    pub hi: IVec3,
    pub role: Role,
    pub skin: Skin,
    pivot: DVec3,
    pub life: f64,
    pub frame: Frame,
    last: Frame,
    /// Blocks dug by hand, and balls blown out: middle and radius.
    dug: HashSet<IVec3>,
    pub holes: Vec<(DVec3, f64)>,
    /// Changes with every block lost.
    pub revision: u32,
}

impl Part {
    fn middle(&self) -> DVec3 {
        (self.lo + self.hi).as_dvec3() * 0.5
    }

    pub fn reach(&self) -> f64 {
        (self.hi - self.lo).as_dvec3().length() * 0.5
    }

    /// The block in a cell. The skin is pitted, so there is always a hold.
    pub fn block(&self, c: IVec3) -> bool {
        if c.cmplt(self.lo).any() || c.cmpge(self.hi).any() {
            return false;
        }
        let edge = |k: usize| c[k] == self.lo[k] || c[k] == self.hi[k] - 1;
        let outer = (0..3).filter(|k| edge(*k)).count();
        if outer > 0 && !matches!(self.skin, Skin::Glow) {
            let s = c.div_euclid(IVec3::splat(3));
            if outer > 1 || spatial_seed(0x5049_5453, self.skin as u64, s.x.into(), s.y.into(), s.z.into()) % 100 < 30 {
                return false;
            }
        }
        let p = c.as_dvec3() + 0.5;
        !self.dug.contains(&c) && !self.holes.iter().any(|(at, r)| at.distance_squared(p) < r * r)
    }

    /// Block id of a cell, for its colour and for what it yields.
    pub fn material(&self, c: IVec3) -> u16 {
        use crate::rendering::{building_blocks as b, spring_blocks as s};
        let h = spatial_seed(0x4d41_5445, self.skin as u64, c.x.into(), c.y.into(), c.z.into()) % 100;
        let seam = c.y.rem_euclid(16) == 0 && h < 70;
        match self.skin {
            Skin::Stone if seam => b::LAMP_FIRST + 6,
            Skin::Stone if h < 25 => 121,
            Skin::Stone => 1,
            Skin::Iron if seam => b::LAMP_FIRST + 5,
            Skin::Iron if h < 24 => s::IRON_OXIDE,
            Skin::Iron => 1124,
            Skin::Moss if h < 30 => b::MOSSY_PLATE,
            Skin::Moss if h < 80 => crate::universe::vegetation::FOLIAGE,
            Skin::Moss => 1132,
            Skin::Marble if seam => b::LAMP_FIRST + 10,
            Skin::Marble if h < 20 => 1037,
            Skin::Marble => 1036,
            Skin::Scale if seam && h < 20 => b::LAMP_FIRST + 10,
            Skin::Scale if h < 40 => s::LAPIS,
            Skin::Scale => 1046,
            Skin::Bone => crate::voxel::block::OSSIFIED_BONE,
            Skin::Leaf => crate::universe::vegetation::FOLIAGE,
            Skin::Bark => crate::universe::vegetation::BARK,
            Skin::Glow => b::LAMP_FIRST + 5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Up,
    /// Seconds since a leg gave way.
    Down(f64),
    Dead(f64),
}

/// A foot that came down, or a blow: everything inside `radius` feels it.
pub struct Blow {
    pub at: DVec3,
    pub radius: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Free,
    /// Top of the block under the feet.
    Floor(f64),
    /// A wall of it: climb.
    Wall,
    /// In the middle of its blocks: the way out.
    Inside(DVec3),
}

pub struct Colossus {
    pub kind: Kind,
    pub key: u64,
    pub parts: Vec<Part>,
    pub base: DVec3,
    pub home: DVec3,
    forward: DVec3,
    pub state: State,
    clock: f64,
    /// 0 standing, 1 in full stride.
    stride: f64,
    /// Blow being prepared: place and seconds left.
    pub aim: Option<(DVec3, f64)>,
    rest: f64,
    /// Level of the sea and depth of the serpent under it.
    level: f64,
}

fn part(lo: [f64; 3], hi: [f64; 3], role: Role, skin: Skin, pivot: [f64; 3], life: f64) -> Part {
    let i = |v: [f64; 3]| DVec3::from_array(v).round().as_ivec3();
    Part { lo: i(lo), hi: i(hi), role, skin, pivot: DVec3::from_array(pivot), life, frame: Frame::default(), last: Frame::default(), dug: HashSet::new(), holes: Vec::new(), revision: 0 }
}

fn biped(h: f64, skin: Skin, life: f64) -> Vec<Part> {
    let b = |lo: [f64; 3], hi: [f64; 3], role, skin, pivot: [f64; 3], life| part(lo.map(|v| v * h), hi.map(|v| v * h), role, skin, pivot.map(|v| v * h), life);
    let mut all = vec![
        b([-0.17, 0.44, -0.09], [0.17, 0.84, 0.09], Role::Body, skin, [0.0; 3], life * 3.0),
        b([-0.07, 0.84, -0.06], [0.07, 1.0, 0.08], Role::Body, skin, [0.0; 3], life * 2.0),
        b([-0.04, 0.62, 0.08], [0.04, 0.70, 0.11], Role::Core, Skin::Glow, [0.0; 3], life * 0.5),
        // Eyes.
        b([-0.05, 0.92, 0.075], [-0.015, 0.94, 0.085], Role::Body, Skin::Glow, [0.0; 3], f64::MAX),
        b([0.015, 0.92, 0.075], [0.05, 0.94, 0.085], Role::Body, Skin::Glow, [0.0; 3], f64::MAX),
    ];
    for (side, phase) in [(-1.0, 0.0), (1.0, std::f64::consts::PI)] {
        let (a, z) = (side * 0.105 - 0.05, side * 0.105 + 0.05);
        all.push(b([a, 0.0, -0.06], [z, 0.46, 0.07], Role::Limb { phase, leg: true }, skin, [side * 0.105, 0.46, 0.0], life));
        let (a, z) = (side * 0.225 - 0.045, side * 0.225 + 0.045);
        all.push(b([a, 0.34, -0.05], [z, 0.83, 0.05], Role::Limb { phase: phase + std::f64::consts::PI, leg: false }, skin, [side * 0.225, 0.80, 0.0], life * 1.5));
    }
    all
}

fn beast(h: f64, skin: Skin, life: f64) -> Vec<Part> {
    let b = |lo: [f64; 3], hi: [f64; 3], role, skin, pivot: [f64; 3], life| part(lo.map(|v| v * h), hi.map(|v| v * h), role, skin, pivot.map(|v| v * h), life);
    let mut all = vec![
        b([-0.34, 0.52, -0.66], [0.34, 1.0, 0.66], Role::Body, skin, [0.0; 3], life * 4.0),
        b([-0.17, 0.52, 0.66], [0.17, 0.90, 1.02], Role::Body, skin, [0.0; 3], life * 2.0),
        b([-0.08, 0.40, 0.45], [0.08, 0.52, 0.62], Role::Core, Skin::Glow, [0.0; 3], life * 0.5),
        b([-0.13, 0.72, 1.02], [-0.06, 0.77, 1.035], Role::Body, Skin::Glow, [0.0; 3], f64::MAX),
        b([0.06, 0.72, 1.02], [0.13, 0.77, 1.035], Role::Body, Skin::Glow, [0.0; 3], f64::MAX),
        b([-0.25, 0.60, 1.02], [-0.17, 0.66, 1.40], Role::Body, Skin::Bone, [0.0; 3], life),
        b([0.17, 0.60, 1.02], [0.25, 0.66, 1.40], Role::Body, Skin::Bone, [0.0; 3], life),
    ];
    for (i, (x, z)) in [(-0.24, 0.48), (0.24, -0.48), (0.24, 0.48), (-0.24, -0.48)].into_iter().enumerate() {
        let phase = if i < 2 { 0.0 } else { std::f64::consts::PI };
        all.push(b([x - 0.075, 0.0, z - 0.08], [x + 0.075, 0.54, z + 0.08], Role::Limb { phase, leg: true }, skin, [x, 0.54, z], life));
    }
    all
}

/// Half width of a segment, in blocks.
fn girth(i: i32) -> f64 {
    let t = f64::from(i) / f64::from(SEGMENTS - 1);
    (34.0 * (1.0 - t).powf(0.7) * (0.72 + 0.28 * (t * 14.0).min(1.0))).max(7.0)
}

fn serpent(life: f64) -> Vec<Part> {
    let l = f64::from(SEGMENT);
    let mut all = Vec::new();
    for i in 0..SEGMENTS {
        let (g, role) = (girth(i), Role::Segment(i));
        // A little over the joint behind, which opens in the bends.
        all.push(part([-g, -g * 0.8, if i + 1 == SEGMENTS { 0.0 } else { -4.0 }], [g, g * 0.8, l], role, Skin::Scale, [0.0; 3], life));
        all.push(part([-g * 0.8, -g * 0.95, 1.0], [g * 0.8, -g * 0.75, l - 1.0], role, Skin::Bone, [0.0; 3], f64::MAX));
        if i % 2 == 1 {
            all.push(part([-3.0, g * 0.75, 12.0], [3.0, g * 1.45, 34.0], role, Skin::Bone, [0.0; 3], f64::MAX));
        }
    }
    let g = girth(0);
    for side in [-1.0, 1.0_f64] {
        let span = |a: f64, b: f64| if side > 0.0 { (a, b) } else { (-b, -a) };
        let (a, b) = span(g * 0.75, g * 1.02);
        all.push(part([a, g * 0.2, l - 16.0], [b, g * 0.5, l - 8.0], Role::Segment(0), Skin::Glow, [0.0; 3], f64::MAX));
        for i in [3, 11] {
            let g = girth(i);
            let (a, b) = span(g, g * 2.6);
            all.push(part([a, -4.0, 6.0], [b, 2.0, 40.0], Role::Segment(i), Skin::Scale, [0.0; 3], f64::MAX));
        }
        let (a, b) = span(4.0, 46.0);
        all.push(part([a, -3.0, 2.0], [b, 3.0, 22.0], Role::Segment(SEGMENTS - 1), Skin::Scale, [0.0; 3], f64::MAX));
    }
    let g = girth(5);
    all.push(part([-7.0, g * 0.8, 16.0], [7.0, g * 0.8 + 9.0, 32.0], Role::Core, Skin::Glow, [0.0; 3], life * 0.5));
    all
}

impl Colossus {
    pub fn new(kind: Kind, key: u64, base: DVec3, toward: DVec3, level: f64) -> Self {
        let (h, life) = (f64::from(kind.size()), kind.toughness());
        let mut parts = match kind {
            Kind::Sentinel => biped(h, Skin::Stone, life),
            Kind::Atlas => biped(h, Skin::Marble, life),
            Kind::Bearer => beast(h, Skin::Iron, life),
            Kind::Garden => beast(h, Skin::Moss, life),
            Kind::Leviathan => serpent(life),
        };
        if kind == Kind::Garden {
            // A wood grows on its back; the crowns are not counted in its height.
            for k in 0..26_u64 {
                let r = |s: u64| (mix64(key ^ k << 8 ^ s) % 1000) as f64 / 1000.0;
                let (x, z, tall, wide) = ((r(1) - 0.5) * 0.6 * h, (r(2) - 0.5) * 1.2 * h, 28.0 + r(3) * 50.0, 9.0 + r(4) * 16.0);
                parts.push(part([x - 3.0, h - 2.0, z - 3.0], [x + 3.0, h + tall, z + 3.0], Role::Body, Skin::Bark, [0.0; 3], f64::MAX));
                parts.push(part([x - wide, h + tall * 0.6, z - wide], [x + wide, h + tall + wide, z + wide], Role::Body, Skin::Leaf, [0.0; 3], f64::MAX));
            }
        }
        let up = base.normalize();
        let forward = (toward - up * toward.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let mut it = Self { kind, key, parts, base, home: base, forward, state: State::Up, clock: 0.0, stride: 0.0, aim: None, rest: 4.0, level };
        it.pose();
        for p in &mut it.parts {
            p.last = p.frame;
        }
        it
    }

    pub fn swims(&self) -> bool {
        self.kind == Kind::Leviathan
    }

    /// Farthest any of it lies from `middle`.
    pub fn reach(&self) -> f64 {
        f64::from(self.kind.size()) * 1.3 + 80.0
    }

    pub fn gone(&self) -> bool {
        matches!(self.state, State::Dead(t) if t > REMAINS_S)
    }

    pub fn core(&self) -> &Part {
        self.parts.iter().find(|p| p.role == Role::Core).expect("each one has a core")
    }

    fn leg(&self) -> f64 {
        f64::from(self.kind.size()) * 0.5
    }

    fn beat(&self) -> f64 {
        1.6 * (9.8 / self.leg()).sqrt()
    }

    /// Walking pace at which the feet do not slide.
    pub fn pace(&self) -> f64 {
        if self.swims() { 14.0 } else { 4.0 * SWING * self.leg() * self.beat() / std::f64::consts::TAU }
    }

    /// Point `s` metres behind the nose of a serpent.
    fn path(&self, s: f64) -> DVec3 {
        let up = self.home.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let a = (self.clock * self.pace() - s) / RING;
        let d = (self.home + (east * a.cos() + north * a.sin()) * RING).normalize();
        let sink = match self.state {
            State::Dead(t) => t * 2.5,
            _ => 0.0,
        };
        // Loops of its back break the surface as it goes.
        d * (self.level - 24.0 + 22.0 * (a * 7.0 + self.clock * 0.05).sin() - sink)
    }

    fn pose(&mut self) {
        let up = self.base.normalize();
        let right = up.cross(self.forward).normalize();
        let fall = match self.state {
            State::Up => 0.0,
            State::Down(t) => (t / f64::from(self.kind.size()).sqrt() * 1.3).min(1.0).powi(2),
            State::Dead(_) => 1.0,
        };
        // It goes over backwards, so that the core ends up facing the sky.
        let tilt = glam::DQuat::from_axis_angle(right, -fall * std::f64::consts::FRAC_PI_2 * if self.swims() { 0.0 } else { 1.0 });
        let sink = match self.state {
            State::Dead(t) if !self.swims() => up * (t / REMAINS_S).powi(2) * f64::from(self.kind.size()) * 0.3,
            _ => DVec3::ZERO,
        };
        let axes = [right, up, self.forward].map(|v| tilt * v);
        // Lying, its back rests on the land instead of in it.
        let lift = up * (fall * f64::from(self.kind.size()) * if matches!(self.kind, Kind::Bearer | Kind::Garden) { 0.66 } else { 0.09 });
        let body = Frame { at: self.base + lift - sink, axes };
        let (beat, stride) = (self.beat() * self.clock, self.stride * (1.0 - fall));
        let spine: Vec<Frame> = if self.swims() {
            let l = f64::from(SEGMENT);
            (0..SEGMENTS).map(|i| {
                let (front, back) = (self.path(f64::from(i) * l), self.path(f64::from(i + 1) * l));
                let z = (front - back).normalize();
                let x = back.normalize().cross(z).normalize();
                Frame { at: back, axes: [x, z.cross(x), z] }
            }).collect()
        } else {
            Vec::new()
        };
        for p in &mut self.parts {
            p.last = p.frame;
            p.frame = match p.role {
                Role::Core if !spine.is_empty() => spine[5],
                Role::Body | Role::Core => body,
                Role::Segment(i) => spine[i as usize],
                Role::Limb { phase, .. } => {
                    let turn = glam::DQuat::from_axis_angle(axes[0], -(beat + phase).sin() * SWING * stride);
                    let axes = axes.map(|v| turn * v);
                    let at = body.world(p.pivot) - axes[0] * p.pivot.x - axes[1] * p.pivot.y - axes[2] * p.pivot.z;
                    Frame { at, axes }
                }
            };
        }
    }

    /// Moves it. `prey` is who it goes after; `ground` the land along a
    /// direction. Returns the blows of this step.
    pub fn advance(&mut self, dt: f64, prey: Option<DVec3>, ground: impl Fn(DVec3) -> f64) -> Vec<Blow> {
        let mut blows = Vec::new();
        let size = f64::from(self.kind.size());
        match &mut self.state {
            State::Up => {}
            State::Down(t) => {
                let was = *t;
                *t += dt;
                // The whole length of it reaches the ground at once.
                let landing = size.sqrt() / 1.3;
                if was < landing && *t >= landing && !matches!(self.kind, Kind::Leviathan) {
                    let back = -self.forward;
                    blows.extend((1..=5).map(|k| Blow { at: self.base + back * size * 0.2 * f64::from(k), radius: size * 0.2 }));
                }
            }
            State::Dead(t) => *t += dt,
        }
        let before = self.beat() * self.clock;
        self.clock += dt;
        if self.swims() {
            if let (State::Up, Some(p)) = (self.state, prey) {
                let to = p - self.home;
                let up = self.home.normalize();
                // The ring itself drifts, so that the nose passes over its prey.
                let away = to.length() - RING;
                self.home += (to - up * to.dot(up)).normalize_or_zero() * (away.clamp(-5.0, 5.0) * dt);
                let nose = self.path(-10.0);
                if nose.distance(p) < girth(0) * 1.4 {
                    self.rest -= dt;
                    if self.rest <= 0.0 {
                        self.rest = 2.0;
                        blows.push(Blow { at: nose, radius: girth(0) * 1.4 });
                    }
                }
            }
            self.pose();
            return blows;
        }
        let up = self.base.normalize();
        let flat = |v: DVec3| v - up * v.dot(up);
        let goal = match (self.kind, prey) {
            // The greatest walks its round and minds nobody.
            (Kind::Atlas, _) | (_, None) => {
                let out = flat(self.base - self.home);
                let around = up.cross(out).normalize_or_zero() - out.normalize_or_zero() * ((out.length() - size * 0.15) / (size * 0.15)).clamp(-1.0, 1.0);
                if out.length() < 1.0 { self.forward } else { around }
            }
            (_, Some(p)) => flat(p - self.base),
        };
        let close = prey.is_some_and(|p| self.kind != Kind::Atlas && flat(p - self.base).length() < size * 0.55 + 6.0);
        let walks = self.state == State::Up && !close && self.aim.is_none();
        self.stride += (f64::from(u8::from(walks)) - self.stride) * (1.0 - (-dt * 1.2).exp());
        if self.state == State::Up {
            if let Some(to) = goal.try_normalize() {
                let turn = (dt * 9.0 / size.sqrt() * 0.4).min(1.0);
                self.forward = flat(self.forward.lerp(to, turn)).try_normalize().unwrap_or(self.forward);
            }
            self.base += self.forward * self.pace() * self.stride * dt;
            let up = self.base.normalize();
            let land = ground(up);
            let r = self.base.length();
            self.base = up * (r + (land - r) * (1.0 - (-dt * 1.5).exp()));
            self.forward = (self.forward - up * self.forward.dot(up)).normalize();
            self.rest -= dt;
            match (&mut self.aim, prey) {
                (Some((at, left)), _) => {
                    *left -= dt;
                    if *left <= 0.0 {
                        blows.push(Blow { at: *at, radius: size * 0.07 + 2.0 });
                        self.aim = None;
                        self.rest = 4.0;
                    }
                }
                (None, Some(p)) if close && self.rest <= 0.0 => self.aim = Some((p, 1.5)),
                _ => {}
            }
        }
        self.pose();
        if self.stride > 0.4 && self.state == State::Up {
            let now = self.beat() * self.clock;
            for p in &self.parts {
                if let Role::Limb { phase, leg: true } = p.role {
                    // Farthest ahead: the foot comes down.
                    let at = |t: f64| ((t + phase - std::f64::consts::FRAC_PI_2) / std::f64::consts::TAU).floor();
                    if at(now) > at(before) {
                        let sole = DVec3::new(p.middle().x, 0.0, p.middle().z);
                        blows.push(Blow { at: p.frame.world(sole), radius: f64::from(p.hi.x - p.lo.x) * 0.6 });
                    }
                }
            }
        }
        blows
    }

    fn near<'a>(&'a self, p: DVec3, slack: f64) -> impl Iterator<Item = (usize, &'a Part, DVec3)> + 'a {
        self.parts.iter().enumerate().filter_map(move |(i, part)| {
            let q = part.frame.local(p);
            let (lo, hi) = (part.lo.as_dvec3() - slack, part.hi.as_dvec3() + slack);
            (q.cmpge(lo).all() && q.cmple(hi).all()).then_some((i, part, q))
        })
    }

    /// The part and cell of the block at a place.
    pub fn solid(&self, p: DVec3) -> Option<(usize, IVec3)> {
        self.near(p, 0.0).find_map(|(i, part, q)| {
            let c = q.floor().as_ivec3();
            part.block(c).then_some((i, c))
        })
    }

    pub fn touch(&self, feet: DVec3, ahead: DVec3) -> Touch {
        if self.near(feet, 6.0).next().is_none() {
            return Touch::Free;
        }
        let up = feet.normalize();
        let full = |p: DVec3| self.solid(p).is_some();
        // A step of half a block is walked up; more is a wall.
        let blocked = |p: DVec3| full(p + up * 0.75) || full(p + up * 1.45);
        if blocked(feet) {
            let (_, part, q) = self.near(feet + up * 0.8, 0.0).next().or_else(|| self.near(feet, 6.0).next()).expect("just found");
            let out = [(0, q.x - f64::from(part.lo.x), -1.0), (0, f64::from(part.hi.x) - q.x, 1.0), (2, q.z - f64::from(part.lo.z), -1.0), (2, f64::from(part.hi.z) - q.z, 1.0)];
            let (axis, _, side) = out.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).expect("four");
            return Touch::Inside(part.frame.axes[axis] * side);
        }
        if ahead != DVec3::ZERO && blocked(feet + ahead.normalize_or_zero() * 0.45) {
            return Touch::Wall;
        }
        for k in 0..36 {
            let h = 0.6 - f64::from(k) * 0.08;
            if full(feet + up * h) {
                return Touch::Floor(feet.length() + h + 0.08);
            }
        }
        Touch::Free
    }

    /// Where a point carried by it is now; `None` if nothing was under it.
    pub fn carry(&self, feet: DVec3, p: DVec3) -> Option<DVec3> {
        let up = feet.normalize();
        let on = [0.3, -0.25, 0.8].into_iter().find_map(|h| {
            let q = feet + up * h;
            self.parts.iter().find(|part| {
                let c = part.last.local(q).floor().as_ivec3();
                part.block(c)
            })
        }).or_else(|| {
            // Hanging on a wall: the nearest box within an arm's length.
            self.parts.iter().find(|part| {
                let q = part.last.local(feet);
                q.cmpge(part.lo.as_dvec3() - 1.2).all() && q.cmple(part.hi.as_dvec3() + 1.2).all()
            })
        })?;
        Some(on.frame.world(on.last.local(p)))
    }

    /// First block on a ray, its part, cell and distance.
    pub fn aimed(&self, eye: DVec3, ahead: DVec3, reach: f64) -> Option<(usize, IVec3, f64)> {
        self.near(eye, reach).next()?;
        (1..(reach / 0.08) as u32).map(|k| f64::from(k) * 0.08).find_map(|d| self.solid(eye + ahead * d).map(|(i, c)| (i, c, d)))
    }

    /// Takes one block away and wounds the part. The id of the block.
    pub fn dig(&mut self, i: usize, c: IVec3, harm: f64) -> u16 {
        let id = self.parts[i].material(c);
        self.parts[i].dug.insert(c);
        self.parts[i].revision += 1;
        self.wound(i, harm);
        id
    }

    pub fn wound(&mut self, i: usize, harm: f64) {
        let p = &mut self.parts[i];
        p.life -= harm;
        if p.life > 0.0 || matches!(self.state, State::Dead(_)) {
            return;
        }
        match p.role {
            Role::Core => self.state = State::Dead(0.0),
            Role::Limb { leg: true, .. } if self.state == State::Up => self.state = State::Down(0.0),
            _ => {}
        }
    }

    /// An explosion: a hole in whatever it reaches, and its wound. True when
    /// it hit.
    pub fn blast(&mut self, at: DVec3, hole: f64, power: f64) -> bool {
        let near: Vec<(usize, DVec3)> = self.near(at, hole + 1.0).map(|(i, _, q)| (i, q)).collect();
        for (i, q) in &near {
            let p = &mut self.parts[*i];
            if hole > 0.5 {
                // Old holes inside the new one say nothing more.
                p.holes.retain(|(c, r)| c.distance(*q) + r > hole);
                if p.holes.len() >= 64 {
                    p.holes.remove(0);
                }
                p.holes.push((*q, hole));
                p.revision += 1;
            }
            self.wound(*i, power);
        }
        !near.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 4.0e6;

    fn stand(kind: Kind) -> Colossus {
        Colossus::new(kind, 7, DVec3::X * R, DVec3::Y, R)
    }

    #[test]
    fn they_measure_what_their_names_say() {
        for kind in KINDS {
            let c = stand(kind);
            if c.swims() {
                let (nose, tail) = (c.parts.iter().map(|p| p.hi.z).max().unwrap(), SEGMENTS * SEGMENT);
                assert_eq!((nose, tail), (SEGMENT, 1000));
                continue;
            }
            let body = c.parts.iter().filter(|p| !matches!(p.skin, Skin::Leaf | Skin::Bark));
            let (lo, hi) = body.fold((i32::MAX, i32::MIN), |a, p| (a.0.min(p.lo.y), a.1.max(p.hi.y)));
            assert_eq!(hi - lo, kind.size(), "{kind:?}");
            // The crown is made of real blocks, one by one.
            let top = c.parts.iter().find(|p| p.hi.y == kind.size()).unwrap();
            let m = top.middle().as_ivec3();
            assert!(top.block(IVec3::new(m.x, kind.size() - 2, m.z)) && !top.block(IVec3::new(m.x, kind.size(), m.z)));
        }
    }

    #[test]
    fn one_can_stand_climb_and_ride() {
        let mut c = stand(Kind::Atlas);
        let (x, y) = (DVec3::X, DVec3::Y);
        let crown = DVec3::X * (R + 10_000.0);
        let Touch::Floor(top) = c.touch(crown + x * 0.3, DVec3::ZERO) else { panic!("no floor on the crown: {:?}", c.touch(crown, DVec3::ZERO)) };
        assert!((top - R - 10_000.0).abs() < 1.2);
        // Against the front of a leg.
        let leg = c.parts.iter().find(|p| matches!(p.role, Role::Limb { leg: true, .. })).unwrap();
        let wall = leg.frame.world(DVec3::new(leg.middle().x, 2000.0, f64::from(leg.hi.z) + 0.3));
        assert_eq!(c.touch(wall, -y), Touch::Wall);
        let feet = DVec3::X * top;
        for _ in 0..600 {
            c.advance(1.0 / 60.0, None, |_| R);
        }
        let before = c.base;
        let mut rider = DVec3::X * top;
        let mut c = stand(Kind::Atlas);
        for _ in 0..600 {
            c.advance(1.0 / 60.0, None, |_| R);
            rider = c.carry(rider, rider).expect("still on it");
        }
        assert!((before - DVec3::X * R).length() > 100.0);
        assert!(((rider - feet) - (c.base - DVec3::X * R)).length() < 30.0);
    }

    #[test]
    fn a_broken_leg_brings_it_down_and_the_core_kills_it() {
        for kind in &KINDS[..4] {
            let mut c = stand(*kind);
            let leg = c.parts.iter().position(|p| matches!(p.role, Role::Limb { leg: true, .. })).unwrap();
            let at = c.parts[leg].frame.world(c.parts[leg].middle());
            let inside = c.parts[leg].middle().floor().as_ivec3();
            assert!(c.parts[leg].block(inside) && c.blast(at, 3.0, 10.0) && !c.parts[leg].block(inside));
            assert_eq!(c.state, State::Up);
            c.wound(leg, 1e6);
            let mut shocks = 0;
            for _ in 0..12_000 {
                shocks += c.advance(0.05, None, |_| R).len();
            }
            assert!(shocks >= 5 && matches!(c.state, State::Down(_)));
            // On its back: the core looks up, within reach of who walks there.
            assert!(c.core().frame.axes[2].dot(DVec3::X) > 0.99);
            let core = c.parts.iter().position(|p| p.role == Role::Core).unwrap();
            c.wound(core, 1e6);
            for _ in 0..1000 {
                c.advance(0.05, None, |_| R);
            }
            assert!(c.gone());
        }
    }

    #[test]
    fn the_serpent_is_one_thousand_blocks_without_a_gap() {
        let mut c = stand(Kind::Leviathan);
        for _ in 0..200 {
            c.advance(0.1, Some(DVec3::X * R + DVec3::Y * 900.0), |_| R - 200.0);
        }
        for i in 1..SEGMENTS {
            let find = |n: i32| c.parts.iter().find(|p| p.role == Role::Segment(n)).unwrap();
            let gap = find(i).frame.world(DVec3::Z * f64::from(SEGMENT)).distance(find(i - 1).frame.at);
            assert!(gap < 4.0, "{i}: {gap}");
        }
        let back = c.parts.iter().map(|p| p.frame.at.length() - R).fold(f64::MIN, f64::max);
        assert!(back > -10.0, "its back shows: {back}");
    }
}

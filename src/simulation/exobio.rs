//! Exobiology up to 60 m: who lives around the astronaut and what it does.
//! Groups belong to 96 m cells and are drawn from the local chemistry, so a
//! place always offers the same life; only the dead are remembered.
use crate::net::{party::Prey, proto::{Harm, PlayerId}};
use super::titans::{Titan, Worm};
use crate::{
    core::seed::mix64,
    universe::{
        exobio::{self, Act, Element, ExobiologySpawnContext, Id, LifeScaleTier, Phylum, Quirk},
        v10::{frame, own_cell, unit},
    },
};
use glam::DVec3;
use std::collections::HashSet;

const CELL: f64 = 96.0;
const DOMAIN: u64 = 0x4558_4f4c_4946;
const FORGET_M: f64 = 190.0;

/// How groups are spread over the ground.
pub struct Range {
    cell: f64,
    /// A group keeps this far from the walls of its cell.
    margin: f64,
    /// Cells looked at on each side of the astronaut's.
    rings: i32,
    reach: f64,
    /// Nobody appears closer than this to the visor.
    shy: f64,
    forget: f64,
}
pub const OPEN: Range = Range { cell: CELL, margin: 6.0, rings: 1, reach: 150.0, shy: 22.0, forget: FORGET_M };
/// Rock hides most of a cave's surroundings: smaller groups, closer by.
pub const HOLLOW: Range = Range { cell: 32.0, margin: 1.0, rings: 2, reach: 78.0, shy: 14.0, forget: 95.0 };
pub const MAX_MOBILE: usize = 16;
/// Hunters that may be mid-attack at once: a pack takes turns.
const ATTACKERS: usize = 2;
const CHASE_S: f64 = 12.0;
const REST_S: f64 = 40.0;
pub const MAX_ROOTED: usize = 36;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    /// Telegraph: it has noticed; `clock` counts down to the blow.
    Alert,
    Strike,
    Recharge,
}

#[derive(Clone, Debug)]
pub struct Creature {
    pub id: Id,
    /// Cell key and index in the group; the memory of the dead uses it.
    pub key: u64,
    pub home: DVec3,
    /// Feet (or centre of the ground shadow for flyers, at flight height).
    pub position: DVec3,
    pub heading: DVec3,
    pub size: f64,
    pub health: f64,
    pub state: State,
    pub clock: f64,
    /// Distance walked, drives the gait.
    pub gait: f64,
    pub flash: f64,
    pub knock: DVec3,
    /// Hurt by the astronaut: guards fight back, grazers bolt.
    pub angry: f64,
    /// Where a phase being was before its last jump.
    pub ghost: Option<(DVec3, f64)>,
    /// Nose up and right side down, radians: the lie of the land, or a bank.
    pub tilt: (f64, f64),
    pub velocity: DVec3,
    fall: f64,
    /// Way round an obstacle, and the seconds it still holds to it.
    veer: (DVec3, f64),
    aim: DVec3,
    used: bool,
    /// Seconds spent hunting; past `CHASE_S` it loses interest and the count
    /// runs up from below zero while it rests.
    chase: f64,
    voice: f64,
    /// Lamp shining on it or, for those that shun light, on whom they hunt.
    lamp: Option<DVec3>,
    /// Radius of the roof a hanging one holds to; 0 unknown, below 0 none.
    roof: f64,
    /// A noise it minds: where, and for how many seconds more.
    heard: Option<(DVec3, f64)>,
    /// Seconds left shut in its pupa; below 0 it has already used it.
    pub pupa: f64,
    /// Colour borrowed from the ground (mimics).
    pub tint: Option<[f32; 3]>,
    /// Run by another player's machine.
    pub remote: Option<crate::net::track::Track>,
}

impl Creature {
    pub fn phylum(&self) -> &'static Phylum {
        exobio::get(self.id)
    }
    /// 0 shut .. 1 wide open, for jaws, petals and maws.
    pub fn open(&self) -> f64 {
        match self.state {
            State::Idle => 0.75,
            State::Alert => 1.0,
            State::Strike => 0.0,
            State::Recharge => (1.0 - self.clock / 5.0).clamp(0.0, 0.75),
        }
    }
    pub fn center(&self) -> DVec3 {
        self.position + self.position.normalize() * self.size * 0.3
    }
    pub fn aim(&self) -> DVec3 {
        self.aim
    }
    /// One that another player's machine reports.
    pub fn seen(id: Id, key: u64, at: DVec3) -> Self {
        born(id, key, at, key)
    }
    /// Hunts a ship in flight; true while its flame reaches the hull.
    pub fn pursue(&mut self, dt: f64, ship: DVec3, velocity: DVec3) -> bool {
        const FLAME_M: f64 = 75.0;
        self.chase += dt;
        self.clock -= dt;
        let to = ship - self.position;
        let (d, way) = (to.length(), to.normalize_or(self.heading));
        // Gains on the ship, keeps behind it, and tires in the end.
        let gain = if self.chase < 35.0 { (d - 35.0).clamp(-20.0, 25.0) } else { -40.0 };
        // Too heavy to turn as sharply as the ship does.
        self.velocity += (velocity + way * gain - self.velocity).clamp_length_max(60.0 * dt);
        self.position += self.velocity * dt;
        self.heading = way;
        self.state = match self.state {
            State::Idle | State::Recharge if self.clock <= 0.0 && d < FLAME_M => {
                (self.aim, self.clock) = (way, 1.2);
                State::Alert
            }
            State::Alert if self.clock <= 0.0 => {
                self.clock = 1.4;
                State::Strike
            }
            State::Strike if self.clock <= 0.0 => {
                self.clock = 4.0;
                State::Recharge
            }
            now => now,
        };
        self.state == State::Strike && d < FLAME_M && way.dot(self.aim) > 0.97
    }
    /// It has given the hunt up.
    pub fn spent(&self, ship: DVec3) -> bool {
        self.chase > 45.0 || self.position.distance(ship) > 900.0
    }
    pub fn watch(&mut self, heading: DVec3, health: f64, state: State, clock: f64, aim: DVec3, tilt: (f64, f64)) {
        (self.heading, self.health, self.state, self.clock, self.aim, self.tilt) = (heading, health, state, clock, aim, tilt);
    }
}

pub fn max_health(p: &Phylum) -> f64 {
    let soft = if p.has(exobio::look::METAL | exobio::look::SHELL) { 1.4 } else { 1.0 };
    ((10.0 + 9.0 * f64::from(p.size).powf(0.85)) * soft).min(420.0)
}
fn speed(p: &Phylum) -> f64 {
    let base = 1.0 + f64::from(p.size).sqrt() * 0.95;
    if p.rooted() { 0.0 } else if p.flies() { base * 1.6 } else if p.swims() { base * 1.3 } else if p.has(exobio::look::SWIFT) { base * 1.5 } else { base }.min(9.5)
}
pub fn blow(p: &Phylum) -> f64 {
    (5.0 + 3.6 * f64::from(p.size).sqrt()).min(28.0)
}

/// Metres a noise carries for each unit of vibration.
pub const CARRY_M: f64 = 6.0;

/// What the astronaut is doing, as the fauna senses it.
#[derive(Clone, Copy, Debug)]
pub struct Senses {
    pub player: DVec3,
    pub eye: DVec3,
    pub look: DVec3,
    /// 0 still or sneaking, 1 walking, 3 sprinting, 5 drilling.
    pub vibration: f64,
    /// How far away it is heard, metres.
    pub noise: f64,
    pub crouched: bool,
    /// Suit battery 0..1: shockers smell it.
    pub charge: f64,
    pub peaceful: bool,
    pub night: bool,
    pub storm: bool,
    /// Wind that carries the smell of the astronaut.
    pub wind: DVec3,
    /// Metal standing near the astronaut: it takes an electric blow for them.
    pub rod: Option<DVec3>,
    pub gravity: f64,
}

impl Senses {
    /// The same moment as felt by another player.
    pub fn of(&self, p: &Prey) -> Self {
        let up = p.at.normalize_or_zero();
        Self {
            player: p.at - up * if p.crouched { crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M } else { crate::core::player::PLAYER_TORSO_HEIGHT_M },
            eye: p.at + up * 0.6,
            look: p.look,
            vibration: p.vibration.min(5.0),
            noise: p.vibration * CARRY_M,
            crouched: p.crouched,
            peaceful: p.peaceful,
            rod: None,
            ..*self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voice {
    Growl,
    Shriek,
    Crackle,
    Dissonance,
    Snap,
    Roar,
    Chime,
}

/// What this frame did to the astronaut.
#[derive(Default, Debug)]
pub struct Outcome {
    pub blow: f64,
    pub hazards: Vec<(Element, f64)>,
    pub battery: f64,
    pub push: DVec3,
    pub bounce: bool,
    pub shake: f64,
    pub voices: Vec<(Voice, DVec3, f64)>,
    pub bursts: Vec<(DVec3, [f32; 3])>,
    /// Multipliers on gravity and walking speed (1 = untouched).
    pub gravity: f64,
    pub pace: f64,
    pub slick: bool,
    /// Oxygen given, radiation dose cleared, shelter from cold, living mist.
    pub oxygen: f64,
    pub shield: f64,
    pub warm: bool,
    pub fog: bool,
}

#[derive(Default)]
pub struct Life {
    pub creatures: Vec<Creature>,
    /// Other players on foot here, and what these creatures did to them.
    pub prey: Vec<Prey>,
    pub harm: Vec<(PlayerId, Harm)>,
    pub burst: Vec<(PlayerId, u64)>,
    /// Another player brings the creatures of this area in.
    pub follows: bool,
    pub titans: Vec<Titan>,
    pub worms: Vec<Worm>,
    /// Planet these lives belong to.
    pub planet: u64,
    pub dead: HashSet<u64>,
    refresh: f64,
    turn: usize,
    lamp_clock: f64,
    lamp_turn: usize,
    pub slots_clock: f64,
    /// Current effect of beings that bend gravity and time around them; 0
    /// until the first tick.
    gravity: f64,
    pace: f64,
    pub slick: bool,
    pub cushion: bool,
    pub warm: bool,
    pub fog: bool,
    /// World-trees near enough to act on the astronaut.
    pub trees: Vec<crate::universe::megaslots::Slot>,
    pub aura_clock: f64,
    /// Last two-minute stretch of flight in which a hunter was drawn for.
    pub hunted: u64,
    /// 0..1: a titan stands between the astronaut and the sun.
    pub shade: f32,
    /// Index of the titan the astronaut is standing on or holding.
    pub riding: Option<usize>,
    pub gripping: bool,
    pub reading: Option<crate::game::exobio::Reading>,
    pub scan_clock: f64,
    pub scan_hold: u32,
    /// Giants already announced, and creatures that already gave their clue.
    pub told: HashSet<u64>,
    pub signaled: HashSet<u64>,
    pub worm_hit: f64,
    pub coated: std::collections::HashMap<u64, u8>,
    pub coat_clock: f64,
    pub edits: Vec<Edit>,
}

/// Terrain changes waiting for `tick_world`, which owns the chunks.
#[derive(Clone, Copy, Debug)]
pub enum Edit {
    Print { at: DVec3, radius: f64 },
    Crater { at: DVec3, radius: f64, key: u64, ores: [u16; 3] },
    /// Open water turns to ice.
    Freeze { at: DVec3, radius: f64 },
}

impl Life {
    /// Forgets everybody (another planet, or a reload).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn gravity_factor(&self) -> f64 {
        if self.gravity > 0.0 { self.gravity } else { 1.0 }
    }
    pub fn pace_factor(&self) -> f64 {
        if self.pace > 0.0 { self.pace } else { 1.0 }
    }

    /// Brings in the groups of the cells around the astronaut. `place` gives
    /// the ground point and context for a direction, or `None` when nothing
    /// can stand there now; `resident` may settle who lives at a site instead
    /// of the draw.
    pub fn populate(&mut self, dt: f64, seed: u64, radius_m: f64, s: &Senses, underground: bool, range: &Range, place: impl Fn(DVec3) -> Option<(DVec3, ExobiologySpawnContext)>, resident: impl Fn(u64, bool, DVec3, &ExobiologySpawnContext) -> Option<Option<Id>>) {
        self.refresh -= dt;
        if self.refresh > 0.0 {
            return;
        }
        self.refresh = 1.6;
        if self.follows {
            return;
        }
        // With company, each round serves one of the group.
        let group: Vec<Senses> = self.prey.iter().filter(|p| p.mine).map(|p| s.of(p)).collect();
        self.turn = (self.turn + 1) % (group.len() + 1);
        let s = group.get(self.turn).unwrap_or(s);
        // Night, storm and depth each bring their own residents.
        let shift = u64::from(s.night) | u64::from(s.storm) << 1 | u64::from(underground) << 2;
        let others: Vec<DVec3> = self.prey.iter().filter(|p| p.mine).map(|p| p.at).collect();
        let far = |c: &Creature, m: f64| !others.iter().chain([&s.player]).any(|p| c.position.distance(*p) <= m + c.size);
        self.creatures.retain(|c| c.remote.is_some() || !far(c, range.forget) && (c.key >> 61 == shift || !far(c, 45.0)));
        let q = s.player.normalize() * radius_m;
        let (east, north) = frame(q.normalize());
        let side = 2 * range.rings + 1;
        for i in 0..side * side {
            let (x, y) = (f64::from(i % side - range.rings), f64::from(i / side - range.rings));
            let probe = q + (east * x + north * y) * range.cell;
            let Some(cell) = own_cell(seed, DOMAIN, probe, radius_m, range.cell, range.margin) else { continue };
            if cell.center.distance(q) > range.reach {
                continue;
            }
            for rooted in [false, true] {
                let hash = mix64(cell.hash ^ shift << 3 ^ u64::from(rooted));
                let key = hash >> 3 << 4 >> 4 & !(7 << 61) | shift << 61;
                if self.dead.contains(&key) || self.creatures.iter().any(|c| c.key & !15 == key & !15) || unit(hash, 1) > 0.72 {
                    continue;
                }
                let Some((at, context)) = place(cell.center.normalize()) else { continue };
                // Nobody appears right in front of the visor.
                if at.distance(s.player) < range.shy {
                    continue;
                }
                // By day on the surface most hunters keep to their dens.
                let calm = !underground && !s.night && !s.storm && unit(hash, 7) < 0.45;
                let drawn = resident(hash, rooted, at, &context).unwrap_or_else(|| exobio::draw(hash, &context, |p| p.rooted() == rooted && !(calm && p.hostile())));
                let Some(id) = drawn else { continue };
                self.settle(id, key, hash, at, &place);
            }
        }
    }

    fn settle(&mut self, id: Id, key: u64, hash: u64, at: DVec3, place: &impl Fn(DVec3) -> Option<(DVec3, ExobiologySpawnContext)>) {
        let p = exobio::get(id);
        let group = match (p.act, p.tier()) {
            (_, LifeScaleTier::ApexCreature | LifeScaleTier::TitanMegastructure) => 1,
            _ if p.has(exobio::look::CASTES) => 3 + hash % 3,
            (Act::Graze, _) => 4 + hash % 4,
            _ if p.rooted() => 2 + hash % 5,
            (Act::Flee | Act::Drift, _) => 1 + hash % 4,
            _ => 1 + hash % 2,
        };
        let (east, north) = frame(at.normalize());
        for i in 0..group {
            let rooted = p.rooted();
            let limit = if rooted { MAX_ROOTED } else { MAX_MOBILE };
            if self.creatures.iter().filter(|c| c.phylum().rooted() == rooted).count() >= limit {
                return;
            }
            let own = key & !15 | i;
            if self.dead.contains(&own) {
                continue;
            }
            let (a, d) = (unit(hash, 20 + i) * std::f64::consts::TAU, unit(hash, 40 + i).sqrt() * (6.0 + f64::from(p.size) * group as f64 * 0.4).min(34.0));
            let Some((spot, _)) = place((at + (east * a.cos() + north * a.sin()) * d).normalize()) else { continue };
            self.creatures.push(born(id, own, spot, hash ^ i));
        }
    }

    /// Puts one individual down (commands and captures).
    pub fn place_one(&mut self, id: Id, at: DVec3) {
        let key = mix64(at.x.to_bits() ^ u64::from(id)) & !15;
        self.creatures.push(born(id, key, at, key));
    }

    /// Puts down a member of a colony, which stays as those of `populate` do.
    pub fn place_resident(&mut self, id: Id, at: DVec3, s: &Senses, underground: bool) {
        if self.follows || self.creatures.iter().filter(|c| !c.phylum().rooted()).count() >= MAX_MOBILE + 6 {
            return;
        }
        let shift = u64::from(s.night) | u64::from(s.storm) << 1 | u64::from(underground) << 2;
        let key = mix64(at.x.to_bits() ^ u64::from(id) ^ self.creatures.len() as u64) >> 3 & !15 | shift << 61;
        self.creatures.push(born(id, key, at, key));
    }

    /// Moves everybody one step. `ground(p)` is the floor radius under a
    /// point, `None` where the terrain is not loaded; `water(p)` the liquid surface radius over it, if any.
    pub fn tick(&mut self, dt: f64, time: f64, s: &Senses, ground: impl Fn(DVec3) -> Option<f64>, water: impl Fn(DVec3) -> Option<f64>) -> Outcome {
        let mut out = Outcome { gravity: 1.0, pace: 1.0, ..Default::default() };
        let busy = |c: &Creature| !c.phylum().rooted() && matches!(c.state, State::Alert | State::Strike);
        let mut attackers = self.creatures.iter().filter(|c| busy(c)).count();
        let healers: Vec<DVec3> = self.creatures.iter().filter(|c| c.phylum().quirk() == Some(Quirk::Mend)).map(|c| c.position).collect();
        for c in self.creatures.iter_mut().filter(|c| c.health > 0.0 && healers.iter().any(|h| h.distance(c.position) < 12.0 + c.size)) {
            c.health = (c.health + 2.0 * dt).min(max_health(c.phylum()));
        }
        let crowd: Vec<(DVec3, f64)> = self.creatures.iter().map(|c| (c.position, c.size)).collect();
        // shortcut: rock does not muffle a noise, trace it if caves empty at every shot.
        let noises: Vec<(DVec3, f64)> = std::iter::once((s.player, s.noise)).chain(self.prey.iter().map(|p| (p.at, p.vibration * CARRY_M))).collect();
        for (i, c) in self.creatures.iter_mut().enumerate() {
            let was = busy(c);
            c.heard = match noises.iter().find(|(at, far)| at.distance(c.position) < *far) {
                Some((at, _)) => Some((*at, HEED_S)),
                None => c.heard.map(|(at, left)| (at, left - dt)).filter(|h| h.1 > 0.0),
            };
            if !was && attackers >= ATTACKERS && c.state == State::Idle && !c.phylum().rooted() {
                c.clock = c.clock.max(0.1);
            }
            if let Some(mut track) = c.remote {
                let (to, _) = track.glide(dt);
                c.remote = Some(track);
                let leap = to.distance(c.position);
                c.gait += leap;
                if leap > 4.0 && matches!((c.phylum().act, c.phylum().quirk()), (Act::Blink, _) | (_, Some(Quirk::Dash(..) | Quirk::Vanish))) {
                    c.ghost = Some((c.position, 1.2));
                } else if let Some((at, left)) = c.ghost {
                    c.ghost = (left > dt).then_some((at, left - dt));
                }
                c.position = to;
                c.clock -= dt;
                c.flash = (c.flash - dt).max(0.0);
                if fields(c, dt, s, &mut out) {
                    // It burst under this player: the keeper has to know.
                    self.burst.push((track.owner, c.key));
                }
                continue;
            }
            // It minds whoever is nearest; what it does to another player is
            // sent there. Fields act on everyone, each on their own machine.
            let near = |p: &Prey| p.at.distance_squared(c.position);
            let other = self.prey.iter().filter(|p| !p.peaceful && (s.peaceful || near(p) < s.player.distance_squared(c.position))).min_by(|a, b| near(a).total_cmp(&near(b)));
            if fields(c, dt, s, &mut out) {
                continue;
            }
            if let Some(p) = other {
                let theirs = s.of(p);
                let mut felt = Outcome::default();
                step(c, i, &crowd, dt, time, &theirs, &ground, &water, &mut felt);
                out.voices.append(&mut felt.voices);
                out.bursts.append(&mut felt.bursts);
                let mut harm = Harm { battery: felt.battery, blow: felt.blow, push: felt.push, ..Default::default() };
                for (element, dose) in felt.hazards {
                    harm.hazards[element.hazard()] += dose;
                }
                if harm != Harm::default() {
                    self.harm.push((p.id, harm));
                }
            } else {
                step(c, i, &crowd, dt, time, s, &ground, &water, &mut out);
            }
            attackers += usize::from(!was && busy(c));
        }
        // The spent ones are remembered only when they died of this.
        self.creatures.retain(|c| c.health > 0.0 || c.remote.is_some());
        // Ease the fields so nobody is thrown when crossing their edge.
        let ease = 1.0 - (-dt * 3.0).exp();
        self.gravity = self.gravity_factor() + (out.gravity - self.gravity_factor()) * ease;
        self.pace = self.pace_factor() + (out.pace - self.pace_factor()) * ease;
        out
    }

    /// Looks for lamps around one light-minded creature at a time.
    pub fn see_lamps(&mut self, dt: f64, player: DVec3, lamp_over: impl Fn(DVec3) -> Option<DVec3>) {
        self.lamp_clock -= dt;
        if self.lamp_clock > 0.0 {
            return;
        }
        self.lamp_clock = 0.2;
        self.lamp_turn += 1;
        let mut minds: Vec<_> = self.creatures.iter_mut().filter(|c| c.remote.is_none() && (c.phylum().shuns_light() || c.phylum().seeks_light())).collect();
        let n = minds.len().max(1);
        if let Some(c) = minds.get_mut(self.lamp_turn % n) {
            let at = c.position;
            let hunted = self.prey.iter().map(|p| p.at).chain([player]).min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)));
            c.lamp = lamp_over(at).or_else(|| hunted.filter(|_| c.phylum().shuns_light()).and_then(&lamp_over));
        }
    }

    /// What living fields do to a shot that flies `reach` metres: the share of
    /// its strength left, and the magnetic being that swallows it.
    /// shortcut: a wall between the path and the magnet is ignored, trace it if shots visibly cross rock.
    pub fn shot(&self, eye: DVec3, forward: DVec3, reach: f64) -> (f64, Option<usize>) {
        let (mut left, mut magnet) = (1.0_f64, None);
        for (i, c) in self.creatures.iter().enumerate() {
            let along = (c.center() - eye).dot(forward).clamp(0.0, reach);
            if (eye + forward * along).distance(c.center()) < field_m(c) {
                match c.phylum().act {
                    Act::Stasis => left = left.min(SLOW),
                    Act::Magnet if magnet.is_none_or(|(_, m)| along < m) => magnet = Some((i, along)),
                    _ => {}
                }
            }
        }
        (left, magnet.map(|(i, _)| i))
    }

    /// Index of the creature in the way of a blow.
    pub fn aimed(&self, eye: DVec3, forward: DVec3, reach: f64) -> Option<(usize, f64)> {
        self.creatures
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                let body = (c.size * 0.38).max(0.4);
                let along = (c.center() - eye).dot(forward);
                let miss = (c.center() - eye - forward * along).length();
                let near = (along - body).max(0.0);
                (along > -body && near <= reach && miss < body).then_some((i, near))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Damage from the astronaut; returns the body when it dies.
    pub fn hurt(&mut self, index: usize, damage: f64, push: DVec3) -> Option<Creature> {
        let c = &mut self.creatures[index];
        let full = max_health(c.phylum());
        let quirk = c.phylum().quirk();
        c.health -= damage
            * match quirk {
                Some(Quirk::Plated) if push.dot(c.heading) < 0.0 => 0.4,
                Some(Quirk::Pupate) if c.pupa > 0.0 => 0.3,
                _ => 1.0,
            };
        if quirk == Some(Quirk::Pupate) && c.pupa == 0.0 && (0.0..full * 0.4).contains(&c.health) && c.health > 0.0 {
            c.pupa = 8.0;
        }
        c.flash = 0.18;
        c.angry = 14.0;
        c.knock = push / (1.0 + c.size * 0.6);
        // A herd answers together.
        let (id, at) = (c.id, c.position);
        let dead = c.health <= 0.0;
        for o in self.creatures.iter_mut().filter(|o| o.id == id && o.position.distance(at) < 40.0) {
            o.angry = o.angry.max(8.0);
        }
        dead.then(|| {
            let c = self.creatures.remove(index);
            self.dead.insert(c.key);
            c
        })
    }

    /// The strongest light among the living: place, colour, strength.
    pub fn lamp(&self, eye: DVec3) -> Option<(DVec3, [f32; 3], f32)> {
        self.creatures
            .iter()
            .filter(|c| exobio::profile(c.id, 0).emits_dynamic_light)
            .map(|c| {
                let p = c.phylum();
                let charge = if c.state == State::Alert { 1.8 } else { 1.0 };
                (c.center(), p.rgb.map(|v| f32::from(v) / 255.0), (0.5 + c.size.sqrt() * 0.5).min(3.0) as f32 * charge)
            })
            .filter(|(at, ..)| at.distance(eye) < 60.0)
            .max_by(|a, b| {
                let w = |l: &(DVec3, [f32; 3], f32)| f64::from(l.2) / (4.0 + l.0.distance_squared(eye));
                w(a).total_cmp(&w(b))
            })
    }
}

/// A body to show, not to simulate.
pub fn figure(id: Id, key: u64, at: DVec3, heading: DVec3, size: f64) -> Creature {
    Creature { heading, size, ..born(id, key, at, key) }
}

fn born(id: Id, key: u64, spot: DVec3, hash: u64) -> Creature {
    let p = exobio::get(id);
    let (east, north) = frame(spot.normalize());
    let a = unit(hash, 3) * std::f64::consts::TAU;
    let size = exobio::grown(id, hash);
    Creature {
        id,
        key,
        home: spot,
        position: spot,
        heading: east * a.cos() + north * a.sin(),
        size,
        health: max_health(p),
        state: State::Idle,
        clock: 0.0,
        gait: unit(hash, 4) * 10.0,
        flash: 0.0,
        knock: DVec3::ZERO,
        angry: 0.0,
        ghost: None,
        tilt: (0.0, 0.0),
        velocity: DVec3::ZERO,
        fall: 0.0,
        veer: (DVec3::ZERO, 0.0),
        aim: DVec3::ZERO,
        used: false,
        chase: 0.0,
        voice: 4.0 + unit(hash, 5) * 20.0,
        lamp: None,
        roof: 0.0,
        heard: None,
        pupa: 0.0,
        tint: None,
        remote: None,
    }
}

fn flat(v: DVec3, up: DVec3) -> DVec3 {
    v - up * v.dot(up)
}

/// Seconds a creature minds a noise.
const HEED_S: f64 = 6.0;

/// Pace inside a field of slow time.
const SLOW: f64 = 0.38;

/// Radius of the field a being bends around itself.
fn field_m(c: &Creature) -> f64 {
    match c.phylum().act {
        Act::Levitate => 5.0 + c.size * 2.0,
        Act::Stasis => 5.0 + c.size * 1.6,
        Act::Magnet => 4.0 + c.size * 2.0,
        _ => 0.0,
    }
}

/// Fields and touch: what a being does to the astronaut without choosing to.
/// True when it burst.
fn fields(c: &mut Creature, dt: f64, s: &Senses, out: &mut Outcome) -> bool {
    let p = c.phylum();
    let up = c.position.normalize();
    let to = s.player - c.position;
    let gap = flat(to, up).length();
    let reach = gap.max(to.dot(up).abs() - c.size * 0.5);
    let body = c.size * 0.5;
    let noticed = s.vibration > 0.5 && !s.crouched;
    let toward = flat(to, up).normalize_or_zero();
    let here = c.position;
    let say = |out: &mut Outcome, v: Voice, range: f64| out.voices.push((v, here, range));
    if reach < body + 5.0 {
        match p.quirk() {
            Some(Quirk::Air) => out.oxygen += 1.5 * dt,
            Some(Quirk::Shield) => out.shield = 4.0 * dt,
            Some(Quirk::Warm) => out.warm = true,
            Some(Quirk::Fog) => out.fog = true,
            _ => {}
        }
    }
    match p.act {
        Act::Levitate if reach < field_m(c) => out.gravity = out.gravity.min(0.32),
        Act::Stasis if reach < field_m(c) => out.pace = out.pace.min(SLOW),
        Act::Magnet if reach < field_m(c) && reach > body + 0.6 => out.push += toward * -1.0 * 5.5 * dt,
        Act::Slick if gap < body => out.slick = true,
        // Overlapping bodies burn like one.
        Act::Corrode if reach < body + 0.7 && !out.hazards.iter().any(|h| h.0 == Element::Acid) => out.hazards.push((Element::Acid, 5.0 * dt)),
        Act::Cushion if gap < body => out.bounce = true,
        Act::Recharge if reach < body + 1.6 => {
            // A storm fills them faster than it can be drained.
            out.battery += if s.storm { 12.0 } else { 5.0 } * dt;
            out.hazards.push((Element::Bolt, 1.2 * dt));
            if c.voice < 0.0 {
                c.voice = 2.0;
                say(out, Voice::Crackle, 25.0);
            }
        }
        Act::Burst if reach < body + 0.6 && !s.crouched && !s.peaceful => {
            c.health = 0.0;
            out.hazards.push((Element::Acid, 9.0));
            out.voices.push((Voice::Snap, c.position, 30.0));
            out.bursts.extend((0..5).map(|i| (c.position + up * (0.4 + 0.3 * f64::from(i)), [0.72, 0.84, 0.36])));
            return true;
        }
        Act::Pulse if noticed && reach < 14.0 && c.state == State::Idle => {
            c.state = State::Recharge;
            c.clock = 5.0;
            say(out, Voice::Chime, 30.0);
        }
        _ => {}
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn step(c: &mut Creature, index: usize, crowd: &[(DVec3, f64)], dt: f64, time: f64, s: &Senses, ground: &impl Fn(DVec3) -> Option<f64>, water: &impl Fn(DVec3) -> Option<f64>, out: &mut Outcome) {
    let p = c.phylum();
    let up = c.position.normalize();
    let to = s.player - c.position;
    let gap = flat(to, up).length();
    let reach = gap.max(to.dot(up).abs() - c.size * 0.5);
    let body = c.size * 0.5;
    c.flash = (c.flash - dt).max(0.0);
    c.angry = (c.angry - dt).max(0.0);
    c.clock -= dt;
    c.voice -= dt;
    if let Some((_, left)) = &mut c.ghost {
        *left -= dt;
        if *left <= 0.0 {
            c.ghost = None;
        }
    }
    if c.pupa > 0.0 {
        c.pupa = if c.pupa > dt { c.pupa - dt } else { -1.0 };
        c.health = (c.health + max_health(p) * 0.06 * dt).min(max_health(p));
        (c.state, c.clock, c.velocity) = (State::Idle, 0.0, DVec3::ZERO);
        // One caught in the air comes down first.
        let r = c.position.length();
        if let Some(floor) = ground(c.position).filter(|f| *f < r) {
            c.position *= (r - 6.0 * dt).max(floor) / r;
        }
        return;
    }
    let noticed = s.vibration > 0.5 && !s.crouched;
    if c.chase < 0.0 {
        c.chase = (c.chase + dt).min(0.0);
    }
    let bored = c.chase < 0.0 && c.angry <= 0.0;
    let quirk = p.quirk();
    let minds = p.hostile() && (quirk != Some(Quirk::Shy) || reach < body + 4.0 || c.state != State::Idle);
    let fight = !s.peaceful && !bored && (minds || c.angry > 0.0 && p.act != Act::Flee && p.act != Act::Graze);
    let mut wish = DVec3::ZERO;
    let mut rush = 1.0;
    let toward = flat(to, up).normalize_or_zero();
    let here = c.position;
    let say = |out: &mut Outcome, v: Voice, range: f64| out.voices.push((v, here, range));
    let warn = |c: &mut Creature, secs: f64| {
        c.state = State::Alert;
        c.clock = secs;
    };
    // —— Intent ——
    match c.state {
        // Pain is stronger than the fear of light.
        State::Idle if c.lamp.is_some() && c.angry <= 0.0 => {
            let way = flat(c.lamp.unwrap_or(here) - here, up);
            if p.shuns_light() {
                // Out of the light it only waits.
                if way.length() < 14.0 {
                    wish = -way.normalize_or(c.heading);
                    rush = 1.3;
                }
            } else if way.length() > 1.5 + c.size {
                wish = way.normalize();
            }
        }
        State::Idle => {
            let smell = crate::universe::airtide::scent(s.wind, c.position - s.player) * match p.act {
                Act::Shock => 0.6 + s.charge,
                // Apexes come to drilling, a charged suit and storms.
                _ if p.tier() == LifeScaleTier::ApexCreature => 0.8 + s.vibration * 0.12 + s.charge * 0.2 + if s.storm { 0.4 } else { 0.0 },
                _ => 1.0,
            };
            let sees = if let Some(Quirk::Hears(far)) = quirk { noticed && reach < far } else { reach < (14.0 + c.size * 0.9).min(60.0) * smell * if s.crouched { 0.45 } else { 1.0 } };
            let ready = c.clock <= 0.0;
            match p.act {
                Act::Snap if fight && ready && noticed && reach < body + 1.6 => {
                    warn(c, 0.95);
                    say(out, Voice::Growl, 25.0);
                }
                Act::Pull if fight && ready && noticed && reach < c.size * 1.1 + 3.0 => {
                    warn(c, 0.9);
                    say(out, Voice::Growl, 25.0);
                }
                Act::Breath(_) if fight && sees && ready => {
                    c.aim = (s.player - c.center()).normalize_or_zero();
                    warn(c, 1.8);
                    say(out, Voice::Roar, 140.0);
                }
                Act::Blink if fight && sees && ready => {
                    let behind = flat(-s.look, s.player.normalize()).normalize_or(toward);
                    c.aim = s.player + behind * (1.6 + c.size * 0.4);
                    warn(c, 0.85);
                    say(out, Voice::Dissonance, 45.0);
                }
                Act::Mimic => {
                    let watched = s.look.dot((c.center() - s.eye).normalize_or_zero()) > 0.55;
                    // It waits for the back to turn, then is suddenly there.
                    if quirk == Some(Quirk::Vanish) && !s.peaceful && !watched && ready && (8.0..28.0).contains(&reach) {
                        let d = (s.player - toward * (3.5 + c.size)).normalize();
                        if let Some(floor) = ground(d * (s.player.length() + 1.5)).filter(|f| (f - s.player.length()).abs() < 3.0) {
                            c.ghost = Some((c.position, 1.2));
                            c.position = d * floor;
                            c.clock = 9.0;
                        }
                    } else if !s.peaceful && !watched && (3.0..28.0).contains(&reach) {
                        wish = toward;
                        rush = 1.4;
                    }
                }
                Act::Ambush if fight && ready && reach < body + 5.0 && !s.crouched => {
                    warn(c, 0.55);
                    say(out, Voice::Shriek, 35.0);
                }
                Act::Graze | Act::Flee if c.angry > 0.0 || c.heard.is_some() || reach < if s.crouched { 4.0 } else { 9.0 + c.size } * if p.act == Act::Flee { 1.5 } else { 0.8 } => {
                    wish = -c.heard.map_or(toward, |(at, _)| flat(at - here, up).normalize_or(toward));
                    rush = 2.1;
                }
                // A plant that hunts can only answer what touches it.
                _ if fight && ready && p.rooted() && p.act == Act::Shock && reach < body + 1.4 => {
                    warn(c, 0.6);
                    say(out, Voice::Crackle, 25.0);
                }
                _ if fight && !p.rooted() && (sees || c.angry > 0.0) && !matches!(p.act, Act::Ambush | Act::Breath(_) | Act::Blink) => {
                    wish = toward;
                    rush = 1.55;
                    c.chase = c.chase.max(0.0) + dt;
                    if c.chase > CHASE_S {
                        c.chase = -REST_S;
                    }
                    if reach < body + 1.4 && ready {
                        warn(c, 0.5);
                        say(out, Voice::Growl, 30.0);
                    }
                }
                // Hunters go and see what made the noise.
                _ if fight && !p.rooted() && p.act != Act::Ambush => {
                    if let Some(way) = c.heard.map(|(at, _)| flat(at - here, up)).filter(|w| w.length() > body + 3.0) {
                        wish = way.normalize();
                    }
                }
                _ => {}
            }
        }
        State::Alert if c.clock <= 0.0 => {
            c.state = State::Strike;
            c.clock = match p.act {
                Act::Breath(_) => 1.7,
                Act::Pull => 1.5,
                _ => 0.35,
            };
            c.used = false;
            match p.act {
                Act::Snap => say(out, Voice::Snap, 40.0),
                Act::Blink => {
                    // The residue of the jump stays where it left.
                    if let Some(floor) = ground(c.aim) {
                        c.ghost = Some((c.position, 1.2));
                        let d = c.aim.normalize();
                        c.position = d * floor;
                        (c.velocity, c.fall) = (DVec3::ZERO, 0.0);
                        out.bursts.push((c.position + d, [0.62, 0.40, 1.0]));
                    }
                }
                _ => {}
            }
        }
        State::Strike => {
            let mut spent = 0.0;
            match p.act {
                Act::Breath(e) => {
                    // A cone fixed at the telegraph: stepping aside works.
                    let maw = c.center();
                    let d = s.player - maw;
                    let range = 12.0 + c.size * 0.9;
                    if d.length() < range && d.normalize_or_zero().dot(c.aim) > 0.90 && !s.peaceful {
                        out.hazards.push((e, blow(p) * dt * 0.95));
                    }
                    let far = ((time * 9.0).fract()) * range;
                    out.bursts.push((maw + c.aim * far, e.color()));
                }
                Act::Pull if reach > 1.8 => out.push += (c.center() - s.player).normalize_or_zero() * 13.0 * dt,
                _ if !c.used => {
                    c.used = true;
                    if let Some(rod) = s.rod.filter(|_| p.act == Act::Shock || p.home == exobio::Home::Storm) {
                        // Grounded: the charge runs down the metal and spends the being.
                        c.health = (c.health * 0.6).max(1.0);
                        c.flash = 0.3;
                        c.clock = 0.0;
                        spent = 6.0;
                        out.bursts.extend((1..5).map(|i| (c.center().lerp(rod, f64::from(i) * 0.25), Element::Bolt.color())));
                        say(out, Voice::Crackle, 40.0);
                    } else if reach < body + if p.act == Act::Snap { 0.4 } else { 2.0 } && !s.peaceful {
                        out.blow += blow(p);
                        // A few good hits satisfy a hunter nobody fights.
                        c.chase = c.chase.max(0.0) + CHASE_S / 3.0;
                        if c.chase > CHASE_S {
                            c.chase = -REST_S;
                        }
                        if p.act == Act::Shock {
                            out.battery -= 12.0;
                            say(out, Voice::Crackle, 30.0);
                        }
                    }
                }
                _ => {}
            }
            if c.clock <= 0.0 {
                c.state = State::Recharge;
                c.clock = match p.act {
                    Act::Snap | Act::Pull | Act::Breath(_) | Act::Blink => 5.0,
                    _ => 2.2_f64.max(spent),
                };
            }
        }
        State::Recharge if c.clock <= 0.0 => {
            c.state = State::Idle;
            c.clock = 0.0;
        }
        _ => {}
    }
    if let Some(Quirk::Dash(far, every)) = quirk.filter(|_| c.state == State::Idle && c.clock <= 0.0) {
        c.clock = every;
        let d = (here + flat(c.heading, up).normalize_or_zero() * far).normalize();
        // Never into a hill, nor over ground that is not there yet.
        if let Some(floor) = ground(d * here.length()).filter(|f| *f < here.length()) {
            c.ghost = Some((here, 1.2));
            c.position = d * here.length().min(floor + 5.0 + c.size);
            out.bursts.extend((0..8).map(|i| (here.lerp(c.position, f64::from(i) / 7.0), p.rgb.map(|v| f32::from(v) / 255.0))));
        }
    }
    // The rest stop and turn to a noise for a moment.
    let listens = c.heard.filter(|h| wish == DVec3::ZERO && h.1 > HEED_S - 2.0 && c.state == State::Idle && !p.flies());
    let still = quirk == Some(Quirk::Still) && c.angry <= 0.0 || quirk == Some(Quirk::Hang) || listens.is_some()
        || quirk == Some(Quirk::Sleeps) && s.night && c.angry <= 0.0 && wish == DVec3::ZERO;
    // —— Movement ——
    if !still && !p.rooted() && wish == DVec3::ZERO && matches!(c.state, State::Idle | State::Recharge) {
        // Wander: drift around home, turning slowly; herds share a phase.
        let herd = (c.key >> 4) as f64 * 1e-3 % 100.0;
        let turn = ((time * 0.07 + herd).sin() + (time * 0.023 + (c.key & 15) as f64).sin()) * 0.5;
        let back = flat(c.home - c.position, up);
        let rests = !p.flies() && !p.swims() && (time * 0.05 + herd + (c.key & 15) as f64 * 0.7).sin() > 0.25;
        wish = if rests {
            DVec3::ZERO
        } else if back.length() > 30.0 + c.size {
            back.normalize()
        } else {
            (flat(c.heading, up) + up.cross(c.heading) * turn * dt).normalize_or_zero()
        };
        rush = match quirk {
            Some(Quirk::Glides) => if (time + herd) % 11.0 < 3.0 { 0.9 } else { 0.28 },
            _ => 0.45,
        };
    }
    // Shut in a blow it stands, but keeps facing whom it warned.
    let face = if matches!(c.state, State::Alert) { if matches!(p.act, Act::Breath(_)) { flat(c.aim, up).normalize_or_zero() } else { toward } } else { listens.map_or(DVec3::ZERO, |(at, _)| flat(at - here, up).normalize_or_zero()) };
    if quirk == Some(Quirk::Hang) && c.state == State::Idle && c.angry <= 0.0 && !c.used {
        let r = here.length();
        if c.roof == 0.0 {
            // Asked from inside rock, the floor comes back above the question.
            c.roof = (2..32).map(|h| r + f64::from(h) * 0.5).find(|h| ground(up * *h).is_some_and(|f| f > *h)).map_or(-1.0, |h| h + 0.5);
        }
        if c.roof > 0.0 {
            c.position = up * (c.roof - c.size).max(r);
        }
        return;
    }
    travel(c, index, crowd, Going { wish, rush, face, fight }, dt, time, s, ground, water, out);
    if c.voice < 0.0 {
        c.voice = 14.0 + unit(c.key, time as u64) * 26.0;
        if !p.rooted() {
            let v = if c.size > 14.0 { Voice::Roar } else if p.act == Act::Pulse { Voice::Chime } else { Voice::Growl };
            out.voices.push((v, c.position, 25.0 + c.size * 3.0));
        }
    }
}

/// What the creature decided this frame.
struct Going {
    wish: DVec3,
    rush: f64,
    face: DVec3,
    fight: bool,
}

#[allow(clippy::too_many_arguments)]
fn travel(c: &mut Creature, index: usize, crowd: &[(DVec3, f64)], go: Going, dt: f64, time: f64, s: &Senses, ground: &impl Fn(DVec3) -> Option<f64>, water: &impl Fn(DVec3) -> Option<f64>, out: &mut Outcome) {
    let p = c.phylum();
    let (up, from) = (c.position.normalize(), c.position.length());
    if p.rooted() {
        // Plants drop with the soil dug from under them.
        if let Some(floor) = ground(c.position).filter(|f| *f < from - 0.05) {
            c.fall -= s.gravity * dt;
            c.position = up * (from + c.fall * dt).max(floor);
        } else {
            c.fall = 0.0;
        }
        return;
    }
    let flies = p.flies();
    // Legs step up what they are tall enough for.
    let leg = (c.size * 0.45).max(1.1);
    let native = water(c.home).is_some();
    let phases = p.quirk() == Some(Quirk::Phase);
    let hop = match p.quirk() {
        Some(Quirk::Hop(up, along)) => Some((up, along)),
        _ => None,
    };
    let airborne = hop.is_some() && c.fall != 0.0;
    let depth = |d: DVec3, floor: f64| water(d * floor).map_or(0.0, |level| level - floor);
    let wet = depth(up, from) > 0.0;
    // Change of height towards `dir`, or nothing if it cannot go there.
    let open = |dir: DVec3| -> Option<f64> {
        let d = (c.position + dir * (c.size * 0.5 + 0.6).min(6.0)).normalize();
        let floor = ground(d * (from + leg))?;
        let rise = floor - from;
        let fits = if flies && !phases {
            // Inside rock above and below: a cave wall, not a hill.
            rise <= leg || ground(d * (from + 9.0))? < from + 9.0
        } else if phases {
            true
        } else if native {
            rise <= leg && depth(d, floor) > c.size * 0.35
        } else {
            rise <= leg && (rise > -(c.size * 0.7).max(3.2) || wet) && (wet || depth(d, floor) < c.size * 0.6)
        };
        fits.then_some(rise)
    };
    let turned = |v: DVec3, a: f64| glam::DQuat::from_axis_angle(up, a) * v;
    let (mut way, mut ahead) = (DVec3::ZERO, 0.0);
    let mut veer = (c.veer.0, c.veer.1 - dt);
    if go.wish != DVec3::ZERO {
        let last = up.dot(go.wish.cross(veer.0));
        let side = if last != 0.0 { last.signum() } else if c.key & 1 == 0 { 1.0 } else { -1.0 };
        let kept = Some(flat(veer.0, up).normalize_or_zero()).filter(|d| veer.1 > 0.0 && *d != DVec3::ZERO).and_then(|d| open(d).map(|rise| (d, rise)));
        let turns = [0.0, 0.7, -0.7, 1.4, -1.4, 2.2, -2.2, std::f64::consts::PI];
        if let Some(found) = kept {
            (way, ahead) = found;
        } else if let Some((a, rise)) = turns.into_iter().find_map(|a| open(turned(go.wish, a * side)).map(|rise| (a, rise))) {
            (way, ahead) = (turned(go.wish, a * side), rise);
            veer = if a == 0.0 { (veer.0, 0.0) } else { (way, 1.6) };
        }
    }
    c.veer = veer;
    let front = flat(c.heading, up).normalize_or(up.any_orthonormal_vector());
    let look = if way != DVec3::ZERO { way } else { go.face };
    let mut swing = 0.0;
    if look != DVec3::ZERO {
        // Turn first, then go: heavy bodies come about slowly.
        let angle = up.dot(front.cross(look)).atan2(front.dot(look));
        let rate = 5.0 / (1.0 + c.size * 0.12);
        swing = angle.clamp(-rate * dt, rate * dt);
    }
    c.heading = turned(front, swing);
    let pace = speed(p) * go.rush;
    let target = c.heading * (pace * ((c.heading.dot(way) - 0.2) / 0.8).clamp(0.0, 1.0));
    c.velocity = flat(c.velocity, up);
    if !airborne {
        c.velocity += (target - c.velocity).clamp_length_max(speed(p) * 3.5 * dt);
    }
    c.knock *= (-dt * 5.0).exp();
    let mut push = flat(c.knock, up);
    // Bodies keep apart, the astronaut's included.
    if !flies {
        let gap = flat(s.player - c.position, up);
        let inside = c.size * 0.275 + 0.35 - gap.length();
        if inside > 0.0 {
            push -= gap.normalize_or_zero() * inside * 4.0;
        }
    }
    for (i, (at, size)) in crowd.iter().enumerate() {
        let apart = flat(c.position - *at, up);
        let room = (c.size + size) * 0.3 - apart.length();
        if i != index && room > 0.0 && (at.length() - from).abs() < c.size.max(*size) {
            push += apart.try_normalize().unwrap_or(c.heading * if i > index { 1.0 } else { -1.0 }) * room.min(1.0) * 3.0;
        }
    }
    let next = (c.position + (c.velocity + push) * dt).normalize();
    let Some(mut floor) = ground(next * (from + leg)) else {
        c.velocity = DVec3::ZERO;
        return;
    };
    let mut next = next;
    if phases && floor - from > leg {
        // Through the rock, at the height it came in.
        if c.ghost.is_none() {
            c.ghost = Some((c.position, 0.6));
        }
        c.gait += (next * from).distance(c.position);
        c.position = next * from;
        return;
    }
    if floor - from > leg && (!flies || way == DVec3::ZERO) || native && depth(next, floor) < c.size * 0.2 && depth(up, ground(c.position).unwrap_or(from)) >= c.size * 0.2 {
        // A wall, or the shore for who breathes water.
        (c.velocity, c.knock, c.veer.1) = (c.velocity * 0.5, DVec3::ZERO, 0.0);
        let Some(here) = ground(c.position) else { return };
        (next, floor) = (up, here);
    }
    let mut lean = (0.0, 0.0);
    let ease = |rate: f64| 1.0 - (-dt * rate).exp();
    let r = if flies {
        let high = floor.max(from + ahead);
        let mut hover = if go.fight && c.state != State::Idle { 2.5 } else { 3.5 + c.size * 0.9 } + (time * 0.8 + (c.key & 63) as f64).sin() * 0.5;
        // Under a low roof it flies lower.
        if ground(next * (high + hover + c.size * 0.5)).is_some_and(|f| f > high + 1.0) {
            hover = hover.min(1.0 + c.size * 0.3);
        }
        let climb = ((high + hover - from) * 1.5).clamp(-6.0, 7.0);
        lean = ((climb * 0.06).clamp(-0.4, 0.4), (swing / dt.max(1e-4) * 0.25).clamp(-0.6, 0.6));
        from + climb * dt
    } else if let Some(level) = water(next * floor) {
        // Bottom dwellers keep their depth, the others float.
        c.fall = 0.0;
        let to = if p.swims() {
            // `position` is the belly: the whole body stays under water.
            floor + (level - c.size * 0.8 - floor).max(0.0) * (0.3 + 0.6 * unit(c.key, 7) + 0.08 * (time * 0.4 + (c.key & 63) as f64).sin())
        } else {
            c.home.length().clamp(floor, (level - c.size * 0.4).max(floor))
        };
        from + (to - from) * ease(if p.swims() { 0.8 } else { 3.0 })
    } else {
        if c.size > 1.2 {
            // Stands on the lie of the land, not on one block of it.
            let d = c.size * 0.3;
            let side = up.cross(c.heading);
            let at = |v: DVec3| ground((next * from + v * d).normalize() * (from + leg)).filter(|f| (f - floor).abs() <= leg).unwrap_or(floor);
            let (f, b, l, r) = (at(c.heading), at(-c.heading), at(-side), at(side));
            lean = (((f - b) / (2.0 * d)).atan().clamp(-0.45, 0.45), ((l - r) / (2.0 * d)).atan().clamp(-0.35, 0.35));
            if c.size > 3.0 {
                floor = floor.max((f + b + l + r) * 0.25);
            }
        }
        let gap = floor - from;
        if c.size > 3.0 && gap.abs() <= leg && c.fall == 0.0 {
            from + gap * ease(8.0 / (1.0 + c.size * 0.05))
        } else {
            let grounded = gap > -0.05 && c.fall <= 0.0;
            if let Some((leap, along)) = hop.filter(|_| grounded && way != DVec3::ZERO && c.velocity.length() > 0.3) {
                c.fall = leap;
                c.velocity = c.heading * pace * along;
            } else if grounded && c.size <= 3.0 && ahead > 0.3 && c.velocity.length() > 0.3 {
                // Hops the ledge in front of it.
                c.fall = (2.0 * s.gravity * (ahead + 0.25)).sqrt();
            } else if grounded {
                c.fall = 0.0;
            } else {
                c.fall = (c.fall - s.gravity * dt).max(-50.0);
            }
            let r = from + c.fall * dt;
            if r <= floor {
                c.fall = c.fall.max(0.0);
                if airborne {
                    c.velocity = c.velocity.clamp_length_max(pace);
                }
                floor.min(from + (7.0 + c.size) * dt)
            } else {
                r
            }
        }
    };
    if p.quirk() == Some(Quirk::North) {
        c.heading = frame(up).1;
    }
    let k = ease(6.0);
    c.tilt.0 += (lean.0 - c.tilt.0) * k;
    c.tilt.1 += (lean.1 - c.tilt.1) * k;
    let place = next * r;
    c.gait += flat(place - c.position, up).length();
    // Dust behind whoever charges.
    if go.rush > 1.0 && c.velocity.length() > 1.0 && c.size > 1.5 && (time * 9.0).fract() < dt * 9.0 {
        out.bursts.push((c.position - c.heading * c.size * 0.4 + up * 0.3, if flies { [0.8, 0.86, 0.92] } else { [0.62, 0.55, 0.44] }));
    }
    c.position = place;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::exobio::Place;

    const R: f64 = 500_000.0;
    fn senses(player: DVec3) -> Senses {
        Senses { player, eye: player + DVec3::Y * 1.6, look: DVec3::X, vibration: 1.0, noise: CARRY_M, crouched: false, charge: 1.0, peaceful: false, night: false, storm: false, wind: DVec3::ZERO, rod: None, gravity: 32.0 }
    }
    fn context() -> ExobiologySpawnContext {
        ExobiologySpawnContext { gravity_g: 1.0, temp_k: 290.0, pressure_atm: 1.0, radiation_msv_h: 0.0, war_ruin_density: 0.4, seismic_activity: 0.4, living: true, known: exobio::COUNT, place: Place { lush: true, ..Default::default() } }
    }
    fn alone(name: &str, at: f64) -> (Life, Senses) {
        let s = senses(DVec3::Y * R);
        let mut life = Life::default();
        life.place_one(exobio::find(name), (DVec3::Y * R + DVec3::X * at).normalize() * R);
        (life, s)
    }
    /// Every quirk of the compendia, seen from outside.
    #[test]
    fn each_quirk_does_what_its_page_says() {
        let far = |c: &Creature, from: DVec3| flat(c.position - from, DVec3::Y).length();
        // Leaps of tens of metres when it flees.
        let (mut life, s) = alone("Glaciohopper", 6.0);
        let (mut top, mut long, mut from) = (0.0_f64, 0.0_f64, life.creatures[0].position);
        for i in 0..600 {
            life.tick(1.0 / 60.0, f64::from(i) / 60.0, &s, |_| Some(R), |_| None);
            let c = &life.creatures[0];
            top = top.max(c.position.length() - R);
            if c.position.length() - R < 0.01 {
                from = c.position;
            }
            long = long.max(far(c, from));
        }
        assert!(top > 2.0 && long > 12.0, "leapt {top:.1} m up, {long:.1} m along");

        // A cliff all around stops a grazer, not a phase stag.
        let cliff = |p: DVec3| Some(if flat(p, DVec3::Y).x > 14.0 && p.length() < R + 30.0 { p.length() + 0.75 } else { R });
        let fled = |name: &str| {
            let (mut life, s) = alone(name, 6.0);
            for i in 0..600 {
                life.tick(1.0 / 60.0, f64::from(i) / 60.0, &s, cliff, |_| None);
            }
            life.creatures[0].position.x
        };
        assert!(fled("Phase-Stag") > 20.0, "{}", fled("Phase-Stag"));
        assert!(fled("Methaneelk") < 15.0, "{}", fled("Methaneelk"));

        // Blind: a crouched astronaut does not exist, a walking one does.
        let near = |crouched: bool| {
            let (mut life, mut s) = alone("Tremoridae", 30.0);
            (s.crouched, s.vibration) = (crouched, if crouched { 0.0 } else { 1.0 });
            run(&mut life, &s, 9.0);
            far(&life.creatures[0], s.player)
        };
        assert!(near(false) < 6.0 && near(true) > 15.0, "{} {}", near(false), near(true));

        // Calm from afar, reactive from close by.
        let blow = |at: f64| {
            let (mut life, s) = alone("Thermoventricle", at);
            life.creatures[0].heading = DVec3::X;
            run(&mut life, &s, 4.0).iter().any(|o| !o.hazards.is_empty())
        };
        assert!(blow(2.0) && !blow(12.0));

        // A long way in one step; a trail stays behind.
        let (mut life, s) = alone("Portal-Manta", 60.0);
        let before = life.creatures[0].position;
        life.tick(1.0 / 60.0, 0.0, &s, |_| Some(R - 90.0), |_| None);
        assert!(far(&life.creatures[0], before) > 45.0 && life.creatures[0].ghost.is_some());

        // Behind the back at once, still while looked at.
        let (mut life, mut s) = alone("Null-Mimic", 20.0);
        s.look = DVec3::X;
        run(&mut life, &s, 0.5);
        assert!(far(&life.creatures[0], s.player) > 18.0);
        s.look = -DVec3::X;
        run(&mut life, &s, 0.1);
        assert!(far(&life.creatures[0], s.player) < 6.0);

        // From the roof onto whoever walks under it.
        let (mut life, mut s) = alone("Stalactozoo", 12.0);
        let cave = |p: DVec3| Some(if p.length() > R + 6.0 { p.length() + 0.75 } else { R });
        for i in 0..30 {
            life.tick(1.0 / 60.0, f64::from(i) / 60.0, &s, cave, |_| None);
        }
        let c = &life.creatures[0];
        assert!(c.position.length() > R + 2.0, "hangs at {}", c.position.length() - R);
        s.player = c.home;
        let hurt: f64 = (0..180).map(|i| life.tick(1.0 / 60.0, 1.0 + f64::from(i) / 60.0, &s, cave, |_| None).blow).sum();
        assert!(hurt > 0.0 && life.creatures[0].position.length() < R + 0.5);

        // What helps the astronaut, and what helps the others.
        let gift = |name: &str| {
            let (mut life, s) = alone(name, 1.0);
            run(&mut life, &s, 0.1).pop().unwrap()
        };
        assert!(gift("Stromatolita").oxygen > 0.0 && gift("Melanocrusta").shield > 0.0 && gift("Cushionmoss").warm && gift("Sporecloud").fog);
        let (mut life, s) = alone("Cleanermite", 40.0);
        life.place_one(exobio::find("Hexapodia"), life.creatures[0].position + DVec3::X * 3.0);
        life.creatures[1].health = 1.0;
        run(&mut life, &s, 3.0);
        assert!(life.creatures[1].health > 6.0);

        let (mut life, s) = alone("Magnetoradia", 30.0);
        run(&mut life, &s, 2.0);
        let c = &life.creatures[0];
        assert!(c.heading.dot(frame(c.position.normalize()).1) > 0.999);
    }

    #[test]
    fn a_ship_that_turns_escapes_the_flame_and_the_hunter_gives_up() {
        let chase = |turn: f64| {
            let mut c = born(exobio::find("Jet-Wyvern"), 1, DVec3::Y * R - DVec3::X * 160.0, 1);
            c.velocity = DVec3::X * 120.0;
            let (mut ship, mut v, mut burnt, mut secs) = (DVec3::Y * R, DVec3::X * 120.0, 0.0, 0.0);
            while !c.spent(ship) {
                assert!(secs < 60.0, "never tires");
                ship += v / 60.0;
                if c.state == State::Alert {
                    v = glam::DQuat::from_rotation_y(turn / 60.0) * v;
                }
                burnt += f64::from(u8::from(c.pursue(1.0 / 60.0, ship, v))) / 60.0;
                secs += 1.0 / 60.0;
            }
            burnt
        };
        let (straight, turning) = (chase(0.0), chase(1.5));
        assert!(straight > 3.0 && turning < straight * 0.7, "{straight:.1} s against {turning:.1} s");
    }

    fn run(life: &mut Life, s: &Senses, secs: f64) -> Vec<Outcome> {
        (0..(secs * 60.0) as i32).map(|i| life.tick(1.0 / 60.0, f64::from(i) / 60.0, s, |_| Some(R), |_| None)).collect()
    }

    #[test]
    fn a_pack_takes_turns_and_gives_up_on_who_does_not_fight() {
        let s = senses(DVec3::Y * R);
        let mut life = Life::default();
        for i in 0..6 {
            let a = f64::from(i);
            life.place_one(exobio::find("Scrap-Goliath"), (DVec3::Y * R + (DVec3::X * a.cos() + DVec3::Z * a.sin()) * 12.0).normalize() * R);
        }
        let mut blows = Vec::new();
        for i in 0..60 * 40 {
            let out = life.tick(1.0 / 60.0, f64::from(i) / 60.0, &s, |_| Some(R), |_| None);
            assert!(life.creatures.iter().filter(|c| matches!(c.state, State::Alert | State::Strike)).count() <= ATTACKERS);
            blows.extend((out.blow > 0.0).then_some(i));
        }
        assert!(!blows.is_empty());
        assert!(life.creatures.iter().all(|c| c.chase < 0.0), "a pack never tired");
        // Hurting one brings it back at once.
        life.hurt(0, 1.0, DVec3::ZERO);
        let again = run(&mut life, &s, 12.0);
        assert!(again.iter().any(|o| o.blow > 0.0));
    }

    /// Ten minutes of walking without a fight (run with --ignored).
    #[test]
    #[ignore]
    fn probe_ten_minutes_on_foot() {
        for (name, night, temp) in [("dia ameno", false, 290.0), ("noite amena", true, 280.0), ("mundo quente", false, 380.0), ("mundo frio", false, 190.0)] {
            for pace in [0.0, 1.4, 4.3] {
                let (mut hurt, mut blows, mut worst, mut near, mut by) = (0.0, 0, 0.0_f64, 0, std::collections::BTreeMap::new());
                let mut hazard = 0.0;
                for seed in 0..6u64 {
                    let mut life = Life::default();
                    let mut minute = std::collections::VecDeque::new();
                    for i in 0..36_000 {
                        let t = f64::from(i) / 60.0;
                        let d = (DVec3::Y + DVec3::X * (pace * t / R)).normalize();
                        let mut s = senses(d * R);
                        s.night = night;
                        let ctx = ExobiologySpawnContext { temp_k: temp, place: Place { night, ..context().place }, ..context() };
                        life.populate(1.0 / 60.0, mix64(seed), R, &s, false, &OPEN, |d| Some((d * R, ctx)), |_, _, _, _| None);
                        let out = life.tick(1.0 / 60.0, t, &s, |_| Some(R), |_| None);
                        let sting: f64 = out.hazards.iter().map(|h| h.1).sum();
                        hazard += sting;
                        if out.blow > 0.0 {
                            blows += 1;
                            let c = life.creatures.iter().min_by(|a, b| a.position.distance(s.player).total_cmp(&b.position.distance(s.player)));
                            *by.entry(c.map_or("?", |c| c.phylum().name)).or_insert(0.0) += out.blow;
                        }
                        hurt += out.blow;
                        minute.push_back(out.blow + sting);
                        if minute.len() > 1_200 {
                            minute.pop_front();
                        }
                        if i % 60 == 0 {
                            worst = worst.max(minute.iter().sum());
                            near += life.creatures.iter().filter(|c| c.phylum().hostile()).count();
                        }
                    }
                }
                let mut by: Vec<_> = by.into_iter().collect();
                by.sort_by(|a, b| b.1.total_cmp(&a.1));
                eprintln!("{name} a {pace} m/s: {:.0} golpe + {:.0} elemento em 10 min, {} golpes, pior 20 s {worst:.0}, hostis por perto {:.1} · {:?}", hurt / 6.0, hazard / 6.0, blows / 6, near as f64 / 3_600.0, &by[..by.len().min(4)]);
            }
        }
        for p in (0..exobio::COUNT as Id).map(exobio::get).filter(|p| p.hostile() && p.size < 30.0).step_by(5) {
            eprintln!("{} {:.0} m: vida {:.0}, golpe {:.0}, {:?}", p.name, p.size, max_health(p), blow(p), p.act);
        }
    }

    #[test]
    fn lamplight_drives_night_hunters_off_and_draws_moths() {
        let lamp = DVec3::Y * R;
        let near = |p: DVec3| (p.distance(lamp) < 13.0).then_some(lamp);
        let end = |name: &str, lit: bool| {
            let (mut life, s) = alone(name, 9.0);
            let (mut hurt, mut least) = (0.0, f64::MAX);
            for i in 0..60 * 20 {
                if lit {
                    life.see_lamps(1.0 / 60.0, s.player, near);
                }
                hurt += life.tick(1.0 / 60.0, f64::from(i) / 60.0, &s, |_| Some(R), |_| None).blow;
                least = least.min(flat(life.creatures[0].position - lamp, DVec3::Y).length());
            }
            (hurt, least)
        };
        assert!(end("Blink-Stalker", false).0 > 0.0);
        let (hurt, least) = end("Blink-Stalker", true);
        assert!(hurt == 0.0 && least > 8.0, "{hurt} {least}");
        assert!(end("Mothilux", true).1 < 4.0);
        // Hurt, it comes in anyway.
        let (mut life, s) = alone("Blink-Stalker", 9.0);
        life.see_lamps(1.0, s.player, near);
        life.hurt(0, 1.0, DVec3::ZERO);
        assert!(run(&mut life, &s, 10.0).iter().any(|o| o.blow > 0.0));
    }

    #[test]
    fn living_fields_slow_and_swallow_shots_that_cross_them() {
        let shot = |name: &str, aim: DVec3, reach: f64| {
            let (life, s) = alone(name, 20.0);
            life.shot(s.eye, aim, reach)
        };
        assert_eq!(shot("Chrono-Snail", DVec3::X, 28.0), (SLOW, None));
        assert_eq!(shot("Chrono-Snail", -DVec3::X, 28.0), (1.0, None));
        assert_eq!(shot("Magneto-Torus", DVec3::X, 28.0), (1.0, Some(0)));
        assert_eq!(shot("Magneto-Torus", DVec3::X, 3.0), (1.0, None), "the target stood before the field");
    }

    #[test]
    fn a_place_always_offers_the_same_life_and_forgets_only_the_dead() {
        let s = senses(DVec3::Y * R);
        let fill = |life: &mut Life| {
            life.refresh = 0.0;
            life.populate(0.0, 0xA37C_0000_0000_0007, R, &s, false, &OPEN, |d| Some((d * R, context())), |_, _, _, _| None);
        };
        let (mut a, mut b) = (Life::default(), Life::default());
        fill(&mut a);
        fill(&mut b);
        let names = |l: &Life| l.creatures.iter().map(|c| (c.key, c.id)).collect::<Vec<_>>();
        assert!(a.creatures.len() > 4, "{} creatures", a.creatures.len());
        assert_eq!(names(&a), names(&b));
        let keys: HashSet<u64> = a.creatures.iter().map(|c| c.key).collect();
        assert_eq!(keys.len(), a.creatures.len(), "shared identity");
        fill(&mut a);
        assert_eq!(names(&a), names(&b), "a second look must not duplicate anyone");
        let gone = a.hurt(0, 1e9, DVec3::ZERO).expect("dies").key;
        assert!(!a.creatures.iter().any(|c| c.key == gone));
        let mobile = a.creatures.iter().filter(|c| !c.phylum().rooted()).count();
        assert!(mobile <= MAX_MOBILE && a.creatures.len() - mobile <= MAX_ROOTED);
    }

    #[test]
    fn every_threat_warns_before_it_hurts() {
        for (id, p) in (0..exobio::COUNT as Id).map(|id| (id, exobio::get(id))) {
            if !p.hostile() || p.tier() == LifeScaleTier::TitanMegastructure || p.act == Act::Worm {
                continue;
            }
            let near = f64::from(p.size) * 0.2 + 0.5;
            let (mut life, s) = alone(p.latin, near);
            let mut alert = None;
            let mut hit = None;
            for i in 0..1500 {
                let t = f64::from(i) / 60.0;
                let o = life.tick(1.0 / 60.0, t, &s, |_| Some(R), |_| None);
                if life.creatures[0].state == State::Alert && alert.is_none() {
                    alert = Some(t);
                }
                if hit.is_none() && (o.blow > 0.0 || !o.hazards.is_empty() || o.push.length() > 0.0) {
                    hit = Some(t);
                }
            }
            let (alert, hit) = (alert.unwrap_or_else(|| panic!("{} never acts", p.latin)), hit.unwrap_or_else(|| panic!("{} never lands", p.latin)));
            assert!(hit - alert > 0.4, "{} ({id}) gives {:.2} s", p.latin, hit - alert);
        }
    }

    #[test]
    fn plates_turn_frontal_blows_and_a_pupa_mends_once() {
        let left = |push: f64| {
            let (mut life, _) = alone("ChitArachnraptorcutiota", 5.0);
            let c = &mut life.creatures[0];
            let (full, h) = (c.health, c.heading);
            life.hurt(0, 10.0, h * push);
            full - life.creatures[0].health
        };
        assert!((left(1.0) - 10.0).abs() < 1e-9 && (left(-1.0) - 4.0).abs() < 1e-9);
        let (mut life, s) = alone("ChitArachnraptordiapauseota", 5.0);
        let full = life.creatures[0].health;
        assert!(life.hurt(0, full * 0.7, DVec3::ZERO).is_none());
        assert!(life.creatures[0].pupa > 0.0);
        assert!(run(&mut life, &s, 7.0).iter().all(|o| o.blow == 0.0));
        run(&mut life, &s, 1.5);
        assert!(life.creatures[0].pupa < 0.0 && life.creatures[0].health > full * 0.7);
        life.hurt(0, full * 0.6, DVec3::ZERO);
        assert!(life.creatures[0].pupa < 0.0, "only once");
        assert!(life.hurt(0, full, DVec3::ZERO).is_some());
    }

    #[test]
    fn a_shot_sends_grazers_off_and_brings_hunters_in() {
        let gap = |name: &str, noise: f64, peaceful: bool| {
            let (mut life, mut s) = alone(name, 60.0);
            (s.noise, s.vibration, s.peaceful) = (noise, 0.0, peaceful);
            run(&mut life, &s, 5.0);
            life.creatures[0].position.distance(s.player)
        };
        let (grazer, hunter) = ("Methaneelk", "ChitArachncursordiapauseota");
        assert!(gap(grazer, 90.0, false) > gap(grazer, 0.0, false) + 5.0);
        assert!(gap(hunter, 90.0, false) < gap(hunter, 0.0, false) - 5.0);
        assert!(gap(hunter, 90.0, true) > 50.0, "nobody hunts in peace");
        // Out of earshot nothing changes.
        assert_eq!(gap(grazer, 40.0, false), gap(grazer, 0.0, false));
    }

    #[test]
    fn metal_nearby_takes_the_electric_blow() {
        let hurt = |rod| {
            let (mut life, mut s) = alone("Voltstrider", 2.0);
            s.rod = rod;
            let full = life.creatures[0].health;
            let blows: f64 = run(&mut life, &s, 12.0).iter().map(|o| o.blow).sum();
            (blows > 0.0, life.creatures[0].health < full)
        };
        assert_eq!(hurt(None), (true, false));
        assert_eq!(hurt(Some(DVec3::Y * (R + 1.0))), (false, true));
    }

    #[test]
    fn sneaking_passes_a_jaw_plant_and_creative_is_left_alone() {
        let (mut life, mut s) = alone("Dentiflora", 1.0);
        s.crouched = true;
        s.vibration = 0.0;
        assert!(run(&mut life, &s, 10.0).iter().all(|o| o.blow == 0.0));
        let (mut life, mut s) = alone("Pyrodraco", 12.0);
        s.peaceful = true;
        assert!(run(&mut life, &s, 10.0).iter().all(|o| o.blow == 0.0 && o.hazards.is_empty()));
    }

    /// Every walker and flyer over steps, walls, a cliff and a sea.
    #[test]
    fn nobody_teleports_spins_or_sticks_on_rough_ground() {
        let land = |p: DVec3| {
            let (x, z) = (p.x.floor(), p.z.floor());
            let hills = ((x / 5.0).floor() + (z / 7.0).floor()).rem_euclid(3.0);
            let wall = if x.rem_euclid(31.0) < 1.0 && z.rem_euclid(17.0) < 9.0 { 6.0 } else { 0.0 };
            R + hills + wall - if x > 60.0 { 12.0 } else { 0.0 }
        };
        let ground = |p: DVec3| {
            let top = land(p.normalize() * R);
            Some(if p.length() + 0.5 < top { p.length() + 0.75 } else { top })
        };
        let sea = |p: DVec3| (p.length() < R - 3.0).then_some(R - 3.0);
        let mut still = Vec::new();
        for (id, p) in (0..exobio::COUNT as Id).map(|id| (id, exobio::get(id))) {
            if p.rooted() || p.tier() == LifeScaleTier::TitanMegastructure || p.act == Act::Worm {
                continue;
            }
            let mut s = senses((DVec3::Y * R + DVec3::X * 400.0).normalize() * R);
            s.peaceful = true;
            let mut life = Life::default();
            let start = DVec3::new(3.5, R, 3.5).normalize();
            life.place_one(id, start * land(start * R));
            let (mut turned, mut went) = (0.0, 0.0);
            for i in 0..60 * 130 {
                let (at, heading) = (life.creatures[0].position, life.creatures[0].heading);
                life.tick(1.0 / 60.0, f64::from(i) / 60.0, &s, ground, sea);
                let c = &life.creatures[0];
                assert!(c.position.is_finite() && (c.position.distance(at) < 0.9 || matches!(p.quirk(), Some(Quirk::Dash(..)))), "{} jumped {:.2} m", p.latin, c.position.distance(at));
                turned += c.heading.angle_between(heading);
                went += flat(c.position - at, DVec3::Y).length();
            }
            assert!(turned < 200.0, "{} spun {turned:.0} rad", p.latin);
            if went < 3.0 {
                still.push(p.latin);
            }
        }
        assert!(still.len() < 6, "never left: {still:?}");
    }

    #[test]
    fn grazers_flee_and_fields_fade_with_distance() {
        let (mut life, s) = alone("Methaneelk", 5.0);
        run(&mut life, &s, 4.0);
        assert!(life.creatures[0].position.distance(s.player) > 9.0);
        let (mut life, s) = alone("Gravijelly", 3.0);
        run(&mut life, &s, 1.5);
        assert!(life.gravity < 0.5, "{}", life.gravity);
        life.creatures.clear();
        run(&mut life, &s, 4.0);
        assert!(life.gravity > 0.95);
    }
}

//! Bounded, on-demand fauna. Site discovery runs below render priority on a
//! worker; at most 24 animals are simulated locally, at 20 Hz. No planet-wide
//! population or persistent animal mutations yet. Who eats whom: `hunt`.
use crate::net::{party::Prey, proto::{Harm, PlayerId}};
use crate::{
    core::{
        math::Vec3d,
        seed::{spatial_seed, unit_float},
    },
    universe::{
        demiurge,
        ecology::{spawn_role, SpawnRole},
        foodweb,
        planet::{Planet, PlanetGenerator},
        succession,
        species::{self, FaunaSpecies},
    },
    restoration::{self, Care},
    voxel::{interaction::Cell, streamer::ChunkStreamer},
};
use super::{hunt::{self, Act, Seen}, leviathan};
use crate::universe::airtide;
use glam::DVec3;
use crate::ecomemory::{self, Thinned};
use std::sync::{mpsc, Arc};
const SITE: f64 = 48.0;
const MAX_ANIMALS: usize = 24;
const STEP_S: f64 = 0.05;
/// Seconds a herd animal holds its way before it looks ahead again.
const TREK_S: f64 = 2.5;
/// Past the drawing distance (110 m) a herd walks out and the next walks in.
const TREK_REACH_M: f64 = 114.0;

type Site = (i64, i64, i64);

/// Date of the living world: days for the seasons, years for the land.
#[derive(Clone, Copy, Debug, Default)]
pub struct When {
    pub day: i64,
    pub year: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Behavior {
    Timid,
    Herd,
    Territorial,
    Curious,
    Forager,
    Predator,
}

/// Stable species temperament, constrained by the animal's diet/body lineage.
pub fn behavior(species: &FaunaSpecies) -> Behavior {
    use species::{BodyPlan, Diet};
    let temperament =
        crate::universe::animal_genome::compose(&species.taxon, species.id).temperament;
    if species.body == BodyPlan::Swimmer {
        // Fish school or scatter; cephalopods investigate; crabs/sharks hold
        // ground; medusae drift and pause like foragers.
        return match species.taxon.class {
            "Cephalopoda" => Behavior::Curious,
            "Scyphozoa" => Behavior::Forager,
            "Malacostraca" | "Chondrichthyes" => Behavior::Territorial,
            _ if temperament < 3 => Behavior::Herd,
            _ => Behavior::Timid,
        };
    }
    match (species.body, species.diet) {
        (BodyPlan::Predator, _) | (_, Diet::Carnivore) => Behavior::Predator,
        (_, Diet::Detritivore) => Behavior::Forager,
        (BodyPlan::Herptile, Diet::Herbivore) => {
            if temperament == 0 {
                Behavior::Territorial
            } else {
                Behavior::Forager
            }
        }
        (BodyPlan::Grazer, _) if temperament == 0 => Behavior::Territorial,
        (BodyPlan::Grazer, _) => Behavior::Herd,
        (BodyPlan::Hopper, _) => Behavior::Timid,
        _ => Behavior::Curious,
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Spawn {
    pub id: u64,
    pub home: DVec3,
    pub species: FaunaSpecies,
    pub phase: f64,
    /// For sea animals: seabed and sea-surface radii of the home column.
    pub water: Option<(f64, f64)>,
}
impl Spawn {
    /// Herd calves/fawns carry a deterministic tag in the top bits of `id`.
    pub const fn is_juvenile(&self) -> bool {
        (self.id >> 61) == 5
    }

    /// With the size, gait and coat of its own genes (see `lineage`). The
    /// species must be the plain one.
    pub fn dressed(mut self) -> Self {
        if self.water.is_none() {
            self.species = crate::lineage::Genome::wild(self.id).dress(&self.species);
        }
        self
    }

    pub const fn maturity_scale(&self) -> f64 {
        if self.is_juvenile() {
            0.62
        } else {
            1.0
        }
    }
}

#[derive(Clone)]
pub struct Animal {
    pub spawn: Spawn,
    pub position: DVec3,
    pub heading: f64,
    pub active: bool,
    /// Transient locomotion state; intentionally not part of the save format.
    pub motion: Motion,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub speed: f64,
    pub phase: f64,
    pub alert: f64,
    /// Red flash after a blow, seconds left (Minecraft-style hurt tint).
    pub hurt: f64,
    /// Knockback velocity on the ground plane, m/s; decays quickly.
    pub knock: DVec3,
    /// Death animation clock; > 0 means the animal is toppling over.
    pub dying: f64,
    /// Attack cooldown, and the lunge pose while it is high.
    pub strike: f64,
    /// 0.0 perched/grounded .. 1.0 soaring in flight (`BodyPlan::Glider`).
    pub airborne: f32,
    /// 0.0 standing .. 1.0 sleeping or tucked into a protective shell.
    pub resting: f32,
    /// Smooth head turn (radians) toward nearby points of interest.
    pub head_yaw: f32,
    /// Roll angle (radians) while banking in flight or swimming.
    pub bank: f32,
    /// Eased slope under a walker: metres up per metre forward.
    pub slope: f32,
    /// Vertical speed of walkers, m/s; 0 on the ground.
    pub fall: f64,
    /// Eased 0..: how much of its walking speed it is using.
    pub throttle: f64,
    /// Way round an obstacle, and the seconds it still holds to it.
    pub detour: (DVec3, f64),
    /// Way of a herd in passage, where it was taken, and for how long yet.
    pub trek: (DVec3, DVec3, f64),
    /// The simulation runs at 20 Hz: what to add to position, heading and
    /// stride so this frame draws between two steps.
    pub lag: (DVec3, f64, f64),
    /// Seconds of satiety left, seconds of hard running, and bites taken.
    pub full: f64,
    pub effort: f64,
    pub wounds: f64,
    /// Food left on this body; a carcass lies there while it lasts.
    pub meat: f64,
    /// Something stands between it and the player, and the time to the next look.
    pub blind: bool,
    pub look: f64,
    /// The fight of a great hunter of the sea.
    /// Run by another player's machine.
    pub remote: Option<crate::net::track::Track>,
    /// What a giant of the sea makes of the swimmer near it.
    pub mind: leviathan::Mind,
}
impl Motion {
    pub fn dead(&self) -> bool {
        self.dying > 0.0
    }
}
/// Seconds a slain animal takes to topple before it is removed.
pub const DEATH_SECONDS: f64 = 0.9;

/// v10 wild reproduction: two living adults of a species within 12 m may
/// add one young, under the per-species and neighbourhood caps. No food
/// chain and no migration (WORLDGEN_V10 §7).
pub fn wild_breeding(animals: &mut Vec<Animal>, seed: u64, tick: u64) {
    use crate::universe::ecology_v10::may_breed;
    let living: Vec<_> = animals.iter().filter(|a| !a.motion.dead()).map(|a| (a.spawn.species.id, a.position, a.spawn.is_juvenile())).collect();
    let mut born = Vec::new();
    for (i, a) in animals.iter().enumerate() {
        if a.motion.dead() || a.spawn.is_juvenile() || a.spawn.water.is_some() {
            continue;
        }
        let id = a.spawn.species.id;
        let pairs = living.iter().filter(|o| o.0 == id && !o.2 && o.1.distance(a.position) < 12.0).count();
        let of_species = living.iter().filter(|o| o.0 == id).count() + born.iter().filter(|b: &&Animal| b.spawn.species.id == id).count();
        let total = living.len() + born.len();
        if may_breed(seed ^ i as u64, pairs, of_species, total, MAX_ANIMALS, tick) {
            let mut spawn = a.spawn.clone();
            spawn.id = (5u64 << 61) | (crate::core::seed::mix64(a.spawn.id ^ tick) >> 3);
            spawn.home = a.position;
            spawn.species = crate::lineage::kind_of(seed, &spawn.species);
            let spawn = spawn.dressed();
            born.push(Animal { position: a.position, heading: a.heading + 1.0, active: false, motion: Motion::default(), spawn });
        }
    }
    animals.extend(born);
}

/// Hit points of a wild animal: larger bodies (including marine Leviathans) take more blows.
pub fn max_health(species: &FaunaSpecies) -> f64 {
    (4.0 + species.size_m * 11.5).clamp(4.0, 95.0)
}

/// Bite damage dealt by a defensive animal.
pub fn bite_damage(species: &FaunaSpecies) -> f64 {
    (1.5 + species.size_m * 3.0).clamp(1.5, 16.0)
}
impl Animal {
    pub fn record_motion(&mut self, previous: DVec3, dt: f64) {
        if dt <= 0.0 {
            return;
        }
        let up = self.position.normalize_or_zero();
        let delta = self.position - previous;
        let distance = (delta - up * delta.dot(up)).length();
        self.motion.speed += (distance / dt - self.motion.speed) * (dt * 10.0).min(1.0);
        self.motion.phase += distance / self.spawn.species.size_m.max(0.2) * 5.0;
    }
}
/// Shortest-arc steering avoids snapping through the +/-pi seam.
pub fn steer_heading(current: f64, target: f64, dt: f64) -> f64 {
    let delta = (target - current + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        - std::f64::consts::PI;
    current + delta.clamp(-dt * 3.5, dt * 3.5)
}
/// Moves a land animal: `goal` is where it wants to go (zero to stand).
/// Wild and tame animals share it.
#[allow(clippy::too_many_arguments)]
pub fn walk(animal: &mut Animal, goal: DVec3, top_speed: f64, push: DVec3, gravity: f64, dt: f64, grid: crate::voxel::cubesphere::Grid, solid: &impl Fn(DVec3) -> bool, liquid: &impl Fn(DVec3) -> bool) {
    use super::body::{Body, Frame};
    let size = animal.spawn.species.size_m;
    let body = Body { half_width: (size * 0.3).clamp(0.15, 0.8), height: (size * 0.65).max(0.5) };
    let up = animal.position.normalize();
    let reference = if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z };
    let east = reference.cross(up).normalize();
    let north = up.cross(east);
    let frame = Frame::on_grid(grid, animal.position);
    let m = &mut animal.motion;
    let mut way = goal;
    if m.detour.1 < 0.0 {
        // A way round that failed: a moment's pause, not a spin.
        m.detour.1 = (m.detour.1 + dt).min(0.0);
        way = DVec3::ZERO;
    } else if goal != DVec3::ZERO && m.fall == 0.0 {
        let holding = m.detour.1 > dt;
        m.detour.1 = (m.detour.1 - dt).max(0.0);
        // In water already: any way out will do.
        let wet = liquid(animal.position + up * 0.2);
        let avoid = |p: DVec3| !wet && liquid(p);
        let kept = Some(m.detour.0).filter(|d| m.detour.1 > 0.0 && body.passable(animal.position, frame, *d, 2.2, solid, &avoid));
        way = kept.unwrap_or_else(|| {
            // Keeps to the flank it took last.
            let last = up.dot(goal.cross(m.detour.0));
            let side = if last != 0.0 { last.signum() } else if animal.spawn.id & 1 == 0 { 1.0 } else { -1.0 };
            let found = body.detour(animal.position, frame, goal, side, 2.2, solid, &avoid)
                // Boxed in: it risks a taller drop.
                .or_else(|| body.detour(animal.position, frame, goal, side, 5.2, solid, &avoid))
                .unwrap_or(DVec3::ZERO);
            if holding {
                m.detour.1 = -0.5;
                return DVec3::ZERO;
            }
            m.detour = if found == goal { (m.detour.0, 0.0) } else { (found, 1.6) };
            found
        });
    }
    let mut wanted = 0.0;
    if way != DVec3::ZERO {
        animal.heading = steer_heading(animal.heading, way.dot(east).atan2(way.dot(north)), dt);
        // Turn first, then go: nobody slides sideways.
        let ahead = east * animal.heading.sin() + north * animal.heading.cos();
        wanted = ((ahead.dot(way) - 0.4) / 0.6).clamp(0.0, 1.0);
    }
    m.throttle += (wanted - m.throttle).clamp(-5.0 * dt, 3.0 * dt);
    let ahead = east * animal.heading.sin() + north * animal.heading.cos();
    let contact = body.walk(&mut animal.position, &mut m.fall, frame, ahead * (top_speed * m.throttle) + push, gravity, dt, solid);
    if contact.blocked {
        m.detour.1 = m.detour.1.min(0.0);
        m.throttle *= 0.5;
    }
}
pub struct Biosphere {
    pub animals: Vec<Animal>,
    request: mpsc::SyncSender<Request>,
    ready: mpsc::Receiver<((i64, i64, i64), Vec<Spawn>)>,
    center: Option<(i64, i64, i64)>,
    requested: Option<(i64, i64, i64)>,
    accumulator: f64,
    /// Position, heading and stride of everybody before the last step.
    before: Vec<(DVec3, f64, f64)>,
    breed_clock: f64,
    breed_tick: u64,
    /// Damage dealt to the player since the game last read it.
    pub bites: f64,
    /// Other players on foot here, and what these animals did to them.
    pub prey: Vec<Prey>,
    pub harm: Vec<(PlayerId, Harm)>,
    /// Whole days gone by here: sets who is around (`foodweb`).
    pub day: i64,
    /// Year of the world: how far the patches have grown back.
    pub year: f64,
    /// What hunting left of each kind, by region.
    pub thinned: Arc<Thinned>,
    /// Land looked after by restoration stations.
    pub tended: Arc<[Care]>,
    /// Land that a disease crosses.
    pub sick: Arc<[succession::Scar]>,
    /// How far the player is heard, metres.
    pub noise: f64,
    /// The wind over the player, which carries the smell (see `airtide`).
    pub wind: DVec3,
    /// Somebody noticed the player only because of the wind.
    pub winded: bool,
    /// How much farther than it is the player seems to the animals.
    pub ease: f64,
    /// Kinds the player studied: he knows how to come close.
    pub studied: Vec<u64>,
    /// The first wave of an earthquake is under their feet.
    pub tremor: bool,
    /// A blow heard once, and how far it scares.
    pub bang: Option<(DVec3, f64)>,
    /// Pace of the player in the water, m/s.
    pub swim_speed: f64,
    /// What the giants of the sea gave away: who, where, what.
    pub signs: Vec<(u64, DVec3, leviathan::Sign)>,
}
/// What the site finder is asked for: where, when, and the state of the land.
type Request = (Site, When, Arc<Thinned>, Arc<[Care]>, Arc<[succession::Scar]>);

impl Biosphere {
    /// Looks for sites again: the kinds that live here changed.
    pub fn look_again(&mut self) {
        self.requested = None;
    }
    pub fn new(planet: &Planet) -> Self {
        let (request, input) = mpsc::sync_channel::<Request>(1);
        let (output, ready) = mpsc::sync_channel(1);
        let planet = planet.clone();
        std::thread::Builder::new()
            .name("fauna-sites".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                while let Ok((mut center, mut when, mut thinned, mut tended, mut sick)) = input.recv() {
                    while let Ok(latest) = input.try_recv() {
                        (center, when, thinned, tended, sick) = latest;
                    }
                    if output.send((center, discover(&planet, center, when, &thinned, &tended, &sick))).is_err() {
                        break;
                    }
                }
            })
            .expect("fauna sites");
        Self {
            animals: Vec::new(),
            request,
            ready,
            center: None,
            requested: None,
            accumulator: 0.0,
            before: Vec::new(),
            breed_clock: 0.0,
            breed_tick: 0,
            bites: 0.0,
            prey: Vec::new(),
            harm: Vec::new(),
            day: 0,
            year: 0.0,
            thinned: Arc::default(),
            tended: Arc::new([]),
            sick: Arc::new([]),
            noise: 0.0,
            wind: DVec3::ZERO,
            winded: false,
            ease: 1.0,
            studied: Vec::new(),
            tremor: false,
            bang: None,
            swim_speed: 0.0,
            signs: Vec::new(),
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub fn tick(
        &mut self,
        dt: f64,
        player: DVec3,
        time: f64,
        daylight: f64,
        generator: &PlanetGenerator,
        radius: f64,
        gravity: f64,
        chunks: &ChunkStreamer,
    ) {
        self.advance(dt, player, time, daylight, generator, radius, gravity, chunks);
        // Draw between the last two steps; a newcomer has no "before" yet.
        let behind = 1.0 - (self.accumulator / STEP_S).min(1.0);
        for (i, a) in self.animals.iter_mut().enumerate() {
            a.motion.lag = self.before.get(i).filter(|b| b.0.distance_squared(a.position) < 4.0).map_or((DVec3::ZERO, 0.0, 0.0), |b| {
                let turn = (b.1 - a.heading + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
                ((b.0 - a.position) * behind, turn * behind, (b.2 - a.motion.phase) * behind)
            });
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn advance(
        &mut self,
        dt: f64,
        player: DVec3,
        time: f64,
        daylight: f64,
        generator: &PlanetGenerator,
        radius: f64,
        gravity: f64,
        chunks: &ChunkStreamer,
    ) {
        let p = (player / SITE).floor();
        let center = (p.x as i64, p.y as i64, p.z as i64);
        if self.requested != Some(center) && self.request.try_send((center, When { day: self.day, year: self.year }, self.thinned.clone(), self.tended.clone(), self.sick.clone())).is_ok() {
            self.requested = Some(center);
        }
        while let Ok((cell, spawns)) = self.ready.try_recv() {
            if cell != center {
                continue;
            }
            self.center = Some(cell);
            let prey = &self.prey;
            self.animals.retain(|a| a.motion.remote.is_some() || a.position.distance(player) < 135.0 || prey.iter().any(|p| p.mine && a.position.distance(p.at) < 60.0));
            self.before.clear();
            // Herds on the move left their sites behind: more of them only
            // walk in from afar.
            let settled = !self.animals.is_empty();
            for spawn in spawns {
                if self.animals.len() >= MAX_ANIMALS {
                    break;
                }
                if settled && spawn.home.distance(player) < 100.0 && treks(&spawn, self.day, generator.seed()) {
                    continue;
                }
                if !self.animals.iter().any(|a| a.spawn.id == spawn.id) {
                    let spawn = spawn.dressed();
                    self.animals.push(Animal {
                        position: spawn.home,
                        heading: spawn.phase,
                        active: false,
                        motion: Motion { full: spawn.phase / std::f64::consts::TAU * super::hunt::FULL_S, ..Default::default() },
                        spawn,
                    });
                }
            }
        }
        self.accumulator += dt;
        if self.accumulator < STEP_S {
            return;
        }
        // Slow frames take one longer step instead of falling behind.
        let step = if self.accumulator < 2.0 * STEP_S { STEP_S } else { self.accumulator.min(0.1) };
        self.accumulator = (self.accumulator - step).min(STEP_S * 0.99);
        // Finished death animations leave the world.
        self.animals.retain(|a| a.motion.dying < DEATH_SECONDS || a.motion.meat > 0.0 && a.motion.dying < super::hunt::ROT_S);
        self.breed_clock += step;
        if self.breed_clock >= 45.0 {
            self.breed_clock = 0.0;
            self.breed_tick += 1;
            // Only the keeper of the area adds young.
            if self.animals.iter().all(|a| a.motion.remote.is_none()) {
                wild_breeding(&mut self.animals, generator.seed(), self.breed_tick);
            }
        }
        self.before = self.animals.iter().map(|a| (a.position, a.heading, a.motion.phase)).collect();
        let mut bites = 0.0;
        let noises: Vec<(DVec3, f64)> = std::iter::once((player, self.noise / self.ease)).chain(self.prey.iter().map(|p| (p.at, p.vibration * super::exobio::CARRY_M))).chain(self.bang.take()).collect();
        let neighbours: Vec<_> = self
            .animals
            .iter()
            .filter(|a| !a.motion.dead())
            .map(|a| (a.spawn.species.id, a.spawn.species.body, a.position))
            .collect();
        let alarms: Vec<_> = self
            .animals
            .iter()
            .filter(|a| a.active && !a.motion.dead() && a.motion.alert >= 1.0)
            .map(|a| (a.spawn.species.id, a.position, a.motion.alert))
            .collect();
        // The food chain runs on land, and only where one machine keeps every
        // animal: the others would not hear of a kill.
        let alone = self.prey.is_empty() && self.animals.iter().all(|a| a.motion.remote.is_none());
        let board: Vec<Seen> = self.animals.iter().map(|a| Seen {
            id: a.spawn.id,
            species: a.spawn.species.id,
            body: a.spawn.species.body,
            size: a.spawn.species.size_m * a.spawn.maturity_scale(),
            at: a.position,
            velocity: course(a),
            meat: a.motion.meat,
            dead: a.motion.dead() || a.spawn.water.is_some(),
            eater: hunt::eats_meat(&a.spawn.species),
        }).collect();
        // Bites on other animals: whom, how hard (0 = a mouthful of carcass).
        let mut mouthfuls: Vec<(usize, f64)> = Vec::new();
        let angry: Vec<DVec3> = self.animals.iter().filter(|a| matches!(a.motion.mind.stage, leviathan::Stage::Warn | leviathan::Stage::Charge)).map(|a| a.position).collect();
        let trek = foodweb::passage(generator.seed(), player, self.day);
        let mut gone: Vec<u64> = Vec::new();
        for (index, animal) in self.animals.iter_mut().enumerate() {
            animal.motion.hurt = (animal.motion.hurt - step).max(0.0);
            animal.motion.strike = (animal.motion.strike - step).max(0.0);
            if animal.motion.dead() {
                animal.motion.dying += step;
                animal.motion.speed = 0.0;
                continue;
            }
            let previous = animal.position;
            if let Some(track) = &mut animal.motion.remote {
                (animal.position, animal.heading) = track.glide(step);
                animal.active = true;
                animal.motion.alert = (animal.motion.alert - step).max(0.0);
                animal.record_motion(previous, step);
                continue;
            }
            // It minds whoever is nearest.
            let other = self.prey.iter().filter(|p| !p.peaceful && p.at.distance_squared(animal.position) < player.distance_squared(animal.position)).min_by(|a, b| a.at.distance_squared(animal.position).total_cmp(&b.at.distance_squared(animal.position)));
            let player = other.map_or(player, |p| p.at);
            let harm = &mut self.harm;
            let mut bite = |mine: &mut f64, damage: f64| match other {
                Some(p) => harm.push((p.id, Harm { bites: damage, ..Default::default() })),
                None => *mine += damage,
            };
            let species = &animal.spawn.species;
            let cell = Cell::at(chunks.grid, animal.position);
            animal.active =
                chunks.chunks.contains_key(&cell.chunk) && animal.position.distance(player) < 125.0;
            if !animal.active {
                animal.motion.speed = 0.0;
                continue;
            }
            let up = animal.position.normalize();
            let reference = if up.z.abs() > 0.95 {
                DVec3::X
            } else {
                DVec3::Z
            };
            let east = reference.cross(up).normalize();
            let north = up.cross(east);
            let phase = time * 0.065 + animal.spawn.phase;
            // A herd on the move takes its home along.
            let trek = trek.filter(|_| animal.spawn.water.is_none() && foodweb::migrates(species)).map(|t| (t - up * t.dot(up)).normalize_or_zero());
            if let Some(way) = trek {
                if (animal.position - player).dot(way) > TREK_REACH_M {
                    match relay(&animal.spawn, player, way, &self.thinned, generator, radius) {
                        Some(next) => {
                            animal.position = next.home;
                            animal.heading = way.dot(east).atan2(way.dot(north));
                            animal.motion = Motion { full: animal.motion.full, ..Default::default() };
                            animal.spawn = next;
                        }
                        None => gone.push(animal.spawn.id),
                    }
                    continue;
                }
                let m = &mut animal.motion;
                m.trek.2 -= step;
                if m.trek.2 <= 0.0 {
                    // Held up by something the lie of the land does not show?
                    let held = m.trek.0 != DVec3::ZERO && animal.position.distance(m.trek.1) < 1.0;
                    let level = species.body != species::BodyPlan::Glider;
                    let ahead = if level { passable(animal.position, way, species.id, held, generator, radius) } else { Some(way) };
                    m.trek = (ahead.unwrap_or_default(), animal.position, TREK_S);
                }
                if m.alert <= 0.0 && m.trek.0 != DVec3::ZERO {
                    animal.spawn.home = (animal.position + m.trek.0 * 9.0).normalize() * animal.position.length();
                }
            }
            let roams = animal.spawn.water.is_some() || species.body == species::BodyPlan::Glider;
            let wander = if trek.is_some() && !roams {
                animal.spawn.home
            } else if roams {
                animal.spawn.home + east * (phase.sin() * 9.0) + north * ((phase * 0.73).cos() * 9.0)
            } else {
                // Walk to a spot, graze there, pick another.
                let trip = crate::core::seed::mix64(animal.spawn.id ^ (time / 11.0 + animal.spawn.phase) as u64);
                let angle = unit_float(trip) * std::f64::consts::TAU;
                animal.spawn.home + (east * angle.cos() + north * angle.sin()) * (9.0 * unit_float(trip >> 20).sqrt())
            };
            let distance = animal.position.distance(player);
            // A threat lingers after the player backs away, preventing jitter
            // between flight and grazing at the detection radius.
            // Those who never saw a hunter let people come close.
            let trust = 1.0 + 2.0 * restoration::fullness(&self.tended, animal.position);
            let known = if self.studied.contains(&species.id) { crate::game::fieldlab::KNOWN_EASE } else { 1.0 };
            // Downwind of the player the smell arrives first; in water it does not.
            let smell = if animal.spawn.water.is_some() { 1.0 } else { airtide::scent(self.wind, animal.position - player) };
            animal.motion.look -= step;
            if animal.motion.look <= 0.0 && distance < 60.0 {
                animal.motion.look = 0.4;
                animal.motion.blind = hidden(chunks, generator, radius, animal.position + up * species.size_m * 0.6, player);
            }
            // Behind rock, or behind its back, only the smell tells.
            let facing = east * animal.heading.sin() + north * animal.heading.cos();
            let sight = if smell > 1.0 { 1.0 } else if animal.motion.blind { 2.0 } else if (player - animal.position).normalize_or_zero().dot(facing) < -0.5 { 1.25 } else { 1.0 };
            let felt = distance * self.ease * trust * known * sight / smell;
            if felt < 14.0 {
                self.winded |= felt * smell > 16.0;
                animal.motion.alert = (animal.motion.alert - step).max(4.0);
            } else {
                animal.motion.alert = (animal.motion.alert - step).max(0.0);
            }
            // A noise alarms without provoking: territorial ones charge past 4.
            if noises.iter().any(|(at, far)| at.distance(animal.position) < *far) {
                animal.motion.alert = animal.motion.alert.max(3.5);
            }
            if self.tremor {
                animal.motion.alert = animal.motion.alert.max(3.0);
            }
            // Small fish read a giant before any person does.
            if animal.spawn.water.is_some() && species.size_m < leviathan::GIANT_M && angry.iter().any(|p| p.distance(animal.position) < 30.0) {
                animal.motion.alert = animal.motion.alert.max(3.8);
            }
            // Group alarm: a startled member of the same species within
            // 20 m spreads a weaker alert, so herds bolt together. The
            // decay (x0.9, capped below a strike) keeps it from looping.
            let alarm = alarms
                .iter()
                .filter(|(id, p, _)| *id == species.id && p.distance(animal.position) < 20.0)
                .map(|(_, _, a)| a.min(4.0) * 0.9)
                .fold(0.0, f64::max);
            animal.motion.alert = animal.motion.alert.max(alarm);
            let away = (animal.position - player).normalize_or_zero();
            let mut pace = 1.0;
            let giant = animal.spawn.water.filter(|_| species.size_m >= leviathan::GIANT_M);
            let mut target = match if giant.is_some() { Behavior::Curious } else { behavior(species) } {
                // Even inquisitive animals retreat after being struck. A
                // territorial lineage retains its defensive response.
                temperament
                    if animal.motion.alert > 4.0 && temperament != Behavior::Territorial =>
                {
                    pace = 2.2;
                    animal.position + away * 18.0
                }
                Behavior::Timid if felt < 18.0 || animal.motion.alert > 0.0 => {
                    pace = 2.2;
                    animal.position + away * 16.0
                }
                Behavior::Herd if felt < 12.0 || animal.motion.alert > 0.0 => {
                    pace = 1.8;
                    animal.position + away * 12.0
                }
                Behavior::Herd => {
                    let (sum, count) = neighbours
                        .iter()
                        .filter(|(id, _, p)| {
                            *id == species.id && p.distance(animal.position) < 40.0
                        })
                        .fold((DVec3::ZERO, 0_u32), |(sum, n), (_, _, p)| {
                            (sum + *p, n + 1)
                        });
                    if count > 1 && trek.is_some() {
                        // Onwards first, together second.
                        wander + (sum / f64::from(count) - animal.position) * 0.35
                    } else if count > 1 && self.wind.length() >= airtide::STRONG {
                        // A strong wind draws them close together.
                        wander * 0.12 + sum / f64::from(count) * 0.88
                    } else if count > 1 {
                        wander * 0.35 + sum / f64::from(count) * 0.65
                    } else {
                        wander
                    }
                }
                Behavior::Predator => {
                    let reach = (species.size_m * 0.6 + 1.35).min(2.5);
                    if (player.distance(animal.spawn.home) < 6.5 || animal.motion.alert > 4.2)
                        && distance < 14.0
                        && !animal.motion.blind
                    {
                        if distance <= reach
                            && animal.motion.strike <= 0.0
                            && animal.motion.hurt <= 0.0
                        {
                            bite(&mut bites, bite_damage(species));
                            animal.motion.strike = 1.3;
                        }
                        if distance > reach * 0.8 {
                            pace = 1.85;
                            player
                        } else {
                            animal.position
                        }
                    } else if distance < 8.5 {
                        pace = 1.4;
                        animal.position + away * 10.0
                    } else if let Some(prey) = neighbours
                        .iter()
                        .filter(|(_, body, p)| {
                            !alone
                                && *body == species::BodyPlan::Hopper
                                && p.distance(animal.position) < 28.0
                                && p.distance(animal.position) > 1.8
                        })
                        .min_by(|a, b| {
                            a.2.distance_squared(animal.position)
                                .total_cmp(&b.2.distance_squared(animal.position))
                        })
                        .map(|(_, _, p)| *p)
                    {
                        pace = 1.45;
                        prey
                    } else {
                        wander
                    }
                }
                Behavior::Territorial
                    if player.distance(animal.spawn.home) < 12.0 || animal.motion.alert > 4.0 =>
                {
                    // Charge, then bite at close range with a cooldown; the
                    // strike timer also drives the lunge pose in the renderer.
                    let reach = (species.size_m * 0.6 + 1.3).min(2.6);
                    if distance <= reach && animal.motion.strike <= 0.0 && animal.motion.hurt <= 0.0
                    {
                        bite(&mut bites, bite_damage(species));
                        animal.motion.strike = 1.4;
                    }
                    if distance > reach * 0.8 {
                        pace = 1.7;
                        player
                    } else {
                        animal.position
                    }
                }
                Behavior::Curious if distance < 24.0 => {
                    if distance > 6.0 {
                        player
                    } else if distance < 3.0 {
                        animal.position + away * 6.0
                    } else {
                        animal.position
                    }
                }
                Behavior::Forager => {
                    pace = 0.55;
                    // Stop to forage between short, deliberate moves.
                    if (time * 0.25 + animal.spawn.phase).sin() > 0.0 {
                        animal.position
                    } else {
                        wander
                    }
                }
                _ => wander,
            };
            // The giants of the sea think for themselves (see `leviathan`).
            let mut deep = None;
            if let Some((_, top)) = giant {
                let wet = player.length() < top + 0.4;
                let sense = leviathan::Sense {
                    distance: if wet { distance * known } else { f64::INFINITY },
                    intrusion: player.distance(animal.spawn.home),
                    speed: other.map_or(self.swim_speed, |p| if p.vibration > 0.3 { 2.0 } else { 0.0 }),
                    hurt: animal.motion.hurt > 0.3,
                };
                let temper = leviathan::Temper::of(animal.spawn.id, species.diet == species::Diet::Herbivore);
                let (go, speed, sign) = animal.motion.mind.think(temper, sense, step);
                if let Some(sign) = sign.filter(|_| self.signs.len() < 32) {
                    self.signs.push((species.id, animal.position, sign));
                }
                pace = speed;
                use leviathan::Move;
                if go != Move::Own {
                    deep = Some(player.length());
                }
                target = match go {
                    Move::Own => wander,
                    Move::Face => animal.position + (player - animal.position).normalize_or_zero() * 3.0,
                    Move::Ring(far) => {
                        // Along the ring, always the same way round.
                        let out = animal.position - player;
                        let out = (out - up * out.dot(up)).normalize_or_zero();
                        let side = if animal.spawn.id & 1 == 0 { up.cross(out) } else { out.cross(up) };
                        player + (out + side * 0.7).normalize_or_zero() * far
                    }
                    Move::At => {
                        let reach = species.size_m * 0.5 + 1.4;
                        if distance <= reach && !animal.motion.mind.bitten {
                            bite(&mut bites, bite_damage(species));
                            animal.motion.strike = 1.4;
                            animal.motion.mind.bitten = true;
                        }
                        player
                    }
                    Move::Away => {
                        deep = None;
                        animal.position + away * 30.0
                    }
                };
            }
            // Individual rest/feeding intervals, with a longer sleep window
            // outside the lineage's preferred daylight cycle. Threats always
            // override rest; curious/territorial responses remain available.
            let quiet = animal.motion.alert <= 0.0 && distance > 24.0;
            let rest_phase = (time + animal.spawn.phase * 7.0).rem_euclid(23.0);
            let sleeping = if species.nocturnal {
                daylight > 0.75
            } else {
                daylight < 0.15
            };
            // A journey leaves less time to sleep.
            let nap = if trek.is_some() { 8.0 } else { 18.0 };
            let shelled = matches!(species.taxon.order, "Testudines" | "Lithotestudines");
            let tucked = shelled && animal.motion.alert > 2.0 && animal.spawn.water.is_none();
            if tucked || giant.is_none() && (quiet && (rest_phase < 4.5 || (sleeping && rest_phase < nap))) {
                target = animal.position;
            }
            let want_rest = if tucked || (quiet && sleeping && rest_phase < nap) {
                1.0_f32
            } else {
                0.0
            };
            animal.motion.resting +=
                (want_rest - animal.motion.resting) * (step as f32 * 5.0).min(1.0);
            // Food and hunters come before rest, but after the astronaut.
            if alone && animal.spawn.water.is_none() && distance > 14.0 && animal.motion.alert <= 3.5 && animal.motion.hurt <= 0.0 {
                let me = &board[index];
                let near = me.size * 0.6 + 0.9;
                animal.motion.full = (animal.motion.full - step).max(0.0);
                if me.eater {
                    let snap = |m: &mut Motion| m.strike <= 0.0 && { m.strike = 1.4; true };
                    match hunt::choose(index, animal.motion.full, hunt::hunts(species), &board, up) {
                        Act::Roam => {}
                        Act::Stalk(goal, slow) => (target, pace) = (goal, slow),
                        Act::Chase { prey, goal, pace: run } => {
                            (target, pace) = (goal, run);
                            if board[prey].at.distance(me.at) < near + board[prey].size * 0.4 && snap(&mut animal.motion) {
                                mouthfuls.push((prey, bite_damage(species) * 2.0));
                            }
                            if animal.motion.effort > hunt::GIVE_UP_S {
                                // It got away: rest before the next try.
                                animal.motion.full = hunt::FULL_S * 0.75;
                            }
                        }
                        Act::Feed(meal) => {
                            let arrived = board[meal].at.distance(me.at) < near + 0.4;
                            (target, pace) = (if arrived { animal.position } else { board[meal].at }, 1.2);
                            if arrived && snap(&mut animal.motion) {
                                mouthfuls.push((meal, 0.0));
                                animal.motion.full = (animal.motion.full + 10.0).min(hunt::FULL_S);
                            }
                        }
                        Act::Yield(ring) => (target, pace) = (ring, 1.1),
                        Act::Guard(rival) => {
                            (target, pace) = (rival, 1.3);
                            snap(&mut animal.motion);
                        }
                    }
                } else if matches!(species.body, species::BodyPlan::Hopper | species::BodyPlan::Grazer) {
                    let hunters = board.iter().filter(|o| !o.dead && o.body == species::BodyPlan::Predator && o.species != me.species).map(|o| o.at);
                    if let Some(way) = hunt::flee(me, hunters) {
                        (target, pace) = (animal.position + way * 14.0, 2.3);
                    }
                }
            }
            animal.motion.effort = (animal.motion.effort + if pace > 1.5 { step } else { -step }).max(0.0);
            pace *= hunt::stamina(animal.motion.effort);
            if pace > 1.0 {
                animal.motion.resting = (animal.motion.resting - step as f32 * 6.0).max(0.0);
            }
            let mut delta = target - animal.position;
            // Local separation also applies to mixed species. Never include
            // the animal itself or divide by zero in overlapping spawns.
            for (_, body, p) in &neighbours {
                let away_n = animal.position - *p;
                let dist_n = away_n.length();
                // Prey species bolt if a native predator stalks close to them.
                if !alone
                    && *body == species::BodyPlan::Predator
                    && species.body == species::BodyPlan::Hopper
                    && dist_n < 12.0
                {
                    animal.motion.alert = animal.motion.alert.max(3.5);
                }
                let personal = (species.size_m * 1.1).clamp(0.6, 3.0);
                if dist_n > 0.001 && dist_n < personal {
                    delta += away_n / dist_n * (personal - dist_n) * 3.0;
                }
            }
            let flat = delta - up * delta.dot(up);
            // Starting takes a farther goal than going on: no stop-and-go.
            let moving = flat.length() > if animal.motion.throttle > 0.05 { 0.5 } else { 1.2 } && !tucked;
            let prev_heading = animal.heading;
            if moving {
                animal.heading =
                    steer_heading(animal.heading, flat.dot(east).atan2(flat.dot(north)), step);
            }
            let turn_rate = ((animal.heading - prev_heading + std::f64::consts::PI)
                .rem_euclid(std::f64::consts::TAU)
                - std::f64::consts::PI)
                / step.max(1e-3);
            animal.motion.bank += ((-turn_rate as f32 * 0.16).clamp(-0.45, 0.45)
                - animal.motion.bank)
                * (step as f32 * 6.0).min(1.0);
            // Curious or alerted animals glance toward the astronaut.
            let desired_look = if distance < 18.0 && !tucked {
                let to_player = player - animal.position;
                let p_angle = to_player.dot(east).atan2(to_player.dot(north));
                let rel = (p_angle - animal.heading + std::f64::consts::PI)
                    .rem_euclid(std::f64::consts::TAU)
                    - std::f64::consts::PI;
                (rel as f32).clamp(-0.65, 0.65)
            } else {
                0.0
            };
            animal.motion.head_yaw +=
                (desired_look - animal.motion.head_yaw) * (step as f32 * 5.0).min(1.0);
            let direction = if moving {
                east * animal.heading.sin() + north * animal.heading.cos()
            } else {
                DVec3::ZERO
            };
            let activity = if animal.motion.alert > 0.0 || pace > 1.0 {
                1.0
            } else if trek.is_some() {
                // The road is walked by day and by night.
                0.8
            } else if species.nocturnal {
                1.0 - daylight * 0.8
            } else {
                0.2 + daylight * 0.8
            };
            if let Some((bed, top)) = animal.spawn.water {
                // Swim in 3-D between the seabed and the surface: horizontal
                // steering from the behaviour, a slow depth oscillation, and
                // the column limits so nothing leaves the water or the bed.
                // A long body is far less tall: giants reach near the surface.
                let half = species.size_m * if giant.is_some() { 0.25 } else { 0.5 };
                let low = bed + 0.4 + half;
                let high = (top - 0.4 - half).max(low);
                let cruise = deep.map_or(low + (high - low) * (0.5 + 0.35 * (phase * 1.7).sin()), |r: f64| r.clamp(low, high));
                // A giant that wants to meet somebody dives and rises faster.
                let rise = if deep.is_some() { 2.4 } else { 0.4 };
                let mut next = animal.position + direction * species.speed_m_s * step * pace;
                let r = next.length();
                let r = (r + (cruise - r).clamp(-rise * step, rise * step)).clamp(low, high);
                next = next.normalize() * r;
                // Reject dry shore cells as well as solids: a fish must not
                // swim into air simply because its old home column was wet.
                if chunks.voxel_at(next, generator, radius).id == 270
                    && chunks
                        .voxel_at(next + next.normalize() * half, generator, radius)
                        .id
                        == 270
                {
                    animal.position = next;
                } else {
                    // The shore: turn back to open water.
                    let back = animal.spawn.home - animal.position;
                    animal.heading = steer_heading(prev_heading, back.dot(east).atan2(back.dot(north)), step);
                }
                animal.record_motion(previous, step);
                continue;
            }
            if species.body == species::BodyPlan::Glider && animal.spawn.water.is_none() {
                // True aerial flight: gliders soar 3..8.5 m above the canopy/ground,
                // banking into wide turns, and land briefly when calm and undisturbed.
                let cycle = (time * 0.18 + animal.spawn.phase * 3.0).rem_euclid(10.0);
                let perch =
                    animal.motion.alert <= 0.0 && distance > 16.0 && cycle < 2.4 && !sleeping;
                let soar = !perch && !(quiet && sleeping);
                let target_air = if soar { 1.0_f32 } else { 0.0 };
                animal.motion.airborne +=
                    (target_air - animal.motion.airborne) * (step as f32 * 3.0).min(1.0);
                let knock = animal.motion.knock - up * animal.motion.knock.dot(up);
                animal.motion.knock *= (-step * 7.0).exp();
                let soar_dir = if soar && direction == DVec3::ZERO {
                    east * (phase * 1.4).cos() + north * (phase * 1.4).sin()
                } else {
                    direction
                };
                if soar && soar_dir.length_squared() > 0.1 {
                    animal.heading = steer_heading(
                        animal.heading,
                        soar_dir.dot(east).atan2(soar_dir.dot(north)),
                        step * 1.4,
                    );
                }
                let next_flat = animal.position
                    + soar_dir
                        * species.speed_m_s
                        * step
                        * activity
                        * (pace * if soar { 1.45 } else { 0.7 })
                    + knock * step;
                let d = next_flat.normalize();
                let r = animal.position.length();
                let surface = chunks.ground_below(d, r, generator, radius);
                let alt_target = if soar {
                    3.2 + ((phase * 1.9).sin() * 0.5 + 0.5) * 4.8
                } else {
                    0.06
                };
                let candidate = d * (r + (surface + alt_target - r).clamp(-3.2 * step, 4.0 * step));
                let open = |p: DVec3| !chunks.voxel_at(p, generator, radius).is_solid();
                if open(candidate) {
                    animal.position = candidate;
                } else if open(animal.position + up * (4.0 * step + 0.3)) {
                    // A trunk or a cliff ahead: over it.
                    animal.position += up * (4.0 * step);
                } else {
                    animal.heading += step * 3.5;
                }
                animal.record_motion(previous, step);
                continue;
            }
            // Knockback is added on top of the gait and decays in ~0.3 s.
            let knock = animal.motion.knock - up * animal.motion.knock.dot(up);
            animal.motion.knock *= (-step * 7.0).exp();
            let solid = |p: DVec3| chunks.voxel_at(p, generator, radius).is_solid();
            let liquid = |p: DVec3| chunks.voxel_at(p, generator, radius).is_liquid();
            let goal = if moving { flat.normalize_or_zero() } else { DVec3::ZERO };
            let top_speed = species.speed_m_s * activity * pace;
            walk(animal, goal, top_speed, knock, gravity, step, chunks.grid, &solid, &liquid);
            let gone = (animal.position - previous).length();
            let rise = if gone > 0.02 { ((animal.position.length() - previous.length()) / gone) as f32 } else { 0.0 };
            // Steps come one by one: half a second evens them into a slope.
            animal.motion.slope += (rise.clamp(-0.7, 0.7) - animal.motion.slope) * (step as f32 * 4.0).min(1.0);
            animal.record_motion(previous, step);
        }
        self.bites += bites;
        for (index, damage) in mouthfuls {
            let Some(a) = self.animals.get_mut(index) else { continue };
            if damage == 0.0 {
                a.motion.meat -= 1.0;
            } else if !a.motion.dead() {
                a.motion.wounds += damage;
                a.motion.hurt = 0.4;
                if a.motion.wounds >= max_health(&a.spawn.species) {
                    a.motion.dying = 1e-3;
                    a.motion.meat = hunt::meat_of(a.spawn.species.size_m);
                }
            }
        }
        self.animals.retain(|a| !gone.contains(&a.spawn.id));
    }
}
/// Something solid stands between an eye and the player.
fn hidden(chunks: &ChunkStreamer, generator: &PlanetGenerator, radius: f64, from: DVec3, to: DVec3) -> bool {
    let n = (from.distance(to) / 0.5) as u32;
    (1..n).map(|i| from.lerp(to, f64::from(i) / f64::from(n))).any(|p| {
        let v = chunks.voxel_at(p, generator, radius);
        v.is_solid() && !v.is_see_through()
    })
}

/// Ground velocity from heading and speed.
fn course(a: &Animal) -> DVec3 {
    let up = a.position.normalize();
    let reference = if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z };
    let east = reference.cross(up).normalize();
    (east * a.heading.sin() + up.cross(east) * a.heading.cos()) * a.motion.speed
}
/// An animal of the demiurge at a free site, where the place suits one.
fn made_spawn(planet: &Planet, made: &[demiurge::Beast], thinned: &Thinned, hash: u64, home: DVec3, biome: crate::universe::biome::Biome, column: &crate::universe::planet::Column) -> Option<Spawn> {
    let sea = column.liquid().filter(|(_, level)| *level > column.ground());
    let water = match sea {
        Some((_, level)) if level - column.ground() >= 1.5 => Some((column.ground(), level)),
        Some(_) => return None,
        None => None,
    };
    let kind = demiurge::settler(made, water.is_some(), hash)?;
    let species = kind.species(biome)?;
    if ecomemory::deserted(thinned.get(&ecomemory::place(biome.surface_id(), home)), demiurge::FIRST_NICHE + kind.slot, hash) {
        return None;
    }
    let air = Planet::air_at(planet.seed, home);
    let cooler = if water.is_some() { 0.0 } else { (home.length() - planet.radius_m).max(0.0) * 0.0045 + Planet::polar_chill(planet.seed, home.normalize().y) };
    if !species.habitat.supports(air.surface_temperature_k - cooler, air.surface_pressure_pa) {
        return None;
    }
    let home = water.map_or(home, |(bed, level)| home.normalize() * (bed + (level - bed) * (0.35 + unit_float(hash >> 3) * 0.35)));
    Some(Spawn { id: hash, home, species, phase: unit_float(hash) * std::f64::consts::TAU, water })
}
pub fn discover(planet: &Planet, center: Site, when: When, thinned: &Thinned, tended: &[Care], sick: &[succession::Scar]) -> Vec<Spawn> {
    let When { day, year } = when;
    let made = demiurge::beasts(planet.seed);
    let native = crate::universe::ecology::biosphere(planet.seed);
    if !native && made.is_empty() {
        return Vec::new();
    }
    let generator = PlanetGenerator::new(planet.seed);
    let air = planet.atmosphere();
    let anchor =
        (DVec3::new(center.0 as f64, center.1 as f64, center.2 as f64) + DVec3::splat(0.5)) * SITE;
    let mut spawns = Vec::new();
    let living = crate::universe::formation::v14(planet.seed);
    let mut numbers = std::collections::HashMap::new();
    let mut scars = succession::near(planet.seed, planet.radius_m, anchor, 130.0);
    scars.extend(sick.iter().filter(|s| s.touches(anchor, 130.0)));
    for dx in -2..=2 {
        for dy in -2..=2 {
            for dz in -2..=2 {
                let key = (center.0 + dx, center.1 + dy, center.2 + dz);
                // Wildlife lives in fauna cells; hostile and quiet cells are
                // deliberately left to other kinds of encounter.
                if spawn_role(planet.seed, key) != SpawnRole::Fauna {
                    continue;
                }
                let hash = spatial_seed(planet.seed, 0x4641_554e_4153, key.0, key.1, key.2);
                // One site in three is empty, but for land long at peace.
                let spare = hash % 3 == 0;
                // Animals of the demiurge live on what nature leaves free.
                let free = spare || !native;
                if free && made.is_empty() && tended.iter().all(|c| c.full <= 0.0) {
                    continue;
                }
                let site = (DVec3::new(key.0 as f64, key.1 as f64, key.2 as f64)
                    + DVec3::splat(0.5))
                    * SITE;
                let direction = site.normalize();
                let surface = generator.surface_radius(
                    Vec3d::new(direction.x, direction.y, direction.z),
                    planet.radius_m,
                );
                // A single 3-D cell owns each radial anchor, avoiding stacked spawns.
                let home = direction * (surface + 0.1);
                let owner = (home / SITE).floor();
                if (owner.x as i64, owner.y as i64, owner.z as i64) != key
                    || home.distance(anchor) > 125.0
                {
                    continue;
                }
                let kept = native && (!spare || unit_float(crate::core::seed::mix64(hash ^ 0x5045_4143_45)) < restoration::fullness(tended, home));
                if !kept && made.is_empty() {
                    continue;
                }
                let biome = generator.biome_at(Vec3d::new(home.x, home.y, home.z));
                let column = generator.column(
                    Vec3d::new(direction.x, direction.y, direction.z),
                    planet.radius_m,
                );
                if free {
                    if let Some(spawn) = made_spawn(planet, &made, thinned, hash, home, biome, &column) {
                        spawns.push(spawn);
                        continue;
                    }
                }
                if !kept {
                    continue;
                }
                match column
                    .liquid()
                    .filter(|(_, level)| *level > column.ground())
                {
                    // Sea water at least 1.5 m deep: a marine animal, or in
                    // deep scenic ocean waters (>= 11 m), a solitary Leviathan!
                    Some((270, level)) if level - column.ground() >= 1.5 => {
                        let depth = level - column.ground();
                        if !crate::universe::ecology_v10::fish_water(
                            planet.seed,
                            air.surface_temperature_k,
                            home,
                            planet.radius_m,
                        ) {
                            continue;
                        }
                        let is_lev = crate::universe::formation::scenic(planet.seed)
                            && depth >= 11.0
                            && (hash >> 14) % 4 == 0;
                        let species = if is_lev {
                            let mut giant = species::leviathan(planet.seed, biome, ((hash >> 8) % 4) as u8);
                            // One in three of the deepest waters is an elder.
                            if depth >= leviathan::ELDER_DEPTH_M && (hash >> 20) % 3 == 0 {
                                giant.size_m *= leviathan::ELDER;
                            }
                            giant
                        } else {
                            species::aquatic(planet.seed, biome, ((hash >> 8) % u64::from(crate::universe::wildlife::sea_niches(planet.seed))) as u8)
                        };
                        let air = Planet::air_at(planet.seed, home);
                        if !species
                            .habitat
                            .supports(air.surface_temperature_k, air.surface_pressure_pa)
                        {
                            continue;
                        }
                        let bed = column.ground();
                        let middle = bed + depth * (0.35 + unit_float(hash >> 3) * 0.35);
                        spawns.push(Spawn {
                            id: hash,
                            home: direction * middle,
                            species,
                            phase: unit_float(hash) * std::f64::consts::TAU,
                            water: Some((bed, level)),
                        });
                        continue;
                    }
                    // Shallow water, other liquids (methane, lava...): nothing.
                    Some(_) => continue,
                    None => {}
                }
                // Same habitat rule as flora (`ecology::sample`): on worlds with
                // sub-biomes every biome of a living planet can host animals.
                let open = crate::universe::formation::subbiomes(planet.seed);
                if !open && !species::life_biome(biome) {
                    continue;
                }
                let niches = u64::from(crate::universe::wildlife::land_niches(planet.seed));
                // v10 ecotone: near a border some animals come from the other side.
                let biome = {
                    let side = direction.any_orthonormal_vector() * 48.0;
                    let q = home + side * if hash & 1 == 0 { 1.0 } else { -1.0 };
                    let neighbour = generator.biome_at(Vec3d::new(q.x, q.y, q.z));
                    let pick = crate::universe::ecology_v10::ecotone_pick(planet.seed, home, biome, neighbour, hash);
                    if open || species::life_biome(pick) { pick } else { biome }
                };
                let niche = if living {
                    let place = ecomemory::place(biome.surface_id(), home);
                    let left = thinned.get(&place).map_or(&[][..], Vec::as_slice);
                    let state = succession::state(succession::over(&scars, tended, home, year));
                    let here = numbers.entry((place, state)).or_insert_with(|| {
                        let web = foodweb::Web::new(planet.seed, biome);
                        web.numbers_with(planet.seed, home, day, &succession::shares(&web, state, left))
                    });
                    let Some(niche) = foodweb::settler(here, hash) else { continue };
                    niche
                } else {
                    let niche = ((hash >> 8) % niches) as u8;
                    if ecomemory::deserted(thinned.get(&ecomemory::place(biome.surface_id(), home)), niche, hash) {
                        continue;
                    }
                    niche
                };
                let species = species::fauna(planet.seed, biome, niche);
                let local_temperature = Planet::air_at(planet.seed, direction).surface_temperature_k
                    - (surface - planet.radius_m).max(0.0) * 0.0045
                    - Planet::polar_chill(planet.seed, direction.y);
                let local_pressure = air.surface_pressure_pa
                    * (-(surface - planet.radius_m).max(0.0) / 8500.0).exp();
                if !species.habitat.supports(local_temperature, local_pressure) {
                    continue;
                }
                spawns.push(Spawn {
                    id: hash,
                    home,
                    species,
                    phase: unit_float(hash) * std::f64::consts::TAU,
                    water: None,
                });
            }
        }
    }
    // Social lineages appear in small groups instead of solitary animals on
    // a 48 m grid. Offsets are keyed to the site, never to the player, so
    // approaching the same group from another direction gives the same IDs.
    let leaders = spawns.clone();
    for leader in leaders {
        // Small hunters live in packs, in universes made since they hunt.
        let pack = crate::universe::formation::v13(planet.seed) && leader.water.is_none() && hunt::hunts(&leader.species) && leader.species.size_m < 1.3;
        let members = if pack { 3 } else { group_size(&leader.species) + if treks(&leader, day, planet.seed) { 3 } else { 0 } };
        let up = leader.home.normalize();
        let reference = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let east = reference.cross(up).normalize();
        let north = up.cross(east);
        for member in 1..members {
            let raw_id = crate::core::seed::mix64(leader.id ^ 0x4845_5244 ^ u64::from(member));
            let calf = leader.water.is_none()
                && member == members - 1
                && members >= 3
                && (leader.id & 3) == 0;
            let id = (raw_id & !(7_u64 << 61)) | if calf { 5_u64 << 61 } else { 0 };
            let angle = unit_float(id) * std::f64::consts::TAU;
            let spacing = 2.5 + f64::from(member) * 1.6;
            let direction =
                (leader.home + east * angle.cos() * spacing + north * angle.sin() * spacing)
                    .normalize();
            let column = generator.column(
                Vec3d::new(direction.x, direction.y, direction.z),
                planet.radius_m,
            );
            let water = column
                .liquid()
                .filter(|(_, level)| *level > column.ground());
            let (home, water) = if leader.water.is_some() {
                let Some((270, top)) = water else {
                    continue;
                };
                let bed = column.ground();
                if top - bed < leader.species.size_m + 1.5 {
                    continue;
                }
                (direction * (bed + (top - bed) * 0.5), Some((bed, top)))
            } else {
                if water.is_some() || (column.ground() - leader.home.length()).abs() > 1.5 {
                    continue;
                }
                if column.biome().surface_id() != leader.species.biome_id {
                    continue;
                }
                (direction * (column.ground() + 0.1), None)
            };
            if home.distance(anchor) > 125.0 {
                continue;
            }
            spawns.push(Spawn {
                id,
                home,
                species: leader.species.clone(),
                phase: unit_float(id) * std::f64::consts::TAU,
                water,
            });
        }
    }
    spawns.sort_by(|a, b| {
        a.home
            .distance_squared(anchor)
            .total_cmp(&b.home.distance_squared(anchor))
            .then(a.id.cmp(&b.id))
    });
    spawns.truncate(MAX_ANIMALS);
    spawns
}

/// Is this animal of a kind that is crossing the country these days?
fn treks(s: &Spawn, day: i64, planet: u64) -> bool {
    s.water.is_none() && foodweb::migrates(&s.species) && foodweb::passage(planet, s.home, day).is_some()
}

/// The bearing nearest to `way` that walks on without a cliff or water in the
/// next steps. A whole kind turns to the same side, so the herd stays one.
fn passable(at: DVec3, way: DVec3, kind: u64, held: bool, generator: &PlanetGenerator, radius: f64) -> Option<DVec3> {
    let up = at.normalize();
    let turned = if kind & 1 == 0 { 1.0 } else { -1.0 };
    let dry = |d: DVec3| {
        let core = Vec3d::new(d.x, d.y, d.z);
        let wet = generator.column(core, radius).liquid().is_some_and(|(_, level)| level > generator.surface_radius(core, radius));
        (!wet).then(|| generator.surface_radius(core, radius))
    };
    let here = at.length();
    let first = if held { 2 } else { 0 };
    [0.0, 30.0, -30.0, 60.0, 90.0, -60.0, 120.0, 150.0_f64].into_iter().skip(first).map(|a| glam::DQuat::from_axis_angle(up, (a * turned).to_radians()) * way).find(|dir| {
        let mut last = here;
        [3.0, 6.0, 9.0, 13.0].into_iter().all(|far| {
            let Some(next) = dry((at + *dir * far).normalize()) else { return false };
            let fair = (next - last).abs() <= 3.0;
            last = next;
            fair
        })
    })
}

/// The next of a passing herd, coming in behind the player as `last` walks
/// out ahead. None where it cannot walk, or for the share the hunt took.
fn relay(last: &Spawn, player: DVec3, way: DVec3, thinned: &Thinned, generator: &PlanetGenerator, radius: f64) -> Option<Spawn> {
    let id = crate::core::seed::mix64(last.id ^ 0x5452_454b) & !(7_u64 << 61) | last.id & 7 << 61;
    let offset = last.home - player;
    let direction = (last.home - way * (offset.dot(way) + TREK_REACH_M - 2.0)).normalize();
    let core = Vec3d::new(direction.x, direction.y, direction.z);
    let column = generator.column(core, radius);
    if column.biome().surface_id() != last.species.biome_id || column.liquid().is_some_and(|(_, level)| level > column.ground()) {
        return None;
    }
    let home = direction * (generator.surface_radius(core, radius) + 0.1);
    if let Some(left) = thinned.get(&ecomemory::place(last.species.biome_id, home)) {
        let niche = crate::mothership_store::niche_of(generator.seed(), &last.species)?;
        if ecomemory::deserted(Some(left), niche, id) {
            return None;
        }
    }
    let species = crate::lineage::kind_of(generator.seed(), &last.species);
    Some(Spawn { id, home, species, phase: unit_float(id) * std::f64::consts::TAU, ..last.clone() }.dressed())
}

fn group_size(species: &FaunaSpecies) -> u8 {
    use species::BodyPlan;
    if species.size_m >= 4.0 {
        return 1;
    }
    match (species.body, behavior(species)) {
        (BodyPlan::Swimmer, Behavior::Herd) => 5,
        (_, Behavior::Herd) => 4,
        (BodyPlan::Glider | BodyPlan::Hopper, _) => 3,
        _ => 1,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combat_scales_with_size_and_dead_animals_topple_then_leave() {
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let mut small = species::fauna(5, biome, 0);
        let mut large = small.clone();
        small.size_m = 0.3;
        large.size_m = 2.0;
        assert!(max_health(&large) > max_health(&small));
        assert!(bite_damage(&large) > bite_damage(&small));
        // A stone sword (5) needs several blows on a large animal.
        assert!(max_health(&large) / 5.0 > 3.0);
        let mut m = Motion::default();
        assert!(!m.dead());
        m.dying = 1e-3;
        assert!(m.dead() && m.dying < DEATH_SECONDS);
    }

    #[test]
    fn heading_takes_short_arc_and_limits_turn_rate() {
        let current = std::f64::consts::PI - 0.02;
        let next = steer_heading(current, -std::f64::consts::PI + 0.02, 0.05);
        assert!((next - current - 0.04).abs() < 1e-10);
        assert!(steer_heading(0.0, 2.0, 0.05) <= 0.175 + 1e-10);
        assert_eq!(steer_heading(1.0, 2.0, 0.0), 1.0);
    }
    #[test]
    fn gait_tracks_ground_distance_not_idle_time_or_vertical_snapping() {
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let spawn = Spawn {
            id: 1,
            home: DVec3::X * 1000.0,
            species: species::fauna(5, biome, 0),
            phase: 0.0,
            water: None,
        };
        let mut a = Animal {
            position: spawn.home,
            heading: 0.0,
            active: true,
            motion: Motion::default(),
            spawn,
        };
        a.record_motion(a.position, 0.05);
        assert_eq!(a.motion.phase, 0.0);
        let previous = a.position;
        a.position += DVec3::X * 0.2;
        a.record_motion(previous, 0.05);
        assert_eq!(a.motion.phase, 0.0);
        let previous = a.position;
        a.position += DVec3::Y * 0.1;
        a.record_motion(previous, 0.05);
        assert!(a.motion.phase > 0.0 && a.motion.speed > 0.0);
        let phase = a.motion.phase;
        let speed = a.motion.speed;
        for _ in 0..20 {
            a.record_motion(a.position, 0.05);
        }
        assert_eq!(a.motion.phase, phase);
        assert!(a.motion.speed < speed * 0.001);
    }
    /// Terraces of one block, with walls four blocks tall across the way.
    #[test]
    fn a_land_animal_crosses_rough_ground_without_sticking_spinning_or_jumping_in_height() {
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let radius = 500_000.0;
        let grid = crate::voxel::cubesphere::Grid::new(radius);
        let height = |p: DVec3| {
            let g = grid.locate(p);
            let (x, y) = (g.a.floor() as i64, g.b.floor() as i64);
            radius.floor() + [0.0, 1.0, 2.0, 1.0][(x.div_euclid(3) + y.div_euclid(4)).rem_euclid(4) as usize] + if x.rem_euclid(23) == 0 && y.rem_euclid(9) < 5 { 4.0 } else { 0.0 }
        };
        let solid = |p: DVec3| p.length() < height(p);
        let mut stuck = 0;
        for id in 0..12_u64 {
            let species = species::fauna(id, biome, (id % 3) as u8);
            if species.body == species::BodyPlan::Glider {
                continue;
            }
            let start = (DVec3::new(0.31, 0.83, 0.22 + id as f64 * 1e-4)).normalize();
            let start = start * (height(start * radius) + 0.1);
            let mut a = Animal {
                position: start,
                heading: id as f64,
                active: true,
                motion: Motion::default(),
                spawn: Spawn { id, home: start, species, phase: 0.0, water: None },
            };
            let goal = start.normalize().any_orthonormal_vector();
            let mut turned = 0.0;
            for i in 0..600 {
                let (before, heading) = (a.position, a.heading);
                walk(&mut a, goal, 1.5, DVec3::ZERO, 32.0, 0.05, grid, &solid, &|_| false);
                let sunk = solid(a.position + a.position.normalize() * 0.05);
                assert!(!sunk, "{id} inside a block at step {i}");
                assert!(i == 0 || a.position.distance(before) < 1.0, "{id} teleported");
                turned += (a.heading - heading).abs();
            }
            let went = (a.position - start).dot(goal);
            stuck += u32::from(went < 12.0);
            assert!(turned < 75.0, "{id} spun {turned:.0} rad");
        }
        assert!(stuck <= 1, "{stuck} animals stayed behind");
    }

    #[test]
    fn social_species_have_groups_but_territorial_animals_stay_solitary() {
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let mut herds = 0;
        let mut solitary = 0;
        for seed in 0..150 {
            let s = species::fauna(seed, biome, 0);
            if behavior(&s) == Behavior::Herd {
                assert_eq!(group_size(&s), 4);
                herds += 1;
            }
            if behavior(&s) == Behavior::Territorial {
                assert_eq!(group_size(&s), 1);
                solitary += 1;
            }
        }
        assert!(herds > 0 && solitary > 0);
    }

    #[test]
    fn wild_breeding_respects_the_population_caps() {
        use crate::universe::ecology_v10::SPECIES_CAP;
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let adult = |id: u64, x: f64| Animal {
            position: DVec3::new(1000.0 + x, 0.0, 0.0),
            heading: 0.0,
            active: true,
            motion: Motion::default(),
            spawn: Spawn { id, home: DVec3::X * 1000.0, species: species::fauna(5, biome, 0), phase: 0.0, water: None },
        };
        let seed = crate::universe::formation::V10_MARKER | (2 << 40) | (288 << 28) | 0x31;
        let mut herd = vec![adult(1, 0.0), adult(2, 3.0)];
        for tick in 0..400 {
            wild_breeding(&mut herd, seed, tick);
        }
        assert!(herd.len() > 2, "no young were born");
        assert!(herd.len() <= SPECIES_CAP.max(2), "herd grew to {}", herd.len());
        assert!(herd.iter().skip(2).all(|a| a.spawn.is_juvenile()));
        // v9 worlds never breed.
        let mut old = vec![adult(1, 0.0), adult(2, 3.0)];
        for tick in 0..400 {
            wild_breeding(&mut old, 288 << 28, tick);
        }
        assert_eq!(old.len(), 2);
    }

    #[test]
    fn lifeless_planets_have_no_animal_spawns() {
        let mut checked = 0;
        for seed in 0..100 {
            let planet = Planet::generate(seed, 0);
            if !crate::universe::ecology::biosphere(planet.seed) {
                assert!(discover(&planet, (0, 0, 0), When::default(), &Thinned::new(), &[], &[]).is_empty());
                checked += 1;
            }
        }
        assert!(checked > 0);
    }

    #[test]
    fn a_kind_hunted_out_is_missing_and_its_neighbours_stay() {
        let (planet, c, all) = (0..400)
            .find_map(|seed| {
                let planet = Planet::generate(seed, 0);
                let r = PlanetGenerator::new(planet.seed).surface_radius(Vec3d::new(1.0, 0.0, 0.0), planet.radius_m);
                let c = ((r / SITE).floor() as i64, 0, 0);
                let all = discover(&planet, c, When::default(), &Thinned::new(), &[], &[]);
                let kinds: std::collections::HashSet<_> = all.iter().filter(|s| s.water.is_none()).map(|s| s.species.id).collect();
                (kinds.len() > 1).then_some((planet, c, all))
            })
            .expect("a place with two kinds");
        let gone = all.iter().find(|s| s.water.is_none()).unwrap().species.clone();
        let niche = usize::from(crate::mothership_store::niche_of(planet.seed, &gone).unwrap());
        let mut left = vec![1.0; niche + 1];
        left[niche] = 0.0;
        // Every region the animals of this place stand in.
        let thinned: Thinned = all.iter().map(|s| (ecomemory::place(gone.biome_id, s.home), left.clone())).collect();
        let after = discover(&planet, c, When::default(), &thinned, &[], &[]);
        assert!(after.iter().all(|s| s.species.id != gone.id));
        assert!(after.iter().any(|s| s.water.is_none()), "the others are still there");
    }

    #[test]
    fn a_reserve_fills_the_empty_sites_and_moves_nobody() {
        let (mut wild, mut kept, mut half) = (0, 0, 0);
        for seed in 0..60 {
            let planet = Planet::generate(seed, 0);
            let r = PlanetGenerator::new(planet.seed).surface_radius(Vec3d::new(1.0, 0.0, 0.0), planet.radius_m);
            let c = ((r / SITE).floor() as i64, 0, 0);
            let see = |full| {
                let care = Care { a: DVec3::X * r, b: DVec3::X * r, reach: 400.0, years: 0.0, full };
                discover(&planet, c, When::default(), &Thinned::new(), &[care], &[])
            };
            let (none, all) = (see(0.0), see(1.0));
            assert_eq!(none, discover(&planet, c, When::default(), &Thinned::new(), &[], &[]));
            // Past the limit only the closest ones are kept.
            assert!(all.len() == MAX_ANIMALS || none.iter().all(|s| all.contains(s)), "the animals of before stay");
            (wild, kept, half) = (wild + none.len(), kept + all.len(), half + see(0.5).len());
        }
        assert!(wild > 50 && half > wild && kept > half, "{wild} {half} {kept}");
        eprintln!("[RESERVA] {wild} animais, {half} na metade, {kept} cheia");
    }

    #[test]
    fn five_temperaments_are_stable_and_follow_lineages() {
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let mut seen = std::collections::HashSet::new();
        for seed in 0..150 {
            let species = species::fauna(seed, biome, 0);
            let ai = behavior(&species);
            assert_eq!(ai, behavior(&species));
            seen.insert(ai);
            if species.taxon.class == "Arachnida" {
                assert_eq!(species.legs, 8);
            }
            if species.taxon.class == "Insecta" {
                assert_eq!(species.legs, 6);
            }
            assert!(!species.habitat.supports(290.0, 0.0));
            assert!(!species.habitat.supports(100.0, 101325.0));
        }
        assert_eq!(seen.len(), 5);
    }
    #[test]
    fn population_sites_are_repeatable_bounded_and_have_unique_ids() {
        let mut found = false;
        for seed in 0..100 {
            let planet = Planet::generate(seed, 0);
            let generator = PlanetGenerator::new(planet.seed);
            let r = generator.surface_radius(Vec3d::new(1.0, 0.0, 0.0), planet.radius_m);
            let c = ((r / SITE).floor() as i64, 0, 0);
            let a = discover(&planet, c, When::default(), &Thinned::new(), &[], &[]);
            assert_eq!(a, discover(&planet, c, When::default(), &Thinned::new(), &[], &[]));
            assert!(a.len() <= MAX_ANIMALS);
            let ids: std::collections::HashSet<_> = a.iter().map(|s| s.id).collect();
            assert_eq!(ids.len(), a.len());
            if !a.is_empty() {
                found = true;
                break;
            }
        }
        assert!(found, "test seeds should include a viable biosphere");
    }

    /// A guard of the deep near a swimmer: (signs, bites before the rush, bites).
    fn dive(swim_speed: f64) -> (Vec<leviathan::Sign>, f64, f64) {
        let (planet, generator, mut stream, home) = level_ground();
        // The sea over it.
        let water = crate::voxel::block::Voxel { id: 270, orientation: 0, state_data: 0 };
        let flooded: Vec<_> = stream
            .chunks
            .iter()
            .map(|(pos, chunk)| {
                let mut chunk = (**chunk).clone();
                for i in 0..32 * 32 * 32 {
                    let (x, y, z) = (i % 32, i / 32 % 32, i / 1024);
                    if !chunk.get(x, y, z).is_solid() {
                        chunk.set(x, y, z, water);
                    }
                }
                (*pos, chunk)
            })
            .collect();
        stream.seed(flooded);
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let species = (0..60).map(|k| species::leviathan(k, biome, 0)).find(|s| s.diet == species::Diet::Carnivore).unwrap();
        let id = (0..200).find(|id| leviathan::Temper::of(*id, false) == leviathan::Temper::Guard).unwrap();
        let mut bio = Biosphere::new(&planet);
        bio.swim_speed = swim_speed;
        let top = home.length() + 30.0;
        let player = home + home.normalize() * 28.0;
        let start = home + home.normalize() * 12.0 + home.normalize().any_orthonormal_vector() * 16.0;
        bio.animals.push(Animal {
            position: start,
            heading: 0.0,
            active: true,
            motion: Default::default(),
            spawn: Spawn { id, home: start, species, phase: 1.2, water: Some((home.length(), top)) },
        });
        let (mut signs, mut early, mut all) = (Vec::new(), 0.0, 0.0);
        for t in 0..700 {
            bio.tick(0.05, player, f64::from(t) * 0.05, 1.0, &generator, planet.radius_m, 9.8, &stream);
            signs.extend(std::mem::take(&mut bio.signs).into_iter().map(|s| s.2));
            let b = std::mem::take(&mut bio.bites);
            all += b;
            if !signs.contains(&leviathan::Sign::Rush) {
                early += b;
            }
            let Some(a) = bio.animals.first() else { break };
            assert!(a.position.length() < top && a.position.length() > home.length());
        }
        (signs, early, all)
    }

    #[test]
    fn a_giant_warns_the_swimmer_then_bites_and_leaves_the_still_alone() {
        let (signs, early, all) = dive(2.0);
        assert!(signs.contains(&leviathan::Sign::Warning) && signs.contains(&leviathan::Sign::Rush), "{signs:?}");
        assert!(early == 0.0 && all > 0.0, "bites before {early}, in all {all}");
        let (signs, _, all) = dive(0.0);
        assert!(all == 0.0 && !signs.contains(&leviathan::Sign::Rush), "{signs:?}");
    }

    #[test]
    fn gliders_take_flight_and_predators_have_predator_behavior() {
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let pred = species::fauna(9, biome, 3);
        assert_eq!(behavior(&pred), Behavior::Predator);

        // Find a Glider species and verify it climbs above ground during active flight.
        let glider = (0..40)
            .map(|s| species::fauna(s, biome, 0))
            .find(|sp| sp.body == species::BodyPlan::Glider && !sp.nocturnal)
            .expect("glider species");
        let (planet, generator, stream, home) = level_ground();
        let ground_r = home.length() - 0.1;
        let mut bio = Biosphere::new(&planet);
        bio.animals.push(Animal {
            position: home,
            heading: 0.0,
            active: true,
            motion: Motion {
                alert: 3.0,
                ..Default::default()
            },
            spawn: Spawn {
                id: 77,
                home,
                species: glider,
                phase: 1.2,
                water: None,
            },
        });
        for t in 0..25 {
            bio.tick(
                0.08,
                home + DVec3::Y * 8.0,
                f64::from(t) * 0.2,
                1.0,
                &generator,
                planet.radius_m,
                32.0,
                &stream,
            );
        }
        let alt = bio.animals[0].position.length() - ground_r;
        assert!(
            alt > 2.0 && bio.animals[0].motion.airborne > 0.5,
            "alt={alt}"
        );
    }

    #[test]
    fn the_wind_takes_the_smell_of_the_player_to_the_herd() {
        let (planet, generator, stream, home) = level_ground();
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let kind = (0..400).flat_map(|s| (0..5).map(move |n| species::fauna(s, biome, n))).find(|s| behavior(s) == Behavior::Herd && s.body != species::BodyPlan::Glider).unwrap();
        let side = home.normalize().any_orthonormal_vector();
        let notices = |wind: DVec3| {
            let mut bio = Biosphere::new(&planet);
            bio.wind = wind;
            bio.animals.push(Animal {
                position: home, heading: 0.0, active: true, motion: Motion::default(),
                spawn: Spawn { id: 9, home, species: kind.clone(), phase: 1.2, water: None },
            });
            // Eighteen metres away: too far to be noticed in still air.
            (0..4).for_each(|t| bio.tick(0.08, home + side * 18.0, f64::from(t) * 0.08, 1.0, &generator, planet.radius_m, 32.0, &stream));
            (bio.animals[0].motion.alert > 0.0, bio.winded)
        };
        assert_eq!(notices(DVec3::ZERO), (false, false));
        assert_eq!(notices(-side), (true, true), "it blows from the player to the animal");
        assert_eq!(notices(side), (false, false));
    }

    #[test]
    fn a_hungry_pack_brings_prey_down_eats_it_and_the_carcass_ends() {
        let (planet, generator, stream, home) = level_ground();
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let of = |ok: &dyn Fn(&FaunaSpecies) -> bool| (0..400).flat_map(|s| (0..5).map(move |n| species::fauna(s, biome, n))).find(|s| ok(s)).expect("species");
        let mut hunter = of(&|s| s.body == species::BodyPlan::Predator);
        let mut hopper = of(&|s| s.body == species::BodyPlan::Hopper);
        (hunter.size_m, hopper.size_m, hunter.speed_m_s, hopper.speed_m_s) = (0.9, 0.5, 3.0, 3.0);
        let side = home.normalize().any_orthonormal_vector();
        let across = home.normalize().cross(side);
        let mut bio = Biosphere::new(&planet);
        let mut add = |id: u64, species: &FaunaSpecies, at: DVec3| bio.animals.push(Animal {
            position: at, heading: 0.0, active: true, motion: Motion::default(),
            spawn: Spawn { id, home: at, species: species.clone(), phase: 1.2, water: None },
        });
        add(50, &hopper, home);
        for i in 0..3 { add(i, &hunter, home + side * 9.0 + across * (i as f64 * 4.0 - 4.0)); }
        // Seen from afar: the astronaut must not scare them.
        let watcher = home + home.normalize() * 40.0;
        let (mut killed, mut eaten) = (None, None);
        for t in 0..20 * 90 {
            bio.advance(0.05, watcher, f64::from(t) * 0.05, 1.0, &generator, planet.radius_m, 9.8, &stream);
            let prey = bio.animals.iter().find(|a| a.spawn.id == 50);
            if killed.is_none() && prey.is_some_and(|p| p.motion.dead()) { killed = Some(t / 20); }
            if killed.is_some() && prey.is_none() { eaten = Some(t / 20); break; }
        }
        assert!(killed.is_some(), "nobody caught it");
        assert!(eaten.is_some_and(|t| t > killed.unwrap() + 2), "killed {killed:?} eaten {eaten:?}");
        assert!(bio.animals.iter().all(|a| a.motion.full > 0.0), "somebody of the pack went hungry");
        assert_eq!(bio.bites, 0.0);
    }

    #[test]
    fn a_herd_in_passage_walks_on_and_the_next_one_follows() {
        let spot = DVec3::new(1.0, 0.25, 0.25).normalize();
        let (planet, day) = (0..200_u64)
            .flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s), 14, true).planets)
            .filter(|p| p.landable())
            .find_map(|p| (100..130).find(|d| foodweb::passage(p.seed, spot, *d).is_some()).map(|d| (p, d)))
            .expect("a world with seasons");
        let (planet, generator, stream, home) = level_ground_on(planet);
        let way = foodweb::passage(planet.seed, home, day).unwrap();
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let mut grazer = (0..400).flat_map(|s| (0..5).map(move |n| species::fauna(s, biome, n)))
            .find(|s| s.body == species::BodyPlan::Grazer && foodweb::migrates(s) && !s.nocturnal && behavior(s) == Behavior::Herd).unwrap();
        grazer.biome_id = generator.biome_at(Vec3d::new(home.x, home.y, home.z)).surface_id();
        let side = home.normalize().cross(way);
        let mut herd = Biosphere::new(&planet);
        let start = home - way * 12.0;
        for i in 0..4_u64 {
            let at = start + side * (i as f64 * 3.0);
            herd.animals.push(Animal { position: at, heading: 0.0, active: true, motion: Motion::default(), spawn: Spawn { id: i, home: at, species: grazer.clone(), phase: 1.2, water: None } });
        }
        let watcher = home + home.normalize() * 40.0;
        let middle = |b: &Biosphere| b.animals.iter().map(|a| (a.position - start).dot(way)).sum::<f64>() / b.animals.len() as f64;
        let mut walked = [0.0; 2];
        for (k, date) in [(0, day), (1, (100..130).find(|d| foodweb::passage(planet.seed, home, *d).is_none()).unwrap())] {
            herd.day = date;
            let before = middle(&herd);
            for t in 0..20 * 25 {
                herd.advance(0.05, watcher, f64::from(t) * 0.05, 1.0, &generator, planet.radius_m, 9.8, &stream);
            }
            walked[k] = middle(&herd) - before;
        }
        assert!(walked[0] > 10.0 && walked[1] < walked[0] * 0.5, "{walked:?}");
        let last = Spawn { home: home + way * TREK_REACH_M, ..herd.animals[0].spawn.clone() };
        let next = relay(&last, home, way, &Thinned::new(), &generator, planet.radius_m);
        if let Some(next) = next {
            assert!(next.id != last.id && ((next.home - home).dot(way) + TREK_REACH_M - 2.0).abs() < 1.0);
        }
        let sea = Spawn { species: FaunaSpecies { biome_id: 0, ..grazer }, ..last };
        assert!(relay(&sea, home, way, &Thinned::new(), &generator, planet.radius_m).is_none(), "not into another biome");
    }

    /// Flat steel around a point of a planet, loaded.
    fn level_ground() -> (Planet, PlanetGenerator, ChunkStreamer, DVec3) {
        level_ground_on(Planet::generate(72, 0))
    }
    fn level_ground_on(planet: Planet) -> (Planet, PlanetGenerator, ChunkStreamer, DVec3) {
        use crate::voxel::chunk::ChunkData;
        let generator = PlanetGenerator::new(planet.seed);
        let mut stream = ChunkStreamer::new(72, planet.seed, planet.radius_m, None);
        let probe_dir = DVec3::new(1.0, 0.25, 0.25).normalize();
        let ground_r = generator.surface_radius(
            Vec3d::new(probe_dir.x, probe_dir.y, probe_dir.z),
            planet.radius_m,
        );
        let (base_pos, _) = stream.grid.cell(probe_dir * (ground_r + 0.5));
        // Seed a 3x3x3 chunk neighborhood around `base_pos` so soaring never exits loaded space.
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let c = crate::voxel::chunk::ChunkPos::new(
                        base_pos.x + dx,
                        base_pos.y + dy,
                        base_pos.z + dz,
                    );
                    // Level ground at the height of the probe.
                    let mut chunk = ChunkData::empty();
                    for i in 0..32 * 32 * 32 {
                        let (x, y, z) = (i % 32, i / 32 % 32, i / 1024);
                        if stream.grid.chunk_point(c, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5).length() < ground_r {
                            chunk.set(x, y, z, crate::voxel::block::Voxel::STEEL);
                        }
                    }
                    stream.seed([(c, chunk)]);
                }
            }
        }
        (planet, generator, stream, probe_dir * (ground_r + 0.1))
    }
}

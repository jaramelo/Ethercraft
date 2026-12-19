//! Bounded, on-demand fauna. Site discovery runs below render priority on a
//! worker; at most 24 animals are simulated locally, at 20 Hz. No planet-wide
//! population, combat, breeding or persistent animal mutations yet.
use crate::{
    core::{
        math::Vec3d,
        seed::{spatial_seed, unit_float},
    },
    universe::{
        ecology::{spawn_role, SpawnRole},
        planet::{Planet, PlanetGenerator},
        species::{self, FaunaSpecies},
    },
    voxel::{interaction::Cell, streamer::ChunkStreamer},
};
use glam::DVec3;
use std::sync::mpsc;
const SITE: f64 = 48.0;
const MAX_ANIMALS: usize = 24;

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
pub struct Biosphere {
    pub animals: Vec<Animal>,
    request: mpsc::SyncSender<(i64, i64, i64)>,
    ready: mpsc::Receiver<((i64, i64, i64), Vec<Spawn>)>,
    center: Option<(i64, i64, i64)>,
    requested: Option<(i64, i64, i64)>,
    accumulator: f64,
    breed_clock: f64,
    breed_tick: u64,
    /// Damage dealt to the player since the game last read it.
    pub bites: f64,
}
impl Biosphere {
    pub fn new(planet: &Planet) -> Self {
        let (request, input) = mpsc::sync_channel::<(i64, i64, i64)>(1);
        let (output, ready) = mpsc::sync_channel(1);
        let planet = planet.clone();
        std::thread::Builder::new()
            .name("fauna-sites".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                while let Ok(mut center) = input.recv() {
                    while let Ok(latest) = input.try_recv() {
                        center = latest;
                    }
                    if output.send((center, discover(&planet, center))).is_err() {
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
            breed_clock: 0.0,
            breed_tick: 0,
            bites: 0.0,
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
        chunks: &ChunkStreamer,
    ) {
        let p = (player / SITE).floor();
        let center = (p.x as i64, p.y as i64, p.z as i64);
        if self.requested != Some(center) && self.request.try_send(center).is_ok() {
            self.requested = Some(center);
        }
        while let Ok((cell, spawns)) = self.ready.try_recv() {
            if cell != center {
                continue;
            }
            self.center = Some(cell);
            self.animals.retain(|a| a.position.distance(player) < 135.0);
            for spawn in spawns {
                if self.animals.len() >= MAX_ANIMALS {
                    break;
                }
                if !self.animals.iter().any(|a| a.spawn.id == spawn.id) {
                    self.animals.push(Animal {
                        position: spawn.home,
                        heading: spawn.phase,
                        active: false,
                        motion: Motion::default(),
                        spawn,
                    });
                }
            }
        }
        self.accumulator += dt;
        if self.accumulator < 0.05 {
            return;
        }
        let step = self.accumulator.min(0.1);
        self.accumulator = 0.0;
        // Finished death animations leave the world.
        self.animals.retain(|a| a.motion.dying < DEATH_SECONDS);
        self.breed_clock += step;
        if self.breed_clock >= 45.0 {
            self.breed_clock = 0.0;
            self.breed_tick += 1;
            wild_breeding(&mut self.animals, generator.seed(), self.breed_tick);
        }
        let mut bites = 0.0;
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
        for animal in &mut self.animals {
            animal.motion.hurt = (animal.motion.hurt - step).max(0.0);
            animal.motion.strike = (animal.motion.strike - step).max(0.0);
            if animal.motion.dead() {
                animal.motion.dying += step;
                animal.motion.speed = 0.0;
                continue;
            }
            let previous = animal.position;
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
            let wander = animal.spawn.home
                + east * (phase.sin() * 9.0)
                + north * ((phase * 0.73).cos() * 9.0);
            let distance = animal.position.distance(player);
            // A threat lingers after the player backs away, preventing jitter
            // between flight and grazing at the detection radius.
            if distance < 14.0 {
                animal.motion.alert = (animal.motion.alert - step).max(4.0);
            } else {
                animal.motion.alert = (animal.motion.alert - step).max(0.0);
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
            let mut target = match behavior(species) {
                // Even inquisitive animals retreat after being struck. A
                // territorial lineage retains its defensive response.
                temperament
                    if animal.motion.alert > 4.0 && temperament != Behavior::Territorial =>
                {
                    pace = 2.2;
                    animal.position + away * 18.0
                }
                Behavior::Timid if distance < 18.0 || animal.motion.alert > 0.0 => {
                    pace = 2.2;
                    animal.position + away * 16.0
                }
                Behavior::Herd if distance < 12.0 || animal.motion.alert > 0.0 => {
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
                    if count > 1 {
                        wander * 0.35 + sum / f64::from(count) * 0.65
                    } else {
                        wander
                    }
                }
                Behavior::Predator => {
                    let reach = (species.size_m * 0.6 + 1.35).min(2.5);
                    if (player.distance(animal.spawn.home) < 6.5 || animal.motion.alert > 4.2)
                        && distance < 14.0
                    {
                        if distance <= reach
                            && animal.motion.strike <= 0.0
                            && animal.motion.hurt <= 0.0
                        {
                            bites += bite_damage(species);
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
                            *body == species::BodyPlan::Hopper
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
                        bites += bite_damage(species);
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
            let shelled = matches!(species.taxon.order, "Testudines" | "Lithotestudines");
            let tucked = shelled && animal.motion.alert > 2.0 && animal.spawn.water.is_none();
            if tucked || (quiet && (rest_phase < 4.5 || (sleeping && rest_phase < 18.0))) {
                target = animal.position;
            }
            let want_rest = if tucked || (quiet && sleeping && rest_phase < 18.0) {
                1.0_f32
            } else {
                0.0
            };
            animal.motion.resting +=
                (want_rest - animal.motion.resting) * (step as f32 * 5.0).min(1.0);
            let mut delta = target - animal.position;
            // Local separation also applies to mixed species. Never include
            // the animal itself or divide by zero in overlapping spawns.
            for (_, body, p) in &neighbours {
                let away_n = animal.position - *p;
                let dist_n = away_n.length();
                // Prey species bolt if a native predator stalks close to them.
                if *body == species::BodyPlan::Predator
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
            let moving = flat.length() > 0.35 && !tucked;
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
            let mut direction = if moving {
                east * animal.heading.sin() + north * animal.heading.cos()
            } else {
                DVec3::ZERO
            };
            let activity = if species.nocturnal {
                1.0 - daylight * 0.8
            } else {
                0.2 + daylight * 0.8
            };
            if animal.spawn.water.is_none() && species.body != species::BodyPlan::Glider && moving {
                // Probe a body-width ahead and try both flanks before moving.
                // The actual ground resolution below remains authoritative.
                let clear = |direction: DVec3| {
                    let probe = animal.position + direction * (species.size_m * 0.7).max(0.8);
                    let feet = chunks.voxel_at(probe + up * 0.2, generator, radius);
                    let body = chunks.voxel_at(
                        probe + up * (species.size_m * 0.65).max(0.5),
                        generator,
                        radius,
                    );
                    !body.is_solid()
                        && feet.id != 270
                        && chunks
                            .voxel_at(probe - up * 0.85, generator, radius)
                            .is_solid()
                };
                if !clear(direction) {
                    let side = up.cross(direction);
                    let preference = if animal.spawn.id & 1 == 0 { 1.0 } else { -1.0 };
                    direction = [
                        direction + side * preference * 1.5,
                        direction - side * preference * 1.5,
                    ]
                    .into_iter()
                    .map(DVec3::normalize)
                    .find(|d| clear(*d))
                    .unwrap_or(DVec3::ZERO);
                    if direction != DVec3::ZERO {
                        animal.heading = direction.dot(east).atan2(direction.dot(north));
                    }
                }
            }
            if let Some((bed, top)) = animal.spawn.water {
                // Swim in 3-D between the seabed and the surface: horizontal
                // steering from the behaviour, a slow depth oscillation, and
                // the column limits so nothing leaves the water or the bed.
                let half = species.size_m * 0.5;
                let low = bed + 0.4 + half;
                let high = (top - 0.4 - half).max(low);
                let cruise = low + (high - low) * (0.5 + 0.35 * (phase * 1.7).sin());
                let mut next = animal.position + direction * species.speed_m_s * step * pace;
                let r = next.length();
                let r = (r + (cruise - r).clamp(-0.4 * step, 0.4 * step)).clamp(low, high);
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
                let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius);
                let alt_target = if soar {
                    3.2 + ((phase * 1.9).sin() * 0.5 + 0.5) * 4.8
                } else {
                    0.06
                };
                let cur_alt = (animal.position.length() - surface).max(0.04);
                let next_alt = cur_alt + (alt_target - cur_alt).clamp(-3.2 * step, 4.0 * step);
                let candidate = d * (surface + next_alt);
                if !chunks.voxel_at(candidate, generator, radius).is_solid() {
                    animal.position = candidate;
                }
                animal.record_motion(previous, step);
                continue;
            }
            // Knockback is added on top of the gait and decays in ~0.3 s.
            let knock = animal.motion.knock - up * animal.motion.knock.dot(up);
            animal.motion.knock *= (-step * 7.0).exp();
            let step_len = species.speed_m_s * step * activity * pace;
            // Shared box collision (see simulation::body): the whole body
            // width is tested, diagonals slide along walls per tangent axis,
            // and half-block ledges are climbed.
            let solid = |p: DVec3| chunks.voxel_at(p, generator, radius).is_solid();
            let body = crate::simulation::body::Body {
                half_width: (species.size_m * 0.3).clamp(0.15, 0.8),
                height: (species.size_m * 0.65).max(0.5),
            };
            let frame = crate::simulation::body::Frame::at(animal.position, east, north);
            let delta = direction * step_len + knock * step;
            let moved = body.slide(animal.position + up * 0.05, frame, delta, 0.55, &solid);
            let d = moved.normalize();
            let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius);
            if (surface - animal.position.length()).abs() > 1.5 {
                animal.record_motion(previous, step);
                continue;
            }
            // Settle on the real (edited) voxel top, to a few centimetres.
            let Some(ground) = crate::simulation::body::ground_top(
                d,
                moved.length() + 0.6,
                moved.length() - 1.5,
                &solid,
            ) else {
                animal.active = false;
                animal.motion.speed = 0.0;
                continue;
            };
            let candidate = d * (ground + 0.02);
            // Edited terrain, cliffs and shorelines must not be walked through.
            if (candidate.length() - previous.length()).abs() > 0.85
                || chunks.voxel_at(candidate + up * 0.15, generator, radius).id == 270
            {
                animal.position = previous;
            } else {
                animal.position = candidate;
            }
            if moving && animal.position.distance(previous) < 0.001 {
                animal.heading += step * 2.5;
            }
            animal.record_motion(previous, step);
        }
        self.bites += bites;
    }
}
pub fn discover(planet: &Planet, center: (i64, i64, i64)) -> Vec<Spawn> {
    if !crate::universe::ecology::biosphere(planet.seed) {
        return Vec::new();
    }
    let generator = PlanetGenerator::new(planet.seed);
    let air = planet.atmosphere();
    let anchor =
        (DVec3::new(center.0 as f64, center.1 as f64, center.2 as f64) + DVec3::splat(0.5)) * SITE;
    let mut spawns = Vec::new();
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
                if hash % 3 == 0 {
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
                let biome = generator.biome_at(Vec3d::new(home.x, home.y, home.z));
                let column = generator.column(
                    Vec3d::new(direction.x, direction.y, direction.z),
                    planet.radius_m,
                );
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
                            species::leviathan(planet.seed, biome, ((hash >> 8) % 4) as u8)
                        } else {
                            species::aquatic(planet.seed, biome, ((hash >> 8) % 4) as u8)
                        };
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
                let niches = if crate::universe::formation::scenic(planet.seed) {
                    5
                } else {
                    3
                };
                // v10 ecotone: near a border some animals come from the other side.
                let biome = {
                    let side = direction.any_orthonormal_vector() * 48.0;
                    let q = home + side * if hash & 1 == 0 { 1.0 } else { -1.0 };
                    let neighbour = generator.biome_at(Vec3d::new(q.x, q.y, q.z));
                    let pick = crate::universe::ecology_v10::ecotone_pick(planet.seed, home, biome, neighbour, hash);
                    if open || species::life_biome(pick) { pick } else { biome }
                };
                let species = species::fauna(planet.seed, biome, ((hash >> 8) % niches) as u8);
                let local_temperature = air.surface_temperature_k
                    - (surface - planet.radius_m).max(0.0) * 0.0045
                    - direction.y.abs().powf(1.6) * 18.0;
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
        let members = group_size(&leader.species);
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
                assert!(discover(&planet, (0, 0, 0)).is_empty());
                checked += 1;
            }
        }
        assert!(checked > 0);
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
            let a = discover(&planet, c);
            assert_eq!(a, discover(&planet, c));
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

    #[test]
    fn gliders_take_flight_and_predators_have_predator_behavior() {
        use crate::voxel::chunk::ChunkData;
        let biome = crate::universe::biome::Biome::from_surface_id(161).unwrap();
        let pred = species::fauna(9, biome, 3);
        assert_eq!(behavior(&pred), Behavior::Predator);

        // Find a Glider species and verify it climbs above ground during active flight.
        let glider = (0..40)
            .map(|s| species::fauna(s, biome, 0))
            .find(|sp| sp.body == species::BodyPlan::Glider && !sp.nocturnal)
            .expect("glider species");
        let planet = Planet::generate(72, 0);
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
                    stream.seed([(c, ChunkData::empty())]);
                }
            }
        }
        let home = probe_dir * (ground_r + 0.1);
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
                &stream,
            );
        }
        let d = bio.animals[0].position.normalize();
        let local_ground = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
        let alt = bio.animals[0].position.length() - local_ground;
        assert!(
            alt > 2.0 && bio.animals[0].motion.airborne > 0.5,
            "alt={alt}"
        );
    }
}

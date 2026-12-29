//! Tamed animals: they survive the wild-population streaming, follow their
//! preferred food, yield lineage-appropriate farm goods, grow from juveniles to
//! adults, and — when carnivorous — guard the astronaut against hostiles.
use super::biosphere::{Animal, Spawn};
use crate::{
    core::seed::mix64,
    lineage::{self, Genome, Line},
    tools,
    universe::species::{Diet, FaunaSpecies},
};
use glam::DVec3;

pub const MAX_HERD: usize = 32;
pub const BREED_COOLDOWN_S: f64 = 120.0;
pub const PRODUCT_COOLDOWN_S: f64 = 300.0;
const LURE_M: f64 = 14.0;
const BREED_M: f64 = 6.0;
const GUARD_RANGE_M: f64 = 14.0;

#[derive(Clone)]
pub struct Tame {
    pub planet: u64,
    pub animal: Animal,
    pub fed: bool,
    pub cooldown: f64,
    pub product_in: f64,
    /// Maturity scale: 0.58 at birth, growing to 1.0 over 120 seconds.
    pub growth: f32,
    /// Seconds until petting helps again (not saved).
    pub petted_in: f64,
    /// Genes and generation (see `lineage`).
    pub line: Line,
}

impl Tame {
    pub fn new(planet: u64, animal: Animal) -> Self {
        let growth = animal.spawn.maturity_scale() as f32;
        let animal_id = animal.spawn.id;
        Self {
            planet,
            animal,
            fed: false,
            cooldown: 0.0,
            product_in: 0.0,
            growth,
            petted_in: 0.0,
            line: Line::wild(animal_id),
        }
    }

    /// Gives it other genes, and the body that goes with them.
    pub fn with_line(mut self, line: Line) -> Self {
        let kind = lineage::kind_of(self.planet, &self.animal.spawn.species);
        self.animal.spawn.species = line.genome.dress(&kind);
        self.line = line;
        self
    }

    /// Seconds until the next product, after one was taken.
    pub fn product_wait(&self) -> f64 {
        PRODUCT_COOLDOWN_S * self.line.genome.product_wait()
    }
}

/// True when `item_id` is appropriate food to tame or breed `species`.
pub fn accepts_food(species: &FaunaSpecies, item_id: u16) -> bool {
    if tools::nutrition(item_id).is_none() {
        return false;
    }
    let fish = matches!(item_id, crate::comfort::FISH | crate::comfort::GRILLED_FISH);
    let meat = fish || matches!(item_id, tools::MEAT | tools::COOKED_MEAT)
        || crate::cuisine::dish(item_id).is_some_and(|d| d.parts.contains(&tools::COOKED_MEAT));
    match species.diet {
        Diet::Carnivore => meat,
        Diet::Herbivore => !fish && !matches!(item_id, tools::MEAT | tools::COOKED_MEAT),
        _ => true,
    }
}

/// Renewable resource and HUD prompt produced by an adult tamed animal, or
/// `None` for carnivore companions (which serve as active combat guards).
pub fn product_of(species: &FaunaSpecies) -> Option<(u16, &'static str)> {
    if species.diet == Diet::Carnivore {
        return None;
    }
    match (species.taxon.phylum, species.taxon.class) {
        (_, "Aves" | "Aerostridia") => Some((tools::EGG, "F: recolher ovo")),
        ("Arthropoda", _) => Some((401, "F: coletar resina polimérica")),
        (_, "Reptilia") => Some((403, "F: recolher placa mineral")),
        (_, "Amphibia") => Some((402, "F: coletar muco luminescente")),
        _ if species.taxon.genus.bytes().fold(0_u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b))) % 2 == 1 => {
            Some((tools::WOOL, "F: tosquiar lã"))
        }
        _ => Some((tools::MILK, "F: ordenhar leite")),
    }
}

/// Moves and breeds the herd on `planet`; returns how many were born.
/// The blocks around the herd.
pub struct Ground<S, L> {
    pub grid: crate::voxel::cubesphere::Grid,
    pub gravity: f64,
    pub solid: S,
    pub liquid: L,
}

pub fn tick(
    herd: &mut Vec<Tame>,
    dt: f64,
    planet: u64,
    time: f64,
    player: DVec3,
    lure: bool,
    ground: &Ground<impl Fn(DVec3) -> bool, impl Fn(DVec3) -> bool>,
) -> usize {
    for tame in herd.iter_mut() {
        tame.cooldown = (tame.cooldown - dt).max(0.0);
        tame.product_in = (tame.product_in - dt).max(0.0);
        if tame.growth < 1.0 {
            tame.growth = (tame.growth + (dt * tame.line.genome.growth_rate() / 120.0) as f32 * 0.42).min(1.0);
        }
        if tame.planet != planet {
            continue;
        }
        let a = &mut tame.animal;
        a.motion.strike = (a.motion.strike - dt).max(0.0);
        if let Some(track) = &mut a.motion.remote {
            let previous = a.position;
            (a.position, a.heading) = track.glide(dt);
            a.active = true;
            a.record_motion(previous, dt);
            continue;
        }
        // Busy guarding: `tick_companion_guards` moves it.
        if a.motion.alert > 0.0 {
            a.motion.alert -= dt;
            continue;
        }
        let previous = a.position;
        a.active = true;
        let up = a.position.normalize();
        let reference = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let east = reference.cross(up).normalize();
        let north = up.cross(east);
        let phase = time * 0.065 + a.spawn.phase;
        let companion = a.spawn.species.diet == Diet::Carnivore;
        let wander = if companion && a.position.distance(player) < 38.0 {
            player + east * (phase.cos() * 3.2) + north * (phase.sin() * 3.2)
        } else {
            a.spawn.home + east * (phase.sin() * 5.0) + north * ((phase * 0.73).cos() * 5.0)
        };
        let target = if lure && a.position.distance(player) < LURE_M * tame.line.genome.lure() {
            player
        } else {
            wander
        };
        let delta = target - a.position;
        let flat = delta - up * delta.dot(up);
        let near = if a.motion.throttle > 0.05 { 1.2 } else { 2.0 };
        let goal = if flat.length() < near { DVec3::ZERO } else { flat.normalize() };
        let knock = a.motion.knock - up * a.motion.knock.dot(up);
        a.motion.knock *= (-dt * 7.0).exp();
        let speed = a.spawn.species.speed_m_s * if goal != DVec3::ZERO && flat.length() > 10.0 { 1.6 } else { 1.0 };
        super::biosphere::walk(a, goal, speed, knock, ground.gravity, dt, ground.grid, &ground.solid, &ground.liquid);
        a.record_motion(previous, dt);
    }
    let mut born = Vec::new();
    for i in 0..herd.len() {
        for j in i + 1..herd.len() {
            let (a, b) = (&herd[i], &herd[j]);
            if a.planet == planet
                && b.planet == planet
                && a.animal.motion.remote.is_none()
                && a.fed
                && b.fed
                && a.growth >= 0.95
                && b.growth >= 0.95
                && a.animal.spawn.species.id == b.animal.spawn.species.id
                && a.animal.position.distance(b.animal.position) < BREED_M
                && herd.len() + born.len() < MAX_HERD
            {
                born.push(calf(a, b, time.to_bits()));
                for k in [i, j] {
                    herd[k].fed = false;
                    herd[k].cooldown = BREED_COOLDOWN_S * herd[k].line.genome.breeding_wait();
                }
            }
        }
    }
    let births = born.len();
    herd.extend(born);
    births
}

/// A newborn beside `parent`, with genes of both; `salt` keeps its id unique.
fn calf(parent: &Tame, other: &Tame, salt: u64) -> Tame {
    let animal = parent.animal.clone();
    let id = mix64(mix64(animal.spawn.id ^ salt) ^ other.animal.spawn.id) & !(7_u64 << 61);
    Tame {
        planet: parent.planet,
        animal: Animal {
            spawn: Spawn { id, home: animal.position, ..animal.spawn.clone() },
            ..animal
        },
        fed: false,
        cooldown: BREED_COOLDOWN_S,
        petted_in: 0.0,
        product_in: PRODUCT_COOLDOWN_S,
        growth: 0.58,
        line: parent.line,
    }
    .with_line(Line::child(&parent.line, &other.line, id))
}

/// Each pair of adults of one species left on `planet` had one young.
pub fn births_while_away(herd: &mut Vec<Tame>, planet: u64) -> usize {
    let mut single: Vec<usize> = Vec::new();
    let mut born = Vec::new();
    for i in 0..herd.len() {
        let t = &herd[i];
        if t.planet != planet || t.growth < 0.95 || herd.len() + born.len() >= MAX_HERD {
            continue;
        }
        let mate = single.iter().position(|j| herd[*j].animal.spawn.species.id == t.animal.spawn.species.id);
        match mate {
            Some(j) => {
                let other = single.swap_remove(j);
                born.push(calf(t, &herd[other], herd.len() as u64));
            }
            None => single.push(i),
        }
    }
    let births = born.len();
    herd.extend(born);
    births
}

/// What `years` without the player made of one kind of the herd.
pub struct Succession {
    pub species: String,
    pub generations: u64,
    pub before: Vec<Genome>,
    pub after: Vec<Genome>,
}

/// Animals live for some years: a pair or more left on `planet` for longer
/// is followed by its descendants, as many as before and in the same places.
/// One alone, with no young to follow it, waits for the player as always.
pub fn generations_while_away(herd: &mut [Tame], planet: u64, years: f64, clock: f64) -> Vec<Succession> {
    let generations = (years / lineage::GENERATION_YEARS) as u64;
    let mut kinds: Vec<u64> = herd.iter().filter(|t| t.planet == planet).map(|t| t.animal.spawn.species.id).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let mut told = Vec::new();
    for kind in kinds.into_iter().filter(|_| generations > 0) {
        let mut kin: Vec<&mut Tame> = herd.iter_mut().filter(|t| t.planet == planet && t.animal.spawn.species.id == kind).collect();
        if kin.len() < 2 {
            continue;
        }
        let before: Vec<Line> = kin.iter().map(|t| t.line).collect();
        let after = lineage::left_alone(&before, generations, mix64(kind ^ clock.to_bits()));
        for (t, line) in kin.iter_mut().zip(&after) {
            t.animal.spawn.id = mix64(t.animal.spawn.id ^ generations) & !(7_u64 << 61);
            let fresh = Tame { fed: false, cooldown: 0.0, product_in: 0.0, growth: 1.0, petted_in: 0.0, ..(**t).clone() };
            **t = fresh.with_line(*line);
        }
        told.push(Succession {
            species: kin[0].animal.spawn.species.name.clone(),
            generations,
            before: before.iter().map(|l| l.genome).collect(),
            after: after.iter().map(|l| l.genome).collect(),
        });
    }
    told
}

/// Tamed carnivore companions charge and bite nearby hostile creatures.
pub fn tick_companion_guards(
    herd: &mut [Tame],
    enemies: &mut super::enemies::Enemies,
    planet: u64,
    dt: f64,
    ground: &Ground<impl Fn(DVec3) -> bool, impl Fn(DVec3) -> bool>,
) -> u32 {
    let mut xp_gained = 0;
    for tame in herd.iter_mut() {
        if tame.planet != planet
            || tame.animal.motion.remote.is_some()
            || tame.animal.spawn.species.diet != Diet::Carnivore
            || tame.growth < 0.85
        {
            continue;
        }
        let a = &mut tame.animal;
        let Some((idx, dist)) = enemies
            .items
            .iter()
            .enumerate()
            .filter(|(_, e)| e.remote.is_none())
            .map(|(i, e)| (i, e.position.distance(a.position)))
            .filter(|(_, d)| *d < GUARD_RANGE_M)
            .min_by(|x, y| x.1.total_cmp(&y.1))
        else {
            continue;
        };
        let previous = a.position;
        let enemy_pos = enemies.items[idx].position;
        let up = a.position.normalize();
        let delta = enemy_pos - a.position;
        let flat = (delta - up * delta.dot(up)).normalize_or_zero();
        a.motion.alert = 0.2;
        let goal = if dist > 1.7 { flat } else { DVec3::ZERO };
        let speed = a.spawn.species.speed_m_s * 1.65;
        super::biosphere::walk(a, goal, speed, DVec3::ZERO, ground.gravity, dt, ground.grid, &ground.solid, &ground.liquid);
        a.record_motion(previous, dt);
        if dist <= 2.1 && a.motion.strike <= 0.0 {
            a.motion.strike = 1.15;
            let dmg = (3.5 + a.spawn.species.size_m * 4.5).clamp(4.0, 9.5) * tame.line.genome.bite();
            let e = &mut enemies.items[idx];
            e.health -= dmg;
            e.flash = 0.20;
            e.knock = flat * 4.5 * super::enemies::Enemies::knockback_scale(e.kind);
            if e.health <= 0.0 {
                xp_gained += super::enemies::spec(e.kind).xp / 2;
                enemies.items.remove(idx);
            }
        }
    }
    xp_gained
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{biome::Biome, species};

    fn tame(id: u64, x: f64) -> Tame {
        let biome = Biome::from_surface_id(60).unwrap();
        let spawn = Spawn {
            id,
            home: DVec3::new(1000.0, x, 0.0),
            species: species::fauna(5, biome, 0),
            phase: 0.0,
            water: None,
        };
        Tame::new(
            5,
            Animal {
                position: spawn.home,
                heading: 0.0,
                active: true,
                motion: Default::default(),
                spawn,
            },
        )
    }

    fn flat() -> Ground<impl Fn(DVec3) -> bool, impl Fn(DVec3) -> bool> {
        Ground { grid: crate::voxel::cubesphere::Grid::new(1000.0), gravity: 32.0, solid: |p: DVec3| p.length() < 1000.0, liquid: |_: DVec3| false }
    }

    fn step(herd: &mut Vec<Tame>, player: DVec3, lure: bool) -> usize {
        tick(herd, 0.1, 5, 0.0, player, lure, &flat())
    }

    #[test]
    fn two_fed_adults_breed_once_and_then_rest() {
        let mut herd = vec![tame(1, 0.0), tame(2, 3.0)];
        assert_eq!(step(&mut herd, DVec3::ZERO, false), 0);
        herd[0].fed = true;
        herd[1].fed = true;
        assert_eq!(step(&mut herd, DVec3::ZERO, false), 1);
        assert_eq!(herd.len(), 3);
        assert_eq!(step(&mut herd, DVec3::ZERO, false), 0);
        assert!(herd[0].cooldown > 0.0 && !herd[0].fed);
        let calf = &herd[2];
        assert_eq!(calf.line.generation, 1);
        assert!(calf.line != herd[0].line && calf.animal.spawn.species.id == herd[0].animal.spawn.species.id);
        let kind = species::fauna(5, Biome::from_surface_id(60).unwrap(), 0);
        assert_eq!(calf.animal.spawn.species.size_m, calf.line.genome.dress(&kind).size_m, "dressed once, not twice");
    }

    #[test]
    fn neighbours_by_id_have_young_of_their_own() {
        let mut herd: Vec<Tame> = (1000..1010).map(|id| tame(id, 0.0)).collect();
        assert_eq!(births_while_away(&mut herd, 5), 5);
        let ids: std::collections::HashSet<u64> = herd.iter().map(|t| t.animal.spawn.id).collect();
        assert_eq!(ids.len(), 15);
    }

    #[test]
    fn descendants_take_the_place_of_a_herd_left_for_decades() {
        let mut herd = vec![tame(1, 0.0), tame(2, 3.0), tame(3, 6.0)];
        herd[2].planet = 6;
        let (ids, places): (Vec<u64>, Vec<DVec3>) = herd.iter().map(|t| (t.animal.spawn.id, t.animal.position)).unzip();
        assert!(generations_while_away(&mut herd, 5, 3.0, 9.0).is_empty(), "too short");
        let told = generations_while_away(&mut herd, 5, 40.0, 9.0);
        assert_eq!((told.len(), told[0].generations), (1, 10));
        assert!(herd.iter().zip(&places).all(|(t, p)| t.animal.position == *p));
        assert!(herd[..2].iter().zip(&ids).all(|(t, id)| t.animal.spawn.id != *id && t.line.generation == 10));
        assert_eq!((herd[2].animal.spawn.id, herd[2].line.generation), (ids[2], 0), "another world, another herd");
        assert!(generations_while_away(&mut herd, 6, 400.0, 9.0).is_empty() && herd[2].animal.spawn.id == ids[2], "one alone stays");
    }

    #[test]
    fn food_lures_nearby_animals_toward_the_player() {
        let mut herd = vec![tame(1, 0.0)];
        let player = DVec3::new(1000.0, 10.0, 0.0);
        let before = herd[0].animal.position.distance(player);
        for _ in 0..30 {
            step(&mut herd, player, true);
        }
        assert!(herd[0].animal.position.distance(player) < before);
    }

    #[test]
    fn diet_products_juvenile_growth_and_companion_guards_work() {
        use crate::simulation::enemies::{Enemies, EnemyKind};
        let biome = Biome::from_surface_id(161).unwrap();
        let predator = species::fauna(5, biome, 3);
        assert_eq!(predator.diet, Diet::Carnivore);
        assert!(accepts_food(&predator, tools::MEAT));
        assert!(!accepts_food(&predator, tools::FRUIT));
        assert!(product_of(&predator).is_none());

        // Avian, reptile and mammal species yield distinct farm goods.
        let mut seen_products = std::collections::HashSet::new();
        for seed in 0..80 {
            for niche in 0..5 {
                let sp = species::fauna(seed, biome, niche);
                if let Some((prod, _)) = product_of(&sp) {
                    seen_products.insert(prod);
                }
            }
        }
        assert!(seen_products.contains(&tools::MILK));
        assert!(seen_products.contains(&tools::EGG));
        assert!(seen_products.contains(&403));

        // Newborn offspring start as juveniles (< 0.7) and mature over time.
        let mut herd = vec![tame(10, 0.0), tame(11, 2.0)];
        herd[0].fed = true;
        herd[1].fed = true;
        assert_eq!(step(&mut herd, DVec3::ZERO, false), 1);
        assert!(herd[2].growth < 0.70);
        tick(&mut herd, 120.0, 5, 10.0, DVec3::ZERO, false, &flat());
        assert!(herd[2].growth > 0.75, "grows at the pace of its genes");
        tick(&mut herd, 200.0, 5, 10.0, DVec3::ZERO, false, &flat());
        assert!((herd[2].growth - 1.0).abs() < 1e-4);

        // Adult tamed carnivore companion attacks nearby hostile enemies.
        let guard_spawn = Spawn {
            id: 99,
            home: DVec3::new(1000.0, 0.0, 0.0),
            species: predator,
            phase: 0.0,
            water: None,
        };
        let mut guards = vec![Tame::new(
            5,
            Animal {
                position: guard_spawn.home,
                heading: 0.0,
                active: true,
                motion: Default::default(),
                spawn: guard_spawn,
            },
        )];
        let mut enemies = Enemies::default();
        enemies.spawn(EnemyKind::Wolf, DVec3::new(1000.0, 1.2, 0.0));
        let hp0 = enemies.items[0].health;
        tick_companion_guards(&mut guards, &mut enemies, 5, 0.1, &flat());
        assert!(enemies.items[0].health < hp0);
    }
}

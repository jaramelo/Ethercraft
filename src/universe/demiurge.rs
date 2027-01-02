//! What the player adds to a universe in Demiurge mode: planets, trees and
//! animals made to order. A made planet is an ordinary planet: its class,
//! heat and draw live in the seed like those of any other, so the frozen
//! terrain generators build it with no rule of their own. Made animals only
//! take sites that nature leaves empty; nothing that was there moves.
//!
//! The works belong to the save of the universe. While it is open they are
//! also kept here, by galaxy seed, for the workers that only know a seed.
use super::{
    arbor::ARBORS,
    biome::Biome,
    formation::{self, StarPhysics, AU},
    galaxy::GalaxyCell,
    planet::Planet,
    planet_class::CLASSES,
    planet_context,
    species::{BodyPlan, Diet, FaunaSpecies, Habitat},
    star_system::StarSystem,
    wildlife,
};
use crate::core::seed::mix64;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, OnceLock, RwLock,
    },
};

pub const MAX_WORLDS: usize = 64;
pub const MAX_BEASTS: usize = 64;
pub const MAX_PLANTS: usize = 6;
pub const MAX_NAME: usize = 32;
/// Made animals are niches from here on; nature uses the first fifteen.
pub const FIRST_NICHE: u8 = 64;
pub fn is_made(niche: u8) -> bool {
    (FIRST_NICHE..FIRST_NICHE + MAX_BEASTS as u8).contains(&niche)
}
pub const RADIUS_M: (f64, f64) = (super::space_v10::MIN_RADIUS_M, 10_000_000.0);
pub const GRAVITY: (f64, f64) = (0.3, 9.8 * 3.0);
pub const TALL: (f32, f32) = (0.5, 1.6);
pub const SIZE_M: (f64, f64) = (0.25, 6.0);
pub const SPEED: (f64, f64) = (0.2, 7.0);
/// Length of a day, minutes of play: what `day_period_s` can give.
pub const DAY_MIN: (f64, f64) = (15.0, 45.0);
/// Older generators lack the systems a made planet relies on.
pub const LEAST_VERSION: u8 = formation::V14;

/// A tree of a made planet: one of the catalogue's builds, resized and dyed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plant {
    pub arbor: u8,
    /// Multiplies the height of its kind.
    pub tall: f32,
    /// Index of `plant_genome::LEAF_COLORS`.
    pub leaf: u8,
}

/// Never changed after it is made: its land is built from it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub sector: [i64; 3],
    pub name: String,
    pub seed: u64,
    pub radius_m: f64,
    pub gravity: f64,
    pub orbit_m: f64,
    pub plants: Vec<Plant>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Beast {
    /// Its niche is `FIRST_NICHE + slot`, for ever.
    pub slot: u8,
    pub id: u64,
    pub name: String,
    /// The Earth lineage it descends from: gives the body.
    pub genus: String,
    pub diet: Diet,
    pub size_m: f64,
    pub speed: f64,
    pub color: [f32; 3],
    pub accent: [f32; 3],
    pub glows: bool,
    pub nocturnal: bool,
    pub celsius: [f64; 2],
    /// Share of the free sites it takes, 0..1.
    pub plenty: f64,
    pub planets: Vec<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Works {
    #[serde(default)]
    pub worlds: Vec<World>,
    #[serde(default)]
    pub beasts: Vec<Beast>,
}

fn name_ok(name: &str) -> bool {
    let n = name.trim().chars().count();
    n > 0 && n <= MAX_NAME && !name.chars().any(char::is_control)
}
fn within(v: f64, (lo, hi): (f64, f64)) -> bool {
    (lo..=hi).contains(&v)
}

impl Plant {
    fn valid(&self) -> bool {
        usize::from(self.arbor) < ARBORS.len() && (TALL.0..=TALL.1).contains(&self.tall) && usize::from(self.leaf) < super::plant_genome::LEAF_COLORS.len()
    }
}

impl World {
    pub fn valid(&self) -> bool {
        let version = (self.seed >> 48).wrapping_sub(0xA370);
        let class = ((self.seed >> 40) & 255) as u8;
        (u64::from(LEAST_VERSION)..=u64::from(formation::V23)).contains(&version)
            && (1..=CLASSES.len() as u8).contains(&class)
            && super::formation_v8::landable(class)
            && within(self.radius_m, RADIUS_M)
            && within(self.gravity, GRAVITY)
            && within(self.orbit_m, (AU * 1e-4, AU * 1e4))
            && name_ok(&self.name)
            && self.plants.len() <= MAX_PLANTS
            && self.plants.iter().all(Plant::valid)
    }

    pub fn planet(&self) -> Planet {
        Planet { seed: self.seed, radius_m: self.radius_m, surface_gravity_m_s2: self.gravity, semi_major_axis_m: self.orbit_m, eccentricity: 0.0, moon_of: None }
    }
}

impl Beast {
    pub fn valid(&self) -> bool {
        usize::from(self.slot) < MAX_BEASTS
            && name_ok(&self.name)
            && wildlife::find(&self.genus).is_some()
            && within(self.size_m, SIZE_M)
            && within(self.speed, SPEED)
            && self.color.iter().chain(&self.accent).all(|c| (0.0..=1.0).contains(c))
            && self.celsius.iter().all(|c| within(*c, (-273.0, 3000.0)))
            && self.celsius[0] <= self.celsius[1]
            && (0.0..=1.0).contains(&self.plenty)
            && self.planets.len() <= 256
    }

    pub fn body(&self) -> BodyPlan {
        wildlife::find(&self.genus).map_or(BodyPlan::Grazer, |b| b.body)
    }

    pub fn species(&self, biome: Biome) -> Option<FaunaSpecies> {
        let kind = wildlife::find(&self.genus)?;
        Some(FaunaSpecies {
            taxon: kind.taxon,
            id: self.id,
            name: self.name.clone(),
            biome_id: biome.surface_id(),
            body: kind.body,
            diet: self.diet,
            size_m: self.size_m,
            speed_m_s: self.speed,
            legs: kind.shape.legs,
            color: self.color,
            accent: self.accent,
            bioluminescent: self.glows,
            nocturnal: self.nocturnal,
            habitat: Habitat {
                min_temperature_k: self.celsius[0] + 273.15,
                max_temperature_k: self.celsius[1] + 273.15,
                min_pressure_pa: 0.0,
                max_pressure_pa: 2e7,
            },
        })
    }
}

impl Works {
    pub fn is_empty(&self) -> bool {
        self.worlds.is_empty() && self.beasts.is_empty()
    }
    /// Files and friends may bring anything.
    pub fn valid(&self) -> bool {
        let slots: std::collections::HashSet<_> = self.beasts.iter().map(|b| b.slot).collect();
        let seeds: std::collections::HashSet<_> = self.worlds.iter().map(|w| w.seed).collect();
        self.worlds.len() <= MAX_WORLDS && self.beasts.len() <= MAX_BEASTS && slots.len() == self.beasts.len() && seeds.len() == self.worlds.len()
            && self.worlds.iter().all(World::valid) && self.beasts.iter().all(Beast::valid)
    }
}

// —— Orders ——

/// What the player asks of a planet. The seed closest to it is looked for.
#[derive(Clone, Debug, PartialEq)]
pub struct WorldOrder {
    pub name: String,
    pub class: u8,
    pub celsius: f64,
    pub atm: f64,
    pub radius_m: f64,
    pub gravity: f64,
    pub day_min: f64,
    /// Another number, another map with the same parameters.
    pub variation: u64,
    pub plants: Vec<Plant>,
}

impl Default for WorldOrder {
    fn default() -> Self {
        Self { name: "Novo Éden".into(), class: 1, celsius: 18.0, atm: 1.0, radius_m: 6_000_000.0, gravity: 9.8, day_min: 24.0, variation: 1, plants: Vec::new() }
    }
}

pub fn day_minutes(seed: u64) -> f64 {
    crate::simulation::environment::day_period_of(seed) / 60.0
}

impl WorldOrder {
    /// Heat range of the class that the generators keep life and seas in.
    pub fn celsius_range(&self) -> (f64, f64) {
        let c = &CLASSES[usize::from(self.class) - 1];
        (c.min_c, c.max_c)
    }
    pub fn atm_range(&self) -> (f64, f64) {
        let c = &CLASSES[usize::from(self.class) - 1];
        (c.min_atm, c.max_atm)
    }
    pub fn clamp(&mut self) {
        let (c, a) = (self.celsius_range(), self.atm_range());
        self.celsius = self.celsius.clamp(c.0, c.1);
        self.atm = self.atm.clamp(a.0, a.1);
        self.radius_m = self.radius_m.clamp(RADIUS_M.0, RADIUS_M.1);
        self.gravity = self.gravity.clamp(GRAVITY.0, GRAVITY.1);
        self.day_min = self.day_min.clamp(DAY_MIN.0, DAY_MIN.1);
    }

    pub fn make(&self, system: &StarSystem, sector: GalaxyCell) -> Result<World, &'static str> {
        if system.generation_version < LEAST_VERSION {
            return Err("Este universo é de uma versão antiga do gerador: nele não dá para criar planetas.");
        }
        let mut order = self.clone();
        order.clamp();
        let kelvin = (order.celsius + 273.15).round();
        let fixed = (0xA370 + u64::from(system.generation_version)) << 48 | u64::from(order.class) << 40 | (kelvin.clamp(35.0, 3000.0) as u64) << 28;
        // The class, the heat and the version are given; the other 28 bits
        // are free, and among them the wished air and day are looked for.
        let mut best = (f64::MAX, 0);
        for i in 0..4096_u64 {
            let seed = fixed | mix64(order.variation ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ system.system_seed) & 0x0fff_ffff;
            if system.planets.iter().any(|p| p.seed == seed) {
                continue;
            }
            let air = Planet::atmosphere_from_seed(seed).surface_pressure_pa / 101_325.0;
            let range = order.atm_range();
            let thin = if range.1 > range.0 { (air - order.atm).abs() / (range.1 - range.0) } else { 0.0 };
            let off = thin + (day_minutes(seed) - order.day_min).abs() / (DAY_MIN.1 - DAY_MIN.0);
            if off < best.0 {
                best = (off, seed);
            }
        }
        let star = StarPhysics::new(system.system_seed, system.star_kind);
        let world = World {
            sector: [sector.x, sector.y, sector.z],
            name: order.name.trim().to_owned(),
            seed: best.1,
            radius_m: order.radius_m,
            gravity: order.gravity,
            // Where the star gives this heat.
            orbit_m: star.luminosity_solar.sqrt() * (255.0 / kelvin).powi(2) * AU,
            plants: order.plants,
        };
        if !name_ok(&world.name) {
            return Err("Dê um nome ao planeta (até 32 letras).");
        }
        if world.valid() { Ok(world) } else { Err("Esses parâmetros não formam um planeta.") }
    }
}

/// Marks and temper are drawn from the id like those of any species, so the
/// id with the wished ones is looked for.
pub fn beast_id(genus: &str, pattern: u8, fierce: bool, salt: u64) -> u64 {
    let ids = (0..4096_u64).map(|i| mix64(salt ^ mix64(i ^ 0x4445_4d49_5552_474f)));
    let Some(kind) = wildlife::find(genus) else { return salt };
    ids.clone()
        .find(|id| {
            let g = super::animal_genome::compose(&kind.taxon, *id);
            g.pattern as u8 == pattern && (g.temperament == 0) == fierce
        })
        .or_else(|| ids.clone().find(|id| super::animal_genome::compose(&kind.taxon, *id).pattern as u8 == pattern))
        .unwrap_or_else(|| mix64(salt))
}

// —— While the universe is open ——

#[derive(Default)]
struct Open {
    works: HashMap<u64, Works>,
    plants: HashMap<u64, Arc<[Plant]>>,
    beasts: HashMap<u64, Arc<[Beast]>>,
    names: HashMap<u64, String>,
}
static ANY: AtomicBool = AtomicBool::new(false);

fn open() -> &'static RwLock<Open> {
    static OPEN: OnceLock<RwLock<Open>> = OnceLock::new();
    OPEN.get_or_init(RwLock::default)
}

fn read<T>(find: impl FnOnce(&Open) -> Option<T>) -> Option<T> {
    // One load for the workers of universes without works.
    if !ANY.load(Ordering::Acquire) {
        return None;
    }
    open().read().ok().and_then(|o| find(&o))
}

/// Makes `works` the works of this galaxy, in place of any before.
pub fn install(galaxy: u64, works: &Works) {
    if works.is_empty() && !ANY.load(Ordering::Acquire) {
        return;
    }
    let Ok(mut open) = open().write() else { return };
    open.works.insert(galaxy, works.clone());
    let all: Vec<Works> = open.works.values().filter(|w| !w.is_empty()).cloned().collect();
    let mut beasts: HashMap<u64, Vec<Beast>> = HashMap::new();
    for b in all.iter().flat_map(|w| &w.beasts) {
        for p in &b.planets {
            beasts.entry(*p).or_default().push(b.clone());
        }
    }
    open.beasts = beasts.into_iter().map(|(p, b)| (p, b.into())).collect();
    let worlds = || all.iter().flat_map(|w| &w.worlds);
    open.plants = worlds().filter(|w| !w.plants.is_empty()).map(|w| (w.seed, w.plants.clone().into())).collect();
    open.names = worlds().map(|w| (w.seed, w.name.clone())).collect();
    drop(open);
    ANY.store(!all.is_empty(), Ordering::Release);
}

/// Adds the made planets to a system, after all of its own.
pub fn extend(galaxy: u64, cell: GalaxyCell, system: &mut StarSystem) {
    let made = read(|o| Some(o.works.get(&galaxy)?.worlds.iter().filter(|w| w.sector == [cell.x, cell.y, cell.z]).map(World::planet).collect::<Vec<_>>()));
    for planet in made.into_iter().flatten() {
        planet_context::register(planet.seed, planet_context::Context { star: system.star_kind, gravity_g: planet.surface_gravity_m_s2 / 9.80665 });
        system.planets.push(planet);
    }
}

pub fn name_of(planet: u64) -> Option<String> {
    read(|o| o.names.get(&planet).cloned())
}
pub fn plants(planet: u64) -> Option<Arc<[Plant]>> {
    read(|o| o.plants.get(&planet).cloned())
}
/// How lineage `id` was changed for this planet.
pub fn plant(planet: u64, id: usize) -> Option<Plant> {
    read(|o| o.plants.get(&planet)?.iter().find(|p| usize::from(p.arbor) == id).copied())
}
pub fn beasts(planet: u64) -> Arc<[Beast]> {
    read(|o| o.beasts.get(&planet).cloned()).unwrap_or_else(|| Arc::new([]))
}

/// The made animal of a niche. One released elsewhere, or taken away from
/// here, still has tame ones: it is known wherever its niche is asked.
pub fn fauna(planet: u64, biome: Biome, niche: u8) -> Option<FaunaSpecies> {
    let slot = niche.checked_sub(FIRST_NICHE)?;
    read(|o| {
        let here = o.beasts.get(&planet).and_then(|b| b.iter().find(|b| b.slot == slot));
        let known = || o.works.values().filter(|w| w.worlds.iter().any(|w| w.seed == planet) || !w.beasts.is_empty()).flat_map(|w| &w.beasts).find(|b| b.slot == slot);
        here.or_else(known)?.species(biome)
    })
}
pub fn niche_of(planet: u64, species: u64) -> Option<u8> {
    read(|o| {
        let here = o.beasts.get(&planet).and_then(|b| b.iter().find(|b| b.id == species));
        here.or_else(|| o.works.values().flat_map(|w| &w.beasts).find(|b| b.id == species)).map(|b| FIRST_NICHE + b.slot)
    })
}

/// Which made animal takes a site nature left free, if any: `water` for one
/// under the sea.
pub fn settler(beasts: &[Beast], water: bool, site: u64) -> Option<&Beast> {
    let fit = || beasts.iter().filter(|b| (b.body() == BodyPlan::Swimmer) == water && b.plenty > 0.0);
    let total: f64 = fit().map(|b| b.plenty).sum();
    let mut roll = crate::core::seed::unit_float(mix64(site ^ 0x4445_4d49)) * total.max(1.0);
    fit().find(|b| {
        roll -= b.plenty;
        roll < 0.0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{galaxy::Galaxy, planet::PlanetGenerator, species};
    use crate::core::math::Vec3d;

    fn order() -> WorldOrder {
        WorldOrder { class: 3, celsius: 25.0, atm: 1.4, radius_m: 3_000_000.0, gravity: 5.0, day_min: 40.0, ..Default::default() }
    }

    fn beast(slot: u8, genus: &str, planet: u64) -> Beast {
        let kind = wildlife::find(genus).unwrap();
        Beast {
            slot, id: beast_id(genus, 2, false, 77 + u64::from(slot)), name: "Ventania".into(), genus: genus.into(),
            diet: if kind.body == BodyPlan::Predator { Diet::Carnivore } else { Diet::Herbivore },
            size_m: 3.0, speed: 4.0, color: [0.1, 0.2, 0.9], accent: [1.0; 3], glows: true, nocturnal: false,
            celsius: [-60.0, 80.0], plenty: 1.0, planets: vec![planet],
        }
    }

    #[test]
    fn a_made_planet_is_what_was_asked_and_moves_no_other() {
        let galaxy = Galaxy::new(0xDE41_0001);
        let before = galaxy.system_at(GalaxyCell::ORIGIN).unwrap();
        let world = order().make(&before, GalaxyCell::ORIGIN).unwrap();
        assert_eq!(world, order().make(&before, GalaxyCell::ORIGIN).unwrap());
        let planet = world.planet();
        assert_eq!(planet.class().id, 3);
        let air = planet.atmosphere();
        assert!((air.surface_temperature_k - 298.0).abs() < 1.0, "{air:?}");
        assert!((air.surface_pressure_pa / 101_325.0 - 1.4).abs() < 0.05, "{air:?}");
        assert!((day_minutes(planet.seed) - 40.0).abs() < 2.0);
        assert!(crate::universe::ecology::biosphere(planet.seed) && world.valid());

        install(0xDE41_0001, &Works { worlds: vec![world.clone()], beasts: vec![] });
        let after = galaxy.system_at(GalaxyCell::ORIGIN).unwrap();
        assert_eq!(after.planets[..before.planets.len()], before.planets[..]);
        assert_eq!(after.planets[before.planets.len()..], [planet.clone()]);
        assert_eq!(name_of(planet.seed).as_deref(), Some("Novo Éden"));
        assert_eq!(Galaxy::new(0xDE41_0002).system_at(GalaxyCell::ORIGIN).unwrap(), {
            let mut s = Galaxy::new(0xDE41_0002).system_at(GalaxyCell::ORIGIN).unwrap();
            extend(0xDE41_0002, GalaxyCell::ORIGIN, &mut s);
            s
        });
        // It has ground to stand on.
        let g = PlanetGenerator::new(planet.seed);
        let r = g.surface_radius(Vec3d::new(1.0, 0.0, 0.0), planet.radius_m);
        assert!((r - planet.radius_m).abs() < 3_000.0);
        install(0xDE41_0001, &Works::default());
        assert_eq!(galaxy.system_at(GalaxyCell::ORIGIN).unwrap(), before);
    }

    #[test]
    fn every_class_makes_a_valid_planet_and_old_universes_refuse() {
        let system = Galaxy::new(0xDE41_0003).system_at(GalaxyCell::ORIGIN).unwrap();
        for class in (1..=CLASSES.len() as u8).filter(|c| super::super::formation_v8::landable(*c)) {
            let mut order = WorldOrder { class, ..Default::default() };
            let (lo, hi) = order.celsius_range();
            order.celsius = (lo + hi) / 2.0;
            let world = order.make(&system, GalaxyCell::ORIGIN).unwrap();
            assert_eq!(world.planet().class().id, class);
        }
        let old = Galaxy::with_version(5, 7).system_at(GalaxyCell::ORIGIN).unwrap();
        assert!(order().make(&old, GalaxyCell::ORIGIN).is_err());
        assert!(WorldOrder { name: "  ".into(), ..order() }.make(&system, GalaxyCell::ORIGIN).is_err());
    }

    #[test]
    fn a_made_animal_keeps_its_marks_and_is_found_by_niche() {
        let planet = 0xA385_0300_0000_1234;
        let kind = beast(5, "Alces", planet);
        assert!(kind.valid());
        assert_eq!(crate::universe::animal_genome::compose(&wildlife::find("Alces").unwrap().taxon, kind.id).pattern as u8, 2);
        install(0xDE41_0004, &Works { worlds: vec![], beasts: vec![kind.clone()] });
        let biome = Biome::from_surface_id(161).unwrap();
        let s = species::fauna(planet, biome, FIRST_NICHE + 5);
        assert_eq!((s.name.as_str(), s.size_m, s.bioluminescent, s.biome_id), ("Ventania", 3.0, true, 161));
        assert_eq!(niche_of(planet, kind.id), Some(FIRST_NICHE + 5));
        assert_eq!(crate::mothership_store::niche_of(planet, &s), Some(FIRST_NICHE + 5));
        assert_eq!(crate::lineage::kind_of(planet, &s), s);
        // Nature's own are as they were.
        let natural = species::fauna(planet, biome, 3);
        install(0xDE41_0004, &Works::default());
        assert_eq!(natural, species::fauna(planet, biome, 3));
        for bad in [Beast { size_m: f64::NAN, ..kind.clone() }, Beast { genus: "Draco".into(), ..kind.clone() }, Beast { slot: 200, ..kind.clone() }, Beast { celsius: [9.0, 1.0], ..kind }] {
            assert!(!bad.valid());
        }
    }

    #[test]
    fn swimmers_keep_to_the_water_and_plenty_is_a_share() {
        let list = [beast(0, "Alces", 1), Beast { plenty: 0.25, ..beast(1, "Mola", 1) }];
        assert!((0..500).all(|s| settler(&list, false, s).is_some_and(|b| b.genus == "Alces")));
        let wet = (0..4000).filter(|s| settler(&list, true, *s).is_some_and(|b| b.genus == "Mola")).count();
        assert!((800..1200).contains(&wet), "{wet}");
    }
}

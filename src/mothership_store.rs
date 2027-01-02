//! Persistência da Nave Mãe entre sessões.
//!
//! O casco não passa pelo `DeltaStore` do planeta (ele é uma grade própria,
//! livre no espaço). Guardamos o estado completo da grade de células
//! (incluindo células AIR — remoções do casco são rastreáveis), o setor
//! estelar atual e a órbita, num RON único e pequeno reescrito atomicamente
//! a cada edição de casco/salto.
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

use crate::game::Game;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedCell {
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub id: u16,
    pub orientation: u8,
    pub state_data: u8,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct MothershipSave {
    /// Missing in historical saves: retain their original system and terrain.
    #[serde(default)]
    pub generation_version: u8,
    #[serde(default)]
    pub master_seed: Option<u64>,
    #[serde(default)]
    pub active_planet: usize,
    #[serde(default)]
    pub environment_time_s: f64,
    #[serde(default)]
    pub landing_site: Option<[f64; 3]>,
    #[serde(default)]
    pub bed_spawn: Option<(u64, [f64; 3])>,
    #[serde(default)]
    pub waypoints: Vec<(u64, [f64; 3])>,
    #[serde(default)]
    pub mark_notes: Vec<crate::game::waypoints::MarkNote>,
    /// Backpack lost in the last death: planet, place, world clock then.
    #[serde(default)]
    pub lost_pack: Option<(u64, [f64; 3], f64)>,
    #[serde(default)]
    pub suit: Vec<u16>,
    #[serde(default)]
    pub harvested: Vec<u64>,
    #[serde(default)]
    pub stations: Vec<crate::stations::SavedStation>,
    #[serde(default = "default_full_vital")]
    pub hunger: f64,
    #[serde(default)]
    pub progress: crate::progression::Progress,
    /// Mothership depot (absent in saves from before Beta 0.02).
    #[serde(default)]
    pub depot: crate::depot::Depot,
    /// Planets and species made by the player, and whether they still may.
    #[serde(default)]
    pub works: crate::universe::demiurge::Works,
    #[serde(default)]
    pub demiurge: bool,
    /// Zero-point core, coolant and alignment (absent in old saves).
    #[serde(default)]
    pub ship_systems: crate::game::ship::ShipSystems,
    #[serde(default)]
    pub drone: crate::game::drone::Drone,
    #[serde(default)]
    pub crops: Vec<(u64, [i64; 3], [u8; 3], f64)>,
    /// Hives and mushroom beds with their fill timers.
    #[serde(default)]
    pub producers: Vec<(u64, [i64; 3], [u8; 3], f64)>,
    #[serde(default)]
    pub livestock: Vec<SavedTame>,
    #[serde(default)]
    pub creative: bool,
    #[serde(default)]
    pub survival_inventory: Option<Vec<crate::inventory::Stack>>,
    #[serde(default)]
    pub location: Option<SavedLocation>,
    pub sector: [i64; 3],
    pub orbit: Option<usize>,
    /// Complete grid state at save time (all cells known; air included).
    pub cells: Vec<SavedCell>,
    /// Carried crew state: hotbar stacks, selected slot, and vitals.
    #[serde(default)]
    pub inventory: Vec<SavedStack>,
    #[serde(default)]
    pub selected: usize,
    #[serde(default = "default_full_vital")]
    pub health: f64,
    #[serde(default = "default_full_vital")]
    pub stamina: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedLocation {
    pub astronaut: [f64; 3],
    pub ship: [f64; 3],
    pub velocity: [f64; 3],
    pub hull_anchor: [f64; 3],
    pub hull_frame: [[f64; 3]; 3],
    pub mode: u8,
    pub first_person: bool,
    pub yaw: f64,
    pub pitch: f64,
    pub transfer: Option<crate::travel::Transfer>,
}

/// Species are regenerated from planet, biome and niche.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedTame {
    pub planet: u64,
    pub id: u64,
    pub biome: u16,
    pub niche: u8,
    pub home: [f64; 3],
    pub position: [f64; 3],
    pub phase: f64,
    pub fed: bool,
    pub cooldown: f64,
    pub product_in: f64,
    #[serde(default = "default_adult_growth")]
    pub growth: f32,
    /// None in saves older than the genes: worked out from the id.
    #[serde(default)]
    pub line: Option<crate::lineage::Line>,
}

impl SavedTame {
    pub fn of(t: &crate::simulation::livestock::Tame) -> Option<Self> {
        let s = &t.animal.spawn;
        Some(Self {
            planet: t.planet,
            id: s.id,
            biome: s.species.biome_id,
            niche: niche_of(t.planet, &s.species)?,
            home: s.home.to_array(),
            position: t.animal.position.to_array(),
            phase: s.phase,
            fed: t.fed,
            cooldown: t.cooldown,
            product_in: t.product_in,
            growth: t.growth,
            line: Some(t.line),
        })
    }

    pub fn back(&self) -> Option<crate::simulation::livestock::Tame> {
        use crate::simulation::{
            biosphere::{Animal, Spawn},
            livestock::Tame,
        };
        let biome = crate::universe::biome::Biome::from_surface_id(self.biome)?;
        let spawn = Spawn {
            id: self.id,
            home: glam::DVec3::from_array(self.home),
            species: crate::universe::species::fauna(self.planet, biome, self.niche),
            phase: self.phase,
            // Only land animals can be tamed and stored.
            water: None,
        };
        let position = glam::DVec3::from_array(self.position);
        let mut tame = Tame::new(self.planet, Animal { position, heading: 0.0, active: true, motion: Default::default(), spawn });
        tame.fed = self.fed;
        tame.cooldown = self.cooldown;
        tame.product_in = self.product_in;
        tame.growth = if self.growth.is_finite() { self.growth.clamp(0.5, 1.0) } else { 1.0 };
        Some(tame.with_line(self.line.unwrap_or_else(|| crate::lineage::Line::wild(self.id))))
    }
}

/// Which of a biome's species this is.
pub fn niche_of(planet: u64, species: &crate::universe::species::FaunaSpecies) -> Option<u8> {
    if let Some(made) = crate::universe::demiurge::niche_of(planet, species.id) {
        return Some(made);
    }
    let biome = crate::universe::biome::Biome::from_surface_id(species.biome_id)?;
    (0..crate::universe::wildlife::land_niches(planet)).find(|n| crate::universe::species::fauna(planet, biome, *n).id == species.id)
}

fn default_adult_growth() -> f32 {
    1.0
}

fn default_full_vital() -> f64 {
    100.0
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedStack {
    pub id: u16,
    pub count: u16,
    #[serde(default)]
    pub wear: u16,
}

fn save_path(dir: &Path) -> PathBuf {
    dir.join("mothership.ron")
}

#[cfg(test)]
pub fn save(game: &Game, save_dir: &Path) -> io::Result<()> {
    let Some(save) = snapshot(game) else {
        return Ok(());
    };
    write_snapshot(&save, save_dir)
}

pub fn snapshot(game: &Game) -> Option<MothershipSave> {
    let grid = game.mothership.as_ref()?;
    let save = MothershipSave {
        generation_version: game.navigation.active_system().generation_version,
        master_seed: Some(game.navigation.galaxy_seed()),
        active_planet: game.active_planet,
        environment_time_s: game.environment.time_s,
        landing_site: game.landing_site,
        bed_spawn: game.bed_spawn,
        waypoints: game.waypoints.clone(),
        mark_notes: game.mark_notes.clone(),
        lost_pack: game.death_site.map(|(p, at, t)| (p, at.to_array(), t)),
        suit: game.inventory.suit.to_vec(),
        harvested: game.harvested.iter().copied().collect(),
        stations: game
            .stations
            .map
            .iter()
            .map(
                |((planet, pos, xyz), station)| crate::stations::SavedStation {
                    planet: *planet,
                    pos: [pos.x, pos.y, pos.z],
                    xyz: *xyz,
                    station: station.clone(),
                },
            )
            .collect(),
        hunger: game.hunger,
        progress: game.progress.clone(),
        depot: game.depot.clone(),
        works: game.navigation.works().clone(),
        demiurge: game.demiurge.on,
        ship_systems: game.ship_systems.clone(),
        drone: game.drone.clone(),
        crops: game
            .crops
            .iter()
            .map(|((planet, pos, xyz), age)| (*planet, [pos.x, pos.y, pos.z], *xyz, *age))
            .collect(),
        producers: game
            .producers
            .iter()
            .map(|((planet, pos, xyz), t)| (*planet, [pos.x, pos.y, pos.z], *xyz, *t))
            .collect(),
        livestock: game
            .livestock
            .iter()
            .filter_map(SavedTame::of)
            .collect(),
        creative: game.inventory.creative,
        survival_inventory: game.inventory.survival_slots.clone(),
        location: Some(SavedLocation {
            astronaut: game.astronaut.to_array(),
            ship: game.ship.to_array(),
            velocity: game.ship_velocity.to_array(),
            hull_anchor: grid.anchor.to_array(),
            hull_frame: [
                grid.frame.0.to_array(),
                grid.frame.1.to_array(),
                grid.frame.2.to_array(),
            ],
            mode: match game.mode {
                crate::game::Mode::Foot => 0,
                crate::game::Mode::Ship => 1,
                crate::game::Mode::Mothership => 2,
            },
            first_person: game.first_person,
            yaw: game.yaw,
            pitch: game.pitch,
            transfer: game.transfer.clone(),
        }),
        sector: {
            let s = game.navigation.sector();
            [s.x, s.y, s.z]
        },
        orbit: game.navigation.orbit(),
        cells: grid
            .cells
            .iter()
            .map(|(cell, voxel)| SavedCell {
                x: cell[0],
                y: cell[1],
                z: cell[2],
                id: voxel.id,
                orientation: voxel.orientation,
                state_data: voxel.state_data,
            })
            .collect(),
        inventory: game
            .inventory
            .slots
            .iter()
            .map(|stack| SavedStack {
                id: stack.id,
                count: stack.count,
                wear: stack.wear,
            })
            .collect(),
        selected: game.inventory.selected,
        health: game.health,
        stamina: game.stamina,
    };
    Some(save)
}

pub fn write_snapshot(save: &MothershipSave, save_dir: &Path) -> io::Result<()> {
    crate::core::save_file::write(&save_path(save_dir), save)
}

/// Restore the carried crew state (hotbar, vitals) from a save. Fresh
/// games keep their default hotbar when the save was written before crew
/// persistence existed (empty `inventory` list).
pub fn apply_carried(game: &mut Game, save: &MothershipSave) {
    game.harvested = save.harvested.iter().copied().collect();
    game.stations.map = save
        .stations
        .iter()
        .map(|s| {
            let pos = crate::voxel::chunk::ChunkPos::new(s.pos[0], s.pos[1], s.pos[2]);
            ((s.planet, pos, s.xyz), s.station.clone())
        })
        .collect();
    game.progress = save.progress.clone();
    game.progress.gear = std::mem::take(&mut game.progress.gear).sanitized();
    game.progress.memory.scenes.retain(crate::scouting::Scene::valid);
    game.progress.memory.cores.retain(crate::strata::Core::valid);
    game.progress.memory.cores.truncate(crate::strata::MAX_CORES);
    game.progress.memory.feral.retain(crate::game::feral::Study::valid);
    game.progress.memory.feral.truncate(crate::game::feral::MAX_STUDIES);
    game.progress.memory.groves.retain(crate::memorial::Grove::valid);
    game.progress.memory.groves.truncate(crate::memorial::MAX_GROVES);
    game.progress.memory.reserves.retain(crate::reserve::Reserve::valid);
    game.progress.memory.reserves.truncate(crate::reserve::MAX_RESERVES);
    game.progress.memory.digs.retain(crate::fieldwork::Dig::valid);
    game.progress.memory.digs.truncate(crate::fieldwork::MAX_DIGS);
    game.progress.memory.dossiers.retain(crate::fieldlab::Dossier::valid);
    game.progress.memory.dossiers.truncate(crate::fieldlab::MAX_DOSSIERS);
    game.progress.memory.crusts.retain(|c| c.year.is_finite());
    game.progress.memory.crusts.truncate(crate::game::petrify::MAX_CRUSTS);
    game.progress.memory.arks.retain(crate::game::hulk::Ark::valid);
    game.progress.memory.arks.truncate(crate::game::hulk::MAX_ARKS);
    game.progress.memory.ark_rooms.retain(|r| r.grow.is_finite() && r.dry.is_finite());
    game.progress.memory.ark_rooms.truncate(crate::game::hulk::MAX_ROOMS);
    game.progress.memory.grips.retain(crate::game::strangler::Grip::valid);
    game.progress.memory.grips.truncate(crate::game::strangler::MAX_GRIPS);
    game.progress.memory.taken.retain(|c| c.year.is_finite());
    game.progress.memory.taken.truncate(crate::game::strangler::MAX_TAKEN);
    game.progress.memory.surveys.retain(crate::game::lodestone::Survey::valid);
    game.progress.memory.surveys.truncate(crate::game::lodestone::MAX_SURVEYS);
    game.progress.memory.annals.retain(crate::game::tell::Annal::valid);
    game.progress.memory.annals.truncate(crate::game::tell::MAX_ANNALS);
    game.progress.memory.atlas.retain(crate::game::atlas::Place::valid);
    game.progress.memory.atlas.truncate(crate::game::atlas::MAX_PLACES);
    game.progress.vesper_modules.retain(|id| crate::game::scouting::Module::of(*id).is_some());
    game.progress.vesper_modules.truncate(crate::game::scouting::MODULE_SLOTS);
    game.depot = save.depot.clone();
    game.ship_systems = save.ship_systems.clone();
    game.ship_systems.garden.sanitize();
    game.ship_systems.line.sanitize();
    game.ship_systems.craft.sanitize();
    game.ship_systems.refit &= crate::ship_modules::ALL;
    for guard in &mut game.progress.guards {
        if !guard.1.is_finite() {
            *guard = (0, 0.0);
        }
    }
    if let Some(crate::game::workshop::Project::Module(m)) = game.progress.project {
        if usize::from(m) >= crate::ship_modules::MODULES.len() {
            game.progress.project = None;
        }
    }
    game.drone = save.drone.clone().sanitized();
    game.crops = save
        .crops
        .iter()
        .map(|(planet, p, xyz, age)| {
            let pos = crate::voxel::chunk::ChunkPos::new(p[0], p[1], p[2]);
            ((*planet, pos, *xyz), *age)
        })
        .collect();
    game.producers = save
        .producers
        .iter()
        .map(|(planet, p, xyz, t)| ((*planet, crate::voxel::chunk::ChunkPos::new(p[0], p[1], p[2]), *xyz), *t))
        .collect();
    game.livestock = save
        .livestock
        .iter()
        .filter_map(SavedTame::back)
        .collect();
    game.hunger = if save.hunger.is_finite() {
        save.hunger.clamp(0.0, 100.0)
    } else {
        100.0
    };
    game.inventory.suit = [0; crate::equipment::SUIT_SLOTS];
    for (slot, id) in save.suit.iter().copied().enumerate() {
        if crate::equipment::slot_of(id) == Some(slot) {
            game.inventory.suit[slot] = id;
        }
    }
    game.inventory.capacity_kg =
        48.0 + if game.inventory.suit[2] != 0 {
            crate::equipment::LEGS_CAPACITY_KG
        } else {
            0.0
        } + save.progress.cargo_bonus_kg()
            + game.drone.cargo_kg();
    game.landing_site = save.landing_site.and_then(|p| {
        let d = glam::DVec3::from_array(p);
        if d.is_finite() {
            d.try_normalize().map(|n| n.to_array())
        } else {
            None
        }
    });
    game.waypoints = save.waypoints.clone();
    game.mark_notes = save.mark_notes.clone();
    game.death_site = save.lost_pack.filter(|(_, at, t)| t.is_finite() && at.iter().all(|v| v.is_finite())).map(|(p, at, t)| (p, glam::DVec3::from_array(at), t));
    game.tidy_marks();
    game.bed_spawn = save.bed_spawn.filter(|(_, p)| {
        p.iter().all(|v| v.is_finite()) && glam::DVec3::from_array(*p).length_squared() > 1.0
    });
    if save.environment_time_s.is_finite() && save.environment_time_s >= 0.0 {
        game.environment.time_s = save.environment_time_s;
        game.environment.daylight = game
            .environment
            .daylight_at(game.astronaut.to_array());
    }
    if !save.inventory.is_empty() {
        let mut slots = [crate::inventory::Stack::default(); crate::inventory::SLOT_COUNT];
        for (index, stack) in save
            .inventory
            .iter()
            .take(crate::inventory::SLOT_COUNT)
            .enumerate()
        {
            slots[index] = crate::inventory::Stack {
                id: stack.id,
                count: stack.count,
                wear: stack.wear,
            };
        }
        game.inventory.slots = slots;
        game.inventory.selected = save.selected.min(8);
    }
    // A snapshot taken at death would otherwise boot a dead astronaut.
    game.health = if save.health > 0.0 {
        save.health.min(100.0)
    } else {
        100.0
    };
    game.stamina = save.stamina.clamp(0.0, 100.0);
    game.inventory.creative = save.creative;
    game.creative_flying = save.creative;
    game.demiurge.on = save.demiurge && save.creative;
    game.inventory.survival_slots = save.survival_inventory.clone();
    game.active_planet = if save.location.is_none() {
        save.orbit.unwrap_or(save.active_planet)
    } else {
        save.active_planet
    }
    .min(game.navigation.planets().len().saturating_sub(1));
}

pub fn apply_location(game: &mut Game, save: &MothershipSave) {
    use glam::DVec3;
    let Some(p) = &save.location else {
        if save.orbit.is_some() {
            game.park_in_orbit();
        } else {
            game.ensure_mothership_orbit();
        }
        return;
    };
    let valid = |v: [f64; 3]| {
        v.iter().all(|c| c.is_finite())
            && DVec3::from_array(v).length() > game.planet.radius_m * 0.5
    };
    if !valid(p.astronaut) || !valid(p.ship) || !valid(p.hull_anchor) {
        game.ensure_mothership_orbit();
        return;
    }
    game.astronaut = DVec3::from_array(p.astronaut);
    game.ship = DVec3::from_array(p.ship);
    // Parked, it points the way it was left.
    let way = DVec3::from_array(game.progress.ship_way);
    if way != DVec3::ZERO {
        let (east, north) = crate::game::surface_axes(game.ship.normalize_or(DVec3::Y));
        game.cabin.heading = [way.dot(east).atan2(way.dot(north)), 0.0, 0.0];
    }
    game.ship_velocity = DVec3::from_array(p.velocity);
    if let Some(grid) = &mut game.mothership {
        grid.anchor = DVec3::from_array(p.hull_anchor);
        grid.frame = (
            DVec3::from_array(p.hull_frame[0]),
            DVec3::from_array(p.hull_frame[1]),
            DVec3::from_array(p.hull_frame[2]),
        );
    }
    game.mode = match p.mode {
        1 => crate::game::Mode::Ship,
        2 => crate::game::Mode::Mothership,
        _ => crate::game::Mode::Foot,
    };
    game.first_person = p.first_person;
    game.yaw = p.yaw;
    game.pitch = p.pitch;
    game.transfer = p.transfer.clone();
    game.orbit_view = false;
    game.ensure_mothership_orbit();
}

pub fn load(dir: &Path) -> io::Result<Option<MothershipSave>> {
    match crate::core::save_file::read(&save_path(dir)) {
        Ok(save) => Ok(Some(save)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::Game, universe::planet::Planet};
    #[test]
    fn old_saves_load_and_new_saves_keep_creative_backpack_and_location() {
        let old: MothershipSave =
            ron::from_str("(sector: (0,0,0), orbit: None, cells: [])").unwrap();
        assert_eq!(old.master_seed, None);
        let nav = crate::navigation::MothershipNavigationController::new(12345);
        let mut game = Game::new(nav.planets()[0].clone(), 12345);
        crate::rendering::window::dock_mothership(&mut game);
        game.inventory.slots[35] = crate::inventory::Stack {
            id: 159,
            count: 7,
            wear: 0,
        };
        game.inventory.set_creative(true);
        game.inventory.equip_creative(140);
        let save = snapshot(&game).unwrap();
        let encoded = ron::to_string(&save).unwrap();
        let decoded: MothershipSave = ron::from_str(&encoded).unwrap();
        assert_eq!(decoded.master_seed, Some(12345));
        let mut restored = Game::new(game.planet.clone(), 12345);
        crate::rendering::window::dock_mothership(&mut restored);
        apply_carried(&mut restored, &decoded);
        apply_location(&mut restored, &decoded);
        assert!(restored.inventory.creative);
        assert_eq!(restored.inventory.slots[0].id, 140);
        assert_eq!(restored.astronaut, game.astronaut);
        restored.inventory.set_creative(false);
        assert_eq!(restored.inventory.slots[35].count, 7);
        assert_eq!(restored.inventory.slots[0].id, 2);
    }

    #[test]
    fn mothership_ron_roundtrip_preserves_grid_and_nav() {
        let unique = format!(
            "aether_mothership_test_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).unwrap();

        let mut game = Game::new(Planet::generate(12, 0), 42);
        crate::rendering::window::dock_mothership(&mut game);
        game.mothership
            .as_mut()
            .unwrap()
            .set_cell([0, 0, 0], crate::voxel::block::Voxel::STEEL);
        game.inventory.slots[0].count = 3;
        game.inventory.selected = 2;
        game.health = 63.5;
        game.stamina = 41.25;
        save(&game, &dir).unwrap();

        let reloaded = load(&dir).unwrap().expect("save file exists");
        assert_eq!(reloaded.sector, [0, 0, 0]);
        assert_eq!(reloaded.orbit, None);
        assert_eq!(reloaded.health, 63.5);
        assert_eq!(reloaded.stamina, 41.25);
        assert_eq!(reloaded.selected, 2);
        assert_eq!(reloaded.inventory.len(), crate::inventory::SLOT_COUNT);
        assert_eq!(reloaded.inventory[0].count, 3);
        assert_eq!(
            reloaded.cells.len(),
            game.mothership.as_ref().unwrap().cells.len()
        );
        assert!(reloaded.cells.iter().any(|cell| {
            cell.x == 0
                && cell.y == 0
                && cell.z == 0
                && cell.id == crate::voxel::block::Voxel::STEEL.id
        }));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn carried_state_applies_hotbar_and_vitals() {
        let save = MothershipSave {
            works: Default::default(),
            demiurge: false,
            generation_version: 0,
            environment_time_s: 0.0,
            landing_site: None,
            bed_spawn: Some((12, [100.0, 0.0, 0.0])),
            waypoints: Vec::new(),
            mark_notes: Vec::new(),
            lost_pack: None,
            suit: Vec::new(),
            harvested: Vec::new(),
            stations: Vec::new(),
            hunger: 100.0,
            progress: Default::default(),
            depot: Default::default(),
            ship_systems: Default::default(),
            drone: Default::default(),
            crops: Vec::new(),
            producers: Vec::new(),
            livestock: Vec::new(),
            master_seed: None,
            active_planet: 0,
            creative: false,
            survival_inventory: None,
            location: None,
            sector: [0, 0, 0],
            orbit: None,
            cells: Vec::new(),
            inventory: (0..9)
                .map(|index| SavedStack {
                    id: 12 + index as u16,
                    count: index as u16 + 1,
                    wear: 0,
                })
                .collect(),
            selected: 7,
            health: 12.5,
            stamina: 34.25,
        };
        let mut game = Game::new(Planet::generate(12, 0), 42);
        apply_carried(&mut game, &save);
        assert_eq!(game.inventory.selected, 7);
        assert_eq!(game.health, 12.5);
        assert_eq!(game.stamina, 34.25);
        assert_eq!(game.bed_spawn, Some((12, [100.0, 0.0, 0.0])));
        assert_eq!(
            game.inventory.slots.iter().map(|s| s.count).sum::<u16>(),
            45
        );
        // Empty carried inventory keeps the fresh hotbar (older saves).
        let empty = MothershipSave {
            works: Default::default(),
            demiurge: false,
            generation_version: 0,
            environment_time_s: 0.0,
            landing_site: None,
            bed_spawn: None,
            waypoints: Vec::new(),
            mark_notes: Vec::new(),
            lost_pack: None,
            suit: Vec::new(),
            harvested: Vec::new(),
            stations: Vec::new(),
            hunger: 100.0,
            progress: Default::default(),
            depot: Default::default(),
            ship_systems: Default::default(),
            drone: Default::default(),
            crops: Vec::new(),
            producers: Vec::new(),
            livestock: Vec::new(),
            master_seed: None,
            active_planet: 0,
            creative: false,
            survival_inventory: None,
            location: None,
            sector: [0, 0, 0],
            orbit: None,
            cells: Vec::new(),
            inventory: Vec::new(),
            selected: 0,
            health: 80.0,
            stamina: 90.0,
        };
        let mut fresh_game = Game::new(Planet::generate(12, 0), 42);
        apply_carried(&mut fresh_game, &empty);
        assert_eq!(fresh_game.inventory.selected, 0);
        assert_eq!(fresh_game.health, 80.0);
        assert_eq!(fresh_game.stamina, 90.0);
    }

    #[test]
    fn load_returns_none_without_a_file() {
        let unique = format!(
            "aether_mothership_missing_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(load(&dir).unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

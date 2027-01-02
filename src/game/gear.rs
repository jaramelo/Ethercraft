//! What the items of the Compendium do in the astronaut's hands: raw finds,
//! worn pieces, consumables, weapons, readings, robots, vehicles and ship
//! parts. The numbers live in `compendium`; placed devices in `game::base`.
use super::*;
use crate::{
    compendium::{self as comp, Dose, Effect, Slot, Stats, Terrain, K},
    core::seed::mix64,
    equipment::{COLD, HEAT, HAZARDS, PRESSURE, RADIATION, TOXIC},
    inventory::{Stack, PACK_SLOTS},
    universe::{props::PropKind, species::BodyPlan},
    voxel::block::Voxel,
};

/// Six single slots, then the module sockets.
pub const WORN: usize = 10;
pub const MODULES_AT: usize = 6;
pub const SSTO_MASS: f64 = 36.0;
pub const LAZARO_MASS: f64 = 60.0;
const MAX_BOTS: usize = 3;
const SCAN_COOLDOWN_S: f64 = 3.0;
const RAW_ROUND_S: f64 = 15.0;

/// A robot at work; the item stays with its owner.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bot {
    pub item: u16,
    pub left: f64,
    #[serde(default)]
    pub clock: f64,
}

/// Saved with the progress.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Gear {
    pub worn: [u16; WORN],
    /// Item whose effect is running, and the seconds left.
    pub buffs: Vec<(u16, f64)>,
    pub bots: Vec<Bot>,
    /// Parts fitted on both ships.
    pub ship: Vec<u16>,
    pub bases: Vec<super::base::Base>,
    /// Samples already read.
    pub studied: Vec<u16>,
    /// What hurt the astronaut before the last fall, line by line.
    pub report: Vec<String>,
    /// Names given to waypoints: planet, place, text.
    pub marks: Vec<(u64, [f64; 3], String)>,
    /// What waypoints are about, an index in `MARK_KINDS`; 0 is not kept.
    pub mark_kinds: Vec<(u64, [f64; 3], u8)>,
    /// Wild giants already brought down.
    pub slain: Vec<u64>,
}

/// Name, symbol and colour of each kind of waypoint.
pub const MARK_KINDS: [(&str, &str, [u8; 3]); 7] = [
    ("Livre", "●", [120, 200, 255]),
    ("Recurso", "◆", [255, 200, 90]),
    ("Perigo", "▲", [255, 110, 100]),
    ("Abrigo", "■", [150, 230, 150]),
    ("Ruína", "✚", [200, 170, 255]),
    ("Fauna", "♣", [120, 220, 170]),
    ("Voltar depois", "★", [255, 240, 150]),
];

impl Gear {
    /// Drops what this version of the game does not know.
    pub fn sanitized(mut self) -> Self {
        for (i, id) in self.worn.iter_mut().enumerate() {
            if !wear(*id).is_some_and(|(slot, _)| if i >= MODULES_AT { slot == Slot::Module } else { slot as usize == i }) {
                *id = 0;
            }
        }
        self.buffs.retain(|(id, left)| comp::get(*id).is_some() && left.is_finite());
        self.bots.retain(|b| bot(b.item).is_some() && b.left.is_finite());
        self.bots.truncate(MAX_BOTS);
        self.ship.retain(|id| part(*id).is_some());
        self.bases.iter_mut().for_each(super::base::Base::sanitize);
        self
    }
}

/// What a wound came from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wound {
    Enemy(crate::simulation::enemies::EnemyKind),
    Bite,
    Blow,
    Fall,
    Hazard(usize),
    /// Everything the suit failed to keep out.
    Air,
}

const REPORT_S: f64 = 30.0;

/// Worked out while playing, never saved.
#[derive(Default)]
pub struct Kit {
    /// Wounds of the last half minute: when, from what and how much.
    wounds: Vec<(f64, Wound, f64)>,
    /// Everything worn, carried, drunk, ridden and given by a near base.
    pub stats: Stats,
    pub ship: Stats,
    pub aura: Stats,
    pub riding: Option<u16>,
    cargo: f64,
    cooldown: f64,
    pending: Option<(&'static str, f64)>,
    xp: Option<u32>,
    /// Animals put to sleep or netted: seconds left and where they lie.
    still: std::collections::HashMap<u64, (f64, DVec3)>,
    sampled: std::collections::HashSet<u64>,
    clock: f64,
    dew: f64,
    landed: Option<(u64, [i64; 3])>,
    pub(super) base: super::base::Network,
}

fn wear(id: u16) -> Option<(Slot, &'static Stats)> {
    comp::get(id)?.effects.iter().find_map(|e| if let Effect::Wear(slot, stats) = e { Some((*slot, stats)) } else { None })
}

pub fn is_worn(id: u16) -> bool {
    wear(id).is_some()
}

fn bot(id: u16) -> Option<(&'static str, f64, f64)> {
    comp::get(id)?.effects.iter().find_map(|e| if let Effect::Bot { task, seconds, cost } = e { Some((*task, *seconds, *cost)) } else { None })
}

pub fn ride(id: u16) -> Option<(Terrain, f64, f64, &'static Stats)> {
    comp::get(id)?.effects.iter().find_map(|e| if let Effect::Ride { on, pace, drain, stats } = e { Some((*on, *pace, *drain, stats)) } else { None })
}

/// `(aboard the SSTO, mass, place, stats)` of a ship part.
pub fn part(id: u16) -> Option<(bool, f64, &'static str, &'static Stats)> {
    comp::get(id)?.effects.iter().find_map(|e| if let Effect::Ship { ssto, mass, place, stats } = e { Some((*ssto, *mass, *place, stats)) } else { None })
}

fn carried(id: u16) -> Option<&'static Stats> {
    comp::get(id)?.effects.iter().find_map(|e| match e {
        Effect::Carry(stats) => Some(stats),
        _ => None,
    })
}

/// Natural groups of a block of the world (see `compendium::natural`).
pub(super) fn ground_groups(game: &Game, id: u16, at: DVec3) -> Vec<&'static str> {
    use crate::universe::biome::{Biome, BiomeClass as C};
    let mut out = Vec::new();
    let surface = game.generator.surface_radius(to_core(at), game.planet.radius_m);
    let depth = surface - at.length();
    let class = game.generator.biome_at(to_core(at)).class();
    let voxel = Voxel { id, orientation: 0, state_data: 0 };
    match id {
        crate::universe::vegetation::BARK | crate::universe::vegetation::FOLIAGE => return vec!["tree"],
        11 | 294..=299 => out.push("cry"),
        _ if voxel.is_ore() => out.push("vein"),
        1 | 24 | 25 | 278 | 288..=291 => out.push("ign"),
        279..=281 | 285 => out.push("meta"),
        12 | 26 | 282..=284 | 286 | 287 | 292 | 293 => out.push("sed"),
        10 | 23 => out.push("ice"),
        27 => out.push("rad"),
        22 => out.push("met"),
        5 => out.push("dust"),
        28 => out.push("soil"),
        _ if crate::simulation::turf::is_grass(id) || crate::simulation::turf::is_soil(id) => out.push("soil"),
        _ => match Biome::from_surface_id(id).map(|b| b.class()) {
            Some(C::MetallicWorld) => out.push("met"),
            Some(C::OceanIceWorld | C::CryoVolatileWorld) => out.push("ice"),
            Some(C::VolcanicWorld) => out.push("hot"),
            Some(C::RadiationWorld) => out.push("rad"),
            Some(C::ExoticBiosphere | C::TidalLockedWorld | C::DenseAtmosphereWorld) => out.push("soil"),
            Some(_) => out.push("sed"),
            None => return out,
        },
    }
    if class == C::VolcanicWorld && out[0] == "ign" {
        out.push("hot");
    }
    if class == C::RadiationWorld && matches!(out[0], "ign" | "meta") {
        out.push("rad");
    }
    if class == C::MetallicWorld && out[0] == "ign" {
        out.push("met");
    }
    if game.environment.airless && depth < 6.0 {
        out.push("dust");
    }
    if depth > 25.0 {
        out.push("deep");
    }
    if out[0] == "sed" && depth > 8.0 {
        out.push("fossil");
    }
    if depth < 6.0 && game.generator.sea().is_some_and(|(_, level)| surface < game.planet.radius_m + level) {
        out.push("sea");
    }
    out
}

fn plant_groups(prop: &crate::universe::props::Prop) -> Vec<&'static str> {
    let mut out = match prop.kind {
        PropKind::Grass => vec!["grass"],
        PropKind::Fern | PropKind::Shrub => vec!["tuber"],
        PropKind::Flower => vec!["flower"],
        PropKind::Fungus => vec!["fungus"],
        PropKind::Reeds | PropKind::Kelp | PropKind::Seagrass | PropKind::Coral => vec!["weed"],
        PropKind::Crystal => vec!["cry"],
        _ => Vec::new(),
    };
    if prop.emissive > 0.0 && !out.is_empty() {
        out.push("glow");
    }
    out
}

fn animal_groups(species: &crate::universe::species::FaunaSpecies, water: bool) -> Vec<&'static str> {
    let mut out = match (species.taxon.phylum, species.taxon.class) {
        ("Arthropoda", _) if water => vec!["shell"],
        ("Arthropoda", _) => vec!["insect"],
        ("Mollusca", _) => vec!["shell", "worm"],
        ("Annelida" | "Cnidaria" | "Echinodermata" | "Nematoda", _) => vec!["worm"],
        (_, "Aves") => vec!["bird"],
        (_, "Mammalia") => vec!["mammal"],
        (_, "Reptilia" | "Amphibia") => vec!["reptile"],
        _ => match species.body {
            _ if water => vec!["fish"],
            BodyPlan::Crawler => vec!["insect"],
            BodyPlan::Glider => vec!["bird"],
            BodyPlan::Herptile => vec!["reptile"],
            BodyPlan::Swimmer => vec!["fish"],
            _ => vec!["mammal"],
        },
    };
    if species.size_m >= 1.5 {
        out.push("beast");
    }
    out
}

impl Game {
    // ---- raw finds --------------------------------------------------------

    /// What the groups give for this roll, bonuses included.
    fn finds(&self, groups: &[&str], roll: u64) -> Vec<u16> {
        let mut out = Vec::new();
        for group in groups {
            let bonus = 1.0 + self.kit.stats.get(comp::yield_key(group));
            for (id, odds) in comp::natural(group) {
                let r = mix64(roll ^ u64::from(id).wrapping_mul(0x9E37_79B9)) % 1_000_000;
                if (r as f64) < 1_000_000.0 / f64::from(odds) * bonus {
                    out.push(id);
                }
            }
        }
        out
    }

    pub(super) fn ground_finds(&self, groups: &[&str], roll: u64) -> Vec<u16> {
        self.finds(groups, roll)
    }

    pub(super) fn plant_finds(&mut self, prop: &crate::universe::props::Prop) {
        for id in self.finds(&plant_groups(prop), prop.id ^ self.world_clock() as u64) {
            self.drops.spawn(id, 1, prop.position, prop.position.normalize_or_zero() * 2.0);
        }
    }

    pub(super) fn animal_finds(&self, index: usize, roll: u64) -> Vec<u16> {
        let a = &self.biosphere.animals[index];
        self.finds(&animal_groups(&a.spawn.species, a.spawn.water.is_some()), a.spawn.id ^ roll)
    }

    /// What an animal gives without being hurt, once each.
    pub(super) fn sample_of(&mut self, index: usize) -> Option<Vec<u16>> {
        if !self.kit.sampled.insert(self.biosphere.animals[index].spawn.id) {
            return None;
        }
        self.progress.xp += 4;
        let mut found = (1..12).map(|roll| self.animal_finds(index, roll)).find(|f| !f.is_empty()).unwrap_or_default();
        found.truncate(2);
        Some(found)
    }

    fn sample_animal(&mut self, index: usize) -> bool {
        let at = self.biosphere.animals[index].position;
        let Some(found) = self.sample_of(index) else { return false };
        for item in found {
            self.drops.spawn(item, 1, at, at.normalize_or_zero() * 2.0);
        }
        true
    }

    /// One raw item of the land here.
    pub(super) fn local_raw(&self, at: DVec3, minerals: bool, salt: u64) -> Option<u16> {
        let mut groups: Vec<&str> = Vec::new();
        if minerals {
            for depth in [2.0, 12.0, 40.0] {
                let p = at - at.normalize_or_zero() * depth;
                groups.extend(ground_groups(self, self.generator.sample_voxel(to_core(p), self.planet.radius_m).id, p));
            }
            groups.push("vein");
        } else {
            groups.extend(["soil", "sed"]);
            if self.environment.living {
                groups.extend(["grass", "flower", "tree", "insect", "fungus"]);
            }
        }
        // The rarer it is in the ground, the rarer in the claw.
        let all: Vec<(u16, f64)> = groups.iter().flat_map(|g| comp::natural(g)).map(|(id, odds)| (id, 1.0 / f64::from(odds))).collect();
        let total: f64 = all.iter().map(|a| a.1).sum();
        let mut pick = (mix64(salt ^ self.planet.seed ^ self.environment.time_s.to_bits()) % 1_000_000) as f64 / 1_000_000.0 * total;
        all.iter().find(|(_, share)| { pick -= share; pick <= 0.0 }).or(all.last()).map(|a| a.0)
    }

    fn sea_raw(&self, salt: u64) -> Option<u16> {
        let all: Vec<u16> = ["sea", "weed", "fish", "shell"].iter().flat_map(|g| comp::natural(g)).map(|a| a.0).collect();
        all.get((mix64(salt ^ self.environment.time_s.to_bits()) % all.len().max(1) as u64) as usize).copied()
    }

    pub(super) fn gain(&mut self, id: u16) {
        if !self.inventory.add_block(id) {
            let up = self.astronaut.normalize_or_zero();
            self.drops.spawn(id, 1, self.astronaut, up);
        }
    }

    // ---- report -----------------------------------------------------------

    pub(super) fn note_wound(&mut self, from: Wound, damage: f64) {
        if damage <= 0.0 || self.inventory.creative {
            return;
        }
        let now = self.environment.time_s;
        let list = &mut self.kit.wounds;
        list.retain(|w| now - w.0 < REPORT_S);
        match list.iter_mut().find(|w| w.1 == from) {
            Some(w) => *w = (now, from, w.2 + damage),
            None => list.push((now, from, damage)),
        }
    }

    /// The last half minute, worst first, and what would have helped.
    pub(super) fn write_report(&mut self, cause: &str) {
        let mut wounds = std::mem::take(&mut self.kit.wounds);
        let now = self.environment.time_s;
        wounds.retain(|w| now - w.0 < REPORT_S);
        wounds.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut lines = vec![format!("Causa: {cause}.")];
        for (_, from, damage) in wounds.iter().take(4) {
            let (name, advice) = match from {
                Wound::Enemy(kind) => (crate::simulation::enemies::spec(*kind).name.to_owned(), "erga a guarda no aviso do golpe ou atordoe de longe"),
                Wound::Bite => ("mordidas de animais".into(), "não fique entre o animal e o ninho; afugente antes"),
                Wound::Blow => ("golpes".into(), "esquive de lado com a guarda"),
                Wound::Fall => ("queda".into(), "botas de amortecimento, asa ou gancho"),
                Wound::Hazard(h) => (HAZARDS[*h].to_owned(), "vista proteção contra isso antes de voltar"),
                Wound::Air => ("ambiente e falta de suprimentos".into(), "confira oxigênio, bateria e proteção do traje"),
            };
            lines.push(format!("{name}: {damage:.0} de dano nos últimos {REPORT_S:.0} s. Da próxima vez: {advice}."));
        }
        let gap = self.environment.hazard_gap();
        let short: Vec<&str> = (0..HAZARDS.len()).filter(|i| gap[*i] > 0).map(|i| HAZARDS[i]).collect();
        if !short.is_empty() {
            lines.push(format!("O traje não cobria: {}.", short.join(", ")));
        }
        let held = self.inventory.slots[self.inventory.selected];
        if held.count > 0 {
            lines.push(format!("Na mão: {}.", comp::item_name(held.id)));
        }
        self.progress.gear.report = lines;
    }

    // ---- named marks ------------------------------------------------------

    pub fn waypoint_name(&self, at: DVec3) -> Option<&str> {
        self.progress.gear.marks.iter().find(|m| m.0 == self.planet.seed && DVec3::from_array(m.1).distance(at) < 1.0).map(|m| m.2.as_str())
    }

    pub fn waypoint_kind(&self, at: DVec3) -> usize {
        let found = self.progress.gear.mark_kinds.iter().find(|m| m.0 == self.planet.seed && DVec3::from_array(m.1).distance(at) < 1.0);
        found.map_or(0, |m| usize::from(m.2)).min(MARK_KINDS.len() - 1)
    }

    pub fn set_waypoint_kind(&mut self, at: DVec3, kind: usize) {
        let (seed, kept) = (self.planet.seed, self.waypoints.clone());
        let kinds = &mut self.progress.gear.mark_kinds;
        kinds.retain(|m| kept.contains(&(m.0, m.1)) && !(m.0 == seed && DVec3::from_array(m.1).distance(at) < 1.0));
        if (1..MARK_KINDS.len()).contains(&kind) {
            kinds.push((seed, at.to_array(), kind as u8));
        }
    }

    /// Names a waypoint; an empty text takes the name away.
    pub fn name_waypoint(&mut self, at: DVec3, name: &str) {
        let (seed, name) = (self.planet.seed, name.trim_start().chars().take(24).collect::<String>());
        // Names of marks already gone go with them.
        let kept: Vec<(u64, [f64; 3])> = self.waypoints.clone();
        let marks = &mut self.progress.gear.marks;
        marks.retain(|m| kept.contains(&(m.0, m.1)) && !(m.0 == seed && DVec3::from_array(m.1).distance(at) < 1.0));
        if !name.is_empty() {
            marks.push((seed, at.to_array(), name));
        }
    }

    // ---- stats ------------------------------------------------------------

    fn gather_stats(&self) -> Stats {
        let gear = &self.progress.gear;
        let mut all = self.kit.aura;
        for id in gear.worn {
            if let Some((_, stats)) = wear(id) {
                all.add(stats, 1.0);
            }
        }
        let mut seen: Vec<u16> = Vec::new();
        for s in self.inventory.slots.iter().filter(|s| s.count > 0 && comp::in_range(s.id)) {
            if let Some(stats) = carried(s.id).filter(|_| !seen.contains(&s.id)) {
                seen.push(s.id);
                all.add(stats, 1.0);
            }
        }
        if let Some(Effect::Tool(_, stats)) = comp::get(self.inventory.slots[self.inventory.selected].id).and_then(|i| i.effects.iter().find(|e| matches!(e, Effect::Tool(..)))) {
            all.add(stats, 1.0);
        }
        for (id, _) in &gear.buffs {
            for e in comp::get(*id).into_iter().flat_map(|i| &i.effects) {
                if let Effect::Use(Dose::Buff(stats, _)) = e {
                    all.add(stats, 1.0);
                }
            }
        }
        if let Some((_, _, _, stats)) = self.kit.riding.and_then(ride) {
            all.add(stats, 1.0);
        }
        all
    }

    /// Share a bonus leaves of a cost, never less than a tenth.
    fn cut(&self, key: K) -> f64 {
        (1.0 - self.kit.stats.get(key)).clamp(0.1, 2.0)
    }

    pub(super) fn bonus(&self, key: K) -> f64 {
        (1.0 + self.kit.stats.get(key)).max(0.2)
    }

    pub(super) fn has(&self, key: K) -> bool {
        self.kit.stats.get(key) > 0.0
    }

    pub(super) fn gear_cut(&self, key: K) -> f64 {
        self.cut(key)
    }

    /// Adds the gear to what the suit does.
    pub(super) fn dress(&mut self) {
        let stats = self.kit.stats;
        let near = self.beside_ssto();
        let ship = self.kit.ship;
        let (o2, sta, dose) = (self.cut(K::Oxygen), self.cut(K::Stamina), self.cut(K::Dose));
        let suit = &mut self.environment.suit;
        suit.oxygen_use *= o2;
        suit.stamina_use *= sta;
        suit.radiation *= dose;
        suit.safe_fall_m_s += stats.get(K::Fall);
        for (hazard, key) in [(HEAT, K::Heat), (COLD, K::Cold), (PRESSURE, K::Pressure), (RADIATION, K::Radiation), (TOXIC, K::Toxic)] {
            let mut more = stats.get(key);
            if near && matches!(hazard, HEAT | COLD) {
                more += ship.get(K::ShipShield);
            }
            if near && hazard == RADIATION {
                more += ship.get(K::ShipRadiation);
            }
            suit.protection[hazard] = (f64::from(suit.protection[hazard]) + more).round().clamp(0.0, 5.0) as u8;
        }
    }

    pub(super) fn tick_gear(&mut self, dt: f64, chunks: Option<&ChunkStreamer>) {
        let dt = dt.max(0.0);
        if self.kit.riding.is_some_and(|id| self.mode != Mode::Foot || !self.inventory.creative && !self.inventory.carries(id)) {
            self.kit.riding = None;
        }
        self.kit.cooldown = (self.kit.cooldown - dt).max(0.0);
        self.kit.dew = (self.kit.dew - dt).max(0.0);
        for (_, left) in &mut self.progress.gear.buffs {
            *left -= dt;
        }
        self.progress.gear.buffs.retain(|b| b.1 > 0.0);
        self.kit.stats = self.gather_stats();
        let mut ship = Stats::default();
        for id in &self.progress.gear.ship {
            if let Some((_, _, _, stats)) = part(*id) {
                ship.add(stats, 1.0);
            }
        }
        self.kit.ship = ship;
        let trailer = if self.kit.riding.is_some() { self.kit.stats.get(K::Trailer) } else { 0.0 };
        let cargo = self.kit.stats.get(K::Cargo) + trailer;
        self.inventory.capacity_kg += cargo - std::mem::replace(&mut self.kit.cargo, cargo);
        // A share more of every experience earned since the last look.
        let xp = self.progress.xp;
        if let Some(before) = self.kit.xp {
            let share = self.kit.stats.get(K::Xp) + ship.get(K::Xp);
            let more = (f64::from(xp.saturating_sub(before)) * share).round() as u32;
            self.progress.xp += more;
        }
        self.kit.xp = Some(self.progress.xp);
        if !self.inventory.creative && self.health > 0.0 {
            let stats = self.kit.stats;
            self.health = (self.health + stats.get(K::Health).max(0.0) * dt).min(100.0);
            self.environment.battery = (self.environment.battery + stats.get(K::Battery) * dt).clamp(0.0, 100.0);
            if stats.get(K::Clean) > 0.0 {
                self.environment.dose_msv = (self.environment.dose_msv - 1.5 * dt).max(0.0);
            }
            // A sealed shelter fills the tank instead of only sparing it.
            let air = self.kit.aura.get(K::Oxygen);
            if air >= 0.3 {
                self.environment.oxygen = (self.environment.oxygen + air.min(2.0) * 2.0 * dt).min(100.0);
            }
        }
        self.tick_ride(dt);
        self.tick_ship_parts(dt);
        self.pull_drops(dt);
        self.keep_still(dt);
        self.tick_robots(dt);
        if let Some(chunks) = chunks.filter(|_| self.mode == Mode::Foot) {
            if let Some((what, range)) = self.kit.pending.take() {
                let lines = self.read(what, range, chunks);
                for line in lines {
                    self.chat.print(line);
                }
            }
        }
    }

    fn pull_drops(&mut self, dt: f64) {
        let reach = self.kit.stats.get(K::Magnet);
        if reach <= 0.0 || self.mode != Mode::Foot || self.drops.shared {
            return;
        }
        let me = self.astronaut;
        for d in &mut self.drops.items {
            let away = d.position.distance(me);
            if d.owner_drop <= 0.0 && d.age > 0.5 && away < reach && away > 1.0 {
                d.position = d.position.lerp(me, (6.0 * dt / away).min(1.0));
                d.settled = false;
            }
        }
    }

    fn keep_still(&mut self, dt: f64) {
        if self.kit.still.is_empty() {
            return;
        }
        self.kit.still.retain(|_, (left, _)| { *left -= dt; *left > 0.0 });
        for a in &mut self.biosphere.animals {
            if let Some((_, at)) = self.kit.still.get(&a.spawn.id) {
                a.position = *at;
                a.motion.speed = 0.0;
                a.motion.alert = 0.0;
                a.motion.knock = DVec3::ZERO;
                a.motion.resting = 1.0;
            }
        }
    }

    // ---- hands ------------------------------------------------------------

    fn say_no(&mut self, why: &str) -> Option<bool> {
        self.chat.print(why.to_owned());
        self.sounds.push(crate::audio::Sfx::Cancel);
        Some(true)
    }

    /// Spends suit battery; false when there is not enough.
    fn spend_battery(&mut self, cost: f64) -> bool {
        if self.inventory.creative {
            return true;
        }
        if self.environment.battery < cost {
            return false;
        }
        self.environment.battery -= cost;
        true
    }

    /// Right click with an item of the Compendium; `None` leaves the click to
    /// the rest of the game (placing a device, for one).
    pub(super) fn use_compendium(&mut self) -> Option<bool> {
        let stack = self.inventory.slots[self.inventory.selected];
        let item = comp::get(stack.id).filter(|_| stack.count > 0)?;
        if item.effects.iter().any(|e| matches!(e, Effect::Use(_))) {
            return self.take_dose(item);
        }
        for effect in &item.effects {
            match effect {
                Effect::Wear(..) => {
                    self.put_on(self.inventory.selected);
                    return Some(true);
                }
                Effect::Scan { what, range, cost } => {
                    if self.mode != Mode::Foot {
                        return self.say_no("Use a pé, fora da nave.");
                    }
                    if self.kit.cooldown > 0.0 {
                        return Some(true);
                    }
                    if !self.spend_battery(*cost) {
                        return self.say_no("Bateria do traje insuficiente para a leitura.");
                    }
                    self.kit.cooldown = SCAN_COOLDOWN_S;
                    let ship = self.kit.ship.get(K::Scan) + self.kit.ship.get(K::Signal);
                    self.kit.pending = Some((what, range * (1.0 + 0.25 * ship)));
                    self.sounds.push(crate::audio::Sfx::Confirm);
                    return Some(true);
                }
                Effect::Bot { cost, seconds, .. } => {
                    let gear = &self.progress.gear;
                    if self.mode != Mode::Foot {
                        return self.say_no("O drone só trabalha num planeta.");
                    }
                    if gear.bots.iter().any(|b| b.item == stack.id) {
                        return self.say_no("Esse já está trabalhando.");
                    }
                    if gear.bots.len() >= MAX_BOTS {
                        return self.say_no("Três robôs é o máximo que o traje acompanha.");
                    }
                    if !self.spend_battery(*cost) {
                        return self.say_no("Bateria do traje insuficiente para o lançamento.");
                    }
                    let left = seconds * (self.bonus(K::Bots) + self.kit.ship.get(K::Bots));
                    self.progress.gear.bots.push(Bot { item: stack.id, left, clock: 0.0 });
                    self.launch(stack.id);
                    self.sounds.push(crate::audio::Sfx::Confirm);
                    return Some(true);
                }
                Effect::Ride { .. } => {
                    self.kit.riding = if self.kit.riding == Some(stack.id) { None } else { Some(stack.id) };
                    self.sounds.push(crate::audio::Sfx::Click);
                    return Some(true);
                }
                Effect::Throw { damage, range, hit } => {
                    if self.mode != Mode::Foot || self.attack_cooldown > 0.0 {
                        return Some(true);
                    }
                    self.attack_cooldown = 0.8;
                    self.inventory.consume_selected();
                    self.sounds.push(crate::audio::Sfx::Swing);
                    self.launch_dart(stack.id, 18.0, 1.0, *damage, *range * 2.0, hit);
                    return Some(true);
                }
                Effect::Ship { ssto, .. } => {
                    return self.say_no(if *ssto { "Peça da SSTO: instale na aba Nave." } else { "Peça da Lázaro-09: instale na aba Nave." });
                }
                _ => {}
            }
        }
        None
    }

    fn take_dose(&mut self, item: &'static comp::Item) -> Option<bool> {
        let doses: Vec<&Dose> = item.effects.iter().filter_map(|e| if let Effect::Use(d) = e { Some(d) } else { None }).collect();
        let id = self.inventory.slots[self.inventory.selected].id;
        let helps = |g: &Game, d: &Dose| match d {
            Dose::Food(_) => g.hunger < 99.0,
            Dose::Stamina(n) => *n > 0.0 && g.stamina < 99.0,
            Dose::Health(_) => g.health < 99.0,
            Dose::Oxygen(_) => g.environment.oxygen < 99.5,
            Dose::Battery(n) => *n > 0.0 && g.environment.battery < 99.5,
            Dose::Radiation(_) => g.environment.dose_msv > 1.0,
            Dose::Clean => g.progress.craving > 0.0 || g.progress.crash > 0.0 || g.environment.dose_msv > 1.0,
            Dose::Guard(h, level, s) => g.progress.guards[*h].0 < *level || g.progress.guards[*h].1 < s - 10.0,
            Dose::Mend(_) => g.inventory.slots.iter().any(|s| s.count > 0 && s.wear > 0),
            Dose::Feed => g.livestock.iter().any(|t| !t.fed && t.animal.position.distance(g.astronaut) < 8.0),
            Dose::Fertilize(_) => g.crops_near(g.astronaut, 4.0).next().is_some(),
            Dose::Home => g.mode == Mode::Foot && g.ssto_recall.is_none() && !g.ssto_orbiting && g.ship.length() < g.planet.radius_m + 2000.0,
            Dose::ShipFix => g.ship_systems.alignment < 0.99 || g.ship_systems.water < 99.0,
            Dose::Resupply => g.mode == Mode::Foot && g.mothership.is_some(),
            Dose::Buff(..) | Dose::Rush(..) | Dose::Give(_) => true,
        };
        if !doses.iter().any(|d| helps(self, d)) {
            return self.say_no("Não faria diferença agora.");
        }
        if doses.iter().any(|d| matches!(d, Dose::Food(_))) && !self.meal_air() {
            return Some(true);
        }
        for dose in doses {
            match dose {
                Dose::Food(n) => self.hunger = (self.hunger + n).min(100.0),
                Dose::Stamina(n) => self.stamina = (self.stamina + n).clamp(0.0, 100.0),
                Dose::Health(n) => self.health = (self.health + n).min(100.0),
                Dose::Oxygen(n) => self.environment.oxygen = (self.environment.oxygen + n).min(100.0),
                Dose::Battery(n) => self.environment.battery = (self.environment.battery + n).clamp(0.0, 100.0),
                Dose::Radiation(n) => self.environment.dose_msv = (self.environment.dose_msv - n).max(0.0),
                Dose::Clean => {
                    self.progress.craving = 0.0;
                    self.progress.crash = 0.0;
                    self.progress.crash_queue = 0.0;
                    self.environment.dose_msv = (self.environment.dose_msv - 10.0).max(0.0);
                }
                Dose::Buff(_, seconds) => {
                    self.progress.gear.buffs.retain(|b| b.0 != id);
                    self.progress.gear.buffs.push((id, *seconds));
                }
                Dose::Guard(h, level, seconds) => {
                    let guard = &mut self.progress.guards[*h];
                    if guard.0 < *level || guard.0 == *level && guard.1 < *seconds {
                        *guard = (*level, *seconds);
                    }
                }
                Dose::Rush(now, later) => {
                    self.stamina = 100.0;
                    self.progress.effects[0] = self.progress.effects[0].max(*now);
                    self.progress.crash_queue = self.progress.crash_queue.max(*later);
                }
                Dose::Mend(share) => drop(self.mend_worst(*share)),
                Dose::Give(pack) => {
                    for (item, n) in pack {
                        (0..*n).for_each(|_| self.gain(*item));
                    }
                }
                Dose::Feed => {
                    let me = self.astronaut;
                    self.livestock.iter_mut().filter(|t| t.animal.position.distance(me) < 8.0).for_each(|t| t.fed = true);
                }
                Dose::Fertilize(n) => {
                    let keys: Vec<_> = self.crops_near(self.astronaut, 4.0).collect();
                    for key in keys {
                        *self.crops.entry(key).or_insert(0.0) += n * 90.0;
                    }
                }
                Dose::Home => {
                    let up = self.ship.normalize();
                    let side = up.any_orthonormal_vector() * 5.0;
                    let dir = (self.ship + side).normalize();
                    self.astronaut = dir * (self.generator.surface_radius(to_core(dir), self.planet.radius_m) + crate::core::player::PLAYER_TORSO_HEIGHT_M + 0.5);
                    self.foot_velocity = DVec3::ZERO;
                    self.vertical_speed = 0.0;
                    self.grounded = false;
                    self.kit.riding = None;
                }
                Dose::ShipFix => {
                    self.ship_systems.alignment = 1.0;
                    self.ship_systems.water = 100.0;
                }
                Dose::Resupply => {
                    let mut came = 0;
                    for slot in 0..9 {
                        let s = self.inventory.slots[slot];
                        let full = crate::items::max_stack(s.id);
                        // The capsule itself is about to be spent.
                        if s.count > 0 && full > 1 && s.id != id {
                            came += self.depot.withdraw(&mut self.inventory, s.id, u32::from(full.saturating_sub(s.count)));
                        }
                    }
                    if came == 0 {
                        return self.say_no("Nada do depósito completa a barra rápida.");
                    }
                    self.chat.print(format!("Cápsula pousada: {came} unidades do depósito."));
                }
            }
        }
        self.inventory.consume_selected();
        self.sounds.push(crate::audio::Sfx::Confirm);
        Some(true)
    }

    pub(super) fn crops_near(&self, at: DVec3, reach: f64) -> impl Iterator<Item = crate::stations::StationKey> + '_ {
        let grid = crate::voxel::cubesphere::Grid::new(self.planet.radius_m);
        let seed = self.planet.seed;
        self.crops.keys().copied().filter(move |k| k.0 == seed && crate::voxel::interaction::Cell { chunk: k.1, xyz: k.2 }.center(grid).distance(at) < reach)
    }

    /// Gives back a share of the durability of the most worn tool.
    fn mend_worst(&mut self, share: f64) -> bool {
        let worn = self.inventory.slots.iter_mut().filter(|s| s.count > 0 && s.wear > 0).filter_map(|s| crate::tools::tool(s.id).map(|t| (t.durability.max(1), s)));
        let Some((durability, slot)) = worn.max_by_key(|(d, s)| u32::from(s.wear) * 1000 / u32::from(*d)) else { return false };
        slot.wear = slot.wear.saturating_sub((f64::from(durability) * share).ceil() as u16);
        true
    }

    /// Wears what is in a backpack slot, giving back what was there.
    pub fn put_on(&mut self, from: usize) -> bool {
        let id = self.inventory.slots[from].id;
        let Some((slot, _)) = wear(id) else { return false };
        let worn = &mut self.progress.gear.worn;
        let at = if slot == Slot::Module {
            if worn[MODULES_AT..].contains(&id) {
                self.say_no("Esse módulo já está encaixado.");
                return false;
            }
            (MODULES_AT..WORN).find(|i| worn[*i] == 0).unwrap_or(WORN - 1)
        } else {
            slot as usize
        };
        let old = std::mem::replace(&mut worn[at], id);
        if !self.inventory.creative {
            self.inventory.slots[from] = if old == 0 { Stack::default() } else { Stack { id: old, count: 1, wear: 0 } };
        }
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    pub fn take_off(&mut self, at: usize) -> bool {
        let id = self.progress.gear.worn[at];
        // Its own cargo bonus must not be what makes it fit.
        if id == 0 || !self.inventory.creative && !self.inventory.add_block(id) {
            return false;
        }
        self.progress.gear.worn[at] = 0;
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    // ---- weapons ----------------------------------------------------------

    /// How far the view goes before a wall or a body, up to `range`.
    fn sight_m(&self, range: f64) -> f64 {
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        let wall = self.wall_ahead.min(range);
        let enemy = self.enemies.aimed(eye, forward, wall).map(|i| self.enemies.items[i].position.distance(eye));
        enemy.or_else(|| self.animal_ahead(wall).map(|i| self.biosphere.animals[i].position.distance(eye))).unwrap_or(wall)
    }

    fn animal_ahead(&self, reach: f64) -> Option<usize> {
        self.animal_on(self.eye_position(), self.forward_direction(), reach)
    }

    pub(super) fn animal_on(&self, eye: DVec3, forward: DVec3, reach: f64) -> Option<usize> {
        let hits = self.biosphere.animals.iter().enumerate().filter(|(_, a)| a.active && !a.motion.dead());
        hits.filter_map(|(i, a)| ray_hit(eye, forward, a.position + a.position.normalize() * 0.6, 0.6 + a.spawn.species.size_m * 0.3, reach).map(|t| (t, i))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1)
    }

    /// The trigger of a gun of the Compendium.
    pub(super) fn fire_gun(&mut self, id: u16, wall_m: f64) -> bool {
        let Some(Effect::Gun { damage, range, delay, cells, ammo, quiet, hit }) = comp::gun(id) else { return false };
        if self.mode != Mode::Foot || self.attack_cooldown > 0.0 {
            return true;
        }
        self.wall_ahead = wall_m;
        if hit.get(K::Sea) > 0.0 && !self.swimming {
            self.say_no("Só dispara debaixo d'água.");
            return true;
        }
        if !self.inventory.creative {
            if let Some((item, n)) = ammo {
                let have: u32 = self.inventory.slots.iter().filter(|s| s.id == *item).map(|s| u32::from(s.count)).sum();
                if have < *n {
                    self.say_no(&format!("Sem munição: {}.", comp::item_name(*item)));
                    self.attack_cooldown = *delay;
                    return true;
                }
            }
            if !self.spend_battery(f64::from(*cells)) {
                self.say_no("Bateria do traje insuficiente para o disparo.");
                self.attack_cooldown = *delay;
                return true;
            }
            if let Some((item, n)) = ammo {
                let mut left = *n as u16;
                for s in self.inventory.slots.iter_mut().filter(|s| s.id == *item) {
                    let take = s.count.min(left);
                    s.count -= take;
                    left -= take;
                    if s.count == 0 {
                        *s = Stack::default();
                    }
                }
            }
        }
        self.attack_cooldown = *delay;
        self.hands.went_off(id);
        self.sounds.push(crate::audio::Sfx::Fire);
        if !quiet {
            self.shot_rings = 0.5;
        }
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        let reach = range.min(wall_m);
        let damage = damage * self.bonus(K::Damage);
        let flies = crate::handling::gun(id).and_then(|g| g.flies);
        if flies.is_none() {
            self.trace_shot(id, self.sight_m(*range));
        }
        if let Some((speed, drop)) = flies {
            // Only the bow is pulled; the others always give all they have.
            let pull = if self.hands.pull > 0.0 { self.hands.pull.max(0.3) } else { 1.0 };
            self.launch_dart(id, speed * pull, drop, damage * pull, *range * 1.5, hit);
        } else if hit.get(K::Area) > 0.0 || hit.get(K::Lure) > 0.0 {
            let at = eye + forward * self.sight_m(*range);
            self.burst_hit(at, damage, hit, None);
        } else if let Some(i) = self.enemies.aimed(eye, forward, reach) {
            self.hit_enemy(i, damage, hit);
        } else if let Some(i) = self.animal_ahead(reach) {
            self.hit_animal(i, damage, hit, eye);
        } else if damage < 3.0 || !self.strike_life(reach, damage) {
            self.burst_hit(eye + forward * reach.min(wall_m), 0.0, hit, Some(0.0));
        }
        if self.wear_tool(self.environment.time_s.to_bits()) {
            self.sounds.push(crate::audio::Sfx::ToolBreak);
        }
        true
    }

    /// Damage plus the side effects of a weapon on one enemy.
    pub(super) fn hit_enemy(&mut self, index: usize, damage: f64, hit: &Stats) {
        let kind = self.enemies.items[index].kind;
        let machine = crate::simulation::enemies::is_robot(kind);
        let special = hit.get(K::Machine);
        let stuns = hit.get(K::Stun) > 0.0;
        let damage = damage * if machine && special > 0.0 && !stuns { special.max(1.0) } else { 1.0 };
        let at = self.enemies.items[index].position;
        let held = [K::Hold, K::Sleep, K::Blind, K::Flee, K::Stun].into_iter().map(|k| hit.get(k)).fold(0.0, f64::max);
        let held = if machine && stuns { held.max(special) } else { held };
        let count = self.enemies.items.len();
        if damage > 0.0 {
            self.strike(index, damage, false, hit.get(K::Push) + 2.0);
        }
        // `strike` takes the dead out of the list.
        if self.enemies.items.len() < count {
            return;
        }
        let boss = kind == crate::simulation::enemies::EnemyKind::Guardian;
        let me = self.astronaut;
        let e = &mut self.enemies.items[index];
        if held > 0.0 {
            // The Colossus shakes it off in a fifth of the time.
            let held = if boss { held * 0.2 } else { held };
            e.disengage = e.disengage.max(held);
            e.cooldown = e.cooldown.max(held);
            e.windup = 0.0;
            e.dash_left = 0.0;
            e.flash = 0.18;
            if hit.get(K::Flee) <= 0.0 {
                e.knock = DVec3::ZERO;
            }
        }
        let shove = hit.get(K::Push) + hit.get(K::Flee) * 0.6;
        if shove != 0.0 && !boss {
            let up = e.position.normalize();
            let away = e.position - me;
            e.knock = (away - up * away.dot(up)).normalize_or_zero() * shove;
        }
        if hit.get(K::Burn) > 0.0 {
            e.health -= damage * 0.4;
        }
        if hit.get(K::Mark) > 0.0 {
            self.mark_waypoint(at);
        }
    }

    pub(super) fn hit_animal(&mut self, index: usize, damage: f64, hit: &Stats, from: DVec3) {
        if self.animal_spared(index) {
            return self.hunt_refused(self.biosphere.animals[index].position);
        }
        let (id, at, size) = {
            let a = &self.biosphere.animals[index];
            (a.spawn.id, a.position, a.spawn.species.size_m)
        };
        let calm = hit.get(K::Hold).max(hit.get(K::Sleep)).max(hit.get(K::Stun));
        if calm > 0.0 {
            // Big bodies wake up sooner.
            self.kit.still.insert(id, (calm / (size * 0.5).max(1.0), at));
            if self.sample_animal(index) {
                self.chat.print("Animal imobilizado: amostra colhida sem ferir.".to_owned());
            }
            return;
        }
        let up = at.normalize();
        let away = (at - from - up * (at - from).dot(up)).normalize_or_zero();
        if let Some(track) = self.biosphere.animals[index].motion.remote {
            let mob = crate::net::proto::MobId::Animal(id);
            self.party.deeds.push((track.owner, crate::net::proto::Deed::Hit { mob, damage, push: away * 4.0, stun: 0.0 }));
        } else if damage >= 3.0 {
            self.progress.xp += self.wound_animal(index, damage, away * (4.0 + hit.get(K::Push)));
        } else {
            let m = &mut self.biosphere.animals[index].motion;
            m.alert = 8.0;
            m.knock = away * (hit.get(K::Push) + hit.get(K::Flee));
        }
    }

    /// Everything within the blast. `reach` overrides the radius.
    pub(super) fn burst_hit(&mut self, at: DVec3, damage: f64, hit: &Stats, reach: Option<f64>) {
        let radius = reach.unwrap_or_else(|| hit.get(K::Area).max(1.0));
        self.feedback_bursts.push((at, if hit.get(K::Freeze) > 0.0 { [0.6, 0.85, 1.0] } else { [0.95, 0.90, 0.70] }));
        if hit.get(K::Mark) > 0.0 {
            self.mark_waypoint(at);
        }
        let lure = hit.get(K::Lure);
        if lure > 0.0 {
            for e in &mut self.enemies.items {
                if e.position.distance(at) < 40.0 {
                    e.disengage = e.disengage.max(lure);
                    let up = e.position.normalize();
                    let to = at - e.position;
                    e.knock = (to - up * to.dot(up)).normalize_or_zero() * 5.0;
                }
            }
            for a in self.biosphere.animals.iter_mut().filter(|a| a.active && !a.motion.dead() && a.position.distance(at) < 40.0) {
                a.motion.alert = 0.0;
                a.motion.knock = (at - a.position).normalize_or_zero() * 4.0;
            }
        }
        if radius <= 0.0 {
            return;
        }
        // From the last: a death takes its place out of the list.
        for i in (0..self.enemies.items.len()).rev() {
            if self.enemies.items[i].position.distance(at) < radius + 0.8 {
                self.hit_enemy(i, damage, hit);
            }
        }
        for i in 0..self.biosphere.animals.len() {
            let a = &self.biosphere.animals[i];
            if a.active && !a.motion.dead() && a.position.distance(at) < radius + 0.4 {
                self.hit_animal(i, damage, hit, at);
            }
        }
    }

    // ---- vehicles ---------------------------------------------------------

    /// Pace bonus of the vehicle under the astronaut, and whether it floats.
    pub(super) fn ride_pace(&self) -> (f64, Option<Terrain>) {
        let Some((on, pace, ..)) = self.kit.riding.and_then(ride) else { return (0.0, None) };
        let fits = match on {
            Terrain::Land => !self.swimming,
            Terrain::Sea | Terrain::Deep => self.swimming,
            Terrain::Both => true,
            Terrain::Air => !self.grounded && !self.swimming,
        };
        let powered = self.environment.battery > 0.0 || self.inventory.creative;
        (if fits && powered { pace } else { 0.0 }, Some(on))
    }

    /// For drawing: the vehicle and the ground it is made for.
    pub fn riding_vehicle(&self) -> Option<(u16, Terrain)> {
        let id = self.kit.riding?;
        Some((id, ride(id)?.0))
    }

    /// A flying vehicle climbs while jump is held and sinks slowly without it.
    pub(super) fn ride_climb(&self) -> Option<f64> {
        let (pace, on) = self.ride_pace();
        if on != Some(Terrain::Air) || pace <= 0.0 {
            return None;
        }
        Some(if self.input.up { 5.0 } else if self.input.crouch { -6.0 } else { -1.5 })
    }

    fn tick_ride(&mut self, dt: f64) {
        let (pace, on) = self.ride_pace();
        let working = on == Some(Terrain::Air) || self.foot_velocity.length_squared() > 1.0;
        if pace > 0.0 && working && !self.inventory.creative {
            let (_, _, drain, _) = self.kit.riding.and_then(ride).expect("has a pace");
            let hangar = if self.kit.ship.get(K::Rides) > 0.0 { 0.5 } else { 1.0 };
            self.environment.battery = (self.environment.battery - drain * hangar * dt).max(0.0);
        }
    }

    // ---- ships ------------------------------------------------------------

    pub fn fitted_mass(&self, ssto: bool) -> f64 {
        self.progress.gear.ship.iter().filter_map(|id| part(*id)).filter(|p| p.0 == ssto).map(|p| p.1).sum()
    }

    /// Why this part cannot go in now.
    pub fn part_refusal(&self, id: u16) -> Option<String> {
        let (ssto, mass, place, _) = part(id)?;
        if self.mode != Mode::Mothership && !(ssto && self.beside_ssto()) {
            return Some(if ssto { "Junto da SSTO pousada ou a bordo.".into() } else { "Só a bordo da Lázaro-09.".into() });
        }
        let gear = &self.progress.gear;
        if let Some(other) = gear.ship.iter().find(|o| part(**o).is_some_and(|p| p.0 == ssto && p.2 == place)) {
            return Some(format!("O lugar está com {}.", comp::item_name(*other)));
        }
        let (free, max) = (if ssto { SSTO_MASS } else { LAZARO_MASS } - self.fitted_mass(ssto), if ssto { SSTO_MASS } else { LAZARO_MASS });
        (mass > free).then(|| format!("Pesa {mass:.0} t e sobram {free:.0} de {max:.0} t."))
    }

    pub fn fit_part(&mut self, id: u16) -> bool {
        if part(id).is_none() || self.part_refusal(id).is_some() || !self.pay_parts(&[(id, 1)]) {
            return false;
        }
        self.progress.gear.ship.push(id);
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    pub fn strip_part(&mut self, i: usize) -> bool {
        let Some(&id) = self.progress.gear.ship.get(i) else { return false };
        if self.mode != Mode::Mothership && !self.beside_ssto() {
            return false;
        }
        if !self.inventory.creative {
            *self.depot.items.entry(id).or_insert(0) += 1;
        }
        self.progress.gear.ship.remove(i);
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    fn tick_ship_parts(&mut self, dt: f64) {
        let ship = self.kit.ship;
        self.depot.extra = ship.get(K::Capacity) as u32;
        let s = &mut self.ship_systems;
        s.energy = (s.energy + ship.get(K::ShipEnergy) * dt).min(100.0);
        s.water = (s.water + ship.get(K::ShipWater) * dt).min(100.0);
        if ship.get(K::Armor) > 0.0 {
            s.alignment = (s.alignment + ship::ShipSystems::ALIGN_PER_S * ship.get(K::Armor).min(0.9) * dt).min(1.0);
        }
        if ship.get(K::Align) > 0.0 {
            s.alignment = (s.alignment + 2.0 * ship::ShipSystems::ALIGN_PER_S * dt).min(1.0);
        }
        if self.mode == Mode::Mothership {
            self.health = (self.health + ship.get(K::Infirmary) * dt).min(100.0);
        }
        if self.beside_ssto() {
            self.environment.oxygen = (self.environment.oxygen + ship.get(K::ShipOxygen) * dt).min(100.0);
            self.environment.battery = (self.environment.battery + ship.get(K::ShipBattery) * dt).min(100.0);
        }
        let landing = (self.planet.seed, (self.ship / 50.0).round().to_array().map(|v| v as i64));
        if ship.get(K::Signal) > 0.0 && self.beside_ssto() && self.kit.landed != Some(landing) {
            self.kit.landed = Some(landing);
            for (at, name) in self.signals(self.ship, ship.get(K::Signal) as usize) {
                self.mark_waypoint(at);
                self.chat.print(format!("Sinal captado pela nave: {name} a {:.0} m, marcado na bússola.", at.distance(self.ship)));
            }
        }
        let before = self.kit.clock;
        self.kit.clock += dt;
        let turned = |every: f64| (self.kit.clock / every) as u64 != (before / every) as u64;
        if turned(60.0) && self.mothership.is_some() && self.ship_systems.powered() {
            let salt = self.kit.clock as u64;
            let mut add = Vec::new();
            for (key, n) in [(K::Drift, ship.get(K::Drift)), (K::Galley, ship.get(K::Galley))] {
                let whole = n.floor() as u32 + u32::from((mix64(salt ^ key as u64) % 1000) as f64 / 1000.0 < n.fract());
                for i in 0..whole {
                    add.push(if key == K::Galley { crate::tools::RATION } else {
                        let all: Vec<u16> = ["ign", "met", "ice", "deep"].iter().flat_map(|g| comp::natural(g)).map(|a| a.0).collect();
                        all[(mix64(salt ^ u64::from(i) << 9) % all.len() as u64) as usize]
                    });
                }
            }
            for id in add {
                if self.depot.free() > 0 {
                    *self.depot.items.entry(id).or_insert(0) += 1;
                }
            }
        }
        if turned(2.0) && ship.get(K::Gun) > 0.0 && self.mode == Mode::Foot && self.ship.distance(self.astronaut) < 60.0 {
            self.shoot_nearest(self.ship, 30.0, 12.0);
        }
    }

    /// A machine's shot at the nearest hostile; true when it had a target.
    pub(super) fn shoot_nearest(&mut self, from: DVec3, range: f64, damage: f64) -> bool {
        let target = self.enemies.items.iter().enumerate().filter(|(_, e)| e.remote.is_none() && e.health > 0.0).map(|(i, e)| (e.position.distance(from), i)).filter(|t| t.0 < range).min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, i)) = target else { return false };
        let e = &mut self.enemies.items[i];
        e.health -= damage;
        e.flash = 0.18;
        let at = e.position;
        if e.health <= 0.0 {
            let (xp, flags) = self.fell_enemy(i);
            self.progress.xp += xp / 2;
            self.progress.flags |= flags;
        }
        if let Some(sound) = self.sound_at(&[crate::audio::mix::Clip::File("ambience/thunder.ogg")], 0.15, at, 40.0) {
            self.sounds.push(sound);
        }
        true
    }

    // ---- robots -----------------------------------------------------------

    fn launch(&mut self, item: u16) {
        let Some((task, ..)) = bot(item) else { return };
        let near = self.astronaut;
        match task {
            "scout" => {
                if let Some((at, ..)) = crate::universe::ruins::nearest_info(&self.generator, self.planet.radius_m, near, 4) {
                    self.mark_waypoint(at);
                    self.chat.print(format!("Drone: ruína a {:.0} m, marcada na bússola.", at.distance(near)));
                }
            }
            "map" => {
                let lines = self.relief(250.0);
                lines.into_iter().for_each(|l| self.chat.print(l));
                if let Some((at, ..)) = crate::universe::wonders::nearest_info(&self.generator, self.planet.radius_m, near, 3) {
                    self.mark_waypoint(at);
                    self.chat.print(format!("Drone: algo enorme a {:.0} m, marcado na bússola.", at.distance(near)));
                }
            }
            _ => {}
        }
    }

    fn tick_robots(&mut self, dt: f64) {
        if self.progress.gear.bots.is_empty() || self.mode != Mode::Foot {
            return;
        }
        let mut bots = std::mem::take(&mut self.progress.gear.bots);
        for b in &mut bots {
            b.left -= dt;
            let before = b.clock;
            b.clock += dt;
            let turned = |every: f64| (b.clock / every) as u64 != (before / every) as u64;
            let salt = u64::from(b.item) ^ (b.clock as u64) << 16;
            let Some((task, ..)) = bot(b.item) else { continue };
            match task {
                "scout" if turned(10.0) => {
                    let near = self.enemies.items.iter().filter(|e| e.health > 0.0).map(|e| (e.position.distance(self.astronaut), e.position)).filter(|e| e.0 < 150.0).min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, at)) = near {
                        self.chat.print(format!("Drone: hostil {}.", self.bearing_text(at)));
                    }
                }
                "sample" if turned(RAW_ROUND_S) => {
                    if let Some(id) = self.local_raw(self.astronaut, false, salt) {
                        self.gain(id);
                    }
                }
                "mine" if turned(12.0) => {
                    if let Some(id) = self.local_raw(self.astronaut, true, salt) {
                        self.gain(id);
                    }
                }
                "sea" if turned(RAW_ROUND_S) => {
                    let level = self.generator.sea().map(|s| self.planet.radius_m + s.1);
                    if self.swimming || level.is_some_and(|l| (self.astronaut.length() - l).abs() < 15.0) {
                        if let Some(id) = self.sea_raw(salt) {
                            self.gain(id);
                        }
                    }
                }
                "guard" if turned(2.0) => drop(self.shoot_nearest(self.astronaut, 20.0, 8.0)),
                "farm" if turned(5.0) => {
                    let keys: Vec<_> = self.crops_near(self.astronaut, 20.0).collect();
                    for key in keys {
                        *self.crops.entry(key).or_insert(0.0) += 5.0;
                    }
                }
                "haul" if turned(20.0) => {
                    if self.mothership.is_some() {
                        let slot = (9..PACK_SLOTS).filter(|i| self.inventory.slots[*i].count > 0).max_by(|a, b| {
                            let kg = |i: &usize| f64::from(self.inventory.slots[*i].count) * crate::inventory::block_weight(self.inventory.slots[*i].id);
                            kg(a).total_cmp(&kg(b))
                        });
                        if let Some(slot) = slot.filter(|s| crate::items::max_stack(self.inventory.slots[*s].id) > 1) {
                            self.depot.store(&mut self.inventory, std::iter::once(slot));
                        }
                    }
                }
                "fix" if turned(15.0) => drop(self.mend_worst(0.08)),
                "rescue" => {
                    self.health = (self.health + dt).min(100.0);
                    if let Some((_, at, _)) = self.death_site.filter(|d| d.0 == self.planet.seed && b.clock > 12.0) {
                        let me = self.astronaut;
                        let mut moved = 0;
                        for d in self.drops.items.iter_mut().filter(|d| d.position.distance(at) < 12.0) {
                            d.position = me + me.normalize_or_zero();
                            d.settled = false;
                            moved += 1;
                        }
                        if moved > 0 {
                            self.death_site = None;
                            self.chat.print("O drone de resgate trouxe a mochila perdida.".to_owned());
                        }
                    }
                }
                _ => {}
            }
            if b.left <= 0.0 {
                self.chat.print(format!("{}: missão cumprida, de volta ao traje.", comp::item_name(b.item)));
            }
        }
        bots.retain(|b| b.left > 0.0);
        self.progress.gear.bots = bots;
    }

    // ---- readings ---------------------------------------------------------

    /// Up to `n` old places near `from`, each with its name.
    fn signals(&self, from: DVec3, n: usize) -> Vec<(DVec3, &'static str)> {
        let r = self.planet.radius_m;
        let mut all = Vec::new();
        if let Some((at, ..)) = crate::universe::ruins::nearest_info(&self.generator, r, from, 5) {
            all.push((at, "ruína"));
        }
        if let Some(f) = crate::universe::installations::nearest(&self.generator, r, from, 6000.0) {
            all.push((f.at, "instalação antiga"));
        }
        if let Some((at, ..)) = crate::universe::wonders::nearest_info(&self.generator, r, from, 3) {
            all.push((at, "maravilha"));
        }
        all.sort_by(|a, b| a.0.distance(from).total_cmp(&b.0.distance(from)));
        all.retain(|(at, _)| !self.planet_waypoints().any(|(_, p)| p.distance(*at) < 30.0));
        all.truncate(n);
        all
    }

    fn relief(&self, range: f64) -> Vec<String> {
        let up = self.astronaut.normalize_or_zero();
        let east = up.any_orthonormal_vector();
        let north = up.cross(east);
        let here = self.generator.surface_radius(to_core(up), self.planet.radius_m);
        let spots: Vec<(f64, DVec3)> = (0..16)
            .map(|i| {
                let a = f64::from(i) * std::f64::consts::TAU / 16.0;
                let d = (self.astronaut + (east * a.cos() + north * a.sin()) * range * if i % 2 == 0 { 1.0 } else { 0.5 }).normalize();
                let h = self.generator.surface_radius(to_core(d), self.planet.radius_m);
                (h - here, d * h)
            })
            .collect();
        let (low, high) = (spots.iter().min_by(|a, b| a.0.total_cmp(&b.0)), spots.iter().max_by(|a, b| a.0.total_cmp(&b.0)));
        let (Some(low), Some(high)) = (low, high) else { return Vec::new() };
        vec![
            format!("Relevo: ponto mais alto {:+.0} m, {}.", high.0, self.bearing_text(high.1)),
            format!("Ponto mais baixo {:+.0} m, {}.", low.0, self.bearing_text(low.1)),
        ]
    }

    fn point(&self, what: &str, found: Option<(DVec3, u16)>, range: f64) -> Vec<String> {
        vec![match found {
            Some((at, id)) => format!("{what}: {} {}.", comp::item_name(id), self.bearing_text(at)),
            None => format!("{what}: nada a {range:.0} m."),
        }]
    }

    fn read(&mut self, what: &str, range: f64, chunks: &ChunkStreamer) -> Vec<String> {
        use crate::voxel::block::CRYSTAL_ORE;
        let me = self.astronaut;
        let up = me.normalize_or_zero();
        let radius = self.planet.radius_m;
        let sweep = |want: &dyn Fn(Voxel) -> bool| super::ore_detector::nearest_ore(chunks, me, range, want);
        let voxel = |p: DVec3| chunks.voxel_at(p, &self.generator, radius);
        let living = || self.biosphere.animals.iter().enumerate().filter(|(_, a)| a.active && !a.motion.dead());
        match what {
            "north" => vec![format!("Norte: {}.", self.bearing_text(me + (DVec3::Y - up * up.y).normalize_or_zero() * 1000.0).split(" a ").next().unwrap_or_default())],
            "home" => {
                let mut lines = vec![format!("SSTO {}.", self.bearing_text(self.ship))];
                lines.extend(self.base_spots().into_iter().map(|(name, at)| format!("{name} {}.", self.bearing_text(at))));
                lines
            }
            "terrain" => self.relief(range),
            "life" => {
                let mut count = std::collections::BTreeMap::<&str, u32>::new();
                for (_, a) in living().filter(|(_, a)| a.position.distance(me) < range) {
                    *count.entry(animal_groups(&a.spawn.species, a.spawn.water.is_some())[0]).or_insert(0) += 1;
                }
                let names = [("insect", "insetos"), ("bird", "aves"), ("mammal", "mamíferos"), ("reptile", "répteis"), ("fish", "peixes"), ("shell", "crustáceos"), ("worm", "invertebrados")];
                let said: Vec<String> = names.iter().filter_map(|(k, n)| count.get(k).map(|c| format!("{c} {n}"))).collect();
                let hostile = self.enemies.items.iter().filter(|e| e.health > 0.0 && e.position.distance(me) < range).count();
                vec![format!("Vida a {range:.0} m: {}. Hostis: {hostile}.", if said.is_empty() { "nada se move".into() } else { said.join(", ") })]
            }
            "track" => match living().map(|(i, a)| (a.position.distance(me), i)).filter(|t| t.0 < range).min_by(|a, b| a.0.total_cmp(&b.0)) {
                Some((_, i)) => {
                    let a = &self.biosphere.animals[i];
                    vec![format!("Rastro: {} ({:.1} m) {}.", a.spawn.species.taxon.genus, a.spawn.species.size_m, self.bearing_text(a.position))]
                }
                None => vec![format!("Nenhum rastro fresco a {range:.0} m.")],
            },
            "ore" => {
                let found = sweep(&|v| v.is_ore());
                self.ore_detector.ping = found.map(|(at, id)| (at, id, 0.0));
                self.point("Minério", found, range)
            }
            "iron" => self.point("Magnetismo", sweep(&|v| v.id == 20 || v.id == crate::rendering::building_blocks::MAGNETITE), range),
            "crystal" => self.point("Espectro", sweep(&|v| v.id == CRYSTAL_ORE || (294..=299).contains(&v.id)), range),
            "ice" => self.point("Gelo", sweep(&|v| matches!(v.id, 10 | 23)), range),
            "water" => self.point("Água", sweep(&|v| v.is_liquid()), range),
            "heat" => self.point("Calor", sweep(&|v| matches!(v.id, 273 | 275 | 276)), range),
            "cavity" => {
                let east = up.any_orthonormal_vector();
                let north = up.cross(east);
                let mut best: Option<(f64, DVec3)> = None;
                for x in -6..=6_i32 {
                    for z in -6..=6_i32 {
                        let p = me + (east * f64::from(x) + north * f64::from(z)) * range / 8.0;
                        let dir = p.normalize();
                        let top = self.generator.surface_radius(to_core(dir), radius);
                        for k in 2..14 {
                            let q = dir * (top - f64::from(k) * range / 14.0);
                            let d = q.distance(me);
                            if d < range && best.is_none_or(|b| d < b.0) && voxel(q).id == 0 {
                                best = Some((d, q));
                            }
                        }
                    }
                }
                vec![best.map_or_else(|| format!("Subsolo maciço a {range:.0} m."), |(_, at)| format!("Vazio no subsolo {}.", self.bearing_text(at)))]
            }
            "ground" => {
                let mut layers: Vec<String> = Vec::new();
                for d in [2.0, 5.0, 10.0, 20.0, 40.0, 80.0, 160.0] {
                    if d > range {
                        break;
                    }
                    let id = voxel(me - up * (d + 1.0)).id;
                    let name = if id == 0 { "vazio".to_owned() } else { comp::item_name(id) };
                    layers.push(format!("{d:.0} m {name}"));
                }
                vec![format!("Camadas: {}.", layers.join(" · "))]
            }
            "weather" => {
                let day = self.environment.time_s / self.environment.day_period_s().max(1.0);
                let next = self.environment.next_weather(me.to_array(), self.air_at(me, day));
                vec![match next {
                    Some((w, s)) => format!("Tempo agora: {}. Em {:.0} s: {}.", self.environment.weather.label(), s, w.label()),
                    None => format!("Tempo agora: {}. Sem mudança à vista.", self.environment.weather.label()),
                }]
            }
            "air" => {
                let gap = self.environment.hazard_gap();
                let short: Vec<&str> = (0..HAZARDS.len()).filter(|i| gap[*i] > 0).map(|i| HAZARDS[i]).collect();
                vec![format!(
                    "Ar: {:.2} atm, {:.0} °C, O₂ {:.1} kPa. {}",
                    self.outside_atm(),
                    self.environment.temperature_k - 273.15,
                    planet_rules::oxygen_pa(&self.planet) / 1000.0,
                    if short.is_empty() { "O traje cobre tudo.".into() } else { format!("Falta proteção contra {}.", short.join(" e ")) }
                )]
            }
            "dose" => {
                let (dose, rate) = (self.environment.dose_msv, self.environment.radiation_msv_s * self.environment.suit.radiation);
                vec![if rate > 0.0 { format!("Dose {dose:.0} mSv, subindo {:.1} por minuto. Limite seguro em {:.0} min.", rate * 60.0, ((300.0 - dose) / rate / 60.0).max(0.0)) } else { format!("Dose {dose:.0} mSv. Nenhuma fonte aqui.") }]
            }
            "tide" => {
                let flow = self.current_at(me, chunks).length();
                let level = self.generator.sea().map(|s| me.length() - radius - s.1);
                vec![match level {
                    Some(h) if self.swimming => format!("Corrente {flow:.1} m/s, profundidade {:.0} m.", -h.min(0.0)),
                    Some(h) => format!("O mar está {h:.0} m abaixo daqui."),
                    None => "Este mundo não tem mar.".into(),
                }]
            }
            // Shapes and doubt, not names: sound blurs with distance.
            "sonar" => {
                if !self.swimming {
                    return vec!["O sonar só escuta dentro d'água.".into()];
                }
                let bed = (1..=range as i32).map(f64::from).find(|d| voxel(me - up * *d).is_solid());
                let mut lines = vec![bed.map_or_else(|| format!("Fundo além de {range:.0} m."), |d| format!("Fundo a cerca de {:.0} m.", (d / 5.0).round() * 5.0))];
                let mut echoes: Vec<(f64, &crate::simulation::biosphere::Animal)> = living().map(|(_, a)| (a.position.distance(me), a)).filter(|(d, a)| *d < range && a.spawn.water.is_some()).collect();
                echoes.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (d, a) in echoes.into_iter().take(3) {
                    let sure = (100.0 * (1.0 - d / range * 0.7)).round();
                    let form = if a.spawn.species.size_m > 1.5 { "vulto grande" } else { "vulto pequeno" };
                    lines.push(format!("Eco: {form} a uns {:.0} m (certeza {sure:.0}%).", (d / 10.0).ceil() * 10.0));
                }
                lines
            }
            "ruin" | "signal" | "wonder" | "wreck" => {
                let r = &self.generator;
                let found = match what {
                    "ruin" => crate::universe::ruins::nearest_info(r, radius, me, 6).map(|s| (s.0, "Ruína")),
                    "wonder" => crate::universe::wonders::nearest_info(r, radius, me, 4).map(|s| (s.0, "Maravilha")),
                    _ => crate::universe::installations::nearest(r, radius, me, 8000.0).map(|f| (f.at, "Instalação antiga")),
                };
                match found {
                    Some((at, name)) => {
                        if !self.planet_waypoints().any(|(_, p)| p.distance(at) < 30.0) {
                            self.mark_waypoint(at);
                        }
                        vec![format!("{name} {}, marcada na bússola.", self.bearing_text(at))]
                    }
                    None => vec!["Nenhum sinal desse tipo por perto.".into()],
                }
            }
            "world" => {
                let all = crate::fabrication::common_elements(self.planet.seed);
                let top: Vec<String> = all.iter().take(8).map(|(id, share)| format!("{} {:.1}%", crate::fabrication::element_name(*id).unwrap_or_default(), share * 100.0)).collect();
                vec![format!("Rochas deste mundo: {}.", top.join(", "))]
            }
            "study" => {
                let new: Vec<u16> = self.inventory.slots.iter().filter(|s| s.count > 0 && comp::found_in(s.id).is_some() && !self.progress.gear.studied.contains(&s.id)).map(|s| s.id).collect();
                let Some(&id) = new.first() else { return vec!["Nenhuma amostra nova na mochila. Cada mineral e cada material vivo conta uma vez.".into()] };
                let xp = 12 * range.max(1.0) as u32;
                self.progress.gear.studied.push(id);
                self.progress.xp += xp;
                vec![format!("{}: {}. +{xp} de experiência ({} de {} amostras).", comp::item_name(id), comp::get(id).map_or("", |i| i.purpose), self.progress.gear.studied.len(), comp::ids().filter(|i| comp::found_in(*i).is_some()).count())]
            }
            "age" => {
                let fossil = comp::natural("fossil").next().map(|f| f.0);
                let slot = self.inventory.slots.iter().position(|s| s.count > 0 && Some(s.id) == fossil);
                if let Some(slot) = slot {
                    self.inventory.slots[slot].count -= 1;
                    if self.inventory.slots[slot].count == 0 {
                        self.inventory.slots[slot] = Stack::default();
                    }
                    self.progress.xp += 40;
                    let age = 20 + mix64(self.planet.seed ^ self.environment.time_s.to_bits()) % 480;
                    return vec![format!("Fóssil datado: {age} milhões de anos. +40 de experiência.")];
                }
                match crate::universe::ruins::nearest_info(&self.generator, radius, me, 2).filter(|s| s.0.distance(me) < 40.0) {
                    Some((_, _, key)) => vec![format!("Argamassa da ruína: uns {} anos.", 300 + key % 9000)],
                    None => vec!["Traga um fóssil (rocha sedimentar funda) ou vá até uma ruína.".into()],
                }
            }
            "pump" => {
                let wet = self.swimming || voxel(self.eye_position() + self.forward_direction() * 2.5).is_liquid() || voxel(me - up * 1.6).is_liquid();
                if !wet {
                    return vec!["Entre no líquido ou mire nele de perto.".into()];
                }
                self.gain(comp::FIRST + 28);
                self.gain(crate::tools::WATER);
                vec!["Bombeado: sal e água.".into()]
            }
            "gas" => {
                if self.environment.airless {
                    return vec!["Não há ar para colher aqui.".into()];
                }
                let id = if planet_rules::oxygen_pa(&self.planet) > 1000.0 { crate::tools::O2_CANISTER } else { comp::FIRST + 49 };
                self.gain(id);
                vec![format!("Colhido: {}.", comp::item_name(id))]
            }
            "dew" => {
                if self.environment.airless || self.kit.dew > 0.0 {
                    return vec!["O ar não tem água para render agora.".into()];
                }
                self.kit.dew = 45.0;
                self.gain(crate::tools::WATER);
                vec!["Uma medida de água condensada.".into()]
            }
            "net" => {
                let near = living().filter(|(_, a)| a.spawn.species.size_m < 1.0).map(|(i, a)| (a.position.distance(me), i)).filter(|t| t.0 < range).min_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, i)) = near else { return vec![format!("Nenhum animal pequeno a {range:.0} m.")] };
                let (id, at) = (self.biosphere.animals[i].spawn.id, self.biosphere.animals[i].position);
                self.kit.still.insert(id, (8.0, at));
                vec![if self.sample_animal(i) { "Rede: amostra colhida, o animal sai ileso.".into() } else { "Esse animal já deu a amostra dele.".into() }]
            }
            "hook" => {
                let (eye, forward) = (self.eye_position(), self.forward_direction());
                let Some(d) = (2..=(range * 2.0) as i32).map(|i| f64::from(i) * 0.5).find(|d| voxel(eye + forward * *d).is_solid()) else {
                    return vec!["O gancho não alcança nada.".into()];
                };
                let pull = (d * 1.6).clamp(6.0, 18.0);
                self.hands.cable = Some((eye + forward * d, 0.6));
                self.foot_velocity = (forward - up * forward.dot(up)) * pull;
                self.vertical_speed = forward.dot(up) * pull + 4.0;
                self.grounded = false;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut g = Game::new(Planet::generate(42, 0), 7);
        g.mode = Mode::Foot;
        g.inventory.slots = [Stack::default(); crate::inventory::SLOT_COUNT];
        g.inventory.capacity_kg = 500.0;
        g
    }

    fn id(code: &str) -> u16 {
        comp::FIRST + comp::entries().iter().position(|i| i.code == code).expect("in the table") as u16
    }

    fn hold(g: &mut Game, code: &str) -> u16 {
        let id = id(code);
        g.inventory.selected = 0;
        g.inventory.slots[0] = Stack { id, count: 1, wear: 0 };
        id
    }

    #[test]
    fn every_group_of_nature_gives_something_and_rocks_belong_to_one() {
        let g = game();
        let at = g.astronaut - g.astronaut.normalize() * 30.0;
        for block in [1, 26, 279, 11, 20, 10, 27] {
            assert!(!ground_groups(&g, block, at).is_empty(), "{block}");
        }
        assert!(ground_groups(&g, crate::voxel::block::PLANKS, at).is_empty(), "built blocks give nothing");
        let found: usize = (0..4000).map(|roll| g.ground_finds(&ground_groups(&g, 26, at), mix64(roll)).len()).sum();
        assert!((100..4000).contains(&found), "{found}");
    }

    #[test]
    fn worn_pieces_change_the_suit_and_come_back_whole() {
        let mut g = game();
        let suit = hold(&mut g, "TRA-005");
        let kg = g.inventory.capacity_kg;
        assert_eq!(g.use_compendium(), Some(true));
        assert_eq!((g.progress.gear.worn[0], g.inventory.slots[0].count), (suit, 0));
        g.tick_gear(0.1, None);
        g.environment.suit = g.inventory.suit_stats();
        let cold = g.environment.suit.protection[COLD];
        g.dress();
        assert!(g.environment.suit.protection[COLD] > cold);
        hold(&mut g, "TRA-041");
        g.use_compendium();
        g.tick_gear(0.1, None);
        assert!(g.inventory.capacity_kg > kg);
        assert!(g.take_off(5) && g.take_off(0));
        g.tick_gear(0.1, None);
        assert!((g.inventory.capacity_kg - kg).abs() < 1e-9 && g.inventory.carries(suit));
    }

    #[test]
    fn every_consumable_works_when_needed_and_is_not_wasted() {
        for item in comp::entries().iter().filter(|i| i.effects.iter().any(|e| matches!(e, Effect::Use(_)))) {
            if item.effects.iter().any(|e| matches!(e, Effect::Use(Dose::Feed | Dose::Fertilize(_) | Dose::Home | Dose::Resupply))) {
                continue;
            }
            let mut g = game();
            (g.hunger, g.health, g.stamina) = (40.0, 40.0, 20.0);
            (g.environment.oxygen, g.environment.battery, g.environment.dose_msv) = (30.0, 30.0, 90.0);
            g.ship_systems.alignment = 0.3;
            g.inventory.slots[5] = Stack { id: 500, count: 1, wear: 90 };
            hold(&mut g, item.code);
            assert_eq!(g.use_compendium(), Some(true), "{}", item.code);
            assert_ne!(g.inventory.slots[0].id, id(item.code), "{} was not spent", item.code);
        }
        let mut g = game();
        g.health = 100.0;
        hold(&mut g, "MED-002");
        g.use_compendium();
        assert_eq!(g.inventory.slots[0].count, 1, "a bandage is not wasted on the healthy");
    }

    #[test]
    fn guns_spend_ammunition_and_hurt() {
        use crate::simulation::enemies::EnemyKind;
        for item in comp::entries() {
            let Some(Effect::Gun { ammo, hit, damage, .. }) = item.effects.iter().find(|e| matches!(e, Effect::Gun { .. })) else { continue };
            let mut g = game();
            g.environment.battery = 100.0;
            g.swimming = true;
            hold(&mut g, item.code);
            if let Some((ammo, n)) = ammo {
                g.fire_gun(id(item.code), 50.0);
                assert!(g.attack_cooldown > 0.0);
                g.attack_cooldown = 0.0;
                g.inventory.slots[3] = Stack { id: *ammo, count: *n as u16, wear: 0 };
            }
            let at = g.eye_position() + g.forward_direction() * 3.0 - g.astronaut.normalize() * 0.5;
            g.enemies.spawn(EnemyKind::EnforcerMech, at);
            let life = g.enemies.items[0].health;
            g.fire_gun(id(item.code), 50.0);
            assert_eq!(g.inventory.slots[3].count, 0, "{}", item.code);
            let air = ChunkStreamer::new(1, 2, 1000.0, None);
            (0..30).for_each(|_| g.tick_darts(1.0 / 60.0, &air));
            let e = g.enemies.items.first();
            let acted = e.is_none_or(|e| e.health < life || e.disengage > 0.0 || e.knock != DVec3::ZERO) || hit.get(K::Mark) > 0.0;
            assert!(acted, "{} ({damage}) did nothing", item.code);
        }
    }

    #[test]
    fn readings_answer_and_vehicles_hurry() {
        let mut g = game();
        g.environment.battery = 100.0;
        let stream = ChunkStreamer::new(1, 2, g.planet.radius_m, None);
        for item in comp::entries() {
            if let Some(Effect::Scan { what, range, .. }) = item.effects.iter().find(|e| matches!(e, Effect::Scan { .. })) {
                let lines = g.read(what, *range, &stream);
                assert!(*what == "hook" || !lines.is_empty(), "{what}");
            }
        }
        hold(&mut g, "VEI-001");
        g.use_compendium();
        assert!(g.ride_pace().0 > 0.5);
        g.environment.battery = 0.0;
        assert_eq!(g.ride_pace().0, 0.0, "a flat battery stops it");
    }

    #[test]
    fn ship_parts_fill_places_and_mass_and_return_to_the_depot() {
        let mut g = game();
        g.mode = Mode::Mothership;
        let engine = id("PRO-001");
        g.depot.items.insert(engine, 1);
        g.depot.items.insert(id("PRO-002"), 1);
        assert!(g.fit_part(engine) && !g.fit_part(id("PRO-002")), "one engine only");
        g.tick_gear(0.1, None);
        assert!(g.kit.ship.get(K::Thrust) > 0.0);
        assert!(g.strip_part(0) && g.depot.items[&engine] == 1);
    }

    #[test]
    fn the_report_names_the_worst_wound_and_marks_keep_their_names() {
        let mut g = game();
        g.note_wound(Wound::Fall, 5.0);
        g.note_wound(Wound::Bite, 20.0);
        g.note_wound(Wound::Bite, 20.0);
        g.write_report("teste");
        assert!(g.progress.gear.report[1].starts_with("mordidas de animais: 40"), "{:?}", g.progress.gear.report);
        let at = g.astronaut;
        g.mark_waypoint(at);
        g.name_waypoint(at, "mina de ferro");
        assert_eq!(g.waypoint_name(at), Some("mina de ferro"));
        g.set_waypoint_kind(at, 1);
        assert_eq!(g.waypoint_kind(at), 1);
        g.set_waypoint_kind(at, 0);
        assert!(g.progress.gear.mark_kinds.is_empty());
        g.waypoints.clear();
        g.name_waypoint(at, "");
        assert_eq!(g.waypoint_name(at), None);
    }
}

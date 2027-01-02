//! Experience, skill perks, timed effects, field research and expedition goals.
use crate::{inventory::Inventory, tools};
use serde::{Deserialize, Serialize};

pub const MAX_RANK: u8 = 5;
pub const MAX_EXPEDITIONS: usize = 8;
pub const PERKS: [(&str, &str); 4] = [
    ("Minerador", "+15% de velocidade de mineração por nível"),
    ("Conservação", "15% por nível de não gastar a ferramenta"),
    ("Metabolismo", "-10% de fome por nível"),
    ("Estiva", "+4 kg de carga por nível"),
];
pub const CARGO_PERK: usize = 3;
pub const EFFECTS: [&str; 3] = ["Estimulante", "Foco", "Antitóxico"];
pub const EFFECT_SECONDS: f64 = 120.0;
pub const FIRST_POTION: u16 = 560;
pub const STAR_CORE: u16 = 570;

pub const FLAG_CROP: u32 = 1;
pub const FLAG_TAME: u32 = 2;
pub const FLAG_BIRTH: u32 = 4;
pub const FLAG_RUIN: u32 = 8;
pub const FLAG_BOSS: u32 = 16;
pub const FLAG_OXYGEN: u32 = 32;
/// A door was placed: the first shelter of the expedition.
pub const FLAG_BUILD: u32 = 64;
/// Rested in a covered expedition bunk.
pub const FLAG_REST: u32 = 128;
/// Timed a defensive parry against an attacker.
pub const FLAG_PARRY: u32 = 256;
/// Soaked in a restorative mineral thermal spring.
pub const FLAG_THERMAL: u32 = 512;
/// Harvested or grew a crop inside a glass-lit greenhouse.
pub const FLAG_GREENHOUSE: u32 = 1024;
/// Destroyed an autonomous Égide war machine.
pub const FLAG_ROBOT: u32 = 2048;

#[derive(Clone, Copy, Debug)]
pub enum Goal {
    Has(u16),
    Flag(u32),
}

pub const GOALS: [(&str, Goal); 20] = [
    ("Primeira picareta", Goal::Has(500)),
    (
        "Fabricar uma fornalha",
        Goal::Has(crate::voxel::block::FURNACE),
    ),
    ("Fundir ferro", Goal::Has(tools::IRON_INGOT)),
    ("Picareta de aço", Goal::Has(510)),
    ("Encontrar ouro", Goal::Has(tools::GOLD_LUMP)),
    ("Encontrar cristal", Goal::Has(tools::CRYSTAL)),
    ("Picareta de cristal", Goal::Has(520)),
    ("Colher um canteiro", Goal::Flag(FLAG_CROP)),
    ("Domesticar um animal", Goal::Flag(FLAG_TAME)),
    ("Criar um filhote", Goal::Flag(FLAG_BIRTH)),
    ("Saquear uma ruína", Goal::Flag(FLAG_RUIN)),
    ("Forjar o Núcleo Estelar", Goal::Has(STAR_CORE)),
    // New goals go last: saves store completed goals by position.
    ("Derrotar um Colosso Égide", Goal::Flag(FLAG_BOSS)),
    ("Produzir oxigênio", Goal::Flag(FLAG_OXYGEN)),
    ("Construir um abrigo com porta", Goal::Flag(FLAG_BUILD)),
    ("Descansar em leito de abrigo", Goal::Flag(FLAG_REST)),
    ("Aparar um golpe em combate", Goal::Flag(FLAG_PARRY)),
    ("Banhar-se em fonte termal", Goal::Flag(FLAG_THERMAL)),
    ("Cultivar em estufa iluminada", Goal::Flag(FLAG_GREENHOUSE)),
    ("Neutralizar um robô Égide", Goal::Flag(FLAG_ROBOT)),
];
const GOAL_XP: u32 = 25;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub xp: u32,
    pub perks: [u8; 4],
    pub goals: u32,
    pub flags: u32,
    pub effects: [f64; 3],
    /// Anos de calendario decorridos em viagens relativisticas.
    #[serde(default)]
    pub years: f64,
    #[serde(default)]
    pub last_sector: [i64; 3],
    /// Black-box site keys, persisted independently of chest inventories.
    #[serde(default)]
    pub archives: Vec<u64>,
    /// Exobiology phyla read by the scanner.
    #[serde(default)]
    pub phyla: Vec<u16>,
    #[serde(default)]
    pub surveyed_planets: Vec<u64>,
    #[serde(default)]
    pub survey_planet: Option<u64>,
    #[serde(default)]
    pub survey_seconds: f64,
    /// Distinct biome surface ids cataloged via field sampling or geoscans.
    #[serde(default)]
    pub surveyed_biomes: Vec<u16>,
    /// Distinct planet seeds where ruin black-box archives were recovered.
    #[serde(default)]
    pub ruin_planets: Vec<u64>,
    /// Ship 3D printer (Fab-Core) print-head level, 1..=4. Saves from before
    /// the printer load as 0 and are treated as Mk I.
    #[serde(default)]
    pub fab_core: u8,
    /// v9 wonders visited: site keys (one per placed wonder).
    #[serde(default)]
    pub wonder_sites: Vec<u64>,
    /// Catalog numbers (1..=700) of the wonders visited at least once.
    #[serde(default)]
    pub wonder_ids: Vec<u16>,
    /// Vesper walks in her synthetic humanoid body instead of flying as a bat.
    #[serde(default)]
    pub vesper_humanoid: bool,
    /// Modules fitted in that body, by item.
    #[serde(default)]
    pub vesper_modules: Vec<u16>,
    /// Calm from tea, mead or a pipe: slower hunger (seconds left).
    #[serde(default)]
    pub calm: f64,
    /// Crash after a stimulant (tired, slower): seconds left, and seconds
    /// waiting to start when the effect ends.
    #[serde(default)]
    pub crash: f64,
    #[serde(default)]
    pub crash_queue: f64,
    /// Light dependency: rises with each use, fades with time.
    #[serde(default)]
    pub craving: f64,
    /// Toys already played with (bitmask) and the instrument tune position.
    #[serde(default)]
    pub toys: u32,
    #[serde(default)]
    pub melody: u32,
    /// Archaeology: finds brushed out of the ground, pieces in the museum.
    #[serde(default)]
    pub finds: u32,
    #[serde(default)]
    pub museum: Vec<u16>,
    /// Atlas proper names, kept so a name stays unique across reloads.
    #[serde(default)]
    pub gazetteer: crate::universe::atlas::Gazetteer,
    /// Planets left behind and the world clock then (see `game::away`).
    #[serde(default)]
    pub left: Vec<(u64, f64)>,
    /// Plants cut and the world clock then (see `game::regrowth`).
    #[serde(default)]
    pub mowed: Vec<(u64, f64)>,
    /// Planets whose rules Vesper already explained.
    #[serde(default)]
    pub landed: Vec<u64>,
    #[serde(default)]
    pub villages: Vec<crate::simulation::villagers::Village>,
    /// Chest challenges won and the world clock then (see `game::trials`).
    #[serde(default)]
    pub trials: Vec<(u64, f64)>,
    /// Planet globes already pointed out in the ship's corridor.
    #[serde(default)]
    pub globes_seen: usize,
    /// Giants of the sea met so far (see `game::deep`).
    #[serde(default)]
    pub giants: Vec<Giant>,
    /// Land seen from close by, for the map (see `game::explored`).
    #[serde(default)]
    pub explored: crate::game::explored::Explored,
    /// Which way the SSTO points, in the axes of its planet. Zero: an old
    /// save, drawn facing north.
    #[serde(default)]
    pub ship_way: [f64; 3],
    /// The recipe the player pinned (see `game::goal`).
    #[serde(default)]
    pub goal: Option<crate::game::goal::Goal>,
    /// Hunted regions, felled trees and the chronicle (see `ecomemory`).
    #[serde(default)]
    pub memory: crate::ecomemory::Memory,
    /// Field gear in use: extra protection per hazard and seconds left.
    #[serde(default)]
    pub guards: [(u8, f64); 5],
    /// Compendium gear, robots, ship parts and bases (see `game::gear`).
    #[serde(default)]
    pub gear: crate::game::gear::Gear,
    /// What the player is building (see `game::workshop`).
    #[serde(default)]
    pub project: Option<crate::game::workshop::Project>,
    /// Set by `tick` the moment a crash begins (for Vesper).
    #[serde(skip)]
    pub crash_started: bool,
}

/// What is known of one species of giant, learned by watching it alive.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Giant {
    pub species: u64,
    pub planet: u64,
    pub name: String,
    /// Length, decimetres.
    pub length_dm: u16,
    /// Seconds watched from close by.
    pub watched: f32,
    /// How it takes visitors, once seen (`leviathan::Temper` label).
    pub manner: Option<String>,
    /// What it lives on, once seen. Empty in saves from before.
    #[serde(default)]
    pub eats: String,
}

impl Progress {
    /// Guidance follows persistent milestones, not current possession: using
    /// an ingot or placing a furnace must not rewind the player's journey.
    pub fn next_action(&self) -> (&'static str, &'static str) {
        const STEPS: [(usize, &str, &str); 8] = [
            (0, "Coleta e ferramentas", "A picareta de pedra já está na mochila: selecione-a na barra e mine rocha. Se a perder, 3 pedras soltas (F) fazem outra."),
            (1, "Preparar a fundição", "Fabrique uma fornalha; coloque-a no chão para processar minério."),
            (14, "Primeiro abrigo", "Corte troncos e fabrique tábuas. Com elas faça uma porta (e cercas); vidro sai de sedimento + carvão. Coloque a porta numa parede: um abrigo protege à noite e marca sua base."),
            (2, "Primeiro metal", "Minere ferro e carvão. Na fornalha, coloque minério na entrada e carvão no combustível; recolha o lingote."),
            (13, "Oxigênio próprio", "Derreta gelo na fornalha para obter água destilada. Fabrique uma célula de eletrólise (2 cobre + 1 aço) e use a água para recarregar o O₂ do traje com a bateria."),
            (3, "Melhorar ferramentas", "Na mochila faça a estrutura de campo (2 lingotes + 2 tábuas) e monte a Bancada de Montagem (1 estrutura + 2 rochas). Coloque-a e, nela, faça a Forja de Ligas (2 estruturas + 6 lingotes + 4 rochas). Na forja: carcaça de ferramenta (1 lingote + 1 tábua, na mochila) + 3 lingotes = picareta de aço. A impressora da nave-mãe faz as mesmas peças gastando menos ferro."),
            (7, "Alimento renovável", "Encontre uma planta alimentar e colete com F. Plante a semente sobre solo com o botão direito. Na maturidade, o botão direito colhe sem arrancar; mantenha água próxima."),
            (10, "Expedição e arqueologia", "Explore a superfície e saqueie uma ruína. Leve ferramentas, alimento e espaço livre na mochila."),
        ];
        for (goal, title, action) in STEPS {
            if self.goals & (1 << goal) == 0 {
                return (title, action);
            }
        }
        ("Expandir a operação", "Continue coletando, fundindo e construindo. Explore novos locais e consulte os objetivos restantes.")
    }

    /// One short line for the HUD: the current step in a dozen words, or,
    /// once the guided steps are done, the next unfinished goal.
    pub fn short_objective(&self) -> String {
        let (title, _) = self.next_action();
        let short = match title {
            "Coleta e ferramentas" => "Selecione a picareta da mochila e mine rocha",
            "Preparar a fundição" => "Junte 8 rochas, fabrique a fornalha e coloque-a com o botão direito",
            "Primeiro abrigo" => "Corte troncos, faça tábuas e uma porta, e ponha a porta numa parede",
            "Primeiro metal" => "Minério de ferro + carvão na fornalha dão um lingote",
            "Oxigênio próprio" => "Gelo na fornalha vira água; a célula de eletrólise recarrega o O₂",
            "Melhorar ferramentas" => "Lingotes + tábuas: estrutura, bancada, forja e picareta de aço",
            "Alimento renovável" => "Colete uma planta alimentar (F) e plante a semente no solo",
            "Expedição e arqueologia" => "Explore a superfície e saqueie uma ruína",
            _ => "",
        };
        if !short.is_empty() {
            return short.to_string();
        }
        match GOALS.iter().enumerate().find(|(i, _)| self.goals & (1 << i) == 0) {
            Some((_, (name, _))) => format!("Meta: {name} · +{GOAL_XP} XP"),
            None => "Todas as metas cumpridas. Escolha uma estrela nova (N).".to_string(),
        }
    }

    /// How much of the HUD a new player sees: 0 bars and hotbar only,
    /// 1 adds the compass (after the first pickaxe), 2 adds the minimap and
    /// suit telemetry (after the furnace, or any two goals).
    pub fn hud_stage(&self) -> u8 {
        let done = self.goals.count_ones();
        if self.goals & 0b10 != 0 || done >= 2 {
            2
        } else if self.goals & 1 != 0 || done >= 1 {
            1
        } else {
            0
        }
    }

    pub fn level(&self) -> u32 {
        f64::from(self.xp / 20).sqrt() as u32
    }

    pub fn points(&self) -> u32 {
        let spent: u32 = self.perks.iter().map(|r| u32::from(*r)).sum();
        self.level().saturating_sub(spent)
    }

    pub fn buy(&mut self, perk: usize) -> bool {
        if self.points() == 0 || self.perks[perk] >= MAX_RANK {
            return false;
        }
        self.perks[perk] += 1;
        true
    }

    fn rank(&self, perk: usize) -> f64 {
        f64::from(self.perks[perk])
    }

    fn active(&self, effect: usize) -> bool {
        self.effects[effect] > 0.0
    }

    pub fn mining_factor(&self) -> f64 {
        (1.0 + 0.15 * self.rank(0)) * if self.active(1) { 2.0 } else { 1.0 } * if self.crash > 0.0 { 0.85 } else { 1.0 }
    }

    pub fn speed_factor(&self) -> f64 {
        let crash = if self.crash > 0.0 { 0.85 } else { 1.0 };
        if self.active(0) {
            1.35 * crash
        } else {
            crash
        }
    }

    /// Dependency without the substance: tired and restless.
    pub fn withdrawal(&self) -> bool {
        self.craving >= 3.0 && self.effects.iter().all(|e| *e <= 0.0) && self.calm <= 0.0
    }

    pub fn damage_factor(&self) -> f64 {
        if self.active(2) {
            0.5
        } else {
            1.0
        }
    }

    pub fn hunger_factor(&self) -> f64 {
        let calm = if self.calm > 0.0 { 0.6 } else { 1.0 };
        calm * {
        1.0 - 0.1 * self.rank(2)
        }
    }

    /// True when this use should not wear the tool; `roll` is any stable hash.
    pub fn saves_wear(&self, roll: u64) -> bool {
        (roll % 100) as f64 <= 15.0 * self.rank(1) - 1.0
    }

    pub fn cargo_bonus_kg(&self) -> f64 {
        4.0 * self.rank(CARGO_PERK) + self.surveyed_planets.len().min(MAX_EXPEDITIONS) as f64 * 2.0
    }

    /// Suit battery drain multiplier from cataloging distinct planetary biomes
    /// (-4% per 3 biomes, up to -20%).
    pub fn research_battery_factor(&self) -> f64 {
        let tiers = (self.surveyed_biomes.len() / 3).min(5) as f64;
        1.0 - 0.04 * tiers
    }

    /// Geophysical scanner probe depth in meters (64 m base, up to 96 m).
    pub fn scanner_depth(&self) -> i32 {
        64 + (self.surveyed_biomes.len() as i32 / 2).min(32)
    }

    /// Records a newly sampled biome surface id; awards 15 XP once per biome.
    pub fn catalog_biome(&mut self, biome_id: u16) -> bool {
        if biome_id == 0
            || self.surveyed_biomes.len() >= 128
            || self.surveyed_biomes.contains(&biome_id)
        {
            return false;
        }
        self.surveyed_biomes.push(biome_id);
        self.xp += 15;
        true
    }

    /// Two minutes of field work on each of up to eight distinct planets unlock
    /// logistics upgrades. Creative mode and time aboard never count.
    pub fn survey(&mut self, planet: u64, dt: f64) -> bool {
        if self.surveyed_planets.len() >= MAX_EXPEDITIONS
            || self.surveyed_planets.contains(&planet)
            || !dt.is_finite()
            || dt <= 0.0
        {
            return false;
        }
        if self.survey_planet != Some(planet) {
            self.survey_planet = Some(planet);
            self.survey_seconds = 0.0;
        }
        self.survey_seconds += dt.min(0.25);
        if self.survey_seconds < 120.0 {
            return false;
        }
        self.surveyed_planets.push(planet);
        self.survey_seconds = 0.0;
        self.xp += 50;
        true
    }

    pub fn tick(&mut self, dt: f64, inventory: &Inventory) {
        for effect in &mut self.effects {
            *effect = (*effect - dt).max(0.0);
        }
        self.calm = (self.calm - dt).max(0.0);
        self.crash = (self.crash - dt).max(0.0);
        self.craving = (self.craving - dt / 300.0).max(0.0);
        // The bill comes when the stimulant wears off.
        if self.crash_queue > 0.0 && self.effects.iter().all(|e| *e <= 0.0) {
            self.crash += self.crash_queue;
            self.crash_queue = 0.0;
            self.crash_started = true;
        }
        for (index, (_, goal)) in GOALS.iter().enumerate() {
            let bit = 1 << index;
            if self.goals & bit != 0 {
                continue;
            }
            let done = match goal {
                Goal::Has(id) => inventory.slots.iter().any(|s| s.id == *id && s.count > 0),
                Goal::Flag(flag) => self.flags & flag != 0,
            };
            if done {
                self.goals |= bit;
                self.xp += GOAL_XP;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expeditions_reward_distinct_planets_once_and_survive_reload() {
        let mut p = Progress::default();
        for _ in 0..481 {
            p.survey(11, 0.25);
        }
        assert_eq!(p.surveyed_planets, vec![11]);
        assert_eq!(p.xp, 50);
        assert_eq!(p.cargo_bonus_kg(), 2.0);
        for _ in 0..481 {
            assert!(!p.survey(11, 0.25));
        }
        let text = ron::to_string(&p).unwrap();
        let mut p: Progress = ron::from_str(&text).unwrap();
        for _ in 0..481 {
            p.survey(12, 0.25);
        }
        assert_eq!(p.xp, 100);
        assert_eq!(p.cargo_bonus_kg(), 4.0);
    }

    #[test]
    fn guidance_advances_without_rewinding_when_materials_are_used() {
        let mut p = Progress::default();
        let stages = [
            "Coleta e ferramentas",
            "Preparar a fundição",
            "Primeiro abrigo",
            "Primeiro metal",
            "Oxigênio próprio",
            "Melhorar ferramentas",
            "Alimento renovável",
            "Expedição e arqueologia",
        ];
        for (index, stage) in stages.iter().enumerate() {
            assert_eq!(p.next_action().0, *stage);
            let goal = [0, 1, 14, 2, 13, 3, 7, 10][index];
            p.goals |= 1 << goal;
            p.tick(0.0, &Inventory::default());
        }
        assert_eq!(p.next_action().0, "Expandir a operação");
        let saved = ron::to_string(&p).unwrap();
        let restored: Progress = ron::from_str(&saved).unwrap();
        assert_eq!(restored.next_action(), p.next_action());
    }

    #[test]
    fn levels_grant_points_and_perks_cap() {
        let mut p = Progress {
            xp: 20 * 36,
            ..Default::default()
        };
        assert_eq!(p.level(), 6);
        for _ in 0..MAX_RANK {
            assert!(p.buy(0));
        }
        assert!(!p.buy(0), "rank cap");
        assert!(p.buy(1));
        assert!(!p.buy(1), "no points left");
        assert_eq!(p.mining_factor(), 1.75);
    }

    #[test]
    fn goals_pay_once_and_effects_expire() {
        let mut p = Progress::default();
        let mut inventory = Inventory::default();
        inventory.slots[4] = crate::inventory::Stack {
            id: 500,
            count: 1,
            wear: 0,
        };
        p.effects[1] = 1.0;
        p.tick(0.5, &inventory);
        p.tick(0.5, &inventory);
        assert_eq!(p.xp, GOAL_XP);
        assert_eq!(p.mining_factor(), 1.0);
        p.flags |= FLAG_RUIN;
        p.tick(0.1, &inventory);
        assert_eq!(p.xp, GOAL_XP * 2);
    }

    #[test]
    fn wear_saving_scales_with_rank() {
        let mut p = Progress::default();
        assert!((0..100).all(|r| !p.saves_wear(r)));
        p.perks[1] = 2;
        assert_eq!((0..100).filter(|r| p.saves_wear(*r)).count(), 30);
    }
}

#[cfg(test)]
mod onboarding_tests {
    use super::*;

    #[test]
    fn hud_reveals_with_the_first_goals_and_objective_stays_short() {
        let mut p = Progress::default();
        assert_eq!(p.hud_stage(), 0);
        assert!(p.short_objective().contains("picareta"));
        p.goals |= 1;
        assert_eq!(p.hud_stage(), 1);
        assert!(p.short_objective().contains("fornalha"));
        p.goals |= 2;
        assert_eq!(p.hud_stage(), 2);
        p.goals = (1 << GOALS.len()) - 1;
        assert!(p.short_objective().contains("Todas as metas"));
        // Every guided step has a HUD line short enough for one glance.
        for bits in 0..20 {
            let q = Progress { goals: (1 << bits) - 1, ..Progress::default() };
            assert!(q.short_objective().chars().count() <= 90, "{}", q.short_objective());
        }
    }
}

//! Hostile creatures: they appear in darkness, belong to the local biome and
//! are kept in memory only (nothing hostile is ever saved).
use crate::net::{party::Prey, proto::{Harm, MobId, PlayerId}};
use crate::{
    audio::mix::Clip,
    core::seed::mix64,
    tools,
    universe::{biome::BiomeClass, ecology::spawn_cell, ecology::spawn_role, ecology::SpawnRole},
};
use glam::DVec3;

pub const MAX_ENEMIES: usize = 10;
pub const COMBAT_RANGE_M: f64 = 20.0;
const SPAWN_EVERY_S: f64 = 3.0;
const DESPAWN_M: f64 = 72.0;
const ATTACK_M: f64 = 1.8;
/// Seconds a hostile survives beyond DESPAWN_M before being removed.
const DESPAWN_DELAY_S: f64 = 10.0;
const ATTACK_COOLDOWN_S: f64 = 1.1;
const CHARGE_S: f64 = 1.1;
/// How long a charger stands stunned after missing.
const STALL_S: f64 = 1.8;
/// Torso height over the ground above which the astronaut counts as jumping.
const AIRBORNE_M: f64 = crate::core::player::PLAYER_TORSO_HEIGHT_M + 0.35;
/// How far a hostile can notice and chase the astronaut.
pub const SENSE_M: f64 = 30.0;
/// Seconds between two looks, and how long a hunter searches after losing sight.
const LOOK_S: f64 = 0.3;
const TRAIL_S: f64 = 6.0;
/// From the torso of its prey to the head, which shows over low walls.
const HEAD_M: f64 = 0.6;
/// Pursuit wears a creature out: after this long it loses interest and stops
/// attacking even if the astronaut is still in sight.
const CHASE_LIMIT_S: f64 = 16.0;
const DISENGAGE_S: f64 = 12.0;

fn chase_limit(kind: EnemyKind) -> f64 {
    match kind {
        EnemyKind::BastionTurret => 11.0,
        EnemyKind::ScoutDrone | EnemyKind::ScrapHound | EnemyKind::Harpy => 13.0,
        EnemyKind::Wolf | EnemyKind::Spider => 15.0,
        EnemyKind::Guardian | EnemyKind::EnforcerMech => 22.0,
        _ => CHASE_LIMIT_S,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnemyKind {
    Wendigo,
    SandStalker,
    Wolf,
    LavaBeast,
    StoneGolem,
    MeseWraith,
    MudCrawler,
    Spider,
    Ogre,
    /// Autonomous Égide perimeter hover-drone guarding surface ruins & cities.
    ScoutDrone,
    /// Fast quadrupedal mechanical hunter patrolling shattered streets & wrecks.
    ScrapHound,
    /// Heavy bipedal Égide security automaton inside bunkers, labs & vaults.
    EnforcerMech,
    /// Stationary twin-barrel plasma defense turret guarding ruin approaches.
    BastionTurret,
    Guardian,
    /// Keeps its distance, takes aim and falls back when approached.
    Marksman,
    /// Heavy charger: runs in a straight line and stalls when it misses.
    Ram,
    /// Hovers out of reach and dives.
    Harpy,
    FrostWolf,
    DuneScorpion,
    EmberHound,
    RustHusk,
    Wisp,
    TarWeaver,
    CaveBat,
    BogBrute,
    /// War spiders of the Égide: eight legs under a weapon whose shot flies
    /// and goes off for real (see `game::warfare`).
    SpiderCannon,
    SpiderMissile,
    SpiderFlame,
    SpiderCryo,
}

impl EnemyKind {
    #[cfg(test)]
    pub const ALL: [Self; 29] = [
        Self::Wendigo, Self::SandStalker, Self::Wolf, Self::LavaBeast, Self::StoneGolem,
        Self::MeseWraith, Self::MudCrawler, Self::Spider, Self::Ogre, Self::ScoutDrone,
        Self::ScrapHound, Self::EnforcerMech, Self::BastionTurret, Self::Guardian, Self::Marksman,
        Self::Ram, Self::Harpy, Self::FrostWolf, Self::DuneScorpion, Self::EmberHound,
        Self::RustHusk, Self::Wisp, Self::TarWeaver, Self::CaveBat, Self::BogBrute,
        Self::SpiderCannon, Self::SpiderMissile, Self::SpiderFlame, Self::SpiderCryo,
    ];
}

/// Body plan, shared by the drawing code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rig {
    Drone,
    Turret,
    Quadruped,
    Spider,
    WarSpider,
    Biped,
}

pub const fn rig(kind: EnemyKind) -> Rig {
    use EnemyKind::*;
    match kind {
        ScoutDrone | Harpy | Wisp | CaveBat => Rig::Drone,
        BastionTurret => Rig::Turret,
        Wolf | ScrapHound | FrostWolf | EmberHound => Rig::Quadruped,
        Spider | DuneScorpion | TarWeaver => Rig::Spider,
        SpiderCannon | SpiderMissile | SpiderFlame | SpiderCryo => Rig::WarSpider,
        _ => Rig::Biped,
    }
}

/// Flying height over the ground, 0 for walkers.
pub const fn hover_m(kind: EnemyKind) -> f64 {
    match kind {
        EnemyKind::ScoutDrone => 1.5,
        EnemyKind::Harpy => 2.6,
        EnemyKind::Wisp => 1.0,
        EnemyKind::CaveBat => 1.6,
        _ => 0.0,
    }
}

/// Horizontal distance (closest, farthest) a hostile tries to keep.
const fn band(kind: EnemyKind) -> (f64, f64) {
    match kind {
        EnemyKind::ScoutDrone => (0.0, 4.2),
        EnemyKind::Marksman | EnemyKind::SpiderCannon | EnemyKind::SpiderCryo => (7.0, 11.0),
        EnemyKind::SpiderMissile => (10.0, 17.0),
        EnemyKind::SpiderFlame => (3.0, 5.0),
        EnemyKind::Harpy | EnemyKind::CaveBat => (3.0, 5.0),
        _ => (0.0, ATTACK_M * 0.7),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Slam,
    Shot,
    Charge,
    Quake,
}

/// A telegraphed attack: started inside `range`, it lands `windup` seconds later.
#[derive(Clone, Copy)]
pub struct Special {
    pub attack: Move,
    pub range: (f64, f64),
    pub windup: f64,
    pub power: f64,
}

pub fn special(kind: EnemyKind, phase: u8) -> Option<Special> {
    let s = |attack, range, windup, power| Some(Special { attack, range, windup, power });
    match kind {
        EnemyKind::ScoutDrone => s(Move::Shot, (1.8, 7.5), 0.45, 1.0),
        EnemyKind::BastionTurret => s(Move::Shot, (1.8, 10.5), 0.45, 1.0),
        EnemyKind::Marksman => s(Move::Shot, (1.8, 16.0), 0.7, 1.0),
        EnemyKind::SpiderCannon => s(Move::Shot, (4.0, 28.0), 1.0, 1.0),
        EnemyKind::SpiderMissile => s(Move::Shot, (7.0, 30.0), 1.3, 1.0),
        EnemyKind::SpiderFlame => s(Move::Shot, (1.8, 9.0), 0.6, 1.0),
        EnemyKind::SpiderCryo => s(Move::Shot, (4.0, 24.0), 0.8, 1.0),
        EnemyKind::ScrapHound | EnemyKind::EmberHound | EnemyKind::CaveBat => s(Move::Charge, (2.4, 7.0), 0.45, 1.2),
        EnemyKind::Ram => s(Move::Charge, (3.0, 11.0), 0.8, 1.6),
        EnemyKind::Harpy => s(Move::Charge, (2.4, 8.0), 0.6, 1.2),
        // The Colossus changes its main attack with every quarter of its health.
        EnemyKind::Guardian => match phase {
            1 => s(Move::Slam, (0.0, 3.2), 0.7, 1.0),
            2 => s(Move::Shot, (0.0, 14.0), 0.9, 0.75),
            3 => s(Move::Charge, (0.0, 12.0), 0.7, 1.1),
            _ => s(Move::Quake, (0.0, 8.0), 1.0, 1.25),
        },
        _ => None,
    }
}

/// Colossus phase 1..=4 from the health it has left.
pub fn guardian_phase(health: f64) -> u8 {
    let left = (health / spec(EnemyKind::Guardian).health).clamp(0.0, 1.0);
    if left > 0.75 { 1 } else if left > 0.5 { 2 } else if left > 0.25 { 3 } else { 4 }
}

/// Nothing solid between two points, probed through the ground query.
fn clear(ground: &impl Fn(DVec3, f64) -> f64, from: DVec3, to: DVec3) -> bool {
    (1..12).all(|i| {
        let p = from.lerp(to, f64::from(i) / 12.0);
        let r = p.length();
        ground(p / r, r) <= r + 0.3
    })
}

/// Does an eye at `from` see `to`? Finer than `clear`: no wall slips between
/// two samples.
fn visible(ground: &impl Fn(DVec3, f64) -> f64, from: DVec3, to: DVec3) -> bool {
    let n = (from.distance(to) / 0.6).ceil().max(2.0) as u32;
    (1..n).all(|i| {
        let p = from.lerp(to, f64::from(i) / f64::from(n));
        let r = p.length();
        ground(p / r, r) <= r + 0.3
    })
}

pub const fn is_war_spider(kind: EnemyKind) -> bool {
    matches!(rig(kind), Rig::WarSpider)
}

pub const fn is_robot(kind: EnemyKind) -> bool {
    is_war_spider(kind) || matches!(
        kind,
        EnemyKind::ScoutDrone
            | EnemyKind::ScrapHound
            | EnemyKind::EnforcerMech
            | EnemyKind::BastionTurret
            | EnemyKind::Guardian
            | EnemyKind::Marksman
            | EnemyKind::Ram
            | EnemyKind::Harpy
    )
}

pub struct Spec {
    pub name: &'static str,
    pub health: f64,
    pub damage: f64,
    pub speed: f64,
    pub size: f32,
    pub color: [f32; 3],
    pub angry: &'static [Clip],
    pub hurt: &'static [Clip],
    pub xp: u32,
    pub drop: u16,
}

macro_rules! f {
    ($name:literal) => {
        Clip::File($name)
    };
}

pub const fn spec(kind: EnemyKind) -> Spec {
    match kind {
        EnemyKind::Wendigo => Spec {
            name: "Wendigo",
            health: 20.0,
            damage: 9.0,
            speed: 3.6,
            size: 1.5,
            color: [0.72, 0.80, 0.88],
            angry: &[
                f!("creatures/wendigo_angry1.ogg"),
                f!("creatures/wendigo_angry2.ogg"),
            ],
            hurt: &[f!("creatures/wendigo_angry2.ogg")],
            xp: 10,
            drop: tools::MEAT,
        },
        EnemyKind::SandStalker => Spec {
            name: "Espreitador de areia",
            health: 16.0,
            damage: 6.0,
            speed: 3.8,
            size: 1.1,
            color: [0.80, 0.66, 0.38],
            angry: &[
                f!("monsters/mobs_sandmonster.ogg"),
                f!("creatures/asp_angry1.ogg"),
            ],
            hurt: &[f!("creatures/asp_hurt1.ogg")],
            xp: 7,
            drop: tools::COAL_LUMP,
        },
        EnemyKind::Wolf => Spec {
            name: "Lobo ferino",
            health: 10.0,
            damage: 5.0,
            speed: 4.8,
            size: 0.9,
            color: [0.30, 0.34, 0.26],
            angry: &[
                f!("creatures/wolf_angry1.ogg"),
                f!("creatures/wolf_angry2.ogg"),
            ],
            hurt: &[
                f!("creatures/wolf_hurt1.ogg"),
                f!("creatures/wolf_hurt2.ogg"),
            ],
            xp: 6,
            drop: tools::MEAT,
        },
        EnemyKind::LavaBeast => Spec {
            name: "Fera de lava",
            health: 24.0,
            damage: 10.0,
            speed: 2.8,
            size: 1.3,
            color: [0.95, 0.36, 0.08],
            angry: &[
                f!("monsters/mobs_lavaflan.ogg"),
                f!("monsters/mobs_fireball.ogg"),
            ],
            hurt: &[f!("monsters/mobs_lavaflan.ogg")],
            xp: 12,
            drop: tools::COAL_LUMP,
        },
        EnemyKind::StoneGolem => Spec {
            name: "Golem de metal",
            health: 32.0,
            damage: 11.0,
            speed: 2.2,
            size: 1.6,
            color: [0.52, 0.54, 0.58],
            angry: &[f!("monsters/mobs_stonemonster.ogg")],
            hurt: &[f!("monsters/mobs_stonemonster.ogg")],
            xp: 14,
            drop: tools::IRON_LUMP,
        },
        EnemyKind::MeseWraith => Spec {
            name: "Espectro irradiado",
            health: 18.0,
            damage: 8.0,
            speed: 4.0,
            size: 1.2,
            color: [0.62, 0.86, 0.22],
            angry: &[f!("monsters/mobs_mesemonster.ogg")],
            hurt: &[f!("monsters/mobs_mesemonster.ogg")],
            xp: 11,
            drop: 407,
        },
        EnemyKind::MudCrawler => Spec {
            name: "Rastejador de piche",
            health: 20.0,
            damage: 7.0,
            speed: 3.0,
            size: 1.1,
            color: [0.20, 0.16, 0.12],
            angry: &[
                f!("monsters/mobs_dirtmonster.ogg"),
                f!("monsters/mobs_treemonster.ogg"),
            ],
            hurt: &[f!("monsters/mobs_dirtmonster.ogg")],
            xp: 8,
            drop: 401,
        },
        EnemyKind::Spider => Spec {
            name: "Aranha das cavernas",
            health: 12.0,
            damage: 5.0,
            speed: 5.0,
            size: 0.8,
            color: [0.18, 0.08, 0.20],
            angry: &[f!("monsters/mobs_spider.ogg")],
            hurt: &[f!("monsters/mobs_spider.ogg")],
            xp: 6,
            drop: tools::COPPER_LUMP,
        },
        EnemyKind::Ogre => Spec {
            name: "Ogro subterrâneo",
            health: 36.0,
            damage: 13.0,
            speed: 2.4,
            size: 1.9,
            color: [0.34, 0.42, 0.22],
            angry: &[f!("creatures/ogre_angry1.ogg")],
            hurt: &[f!("creatures/ogre_hurt1.ogg")],
            xp: 16,
            drop: tools::GOLD_LUMP,
        },
        EnemyKind::ScoutDrone => Spec {
            name: "Drone Sentinela Égide",
            health: 14.0,
            damage: 5.5,
            speed: 4.4,
            size: 0.95,
            color: [0.76, 0.80, 0.85],
            angry: &[f!("monsters/mobs_mesemonster.ogg")],
            hurt: &[f!("monsters/mobs_stonemonster.ogg")],
            xp: 12,
            drop: tools::ENERGY_CELL,
        },
        EnemyKind::ScrapHound => Spec {
            name: "Cão Mecânico Égide",
            health: 18.0,
            damage: 7.0,
            speed: 5.2,
            size: 1.0,
            color: [0.40, 0.44, 0.49],
            angry: &[f!("monsters/mobs_oerkki.ogg")],
            hurt: &[f!("monsters/mobs_stonemonster.ogg")],
            xp: 14,
            drop: tools::COPPER_INGOT,
        },
        EnemyKind::EnforcerMech => Spec {
            name: "Autômato Executor Égide",
            health: 40.0,
            damage: 12.0,
            speed: 2.7,
            size: 1.85,
            color: [0.24, 0.28, 0.34],
            angry: &[f!("monsters/mobs_stonemonster.ogg")],
            hurt: &[f!("monsters/mobs_stonemonster.ogg")],
            xp: 22,
            drop: tools::IRON_INGOT,
        },
        EnemyKind::BastionTurret => Spec {
            name: "Torreta Bastião Égide",
            health: 30.0,
            damage: 7.5,
            speed: 0.0,
            size: 1.35,
            color: [0.32, 0.36, 0.40],
            angry: &[f!("monsters/mobs_fireball.ogg")],
            hurt: &[f!("monsters/mobs_stonemonster.ogg")],
            xp: 18,
            drop: tools::ENERGY_CELL,
        },
        EnemyKind::Guardian => Spec {
            name: "Colosso Égide da Ruína",
            health: 200.0,
            damage: 16.0,
            speed: 3.0,
            size: 2.6,
            color: [0.46, 0.14, 0.52],
            angry: &[f!("monsters/mobs_dungeonmaster.ogg")],
            hurt: &[f!("monsters/mobs_dungeonmaster.ogg")],
            xp: 80,
            drop: tools::CRYSTAL,
        },
        EnemyKind::Marksman => Spec {
            name: "Atirador Égide",
            health: 20.0,
            damage: 6.5,
            speed: 3.4,
            size: 1.4,
            color: [0.58, 0.62, 0.50],
            xp: 18,
            drop: tools::ENERGY_CELL,
            ..spec(EnemyKind::EnforcerMech)
        },
        EnemyKind::Ram => Spec {
            name: "Aríete Égide",
            health: 48.0,
            damage: 11.0,
            speed: 2.9,
            size: 1.7,
            color: [0.55, 0.30, 0.16],
            xp: 24,
            ..spec(EnemyKind::EnforcerMech)
        },
        EnemyKind::Harpy => Spec {
            name: "Harpia Égide",
            health: 15.0,
            damage: 7.0,
            speed: 4.6,
            size: 1.0,
            color: [0.30, 0.36, 0.52],
            xp: 15,
            ..spec(EnemyKind::ScoutDrone)
        },
        EnemyKind::FrostWolf => Spec {
            name: "Lobo glacial",
            health: 14.0,
            damage: 6.0,
            size: 1.0,
            color: [0.80, 0.88, 0.96],
            xp: 8,
            ..spec(EnemyKind::Wolf)
        },
        EnemyKind::DuneScorpion => Spec {
            name: "Escorpião das dunas",
            health: 18.0,
            damage: 7.0,
            speed: 3.6,
            size: 1.1,
            color: [0.70, 0.48, 0.22],
            xp: 9,
            drop: 401,
            ..spec(EnemyKind::Spider)
        },
        EnemyKind::EmberHound => Spec {
            name: "Cão de brasa",
            health: 16.0,
            damage: 7.0,
            speed: 4.6,
            size: 1.0,
            color: [0.52, 0.14, 0.06],
            xp: 11,
            drop: tools::COAL_LUMP,
            ..spec(EnemyKind::Wolf)
        },
        EnemyKind::RustHusk => Spec {
            name: "Carcaça ferrosa",
            health: 22.0,
            damage: 8.0,
            speed: 3.1,
            size: 1.3,
            color: [0.56, 0.30, 0.16],
            xp: 10,
            ..spec(EnemyKind::StoneGolem)
        },
        EnemyKind::Wisp => Spec {
            name: "Fogo-fátuo irradiado",
            health: 9.0,
            damage: 5.0,
            speed: 4.6,
            size: 0.7,
            color: [0.40, 0.95, 0.60],
            xp: 8,
            ..spec(EnemyKind::MeseWraith)
        },
        EnemyKind::TarWeaver => Spec {
            name: "Tecelã de piche",
            health: 17.0,
            damage: 6.0,
            speed: 4.2,
            size: 1.0,
            color: [0.10, 0.09, 0.12],
            xp: 9,
            drop: 401,
            ..spec(EnemyKind::Spider)
        },
        EnemyKind::CaveBat => Spec {
            name: "Morcego abissal",
            health: 8.0,
            damage: 4.0,
            speed: 5.2,
            size: 0.6,
            color: [0.26, 0.16, 0.24],
            xp: 5,
            drop: tools::MEAT,
            ..spec(EnemyKind::Spider)
        },
        EnemyKind::BogBrute => Spec {
            name: "Bruto do charco",
            health: 26.0,
            damage: 9.0,
            speed: 2.7,
            size: 1.5,
            color: [0.24, 0.36, 0.20],
            xp: 12,
            drop: 401,
            ..spec(EnemyKind::Ogre)
        },
        EnemyKind::SpiderCannon => Spec {
            name: "Aranha de guerra · Canhão",
            health: 70.0,
            damage: 12.0,
            speed: 3.2,
            size: 2.4,
            color: [0.36, 0.40, 0.30],
            xp: 40,
            drop: crate::arsenal::FIRST,
            ..spec(EnemyKind::EnforcerMech)
        },
        EnemyKind::SpiderMissile => Spec {
            name: "Aranha de guerra · Mísseis",
            health: 60.0,
            damage: 12.0,
            speed: 2.8,
            size: 2.6,
            color: [0.30, 0.34, 0.42],
            xp: 45,
            drop: crate::arsenal::MISSILE_FIRST,
            ..spec(EnemyKind::EnforcerMech)
        },
        EnemyKind::SpiderFlame => Spec {
            name: "Aranha de guerra · Lança-chamas",
            health: 65.0,
            damage: 9.0,
            speed: 4.0,
            size: 2.1,
            color: [0.50, 0.22, 0.12],
            xp: 40,
            drop: crate::arsenal::MISSILE_FIRST + 1,
            ..spec(EnemyKind::EnforcerMech)
        },
        EnemyKind::SpiderCryo => Spec {
            name: "Aranha de guerra · Criogênica",
            health: 60.0,
            damage: 9.0,
            speed: 3.2,
            size: 2.2,
            color: [0.50, 0.66, 0.78],
            xp: 40,
            drop: crate::arsenal::MISSILE_FIRST + 2,
            ..spec(EnemyKind::EnforcerMech)
        },
    }
}

pub fn kind_for(class: Option<BiomeClass>, underground: bool, roll: u64) -> EnemyKind {
    if underground {
        return match roll % 4 {
            0 => EnemyKind::Ogre,
            3 => EnemyKind::CaveBat,
            _ => EnemyKind::Spider,
        };
    }
    let (usual, other) = match class {
        Some(BiomeClass::OceanIceWorld | BiomeClass::CryoVolatileWorld) => (EnemyKind::Wendigo, EnemyKind::FrostWolf),
        Some(BiomeClass::HyperAridWorld | BiomeClass::TidalLockedWorld) => (EnemyKind::SandStalker, EnemyKind::DuneScorpion),
        Some(BiomeClass::VolcanicWorld) => (EnemyKind::LavaBeast, EnemyKind::EmberHound),
        Some(BiomeClass::MetallicWorld) => (EnemyKind::StoneGolem, EnemyKind::RustHusk),
        Some(BiomeClass::RadiationWorld) => (EnemyKind::MeseWraith, EnemyKind::Wisp),
        Some(BiomeClass::HydrocarbonWorld | BiomeClass::DenseAtmosphereWorld) => (EnemyKind::MudCrawler, EnemyKind::TarWeaver),
        _ => (EnemyKind::Wolf, EnemyKind::BogBrute),
    };
    if roll % 5 >= 3 { other } else { usual }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub position: DVec3,
    pub health: f64,
    pub cooldown: f64,
    pub growl: f64,
    pub flash: f64,
    pub knock: DVec3,
    /// Seconds spent pursuing the astronaut. Reaching the kind's limit makes
    /// the creature break off the chase for a while.
    pub chase: f64,
    /// Seconds of lost interest left; while positive the enemy idles and does
    /// not attack, even at point-blank range.
    pub disengage: f64,
    /// Seconds spent beyond DESPAWN_M; removal waits for DESPAWN_DELAY_S.
    pub away: f64,
    /// Seconds until a telegraphed attack lands; 0 when none is coming.
    pub windup: f64,
    /// Charge direction and the seconds it still runs.
    pub dash: DVec3,
    pub dash_left: f64,
    /// Colossus phase (1..=4); always 1 for the others.
    pub phase: u8,
    /// Where it last noticed its prey, the seconds it keeps looking there, the
    /// time to the next look and what that look found.
    last: DVec3,
    trail: f64,
    look: f64,
    sees: bool,
    /// Current flying height.
    lift: f64,
    fall: f64,
    /// Belongs to a running challenge: never loses interest or fades.
    pub trial: bool,
    /// Name shared with the other players; 0 until the session gives one.
    pub uid: u64,
    /// Run by another player's machine.
    pub remote: Option<crate::net::track::Track>,
}

/// What a frame of enemy behavior did to the outside world.
#[derive(Default)]
pub struct Outcome {
    /// The last of `items` has just risen from the dark; the caller, who sees
    /// the blocks, may refuse the place.
    pub risen: bool,
    pub damage: f64,
    pub thermal_damage: f64,
    pub battery_drain: f64,
    pub attackers: usize,
    pub last_attacker: Option<usize>,
    /// Angry calls: clips, base volume and where the creature is.
    pub growls: Vec<(&'static [Clip], f32, DVec3)>,
    /// War spiders that let go of their load: who, from where, at what.
    pub launches: Vec<(EnemyKind, DVec3, DVec3)>,
}

/// Walkers climb at most one block per step; a taller rise is a wall and
/// the move is refused (`ground` probing from inside a wall reports a
/// height above the feet, which used to lift creatures through it).
/// Hovering drones fly over. `lift` is the height above ground at `from`.
fn stride(ground: &impl Fn(DVec3, f64) -> f64, from: DVec3, to: DVec3, lift: f64, hover: f64) -> Option<DVec3> {
    let d = to.normalize();
    let feet = from.length() - lift;
    let height = ground(d, feet + 1.5);
    (hover > 0.0 || height - feet <= 1.1).then_some(d * (height + hover))
}

/// Feet height after `dt`: gravity pulls down to `floor`, legs climb to it.
fn settle(feet: f64, floor: f64, fall: &mut f64, gravity: f64, dt: f64) -> f64 {
    if floor >= feet {
        *fall = 0.0;
        return floor.min(feet + 7.0 * dt);
    }
    *fall = (*fall - gravity * dt).max(-50.0);
    let next = feet + *fall * dt;
    if next <= floor {
        *fall = 0.0;
    }
    next.max(floor)
}

pub struct Enemies {
    pub items: Vec<Enemy>,
    /// Other players on foot here, and what these creatures did to them.
    pub prey: Vec<Prey>,
    pub harm: Vec<(PlayerId, Harm)>,
    /// Another player brings the creatures of this area in.
    pub follows: bool,
    timer: f64,
    rng: u64,
}

impl Default for Enemies {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            prey: Vec::new(),
            harm: Vec::new(),
            follows: false,
            timer: SPAWN_EVERY_S,
            rng: 0x5ca1_ab1e,
        }
    }
}

pub struct Surroundings {
    pub player: DVec3,
    pub class: Option<BiomeClass>,
    pub night: bool,
    pub underground: bool,
    pub peaceful: bool,
    /// Planet seed, used to decide whether the astronaut's cell is a hostile
    /// cell. Lifeless planets have no ambient wildlife at all.
    pub seed: u64,
    pub living: bool,
    pub gravity: f64,
    /// Strength left in a shot that reaches the astronaut (time fields).
    pub shot: f64,
    /// How far the astronaut is noticed: half when sneaking, more when loud.
    pub sense_m: f64,
    /// How far the astronaut is heard, metres; rock halves it.
    pub noise: f64,
}

impl Enemies {
    fn roll(&mut self) -> u64 {
        self.rng = mix64(self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15));
        self.rng
    }

    pub fn spawn(&mut self, kind: EnemyKind, position: DVec3) {
        self.items.push(Enemy {
            kind,
            position,
            health: spec(kind).health,
            cooldown: ATTACK_COOLDOWN_S,
            growl: 0.0,
            flash: 0.0,
            knock: DVec3::ZERO,
            chase: 0.0,
            disengage: 0.0,
            away: 0.0,
            windup: 0.0,
            dash: DVec3::ZERO,
            dash_left: 0.0,
            phase: 1,
            last: position,
            trail: 0.0,
            look: 0.0,
            sees: false,
            lift: hover_m(kind),
            fall: 0.0,
            trial: false,
            uid: 0,
            remote: None,
        });
    }

    pub const fn knockback_scale(kind: EnemyKind) -> f64 {
        match kind {
            EnemyKind::BastionTurret => 0.0,
            EnemyKind::Guardian => 0.25,
            EnemyKind::EnforcerMech | EnemyKind::Ram => 0.35,
            _ if is_war_spider(kind) => 0.3,
            EnemyKind::StoneGolem | EnemyKind::Ogre | EnemyKind::BogBrute => 0.45,
            _ => 1.0,
        }
    }

    pub fn near(&self, player: DVec3) -> bool {
        self.items
            .iter()
            .any(|e| e.position.distance(player) < COMBAT_RANGE_M)
    }

    /// Something is close enough to feel but not yet in the fight.
    pub fn stalking(&self, player: DVec3) -> bool {
        !self.near(player) && self.items.iter().any(|e| e.position.distance(player) < COMBAT_RANGE_M * 2.0)
    }

    /// `ground(direction, start_radius)` finds standing height under a point.
    pub fn tick(
        &mut self,
        dt: f64,
        s: &Surroundings,
        ground: impl Fn(DVec3, f64) -> f64,
    ) -> Outcome {
        let mut out = Outcome::default();
        let dark = s.night || s.underground;
        // Ambient hostiles belong to a small, deterministic set of world cells.
        // Fauna cells stay peaceful and dead planets get no wild hostiles at all.
        self.timer -= dt;
        if self.timer <= 0.0 && !self.follows {
            // With company, each arrival picks one of the group.
            let group: Vec<_> = self.prey.iter().filter(|p| p.mine).collect();
            let turn = (self.rng >> 40) as usize % (group.len() + 1);
            let (around, peaceful) = group.get(turn).map_or((s.player, s.peaceful), |p| (p.at, p.peaceful));
            let hostile_cell = s.living && spawn_role(s.seed, spawn_cell(around)) == SpawnRole::Hostile;
            // v10 old growth and bone yards are more dangerous; elsewhere
            // `danger` is exactly 1.0.
            let danger = crate::universe::ecology_v10::danger(s.seed, around, around.length());
            self.timer = SPAWN_EVERY_S / danger.clamp(0.5, 3.0);
            if dark && !peaceful && hostile_cell && self.items.len() < MAX_ENEMIES {
                let roll = self.roll();
                let up = around.normalize();
                let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
                let other = up.cross(side);
                let angle = (roll % 360) as f64 * std::f64::consts::PI / 180.0;
                let distance = 22.0 + ((roll >> 16) % 18) as f64;
                let at = around + (side * angle.cos() + other * angle.sin()) * distance;
                let d = at.normalize();
                let height = ground(d, around.length() + 6.0);
                if (height - around.length()).abs() < 12.0 {
                    let kind = kind_for(s.class, s.underground, roll >> 32);
                    self.spawn(kind, d * height);
                    out.risen = true;
                }
            }
        }
        let roll = self.roll();
        let spots: Vec<(DVec3, f64)> = self.items.iter().map(|e| (e.position, f64::from(spec(e.kind).size))).collect();
        let squad = self.items.iter().filter(|e| is_robot(e.kind)).count() > 1;
        for (idx, e) in self.items.iter_mut().enumerate() {
            let sp = spec(e.kind);
            e.flash = (e.flash - dt).max(0.0);
            e.growl -= dt;
            if let Some(track) = &mut e.remote {
                let to = track.glide(dt).0;
                let moving = to.distance_squared(e.position) > (0.3 * dt).powi(2);
                e.position = to;
                e.windup = (e.windup - dt).max(0.0);
                if moving && e.growl <= 0.0 && to.distance(s.player) < SENSE_M {
                    e.growl = 5.0 + (roll % 7) as f64;
                    out.growls.push((sp.angry, 0.8, e.position));
                }
                continue;
            }
            e.cooldown = (e.cooldown - dt).max(0.0);
            // It minds whoever is nearest.
            let other = self.prey.iter().filter(|p| !p.peaceful && (s.peaceful || p.at.distance_squared(e.position) < s.player.distance_squared(e.position))).min_by(|a, b| a.at.distance_squared(e.position).total_cmp(&b.at.distance_squared(e.position)));
            let (player, peaceful, sense_m, noise) = other.map_or((s.player, s.peaceful, s.sense_m, s.noise), |p| (p.at, false, SENSE_M * if p.crouched { 0.5 } else { 1.0 }, p.vibration * super::exobio::CARRY_M));
            let delta = player - e.position;
            let up = e.position.normalize();
            let distance = delta.length();
            // Pursuit is exhausting: tracking the player builds `chase`, and
            // once the kind's limit is reached the creature loses the trail
            // and idles for a while instead of biting forever.
            // Who is already hunting does not lose a crouching prey so easily.
            let sense = if e.chase > 0.0 { sense_m.max(SENSE_M) } else { sense_m };
            // It follows what it sees or hears; otherwise it goes to the last
            // place it noticed something and looks around there.
            e.look -= dt;
            if e.look <= 0.0 {
                e.look = LOOK_S;
                let eye = e.position + up * (f64::from(sp.size) * 0.7);
                e.sees = distance < ATTACK_M || distance < sense && visible(&ground, eye, player + up * HEAD_M);
            }
            let found = e.trial || e.sees && distance < sense || distance < noise * if e.sees { 1.0 } else { 0.5 };
            if found {
                (e.last, e.trail) = (player, TRAIL_S);
            } else {
                // In the open it just loses interest beyond its senses.
                e.trail = if e.sees { 0.0 } else { (e.trail - dt).max(0.0) };
            }
            let toward = e.last - e.position;
            let flat = toward - up * toward.dot(up);
            if e.trial {
                (e.chase, e.disengage) = (0.0, 0.0);
            }
            if e.disengage > 0.0 {
                e.disengage = (e.disengage - dt).max(0.0);
                e.chase = 0.0;
            } else if !peaceful && e.trail > 0.0 {
                e.chase += dt;
                if e.chase >= chase_limit(e.kind) {
                    e.chase = 0.0;
                    e.disengage = DISENGAGE_S;
                }
            } else {
                e.chase = (e.chase - dt * 0.5).max(0.0);
            }
            // Beyond sensing range the trail goes cold: stop following instead
            // of chasing the astronaut across the whole planet.
            let chasing = e.disengage <= 0.0 && e.trail > 0.0;
            if peaceful || !chasing {
                e.windup = 0.0;
                e.dash_left = 0.0;
            }
            if e.kind == EnemyKind::Guardian && guardian_phase(e.health) > e.phase {
                e.phase = guardian_phase(e.health);
                e.windup = 0.0;
                e.dash_left = 0.0;
                e.cooldown = 1.0;
                e.growl = 0.0;
            }
            let plan = special(e.kind, e.phase);
            let knocked = e.knock.length_squared() > 0.02 && sp.speed > 0.0;
            let mut blow = 0.0;
            let mut ranged = false;
            let mut step = DVec3::ZERO;
            if let (true, Some(plan)) = (e.windup > 0.0, plan) {
                // Winding up: it stands still and glows, so the blow can be read.
                e.windup = (e.windup - dt).max(0.0);
                if e.windup <= 0.0 {
                    e.cooldown = 1.0;
                    let flies = is_war_spider(e.kind);
                    if flies {
                        e.cooldown = 2.4;
                        out.launches.push((e.kind, e.position, player));
                    }
                    let sight = e.position + up * (f64::from(sp.size) * 0.7);
                    let height = player.length() - ground(player.normalize(), player.length());
                    let lands = match plan.attack {
                        Move::Charge => {
                            e.dash = flat.normalize_or_zero();
                            e.dash_left = CHARGE_S;
                            false
                        }
                        Move::Shot => {
                            ranged = true;
                            // What flies does its own harm; the one in another
                            // machine is told of it as of any shot.
                            (!flies || other.is_some()) && distance < plan.range.1 && clear(&ground, sight, player)
                        }
                        Move::Slam => distance < plan.range.1,
                        // Jump to let the shock wave pass underneath.
                        Move::Quake => distance < plan.range.1 && height < AIRBORNE_M,
                    };
                    if lands {
                        blow = plan.power;
                    }
                }
            } else if e.dash_left > 0.0 {
                e.dash_left -= dt;
                if distance < ATTACK_M.max(f64::from(sp.size)) {
                    blow = plan.map_or(1.0, |p| p.power);
                    e.dash_left = 0.0;
                    e.cooldown = ATTACK_COOLDOWN_S;
                } else if e.dash_left <= 0.0 || knocked {
                    e.dash_left = 0.0;
                    e.cooldown = STALL_S;
                } else {
                    step = (e.dash - up * e.dash.dot(up)).normalize_or_zero() * sp.speed * 3.0 * dt;
                }
            } else {
                // Wolves and spiders lunge on final approach.
                let lunge = matches!(e.kind, EnemyKind::Wolf | EnemyKind::FrostWolf | EnemyKind::Spider)
                    && (2.4..6.2).contains(&distance)
                    && e.cooldown <= 0.25;
                let pace = sp.speed * if lunge { 1.65 } else { 1.0 };
                let toward = flat.normalize_or_zero();
                let (near, far) = band(e.kind);
                // After a missed charge, a parry or a spear it stands stunned.
                let mut dir = if !chasing || e.cooldown > ATTACK_COOLDOWN_S {
                    DVec3::ZERO
                } else if flat.length() > far {
                    toward
                } else if flat.length() < near {
                    -toward
                } else {
                    DVec3::ZERO
                };
                // A squad comes from both sides instead of in a line.
                if squad && is_robot(e.kind) && dir != DVec3::ZERO && flat.length() > 4.0 {
                    let side = toward.cross(up) * if idx % 2 == 0 { 0.45 } else { -0.45 };
                    dir = (dir + side).normalize();
                }
                let mut apart = DVec3::ZERO;
                for (j, (at, size)) in spots.iter().enumerate() {
                    let gap = 0.6 * (size + f64::from(sp.size));
                    let away = e.position - *at;
                    let away = away - up * away.dot(up);
                    if j != idx && away.length() < gap {
                        let fallback = up.any_orthonormal_vector() * if idx > j { 1.0 } else { -1.0 };
                        apart += away.try_normalize().unwrap_or(fallback) * (1.0 - away.length() / gap);
                    }
                }
                if sp.speed > 0.0 && !knocked {
                    step = (dir * pace + apart * 2.5) * dt;
                }
                if let Some(plan) = plan.filter(|p| {
                    chasing && found && !peaceful && e.cooldown <= 0.0 && (p.range.0..p.range.1).contains(&distance)
                }) {
                    let sight = e.position + up * (f64::from(sp.size) * 0.7);
                    if plan.attack != Move::Shot || clear(&ground, sight, player) {
                        e.windup = plan.windup;
                    }
                }
            }
            if knocked {
                step = e.knock * dt;
                e.knock *= (-8.0 * dt).exp();
            } else {
                e.knock = DVec3::ZERO;
            }
            let aloft = hover_m(e.kind).min(if e.dash_left > 0.0 { 0.5 } else { f64::MAX });
            let lift = e.lift + (aloft - e.lift).clamp(-6.0 * dt, 6.0 * dt);
            let feet = e.position.length() - e.lift;
            let mut to = stride(&ground, e.position, e.position + step, e.lift, lift);
            if to.is_none() {
                if e.dash_left > 0.0 {
                    e.dash_left = 0.0;
                    e.cooldown = STALL_S;
                } else if knocked {
                    e.knock = DVec3::ZERO;
                } else {
                    // Round the wall, always by the same flank.
                    let side = if idx % 2 == 0 { 1.0 } else { -1.0 };
                    to = [0.8, 1.57].into_iter().find_map(|a| stride(&ground, e.position, e.position + glam::DQuat::from_axis_angle(up, a * side) * step, e.lift, lift));
                }
            }
            let to = to.unwrap_or(e.position);
            let floor = if to == e.position { ground(up, feet) } else { to.length() - lift };
            e.position = to.normalize() * (settle(feet, floor, &mut e.fall, s.gravity, dt) + lift);
            e.lift = lift;
            // Every blow of the Colossus is one of the telegraphed ones.
            if chasing
                && !peaceful
                && blow == 0.0
                && e.windup <= 0.0
                && e.kind != EnemyKind::Guardian
                && distance < ATTACK_M
                && e.cooldown <= 0.0
            {
                e.cooldown = ATTACK_COOLDOWN_S;
                blow = 1.0;
            }
            if let (true, Some(p)) = (blow > 0.0, other) {
                self.harm.push((p.id, Harm {
                    damage: sp.damage * blow,
                    thermal: if matches!(e.kind, EnemyKind::LavaBeast | EnemyKind::EmberHound) { 3.0 } else { 0.0 },
                    battery: match e.kind {
                        EnemyKind::MeseWraith | EnemyKind::Wisp => -2.5,
                        _ => -f64::from(u8::from(ranged)),
                    },
                    // The session fills in who keeps it.
                    attacker: Some((MobId::Enemy(e.uid), 0)),
                    ..Default::default()
                }));
            } else if blow > 0.0 {
                out.damage += sp.damage * blow * if ranged { s.shot } else { 1.0 };
                match e.kind {
                    EnemyKind::LavaBeast | EnemyKind::EmberHound => out.thermal_damage += 3.0,
                    EnemyKind::MeseWraith | EnemyKind::Wisp => out.battery_drain += 2.5,
                    _ if ranged => out.battery_drain += 1.0,
                    _ => {}
                }
                out.attackers += 1;
                out.last_attacker = Some(idx);
            }
            if chasing && e.growl <= 0.0 {
                e.growl = 5.0 + (roll % 7) as f64;
                out.growls.push((sp.angry, 0.8, e.position));
            }
            // Despawn delay: a creature left beyond DESPAWN_M keeps existing
            // for DESPAWN_DELAY_S, so briefly outrunning it does not erase it.
            if distance < DESPAWN_M {
                e.away = 0.0;
            } else {
                e.away += dt;
            }
        }
        // Daylight clears nocturnal wildlife once nobody is fighting them, but
        // autonomous Égide war robots hold their ruin posts day and night.
        let day = !s.night && !s.underground;
        let prey = &self.prey;
        self.items.retain(|e| {
            let far = prey.iter().map(|p| p.at).fold(e.position.distance(s.player), |d, p| d.min(e.position.distance(p)));
            e.trial || e.remote.is_some() || e.away < DESPAWN_DELAY_S && !(day && !is_robot(e.kind) && far > COMBAT_RANGE_M)
        });
        out
    }

    /// Index of the enemy under the crosshair within `reach` meters.
    /// Melee version of `aimed`: a swing sweeps an arc, so the hit window is
    /// wider than a ray (no pixel-hunting while strafing).
    pub fn swept(&self, eye: DVec3, forward: DVec3, reach: f64) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let size = f64::from(spec(e.kind).size);
                let center = e.position + e.position.normalize() * size * 0.5;
                let along = (center - eye).dot(forward);
                let miss = (center - eye - forward * along).length();
                (along > 0.0 && along <= reach + size * 0.3 && miss < 0.85 + size * 0.6).then_some((i, along + miss))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub fn aimed(&self, eye: DVec3, forward: DVec3, reach: f64) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let size = f64::from(spec(e.kind).size);
                let center = e.position + e.position.normalize() * size * 0.5;
                let along = (center - eye).dot(forward);
                let miss = (center - eye - forward * along).length();
                (along > 0.0 && along <= reach && miss < 0.5 + size * 0.45).then_some((i, along))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 1000.0;

    fn around(night: bool, peaceful: bool) -> Surroundings {
        Surroundings {
            player: DVec3::X * R,
            class: Some(BiomeClass::ExoticBiosphere),
            night,
            underground: false,
            peaceful,
            seed: 4242,
            living: true,
                gravity: 32.0,
                shot: 1.0,
                sense_m: SENSE_M,
                noise: 0.0,
        }
    }

    fn flat(_: DVec3, _: f64) -> f64 {
        R
    }

    fn run(e: &mut Enemies, s: &Surroundings, seconds: f64) -> Outcome {
        let mut total = Outcome::default();
        for _ in 0..(seconds * 20.0) as usize {
            let o = e.tick(0.05, s, flat);
            total.damage += o.damage;
        }
        total
    }

    #[test]
    fn creatures_only_appear_in_darkness_and_respect_the_cap() {
        let mut day = Enemies::default();
        run(&mut day, &around(false, false), 30.0);
        assert!(day.items.is_empty());
        let mut night_env = around(true, false);
        let cell = (130_000..130_060)
            .map(|x| (x, 0, 0))
            .find(|c| spawn_role(night_env.seed, *c) == SpawnRole::Hostile)
            .expect("hostile cells exist");
        night_env.player = (DVec3::new(cell.0 as f64, cell.1 as f64, cell.2 as f64)
            + DVec3::splat(0.5))
            * crate::universe::ecology::SPAWN_CELL_M;
        let ground_m = night_env.player.length();
        let mut night = Enemies::default();
        for _ in 0..1200 {
            night.tick(0.05, &night_env, |_, _| ground_m);
        }
        assert!(!night.items.is_empty() && night.items.len() <= MAX_ENEMIES);
    }

    #[test]
    fn lifeless_planets_have_no_ambient_hostiles() {
        let mut nightmare = around(true, false);
        nightmare.living = false;
        let mut e = Enemies::default();
        run(&mut e, &nightmare, 60.0);
        assert!(e.items.is_empty());
        // Scripted garrisons cannot leak in either: spawning is the only gate.
        assert_eq!(run(&mut e, &nightmare, 10.0).damage, 0.0);
    }

    #[test]
    fn hostiles_only_spawn_in_their_own_world_cells() {
        let seed = 4242;
        let cell_in = |want| {
            (130_000..130_060)
                .map(|x| (x, 0, 0))
                .find(|cell| spawn_role(seed, *cell) == want)
                .expect("all roles occur")
        };
        let spawns_in = |cell: (i64, i64, i64)| {
            let player = (DVec3::new(cell.0 as f64, cell.1 as f64, cell.2 as f64)
                + DVec3::splat(0.5))
                * crate::universe::ecology::SPAWN_CELL_M;
            let ground_m = player.length();
            let s = Surroundings {
                player,
                class: Some(BiomeClass::ExoticBiosphere),
                night: true,
                underground: false,
                peaceful: false,
                seed,
                living: true,
                gravity: 32.0,
                shot: 1.0,
                sense_m: SENSE_M,
                noise: 0.0,
            };
            let mut e = Enemies::default();
            for _ in 0..1200 {
                e.tick(0.05, &s, |_, _| ground_m);
            }
            e.items.len()
        };
        assert!(spawns_in(cell_in(SpawnRole::Hostile)) > 0);
        assert_eq!(spawns_in(cell_in(SpawnRole::Fauna)), 0);
    }

    #[test]
    fn pursuit_wears_out_then_the_creature_can_reacquire() {
        let s = around(false, false);
        let at = DVec3::new(R, 10.0, 0.0).normalize() * R;
        let mut e = Enemies::default();
        e.spawn(EnemyKind::Wolf, at);
        assert!(run(&mut e, &s, 3.0).damage > 0.0);
        run(&mut e, &s, 14.0);
        assert!(e.items[0].disengage > 0.0, "the wolf must lose interest");
        assert_eq!(run(&mut e, &s, 8.0).damage, 0.0);
        run(&mut e, &s, 3.0);
        assert!(
            run(&mut e, &s, 3.0).damage > 0.0,
            "it can pick the trail up again"
        );
    }

    #[test]
    fn an_enemy_chases_and_bites_but_not_in_peaceful_mode() {
        let at = DVec3::new(R, 10.0, 0.0).normalize() * R;
        let mut e = Enemies::default();
        e.spawn(EnemyKind::Wolf, at);
        let hurt = run(&mut e, &around(false, false), 6.0);
        assert!(hurt.damage >= spec(EnemyKind::Wolf).damage);
        let mut calm = Enemies::default();
        calm.spawn(EnemyKind::Wolf, at);
        assert_eq!(run(&mut calm, &around(false, true), 6.0).damage, 0.0);
    }

    #[test]
    fn walkers_stop_at_walls_but_climb_one_block() {
        let s = Surroundings { player: DVec3::X * (R + 1.0), ..around(false, false) };
        // A wall across the path, between the wolf (y = 10) and the player (y = 0).
        let wall = |height: f64| move |d: DVec3, _: f64| if (4.0 / R..6.0 / R).contains(&d.y) { R + height } else { R };
        for (height, crosses) in [(1.0, true), (3.0, false)] {
            let mut e = Enemies::default();
            e.spawn(EnemyKind::Wolf, DVec3::new(R, 10.0, 0.0).normalize() * R);
            for _ in 0..120 {
                e.tick(0.05, &s, wall(height));
            }
            let y = e.items[0].position.normalize().y * R;
            assert_eq!(y < 3.0, crosses, "wall {height} m: wolf at y = {y}");
        }
    }

    #[test]
    fn sneaking_halves_the_distance_at_which_a_hunter_notices() {
        for (sense_m, noticed) in [(SENSE_M * 0.5, false), (SENSE_M, true)] {
            let s = Surroundings { sense_m, ..around(true, false) };
            let mut e = alone(EnemyKind::Wolf, 20.0);
            for _ in 0..40 {
                e.tick(0.05, &s, flat);
            }
            assert_eq!(e.items[0].position.distance(at(20.0)) > 1.0, noticed);
        }
    }

    #[test]
    fn a_wall_hides_but_noise_and_memory_give_away() {
        // A house wall between both, from y = 8 to 9, too tall to climb.
        let wall = |d: DVec3, r: f64| if (8.0 / R..9.5 / R).contains(&d.y) && r < R + 6.0 { R + 6.0 } else { R };
        let run = |noise: f64, seen_first: bool| {
            let mut e = alone(EnemyKind::Wolf, 20.0);
            let s = Surroundings { noise, ..around(true, false) };
            if seen_first {
                e.tick(0.05, &s, flat);
            }
            for _ in 0..40 {
                e.tick(0.05, &s, wall);
            }
            e.items[0].position.distance(at(20.0)) > 1.0
        };
        assert!(!run(0.0, false), "silent behind a wall");
        assert!(run(60.0, false), "heard through it");
        assert!(run(0.0, true), "remembered");
    }

    #[test]
    fn a_wolf_falls_off_a_cliff_instead_of_teleporting() {
        let s = Surroundings { noise: 60.0, ..around(false, false) };
        let cliff = |d: DVec3, _: f64| if d.y * R > 6.0 { R + 8.0 } else { R };
        let mut e = Enemies::default();
        e.spawn(EnemyKind::Wolf, DVec3::new(R, 10.0, 0.0).normalize() * (R + 8.0));
        let mut airborne = 0;
        for _ in 0..200 {
            let before = e.items[0].position.length();
            e.tick(0.02, &s, cliff);
            assert!(before - e.items[0].position.length() < 0.6);
            airborne += u32::from(e.items[0].fall < 0.0);
        }
        assert!(airborne > 20 && (e.items[0].position.length() - R).abs() < 0.01);
    }

    #[test]
    fn the_biome_decides_the_creature() {
        assert_eq!(
            kind_for(Some(BiomeClass::CryoVolatileWorld), false, 1),
            EnemyKind::Wendigo
        );
        assert_eq!(
            kind_for(Some(BiomeClass::VolcanicWorld), false, 1),
            EnemyKind::LavaBeast
        );
        assert_eq!(
            kind_for(Some(BiomeClass::VolcanicWorld), true, 1),
            EnemyKind::Spider
        );
    }

    #[test]
    fn aim_finds_the_nearest_target_along_the_ray() {
        let mut e = Enemies::default();
        e.spawn(EnemyKind::Spider, DVec3::new(R, 3.0, 0.0));
        e.spawn(EnemyKind::Spider, DVec3::new(R, 8.0, 0.0));
        let eye = DVec3::new(R, 0.0, 0.0);
        assert_eq!(e.aimed(eye, DVec3::Y, 30.0), Some(0));
        assert_eq!(e.aimed(eye, DVec3::Y, 1.0), None);
        assert_eq!(e.aimed(eye, DVec3::Z, 30.0), None);
    }

    #[test]
    fn every_creature_sound_exists_on_disk() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio");
        for kind in EnemyKind::ALL {
            let s = spec(kind);
            for clip in s.angry.iter().chain(s.hurt) {
                if let Clip::File(name) = clip {
                    assert!(root.join(name).is_file(), "{name}");
                }
            }
            assert!(crate::items::definition(s.drop).is_some());
        }
    }

    fn at(metres: f64) -> DVec3 {
        DVec3::new(R, metres, 0.0).normalize() * R
    }

    fn alone(kind: EnemyKind, metres: f64) -> Enemies {
        let mut e = Enemies::default();
        e.spawn(kind, at(metres));
        e
    }

    #[test]
    fn a_marksman_keeps_its_distance_and_needs_a_clear_line() {
        let s = around(false, false);
        let mut e = alone(EnemyKind::Marksman, 4.0);
        assert!(run(&mut e, &s, 6.0).damage > 0.0);
        assert!(e.items[0].position.distance(s.player) > 6.0, "it fell back");
        // A 3 m wall between them: no shot.
        let mut hidden = alone(EnemyKind::Marksman, 9.0);
        let wall = |d: DVec3, _: f64| if (3.0 / R..5.0 / R).contains(&d.y) { R + 3.0 } else { R };
        let hurt: f64 = (0..120).map(|_| hidden.tick(0.05, &s, wall).damage).sum();
        assert_eq!(hurt, 0.0);
    }

    #[test]
    fn a_ram_charges_in_a_straight_line_and_stalls_when_it_misses() {
        let mut s = around(false, false);
        let mut e = alone(EnemyKind::Ram, 9.0);
        while e.items[0].dash_left <= 0.0 {
            e.tick(0.05, &s, flat);
        }
        // Step aside once the charge has begun.
        s.player = DVec3::new(R, 0.0, 6.0).normalize() * R;
        let mut hurt = 0.0;
        while e.items[0].dash_left > 0.0 {
            hurt += e.tick(0.05, &s, flat).damage;
        }
        assert_eq!(hurt, 0.0, "a sidestep dodges the charge");
        assert!(e.items[0].position.z.abs() < 0.1, "it did not turn");
        let stopped = e.items[0].position;
        run(&mut e, &s, 0.5);
        assert!(e.items[0].position.distance(stopped) < 0.01, "stunned");
        let mut hit = alone(EnemyKind::Ram, 9.0);
        assert!(run(&mut hit, &around(false, false), 5.0).damage > 0.0);
    }

    #[test]
    fn a_harpy_hovers_out_of_reach_and_dives() {
        let mut e = alone(EnemyKind::Harpy, 12.0);
        let s = around(false, false);
        let (mut highest, mut lowest, mut hurt) = (0.0_f64, 9.0_f64, 0.0);
        for _ in 0..200 {
            hurt += e.tick(0.05, &s, flat).damage;
            let height = e.items[0].position.length() - R;
            highest = highest.max(height);
            lowest = lowest.min(height);
        }
        assert!(highest > 2.4 && lowest < 1.0 && hurt > 0.0, "{highest} {lowest} {hurt}");
    }

    #[test]
    fn a_squad_does_not_stack_on_one_spot() {
        let mut e = Enemies::default();
        for _ in 0..4 {
            e.spawn(EnemyKind::EnforcerMech, at(10.0));
        }
        run(&mut e, &around(false, false), 5.0);
        for (i, a) in e.items.iter().enumerate() {
            for b in &e.items[i + 1..] {
                assert!(a.position.distance(b.position) > 0.8);
            }
        }
    }

    #[test]
    fn the_colossus_changes_attack_each_quarter_and_warns_every_time() {
        let full = spec(EnemyKind::Guardian).health;
        let s = around(false, false);
        let mut moves = Vec::new();
        for phase in 1..=4_u8 {
            let mut e = alone(EnemyKind::Guardian, 2.5);
            e.items[0].health = full * (1.0 - 0.25 * f64::from(phase - 1)) - 1.0;
            let mut warned = 0.0_f64;
            let hurt = loop {
                let before = e.items[0].windup;
                let hurt = e.tick(0.05, &s, flat).damage;
                warned = warned.max(before);
                if hurt > 0.0 {
                    break hurt;
                }
            };
            assert!(warned >= 0.6 && hurt > 0.0, "phase {phase} struck without warning");
            assert_eq!(e.items[0].phase, phase);
            moves.push(special(EnemyKind::Guardian, phase).unwrap().attack);
        }
        assert_eq!(moves, [Move::Slam, Move::Shot, Move::Charge, Move::Quake]);
        // Jumping clears the shock wave.
        let mut e = alone(EnemyKind::Guardian, 5.0);
        e.items[0].health = 10.0;
        let mut air = around(false, false);
        air.player = DVec3::X * (R + 2.0);
        assert_eq!(run(&mut e, &air, 3.0).damage, 0.0);
    }

    #[test]
    fn egide_robots_persist_in_daylight_and_turrets_hold_position() {
        let turret_pos = DVec3::new(R, 6.0, 0.0).normalize() * R;
        let drone_pos = DVec3::new(R, 5.0, 2.0).normalize() * R;
        let perimeter = DVec3::new(R, 30.0, 0.0).normalize() * R;
        let mut e = Enemies::default();
        e.spawn(EnemyKind::BastionTurret, turret_pos);
        e.spawn(EnemyKind::ScoutDrone, drone_pos);
        e.spawn(EnemyKind::EnforcerMech, perimeter);
        e.spawn(EnemyKind::Wolf, perimeter);
        let out = run(&mut e, &around(false, false), 4.0);
        // Wolf outside combat range despawns in daylight, while all 3 Égide robots persist.
        assert_eq!(e.items.len(), 3);
        assert!(e.items.iter().all(|i| is_robot(i.kind)));
        assert!(e.items[0].position.distance(turret_pos) < 0.05);
        assert!(out.damage > 0.0);
    }
}

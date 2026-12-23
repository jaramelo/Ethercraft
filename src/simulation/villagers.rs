//! Living, peaceful inhabitants of genetically adapted post-human clades
//! (`Clados Antropogênicos da Diáspora`): Kobolds (`H. draconis`), Goblins
//! (`H. troglodytes`), Gnomos (`H. nanus`), Fadas (`H. volatilis`) and
//! Teriantropos (`H. therian`).
//!
//! Zero extraterrestrial aliens: every villager descends from Earth humans
//! engineered between years 3800 and 5300 to survive extreme colony worlds
//! without spacesuits.
use crate::{
    codices,
    core::seed::{mix64, unit_float},
    tools,
    universe::{
        planet::PlanetGenerator,
        wonders::{self, WonderKind},
    },
};
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Clade {
    Kobold,
    Goblin,
    Gnome,
    Fairy,
    Therian,
}

impl Clade {
    pub const fn from_wonder(kind: WonderKind) -> Option<Self> {
        Some(match kind {
            WonderKind::VillageKobold => Self::Kobold,
            WonderKind::VillageGoblin => Self::Goblin,
            WonderKind::VillageGnome => Self::Gnome,
            WonderKind::VillageFairy => Self::Fairy,
            WonderKind::VillageTherian => Self::Therian,
            _ => return None,
        })
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Kobold => "Kobold · H. draconis",
            Self::Goblin => "Goblin · H. troglodytes",
            Self::Gnome => "Gnomo · H. nanus",
            Self::Fairy => "Fada-Silfo · H. volatilis",
            Self::Therian => "Teriantropo · H. therian",
        }
    }

    pub const fn height_m(self) -> f32 {
        match self {
            Self::Gnome => 1.08,
            Self::Goblin => 1.22,
            Self::Kobold => 1.30,
            Self::Fairy => 1.38,
            Self::Therian => 1.78,
        }
    }

    pub fn dialogue(self, roll: u64) -> &'static str {
        match (self, roll % 4) {
            (Self::Kobold, 0) => "Kobold (H. draconis): «Nossos avós receberam escamas térmicas para minerar mundos quentes sem traje. A Guerra no Céu apagou as naves, mas nossas forjas continuam acesas!»",
            (Self::Kobold, 3) => "Kobold (H. draconis): «Ensopado de forja: carne e cogumelo cozidos na brasa da fornalha. Batemos o tambor enquanto ferve. Traz um amuleto de escamas e a gente te ensina a dança!»",
            (Self::Kobold, 1) => "Kobold (H. draconis): «Cuidado com os zigurates de basalto de Baal-Hadad: a velha seita ligou repetidores da Malha Égide sob os altares.»",
            (Self::Kobold, _) => "Kobold (H. draconis): «Se tiver lingotes ou rações da órbita, trocamos por códices antigos e células térmicas!»",
            (Self::Goblin, 0) => "Goblin (H. troglodytes): «Olhos grandes para túneis escuros e fígado forte contra radiação! Somos tão humanos quanto você, primo das estrelas.»",
            (Self::Goblin, 3) => "Goblin (H. troglodytes): «No porão a gente faz caldo de cogumelo com leite e pinta as paredes com as histórias dos túneis. Máscara de sucata é coisa séria aqui, viu?»",
            (Self::Goblin, 1) => "Goblin (H. troglodytes): «Achamos livros pré-diluvianos nas criptas das antigas catedrais. Os robôs da Égide nunca entram lá embaixo.»",
            (Self::Goblin, _) => "Goblin (H. troglodytes): «Traga metal ou cristal e abrimos nosso estoque do porão!»",
            (Self::Gnome, 0) => "Gnomo (H. nanus): «Em gravidade alta, quem é baixo nunca quebra a coluna. Guardamos os cálculos dos pulsares da Terra desde o Ano 5700.»",
            (Self::Gnome, 3) => "Gnomo (H. nanus): «Pão de mel e chá às cinco, pontualmente: o relógio de engrenagens manda na casa. Música? Lira de cobre, afinada pelos pulsares.»",
            (Self::Gnome, 1) => "Gnomo (H. nanus): «As catedrais ortodoxas, góticas e reformadas guardam relíquias trazidas do berço terrestre antes do Grande Silêncio.»",
            (Self::Gnome, _) => "Gnomo (H. nanus): «Aceitamos cobre, bronze, aço ou ouro em troca de códices técnicos e kits médicos.»",
            (Self::Fairy, 0) => "Fada-Silfo (H. volatilis): «Nossas membranas dorsais foram bioengenheiradas para planar entre as Árvores Colossais de 45 metros.»",
            (Self::Fairy, 3) => "Fada-Silfo (H. volatilis): «Torta silvestre de amora e mirtilo, comida lá no alto das copas. Tocamos flauta de osso ao entardecer e penduramos asas de cristal nos galhos.»",
            (Self::Fairy, 1) => "Fada-Silfo (H. volatilis): «Evite as luas do Protocolo Quimera — sem o satélite inibidor, a biomassa virou carne e osso até o horizonte.»",
            (Self::Fairy, _) => "Fada-Silfo (H. volatilis): «Compartilhe uma ração ou cristal e entregaremos manuscritos preservados no âmbar!»",
            (Self::Therian, 0) => "Teriantropo (H. therian): «Pelagem densa e audição lupina: foi assim que nossas famílias sobreviveram mil invernos sem cápsula criogênica.»",
            (Self::Therian, 3) => "Teriantropo (H. therian): «Carne defumada para o inverno inteiro, e um totem de presas na porta de cada família. Os cantos da caçada a gente canta junto, você vai ouvir.»",
            (Self::Therian, 1) => "Teriantropo (H. therian): «Você veio da Lázaro-09?! Nossos cantos diziam que um astronauta do velho milênio ainda despertaria procurando a Terra.»",
            (Self::Therian, _) => "Teriantropo (H. therian): «Troque conosco [F]: damos provisões, medicamentos e livros sagrados da diáspora.»",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Villager {
    pub id: u64,
    pub clade: Clade,
    pub home: DVec3,
    pub position: DVec3,
    pub heading: f64,
    pub speed: f64,
    pub phase: f64,
    pub fall: f64,
    /// Walked by another player's machine.
    pub remote: Option<crate::net::track::Track>,
}

/// What a village owes to the player's trades.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Village {
    pub site: u64,
    pub trades: u32,
    pub level: u8,
    /// World clock of the last trade or growth.
    pub since: f64,
    /// Trades already made in the current stock period.
    #[serde(default)]
    pub used: (i64, u32),
    /// World clock until which the village pays back a defence.
    #[serde(default)]
    pub thanks: f64,
}

/// Offers stay put, and the shelves are full again, once per period.
pub const RESTOCK_S: f64 = 600.0;
pub const STOCK: u32 = 12;
const THANKS_S: f64 = 1200.0;

pub fn period(clock: f64) -> i64 {
    (clock / RESTOCK_S) as i64
}

/// Trades the village still accepts now.
pub fn stock(villages: &[Village], site: u64, clock: f64) -> u32 {
    let used = villages.iter().find(|v| v.site == site).filter(|v| v.used.0 == period(clock)).map_or(0, |v| v.used.1);
    STOCK.saturating_sub(used)
}

/// Extra units per trade: the village's level, and gratitude.
pub fn bonus(villages: &[Village], site: u64, clock: f64) -> u16 {
    villages.iter().find(|v| v.site == site).map_or(0, |v| u16::from(v.level)) + u16::from(grateful(villages, site, clock))
}

/// Still thanking for a defence: nobody raids it meanwhile.
pub fn grateful(villages: &[Village], site: u64, clock: f64) -> bool {
    villages.iter().any(|v| v.site == site && clock < v.thanks)
}

fn village(villages: &mut Vec<Village>, site: u64, clock: f64) -> &mut Village {
    let i = villages.iter().position(|v| v.site == site).unwrap_or_else(|| {
        villages.push(Village { site, trades: 0, level: 0, since: clock, used: (0, 0), thanks: 0.0 });
        villages.len() - 1
    });
    &mut villages[i]
}

/// Raiders beaten: worth three trades, and better prices for a while.
pub fn defend(villages: &mut Vec<Village>, site: u64, clock: f64) {
    let v = village(villages, site, clock);
    v.trades += 3;
    v.thanks = clock + THANKS_S;
}

/// Trades that unlock each level, and the absence needed to grow.
const TRADES_FOR: [u32; 3] = [2, 5, 9];
const GROWTH_S: f64 = 600.0;

/// Counts a trade; returns the village level.
pub fn record_trade(villages: &mut Vec<Village>, site: u64, clock: f64) -> u8 {
    let v = village(villages, site, clock);
    v.trades += 1;
    v.since = clock;
    let now = period(clock);
    v.used = if v.used.0 == now { (now, v.used.1 + 1) } else { (now, 1) };
    v.level
}

/// The player arrives: a traded-with village grew while they were away.
/// Returns its level and whether it just rose.
pub fn arrive(villages: &mut [Village], site: u64, clock: f64) -> (u8, bool) {
    let Some(v) = villages.iter_mut().find(|v| v.site == site) else {
        return (0, false);
    };
    let ready = TRADES_FOR.get(usize::from(v.level)).is_some_and(|n| v.trades >= *n) && clock - v.since >= GROWTH_S;
    if ready {
        v.level += 1;
        v.since = clock;
    }
    (v.level, ready)
}

#[derive(Default)]
pub struct Villagers {
    pub items: Vec<Villager>,
    pub(crate) active_site: Option<u64>,
    /// Where a village just grew, and its new level; lit by the world tick.
    pub grown: Option<(DVec3, u8)>,
    refresh_timer: f64,
}

pub fn is_trade_good(id: u16) -> bool {
    crate::crafts::is_craft(id)
        || matches!(
        id,
        tools::IRON_INGOT
            | tools::COPPER_INGOT
            | tools::BRONZE_INGOT
            | tools::GOLD_INGOT
            | tools::CRYSTAL
            | tools::RATION
    )
}

/// Deterministic gift returned when trading `offered` with a villager.
pub fn trade_reward(clade: Clade, offered: u16, seed: u64) -> (u16, u16) {
    let h = mix64(seed ^ u64::from(offered) ^ ((clade as u64) * 0x517c_c1b7));
    if matches!(offered, tools::GOLD_INGOT | tools::CRYSTAL) && h % 2 == 0 {
        return (codices::relic_for_hash(h >> 8), 1);
    }
    match h % 5 {
        0 | 1 => (codices::book_for_hash(h >> 12), 1),
        2 => (tools::MEDKIT, 2),
        3 => (
            match clade {
                Clade::Kobold | Clade::Gnome => tools::RTG_CELL,
                Clade::Goblin => tools::ENERGY_CELL,
                Clade::Fairy => crate::voxel::block::HEARTWOOD_AMBER,
                Clade::Therian => tools::COOKED_MEAT,
            },
            if clade == Clade::Goblin { 4 } else { 2 },
        ),
        // The other half of the time: their own regional dish.
        _ if h & 0x100 == 0 => (crate::crafts::regional_dish(clade), 2),
        _ => (tools::RATION, 3),
    }
}

impl Villagers {
    pub fn tick(
        &mut self,
        dt: f64,
        player: DVec3,
        others: &[DVec3],
        time: f64,
        generator: &PlanetGenerator,
        radius: f64,
        mut arrive: impl FnMut(u64) -> (u8, bool),
        ground: impl Fn(DVec3, f64) -> f64,
        blocks: &super::livestock::Ground<impl Fn(DVec3) -> bool, impl Fn(DVec3) -> bool>,
    ) {
        self.refresh_timer -= dt;
        if self.refresh_timer <= 0.0 {
            self.refresh_timer = 1.5;
            let found = wonders::nearest_info(generator, radius, player, 1)
                .filter(|(pos, kind, _)| kind.is_village() && pos.distance(player) < 96.0);
            match found {
                Some((site, kind, site_seed)) => {
                    if self.active_site != Some(site_seed) {
                        self.active_site = Some(site_seed);
                        self.items.clear();
                        if let Some(clade) = Clade::from_wonder(kind) {
                            let up = site.normalize();
                            let ref_v = if up.z.abs() > 0.95 {
                                DVec3::X
                            } else {
                                DVec3::Z
                            };
                            let east = ref_v.cross(up).normalize();
                            let north = up.cross(east);
                            let (level, grew) = arrive(site_seed);
                            if grew {
                                self.grown = Some((site, level));
                            }
                            for i in 0..5 + 2 * u64::from(level) {
                                let vid = mix64(site_seed ^ ((i + 1) * 0x9e37_79b9_7f4a_7c15));
                                let angle = i as f64 * std::f64::consts::TAU / 5.0 + 0.35 + (i / 5) as f64 * 0.6;
                                let dist = 3.2 + unit_float(vid) * 5.5;
                                let d = (site + (east * angle.cos() + north * angle.sin()) * dist)
                                    .normalize();
                                let g = ground(d, site.length() + 8.0);
                                let hover = if clade == Clade::Fairy { 0.45 } else { 0.0 };
                                let pos = d * (g + hover);
                                self.items.push(Villager {
                                    id: vid,
                                    clade,
                                    home: pos,
                                    position: pos,
                                    heading: unit_float(vid >> 8) * std::f64::consts::TAU,
                                    speed: 0.0,
                                    phase: unit_float(vid >> 16) * std::f64::consts::TAU,
                                    fall: 0.0,
                                    remote: None,
                                });
                            }
                        }
                    }
                }
                None => {
                    self.active_site = None;
                    self.items.clear();
                }
            }
        }

        for v in &mut self.items {
            let up = v.position.normalize();
            let ref_v = if up.z.abs() > 0.95 {
                DVec3::X
            } else {
                DVec3::Z
            };
            let east = ref_v.cross(up).normalize();
            let north = up.cross(east);
            if let Some(mut track) = v.remote.filter(|t| t.silence < 1.0) {
                let (to, heading) = track.glide(dt);
                v.speed = to.distance(v.position) / dt.max(1e-6);
                v.phase += v.speed * dt * 4.0;
                (v.position, v.heading, v.remote, v.fall) = (to, heading, Some(track), 0.0);
                continue;
            }
            v.remote = None;
            let to_player = others.iter().chain([&player]).map(|p| *p - v.position).min_by(|a, b| a.length_squared().total_cmp(&b.length_squared())).unwrap_or_default();
            let dist = to_player.length();
            if dist < 4.8 {
                // Stop and face the astronaut politely when conversing.
                let flat = to_player - up * to_player.dot(up);
                if flat.length_squared() > 0.01 {
                    v.heading = super::biosphere::steer_heading(v.heading, flat.dot(east).atan2(flat.dot(north)), dt);
                }
                v.speed = 0.0;
                if v.clade == Clade::Fairy {
                    let g = ground(up, v.position.length() + 2.0);
                    let bob = 0.45 + ((time * 2.8 + v.phase).sin() * 0.16).max(-0.1);
                    v.position = up * (g + bob);
                }
                continue;
            }
            // Goes to a spot near home, stops there, picks another.
            let trip = mix64(v.id ^ (time / 9.0 + (v.id % 9) as f64 / 9.0) as u64);
            let angle = unit_float(trip) * std::f64::consts::TAU;
            let target = v.home + (east * angle.cos() + north * angle.sin()) * (4.0 * unit_float(trip >> 20));
            let delta = target - v.position;
            let flat = delta - up * delta.dot(up);
            let goal = if flat.length() > 0.5 { flat.normalize() } else { DVec3::ZERO };
            let ahead = |heading: f64| east * heading.sin() + north * heading.cos();
            let before = v.position;
            if v.clade == Clade::Fairy {
                if goal != DVec3::ZERO {
                    v.heading = super::biosphere::steer_heading(v.heading, goal.dot(east).atan2(goal.dot(north)), dt);
                }
                let forward = ahead(v.heading);
                let next = (v.position + forward * (1.35 * dt * forward.dot(goal).max(0.0))).normalize();
                let height = ground(next, v.position.length() + 1.0) + 0.45 + (time * 3.0 + v.phase).sin() * 0.14;
                if height - v.position.length() < 1.6 {
                    let r = v.position.length();
                    v.position = next * (r + (height - r) * (1.0 - (-dt * 5.0).exp()));
                }
            } else {
                let body = super::body::Body { half_width: 0.25, height: f64::from(v.clade.height_m()) };
                let frame = super::body::Frame::on_grid(blocks.grid, v.position);
                let side = if v.id & 1 == 0 { 1.0 } else { -1.0 };
                let way = if goal == DVec3::ZERO { goal } else { body.detour(v.position, frame, goal, side, 1.2, &blocks.solid, &blocks.liquid).unwrap_or(DVec3::ZERO) };
                if way != DVec3::ZERO {
                    v.heading = super::biosphere::steer_heading(v.heading, way.dot(east).atan2(way.dot(north)), dt);
                }
                let forward = ahead(v.heading);
                body.walk(&mut v.position, &mut v.fall, frame, forward * (1.05 * forward.dot(way).max(0.0)), blocks.gravity, dt, &blocks.solid);
            }
            let moved = v.position - before;
            v.speed = (moved - up * moved.dot(up)).length() / dt.max(1e-6);
            v.phase += v.speed * dt * 4.0;
        }
    }

    pub fn site(&self) -> Option<u64> {
        self.active_site
    }

    pub fn nearest(&self, player: DVec3, max_dist: f64) -> Option<usize> {
        self.items
            .iter()
            .enumerate()
            .filter(|(_, v)| v.position.distance(player) <= max_dist)
            .min_by(|(_, a), (_, b)| {
                a.position
                    .distance_squared(player)
                    .total_cmp(&b.position.distance_squared(player))
            })
            .map(|(i, _)| i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_village_grows_only_after_trades_and_absence() {
        let mut villages = Vec::new();
        assert_eq!(arrive(&mut villages, 7, 0.0), (0, false));
        for _ in 0..2 {
            assert_eq!(record_trade(&mut villages, 7, 100.0), 0);
        }
        assert_eq!(arrive(&mut villages, 7, 200.0), (0, false), "too soon");
        assert_eq!(arrive(&mut villages, 7, 900.0), (1, true));
        assert_eq!(arrive(&mut villages, 7, 9000.0), (1, false), "needs more trades");
        assert_eq!(arrive(&mut villages, 8, 9000.0), (0, false), "another village");
    }

    #[test]
    fn a_village_runs_out_restocks_and_remembers_who_defended_it() {
        let mut v = Vec::new();
        for _ in 0..STOCK {
            record_trade(&mut v, 7, 100.0);
        }
        assert_eq!((stock(&v, 7, 100.0), stock(&v, 7, 100.0 + RESTOCK_S), stock(&v, 8, 100.0)), (0, STOCK, STOCK));
        defend(&mut v, 7, 100.0);
        assert_eq!((bonus(&v, 7, 200.0), bonus(&v, 7, 100.0 + THANKS_S)), (1, 0));
    }

    #[test]
    fn every_village_clade_speaks_and_trades_valid_items() {
        for kind in [
            WonderKind::VillageKobold,
            WonderKind::VillageGoblin,
            WonderKind::VillageGnome,
            WonderKind::VillageFairy,
            WonderKind::VillageTherian,
        ] {
            let clade = Clade::from_wonder(kind).unwrap();
            assert!(!clade.dialogue(0).is_empty());
            let (gift, count) = trade_reward(clade, tools::GOLD_INGOT, 42);
            assert!(count >= 1 && crate::items::definition(gift).is_some());
        }
    }
}

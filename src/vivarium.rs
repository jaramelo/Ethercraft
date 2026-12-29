//! The biosphere aboard the Lázaro-09: three glass sectors, each with its own
//! climate and food web, stocked with living samples taken on the planets.
//! Time here is the ship's: a cycle is half an hour of play or one year of a
//! voyage. Everything advances in fixed steps, so the same dome fed the same
//! time always ends the same.
use crate::{
    biomatter::{CHITIN, RESIN},
    core::seed::mix64,
    fabrication,
    universe::exobio::{self, look, Act, Home, Id},
};
use serde::{Deserialize, Serialize};

pub const CYCLE_S: f64 = 1800.0;
const STEP: f64 = 0.05;
/// Steps worked per call: a long voyage is spread over a few frames.
const MAX_STEPS: usize = 400;
pub const SECTORS: usize = 3;
pub const PER_SECTOR: usize = 6;
pub const CAPSULES: usize = 6;
/// Cycles of quarantine until a sample's health is known.
pub const QUARANTINE: f64 = 0.2;
/// Share of a full colony that a sample founds, or takes away.
pub const FOUNDERS: f64 = 0.2;
/// A colony this large can spare founders.
pub const SPARE: f64 = 0.5;
/// Resin that cures a sample or a colony.
pub const CURE: u16 = 2;
/// Largest adult the glass holds, metres.
const MAX_SIZE_M: f32 = 3.0;
const LOST: f64 = 0.03;
/// Units a full colony gives per cycle.
const YIELD: f64 = 2.0;
/// Coolant share that each balanced sector gives back to the core.
const RECYCLES: f64 = 0.1;

pub const COST: [(u16, u16); 4] = [
    (fabrication::FILAMENT, 6),
    (fabrication::OPTICAL_GLASS, 2),
    (fabrication::CIRCUIT_BOARD, 2),
    (fabrication::SEALED_VALVES, 2),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Climate {
    #[default]
    Temperate,
    Dry,
    Cold,
    Cave,
    Water,
}

impl Climate {
    pub const ALL: [Self; 5] = [Self::Temperate, Self::Dry, Self::Cold, Self::Cave, Self::Water];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Temperate => "Temperado",
            Self::Dry => "Árido",
            Self::Cold => "Frio",
            Self::Cave => "Caverna",
            Self::Water => "Aquário",
        }
    }

    /// Light of the sector's lamps.
    pub const fn rgb(self) -> [f32; 3] {
        match self {
            Self::Temperate => [0.45, 0.95, 0.50],
            Self::Dry => [1.0, 0.72, 0.36],
            Self::Cold => [0.70, 0.90, 1.0],
            Self::Cave => [0.62, 0.42, 0.95],
            Self::Water => [0.25, 0.60, 1.0],
        }
    }

    /// Colour of the ground laid inside.
    pub const fn soil(self) -> [f32; 3] {
        match self {
            Self::Temperate => [0.20, 0.15, 0.09],
            Self::Dry => [0.62, 0.46, 0.26],
            Self::Cold => [0.80, 0.86, 0.90],
            Self::Cave => [0.16, 0.15, 0.18],
            Self::Water => [0.10, 0.22, 0.34],
        }
    }

    /// How well a kind does here: 1 is home, 0 is death.
    pub fn comfort(self, id: Id) -> f64 {
        let home = exobio::get(id).home;
        let [temperate, dry, cold, cave, water] = match home {
            Home::Any => [0.8, 0.6, 0.6, 0.6, 0.0],
            Home::Plain => [1.0, 0.5, 0.3, 0.0, 0.0],
            Home::Forest => [1.0, 0.0, 0.3, 0.2, 0.0],
            Home::Shore => [0.8, 0.3, 0.0, 0.0, 0.6],
            Home::Sky => [0.8, 0.5, 0.4, 0.0, 0.0],
            Home::Night => [0.7, 0.4, 0.4, 0.9, 0.0],
            Home::Ruin => [0.8, 0.6, 0.3, 0.7, 0.0],
            Home::Bright => [0.6, 1.0, 0.0, 0.0, 0.0],
            Home::Desert | Home::Salt => [0.3, 1.0, 0.0, 0.2, 0.0],
            Home::Volcano => [0.0, 0.8, 0.0, 0.6, 0.0],
            Home::Radiation | Home::Storm => [0.3, 0.8, 0.0, 0.7, 0.0],
            Home::Mountain => [0.6, 0.5, 0.9, 0.3, 0.0],
            Home::Cold | Home::Cryo => [0.0, 0.0, 1.0, 0.3, 0.0],
            Home::Cave => [0.0, 0.0, 0.2, 1.0, 0.0],
            Home::Metal | Home::Anomaly => [0.3, 0.5, 0.2, 0.9, 0.0],
            Home::Sea => [0.0, 0.0, 0.0, 0.0, 1.0],
            Home::Deep | Home::Polar => [0.0, 0.0, 0.0, 0.0, 0.9],
        };
        match self {
            Self::Temperate => temperate,
            Self::Dry => dry,
            Self::Cold => cold,
            Self::Cave => cave,
            Self::Water => water,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Producer,
    Grazer,
    Hunter,
}

impl Role {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Producer => "produtor",
            Self::Grazer => "come os produtores",
            Self::Hunter => "caça",
        }
    }
}

pub fn role(id: Id) -> Role {
    let p = exobio::get(id);
    match (p.hostile(), p.rooted()) {
        (true, _) => Role::Hunter,
        (_, true) => Role::Producer,
        _ => Role::Grazer,
    }
}

/// Why a kind cannot be kept behind glass.
pub fn refusal(id: Id) -> Option<&'static str> {
    let p = exobio::get(id);
    if p.size > MAX_SIZE_M || matches!(p.act, Act::Titan | Act::Worm) {
        Some("é grande demais para a biosfera")
    } else if exobio::profile(id, 0).can_phase_teleport {
        Some("atravessaria o vidro")
    } else {
        None
    }
}

/// Founders of a kind in a capsule of the suit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub id: Id,
    /// The creature it came from.
    pub key: u64,
    /// Planet of origin.
    pub planet: u64,
    /// Cycles of quarantine left; it only runs aboard.
    pub wait: f64,
    pub sick: bool,
}

impl Sample {
    pub fn taken(id: Id, key: u64, planet: u64) -> Self {
        Self { id, key, planet, wait: QUARANTINE, sick: mix64(key ^ planet ^ 0x5349_434b) % 4 == 0 }
    }

    /// None while its health is unknown.
    pub fn healthy(&self) -> Option<bool> {
        (self.wait <= 0.0).then_some(!self.sick)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colony {
    pub id: Id,
    pub planet: u64,
    /// 1 is all that the sector can feed.
    pub n: f64,
    pub sick: bool,
    /// Matter gathered towards the next unit.
    #[serde(default)]
    goods: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sector {
    pub climate: Climate,
    #[serde(default)]
    pub colonies: Vec<Colony>,
    /// It has been in balance once.
    #[serde(default)]
    pub praised: bool,
    /// Cycles that the whole web has been thriving.
    #[serde(default)]
    pub steady: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Lost(Id),
    Balanced(usize),
}

impl Sector {
    pub fn sum(&self, of: Role) -> f64 {
        self.colonies.iter().filter(|c| role(c.id) == of).map(|c| c.n).sum()
    }

    /// The web has held for a whole cycle.
    pub fn balanced(&self) -> bool {
        self.steady >= 1.0
    }

    /// Producers, grazers and hunters all living well and in health.
    fn thrives(&self) -> bool {
        self.colonies.iter().all(|c| !c.sick && c.n > 0.1) && [Role::Producer, Role::Grazer, Role::Hunter].iter().all(|r| self.sum(*r) > 0.2)
    }

    fn step(&mut self, powered: bool) {
        let (mats, herds, packs) = (self.sum(Role::Producer), self.sum(Role::Grazer), self.sum(Role::Hunter));
        let beds = self.colonies.iter().filter(|c| role(c.id) == Role::Producer).count().max(1) as f64;
        let plague = self.colonies.iter().any(|c| c.sick);
        for c in &mut self.colonies {
            let comfort = self.climate.comfort(c.id);
            let mut pace = match role(c.id) {
                Role::Producer => 1.2 * (comfort - c.n) - 0.5 * herds / beds,
                Role::Grazer => 1.1 * comfort * mats / (mats + 0.5) - 0.35 - 0.4 * c.n - 0.7 * packs / (herds + 0.3),
                Role::Hunter => 0.9 * comfort * herds / (herds + 0.4) - 0.35 - 0.4 * c.n,
            };
            // The sick infect the water everyone drinks.
            pace -= if c.sick { 1.3 } else if plague { 0.25 } else { 0.0 };
            // A foreign climate kills by itself.
            pace -= 2.0 * (0.4 - comfort).max(0.0);
            // Without the core there is neither light nor heat.
            pace -= if powered { 0.0 } else { 0.8 };
            c.n = (c.n * (1.0 + pace * STEP)).clamp(0.0, 1.0);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dome {
    pub installed: bool,
    pub sectors: [Sector; SECTORS],
    pub samples: Vec<Sample>,
    /// Cycles lived.
    pub age: f64,
    /// Cycles gone by and not worked out yet.
    pub owed: f64,
}

/// What a colony gives the depot.
fn product(id: Id) -> u16 {
    let p = exobio::get(id);
    if role(id) == Role::Producer {
        RESIN
    } else if p.has(look::SHELL | look::METAL) {
        CHITIN
    } else {
        p.yields.iter().find_map(|z| fabrication::element_item(*z)).unwrap_or(RESIN)
    }
}

impl Dome {
    /// Lets `cycles` go by. `aboard` starts the quarantine of the samples.
    pub fn pass(&mut self, cycles: f64, aboard: bool) {
        if !cycles.is_finite() || cycles <= 0.0 {
            return;
        }
        if self.installed {
            self.owed += cycles;
            if aboard {
                for s in &mut self.samples {
                    s.wait = (s.wait - cycles).max(0.0);
                }
            }
        }
    }

    /// Works out the time owed; returns the matter gathered and the news.
    pub fn advance(&mut self, powered: bool) -> (Vec<(u16, u32)>, Vec<News>) {
        let (mut goods, mut news) = (Vec::new(), Vec::new());
        for _ in 0..MAX_STEPS {
            if self.owed < STEP {
                break;
            }
            self.owed -= STEP;
            self.age += STEP;
            for (i, sector) in self.sectors.iter_mut().enumerate() {
                sector.step(powered);
                sector.colonies.retain(|c| {
                    let lives = c.n >= LOST;
                    if !lives {
                        news.push(News::Lost(c.id));
                    }
                    lives
                });
                sector.steady = if sector.thrives() { sector.steady + STEP } else { 0.0 };
                let balanced = sector.balanced();
                if balanced && !sector.praised {
                    sector.praised = true;
                    news.push(News::Balanced(i));
                }
                for c in &mut sector.colonies {
                    c.goods += c.n * YIELD * STEP * if balanced { 1.5 } else { 1.0 };
                    if c.goods >= 1.0 {
                        c.goods -= 1.0;
                        goods.push((product(c.id), 1));
                    }
                }
            }
        }
        (goods, news)
    }

    /// Coolant that the living sectors clean for the core.
    pub fn recycling(&self) -> f64 {
        if self.installed { self.sectors.iter().filter(|s| s.balanced()).count() as f64 * RECYCLES } else { 0.0 }
    }

    /// Releases sample `i` in a sector.
    pub fn settle(&mut self, i: usize, sector: usize) -> Result<Id, &'static str> {
        let (Some(sample), Some(s)) = (self.samples.get(i).copied(), self.sectors.get_mut(sector)) else {
            return Err("amostra perdida");
        };
        if let Some(c) = s.colonies.iter_mut().find(|c| c.id == sample.id) {
            c.n = (c.n + FOUNDERS).min(1.0);
            c.sick |= sample.sick;
        } else if s.colonies.len() >= PER_SECTOR {
            return Err("o setor está cheio");
        } else {
            s.colonies.push(Colony { id: sample.id, planet: sample.planet, n: FOUNDERS, sick: sample.sick, goods: 0.0 });
        }
        self.samples.remove(i);
        Ok(sample.id)
    }

    /// Takes founders out of a large colony, into a capsule.
    pub fn split(&mut self, sector: usize, colony: usize) -> bool {
        if self.samples.len() >= CAPSULES {
            return false;
        }
        let Some(c) = self.sectors.get_mut(sector).and_then(|s| s.colonies.get_mut(colony)).filter(|c| c.n >= SPARE) else { return false };
        c.n -= FOUNDERS;
        self.samples.push(Sample { id: c.id, key: 0, planet: c.planet, wait: 0.0, sick: c.sick });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(want: Role, climate: Climate) -> impl Iterator<Item = Id> {
        (0..exobio::COUNT as Id).filter(move |id| role(*id) == want && refusal(*id).is_none() && climate.comfort(*id) >= 1.0)
    }

    fn dome(climate: Climate, cast: &[(Role, usize)]) -> Dome {
        let mut d = Dome { installed: true, ..Default::default() };
        d.sectors[0].climate = climate;
        for (want, count) in cast {
            for id in kinds(*want, climate).take(*count) {
                d.samples.push(Sample { id, key: 0, planet: 1, wait: 0.0, sick: false });
                d.settle(0, 0).unwrap();
            }
        }
        d
    }

    fn live(d: &mut Dome, cycles: f64) -> (Vec<(u16, u32)>, Vec<News>) {
        d.pass(cycles, true);
        let mut all = (Vec::new(), Vec::new());
        while d.owed >= STEP {
            let (goods, news) = d.advance(true);
            all.0.extend(goods);
            all.1.extend(news);
        }
        all
    }

    #[test]
    fn every_kind_that_fits_the_glass_has_a_climate_it_likes() {
        for id in (0..exobio::COUNT as Id).filter(|id| refusal(*id).is_none()) {
            assert!(Climate::ALL.iter().any(|c| c.comfort(id) >= 0.8), "{}", exobio::get(id).name);
        }
    }

    #[test]
    fn a_whole_web_settles_in_balance_and_feeds_the_ship() {
        let mut d = dome(Climate::Cave, &[(Role::Producer, 2), (Role::Grazer, 2), (Role::Hunter, 1)]);
        live(&mut d, 0.5);
        assert!(!d.sectors[0].balanced(), "founders alone prove nothing");
        let (goods, news) = live(&mut d, 80.0);
        assert_eq!(d.sectors[0].colonies.len(), 5, "{news:?}");
        assert!(d.sectors[0].balanced(), "{:?}", d.sectors[0]);
        assert_eq!(news, [News::Balanced(0)]);
        assert!(d.recycling() > 0.0 && goods.iter().any(|g| g.0 == RESIN));
        let then: Vec<f64> = d.sectors[0].colonies.iter().map(|c| c.n).collect();
        live(&mut d, 20.0);
        for (c, n) in d.sectors[0].colonies.iter().zip(then) {
            assert!((c.n - n).abs() < 0.03, "still moving after 80 cycles");
        }
    }

    #[test]
    fn hunger_and_the_wrong_climate_empty_a_sector() {
        let mut d = dome(Climate::Cave, &[(Role::Hunter, 1)]);
        assert!(matches!(live(&mut d, 20.0).1[..], [News::Lost(_)]), "a hunter alone starves");
        let mut d = dome(Climate::Cave, &[(Role::Producer, 1), (Role::Grazer, 5)]);
        live(&mut d, 40.0);
        let herds = d.sectors[0].sum(Role::Grazer);
        let mut kept = dome(Climate::Cave, &[(Role::Producer, 1), (Role::Grazer, 2), (Role::Hunter, 1)]);
        live(&mut kept, 40.0);
        assert!(d.sectors[0].sum(Role::Producer) < kept.sectors[0].sum(Role::Producer), "five herds overgraze one mat ({herds})");
        let mut d = dome(Climate::Cave, &[(Role::Producer, 2)]);
        d.sectors[0].climate = Climate::Water;
        live(&mut d, 20.0);
        assert!(d.sectors[0].colonies.is_empty());
    }

    #[test]
    fn a_sick_founder_ruins_the_sector_unless_cured() {
        let mut ill = dome(Climate::Cave, &[(Role::Producer, 2)]);
        let mut well = ill.clone();
        ill.sectors[0].colonies[0].sick = true;
        live(&mut ill, 6.0);
        live(&mut well, 6.0);
        assert!(ill.sectors[0].sum(Role::Producer) < 0.6 * well.sectors[0].sum(Role::Producer));
        let mut s = Sample::taken(1, 9, 9);
        assert_eq!(s.healthy(), None);
        s.wait = 0.0;
        assert!(s.healthy().is_some());
        let sick = (0..4000).filter(|k| Sample::taken(1, *k, 5).sick).count();
        assert!((800..1200).contains(&sick), "{sick}");
    }

    #[test]
    fn a_voyage_ends_as_the_same_time_in_small_pieces() {
        let mut once = dome(Climate::Cave, &[(Role::Producer, 2), (Role::Grazer, 1)]);
        let mut slow = once.clone();
        live(&mut once, 30.0);
        for _ in 0..300 {
            live(&mut slow, 0.1);
        }
        live(&mut slow, 0.02);
        for (a, b) in once.sectors[0].colonies.iter().zip(&slow.sectors[0].colonies) {
            assert!((a.n - b.n).abs() < 1e-3);
        }
        let text = ron::to_string(&once).unwrap();
        assert_eq!(ron::from_str::<Dome>(&text).unwrap().sectors, once.sectors);
    }

    #[test]
    fn only_a_large_colony_spares_founders() {
        let mut d = dome(Climate::Cave, &[(Role::Producer, 1)]);
        assert!(!d.split(0, 0), "still too few");
        live(&mut d, 10.0);
        let before = d.sectors[0].colonies[0].n;
        assert!(d.split(0, 0));
        assert!((before - d.sectors[0].colonies[0].n - FOUNDERS).abs() < 1e-9);
        assert_eq!(d.samples[0].healthy(), Some(true));
    }
}

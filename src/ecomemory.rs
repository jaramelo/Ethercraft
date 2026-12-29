//! What a universe remembers: populations thinned by hunting, trees felled
//! and the chronicle of the expedition. Everything is a note with a date; the
//! state at any later time is worked out from it, so decades between two
//! visits cost nothing. Terrain generation never reads any of this.
use crate::{
    core::seed::mix64,
    stations::StationKey,
    universe::{foodweb::CELL_M, species::FaunaSpecies},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const YEAR_S: f64 = 365.25 * 86_400.0;
/// A thinned population grows back at this rate while the player is around.
const REGROWTH_S: f64 = 1800.0;
/// Years before strangers of a lost kind wander in from the next region.
pub const RECOLONIZE_YEARS: f64 = 40.0;
pub const SETTLERS: f64 = 0.05;
const SETTLERS_PACE: f64 = 0.2;
/// Below this share nobody is left to breed.
const LOST: f64 = 0.03;
/// Years until a felled tree is replaced by a pioneer, and by its own kind.
pub const PIONEER_YEARS: f64 = 4.0;
pub const OLD_GROWTH_YEARS: f64 = 25.0;
const MAX_PATCHES: usize = 1024;
const MAX_STUMPS: usize = 4096;
const MAX_ENTRIES: usize = 400;

/// Share of each kind still alive, by biome and 2 km cell. Absent: untouched.
pub type Thinned = HashMap<PlaceId, Vec<f64>>;
/// Biome surface id and `foodweb` cell.
pub type PlaceId = (u16, [i64; 3]);

pub fn place(biome: u16, at: DVec3) -> PlaceId {
    (biome, (at / CELL_M).floor().as_i64vec3().to_array())
}

/// Share of `niche` alive, and the world clock when that was true.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Loss {
    pub niche: u8,
    pub left: f64,
    pub clock: f64,
}

impl Loss {
    pub fn extinct(&self, clock: f64) -> bool {
        self.left <= 0.0 && (clock - self.clock) / YEAR_S < RECOLONIZE_YEARS
    }

    /// Logistic recovery from the note's date.
    pub fn at(&self, clock: f64) -> f64 {
        let past = (clock - self.clock).max(0.0);
        let (from, pace) = if self.left > 0.0 {
            (self.left, past / REGROWTH_S)
        } else if self.extinct(clock) {
            return 0.0;
        } else {
            (SETTLERS, (past / YEAR_S - RECOLONIZE_YEARS) * SETTLERS_PACE)
        };
        1.0 / (1.0 + (1.0 - from) / from * (-pace).exp())
    }
}

/// One biome of one region, with the kinds that were hunted there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Patch {
    pub planet: u64,
    pub place: PlaceId,
    pub losses: Vec<Loss>,
}

impl Patch {
    pub fn valid(&self) -> bool {
        self.losses.len() <= 64 && self.losses.iter().all(|l| l.clock.is_finite() && (0.0..=1.0).contains(&l.left))
    }
}

/// The foot of a wild tree that was felled.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stump {
    pub key: StationKey,
    pub clock: f64,
    /// Lineage in `arbor::ARBORS`; none for an ordinary tree.
    pub lineage: Option<u8>,
    /// A new tree already stands here.
    pub grown: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub year: f64,
    pub planet: u64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toll {
    Fine,
    /// Less than half is left, for the first time.
    Falling,
    /// That was the last of them here.
    Extinct,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Memory {
    #[serde(default)]
    pub patches: Vec<Patch>,
    #[serde(default)]
    pub stumps: Vec<Stump>,
    #[serde(default)]
    pub chronicle: Vec<Entry>,
    /// Installations the player runs (see `automata`).
    #[serde(default)]
    pub works: Vec<crate::automata::Works>,
    /// Cave provinces this player has walked, by planet (see `underworld`).
    #[serde(default)]
    pub caves: Vec<(u64, PlaceId)>,
    /// Genomes read, banks copied and refuges founded (see `genetics`).
    #[serde(default)]
    pub genetics: crate::genetics::Archive,
    /// Singing mountains tuned or silted (see `game::resonance`).
    #[serde(default)]
    pub organs: Vec<crate::game::resonance::Tuned>,
    /// Beds of abandoned gardens as last laid (see `game::terragarden`).
    #[serde(default)]
    pub gardens: Vec<crate::game::terragarden::Tended>,
    /// Magnetic mountains felt, and what their needles grew.
    #[serde(default)]
    pub surveys: Vec<crate::game::lodestone::Survey>,
    /// Fallen arks met, and how each chunk of them was left.
    #[serde(default)]
    pub arks: Vec<crate::game::hulk::Ark>,
    #[serde(default)]
    pub ark_rooms: Vec<crate::game::hulk::Room>,
    /// Forests taken by a parasite, and up to when each chunk was.
    #[serde(default)]
    pub grips: Vec<crate::game::strangler::Grip>,
    #[serde(default)]
    pub taken: Vec<crate::game::petrify::Crust>,
    /// Land that the rain turned to stone, and up to when.
    #[serde(default)]
    pub crusts: Vec<crate::game::petrify::Crust>,
    /// Hills of ruins whose plaques were read (see `game::tell`).
    #[serde(default)]
    pub annals: Vec<crate::game::tell::Annal>,
    /// Breeds made by choosing parents (see `lineage`).
    #[serde(default)]
    pub breeds: Vec<crate::lineage::Breed>,
    /// Seismographs and weather stations left on the ground (see `sensors`).
    #[serde(default)]
    pub instruments: Vec<crate::sensors::Instrument>,
    /// Stations that mend the land around them (see `restoration`).
    #[serde(default)]
    pub plots: Vec<crate::restoration::Plot>,
    /// Sick land, spores and what is known of them (see `plague`).
    #[serde(default)]
    pub plague: crate::plague::Archive,
    /// Crops of old laboratories studied and contained (see `game::feral`).
    #[serde(default)]
    pub feral: Vec<crate::game::feral::Study>,
    /// Plants of the ship's garden set in the ground (see `memorial`).
    #[serde(default)]
    pub groves: Vec<crate::memorial::Grove>,
    /// Land where nobody hunts or digs (see `reserve`).
    #[serde(default)]
    pub reserves: Vec<crate::reserve::Reserve>,
    /// Excavation maps of old ruins (see `fieldwork`).
    #[serde(default)]
    pub digs: Vec<crate::fieldwork::Dig>,
    /// Cores drilled out of the ground (see `strata`).
    #[serde(default)]
    pub cores: Vec<crate::strata::Core>,
    /// What the portable laboratory wrote down (see `fieldlab`).
    #[serde(default)]
    pub dossiers: Vec<crate::fieldlab::Dossier>,
    /// Remarkable places reached, and how they were (see `game::atlas`).
    #[serde(default)]
    pub atlas: Vec<crate::game::atlas::Place>,
    /// Places Vesper remembers (see `scouting`).
    #[serde(default)]
    pub scenes: Vec<crate::scouting::Scene>,
    /// Years lived aboard, against `Progress::years` outside.
    #[serde(default)]
    pub ship_years: f64,
    /// Trips, worlds seen and messages heard (see `relativity`).
    #[serde(default)]
    pub time: crate::relativity::Archive,
}

/// What one death takes from a region: large animals are few.
fn share(species: &FaunaSpecies) -> f64 {
    (0.02 + 0.05 * species.size_m).clamp(0.03, 0.15)
}

impl Memory {
    pub fn kill(&mut self, planet: u64, species: &FaunaSpecies, niche: u8, at: DVec3, clock: f64) -> Toll {
        self.thin(planet, place(species.biome_id, at), niche, share(species), clock)
    }

    /// Takes the share `cost` out of a population.
    pub fn thin(&mut self, planet: u64, place: PlaceId, niche: u8, cost: f64, clock: f64) -> Toll {
        let i = match self.patches.iter().position(|p| p.planet == planet && p.place == place) {
            Some(i) => i,
            None => {
                self.forget(clock);
                self.patches.push(Patch { planet, place, losses: Vec::new() });
                self.patches.len() - 1
            }
        };
        let losses = &mut self.patches[i].losses;
        let before = losses.iter().find(|l| l.niche == niche).map_or(1.0, |l| l.at(clock));
        let left = before - cost;
        let left = if left < LOST { 0.0 } else { left };
        losses.retain(|l| l.niche != niche);
        losses.push(Loss { niche, left, clock });
        match left {
            0.0 if before > 0.0 => Toll::Extinct,
            l if l < 0.5 && before >= 0.5 => Toll::Falling,
            _ => Toll::Fine,
        }
    }

    /// Drops the regions that recovered, then the oldest ones over the limit.
    fn forget(&mut self, clock: f64) {
        self.patches.retain(|p| p.losses.iter().any(|l| l.at(clock) < 0.98));
        if self.patches.len() >= MAX_PATCHES {
            self.patches.drain(..=self.patches.len() - MAX_PATCHES);
        }
    }

    /// Brings a lost kind back to a region with a few founders.
    pub fn reintroduce(&mut self, planet: u64, place: PlaceId, niche: u8, clock: f64) -> bool {
        let lost = self
            .patches
            .iter_mut()
            .filter(|p| p.planet == planet && p.place == place)
            .flat_map(|p| &mut p.losses)
            .find(|l| l.niche == niche && l.extinct(clock));
        let Some(loss) = lost else { return false };
        *loss = Loss { niche, left: SETTLERS, clock };
        true
    }

    pub fn thinned(&self, planet: u64, clock: f64) -> Thinned {
        self.patches.iter().filter(|p| p.planet == planet).map(|p| (p.place, shares(&p.losses, clock))).collect()
    }

    pub fn fell(&mut self, stump: Stump) {
        self.stumps.retain(|s| s.key != stump.key);
        if self.stumps.len() >= MAX_STUMPS {
            self.stumps.remove(0);
        }
        self.stumps.push(stump);
    }

    pub fn write(&mut self, year: f64, planet: u64, text: String) {
        if self.chronicle.len() >= MAX_ENTRIES {
            self.chronicle.remove(0);
        }
        self.chronicle.push(Entry { year, planet, text });
    }
}

fn shares(losses: &[Loss], clock: f64) -> Vec<f64> {
    let mut left = vec![1.0; losses.iter().map(|l| usize::from(l.niche) + 1).max().unwrap_or(0)];
    for l in losses {
        left[usize::from(l.niche)] = l.at(clock);
    }
    left
}

/// Is an animal site empty for want of its kind? Older universes give each
/// site one fixed kind, so there the losses leave gaps.
pub fn deserted(left: Option<&Vec<f64>>, niche: u8, site: u64) -> bool {
    let share = left.and_then(|l| l.get(usize::from(niche))).copied().unwrap_or(1.0);
    share < 1.0 && crate::core::seed::unit_float(mix64(site ^ 0x4445_5345_5254)) >= share
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{biome::Biome, species};

    fn animal() -> FaunaSpecies {
        species::fauna(5, Biome::from_surface_id(161).unwrap(), 0)
    }

    #[test]
    fn hunting_thins_a_kind_until_it_is_gone_and_only_there() {
        let (mut m, a, at) = (Memory::default(), animal(), DVec3::X * 5.0e6);
        let mut tolls = Vec::new();
        for _ in 0..60 {
            tolls.push(m.kill(5, &a, 0, at, 100.0));
            if tolls.last() == Some(&Toll::Extinct) {
                break;
            }
        }
        assert_eq!(tolls.iter().filter(|t| **t == Toll::Falling).count(), 1);
        assert_eq!(tolls.last(), Some(&Toll::Extinct));
        assert!((6..=34).contains(&tolls.len()), "{}", tolls.len());
        let thin = m.thinned(5, 100.0);
        assert_eq!(thin[&place(161, at)][0], 0.0);
        assert!(!thin.contains_key(&place(161, at + DVec3::Y * 9000.0)) && m.thinned(6, 100.0).is_empty());
    }

    #[test]
    fn populations_recover_in_hours_and_lost_kinds_in_decades() {
        let hurt = Loss { niche: 0, left: 0.4, clock: 0.0 };
        assert!(hurt.at(600.0) > 0.4 && hurt.at(600.0) < 0.6);
        assert!(hurt.at(4.0 * 3600.0) > 0.98);
        let lost = Loss { niche: 0, left: 0.0, clock: 0.0 };
        assert_eq!(lost.at(39.0 * YEAR_S), 0.0);
        assert!(lost.at(45.0 * YEAR_S) < 0.3 && lost.at(90.0 * YEAR_S) > 0.95);
        // A clock that ran backwards (another save) changes nothing.
        assert!((hurt.at(-5.0) - 0.4).abs() < 1e-12);
    }

    #[test]
    fn founders_restart_a_lost_kind() {
        let (mut m, a, at) = (Memory::default(), animal(), DVec3::X * 5.0e6);
        while m.kill(5, &a, 0, at, 0.0) != Toll::Extinct {}
        assert!(!m.reintroduce(5, place(161, at), 1, 1.0), "another kind does not help");
        assert!(m.reintroduce(5, place(161, at), 0, 1.0));
        assert!(!m.reintroduce(5, place(161, at), 0, 2.0), "once");
        let later = m.thinned(5, 4.0 * 3600.0);
        assert!(later[&place(161, at)][0] > 0.9);
    }

    #[test]
    fn notes_are_bounded_and_old_saves_open_empty() {
        let mut m = Memory::default();
        for i in 0..MAX_ENTRIES + 5 {
            m.write(i as f64, 1, String::new());
        }
        assert_eq!((m.chronicle.len(), m.chronicle[0].year), (MAX_ENTRIES, 5.0));
        assert_eq!(ron::from_str::<Memory>("()").unwrap(), Memory::default());
        let text = ron::to_string(&m).unwrap();
        assert_eq!(ron::from_str::<Memory>(&text).unwrap(), m);
    }
}

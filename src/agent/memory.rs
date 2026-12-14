//! What an agent remembers: home, stations it built, where it has been,
//! what it gave up on and every item kind it has ever held.
use crate::voxel::interaction::Cell;
use glam::DVec3;
use std::collections::{BTreeSet, HashMap, HashSet};

/// Sector edge for exploration bookkeeping.
const SECTOR_M: f64 = 24.0;

#[derive(Default)]
pub struct Memory {
    pub home: Option<Cell>,
    /// Built stations by block id.
    pub stations: HashMap<u16, Cell>,
    pub bed: Option<Cell>,
    visited: HashMap<(i64, i64, i64), u32>,
    /// Cells that refused to break or place, with their failure count.
    pub failures: HashMap<Cell, u32>,
    /// Want labels nothing was found for.
    pub gave_up: HashSet<String>,
    gave_up_at: HashMap<String, f64>,
    pub discovered: BTreeSet<u16>,
    /// Material swaps after giving up on one (wood → stone, ...).
    pub substitutes: HashMap<super::blueprint::Mat, super::blueprint::Mat>,
    /// Items thrown away: never walked over to collect again.
    pub dropped: HashSet<u16>,
}

/// Seconds before a given-up want is tried again (stations or tools may
/// have unlocked new ways to get it).
const FORGIVE_S: f64 = 600.0;

fn sector(p: DVec3) -> (i64, i64, i64) {
    let s = p / SECTOR_M;
    (s.x.floor() as i64, s.y.floor() as i64, s.z.floor() as i64)
}

impl Memory {
    pub fn visit(&mut self, p: DVec3) {
        *self.visited.entry(sector(p)).or_insert(0) += 1;
    }

    pub fn visits(&self, p: DVec3) -> u32 {
        self.visited.get(&sector(p)).copied().unwrap_or(0)
    }

    pub fn sectors_seen(&self) -> usize {
        self.visited.len()
    }

    /// Sectors visited more than once (the agent actually dwelt somewhere).
    pub fn sectors_revisited(&self) -> usize {
        self.visited.values().filter(|v| **v > 1).count()
    }

    pub fn fail(&mut self, cell: Cell) -> u32 {
        let n = self.failures.entry(cell).or_insert(0);
        *n += 1;
        *n
    }

    /// Records a want with no way to get it; false if already known.
    pub fn give_up(&mut self, label: String, t: f64) -> bool {
        self.gave_up_at.insert(label.clone(), t);
        self.gave_up.insert(label)
    }

    pub fn forgive(&mut self, t: f64) {
        let old: Vec<String> = self.gave_up_at.iter().filter(|(_, at)| t - **at > FORGIVE_S).map(|(l, _)| l.clone()).collect();
        for label in old {
            self.gave_up_at.remove(&label);
            self.gave_up.remove(&label);
        }
    }

    pub fn hopeless(&self, cell: Cell) -> bool {
        self.failures.get(&cell).is_some_and(|n| *n >= 3)
    }

    /// Records new item kinds; returns the ones seen for the first time.
    pub fn note_items(&mut self, ids: impl Iterator<Item = u16>) -> Vec<u16> {
        ids.filter(|id| *id != 0 && self.discovered.insert(*id)).collect()
    }
}

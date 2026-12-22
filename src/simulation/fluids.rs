//! Finite-volume cellular fluids. Missing/unloaded cells must be blocked by
//! the caller: never silently drain volume into an ungenerated chunk.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Cell = [i64; 3];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FluidKind {
    Brine,
    Methane,
    Acid,
    Nitrogen,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Liquid {
    pub kind: FluidKind,
    pub volume: u8,
}
pub const CAPACITY: u8 = 8;

#[derive(Default, Clone)]
pub struct FluidWorld {
    cells: BTreeMap<Cell, Liquid>,
    /// Last cell served, so more cells than the budget still take turns.
    cursor: Option<Cell>,
}
impl FluidWorld {
    pub fn insert(&mut self, cell: Cell, liquid: Liquid) -> Result<(), &'static str> {
        if liquid.volume == 0 || liquid.volume > CAPACITY {
            return Err("volume must be 1..=8");
        }
        self.cells.insert(cell, liquid);
        Ok(())
    }
    pub fn cells(&self) -> &BTreeMap<Cell, Liquid> {
        &self.cells
    }
    pub fn total_volume(&self) -> u64 {
        self.cells.values().map(|v| u64::from(v.volume)).sum()
    }

    pub fn save(&self, path: &std::path::Path) -> std::io::Result<()> {
        let rows: Vec<_> = self.cells.iter().map(|(c, v)| (*c, *v)).collect();
        crate::core::save_file::write(path, &rows)
    }
    pub fn load(path: &std::path::Path) -> std::io::Result<Self> {
        let rows: Vec<(Cell, Liquid)> = crate::core::save_file::read(path)?;
        let mut world = Self::default();
        for (cell, liquid) in rows {
            world
                .insert(cell, liquid)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        }
        Ok(world)
    }

    fn transfer(&mut self, from: Cell, to: Cell, limit: u8) {
        let Some(source) = self.cells.get(&from).copied() else {
            return;
        };
        let target = self.cells.get(&to).copied();
        if target.is_some_and(|v| v.kind != source.kind) {
            return;
        }
        let stored = target.map_or(0, |v| v.volume);
        let amount = source.volume.min(CAPACITY - stored).min(limit);
        if amount == 0 {
            return;
        }
        self.cells.insert(
            to,
            Liquid {
                kind: source.kind,
                volume: stored + amount,
            },
        );
        if amount == source.volume {
            self.cells.remove(&from);
        } else {
            self.cells.get_mut(&from).unwrap().volume -= amount;
        }
    }

    /// One deterministic bounded tick. Only cells present at tick start act,
    /// so a falling parcel cannot traverse the whole planet in one update.
    /// `down` is one signed grid axis; use `radial_down` for a planet.
    pub fn tick(
        &mut self,
        budget: usize,
        open: impl Fn(Cell) -> bool,
        down: impl Fn(Cell) -> [i64; 3],
    ) {
        use std::ops::Bound::{Excluded, Unbounded};
        let after = self.cursor.map_or(Unbounded, Excluded);
        let sources: Vec<(Cell, u8)> = self
            .cells
            .range((after, Unbounded))
            .chain(self.cells.iter())
            .take(budget.min(self.cells.len()))
            .map(|(c, v)| (*c, v.volume))
            .collect();
        self.cursor = sources.last().map(|(c, _)| *c);
        // Incoming liquid waits for the next tick (outflow capped at the start volume).
        for (source, original) in sources {
            let gravity = down(source);
            assert_eq!(gravity.iter().map(|c| c.abs()).sum::<i64>(), 1);
            let below = std::array::from_fn(|i| source[i] + gravity[i]);
            if open(below) {
                let before = self.cells.get(&source).map_or(0, |v| v.volume);
                self.transfer(source, below, original);
                if self.cells.get(&source).map_or(0, |v| v.volume) < before {
                    continue;
                }
            }
            let axis = gravity.iter().position(|v| *v != 0).unwrap();
            for tangent in 0..3 {
                if tangent == axis {
                    continue;
                }
                for sign in [-1, 1] {
                    let mut neighbor = source;
                    neighbor[tangent] += sign;
                    if !open(neighbor) {
                        continue;
                    }
                    let here = self.cells.get(&source).map_or(0, |v| v.volume);
                    let there = self.cells.get(&neighbor).map_or(0, |v| v.volume);
                    self.transfer(source, neighbor, here.saturating_sub(there) / 2);
                }
            }
        }
    }
}

/// Dominant-axis approximation of gravity toward the planet center.
pub fn radial_down(cell: Cell) -> Cell {
    let axis = (0..3).max_by_key(|i| cell[*i].unsigned_abs()).unwrap();
    let mut direction = [0; 3];
    direction[axis] = if cell[axis] >= 0 { -1 } else { 1 };
    direction
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn falling_and_spreading_conserve_volume() {
        let mut world = FluidWorld::default();
        world
            .insert(
                [0, 2, 0],
                Liquid {
                    kind: FluidKind::Brine,
                    volume: 8,
                },
            )
            .unwrap();
        for _ in 0..10 {
            world.tick(64, |c| c[1] >= 0, |_| [0, -1, 0]);
        }
        assert_eq!(world.total_volume(), 8);
        assert!(world
            .cells()
            .values()
            .all(|v| v.volume > 0 && v.volume <= 8));
    }
    #[test]
    fn every_cell_moves_even_past_the_budget() {
        let mut world = FluidWorld::default();
        let brine = Liquid { kind: FluidKind::Brine, volume: 8 };
        for x in 0..40 {
            world.insert([x, 0, 0], brine).unwrap();
        }
        world.insert([99, 20, 0], brine).unwrap();
        for _ in 0..400 {
            world.tick(8, |c| c[1] >= 0 && (c[0] == 99 || c[1] > 0) && c[2] == 0, |_| [0, -1, 0]);
        }
        assert!(world.cells().keys().all(|c| c[1] == 0));
        assert_eq!(world.total_volume(), 41 * 8);
    }
    #[test]
    fn incompatible_fluids_and_closed_boundaries_do_not_drain() {
        let mut world = FluidWorld::default();
        world
            .insert(
                [0, 1, 0],
                Liquid {
                    kind: FluidKind::Acid,
                    volume: 8,
                },
            )
            .unwrap();
        world
            .insert(
                [0, 0, 0],
                Liquid {
                    kind: FluidKind::Methane,
                    volume: 7,
                },
            )
            .unwrap();
        world.tick(64, |c| c == [0, 0, 0], |_| [0, -1, 0]);
        assert_eq!(world.total_volume(), 15);
        assert_eq!(world.cells()[&[0, 0, 0]].kind, FluidKind::Methane);
        assert_eq!(radial_down([-100, 2, 3]), [1, 0, 0]);
    }
}

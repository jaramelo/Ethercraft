//! Wave function collapse over a small box of tiles: modules with sockets on
//! six sides, tried by least entropy, undone when they contradict. The same
//! seed always gives the same answer, whatever thread asks.
use super::v10::unit;
use crate::core::seed::mix64;
use std::collections::VecDeque;

/// Sides in the order +x, +y, -x, -y, up, down; `d ^ 2` faces `d` for the flat
/// four, `9 - d` for the two others.
pub const SIDES: [[i64; 3]; 6] = [[1, 0, 0], [0, 1, 0], [-1, 0, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

pub const fn facing(d: usize) -> usize {
    if d < 4 { d ^ 2 } else { 9 - d }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Module<K> {
    pub kind: K,
    /// Quarter turns, +x towards +y.
    pub turn: u8,
    /// Two tiles fit when the sockets that meet are equal; 0 is a wall.
    pub sockets: [u8; 6],
    pub weight: f64,
}

/// Every different quarter turn of a module. The weight is shared, so a
/// symmetric piece is not rarer than one with four faces. Sockets above 1 on
/// top or bottom carry the turn, for pieces that go through two storeys.
pub fn turned<K: Copy + PartialEq>(kind: K, flat: [u8; 4], up: bool, down: bool, weight: f64) -> Vec<Module<K>> {
    let mut out: Vec<Module<K>> = Vec::new();
    for turn in 0..4_u8 {
        let mut sockets = [0; 6];
        for (i, s) in flat.iter().enumerate() {
            sockets[(i + usize::from(turn)) % 4] = *s;
        }
        sockets[4] = if up { 1 + turn } else { 0 };
        sockets[5] = if down { 1 + turn } else { 0 };
        if out.iter().all(|m| m.sockets != sockets) {
            out.push(Module { kind, turn, sockets, weight });
        }
    }
    let n = out.len() as f64;
    out.iter_mut().for_each(|m| m.weight /= n);
    out
}

/// A box of tiles; bit `m` of a cell is set while module `m` may stand there.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    size: [i64; 3],
    pub cells: Vec<u128>,
}

/// Choices undone before an attempt is given up.
const UNDO: usize = 200;

impl Wave {
    /// Everything possible, with walls all around the box.
    pub fn new<K>(size: [i64; 3], modules: &[Module<K>]) -> Self {
        assert!(modules.len() <= 128, "a cell holds 128 modules");
        let mut wave = Self { size, cells: vec![0; (size[0] * size[1] * size[2]) as usize] };
        for i in 0..wave.cells.len() {
            let at = wave.at(i);
            wave.cells[i] = mask(modules, |m| (0..6).all(|d| m.sockets[d] == 0 || wave.index(next(at, d)).is_some()));
        }
        wave
    }

    pub fn index(&self, at: [i64; 3]) -> Option<usize> {
        (0..3).all(|k| (0..self.size[k]).contains(&at[k])).then(|| (at[0] + self.size[0] * (at[1] + self.size[1] * at[2])) as usize)
    }

    pub fn at(&self, i: usize) -> [i64; 3] {
        let i = i as i64;
        [i % self.size[0], i / self.size[0] % self.size[1], i / (self.size[0] * self.size[1])]
    }

    /// Keeps only the modules that pass; false if none is left.
    pub fn only<K>(&mut self, at: [i64; 3], modules: &[Module<K>], keep: impl Fn(&Module<K>) -> bool) -> bool {
        let Some(i) = self.index(at) else { return false };
        self.cells[i] &= mask(modules, keep);
        self.cells[i] != 0
    }

    /// Removes what no neighbour can meet any more, starting from `from`.
    fn spread<K>(&mut self, modules: &[Module<K>], from: impl IntoIterator<Item = usize>) -> bool {
        let mut queue: VecDeque<usize> = from.into_iter().collect();
        while let Some(i) = queue.pop_front() {
            let at = self.at(i);
            for d in 0..6 {
                let Some(j) = self.index(next(at, d)) else { continue };
                // Sockets are small numbers: one bit each.
                let offers = bits(self.cells[i]).fold(0_u32, |s, m| s | 1 << modules[m].sockets[d]);
                let left = bits(self.cells[j]).filter(|m| offers >> modules[*m].sockets[facing(d)] & 1 == 1).fold(0_u128, |s, m| s | 1 << m);
                if left == 0 {
                    return false;
                }
                if left != self.cells[j] {
                    self.cells[j] = left;
                    queue.push_back(j);
                }
            }
        }
        true
    }

    /// One module for each cell, or `None` if this seed finds no way.
    pub fn solve<K>(mut self, modules: &[Module<K>], seed: u64) -> Option<Vec<usize>> {
        if self.cells.contains(&0) || !self.spread(modules, 0..self.cells.len()) {
            return None;
        }
        let mut past: Vec<(Self, usize, usize)> = Vec::new();
        let mut undone = 0;
        for turn in 0_u64.. {
            let roll = |i: usize| unit(mix64(seed ^ turn << 20 ^ i as u64), 1);
            let open = (0..self.cells.len()).filter(|i| self.cells[*i].count_ones() > 1);
            let Some(i) = open.map(|i| (entropy(self.cells[i], modules) + roll(i) * 1e-3, i)).min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))).map(|x| x.1) else {
                return Some(self.cells.iter().map(|c| c.trailing_zeros() as usize).collect());
            };
            let total: f64 = bits(self.cells[i]).map(|m| modules[m].weight).sum();
            let mut left = roll(i + self.cells.len()) * total;
            let pick = bits(self.cells[i]).find(|m| { left -= modules[*m].weight; left <= 0.0 }).unwrap_or(self.cells[i].trailing_zeros() as usize);
            past.push((self.clone(), i, pick));
            self.cells[i] = 1 << pick;
            let mut fine = self.spread(modules, [i]);
            while !fine {
                undone += 1;
                let (back, i, pick) = past.pop().filter(|_| undone < UNDO)?;
                self = back;
                self.cells[i] &= !(1 << pick);
                fine = self.cells[i] != 0 && self.spread(modules, [i]);
            }
        }
        None
    }
}

fn next(at: [i64; 3], d: usize) -> [i64; 3] {
    [0, 1, 2].map(|k| at[k] + SIDES[d][k])
}

fn mask<K>(modules: &[Module<K>], keep: impl Fn(&Module<K>) -> bool) -> u128 {
    modules.iter().enumerate().filter(|(_, m)| keep(m)).fold(0, |s, (i, _)| s | 1 << i)
}

fn bits(mut set: u128) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (set != 0).then(|| {
            let i = set.trailing_zeros() as usize;
            set &= set - 1;
            i
        })
    })
}

/// Shannon entropy of the weighted choice.
fn entropy<K>(cell: u128, modules: &[Module<K>]) -> f64 {
    let (sum, log) = bits(cell).map(|m| modules[m].weight.max(1e-9)).fold((0.0, 0.0), |(s, l), w| (s + w, l + w * w.ln()));
    f64::ln(sum) - log / sum
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_are_shared_and_follow_the_sides() {
        let corner = turned('c', [1, 1, 0, 0], false, false, 4.0);
        assert_eq!(corner.iter().map(|m| m.sockets[..4].to_vec()).collect::<Vec<_>>(), [[1, 1, 0, 0], [0, 1, 1, 0], [0, 0, 1, 1], [1, 0, 0, 1]]);
        assert_eq!(turned('s', [1, 0, 1, 0], false, false, 4.0).iter().map(|m| m.weight).collect::<Vec<_>>(), [2.0, 2.0]);
        assert_eq!(turned('x', [1; 4], false, false, 4.0).len(), 1);
        assert!((0..6).all(|d| facing(facing(d)) == d && (0..3).all(|k| SIDES[d][k] == -SIDES[facing(d)][k])));
    }

    #[test]
    fn answers_fit_everywhere_and_repeat() {
        let set: Vec<_> = [turned('.', [0; 4], false, false, 2.0), turned('i', [1, 0, 1, 0], false, false, 2.0), turned('c', [1, 1, 0, 0], false, false, 1.0), turned('u', [0, 1, 0, 0], true, false, 0.2), turned('d', [0, 1, 0, 0], false, true, 0.2)].concat();
        for seed in 0..40 {
            let wave = Wave::new([7, 6, 2], &set);
            let got = wave.clone().solve(&set, seed).expect("always has the empty answer");
            assert_eq!(wave.clone().solve(&set, seed), Some(got.clone()));
            for i in 0..got.len() {
                for d in 0..6 {
                    let socket = set[got[i]].sockets[d];
                    let other = wave.index(next(wave.at(i), d)).map_or(0, |j| set[got[j]].sockets[facing(d)]);
                    assert_eq!(socket, other, "seed {seed} tile {i} side {d}");
                }
            }
        }
        let mut wave = Wave::new([3, 1, 1], &set);
        assert!(wave.only([0, 0, 0], &set, |m| m.kind == 'i') || wave.solve(&set, 1).is_none(), "a pipe cannot end at the border");
    }
}

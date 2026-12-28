//! Field archaeology: what the helper drone writes down about a buried ruin,
//! and what became of each thing it marked.
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Cells the drone reads on each side of its line, and between two lines.
pub const HALF_STRIP: i64 = 1;
pub const STRIP: i64 = 2 * HALF_STRIP + 1;
/// First Mark that reads through the ground floor.
pub const DEEP_MARK: u8 = 2;
pub const MAX_DIGS: usize = 64;
const MAX_MARKS: usize = 512;
const MAX_NAME: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// Loose earth over a find: only a brush brings it out whole.
    Earth,
    Chest,
    Vault,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Earth => "Terra fofa",
            Self::Chest => "Baú",
            Self::Vault => "Relicário",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fate {
    Buried,
    /// Brushed out or opened by this player.
    Recovered,
    /// Broken, or taken by somebody else.
    Lost,
}

/// Something under the ruin, in cells from its centre and over its floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub at: (i16, i16, i16),
    pub kind: Kind,
    pub fate: Fate,
}

/// The excavation map of one ruin.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dig {
    pub planet: u64,
    pub site: u64,
    pub name: String,
    pub at: DVec3,
    /// World year of the first flight.
    pub year: f64,
    /// Lines already read by the current flight, and how many there are.
    pub rows: u16,
    pub of: u16,
    /// The basement was read too, or there is none.
    pub deep: bool,
    pub marks: Vec<Mark>,
    /// Every mark was dealt with and the site is on record.
    pub done: bool,
}

/// Lines needed to cover a square of half-size `half`.
pub fn lines(half: i64) -> u16 {
    ((2 * half + 1 + STRIP - 1) / STRIP) as u16
}

/// Middle of line `row`, in cells from the centre.
pub fn line(half: i64, row: u16) -> i64 {
    (-half + HALF_STRIP + i64::from(row) * STRIP).min(half)
}

/// Is column `dx` already on the map after `rows` lines?
pub fn covered(half: i64, rows: u16, dx: i64) -> bool {
    dx.abs() <= half && dx < -half + i64::from(rows) * STRIP
}

impl Dig {
    pub fn scanned(&self) -> bool {
        self.rows >= self.of
    }

    pub fn left(&self) -> usize {
        self.marks.iter().filter(|m| m.fate == Fate::Buried).count()
    }

    pub fn recovered(&self) -> usize {
        self.marks.iter().filter(|m| m.fate == Fate::Recovered).count()
    }

    /// Writes a mark down once, however many times the drone passes.
    pub fn note(&mut self, at: (i16, i16, i16), kind: Kind) -> bool {
        if self.marks.len() >= MAX_MARKS || self.marks.iter().any(|m| m.at == at) {
            return false;
        }
        self.marks.push(Mark { at, kind, fate: Fate::Buried });
        true
    }

    /// Whole map, both levels, nothing left in the ground.
    pub fn ready(&self) -> bool {
        !self.done && self.deep && self.scanned() && self.left() == 0
    }

    /// Experience for the record: what was saved counts, what was broken not.
    pub fn worth(&self) -> u32 {
        let (saved, all) = (self.recovered() as u32, self.marks.len() as u32);
        20 + 4 * saved + if all > 0 && saved == all { 40 } else { 0 }
    }

    pub fn valid(&self) -> bool {
        self.at.is_finite() && self.at.length() > 1.0 && self.year.is_finite() && self.rows <= self.of && self.of <= 256 && self.marks.len() <= MAX_MARKS && self.name.len() <= MAX_NAME
    }
}

/// Makes room for one more map: finished ones go first, the oldest of them.
pub fn make_room(digs: &mut Vec<Dig>) {
    if digs.len() >= MAX_DIGS {
        let i = digs.iter().position(|d| d.done).unwrap_or(0);
        digs.remove(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dig(marks: usize) -> Dig {
        let mut d = Dig { planet: 1, site: 2, name: "Posto".into(), at: DVec3::X * 1000.0, year: 3.0, rows: 0, of: 9, deep: true, marks: Vec::new(), done: false };
        for i in 0..marks {
            assert!(d.note((i as i16, 0, -1), Kind::Earth));
        }
        d
    }

    #[test]
    fn the_lines_cover_every_column_once() {
        for half in [12_i64, 13, 18, 24, 32] {
            let n = lines(half);
            for dx in -half..=half {
                let by: Vec<u16> = (0..n).filter(|r| (line(half, *r) - dx).abs() <= HALF_STRIP).collect();
                assert!(!by.is_empty(), "half {half}: column {dx}");
                assert!(covered(half, n, dx) && !covered(half, 0, dx));
                assert!(by.iter().any(|r| covered(half, r + 1, dx)));
            }
        }
    }

    #[test]
    fn a_map_closes_only_when_whole_and_pays_for_what_was_saved() {
        let mut d = dig(4);
        assert!(!d.note((0, 0, -1), Kind::Earth), "the same spot is one mark");
        d.marks.iter_mut().for_each(|m| m.fate = Fate::Recovered);
        assert!(!d.ready(), "lines are missing");
        d.rows = d.of;
        d.deep = false;
        assert!(!d.ready(), "the basement is missing");
        d.deep = true;
        assert!(d.ready());
        let clean = d.worth();
        d.marks[0].fate = Fate::Lost;
        assert!(d.ready() && d.worth() < clean);
        d.marks[1].fate = Fate::Buried;
        assert!(!d.ready());
    }

    #[test]
    fn finished_maps_leave_first() {
        let mut all: Vec<Dig> = (0..MAX_DIGS).map(|i| Dig { site: i as u64, done: i == 5, ..dig(0) }).collect();
        make_room(&mut all);
        assert!(all.len() == MAX_DIGS - 1 && all.iter().all(|d| d.site != 5));
        assert!(!Dig { at: DVec3::NAN, ..dig(0) }.valid() && dig(3).valid());
    }
}

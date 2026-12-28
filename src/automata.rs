//! Ancient installations that still run. Each one is a note with a date, like
//! everything in `ecomemory`: its state at any later time is worked out from
//! the note, so decades between two visits cost nothing.
use crate::{core::seed::{mix64, unit_float}, ecomemory::YEAR_S};
use serde::{Deserialize, Serialize};

/// Years of work in one RTG cell, and the most a core holds.
pub const CELL_YEARS: f64 = 40.0;
pub const MAX_CHARGE: f64 = 400.0;
/// The store of finished goods.
pub const STORE: f64 = 24.0;
/// Time to finish one item, and to rebuild a whole site.
const ITEM_S: f64 = 240.0;
const REBUILD_S: f64 = 3600.0;
/// Years without power until an escaped crop holds all the land it can, and
/// how many of them the drones cut back in one (see `universe::feral`).
pub const FULL_YEARS: f64 = 240.0;
const CUT_BACK: f64 = 8.0;
/// Installations the player can hold; the note of one is never dropped.
pub const MAX_WORKS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    Fabricate,
    Restore,
    Guard,
    /// Cut back the crop that got away.
    Contain,
}

impl Order {
    pub const ALL: [Self; 4] = [Self::Fabricate, Self::Restore, Self::Guard, Self::Contain];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fabricate => "Fabricar",
            Self::Restore => "Restaurar",
            Self::Guard => "Vigiar",
            Self::Contain => "Conter o cultivo",
        }
    }

    pub const fn about(self) -> &'static str {
        match self {
            Self::Fabricate => "Os drones enchem o depósito com o que esta instalação sabe fazer.",
            Self::Restore => "Os drones reerguem paredes e telhados caídos. Gasta o dobro de energia.",
            Self::Guard => "Os drones atacam criaturas hostis perto do núcleo. Gasta metade da energia.",
            Self::Contain => "Os drones arrancam o cultivo fugido, da borda para dentro, até não sobrar nada.",
        }
    }

    /// Years of charge spent per year.
    pub const fn burn(self) -> f64 {
        match self {
            Self::Fabricate | Self::Contain => 1.0,
            Self::Restore => 2.0,
            Self::Guard => 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Works {
    pub planet: u64,
    pub site: u64,
    /// World clock when the rest was true.
    pub clock: f64,
    /// Years of ordinary work left in the core.
    pub charge: f64,
    pub goods: f64,
    /// Share of the fallen blocks already put back.
    pub mended: f64,
    pub order: Order,
    /// Years without power so far: what the frozen banks went through.
    #[serde(default)]
    pub dark: f64,
    /// Part of those years that was undone for the escaped crop.
    #[serde(default)]
    pub cut: f64,
}

impl Works {
    /// How the builders left it. Two in five went dark long ago; the others
    /// die one by one as the centuries pass. None rebuilds on its own: the
    /// land of a universe only changes at the player's word.
    pub fn wild(planet: u64, site: u64) -> Self {
        let roll = |salt: u64| unit_float(mix64(site ^ mix64(planet ^ salt)));
        let charge = if roll(0x4441_524b) < 0.4 { 0.0 } else { 8.0 + 240.0 * roll(0x4348_4152).powi(2) };
        Self {
            planet,
            site,
            clock: 0.0,
            charge,
            goods: (STORE * roll(0x474f_4f44)).floor(),
            mended: 0.0,
            order: if roll(0x4f52_4445) < 0.7 { Order::Fabricate } else { Order::Guard },
            dark: if charge > 0.0 { 0.0 } else { 30.0 + 500.0 * roll(0x434f_4c44) },
            cut: 0.0,
        }
    }

    pub fn powered(&self) -> bool {
        self.charge > 0.0
    }

    /// Years of growth of a crop that only the power held back.
    pub fn grown(&self) -> f64 {
        (self.dark - self.cut).clamp(0.0, FULL_YEARS)
    }

    /// Years until the drones are done with it, if they have the energy.
    pub fn containment_years(&self) -> f64 {
        self.grown() / CUT_BACK
    }

    /// Years left under the present order.
    pub fn years_left(&self) -> f64 {
        self.charge / self.order.burn()
    }

    /// The same installation at another time, left to itself since the note.
    pub fn at(&self, clock: f64) -> Self {
        let past = (clock - self.clock).max(0.0);
        let ran = past.min(self.years_left() * YEAR_S);
        let mut now = Self { clock: self.clock.max(clock), ..*self };
        now.charge = if ran < past { 0.0 } else { (self.charge - ran / YEAR_S * self.order.burn()).max(0.0) };
        now.dark += (past - ran) / YEAR_S;
        match self.order {
            Order::Fabricate => now.goods = (self.goods + ran / ITEM_S).min(STORE),
            Order::Restore => now.mended = (self.mended + ran / REBUILD_S).min(1.0),
            Order::Contain => now.cut = self.dark - (self.grown() - ran / YEAR_S * CUT_BACK).max(0.0),
            Order::Guard => {}
        }
        now
    }

    pub fn feed(&mut self) {
        self.charge = (self.charge + CELL_YEARS).min(MAX_CHARGE);
    }

    pub fn full(&self) -> bool {
        self.charge + CELL_YEARS > MAX_CHARGE
    }

    /// Takes the finished items out; what is half made stays.
    pub fn collect(&mut self) -> u32 {
        let whole = self.goods.floor();
        self.goods -= whole;
        whole as u32
    }

    pub fn valid(&self) -> bool {
        self.clock.is_finite() && (0.0..=MAX_CHARGE).contains(&self.charge) && (0.0..=STORE).contains(&self.goods) && (0.0..=1.0).contains(&self.mended) && self.dark.is_finite() && self.dark >= 0.0 && (0.0..=self.dark).contains(&self.cut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(order: Order, charge: f64) -> Works {
        Works { planet: 1, site: 2, clock: 50.0, charge, goods: 0.0, mended: 0.0, order, dark: 0.0, cut: 0.0 }
    }

    #[test]
    fn work_goes_on_without_the_player_until_the_core_dies() {
        let w = note(Order::Fabricate, 30.0);
        let minutes = w.at(50.0 + 10.0 * ITEM_S);
        assert!((minutes.goods - 10.0).abs() < 1e-9 && minutes.powered());
        let trip = w.at(50.0 + 13.0 * YEAR_S);
        assert!((trip.charge - 17.0).abs() < 1e-6 && trip.goods == STORE);
        assert!(!w.at(50.0 + 31.0 * YEAR_S).powered());
        // A quiet watch outlives the works; rebuilding burns the core faster.
        assert!(note(Order::Guard, 30.0).at(50.0 + 55.0 * YEAR_S).powered());
        assert!(!note(Order::Restore, 30.0).at(50.0 + 16.0 * YEAR_S).powered());
    }

    #[test]
    fn looking_more_often_changes_nothing() {
        for order in Order::ALL {
            let w = Works { dark: 90.0, ..note(order, 20.0) };
            for end in [900.0, 5.0e5, 9.0 * YEAR_S, 60.0 * YEAR_S] {
                let once = w.at(50.0 + end);
                let often = (1..=64).fold(w, |w, i| w.at(50.0 + end * f64::from(i) / 64.0));
                assert_eq!(once.powered(), often.powered());
                assert!((once.charge - often.charge).abs() < 1e-6 && (once.grown() - often.grown()).abs() < 1e-6 && (once.goods - often.goods).abs() < 1e-6 && (once.mended - often.mended).abs() < 1e-6);
            }
        }
        let w = note(Order::Fabricate, 5.0);
        assert_eq!(w.at(10.0), w, "the clock never runs backwards");
    }

    #[test]
    fn a_dark_core_makes_nothing_until_it_is_fed() {
        let mut w = note(Order::Restore, 0.0);
        assert_eq!(w.at(1.0e9).mended, 0.0);
        w.feed();
        assert_eq!(w.at(50.0 + REBUILD_S).mended, 1.0);
        (0..20).for_each(|_| w.feed());
        assert!(w.full() && w.valid());
    }

    #[test]
    fn the_cold_is_lost_only_while_the_core_is_dark() {
        let w = note(Order::Fabricate, 30.0);
        assert_eq!(w.at(50.0 + 29.0 * YEAR_S).dark, 0.0);
        let mut late = w.at(50.0 + 45.0 * YEAR_S);
        assert!((late.dark - 15.0).abs() < 1e-6);
        late.feed();
        assert!((late.at(late.clock + 20.0 * YEAR_S).dark - 15.0).abs() < 1e-6);
        let old: Works = ron::from_str("(planet: 1, site: 2, clock: 0.0, charge: 0.0, goods: 0.0, mended: 0.0, order: Guard)").unwrap();
        assert_eq!((old.dark, old.cut), (0.0, 0.0), "older saves open");
    }

    #[test]
    fn containment_undoes_centuries_in_decades_and_the_dark_brings_them_back() {
        let lost = Works { dark: 500.0, ..note(Order::Contain, 60.0) };
        assert_eq!((lost.grown(), lost.containment_years()), (FULL_YEARS, 30.0));
        let half = lost.at(50.0 + 15.0 * YEAR_S);
        assert!((half.grown() - 120.0).abs() < 1e-6 && half.valid());
        let clean = lost.at(50.0 + 31.0 * YEAR_S);
        assert!(clean.grown() == 0.0 && clean.powered() && clean.valid());
        // Another order only holds the line; without power it comes back.
        let held = Works { order: Order::Guard, ..half }.at(half.clock + 20.0 * YEAR_S);
        assert!((held.grown() - 120.0).abs() < 1e-6);
        let again = lost.at(50.0 + 100.0 * YEAR_S);
        assert!((again.grown() - 40.0).abs() < 1e-6 && again.valid());
    }

    #[test]
    fn the_old_network_goes_dark_with_the_centuries() {
        let all: Vec<Works> = (0..400).map(|i| Works::wild(7, mix64(i))).collect();
        assert!(all.iter().all(|w| w.valid() && w.order != Order::Restore));
        let lit = |years: f64| all.iter().filter(|w| w.at(years * YEAR_S).powered()).count();
        let (now, later, much_later) = (lit(0.0), lit(50.0), lit(600.0));
        assert!((200..280).contains(&now), "{now}");
        assert!(later < now && later > 60, "{later}");
        assert_eq!(much_later, 0);
        assert_eq!(all[3], Works::wild(7, mix64(3)));
    }

    #[test]
    fn collecting_leaves_the_unfinished_item() {
        let mut w = Works { goods: 5.4, ..note(Order::Fabricate, 1.0) };
        assert_eq!(w.collect(), 5);
        assert!((w.goods - 0.4).abs() < 1e-9);
        assert_eq!(w.collect(), 0);
    }
}

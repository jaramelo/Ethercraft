//! Ecological succession (worldgen v14): now and then a patch of undergrowth
//! burns, sickens or is flattened by the wind, and grows back in stages over
//! the decades. The old trees and the ground itself never change. Nothing is
//! stored: a place and a year always give the same answer.
use super::{climate_v10, foodweb::{self, Web}, props::{Prop, PropKind, SOLID_PROP}, species::{BodyPlan, Diet}, v10::{frame, own_cell, unit}};
use crate::{core::seed::{mix64, unit_float}, restoration::{self, Care}};
use glam::DVec3;
use std::f64::consts::TAU;

const DOMAIN: u64 = 0x5355_4343;
const CELL: f64 = 1200.0;
/// Farthest a patch reaches from its middle.
pub const WIDEST_M: f64 = 450.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Upset {
    Fire,
    Blight,
    Gale,
}

impl Upset {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fire => "um incêndio rasteiro",
            Self::Blight => "uma praga",
            Self::Gale => "um vendaval",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Stage {
    Bare,
    Pioneer,
    Thicket,
    Mature,
}

impl Stage {
    pub fn after(years: f64) -> Self {
        match years {
            y if y < 2.0 => Self::Bare,
            y if y < 12.0 => Self::Pioneer,
            y if y < 40.0 => Self::Thicket,
            _ => Self::Mature,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Bare => "terra nua",
            Self::Pioneer => "campo de pioneiras",
            Self::Thicket => "capoeira",
            Self::Mature => "mata madura",
        }
    }

    /// Does a wild plant stand at this stage? The answer for one plant only
    /// goes from no to yes as the years pass.
    fn keeps(self, kind: PropKind, id: u64) -> bool {
        let share = match (self, kind) {
            (Self::Mature, _) => 1.0,
            (Self::Bare, PropKind::Grass) => 0.06,
            (Self::Bare, _) => 0.0,
            (_, PropKind::Grass | PropKind::Flower | PropKind::Reeds) => 1.0,
            (Self::Pioneer, _) => 0.08,
            (Self::Thicket, _) => 0.7,
        };
        unit_float(mix64(id ^ DOMAIN)) < share
    }
}

/// One patch of land that is struck again and again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scar {
    pub hash: u64,
    pub center: DVec3,
    pub upset: Upset,
    reach: f64,
}

impl Scar {
    fn period(&self) -> f64 {
        60.0 + 180.0 * unit(self.hash, 5)
    }

    /// Years since it was last struck.
    pub fn since(&self, year: f64) -> f64 {
        let period = self.period();
        (year / period + unit(self.hash, 6)).rem_euclid(1.0) * period
    }

    pub fn stage(&self, year: f64) -> Stage {
        Stage::after(self.since(year))
    }

    /// Inside its ragged edge?
    pub fn covers(&self, at: DVec3) -> bool {
        let d = at.normalize() * self.center.length() - self.center;
        let far = d.length();
        if far > self.reach {
            return false;
        }
        let (east, north) = frame(self.center.normalize());
        let a = d.dot(east).atan2(d.dot(north));
        let phase = unit(self.hash, 7) * TAU;
        far < self.reach * (0.80 + 0.12 * (3.0 * a + phase).sin() + 0.08 * (7.0 * a - phase).sin())
    }
}

/// Every scar that can touch the ground within `reach` of `at`.
pub fn near(planet: u64, radius: f64, at: DVec3, reach: f64) -> Vec<Scar> {
    if !super::formation::v14(planet) {
        return Vec::new();
    }
    let q = at.normalize() * radius;
    let (east, north) = frame(q.normalize());
    let rings = ((reach + WIDEST_M) / CELL).ceil() as i32;
    let mut found: Vec<Scar> = Vec::new();
    // Half steps, so that no cell of the ground slips between two probes.
    for x in -2 * rings..=2 * rings {
        for y in -2 * rings..=2 * rings {
            let probe = (q + (east * f64::from(x) + north * f64::from(y)) * CELL * 0.5).normalize() * radius;
            let Some(cell) = own_cell(planet, DOMAIN, probe, radius, CELL, 0.0) else { continue };
            if found.iter().any(|s| s.hash == cell.hash) || cell.center.distance(q) > reach + WIDEST_M {
                continue;
            }
            let dry = climate_v10::aridity(planet, cell.center.normalize(), true) > 0.5;
            let upset = match (dry, cell.hash >> 9 & 1) {
                (true, _) => Upset::Fire,
                (_, 0) => Upset::Blight,
                _ => Upset::Gale,
            };
            found.push(Scar { hash: cell.hash, center: cell.center, upset, reach: 200.0 + (WIDEST_M - 200.0) * unit(cell.hash, 4) });
        }
    }
    found.sort_by_key(|s| s.hash);
    found
}

/// The youngest scar over a place, if it still shows. Land that is `tended`
/// is some years ahead of its scars.
pub fn over(scars: &[Scar], tended: &[Care], at: DVec3, year: f64) -> Option<(Scar, Stage)> {
    scars.iter()
        .filter(|s| s.covers(at))
        .min_by(|a, b| a.since(year).total_cmp(&b.since(year)))
        .map(|s| (*s, Stage::after(s.since(year) + restoration::head_start(tended, at))))
        .filter(|(_, stage)| *stage != Stage::Mature)
}

/// Thins the wild cover of the patches that are growing back.
pub fn grow_back(props: &mut Vec<Prop>, scars: &[Scar], tended: &[Care], year: f64) {
    if scars.iter().all(|s| s.stage(year) == Stage::Mature) {
        return;
    }
    props.retain_mut(|p| {
        let plant = matches!(p.kind, PropKind::Grass | PropKind::Fern | PropKind::Reeds | PropKind::Flower | PropKind::Fungus | PropKind::Shrub);
        if !plant || p.cutout == SOLID_PROP {
            return true;
        }
        let Some((_, stage)) = over(scars, tended, p.position, year) else { return true };
        // With no shade above, the first plants grow tall.
        if stage == Stage::Pioneer && matches!(p.kind, PropKind::Grass | PropKind::Flower) {
            p.scale *= 1.3;
        }
        stage.keeps(p.kind, p.id)
    });
}

/// What the stage leaves for each kind of a web, on top of `left`.
pub fn shares(web: &Web, stage: Stage, left: &[f64]) -> Vec<f64> {
    web.animals.iter().enumerate().map(|(i, a)| {
        let feeds = match stage {
            Stage::Mature => 1.0,
            Stage::Bare if a.diet == Diet::Detritivore => 0.7,
            Stage::Bare => 0.12,
            Stage::Pioneer if foodweb::hunts(a) => 1.1,
            // New grass draws the herds; the giants want trees.
            Stage::Pioneer if a.size_m < 2.5 && matches!(a.body, BodyPlan::Grazer | BodyPlan::Hopper | BodyPlan::Glider) => 1.5,
            Stage::Pioneer => 0.6,
            Stage::Thicket if a.body == BodyPlan::Hopper => 1.3,
            Stage::Thicket => 0.95,
        };
        left.get(i).copied().unwrap_or(1.0) * feeds
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::biome::Biome;

    const R: f64 = 6.0e6;
    const PLANET: u64 = 0xA37E << 48 | 4242;

    fn spots() -> impl Iterator<Item = DVec3> {
        (0..40).map(|i| DVec3::new(1.0, 0.03 * f64::from(i), 0.3).normalize() * R)
    }

    #[test]
    fn scars_are_the_same_from_every_side_and_cover_part_of_the_land() {
        let (mut inside, mut fresh, mut all) = (0, 0, 0);
        for p in spots() {
            let scars = near(PLANET, R, p, 0.0);
            let (east, north) = frame(p.normalize());
            for k in 0..60 {
                let q = p + east * f64::from(k % 8) * 40.0 + north * f64::from(k / 8) * 40.0;
                let wide = over(&near(PLANET, R, q, 0.0), &[], q, 700.0);
                let here: Vec<Scar> = near(PLANET, R, p, 500.0);
                assert_eq!(wide, over(&here, &[], q, 700.0));
                all += 1;
                fresh += usize::from(wide.is_some());
                inside += usize::from(here.iter().any(|s| s.covers(q)));
            }
            assert!(scars.iter().all(|s| s.center.distance(p) <= WIDEST_M));
        }
        let share = |n: usize| n as f64 / f64::from(all);
        assert!((0.05..0.45).contains(&share(inside)) && (0.01..0.2).contains(&share(fresh)), "{} {}", share(inside), share(fresh));
        assert!(near(0xA37D << 48 | 4242, R, DVec3::X * R, 2000.0).is_empty(), "older universes keep their land");
    }

    #[test]
    fn a_patch_grows_back_in_order_and_is_struck_again() {
        let scar = spots().find_map(|p| near(PLANET, R, p, 2000.0).into_iter().next()).unwrap();
        let struck = scar.period() * (1.0 - unit(scar.hash, 6));
        let stages: Vec<Stage> = [0.5, 5.0, 20.0, 50.0].map(|y| scar.stage(struck + y)).to_vec();
        assert_eq!(stages, [Stage::Bare, Stage::Pioneer, Stage::Thicket, Stage::Mature]);
        assert_eq!(scar.stage(struck + scar.period() + 0.5), Stage::Bare);
        for kind in [PropKind::Grass, PropKind::Fern, PropKind::Shrub, PropKind::Fungus] {
            for id in 0..400 {
                let stands = stages.iter().map(|s| s.keeps(kind, mix64(id))).collect::<Vec<_>>();
                assert!(stands.windows(2).all(|w| w[1] || !w[0]), "a plant came and went");
            }
        }
    }

    #[test]
    fn animals_leave_the_ashes_and_graze_the_new_grass() {
        let web = Web::new(PLANET, Biome::from_surface_id(161).unwrap());
        let at = DVec3::new(3.0e6, 4.0e6, 3.0e6);
        let total = |stage| web.numbers_with(PLANET, at, 500, &shares(&web, stage, &[])).iter().sum::<f64>();
        assert!(total(Stage::Bare) < 0.4 * total(Stage::Mature));
        assert!(total(Stage::Pioneer) > total(Stage::Bare) * 2.0);
        let mut left = vec![1.0; web.animals.len()];
        left[2] = 0.0;
        assert_eq!(shares(&web, Stage::Pioneer, &left)[2], 0.0, "what is extinct stays extinct");
        assert_eq!(shares(&web, Stage::Mature, &[]), vec![1.0; web.animals.len()]);
    }
}

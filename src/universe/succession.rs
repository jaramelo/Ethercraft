//! Ecological succession (worldgen v14): now and then a patch of undergrowth
//! burns, sickens or is flattened by the wind, and grows back in stages over
//! the decades. The old trees and the ground itself never change. Nothing is
//! stored: a place and a year always give the same answer.
use super::{climate_v10, feral::Design, foodweb::{self, Web}, props::{Prop, PropKind, SOLID_PROP}, species::{BodyPlan, Diet, FaunaSpecies}, v10::{frame, own_cell, unit}};
use crate::{core::seed::{mix64, unit_float}, restoration::{self, Care}};
use glam::DVec3;
use std::f64::consts::TAU;

const DOMAIN: u64 = 0x5355_4343;
const CELL: f64 = 1200.0;
/// Farthest a patch reaches from its middle.
pub const WIDEST_M: f64 = 450.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Upset {
    Fire,
    Blight,
    Gale,
    /// Diseases that travel (see `plague`), each with its own victims.
    Rust,
    Wilt,
    Rot,
    /// Crops that left an old laboratory and stay (see `feral`).
    Escaped(Design),
}

impl Upset {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fire => "um incêndio rasteiro",
            Self::Blight => "uma praga",
            Self::Gale => "um vendaval",
            Self::Rust => "uma praga dos capins",
            Self::Wilt => "uma praga das flores e dos arbustos",
            Self::Rot => "uma praga que mata toda planta baixa",
            Self::Escaped(_) => "um cultivo fugido de laboratório",
        }
    }

    /// Does it kill this kind of plant?
    pub const fn takes(self, kind: PropKind) -> bool {
        match self {
            Self::Rust => matches!(kind, PropKind::Grass | PropKind::Reeds),
            Self::Wilt => matches!(kind, PropKind::Flower | PropKind::Fern | PropKind::Shrub),
            // It takes their place; the ground is never bare.
            Self::Escaped(_) => false,
            _ => true,
        }
    }

    /// Holds its land for as long as it stands, instead of growing over.
    pub const fn lasts(self) -> bool {
        matches!(self, Self::Escaped(_))
    }

    /// How much an animal feels it, from 0 to 1.
    fn felt_by(self, a: &FaunaSpecies) -> f64 {
        let grazes = matches!(a.body, BodyPlan::Grazer | BodyPlan::Hopper) && a.size_m < 2.5;
        match self {
            // Hunters follow the prey that leaves.
            Self::Rust | Self::Wilt if foodweb::hunts(a) => 0.5,
            Self::Rust => if grazes { 1.0 } else { 0.25 },
            Self::Wilt => if a.body == BodyPlan::Glider || a.size_m >= 2.5 { 1.0 } else { 0.35 },
            _ => 1.0,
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

/// A disease on the move: it reaches farther ground later.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub began: f64,
    /// Year of the cure: the front stops there.
    pub ended: Option<f64>,
    /// Metres a year, and metres from the first day.
    pub pace: f64,
    pub seed: f64,
}

/// What is wrong with a place, for the animals.
pub type State = (Upset, Stage);
pub const WELL: State = (Upset::Gale, Stage::Mature);

pub fn state(over: Option<(Scar, Stage)>) -> State {
    over.map_or(WELL, |(s, stage)| (s.upset, stage))
}

/// One patch of land that is struck again and again, or sick once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scar {
    pub hash: u64,
    pub center: DVec3,
    pub upset: Upset,
    reach: f64,
    spread: Option<Spread>,
}

impl Scar {
    pub fn spreading(hash: u64, center: DVec3, upset: Upset, reach: f64, spread: Spread) -> Self {
        Self { hash, center, upset, reach, spread: Some(spread) }
    }

    /// One that is always as on its first day, for what does not grow over.
    pub fn lasting(hash: u64, center: DVec3, upset: Upset, reach: f64) -> Self {
        debug_assert!(upset.lasts());
        Self { hash, center, upset, reach, spread: None }
    }

    /// Can it touch the ground within `reach` of a place?
    pub fn touches(&self, at: DVec3, reach: f64) -> bool {
        self.center.distance(at) < self.reach + reach
    }

    /// Years since a place under it was struck, if it was.
    pub fn since_at(&self, at: DVec3, year: f64) -> Option<f64> {
        let far = self.depth(at)?;
        let Some(s) = self.spread else { return Some(self.since(year)) };
        let came = s.began + (far * self.reach - s.seed).max(0.0) / s.pace;
        if came > year || s.ended.is_some_and(|e| came > e) {
            return None;
        }
        // What is cured grows back twice as fast.
        Some(year - came + s.ended.map_or(0.0, |e| (year - e).max(0.0)))
    }

    /// Years between two strikes; none for what comes only once.
    pub fn every(&self) -> Option<f64> {
        (self.spread.is_none() && !self.upset.lasts()).then(|| self.period())
    }

    fn period(&self) -> f64 {
        60.0 + 180.0 * unit(self.hash, 5)
    }

    /// Years since it was last struck.
    pub fn since(&self, year: f64) -> f64 {
        if self.upset.lasts() {
            return 0.0;
        }
        let period = self.period();
        (year / period + unit(self.hash, 6)).rem_euclid(1.0) * period
    }

    pub fn stage(&self, year: f64) -> Stage {
        Stage::after(self.since(year))
    }

    /// Inside its ragged edge?
    pub fn covers(&self, at: DVec3) -> bool {
        self.depth(at).is_some()
    }

    /// From 0 in the middle to 1 at the ragged edge; none outside.
    pub fn depth(&self, at: DVec3) -> Option<f64> {
        let d = at.normalize() * self.center.length() - self.center;
        let far = d.length();
        if far > self.reach {
            return None;
        }
        let (east, north) = frame(self.center.normalize());
        let a = d.dot(east).atan2(d.dot(north));
        let phase = unit(self.hash, 7) * TAU;
        let edge = self.reach * (0.80 + 0.12 * (3.0 * a + phase).sin() + 0.08 * (7.0 * a - phase).sin());
        (far < edge).then_some(far / edge)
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
            found.push(Scar { hash: cell.hash, center: cell.center, upset, reach: 200.0 + (WIDEST_M - 200.0) * unit(cell.hash, 4), spread: None });
        }
    }
    found.sort_by_key(|s| s.hash);
    found
}

/// The youngest scar over a place, if it still shows. Land that is `tended`
/// is some years ahead of its scars.
pub fn over(scars: &[Scar], tended: &[Care], at: DVec3, year: f64) -> Option<(Scar, Stage)> {
    scars.iter()
        .filter_map(|s| Some((s, s.since_at(at, year)?)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(s, years)| (*s, Stage::after(years + restoration::head_start(tended, at))))
        .filter(|(_, stage)| *stage != Stage::Mature)
}

/// Thins the wild cover of the patches that are growing back.
pub fn grow_back(props: &mut Vec<Prop>, scars: &[Scar], tended: &[Care], year: f64) {
    if scars.iter().all(|s| s.spread.is_none() && s.stage(year) == Stage::Mature) {
        return;
    }
    props.retain_mut(|p| {
        let plant = matches!(p.kind, PropKind::Grass | PropKind::Fern | PropKind::Reeds | PropKind::Flower | PropKind::Fungus | PropKind::Shrub);
        if !plant || p.cutout == SOLID_PROP {
            return true;
        }
        let Some((scar, stage)) = over(scars, tended, p.position, year) else { return true };
        if !scar.upset.takes(p.kind) {
            return true;
        }
        // With no shade above, the first plants grow tall.
        if stage == Stage::Pioneer && matches!(p.kind, PropKind::Grass | PropKind::Flower) {
            p.scale *= 1.3;
        }
        stage.keeps(p.kind, p.id)
    });
}

/// What a field of one escaped crop does for an animal: 1 is no change.
fn grazed(design: Design, a: &FaunaSpecies) -> f64 {
    let grazes = a.size_m < 2.5 && matches!(a.body, BodyPlan::Grazer | BodyPlan::Hopper);
    match design {
        Design::Grain if foodweb::hunts(a) => 1.1,
        Design::Grain => if grazes { 1.7 } else { 0.45 },
        Design::Lamp => if a.body == BodyPlan::Glider { 1.6 } else { 0.45 },
        Design::Metal if a.diet == Diet::Detritivore => 0.6,
        Design::Metal => 0.2,
    }
}

/// What the stage leaves for each kind of a web, on top of `left`.
pub fn shares(web: &Web, (upset, stage): State, left: &[f64]) -> Vec<f64> {
    web.animals.iter().enumerate().map(|(i, a)| {
        if let (Upset::Escaped(design), Stage::Bare) = (upset, stage) {
            return left.get(i).copied().unwrap_or(1.0) * grazed(design, a);
        }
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
        left.get(i).copied().unwrap_or(1.0) * (1.0 + (feeds - 1.0) * upset.felt_by(a))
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
        let total = |stage| web.numbers_with(PLANET, at, 500, &shares(&web, (Upset::Blight, stage), &[])).iter().sum::<f64>();
        assert!(total(Stage::Bare) < 0.4 * total(Stage::Mature));
        assert!(total(Stage::Pioneer) > total(Stage::Bare) * 2.0);
        let mut left = vec![1.0; web.animals.len()];
        left[2] = 0.0;
        assert_eq!(shares(&web, (Upset::Blight, Stage::Pioneer), &left)[2], 0.0, "what is extinct stays extinct");
        assert_eq!(shares(&web, WELL, &[]), vec![1.0; web.animals.len()]);
        // A sickness of the grass empties the pastures more than the rest.
        for (i, (rust, all)) in shares(&web, (Upset::Rust, Stage::Bare), &[]).into_iter().zip(shares(&web, (Upset::Rot, Stage::Bare), &[])).enumerate() {
            assert!(rust >= all && rust < 1.0, "{} {rust} {all}", web.animals[i].name);
        }
    }
}

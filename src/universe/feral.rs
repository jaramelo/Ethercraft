//! Crops designed in the old laboratories. While the core of an installation
//! has power its drones keep the test bed trimmed; once it goes dark the crop
//! escapes and takes the land around, a few metres a year, for centuries.
//! How far it came is worked out from the years without power that
//! `automata::Works` already keeps, so nothing here is stored and the terrain
//! never changes.
use super::{
    cover_species as cover,
    props::{Prop, PropKind, PETAL_CUTOUT, SOLID_PROP},
    succession::{Scar, Upset},
    v10::{noise, unit},
};
use crate::{automata::{Works, FULL_YEARS}, core::seed::mix64, restoration::{self, Care}};
use glam::DVec3;

const DOMAIN: u64 = 0x4645_5241;
/// One installation in two grew something of its own.
const LABS: f64 = 0.5;
/// Farthest any of them can reach.
pub const WIDEST_M: f64 = 950.0;
const NARROWEST_M: f64 = 420.0;
const BED_M: f64 = 25.0;
/// Part of the low plants it replaces in the middle of the field.
const DENSE: f64 = 0.92;
/// Years of care that keep it out entirely.
const RESISTS_YEARS: f64 = 40.0;

/// What a crop was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Design {
    /// Feeds people, and whatever grazes.
    Grain,
    /// Draws copper and iron out of the ground; poison to eat.
    Metal,
    /// Lit the streets; its light keeps the night animals away.
    Lamp,
}

impl Design {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Grain => "cereal de colônia",
            Self::Metal => "planta mineradora",
            Self::Lamp => "planta-lampião",
        }
    }

    pub const fn story(self) -> &'static str {
        match self {
            Self::Grain => "Foi feita para alimentar uma colônia inteira sem ninguém para cuidar",
            Self::Metal => "Foi feita para tirar cobre e ferro do solo sem abrir minas",
            Self::Lamp => "Foi feita para iluminar as ruas sem gastar energia",
        }
    }

    pub const fn harm(self) -> &'static str {
        match self {
            Self::Grain => "Os animais que pastam se multiplicam nela, e quase todos os outros vão embora",
            Self::Metal => "As folhas têm metal demais para comer, e os animais vão embora",
            Self::Lamp => "A luz atrai os que voam e espanta os outros animais",
        }
    }

    pub const fn gift(self) -> &'static str {
        match self {
            Self::Grain => "sementes de lavoura",
            Self::Metal => "cobre e ferro brutos",
            Self::Lamp => "esporos luminosos",
        }
    }
}

/// The crop of one laboratory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    pub site: u64,
    pub design: Design,
    /// How far it goes if nobody stops it.
    widest: f64,
}

impl Crop {
    /// What the installation `site` grew, if it did.
    pub fn of(planet: u64, site: u64) -> Option<Self> {
        if !super::formation::v14(planet) || unit(mix64(site ^ DOMAIN), 1) >= LABS {
            return None;
        }
        let hash = mix64(site ^ DOMAIN);
        let design = [Design::Grain, Design::Metal, Design::Lamp][(hash >> 7) as usize % 3];
        Some(Self { site, design, widest: NARROWEST_M + (WIDEST_M - NARROWEST_M) * unit(hash, 2) })
    }

    /// Its one species: every plant of the field is the same.
    pub fn species(&self) -> cover::Species {
        let id = mix64(self.site ^ DOMAIN).rotate_left(17).max(1);
        let (height_m, tint, glow) = match self.design {
            Design::Grain => (1.15, cover::rgb565(0.12, 0.70, 0.86), 0.0),
            Design::Metal => (0.75, cover::rgb565(0.52, 0.62, 0.60), 0.0),
            Design::Lamp => (0.95, cover::rgb565(0.84, 0.45, 0.80), 1.1),
        };
        cover::Species { id, genes: cover::Genes { height_m, width_m: 1.05, tint, arch: 0.06, planes: 3, supple: 0.7, glow } }
    }

    pub fn name(&self) -> String {
        cover::name(self.species().id, PropKind::Grass)
    }

    /// Metres from the core that it holds, by the state of the installation.
    pub fn reach(&self, works: &Works) -> f64 {
        match works.grown() {
            g if g <= 0.0 => 0.0,
            g => BED_M + (self.widest - BED_M) * (g / FULL_YEARS).min(1.0),
        }
    }

    pub fn field(&self, at: DVec3, works: &Works) -> Option<Field> {
        // Half metres: the years run all the time, the plants are drawn again
        // only when there is something to see.
        let reach = (self.reach(works) * 2.0).floor() / 2.0;
        (reach > 0.0).then(|| Field { crop: *self, scar: Scar::lasting(mix64(self.site ^ DOMAIN), at, Upset::Escaped(self.design), reach) })
    }
}

/// Land that a crop holds now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub crop: Crop,
    pub scar: Scar,
}

impl Field {
    /// Part of the low plants of a place that are its own.
    fn share(&self, at: DVec3) -> f64 {
        let Some(depth) = self.scar.depth(at) else { return 0.0 };
        let patch = noise(self.scar.hash, DOMAIN, at, 1.0 / 9.0) * 0.25;
        (DENSE * ((1.0 - depth) * 6.0).min(1.0) + patch * depth).clamp(0.0, 0.97)
    }

    pub fn owns(&self, p: &Prop) -> bool {
        p.species.is_some_and(|s| s.id == self.crop.species().id)
    }
}

/// The crop takes the place of the low plants. Place, identity and yield of
/// each stay, so that picking and regrowth do not change; restored land keeps
/// its own.
pub fn overrun(props: &mut [Prop], fields: &[Field], tended: &[Care]) {
    if fields.is_empty() {
        return;
    }
    let looks: Vec<_> = fields.iter().map(|f| (f, f.crop.species(), cover::sprite(f.crop.species().id, PropKind::Grass))).collect();
    for p in props.iter_mut() {
        let low = p.species.is_some() && p.cutout != SOLID_PROP && p.cutout != u16::from(PETAL_CUTOUT) && matches!(p.kind, PropKind::Grass | PropKind::Fern | PropKind::Flower);
        if !low {
            continue;
        }
        let Some((_, species, sprite)) = looks.iter().find(|(f, ..)| unit(p.id ^ f.scar.hash, 9) < f.share(p.position)) else { continue };
        if unit(p.id, 10) < restoration::head_start(tended, p.position) / RESISTS_YEARS {
            continue;
        }
        p.kind = PropKind::Grass;
        p.cutout = *sprite;
        // Bred to be even.
        p.params.height = species.genes.height_m * (0.92 + 0.16 * unit(p.id, 11) as f32);
        p.params.width = species.genes.width_m;
        p.scale = 1.0;
        p.emissive = p.emissive.max(species.genes.glow);
        p.species = Some(*species);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{automata::Order, ecomemory::YEAR_S, universe::{succession::{self, Stage}, v10::frame}};

    const PLANET: u64 = 0xA382 << 48 | 4242;
    const R: f64 = 6.0e6;

    fn crop() -> Crop {
        (0..99).find_map(|s| Crop::of(PLANET, s)).unwrap()
    }

    /// A core that went dark in year zero.
    fn dark(site: u64) -> Works {
        Works { planet: PLANET, site, clock: 0.0, charge: 0.0, goods: 0.0, mended: 0.0, order: Order::Guard, dark: 0.0, cut: 0.0 }
    }

    #[test]
    fn half_of_the_installations_of_newer_worlds_have_one() {
        let all: Vec<Crop> = (0..2000).filter_map(|s| Crop::of(PLANET, mix64(s))).collect();
        assert!((900..1100).contains(&all.len()), "{}", all.len());
        for d in [Design::Grain, Design::Metal, Design::Lamp] {
            assert!(all.iter().filter(|c| c.design == d).count() > 250);
        }
        assert!(all.iter().all(|c| (NARROWEST_M..=WIDEST_M).contains(&c.widest)));
        assert!((0..200).all(|s| Crop::of(0xA37D << 48 | 4242, s).is_none()), "older universes have none");
    }

    #[test]
    fn it_advances_only_while_the_core_is_dark() {
        let c = crop();
        let reach = |w: Works, years: f64| c.reach(&w.at(years * YEAR_S));
        let w = dark(c.site);
        assert_eq!(reach(w, 0.0), 0.0);
        let far = [10.0, 50.0, 150.0, 400.0, 900.0].map(|y| reach(w, y));
        assert!(far.windows(2).all(|p| p[1] >= p[0]) && far[0] > BED_M && far[1] > far[0] + 40.0);
        assert_eq!((far[3], far[4]), (c.widest, c.widest));
        let lit = Works { charge: 30.0, order: Order::Fabricate, ..w };
        assert_eq!(reach(lit, 29.0), 0.0);
        assert!(reach(lit, 60.0) > 0.0);
    }

    #[test]
    fn a_field_lasts_and_restored_land_resists_it() {
        let c = crop();
        let at = DVec3::X * R;
        let f = c.field(at, &dark(c.site).at(200.0 * YEAR_S)).unwrap();
        let side = frame(DVec3::X).0;
        let near = (at + side * 60.0).normalize() * R;
        for year in [0.0, 300.0, 5000.0] {
            assert_eq!(succession::over(&[f.scar], &[], near, year).map(|s| s.1), Some(Stage::Bare));
        }
        let kept = [Care { a: near, b: near, reach: 100.0, years: 40.0, full: 0.0 }];
        assert!(succession::over(&[f.scar], &kept, near, 10.0).is_none());
        assert!(succession::over(&[f.scar], &[], (at + side * WIDEST_M).normalize() * R, 10.0).is_none());
        assert!(f.share(near) > 0.6 && f.share((at + side * WIDEST_M).normalize() * R) == 0.0);
    }
}

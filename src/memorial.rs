//! The memorial garden aboard the Lázaro-09: cuttings of wild plants, the
//! beds where they grow with the crew, each under a plate that says where it
//! came from, and the groves they found once set in the ground again.
use crate::{
    ecomemory::YEAR_S,
    restoration::Care,
    universe::{
        cover_species::{self as cover, Species},
        props::{Prop, PropKind, PETAL_CUTOUT, SOLID_PROP},
        v10::{noise, unit},
    },
};
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub const BEDS: usize = 12;
/// Cuttings that the case holds.
pub const CASE: usize = 6;
pub const MAX_GROVES: usize = 64;
/// Ship years in the dark until a plant dies, and of light until it is well.
const DARK_YEARS: f64 = 6.0;
const MEND_YEARS: f64 = 2.0;
/// Share of the core's water that each grown plant gives back.
const RECYCLES: f64 = 0.006;
/// Years until a grove has all its land.
pub const GROVE_YEARS: f64 = 12.0;
const GROVE_M: (f64, f64) = (6.0, 60.0);
/// Growth that a full grove stands for in its land, as in `restoration`.
const CARE_YEARS: f64 = 40.0;
/// How much colder or warmer than home a plant bears, in kelvin.
pub const BEARS_K: f64 = 18.0;
/// Closer than this to where it was cut, a plant is home.
pub const HOME_M: f64 = 1500.0;

/// Glass cases of the expedition museum.
pub const CASES: usize = 6;

/// Centre of a garden bed on the deck, ship metres: the aft port room.
pub fn bed_at(i: usize) -> [f32; 2] {
    [[-6.6, -10.4][i % 2], [-2.6, -6.0, -9.4, -18.6, -22.0, -25.4][i / 2]]
}

/// Centre of a museum case, in the aft starboard room.
pub fn case_at(i: usize) -> [f32; 2] {
    [[6.8, 10.8][i % 2], [-6.0, -19.0, -24.0][i / 2]]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Leaf {
    Grass,
    Reeds,
    Fern,
    Flower,
}

impl Leaf {
    pub fn of(kind: PropKind) -> Option<Self> {
        Some(match kind {
            PropKind::Grass => Self::Grass,
            PropKind::Reeds => Self::Reeds,
            PropKind::Fern => Self::Fern,
            PropKind::Flower => Self::Flower,
            _ => return None,
        })
    }

    pub const fn kind(self) -> PropKind {
        match self {
            Self::Grass => PropKind::Grass,
            Self::Reeds => PropKind::Reeds,
            Self::Fern => PropKind::Fern,
            Self::Flower => PropKind::Flower,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Grass => "capim",
            Self::Reeds => "junco",
            Self::Fern => "samambaia",
            Self::Flower => "flor",
        }
    }
}

/// A plant and the place it was cut from: all that its plate says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cutting {
    pub species: u64,
    pub leaf: Leaf,
    pub planet: u64,
    pub world: String,
    pub at: DVec3,
    pub biome: u16,
    /// Calendar year.
    pub year: f64,
    /// Mean temperature of its home, in kelvin.
    pub warm: f64,
    /// Rooted aboard: only then it takes in open ground.
    pub rooted: bool,
}

impl Cutting {
    pub fn valid(&self) -> bool {
        self.at.is_finite() && self.at.length() > 1.0 && self.year.is_finite() && self.warm.is_finite() && self.world.len() <= 200
    }

    pub fn name(&self) -> String {
        cover::name(self.species, self.leaf.kind())
    }

    pub fn genes(&self) -> cover::Genes {
        cover::genes(self.planet, self.species, self.leaf.kind())
    }

    /// The same kind of plant, wherever it was cut.
    pub fn same(&self, other: &Self) -> bool {
        (self.species, self.leaf, self.planet) == (other.species, other.leaf, other.planet)
    }

    /// Ship years until it is grown: tall plants take longer.
    pub fn grows_in(&self) -> f64 {
        1.0 + 2.0 * f64::from(self.genes().height_m)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bed {
    pub plant: Cutting,
    /// Ship years of light it has had.
    pub age: f64,
    /// 1 is well, 0 is dead.
    pub vigor: f64,
}

impl Bed {
    pub fn grown(&self) -> f64 {
        (self.age / self.plant.grows_in()).clamp(0.0, 1.0)
    }

    pub fn alive(&self) -> bool {
        self.vigor > 0.0
    }

    pub fn ripe(&self) -> bool {
        self.alive() && self.grown() >= 1.0
    }

    fn valid(&self) -> bool {
        self.plant.valid() && self.age.is_finite() && self.age >= 0.0 && (0.0..=1.0).contains(&self.vigor)
    }
}

/// What the garden has to tell after some time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum News {
    Grown(usize),
    Died(usize),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Garden {
    pub held: Vec<Cutting>,
    /// By place; may be shorter than `BEDS`.
    pub beds: Vec<Option<Bed>>,
}

impl Garden {
    pub fn bed(&self, i: usize) -> Option<&Bed> {
        self.beds.get(i)?.as_ref()
    }

    pub fn planted(&self) -> impl Iterator<Item = (usize, &Bed)> {
        self.beds.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?)))
    }

    /// Is this kind already in the case or alive in a bed?
    pub fn has(&self, c: &Cutting) -> bool {
        self.held.iter().any(|h| h.same(c)) || self.planted().any(|(_, b)| b.alive() && b.plant.same(c))
    }

    pub fn plant(&mut self, i: usize, cutting: Cutting) {
        if self.beds.len() <= i {
            self.beds.resize(i + 1, None);
        }
        self.beds[i] = Some(Bed { plant: Cutting { rooted: false, ..cutting }, age: 0.0, vigor: 1.0 });
    }

    /// Lets ship years go by, with the lamps lit or not.
    pub fn pass(&mut self, years: f64, powered: bool) -> Vec<News> {
        let mut news = Vec::new();
        for (i, b) in self.beds.iter_mut().enumerate().filter_map(|(i, b)| Some((i, b.as_mut()?))).filter(|(_, b)| b.alive()) {
            if powered {
                let young = b.grown() < 1.0;
                b.age += years;
                b.vigor = (b.vigor + years / MEND_YEARS).min(1.0);
                if young && b.grown() >= 1.0 {
                    news.push(News::Grown(i));
                }
            } else {
                b.vigor = (b.vigor - years / DARK_YEARS).max(0.0);
                if !b.alive() {
                    news.push(News::Died(i));
                }
            }
        }
        news
    }

    pub fn recycling(&self) -> f64 {
        self.planted().filter(|(_, b)| b.ripe()).count().min(BEDS) as f64 * RECYCLES
    }

    /// Drops what a damaged save could bring.
    pub fn sanitize(&mut self) {
        self.held.retain(Cutting::valid);
        self.held.truncate(CASE);
        self.beds.truncate(BEDS);
        for b in &mut self.beds {
            if b.as_ref().is_some_and(|b| !b.valid()) {
                *b = None;
            }
        }
    }
}

/// A plant of the garden set in open ground.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grove {
    /// Where it stands now; its plate still says where it came from.
    pub planet: u64,
    pub at: DVec3,
    /// World clock when it was set.
    pub clock: f64,
    pub plant: Cutting,
}

impl Grove {
    pub fn valid(&self) -> bool {
        self.at.is_finite() && self.at.length() > 1.0 && self.clock.is_finite() && self.plant.valid()
    }

    /// 0 when set, 1 when it has all its land.
    pub fn grown(&self, clock: f64) -> f64 {
        ((clock - self.clock) / YEAR_S / GROVE_YEARS).clamp(0.0, 1.0)
    }

    pub fn reach(&self, clock: f64) -> f64 {
        GROVE_M.0 + (GROVE_M.1 - GROVE_M.0) * self.grown(clock)
    }

    pub fn home(&self) -> bool {
        self.planet == self.plant.planet && self.at.distance(self.plant.at) < HOME_M
    }

    /// The land it keeps, as a restoration station does.
    pub fn care(&self, clock: f64) -> Option<Care> {
        let years = CARE_YEARS * self.grown(clock);
        (years > 0.0).then_some(Care { a: self.at, b: self.at, reach: self.reach(clock), years, full: 0.0 })
    }

    pub fn stand(&self, clock: f64) -> Stand {
        // In steps: each one draws the plants again.
        let step = (self.grown(clock) * 12.0).floor() / 12.0;
        let kind = self.plant.leaf.kind();
        Stand {
            at: self.at,
            reach: GROVE_M.0 + (GROVE_M.1 - GROVE_M.0) * step,
            species: Species { id: self.plant.species, genes: self.plant.genes() },
            kind,
        }
    }
}

/// A grove as the plants around see it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub at: DVec3,
    pub reach: f64,
    pub species: Species,
    pub kind: PropKind,
}

impl Stand {
    fn share(&self, p: DVec3) -> f64 {
        let edge = ((1.0 - p.distance(self.at) / self.reach) * 3.0).clamp(0.0, 1.0);
        if edge <= 0.0 {
            return 0.0;
        }
        edge * (0.75 + 0.2 * noise(self.species.id, 0x4d45_4d4f, p, 1.0 / 9.0))
    }
}

/// Groves take the place of the low plants around them. Place, identity and
/// yield of each stay, so that picking and regrowth do not change.
pub fn settle(props: &mut [Prop], stands: &[Stand]) {
    if stands.is_empty() {
        return;
    }
    let looks: Vec<(&Stand, u16)> = stands.iter().map(|s| (s, cover::sprite(s.species.id, s.kind))).collect();
    for p in props.iter_mut() {
        let low = p.species.is_some() && p.cutout != SOLID_PROP && p.cutout != u16::from(PETAL_CUTOUT) && matches!(p.kind, PropKind::Grass | PropKind::Fern | PropKind::Flower);
        if !low {
            continue;
        }
        let Some((s, sprite)) = looks.iter().find(|(s, _)| unit(p.id ^ s.species.id, 13) < s.share(p.position)) else { continue };
        p.kind = s.kind;
        p.cutout = *sprite;
        p.params.height = s.species.genes.height_m;
        p.params.width = s.species.genes.width_m;
        p.emissive = p.emissive.max(s.species.genes.glow);
        p.species = Some(s.species);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn cutting(species: u64) -> Cutting {
        Cutting { species, leaf: Leaf::Fern, planet: 9, world: "Mundo I".into(), at: DVec3::X * 6.0e6, biome: 28, year: 2130.0, warm: 290.0, rooted: false }
    }

    #[test]
    fn plants_grow_in_the_light_and_die_in_the_dark() {
        let mut g = Garden::default();
        g.plant(3, Cutting { rooted: true, ..cutting(5) });
        assert_eq!((g.beds.len(), g.bed(0), g.bed(3).unwrap().plant.rooted), (4, None, false));
        assert!(g.has(&cutting(5)) && !g.has(&cutting(6)));
        let need = cutting(5).grows_in();
        assert!((1.0..6.0).contains(&need));
        assert_eq!(g.pass(need * 0.6, true), []);
        assert_eq!((g.pass(need * 0.5, true), g.pass(9.0, true)), (vec![News::Grown(3)], vec![]));
        assert_eq!(g.recycling(), RECYCLES);
        assert_eq!(g.pass(DARK_YEARS * 0.5, false), []);
        assert!((g.bed(3).unwrap().vigor - 0.5).abs() < 1e-9);
        // Light in time saves it.
        g.pass(MEND_YEARS, true);
        assert_eq!(g.bed(3).unwrap().vigor, 1.0);
        assert_eq!((g.pass(40.0, false), g.pass(40.0, false)), (vec![News::Died(3)], vec![]));
        // The plate stays, and light does not bring it back.
        g.pass(5.0, true);
        assert!(!g.bed(3).unwrap().alive() && g.recycling() == 0.0 && !g.has(&cutting(5)));
    }

    #[test]
    fn many_short_steps_are_one_long_step() {
        let (mut a, mut b) = (Garden::default(), Garden::default());
        a.plant(0, cutting(8));
        b.plant(0, cutting(8));
        a.pass(3.0, true);
        (0..300).for_each(|_| drop(b.pass(0.01, true)));
        assert!((a.bed(0).unwrap().age - b.bed(0).unwrap().age).abs() < 1e-9);
    }

    #[test]
    fn a_grove_spreads_over_the_years_and_then_stops() {
        let g = Grove { planet: 9, at: DVec3::X * 6.0e6, clock: 100.0, plant: cutting(5) };
        assert!(g.home() && g.care(100.0).is_none());
        assert_eq!((g.reach(0.0), g.reach(100.0)), (6.0, 6.0));
        let half = g.reach(100.0 + 6.0 * YEAR_S);
        assert!((half - 33.0).abs() < 1e-6);
        let old = 100.0 + 500.0 * YEAR_S;
        assert_eq!((g.reach(old), g.care(old).unwrap().years), (60.0, CARE_YEARS));
        assert!(!Grove { planet: 8, ..g.clone() }.home() && !Grove { at: DVec3::Y * 6.0e6, ..g }.home());
    }

    #[test]
    fn damaged_gardens_open_without_what_is_wrong() {
        let mut g = Garden { held: vec![cutting(1); 9], beds: Vec::new() };
        g.plant(1, cutting(2));
        g.plant(2, cutting(3));
        g.beds[2].as_mut().unwrap().age = f64::NAN;
        g.beds.resize(40, None);
        g.sanitize();
        assert_eq!((g.held.len(), g.beds.len(), g.planted().count()), (CASE, BEDS, 1));
        let text = ron::to_string(&g).unwrap();
        assert_eq!(ron::from_str::<Garden>(&text).unwrap(), g);
        assert_eq!(ron::from_str::<Garden>("()").unwrap(), Garden::default());
    }
}

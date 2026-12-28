//! Core samples: a column of the real ground under a place, and the thin
//! layers in which what happened there can be read, dated and foreseen. A
//! layer that came from somewhere gets thinner with distance, so three cores
//! apart from each other find where it came from.
use crate::{
    core::seed::mix64,
    sensors,
    universe::succession::{Scar, Upset},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub const MAX_CORES: usize = 24;
/// How far down the drill goes, in metres.
pub const DEPTH: u16 = 60;
/// Years that can still be told apart in the soil.
pub const DIARY_YEARS: f64 = 500.0;
const MAX_LAYERS: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trace {
    Charcoal,
    /// Pollen stops for some years.
    Barren,
    /// Coarse sand and snapped branches.
    Debris,
    Ash,
    /// Fine dust of the times when a basalt mountain was shut.
    Dust,
    /// Drops of glass from the great impact.
    Glass,
    /// Pollen of plants from another part of the planet.
    Pollen,
    /// Brick, slag and plastic.
    Human,
}

impl Trace {
    pub const fn of(upset: Upset) -> Self {
        match upset {
            Upset::Fire => Self::Charcoal,
            Upset::Gale => Self::Debris,
            _ => Self::Barren,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Charcoal => "Carvão de incêndio",
            Self::Barren => "Falha no pólen (praga)",
            Self::Debris => "Areia grossa e galhos partidos (vendaval)",
            Self::Ash => "Cinza vulcânica",
            Self::Dust => "Poeira fina de basalto",
            Self::Glass => "Gotas de vidro de um grande impacto",
            Self::Pollen => "Pólen de plantas de longe",
            Self::Human => "Tijolo, escória e plástico",
        }
    }

    /// What strikes again, in a sentence.
    pub const fn event(self) -> &'static str {
        match self {
            Self::Charcoal => "incêndio",
            Self::Debris => "vendaval",
            Self::Pollen => "grande chuva de sementes",
            Self::Dust => "entupimento da montanha oca",
            _ => "praga",
        }
    }

    /// Centimetres beside the source, and metres until a third is left.
    const fn spread(self) -> (f64, f64) {
        match self {
            Self::Ash => (60.0, 2500.0),
            Self::Dust => (12.0, 700.0),
            Self::Glass => (25.0, 8000.0),
            Self::Human => (30.0, 900.0),
            // Blown over from a neighbouring patch.
            _ => (4.0, 600.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub trace: Trace,
    /// What left it.
    pub key: u64,
    pub cm: f64,
    /// Age when drilled, if it can be dated.
    pub years: Option<f64>,
    /// It comes back every so many years.
    pub every: Option<f64>,
    /// Metres to where it came from, read in its thickness.
    pub far: Option<f64>,
    /// What that is, told only once it is found.
    pub name: String,
}

impl Layer {
    /// What struck this very ground; none if it never did, or is healed.
    pub fn struck(scar: &Scar, at: DVec3, year: f64) -> Option<Self> {
        let years = scar.since_at(at, year)?;
        let cm = 0.5 + (mix64(scar.hash) % 20) as f64 / 10.0;
        Some(Self { trace: Trace::of(scar.upset), key: scar.hash, cm, years: Some(years), every: scar.every(), far: None, name: String::new() })
    }

    /// What drifted here from `source`; none where it is too thin to see.
    pub fn drifted(trace: Trace, key: u64, source: DVec3, at: DVec3, name: String) -> Option<Self> {
        let r = at.length();
        let far = (source.normalize() * r).distance(at);
        let (most, scale) = trace.spread();
        let cm = most * (-far / scale).exp();
        (cm >= 0.3).then_some(Self { trace, key, cm, years: None, every: None, far: Some(far), name })
    }

    /// What the wind brought from a patch close by, dated all the same.
    pub fn blown(scar: &Scar, at: DVec3, year: f64) -> Option<Self> {
        let every = scar.every()?;
        let layer = Self::drifted(Trace::of(scar.upset), scar.hash, scar.center, at, "Clareira".into())?;
        Some(Self { years: Some(scar.since(year)), every: Some(every), ..layer })
    }

    /// Years from `year` until it strikes again, for a core of `drilled`.
    pub fn next(&self, drilled: f64, year: f64) -> Option<f64> {
        let (every, years) = (self.every?, self.years?);
        Some(every - (years + year - drilled).rem_euclid(every))
    }

    /// Years of its strikes in `from..to`.
    pub fn strikes(&self, drilled: f64, from: f64, to: f64) -> Option<f64> {
        let last = to + self.next(drilled, to)? - self.every?;
        (from..to).contains(&last).then_some(last)
    }

    fn valid(&self) -> bool {
        let good = |x: Option<f64>| x.is_none_or(|x| x.is_finite() && x >= 0.0);
        self.cm.is_finite() && good(self.years) && good(self.far) && self.every.is_none_or(|e| e.is_finite() && e >= 1.0) && self.name.len() <= 200
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Core {
    pub number: u16,
    pub planet: u64,
    pub at: DVec3,
    pub year: f64,
    /// Block and metres of it, from the ground down; block 0 is a void.
    pub rocks: Vec<(u16, u16)>,
    pub layers: Vec<Layer>,
}

impl Core {
    pub fn valid(&self) -> bool {
        self.at.is_finite()
            && self.at.length() > 1.0
            && self.year.is_finite()
            && self.rocks.iter().map(|r| u32::from(r.1)).sum::<u32>() <= u32::from(DEPTH)
            && self.layers.len() <= MAX_LAYERS
            && self.layers.iter().all(Layer::valid)
    }

    /// Joins metres of the same block; keeps the clearest layers, dated ones
    /// first and youngest on top.
    pub fn new(number: u16, planet: u64, at: DVec3, year: f64, blocks: impl IntoIterator<Item = u16>, mut layers: Vec<Layer>) -> Self {
        let mut rocks: Vec<(u16, u16)> = Vec::new();
        for id in blocks.into_iter().take(DEPTH.into()) {
            match rocks.last_mut() {
                Some(last) if last.0 == id => last.1 += 1,
                _ => rocks.push((id, 1)),
            }
        }
        layers.sort_by(|a, b| a.years.unwrap_or(f64::MAX).total_cmp(&b.years.unwrap_or(f64::MAX)).then(b.cm.total_cmp(&a.cm)));
        layers.truncate(MAX_LAYERS);
        Self { number, planet, at, year, rocks, layers }
    }

    /// Blocks of the column with the depth at which each starts.
    pub fn depths(&self) -> impl Iterator<Item = (u16, u16, u16)> + '_ {
        self.rocks.iter().scan(0, |top, &(id, metres)| {
            let from = *top;
            *top += metres;
            Some((id, from, metres))
        })
    }
}

/// Where a layer came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub trace: Trace,
    pub key: u64,
    pub at: DVec3,
    pub name: String,
}

/// Every source on this planet that the cores agree on.
pub fn sources(cores: &[Core], planet: u64) -> Vec<Source> {
    let mut found: Vec<Source> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let own = || cores.iter().filter(|c| c.planet == planet);
    for l in own().flat_map(|c| &c.layers).filter(|l| l.far.is_some()) {
        if !seen.insert(l.key) {
            continue;
        }
        let heard: Vec<(DVec3, f64)> = own().filter_map(|c| Some((c.at, c.layers.iter().find(|o| o.key == l.key)?.far?))).collect();
        // Two that happen to meet in one point are not proof enough.
        if heard.len() < 3 {
            continue;
        }
        if let [at] = sensors::locate(&heard)[..] {
            found.push(Source { trace: l.trace, key: l.key, at, name: l.name.clone() });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{succession, v10::frame};

    const R: f64 = 6.0e6;
    const PLANET: u64 = 0xA37E << 48 | 4242;

    #[test]
    fn layers_tell_when_the_ground_was_struck_and_when_it_will_be_again() {
        let year = 2500.0;
        let (scar, at) = (0..200)
            .find_map(|i| {
                let at = DVec3::new(1.0, 0.003 * f64::from(i), 0.2).normalize() * R;
                succession::near(PLANET, R, at, 0.0).into_iter().find(|s| s.covers(at)).map(|s| (s, at))
            })
            .expect("no scar");
        let l = Layer::struck(&scar, at, year).unwrap();
        let next = l.next(year, year).unwrap();
        // The land agrees: just before it is old, just after it is bare.
        assert!(scar.since(year + next - 0.1) > 50.0 && scar.since(year + next + 0.1) < 0.2);
        // Read later, the same core still says the same date.
        assert!((l.next(year, year + 10.0).unwrap() - (next - 10.0).rem_euclid(l.every.unwrap())).abs() < 1e-6);
        assert_eq!(l.strikes(year, year, year + next - 0.1), None);
        assert!((l.strikes(year, year, year + next + 1.0).unwrap() - year - next).abs() < 1e-6);
        assert!(Layer::struck(&scar, -at, year).is_none());
    }

    #[test]
    fn three_cores_find_the_source_of_a_layer_and_two_do_not() {
        let home = DVec3::X * R;
        let (east, north) = frame(DVec3::X);
        let source = (home + east * 1100.0 + north * 700.0).normalize() * (R + 80.0);
        let core = |n: u16, x: f64, y: f64| {
            let at = (home + east * x + north * y).normalize() * R;
            let l = Layer::drifted(Trace::Human, 7, source, at, "posto".into()).unwrap();
            Core::new(n, PLANET, at, 0.0, [1, 1, 0, 0, 20], vec![l])
        };
        let mut all = vec![core(1, 0.0, 0.0), core(2, 400.0, 0.0)];
        assert!(all[1].layers[0].cm > all[0].layers[0].cm, "thicker closer to it");
        assert!(sources(&all, PLANET).is_empty());
        all.push(core(3, 0.0, 400.0));
        let found = sources(&all, PLANET);
        assert_eq!(found.len(), 1);
        assert!(found[0].at.distance(source) < 100.0);
        assert!(sources(&all, PLANET ^ 1).is_empty());
        assert_eq!(all[0].rocks, [(1, 2), (0, 2), (20, 1)]);
        assert_eq!(all[0].depths().last(), Some((20, 4, 1)));
        assert!(all.iter().all(Core::valid));
        let back: Vec<Core> = ron::from_str(&ron::to_string(&all).unwrap()).unwrap();
        assert_eq!(back, all);
        let far = (home + east * 9000.0).normalize() * R;
        assert!(Layer::drifted(Trace::Human, 7, source, far, String::new()).is_none(), "too thin");
    }
}

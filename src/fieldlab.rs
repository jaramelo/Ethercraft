//! The portable laboratory: what it writes down about a place, and what the
//! years changed between two readings of the same thing.
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Readings this close belong to the same dossier.
pub const REACH_M: f64 = 400.0;
pub const MAX_DOSSIERS: usize = 48;
pub const MAX_SAMPLES: usize = 24;
/// Years between two readings before they are worth comparing.
pub const APART_YEARS: f64 = 5.0;
const MAX_NAME: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Matter {
    Rock,
    Plant,
    Insect,
    Tissue,
    Water,
    Air,
}

impl Matter {
    pub const ALL: [Self; 6] = [Self::Rock, Self::Plant, Self::Insect, Self::Tissue, Self::Water, Self::Air];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Rock => "Rocha",
            Self::Plant => "Planta",
            Self::Insect => "Inseto",
            Self::Tissue => "Tecido animal",
            Self::Water => "Líquido",
            Self::Air => "Ar",
        }
    }

    /// Only a living world has these.
    pub const fn alive(self) -> bool {
        matches!(self, Self::Plant | Self::Insect | Self::Tissue)
    }
}

/// What a reading measures, by matter:
/// rock: atomic number of the main element after oxygen, its %, depth in m, Mohs hardness;
/// plant: °C, plants of the kind within 15 m, disease 0/1, stage of the land 0..=3;
/// insect: °C, flowers within 25 m, disease 0/1, stage of the land;
/// tissue: °C, % of the population left by hunting, kinds that live here, size in m;
/// liquid: °C, soluble elements in the bed %, disease on the banks 0/1, ash 0/1;
/// air: °C, kPa, oxygen %, 0 clean, 1 spores, 2 ash.
pub type Figures = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// World year.
    pub year: f64,
    pub figures: Figures,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sample {
    pub matter: Matter,
    /// Block, species, lineage or liquid; 0 for air.
    pub id: u64,
    pub name: String,
    pub first: Look,
    pub last: Look,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dossier {
    pub planet: u64,
    pub number: u16,
    pub name: String,
    pub at: DVec3,
    /// The world had life when this was opened.
    pub living: bool,
    pub samples: Vec<Sample>,
    pub done: bool,
}

/// What a new reading was to the dossier.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    New,
    /// Read again too soon to say anything.
    Again,
    /// Years later: how many, and what is different.
    Later(f64, Option<String>),
    /// No room left for another kind.
    Full,
}

const fn stage(n: f32) -> &'static str {
    match n as i32 {
        0 => "terra nua",
        1 => "campo de pioneiras",
        2 => "capoeira",
        _ => "vegetação madura",
    }
}

fn symbol(z: f32) -> &'static str {
    crate::universe::geochemistry::element(z as u8).map_or("?", |e| e.name)
}

pub fn describe(matter: Matter, f: &Figures) -> String {
    let ill = |x: f32, text: &'static str| if x > 0.5 { text } else { "" };
    match matter {
        Matter::Rock => format!("{} {:.0}% · {:.0} m de profundidade · dureza {:.1}", symbol(f[0]), f[1], f[2], f[3]),
        Matter::Plant => format!("{:.0} °C · {:.0} pé(s) em 15 m · {}{}", f[0], f[1], stage(f[3]), ill(f[2], " · doente")),
        Matter::Insect => format!("{:.0} °C · {:.0} flor(es) em 25 m · {}{}", f[0], f[1], stage(f[3]), ill(f[2], " · flores doentes")),
        Matter::Tissue => {
            let kinds = if f[2] > 0.0 { format!(" · {:.0} espécie(s) no lugar", f[2]) } else { String::new() };
            format!("{:.0} °C · população em {:.0}% do natural{kinds} · {:.1} m", f[0], f[1], f[3])
        }
        Matter::Water => format!("{:.0} °C · leito com {:.0}% de elementos solúveis{}{}", f[0], f[1], ill(f[2], " · esporos na margem"), ill(f[3], " · cinza")),
        Matter::Air => format!("{:.0} °C · {:.1} kPa · O₂ {:.0}%{}", f[0], f[1], f[2], match f[3] as i32 { 1 => " · esporos", 2 => " · cinza", _ => "" }),
    }
}

/// What is different between two readings, or None.
pub fn change(matter: Matter, a: &Figures, b: &Figures) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    let mut flag = |i: usize, came: &str, went: &str| match (a[i] > 0.5, b[i] > 0.5) {
        (false, true) => out.push(came.into()),
        (true, false) => out.push(went.into()),
        _ => {}
    };
    match matter {
        Matter::Rock => {}
        Matter::Plant | Matter::Insect => {
            flag(2, "adoeceu", "a doença passou");
            if a[3] != b[3] {
                out.push(format!("a terra era {} e agora é {}", stage(a[3]), stage(b[3])));
            }
            let what = if matter == Matter::Plant { "pés" } else { "flores" };
            if (a[1] - b[1]).abs() >= (a[1].max(b[1]) * 0.25).max(3.0) {
                out.push(format!("eram {:.0} {what} por perto e agora são {:.0}", a[1], b[1]));
            }
        }
        Matter::Tissue => {
            if (a[1] - b[1]).abs() >= 5.0 {
                out.push(format!("a população foi de {:.0}% para {:.0}% do natural", a[1], b[1]));
            }
            if a[2] != b[2] {
                out.push(format!("eram {:.0} espécies no lugar e agora são {:.0}", a[2], b[2]));
            }
        }
        Matter::Water => {
            flag(2, "há esporos na margem", "a margem ficou livre de esporos");
            flag(3, "há cinza na água", "a cinza foi embora");
        }
        Matter::Air if a[3] != b[3] => {
            let load = |x: f32| match x as i32 { 1 => "com esporos", 2 => "com cinza", _ => "limpo" };
            out.push(format!("o ar era {} e agora está {}", load(a[3]), load(b[3])));
        }
        Matter::Air => {}
    }
    (!out.is_empty()).then(|| out.join("; "))
}

impl Dossier {
    pub fn valid(&self) -> bool {
        self.at.is_finite()
            && self.name.len() <= MAX_NAME
            && self.samples.len() <= MAX_SAMPLES
            && self.samples.iter().all(|s| {
                s.name.len() <= MAX_NAME && [s.first, s.last].iter().all(|l| l.year.is_finite() && l.figures.iter().all(|f| f.is_finite()))
            })
    }

    pub fn covers(&self, planet: u64, at: DVec3) -> bool {
        self.planet == planet && self.at.distance(at) < REACH_M
    }

    pub fn has(&self, matter: Matter) -> bool {
        self.samples.iter().any(|s| s.matter == matter)
    }

    /// Matters still to read. Liquids are asked of living worlds only: a dead
    /// one may not have any.
    pub fn missing(&self) -> Vec<Matter> {
        Matter::ALL.into_iter().filter(|m| (self.living || !(m.alive() || *m == Matter::Water)) && !self.has(*m)).collect()
    }

    /// Year of the latest reading.
    pub fn latest(&self) -> f64 {
        self.samples.iter().map(|s| s.last.year).fold(f64::MIN, f64::max)
    }

    pub fn add(&mut self, matter: Matter, id: u64, name: &str, look: Look) -> News {
        if let Some(s) = self.samples.iter_mut().find(|s| s.matter == matter && s.id == id) {
            let years = look.year - s.last.year;
            if years < APART_YEARS {
                // The later figures of one visit do not hide the older ones.
                return News::Again;
            }
            let diff = change(matter, &s.last.figures, &look.figures);
            s.last = look;
            return News::Later(years, diff);
        }
        if self.samples.len() >= MAX_SAMPLES {
            return News::Full;
        }
        self.samples.push(Sample { matter, id, name: name.chars().take(60).collect(), first: look, last: look });
        News::New
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dossier(living: bool) -> Dossier {
        Dossier { planet: 1, number: 1, name: "Dossiê 1".into(), at: DVec3::X * 1e6, living, samples: Vec::new(), done: false }
    }

    fn look(year: f64, figures: Figures) -> Look {
        Look { year, figures }
    }

    #[test]
    fn a_living_place_asks_for_six_things_and_a_dead_one_for_two() {
        let mut d = dossier(true);
        assert_eq!(d.missing(), Matter::ALL);
        for (i, m) in Matter::ALL.into_iter().enumerate() {
            assert_eq!(d.missing().len(), 6 - i);
            assert_eq!(d.add(m, 7, "x", look(0.0, [0.0; 4])), News::New);
        }
        assert!(d.missing().is_empty() && d.valid());
        assert_eq!(dossier(false).missing(), [Matter::Rock, Matter::Air]);
    }

    #[test]
    fn only_years_make_a_comparison_and_the_first_reading_stays() {
        let mut d = dossier(true);
        d.add(Matter::Plant, 7, "x", look(10.0, [20.0, 40.0, 0.0, 3.0]));
        assert_eq!(d.add(Matter::Plant, 7, "x", look(12.0, [20.0, 0.0, 1.0, 0.0])), News::Again);
        assert_eq!(d.samples[0].last.year, 10.0);
        let News::Later(years, Some(text)) = d.add(Matter::Plant, 7, "x", look(40.0, [20.0, 4.0, 1.0, 1.0])) else { panic!() };
        assert!(years == 30.0 && text.contains("adoeceu") && text.contains("vegetação madura") && text.contains("pioneiras") && text.contains("40 pés"), "{text}");
        assert_eq!((d.samples[0].first.year, d.samples[0].last.year), (10.0, 40.0));
        // Same land, decades later.
        assert_eq!(d.add(Matter::Plant, 7, "x", look(90.0, [20.0, 5.0, 1.0, 1.0])), News::Later(50.0, None));
        // A stone does not change, whatever is said about it.
        assert_eq!(change(Matter::Rock, &[8.0, 40.0, 2.0, 6.0], &[14.0, 10.0, 9.0, 1.0]), None);
    }

    #[test]
    fn a_dossier_has_a_last_page_and_damaged_ones_are_refused() {
        let mut d = dossier(true);
        for i in 0..MAX_SAMPLES as u64 {
            assert_eq!(d.add(Matter::Rock, i, "x", look(0.0, [0.0; 4])), News::New);
        }
        assert_eq!(d.add(Matter::Air, 0, "x", look(0.0, [0.0; 4])), News::Full);
        assert!(d.valid());
        d.samples[3].last.figures[1] = f32::NAN;
        assert!(!d.valid());
    }

    #[test]
    fn every_matter_reads_in_words() {
        for m in Matter::ALL {
            let text = describe(m, &[14.0, 30.0, 1.0, 1.0]);
            assert!(text.len() > 10 && !text.contains("NaN"), "{text}");
        }
    }
}

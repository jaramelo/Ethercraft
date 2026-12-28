//! Earth-descended food lineages. Rank controls form and climatic niche;
//! planetary descent controls size, pigmentation and maturation, not ancestry.
use super::{ecology::SubBiome, taxonomy::Taxon};
use crate::core::seed::mix64;

pub const SEED_FIRST: u16 = 580;
pub const LINEAGES: u8 = 6;
pub const COUNT: u8 = 42;
pub const CULTIVAR_SEED_FIRST: u16 = 700;
pub const CULTIVAR_NAMES: [&str; 7] = [
    "ancestral",
    "precoce",
    "alpina",
    "estival",
    "de várzea",
    "anã",
    "rubra",
];

pub const fn seed_id(slot: u8) -> u16 {
    if slot < LINEAGES {
        SEED_FIRST + slot as u16
    } else {
        CULTIVAR_SEED_FIRST + (slot - LINEAGES) as u16
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Grain,
    Berry,
    Orchard,
}

pub fn seed_slot(id: u16) -> Option<u8> {
    if (CULTIVAR_SEED_FIRST..CULTIVAR_SEED_FIRST + 36).contains(&id) {
        return Some((id - CULTIVAR_SEED_FIRST) as u8 + LINEAGES);
    }
    id.checked_sub(SEED_FIRST)
        .filter(|s| *s < u16::from(LINEAGES))
        .map(|s| s as u8)
}

pub fn temperature(planet: u64, radius: f64, p: glam::DVec3) -> f64 {
    super::planet::Planet::air_at(planet, p).surface_temperature_k
        - (p.length() - radius).max(0.0) * 0.0045
        - super::planet::Planet::polar_chill(planet, p.normalize().y)
}

#[derive(Clone, Copy, Debug)]
pub struct Species {
    pub slot: u8,
    pub taxon: Taxon,
    pub form: Form,
    pub stage_seconds: f64,
    pub height: f32,
    pub cultivar: u8,
    pub hue: f32,
    pub ideal_temperature: f64,
    pub ideal_moisture: f64,
}

pub fn species(planet: u64, slot: u8) -> Species {
    let slot = slot % COUNT;
    let cultivar = slot / LINEAGES;
    let (class, order, family, genus, ancestor, form, height) = match slot % LINEAGES {
        0 => (
            "Liliopsida",
            "Poales",
            "Poaceae",
            "Triticum",
            "trigos da Terra",
            Form::Grain,
            0.9,
        ),
        1 => (
            "Liliopsida",
            "Poales",
            "Poaceae",
            "Sorghum",
            "sorgos da Terra",
            Form::Grain,
            1.2,
        ),
        2 => (
            "Magnoliopsida",
            "Rosales",
            "Rosaceae",
            "Rubus",
            "amoras da Terra",
            Form::Berry,
            0.85,
        ),
        3 => (
            "Magnoliopsida",
            "Ericales",
            "Ericaceae",
            "Vaccinium",
            "mirtilos da Terra",
            Form::Berry,
            0.65,
        ),
        4 => (
            "Magnoliopsida",
            "Rosales",
            "Rosaceae",
            "Malus",
            "macieiras da Terra",
            Form::Orchard,
            2.8,
        ),
        _ => (
            "Magnoliopsida",
            "Rosales",
            "Rosaceae",
            "Prunus",
            "ameixeiras da Terra",
            Form::Orchard,
            3.4,
        ),
    };
    let gene = (mix64(planet ^ u64::from(slot) ^ 0x464f_4f44) & 255) as f64 / 255.0;
    Species {
        slot,
        taxon: Taxon {
            phylum: "Tracheophyta",
            class,
            order,
            family,
            genus,
            ancestor,
            adaptation: "linhagem de cultivo da diáspora, adaptada ao clima local",
        },
        form,
        stage_seconds: (60.0 + gene * 45.0)
            * if form == Form::Orchard { 3.0 } else { 1.0 }
            * [1.0, 0.65, 1.15, 0.9, 1.1, 0.8, 1.05][usize::from(cultivar)],
        height: height
            * (0.85 + gene as f32 * 0.3)
            * [1.0, 0.85, 0.75, 1.2, 1.1, 0.5, 0.95][usize::from(cultivar)],
        cultivar,
        hue: [105.0, 85.0, 135.0, 65.0, 120.0, 95.0, 345.0][usize::from(cultivar)]
            + gene as f32 * 12.0,
        ideal_temperature: [291.0, 290.0, 280.0, 303.0, 294.0, 287.0, 296.0][usize::from(cultivar)],
        ideal_moisture: [0.55, 0.45, 0.5, 0.25, 0.85, 0.45, 0.65][usize::from(cultivar)],
    }
}

impl Species {
    pub fn seed_id(self) -> u16 {
        seed_id(self.slot)
    }
    pub fn name(self, planet: u64) -> String {
        format!(
            "{} · {}",
            super::taxonomy::binomial(&self.taxon, mix64(planet ^ u64::from(self.slot % LINEAGES))),
            CULTIVAR_NAMES[usize::from(self.cultivar)]
        )
    }
    pub fn suits(self, kind: SubBiome, temperature: f64, moisture: f64) -> bool {
        use SubBiome::*;
        if !(276.0..=310.0).contains(&temperature) {
            return false;
        }
        if self.cultivar != 0
            && ((temperature - self.ideal_temperature).abs() > 9.0
                || (moisture - self.ideal_moisture).abs() > 0.32)
        {
            return false;
        }
        match self.slot % LINEAGES {
            0 => matches!(kind, Meadow | Upland) && temperature < 299.0 && moisture > 0.30,
            1 => matches!(kind, DryMeadow | Meadow) && temperature > 287.0 && moisture > 0.16,
            2 => matches!(kind, Woodland | Riparian | CoastalGrove) && moisture > 0.45,
            3 => {
                matches!(kind, BorealWoodland | Woodland | Upland)
                    && temperature < 294.0
                    && moisture > 0.40
            }
            4 | 5 => {
                matches!(kind, Woodland | Meadow | CoastalGrove)
                    && moisture > 0.38
                    && temperature > 282.0
            }
            _ => false,
        }
    }
    pub fn cutout(self, stage: u8) -> u8 {
        8 + self.form as u8 * 4 + stage.min(3)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forty_two_cultivars_have_unique_stable_ids_and_phenotypes() {
        let mut ids = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for slot in 0..COUNT {
            let s = species(4242, slot);
            assert!(ids.insert(s.seed_id()));
            assert!(names.insert(s.name(4242)));
            assert_eq!(seed_slot(s.seed_id()), Some(slot));
            assert_eq!(
                crate::cuisine::base_produce(crate::cuisine::produce(slot)),
                590 + u16::from(slot % LINEAGES)
            );
            assert!(crate::items::is_placeable(s.seed_id()));
            assert!(crate::items::definition(s.seed_id()).is_some());
            assert!(crate::items::definition(crate::cuisine::produce(slot)).is_some());
            assert!(s.height.is_finite() && s.stage_seconds > 0.0);
        }
        assert_eq!(ids.len(), 42);
        assert!(species(4242, 6).stage_seconds < species(4242, 0).stage_seconds);
        assert!(species(4242, 30).height < species(4242, 0).height);
    }
    #[test]
    fn lineages_are_stable_and_respect_niches() {
        for slot in 0..COUNT {
            let s = species(4242, slot);
            assert_eq!(s.name(4242), species(4242, slot).name(4242));
            assert_eq!(seed_slot(s.seed_id()), Some(slot));
            assert!(!s.suits(SubBiome::SaltFlat, 290.0, 0.6));
            assert!(!s.suits(SubBiome::Meadow, 250.0, 0.6));
            assert!(!s.suits(SubBiome::Woodland, 290.0, 0.0));
        }
        assert!(species(1, 0).suits(SubBiome::Meadow, 290.0, 0.6));
        assert!(species(1, 4).suits(SubBiome::Woodland, 290.0, 0.6));
    }
}

//! Life under the ground (worldgen v14): each province of the caves has its
//! own cast, fed by the chemistry of the rock and not by the sun. The vents
//! that feed it swell and fade over decades, so a province met twice may be
//! awake once and dormant the next time. Nothing here is stored or shapes the
//! terrain; what the player killed is kept by `ecomemory`.
use super::{
    caves::CaveBiome,
    exobio::{self, Home, Id},
};
use crate::{core::seed::{mix64, spatial_seed, unit_float}, ecomemory::PlaceId};
use glam::DVec3;

/// Side of a province. Its caves may still hold more than one cave biome.
pub const PROVINCE_M: f64 = 1024.0;
/// Metres of rock overhead where the surface stops mattering.
pub const DEEP_M: f64 = 6.0;
/// Marks a cave province among the regions of `ecomemory`: above every block
/// id a surface biome can have.
const CAVES: u16 = 0xC000;
const PRODUCERS: usize = 2;
const GRAZERS: usize = 3;
pub const CAST: usize = PRODUCERS + GRAZERS + 1;
/// Below this the vents sleep, and so does whoever can.
const DORMANT: f64 = 0.45;

const BIOMES: [CaveBiome; 5] = [CaveBiome::KarstDripstone, CaveBiome::BiolumGrotto, CaveBiome::CrystalGeode, CaveBiome::MagmaChamber, CaveBiome::CryoCavern];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Producer,
    Grazer,
    Hunter,
}

impl Role {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Producer => "vive da rocha",
            Self::Grazer => "come os tapetes",
            Self::Hunter => "caça",
        }
    }
}

/// Region of `ecomemory` for the cave at `at`.
pub fn place(cave: CaveBiome, at: DVec3) -> PlaceId {
    let code = BIOMES.iter().position(|b| *b == cave).unwrap_or(0) as u16;
    (CAVES | code, (at / PROVINCE_M).floor().as_i64vec3().to_array())
}

pub fn biome_of(place: &PlaceId) -> Option<CaveBiome> {
    (place.0 & CAVES == CAVES).then(|| BIOMES.get(usize::from(place.0 & !CAVES)).copied()).flatten()
}

pub const fn source(cave: CaveBiome) -> &'static str {
    match cave {
        CaveBiome::KarstDripstone => "oxidação do ferro na água das fendas",
        CaveBiome::BiolumGrotto => "fermentação sem oxigênio",
        CaveBiome::CrystalGeode => "radiação natural da rocha",
        CaveBiome::MagmaChamber => "enxofre dos gases vulcânicos",
        CaveBiome::CryoCavern => "ferro dissolvido sob o gelo",
    }
}

/// The kinds of a province, producers first, then grazers, then the hunter.
#[derive(Clone, Debug, PartialEq)]
pub struct Community {
    pub place: PlaceId,
    pub cave: CaveBiome,
    pub cast: Vec<(Id, Role)>,
    seed: u64,
}

/// The sleeping form of a phylum that has one, or the waking one.
fn form(id: Id, dormant: bool) -> Id {
    let latin = exobio::get(id).latin;
    match dormant {
        true if latin.ends_with("redoxota") => id + 1,
        false if latin.ends_with("anoxota") => id - 1,
        _ => id,
    }
}

fn role(id: Id) -> Option<Role> {
    let p = exobio::get(id);
    if p.home != Home::Cave || p.latin.ends_with("anoxota") || p.size >= 15.0 {
        return None;
    }
    Some(match (p.rooted(), p.hostile()) {
        (true, false) => Role::Producer,
        (false, true) => Role::Hunter,
        (false, false) if !p.latin.starts_with("LithoBacter") && !p.latin.starts_with("LithoArcha") => Role::Grazer,
        _ => return None,
    })
}

impl Community {
    /// None before worldgen v14, where caves draw their life one by one.
    pub fn new(planet: u64, place: PlaceId) -> Option<Self> {
        let cave = biome_of(&place).filter(|_| super::formation::v14(planet))?;
        let [x, y, z] = place.1;
        let seed = mix64(spatial_seed(planet, 0x554e_4445_5257, x, y, z) ^ u64::from(place.0));
        let mut cast = Vec::with_capacity(CAST);
        for (want, count) in [(Role::Producer, PRODUCERS), (Role::Grazer, GRAZERS), (Role::Hunter, 1)] {
            let mut able: Vec<Id> = (0..exobio::known(planet) as Id).filter(|id| role(*id) == Some(want)).collect();
            able.sort_by_key(|id| mix64(seed ^ u64::from(*id).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            cast.extend(able.into_iter().take(count).map(|id| (id, want)));
        }
        Some(Self { place, cave, cast, seed })
    }

    /// Food the rock gives in `year`: 0.2 (asleep) to 1.
    pub fn energy(&self, year: f64) -> f64 {
        let period = 30.0 + 120.0 * unit_float(mix64(self.seed ^ 0x5045_5249));
        let phase = unit_float(mix64(self.seed ^ 0x5048_4153));
        0.6 + 0.4 * ((year / period + phase) * std::f64::consts::TAU).sin()
    }

    pub fn dormant(&self, year: f64) -> bool {
        self.energy(year) < DORMANT
    }

    /// Whole years until it wakes or falls asleep.
    pub fn turns_in(&self, year: f64) -> u32 {
        let now = self.dormant(year);
        (1..=150).find(|y| self.dormant(year + f64::from(*y)) != now).unwrap_or(150)
    }

    /// Plenty of each of the cast (1 is a rich year), where only a share
    /// `left` of each survived the player. Hunger climbs the chain; whoever
    /// loses its eater spreads.
    pub fn numbers(&self, year: f64, left: &[f64]) -> Vec<f64> {
        let share = |i: usize| left.get(i).copied().unwrap_or(1.0);
        let mean = |role: Role, value: &dyn Fn(usize) -> f64| {
            let of: Vec<f64> = (0..self.cast.len()).filter(|i| self.cast[*i].1 == role).map(value).collect();
            if of.is_empty() { 0.0 } else { of.iter().sum::<f64>() / of.len() as f64 }
        };
        let relief = |eater: Role| 1.0 + 0.4 * (1.0 - mean(eater, &share)).clamp(0.0, 1.0);
        let energy = self.energy(year);
        let mats = energy * mean(Role::Producer, &share);
        let herds = mats * relief(Role::Hunter) * mean(Role::Grazer, &share);
        (0..self.cast.len()).map(|i| share(i) * match self.cast[i].1 {
            Role::Producer => energy * relief(Role::Grazer),
            Role::Grazer => mats * relief(Role::Hunter),
            Role::Hunter => herds,
        }).collect()
    }

    /// Who settles a site of the caves, in the form of the season; None when
    /// the site stays empty in these years.
    pub fn settler(&self, hash: u64, rooted: bool, year: f64, numbers: &[f64]) -> Option<Id> {
        let able: Vec<usize> = (0..self.cast.len()).filter(|i| exobio::get(self.cast[*i].0).rooted() == rooted).collect();
        let total: f64 = able.iter().map(|i| numbers[*i]).sum();
        let roll = |salt: u64| unit_float(mix64(hash ^ salt));
        if able.is_empty() || roll(0x454d_5054) >= total / able.len() as f64 {
            return None;
        }
        let mut pick = roll(0x5049_434b) * total;
        let i = able.iter().copied().find(|i| {
            pick -= numbers[*i];
            pick < 0.0
        })?;
        Some(form(self.cast[i].0, self.dormant(year)))
    }

    /// Place in the cast of a phylum, whatever its present form.
    pub fn slot(&self, id: Id) -> Option<u8> {
        self.cast.iter().position(|(kind, _)| *kind == form(id, false)).map(|i| i as u8)
    }

    /// The phylum of slot `i` as it lives in `year`.
    pub fn kind(&self, i: usize, year: f64) -> &'static exobio::Phylum {
        exobio::get(form(self.cast[i].0, self.dormant(year)))
    }
}

/// Share of a province's population that one death takes.
pub const fn toll(role: Role) -> f64 {
    match role {
        Role::Producer => 0.05,
        Role::Grazer => 0.08,
        Role::Hunter => 0.20,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V14: u64 = 0xA37E << 48 | 7919;

    fn some(n: i64) -> Vec<Community> {
        (0..n).map(|i| Community::new(V14, place(BIOMES[(i % 5) as usize], DVec3::new(i as f64 * PROVINCE_M, 5.0e6, 0.0))).unwrap()).collect()
    }

    #[test]
    fn every_province_has_a_whole_chain_of_its_own() {
        let all = some(200);
        for c in &all {
            let count = |r| c.cast.iter().filter(|m| m.1 == r).count();
            assert_eq!((count(Role::Producer), count(Role::Grazer), count(Role::Hunter)), (PRODUCERS, GRAZERS, 1));
            assert_eq!(biome_of(&c.place), Some(c.cave));
            assert_eq!(*c, Community::new(V14, c.place).unwrap());
        }
        let mut casts: Vec<_> = all.iter().map(|c| c.cast.iter().map(|m| m.0).collect::<Vec<_>>()).collect();
        casts.sort();
        casts.dedup();
        assert!(casts.len() > 100, "{}", casts.len());
        assert!(Community::new(0xA37D << 48 | 7919, all[0].place).is_none(), "older universes keep their caves");
        assert!(Community::new(V14, (161, [0; 3])).is_none(), "a surface region is no cave");
    }

    #[test]
    fn provinces_sleep_and_wake_over_decades() {
        let all = some(200);
        let asleep = all.iter().filter(|c| c.dormant(0.0)).count();
        assert!((30..110).contains(&asleep), "{asleep}");
        let turned = all.iter().filter(|c| c.dormant(0.0) != c.dormant(26.0)).count();
        assert!(turned > 40, "a round trip of 26 years changes some: {turned}");
        for c in &all {
            assert!((0.19..=1.01).contains(&c.energy(13.0)));
            let turn = f64::from(c.turns_in(0.0));
            assert!(c.dormant(turn) != c.dormant(0.0) && c.dormant(turn - 1.0) == c.dormant(0.0));
        }
    }

    #[test]
    fn hunger_climbs_the_chain_and_prey_spread_without_hunters() {
        let c = &some(1)[0];
        let whole = c.numbers(0.0, &[]);
        let hunter = CAST - 1;
        let no_mats = c.numbers(0.0, &[0.0, 0.0]);
        assert!(no_mats.iter().all(|n| *n == 0.0), "without the mats nobody eats: {no_mats:?}");
        let mut left = vec![1.0; CAST];
        left[hunter] = 0.0;
        let free = c.numbers(0.0, &left);
        assert!(free[hunter] == 0.0 && free[PRODUCERS] > whole[PRODUCERS] * 1.3);
        left = vec![1.0; CAST];
        left[PRODUCERS] = 0.0;
        let fewer = c.numbers(0.0, &left);
        assert!(fewer[hunter] < whole[hunter] && fewer[0] > whole[0]);
    }

    #[test]
    fn settlers_follow_the_numbers_and_the_season() {
        for c in &some(40) {
            let year = (0..300).map(f64::from).find(|y| c.dormant(*y)).unwrap();
            let rich = (0..300).map(f64::from).max_by(|a, b| c.energy(*a).total_cmp(&c.energy(*b))).unwrap();
            let settled = |y: f64| (0..600).filter_map(|h| c.settler(mix64(h), h % 2 == 0, y, &c.numbers(y, &[]))).collect::<Vec<_>>();
            let (poor, full) = (settled(year), settled(rich));
            assert!(poor.len() * 3 < full.len() * 2, "{} {}", poor.len(), full.len());
            assert!(poor.iter().all(|id| !exobio::get(*id).latin.ends_with("redoxota")));
            assert!(full.iter().all(|id| !exobio::get(*id).latin.ends_with("anoxota")));
            assert!(poor.iter().chain(&full).all(|id| c.slot(*id).is_some()));
        }
    }
}

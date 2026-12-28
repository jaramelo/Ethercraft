//! Genetic archaeology: which species a world has lost, the strands of them
//! that ruins and frozen banks still hold, and how much of a genome is needed
//! to bring one back. Everything is worked out from the seed and the real
//! traits of the catalogue; only what the player read is remembered.
use crate::{
    core::seed::{mix64, unit_float},
    ecomemory::YEAR_S,
    universe::{
        climate_v10,
        exobio::{self, look, ExobiologySpawnContext, Home, Id, Place},
        planet::Planet,
    },
    vivarium::{self, Climate, Role},
};
use glam::DVec3;
use serde::{Deserialize, Serialize};

/// Characters read from a genome.
pub const LOCI: u32 = 24;
const ALL: u32 = (1 << LOCI) - 1;
/// Characters that give the species its name, and the least needed to rebuild.
pub const NAMED: u32 = 8;
pub const NEEDED: u32 = 12;
/// Share of the genome that must be right, relatives included.
pub const FAITHFUL: f64 = 0.8;
/// Resin of the culture medium, and cycles until the founders are ready.
pub const MEDIUM: u16 = 4;
pub const GESTATION: f64 = 2.0 * vivarium::QUARANTINE;
/// Years in which two thirds of a bank without power are gone.
const DECAY_YEARS: f64 = 220.0;
/// Side of the ground that shares the same two buried species.
const DIG_M: f64 = 260.0;
const STRAND: f64 = 0.6;
/// Share of a planet that a refuge starts from, and where it is given up.
const FOUNDED: f64 = 0.05;
const GONE: f64 = 0.02;
const REFUGE_M: f64 = 120.0;
const SPREAD_M: f64 = 3000.0;
pub const MAX_REFUGES: usize = 64;

/// The traits of a species as separate characters; two species share those
/// that are equal.
fn loci(id: Id) -> &'static [u32; LOCI as usize] {
    static TABLE: std::sync::OnceLock<Vec<[u32; LOCI as usize]>> = std::sync::OnceLock::new();
    &TABLE.get_or_init(|| (0..exobio::COUNT as Id).map(read_traits).collect())[usize::from(id) % exobio::COUNT]
}

fn read_traits(id: Id) -> [u32; LOCI as usize] {
    let p = exobio::get(id);
    let bits = |mask: u32| p.look & mask;
    // The name of a trait stands for it, whatever its place in the enum.
    let kind = |x: &dyn std::fmt::Debug| format!("{x:?}").bytes().fold(0x811c_9dc5, |h: u32, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    let climate = Climate::ALL.into_iter().max_by(|a, b| a.comfort(id).total_cmp(&b.comfort(id)));
    let [r, g, b] = p.rgb;
    let medium = u32::from(p.swims()) | u32::from(p.flies()) << 1;
    let hue = if r >= g && r >= b { 0 } else if g >= b { 1 } else { 2 };
    [
        kind(&p.plan),
        kind(&std::mem::discriminant(&p.plan)),
        u32::from(p.rooted()),
        medium,
        kind(&p.home),
        kind(&climate),
        kind(&p.act),
        u32::from(p.hostile()),
        bits(look::SHELL | look::METAL | look::ROCK),
        bits(look::FUR | look::ICE | look::CRYSTAL),
        bits(look::HORN | look::TUSK | look::SPINE),
        bits(look::WING | look::SAILS | look::STREAMERS),
        bits(look::TAIL | look::LONG | look::RINGS | look::PLUMP),
        bits(look::GLOW | look::LURE),
        bits(look::GARDEN | look::FUNGI),
        bits(look::EARS | look::ANTENNAE),
        bits(look::JAWS | look::CLAWS | look::STING | look::BALEEN),
        (p.size.max(0.01).log2() + 8.0) as u32,
        hue,
        u32::from(r.max(g).max(b)) / 64,
        u32::from(p.yields[0]),
        u32::from(p.yields[1]),
        u32::from(p.yields[2]),
        kind(&exobio::kingdom(id)),
    ]
}

/// Characters, among those of `mask`, that both species share.
pub fn shared(a: Id, b: Id, mask: u32) -> u32 {
    let (a, b) = (loci(a), loci(b));
    (0..LOCI).filter(|i| mask & 1 << i != 0 && a[*i as usize] == b[*i as usize]).fold(0, |m, i| m | 1 << i)
}

/// Why a world lost a species.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Dried,
    Sterile,
    Warmed,
    Cooled,
    Settlers,
}

impl Cause {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dried => "sumiu junto com o mar deste mundo",
            Self::Sterile => "morreu quando a biosfera deste mundo acabou",
            Self::Warmed => "viveu aqui quando o clima era mais frio",
            Self::Cooled => "viveu aqui quando o clima era mais quente",
            Self::Settlers => "veio nas arcas dos colonos e não resistiu ao clima daqui",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lost {
    pub id: Id,
    pub cause: Cause,
}

/// What lives and lived on a planet.
#[derive(Clone, Debug, Default)]
pub struct Record {
    pub planet: u64,
    pub lost: Vec<Lost>,
    pub alive: Vec<Id>,
}

/// Every sort of place the planet offers, as the viability filter sees them.
fn places(planet: &Planet, living: bool, sea: bool, shift: f32) -> Vec<ExobiologySpawnContext> {
    let air = planet.atmosphere();
    let base = air.surface_temperature_k;
    let temps: Vec<f64> = [DVec3::Y, DVec3::new(0.0, 0.7, 0.7), DVec3::X, DVec3::Z, DVec3::NEG_Y, DVec3::NEG_X]
        .iter()
        .flat_map(|d| {
            let k = base + climate_v10::mean_offset(planet.seed, *d, 0.0);
            // Seasons and peaks reach past the yearly mean.
            [k - 25.0, k, k + 20.0]
        })
        .collect();
    let mut out = Vec::new();
    for t in temps {
        for i in 0..24_u32 {
            let (scene, wild) = (i % 6, i / 6);
            if matches!(scene, 2 | 3) && !sea {
                continue;
            }
            out.push(ExobiologySpawnContext {
                gravity_g: (planet.surface_gravity_m_s2 / 9.80665) as f32,
                temp_k: (t as f32 + shift).max(3.0),
                pressure_atm: (air.surface_pressure_pa / 101_325.0) as f32,
                radiation_msv_h: if wild == 3 { 2.0 } else { 0.0 },
                war_ruin_density: 1.0,
                seismic_activity: if wild == 0 { 0.35 } else { 1.0 },
                // Caves feed on the rock, whatever the surface does.
                living: living || scene == 5,
                known: exobio::known(planet.seed),
                place: Place {
                    underground: scene == 5,
                    depth: match scene { 2 => 10.0, 3 => 60.0, _ => 0.0 },
                    height: if scene == 1 { 200.0 } else { 20.0 },
                    night: wild == 1,
                    storm: wild == 2,
                    lush: scene == 0 && living,
                    shore: scene == 4 && sea,
                    anomaly: true,
                    bright_star: true,
                },
            });
        }
    }
    out
}

impl Record {
    /// `living` and `sea` are the planet's present state.
    pub fn of(planet: &Planet, living: bool, sea: bool) -> Self {
        let lives = |living, sea, shift| {
            let all = places(planet, living, sea, shift);
            move |id: Id| all.iter().any(|c| exobio::viability(id, c) > 0.0)
        };
        let now = lives(living, sea, 0.0);
        let ids = 0..exobio::known(planet.seed) as Id;
        let alive: Vec<Id> = ids.clone().filter(|id| now(*id)).collect();
        let (flooded, green) = (lives(living, true, 0.0), lives(true, true, 0.0));
        let past: Vec<_> = [(-45.0, Cause::Warmed), (45.0, Cause::Cooled), (-90.0, Cause::Warmed), (90.0, Cause::Cooled)]
            .into_iter()
            .map(|(k, cause)| (lives(true, true, k), cause))
            .collect();
        let gone: Vec<Lost> = ids
            .filter(|id| alive.binary_search(id).is_err() && vivarium::refusal(*id).is_none() && exobio::get(*id).plan != exobio::Plan::Tree)
            .map(|id| {
                let cause = if !sea && flooded(id) {
                    Cause::Dried
                } else if !living && green(id) {
                    Cause::Sterile
                } else {
                    past.iter().find(|p| p.0(id)).map_or(Cause::Settlers, |p| p.1)
                };
                Lost { id, cause }
            })
            .collect();
        Self { planet: planet.seed, lost: web(planet.seed, &gone), alive }
    }

    /// The living species closest to what was read of another one.
    pub fn relative(&self, id: Id, read: u32) -> Option<(Id, f64)> {
        let known = read.count_ones();
        if known == 0 {
            return None;
        }
        let near = |other: &Id| shared(id, *other, read).count_ones();
        let best = self.alive.iter().copied().filter(|a| *a != id).max_by_key(|a| (near(a), std::cmp::Reverse(*a)))?;
        Some((best, f64::from(near(&best)) / f64::from(known)))
    }

    /// The two species of a dig, and which one this strand is from.
    fn buried(&self, spot: u64, strand: u64) -> Option<Lost> {
        let n = self.lost.len() as u64;
        let first = mix64(spot) % n.max(1);
        let second = first + 1 + mix64(spot ^ 2) % n.saturating_sub(1).max(1);
        self.lost.get(((if strand % 5 < 3 { first } else { second }) % n.max(1)) as usize).copied()
    }

    /// What a find brushed out at `at` still holds: a species and characters.
    pub fn strand(&self, at: DVec3, hash: u64) -> Option<(Lost, u32)> {
        let c = (at / DIG_M).floor().as_i64vec3();
        let h = mix64(hash ^ 0x444e_4131);
        if unit_float(h) >= STRAND {
            return None;
        }
        let spot = crate::core::seed::spatial_seed(self.planet, 0x444e_4132, c.x, c.y, c.z);
        let read = (0..5 + h % 5).fold(0, |m, i| m | 1 << (mix64(h ^ (i + 1)) % u64::from(LOCI)));
        Some((self.buried(spot, mix64(h ^ 77))?, read))
    }

    /// The species frozen in the bank of an installation; half of them have one.
    pub fn bank(&self, site: u64) -> Vec<Lost> {
        let h = mix64(site ^ mix64(self.planet ^ 0x4241_4e4b));
        if h % 2 == 0 || self.lost.is_empty() {
            return Vec::new();
        }
        let (n, first) = (self.lost.len(), (h >> 8) as usize);
        (0..n.min(2)).map(|i| self.lost[(first + i) % n]).collect()
    }
}

/// Characters of a frozen genome that `dark` years without power left.
pub fn thawed(site: u64, id: Id, dark: f64) -> u32 {
    let left = (-dark.max(0.0) / DECAY_YEARS).exp();
    (0..LOCI).filter(|i| unit_float(mix64(site ^ mix64(u64::from(id) << 8 | u64::from(*i)))) < left).fold(0, |m, i| m | 1 << i)
}

/// Two producers, two grazers and a hunter that shared a climate: enough to
/// close a sector of the ship's biosphere again.
fn web(seed: u64, gone: &[Lost]) -> Vec<Lost> {
    const CAST: [(Role, usize); 3] = [(Role::Producer, 2), (Role::Grazer, 2), (Role::Hunter, 1)];
    let pick = |climate: Climate| {
        let mut out = Vec::new();
        for (role, n) in CAST {
            let mut able: Vec<&Lost> = gone.iter().filter(|l| vivarium::role(l.id) == role && climate.comfort(l.id) >= 0.8).collect();
            // Those the planet itself bore come before the settlers' cargo.
            able.sort_by_key(|l| (l.cause == Cause::Settlers, mix64(seed ^ mix64(u64::from(l.id) ^ 0x4c4f_5354))));
            out.extend(able.into_iter().take(n).copied());
        }
        out
    };
    let value = |w: &[Lost]| (w.len(), w.iter().filter(|l| l.cause != Cause::Settlers).count());
    Climate::ALL.into_iter().map(|c| (mix64(seed ^ c as u64), pick(c))).max_by_key(|(h, w)| (value(w), *h)).map(|(_, w)| w).unwrap_or_default()
}

/// What the player has read of a lost species.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Genome {
    pub planet: u64,
    pub id: Id,
    pub read: u32,
}

impl Genome {
    pub fn known(&self) -> u32 {
        (self.read & ALL).count_ones()
    }

    pub fn knows(&self, locus: u32) -> bool {
        self.read & 1 << locus != 0
    }

    /// Share of the genome that is right when `kin` fills the gaps.
    pub fn fidelity(&self, kin: Option<Id>) -> f64 {
        let gaps = ALL & !self.read;
        let lent = kin.map_or(0, |k| shared(self.id, k, gaps).count_ones());
        f64::from(self.known() + lent) / f64::from(LOCI)
    }

    /// The relative aboard that lends the most.
    pub fn best_kin(&self, aboard: impl Iterator<Item = Id>) -> Option<Id> {
        let gaps = ALL & !self.read;
        aboard.map(|k| (shared(self.id, k, gaps).count_ones(), k)).filter(|k| k.0 > 0).max().map(|k| k.1)
    }

    pub fn viable(&self, kin: Option<Id>) -> bool {
        self.known() >= NEEDED && self.fidelity(kin) >= FAITHFUL
    }

    /// Errors in the genome make for weak founders.
    pub fn founders(&self, kin: Option<Id>, batch: u64) -> vivarium::Sample {
        let key = mix64(self.planet ^ mix64(batch ^ u64::from(self.id)));
        let sick = unit_float(mix64(key ^ 0x5745_414b)) < 2.0 * (1.0 - self.fidelity(kin));
        vivarium::Sample { id: self.id, key, planet: self.planet, wait: GESTATION, sick }
    }
}

/// A population the player founded on a planet.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Refuge {
    pub planet: u64,
    pub id: Id,
    pub at: [f64; 3],
    /// Share of what the region can feed, when `clock` was true.
    pub left: f64,
    pub clock: f64,
    /// Yearly growth, from how well the place suits it.
    pub pace: f64,
}

impl Refuge {
    pub fn founded(planet: u64, id: Id, at: DVec3, clock: f64, fit: f32) -> Self {
        Self { planet, id, at: at.to_array(), left: FOUNDED, clock, pace: 0.12 + 0.1 * f64::from(fit.min(2.0)) }
    }

    pub fn share(&self, clock: f64) -> f64 {
        let years = (clock - self.clock).max(0.0) / YEAR_S;
        1.0 / (1.0 + (1.0 - self.left) / self.left * (-years * self.pace).exp())
    }

    pub fn reach_m(&self, clock: f64) -> f64 {
        REFUGE_M + SPREAD_M * self.share(clock).powi(2)
    }

    pub fn holds(&self, at: DVec3, clock: f64) -> bool {
        DVec3::from(self.at).distance(at) < self.reach_m(clock)
    }

    /// One death; false when nobody is left to breed.
    pub fn bleed(&mut self, clock: f64) -> bool {
        // The fuller the region, the less one death weighs.
        self.left = self.share(clock) - 0.01;
        self.clock = clock;
        self.left >= GONE
    }
}

/// What the player learned, in `ecomemory::Memory`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Archive {
    pub genomes: Vec<Genome>,
    /// Banks already copied: planet and site.
    pub banks: Vec<(u64, u64)>,
    pub refuges: Vec<Refuge>,
    /// Founders born in the laboratory so far.
    pub batches: u64,
}

impl Archive {
    /// Adds characters to a genome: (known before, known now).
    pub fn read(&mut self, planet: u64, id: Id, read: u32) -> (u32, u32) {
        let i = self.genomes.iter().position(|g| g.planet == planet && g.id == id).unwrap_or_else(|| {
            self.genomes.push(Genome { planet, id, read: 0 });
            self.genomes.len() - 1
        });
        let before = self.genomes[i].known();
        self.genomes[i].read |= read & ALL;
        (before, self.genomes[i].known())
    }
}

/// What a character says once it was read; none for the fine print.
pub fn clue(id: Id, locus: u32) -> Option<String> {
    let p = exobio::get(id);
    let best = || Climate::ALL.into_iter().max_by(|a, b| a.comfort(id).total_cmp(&b.comfort(id))).map_or("", Climate::label);
    Some(match locus {
        3 if matches!(p.home, Home::Sea | Home::Deep | Home::Polar) => "vivia na água".into(),
        3 if p.flies() => "voava".into(),
        3 => "vivia no chão".into(),
        5 => format!("clima {}", best().to_lowercase()),
        7 => vivarium::role(id).label().into(),
        17 => format!("até {:.1} m", p.size),
        23 => exobio::kingdom(id).to_lowercase(),
        _ => return None,
    })
}

/// Why a species would not live in a place, or how well it would.
pub fn suits(id: Id, c: &ExobiologySpawnContext) -> Result<f32, &'static str> {
    let fed = ExobiologySpawnContext { living: c.living || c.place.underground, ..*c };
    let fit = exobio::viability(id, &fed);
    if fit > 0.0 {
        return Ok(fit);
    }
    let home = exobio::get(id).home;
    let wet = matches!(home, Home::Sea | Home::Deep | Home::Polar);
    Err(match () {
        () if usize::from(id) >= c.known => "a vida deste universo é antiga demais para ela",
        () if wet && c.place.depth <= 1.5 => "ela precisa de água funda",
        () if !wet && c.place.depth > 1.5 => "ela se afogaria aqui",
        () if home == Home::Cave && !c.place.underground => "ela vive em cavernas",
        () if c.place.underground && home != Home::Cave => "ela não vive debaixo da terra",
        () if !fed.living => "este mundo não tem biosfera que a sustente",
        () => "o clima ou o terreno deste lugar não serve para ela",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::star_system::StarSystem;

    fn worlds(version: u8) -> Vec<(Planet, bool, bool)> {
        (0..25_u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x444e), version, true).planets)
            .filter(|p| p.landable())
            .map(|p| {
                let g = crate::universe::planet::PlanetGenerator::new(p.seed);
                let living = crate::universe::ecology::biosphere(p.seed);
                (p, living, g.sea().is_some())
            })
            .collect()
    }

    #[test]
    fn lost_species_cannot_live_there_now_and_close_a_web() {
        for version in [9, 14, 15] {
            let mut full = 0;
            let mut causes = std::collections::HashSet::new();
            let all = worlds(version);
            assert!(all.len() > 20);
            for (p, living, sea) in &all {
                let r = Record::of(p, *living, *sea);
                assert!(!r.lost.is_empty(), "v{version} {}", p.seed);
                for l in &r.lost {
                    assert!(!r.alive.contains(&l.id) && vivarium::refusal(l.id).is_none());
                    assert!(usize::from(l.id) < exobio::known(p.seed));
                    causes.insert(format!("{:?}", l.cause));
                }
                full += usize::from(r.lost.len() == 5);
                assert_eq!(r.lost, Record::of(p, *living, *sea).lost);
            }
            println!("v{version}: {full} of {} whole webs, {causes:?}", all.len());
            assert!(causes.len() >= 3 && full * 2 > all.len(), "v{version}: {full} of {}", all.len());
        }
    }

    #[test]
    fn a_ruin_gives_most_of_a_genome_and_a_relative_the_rest() {
        let (p, living, sea) = worlds(14).swap_remove(3);
        let r = Record::of(&p, living, sea);
        let (mut archive, mut strands) = (Archive::default(), 0);
        for i in 0..14 {
            if let Some((l, read)) = r.strand(DVec3::X * p.radius_m, mix64(i)) {
                strands += 1;
                let (before, now) = archive.read(p.seed, l.id, read);
                assert!(now >= before && read.count_ones() <= 9);
                assert!(r.lost.contains(&l));
            }
        }
        assert!((5..=12).contains(&strands), "{strands}");
        assert!(archive.genomes.len() <= 2, "one dig, two species");
        let best = archive.genomes.iter().max_by_key(|g| g.known()).unwrap();
        assert!(best.known() >= NAMED, "{best:?}");
        let g = Genome { read: 0x3fff, ..*best };
        assert!(!g.viable(None) && g.viable(Some(g.id)), "its own kind lends everything");
        assert!(!Genome { read: 0x3ff, ..g }.viable(Some(g.id)), "too little of its own");
        let (_, share) = r.relative(g.id, g.read).unwrap();
        assert!((0.0..=1.0).contains(&share));
    }

    #[test]
    fn a_whole_genome_is_healthy_and_a_patched_one_is_a_gamble() {
        let g = Genome { planet: 5, id: 40, read: ALL };
        assert!((0..300).all(|b| !g.founders(None, b).sick));
        let torn = Genome { read: ALL >> 4, ..g };
        let ill = (0..1000).filter(|b| torn.founders(None, *b).sick).count();
        assert!((260..410).contains(&ill), "{ill}");
    }

    #[test]
    fn banks_fade_only_without_power() {
        let whole = thawed(9, 40, 0.0);
        assert_eq!(whole, ALL);
        let mean = |years: f64| (0..200).map(|s| thawed(mix64(s), 40, years).count_ones()).sum::<u32>() / 200;
        assert!(mean(50.0) > 17 && (4..14).contains(&mean(220.0)) && mean(900.0) < 3);
        for y in 0..20 {
            let (a, b) = (thawed(9, 40, f64::from(y) * 40.0), thawed(9, 40, f64::from(y + 1) * 40.0));
            assert_eq!(a & b, b, "nothing comes back");
        }
    }

    #[test]
    fn a_refuge_takes_decades_and_spreads() {
        let mut r = Refuge::founded(1, 40, DVec3::X * 6.0e6, 100.0, 1.0);
        assert!(r.share(100.0 + 3600.0) < 0.06);
        assert!(r.share(100.0 + 15.0 * YEAR_S) > 0.4 && r.share(100.0 + 40.0 * YEAR_S) > 0.95);
        assert!(r.reach_m(100.0) < 140.0 && r.reach_m(100.0 + 60.0 * YEAR_S) > 2500.0);
        let deaths = (1..9).find(|_| !r.bleed(100.0)).unwrap();
        assert!((3..=4).contains(&deaths), "a few founders do not stand a hunt: {deaths}");
        assert!(r.left < GONE);
    }

    #[test]
    fn the_archive_survives_a_save() {
        let mut a = Archive::default();
        a.read(1, 2, 0b111);
        assert_eq!(a.read(1, 2, 0b1001), (3, 4));
        a.refuges.push(Refuge::founded(1, 2, DVec3::X, 0.0, 1.0));
        let text = ron::to_string(&a).unwrap();
        assert_eq!(ron::from_str::<Archive>(&text).unwrap(), a);
        assert_eq!(ron::from_str::<Archive>("()").unwrap(), Archive::default());
    }
}

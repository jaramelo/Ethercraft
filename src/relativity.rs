//! Time between the stars: how fast the ship cruises, what each trip cost
//! outside and aboard, and the messages that cross the distance at the speed
//! of light. A message is worked out from the same dated notes as everything
//! else (`ecomemory`), at the moment it left, never at the moment it arrives.
use crate::{
    automata::Works,
    ecomemory::{Memory, RECOLONIZE_YEARS, YEAR_S},
    sensors::Kind,
    travel::{CRUISE_SPEED_C, LIGHT_YEARS_PER_CELL, START_YEAR},
    universe::{planet::Planet, species, succession},
};
use serde::{Deserialize, Serialize};

const MAX_VOYAGES: usize = 200;
const MAX_VOICES: usize = 300;
const MAX_VISITS: usize = 512;
/// Weather stations follow the scars this close.
const SCARS_M: f64 = 1500.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cruise {
    pub name: &'static str,
    /// Share of the speed of light.
    pub speed: f64,
    /// Energy taken from the ship's core, %.
    pub energy: f64,
}

/// The first one is what the ship always did: old saves keep it.
pub const CRUISES: [Cruise; 3] = [
    Cruise { name: "Padrão", speed: CRUISE_SPEED_C, energy: 0.0 },
    Cruise { name: "Lento", speed: 0.60, energy: 0.0 },
    Cruise { name: "Limite", speed: 0.99, energy: 60.0 },
];
/// Years outside that a trip back to the same star can take.
pub const LOOPS: [f64; 5] = [10.0, 25.0, 50.0, 100.0, 200.0];
/// Turning around costs energy, whatever the speed.
pub const LOOP_ENERGY: f64 = 25.0;

impl Cruise {
    pub fn label(&self) -> String {
        format!("{} · {:.2} c", self.name, self.speed).replace('.', ",")
    }

    /// Years outside to cross a distance.
    pub fn years(&self, light_years: f64) -> f64 {
        light_years / self.speed
    }

    /// Years aboard while `years` go by outside.
    pub fn aboard(&self, years: f64) -> f64 {
        years * (1.0 - self.speed * self.speed).sqrt()
    }
}

pub type Sector = [i64; 3];

pub fn light_years(a: Sector, b: Sector) -> f64 {
    let square = |i: usize| ((a[i] - b[i]) as f64).powi(2);
    (square(0) + square(1) + square(2)).sqrt() * LIGHT_YEARS_PER_CELL
}

/// One trip; `from == to` when the ship came back to the same star.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Voyage {
    /// Calendar year of departure.
    pub year: f64,
    pub from: Sector,
    pub to: Sector,
    pub speed: f64,
    pub outside: f64,
    pub aboard: f64,
}

impl Voyage {
    pub fn returns(&self) -> bool {
        self.from == self.to
    }
}

/// A world the player has been to, and how long.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Visit {
    pub planet: u64,
    pub sector: Sector,
    pub index: u8,
    pub name: String,
    /// World years (0 is the awakening) of the first and the last moment there.
    pub first: f64,
    pub last: f64,
    /// Seconds lived on the ground and in orbit.
    pub ground_s: f64,
    pub orbit_s: f64,
    /// What happened there is known up to this world year.
    pub heard: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    /// The player's own equipment.
    Station,
    /// An installation of the builders, still on the air.
    Ancient,
    /// The star itself.
    Star,
}

impl Tone {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Station => "Telemetria",
            Self::Ancient => "Voz antiga",
            Self::Star => "Ruído natural",
        }
    }
}

/// One message in the archive of voices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Voice {
    pub tone: Tone,
    /// World years when it left and when it was heard.
    pub sent: f64,
    pub heard: f64,
    pub sector: Sector,
    /// Zero for a star.
    pub planet: u64,
    /// Installation that speaks; zero for the others.
    pub site: u64,
    pub place: String,
    pub text: String,
    pub at: Option<[f64; 3]>,
    /// World year when the sender runs out of power, for Vesper to work out.
    pub ends: Option<f64>,
}

impl Voice {
    /// What the message means by now, seen from `here` in world year `now`.
    pub fn reading(&self, now: f64, here: Sector, cruise: Cruise) -> String {
        let old = now - self.sent;
        let far = light_years(self.sector, here);
        let trip = cruise.years(far);
        let speed = format!("{:.2} c", cruise.speed).replace('.', ",");
        match (self.tone, self.ends) {
            (Tone::Ancient, Some(ends)) if far > 0.0 => match ends - now - trip {
                left if left > 0.0 => format!("Saiu há {old:.0} anos. A {speed}, a viagem leva {trip:.0}: a gente chega com o núcleo ainda aceso, com energia para mais {left:.0}."),
                left => format!("Saiu há {old:.0} anos. A {speed}, a viagem leva {trip:.0}: vamos encontrar tudo apagado há {:.0}.", -left),
            },
            (Tone::Ancient, Some(ends)) => match ends - now {
                left if left > 0.0 => format!("Ainda no ar: energia para uns {left:.0} anos."),
                left => format!("Essa voz se calou há {:.0} anos.", -left),
            },
            (Tone::Star, _) => format!("Essa luz saiu de lá há {old:.0} anos."),
            _ if old < 1.0 => "Notícia recente.".into(),
            _ => format!("Isso já faz {old:.0} anos. O que veio depois ainda não chegou ou está mais acima nesta lista."),
        }
    }
}

/// Everything about time that a save keeps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Archive {
    /// Index in `CRUISES`.
    pub cruise: u8,
    pub voyages: Vec<Voyage>,
    pub visits: Vec<Visit>,
    pub voices: Vec<Voice>,
}

fn keep<T>(list: &mut Vec<T>, item: T, most: usize) {
    if list.len() >= most {
        list.remove(0);
    }
    list.push(item);
}

impl Archive {
    pub fn cruise(&self) -> Cruise {
        CRUISES[usize::from(self.cruise).min(CRUISES.len() - 1)]
    }

    pub fn travelled(&mut self, voyage: Voyage) {
        keep(&mut self.voyages, voyage, MAX_VOYAGES);
    }

    pub fn visit(&mut self, visit: Visit) {
        keep(&mut self.visits, visit, MAX_VISITS);
    }

    /// Files a message; a newer one of the same installation or star takes the place of the old.
    pub fn file(&mut self, voice: Voice) {
        if voice.tone != Tone::Station {
            self.voices.retain(|v| (v.tone, v.sector, v.planet, v.site) != (voice.tone, voice.sector, voice.planet, voice.site));
        }
        keep(&mut self.voices, voice, MAX_VOICES);
    }

    /// Years spent on trips that ended where they began.
    pub fn looped(&self) -> f64 {
        self.voyages.iter().filter(|v| v.returns()).map(|v| v.outside).sum()
    }
}

/// Does the player have anything on this planet that can reach the stars?
pub fn on_air(memory: &Memory, planet: u64) -> bool {
    memory.works.iter().any(|w| w.planet == planet)
        || memory.plots.iter().any(|p| p.key.0 == planet)
        || memory.instruments.iter().any(|i| i.key.0 == planet && i.kind == Kind::Weather)
}

/// First moment in (from, to] when something that never goes back became true.
fn turning(from: f64, to: f64, is: impl Fn(f64) -> bool) -> Option<f64> {
    if is(from) || !is(to) {
        return None;
    }
    let (mut no, mut yes) = (from, to);
    for _ in 0..60 {
        let mid = 0.5 * (no + yes);
        if is(mid) { yes = mid } else { no = mid }
    }
    Some(yes)
}

/// What the player's equipment on a planet reported in (from, to], in world
/// years, oldest first.
pub fn reports(memory: &Memory, planet: &Planet, from: f64, to: f64) -> Vec<(f64, String)> {
    let seed = planet.seed;
    let mut out: Vec<(f64, String)> = Vec::new();
    if to <= from || !on_air(memory, seed) {
        return out;
    }
    for (i, w) in memory.works.iter().filter(|w| w.planet == seed).enumerate() {
        let dark = |year: f64| !w.at(year * YEAR_S).powered();
        if let Some(year) = turning(from, to, dark) {
            out.push((year, format!("Instalação {} sob seu comando: energia esgotada. Última transmissão, fim do sinal.", i + 1)));
        }
        let whole = |year: f64| w.at(year * YEAR_S).mended >= 1.0;
        if let Some(year) = turning(from, to, whole) {
            out.push((year, format!("Instalação {} sob seu comando: todos os blocos caídos foram repostos.", i + 1)));
        }
    }
    for p in memory.plots.iter().filter(|p| p.key.0 == seed) {
        type Reached = fn(&crate::restoration::Plot) -> bool;
        let steps: [(&str, Reached); 4] = [
            ("o solo está recuperado", |p| p.soil >= 1.0),
            ("metade das plantas voltou", |p| p.plants >= 0.5),
            ("todas as plantas voltaram", |p| p.plants >= 1.0),
            ("os animais voltaram", |p| p.fauna >= 1.0),
        ];
        for (text, done) in steps {
            if let Some(year) = turning(from, to, |year| done(&p.at(year * YEAR_S))) {
                out.push((year, format!("{}: {text}.", p.name())));
            }
        }
    }
    let grid = crate::voxel::cubesphere::Grid::new(planet.radius_m);
    let watching = memory.instruments.iter().filter(|i| i.key.0 == seed && i.kind == Kind::Weather);
    let mut told = std::collections::HashSet::new();
    let mut watched = false;
    for i in watching {
        watched = true;
        if !crate::universe::ecology::biosphere(seed) {
            continue;
        }
        let at = crate::voxel::interaction::Cell { chunk: i.key.1, xyz: i.key.2 }.center(grid);
        for s in succession::near(seed, planet.radius_m, at, SCARS_M) {
            if !told.insert(s.hash) {
                continue;
            }
            let mut year = to - s.since(to);
            while year > from {
                out.push((year, format!("{}: {} atingiu a vegetação a {:.0} m daqui.", i.name(), s.upset.label(), s.center.distance(at))));
                let before = year - 1e-3;
                year = before - s.since(before);
            }
        }
    }
    if watched {
        for (patch, loss) in memory.patches.iter().filter(|p| p.planet == seed).flat_map(|p| p.losses.iter().map(move |l| (p, l))) {
            let year = loss.clock / YEAR_S + RECOLONIZE_YEARS;
            let back = loss.left <= 0.0 && year > from && year <= to;
            if let Some(biome) = crate::universe::biome::Biome::from_surface_id(patch.place.0).filter(|_| back) {
                out.push((year, format!("Estação ambiental: os primeiros {} voltaram à região onde tinham sumido.", species::fauna(seed, biome, loss.niche).name)));
            }
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

/// World year when an installation nobody claimed runs dry; before zero if
/// it was dark when the player woke up.
pub fn wild_end(planet: u64, site: u64) -> f64 {
    let w = Works::wild(planet, site);
    if w.powered() { w.years_left() } else { -w.dark }
}

pub fn calendar(world_year: f64) -> f64 {
    START_YEAR + world_year
}

/// "12 min", "3,4 h", "2 dias".
pub fn lived(seconds: f64) -> String {
    match seconds {
        s if s < 3600.0 => format!("{:.0} min", s / 60.0),
        s if s < 172_800.0 => format!("{:.1} h", s / 3600.0).replace('.', ","),
        s => format!("{:.0} dias", s / 86_400.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automata::Order;

    #[test]
    fn the_usual_cruise_is_unchanged_and_speed_buys_time_aboard() {
        let usual = Archive::default().cruise();
        assert_eq!((usual.speed, usual.energy), (0.92, 0.0));
        assert!((usual.years(12.0) - 13.043).abs() < 1e-3);
        assert!((usual.aboard(13.043) - 5.112).abs() < 1e-3);
        let [_, slow, limit] = CRUISES;
        assert!(slow.years(12.0) > usual.years(12.0) && usual.years(12.0) > limit.years(12.0));
        let felt = |c: Cruise| c.aboard(c.years(12.0));
        assert!(felt(slow) > felt(usual) && felt(usual) > felt(limit));
        // Nothing gets there before the light does.
        assert!(CRUISES.iter().all(|c| c.speed < 1.0 && c.years(12.0) > 12.0));
        assert!(Archive { cruise: 200, ..Default::default() }.cruise().speed < 1.0, "a damaged save still flies");
    }

    #[test]
    fn a_report_is_dated_when_it_happened_and_told_once() {
        let planet = Planet::generate(72, 0);
        let mut memory = Memory::default();
        let work = |charge: f64| Works { planet: planet.seed, site: 9, clock: 2.0 * YEAR_S, charge, goods: 0.0, mended: 0.0, order: Order::Fabricate, dark: 0.0, cut: 0.0 };
        memory.works.push(work(30.0));
        assert!(reports(&memory, &planet, 2.0, 31.0).is_empty());
        let told = reports(&memory, &planet, 2.0, 100.0);
        assert_eq!(told.len(), 1);
        assert!((told[0].0 - 32.0).abs() < 1e-6, "{}", told[0].0);
        assert!(reports(&memory, &planet, 100.0, 300.0).is_empty(), "a dead installation is silent");
        assert!(reports(&memory, &Planet::generate(73, 0), 2.0, 100.0).is_empty(), "not from another world");
    }

    #[test]
    fn a_restoration_station_reports_its_stages_in_order() {
        let planet = Planet::generate(72, 0);
        let key = (planet.seed, crate::voxel::chunk::ChunkPos { x: 0, y: 0, z: 0 }, [0; 3]);
        let mut plot = crate::restoration::Plot::new(key, 1, 0.0, 1.0, true);
        plot.humus = 4;
        plot.seeds = (0..8).collect();
        let mut memory = Memory::default();
        memory.plots.push(plot.clone());
        let told = reports(&memory, &planet, 0.0, 400.0);
        assert_eq!(told.len(), 4, "{told:?}");
        assert!(told.windows(2).all(|w| w[0].0 <= w[1].0));
        for (year, text) in &told {
            let (before, after) = (plot.at((year - 0.01) * YEAR_S), plot.at((year + 0.01) * YEAR_S));
            assert!(before != after, "{text}");
        }
    }

    #[test]
    fn memories_from_before_the_archive_still_open() {
        let memory: Memory = ron::from_str("(patches: [], ship_years: 5.0)").unwrap();
        assert_eq!((memory.ship_years, memory.time), (5.0, Archive::default()));
    }

    #[test]
    fn the_archive_keeps_one_message_per_old_voice() {
        let mut archive = Archive::default();
        let voice = |tone, sent| Voice { tone, sent, heard: sent + 12.0, sector: [1, 0, 0], planet: 4, site: 5, place: String::new(), text: String::new(), at: None, ends: Some(40.0) };
        archive.file(voice(Tone::Ancient, 1.0));
        archive.file(voice(Tone::Ancient, 9.0));
        assert_eq!((archive.voices.len(), archive.voices[0].sent), (1, 9.0));
        for i in 0..400 {
            archive.file(voice(Tone::Station, f64::from(i)));
        }
        assert_eq!(archive.voices.len(), MAX_VOICES);
        // Fast enough, the core is still lit; too slow, it is not.
        let v = voice(Tone::Ancient, 9.0);
        assert!(v.reading(26.0, [0; 3], CRUISES[2]).contains("ainda aceso"));
        assert!(v.reading(26.0, [0; 3], CRUISES[1]).contains("tudo apagado"));
    }
}

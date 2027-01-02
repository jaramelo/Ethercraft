//! The ship crossing decades, the time spent in each world and the antenna
//! that hears what is left of them from far away (see `crate::relativity`).
use super::*;
use crate::{
    automata::Works,
    ecomemory::YEAR_S,
    relativity::{self as rel, Cruise, Sector, Tone, Visit, Voice, Voyage, LOOP_ENERGY},
    universe::{
        galaxy::{Galaxy, GalaxyCell},
        installations,
        star_system::{StarKind, StarSystem},
    },
    vesper::Mood,
};
use std::sync::{Arc, OnceLock};

const ROUND_S: f64 = 1.0;
/// The antenna checks the player's own equipment this often.
const HEAR_S: f64 = 20.0;
const LISTEN_ENERGY: f64 = 10.0;
/// Old installations are looked for around the usual landing place.
const SEARCH_M: f64 = 4000.0;
/// Above this the player is in orbit, not on the ground.
const ORBIT_M: f64 = 1000.0;

/// A search running in the background: where, and what was found.
type Search = (Sector, Arc<OnceLock<Vec<Voice>>>);

#[derive(Default)]
pub struct Radio {
    round: f64,
    hear: f64,
    search: Option<Search>,
    /// Worlds without an address were already looked for from here.
    sought: Option<Sector>,
    /// What the last search gave, for the NAV panel.
    pub note: String,
}

fn cell(s: Sector) -> GalaxyCell {
    GalaxyCell { x: s[0], y: s[1], z: s[2] }
}

fn star_text(system: &StarSystem) -> String {
    let star = crate::universe::formation::StarPhysics::new(system.system_seed, system.star_kind);
    let giants = system.planets.iter().filter(|p| !p.landable()).count();
    let sound = match system.star_kind {
        StarKind::RedDwarf => "Estalos curtos e fortes: erupções de uma anã vermelha",
        StarKind::YellowDwarf => "Chiado baixo e constante, com surtos raros: uma anã amarela",
        StarKind::BlueWhite => "Quase só estática: uma estrela branco-azulada, sem coroa barulhenta",
    };
    let age = format!("{:.1}", star.age_gyr).replace('.', ",");
    let mut text = format!("{sound}, de {age} bilhões de anos.");
    if giants > 0 {
        text += &format!(" Por cima, rajadas de rádio de {giants} gigante(s) gasoso(s) com campo magnético.");
    }
    text
}

/// Everything on the air in a system, as it was when the light left.
fn survey(system: &StarSystem, sector: Sector, now: f64, light_years: f64, mine: &[u64]) -> Vec<Voice> {
    let sent = now - light_years;
    let name = crate::navigation::system_name(system.system_seed);
    let voice = |tone, planet, site, place, text, at, ends| Voice { tone, sent, heard: now, sector, planet, site, place, text, at, ends };
    let mut out = vec![voice(Tone::Star, 0, 0, name.clone(), star_text(system), None, None)];
    for (i, planet) in system.planets.iter().enumerate().filter(|(_, p)| p.landable()) {
        let generator = PlanetGenerator::new(planet.seed);
        let Some(site) = installations::nearest(&generator, planet.radius_m, DVec3::X * planet.radius_m, SEARCH_M).and_then(|f| f.open(&generator, planet.radius_m)) else { continue };
        let ends = rel::wild_end(planet.seed, site.key);
        if ends <= sent || mine.contains(&site.key) {
            continue;
        }
        let state = Works::wild(planet.seed, site.key).at(sent.max(0.0) * YEAR_S);
        let product = crate::items::definition(site.product).map_or(String::new(), |d| d.name);
        let text = format!(
            "{}, aviso automático: {} drones em ronda, ordem «{}», {:.0} × {product} no depósito, núcleo com energia para mais {:.0} anos.",
            site.name, site.drones, state.order.label(), state.goods.floor(), ends - sent
        );
        let place = format!("{} · {name}", crate::navigation::body_label(&system.planets, i));
        out.push(voice(Tone::Ancient, planet.seed, site.key, place, text, Some(site.core.to_array()), Some(ends)));
    }
    out
}

impl Game {
    fn sector(&self) -> Sector {
        let s = self.navigation.sector();
        [s.x, s.y, s.z]
    }

    /// Lets the years of a trip go by; returns those lived aboard.
    pub(crate) fn cross_time(&mut self, cruise: Cruise, from: Sector, to: Sector, years: f64) -> f64 {
        let aboard = cruise.aboard(years);
        let year = rel::calendar(self.world_year());
        self.progress.years += years;
        self.progress.memory.ship_years += aboard;
        self.progress.memory.time.travelled(Voyage { year, from, to, speed: cruise.speed, outside: years, aboard });
        self.age_dome(aboard);
        self.radio.hear = 0.0;
        aboard
    }

    /// Ship energy of a round trip, drive parts counted.
    fn loop_energy(&self) -> f64 {
        (LOOP_ENERGY + self.progress.memory.time.cruise().energy) * (1.0 - self.kit.ship.get(crate::compendium::K::Jump2)).clamp(0.3, 1.0)
    }

    /// Why the ship can't leave and come back now.
    pub fn may_loop(&self) -> Result<(), &'static str> {
        if self.mode != Mode::Mothership || self.transfer.is_some() {
            return Err("A ida e volta parte da nave-mãe, com a SSTO acoplada.");
        }
        if !self.party.peers.is_empty() {
            return Err("Com amigos no mundo o calendário não pula.");
        }
        if self.ship_systems.energy < self.loop_energy() {
            return Err("Energia da nave insuficiente para acelerar, dar meia-volta e frear.");
        }
        Ok(())
    }

    /// Leaves at cruise speed and comes back to the same star years later.
    pub fn loop_voyage(&mut self, years: f64) -> Result<String, &'static str> {
        self.may_loop()?;
        self.leave_planet();
        let cruise = self.progress.memory.time.cruise();
        self.ship_systems.energy -= self.loop_energy();
        let here = self.sector();
        let aboard = self.cross_time(cruise, here, here, years);
        // Those who were around then are long gone.
        self.exo.clear();
        self.eco_timer = 0.0;
        self.chronicle(format!("Ida e volta à mesma estrela a {}: {years:.0} anos lá fora, {aboard:.0} a bordo.", cruise.label()));
        Ok(format!("De volta à mesma estrela: {years:.0} anos no calendário, {aboard:.0} a bordo. Ano {:.0}.", rel::calendar(self.world_year())))
    }

    pub(super) fn tick_radio(&mut self, dt: f64) {
        self.collect_search();
        self.radio.round += dt;
        self.radio.hear -= dt;
        if self.radio.round < ROUND_S {
            return;
        }
        let past = std::mem::take(&mut self.radio.round);
        self.note_visit(past);
        if self.radio.hear <= 0.0 {
            self.radio.hear = HEAR_S;
            self.receive();
        }
    }

    /// Adds the time lived in this world.
    fn note_visit(&mut self, past: f64) {
        let (planet, now, sector) = (self.planet.seed, self.world_year(), self.sector());
        let ground = self.mode != Mode::Mothership && self.altitude() < ORBIT_M;
        let list = &mut self.progress.memory.time.visits;
        let i = match list.iter().position(|v| v.planet == planet) {
            Some(i) => i,
            None => {
                let name = format!("{} · {}", self.navigation.body_label(self.active_planet), self.navigation.system_name());
                let visit = Visit { planet, sector, index: self.active_planet as u8, name, first: now, last: now, ground_s: 0.0, orbit_s: 0.0, heard: now };
                self.progress.memory.time.visit(visit);
                self.progress.memory.time.visits.len() - 1
            }
        };
        let v = &mut self.progress.memory.time.visits[i];
        v.last = now;
        if ground {
            v.ground_s += past;
            // The player sees it happen: nothing to be told by radio.
            v.heard = now;
        } else {
            v.orbit_s += past;
        }
    }

    /// Gives an address to worlds with equipment from before the visits were kept.
    fn find_old_worlds(&mut self, galaxy: &Galaxy) {
        let here = self.sector();
        if self.radio.sought == Some(here) {
            return;
        }
        self.radio.sought = Some(here);
        let memory = &self.progress.memory;
        let mut lost: Vec<u64> = memory.works.iter().map(|w| w.planet)
            .chain(memory.plots.iter().map(|p| p.key.0))
            .chain(memory.instruments.iter().map(|i| i.key.0))
            .filter(|p| !memory.time.visits.iter().any(|v| v.planet == *p))
            .collect();
        lost.sort_unstable();
        lost.dedup();
        let now = self.world_year();
        for around in [here, self.progress.last_sector, [0; 3]] {
            for step in 0..27_i64 {
                if lost.is_empty() {
                    return;
                }
                let sector = [around[0] + step % 3 - 1, around[1] + step / 3 % 3 - 1, around[2] + step / 9 - 1];
                let Some(system) = galaxy.system_at(cell(sector)) else { continue };
                for (i, p) in system.planets.iter().enumerate() {
                    let Some(k) = lost.iter().position(|l| *l == p.seed) else { continue };
                    lost.swap_remove(k);
                    let last = self.progress.left.iter().find(|(s, _)| *s == p.seed).map_or(now, |(_, clock)| clock / YEAR_S);
                    let name = format!("{} · {}", crate::navigation::body_label(&system.planets, i), crate::navigation::system_name(system.system_seed));
                    self.progress.memory.time.visit(Visit { planet: p.seed, sector, index: i as u8, name, first: last, last, ground_s: 0.0, orbit_s: 0.0, heard: last });
                }
            }
        }
    }

    /// Files what the player's equipment sent and has had time to get here.
    /// Returns how many messages came.
    pub(super) fn receive(&mut self) -> usize {
        let galaxy = Galaxy::with_version(self.navigation.galaxy_seed(), self.navigation.active_system().generation_version);
        self.find_old_worlds(&galaxy);
        let (now, here) = (self.world_year(), self.sector());
        let mut fresh = Vec::new();
        for i in 0..self.progress.memory.time.visits.len() {
            let memory = &self.progress.memory;
            let v = &memory.time.visits[i];
            let until = now - rel::light_years(v.sector, here);
            if until <= v.heard || !rel::on_air(memory, v.planet) {
                continue;
            }
            let system = galaxy.system_at(cell(v.sector));
            let Some(planet) = system.as_ref().and_then(|s| s.planets.get(usize::from(v.index))).filter(|p| p.seed == v.planet) else { continue };
            for (sent, text) in rel::reports(memory, planet, v.heard, until) {
                fresh.push(Voice { tone: Tone::Station, sent, heard: now, sector: v.sector, planet: v.planet, site: 0, place: v.name.clone(), text, at: None, ends: None });
            }
            self.progress.memory.time.visits[i].heard = until;
        }
        fresh.sort_by(|a, b| a.sent.total_cmp(&b.sent));
        let count = fresh.len();
        if let Some(last) = fresh.last() {
            let old = now - last.sent;
            let age = if old < 1.0 { "agora há pouco".into() } else { format!("há {old:.0} anos") };
            let text = match count {
                1 => format!("Chegou uma transmissão de {}, enviada {age}: {}", last.place, last.text),
                n => format!("Chegaram {n} transmissões dos seus equipamentos. A mais nova, de {}, saiu {age}: {} O resto está no Dossiê, em Arquivo de vozes.", last.place, last.text),
            };
            self.vesper.announce("voices", Mood::Info, text);
        }
        for voice in fresh {
            self.progress.memory.time.file(voice);
        }
        count
    }

    pub fn may_listen(&self) -> bool {
        self.mode == Mode::Mothership && self.radio.search.is_none() && self.ship_systems.energy >= LISTEN_ENERGY
    }

    /// Points the ship's antenna at a system.
    pub fn tune_in(&mut self, target: GalaxyCell) {
        if !self.may_listen() {
            return;
        }
        let galaxy = Galaxy::with_version(self.navigation.galaxy_seed(), self.navigation.active_system().generation_version);
        let Some(system) = galaxy.system_at(target) else { return };
        self.ship_systems.energy -= LISTEN_ENERGY;
        let sector = [target.x, target.y, target.z];
        let (now, far) = (self.world_year(), rel::light_years(sector, self.sector()));
        let mine: Vec<u64> = self.progress.memory.works.iter().map(|w| w.site).collect();
        let found = Arc::new(OnceLock::new());
        self.radio.note = format!("Antena apontada para {}...", crate::navigation::system_name(system.system_seed));
        self.radio.search = Some((sector, found.clone()));
        rayon::spawn(move || {
            let _ = found.set(survey(&system, sector, now, far, &mine));
        });
    }

    /// Files what the search found. The NAV panel asks too: the world stops behind it.
    pub fn collect_search(&mut self) {
        if !self.radio.search.as_ref().is_some_and(|s| s.1.get().is_some()) {
            return;
        }
        let Some((_, found)) = self.radio.search.take() else { return };
        let voices = found.get().cloned().unwrap_or_default();
        let ancient = voices.iter().filter(|v| v.tone == Tone::Ancient).count();
        let place = voices.first().map_or(String::new(), |v| v.place.clone());
        let (now, here, cruise) = (self.world_year(), self.sector(), self.progress.memory.time.cruise());
        self.radio.note = match voices.iter().find(|v| v.tone == Tone::Ancient) {
            Some(v) => format!("{place}: {ancient} instalação(ões) no ar. {} {}", v.text, v.reading(now, here, cruise)),
            None => format!("{place}: só o ruído da estrela. Nenhuma instalação transmitindo perto dos locais de pouso."),
        };
        for v in voices {
            if let Some(at) = v.at {
                self.mark_far(v.planet, at);
            }
            self.progress.memory.time.file(v);
        }
    }

    /// A waypoint on another world, if there is room for one more.
    fn mark_far(&mut self, planet: u64, at: [f64; 3]) {
        let there: Vec<_> = self.waypoints.iter().filter(|w| w.0 == planet).collect();
        let known = there.iter().any(|w| DVec3::from(w.1).distance(DVec3::from(at)) < 50.0);
        if !known && there.len() < MAX_WAYPOINTS {
            self.waypoints.push((planet, at));
        }
    }

    /// The next landing goes next to the sender of a message of this world.
    pub fn land_at_voice(&mut self, voice: &Voice) {
        if let Some(at) = voice.at.filter(|_| voice.planet == self.planet.seed) {
            self.landing_site = Some(self.landing_marker(DVec3::from(at)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{automata::Order, relativity::CRUISES};

    fn aboard(seed: u64) -> Game {
        let nav = crate::navigation::MothershipNavigationController::new(seed);
        let mut g = Game::new(nav.planets()[0].clone(), seed);
        g.travel_planet(0).unwrap();
        g.mode = Mode::Mothership;
        g.note_visit(1.0);
        g
    }

    fn work(planet: u64, now: f64, years: f64) -> Works {
        Works { planet, site: 7, clock: now * YEAR_S, charge: years, goods: 0.0, mended: 0.0, order: Order::Fabricate, dark: 0.0, cut: 0.0 }
    }

    fn jump(g: &mut Game, to: GalaxyCell) {
        g.record_voyage(to);
        g.travel_system(to);
        g.mode = Mode::Mothership;
        g.note_visit(1.0);
    }

    fn with_neighbor() -> (Game, GalaxyCell) {
        (0..40).map(aboard).find_map(|g| {
            let to = g.navigation.neighbor_systems().first()?.0;
            Some((g, to))
        }).expect("some star has a neighbour")
    }

    #[test]
    fn news_from_home_arrive_late_and_never_faster_than_light() {
        let (mut g, to) = with_neighbor();
        let home = g.planet.seed;
        let left = g.world_year();
        let far = rel::light_years([to.x, to.y, to.z], [0; 3]);
        // One goes dark just after the departure, the other much later.
        g.progress.memory.works = vec![work(home, left, 0.4), work(home, left, 6.0)];
        jump(&mut g, to);
        let now = g.world_year();
        assert!((now - left - far / 0.92).abs() < 1e-6);
        assert_eq!(g.receive(), 1, "light left {far} years behind the ship tells only of the first");
        let v = g.progress.memory.time.voices.last().unwrap().clone();
        assert!((v.sent - left - 0.4).abs() < 1e-3 && v.sent + far <= now, "{v:?}");
        assert_eq!(g.receive(), 0, "told once");
        // Years later the other one gets here too.
        g.pass_years(10.0);
        g.mode = Mode::Mothership;
        g.receive();
        let voices = &g.progress.memory.time.voices;
        assert_eq!(voices.len(), 2);
        assert!((voices[1].sent - left - 6.0).abs() < 1e-3);
        assert!(voices.iter().all(|v| v.sent + far <= v.heard + 1e-9));
    }

    #[test]
    fn a_trip_back_to_the_same_star_costs_energy_and_is_no_jump() {
        let mut g = aboard(5);
        let (home, year) = (g.planet.seed, g.world_year());
        g.progress.memory.works = vec![work(home, year, 20.0)];
        g.mode = Mode::Foot;
        assert!(g.loop_voyage(50.0).is_err(), "only from the mothership");
        g.mode = Mode::Mothership;
        g.progress.memory.time.cruise = 2;
        g.ship_systems.energy = 80.0;
        assert!(g.loop_voyage(50.0).is_err() && g.world_year() == year, "25 + 60 of energy");
        g.ship_systems.energy = 100.0;
        let note = g.loop_voyage(50.0).unwrap();
        assert!(note.contains("50 anos") && (g.ship_systems.energy - 15.0).abs() < 1e-9, "{note}");
        assert!((g.world_year() - year - 50.0).abs() < 1e-6 && g.planet.seed == home);
        assert!((g.progress.memory.ship_years - CRUISES[2].aboard(50.0)).abs() < 1e-9);
        assert!(g.progress.memory.time.voyages[0].returns());
        // At home there is no delay: the blackout is known on arrival.
        assert_eq!(g.receive(), 1);
        // The campaign still asks for another star.
        assert!((g.progress.years - g.progress.memory.time.looped()).abs() < 1e-9);
        // And the world is thirty years into the dark when the player lands.
        assert!((g.progress.memory.works[0].at(g.world_clock()).dark - 30.0).abs() < 1e-3);
    }

    #[test]
    fn without_energy_the_ship_takes_the_usual_cruise() {
        let (mut g, to) = with_neighbor();
        g.progress.memory.time.cruise = 2;
        g.ship_systems.energy = 10.0;
        jump(&mut g, to);
        assert_eq!((g.progress.memory.time.voyages[0].speed, g.ship_systems.energy), (0.92, 10.0));
        let (mut g, to) = with_neighbor();
        g.progress.memory.time.cruise = 2;
        jump(&mut g, to);
        assert_eq!((g.progress.memory.time.voyages[0].speed, g.ship_systems.energy), (0.99, 40.0));
    }

    #[test]
    fn an_old_voice_tells_the_truth_about_the_place_it_comes_from() {
        let mut heard = 0;
        for seed in 0..12 {
            let mut g = aboard(seed);
            for (to, _) in g.navigation.neighbor_systems() {
                g.ship_systems.energy = 100.0;
                g.tune_in(to);
                assert!(!g.may_listen(), "one search at a time");
                while g.radio.search.is_some() {
                    std::thread::yield_now();
                    g.collect_search();
                }
            }
            let voices = g.progress.memory.time.voices.clone();
            let Some(v) = voices.iter().find(|v| v.tone == Tone::Ancient) else { continue };
            heard += 1;
            assert!(voices.iter().any(|s| s.tone == Tone::Star && s.sector == v.sector));
            assert!(g.waypoints.iter().any(|w| w.0 == v.planet), "marked on that world's map");
            // Go there and look: the core must be as Vesper worked out.
            let now = g.world_year();
            let promise = v.ends.unwrap() - now - rel::light_years(v.sector, [0; 3]) / 0.92;
            jump(&mut g, cell(v.sector));
            let i = g.navigation.planets().iter().position(|p| p.seed == v.planet).unwrap();
            g.travel_planet(i).unwrap();
            g.land_at_voice(v);
            let site = DVec3::from(v.at.unwrap());
            let pad = DVec3::from(g.landing_site.unwrap()).normalize() * site.length();
            assert!(pad.distance(site) < 80.0, "{} m", pad.distance(site));
            g.astronaut = site;
            g.find_installation();
            assert_eq!(g.works.as_ref().unwrap().site.key, v.site);
            let state = g.works_state().unwrap();
            // A quiet watch burns half as much: years, not charge.
            assert!((state.years_left() - promise.max(0.0)).abs() < 1e-3, "{} against {promise}", state.years_left());
            assert_eq!(state.powered(), promise > 0.0);
            if heard == 3 {
                return;
            }
        }
        assert!(heard > 0, "nobody on the air in twelve skies");
    }

    #[test]
    fn time_is_counted_where_it_is_lived() {
        let mut g = aboard(5);
        g.note_visit(60.0);
        g.mode = Mode::Foot;
        g.astronaut = DVec3::X * g.planet.radius_m;
        g.note_visit(30.0);
        let v = &g.progress.memory.time.visits;
        assert_eq!((v.len(), v[0].orbit_s, v[0].ground_s), (1, 61.0, 30.0));
        assert!(v[0].name.starts_with("Planeta") && v[0].name.contains("AETHER"));
    }

    #[test]
    fn worlds_with_equipment_from_older_saves_get_an_address() {
        let (mut g, to) = with_neighbor();
        let home = g.planet.seed;
        let left = g.world_year();
        g.progress.memory.works = vec![work(home, left, 0.4)];
        g.record_voyage(to);
        g.travel_system(to);
        g.progress.memory.time = Default::default();
        assert_eq!(g.receive(), 1);
        assert_eq!(g.progress.memory.time.visits[0].planet, home);
    }
}

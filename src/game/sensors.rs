//! Seismographs and weather stations left on the ground, and the quakes they
//! listen to. What an instrument reads reaches the player anywhere on the
//! same planet; three seismographs in a triangle put the source on the map.
use super::*;
use crate::{
    ecomemory::YEAR_S,
    sensors::{self, Instrument, Kind, MAX_INSTRUMENTS},
    simulation::environment::Weather,
    universe::{climate_v10, megaslots, quakes::{self, Quake, Region}, succession, tectonics},
    vesper::Mood,
    voxel::{block::Voxel, cubesphere::Grid, interaction::Cell},
};

const ROUND_S: f64 = 1.0;
/// Giants are heard through the ground this far away.
const GIANT_M: f64 = 5000.0;
/// Tremors stay on the drum this long, in days.
const DRUM_DAYS: f64 = 0.5;
/// Seconds of weather a station foresees, and the days it looks for storms in.
const SHIFT_S: f64 = 120.0;
const FORESIGHT_DAYS: f64 = 3.0;
/// The weather a station foresees holds this far around it.
const WARNS_M: f64 = 1500.0;
const SCARS_M: f64 = 1500.0;
/// Shaking that loosens stones in a cave.
const ROCKFALL: f64 = 3.2;
const DEEP_M: f64 = 5.0;
const FOUND_XP: u32 = 25;
const RUMBLE: &[crate::audio::mix::Clip] = &[crate::audio::mix::Clip::File("ambience/thunder.ogg")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Quake,
    Volcano,
    Giant,
}

/// One tremor as the whole network hears it.
#[derive(Clone, Debug)]
pub struct Signal {
    pub hash: u64,
    pub source: Source,
    pub label: String,
    /// Said only once the source is found.
    pub detail: String,
    /// Number of each seismograph that hears it, and how far it is from there.
    pub heard: Vec<(u16, f64)>,
    /// Where it can have come from: none, two or one place.
    pub spots: Vec<DVec3>,
}

/// What one weather station tells.
#[derive(Clone, Debug)]
pub struct Report {
    pub key: crate::stations::StationKey,
    pub at: DVec3,
    epoch: i64,
    pub lines: Vec<String>,
    next: Option<(f64, Weather)>,
}

#[derive(Clone, Debug, PartialEq)]
struct Lasting {
    hash: u64,
    at: DVec3,
    reach: f64,
    source: Source,
    label: String,
    detail: String,
}

/// Everything lasting that a place can hear.
#[derive(Clone, Default)]
struct Ground {
    region: Region,
    lasting: Vec<Lasting>,
}

#[derive(Default)]
pub struct Network {
    planet: u64,
    round: f64,
    grounds: std::collections::HashMap<crate::stations::StationKey, Ground>,
    /// The land the player stands on, and where it was looked up.
    here: Option<(DVec3, Region)>,
    /// Clock up to which the waves have been followed.
    told: Option<f64>,
    /// Quakes set off by hand.
    forced: Vec<Quake>,
    shaking: Option<Shaking>,
    pub signals: Vec<Signal>,
    pub reports: Vec<Report>,
}

#[derive(Clone, Copy)]
struct Shaking {
    age: f64,
    lasts: f64,
    felt: f64,
    fallen: bool,
}

impl Network {
    pub fn shakes(&self) -> bool {
        self.shaking.is_some()
    }
}

/// Every instrument of this planet and where it stands.
pub(crate) fn placed(game: &Game) -> Vec<(Instrument, DVec3)> {
    let grid = Grid::new(game.planet.radius_m);
    let list = game.progress.memory.instruments.iter().filter(|i| i.key.0 == game.planet.seed);
    list.map(|i| (*i, Cell { chunk: i.key.1, xyz: i.key.2 }.center(grid))).collect()
}

impl Game {
    pub(crate) fn day_now(&self) -> f64 {
        self.environment.time_s / self.environment.day_period_s().max(1.0)
    }

    /// False when the player already keeps as many as can be followed.
    pub(super) fn may_set_instrument(&mut self, block: u16) -> bool {
        let full = Kind::of(block).is_some() && self.progress.memory.instruments.len() >= MAX_INSTRUMENTS;
        if full {
            self.chat.print(format!("Você já tem {MAX_INSTRUMENTS} aparelhos ligados. Recolha um antes."));
        }
        !full
    }

    pub(super) fn set_instrument(&mut self, cell: Cell, block: u16) {
        let Some(kind) = Kind::of(block) else { return };
        let key = self.station_key(cell);
        let list = &mut self.progress.memory.instruments;
        list.retain(|i| i.key != key);
        // The lowest free number, so that a moved one keeps its name.
        let number = (1..).find(|n| !list.iter().any(|i| i.key.0 == key.0 && i.kind == kind && i.number == *n)).unwrap_or(1);
        list.push(Instrument { key, kind, since: self.environment.time_s, number });
        let seismographs = list.iter().filter(|i| i.key.0 == key.0 && i.kind == Kind::Seismograph).count();
        if kind == Kind::Seismograph && seismographs <= 3 {
            let text = match seismographs {
                1 => "Sozinho, este sismógrafo só diz a que distância o chão tremeu. Com três em triângulo, a pelo menos 250 m um do outro, eu marco o lugar no mapa.",
                2 => "Com dois sobram dois lugares possíveis. Ponha o terceiro fora da linha entre eles.",
                _ => "Três sismógrafos ligados. Se não estiverem em linha, já dá para achar a origem de qualquer tremor.",
            };
            self.vesper.announce("seismograph", Mood::Info, text);
        }
    }

    /// Right click on an instrument: what it says now.
    pub fn read_instrument(&mut self, cell: Cell, block: Voxel) -> bool {
        if Kind::of(block.id).is_none() {
            return false;
        }
        let key = self.station_key(cell);
        let Some(i) = self.progress.memory.instruments.iter().find(|i| i.key == key).copied() else {
            // Set down before anyone was there to list it.
            self.set_instrument(cell, block.id);
            return true;
        };
        let mut lines = vec![format!("{}:", i.name())];
        if i.listens_since(self.environment.time_s).is_none() {
            lines.push("ainda calibrando, espere uns segundos.".into());
        } else if i.kind == Kind::Weather {
            lines.extend(self.sensors.reports.iter().filter(|r| r.key == key).flat_map(|r| r.lines.clone()));
        } else {
            let heard = |s: &Signal| s.heard.iter().find(|h| h.0 == i.number).map(|h| format!("{} a {}", s.label, metres(h.1)));
            lines.extend(self.sensors.signals.iter().filter_map(heard));
            if lines.len() == 1 {
                lines.push("o chão está quieto.".into());
            }
        }
        for line in lines {
            self.chat.print(line);
        }
        true
    }

    pub(super) fn tick_sensors(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let seed = self.planet.seed;
        if self.sensors.planet != seed {
            self.sensors = Network { planet: seed, ..Default::default() };
        }
        self.tick_shaking(dt);
        self.sensors.round -= dt;
        if self.sensors.round > 0.0 {
            return;
        }
        self.sensors.round = ROUND_S;
        // Someone took it away.
        self.progress.memory.instruments.retain(|i| {
            i.key.0 != seed || chunks.chunks.get(&i.key.1).is_none_or(|c| c.get(i.key.2[0].into(), i.key.2[1].into(), i.key.2[2].into()).id == i.kind.block())
        });
        let all = placed(self);
        self.sensors.grounds.retain(|k, _| all.iter().any(|(i, _)| i.key == *k));
        self.follow_waves(&all);
        self.gather_signals(&all);
        self.gather_reports(&all);
    }

    /// Quakes around a place that broke in the last while. `region` answers
    /// from the seed; the forced ones are added.
    fn recent(&self, region: &Region, from_s: f64, to_s: f64) -> Vec<Quake> {
        let day = self.environment.day_period_s().max(1.0);
        let (from, to) = (from_s / day, to_s / day);
        let mut all = region.between(from, to);
        all.extend(self.sensors.forced.iter().filter(|q| (from..to).contains(&q.day)));
        all
    }

    fn follow_waves(&mut self, all: &[(Instrument, DVec3)]) {
        let now = self.environment.time_s;
        let day = self.environment.day_period_s().max(1.0);
        let at = self.astronaut;
        if self.sensors.here.as_ref().is_none_or(|(p, _)| p.distance(at) > 800.0) {
            self.sensors.here = Some((at, Region::around(self.planet.seed, self.planet.radius_m, at)));
        }
        self.biosphere.tremor = false;
        let before = self.sensors.told.replace(now);
        // A clock that jumped brings no shaking along.
        let Some(before) = before.filter(|b| (0.0..10.0).contains(&(now - b))) else { return };
        if self.mode != Mode::Foot {
            return;
        }
        let Some((_, region)) = &self.sensors.here else { return };
        let slowest = quakes::HEARD_M / quakes::WAVE_M_S + 10.0;
        let (mut warned, mut tremor) = (None, false);
        let mut hit: Option<Quake> = None;
        for q in self.recent(region, now - slowest, now) {
            let broke = q.day * day;
            let far = q.at.distance(at);
            let arrives = broke + far / quakes::WAVE_M_S;
            let felt = q.felt(far);
            if felt < quakes::FELT {
                continue;
            }
            if arrives > before && arrives <= now && hit.is_none_or(|h| h.felt(h.at.distance(at)) < felt) {
                hit = Some(q);
            }
            // Animals feel the first, faint wave in their feet.
            tremor |= felt >= ROCKFALL - 0.4 && broke + far / quakes::FIRST_WAVE_M_S <= now && arrives > now;
            let first = all
                .iter()
                .filter(|(i, p)| i.kind == Kind::Seismograph && p.distance(q.at) < q.reach_m() && i.listens_since(now).is_some())
                .map(|(_, p)| broke + p.distance(q.at) / quakes::FIRST_WAVE_M_S)
                .fold(f64::MAX, f64::min);
            if first <= now && arrives - now > 1.0 && felt >= ROCKFALL - 0.4 && self.seen_changes.insert(q.hash) {
                warned = Some(arrives - now);
            }
        }
        self.biosphere.tremor = tremor;
        if let Some(left) = warned {
            let deep = self.cave_depth() > DEEP_M;
            let act = if deep { "Agache e proteja a cabeça!" } else { "Fique longe de caverna." };
            let text = format!("Terremoto chegando em {left:.0} segundos! {act}");
            if self.vesper.muted {
                self.chat.print(text);
            } else {
                self.vesper.announce("quake_warning", Mood::Alert, text);
            }
        }
        if let Some(q) = hit {
            self.start_shaking(q.felt(q.at.distance(at)), q.magnitude);
        }
    }

    fn start_shaking(&mut self, felt: f64, magnitude: f64) {
        self.sensors.shaking = Some(Shaking { age: 0.0, lasts: 1.5 + magnitude * 0.8, felt, fallen: false });
        let at = self.astronaut;
        if let Some(sound) = self.sound_at(RUMBLE, (felt as f32 / 6.0).clamp(0.2, 1.0), at, 50.0) {
            self.sounds.push(sound);
        }
        if self.awakened_ruins.insert(0x5155_414b_4553) {
            self.vesper.announce("first_quake", Mood::Warn, "O chão tremeu! Quando for forte e você estiver numa caverna, agache: caem pedras do teto. Um sismógrafo avisa antes.");
        }
    }

    fn tick_shaking(&mut self, dt: f64) {
        let Some(mut s) = self.sensors.shaking else { return };
        s.age += dt;
        if s.age > s.lasts || self.mode != Mode::Foot {
            self.sensors.shaking = None;
            return;
        }
        // Rises fast, dies slowly.
        let shape = (s.age / 0.8).min(1.0) * (1.0 - s.age / s.lasts);
        self.camera_kick = self.camera_kick.max(((s.felt - 1.6) / 4.0).clamp(0.1, 0.9) * shape);
        if s.age > 2.0 && !s.fallen {
            s.fallen = true;
            if s.felt > ROCKFALL && self.cave_depth() > DEEP_M {
                if self.crouched {
                    self.chat.print("Pedras caíram do teto. Agachado, você se protegeu.");
                } else {
                    self.suffer(6.0 * (s.felt - 2.6), None);
                    self.chat.print("Uma pedra do teto acertou você. Agache quando o chão tremer.");
                }
            }
        }
        self.sensors.shaking = Some(s);
    }

    fn listen_ground(&self, at: DVec3) -> Ground {
        let (seed, radius) = (self.planet.seed, self.planet.radius_m);
        let region = Region::around(seed, radius, at);
        let mut lasting: Vec<Lasting> = region
            .volcanoes
            .iter()
            .map(|v| Lasting { hash: v.hash, at: v.center, reach: quakes::HEARD_M, source: Source::Volcano, label: "Magma em movimento".into(), detail: v.kind.label().into() })
            .collect();
        for slot in megaslots::near(&self.generator, radius, at, GIANT_M) {
            let (label, what) = match slot.kind {
                megaslots::Use::Nest => ("Algo enorme cavando", "território de"),
                megaslots::Use::Basin => ("Passos muito pesados", "rota de"),
                _ => continue,
            };
            let name = crate::universe::exobio::get(slot.phylum).name;
            lasting.push(Lasting { hash: slot.hash, at: slot.center, reach: GIANT_M, source: Source::Giant, label: label.into(), detail: format!("{what} {name}") });
        }
        Ground { region, lasting }
    }

    fn gather_signals(&mut self, all: &[(Instrument, DVec3)]) {
        let now = self.environment.time_s;
        let day = self.environment.day_period_s().max(1.0);
        let mut signals: Vec<Signal> = Vec::new();
        let mut places: std::collections::HashMap<u64, Vec<(DVec3, f64)>> = Default::default();
        for (i, at) in all.iter().filter(|(i, _)| i.kind == Kind::Seismograph) {
            let Some(since) = i.listens_since(now) else { continue };
            if !self.sensors.grounds.contains_key(&i.key) {
                let ground = self.listen_ground(*at);
                self.sensors.grounds.insert(i.key, ground);
            }
            let ground = &self.sensors.grounds[&i.key];
            let mut heard: Vec<(Lasting, f64)> = ground.lasting.iter().map(|l| (l.clone(), l.at.distance(*at))).filter(|(l, d)| *d < l.reach).collect();
            for q in self.recent(&ground.region, since.max(now - DRUM_DAYS * day), now) {
                let far = q.at.distance(*at);
                // The magma of a volcano is one signal, however often it shakes.
                if q.magma || far > q.reach_m() || q.day * day + far / quakes::FIRST_WAVE_M_S > now {
                    continue;
                }
                let ago = ((now - q.day * day) / 60.0).max(0.0);
                let label = format!("Terremoto de magnitude {:.1}, há {ago:.0} min", q.magnitude).replace('.', ",");
                heard.push((Lasting { hash: q.hash, at: q.at, reach: 0.0, source: Source::Quake, label, detail: "epicentro".into() }, far));
            }
            for (l, far) in heard {
                places.entry(l.hash).or_default().push((*at, far));
                match signals.iter_mut().find(|s| s.hash == l.hash) {
                    Some(s) => s.heard.push((i.number, far)),
                    None => signals.push(Signal { hash: l.hash, source: l.source, label: l.label, detail: l.detail, heard: vec![(i.number, far)], spots: Vec::new() }),
                }
            }
        }
        let planet = self.planet.seed;
        for s in &mut signals {
            s.spots = sensors::locate(&places[&s.hash]);
            if s.spots.len() != 1 {
                continue;
            }
            if s.source == Source::Volcano {
                let volcano = self.sensors.grounds.values().flat_map(|g| &g.region.volcanoes).find(|v| v.hash == s.hash);
                if let Some(v) = volcano {
                    let (today, radius) = (now / day, self.planet.radius_m);
                    s.detail = match tectonics::eruption(planet, v.center, radius, today) {
                        Some(_) => format!("{} em erupção agora", v.kind.label()),
                        None => format!("{}, próxima erupção em {:.1} dias", v.kind.label(), tectonics::next_eruption(v, today) - today).replace('.', ","),
                    };
                }
            }
            if s.source != Source::Quake && self.awakened_ruins.insert(sensors::found_key(planet, s.hash)) {
                self.progress.xp += FOUND_XP;
                let text = format!("Os sismógrafos acharam a origem de um sinal: {}. Já está no mapa.", s.detail);
                self.say_calmly("signal_found", Mood::Info, text);
            }
        }
        signals.sort_by(|a, b| b.spots.len().eq(&1).cmp(&a.spots.len().eq(&1)).then(a.heard[0].1.total_cmp(&b.heard[0].1)));
        self.sensors.signals = signals;
    }

    /// Mean air of a place, as `Environment` takes it.
    pub(super) fn air_at(&self, at: DVec3, day: f64) -> f64 {
        climate_v10::ambient_k(self.planet.seed, self.planet.atmosphere().surface_temperature_k, at, self.planet.radius_m, day)
    }

    fn gather_reports(&mut self, all: &[(Instrument, DVec3)]) {
        let now = self.environment.time_s;
        let epoch = (now / SHIFT_S).floor() as i64;
        self.sensors.reports.retain(|r| all.iter().any(|(i, _)| i.key == r.key));
        for (i, at) in all.iter().filter(|(i, _)| i.kind == Kind::Weather) {
            if i.listens_since(now).is_none() || self.sensors.reports.iter().any(|r| r.key == i.key && r.epoch == epoch) {
                continue;
            }
            let report = self.report(i.key, *at, epoch);
            self.sensors.reports.retain(|r| r.key != i.key);
            self.sensors.reports.push(report);
        }
        let near = self.sensors.reports.iter().filter(|r| r.at.distance(self.astronaut) < WARNS_M).find_map(|r| r.next.map(|n| (r.key, n)));
        let Some((_, (when, weather))) = near.filter(|_| self.mode == Mode::Foot && self.environment.weather == Weather::Clear) else { return };
        let left = when - now;
        if weather != Weather::Clear && (0.0..60.0).contains(&left) && self.seen_changes.insert(0x5745_4154 ^ when.to_bits()) {
            self.say_calmly("station_forecast", Mood::Warn, format!("A estação ambiental prevê {} em {:.0} segundos.", weather.label().to_lowercase(), left.max(5.0)));
        }
    }

    /// Vesper's news never talk over an alert: the chat takes them then.
    pub(super) fn say_calmly(&mut self, key: &'static str, mood: Mood, text: String) {
        if self.sensors.shakes() || self.vesper.current.as_ref().is_some_and(|l| l.mood == Mood::Alert) {
            self.chat.print(text);
        } else {
            self.vesper.announce(key, mood, text);
        }
    }

    fn report(&self, key: crate::stations::StationKey, at: DVec3, epoch: i64) -> Report {
        let (now, period) = (self.environment.time_s, self.environment.day_period_s().max(1.0));
        let day = now / period;
        let air = self.planet.atmosphere();
        let seed = self.planet.seed;
        let mut lines = Vec::new();
        let night = if crate::universe::twilight::locked(seed) { 0.0 } else { (1.0 - self.environment.sun_elevation(at.to_array()).max(0.0)) * 35.0 };
        let celsius = self.air_at(at, day) - 273.15 - night;
        let mut first = format!("Agora: {celsius:.0} °C");
        if self.environment.airless {
            first += ", sem ar";
        } else {
            let (to, up) = (self.environment.wind_at(at, now), at.normalize());
            let (east, north) = crate::universe::v10::frame(up);
            // Winds are named after where they come from.
            let from = (-to.dot(east)).atan2(-to.dot(north)).to_degrees().rem_euclid(360.0);
            const POINTS: [&str; 8] = ["norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste"];
            first += &format!(", {:.2} atm, vento do {}", air.surface_pressure_pa / 101_325.0 * (1.0 + self.environment.air_tide(at, now).press), POINTS[(from / 45.0).round() as usize % 8]).replace('.', ",");
        }
        lines.push(first);
        if let Some((when, wind)) = self.next_wind(at, now, super::airtide::AHEAD_DAYS).filter(|_| !self.environment.airless) {
            lines.push(format!("Maré do ar: vento forte em {}, para {}", minutes(when - now), crate::universe::airtide::point(at, wind)));
        }
        let sky = self.environment.forecast(at.to_array(), (FORESIGHT_DAYS * period / SHIFT_S) as u32, |t| self.air_at(at, t / period));
        let mut next = None;
        if let Some((_, mut last, _)) = sky.first().copied() {
            let mut turns = Vec::new();
            for (when, weather, _) in &sky[1..] {
                if *weather != last {
                    next = next.or(Some((*when, *weather)));
                    turns.push(format!("{} em {}", weather.label().to_lowercase(), minutes(when - now)));
                    last = *weather;
                }
            }
            turns.truncate(4);
            lines.push(if turns.is_empty() { "Previsão: o tempo não muda nos próximos dias".into() } else { format!("Previsão: {}", turns.join(", ")) });
            if let Some((when, _, Some(e))) = sky.iter().find(|s| s.2.is_some()) {
                let when = when - now;
                lines.push(if when <= 0.0 { format!("Alerta: {} agora", e.label().to_lowercase()) } else { format!("Alerta: {} em {}", e.label().to_lowercase(), minutes(when)) });
            }
        }
        let alive = sky.iter().find_map(|s| Some((s.0 - now, crate::universe::livestorm::cargo(seed, at, s.0 + 0.5, (s.1, s.2))?)));
        if let Some((left, cargo)) = alive {
            lines.push(if left <= 0.0 { format!("Nas nuvens: {} agora", cargo.label()) } else { format!("Nas nuvens: {} em {}", cargo.label(), minutes(left)) });
        }
        if let Some(r) = self.read_place(at) {
            let kinds = r.numbers.iter().filter(|n| **n > 0.0).count();
            lines.push(format!("Vida: {kinds} espécies de animais, ecossistema {}, biomassa {:.0}%", r.verdict(), r.biomass * 100.0));
        }
        if self.environment.living {
            let year = self.world_year();
            let mut scars = succession::near(seed, self.planet.radius_m, at, SCARS_M);
            scars.retain(|s| s.stage(year) != succession::Stage::Mature);
            scars.sort_by(|a, b| a.since(year).total_cmp(&b.since(year)));
            for s in scars.iter().take(2) {
                lines.push(format!("Há {:.0} ano(s), {} a {}: hoje é {}", s.since(year), s.upset.label(), metres(s.center.distance(at)), s.stage(year).label()));
            }
            for o in self.outbreaks() {
                if let Some(years) = self.front_due(&o, at) {
                    lines.push(format!("{} avança para cá: chega em uns {:.0} ano(s)", o.strain.name(), years.max(1.0)));
                } else if o.alive(year) && o.scar().covers(at) {
                    lines.push(format!("{} já passou por aqui e segue avançando", o.strain.name()));
                }
            }
        }
        Report { key, at, epoch, lines, next }
    }

    /// What the stations far from the landing place recorded since `left`.
    pub(super) fn station_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / YEAR_S, self.world_year());
        if !self.environment.living {
            return Vec::new();
        }
        let mut told = std::collections::HashSet::new();
        let mut news = Vec::new();
        for (i, at) in placed(self).into_iter().filter(|(i, at)| i.kind == Kind::Weather && at.distance(self.astronaut) > SCARS_M) {
            let mut scars = succession::near(self.planet.seed, self.planet.radius_m, at, SCARS_M);
            scars.retain(|s| s.since(now) < now - then);
            scars.sort_by(|a, b| a.since(now).total_cmp(&b.since(now)));
            if let Some(s) = scars.into_iter().find(|s| told.insert(s.hash)) {
                news.push(format!("{} registrou {} há {:.0} ano(s).", i.name(), s.upset.label(), s.since(now)));
            }
        }
        news.truncate(3);
        news
    }

    /// `/tremor`: breaks a fault three kilometres away.
    pub fn force_quake(&mut self, magnitude: f64) -> String {
        let up = self.astronaut.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let turn = self.environment.time_s;
        let at = (self.astronaut + (east * turn.cos() + north * turn.sin()) * 3000.0).normalize() * self.planet.radius_m;
        let day = self.day_now();
        self.sensors.forced.retain(|q| day - q.day < 1.0);
        self.sensors.forced.push(Quake { hash: crate::core::seed::mix64(turn.to_bits()), at, day, magnitude, magma: false });
        format!("Terremoto de magnitude {magnitude:.1} a 3 km daqui. A onda chega em uns 9 segundos.").replacen('.', ",", 1)
    }
}

pub(crate) fn metres(m: f64) -> String {
    if m < 1000.0 { format!("{:.0} m", (m / 10.0).round() * 10.0) } else { format!("{:.1} km", m / 1000.0).replace('.', ",") }
}

pub(super) fn minutes(s: f64) -> String {
    if s < 90.0 { format!("{:.0} s", s.max(1.0)) } else { format!("{:.0} min", s / 60.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> (Game, ChunkStreamer) {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g.environment.time_s = 5000.0;
        let s = ChunkStreamer::new(1, g.planet.seed, g.planet.radius_m, None);
        (g, s)
    }

    /// Sets an instrument down, `x` and `y` metres from the player.
    fn set(g: &mut Game, x: f64, y: f64, kind: Kind) {
        let (east, north) = crate::universe::v10::frame(g.astronaut.normalize());
        let at = (g.astronaut + east * x + north * y).normalize() * g.planet.radius_m;
        let cell = Cell::at(Grid::new(g.planet.radius_m), at);
        g.set_instrument(cell, kind.block());
    }

    fn wait(g: &mut Game, s: &ChunkStreamer, seconds: f64) {
        for _ in 0..(seconds * 4.0) as usize {
            g.environment.time_s += 0.25;
            g.tick_sensors(0.25, s);
        }
    }

    fn quake(g: &Game) -> Option<&Signal> {
        g.sensors.signals.iter().find(|s| s.source == Source::Quake && g.sensors.forced.iter().any(|q| q.hash == s.hash))
    }

    #[test]
    fn three_seismographs_put_a_quake_on_the_map() {
        let (mut g, s) = game();
        set(&mut g, 0.0, 0.0, Kind::Seismograph);
        wait(&mut g, &s, 30.0);
        g.force_quake(5.5);
        let source = g.sensors.forced[0].at;
        wait(&mut g, &s, 3.0);
        assert!(quake(&g).is_none(), "the wave is still on its way");
        wait(&mut g, &s, 4.0);
        let one = quake(&g).unwrap();
        assert!(one.spots.is_empty() && (one.heard[0].1 - source.distance(placed(&g)[0].1)).abs() < 1.0);
        set(&mut g, 700.0, 0.0, Kind::Seismograph);
        set(&mut g, 200.0, 600.0, Kind::Seismograph);
        wait(&mut g, &s, 30.0);
        assert!(quake(&g).unwrap().spots.is_empty(), "a new one never heard what came before");
        g.force_quake(5.6);
        wait(&mut g, &s, 10.0);
        let found: Vec<_> = g.sensors.signals.iter().filter(|s| s.source == Source::Quake && s.heard.len() == 3 && s.spots.len() == 1).collect();
        assert!(found.iter().any(|f| f.spots[0].distance(g.sensors.forced[1].at) < 80.0), "{:?}", g.sensors.signals);
    }

    #[test]
    fn a_strong_quake_shakes_and_the_network_warns_first() {
        let (mut g, s) = game();
        set(&mut g, 0.0, 0.0, Kind::Seismograph);
        wait(&mut g, &s, 30.0);
        g.camera_kick = 0.0;
        g.force_quake(6.5);
        wait(&mut g, &s, 6.0);
        assert!(!g.sensors.shakes() && g.vesper.current.as_ref().is_some_and(|l| l.text.contains("Terremoto chegando")));
        assert!(g.biosphere.tremor, "the animals feel the first wave");
        g.say_calmly("station_forecast", Mood::Warn, "Chuva".into());
        assert!(g.vesper.current.as_ref().is_some_and(|l| l.mood == Mood::Alert), "the alert stays");
        wait(&mut g, &s, 5.0);
        assert!(g.sensors.shakes() && g.camera_kick > 0.1 && !g.biosphere.tremor);
        // Deep underground, only who crouches is safe from the stones.
        for (crouched, hurt) in [(false, true), (true, false)] {
            g.inventory.set_creative(false);
            g.crouched = crouched;
            g.health = 100.0;
            let ground = g.astronaut;
            g.astronaut = ground.normalize() * (ground.length() - 40.0);
            g.start_shaking(4.5, 6.0);
            wait(&mut g, &s, 4.0);
            assert_eq!(g.health < 100.0, hurt);
            g.astronaut = ground;
        }
        // Setting the clock is no earthquake.
        g.sensors.shaking = None;
        g.environment.time_s += 90_000.0;
        g.tick_sensors(1.1, &s);
        assert!(!g.sensors.shakes());
    }

    #[test]
    fn the_station_foresees_the_weather_that_comes() {
        let (mut g, s) = game();
        g.environment.living = true;
        set(&mut g, 0.0, 0.0, Kind::Weather);
        wait(&mut g, &s, 25.0);
        let r = g.sensors.reports[0].clone();
        assert!(r.lines[0].starts_with("Agora") && r.lines[1].starts_with("Previsão"), "{:?}", r.lines);
        let Some((when, weather)) = r.next else { panic!("no change in three days") };
        let day = g.environment.day_period_s();
        let at = r.at.to_array();
        g.environment.time_s = when + 1.0;
        g.environment.tick(0.01, at, 0.0, g.air_at(r.at, (when + 1.0) / day), false);
        assert_eq!(g.environment.weather, weather);
        g.environment.time_s = when - 5.0;
        g.environment.tick(0.01, at, 0.0, g.air_at(r.at, (when - 5.0) / day), false);
        assert_ne!(g.environment.weather, weather);
    }

    #[test]
    fn instruments_are_numbered_saved_and_forgotten_when_taken() {
        let (mut g, mut s) = game();
        for x in [0.0, 400.0, 800.0] {
            set(&mut g, x, 0.0, Kind::Seismograph);
        }
        let list = &g.progress.memory.instruments;
        assert_eq!(list.iter().map(|i| i.number).collect::<Vec<_>>(), [1, 2, 3]);
        let text = ron::to_string(&g.progress.memory).unwrap();
        assert_eq!(ron::from_str::<crate::ecomemory::Memory>(&text).unwrap(), g.progress.memory);
        assert!(ron::from_str::<crate::ecomemory::Memory>("()").unwrap().instruments.is_empty(), "old saves open");
        // The land of the second one loads, and it is not there any more.
        let gone = list[1];
        s.seed(std::iter::once((gone.key.1, crate::voxel::chunk::ChunkData::empty())));
        g.sensors.round = 0.0;
        g.tick_sensors(0.1, &s);
        assert!(!g.progress.memory.instruments.contains(&gone));
        set(&mut g, 1200.0, 0.0, Kind::Seismograph);
        assert_eq!(g.progress.memory.instruments.last().unwrap().number, 2, "the free number is used again");
        while g.progress.memory.instruments.len() < MAX_INSTRUMENTS {
            let x = 2000.0 + 10.0 * g.progress.memory.instruments.len() as f64;
            set(&mut g, x, 0.0, Kind::Weather);
        }
        assert!(!g.may_set_instrument(Kind::Weather.block()) && g.may_set_instrument(1));
    }

    #[test]
    fn the_network_works_on_the_worlds_of_new_universes() {
        use crate::universe::{ecology, formation, star_system::StarSystem};
        let mut sources = std::collections::HashSet::new();
        let mut worst = 0.0_f64;
        let worlds = (0..40_u64).flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5345), formation::new_universe_version(), true).planets);
        for planet in worlds.filter(|p| p.landable() && ecology::biosphere(p.seed)).take(6) {
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            g.environment.living = true;
            g.environment.time_s = 5000.0;
            let radius = g.planet.radius_m;
            // Four kilometres from an active volcano, when one turns up.
            let volcano = (0..3000).find_map(|i| {
                let a = f64::from(i);
                let p = DVec3::new((a * 0.61).cos(), (a * 0.61).sin(), (a * 1.37).sin()).normalize() * radius;
                tectonics::volcano_near(g.planet.seed, p, radius).filter(|v| v.active)
            });
            if let Some(v) = volcano {
                let (east, _) = crate::universe::v10::frame(v.center.normalize());
                g.astronaut = (v.center + east * 4000.0).normalize() * radius;
            }
            let s = ChunkStreamer::new(1, g.planet.seed, radius, None);
            for (x, y) in [(0.0, 0.0), (900.0, 0.0), (300.0, 800.0)] {
                set(&mut g, x, y, Kind::Seismograph);
                set(&mut g, x + 5.0, y, Kind::Weather);
            }
            for _ in 0..30 {
                g.environment.time_s += 1.0;
                let t = std::time::Instant::now();
                g.tick_sensors(1.0, &s);
                worst = worst.max(t.elapsed().as_secs_f64());
            }
            assert_eq!(g.sensors.reports.len(), 3);
            assert!(g.sensors.reports.iter().all(|r| r.lines.len() >= 2));
            for signal in g.sensors.signals.iter().filter(|s| s.heard.len() == 3) {
                // Almost in line with the widest pair, both mirrored places are
                // closer to each other than the instruments can tell.
                let one = signal.spots.len() == 1 || signal.spots.len() == 2 && signal.spots[0].distance(signal.spots[1]) < 150.0;
                assert!(one, "{signal:?}");
                println!("{} · {} · {:?}", signal.label, signal.detail, signal.heard);
                sources.insert(signal.source as u8);
            }
            for r in &g.sensors.reports[..1] {
                println!("{:?}", r.lines);
            }
        }
        println!("SENSORS worst step {worst:.4} s, sources {sources:?}");
        assert!(sources.contains(&(Source::Giant as u8)) && sources.contains(&(Source::Volcano as u8)), "{sources:?}");
    }
}

//! Singing mountains in play: the wind in their pipes, the tuning fork that
//! looks for their note, the chamber that opens to it and the silt that
//! changes it over the decades.
use super::*;
use crate::{
    audio::{synth::Gen, Sfx},
    simulation::environment::Weather,
    universe::resonance::{self, Formation, Kind},
    vesper::Mood,
    voxel::{block::Voxel, chunk::ChunkPos},
};

/// Farthest a mountain is heard.
const HEARD_M: f64 = 360.0;
const TOLD_M: f64 = 800.0;
/// Seconds between two breaths of the pipe; each lasts longer than that.
const BREATH_S: f64 = 3.0;
/// The fork's lowest note, Hz, and how many it has, a semitone apart: four
/// octaves hold every pipe, from frozen air to scorching.
const LOWEST_HZ: f64 = 5.0;
pub const NOTES: u8 = 49;
/// Farthest from the pipe's note that still opens the rock, in semitones.
const IN_TUNE: f64 = 0.55;
/// Slower beats than this are told apart by ear.
const BEATS_HZ: f64 = 8.0;
const FORK_EVERY_S: f64 = 1.2;
const ANSWER_S: f64 = 12.0;
/// Metres from the foot of the mountain at which it answers the fork.
const ANSWERS_M: f64 = 12.0;
const ORES_M: f64 = 60.0;
const MAX_NOTES: usize = 1024;

/// What the player did with one mountain, in `ecomemory::Memory`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tuned {
    pub planet: u64,
    pub hash: u64,
    /// World year up to which the silt in the voxels is right.
    pub year: f64,
    pub opened: bool,
}

/// The singing mountain around the player.
pub struct Organ {
    pub at: Formation,
    silt: Vec<(ChunkPos, [u8; 3])>,
    /// Its pipe is blocked, by silt or by somebody.
    pub shut: bool,
    breath: f64,
    look: f64,
}

/// The tuning fork in hand.
#[derive(Clone, Debug)]
pub struct Fork {
    note: u8,
    rest: f64,
    struck: bool,
    /// Last answer, and its age in seconds.
    answer: Option<(String, f64)>,
}

impl Default for Fork {
    fn default() -> Self {
        Self { note: NOTES / 2, rest: 0.0, struck: false, answer: None }
    }
}

impl Fork {
    /// Lowest and highest notes it plays, Hz.
    pub fn span() -> (f64, f64) {
        (LOWEST_HZ, LOWEST_HZ * 2.0_f64.powf(f64::from(NOTES - 1) / 12.0))
    }

    pub fn hz(&self) -> f64 {
        LOWEST_HZ * 2.0_f64.powf(f64::from(self.note) / 12.0)
    }
}

fn comma(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

fn tone(hz: f64) -> u16 {
    (hz * 10.0).round() as u16
}

impl Game {
    /// Strength of the wind over a pipe, 0 to 1.
    fn wind_blows(&self) -> f64 {
        let calm = if self.environment.daylight < 0.15 { 0.7 } else { 1.0 };
        match self.environment.weather {
            Weather::Fog => 0.12,
            Weather::DustStorm | Weather::ElectricStorm | Weather::CryoBlizzard | Weather::IonStorm => 1.0,
            _ if self.environment.extreme.is_some() => 1.0,
            _ => f64::max(0.45 * calm, self.air.wind.length().min(1.0)),
        }
    }

    /// The note of a mountain now, Hz.
    pub fn organ_hz(&self, f: &Formation, shut: bool) -> Option<f64> {
        let up = f.base.normalize();
        let k = crate::universe::climate_v10::mean_temperature(self.planet.seed, self.planet.atmosphere().surface_temperature_k, up, f.base.length() - self.planet.radius_m);
        Some(f.note(resonance::sound_m_s(&self.planet, k)?, shut))
    }

    fn tuned(&self, f: &Formation) -> Option<&Tuned> {
        self.progress.memory.organs.iter().find(|n| n.planet == self.planet.seed && n.hash == f.hash)
    }

    pub fn organ_opened(&self, f: &Formation) -> bool {
        self.tuned(f).is_some_and(|n| n.opened)
    }

    fn note_organ(&mut self, f: &Formation, change: impl FnOnce(&mut Tuned)) {
        let (planet, hash) = (self.planet.seed, f.hash);
        let notes = &mut self.progress.memory.organs;
        let i = notes.iter().position(|n| n.planet == planet && n.hash == hash).unwrap_or_else(|| {
            if notes.len() >= MAX_NOTES {
                notes.remove(0);
            }
            notes.push(Tuned { planet, hash, year: 0.0, opened: false });
            notes.len() - 1
        });
        change(&mut notes[i]);
    }

    /// Keeps `organ` on the closest hollow mountain; called now and then.
    pub(super) fn find_organ(&mut self) {
        let radius = self.planet.radius_m;
        let found = resonance::near(&self.generator, radius, self.astronaut, HEARD_M).into_iter().find(|f| f.kind == Kind::Organ);
        match found {
            None => self.organ = None,
            Some(f) if self.organ.as_ref().is_none_or(|o| o.at.hash != f.hash) => {
                self.organ = Some(Organ { at: f, silt: f.silt_cells(radius), shut: f.silted(self.world_year()), breath: 0.0, look: 0.0 });
            }
            _ => {}
        }
        if self.mode != Mode::Foot {
            return;
        }
        if resonance::region(self.planet.seed, radius, self.astronaut) && self.awakened_ruins.insert(self.planet.seed ^ 0x4241_5341) {
            self.progress.xp += 25;
            self.vesper.announce("basalt", Mood::Info, "Olha essas colunas de basalto, todas de seis lados! Algumas montanhas daqui são ocas. Quando o vento passa por cima, elas cantam.");
        }
        let Some(f) = self.organ.as_ref().map(|o| o.at) else { return };
        if self.astronaut.distance(f.base) < f.radius_m() + 30.0 && !self.organ_opened(&f) && self.awakened_ruins.insert(f.hash ^ 0x4f52_4741) {
            self.vesper.announce("organ", Mood::Info, "Esta montanha tem uma nota só dela. Um diapasão afinado nela faria a rocha inteira vibrar, e o eco do chão me diz que há um vazio selado aí embaixo.");
        }
    }

    /// Right-click with the fork: strikes it, or raises it a semitone when
    /// crouched.
    pub fn use_fork(&mut self) -> bool {
        if self.crouched {
            self.tune_fork(1);
            return true;
        }
        if self.fork.rest > 0.0 || self.mode != Mode::Foot {
            return false;
        }
        self.fork.rest = FORK_EVERY_S;
        self.fork.struck = true;
        self.echo.asked = Some(self.fork.hz());
        self.arm_active = 1.0;
        // Everything with ears around hears it too.
        self.shot_rings = 0.5;
        self.sounds.push(Sfx::Tone(Gen::Fork(tone(self.fork.hz())), 0.8, 0.0, false));
        true
    }

    /// True while the wheel should tune the fork instead of changing hands.
    pub fn tuning(&self) -> bool {
        let stack = self.inventory.slots[self.inventory.selected];
        self.crouched && stack.count > 0 && stack.id == crate::comfort::FORK
    }

    pub fn tune_fork(&mut self, steps: i32) {
        self.fork.note = (i32::from(self.fork.note) + steps).rem_euclid(i32::from(NOTES)) as u8;
        self.fork.answer = None;
        self.sounds.push(Sfx::Click);
    }

    /// The pipe breathes, the fork is answered, silt comes and goes.
    pub(super) fn tick_organ(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.fork.rest = (self.fork.rest - dt).max(0.0);
        if let Some(a) = &mut self.fork.answer {
            a.1 += dt;
            if a.1 > ANSWER_S {
                self.fork.answer = None;
            }
        }
        let struck = std::mem::take(&mut self.fork.struck);
        let Some(mut o) = self.organ.take() else {
            if struck {
                self.fork.answer = Some(("nada por aqui responde".into(), 0.0));
            }
            return 0;
        };
        let mut changed = 0;
        o.look -= dt;
        if o.look <= 0.0 {
            o.look = 1.0;
            changed += self.shift_silt(&o, chunks);
            let seen: Vec<bool> = o.silt.iter().filter_map(|(pos, x)| Some(chunks.chunks.get(pos)?.get(x[0].into(), x[1].into(), x[2].into()).is_solid())).collect();
            o.shut = if seen.is_empty() { o.at.silted(self.world_year()) } else { seen.iter().filter(|s| **s).count() * 2 > seen.len() };
        }
        let hz = self.organ_hz(&o.at, o.shut);
        o.breath -= dt;
        if let Some(hz) = hz.filter(|_| o.breath <= 0.0 && self.mode == Mode::Foot) {
            o.breath = BREATH_S;
            let (distance, bearing) = self.bearing_to(o.at.summit());
            if let Some((v, pan, behind)) = crate::audio::spatialize(self.wind_blows() as f32, distance, bearing, HEARD_M) {
                self.sounds.push(Sfx::Tone(Gen::Drone(tone(hz)), v, pan, behind));
            }
        }
        if let Some(hz) = hz.filter(|_| struck) {
            changed += self.answer_fork(&o.at, hz, chunks);
        }
        self.organ = Some(o);
        changed
    }

    fn answer_fork(&mut self, f: &Formation, hz: f64, chunks: &mut ChunkStreamer) -> usize {
        let q = f.local(self.astronaut);
        if q.x.hypot(q.y) > f.radius_m() + ANSWERS_M {
            self.fork.answer = Some(("longe demais: chegue ao pé da montanha".into(), 0.0));
            return 0;
        }
        let mine = self.fork.hz();
        let way = if hz < mine { "grave" } else { "aguda" };
        let beat = (hz - mine).abs();
        if (12.0 * (hz / mine).log2()).abs() > IN_TUNE {
            let text = if beat < BEATS_HZ {
                format!("batimento de {} por segundo; a montanha é mais {way}", comma(beat))
            } else {
                format!("sem batimento; a montanha é bem mais {way}")
            };
            self.fork.answer = Some((text, 0.0));
            return 0;
        }
        self.fork.answer = Some(("ressonância!".into(), 0.0));
        self.sounds.push(Sfx::Tone(Gen::Drone(tone(hz)), 1.0, 0.0, false));
        self.camera_kick = (self.camera_kick + 0.6).min(1.0);
        // The ore rings back.
        let vein = super::ore_detector::nearest_ore(chunks, self.astronaut, ORES_M, Voxel::is_ore);
        if let Some((at, ore)) = vein {
            self.ore_detector.ping = Some((at, ore, 0.0));
            self.ore_detector.doubt = 0.0;
            self.ore_detector.layer = None;
        }
        // The shaken seal falls; what somebody built there stays.
        let ours = [Voxel::BASALT.id, Voxel::SCORCHED_BASALT.id];
        let fall: Vec<_> = f
            .seal_cells(self.planet.radius_m)
            .into_iter()
            .filter(|(pos, x)| chunks.chunks.get(pos).is_some_and(|c| ours.contains(&c.get(x[0].into(), x[1].into(), x[2].into()).id)))
            .map(|(pos, x)| (pos, x, Voxel::AIR))
            .collect();
        let fallen = self.lay(&fall, chunks);
        if fallen > 0 {
            for (pos, x, _) in fall.iter().step_by(6) {
                if self.feedback_bursts.len() < 24 {
                    self.feedback_bursts.push((crate::voxel::interaction::Cell { chunk: *pos, xyz: *x }.center(chunks.grid), [0.55, 0.52, 0.50]));
                }
            }
        }
        if fallen > 0 && !self.organ_opened(f) {
            self.note_organ(f, |n| n.opened = true);
            self.progress.xp += 80;
            self.vesper.announce("organ_open", Mood::Info, format!("Achou a nota: {} hertz! O chão do salão cedeu. Tem uma câmara lá embaixo que ninguém vê há milhões de anos.", comma(hz)));
            self.chronicle(format!("Uma montanha de basalto respondeu a {} Hz e abriu sua câmara.", comma(hz)));
        }
        fallen
    }

    /// Like the generator, this wakes no physics.
    pub(super) fn lay(&mut self, cells: &[(ChunkPos, [u8; 3], Voxel)], chunks: &mut ChunkStreamer) -> usize {
        if cells.is_empty() {
            return 0;
        }
        let woken = chunks.updates.len();
        let written = chunks.edit_many(cells);
        chunks.updates.truncate(woken);
        written.unwrap_or_else(|error| {
            eprintln!("[BASALTO] alteração não gravada: {error}");
            0
        })
    }

    /// Brings the silt of the pipe up to date after years away.
    fn shift_silt(&mut self, o: &Organ, chunks: &mut ChunkStreamer) -> usize {
        let (then, now) = (self.tuned(&o.at).map_or(0.0, |n| n.year), self.world_year());
        let silted = o.at.silted(now);
        // Between two turns of the silt, what the player did to it stays.
        if silted == o.at.silted(then) || !self.party.leads() || o.silt.iter().any(|(pos, _)| !chunks.chunks.contains_key(pos)) {
            return 0;
        }
        let (old, new) = (Formation::silt_voxel(!silted), Formation::silt_voxel(silted));
        let cells: Vec<_> = o.silt.iter().filter(|(pos, x)| chunks.chunks[pos].get(x[0].into(), x[1].into(), x[2].into()) == old).map(|(pos, x)| (*pos, *x, new)).collect();
        self.note_organ(&o.at, |n| n.year = now);
        self.lay(&cells, chunks)
    }

    /// Line over the hotbar while the fork is in hand.
    pub fn fork_hint(&self) -> Option<String> {
        if self.inventory.slots[self.inventory.selected].id != crate::comfort::FORK {
            return None;
        }
        let hz = comma(self.fork.hz());
        // Beside its mountain the fork speaks of it; elsewhere, of the room.
        let beside = self.organ.is_some();
        Some(match (&self.fork.answer, self.echo_hint()) {
            (Some((text, _)), None) => format!("Diapasão {hz} Hz · {text}"),
            (Some((text, _)), Some(_)) if beside => format!("Diapasão {hz} Hz · {text}"),
            (_, Some(text)) => format!("Diapasão {hz} Hz · {text}"),
            (None, None) => format!("Diapasão {hz} Hz · botão direito toca, agachado + roda do mouse afina"),
        })
    }

    pub(super) fn organ_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / crate::ecomemory::YEAR_S, self.world_year());
        let near = resonance::near(&self.generator, self.planet.radius_m, self.astronaut, TOLD_M);
        near.iter()
            .filter(|f| f.kind == Kind::Organ && f.silted(then) != f.silted(now))
            .take(2)
            .map(|f| if f.silted(now) { "Uma montanha de basalto perto do pouso entupiu de poeira e mudou de nota.".into() } else { "O vento limpou o tubo de uma montanha de basalto perto do pouso: ela mudou de nota.".into() })
            .collect()
    }

    /// Lines about the mountain at hand for the field guide.
    pub fn organ_reading(&self) -> Option<Vec<String>> {
        let o = self.organ.as_ref().filter(|o| self.mode == Mode::Foot && o.at.base.distance(self.astronaut) < o.at.radius_m() + 40.0)?;
        let mut lines = vec![format!("Tubo de {} m, {}", comma(o.at.pipe_m()), if o.shut { "entupido: soa como um tubo fechado" } else { "aberto para o céu" })];
        lines.push(if self.organ_opened(&o.at) {
            format!("Câmara aberta · nota atual: {} Hz", comma(self.organ_hz(&o.at, o.shut)?))
        } else {
            "Há um vazio selado sob o salão. Procure a nota com o diapasão.".into()
        });
        Some(lines)
    }

    /// `/tp basalto`: to the way into the closest singing mountain.
    pub fn visit_organ(&mut self) -> String {
        let radius = self.planet.radius_m;
        let organ = |g: &Self, p: DVec3| resonance::near(&g.generator, radius, p, 3500.0).into_iter().find(|f| f.kind == Kind::Organ);
        let here = organ(self, self.astronaut);
        let found = here.or_else(|| resonance::closest_region(self.planet.seed, radius, self.astronaut).and_then(|p| organ(self, p)));
        let Some(f) = found else {
            return "Nenhuma montanha de basalto por perto (só em universos v16 ou mais novos, em mundos rochosos com ar).".into();
        };
        let up = f.door().normalize();
        self.astronaut = up * (self.generator.surface_radius(to_core(up), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        "Teleportado para uma montanha ressonante.".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{universe::resonance::tests::worlds, voxel::{chunk::ChunkData, storage::DeltaStore}};
    use std::sync::Arc;

    /// A player in the hall of a mountain, with the chunks of its seal and pipe.
    fn in_a_hall() -> (Game, ChunkStreamer, Formation) {
        for planet in worlds() {
            let mut g = Game::new(planet, 11);
            g.mode = Mode::Foot;
            if !g.visit_organ().starts_with("Teleportado") {
                continue;
            }
            g.find_organ();
            let f = g.organ.as_ref().unwrap().at;
            let radius = g.planet.radius_m;
            let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(Arc::new(DeltaStore::in_memory())));
            for (pos, _) in f.seal_cells(radius).into_iter().chain(f.silt_cells(radius)) {
                s.chunks.entry(pos).or_insert_with(|| Arc::new(ChunkData::generate(pos, &g.generator, radius)));
            }
            g.astronaut = f.world(DVec3::new(0.0, 0.0, 1.2));
            return (g, s, f);
        }
        panic!("no singing mountain");
    }

    fn strike(g: &mut Game, s: &mut ChunkStreamer) -> (usize, String) {
        g.tick_organ(2.0, s);
        assert!(g.use_fork());
        let changed = g.tick_organ(0.1, s);
        (changed, g.fork.answer.clone().unwrap().0)
    }

    fn solid(s: &ChunkStreamer, cells: &[(ChunkPos, [u8; 3])]) -> usize {
        cells.iter().filter(|(p, x)| s.chunks[p].get(x[0].into(), x[1].into(), x[2].into()).is_solid()).count()
    }

    #[test]
    fn beats_lead_to_the_note_that_opens_the_chamber() {
        let (mut g, mut s, f) = in_a_hall();
        let seal = f.seal_cells(g.planet.radius_m);
        let glass = Voxel { id: 134, orientation: 0, state_data: 0 };
        s.edit(seal[0].0, seal[0].1, glass).unwrap();
        g.fork.note = 0;
        let mut beats = Vec::new();
        for _ in 0..NOTES {
            let (changed, answer) = strike(&mut g, &mut s);
            if changed > 0 {
                assert_eq!(answer, "ressonância!");
                break;
            }
            assert_eq!(solid(&s, &seal), seal.len(), "a wrong note moves nothing");
            assert!(answer.ends_with("aguda"), "{answer}");
            beats.extend(answer.strip_prefix("batimento de ").map(|t| t[..t.find(' ').unwrap()].replace(',', ".").parse::<f64>().unwrap()));
            g.tune_fork(1);
        }
        assert!(beats.len() >= 2 && beats.windows(2).all(|w| w[1] < w[0]), "slower as it comes closer: {beats:?}");
        assert_eq!(solid(&s, &seal), 1, "only the glass is left");
        assert!(g.organ_opened(&f) && g.ore_detector.ping.is_some());
        let xp = g.progress.xp;
        assert_eq!(strike(&mut g, &mut s).0, 0);
        assert_eq!(g.progress.xp, xp, "paid once");
        let text = ron::to_string(&g.progress).unwrap();
        assert_eq!(ron::from_str::<crate::progression::Progress>(&text).unwrap().memory.organs, g.progress.memory.organs);
    }

    #[test]
    fn the_fork_reaches_every_mountain() {
        let mut heard = Vec::new();
        for planet in worlds().take(40) {
            let mut g = Game::new(planet, 11);
            let Some(at) = resonance::closest_region(g.planet.seed, g.planet.radius_m, g.astronaut) else { continue };
            g.astronaut = at;
            for f in resonance::near(&g.generator, g.planet.radius_m, at, 2500.0).iter().filter(|f| f.kind == Kind::Organ) {
                heard.extend([false, true].map(|shut| g.organ_hz(f, shut).unwrap()));
            }
        }
        let (low, high) = heard.iter().fold((f64::MAX, 0.0_f64), |(a, b), hz| (a.min(*hz), b.max(*hz)));
        println!("NOTES {} from {low:.1} to {high:.1}", heard.len());
        assert!(heard.len() > 60 && low > LOWEST_HZ * 0.97 && high < LOWEST_HZ * 16.0 * 1.03, "{low} {high}");
    }

    #[test]
    fn a_stopped_pipe_changes_its_note() {
        let (mut g, mut s, f) = in_a_hall();
        g.tick_organ(1.1, &mut s);
        let was = g.organ.as_ref().unwrap().shut;
        assert_eq!(was, f.silted(0.0));
        let pipe = f.silt_cells(g.planet.radius_m);
        let new = if was { Voxel::AIR } else { Voxel::BASALT };
        for (p, x) in &pipe {
            s.edit(*p, *x, new).unwrap();
        }
        g.tick_organ(1.1, &mut s);
        let now = g.organ.as_ref().unwrap().shut;
        assert_ne!(now, was);
        assert_ne!(g.organ_hz(&f, was), g.organ_hz(&f, now));
        assert_eq!(solid(&s, &pipe) > 0, now, "the player's work stays");
    }

    #[test]
    fn silt_turns_with_the_decades() {
        let (mut g, mut s, f) = in_a_hall();
        let pipe = f.silt_cells(g.planet.radius_m);
        let left = g.world_clock();
        let mut state = f.silted(0.0);
        let mut turns = 0;
        for _ in 0..30 {
            g.progress.years += 15.0;
            g.tick_organ(1.1, &mut s);
            let now = f.silted(g.world_year());
            assert_eq!(solid(&s, &pipe), if now { pipe.len() } else { 0 });
            turns += usize::from(now != state);
            state = now;
        }
        assert!(turns >= 2, "{turns}");
        assert_eq!(g.organ_news(left).is_empty(), f.silted(0.0) == state || g.astronaut.distance(f.base) > TOLD_M);
    }

    #[test]
    fn the_wind_is_heard_near_and_the_fork_needs_the_mountain() {
        let (mut g, mut s, f) = in_a_hall();
        let heard = |g: &mut Game, s: &mut ChunkStreamer| {
            g.sounds.clear();
            g.organ.as_mut().unwrap().breath = 0.0;
            g.tick_organ(0.1, s);
            g.sounds.iter().find_map(|x| if let Sfx::Tone(Gen::Drone(hz), v, ..) = x { Some((*hz, *v)) } else { None })
        };
        g.environment.weather = Weather::Clear;
        let (hz, clear) = heard(&mut g, &mut s).unwrap();
        assert_eq!(hz, tone(g.organ_hz(&f, f.silted(0.0)).unwrap()));
        g.environment.weather = Weather::DustStorm;
        assert!(heard(&mut g, &mut s).unwrap().1 > clear);
        g.astronaut = f.world(DVec3::new(300.0, 0.0, 0.0));
        assert!(heard(&mut g, &mut s).is_none_or(|h| h.1 < clear));
        assert!(strike(&mut g, &mut s).1.starts_with("longe"));
        g.organ = None;
        assert!(strike(&mut g, &mut s).1.starts_with("nada"));
    }
}

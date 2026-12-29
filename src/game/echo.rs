//! Echoes: the tuning fork struck under a roof draws the cave around, behind
//! the corners too, and tells what lives in it. In the note of the room the
//! rock helps, and the sound goes much farther.
use super::*;
use crate::{
    acoustics::{self, Room, Run},
    vesper::Mood,
};

const RAYS: u32 = 1200;
/// Rays walked in one step; the drawn wave is slower than that.
const RAYS_A_STEP: u32 = 40;
/// Metres of path: struck off the note of the room, and on it.
const WEAK_M: f64 = 24.0;
const STRONG_M: f64 = 95.0;
/// Semitones from the note of the room that still make it ring.
const IN_TUNE: f64 = 0.55;
/// Real sound is too fast to watch: metres a second of the wave drawn.
const WAVE_M_S: f64 = 30.0;
const LASTS_S: f64 = 28.0;
/// Shortest hidden space worth pointing at.
const GALLERY_M: f64 = 7.0;
const WATER_M_S: f64 = 1480.0;
/// Within this of the last strike it is the same room, measured once: the
/// player tunes against a note that holds still.
const SAME_ROOM_M: f64 = 1.5;

/// Something alive that an echo came back from.
#[derive(Clone, Debug)]
pub struct Heard {
    pub at: DVec3,
    pub name: String,
    pub path: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Echo {
    /// Note struck and not yet answered, Hz.
    pub(super) asked: Option<f64>,
    from: DVec3,
    /// Where the room was measured, and what it was.
    room: Option<(DVec3, Room)>,
    age: f64,
    reach: f64,
    next: u32,
    runs: Vec<Run>,
    /// Voxels of wall touched, metres of path to each, and whether the eye
    /// could not see it from there.
    pub walls: Vec<(DVec3, f64, bool)>,
    touched: std::collections::HashSet<(i64, i64, i64, [u8; 3])>,
    pub heard: Vec<Heard>,
    /// Middle of the largest space out of sight.
    pub way: Option<DVec3>,
    text: Option<String>,
}

impl Echo {
    /// Strength of what lies `path` metres of sound away, 0 before the wave
    /// comes and after it fades.
    pub fn glow(&self, path: f64) -> f32 {
        let since = self.age - path / WAVE_M_S;
        if since < 0.0 || self.age > LASTS_S { 0.0 } else { ((1.0 - self.age / LASTS_S) * (0.55 + 0.45 * (-since * 3.0).exp())) as f32 }
    }
}

impl Game {
    /// Speed of sound where the player is.
    pub(super) fn sound_here(&self) -> Option<f64> {
        if self.eye_liquid.is_some() {
            return Some(WATER_M_S);
        }
        let at = self.astronaut;
        let k = crate::universe::climate_v10::mean_temperature(self.planet.seed, self.planet.atmosphere().surface_temperature_k, at.normalize(), at.length() - self.planet.radius_m);
        crate::universe::resonance::sound_m_s(&self.planet, k)
    }

    pub(super) fn tick_echo(&mut self, dt: f64, chunks: &ChunkStreamer) {
        self.echo.age += dt;
        if self.echo.age > LASTS_S && self.echo.asked.is_none() {
            if !self.echo.runs.is_empty() || self.echo.text.is_some() {
                self.echo = Echo::default();
            }
            return;
        }
        // Only the land that is loaded: beyond it nothing is known.
        let grid = chunks.grid;
        let wall = |p: DVec3| {
            let (pos, x) = grid.cell(p);
            chunks.chunks.get(&pos).map(|c| {
                let v = c.get(x[0].into(), x[1].into(), x[2].into());
                v.is_solid() && v.blocks_movement()
            })
        };
        if let Some(hz) = self.echo.asked.take() {
            self.start_echo(hz, &wall);
        }
        if self.echo.next >= RAYS || self.echo.reach <= 0.0 {
            return;
        }
        let e = &mut self.echo;
        let last = (e.next + RAYS_A_STEP).min(RAYS);
        let salt = e.from.x.to_bits();
        for i in e.next..last {
            for run in acoustics::follow(e.from, i, RAYS, e.reach, salt, &wall) {
                if run.hit {
                    // One mark for each voxel, however many rays meet there.
                    let (pos, x) = grid.cell(run.to);
                    if e.touched.insert((pos.x, pos.y, pos.z, x)) {
                        let unseen = run.bounces > 0 && acoustics::hidden(e.from, run.to, &wall);
                        e.walls.push((run.to, run.path + run.length(), unseen));
                    }
                }
                e.runs.push(run);
            }
        }
        e.next = last;
        if last == RAYS {
            e.way = acoustics::hidden_way(e.from, &e.runs, GALLERY_M, &wall);
            self.listen();
        }
    }

    fn start_echo(&mut self, hz: f64, wall: &impl Fn(DVec3) -> Option<bool>) {
        let up = self.astronaut.normalize();
        let from = self.eye_position();
        let known = self.echo.room.filter(|(at, _)| at.distance(from) < SAME_ROOM_M);
        // Measured again all the same: the roof may be gone by now.
        let room = Room::around(from, up, wall).map(|r| known.unwrap_or((from, r)));
        self.echo = Echo { from, room, next: RAYS, ..Default::default() };
        let Some((_, room)) = room else { return };
        let Some(c) = self.sound_here() else {
            self.echo.text = Some("sem ar, o som não sai do diapasão".into());
            return;
        };
        let Some((note, away)) = room.closest(hz, c, super::resonance::Fork::span()) else {
            self.echo.text = Some("espaço pequeno demais: a nota dele é mais aguda que o diapasão".into());
            return;
        };
        let tuned = away.abs() <= IN_TUNE;
        let e = &mut self.echo;
        e.next = 0;
        e.reach = if tuned { STRONG_M } else { WEAK_M };
        e.text = Some(if tuned {
            format!("a sala ressoa em {:.1} Hz: o eco vai longe", note).replace('.', ",")
        } else {
            format!("eco curto; a sala responde a uma nota mais {}", if away > 0.0 { "aguda" } else { "grave" })
        });
        if tuned {
            self.sounds.push(crate::audio::Sfx::Tone(crate::audio::synth::Gen::Drone((note * 10.0).round() as u16), 0.7, 0.0, false));
            // The same room teaches once.
            let cell = (from / 48.0).floor();
            let key = crate::core::seed::spatial_seed(self.planet.seed, 0x4543_484f, cell.x as i64, cell.y as i64, cell.z as i64);
            if self.awakened_ruins.insert(key) {
                self.progress.xp += 12;
            }
        }
    }

    /// Animals give the sound back in their own way.
    fn listen(&mut self) {
        let exo = self.exo.creatures.iter().map(|c| (c.position, c.size, crate::universe::exobio::get(c.id).name.to_owned()));
        let fauna = self.biosphere.animals.iter().filter(|a| a.active && !a.motion.dead()).map(|a| (a.position, a.spawn.species.size_m, a.spawn.species.name.clone()));
        let hostile = self.enemies.items.iter().map(|e| (e.position, 1.6, "algo que caça".to_owned()));
        let runs = &self.echo.runs;
        let mut heard: Vec<Heard> = exo
            .chain(fauna)
            .chain(hostile)
            .filter_map(|(feet, size, name)| {
                let at = feet + feet.normalize_or_zero() * size * 0.5;
                let touch = size * 0.5 + 0.6;
                let path = runs.iter().map(|r| r.nearest(at)).filter(|n| n.1 < touch).map(|n| n.0).min_by(f64::total_cmp)?;
                Some(Heard { at, name, path })
            })
            .collect();
        heard.sort_by(|a, b| a.path.total_cmp(&b.path));
        heard.truncate(12);
        self.echo.heard = heard;
        self.echo.runs = Vec::new();
        self.echo.touched = Default::default();
    }

    /// What the last echo told, for the line over the hotbar.
    pub(super) fn echo_hint(&self) -> Option<String> {
        let e = &self.echo;
        let mut text = e.text.clone()?;
        if let Some(way) = e.way.filter(|w| e.glow(w.distance(e.from)) > 0.0) {
            text += &format!(" · espaço oculto {}", self.bearing_text(way));
        }
        let heard = e.heard.iter().filter(|h| e.glow(h.path) > 0.0).count();
        if heard > 0 {
            text += &format!(" · {heard} eco{} de vida", if heard == 1 { "" } else { "s" });
        }
        Some(text)
    }

    /// Told once, the first time the fork is carried into a cave.
    pub(super) fn teach_echo(&mut self) {
        let has_fork = self.inventory.slots.iter().any(|s| s.count > 0 && s.id == crate::comfort::FORK);
        if has_fork && self.mode == Mode::Foot && self.sound_here().is_some() && self.cave_depth() > 8.0 && self.awakened_ruins.insert(0x4543_484f_4553) {
            self.vesper.announce(
                "echo_cave",
                Mood::Info,
                "Toque o diapasão aqui dentro. O eco desenha a caverna, até atrás das curvas. Na nota da sala ele vai muito mais longe, mas quem mora aqui também escuta.",
            );
        }
    }

    pub(super) fn cave_depth(&self) -> f64 {
        self.generator.surface_radius(to_core(self.astronaut.normalize()), self.planet.radius_m) - self.astronaut.length()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        simulation::enemies::EnemyKind,
        voxel::{block::Voxel, chunk::{ChunkData, ChunkPos}},
    };

    /// The player in a sealed 12 x 8 x 6 hall dug in solid rock, with a bent
    /// tunnel leading to a gallery nobody sees from there.
    pub fn hall() -> (Game, ChunkStreamer, impl Fn(f64, f64, f64) -> DVec3) {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        let mut s = ChunkStreamer::new(1, g.planet.seed, g.planet.radius_m, None);
        let grid = s.grid;
        let home = grid.chunk(DVec3::new(0.3, 0.8, 0.52).normalize() * (g.planet.radius_m - 400.0));
        let local = move |x: f64, y: f64, z: f64| grid.chunk_point(home, x, y, z);
        let mut chunks = std::collections::HashMap::new();
        for d in 0..27 {
            let pos = ChunkPos::new(home.x + d % 3 - 1, home.y + d / 3 % 3 - 1, home.z + d / 9 - 1);
            let mut data = ChunkData::empty();
            for i in 0..32 * 32 * 32 {
                data.set(i % 32, i / 32 % 32, i / 1024, Voxel::BASALT);
            }
            chunks.insert((pos.x, pos.y, pos.z), data);
        }
        let boxes = [([4, 12, 10], [16, 20, 16]), ([15, 15, 10], [22, 18, 13]), ([19, 15, 10], [22, 46, 14])];
        for (lo, hi) in boxes {
            for x in lo[0]..hi[0] {
                for y in lo[1]..hi[1] {
                    for z in lo[2]..hi[2] {
                        let (pos, c) = grid.cell(local(f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5));
                        chunks.get_mut(&(pos.x, pos.y, pos.z)).unwrap().set(c[0].into(), c[1].into(), c[2].into(), Voxel::AIR);
                    }
                }
            }
        }
        s.seed(chunks.into_iter().map(|((x, y, z), d)| (ChunkPos::new(x, y, z), d)));
        g.astronaut = local(8.0, 17.5, 11.0);
        (g, s, local)
    }

    fn strike(g: &mut Game, s: &ChunkStreamer, hz: f64) {
        g.echo.asked = Some(hz);
        for _ in 0..(RAYS / RAYS_A_STEP + 1) {
            g.tick_echo(0.05, s);
        }
    }

    fn room_note(g: &Game, s: &ChunkStreamer) -> f64 {
        let grid = s.grid;
        let wall = |p: DVec3| {
            let (pos, x) = grid.cell(p);
            s.chunks.get(&pos).map(|c| c.get(x[0].into(), x[1].into(), x[2].into()).is_solid())
        };
        Room::around(g.eye_position(), g.astronaut.normalize(), &wall).unwrap().notes(g.sound_here().unwrap())[1]
    }

    #[test]
    fn the_note_of_the_room_shows_the_gallery_and_who_is_in_it() {
        let (mut g, s, local) = hall();
        let note = room_note(&g, &s);
        // One in the gallery, one in the rock where no sound comes.
        g.enemies.spawn(EnemyKind::Wolf, local(20.5, 24.0, 10.1));
        g.enemies.spawn(EnemyKind::Wolf, local(8.0, 28.0, 10.1));
        strike(&mut g, &s, note * 2.0_f64.powf(-3.0 / 12.0));
        assert!(g.echo.text.as_ref().unwrap().contains("mais aguda") || g.echo.text.as_ref().unwrap().contains("mais grave"));
        let (short, weak) = (g.echo.walls.len(), g.echo.way);
        strike(&mut g, &s, note);
        assert!(g.echo.text.as_ref().unwrap().contains("ressoa"));
        assert!(g.echo.walls.len() > short);
        let behind = |p: DVec3| p.distance(local(20.5, 30.0, 12.0)) < 15.0;
        assert!(g.echo.walls.iter().filter(|w| w.2 && behind(w.0)).count() > 20, "the gallery is drawn");
        assert!(g.echo.walls.iter().filter(|w| w.0.distance(local(10.0, 16.0, 13.0)) < 4.0).all(|w| !w.2), "the hall is in plain sight");
        let way = g.echo.way.expect("the gallery");
        assert!(way.distance(local(20.5, 30.0, 12.0)) < 18.0 && weak.is_none_or(|w| w.distance(way) > 1.0));
        assert_eq!(g.echo.heard.len(), 1, "{:?}", g.echo.heard);
        assert!(g.echo.heard[0].at.distance(local(20.5, 24.0, 10.9)) < 1.5);
        // Told only as the wave comes back, and gone in the end.
        g.echo.age = 0.0;
        assert!(!g.echo_hint().unwrap().contains("vida"));
        g.echo.age = 5.0;
        let hint = g.echo_hint().unwrap();
        assert!(hint.contains("1 eco de vida") && hint.contains("espaço oculto"), "{hint}");
        g.tick_echo(LASTS_S, &s);
        assert!(g.echo_hint().is_none() && g.echo.walls.is_empty());
    }

    #[test]
    fn following_the_hint_always_ends_on_the_note() {
        for start in (0..crate::game::resonance::NOTES).step_by(6) {
            let (mut g, s, local) = hall();
            g.tune_fork(i32::from(start) - i32::from(crate::game::resonance::NOTES / 2));
            let mut strikes = 0;
            loop {
                // Breathing, shifting on the feet.
                g.astronaut = local(8.0 + 0.07 * f64::from(strikes % 5), 17.5, 11.0);
                g.echo.asked = Some(g.fork.hz());
                g.tick_echo(0.05, &s);
                let text = g.echo.text.clone().unwrap();
                if text.contains("ressoa") {
                    break;
                }
                strikes += 1;
                assert!(strikes < 49, "never found from {start}: {text}");
                g.tune_fork(if text.contains("aguda") { 1 } else { -1 });
            }
        }
    }

    #[test]
    fn a_room_teaches_once_and_the_open_sky_gives_nothing() {
        let (mut g, s, _) = hall();
        let note = room_note(&g, &s);
        let xp = g.progress.xp;
        strike(&mut g, &s, note);
        assert_eq!(g.progress.xp, xp + 12);
        strike(&mut g, &s, note);
        assert_eq!(g.progress.xp, xp + 12);
        // Nothing loaded around: nothing known, nothing drawn.
        let empty = ChunkStreamer::new(1, g.planet.seed, g.planet.radius_m, None);
        strike(&mut g, &empty, note);
        assert!(g.echo.walls.is_empty() && g.echo_hint().is_none());
    }

    #[test]
    #[ignore]
    fn cost() {
        let (mut g, s, _) = hall();
        let note = room_note(&g, &s);
        g.echo.asked = Some(note);
        for i in 0..=RAYS / RAYS_A_STEP {
            let t = std::time::Instant::now();
            g.tick_echo(0.05, &s);
            println!("ECHO step {i}: {:?}", t.elapsed());
        }
    }
}

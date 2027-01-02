//! The training ground (thesis 27): a deck above the ground with one lesson
//! after the other, out of the main menu. Nothing hurts there, nothing is
//! saved, and every lesson is over when the body did it, not when a text was
//! read. The movement is the game's own: no lesson has rules of its own.
use super::*;
use crate::voxel::{block::{Voxel, GLASS, PLANKS, STAIRS}, chunk::{ChunkPos, CHUNK_SIZE}, cubesphere::Grid, storage::DeltaStore};
use std::sync::Arc;

/// Where the search for its world begins; the same for everybody.
pub const SEED: u64 = 17;
const LENGTH: i64 = 80;
const WIDTH: i64 = 12;
/// Cells cleared above the floor, so no tree grows through it.
const HEADROOM: i64 = 14;
const POOL: std::ops::Range<i64> = 58..70;
/// Floor of the pool and first dry layer, counted from the deck.
const POOL_FLOOR: i64 = -7;
const POOL_TOP: i64 = -1;
/// The block to dig out.
const TARGET: [i64; 3] = [75, 5, 0];
const LESSONS: usize = 9;

#[derive(Clone, Copy, Debug)]
pub struct Training {
    /// Grid cell of the corner of the deck, on its walking surface.
    corner: [i64; 3],
    pub lesson: usize,
    /// Seconds of running, or blocks held when the last lesson began.
    count: f64,
    /// Day phase with the sun overhead.
    noon: f64,
}

/// The block of the deck at `x` (along), `y` (across) and `z` (0 is the first
/// layer of air over the floor).
fn paint(x: i64, y: i64, z: i64) -> Voxel {
    let block = |id: u16| Voxel { id, orientation: 0, state_data: 0 };
    let edge = y == 0 || y == WIDTH - 1 || x == 0 || x == LENGTH - 1;
    let pool = POOL.contains(&x) && !edge;
    if z < 0 {
        return match (pool, z) {
            (true, z) if z == POOL_FLOOR => block(PLANKS),
            (true, z) if z < POOL_TOP => block(270),
            (true, _) => Voxel::AIR,
            (_, -1) => block(PLANKS),
            // Only the pool goes below the deck.
            _ if (POOL.start - 1..=POOL.end).contains(&x) => block(PLANKS),
            _ => Voxel::AIR,
        };
    }
    if edge {
        // Low rails, higher along the stairs: the view stays open.
        let rail = if (43..56).contains(&x) { 7 } else { 3 };
        return if z < rail { block(GLASS) } else { Voxel::AIR };
    }
    let stair = |facing: u8| block(STAIRS).with_facing(facing);
    match x {
        36..=40 if z == 0 => Voxel::BASALT,
        44..=47 if z == x - 44 => stair(0),
        44..=47 if z < x - 44 => Voxel::BASALT,
        48..=50 if z < 4 => Voxel::BASALT,
        51..=54 if z == 54 - x => stair(2),
        51..=54 if z < 54 - x => Voxel::BASALT,
        _ if [x, y, z] == TARGET => Voxel::BASALT,
        _ => Voxel::AIR,
    }
}

fn cell(corner: [i64; 3], at: [i64; 3]) -> (ChunkPos, [u8; 3]) {
    let n = CHUNK_SIZE as i64;
    let v = [corner[0] + at[0], corner[1] + at[1], corner[2] + at[2]];
    (ChunkPos::new(v[0].div_euclid(n), v[1].div_euclid(n), v[2].div_euclid(n)), v.map(|c| c.rem_euclid(n) as u8))
}

fn point(grid: Grid, corner: [i64; 3], at: [f64; 3]) -> DVec3 {
    let (pos, [x, y, z]) = cell(corner, [0; 3]);
    grid.chunk_point(pos, f64::from(x) + at[0], f64::from(y) + at[1], f64::from(z) + at[2])
}

/// A fresh game standing at the first lesson, and the edits that build it.
pub fn start() -> (Game, Arc<DeltaStore>) {
    // A world where the body feels at home: gravity, air and warmth.
    let mild = |p: &Planet| {
        let air = p.atmosphere();
        p.landable()
            && (8.0..11.5).contains(&p.surface_gravity_m_s2)
            && (283.0..303.0).contains(&air.surface_temperature_k)
            && air.surface_pressure_pa > 50_000.0
    };
    let (universe, planet) = (SEED..SEED + 200)
        .find_map(|seed| {
            let nav = crate::navigation::MothershipNavigationController::new(seed);
            let planet = nav.planets().iter().find(|p| mild(p)).cloned();
            planet.map(|p| (seed, p))
        })
        .unwrap_or_else(|| (SEED, Planet::generate(72, 0)));
    let mut game = Game::new(planet, universe);
    let (seed, radius) = (game.planet.seed, game.planet.radius_m);
    let grid = Grid::new(radius);
    let n = CHUNK_SIZE as i64;
    // Dry land with the whole deck on one side of any seam of the grid.
    let first = game.astronaut.normalize();
    let side = first.any_orthonormal_vector();
    let mut corner = (0..60)
        .find_map(|i| {
            let angle = f64::from(i) * 2.4;
            let away = (side * angle.cos() + first.cross(side) * angle.sin()) * (f64::from(i) * 300.0 / radius);
            let up = game.dry_ground(first + away);
            let (at, _) = grid.cell(up * radius);
            let corner = [at.x * n + 8, at.y * n + 8, at.z * n];
            let whole = [0, LENGTH].iter().all(|&x| {
                [0, WIDTH].iter().all(|&y| {
                    let (pos, xyz) = cell(corner, [x, y, 0]);
                    let p = point(grid, corner, [x as f64 + 0.5, y as f64 + 0.5, 0.5]);
                    grid.cell(p) == (pos, xyz)
                })
            });
            whole.then_some(corner)
        })
        .expect("dry land away from the seams of the grid");
    let ground = |x: i64, y: i64| {
        let d = point(grid, corner, [x as f64, y as f64, 0.0]).normalize();
        game.generator.exterior_radius(to_core(d), radius)
    };
    let highest = (0..=8).flat_map(|i| [0, WIDTH].map(|y| ground(i * 10, y))).fold(0.0_f64, f64::max);
    corner[2] = highest.ceil() as i64 - POOL_FLOOR + 3;
    let store = Arc::new(DeltaStore::in_memory());
    let mut edits = std::collections::HashMap::<ChunkPos, Vec<([u8; 3], Voxel)>>::new();
    for x in 0..LENGTH {
        for y in 0..WIDTH {
            for z in POOL_FLOOR..HEADROOM {
                let (pos, xyz) = cell(corner, [x, y, z]);
                edits.entry(pos).or_default().push((xyz, paint(x, y, z)));
            }
        }
    }
    for (pos, edits) in edits {
        store.edit_many(seed, pos, &edits).expect("kept in memory");
    }
    game.mode = Mode::Foot;
    game.first_person = true;
    game.orbit_view = false;
    // No ship to leave with, and no mothership to call.
    game.ship = -game.ship;
    game.mothership = None;
    game.training = Some(Training { corner, lesson: 0, count: 0.0, noon: 0.0 });
    game.back_to_the_course(4.0);
    let here = game.astronaut.to_array();
    let sun = |game: &mut Game, phase: f64| {
        game.environment.set_day_fraction(phase, here);
        game.environment.sun_elevation(here)
    };
    let (c, s) = (sun(&mut game, 0.0), sun(&mut game, 0.25));
    let noon = s.atan2(c) / std::f64::consts::TAU;
    sun(&mut game, noon);
    if let Some(t) = &mut game.training {
        t.noon = noon;
    }
    (game, store)
}

impl Game {
    fn back_to_the_course(&mut self, x: f64) {
        let Some(t) = self.training else { return };
        let grid = Grid::new(self.planet.radius_m);
        let at = |x: f64| point(grid, t.corner, [x, WIDTH as f64 * 0.5, crate::core::player::PLAYER_TORSO_HEIGHT_M + 0.05]);
        self.astronaut = at(x);
        let ahead = (at(x + 1.0) - at(x)).normalize();
        let (east, _, north) = self.basis();
        self.yaw = ahead.dot(east).atan2(ahead.dot(north));
        self.pitch = 0.0;
        self.foot_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        self.grounded = true;
    }

    /// Feet on the course: along, across, height over the deck.
    fn on_course(&self) -> Option<[f64; 3]> {
        let t = self.training?;
        let grid = Grid::new(self.planet.radius_m);
        let (g, (pos, [x, y, _])) = (grid.locate(self.astronaut), cell(t.corner, [0; 3]));
        let corner = grid.locate(grid.chunk_point(pos, f64::from(x) + 0.001, f64::from(y) + 0.001, 0.0));
        let floor = point(grid, t.corner, [0.0; 3]).length();
        Some([g.a - corner.a, g.b - corner.b, self.astronaut.length() - crate::core::player::PLAYER_TORSO_HEIGHT_M - floor])
    }

    /// What to do now, with the keys the player chose.
    pub fn lesson(&self) -> Option<(usize, usize, String)> {
        let t = self.training?;
        let k = |name: &str| self.keymap.say(name);
        let text = match t.lesson {
            0 => format!("Olhe com o mouse e ande com {} {} {} {}. Siga em frente pelo corredor.", k("W"), k("A"), k("S"), k("D")),
            1 => format!("Corra: segure {} com {}.", k("ControlLeft"), k("W")),
            2 => format!("Pule em cima do bloco escuro com {}.", k("Space")),
            3 => "Suba a escada só andando: degraus e lajes não pedem pulo.".into(),
            4 => "Desça e entre na piscina.".into(),
            5 => format!("Mergulhe: segure {} até encostar no fundo.", k("ShiftLeft")),
            6 => format!("Suba com {} e saia do outro lado: na margem, basta seguir em frente.", k("Space")),
            7 => format!("Quebre o bloco escuro: segure o botão esquerdo do mouse ou {}.", k("R")),
            8 => "Ponha um bloco no chão com o botão direito do mouse.".into(),
            _ => "Treino completo. Continue à vontade; Esc e Voltar ao menu levam de volta ao seu universo.".into(),
        };
        Some((t.lesson.min(LESSONS), LESSONS, text))
    }

    pub(super) fn tick_training(&mut self, dt: f64, chunks: Option<&ChunkStreamer>) {
        let Some(mut t) = self.training else { return };
        // Nothing hurts, and it is always a clear noon.
        self.health = 100.0;
        self.hunger = 100.0;
        self.chill = 0.0;
        (self.environment.oxygen, self.environment.battery) = (100.0, 100.0);
        self.environment.weather = crate::simulation::environment::Weather::Clear;
        self.environment.set_day_fraction(t.noon, self.astronaut.to_array());
        self.enemies.items.clear();
        self.biosphere.animals.clear();
        self.vesper.current = None;
        let Some([x, y, h]) = self.on_course() else { return };
        if h < POOL_FLOOR as f64 - 0.5 || h > 40.0 || x < -2.0 || x > LENGTH as f64 + 2.0 || y < -2.0 || y > WIDTH as f64 + 2.0 {
            let from = [4.0, 14.0, 34.0, 42.0, 56.0, 56.0, 56.0, 72.0, 72.0, 72.0][t.lesson.min(9)];
            self.back_to_the_course(from);
            self.chat.print("De volta ao treino.");
            return;
        }
        let held = |g: &Game| g.inventory.slots.iter().filter(|s| s.id == PLANKS).map(|s| f64::from(s.count)).sum::<f64>();
        let done = match t.lesson {
            0 => x > 12.0,
            1 => {
                if self.input.sprint && self.foot_velocity.length() > 4.0 {
                    t.count += dt;
                }
                t.count > 1.0
            }
            2 => (36.0..41.0).contains(&x) && h > 0.9 && self.grounded,
            3 => (47.0..52.0).contains(&x) && h > 3.8,
            4 => self.swimming,
            5 => self.swimming && h < POOL_FLOOR as f64 + 1.6,
            6 => self.grounded && !self.swimming && x > POOL.end as f64 && h > -0.2,
            7 => chunks.is_some_and(|c| {
                let (pos, xyz) = cell(t.corner, TARGET);
                c.chunks.get(&pos).is_some_and(|chunk| !chunk.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize).is_solid())
            }),
            8 => held(self) < t.count,
            _ => false,
        };
        if done {
            t.lesson += 1;
            t.count = 0.0;
            self.sounds.push(crate::audio::Sfx::Click);
            if t.lesson == 8 {
                // In the hand, whatever was picked up on the way.
                self.inventory.slots[1] = crate::inventory::Stack { id: PLANKS, count: 16, wear: 0 };
                self.inventory.selected = 1;
                t.count = held(self);
            }
        }
        self.training = Some(t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f64 = 1.0 / 60.0;

    /// The whole course with the keys it asks for, on the real terrain.
    #[test]
    fn the_course_can_be_finished_with_the_keys_it_names() {
        let (mut g, store) = start();
        let mut c = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(store));
        c.set_radius(1);
        let load = |c: &mut ChunkStreamer, at: DVec3| {
            let began = std::time::Instant::now();
            loop {
                c.request(at);
                c.receive().unwrap();
                if c.arrival_set(at).iter().all(|p| c.chunks.contains_key(p)) && c.load() == (0, 0) {
                    break;
                }
                assert!(began.elapsed().as_secs() < 60, "{:?}", c.load());
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        load(&mut c, g.astronaut);
        g.auto_jump = false;
        g.input.forward = true;
        let mut clock = 0.0;
        while g.training.unwrap().lesson < 7 {
            let lesson = g.training.unwrap().lesson;
            let feet = g.on_course().unwrap();
            g.input.sprint = lesson == 1;
            g.input.up = lesson == 2 && feet[0] > 34.5 && (clock * 60.0) as i64 % 30 < 15 || lesson == 6;
            g.input.crouch = lesson == 5;
            g.input.forward = lesson != 5;
            g.step_grounded(DT, Some(&c));
            if (clock * 60.0) as i64 % 20 == 0 {
                load(&mut c, g.astronaut);
            }
            clock += DT;
            assert!(clock < 90.0, "stuck in lesson {lesson} at {feet:.2?}: {:?}", g.lesson());
        }
        println!("seven lessons in {clock:.0} s");
        assert!(g.health > 99.0);
        g.input = Default::default();
        let t = g.training.unwrap();
        let (pos, xyz) = cell(t.corner, TARGET);
        c.edit(pos, xyz, Voxel::AIR).unwrap();
        g.step_grounded(DT, Some(&c));
        assert_eq!(g.training.unwrap().lesson, 8);
        g.inventory.slots[1].count -= 1;
        g.step_grounded(DT, Some(&c));
        assert_eq!(g.lesson().unwrap().0, 9);
        // Over the wall: back on the course, not lost under it.
        g.astronaut = g.astronaut.normalize() * (g.astronaut.length() - 30.0);
        g.step_grounded(DT, Some(&c));
        assert!(g.on_course().unwrap()[2] > -0.5);
    }
}

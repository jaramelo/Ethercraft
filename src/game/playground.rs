//! Small hand-made test tracks (thesis 06): a pool with banks, a stair, a
//! course of odd blocks. Nothing here depends on procedural terrain, so a
//! failure is always a failure of the movement itself.
use super::*;
use crate::voxel::{block::Voxel, chunk::{ChunkData, ChunkPos}};

pub(crate) struct Track {
    pub game: Game,
    pub chunks: ChunkStreamer,
    pos: ChunkPos,
}

const DT: f64 = 1.0 / 60.0;

fn water() -> Voxel {
    Voxel { id: 270, orientation: 0, state_data: 0 }
}

impl Track {
    /// One 32³ chunk painted by `paint(x, y, z)`; the player stands with the
    /// feet at `feet`, facing +x.
    pub fn new(paint: impl Fn(usize, usize, usize) -> Voxel, feet: [f64; 3]) -> Self {
        let mut game = Game::new(Planet::generate(72, 0), 17);
        game.mode = Mode::Foot;
        let mut chunks = ChunkStreamer::new(17, game.planet.seed, game.planet.radius_m, None);
        let (pos, _) = chunks.grid.cell(game.astronaut);
        let mut data = ChunkData::empty();
        for z in 0..32 {
            for y in 0..32 {
                for x in 0..32 {
                    data.set(x, y, z, paint(x, y, z));
                }
            }
        }
        chunks.seed([(pos, data)]);
        let torso = crate::core::player::PLAYER_TORSO_HEIGHT_M;
        let at = |x: f64, y: f64, z: f64| chunks.grid.chunk_point(pos, x, y, z);
        game.astronaut = at(feet[0], feet[1], feet[2] + torso);
        let ahead = (at(feet[0] + 1.0, feet[1], feet[2]) - at(feet[0], feet[1], feet[2])).normalize();
        let (east, _, north) = game.basis();
        game.yaw = ahead.dot(east).atan2(ahead.dot(north));
        game.pitch = 0.0;
        game.stamina = 100.0;
        Self { game, chunks, pos }
    }

    /// Runs until the feet are past `x` and at least `height` up.
    pub fn reaches(&mut self, seconds: f64, x: f64, height: f64) -> bool {
        (0..(seconds / DT) as usize).any(|_| {
            self.run(DT);
            let f = self.feet();
            f[0] > x && f[2] > height
        })
    }

    pub fn run(&mut self, seconds: f64) {
        for _ in 0..(seconds / DT).round() as usize {
            self.game.step_grounded(DT, Some(&self.chunks));
        }
    }

    /// Feet in chunk cells, `[x, y, height]`.
    pub fn feet(&self) -> [f64; 3] {
        let g = &self.game;
        let c = self.chunks.grid.locate(g.astronaut);
        let base = self.chunks.grid.chunk_point(self.pos, 0.0, 0.0, 0.0).length();
        [c.a.rem_euclid(32.0), c.b.rem_euclid(32.0), g.astronaut.length() - crate::core::player::PLAYER_TORSO_HEIGHT_M - base]
    }
}

/// A pool: rock bank from x = 20 whose top is `bank` blocks above the first
/// dry layer (12), water below it down to `bottom`.
fn pool(bank: usize, bottom: usize) -> impl Fn(usize, usize, usize) -> Voxel {
    move |x, _, z| {
        if z < bottom || x >= 20 && z < 12 + bank {
            Voxel::BASALT
        } else if z < 12 {
            water()
        } else {
            Voxel::AIR
        }
    }
}

#[test]
fn holding_jump_and_forward_leaves_any_pool() {
    let mut stuck = Vec::new();
    for bottom in [4, 10, 11] {
        for bank in [0, 1] {
            for (label, sprint, jump) in [("nadando", false, true), ("correndo", true, true)] {
                let mut t = Track::new(pool(bank, bottom), [16.0, 16.5, bottom as f64 + 0.1]);
                t.game.input.forward = true;
                t.game.input.up = jump;
                t.game.input.sprint = sprint;
                if !t.reaches(8.0, 20.4, 11.95 + bank as f64) {
                    stuck.push(format!("fundo {bottom}, margem +{bank}, {label}: {:.2?}", t.feet()));
                }
            }
        }
    }
    assert!(stuck.is_empty(), "preso na água:\n{}", stuck.join("\n"));
}

/// Straight ahead stays straight ahead, also where the zero of the yaw leaps.
#[test]
fn going_straight_never_turns_the_view_nor_the_needle() {
    use crate::core::compass;
    // Past the edge of the cap around Z, past the Y pole, and along the equator.
    for (from, way) in [(DVec3::new(0.25, 0.2, 0.948), DVec3::new(-0.1, 0.05, 1.0)), (DVec3::new(0.03, 0.97, 0.24), DVec3::new(0.0, 0.3, -1.0)), (DVec3::new(1.0, 0.1, 0.0), DVec3::new(0.0, 0.2, 1.0))] {
        let mut up = from.normalize();
        let mut ahead = (way - up * way.dot(up)).normalize();
        let (e, n) = surface_axes(up);
        let mut yaw = ahead.dot(e).atan2(ahead.dot(n));
        for i in 0..4000 {
            let next = (up + ahead * 1e-4).normalize();
            ahead = glam::DQuat::from_rotation_arc(up, next) * ahead;
            yaw = carry_yaw(yaw, up, next);
            let was = compass::axes(up).1;
            up = next;
            let (e, n) = surface_axes(up);
            assert!((e * yaw.sin() + n * yaw.cos()).dot(ahead) > 0.999_999, "the view turned at step {i} from {from}");
            assert!(compass::axes(up).1.dot(was) > 0.999, "the needle leapt at step {i} from {from}");
        }
    }
    assert_eq!(carry_yaw(7.0, DVec3::X, DVec3::X), 7.0);
}

/// Turning right moves the points of the compass to the left, and a mark on
/// the right hand is on the right of the strip.
#[test]
fn the_strip_turns_with_the_view() {
    let mut t = Track::new(pool(1, 4), [4.0, 16.5, 13.0]);
    let g = &mut t.game;
    let heading = |g: &Game| {
        let (e, n) = crate::core::compass::axes(g.astronaut.normalize());
        let f = g.forward_direction();
        f.dot(e).atan2(f.dot(n))
    };
    let (e, n) = crate::core::compass::axes(g.astronaut.normalize());
    let east = g.astronaut + e * 100.0;
    for i in 0..36 {
        let (before, seen) = (heading(g), g.bearing_to(east).1);
        // The mouse to the right lowers the yaw.
        g.yaw -= 0.1;
        let turn = (heading(g) - before).rem_euclid(std::f64::consts::TAU);
        assert!((turn - 0.1).abs() < 1e-9, "step {i}: {turn}");
        let moved = (g.bearing_to(east).1 - seen).rem_euclid(std::f64::consts::TAU);
        assert!((moved - (std::f64::consts::TAU - 0.1)).abs() < 1e-6);
        // Strip and mark agree: east stands 90 degrees from north.
        let gap = (g.bearing_to(east).1 + heading(g)).rem_euclid(std::f64::consts::TAU);
        assert!((gap - std::f64::consts::FRAC_PI_2).abs() < 1e-3, "{gap}");
        assert!(n.is_finite());
    }
}

/// Forward alone is enough once the head is out: no secret key.
#[test]
fn a_swimmer_at_the_surface_climbs_out_by_going_forward() {
    let mut t = Track::new(pool(1, 4), [16.0, 16.5, 11.3]);
    t.game.input.forward = true;
    assert!(t.reaches(4.0, 20.4, 12.95), "{:.2?}", t.feet());
    assert_eq!(t.game.health, 100.0);
}

/// A sheer wall is not a bank: the swimmer floats at it, it does not fly.
#[test]
fn a_wall_too_tall_to_reach_keeps_the_swimmer_in_the_water() {
    let mut t = Track::new(pool(2, 4), [16.0, 16.5, 8.0]);
    (t.game.input.forward, t.game.input.up) = (true, true);
    for _ in 0..80 {
        t.run(0.1);
        assert!(t.feet()[2] < 11.8, "lifted to {:.2?}", t.feet());
    }
}

/// Under a roof there is no room for the body: nobody is pushed into rock.
#[test]
fn a_flooded_cave_mouth_does_not_push_the_swimmer_into_the_roof() {
    let cave = |x: usize, _: usize, z: usize| {
        if z < 4 || z >= 13 || x >= 20 && z < 12 { Voxel::BASALT } else if z < 12 { water() } else { Voxel::AIR }
    };
    let mut t = Track::new(cave, [16.0, 16.5, 9.0]);
    (t.game.input.forward, t.game.input.up) = (true, true);
    t.run(4.0);
    let f = t.feet();
    assert!(f[0] < 20.0 && f[2] < 11.3, "{f:.2?}");
}

/// The way out does not depend on the frame rate.
#[test]
fn leaving_the_water_takes_the_same_time_at_any_frame_rate() {
    let time = |dt: f64| {
        let mut t = Track::new(pool(1, 4), [17.0, 16.5, 8.0]);
        (t.game.input.forward, t.game.input.up) = (true, true);
        let mut clock = 0.0;
        while clock < 8.0 && t.feet()[0] < 20.5 {
            t.game.step_grounded(dt, Some(&t.chunks));
            clock += dt;
        }
        clock
    };
    let (slow, fast) = (time(1.0 / 25.0), time(1.0 / 144.0));
    assert!(slow < 7.0 && (slow - fast).abs() < 0.8, "{slow:.2} s at 25 fps, {fast:.2} s at 144 fps");
}

/// Half steps and stairs are walked up; a full block needs a jump; a wall of
/// two stops the body.
#[test]
fn stairs_and_slabs_are_walked_and_walls_are_not() {
    use crate::voxel::block::STAIRS;
    let track = |kind: u8| {
        move |x: usize, _: usize, z: usize| {
            let step = x.saturating_sub(17).min(4);
            if z < 12 {
                Voxel::BASALT
            } else if kind == 0 && x >= 18 && z < 12 + step {
                // A flight of stairs facing the climb.
                if z == 11 + step { Voxel { id: STAIRS, orientation: 0, state_data: 0 }.with_facing(0) } else { Voxel::BASALT }
            } else if kind == 1 && x >= 18 && z == 12 {
                Voxel::BASALT.with_quarters(2)
            } else if kind == 2 && x >= 18 && z == 12 || kind == 3 && x >= 18 && z < 14 {
                Voxel::BASALT
            } else {
                Voxel::AIR
            }
        }
    };
    let walk = |kind: u8, jump: bool| {
        let mut t = Track::new(track(kind), [16.0, 16.5, 12.0]);
        t.game.auto_jump = false;
        t.game.grounded = true;
        t.game.input.forward = true;
        for _ in 0..24 {
            t.game.input.up = jump && !t.game.input.up;
            t.run(0.1);
        }
        t.feet()
    };
    let stairs = walk(0, false);
    assert!(stairs[2] > 15.0, "escada: {stairs:.2?}");
    let slab = walk(1, false);
    assert!(slab[0] > 19.0 && (slab[2] - 12.5).abs() < 0.05, "laje: {slab:.2?}");
    let block = walk(2, false);
    assert!(block[0] < 18.0 && block[2] < 12.1, "bloco inteiro sem pulo: {block:.2?}");
    let jumped = walk(2, true);
    assert!(jumped[0] > 18.2 && jumped[2] > 12.9, "bloco inteiro com pulo: {jumped:.2?}");
    let wall = walk(3, true);
    assert!(wall[0] < 18.0, "parede de dois: {wall:.2?}");
}

/// The ship over one chunk of ground at z = 12, `ship` in chunk cells.
fn flown(paint: impl Fn(usize, usize, usize) -> Voxel, ship: [f64; 3], speed: [f64; 3]) -> Track {
    let mut t = Track::new(paint, [16.0, 16.5, 12.0]);
    let at = |p: [f64; 3]| t.chunks.grid.chunk_point(t.pos, p[0], p[1], p[2]);
    let here = at(ship);
    t.game.mode = Mode::Ship;
    t.game.ship_velocity = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
        .iter()
        .zip(speed)
        .map(|(d, v)| (at([ship[0] + d[0], ship[1] + d[1], ship[2] + d[2]]) - here).normalize() * v)
        .sum();
    t.game.ship = here;
    t
}

fn ship_cells(t: &Track) -> [f64; 3] {
    let c = t.chunks.grid.locate(t.game.ship);
    let base = t.chunks.grid.chunk_point(t.pos, 0.0, 0.0, 0.0).length();
    [c.a.rem_euclid(32.0), c.b.rem_euclid(32.0), t.game.ship.length() - base]
}

/// A platform somebody built carries the ship, and one can get out onto it.
#[test]
fn the_ship_rests_on_a_built_platform_and_the_pilot_steps_out_on_it() {
    let platform = |_: usize, _: usize, z: usize| if z < 12 || z == 20 { Voxel::BASALT } else { Voxel::AIR };
    let mut t = flown(platform, [16.0, 16.5, 24.0], [0.0, 0.0, 0.0]);
    t.run(4.0);
    let s = ship_cells(&t);
    assert!((s[2] - 22.2).abs() < 0.5, "keel on the platform: {s:.2?}");
    assert_eq!(t.game.ship_state(), super::flight::ShipState::Parked);
    assert!(t.game.interact_on(Some(&t.chunks)), "{:?}", t.game.exit_refusal());
    t.run(0.5);
    let f = t.feet();
    assert!((f[2] - 21.0).abs() < 0.2, "standing on it: {f:.2?}");
}

/// A wall holds the ship back; it does not fly through nor get stuck.
#[test]
fn a_wall_stops_the_ship_and_lets_it_leave() {
    let wall = |x: usize, _: usize, z: usize| if z < 4 || x >= 24 { Voxel::BASALT } else { Voxel::AIR };
    let mut t = flown(wall, [14.0, 16.5, 20.0], [60.0, 0.0, 0.0]);
    t.run(0.4);
    assert!(ship_cells(&t)[0] < 24.0, "{:.2?}", ship_cells(&t));
    let up = t.game.ship.normalize();
    let back = t.chunks.grid.chunk_point(t.pos, 10.0, 16.5, 20.0) - t.game.ship;
    t.game.ship_velocity = (back - up * back.dot(up)).normalize() * 20.0;
    t.run(0.2);
    assert!(ship_cells(&t)[0] < 21.5, "{:.2?}", ship_cells(&t));
}

/// Nobody is put inside rock: with blocks all around but one gap, the way out
/// is the gap; with none, the pilot stays aboard and is told why.
#[test]
fn leaving_the_ship_finds_the_gap_or_says_why_not() {
    let pit = |open: bool| move |x: usize, y: usize, z: usize| {
        let bay = (14..18).contains(&x) && (14..18).contains(&y);
        let gap = open && y == 16 && (18..23).contains(&x) && z < 14;
        if z < 12 || !bay && !gap && z < 30 { Voxel::BASALT } else { Voxel::AIR }
    };
    let mut t = flown(pit(true), [16.0, 16.0, 13.3], [0.0; 3]);
    t.game.ship_resting = true;
    assert!(t.game.interact_on(Some(&t.chunks)));
    let f = t.feet();
    let body = |h: f64| t.chunks.voxel_at(t.game.astronaut + t.game.astronaut.normalize() * h, &t.game.generator, t.game.planet.radius_m);
    assert!(!body(0.4).is_solid() && !body(-0.6).is_solid(), "{f:.2?}");
    // Bricked in up to the sides of the hull.
    let sealed = |x: usize, y: usize, z: usize| if z < 12 || !((15..17).contains(&x) && (15..17).contains(&y)) { Voxel::BASALT } else { Voxel::AIR };
    let mut t = flown(sealed, [16.0, 16.0, 13.3], [0.0; 3]);
    t.game.ship_resting = true;
    assert!(!t.game.interact_on(Some(&t.chunks)));
    assert_eq!(t.game.mode, Mode::Ship);
    assert!(t.game.chat.log.last().unwrap().contains("onde pisar"), "{:?}", t.game.chat.log.last());
}

/// In flight F explains itself instead of doing nothing.
#[test]
fn leaving_in_flight_is_refused_with_the_reason() {
    let mut t = flown(|_, _, z| if z < 12 { Voxel::BASALT } else { Voxel::AIR }, [16.0, 16.5, 20.0], [0.0; 3]);
    t.game.ship = t.game.ship.normalize() * (t.game.ship.length() + 300.0);
    assert!(!t.game.interact_on(Some(&t.chunks)));
    assert!(t.game.exit_refusal().unwrap().contains("m do chão"));
}

#[test]
fn a_short_step_tells_why_and_a_full_one_says_nothing() {
    let mut t = Track::new(pool(1, 4), [16.0, 16.5, 11.3]);
    t.game.inventory.creative = false;
    t.game.swimming = false;
    t.game.hunger = 80.0;
    assert_eq!(t.game.slowed(), None);
    t.game.progress.crash = 5.0;
    assert!(t.game.slowed().unwrap().contains("estimulante"));
    // The strongest cause speaks alone.
    t.game.chill = 7.0;
    let why = t.game.slowed().unwrap();
    assert!(why.contains("frio") && why.contains("50%"), "{why}");
    (t.game.chill, t.game.progress.crash) = (0.0, 0.0);
    t.game.hunger = 3.0;
    assert_eq!(t.game.slowed(), None, "walking is not slower when hungry");
    t.game.input.sprint = true;
    assert!(t.game.slowed().unwrap().contains("coma"));
}

/// A call from the other side of a wall comes lower and duller; with a gap in
/// the way it does not.
#[test]
fn a_wall_dulls_what_is_behind_it_and_a_gap_does_not() {
    let hear = |gap: bool| {
        let paint = move |x: usize, y: usize, z: usize| {
            let wall = (19..22).contains(&x) && !(gap && (15..18).contains(&y) && z < 16);
            if z < 12 || wall { Voxel::BASALT } else { Voxel::AIR }
        };
        let mut t = Track::new(paint, [16.0, 16.5, 12.0]);
        let at = t.chunks.grid.chunk_point(t.pos, 25.0, 16.5, 12.9);
        let clear = t.game.sound_at(crate::audio::mix::steps(crate::audio::mix::Surface::Stone), 1.0, at, 30.0).unwrap();
        t.game.sounds = vec![clear];
        let heard = t.game.heard(&t.chunks);
        let (crate::audio::Sfx::AnyAt(_, was, ..), crate::audio::Sfx::AnyAt(_, now, _, dull, _)) = (clear, heard[0]) else { panic!() };
        (now / was, dull)
    };
    assert_eq!(hear(true), (1.0, false));
    let (left, dull) = hear(false);
    assert!(dull && (0.3..0.7).contains(&left), "{left}");
}

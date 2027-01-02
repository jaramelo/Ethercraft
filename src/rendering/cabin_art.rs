//! What is seen in space: the cabin of the SSTO from inside, the derelict and
//! the station inside and out, pirates, bolts, rocks and the world ahead
//! during a pulse. Room coordinates: x to the side, y up from the floor, z ahead.
use super::scene::{local, Mesh};
use crate::{
    craft::Place,
    game::{space::Aim, Game, Mode},
    ship_modules as modules,
};
use glam::{DVec3, Vec3};

type Axes = (DVec3, DVec3, DVec3);
type Rgb = [f32; 3];

const WALL: Rgb = [0.62, 0.66, 0.70];
const DARK: Rgb = [0.15, 0.17, 0.21];
const STEEL: Rgb = [0.38, 0.42, 0.48];
const AMBER: Rgb = [1.0, 0.66, 0.20];
const CYAN: Rgb = [0.25, 0.85, 0.98];
const RED: Rgb = [1.0, 0.22, 0.16];
const GREEN: Rgb = [0.35, 0.95, 0.50];
const CLOTH: Rgb = [0.30, 0.42, 0.62];

struct Art<'a> {
    mesh: &'a mut Mesh,
    at: DVec3,
    axes: Axes,
    origin: DVec3,
    basis: Axes,
    /// Light the surfaces give back where the sun does not reach.
    glow: f32,
}

impl Art<'_> {
    fn lit(&mut self, c: [f32; 3], size: [f32; 3], color: Rgb, glow: f32) {
        let (at, axes, origin, basis) = (self.at, self.axes, self.origin, self.basis);
        self.mesh.creature_block(Vec3::from_array(c), Vec3::from_array(size), color, 0.0, glow, |p| {
            local(at + axes.0 * f64::from(p.x) + axes.1 * f64::from(p.y) + axes.2 * f64::from(p.z), origin, basis)
        });
    }
    fn block(&mut self, c: [f32; 3], size: [f32; 3], color: Rgb) {
        self.lit(c, size, color, self.glow);
    }
    fn lamp(&mut self, c: [f32; 3], size: [f32; 3], color: Rgb) {
        self.lit(c, size, color, 1.0);
    }
    /// A tank standing on its end, as boxes.
    fn drum(&mut self, [x, y, z]: [f32; 3], wide: f32, high: f32, color: Rgb) {
        self.block([x, y, z], [wide, high, wide * 0.7], color);
        self.block([x, y, z], [wide * 0.7, high, wide], color);
    }
}

pub(super) fn add(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: Axes) {
    if game.mode == Mode::Foot {
        return;
    }
    let mut art = Art { mesh, at: DVec3::ZERO, axes: basis, origin, basis, glow: 0.3 };
    let inside = game.mode == Mode::Ship && game.first_person && !game.orbit_view;
    if inside && game.cabin.place == Place::Ssto {
        (art.at, art.axes) = game.room_frame();
        cabin(&mut art, game);
    }
    for (place, spot) in [(Place::Derelict, game.derelict()), (Place::Station, game.station())] {
        let Some((at, axes)) = spot.filter(|s| s.0.distance(origin) < 12_000.0) else { continue };
        (art.at, art.axes) = (at, axes);
        match (place, inside && game.cabin.standing && game.cabin.place == place) {
            (Place::Derelict, true) => derelict_inside(&mut art, game),
            (Place::Derelict, false) => derelict_outside(&mut art, game.environment.time_s),
            (_, true) => station_inside(&mut art, game.environment.time_s),
            (_, false) => station_outside(&mut art, game.environment.time_s),
        }
    }
    art.glow = 0.16;
    for rock in game.rocks() {
        use crate::core::seed::{mix64, unit_float};
        let roll = |salt: u64| unit_float(mix64(rock.seed ^ salt));
        let axis = DVec3::new(roll(4) - 0.5, roll(5) - 0.5, roll(6) - 0.5).normalize_or(DVec3::X);
        let turn = glam::DQuat::from_axis_angle(axis, game.environment.time_s * (0.03 + roll(7) * 0.12));
        (art.at, art.axes) = (rock.at, (turn * DVec3::X, turn * DVec3::Y, turn * DVec3::Z));
        let (s, g) = (rock.size as f32, 0.24 + roll(9) as f32 * 0.22);
        let color = [g, g * 0.93, g * 0.84];
        art.block([0.0; 3], [s, s * 0.8, s * 0.9], color);
        art.block([0.4 * s, 0.2 * s, -0.2 * s], [0.6 * s, 0.7 * s, 0.6 * s], color.map(|c| c * 0.9));
        art.block([-0.35 * s, -0.2 * s, 0.3 * s], [0.6 * s, 0.5 * s, 0.7 * s], color.map(|c| c * 1.12));
    }
    for p in &game.space.pirates {
        let nose = (game.ship - p.at).normalize_or(DVec3::X);
        let up = p.at.normalize_or(DVec3::Y);
        let side = up.cross(nose).normalize_or(DVec3::X);
        (art.at, art.axes) = (p.at, (side, nose.cross(side), nose));
        pirate(&mut art);
    }
    for b in &game.space.bolts {
        let nose = b.vel.normalize_or(DVec3::X);
        let side = nose.any_orthonormal_vector();
        (art.at, art.axes) = (b.at, (side, nose.cross(side), nose));
        art.lamp([0.0; 3], [0.14, 0.14, 5.0], if b.ours { [0.45, 0.95, 1.0] } else { [1.0, 0.35, 0.2] });
    }
    if let Some(drive) = game.space.drive.filter(|d| d.way() > 0.0) {
        ahead(&mut art, game, drive.to, drive.way());
    }
}

/// The world the pulse goes to, growing in the windscreen.
fn ahead(art: &mut Art, game: &Game, to: Aim, way: f64) {
    let Some(d) = game.aim_direction(to) else { return };
    let eye = if game.mode == Mode::Ship { game.cabin_view().0 } else { game.eye_position() };
    const FAR: f64 = 9_000.0;
    let radius = FAR * (0.004 + 0.75 * way.powi(4));
    let (a, b) = (d.any_orthonormal_vector(), d.cross(d.any_orthonormal_vector()));
    let color = match to {
        Aim::Star(_) => [1.0, 0.92, 0.72],
        Aim::Body(i) => match game.navigation.planets().get(i) {
            Some(p) => super::sky_profile::SkyProfile::for_planet(p).horizon,
            None => return,
        },
    };
    let star = matches!(to, Aim::Star(_));
    let center = eye + d * (FAR + radius);
    const LAT: usize = 18;
    const LON: usize = 36;
    let point = |i: usize, j: usize| {
        let (sin, cos) = (i as f64 / LAT as f64 * std::f64::consts::PI).sin_cos();
        let (s, c) = (j as f64 / LON as f64 * std::f64::consts::TAU).sin_cos();
        a * (sin * c) + b * (sin * s) + d * cos
    };
    let sun = game.environment.sun_direction();
    for i in 0..LAT {
        for j in 0..LON {
            let q = [point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)];
            let day = if star { 1.0 } else { (q[0].dot(sun) * 0.8 + 0.45).clamp(0.12, 1.0) as f32 };
            // Bands of cloud and land, enough to see it turn into a place.
            let band = if star { 1.0 } else { 0.82 + 0.18 * ((q[0].y * 9.0 + (q[0].x * 7.0).sin()).sin() as f32) };
            let start = art.mesh.vertices.len() as u32;
            for p in q {
                art.mesh.vertices.push(super::scene::Vertex {
                    position: local(center + p * radius, art.origin, art.basis).to_array(),
                    color: color.map(|c| c * day * band),
                    uv_pat: [0.0, 0.0, 0.0, 1.0],
                });
            }
            art.mesh.indices.extend([start, start + 1, start + 2, start, start + 2, start + 3]);
        }
    }
}

fn cabin(art: &mut Art, game: &Game) {
    let craft = &game.ship_systems.craft;
    let has = |m: u8| game.ship_module(m);
    art.glow = 0.32;
    // Floor, roof and stern.
    art.block([0.0, -0.06, 0.0], [4.4, 0.12, 8.0], STEEL);
    art.block([0.0, 0.01, -1.1], [1.3, 0.02, 5.0], DARK);
    for z in 0..7 {
        art.block([0.0, 0.025, -3.3 + z as f32 * 0.7], [1.2, 0.01, 0.05], STEEL);
    }
    art.block([0.0, 2.41, -0.6], [4.4, 0.12, 6.8], WALL);
    art.block([0.0, 1.17, -4.06], [4.4, 2.35, 0.12], WALL);
    for x in [-0.8, 0.8] {
        art.lamp([x, 2.33, -1.2], [0.14, 0.04, 4.6], [0.92, 0.96, 1.0]);
    }
    // Sides: solid below and above, a long window in the hold and one by the seat.
    for s in [-1.0_f32, 1.0] {
        let x = s * 2.26;
        art.block([x, 0.5, 0.0], [0.12, 1.0, 8.0], WALL);
        art.block([x, 2.1, 0.0], [0.12, 0.5, 8.0], WALL);
        for (z, long) in [(-3.2, 1.6), (1.35, 0.9), (3.85, 0.3), (-0.55, 0.16)] {
            art.block([x, 1.42, z], [0.12, 0.90, long], WALL);
        }
        art.block([s * 2.19, 1.0, 0.0], [0.05, 0.06, 7.9], AMBER.map(|c| c * 0.7));
        // Bulkhead behind the seat.
        art.block([s * 1.55, 1.17, 1.45], [1.3, 2.35, 0.12], WALL);
        art.block([s * 0.93, 1.17, 1.45], [0.06, 2.35, 0.18], AMBER.map(|c| c * 0.7));
        // Frame of the windscreen.
        art.block([s * 2.1, 1.5, 3.95], [0.22, 1.7, 0.16], DARK);
        art.block([s * 0.95, 1.5, 3.95], [0.07, 1.7, 0.10], DARK);
    }
    art.block([0.0, 2.28, 3.4], [4.4, 0.24, 1.3], DARK);
    art.block([0.0, 0.34, 3.95], [4.4, 0.68, 0.12], DARK);
    // Dashboard: three screens, levers and the two levels that matter.
    art.block([0.0, 0.40, 3.68], [4.3, 0.66, 0.56], DARK);
    for (x, color) in [(-1.25, CYAN), (0.0, CYAN), (1.25, GREEN)] {
        art.block([x, 0.80, 3.66], [1.0, 0.16, 0.34], STEEL);
        art.lamp([x, 0.885, 3.63], [0.86, 0.012, 0.24], color.map(|c| c * 0.30));
        for line in 0..3 {
            art.lamp([x - 0.08 * line as f32, 0.896, 3.55 + line as f32 * 0.07], [0.6 - line as f32 * 0.13, 0.008, 0.02], color);
        }
    }
    for (x, level, color) in [(-0.66, craft.fuel, AMBER), (0.66, craft.hull, if craft.hull < 30.0 { RED } else { GREEN })] {
        art.block([x, 0.88, 3.62], [0.12, 0.02, 0.30], DARK);
        let long = 0.28 * (level as f32 / 100.0).max(0.02);
        art.lamp([x, 0.895, 3.48 + long * 0.5], [0.07, 0.015, long], color);
    }
    art.block([-0.38, 0.86, 3.25], [0.06, 0.24, 0.06], STEEL);
    art.block([-0.38, 1.0, 3.25], [0.11, 0.07, 0.11], RED);
    // The seat.
    art.block([0.0, 0.42, 2.42], [0.66, 0.14, 0.64], CLOTH);
    art.block([0.0, 0.20, 2.42], [0.22, 0.40, 0.26], STEEL);
    art.block([0.0, 0.88, 2.10], [0.64, 0.86, 0.12], CLOTH);
    if !game.piloting() {
        art.block([0.0, 1.42, 2.10], [0.36, 0.24, 0.12], CLOTH);
    }
    // Bunk, hold, console and hatch.
    art.block([1.70, 0.32, 0.2], [1.0, 0.64, 2.0], STEEL);
    art.block([1.70, 0.70, 0.2], [0.94, 0.14, 1.94], WALL);
    art.block([1.70, 0.79, -0.1], [0.94, 0.06, 1.3], CLOTH);
    art.block([1.70, 0.82, 0.95], [0.60, 0.10, 0.34], [0.86, 0.88, 0.90]);
    for (i, z) in [-1.6_f32, -0.6, 0.4].into_iter().enumerate() {
        let tall = if i == 1 { 1.0 } else { 0.72 };
        art.block([-1.65, tall * 0.5, z], [1.05, tall, 0.92], if i == 1 { [0.66, 0.46, 0.18] } else { DARK });
        art.block([-1.11, tall * 0.6, z], [0.03, 0.10, 0.6], AMBER);
    }
    if has(modules::HOLD) {
        art.block([-1.7, 1.55, -0.6], [0.9, 0.5, 2.6], [0.66, 0.46, 0.18]);
        art.block([-1.24, 1.55, -0.6], [0.03, 0.08, 2.4], DARK);
    }
    art.block([1.82, 0.6, -2.3], [0.72, 1.2, 1.5], DARK);
    art.lamp([1.44, 0.95, -2.3], [0.03, 0.42, 1.1], CYAN.map(|c| c * 0.28));
    for (i, v) in [craft.hull, craft.engine, craft.fuel].into_iter().enumerate() {
        let long = (v as f32 / 100.0).max(0.02);
        let color = if v < 30.0 { RED } else { [GREEN, CYAN, AMBER][i] };
        art.lamp([1.42, 1.07 - i as f32 * 0.12, -2.8 + long * 0.5], [0.02, 0.07, long], color);
    }
    if has(modules::AIRLOCK) {
        for z in [-3.3, -3.65] {
            art.drum([1.85, 0.75, z], 0.34, 1.5, [0.86, 0.90, 0.94]);
            art.lamp([1.85, 1.54, z], [0.12, 0.08, 0.12], CYAN);
        }
    }
    if has(modules::SHELTER) {
        art.block([-1.85, 0.6, -3.1], [0.6, 1.2, 0.6], STEEL);
        art.lamp([-1.85, 1.3, -3.1], [0.3, 0.2, 0.3], [0.55, 0.7, 1.0]);
    }
    if has(modules::LIDAR) {
        art.block([1.2, 2.18, 3.3], [0.5, 0.18, 0.3], STEEL);
        art.lamp([1.2, 2.16, 3.14], [0.34, 0.10, 0.02], RED);
    }
    if has(modules::THRUST) {
        for x in [-1.5, 1.5] {
            art.block([x, 2.15, -3.4], [0.5, 0.34, 1.1], STEEL);
            art.lamp([x, 2.15, -2.84], [0.3, 0.14, 0.02], AMBER);
        }
    }
    art.block([0.0, 1.05, -3.98], [1.25, 2.1, 0.08], DARK);
    art.block([0.0, 1.05, -3.93], [1.05, 1.9, 0.05], STEEL);
    art.lamp([0.0, 2.2, -3.95], [0.7, 0.08, 0.06], if game.altitude() < 5.0 { GREEN } else { RED });
    art.block([0.3, 1.05, -3.88], [0.10, 0.30, 0.06], AMBER);
}

fn shell(art: &mut Art, half: [f32; 2], high: f32, wall: Rgb, floor: Rgb) {
    let [x, z] = half;
    art.block([0.0, -0.06, 0.0], [x * 2.0, 0.12, z * 2.0], floor);
    art.block([0.0, high + 0.06, 0.0], [x * 2.0, 0.12, z * 2.0], wall);
    for s in [-1.0_f32, 1.0] {
        art.block([s * (x + 0.06), high * 0.5, 0.0], [0.12, high, z * 2.0], wall);
        art.block([0.0, high * 0.5, s * (z + 0.06)], [x * 2.0, high, 0.12], wall);
    }
}

fn airlock(art: &mut Art, z: f32) {
    art.block([0.0, 1.05, z], [1.4, 2.1, 0.10], DARK);
    art.block([0.0, 1.05, z + 0.06], [1.15, 1.9, 0.06], STEEL);
    art.lamp([0.0, 2.25, z + 0.05], [0.8, 0.08, 0.06], GREEN);
}

fn derelict_inside(art: &mut Art, game: &Game) {
    let t = game.environment.time_s;
    art.glow = 0.10;
    shell(art, [3.0, 11.0], 2.6, [0.17, 0.165, 0.16], [0.11, 0.105, 0.10]);
    airlock(art, -10.95);
    let flicker = if (t * 7.3).sin() + (t * 17.1).sin() > 0.4 { 0.8 } else { 0.12 };
    for (i, z) in [-7.5_f32, 0.0, 7.0].into_iter().enumerate() {
        art.lit([0.0, 2.52, z], [1.6, 0.05, 0.2], [0.9, 0.5, 0.3], if i == 1 { flicker } else { 0.55 });
        art.lamp([2.9, 0.25, z], [0.05, 0.08, 0.5], RED);
        art.lamp([-2.9, 0.25, z], [0.05, 0.08, 0.5], RED);
    }
    for z in [4.0_f32, -4.0] {
        for s in [-1.0_f32, 1.0] {
            art.block([s * 2.0, 1.3, z], [2.0, 2.6, 0.2], [0.14, 0.135, 0.13]);
        }
        art.block([0.0, 2.35, z], [2.0, 0.5, 0.2], [0.14, 0.135, 0.13]);
    }
    for (i, (x, z)) in [(-2.3_f32, 7.5_f32), (2.3, 0.5), (-2.3, -6.5)].into_iter().enumerate() {
        let empty = game.looted(i as u8);
        art.block([x, 0.5, z], [1.2, 1.0, 1.8], [0.42, 0.32, 0.16]);
        if empty {
            art.block([x, 1.02, z], [1.0, 0.04, 1.6], [0.04, 0.04, 0.05]);
        } else {
            art.block([x, 1.05, z], [1.24, 0.10, 1.84], STEEL);
        }
        art.lamp([x - 0.61 * x.signum(), 0.7, z], [0.03, 0.10, 0.4], if empty { RED } else { GREEN });
    }
    art.block([0.9, 0.35, -1.6], [0.9, 0.7, 0.9], STEEL);
    art.block([1.3, 0.12, -2.4], [0.5, 0.2, 0.4], DARK);
    art.block([0.0, 0.55, 10.4], [3.2, 1.1, 1.0], DARK);
    art.lamp([0.0, 1.35, 10.6], [1.2, 0.6, 0.05], CYAN.map(|c| c * 0.4));
    for line in 0..4 {
        art.lamp([-0.1 * line as f32, 1.52 - line as f32 * 0.11, 10.56], [0.9 - line as f32 * 0.16, 0.03, 0.02], CYAN);
    }
    for (x, z, long) in [(-1.2_f32, 2.0_f32, 1.1_f32), (1.5, 6.0, 0.8), (-0.4, -5.3, 1.3)] {
        art.block([x, 2.2 - long * 0.5 + 0.35, z], [0.05, long, 0.05], DARK);
    }
}

fn derelict_outside(art: &mut Art, t: f64) {
    const HULK: Rgb = [0.34, 0.35, 0.37];
    art.glow = 0.14;
    art.block([0.0, 0.0, 0.0], [11.0, 9.0, 34.0], HULK);
    art.block([0.0, 5.2, -4.0], [6.0, 2.4, 16.0], STEEL);
    for i in 0..6 {
        art.block([0.0, 0.0, -14.0 + i as f32 * 5.4], [11.5, 9.5, 0.7], DARK);
    }
    // The bow was torn off: it drifts a little ahead, askew.
    for (x, y, z, s) in [(-3.5_f32, 2.0_f32, 18.5_f32, 3.2_f32), (3.0, -1.5, 19.0, 4.0), (1.0, 3.0, 20.0, 2.0), (-2.0, -3.0, 20.5, 1.6)] {
        art.block([x, y, z], [s, s * 0.5, s * 1.2], DARK);
    }
    art.block([5.0, 4.0, 31.0], [9.0, 7.0, 12.0], HULK);
    art.block([5.6, 4.6, 38.0], [6.0, 4.5, 4.0], STEEL);
    art.block([0.0, 0.0, -21.0], [8.0, 7.0, 9.0], STEEL);
    for (x, y) in [(-3.0, 0.0), (3.0, 0.0)] {
        art.block([x, y, -27.0], [3.4, 3.4, 4.0], DARK);
    }
    art.block([-14.0, 1.0, -6.0], [17.0, 0.3, 7.0], [0.10, 0.14, 0.26]);
    art.block([12.0, 1.5, -6.0], [12.0, 0.3, 7.0], [0.10, 0.14, 0.26]);
    let blink = if (t * 0.9).fract() < 0.12 { 1.0 } else { 0.1 };
    art.lit([0.0, 6.8, -10.0], [0.8, 0.8, 0.8], RED, blink);
    for i in 0..5 {
        art.lit([5.56, 1.0, -9.0 + i as f32 * 3.6], [0.06, 0.7, 1.1], [0.5, 0.42, 0.3], if i == 2 { 0.9 } else { 0.05 });
    }
}

fn station_inside(art: &mut Art, t: f64) {
    art.glow = 0.34;
    shell(art, [8.0, 8.0], 4.0, [0.56, 0.60, 0.66], STEEL);
    airlock(art, -7.95);
    for x in [-4.0_f32, 0.0, 4.0] {
        art.lamp([x, 3.94, 0.0], [0.5, 0.05, 11.0], [0.95, 0.97, 1.0]);
    }
    for s in [-1.0_f32, 1.0] {
        art.block([s * 7.9, 1.1, 0.0], [0.08, 0.14, 16.0], AMBER);
        for z in [-5.5_f32, 5.5] {
            art.lamp([s * 7.9, 2.3, z], [0.05, 1.3, 2.6], [0.05, 0.10, 0.20]);
            art.block([s * 7.86, 2.3, z], [0.06, 1.4, 0.12], DARK);
        }
        art.drum([s * 3.4, 0.5, -3.4], 0.8, 1.0, [0.26, 0.40, 0.22]);
        for (i, h) in [0.5_f32, 0.9, 0.7].into_iter().enumerate() {
            let a = i as f32 * 2.1;
            art.block([s * 3.4 + a.cos() * 0.2, 1.0 + h * 0.5, -3.4 + a.sin() * 0.2], [0.22, h, 0.22], [0.25, 0.62, 0.28]);
        }
    }
    // Counter, goods behind it and the robot that keeps it.
    art.block([0.0, 0.55, 5.6], [6.4, 1.1, 1.0], DARK);
    art.block([0.0, 1.13, 5.6], [6.6, 0.08, 1.2], [0.60, 0.44, 0.26]);
    art.lamp([0.0, 3.2, 7.9], [4.6, 0.6, 0.06], AMBER.map(|c| c * 0.8));
    for i in 0..8 {
        let x = -3.15 + i as f32 * 0.9;
        art.block([x, 1.9, 7.7], [0.66, 0.5 + (i % 3) as f32 * 0.16, 0.4], [CLOTH, [0.66, 0.46, 0.18], STEEL, [0.60, 0.26, 0.22]][i % 4]);
    }
    art.block([0.0, 1.55, 7.7], [7.2, 0.08, 0.5], STEEL);
    let nod = (t * 1.3).sin() as f32 * 0.04;
    art.block([0.0, 1.35, 6.7], [0.6, 0.8, 0.4], [0.86, 0.88, 0.90]);
    art.block([0.0, 1.98 + nod, 6.7], [0.44, 0.38, 0.38], [0.86, 0.88, 0.90]);
    art.lamp([0.0, 2.0 + nod, 6.5], [0.32, 0.10, 0.03], CYAN);
    // Repair dock and the robot with the gossip.
    art.block([-6.6, 0.5, 0.0], [1.6, 1.0, 4.8], DARK);
    art.block([-7.4, 2.2, 0.0], [0.4, 2.2, 4.6], STEEL);
    for z in [-1.6_f32, 0.0, 1.6] {
        art.block([-6.9, 2.6, z], [1.1, 0.16, 0.16], AMBER);
        art.block([-6.4, 2.1, z], [0.14, 0.9, 0.14], STEEL);
    }
    art.lamp([-6.6, 1.03, 0.0], [1.0, 0.03, 3.6], AMBER.map(|c| c * 0.5));
    let float = (t * 2.0).sin() as f32 * 0.06;
    art.block([5.6, 1.15 + float, 1.0], [0.7, 0.7, 0.7], [0.66, 0.46, 0.18]);
    art.lamp([5.22, 1.22 + float, 1.0], [0.04, 0.16, 0.44], GREEN);
    art.block([5.6, 1.65 + float, 1.0], [0.06, 0.4, 0.06], STEEL);
    art.lamp([5.6, 1.88 + float, 1.0], [0.12, 0.12, 0.12], RED);
}

fn station_outside(art: &mut Art, t: f64) {
    const HULL: Rgb = [0.72, 0.75, 0.80];
    art.glow = 0.22;
    art.drum([0.0, 0.0, 0.0], 18.0, 46.0, HULL);
    art.drum([0.0, 26.0, 0.0], 10.0, 8.0, STEEL);
    art.drum([0.0, -26.0, 0.0], 12.0, 8.0, STEEL);
    art.block([0.0, 38.0, 0.0], [0.7, 18.0, 0.7], STEEL);
    // The ring turns about the axis.
    let turn = t * 0.06;
    let base = art.axes;
    for i in 0..16 {
        let (sin, cos) = (turn + f64::from(i) / 16.0 * std::f64::consts::TAU).sin_cos();
        art.axes = (base.0 * cos + base.2 * sin, base.1, base.2 * cos - base.0 * sin);
        art.block([44.0, 0.0, 0.0], [7.0, 6.0, 18.2], if i % 2 == 0 { HULL } else { [0.60, 0.64, 0.70] });
        art.lit([47.6, 0.0, 0.0], [0.1, 1.2, 14.0], [1.0, 0.86, 0.55], 1.0);
        if i % 4 == 0 {
            art.block([25.0, 0.0, 0.0], [34.0, 2.2, 2.2], STEEL);
        }
    }
    art.axes = base;
    for s in [-1.0_f32, 1.0] {
        art.block([s * 24.0, 24.0, 0.0], [30.0, 0.4, 12.0], [0.10, 0.16, 0.34]);
        art.block([s * 24.0, 24.3, 0.0], [30.0, 0.2, 0.5], STEEL);
    }
    // The dock, with its guiding lights.
    art.block([0.0, -12.0, -16.0], [14.0, 3.0, 18.0], STEEL);
    for i in 0..5 {
        let on = (t * 2.0) as i64 % 5 == i;
        for x in [-6.0_f32, 6.0] {
            art.lit([x, -10.2, -24.0 + i as f32 * 3.6], [0.7, 0.5, 0.7], GREEN, if on { 1.0 } else { 0.2 });
        }
    }
    art.lit([0.0, 47.5, 0.0], [1.2, 1.2, 1.2], RED, if (t * 0.8).fract() < 0.2 { 1.0 } else { 0.15 });
}

fn pirate(art: &mut Art) {
    const SKIN: Rgb = [0.34, 0.12, 0.12];
    art.glow = 0.25;
    art.block([0.0, 0.0, 0.0], [2.6, 1.6, 9.0], SKIN);
    art.block([0.0, 0.1, 5.4], [1.5, 1.0, 2.6], DARK);
    art.lamp([0.0, 0.75, 2.6], [1.1, 0.35, 1.6], [0.9, 0.5, 0.2]);
    for s in [-1.0_f32, 1.0] {
        art.block([s * 3.4, 0.0, -1.6], [4.6, 0.3, 3.6], DARK);
        art.block([s * 5.6, 0.0, 0.4], [0.5, 0.5, 6.4], STEEL);
        art.block([s * 2.0, 1.3, -3.4], [0.25, 2.0, 2.0], SKIN);
        art.lamp([s * 1.2, 0.0, -4.7], [0.9, 0.9, 0.4], [1.0, 0.45, 0.15]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cabin_hides_nothing_of_the_windscreen_and_shows_each_module() {
        let mut g = crate::game::tests_ship();
        let build = |g: &Game| {
            let mut mesh = Mesh::default();
            add(&mut mesh, g, g.ship, (DVec3::X, DVec3::Y, DVec3::Z));
            assert!(mesh.vertices.iter().all(|v| v.position.iter().all(|p| p.is_finite())));
            mesh.vertices.len()
        };
        g.ship_systems.refit = 0;
        let bare = build(&g);
        for m in modules::SSTO_FIRST..modules::MODULES.len() as u8 {
            g.ship_systems.refit = 1 << m;
            assert!(build(&g) > bare, "{} shows aboard", modules::MODULES[usize::from(m)].name);
        }
        // From the eye straight ahead no block stands in the way.
        let (eye, (_, _, nose)) = g.cabin_view();
        let mut mesh = Mesh::default();
        let (at, axes) = g.room_frame();
        cabin(&mut Art { mesh: &mut mesh, at, axes, origin: eye, basis: axes, glow: 0.0 }, &g);
        for quad in mesh.vertices.chunks(4) {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for v in quad {
                (lo, hi) = (lo.min(v.position.into()), hi.max(v.position.into()));
            }
            assert!(!(hi.z > 0.1 && lo.x < 0.05 && hi.x > -0.05 && lo.y < 0.05 && hi.y > -0.05), "{lo} {hi} {nose}");
        }
    }
}

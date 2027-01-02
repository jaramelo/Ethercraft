//! Tools and weapons in the hand, for the first person, the astronaut seen
//! from outside and the friends. Item space: the fist is the origin, y up the
//! handle, z to where it strikes or shoots.
use super::scene::{local, voxel_color, Mesh};
use crate::{game::{hands::tint, Game}, handling::{self, Does, Make}, tools::material_color};
use glam::{DVec3, Mat3, Vec3};

const METAL: [f32; 3] = [0.38, 0.40, 0.44];
const DARK: [f32; 3] = [0.13, 0.14, 0.16];
const WOOD: [f32; 3] = [0.42, 0.30, 0.18];
const GRIP: [f32; 3] = [0.24, 0.17, 0.11];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Fixed,
    /// Goes back with the kick.
    Slide,
    /// Comes out while reloading.
    Mag,
    /// Turns around z while it works.
    Spin,
    /// The bolt: seen only when loaded, pulled with the string.
    Load,
}

struct Piece {
    at: Vec3,
    size: Vec3,
    color: [f32; 3],
    glow: f32,
    part: Part,
}

/// What moves in the thing held, all 0..=1 but `turn` (radians).
#[derive(Clone, Copy, Default)]
pub struct Motion {
    pub kick: f32,
    pub reload: f32,
    pub pull: f32,
    pub turn: f32,
    pub loaded: bool,
}

fn scaled(c: [f32; 3], k: f32) -> [f32; 3] {
    c.map(|v| (v * k).min(1.0))
}

fn model(id: u16) -> Vec<Piece> {
    use Part::*;
    let make = handling::make(id);
    let mut out = Vec::new();
    let mut add = |at: [f32; 3], size: [f32; 3], color: [f32; 3], glow: f32, part: Part| {
        out.push(Piece { at: Vec3::from_array(at), size: Vec3::from_array(size), color, glow, part });
    };
    let own = if crate::tools::tool(id).is_some() && !crate::compendium::in_range(id) { material_color(id) } else { voxel_color(id) };
    let (bright, deep) = (scaled(own, 1.3), scaled(own, 0.6));
    let light = tint(id);
    let handle = |add: &mut dyn FnMut([f32; 3], [f32; 3], [f32; 3], f32, Part), top: f32| {
        add([0.0, (top - 0.10) * 0.5, 0.0], [0.03, top + 0.10, 0.03], WOOD, 0.0, Fixed);
        for y in [-0.05, 0.0, 0.05] {
            add([0.0, y, 0.0], [0.036, 0.018, 0.036], GRIP, 0.0, Fixed);
        }
        add([0.0, -0.11, 0.0], [0.045, 0.03, 0.045], [0.55, 0.45, 0.30], 0.0, Fixed);
    };
    match make {
        Make::Item => add([0.0, 0.04, 0.03], [0.14; 3], own, 0.0, Fixed),
        Make::Pick => {
            handle(&mut add, 0.20);
            add([0.0, 0.20, 0.0], [0.05, 0.05, 0.24], own, 0.0, Fixed);
            for s in [-1.0, 1.0] {
                add([0.0, 0.17, s * 0.15], [0.045, 0.045, 0.09], bright, 0.0, Fixed);
                add([0.0, 0.14, s * 0.20], [0.03, 0.04, 0.04], bright, 0.0, Fixed);
            }
        }
        Make::Axe => {
            handle(&mut add, 0.22);
            add([0.0, 0.19, 0.06], [0.05, 0.12, 0.13], own, 0.0, Fixed);
            add([0.0, 0.19, 0.14], [0.03, 0.19, 0.04], bright, 0.0, Fixed);
            add([0.0, 0.19, -0.03], [0.055, 0.07, 0.05], deep, 0.0, Fixed);
        }
        Make::Shovel => {
            handle(&mut add, 0.18);
            add([0.0, 0.18, 0.0], [0.05, 0.06, 0.05], GRIP, 0.0, Fixed);
            add([0.0, 0.27, 0.01], [0.13, 0.15, 0.025], own, 0.0, Fixed);
            add([0.0, 0.36, 0.015], [0.08, 0.05, 0.02], bright, 0.0, Fixed);
        }
        Make::Mattock | Make::Maul => {
            handle(&mut add, 0.24);
            let big = if make == Make::Maul { 1.25 } else { 1.0 };
            add([0.0, 0.25, 0.0], [0.11 * big, 0.11 * big, 0.20 * big], own, 0.0, Fixed);
            for s in [-1.0, 1.0] {
                add([0.0, 0.25, s * 0.12 * big], [0.13 * big, 0.13 * big, 0.04], METAL, 0.0, Fixed);
            }
            if crate::compendium::in_range(id) {
                add([0.0, 0.25, 0.0], [0.12 * big, 0.03, 0.10], [1.0, 0.62, 0.2], 0.6, Fixed);
            }
        }
        Make::Drill => {
            add([0.0, -0.02, 0.0], [0.04, 0.12, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.07, 0.0], [0.10, 0.10, 0.22], own, 0.0, Fixed);
            add([0.0, 0.07, -0.13], [0.08, 0.08, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.125, 0.0], [0.03, 0.02, 0.14], bright, 0.0, Fixed);
            add([0.0, 0.07, 0.13], [0.06, 0.06, 0.05], METAL, 0.0, Fixed);
            let hot = handling::melts(id, 10);
            for (i, w) in [0.060, 0.050, 0.040, 0.030, 0.018].into_iter().enumerate() {
                let (c, g) = if hot { ([1.0, 0.42, 0.12], 0.8) } else { (if i % 2 == 0 { METAL } else { bright }, 0.0) };
                add([0.0, 0.07, 0.18 + i as f32 * 0.05], [w, w * 0.7, 0.05], c, g, Spin);
            }
        }
        Make::Saw => {
            add([0.0, -0.01, 0.0], [0.04, 0.12, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.06, -0.01], [0.10, 0.10, 0.18], own, 0.0, Fixed);
            add([0.0, 0.06, 0.27], [0.014, 0.09, 0.40], METAL, 0.0, Fixed);
            for i in 0..9 {
                let z = 0.10 + i as f32 * 0.045;
                add([0.0, 0.006, z], [0.02, 0.022, 0.02], bright, 0.0, Slide);
                add([0.0, 0.114, z + 0.02], [0.02, 0.022, 0.02], bright, 0.0, Slide);
            }
        }
        Make::Cutter => {
            add([0.0, -0.01, 0.0], [0.04, 0.13, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.07, 0.04], [0.08, 0.08, 0.20], own, 0.0, Fixed);
            add([0.0, 0.07, 0.17], [0.045, 0.045, 0.08], METAL, 0.0, Fixed);
            add([0.0, 0.07, 0.22], [0.02, 0.02, 0.04], [1.0, 0.35, 0.25], 0.95, Fixed);
        }
        Make::Sword | Make::Knife => {
            let long = if make == Make::Knife { 0.17 } else { 0.40 };
            let glow = match crate::compendium::melee(id) {
                Some((.., hit)) if hit.get(crate::compendium::K::Burn) > 0.0 => ([1.0, 0.42, 0.12], 0.85),
                Some(_) if make == Make::Sword && crate::tools::melee_damage(id) > 18.0 => ([0.55, 0.85, 1.0], 0.55),
                _ => (bright, 0.0),
            };
            add([0.0, 0.0, 0.0], [0.032, 0.14, 0.036], GRIP, 0.0, Fixed);
            add([0.0, -0.08, 0.0], [0.045, 0.03, 0.045], [0.55, 0.45, 0.30], 0.0, Fixed);
            add([0.0, 0.08, 0.0], [0.035, 0.03, if make == Make::Knife { 0.07 } else { 0.16 }], deep, 0.0, Fixed);
            add([0.0, 0.09 + long * 0.5, 0.0], [0.020, long, 0.055], own, 0.0, Fixed);
            add([0.0, 0.09 + long * 0.5, 0.032], [0.012, long, 0.014], glow.0, glow.1, Fixed);
            add([0.0, 0.11 + long, 0.006], [0.014, 0.05, 0.030], bright, 0.0, Fixed);
        }
        Make::Spear => {
            add([0.0, 0.0, 0.16], [0.026, 0.026, 0.90], WOOD, 0.0, Fixed);
            add([0.0, 0.0, 0.0], [0.034, 0.034, 0.12], GRIP, 0.0, Fixed);
            add([0.0, 0.0, 0.62], [0.07, 0.026, 0.12], own, 0.0, Fixed);
            add([0.0, 0.0, 0.71], [0.035, 0.022, 0.09], bright, 0.0, Fixed);
        }
        Make::Baton => {
            add([0.0, 0.0, 0.0], [0.04, 0.15, 0.04], DARK, 0.0, Fixed);
            add([0.0, 0.22, 0.0], [0.032, 0.30, 0.032], own, 0.0, Fixed);
            for y in [0.18, 0.26, 0.34] {
                add([0.0, y, 0.0], [0.045, 0.02, 0.045], [0.45, 0.75, 1.0], 0.9, Fixed);
            }
        }
        Make::Shield => {
            add([0.0, 0.14, 0.03], [0.30, 0.40, 0.03], own, 0.0, Fixed);
            add([0.0, 0.14, 0.05], [0.10, 0.12, 0.03], [0.82, 0.86, 0.90], 0.0, Fixed);
            for s in [-1.0, 1.0] {
                add([s * 0.15, 0.14, 0.035], [0.025, 0.42, 0.045], deep, 0.0, Fixed);
                add([0.0, 0.14 + s * 0.20, 0.035], [0.32, 0.025, 0.045], deep, 0.0, Fixed);
            }
        }
        Make::Pistol => {
            add([0.0, -0.02, -0.01], [0.034, 0.12, 0.05], DARK, 0.0, Fixed);
            add([0.0, -0.085, -0.01], [0.030, 0.025, 0.045], METAL, 0.0, Mag);
            add([0.0, 0.035, 0.06], [0.036, 0.03, 0.18], own, 0.0, Fixed);
            add([0.0, 0.062, 0.06], [0.042, 0.034, 0.21], METAL, 0.0, Slide);
            add([0.0, 0.060, 0.175], [0.018, 0.018, 0.03], DARK, 0.0, Fixed);
            add([0.0, 0.005, 0.055], [0.014, 0.04, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.085, 0.15], [0.008, 0.014, 0.012], bright, 0.3, Slide);
        }
        Make::Revolver => {
            add([0.0, -0.03, -0.02], [0.036, 0.13, 0.05], WOOD, 0.0, Fixed);
            add([0.0, 0.05, 0.04], [0.03, 0.06, 0.13], own, 0.0, Fixed);
            add([0.0, 0.05, 0.04], [0.064, 0.064, 0.075], METAL, 0.0, Spin);
            add([0.0, 0.062, 0.18], [0.026, 0.030, 0.20], METAL, 0.0, Fixed);
            add([0.0, 0.085, -0.035], [0.012, 0.03, 0.02], DARK, 0.0, Slide);
            add([0.0, 0.085, 0.27], [0.008, 0.016, 0.014], bright, 0.0, Fixed);
        }
        Make::Rifle | Make::Carbine | Make::Sniper => {
            let (stock, barrel) = match make {
                Make::Carbine => (DARK, 0.24),
                Make::Sniper => (deep, 0.52),
                _ => (WOOD, 0.40),
            };
            add([0.0, -0.03, -0.01], [0.034, 0.10, 0.045], stock, 0.0, Fixed);
            add([0.0, 0.015, -0.19], [0.042, 0.10, 0.22], stock, 0.0, Fixed);
            add([0.0, 0.045, 0.04], [0.048, 0.062, 0.26], own, 0.0, Fixed);
            add([0.0, 0.035, 0.24], [0.044, 0.044, 0.20], stock, 0.0, Fixed);
            add([0.0, 0.055, 0.30 + barrel * 0.5], [0.022, 0.022, barrel], METAL, 0.0, Fixed);
            add([0.0, 0.055, 0.30 + barrel], [0.032, 0.032, 0.04], DARK, 0.0, Fixed);
            add([0.0, -0.035, 0.09], [0.030, if make == Make::Carbine { 0.15 } else { 0.08 }, 0.06], METAL, 0.0, Mag);
            add([-0.035, 0.06, 0.0], [0.03, 0.016, 0.016], bright, 0.0, Slide);
            if make == Make::Sniper {
                add([0.0, 0.115, 0.05], [0.045, 0.045, 0.22], DARK, 0.0, Fixed);
                add([0.0, 0.115, 0.165], [0.055, 0.055, 0.03], METAL, 0.0, Fixed);
                add([0.0, 0.115, -0.062], [0.040, 0.040, 0.008], [0.35, 0.65, 0.95], 0.5, Fixed);
            } else {
                add([0.0, 0.085, 0.27 + barrel], [0.008, 0.024, 0.012], DARK, 0.0, Fixed);
                add([-0.013, 0.083, -0.05], [0.008, 0.018, 0.012], DARK, 0.0, Fixed);
                add([0.013, 0.083, -0.05], [0.008, 0.018, 0.012], DARK, 0.0, Fixed);
            }
        }
        Make::Shotgun => {
            add([0.0, -0.03, -0.01], [0.036, 0.10, 0.045], WOOD, 0.0, Fixed);
            add([0.0, 0.01, -0.18], [0.045, 0.10, 0.20], WOOD, 0.0, Fixed);
            add([0.0, 0.045, 0.03], [0.055, 0.07, 0.20], own, 0.0, Fixed);
            for s in [-1.0, 1.0] {
                add([s * 0.018, 0.062, 0.33], [0.032, 0.032, 0.44], METAL, 0.0, Fixed);
            }
            add([0.0, 0.025, 0.28], [0.06, 0.045, 0.14], WOOD, 0.0, Slide);
        }
        Make::Bow => {
            add([0.0, 0.0, 0.0], [0.032, 0.15, 0.040], GRIP, 0.0, Fixed);
            for s in [-1.0, 1.0] {
                add([0.0, s * 0.13, 0.008], [0.026, 0.13, 0.030], own, 0.0, Fixed);
                add([0.0, s * 0.24, -0.010], [0.022, 0.11, 0.026], own, 0.0, Fixed);
                add([0.0, s * 0.33, -0.045], [0.018, 0.09, 0.022], bright, 0.0, Fixed);
            }
            add([0.018, 0.01, 0.16], [0.010, 0.010, 0.50], WOOD, 0.0, Load);
            add([0.018, 0.01, 0.42], [0.020, 0.014, 0.035], METAL, 0.0, Load);
            add([0.018, 0.01, -0.07], [0.006, 0.035, 0.05], [0.85, 0.30, 0.22], 0.0, Load);
        }
        Make::Crossbow => {
            let coil = handling::gun(id).is_some_and(|g| g.shots > 1);
            add([0.0, -0.03, -0.01], [0.034, 0.10, 0.045], DARK, 0.0, Fixed);
            add([0.0, 0.01, -0.14], [0.040, 0.08, 0.16], WOOD, 0.0, Fixed);
            add([0.0, 0.035, 0.12], [0.046, 0.05, 0.38], own, 0.0, Fixed);
            if coil {
                for z in [0.12, 0.22, 0.32] {
                    add([0.0, 0.055, z], [0.085, 0.085, 0.03], [1.0, 0.55, 0.2], 0.7, Fixed);
                }
            } else {
                for s in [-1.0, 1.0] {
                    add([s * 0.09, 0.045, 0.30], [0.15, 0.022, 0.030], METAL, 0.0, Fixed);
                    add([s * 0.19, 0.045, 0.265], [0.07, 0.018, 0.026], bright, 0.0, Fixed);
                    add([s * 0.11, 0.045, 0.17], [0.20, 0.006, 0.006], [0.85, 0.85, 0.80], 0.0, Slide);
                }
            }
            add([0.0, 0.072, 0.20], [0.012, 0.012, 0.30], WOOD, 0.0, Load);
            add([0.0, 0.072, 0.36], [0.022, 0.016, 0.03], METAL, 0.0, Load);
        }
        Make::Launcher => {
            add([0.0, -0.03, 0.0], [0.036, 0.11, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.07, 0.07], [0.10, 0.10, 0.42], own, 0.0, Fixed);
            add([0.0, 0.07, 0.29], [0.13, 0.13, 0.04], DARK, 0.0, Fixed);
            add([0.0, 0.07, -0.15], [0.12, 0.12, 0.04], DARK, 0.0, Fixed);
            add([0.0, 0.125, 0.06], [0.02, 0.02, 0.18], bright, 0.0, Fixed);
            add([0.0, -0.01, 0.20], [0.03, 0.08, 0.035], DARK, 0.0, Fixed);
            add([0.0, 0.07, 0.30], [0.055, 0.055, 0.06], scaled(own, 1.5), 0.15, Load);
        }
        Make::Flamer => {
            add([0.0, -0.03, 0.0], [0.036, 0.11, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.05, 0.12], [0.06, 0.06, 0.34], METAL, 0.0, Fixed);
            add([0.0, -0.015, 0.16], [0.10, 0.10, 0.20], own, 0.0, Mag);
            add([0.0, 0.05, 0.31], [0.09, 0.09, 0.06], DARK, 0.0, Fixed);
            add([0.0, 0.015, 0.35], [0.018, 0.018, 0.03], if handling::gun(id).is_some_and(|g| g.does == Does::Ignite) { [1.0, 0.55, 0.16] } else { [0.6, 0.9, 1.0] }, 0.95, Fixed);
        }
        Make::Ray => {
            add([0.0, -0.02, -0.01], [0.036, 0.12, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.055, 0.05], [0.07, 0.07, 0.22], own, 0.0, Fixed);
            for z in [0.02, 0.07, 0.12] {
                add([0.0, 0.055, z], [0.082, 0.05, 0.018], light, 0.85, Fixed);
            }
            add([0.0, 0.055, 0.19], [0.04, 0.04, 0.09], METAL, 0.0, Slide);
            add([0.0, 0.055, 0.24], [0.024, 0.024, 0.02], light, 0.95, Slide);
            add([0.0, -0.085, -0.01], [0.030, 0.025, 0.045], light, 0.6, Mag);
        }
        Make::RayRifle => {
            add([0.0, -0.03, -0.01], [0.036, 0.10, 0.045], DARK, 0.0, Fixed);
            add([0.0, 0.015, -0.17], [0.045, 0.10, 0.20], deep, 0.0, Fixed);
            add([0.0, 0.05, 0.05], [0.07, 0.08, 0.26], own, 0.0, Fixed);
            for s in [-1.0, 1.0] {
                add([0.0, 0.055 + s * 0.028, 0.37], [0.030, 0.020, 0.40], METAL, 0.0, Slide);
            }
            add([0.0, 0.055, 0.36], [0.012, 0.030, 0.38], light, 0.9, Fixed);
            add([0.0, -0.02, 0.10], [0.040, 0.07, 0.08], light, 0.6, Mag);
        }
        Make::Cannon => {
            add([0.0, -0.03, -0.02], [0.040, 0.11, 0.05], DARK, 0.0, Fixed);
            add([0.0, 0.07, 0.02], [0.15, 0.14, 0.30], own, 0.0, Fixed);
            add([0.0, 0.07, 0.24], [0.12, 0.12, 0.18], DARK, 0.0, Slide);
            add([0.0, 0.07, 0.34], [0.09, 0.09, 0.03], [1.0, 0.45, 0.15], 0.95, Slide);
            for s in [-1.0, 1.0] {
                add([s * 0.08, 0.07, 0.02], [0.02, 0.06, 0.24], [1.0, 0.62, 0.2], 0.5, Fixed);
            }
            add([0.0, 0.07, -0.16], [0.10, 0.10, 0.07], METAL, 0.0, Mag);
        }
        Make::Bomb => {
            add([0.0, 0.04, 0.02], [0.085, 0.12, 0.085], own, 0.0, Fixed);
            add([0.0, 0.04, 0.02], [0.095, 0.02, 0.095], deep, 0.0, Fixed);
            add([0.0, 0.115, 0.02], [0.04, 0.035, 0.04], METAL, 0.0, Fixed);
            add([0.0, 0.09, 0.07], [0.014, 0.10, 0.014], METAL, 0.0, Fixed);
        }
    }
    out
}

/// A bar from `a` to `b`.
fn beam(mesh: &mut Mesh, a: Vec3, b: Vec3, wide: f32, color: [f32; 3], glow: f32, place: impl Fn(Vec3) -> Vec3) {
    let along = b - a;
    let Some(z) = along.try_normalize() else { return };
    let x = z.any_orthonormal_vector();
    let turn = Mat3::from_cols(x, z.cross(x), z);
    mesh.creature_block(Vec3::ZERO, Vec3::new(wide, wide, along.length()), color, 0.0, glow, |p| place((a + b) * 0.5 + turn * p));
}

/// Where the string is held: between the tips, back with the pull.
fn nock(pull: f32) -> Vec3 {
    Vec3::new(0.018, 0.01, -0.075 - pull * 0.24)
}

/// The end of the barrel.
fn mouth(id: u16) -> Vec3 {
    let end = model(id).iter().filter(|p| p.at.y > 0.02).map(|p| p.at.z + p.size.z * 0.5).fold(0.0, f32::max);
    Vec3::new(0.0, 0.06, end)
}

pub fn draw(mesh: &mut Mesh, id: u16, m: Motion, place: impl Fn(Vec3) -> Vec3) {
    if id == 0 {
        return;
    }
    let spin = Mat3::from_rotation_z(m.turn);
    for p in model(id) {
        let mut shift = Vec3::ZERO;
        match p.part {
            Part::Fixed | Part::Spin => {}
            Part::Slide => shift.z = -0.045 * m.kick,
            // Out and down, then a new one comes up.
            Part::Mag => shift.y = -0.30 * (m.reload * std::f32::consts::PI).sin().max(0.0),
            Part::Load if !m.loaded => continue,
            Part::Load => shift.z = -m.pull * 0.24,
        }
        if p.part == Part::Spin && m.turn != 0.0 {
            let axis = Vec3::new(p.at.x, p.at.y, 0.0);
            mesh.creature_block(p.at, p.size, p.color, 0.0, p.glow, |q| place(axis + spin * (q - axis)));
        } else {
            mesh.creature_block(p.at + shift, p.size, p.color, 0.0, p.glow, &place);
        }
    }
    let make = handling::make(id);
    if make == Make::Bow {
        for s in [-1.0, 1.0] {
            beam(mesh, Vec3::new(0.0, s * 0.37, -0.06), nock(m.pull), 0.006, [0.88, 0.88, 0.82], 0.0, &place);
        }
    }
    if m.kick > 0.45 && handling::gun(id).is_some() && !matches!(make, Make::Bow | Make::Crossbow | Make::Launcher | Make::Flamer) {
        let (at, k, c) = (mouth(id), (m.kick - 0.45) * 1.8, tint(id));
        mesh.creature_block(at + Vec3::Z * 0.08 * k, Vec3::new(0.05, 0.05, 0.22) * k, [1.0, 0.95, 0.80], 0.0, 1.0, &place);
        mesh.creature_block(at + Vec3::Z * 0.04 * k, Vec3::new(0.20, 0.03, 0.05) * k, c, 0.0, 1.0, &place);
        mesh.creature_block(at + Vec3::Z * 0.04 * k, Vec3::new(0.03, 0.20, 0.05) * k, c, 0.0, 1.0, &place);
    }
}

/// How a blow carries the arm: turn about the shoulder (negative pitch raises,
/// negative yaw brings in), turn of the thing in the fist, and a push.
struct Blow {
    pitch: f32,
    yaw: f32,
    roll: f32,
    push: Vec3,
}

/// `t` runs 0..1 through the blow; `s` goes up fast and comes back slowly.
fn blow(make: Make, combo: u8, t: f32, time: f32) -> Blow {
    let s = if t < 0.35 { (t / 0.35).powf(0.6) } else { 1.0 - (t - 0.35) / 0.65 };
    // -1 at the start, 1 at the end of a cut.
    let cut = (t / 0.55).min(1.0).powf(1.4) * 2.0 - 1.0;
    let back = ((1.0 - t) / 0.35).min(1.0);
    let b = |pitch, yaw, roll, push: [f32; 3]| Blow { pitch, yaw, roll, push: Vec3::from_array(push) };
    match make {
        Make::Pick => b(-0.45 + 0.75 * s, -0.25 * s, 0.0, [0.0, 0.04, 0.04 * s]),
        Make::Mattock | Make::Maul => b(-0.75 + 1.15 * s, -0.22 * s, 0.0, [0.0, 0.07, 0.05 * s]),
        Make::Axe => b(-0.12 + 0.14 * s, 0.35 - 0.95 * s, -0.9 * s, [0.0, 0.05, 0.05 * s]),
        Make::Shovel => b(0.30 * s - 0.35 * (1.0 - s), -0.10, 0.0, [-0.04, -0.03 * s, 0.17 * s]),
        Make::Drill | Make::Saw | Make::Cutter => {
            let shake = if make == Make::Cutter { 0.002 } else { 0.006 };
            b(0.02, -0.12, 0.0, [(time * 71.0).sin() * shake, (time * 93.0).sin() * shake, 0.09 + (time * 57.0).sin() * shake])
        }
        Make::Spear => b(-0.05, -0.16 * s, 0.0, [-0.05 * s, 0.04 * s, 0.34 * s - 0.10 * (1.0 - s)]),
        Make::Sword | Make::Knife | Make::Baton => match combo {
            // Down across, back across, and a thrust or a chop to end it.
            0 => b((-0.30 + 0.30 * cut) * back, -0.55 * (cut * 0.5 + 0.5) * back, (-0.3 - 0.9 * cut) * back, [0.03, 0.06 * back, 0.07 * s]),
            1 => b(-0.12 * back, (-0.25 - 0.45 * -cut) * back, (0.2 + 1.2 * cut) * back, [-0.05 * back, 0.03, 0.08 * s]),
            _ if make == Make::Knife => b(0.0, -0.18 * s, 0.0, [-0.05 * s, 0.05 * s, 0.26 * s]),
            _ => b(-0.70 + 1.05 * s, -0.24 * s, 0.0, [0.0, 0.08, 0.10 * s]),
        },
        Make::Shield => b(0.0, -0.20 * s, 0.0, [-0.08 * s, 0.03 * s, 0.24 * s]),
        _ => b(-0.28 + 0.42 * s, -0.30 * s, 0.0, [0.0; 3]),
    }
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// Both arms and what they hold, in front of the eye: x right, y up, z ahead.
pub fn first_person(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    let h = &game.hands;
    if h.scoped() {
        return;
    }
    let dir = |d: DVec3| Vec3::new(d.dot(basis.0) as f32, d.dot(basis.1) as f32, d.dot(basis.2) as f32);
    let forward = dir(game.forward_direction()).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    if right == Vec3::ZERO {
        return;
    }
    let up = right.cross(forward);
    let eye = local(game.eye_position(), origin, basis);
    let eating = h.eat.0 > 0.0;
    let id = if eating { h.eat.1 } else { h.shown };
    let (make, gun) = (handling::make(id), handling::gun(id));
    let time = game.environment.time_s.rem_euclid(1000.0) as f32;
    let (active, t) = game.arm_motion();
    let (active, t) = (if gun.is_some() { 0.0 } else { active as f32 }, t as f32);
    let motion = (game.foot_velocity.length() as f32 / 3.0).clamp(0.0, 1.0);
    let running = game.sprint_blend as f32;
    // Creative flight borrows the swimmer's body, not the strokes.
    let swimming = if game.swimming { game.swim_blend as f32 * (1.0 - active) } else { 0.0 };
    let aim = h.aim as f32;
    let calm = 1.0 - 0.85 * aim;
    let step = game.walk_phase as f32;
    let bob = step.sin() * (0.012 + running * 0.012) * motion * game.view_bob * calm;
    let breath = (time * 1.7).sin() * 0.003 * calm;
    let kick = h.kick as f32 * gun.map_or(0.0, |g| 0.35 + 0.65 * g.kick as f32);
    let guard = if game.guard_timer > 0.0 { 1.0 } else { 0.0 };
    let reload = h.reloading() as f32;
    let fumble = (reload * std::f32::consts::PI).sin();

    let b = blow(make, h.combo, t, time);
    let mut pitch = active * b.pitch - running * 0.12 * (1.0 - aim) + swimming * step.sin() * 0.25;
    let mut yaw = active * b.yaw + swimming * 0.2;
    // The fist at rest, at the eye, on guard, at the mouth or behind the head.
    let rest = if gun.is_some() { Vec3::new(0.20, -0.21, 0.50) } else { Vec3::new(0.30, -0.25, 0.58) };
    let sight = if make == Make::Bow { Vec3::new(0.05, -0.07, 0.46) } else { Vec3::new(0.0, if matches!(make, Make::Launcher | Make::Cannon) { -0.17 } else { -0.10 }, 0.40) };
    let mut fist = rest.lerp(sight, aim) + b.push * active;
    fist += Vec3::new(-0.16, 0.10, -0.06) * guard;
    fist.y += bob + breath - running * 0.025 - (1.0 - h.raise as f32) * 0.38;
    fist += Vec3::new(0.0, kick * 0.012, -kick * 0.07) + Vec3::new(-0.05, -0.05, -0.04) * fumble;
    let mut tilt = Vec3::new(-kick * 0.20 * (1.0 - 0.5 * aim) + (1.0 - h.raise as f32) * 0.6 - fumble * 0.25, 0.0, active * b.roll + guard * 0.9 + fumble * 0.5);
    if make == Make::Bow {
        tilt.z -= 0.25 * (1.0 - aim);
    }
    if eating {
        let bite = (h.eat.0 as f32 * 22.0).sin() * 0.015;
        fist = Vec3::new(0.06, -0.15 + bite, 0.34);
        tilt = Vec3::new(-0.3, 0.0, 0.2);
    }
    if h.throw > 0.0 {
        let k = 1.0 - h.throw as f32 / 0.35;
        pitch += -0.9 + 1.3 * k;
        yaw -= 0.25 * k;
    }
    let shoulder = Vec3::new(0.30, -0.24, 0.10);
    let arm = Mat3::from_rotation_y(yaw) * Mat3::from_rotation_x(pitch);
    let hold = Mat3::from_rotation_z(tilt.z) * Mat3::from_rotation_x(tilt.x);
    let screen = |q: Vec3| eye + right * q.x + up * q.y + forward * q.z;
    let place = |p: Vec3| screen(shoulder + arm * (p - shoulder));
    let item = |p: Vec3| place(fist + hold * p);

    let suited = game.inventory.suit[1] != 0;
    let sleeve = if suited { [0.72, 0.73, 0.68] } else { [0.20, 0.24, 0.30] };
    let glove = if suited { [0.18, 0.22, 0.24] } else { [0.78, 0.58, 0.46] };
    let mut reach = |elbow: Vec3, hand: Vec3, place: &dyn Fn(Vec3) -> Vec3| {
        let wrist = hand + (elbow - hand).normalize_or_zero() * 0.05;
        beam(mesh, elbow, wrist, 0.10, sleeve, 0.0, place);
        mesh.block(hand, Vec3::new(0.085, 0.09, 0.09), glove, place);
    };
    let hand = fist + hold * Vec3::new(0.0, -0.02, -0.01);
    reach(Vec3::new(lerp(0.34, 0.24, aim), -0.36 + bob, 0.10), hand, &place);
    if swimming > 0.05 {
        let stroke = (step + std::f32::consts::PI).sin();
        reach(Vec3::new(-0.30, -0.32 + stroke * 0.05, 0.10 + stroke * 0.08), Vec3::new(-0.30, -0.28 + stroke * 0.05, 0.52 + stroke * 0.08), &screen);
    } else if !eating && (handling::both_hands(make) || reload > 0.0) {
        // The other hand: on the fore-end, on the string, or at the magazine.
        let at = match make {
            Make::Bow if h.pull > 0.0 => nock(h.pull as f32),
            Make::Bow => Vec3::new(-0.10, -0.18, -0.10),
            Make::Mattock | Make::Maul => Vec3::new(0.0, 0.11, 0.0),
            Make::Drill | Make::Saw => Vec3::new(0.05, 0.13, 0.02),
            _ => Vec3::new(0.0, 0.0, 0.22),
        };
        let at = at.lerp(Vec3::new(0.02, -0.26, 0.04), if reload > 0.0 { fumble } else { 0.0 });
        let to = fist + hold * at;
        reach(Vec3::new(to.x - 0.24, -0.44, 0.08), to, &place);
    }
    if game.held_id() == 0 && h.shown == 0 && !eating {
        return;
    }
    let (left, _) = h.magazine(id).unwrap_or((1, 1));
    let works = active > 0.5;
    draw(mesh, id, Motion {
        kick: if make == Make::Saw && works { (time * 60.0).sin() * 0.5 } else { h.kick as f32 },
        reload,
        pull: h.pull as f32,
        turn: match make {
            Make::Drill if works => time * 40.0,
            Make::Revolver => f32::from(left) * std::f32::consts::FRAC_PI_3,
            _ => 0.0,
        },
        loaded: left > 0 && (reload == 0.0 || reload > 0.6),
    }, item);
}

/// Everything that left the hands: bolts, grenades, streaks, lines.
pub fn in_flight(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    let at = |p: DVec3| local(p, origin, basis);
    let hand = at(game.muzzle());
    let same = |p: Vec3| p;
    for d in &game.hands.darts {
        let here = d.at + d.aside;
        if here.distance_squared(origin) > 250.0 * 250.0 {
            continue;
        }
        let Some(z) = (at(d.at + d.vel) - at(d.at)).try_normalize() else { continue };
        let (p, make) = (at(here), handling::make(d.id));
        if d.vel.length_squared() > 0.0 && handling::gun(d.id).is_some_and(|g| g.flies.is_some_and(|f| f.1 == 0.0)) {
            beam(mesh, p - z * 0.45, p, 0.09, [0.45, 0.9, 1.0], 1.0, same);
            continue;
        }
        let hit = crate::compendium::gun(d.id);
        let holds = matches!(hit, Some(crate::compendium::Effect::Gun { damage, hit, .. }) if *damage <= 1.0 && hit.get(crate::compendium::K::Hold) > 0.0);
        if make == Make::Bomb {
            let turn = game.environment.time_s.rem_euclid(1000.0) as f32 * 9.0;
            let spin = Mat3::from_rotation_x(turn);
            draw(mesh, d.id, Motion::default(), |q| p + spin * (q * 1.4));
        } else if holds && d.stuck <= 0.0 {
            // A net, or a lump of foam, open across the way it flies.
            let x = z.any_orthonormal_vector();
            let turn = Mat3::from_cols(x, z.cross(x), z);
            for i in -2..=2 {
                let k = i as f32 * 0.22;
                mesh.block(Vec3::new(k, 0.0, 0.0), Vec3::new(0.02, 0.9, 0.02), [0.82, 0.80, 0.70], |q| p + turn * q);
                mesh.block(Vec3::new(0.0, k, 0.0), Vec3::new(0.9, 0.02, 0.02), [0.82, 0.80, 0.70], |q| p + turn * q);
            }
        } else {
            beam(mesh, p - z * 0.55, p, 0.022, WOOD, 0.0, same);
            beam(mesh, p - z * 0.04, p + z * 0.05, 0.045, METAL, 0.0, same);
            beam(mesh, p - z * 0.60, p - z * 0.48, 0.05, [0.85, 0.30, 0.22], 0.0, same);
            let roped = matches!(hit, Some(crate::compendium::Effect::Gun { ammo: Some((2112, _)), .. }) | Some(crate::compendium::Effect::Gun { range: 30.0, damage: 16.0, .. }));
            if roped && d.stuck <= 0.0 {
                beam(mesh, hand, p, 0.02, DARK, 0.0, same);
            }
        }
    }
    for (p, _, left) in &game.hands.cases {
        let turn = Mat3::from_rotation_x(*left as f32 * 25.0);
        let p = at(*p);
        mesh.block(Vec3::ZERO, Vec3::new(0.010, 0.010, 0.028), [0.86, 0.66, 0.26], |q| p + turn * q);
    }
    for s in &game.hands.streaks {
        beam(mesh, at(s.from), at(s.to), s.wide, s.color, 1.0, same);
    }
    if let Some((to, _)) = game.hands.cable {
        beam(mesh, hand, at(to), 0.025, DARK, 0.0, same);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_family_has_its_own_shape_and_fits_the_hand() {
        let shape = |id: u16| model(id).iter().map(|p| (p.at * 1000.0).round().to_array().map(|v| v as i32)).collect::<Vec<_>>();
        let mut seen = std::collections::HashMap::new();
        for id in (500..578).chain(crate::compendium::ids()).filter(|id| crate::items::definition(*id).is_some()) {
            let pieces = model(id);
            assert!(!pieces.is_empty());
            assert!(pieces.iter().all(|p| p.at.length() < 1.0 && p.size.min_element() > 0.0), "{id}");
            if let Some(other) = seen.insert(shape(id), handling::make(id)) {
                let pair = [other, handling::make(id)];
                assert!(pair[0] == pair[1], "{pair:?} look the same");
            }
        }
        assert!(seen.len() > 24, "{}", seen.len());
    }

    #[test]
    fn a_blow_starts_and_ends_near_rest() {
        for make in [Make::Sword, Make::Spear, Make::Knife] {
            for combo in 0..3 {
                let end = blow(make, combo, 0.999, 0.0);
                assert!(end.push.length() < 0.2 && end.yaw.abs() < 0.3, "{make:?} {combo}");
            }
        }
    }
}

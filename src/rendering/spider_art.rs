//! The war spiders: a hull on eight jointed legs, and a turret that is
//! different in each of the four.
use super::scene::Mesh;
use crate::simulation::enemies::EnemyKind;
use glam::{Quat, Vec3};

pub struct Look {
    pub size: f32,
    pub color: [f32; 3],
    pub dark: [f32; 3],
    /// Radians through the stride.
    pub step: f32,
    /// 0 at rest, 1 when the shot leaves.
    pub charge: f32,
}

const METAL: [f32; 3] = [0.20, 0.21, 0.23];

/// A beam between two points.
fn beam(mesh: &mut Mesh, a: Vec3, b: Vec3, thick: f32, color: [f32; 3], place: &impl Fn(Vec3) -> Vec3) {
    let way = b - a;
    let turn = Quat::from_rotation_arc(Vec3::Z, way.normalize_or(Vec3::Z));
    let mid = (a + b) * 0.5;
    mesh.creature_block(Vec3::ZERO, Vec3::new(thick, thick, way.length() + thick * 0.5), color, 52.29, 0.0, |p| place(mid + turn * p));
}

/// `place` takes a point of the body, in metres: right, up, ahead.
pub fn build(mesh: &mut Mesh, kind: EnemyKind, look: &Look, place: impl Fn(Vec3) -> Vec3) {
    let Look { size: s, color, dark, step, charge } = *look;
    let hull = 52.29;
    for side in [-1.0_f32, 1.0] {
        for leg in 0..4 {
            let k = leg as f32;
            // Neighbours take turns: four feet are always on the ground.
            let phase = step + if (leg + usize::from(side > 0.0)) % 2 == 0 { 0.0 } else { std::f32::consts::PI };
            let (swing, lift) = (phase.sin() * 0.10, phase.cos().max(0.0) * 0.12);
            let fan = -0.50 + k * 0.33;
            let hip = Vec3::new(side * 0.20, 0.50, -0.21 + k * 0.14) * s;
            let knee = Vec3::new(side * 0.52, 0.86 + lift * 0.6, fan * 0.75 + swing * 0.5) * s;
            let foot = Vec3::new(side * (0.84 - 0.06 * (k - 1.5).abs()), lift + 0.03, fan * 1.35 + swing) * s;
            beam(mesh, hip, knee, s * 0.085, color, &place);
            beam(mesh, knee, foot, s * 0.06, dark, &place);
            mesh.creature_block(knee, Vec3::splat(s * 0.12), METAL, hull, 0.0, &place);
            mesh.creature_block(foot, Vec3::new(0.10, 0.06, 0.13) * s, METAL, hull, 0.0, &place);
        }
    }
    let warm = [1.0, 0.44, 0.14];
    let mut part = |c: [f32; 3], size: [f32; 3], color: [f32; 3], glow: f32| {
        mesh.creature_block(Vec3::from_array(c) * s, Vec3::from_array(size) * s, color, if glow > 0.5 { 0.0 } else { hull }, glow, &place);
    };
    part([0.0, 0.50, 0.0], [0.42, 0.20, 0.62], color, 0.0);
    part([0.0, 0.42, 0.0], [0.30, 0.10, 0.46], METAL, 0.0);
    part([0.0, 0.52, -0.38], [0.34, 0.26, 0.24], dark, 0.0);
    part([0.0, 0.47, 0.36], [0.28, 0.16, 0.16], dark, 0.0);
    for x in [-0.09, -0.03, 0.03, 0.09] {
        part([x, 0.49, 0.445], [0.035, 0.035, 0.02], [1.0, 0.16, 0.10], 0.98);
    }
    part([0.0, 0.64, 0.0], [0.26, 0.08, 0.26], METAL, 0.0);
    match kind {
        EnemyKind::SpiderMissile => {
            for side in [-1.0_f32, 1.0] {
                part([side * 0.19, 0.79, 0.02], [0.22, 0.22, 0.40], color, 0.0);
                for (x, y) in [(-0.05, -0.05), (0.05, -0.05), (-0.05, 0.05), (0.05, 0.05)] {
                    part([side * 0.19 + x, 0.79 + y, 0.225 + charge * 0.05], [0.065, 0.065, 0.05], [0.85, 0.16, 0.10], charge * 0.9);
                }
            }
            part([0.0, 0.78, -0.02], [0.14, 0.20, 0.16], METAL, 0.0);
            part([0.0, 0.94, -0.02], [0.05, 0.10, 0.05], warm, 0.9);
        }
        EnemyKind::SpiderFlame => {
            for side in [-1.0_f32, 1.0] {
                part([side * 0.12, 0.80, -0.20], [0.17, 0.30, 0.17], [0.80, 0.34, 0.10], 0.0);
                part([side * 0.12, 0.97, -0.20], [0.08, 0.05, 0.08], METAL, 0.0);
            }
            part([0.0, 0.74, 0.02], [0.18, 0.14, 0.26], color, 0.0);
            part([0.0, 0.74, 0.28], [0.08, 0.08, 0.30], METAL, 0.0);
            part([0.0, 0.74, 0.44], [0.13, 0.13, 0.06], dark, 0.0);
            part([0.0, 0.70, 0.48], [0.04 + 0.08 * charge, 0.04 + 0.08 * charge, 0.05], [1.0, 0.60, 0.18], 0.98);
        }
        EnemyKind::SpiderCryo => {
            part([0.0, 0.76, -0.16], [0.30, 0.20, 0.20], [0.82, 0.90, 0.96], 0.0);
            part([0.0, 0.76, 0.02], [0.18, 0.16, 0.20], color, 0.0);
            for z in [0.16_f32, 0.25, 0.34] {
                part([0.0, 0.76, z], [0.20 - z * 0.25, 0.20 - z * 0.25, 0.035], dark, 0.0);
            }
            part([0.0, 0.76, 0.26], [0.06, 0.06, 0.30], [0.45, 0.85, 1.0], 0.9);
            part([0.0, 0.76, 0.44], [0.05 + 0.10 * charge, 0.05 + 0.10 * charge, 0.05], [0.70, 0.95, 1.0], 0.98);
        }
        _ => {
            part([0.0, 0.78, -0.02], [0.32, 0.22, 0.34], color, 0.0);
            part([0.0, 0.79, 0.32 - charge * 0.06], [0.11, 0.11, 0.44], METAL, 0.0);
            part([0.0, 0.79, 0.56 - charge * 0.06], [0.16, 0.16, 0.10], dark, 0.0);
            part([0.0, 0.79, 0.615 - charge * 0.06], [0.07, 0.07, 0.02], warm, 0.3 + charge * 0.7);
            part([0.11, 0.91, -0.02], [0.06, 0.05, 0.12], warm, 0.8);
        }
    }
}

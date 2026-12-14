//! Cracks drawn over the block being mined. Each face is a 16x16 grid; dark
//! quads a few millimeters off the surface spread from the center as the
//! stage grows. Original pattern, generated here.
use crate::voxel::{
    cubesphere::Grid,
    interaction::Cell,
    vertex::{TexturedMesh, VoxelVertex},
};
use glam::{DVec3, Vec3};

/// How many stages the miner passes through between intact and broken.
pub const STAGES: usize = 10;
const CELLS: usize = 16;
const RAYS: usize = 7;
const RAY_STEPS: usize = 13;
/// Distance from the block surface, in voxels, so the cracks never z-fight.
const LIFT: f64 = 0.004;

/// Which of the 16x16 cells are cracked. Later stages keep every earlier cell.
fn cracked(stage: usize) -> [bool; CELLS * CELLS] {
    let stage = stage.clamp(1, STAGES);
    let mut rng: u64 = 0x4352_4143_4b21_0002;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut cells = [false; CELLS * CELLS];
    for ray in 0..RAYS {
        let mut angle = ray as f64 * std::f64::consts::TAU / RAYS as f64;
        let (mut x, mut y) = (8.0_f64, 8.0_f64);
        for step in 0..RAY_STEPS {
            // The walk always consumes the generator, so the shape is fixed.
            angle += ((next() % 100) as f64 / 100.0 - 0.5) * 0.9;
            let delay = ray / 2;
            if stage > delay && step * STAGES <= (stage - delay) * RAY_STEPS {
                let (cx, cy) = (x.floor() as i32, y.floor() as i32);
                if (0..CELLS as i32).contains(&cx) && (0..CELLS as i32).contains(&cy) {
                    cells[cy as usize * CELLS + cx as usize] = true;
                }
            }
            x += angle.cos();
            y += angle.sin();
        }
    }
    cells
}

fn face_corners(grid: Grid, cell: Cell, face: usize, i: usize, j: usize) -> [DVec3; 4] {
    let axis = face / 2;
    let u = (axis + 1) % 3;
    let v = (axis + 2) % 3;
    let plane = if face % 2 == 0 { -LIFT } else { 1.0 + LIFT };
    let step = 1.0 / CELLS as f64;
    let corner = |du: f64, dv: f64| {
        let mut c = [0.0; 3];
        c[axis] = f64::from(cell.xyz[axis]) + plane;
        c[u] = f64::from(cell.xyz[u]) + (i as f64 + du) * step;
        c[v] = f64::from(cell.xyz[v]) + (j as f64 + dv) * step;
        grid.chunk_point(cell.chunk, c[0], c[1], c[2])
    };
    [
        corner(0.0, 0.0),
        corner(1.0, 0.0),
        corner(1.0, 1.0),
        corner(0.0, 1.0),
    ]
}

pub fn mesh(
    grid: Grid,
    cell: Cell,
    stage: usize,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) -> TexturedMesh {
    let to_local = |p: DVec3| {
        Vec3::new(
            p.dot(basis.0) as f32,
            p.dot(basis.1) as f32,
            p.dot(basis.2) as f32,
        )
    };
    let center = cell.center(grid);
    let cells = cracked(stage);
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for face in 0..6 {
        let whole = face_corners(grid, cell, face, 0, 0);
        let normal = (whole[1] - whole[0]).cross(whole[3] - whole[0]).normalize();
        let normal = if normal.dot(whole[0] - center) < 0.0 {
            -normal
        } else {
            normal
        };
        for j in 0..CELLS {
            for i in 0..CELLS {
                if !cells[j * CELLS + i] {
                    continue;
                }
                let start = vertices.len() as u32;
                for point in face_corners(grid, cell, face, i, j) {
                    vertices.push(VoxelVertex {
                        position: to_local(point - origin).to_array(),
                        normal: to_local(normal).to_array(),
                        uv: [0.0, 0.0],
                        texture_index: 0,
                        ao_light: 1.0,
                    });
                }
                indices.extend_from_slice(&[
                    start,
                    start + 1,
                    start + 2,
                    start,
                    start + 2,
                    start + 3,
                ]);
            }
        }
    }
    TexturedMesh { vertices, indices }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cracks_only_grow_with_the_stage() {
        let mut previous = cracked(1);
        assert!(previous.iter().any(|c| *c));
        for stage in 2..=STAGES {
            let current = cracked(stage);
            assert!(previous
                .iter()
                .zip(&current)
                .all(|(old, new)| !*old || *new));
            assert!(current.iter().filter(|c| **c).count() < CELLS * CELLS / 2);
            previous = current;
        }
        assert!(cracked(STAGES) != cracked(1));
    }

    #[test]
    fn overlay_sits_on_the_mined_block_wherever_it_is_in_the_chunk() {
        let grid = Grid::new(5_000_000.0);
        let (chunk, xyz) = grid.cell(DVec3::new(5_000_100.5, 7_012.3, -3_021.7));
        let cell = Cell { chunk, xyz };
        let center = cell.center(grid);
        let overlay = mesh(grid, cell, 10, DVec3::ZERO, (DVec3::X, DVec3::Y, DVec3::Z));
        assert!(!overlay.vertices.is_empty());
        for vertex in &overlay.vertices {
            let distance = Vec3::from_array(vertex.position)
                .as_dvec3()
                .distance(center);
            assert!(distance < 1.0, "vertex {distance} m from the block");
            assert!((Vec3::from_array(vertex.normal).length() - 1.0).abs() < 1e-3);
        }
    }
}

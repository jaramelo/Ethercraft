//! Mothership as a *mobile voxel grid* (a rigid "grid entity").
//!
//! The hull keeps its own local coordinate system anchored at `anchor` with
//! the rigid frame `(east, up, north)`. Everything stored in `cells` lives in
//! grid-local integer voxel coordinates (`VOXEL_SIZE_M` = 1 m cells, same unit as
//! planet chunks). While the mothership flies, the *grid* moves; physics for actors
//! inside it runs in local coordinates so nobody is flung backwards (local
//! reference frames). Planet-space conversions stay in f64; only the renderer
//! narrows to f32 relative to the camera origin.

use super::{block::Voxel, chunk::VOXEL_SIZE_M};
use glam::DVec3;
use std::collections::HashMap;

/// Interior half-extents, in local cells, of the demo hull. Cells
/// `|x| <= hx && |y| <= hy && |z| <= hz` are inside the grid bounds.
pub const HULL_HALF_CELLS: [i64; 3] = [18, 4, 30];

/// Planta interna: corredor central, ponte à proa, câmara criogênica e três
/// áreas vazias para oficinas, com portas de 3 m de largura e de altura.
fn interior_wall(x: i64, y: i64, z: i64) -> bool {
    let door = y <= -1;
    let side_rooms = x.abs() >= 3;
    // Paredes do corredor, com uma porta para cada sala.
    let corridor =
        x.abs() == 3 && z < 18 && !(door && [10, -14].iter().any(|d| (z - d).abs() <= 1));
    // Antepara da ponte e divisória entre as salas de vante e de ré.
    let bridge = z == 18 && !(door && x.abs() <= 1);
    let middle = z == 0 && side_rooms;
    corridor || bridge || middle
}

#[derive(Clone, Debug)]
pub struct ShipGrid {
    /// World-space lower corner of local voxel (0,0,0). Cells span
    /// [-half_sizes, half_sizes + 1), not [0, 2 * half_sizes).
    pub anchor: DVec3,
    /// Rigid frame: (east, up, north), unit length, right-handed.
    pub frame: (DVec3, DVec3, DVec3),
    pub half_sizes: [i64; 3],
    pub cells: HashMap<[i64; 3], Voxel>,
    pub revision: u64,
}

impl ShipGrid {
    /// A hollow titanium hull: full shell, air interior. Half-extents follow
    /// `HULL_HALF_CELLS` unless smaller values are given.
    pub fn docked_hull(anchor: DVec3, frame: (DVec3, DVec3, DVec3)) -> Self {
        let mut cells = HashMap::new();
        let [hx, hy, hz] = HULL_HALF_CELLS;
        let lamp = Voxel {
            id: super::block::LAMP_ID,
            orientation: 0,
            state_data: 0,
        };
        for x in -hx..=hx {
            for y in -hy..=hy {
                for z in -hz..=hz {
                    let is_shell = x.abs() == hx || y.abs() == hy || z.abs() == hz;
                    // Ausência de célula significa ar: só o que é sólido é guardado.
                    let voxel = if y == -hy {
                        // A darker walking lane, pale edge strips and panel
                        // breaks distinguish rooms without adding obstacles.
                        if x.abs() == 2 || (x.abs() > 3 && z.rem_euclid(8) == 0) {
                            Voxel::TITANIUM_PLATE
                        } else {
                            Voxel::STEEL
                        }
                    } else if y == hy && x.rem_euclid(6) == 0 && z.rem_euclid(6) == 0 {
                        lamp
                    } else if is_shell || interior_wall(x, y, z) {
                        // Structural ribs and kick plates break the endless
                        // identical titanium wall; these are actual voxels.
                        if y == -hy + 1 || (z.rem_euclid(6) == 0 && y < hy) {
                            Voxel::STEEL
                        } else {
                            Voxel::TITANIUM_PLATE
                        }
                    } else {
                        continue;
                    };
                    cells.insert([x, y, z], voxel);
                }
            }
        }
        Self {
            anchor,
            frame,
            half_sizes: [hx, hy, hz],
            cells,
            revision: 0,
        }
    }

    /// Limites reais depois de carregar um casco salvo, que pode ser menor.
    pub fn fit_bounds(&mut self) {
        let mut bounds = [1_i64; 3];
        for (cell, voxel) in &self.cells {
            if voxel.is_solid() {
                for axis in 0..3 {
                    bounds[axis] = bounds[axis].max(cell[axis].abs());
                }
            }
        }
        self.half_sizes = bounds;
    }

    /// Geometric center of the symmetric integer cell bounds.
    pub fn hull_center(&self) -> DVec3 {
        self.to_world(DVec3::splat(VOXEL_SIZE_M * 0.5))
    }

    /// Local metric position (in meters from the local origin).
    pub fn to_local(&self, world: DVec3) -> DVec3 {
        let delta = world - self.anchor;
        DVec3::new(
            delta.dot(self.frame.0),
            delta.dot(self.frame.1),
            delta.dot(self.frame.2),
        )
    }

    pub fn to_world(&self, local_meters: DVec3) -> DVec3 {
        self.anchor
            + self.frame.0 * local_meters.x
            + self.frame.1 * local_meters.y
            + self.frame.2 * local_meters.z
    }

    /// Integer cell containing a local metric position, `None` outside bounds.
    pub fn cell_at(&self, local_meters: DVec3) -> Option<[i64; 3]> {
        let cell = [
            local_meters.x / VOXEL_SIZE_M,
            local_meters.y / VOXEL_SIZE_M,
            local_meters.z / VOXEL_SIZE_M,
        ];
        let quantized = [
            cell[0].floor() as i64,
            cell[1].floor() as i64,
            cell[2].floor() as i64,
        ];
        if (0..3).all(|axis| quantized[axis].abs() <= self.half_sizes[axis]) {
            Some(quantized)
        } else {
            None
        }
    }

    pub fn is_solid(&self, cell: [i64; 3]) -> bool {
        self.cells.get(&cell).is_some_and(|voxel| voxel.is_solid())
    }

    pub fn set_cell(&mut self, cell: [i64; 3], voxel: Voxel) {
        self.cells.insert(cell, voxel);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Highest solid cell top (in local meters) in the grid column at the
    /// current x/z of a local position, at or below the current y. Floors of
    /// the interior are found this way; returns `None` when the column holds
    /// no support (falling through a breached deck is possible).
    pub fn support_height(&self, local_meters: DVec3) -> Option<f64> {
        let cell = self.cell_at(local_meters)?;
        let mut y = cell[1];
        while y >= -self.half_sizes[1] {
            if self.is_solid([cell[0], y, cell[2]]) {
                return Some((y + 1) as f64 * VOXEL_SIZE_M);
            }
            y -= 1;
        }
        None
    }

    /// Interior standing volume test: true when the voxel cell containing
    /// `local_meters` is solid — used to stop the astronaut inside walls.
    pub fn blocks_volume(&self, local_meters: DVec3) -> bool {
        self.cell_at(local_meters)
            .is_some_and(|cell| self.is_solid(cell))
    }

    /// Rigid translation of the whole grid through world space. Voxels stay
    /// fixed in local space; the anchor carries the motion.
    pub fn advance(&mut self, delta_world: DVec3) {
        self.anchor += delta_world;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> (DVec3, DVec3, DVec3) {
        (DVec3::X, DVec3::Y, DVec3::Z)
    }

    #[test]
    fn hull_has_shell_and_air_interior() {
        let grid = ShipGrid::docked_hull(DVec3::ZERO, frame());
        let [hx, hy, hz] = HULL_HALF_CELLS;
        assert!(grid.is_solid([hx, 0, 0]));
        assert!(grid.is_solid([0, -hy, 0]));
        assert!(grid.is_solid([0, 0, hz]));
        assert!(!grid.is_solid([0, 0, 0]));
        assert!(!grid.is_solid([hx + 1, 0, 0])); // outside bounds entirely
        assert_eq!(grid.hull_center(), DVec3::splat(VOXEL_SIZE_M * 0.5));
    }

    #[test]
    fn local_roundtrip_and_translation() {
        let mut grid = ShipGrid::docked_hull(DVec3::new(5_000_000.0, 2.0, 3.0), frame());
        let world = grid.to_world(DVec3::new(1.25, 0.75, -3.5));
        let restored = grid.to_local(world);
        assert!((restored.x - 1.25).abs() < 1e-9);
        assert!((restored.y - 0.75).abs() < 1e-9);
        assert!((restored.z + 3.5).abs() < 1e-9);

        // Advance: the local frame is untouched — the local point maps right
        // back even though the world point moved with the grid.
        grid.advance(DVec3::new(10.0, 0.0, -4.0));
        let after = grid.to_world(DVec3::ONE);
        assert_eq!(grid.to_local(after), DVec3::ONE);
    }

    #[test]
    fn support_height_walks_columns() {
        let mut grid = ShipGrid::docked_hull(DVec3::ZERO, frame());
        let [_, hy, _] = HULL_HALF_CELLS;
        // The bottom shell is the interior deck: a point standing on the
        // floor level resolves to the shell top.
        let deck_local = DVec3::new(0.25, (-hy as f64 + 0.8) * VOXEL_SIZE_M, 0.25);
        let support = grid.support_height(deck_local).unwrap();
        assert!((support - (-hy as f64 + 1.0) * VOXEL_SIZE_M).abs() < 1e-9);
        // A hole punched in the floor shell drops support (breach fall).
        grid.set_cell([0, -hy, 0], Voxel::AIR);
        assert_eq!(grid.support_height(deck_local), None);
    }

    #[test]
    fn cell_bounds_reject_outside_points() {
        let grid = ShipGrid::docked_hull(DVec3::ZERO, frame());
        let outside = grid.to_local(DVec3::new(-100.0, 0.0, 0.0));
        assert!(grid.cell_at(outside).is_none());
    }
}

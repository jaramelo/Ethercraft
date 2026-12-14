//! Base blueprints: a timber-framed cottage on a stone plinth with glass
//! windows, a stepped hip roof, furnished interior, workshop corner and a
//! fenced garden lit by lamps. Cells are chunk-local offsets from the anchor
//! (x, y horizontal, z up; z = 0 is the floor). Pieces are in build order:
//! every solid piece touches ground or an earlier piece.
use super::planner::Want;
use crate::crafting::Family;
use crate::voxel::block::{BED, CHEST, CROP, DOOR, FENCE, FORGE, FURNACE, GLASS, LAMP_ID, PLANKS, WORKBENCH};

/// Natural ground blocks good for masonry: stone first, but regolith,
/// sediment or ore rubble dug while clearing the plot serve as well.
pub fn terrain(id: u16) -> bool {
    id < 400
        && crate::items::is_placeable(id)
        && !crate::tools::is_station(id)
        && (Want::Kind(crate::crafting::any_of(Family::Rock, 1)).accepts(id)
            || matches!(crate::crafting::family_of(id), Some(Family::Sediment | Family::Metal)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Stage {
    Clear,
    Shell,
    Furnish,
    Workshop,
    Garden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mat {
    /// Must end up empty (terrain, plants).
    Air,
    /// Anything solid (under the plinth).
    Fill,
    Stone,
    Planks,
    Log,
    Glass,
    Door,
    Fence,
    Lamp,
    Chest,
    Bed,
    Furnace,
    Workbench,
    Forge,
    Crop,
}

impl Mat {
    /// Items that can stand in for this material, preferred first.
    pub fn options(self) -> &'static [u16] {
        match self {
            Mat::Planks => &[PLANKS],
            Mat::Log => &[130, PLANKS],
            Mat::Glass => &[GLASS, FENCE],
            Mat::Door => &[DOOR],
            Mat::Fence => &[FENCE],
            Mat::Lamp => &[LAMP_ID],
            Mat::Chest => &[CHEST],
            Mat::Bed => &[BED],
            Mat::Furnace => &[FURNACE],
            Mat::Workbench => &[WORKBENCH],
            Mat::Forge => &[FORGE],
            Mat::Air | Mat::Fill | Mat::Stone | Mat::Crop => &[],
        }
    }

    /// An inventory item usable as this material.
    pub fn accepts(self, id: u16) -> bool {
        match self {
            Mat::Stone | Mat::Fill => terrain(id),
            Mat::Crop => crate::universe::food_plants::seed_slot(id).is_some(),
            Mat::Air => false,
            m => m.options().contains(&id),
        }
    }

    /// The world block at the cell already satisfies this piece.
    pub fn satisfied_by(self, block: crate::voxel::block::Voxel) -> bool {
        match self {
            Mat::Air => !block.blocks_movement(),
            Mat::Fill => block.is_solid(),
            Mat::Crop => block.id == CROP,
            Mat::Stone => block.is_solid() && Mat::Stone.accepts(block.id),
            m => m.options().contains(&block.id),
        }
    }

    /// What to build with when this material cannot be had.
    pub fn fallback(self) -> Option<Mat> {
        match self {
            Mat::Planks | Mat::Fence => Some(Mat::Stone),
            Mat::Log | Mat::Glass => Some(Mat::Planks),
            _ => None,
        }
    }

    /// Only placed when already owned: never worth an expedition.
    pub fn opportunistic(self) -> bool {
        matches!(self, Mat::Crop | Mat::Bed | Mat::Lamp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub at: [i32; 3],
    pub mat: Mat,
    /// 0 cube, 1 stairs.
    pub shape: u8,
    pub facing: u8,
    pub stage: Stage,
    /// Built from inside the house.
    pub inside: bool,
}

pub struct Plan {
    pub w: i32,
    pub d: i32,
    pub pieces: Vec<Piece>,
}

impl Plan {
    pub fn door_outside(&self) -> [i32; 3] {
        [self.w / 2, -2, 1]
    }
    pub fn door_inside(&self) -> [i32; 3] {
        [self.w / 2, 1, 1]
    }
    pub fn center(&self) -> [i32; 3] {
        [self.w / 2, self.d / 2, 1]
    }
    pub fn garden_center(&self) -> [i32; 3] {
        [self.w / 2, -4, 1]
    }
}

/// Stairs facing the ring's inside, so the roof climbs to the ridge.
fn inward(x: i32, y: i32, x0: i32, x1: i32, y0: i32, y1: i32) -> u8 {
    if x == x0 {
        0
    } else if x == x1 {
        2
    } else if y == y0 {
        1
    } else if y == y1 {
        3
    } else {
        0
    }
}

fn ring(x0: i32, x1: i32, y0: i32, y1: i32) -> impl Iterator<Item = (i32, i32)> {
    (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y))).filter(move |&(x, y)| x == x0 || x == x1 || y == y0 || y == y1)
}

pub fn cottage(seed: u64) -> Plan {
    let w = 7;
    let d = 6 + (seed & 1) as i32;
    let roof = if seed >> 3 & 1 == 0 { Mat::Stone } else { Mat::Planks };
    let mut pieces = Vec::new();
    let mut put = |at: [i32; 3], mat: Mat, stage: Stage, inside: bool| {
        pieces.push(Piece { at, mat, shape: 0, facing: 0, stage, inside });
    };
    // Clear the volume of house and garden, top-down so nothing floats.
    for z in (1..=8).rev() {
        for x in -1..=w {
            for y in -7..=d {
                let garden = y < -1;
                if garden && (z > 3 || x < 0 || x >= w) {
                    continue;
                }
                put([x, y, z], Mat::Air, Stage::Clear, false);
            }
        }
    }
    // Camp chest beside the plot: somewhere to stash finds from day one.
    put([w + 1, 1, 1], Mat::Chest, Stage::Shell, false);
    // Plinth: support below, stone rim, plank floor.
    for x in 0..w {
        for y in 0..d {
            put([x, y, -1], Mat::Fill, Stage::Shell, false);
        }
    }
    for x in 0..w {
        for y in 0..d {
            let rim = x == 0 || y == 0 || x == w - 1 || y == d - 1;
            put([x, y, 0], if rim { Mat::Stone } else { Mat::Planks }, Stage::Shell, false);
        }
    }
    // Walls: log corner posts and top beam, plank infill, glass windows.
    let door_x = w / 2;
    for z in 1..=3 {
        for (x, y) in ring(0, w - 1, 0, d - 1) {
            if x == door_x && y == 0 && z <= 2 {
                continue;
            }
            let corner = (x == 0 || x == w - 1) && (y == 0 || y == d - 1);
            let window = z == 2 && ((y == 0 || y == d - 1) && (x == 1 || x == w - 2) || (x == 0 || x == w - 1) && (y == 2 || y == d - 3));
            let mat = if corner || z == 3 {
                Mat::Log
            } else if window {
                Mat::Glass
            } else {
                Mat::Planks
            };
            put([x, y, z], mat, Stage::Shell, false);
        }
    }
    // Ceiling, then eaves overhanging the walls, then the stepped hip roof.
    for x in 0..w {
        for y in 0..d {
            put([x, y, 4], Mat::Planks, Stage::Shell, true);
        }
    }
    let mut stair = |at: [i32; 3], mat: Mat, facing: u8| {
        pieces.push(Piece { at, mat, shape: 1, facing, stage: Stage::Shell, inside: true });
    };
    // Edges first: the corners only touch the edges beside them.
    let corner = |x: i32, y: i32| (x == -1 || x == w) && (y == -1 || y == d);
    for (x, y) in ring(-1, w, -1, d).filter(|&(x, y)| !corner(x, y)).chain(ring(-1, w, -1, d).filter(|&(x, y)| corner(x, y))) {
        stair([x, y, 4], roof, inward(x, y, -1, w, -1, d));
    }
    let mut k = 0;
    loop {
        let (x0, x1, y0, y1) = (k, w - 1 - k, k, d - 1 - k);
        if x0 > x1 || y0 > y1 {
            break;
        }
        let z = 5 + k;
        if x0 == x1 || y0 == y1 {
            for (x, y) in ring(x0, x1, y0, y1) {
                pieces.push(Piece { at: [x, y, z], mat: Mat::Log, shape: 0, facing: 0, stage: Stage::Shell, inside: true });
            }
            break;
        }
        for (x, y) in ring(x0, x1, y0, y1) {
            pieces.push(Piece { at: [x, y, z], mat: roof, shape: 1, facing: inward(x, y, x0, x1, y0, y1), stage: Stage::Shell, inside: true });
        }
        for x in x0 + 1..x1 {
            for y in y0 + 1..y1 {
                pieces.push(Piece { at: [x, y, z], mat: Mat::Stone, shape: 0, facing: 0, stage: Stage::Shell, inside: true });
            }
        }
        k += 1;
    }
    let mut put = |at: [i32; 3], mat: Mat, stage: Stage, inside: bool| {
        pieces.push(Piece { at, mat, shape: 0, facing: 0, stage, inside });
    };
    // Interior: hearth and storage on the back wall, bed and lamps.
    put([1, d - 2, 1], Mat::Furnace, Stage::Furnish, true);
    put([2, d - 2, 1], Mat::Chest, Stage::Furnish, true);
    put([w - 2, 1, 1], Mat::Bed, Stage::Furnish, true);
    put([1, 1, 1], Mat::Lamp, Stage::Furnish, true);
    put([w - 2, d - 2, 3], Mat::Lamp, Stage::Furnish, true);
    put([door_x - 1, -1, 1], Mat::Lamp, Stage::Furnish, false);
    put([door_x + 1, -1, 1], Mat::Lamp, Stage::Furnish, false);
    pieces.push(Piece { at: [door_x, 0, 1], mat: Mat::Door, shape: 0, facing: 1, stage: Stage::Furnish, inside: false });
    pieces.push(Piece { at: [door_x, 0, 2], mat: Mat::Door, shape: 0, facing: 1, stage: Stage::Furnish, inside: false });
    let mut put = |at: [i32; 3], mat: Mat, stage: Stage, inside: bool| {
        pieces.push(Piece { at, mat, shape: 0, facing: 0, stage, inside });
    };
    put([w - 3, d - 2, 1], Mat::Workbench, Stage::Workshop, true);
    put([w - 2, d - 2, 1], Mat::Forge, Stage::Workshop, true);
    // Garden: stone path, fence with a gate, lamps on the corner posts, crops.
    for y in -2..=-1 {
        put([door_x, y, 0], Mat::Stone, Stage::Garden, false);
    }
    for (x, y) in ring(0, w - 1, -6, -2) {
        if x == door_x && y == -2 {
            continue;
        }
        put([x, y, 1], Mat::Fence, Stage::Garden, false);
    }
    for (x, y) in [(0, -6), (w - 1, -6), (0, -2), (w - 1, -2)] {
        put([x, y, 2], Mat::Lamp, Stage::Garden, false);
    }
    for x in (1..w - 1).filter(|x| *x != door_x) {
        for y in -5..=-3 {
            put([x, y, 1], Mat::Crop, Stage::Garden, false);
        }
    }
    Plan { w, d, pieces }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_solid_piece_rests_on_ground_or_earlier_work() {
        for seed in 0..16 {
            let plan = cottage(seed);
            let mut solid: HashSet<[i32; 3]> = HashSet::new();
            for p in plan.pieces.iter().filter(|p| p.mat != Mat::Air) {
                let [x, y, z] = p.at;
                let ground = z <= 0;
                let touches = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]
                    .iter()
                    .any(|d| solid.contains(&[x + d[0], y + d[1], z + d[2]]) || z + d[2] <= 0);
                assert!(ground || touches, "seed {seed}: {p:?} floats");
                solid.insert(p.at);
            }
        }
    }

    #[test]
    fn cottage_has_a_door_windows_roof_workshop_and_garden() {
        let plan = cottage(5);
        let has = |m: Mat| plan.pieces.iter().filter(|p| p.mat == m).count();
        assert_eq!(has(Mat::Door), 2);
        assert!(has(Mat::Glass) >= 6 && has(Mat::Fence) >= 14 && has(Mat::Lamp) >= 6);
        assert_eq!((has(Mat::Furnace), has(Mat::Workbench), has(Mat::Forge), has(Mat::Chest)), (1, 1, 1, 2));
        let roof = plan.pieces.iter().filter(|p| p.shape == 1).count();
        assert!(roof >= 50, "roof stairs {roof}");
        // The door gap stays open until the door goes in: the builder lives inside.
        assert!(!plan.pieces.iter().any(|p| p.at == [plan.w / 2, 0, 1] && p.stage == Stage::Shell));
        // Pieces built from inside stay within reach of the interior.
        for p in plan.pieces.iter().filter(|p| p.inside) {
            let [x, y, z] = p.at;
            let sx = x.clamp(1, plan.w - 2);
            let sy = y.clamp(1, plan.d - 2);
            let dist = (((x - sx).pow(2) + (y - sy).pow(2)) as f64 + (f64::from(z) + 0.5 - 3.6).powi(2)).sqrt();
            assert!(dist < 5.5, "{p:?} out of reach ({dist:.1})");
        }
    }

    #[test]
    fn interior_furniture_leaves_the_walkway_and_centre_free() {
        let plan = cottage(2);
        let blocked: HashSet<[i32; 3]> = plan.pieces.iter().filter(|p| p.mat != Mat::Air && p.stage >= Stage::Furnish).map(|p| p.at).collect();
        for cell in [plan.center(), plan.door_inside()] {
            assert!(!blocked.contains(&cell), "{cell:?} blocked");
        }
    }
}

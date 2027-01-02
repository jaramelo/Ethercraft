//! What the tool Marks add to a finished block break: 3×3 shovels, axes that
//! fell branches or whole trees, and picks that point at nearby veins.
use super::Game;
use crate::{
    handling::Bite,
    tools::{best_tool_for, is_station, mark, Tool, ToolKind},
    universe::vegetation::{BARK, FOLIAGE},
    voxel::{block::Voxel, interaction::Cell, streamer::ChunkStreamer},
};
use glam::DVec3;
use std::collections::{HashSet, VecDeque};

/// Largest tree one blow fells.
// shortcut: colossal trees fall in pieces of this size, raise it if one blow should take them whole
const TREE_CELLS: usize = 600;
const BRANCH_CELLS: usize = 40;
/// Fewer leaves than this and the logs are a building, not a tree.
const TREE_LEAVES: usize = 4;
pub const FALL_S: f64 = 1.6;

/// A felled tree tipping over; drawing only, its blocks are already drops.
pub struct FallingTree {
    pub base: DVec3,
    /// Horizontal axis the tree turns around.
    pub axis: DVec3,
    pub age: f64,
    /// Offsets from `base` and block ids.
    pub blocks: Vec<(DVec3, u16)>,
}

impl FallingTree {
    pub fn angle(&self) -> f64 {
        (self.age / FALL_S).clamp(0.0, 1.0).powi(2) * std::f64::consts::FRAC_PI_2
    }
}

pub fn vein_radius(mark: u8) -> f64 {
    [0.0, 6.0, 8.0, 14.0, 18.0, 22.0, 28.0][usize::from(mark.min(6))]
}

fn voxel_at(chunks: &ChunkStreamer, cell: Cell) -> Option<Voxel> {
    let [x, y, z] = cell.xyz.map(usize::from);
    chunks.chunks.get(&cell.chunk).map(|c| c.get(x, y, z))
}

fn step(chunks: &ChunkStreamer, cell: Cell, d: [i32; 3]) -> Cell {
    let (chunk, xyz) = chunks.grid.offset(cell.chunk, cell.xyz, d);
    Cell { chunk, xyz }
}

/// Logs and leaves joined to the log at `base`, at its height or above.
/// Leaves never lead to another log, so a neighbouring tree stays up.
fn tree(chunks: &ChunkStreamer, base: Cell, limit: usize) -> Vec<(Cell, Voxel)> {
    let mut seen = HashSet::from([[0, 0, 0]]);
    let mut queue = VecDeque::from([([0_i32, 0, 0], 0_u8)]);
    let mut found = Vec::new();
    let mut leaves = 0;
    while let Some((at, leaf_steps)) = queue.pop_front() {
        for a in -1_i32..=1 {
            for b in -1_i32..=1 {
                for h in -1_i32..=1 {
                    let d = [at[0] + a, at[1] + b, at[2] + h];
                    let straight = a.abs() + b.abs() + h.abs() == 1;
                    if found.len() >= limit || d[2] < 0 || d[2] > 48 || d[0].abs() > 9 || d[1].abs() > 9 || seen.contains(&d) {
                        continue;
                    }
                    let cell = step(chunks, base, d);
                    let Some(voxel) = voxel_at(chunks, cell) else { continue };
                    let next = match voxel.id {
                        BARK if leaf_steps == 0 => 0,
                        FOLIAGE if straight && leaf_steps < 4 => leaf_steps + 1,
                        _ => continue,
                    };
                    seen.insert(d);
                    leaves += usize::from(voxel.id == FOLIAGE);
                    found.push((cell, voxel));
                    queue.push_back((d, next));
                }
            }
        }
    }
    if leaves < TREE_LEAVES { Vec::new() } else { found }
}

impl Game {
    /// Cells the held tool takes along with `cell`. Crouching limits any tool
    /// to the one block under the crosshair.
    pub(super) fn mark_targets(&self, chunks: &ChunkStreamer, cell: Cell, block: Voxel) -> Vec<(Cell, Voxel)> {
        let held = self.inventory.slots[self.inventory.selected].id;
        let mark = mark(held);
        if let Some(bite) = crate::handling::bite(held).filter(|_| !self.crouched) {
            let Some(tool) = self.digging_tool() else { return Vec::new() };
            let (kind, hard) = (best_tool_for(block.id), crate::voxel::interaction::hardness_seconds(block.id));
            // It goes on through what is no harder than where it began.
            let like = |v: &Voxel| {
                let loose = crate::tools::required_level(v.id) <= tool.level && crate::voxel::interaction::hardness_seconds(v.id) <= hard * 1.6;
                best_tool_for(v.id) == tool.kind && loose
            };
            return match bite {
                Bite::Tree if block.id == BARK => tree(chunks, cell, TREE_CELLS),
                Bite::Hole(deep) if kind == tool.kind => self.slab(chunks, cell, deep, 0, like),
                Bite::Face if kind == tool.kind => self.slab(chunks, cell, 1, 1, like),
                Bite::Breach => self.slab(chunks, cell, 2, 1, |v| !super::blast::blast_proof(v.id)),
                _ => Vec::new(),
            };
        }
        let Some(tool) = self.inventory.selected_tool().filter(|_| mark >= 3 && !self.crouched) else {
            return Vec::new();
        };
        match tool.kind {
            ToolKind::Shovel if best_tool_for(block.id) == ToolKind::Shovel => {
                self.slab(chunks, cell, if mark == 6 { 2 } else { 1 }, 1, |v| best_tool_for(v.id) == ToolKind::Shovel)
            }
            ToolKind::Axe if block.id == BARK => tree(chunks, cell, if mark == 6 { TREE_CELLS } else { BRANCH_CELLS }),
            _ => Vec::new(),
        }
    }

    /// `deep` layers along the view, `wide` blocks to each side of `cell`.
    fn slab(&self, chunks: &ChunkStreamer, cell: Cell, deep: i32, wide: i32, takes: impl Fn(&Voxel) -> bool) -> Vec<(Cell, Voxel)> {
        let forward = self.forward_direction();
        let center = cell.center(chunks.grid);
        let along = [[1, 0, 0], [0, 1, 0], [0, 0, 1]]
            .map(|d| (step(chunks, cell, d).center(chunks.grid) - center).normalize().dot(forward));
        let axis = (0..3).max_by(|a, b| along[*a].abs().total_cmp(&along[*b].abs())).unwrap_or(2);
        let mut out = Vec::new();
        for depth in 0..deep {
            for u in -wide..=wide {
                for v in -wide..=wide {
                    let mut d = [0; 3];
                    d[axis] = depth * along[axis].signum() as i32;
                    d[(axis + 1) % 3] = u;
                    d[(axis + 2) % 3] = v;
                    let near = step(chunks, cell, d);
                    if d == [0; 3] {
                        continue;
                    }
                    if let Some(voxel) = voxel_at(chunks, near).filter(|v| v.is_solid() && v.id != crate::voxel::block::CROP && !is_station(v.id) && takes(v)) {
                        out.push((near, voxel));
                    }
                }
            }
        }
        out
    }

    /// What the held thing digs with: the mining cannon is as good as a pick.
    pub(super) fn digging_tool(&self) -> Option<Tool> {
        let tool = self.inventory.selected_tool()?;
        let breach = crate::handling::bite(self.held_id()) == Some(Bite::Breach);
        Some(if breach { Tool { kind: ToolKind::Pick, level: 4, ..tool } } else { tool })
    }

    /// Takes whole trees: Mark VI axes and the saws.
    pub(super) fn fells_trees(&self) -> bool {
        let held = self.held_id();
        mark(held) == 6 || crate::handling::bite(held) == Some(Bite::Tree)
    }

    /// Mark VI axes and saws: the felled blocks tip over, away from the astronaut.
    pub(super) fn start_falling(&mut self, base: DVec3, blocks: Vec<(DVec3, u16)>) {
        let up = base.normalize();
        let away = base - self.astronaut;
        let away = (away - up * away.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        self.falling_trees.push(FallingTree { base, axis: up.cross(away), age: 0.0, blocks });
    }

    /// Picks point the HUD at the closest vein around a broken natural rock.
    pub(super) fn reveal_vein(&mut self, chunks: &ChunkStreamer, at: DVec3) {
        let mark = mark(self.inventory.slots[self.inventory.selected].id);
        if mark == 0 || self.vein_timer > 0.0 {
            return;
        }
        self.vein_timer = 3.0;
        let Some((vein, ore)) = super::ore_detector::nearest_ore(chunks, at, vein_radius(mark), Voxel::is_ore) else {
            return;
        };
        self.ore_detector.ping = Some((vein, ore, 0.0));
        self.ore_detector.doubt = 0.0;
        self.ore_detector.layer = (mark == 6)
            .then(|| {
                let cell = Cell::at(chunks.grid, vein);
                [[0, 0, 1], [0, 0, -1], [1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]]
                    .into_iter()
                    .filter_map(|d| voxel_at(chunks, step(chunks, cell, d)))
                    .find(|v| v.is_solid() && !v.is_ore())
                    .map(|v| v.id)
            })
            .flatten();
    }

    pub fn tick_marks(&mut self, dt: f64) {
        self.vein_timer = (self.vein_timer - dt).max(0.0);
        self.falling_trees.retain_mut(|t| {
            t.age += dt;
            t.age < FALL_S + 0.5
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Stack, voxel::chunk::ChunkData};

    fn world(fill: impl Fn(usize, usize, usize) -> Option<u16>) -> (Game, ChunkStreamer, Cell) {
        let mut game = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        let mut chunks = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = chunks.grid.cell(DVec3::X * 1000.5);
        let mut data = ChunkData::empty();
        for x in 0..32 {
            for y in 0..32 {
                for z in 0..32 {
                    if let Some(id) = fill(x, y, z) {
                        data.set(x, y, z, Voxel { id, orientation: 0, state_data: 0 });
                    }
                }
            }
        }
        chunks.seed([(pos, data)]);
        game.mode = crate::game::Mode::Foot;
        let cell = Cell { chunk: pos, xyz: [16, 16, 10] };
        // Looking straight down at the cell.
        game.astronaut = chunks.grid.chunk_point(pos, 16.5, 16.5, 13.0);
        game.pitch = -1.55;
        (game, chunks, cell)
    }

    fn hold(game: &mut Game, id: u16) {
        game.inventory.slots.fill(Stack::default());
        game.inventory.slots[game.inventory.selected] = Stack { id, count: 1, wear: 0 };
        game.drops.items.clear();
    }

    fn dropped(game: &Game, id: u16) -> u32 {
        game.drops.items.iter().filter(|d| d.id == id).map(|d| d.count).sum()
    }

    #[test]
    fn shovels_dig_one_nine_or_eighteen_and_never_duplicate_material() {
        for (tool, crouched, want) in [(501, false, 1), (511, false, 9), (511, true, 1), (574, false, 18)] {
            let (mut game, mut chunks, cell) = world(|_, _, z| (z <= 10).then_some(26));
            hold(&mut game, tool);
            game.crouched = crouched;
            let block = voxel_at(&chunks, cell).unwrap();
            assert!(game.finish_break(&mut chunks, cell, block));
            let solid = chunks.chunks[&cell.chunk].voxels().iter().filter(|v| v.id == 26).count();
            assert_eq!(32 * 32 * 11 - solid, want, "tool {tool}");
            assert_eq!(dropped(&game, 26) as usize, want, "tool {tool}");
        }
    }

    #[test]
    fn the_mark_six_axe_fells_the_whole_tree_but_not_a_log_house() {
        let trunk = |x, y, z| (x == 16 && y == 16 && (10..16).contains(&z)).then_some(BARK);
        let crown = |x: usize, y: usize, z: usize| (x.abs_diff(16) <= 1 && y.abs_diff(16) <= 1 && (14..17).contains(&z)).then_some(FOLIAGE);
        let (mut game, mut chunks, cell) = world(|x, y, z| trunk(x, y, z).or(crown(x, y, z)));
        let block = voxel_at(&chunks, cell).unwrap();
        hold(&mut game, 575);
        assert!(game.finish_break(&mut chunks, cell, block));
        assert!(chunks.chunks[&cell.chunk].voxels().iter().all(|v| *v == Voxel::AIR));
        assert_eq!(dropped(&game, BARK), 6);
        assert_eq!(dropped(&game, FOLIAGE), 27 - 2);
        assert_eq!(game.falling_trees.len(), 1);
        game.tick_marks(FALL_S + 1.0);
        assert!(game.falling_trees.is_empty());

        let (mut game, mut chunks, cell) = world(trunk);
        hold(&mut game, 575);
        assert!(game.finish_break(&mut chunks, cell, block));
        assert_eq!(dropped(&game, BARK), 1, "logs without a crown are a building");
    }

    #[test]
    fn better_picks_reveal_veins_from_farther_and_the_last_one_names_the_layer() {
        let ore_at = |z| move |x: usize, y: usize, h: usize| if (x, y, h) == (16, 16, z) { Some(20) } else { (h <= 10).then_some(1) };
        for (tool, z, seen) in [(500, 6, true), (500, 0, false), (510, 0, true), (573, 0, true)] {
            let (mut game, mut chunks, cell) = world(ore_at(z));
            hold(&mut game, tool);
            assert!(game.finish_break(&mut chunks, cell, Voxel::BASALT));
            assert_eq!(game.ore_detector.ping.is_some(), seen, "tool {tool} ore {z}");
            assert_eq!(game.ore_detector.layer, (tool == 573).then_some(1));
        }
    }
}

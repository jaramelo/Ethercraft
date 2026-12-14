//! Creative building tools (the "Construtor"): a two-corner selection, fill,
//! replace, walls, shapes, clipboard and undo. Everything works in the
//! cubesphere cell coordinates of one face (`a`, `b` across, `r` up), so a
//! "flat" fill follows the planet's curvature like the ground does.
//!
//! Commands are queued by the chat or the inventory panel and applied by the
//! window, which owns the loaded chunks. Only loaded chunks are written.
use crate::{
    game::Game,
    voxel::{
        block::Voxel,
        chunk::ChunkPos,
        interaction::{self, Cell},
        streamer::ChunkStreamer,
    },
};

/// Largest single operation, in cells.
pub const MAX_CELLS: i64 = 200_000;
/// Undo history depth.
const HISTORY: usize = 20;
/// How far the builder's crosshair reaches, metres.
const REACH_M: f64 = 96.0;

/// One cubesphere cell: face plus integer `a`, `b`, `r`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub face: usize,
    pub a: i64,
    pub b: i64,
    pub r: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Pos1,
    Pos2,
    Fill(Voxel),
    Replace(u16, Voxel),
    Walls(Voxel),
    Hollow(Voxel),
    Sphere(f64, Voxel),
    Cylinder(f64, f64, Voxel),
    SetBlock(Voxel),
    Copy,
    Paste,
    Rotate,
    Undo,
    Redo,
}

type Change = (ChunkPos, [u8; 3], Voxel);

#[derive(Default)]
pub struct Builder {
    pub pos1: Option<Anchor>,
    pub pos2: Option<Anchor>,
    /// Offsets from the copy origin (pos1) and the voxel there; air skipped.
    clipboard: Vec<([i64; 3], Voxel)>,
    undo: Vec<Vec<Change>>,
    redo: Vec<Vec<Change>>,
    pub pending: Vec<Op>,
}

impl Builder {
    pub fn queue(&mut self, op: Op) {
        self.pending.push(op);
    }

    /// Selected box size in cells (along a, b, r), when both corners are on
    /// the same face.
    pub fn size(&self) -> Option<[i64; 3]> {
        let (p, q) = (self.pos1?, self.pos2?);
        (p.face == q.face).then(|| [(p.a - q.a).abs() + 1, (p.b - q.b).abs() + 1, (p.r - q.r).abs() + 1])
    }

    pub fn clipboard_len(&self) -> usize {
        self.clipboard.len()
    }

    pub fn history(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
}

fn anchor(chunks: &ChunkStreamer, p: glam::DVec3) -> Anchor {
    let g = chunks.grid.locate(p);
    Anchor { face: g.face, a: g.a.floor() as i64, b: g.b.floor() as i64, r: g.r.floor() as i64 }
}

fn cell_of(chunks: &ChunkStreamer, face: usize, a: i64, b: i64, r: i64) -> Cell {
    let p = chunks.grid.world(face, a as f64 + 0.5, b as f64 + 0.5, r as f64 + 0.5);
    Cell::at(chunks.grid, p)
}

/// The block under the crosshair and the air cell in front of it.
fn target(game: &Game, chunks: &ChunkStreamer) -> Option<(Anchor, Anchor)> {
    let hit = interaction::raycast(game.eye_position(), game.forward_direction(), chunks, REACH_M)?;
    let solid = anchor(chunks, hit.cell.center(chunks.grid));
    let front = hit.previous_air.map_or(solid, |c| anchor(chunks, c.center(chunks.grid)));
    Some((solid, front))
}

/// Runs every queued operation; returns true when terrain changed.
pub fn apply(game: &mut Game, chunks: &mut ChunkStreamer) -> bool {
    let ops = std::mem::take(&mut game.builder.pending);
    let mut changed = false;
    for op in ops {
        let (message, edited) = run(game, chunks, op);
        changed |= edited;
        game.chat.print(message);
    }
    changed
}

fn run(game: &mut Game, chunks: &mut ChunkStreamer, op: Op) -> (String, bool) {
    if !game.inventory.creative {
        return ("O construtor só funciona no modo criativo.".into(), false);
    }
    let selection = |b: &Builder| -> Result<(Anchor, Anchor), String> {
        let (Some(p), Some(q)) = (b.pos1, b.pos2) else {
            return Err("Marque os dois cantos com /pos1 e /pos2.".into());
        };
        if p.face != q.face {
            return Err("Os dois cantos estão em faces diferentes do planeta; aproxime-os.".into());
        }
        let lo = Anchor { face: p.face, a: p.a.min(q.a), b: p.b.min(q.b), r: p.r.min(q.r) };
        let hi = Anchor { face: p.face, a: p.a.max(q.a), b: p.b.max(q.b), r: p.r.max(q.r) };
        let volume = (hi.a - lo.a + 1) * (hi.b - lo.b + 1) * (hi.r - lo.r + 1);
        if volume > MAX_CELLS {
            return Err(format!("Seleção grande demais: {volume} blocos (máximo {MAX_CELLS})."));
        }
        Ok((lo, hi))
    };
    let current = |chunks: &ChunkStreamer, cell: Cell| {
        chunks.chunks.get(&cell.chunk).map(|c| c.get(cell.xyz[0] as usize, cell.xyz[1] as usize, cell.xyz[2] as usize))
    };
    // Gather (cell, new voxel) for the op, then write once.
    let mut wanted: Vec<(Cell, Voxel)> = Vec::new();
    let each_in_box = |lo: Anchor, hi: Anchor, f: &mut dyn FnMut(Anchor, Cell)| {
        for a in lo.a..=hi.a {
            for b in lo.b..=hi.b {
                for r in lo.r..=hi.r {
                    f(Anchor { face: lo.face, a, b, r }, cell_of(chunks, lo.face, a, b, r));
                }
            }
        }
    };
    match op {
        Op::Pos1 | Op::Pos2 => {
            let Some((solid, _)) = target(game, chunks) else {
                return ("Mire num bloco (até 96 m) para marcar o canto.".into(), false);
            };
            let first = op == Op::Pos1;
            if first { game.builder.pos1 = Some(solid) } else { game.builder.pos2 = Some(solid) }
            let size = game.builder.size().map_or(String::new(), |s| format!(" · seleção {}×{}×{} = {} blocos", s[0], s[1], s[2], s[0] * s[1] * s[2]));
            return (format!("Canto {} marcado{size}.", if first { 1 } else { 2 }), false);
        }
        Op::Fill(v) | Op::Walls(v) | Op::Hollow(v) | Op::Replace(_, v) => {
            let (lo, hi) = match selection(&game.builder) {
                Ok(s) => s,
                Err(e) => return (e, false),
            };
            let from = if let Op::Replace(from, _) = op { Some(from) } else { None };
            each_in_box(lo, hi, &mut |at, cell| {
                let edge_ab = at.a == lo.a || at.a == hi.a || at.b == lo.b || at.b == hi.b;
                let edge = edge_ab || at.r == lo.r || at.r == hi.r;
                let put = match op {
                    Op::Fill(_) => Some(v),
                    Op::Walls(_) => edge_ab.then_some(v),
                    Op::Hollow(_) => Some(if edge { v } else { Voxel::AIR }),
                    _ => current(chunks, cell).filter(|c| Some(c.id) == from).map(|_| v),
                };
                if let Some(put) = put {
                    wanted.push((cell, put));
                }
            });
        }
        Op::Sphere(radius, v) | Op::Cylinder(radius, _, v) => {
            let Some((_, front)) = target(game, chunks) else {
                return ("Mire no chão onde a forma deve ficar.".into(), false);
            };
            let rr = radius.clamp(1.0, 40.0);
            let height = if let Op::Cylinder(_, h, _) = op { h.clamp(1.0, 128.0) as i64 } else { 0 };
            let n = rr.ceil() as i64;
            let (r0, r1) = if height > 0 { (0, height - 1) } else { (-n, n) };
            for da in -n..=n {
                for db in -n..=n {
                    for dr in r0..=r1 {
                        let flat = (da * da + db * db) as f64;
                        let inside = if height > 0 { flat <= (rr + 0.5).powi(2) } else { flat + (dr * dr) as f64 <= (rr + 0.5).powi(2) };
                        if inside {
                            wanted.push((cell_of(chunks, front.face, front.a + da, front.b + db, front.r + dr), v));
                        }
                    }
                }
            }
        }
        Op::SetBlock(v) => {
            let Some((solid, _)) = target(game, chunks) else {
                return ("Mire num bloco.".into(), false);
            };
            wanted.push((cell_of(chunks, solid.face, solid.a, solid.b, solid.r), v));
        }
        Op::Copy => {
            let (lo, hi) = match selection(&game.builder) {
                Ok(s) => s,
                Err(e) => return (e, false),
            };
            let origin = game.builder.pos1.unwrap_or(lo);
            let mut clip = Vec::new();
            let mut missing = 0;
            each_in_box(lo, hi, &mut |at, cell| match current(chunks, cell) {
                Some(v) if v != Voxel::AIR => clip.push(([at.a - origin.a, at.b - origin.b, at.r - origin.r], v)),
                Some(_) => {}
                None => missing += 1,
            });
            let n = clip.len();
            game.builder.clipboard = clip;
            let note = if missing > 0 { format!(" ({missing} fora da área carregada)") } else { String::new() };
            return (format!("Copiados {n} blocos{note}. Use /colar mirando no destino."), false);
        }
        Op::Rotate => {
            for (o, _) in &mut game.builder.clipboard {
                *o = [-o[1], o[0], o[2]];
            }
            return ("Área de transferência girada 90°.".into(), false);
        }
        Op::Paste => {
            if game.builder.clipboard.is_empty() {
                return ("Nada copiado ainda: /pos1, /pos2 e /copiar.".into(), false);
            }
            let Some((_, front)) = target(game, chunks) else {
                return ("Mire onde colar.".into(), false);
            };
            for (o, v) in &game.builder.clipboard {
                wanted.push((cell_of(chunks, front.face, front.a + o[0], front.b + o[1], front.r + o[2]), *v));
            }
        }
        Op::Undo | Op::Redo => {
            let undo = op == Op::Undo;
            let step = if undo { game.builder.undo.pop() } else { game.builder.redo.pop() };
            let Some(step) = step else {
                return (if undo { "Nada para desfazer." } else { "Nada para refazer." }.into(), false);
            };
            let inverse: Vec<Change> = step
                .iter()
                .filter_map(|(pos, xyz, _)| {
                    chunks.chunks.get(pos).map(|c| (*pos, *xyz, c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize)))
                })
                .collect();
            return match chunks.edit_many(&step) {
                Ok(n) => {
                    if undo { game.builder.redo.push(inverse) } else { game.builder.undo.push(inverse) }
                    (format!("{} {n} blocos.", if undo { "Desfeito:" } else { "Refeito:" }), n > 0)
                }
                Err(e) => (format!("Falha ao gravar: {e}"), false),
            };
        }
    }
    if wanted.len() as i64 > MAX_CELLS {
        return (format!("Grande demais: {} blocos (máximo {MAX_CELLS}).", wanted.len()), false);
    }
    // Never build inside the player.
    let feet = Cell::at(chunks.grid, game.astronaut + game.astronaut.normalize() * 0.2);
    let head = Cell::at(chunks.grid, game.astronaut + game.astronaut.normalize() * 1.5);
    let mut before = Vec::with_capacity(wanted.len());
    let mut edits = Vec::with_capacity(wanted.len());
    let mut skipped = 0;
    for (cell, v) in wanted {
        if v.is_solid() && (cell == feet || cell == head) {
            continue;
        }
        match current(chunks, cell) {
            Some(old) if old != v => {
                before.push((cell.chunk, cell.xyz, old));
                edits.push((cell.chunk, cell.xyz, v));
            }
            Some(_) => {}
            None => skipped += 1,
        }
    }
    match chunks.edit_many(&edits) {
        Ok(n) => {
            if n > 0 {
                game.builder.undo.push(before);
                if game.builder.undo.len() > HISTORY {
                    game.builder.undo.remove(0);
                }
                game.builder.redo.clear();
                game.sounds.push(crate::audio::Sfx::Confirm);
            }
            let note = if skipped > 0 { format!(" · {skipped} fora da área carregada") } else { String::new() };
            (format!("{n} blocos alterados{note}. /desfazer volta."), n > 0)
        }
        Err(e) => (format!("Falha ao gravar: {e}"), false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::planet::Planet;

    #[test]
    fn selection_size_needs_both_corners_on_one_face() {
        let mut b = Builder::default();
        assert!(b.size().is_none());
        b.pos1 = Some(Anchor { face: 2, a: 10, b: 10, r: 100 });
        b.pos2 = Some(Anchor { face: 2, a: 13, b: 8, r: 100 });
        assert_eq!(b.size(), Some([4, 3, 1]));
        b.pos2 = Some(Anchor { face: 3, a: 13, b: 8, r: 100 });
        assert!(b.size().is_none());
    }

    #[test]
    fn builder_refuses_survival_and_undoes_a_fill() {
        let mut game = Game::new(Planet::generate(72, 0), 17);
        let mut chunks = ChunkStreamer::new(1, 2, game.planet.radius_m, None);
        let at = game.astronaut + game.astronaut.normalize() * 30.0;
        let (pos, _) = chunks.grid.cell(at);
        chunks.seed([(pos, crate::voxel::chunk::ChunkData::empty())]);
        let g = chunks.grid.locate(at);
        let (a, b, r) = (g.a.floor() as i64, g.b.floor() as i64, g.r.floor() as i64);
        game.builder.pos1 = Some(Anchor { face: g.face, a, b, r });
        game.builder.pos2 = Some(Anchor { face: g.face, a, b, r });
        let (msg, edited) = run(&mut game, &mut chunks, Op::Fill(Voxel::BASALT));
        assert!(!edited, "{msg}");
        game.inventory.set_creative(true);
        let (msg, edited) = run(&mut game, &mut chunks, Op::Fill(Voxel::BASALT));
        assert!(edited, "{msg}");
        let cell = cell_of(&chunks, g.face, a, b, r);
        let read = |c: &ChunkStreamer| c.chunks[&cell.chunk].get(cell.xyz[0] as usize, cell.xyz[1] as usize, cell.xyz[2] as usize);
        assert_eq!(read(&chunks), Voxel::BASALT);
        run(&mut game, &mut chunks, Op::Undo);
        assert_eq!(read(&chunks), Voxel::AIR);
        run(&mut game, &mut chunks, Op::Redo);
        assert_eq!(read(&chunks), Voxel::BASALT);
    }
}

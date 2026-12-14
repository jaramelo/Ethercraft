//! Switch-and-wire networks. A network is powered when any switch on it is on,
//! lighting signal lamps, opening doors and locking item funnels touching it.
use crate::voxel::{
    block::{Voxel, DOOR, FUNNEL, SIGNAL_LAMP, SWITCH, WIRE},
    chunk::ChunkPos,
    streamer::ChunkStreamer,
};
use std::collections::HashSet;

type CellKey = (ChunkPos, [u8; 3]);

const MAX_NETWORK: usize = 1024;
const SIDES: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

fn get(chunks: &ChunkStreamer, (pos, xyz): CellKey) -> Option<Voxel> {
    chunks
        .chunks
        .get(&pos)
        .map(|c| c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize))
}

fn conducts(voxel: Option<Voxel>) -> bool {
    voxel.is_some_and(|v| matches!(v.id, WIRE | SWITCH))
}

fn is_receiver(voxel: Option<Voxel>) -> bool {
    voxel.is_some_and(|v| matches!(v.id, SIGNAL_LAMP | DOOR | FUNNEL))
}

fn set_powered(chunks: &mut ChunkStreamer, cell: CellKey, block: Voxel, on: bool) -> usize {
    let state_data = (block.state_data & !1) | u8::from(on);
    if block.state_data == state_data {
        return 0;
    }
    let next = Voxel {
        state_data,
        ..block
    };
    usize::from(matches!(chunks.edit(cell.0, cell.1, next), Ok(true)))
}

/// Re-evaluates every network touching `cell`; returns the receivers changed.
pub fn update(chunks: &mut ChunkStreamer, cell: CellKey) -> usize {
    let grid = chunks.grid;
    let neighbors = |c: CellKey| SIDES.map(|d| grid.offset(c.0, c.1, d));
    let here = get(chunks, cell);
    let around = neighbors(cell);
    let mut changed = 0;
    if let Some(rx) = here.filter(|v| matches!(v.id, SIGNAL_LAMP | FUNNEL)) {
        if !around.iter().any(|c| conducts(get(chunks, *c))) {
            changed += set_powered(chunks, cell, rx, false);
        }
    }
    let mut seen = HashSet::new();
    for start in std::iter::once(cell).chain(around) {
        if seen.contains(&start) || !conducts(get(chunks, start)) {
            continue;
        }
        let (mut stack, mut receivers, mut powered) = (vec![start], Vec::new(), false);
        seen.insert(start);
        let mut size = 0;
        while let Some(c) = stack.pop() {
            size += 1;
            let voxel = get(chunks, c).expect("conducting cell is loaded");
            powered |= voxel.id == SWITCH && voxel.state_data & 1 == 1;
            for n in neighbors(c) {
                let other = get(chunks, n);
                if is_receiver(other) {
                    receivers.push(n);
                } else if conducts(other) && size < MAX_NETWORK && seen.insert(n) {
                    stack.push(n);
                }
            }
        }
        for rx in receivers {
            if let Some(voxel) = get(chunks, rx) {
                changed += set_powered(chunks, rx, voxel, powered);
            }
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{simulation::block_ticks::BlockTicks, voxel::chunk::ChunkData};
    use glam::DVec3;

    fn voxel(id: u16, state_data: u8) -> Voxel {
        Voxel {
            id,
            orientation: 0,
            state_data,
        }
    }

    fn run(ticks: &mut BlockTicks, stream: &mut ChunkStreamer) {
        for _ in 0..6 {
            ticks.tick(0.01, stream, DVec3::X * 1000.0);
        }
    }

    #[test]
    fn a_switch_powers_lamps_through_wire_and_turns_them_off() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = stream.grid.cell(DVec3::X * 1000.5);
        stream.seed([(pos, ChunkData::empty())]);
        let mut ticks = BlockTicks::default();
        let lamp = |s: &ChunkStreamer| s.chunks[&pos].get(14, 10, 5);
        stream
            .edit(pos, [14, 10, 5], voxel(SIGNAL_LAMP, 0))
            .unwrap();
        for x in 11..14 {
            stream.edit(pos, [x, 10, 5], voxel(WIRE, 0)).unwrap();
        }
        stream.edit(pos, [10, 10, 5], voxel(SWITCH, 0)).unwrap();
        run(&mut ticks, &mut stream);
        assert_eq!(lamp(&stream).state_data, 0);
        stream.edit(pos, [10, 10, 5], voxel(SWITCH, 1)).unwrap();
        run(&mut ticks, &mut stream);
        assert_eq!(lamp(&stream).state_data, 1);
        assert_eq!(lamp(&stream).emission(), 14);
        // Cutting the wire leaves the lamp dark.
        stream.edit(pos, [12, 10, 5], Voxel::AIR).unwrap();
        run(&mut ticks, &mut stream);
        assert_eq!(lamp(&stream).state_data, 0);
    }

    #[test]
    fn wire_network_opens_doors_and_locks_funnels() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = stream.grid.cell(DVec3::X * 1000.5);
        stream.seed([(pos, ChunkData::empty())]);
        let mut ticks = BlockTicks::default();
        stream.edit(pos, [10, 10, 5], voxel(SWITCH, 0)).unwrap();
        stream.edit(pos, [11, 10, 5], voxel(WIRE, 0)).unwrap();
        stream.edit(pos, [12, 10, 5], voxel(DOOR, 0)).unwrap();
        stream.edit(pos, [11, 11, 5], voxel(FUNNEL, 0)).unwrap();
        run(&mut ticks, &mut stream);
        assert_eq!(stream.chunks[&pos].get(12, 10, 5).state_data & 1, 0);
        assert_eq!(stream.chunks[&pos].get(11, 11, 5).state_data & 1, 0);

        stream.edit(pos, [10, 10, 5], voxel(SWITCH, 1)).unwrap();
        run(&mut ticks, &mut stream);
        assert!(!stream.chunks[&pos].get(12, 10, 5).blocks_movement());
        assert_eq!(stream.chunks[&pos].get(11, 11, 5).state_data & 1, 1);

        stream.edit(pos, [10, 10, 5], voxel(SWITCH, 0)).unwrap();
        run(&mut ticks, &mut stream);
        assert!(stream.chunks[&pos].get(12, 10, 5).blocks_movement());
        assert_eq!(stream.chunks[&pos].get(11, 11, 5).state_data & 1, 0);
    }
}

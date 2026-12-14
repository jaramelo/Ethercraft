//! Enters the interactive window.

use std::{io, path::PathBuf};

use crate::{
    universe::planet::Planet,
    voxel::chunk::{ChunkData, ChunkPos},
};

pub fn play(
    planet: Planet,
    positions: [ChunkPos; 3],
    chunks: [ChunkData; 3],
    seed: u64,
    save_dir: Option<PathBuf>,
    menu: bool,
) -> io::Result<()> {
    let [left, chunk, right] = chunks;
    crate::rendering::window::run(
        planet,
        [
            (positions[0], left),
            (positions[1], chunk),
            (positions[2], right),
        ],
        seed,
        save_dir,
        menu,
    )
    .map_err(|error| io::Error::other(error.to_string()))
}

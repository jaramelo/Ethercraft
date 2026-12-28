//! Brushing suspicious earth and donating pieces to the museum display case.
use super::*;
use crate::archaeology as arch;

impl Game {
    /// Right click on suspicious earth. Returns the voxel it should become
    /// (one more stroke, or air with the find collected), or None when there
    /// is no brush in hand.
    pub fn brush_suspicious(
        &mut self,
        cell: crate::voxel::interaction::Cell,
        voxel: crate::voxel::block::Voxel,
    ) -> Option<crate::voxel::block::Voxel> {
        let stack = self.inventory.slots[self.inventory.selected];
        if stack.count == 0 || stack.id != arch::BRUSH {
            self.vesper.announce(
                "suspicious",
                crate::vesper::Mood::Info,
                "Essa terra está fofa e cheia de pedacinhos... tem coisa enterrada aí. Com picareta você quebra tudo; usa um pincel.",
            );
            return None;
        }
        self.arm_active = 1.0;
        let strokes = voxel.state_data + 1;
        if strokes < arch::STROKES {
            self.sounds.push(crate::audio::Sfx::Click);
            return Some(crate::voxel::block::Voxel { state_data: strokes, ..voxel });
        }
        let hash = crate::core::seed::spatial_seed(
            self.planet.seed,
            0x4152_4348,
            cell.chunk.x * 31 + i64::from(cell.xyz[0]),
            cell.chunk.y * 31 + i64::from(cell.xyz[1]),
            cell.chunk.z * 31 + i64::from(cell.xyz[2]),
        );
        let found = arch::find(hash);
        self.collect_block(found, self.astronaut);
        let at = cell.center(crate::voxel::cubesphere::Grid::new(self.planet.radius_m));
        self.read_strand(at, hash);
        self.progress.xp += 10;
        if self.unearthed(cell) {
            // Its place on the map tells which other shards belong with it.
            self.read_strand(at, crate::core::seed::mix64(hash));
            self.progress.xp += 5;
        }
        self.progress.finds += 1;
        self.sounds.push(crate::audio::Sfx::Pickup);
        self.vesper.announce("find", crate::vesper::Mood::Info, arch::find_line(found));
        Some(crate::voxel::block::Voxel::AIR)
    }

    /// Right click on a display case: donate the held piece, or hear the tally.
    /// Returns the display code the case should now show.
    pub fn use_display_case(&mut self) -> Option<u8> {
        let total = arch::museum_pieces().len();
        let stack = self.inventory.slots[self.inventory.selected];
        let held = if stack.count > 0 { stack.id } else { 0 };
        if !arch::is_museum_piece(held) {
            let have = self.progress.museum.len();
            self.vesper.announce(
                "museum",
                crate::vesper::Mood::Info,
                format!("Museu da Lázaro-09: {have} de {total} peças. Achados, relíquias, códices e artefatos dos clados cabem na vitrine."),
            );
            return None;
        }
        let name = crate::items::definition(held).map_or_else(|| "peça".into(), |d| d.name);
        if self.progress.museum.contains(&held) {
            self.vesper.announce("museum", crate::vesper::Mood::Info, format!("O museu já tem {name}. Guarda essa pra trocar."));
            return None;
        }
        if !self.inventory.consume_selected() {
            return None;
        }
        self.progress.museum.push(held);
        self.progress.xp += 20;
        self.sounds.push(crate::audio::Sfx::Confirm);
        let have = self.progress.museum.len();
        let text = if have == total {
            "Museu completo! Cada pedaço do que a humanidade foi, guardado aqui. A gente fez isso, sabia?".to_string()
        } else {
            format!("{name} na vitrine. Museu: {have} de {total} peças.")
        };
        self.vesper.announce("museum", crate::vesper::Mood::Info, text);
        Some(arch::piece_code(held))
    }
}

//! Pixel-art layers and icons from assets/textures/minetest (CC BY-SA 3.0,
//! see CREDITS.md there). Art is scaled up and ore overlays are composited.
use super::blocks_registry::MaterialDef;
use crate::voxel::block::{
    Voxel, CHEST, COAL_ORE, COPPER_ORE, CROP, CRYSTAL_ORE, DOOR, FENCE, FUNNEL, FURNACE, GLASS,
    GOLD_ORE, LAMP_LAYER, PLANKS, SIGNAL_LAMP, STAIRS, SWITCH, TIN_ORE, WIRE,
};

macro_rules! art {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../assets/textures/minetest/default_",
            $name,
            ".png"
        ))
    };
}

pub struct PixelLayer {
    pub layer: u32,
    pub id: u16,
    base: &'static [u8],
    overlay: Option<&'static [u8]>,
}

pub const FIRST_LAYER: u32 = LAMP_LAYER + 1;
pub const LAST_LAYER: u32 = FIRST_LAYER + 40;
/// First of the 8 progression-P3 bench layers (one per bench, in
/// `fabrication::BENCHES` order).
const BENCHES_LAYER: u32 = FIRST_LAYER + 33;
pub const FURNACE_TOP: u32 = FIRST_LAYER + 7;
pub const CHEST_TOP: u32 = FIRST_LAYER + 8;
const IRON_LAYER: u32 = 4;
const CROP_LAYER: u32 = FIRST_LAYER + 9;
const SWITCH_LAYER: u32 = FIRST_LAYER + 13;
const SWITCH_ON: u32 = FIRST_LAYER + 14;
const WIRE_LAYER: u32 = FIRST_LAYER + 15;
const SIGNAL_LAYER: u32 = FIRST_LAYER + 16;
const FUNNEL_LAYER: u32 = FIRST_LAYER + 17;
pub const GLASS_LAYER: u32 = FIRST_LAYER + 18;
const WOOD_LAYER: u32 = FIRST_LAYER + 19;
const COBBLE_LAYER: u32 = FIRST_LAYER + 20;
const DOOR_LAYER: u32 = FIRST_LAYER + 21;
const BENCH_LAYER: u32 = FIRST_LAYER + 22;
const FORGE_LAYER: u32 = FIRST_LAYER + 23;
const BED_LAYER: u32 = FIRST_LAYER + 24;
const BED_TOP: u32 = FIRST_LAYER + 25;
const BIOLUM_LAMP_LAYER: u32 = FIRST_LAYER + 26;
const FLESH_LAYER: u32 = FIRST_LAYER + 27;
const BONE_LAYER: u32 = FIRST_LAYER + 28;
pub const STAINED_GLASS_LAYER: u32 = FIRST_LAYER + 29;
const SACRED_BRONZE_LAYER: u32 = FIRST_LAYER + 30;
const BOOKSHELF_LAYER: u32 = FIRST_LAYER + 31;
const HEARTWOOD_LAYER: u32 = FIRST_LAYER + 32;

const fn ore(layer: u32, id: u16, overlay: &'static [u8]) -> PixelLayer {
    PixelLayer {
        layer,
        id,
        base: art!("stone"),
        overlay: Some(overlay),
    }
}

const fn over(layer: u32, id: u16, base: &'static [u8], overlay: &'static [u8]) -> PixelLayer {
    PixelLayer {
        layer,
        id,
        base,
        overlay: Some(overlay),
    }
}

const fn plain(layer: u32, id: u16, base: &'static [u8]) -> PixelLayer {
    PixelLayer {
        layer,
        id,
        base,
        overlay: None,
    }
}

static LAYERS: [PixelLayer; 42] = [
    ore(IRON_LAYER, 20, art!("mineral_iron")),
    ore(FIRST_LAYER, COAL_ORE, art!("mineral_coal")),
    ore(FIRST_LAYER + 1, COPPER_ORE, art!("mineral_copper")),
    ore(FIRST_LAYER + 2, TIN_ORE, art!("mineral_tin")),
    ore(FIRST_LAYER + 3, GOLD_ORE, art!("mineral_gold")),
    ore(FIRST_LAYER + 4, CRYSTAL_ORE, art!("mineral_diamond")),
    plain(FIRST_LAYER + 5, FURNACE, art!("furnace_front")),
    plain(FIRST_LAYER + 6, CHEST, art!("chest_front")),
    plain(FURNACE_TOP, FURNACE, art!("furnace_top")),
    plain(CHEST_TOP, CHEST, art!("chest_top")),
    over(CROP_LAYER, CROP, art!("dirt"), art!("sapling")),
    over(CROP_LAYER + 1, CROP, art!("dirt"), art!("sapling")),
    over(CROP_LAYER + 2, CROP, art!("dirt"), art!("papyrus")),
    over(CROP_LAYER + 3, CROP, art!("dirt"), art!("apple")),
    plain(SWITCH_LAYER, SWITCH, art!("coal_block")),
    over(SWITCH_ON, SWITCH, art!("coal_block"), art!("mineral_mese")),
    over(WIRE_LAYER, WIRE, art!("coal_block"), art!("mineral_copper")),
    over(SIGNAL_LAYER, SIGNAL_LAMP, art!("obsidian"), art!("glass")),
    over(FUNNEL_LAYER, FUNNEL, art!("cobble"), art!("ladder_wood")),
    plain(GLASS_LAYER, GLASS, art!("glass")),
    plain(WOOD_LAYER, PLANKS, art!("wood")),
    plain(COBBLE_LAYER, STAIRS, art!("cobble")),
    over(DOOR_LAYER, DOOR, art!("wood"), art!("ladder_wood")),
    over(
        BENCH_LAYER,
        crate::voxel::block::WORKBENCH,
        art!("wood"),
        art!("ladder_wood"),
    ),
    over(
        FORGE_LAYER,
        crate::voxel::block::FORGE,
        art!("furnace_top"),
        art!("mineral_iron"),
    ),
    plain(BED_LAYER, crate::voxel::block::BED, art!("wood")),
    plain(BED_TOP, crate::voxel::block::BED, art!("snow")),
    over(
        BIOLUM_LAMP_LAYER,
        crate::voxel::block::BIOLUM_LAMP,
        art!("obsidian"),
        art!("mineral_mese"),
    ),
    plain(FLESH_LAYER, crate::voxel::block::FLESH_TISSUE, art!("dirt")),
    plain(
        BONE_LAYER,
        crate::voxel::block::OSSIFIED_BONE,
        art!("stone"),
    ),
    plain(
        STAINED_GLASS_LAYER,
        crate::voxel::block::STAINED_GLASS,
        art!("glass"),
    ),
    over(
        SACRED_BRONZE_LAYER,
        crate::voxel::block::SACRED_BRONZE,
        art!("stone"),
        art!("mineral_gold"),
    ),
    plain(
        BOOKSHELF_LAYER,
        crate::voxel::block::BOOKSHELF,
        art!("wood"),
    ),
    over(
        HEARTWOOD_LAYER,
        crate::voxel::block::HEARTWOOD_AMBER,
        art!("wood"),
        art!("mineral_mese"),
    ),
    // Progression P3 benches: composed and tinted in `render`.
    over(BENCHES_LAYER, crate::fabrication::CHEM_BENCH, art!("obsidian"), art!("glass")),
    over(BENCHES_LAYER + 1, crate::fabrication::SUIT_STATION, art!("coal_block"), art!("ladder_wood")),
    over(BENCHES_LAYER + 2, crate::fabrication::ELECTRONICS_BENCH, art!("obsidian"), art!("mineral_copper")),
    over(BENCHES_LAYER + 3, crate::fabrication::REFINERY, art!("furnace_side"), art!("glass")),
    over(BENCHES_LAYER + 4, crate::fabrication::SUPERALLOY_STATION, art!("furnace_top"), art!("mineral_diamond")),
    over(BENCHES_LAYER + 5, crate::fabrication::ISOTOPE_LAB, art!("obsidian"), art!("mineral_mese")),
    over(BENCHES_LAYER + 6, crate::fabrication::SALVAGE_JUMP, art!("stone"), art!("mineral_iron")),
    over(BENCHES_LAYER + 7, crate::fabrication::MASTER_FABRICATOR, art!("obsidian"), art!("mineral_gold")),
];

/// Tint of each P3 bench layer: identifies the bench at a glance.
const BENCH_TINTS: [[u32; 3]; 8] = [
    [120, 230, 215], // química: verde-água
    [250, 170, 90],  // trajes: laranja de lona
    [130, 240, 140], // eletrônica: verde de placa
    [150, 210, 255], // refinaria: azul de vidro
    [200, 205, 225], // superligas: aço azulado
    [170, 255, 120], // isótopos: verde radioativo
    [230, 150, 110], // salvamento: ferrugem
    [255, 215, 140], // mestre: ouro
];

pub(super) fn decode(bytes: &[u8]) -> (usize, Vec<u8>) {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().expect("bundled art header");
    let mut raw = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut raw).expect("bundled art pixels");
    raw.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw,
        png::ColorType::Rgb => raw
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => raw
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
        png::ColorType::Indexed => unreachable!("expanded by the decoder"),
    };
    (info.width as usize, rgba)
}

fn nearest(width: usize, rgba: &[u8], size: usize) -> Vec<u8> {
    let mut out = vec![0; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let from = (y * width / size * width + x * width / size) * 4;
            out[(y * size + x) * 4..][..4].copy_from_slice(&rgba[from..from + 4]);
        }
    }
    out
}

fn scaled(bytes: &[u8], size: usize) -> Vec<u8> {
    let (width, rgba) = decode(bytes);
    nearest(width, &rgba, size)
}

/// RGBA rows for a texture-array layer, or None if it is not pixel art.
pub fn render(index: u32) -> Option<Vec<u8>> {
    let layer = LAYERS.iter().find(|l| l.layer == index)?;
    let size = super::blocks_textures::TEX_SIZE as usize;
    let mut pixels = scaled(layer.base, size);
    if let Some(overlay) = layer.overlay {
        let top = scaled(overlay, size);
        for (p, o) in pixels.chunks_exact_mut(4).zip(top.chunks_exact(4)) {
            let a = u32::from(o[3]);
            for c in 0..3 {
                p[c] = ((u32::from(o[c]) * a + u32::from(p[c]) * (255 - a)) / 255) as u8;
            }
            p[3] = 255;
        }
    }
    if (BENCHES_LAYER..BENCHES_LAYER + 8).contains(&index) {
        // Bench: tinted body with a bright control-panel border.
        let tint = BENCH_TINTS[(index - BENCHES_LAYER) as usize];
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % size) * 16 / size.max(16), (i / size) * 16 / size.max(16));
            let border = x == 0 || x == 15 || y == 0 || y == 15;
            let panel = y == 2 && (3..=12).contains(&x);
            for c in 0..3 {
                let base = u32::from(p[c]);
                p[c] = if panel {
                    tint[c].min(255) as u8
                } else if border {
                    (tint[c] * 2 / 5) as u8
                } else {
                    (base * tint[c] / 255).min(255) as u8
                };
            }
            p[3] = 255;
        }
    } else if index == BED_TOP {
        // Two-tone quilted bunk: crisp ivory pillow band and slate-blue blanket.
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let y = i / size;
            if y < size / 4 {
                p[0] = (u32::from(p[0]) * 245 / 255) as u8;
                p[1] = (u32::from(p[1]) * 240 / 255) as u8;
                p[2] = (u32::from(p[2]) * 228 / 255) as u8;
            } else {
                p[0] = (u32::from(p[0]) * 78 / 255) as u8;
                p[1] = (u32::from(p[1]) * 126 / 255) as u8;
                p[2] = (u32::from(p[2]) * 168 / 255) as u8;
            }
        }
    } else if index == BIOLUM_LAMP_LAYER {
        // Living spore lantern: dark frame around a glowing turquoise-emerald core.
        for p in pixels.chunks_exact_mut(4) {
            let bright = u32::from(p[0]) + u32::from(p[1]) > 220;
            if bright {
                p[0] = 64;
                p[1] = 235;
                p[2] = 205;
            } else {
                p[0] = (u32::from(p[0]) * 3 / 4) as u8;
                p[1] = (u32::from(p[1]) + 28).min(255) as u8;
                p[2] = (u32::from(p[2]) + 36).min(255) as u8;
            }
        }
    } else if index == FLESH_LAYER {
        // Striated myoglobin muscle fibers with pale fascia and dark arterial capillaries.
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % size, i / size);
            let wave = (x as f32 * 0.34 + (y as f32 * 0.22).sin() * 2.4).sin() * 0.5 + 0.5;
            let fascia = wave > 0.88;
            let vein = ((x.wrapping_mul(5) ^ y.wrapping_mul(11)) % 29) == 0;
            let grain = (u32::from(p[0]) + u32::from(p[1])) as f32 / 510.0;
            if fascia {
                p[0] = (212.0 * (0.8 + grain * 0.25)).min(255.0) as u8;
                p[1] = (152.0 * (0.8 + grain * 0.25)).min(255.0) as u8;
                p[2] = (146.0 * (0.8 + grain * 0.25)).min(255.0) as u8;
            } else if vein {
                p[0] = 88;
                p[1] = 18;
                p[2] = 26;
            } else {
                p[0] = (158.0 * (0.68 + grain * 0.45)).min(255.0) as u8;
                p[1] = (38.0 * (0.65 + grain * 0.45)).min(255.0) as u8;
                p[2] = (46.0 * (0.65 + grain * 0.45)).min(255.0) as u8;
            }
            p[3] = 255;
        }
    } else if index == BONE_LAYER {
        // Calcified ivory hydroxyapatite plates with trabecular marrow pores.
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i % size, i / size);
            let pore = ((x / 4).wrapping_mul(17) ^ (y / 4).wrapping_mul(31)) % 19 == 0;
            let grain = u32::from(p[0]) as f32 / 255.0;
            if pore {
                p[0] = 166;
                p[1] = 148;
                p[2] = 128;
            } else {
                p[0] = (228.0 * (0.82 + grain * 0.20)).min(255.0) as u8;
                p[1] = (220.0 * (0.82 + grain * 0.20)).min(255.0) as u8;
                p[2] = (198.0 * (0.80 + grain * 0.20)).min(255.0) as u8;
            }
            p[3] = 255;
        }
    } else if index == STAINED_GLASS_LAYER {
        // Cathedral leaded stained glass: lead muntins + ruby, sapphire, amber & emerald panes,
        // with small aperture cutouts so cathedral interiors catch shafts of sky light.
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = (
                (i % size) * 16 / size.max(16),
                (i / size) * 16 / size.max(16),
            );
            let lead = x == 0 || x == 15 || y == 0 || y == 15 || x == 8 || y == 8 || (x + y) == 15;
            if lead {
                p[0] = 38;
                p[1] = 40;
                p[2] = 46;
                p[3] = 255;
            } else {
                let pane = ((x / 4) * 3 + (y / 4) * 5) % 4;
                let rgb = match pane {
                    0 => [210_u8, 48, 68],
                    1 => [48, 108, 224],
                    2 => [236, 182, 52],
                    _ => [46, 178, 122],
                };
                p[0] = rgb[0];
                p[1] = rgb[1];
                p[2] = rgb[2];
                p[3] = if (x + y) % 5 == 0 { 0 } else { 255 };
            }
        }
    } else if index == SACRED_BRONZE_LAYER {
        // Burnished liturgical bronze with embossed cross/border relief.
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = (
                (i % size) * 16 / size.max(16),
                (i / size) * 16 / size.max(16),
            );
            let border = x == 1 || x == 14 || y == 1 || y == 14;
            let motif = (x == 7 || x == 8) && (3..=12).contains(&y)
                || (y == 5 || y == 6) && (4..=11).contains(&x);
            if motif {
                p[0] = 242;
                p[1] = 204;
                p[2] = 96;
            } else if border {
                p[0] = 118;
                p[1] = 84;
                p[2] = 38;
            } else {
                p[0] = (u32::from(p[0]) * 185 / 255 + 42).min(255) as u8;
                p[1] = (u32::from(p[1]) * 142 / 255 + 28).min(255) as u8;
                p[2] = (u32::from(p[2]) * 68 / 255 + 14).min(255) as u8;
            }
            p[3] = 255;
        }
    } else if index == BOOKSHELF_LAYER {
        // Two shelves of leather-bound codices inside an oak frame.
        for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = (
                (i % size) * 16 / size.max(16),
                (i / size) * 16 / size.max(16),
            );
            let frame = x == 0 || x == 15 || y <= 1 || y == 7 || y == 8 || y >= 14;
            if !frame {
                let spine = x / 2;
                let top_gap = y == 2 && spine % 3 == 1;
                if top_gap {
                    p[0] = 28;
                    p[1] = 22;
                    p[2] = 18;
                } else {
                    let book_col = match (spine + (y / 8) * 3) % 5 {
                        0 => [156_u8, 46, 42],
                        1 => [44, 78, 128],
                        2 => [124, 92, 44],
                        3 => [52, 108, 72],
                        _ => [102, 52, 98],
                    };
                    let clasp = y == 4 || y == 11;
                    p[0] = if clasp { 222 } else { book_col[0] };
                    p[1] = if clasp { 188 } else { book_col[1] };
                    p[2] = if clasp { 84 } else { book_col[2] };
                }
            }
            p[3] = 255;
        }
    } else if index == HEARTWOOD_LAYER {
        // Warm amber bioluminescent sap veins inside Colossal Tree heartwood.
        for p in pixels.chunks_exact_mut(4) {
            let bright = u32::from(p[0]) + u32::from(p[1]) > 235;
            if bright {
                p[0] = 255;
                p[1] = 196;
                p[2] = 68;
            } else {
                p[0] = (u32::from(p[0]) * 4 / 5 + 32).min(255) as u8;
                p[1] = (u32::from(p[1]) * 3 / 5 + 16).min(255) as u8;
                p[2] = (u32::from(p[2]) / 2 + 8).min(255) as u8;
            }
            p[3] = 255;
        }
    }
    Some(pixels)
}

/// Per-texel vein mask (0..255) of an ore layer: the alpha of its mineral
/// overlay on stone. None for every layer that is not an ore.
pub fn ore_mask(index: u32) -> Option<Vec<u8>> {
    let layer = LAYERS.iter().find(|l| {
        l.layer == index
            && matches!(
                l.id,
                20 | COAL_ORE | COPPER_ORE | TIN_ORE | GOLD_ORE | CRYSTAL_ORE
            )
    })?;
    let size = super::blocks_textures::TEX_SIZE as usize;
    let top = scaled(layer.overlay?, size);
    Some(top.chunks_exact(4).map(|p| p[3]).collect())
}

/// Texture for a face when it depends on the block's state or the side.
pub fn face_layer(voxel: Voxel, top: bool) -> Option<u32> {
    let on = voxel.state_data & 1 == 1;
    match voxel.id {
        FURNACE if top => Some(FURNACE_TOP),
        CHEST if top => Some(CHEST_TOP),
        crate::voxel::block::BOOKSHELF if top => Some(WOOD_LAYER),
        crate::voxel::block::BED => Some(if top { BED_TOP } else { BED_LAYER }),
        CROP => Some(CROP_LAYER + u32::from(voxel.state_data.min(3))),
        SWITCH if on => Some(SWITCH_ON),
        SIGNAL_LAMP if on => Some(LAMP_LAYER),
        _ => None,
    }
}

pub fn layer_id(index: u32) -> Option<u16> {
    LAYERS.iter().find(|l| l.layer == index).map(|l| l.id)
}

pub fn material(id: u16) -> Option<MaterialDef> {
    let (layer, name, category, hardness) = match id {
        COAL_ORE => (FIRST_LAYER, "Minério de Carvão", "Ore_Vein", 2.5),
        COPPER_ORE => (FIRST_LAYER + 1, "Minério de Cobre", "Ore_Vein", 3.5),
        TIN_ORE => (FIRST_LAYER + 2, "Minério de Estanho", "Ore_Vein", 3.0),
        GOLD_ORE => (FIRST_LAYER + 3, "Minério de Ouro", "Ore_Vein", 3.0),
        CRYSTAL_ORE => (FIRST_LAYER + 4, "Veio de Cristal", "Ore_Vein", 9.0),
        FURNACE => (FIRST_LAYER + 5, "Fornalha", "Station", 4.0),
        CHEST => (FIRST_LAYER + 6, "Baú", "Station", 2.0),
        CROP => (CROP_LAYER, "Semente nativa", "Crop", 0.2),
        SWITCH => (SWITCH_LAYER, "Interruptor", "Automation", 2.0),
        WIRE => (WIRE_LAYER, "Fio de cobre", "Automation", 1.0),
        SIGNAL_LAMP => (SIGNAL_LAYER, "Lâmpada de sinal", "Automation", 1.0),
        FUNNEL => (FUNNEL_LAYER, "Funil", "Station", 3.0),
        GLASS => (GLASS_LAYER, "Vidro", "Construção", 0.5),
        PLANKS => (WOOD_LAYER, "Tábuas", "Construção", 1.5),
        FENCE => (WOOD_LAYER, "Cerca", "Construção", 1.5),
        STAIRS => (COBBLE_LAYER, "Escada de pedra", "Construção", 2.0),
        DOOR => (DOOR_LAYER, "Porta", "Construção", 1.5),
        crate::voxel::block::WORKBENCH => (BENCH_LAYER, "Bancada de Montagem", "Station", 2.0),
        crate::voxel::block::FORGE => (FORGE_LAYER, "Forja de Ligas", "Station", 5.0),
        crate::fabrication::BENCH_FIRST..=crate::fabrication::BENCH_LAST => {
            let (_, _, name, _) = crate::fabrication::bench(id).expect("bench in range");
            (BENCHES_LAYER + u32::from(id - crate::fabrication::BENCH_FIRST), *name, "Station", 4.0)
        }
        crate::voxel::block::BED => (BED_TOP, "Leito de abrigo", "Construção", 1.2),
        crate::voxel::block::BIOLUM_LAMP => {
            (BIOLUM_LAMP_LAYER, "Biolâmpada de esporos", "Light", 0.8)
        }
        crate::voxel::block::FLESH_TISSUE => {
            (FLESH_LAYER, "Tecido Miogênico Quimera", "Biomassa", 0.6)
        }
        crate::voxel::block::OSSIFIED_BONE => {
            (BONE_LAYER, "Matriz Óssea Calcificada", "Biomassa", 3.4)
        }
        crate::voxel::block::STAINED_GLASS => {
            (STAINED_GLASS_LAYER, "Vitral Litúrgico", "Construção", 1.2)
        }
        crate::voxel::block::SACRED_BRONZE => {
            (SACRED_BRONZE_LAYER, "Bronze Litúrgico", "Construção", 3.8)
        }
        crate::voxel::block::BOOKSHELF => (BOOKSHELF_LAYER, "Estante de Códices", "Estações", 1.4),
        crate::voxel::block::HEARTWOOD_AMBER => {
            (HEARTWOOD_LAYER, "Âmbar de Seiva Colossal", "Light", 2.2)
        }
        _ => return None,
    };
    Some(MaterialDef {
        id,
        name: name.to_owned(),
        category: category.to_owned(),
        hardness,
        melting_point: 1_400.0,
        roughness: 0.85,
        metallic: if id == crate::voxel::block::SACRED_BRONZE {
            0.8
        } else {
            0.1
        },
        emission: if matches!(
            id,
            crate::voxel::block::BIOLUM_LAMP | crate::voxel::block::HEARTWOOD_AMBER
        ) {
            1.0
        } else {
            0.0
        },
        corrosive_resistance: 0.5,
        texture_index: layer,
    })
}

/// Flat icon for a tool, resource or food that has authored art.
pub fn icon(id: u16, size: usize) -> Option<egui::ColorImage> {
    use crate::tools as t;
    let bytes: &[u8] = match id {
        500 => art!("tool_stonepick"),
        501 => art!("tool_stoneshovel"),
        502 => art!("tool_stoneaxe"),
        510 => art!("tool_steelpick"),
        511 => art!("tool_steelshovel"),
        512 => art!("tool_steelaxe"),
        520 => art!("tool_diamondpick"),
        503 => art!("tool_stonesword"),
        513 => art!("tool_steelsword"),
        523 => art!("tool_diamondsword"),
        t::COAL_LUMP => art!("coal_lump"),
        t::COPPER_LUMP => art!("copper_lump"),
        t::TIN_LUMP => art!("tin_lump"),
        t::GOLD_LUMP => art!("gold_lump"),
        t::IRON_LUMP => art!("iron_lump"),
        t::CRYSTAL => art!("diamond"),
        t::IRON_INGOT => art!("steel_ingot"),
        t::COPPER_INGOT => art!("copper_ingot"),
        t::TIN_INGOT => art!("tin_ingot"),
        t::GOLD_INGOT => art!("gold_ingot"),
        t::BRONZE_INGOT => art!("bronze_ingot"),
        t::FRUIT | t::ROAST => art!("apple"),
        _ if crate::orchard::sapling_slot(id).is_some() => art!("sapling"),
        _ => return None,
    };
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [size, size],
        &scaled(bytes, size),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layer_decodes_opaque_at_the_array_size() {
        let size = super::super::blocks_textures::TEX_SIZE as usize;
        for layer in &LAYERS {
            let pixels = render(layer.layer).unwrap();
            assert_eq!(pixels.len(), size * size * 4);
            // Glass and liturgical stained glass keep their cutout alpha.
            assert_eq!(
                pixels.chunks_exact(4).all(|p| p[3] == 255),
                layer.layer != GLASS_LAYER && layer.layer != STAINED_GLASS_LAYER
            );
        }
    }

    #[test]
    fn every_good_with_art_has_visible_pixels() {
        for (id, _, _) in crate::tools::GOODS {
            if let Some(icon) = icon(id, 32) {
                assert!(icon.pixels.iter().any(|p| p.a() == 255), "{id}");
            }
        }
    }
}

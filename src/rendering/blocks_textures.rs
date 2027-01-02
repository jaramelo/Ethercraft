//! Procedural texture array for voxel materials.
//!
//! Instead of a texture *atlas* (which bleeds mipmapping between tiles), the
//! engine builds a `texture_2d_array`: every material id owns one dedicated
//! 64×64 RGBA layer whose pattern is synthesized at startup from its
//! structural class and a deterministic per-id seed. Style palette:
//!
//! 0 titânio riscado · 1 aço oxidado · 2 basalto puro · 3 regolito
//! 4 minério (veios de ferro) · 5 folha de gelo · 6 cristal · 7 lodo tóxico
//! 8 tar criogênico · 9 regolito férrico · 10 rocha vulcânica (físsures)
//! 11 basalto estufado · 12 sediment compactado · 13 casca irradiada
//! 14+ um por id do catálogo, no estilo de sua classe estrutural.
use crate::core::seed::mix64;
use crate::rendering::blocks_registry::DynamicBlockRegistry;
use crate::rendering::scene::voxel_color;
use crate::universe::biome::{Biome, BiomeClass};

/// 64×64 RGBA8 por camada.
pub const TEX_SIZE: u32 = 64;

/// Number of fixed style layers before the per-catalog-id layers.
pub const FIXED_LAYERS: u32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureStyle {
    ScratchedMetal,
    CorrodedSteel,
    BasaltRock,
    RegolithDust,
    OreVein,
    IceSheet,
    CrystalSilica,
    ToxicMud,
    TarSludge,
    FerricDust,
    VolcanicRock,
    ScorchedBasalt,
    CompactedSediment,
    RadiatedGrit,
    OrganicTurf,
}

impl TextureStyle {
    /// Structural class → style for synthesized catalog layers.
    pub fn for_class(class: BiomeClass) -> Self {
        match class {
            BiomeClass::HydrocarbonWorld => Self::TarSludge,
            BiomeClass::MetallicWorld => Self::CorrodedSteel,
            BiomeClass::OceanIceWorld => Self::IceSheet,
            BiomeClass::VolcanicWorld => Self::VolcanicRock,
            BiomeClass::CryoVolatileWorld => Self::IceSheet,
            BiomeClass::TidalLockedWorld => Self::ScorchedBasalt,
            BiomeClass::HyperAridWorld => Self::RegolithDust,
            BiomeClass::DenseAtmosphereWorld => Self::CompactedSediment,
            BiomeClass::RadiationWorld => Self::RadiatedGrit,
            BiomeClass::ExoticBiosphere => Self::OrganicTurf,
        }
    }

    /// Texture layer for a material id, straight from the registry contract.
    /// Kept as a named accessor so call sites can't drift from the RON.
    #[allow(dead_code)]
    pub fn layer_for(id: u16, registry: &DynamicBlockRegistry) -> u32 {
        registry.get(id).texture_index
    }

    fn base(id: u16) -> [f32; 3] {
        // Harmonized with the vertex-color palette used by the far ring.
        if let Some(biome) = Biome::from_surface_id(id) {
            return biome.color_rgb();
        }
        voxel_color(id)
    }
}

/// Renders all texture layers, indexed the same way the mesher indexes them
/// (`TextureStyle::layer_for`). Returns packed RGBA rows per layer.
/// First texture layer of the plant genome colors: 8 barks, then 16 leaves.
pub const PLANT_FIRST_LAYER: u32 = super::spring_blocks::LAST_LAYER + 1;
pub const PLANT_LAST_LAYER: u32 =
    PLANT_FIRST_LAYER + 8 + crate::universe::plant_genome::LEAF_COLORS.len() as u32 - 1;

fn plant_layer(index: u32) -> Option<Vec<u8>> {
    use crate::universe::plant_genome::{BARK_COLORS, LEAF_COLORS};
    let offset = index.checked_sub(PLANT_FIRST_LAYER)? as usize;
    let seed = 0x7EE0 + offset as u32;
    if offset < 8 {
        return Some(super::pixel_art::wood(BARK_COLORS[offset].1, seed, false));
    }
    let leaf_idx = offset - 8;
    let tint = LEAF_COLORS.get(leaf_idx)?.1;
    let blossom = (16..18).contains(&leaf_idx);
    let biolum = leaf_idx >= 18;
    Some(if blossom {
        // Flowering canopy: soft green leaves under petals of the tint.
        super::pixel_art::leaves([0.36, 0.55, 0.30], seed, Some(tint.map(|c| (c * 1.2).min(1.0))), false)
    } else {
        super::pixel_art::leaves(tint, seed, None, biolum)
    })
}

/// Ring (top/bottom) faces of logs, one per bark palette, after every other layer.
pub fn log_top_first() -> u32 {
    super::building_blocks::last_layer() + 1
}

pub fn is_log_top(index: u32) -> bool {
    (log_top_first()..log_top_first() + 8).contains(&index)
}

/// Side faces of vegetated surfaces: substrate with a ragged band of turf
/// falling over the top edge, like grass blocks. Compactly indexed over `28`
/// plus every vegetated biome in `CATALOG` (`30..=269`).
pub const TURF_SIDE_FIRST: u32 = PLANT_LAST_LAYER + 1;

/// Every grass-block id (vegetated turf surfaces).
pub fn grass_ids() -> &'static [u16] {
    vegetated_turf_ids()
}

fn vegetated_turf_ids() -> &'static [u16] {
    use std::sync::OnceLock;
    static IDS: OnceLock<Vec<u16>> = OnceLock::new();
    IDS.get_or_init(|| {
        let mut ids = vec![28_u16];
        for def in crate::universe::biome::CATALOG.iter() {
            if def.id < 30 {
                continue;
            }
            if let Some(biome) = crate::universe::biome::Biome::from_surface_id(def.id) {
                let vegetated = crate::universe::species::life_biome(biome)
                    || matches!(
                        biome.class(),
                        BiomeClass::ExoticBiosphere | BiomeClass::DenseAtmosphereWorld
                    );
                if vegetated {
                    ids.push(def.id);
                }
            }
        }
        ids
    })
}

pub fn turf_side_last() -> u32 {
    TURF_SIDE_FIRST + vegetated_turf_ids().len() as u32 - 1
}

pub fn turf_side_id(layer: u32) -> Option<u16> {
    let offset = layer.checked_sub(TURF_SIDE_FIRST)? as usize;
    vegetated_turf_ids().get(offset).copied()
}

/// Side layer of a surface id, when that surface carries vegetation.
pub fn turf_side_layer(id: u16) -> Option<u32> {
    vegetated_turf_ids()
        .iter()
        .position(|&entry| entry == id)
        .map(|pos| TURF_SIDE_FIRST + pos as u32)
}

/// Top layer index of a surface id (where the turf itself is rendered).
fn turf_top_layer(id: u16) -> u32 {
    if id == 28 {
        14
    } else if id >= 160 {
        146 + u32::from(id - 160)
    } else if id >= 140 {
        118 + u32::from(id - 140)
    } else {
        FIXED_LAYERS + u32::from(id.saturating_sub(30))
    }
}

fn turf_side_art(index: u32, registry: &DynamicBlockRegistry) -> Option<Vec<u8>> {
    let id = turf_side_id(index)?;
    let offset = index - TURF_SIDE_FIRST;
    // Reuse the exact top art, so the band matches the ground it hangs from.
    let (style, top_id, seed) = style_source(turf_top_layer(id), registry);
    // The band is the top art itself, so it reads as the same grass.
    let turf = super::pixel_art::layer(style, TextureStyle::base(top_id), seed);
    let substrate = crate::universe::biome::Biome::from_surface_id(id)
        .map_or(26, |biome| biome.class().substrate_id());
    // Lush biospheres use warm earthy loam on exposed step sides rather than
    // cold slate so terraced hillsides read as soil beneath sward.
    let soil_id = if offset > 0 && substrate == 28 {
        26
    } else {
        substrate
    };
    let mut soil = super::pixel_art::layer(
        TextureStyle::CompactedSediment,
        TextureStyle::base(soil_id),
        0x5011 + u32::from(id),
    );
    if offset > 0 && soil_id == 26 {
        for p in soil.chunks_exact_mut(4) {
            p[0] = (f32::from(p[0]) * 1.06).min(255.0) as u8;
            p[1] = (f32::from(p[1]) * 0.94) as u8;
            p[2] = (f32::from(p[2]) * 0.78) as u8;
        }
    }
    let mut pixels = soil;
    let size = TEX_SIZE;
    for x in 0..size {
        let depth = turf_fringe_depth(index, x);
        for y in 0..depth.min(size) {
            let i = ((y * size + x) * 4) as usize;
            pixels[i..i + 4].copy_from_slice(&turf[i..i + 4]);
            // Root tips cast a narrow shadow; the soil remains opaque below.
            let tip = (depth - 1 - y) as f32;
            let shade = 0.72 + 0.28 * (tip / 3.0).min(1.0);
            for c in 0..3 {
                pixels[i + c] = (f32::from(pixels[i + c]) * shade).round() as u8;
            }
        }
    }
    Some(pixels)
}

/// 4–12 texels at the manual's 32 px scale, doubled for our 64 px art.
/// Periodic broad lobes avoid an independent sawtooth at every column.
fn turf_fringe_depth(layer: u32, x: u32) -> u32 {
    use std::f32::consts::TAU;
    // Whole 32-px art pixels: the edge must not split a logical pixel.
    let x = (x % TEX_SIZE) & !1;
    let u = x as f32 / TEX_SIZE as f32;
    let phase = (mix64(u64::from(layer)) & 65535) as f32 / 65535.0 * TAU;
    let wave = (TAU * u + phase).sin() * 4.4 + (TAU * 3.0 * u + phase).cos() * 2.8;
    let jitter = (mix64(u64::from(x) ^ (u64::from(layer) << 32)) % 3) as f32;
    let depth = (15.0 + wave + jitter * 2.0).round().clamp(8.0, 26.0) as u32;
    depth & !1
}

pub fn build_layers(registry: &DynamicBlockRegistry) -> Vec<Vec<u8>> {
    let count = registry.layer_count() as usize;
    let mut layers = Vec::with_capacity(count);
    for index in 0..u32::try_from(count).expect("modest layer count") {
        if let Some(pixels) = turf_side_art(index, registry) {
            layers.push(pixels);
            continue;
        }
        if is_log_top(index) {
            let bark = crate::universe::plant_genome::BARK_COLORS[(index - log_top_first()) as usize].1;
            layers.push(super::pixel_art::wood(bark, index, true));
            continue;
        }
        if let Some(pixels) = plant_layer(index) {
            layers.push(pixels);
            continue;
        }
        if let Some(pixels) = super::rock_blocks::art(index) {
            layers.push(pixels);
            continue;
        }
        if let Some(pixels) = super::spring_blocks::art(index) {
            layers.push(pixels);
            continue;
        }
        if let Some(pixels) = super::compendium_art::art(index) {
            layers.push(pixels);
            continue;
        }
        if let Some(pixels) = super::building_blocks::art(index) {
            layers.push(pixels);
            continue;
        }
        if let Some(pixels) = super::ground_cover::art(index) {
            layers.push(pixels);
            continue;
        }
        if let Some(pixels) = super::blocks_pixel::render(index) {
            layers.push(pixels);
            continue;
        }
        if index == crate::voxel::block::LAMP_LAYER {
            let mut pixels = vec![255_u8; (TEX_SIZE * TEX_SIZE * 4) as usize];
            for y in 0..TEX_SIZE {
                for x in 0..TEX_SIZE {
                    let edge = x.min(y).min(TEX_SIZE - 1 - x).min(TEX_SIZE - 1 - y) as f32
                        / TEX_SIZE as f32;
                    let glow = (edge * 5.0).min(1.0) * 0.75
                        + tile_noise(index * 7, x as f32, y as f32, 6) * 0.25;
                    let i = ((y * TEX_SIZE + x) * 4) as usize;
                    for (c, base) in [1.0, 0.72, 0.30].into_iter().enumerate() {
                        pixels[i + c] = (base * glow * 255.0).clamp(0.0, 255.0) as u8;
                    }
                }
            }
            layers.push(pixels);
            continue;
        }
        if index >= crate::universe::liquid::FIRST_LAYER {
            let liquid = crate::universe::liquid::LIQUIDS
                [(index - crate::universe::liquid::FIRST_LAYER) as usize];
            let mut pixels = vec![255_u8; (TEX_SIZE * TEX_SIZE * 4) as usize];
            for y in 0..TEX_SIZE {
                for x in 0..TEX_SIZE {
                    let wave = tile_noise(index * 7, x as f32, y as f32, 4) * 0.6
                        + tile_noise(index * 13, x as f32, y as f32, 12) * 0.4;
                    let i = ((y * TEX_SIZE + x) * 4) as usize;
                    for c in 0..3 {
                        pixels[i + c] =
                            (liquid.rgb[c] * (0.72 + wave * 0.56) * 255.0).clamp(0.0, 255.0) as u8;
                    }
                }
            }
            layers.push(pixels);
            continue;
        }
        if (138..=145).contains(&index) {
            let bark = index < 142;
            let variant = (if bark { index - 138 } else { index - 142 }) as usize;
            let tint = if bark {
                crate::universe::species::BARK_PALETTES[variant]
            } else {
                crate::universe::species::LEAF_PALETTES[variant]
            };
            let seed = 0x5BEC + index;
            layers.push(if bark {
                super::pixel_art::wood(tint, seed, false)
            } else {
                // Legacy species foliage stays opaque (meshed as solid).
                let mut leaves = super::pixel_art::leaves(tint, seed, None, false);
                leaves.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
                leaves
            });
            continue;
        }
        if index == 117 {
            // Moss patches lie inside the sward: same blades, darker green.
            layers.push(super::pixel_art::layer(TextureStyle::OrganicTurf, [0.21, 0.31, 0.13], 0x5BEC + index));
            continue;
        }
        if (114..=116).contains(&index) {
            let bytes: &[u8] = if index == 114 {
                include_bytes!("../../assets/seed_world/flora/thermal_trunk_albedo.png")
            } else {
                include_bytes!("../../assets/seed_world/flora/chlororubin_foliage_albedo.png")
            };
            let pixels = decode_asset(bytes);
            layers.push(pixels);
            continue;
        }
        let (style, id, seed) = style_source(index, registry);
        // The two hull plates keep their authored albedo; every terrain
        // material is crisp pixel art in its biome colours.
        let pixels = match style {
            TextureStyle::ScratchedMetal | TextureStyle::CorrodedSteel if index < FIXED_LAYERS => {
                asset_layer(style).expect("bundled hull albedo")
            }
            _ if crate::universe::planet::is_snow_surface(id) => super::pixel_art::snow(seed),
            _ => super::pixel_art::layer(style, TextureStyle::base(id), seed),
        };
        layers.push(pixels);
    }
    // Every block, whatever produced it, ends as 32×32 pixel art.
    for layer in &mut layers {
        super::pixel32::finish(layer);
    }
    layers
}

/// Sixteen opaque pixels of a layer in linear color, for block fragments.
pub fn fragment_palette(layer: &[u8]) -> [[f32; 3]; 16] {
    let opaque: Vec<&[u8]> = layer.chunks_exact(4).filter(|p| p[3] > 128).collect();
    std::array::from_fn(|i| match opaque.len() {
        0 => [0.4; 3],
        n => {
            let p = opaque[(i * 2_371 + i * i * 37) % n];
            [p[0], p[1], p[2]].map(|c| (f32::from(c) / 255.0).powf(2.2))
        }
    })
}
/// Embedded PNGs keep RUN.bat independent of the process working directory.
/// Catalog variants preserve their class palette through the procedural path;
/// fixed material layers use the authored Seed World albedos.
fn asset_layer(style: TextureStyle) -> Option<Vec<u8>> {
    let bytes: &[u8] = match style {
        TextureStyle::BasaltRock | TextureStyle::ScorchedBasalt => {
            include_bytes!("../../assets/seed_world/biomes/basalt_albedo.png")
        }
        TextureStyle::FerricDust => {
            include_bytes!("../../assets/seed_world/biomes/ferric_regolith_albedo.png")
        }
        TextureStyle::IceSheet => {
            include_bytes!("../../assets/seed_world/biomes/ancient_ice_albedo.png")
        }
        TextureStyle::ScratchedMetal => {
            include_bytes!("../../assets/seed_world/structures/pressure_bulkhead_albedo.png")
        }
        TextureStyle::CorrodedSteel => {
            include_bytes!("../../assets/seed_world/structures/oxidized_panel_albedo.png")
        }
        TextureStyle::OrganicTurf => {
            include_bytes!("../../assets/seed_world/flora/cryptobiotic_moss_albedo.png")
        }
        _ => return None,
    };
    Some(decode_asset(bytes))
}

pub(super) fn decode_asset(bytes: &[u8]) -> Vec<u8> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().expect("bundled material PNG header");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut pixels)
        .expect("bundled material PNG pixels");
    assert_eq!((info.width, info.height), (TEX_SIZE, TEX_SIZE));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    pixels.truncate(info.buffer_size());
    pixels
}

#[cfg(test)]
mod asset_tests {
    use super::*;

    #[test]
    fn embedded_png_reaches_the_uploaded_layer() {
        let registry = DynamicBlockRegistry::load_default();
        let layers = build_layers(&registry);
        assert_ne!(layers[2], asset_layer(TextureStyle::BasaltRock).unwrap(), "terrain is pixel art now");
        let mut hull = asset_layer(TextureStyle::ScratchedMetal).unwrap();
        super::super::pixel32::finish(&mut hull);
        assert_eq!(layers[0], hull, "authored hull albedo, as 32 px art");
        assert_ne!(layers[14], layers[15]);
    }

    /// O musgo de serapilheira não pode voltar a ser o mosaico roxo: sobre um
    /// tapete verde ele tem de ler como chão escuro, não como outro bioma.
    #[test]
    fn litter_moss_is_not_a_purple_mosaic() {
        let registry = DynamicBlockRegistry::load_default();
        let layers = build_layers(&registry);
        let moss = &layers[117];
        let mut sum = [0_u64; 3];
        for pixel in moss.chunks_exact(4) {
            for channel in 0..3 {
                sum[channel] += u64::from(pixel[channel]);
            }
        }
        let count = (moss.len() / 4) as u64;
        let [red, green, blue] = sum.map(|value| value / count);
        assert!(
            green > red + 8 && green > blue + 12,
            "musgo ainda púrpura: {red}/{green}/{blue}"
        );
    }
}

/// Which (style, material id, pattern seed) generates the layer at `index`.
pub(super) fn style_source(
    index: u32,
    _registry: &DynamicBlockRegistry,
) -> (TextureStyle, u16, u32) {
    match index {
        0 => (TextureStyle::ScratchedMetal, 2, 0xA71),
        1 => (TextureStyle::CorrodedSteel, 3, 0xB0F),
        2 => (TextureStyle::BasaltRock, 1, 0x184),
        3 => (TextureStyle::RegolithDust, 5, 0x3C9),
        4 => (TextureStyle::OreVein, 20, 0xADA),
        5 => (TextureStyle::IceSheet, 10, 0x1C3),
        6 => (TextureStyle::CrystalSilica, 12, 0x51F),
        7 => (TextureStyle::ToxicMud, 18, 0x772),
        8 => (TextureStyle::TarSludge, 21, 0x931),
        9 => (TextureStyle::FerricDust, 22, 0x6D4),
        10 => (TextureStyle::VolcanicRock, 24, 0xCF2),
        11 => (TextureStyle::ScorchedBasalt, 25, 0xE41),
        12 => (TextureStyle::CompactedSediment, 26, 0x5B7),
        13 => (TextureStyle::RadiatedGrit, 27, 0xD01),
        14 => (TextureStyle::OrganicTurf, 28, 0xBE2),
        _ => {
            if let Some(id) = turf_side_id(index) {
                return (TextureStyle::CompactedSediment, id, 0x5011 + u32::from(id));
            }
            if (PLANT_FIRST_LAYER..=PLANT_LAST_LAYER).contains(&index) {
                let id = if index < PLANT_FIRST_LAYER + 8 {
                    130
                } else {
                    131
                };
                return (TextureStyle::OrganicTurf, id, 0x5150 + index);
            }
            // Per-catalog-id layer: ids 30..=129 map linearly.
            let id = if let Some(id) = super::blocks_pixel::layer_id(index) {
                id
            } else if index == crate::voxel::block::LAMP_LAYER {
                crate::voxel::block::LAMP_ID
            } else if (crate::universe::liquid::FIRST_LAYER
                ..crate::universe::liquid::FIRST_LAYER
                    + crate::universe::liquid::LIQUIDS.len() as u32)
                .contains(&index)
            {
                crate::universe::liquid::LIQUID_BASE
                    + (index - crate::universe::liquid::FIRST_LAYER) as u16
            } else if index >= 146 {
                160 + (index - 146) as u16
            } else if index >= 118 {
                140 + (index - 118) as u16
            } else {
                30 + (index - FIXED_LAYERS) as u16
            };
            let style = TextureStyle::for_class(
                crate::universe::biome::Biome::from_surface_id(id)
                    .map_or(BiomeClass::HyperAridWorld, |biome| biome.class()),
            );
            (style, id, 0x5150 + u32::from(id))
        }
    }
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn tile_noise(seed: u32, x: f32, y: f32, cells: i32) -> f32 {
    let p = [
        x / TEX_SIZE as f32 * cells as f32,
        y / TEX_SIZE as f32 * cells as f32,
    ];
    let cell = p.map(|v| v.floor() as i32);
    let w = p.map(|v| smooth(v - v.floor()));
    let h = |dx: i32, dy: i32| {
        let a = (cell[0] + dx).rem_euclid(cells) as u64;
        let b = (cell[1] + dy).rem_euclid(cells) as u64;
        (mix64(u64::from(seed) ^ (a << 32) ^ b) & 65535) as f32 / 65535.0
    };
    (h(0, 0) * (1.0 - w[0]) + h(1, 0) * w[0]) * (1.0 - w[1])
        + (h(0, 1) * (1.0 - w[0]) + h(1, 1) * w[0]) * w[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turf_fringe_has_scaled_depth_periodicity_and_shadowed_tips() {
        let registry = DynamicBlockRegistry::load_default();
        let layer = TURF_SIDE_FIRST;
        let art = turf_side_art(layer, &registry).expect("turf side");
        let (style, id, seed) = style_source(turf_top_layer(28), &registry);
        let top = super::super::pixel_art::layer(style, TextureStyle::base(id), seed);
        let mut depths = std::collections::BTreeSet::new();
        for x in 0..TEX_SIZE {
            let depth = turf_fringe_depth(layer, x);
            assert!((8..=26).contains(&depth) && depth % 2 == 0);
            assert_eq!(depth, turf_fringe_depth(layer, x + TEX_SIZE));
            assert_eq!(depth, turf_fringe_depth(layer, x & !1), "edge splits an art pixel");
            depths.insert(depth);
            let first = (x * 4) as usize;
            assert_eq!(&art[first..first + 4], &top[first..first + 4]);
            let tip = (((depth - 1) * TEX_SIZE + x) * 4) as usize;
            for c in 0..3 {
                assert_eq!(art[tip + c], (f32::from(top[tip + c]) * 0.72).round() as u8);
            }
        }
        assert!(depths.len() >= 5, "fringe must not become a straight stripe");
        assert!(art.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn layers_cover_every_registry_material() {
        let registry = DynamicBlockRegistry::load_default();
        let layers = build_layers(&registry);
        assert_eq!(layers.len(), registry.layer_count() as usize);
        for layer in &layers {
            assert_eq!(layer.len(), (TEX_SIZE * TEX_SIZE * 4) as usize);
        }
        // Least pixel alpha = 255 (opaque terreno); glass and stained glass are cutouts.
        let glass = super::super::blocks_pixel::GLASS_LAYER as usize;
        let stained = super::super::blocks_pixel::STAINED_GLASS_LAYER as usize;
        assert!(layers
            .iter()
            .enumerate()
            .take(super::super::ground_cover::FIRST_LAYER as usize)
            .filter(|(i, _)| *i != glass && *i != stained)
            .all(|(_, l)| l.iter().skip(3).step_by(4).all(|&a| a == 255)));
        assert!(layers[glass].iter().skip(3).step_by(4).any(|&a| a < 128));
        assert!(layers[stained].iter().skip(3).step_by(4).any(|&a| a < 128));
    }

    #[test]
    fn legacy_and_catalog_ids_have_distinct_layers() {
        let registry = DynamicBlockRegistry::load_default();
        let titanium = TextureStyle::layer_for(2, &registry);
        let steel = TextureStyle::layer_for(3, &registry);
        let far_biome = TextureStyle::layer_for(57, &registry);
        assert_ne!(titanium, steel);
        assert!(
            far_biome >= FIXED_LAYERS,
            "catalogo id owns a dedicated layer"
        );
    }

    #[test]
    fn layers_are_not_solid_color_noise() {
        let registry = DynamicBlockRegistry::load_default();
        let layers = build_layers(&registry);
        let basalt = &layers[2];
        let red_channel: Vec<u8> = basalt.iter().step_by(4).copied().collect();
        let min = *red_channel.iter().min().unwrap();
        let max = *red_channel.iter().max().unwrap();
        assert!(
            min < max - 20,
            "basalto tem variação tonal (min {min} max {max})"
        );
        assert!(red_channel.iter().filter(|c| **c < 200).count() > 64);
    }

    #[test]
    fn production_layers_are_deterministic() {
        let registry = DynamicBlockRegistry::load_default();
        let a = build_layers(&registry);
        let b = build_layers(&registry);
        assert_eq!(a, b, "same registry → same layers");
    }
}
/// Mean colour of each layer in linear light, for the land seen from far away.
pub fn tones(layers: &[Vec<u8>]) -> Vec<[f32; 3]> {
    let linear: Vec<f32> = (0..256)
        .map(|v| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        })
        .collect();
    layers
        .iter()
        .map(|layer| {
            let (mut sum, mut n) = ([0.0_f32; 3], 0.0_f32);
            // One texel of each art pixel; holes between leaves do not count.
            for texel in layer.chunks_exact(4).step_by(3).filter(|t| t[3] > 127) {
                (0..3).for_each(|k| sum[k] += linear[usize::from(texel[k])]);
                n += 1.0;
            }
            sum.map(|s| s / n.max(1.0))
        })
        .collect()
}
/// Full mip pyramid for one sRGB layer. Average colors in linear light to
/// avoid darkening bright ores/lava in distant terrain.
pub fn mip_chain(base: &[u8]) -> Vec<Vec<u8>> {
    assert_eq!(base.len(), (TEX_SIZE * TEX_SIZE * 4) as usize);
    let mut levels = vec![base.to_vec()];
    let mut size = TEX_SIZE as usize;
    while size > 1 {
        let next_size = size / 2;
        let previous = levels.last().expect("base mip");
        let mut next = vec![0; next_size * next_size * 4];
        for y in 0..next_size {
            for x in 0..next_size {
                for channel in 0..4 {
                    let mut sum = 0.0_f32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let value = previous[((y * 2 + dy) * size + x * 2 + dx) * 4 + channel]
                                as f32
                                / 255.0;
                            sum += if channel == 3 {
                                value
                            } else if value <= 0.04045 {
                                value / 12.92
                            } else {
                                ((value + 0.055) / 1.055).powf(2.4)
                            };
                        }
                    }
                    let value = sum * 0.25;
                    let encoded = if channel == 3 {
                        value
                    } else if value <= 0.0031308 {
                        value * 12.92
                    } else {
                        1.055 * value.powf(1.0 / 2.4) - 0.055
                    };
                    next[(y * next_size + x) * 4 + channel] =
                        (encoded * 255.0).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        levels.push(next);
        size = next_size;
    }
    levels
}

#[cfg(test)]
mod mip_tests {
    use super::*;

    #[test]
    fn mip_chain_reaches_one_pixel_without_darkening_linear_average() {
        let mut pixels = vec![0; (TEX_SIZE * TEX_SIZE * 4) as usize];
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            let value = if i % 2 == 0 { 0 } else { 255 };
            pixel.copy_from_slice(&[value, value, value, 255]);
        }
        let mips = mip_chain(&pixels);
        assert_eq!(mips.len(), TEX_SIZE.ilog2() as usize + 1);
        let last = mips.last().unwrap();
        assert_eq!(last.len(), 4);
        assert!((i32::from(last[0]) - 188).abs() <= 1);
        assert_eq!(last[3], 255);
    }
}

#[cfg(test)]
mod contact_sheet {
    /// Dev tool: `AETHER_SHEET=<png> cargo test --release contact_sheet -- --ignored`
    /// writes every texture layer into one labelled-by-position grid.
    #[test]
    #[ignore]
    fn write_texture_contact_sheet() {
        let Ok(out) = std::env::var("AETHER_SHEET") else { return };
        let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
        let layers = super::build_layers(&registry);
        let size = super::TEX_SIZE as usize;
        let cols = 24;
        let rows = layers.len().div_ceil(cols);
        let (w, h) = (cols * (size + 2), rows * (size + 2));
        let mut img = vec![20_u8; w * h * 4];
        for (i, layer) in layers.iter().enumerate() {
            let (ox, oy) = ((i % cols) * (size + 2), (i / cols) * (size + 2));
            for y in 0..size {
                for x in 0..size {
                    let s = (y * size + x) * 4;
                    let d = ((oy + y) * w + ox + x) * 4;
                    img[d..d + 3].copy_from_slice(&layer[s..s + 3]);
                    img[d + 3] = 255;
                }
            }
        }
        let file = std::fs::File::create(out).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&img).unwrap();
        eprintln!("layers={}", layers.len());
    }
}

/// Reading aid for the art: brightness, contrast and seams of every layer.
#[cfg(test)]
mod audit_tests {
    use super::*;

    /// (mean luminance, its spread, how much harder the wrap edge is than the inside)
    fn measure(px: &[u8]) -> (f32, f32, f32) {
        let n = TEX_SIZE as usize;
        let l: Vec<f32> = px.chunks_exact(4).map(|p| (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])) / 255.0).collect();
        let mean = l.iter().sum::<f32>() / l.len() as f32;
        let dev = (l.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / l.len() as f32).sqrt();
        let step = |a: usize, b: usize| (l[a] - l[b]).abs();
        let (mut edge, mut inside) = (0.0, 0.0);
        for i in 0..n {
            edge += step(i * n, i * n + n - 1) + step(i, (n - 1) * n + i);
            // Art pixels are 2 texels: compare across their borders.
            inside += (1..n / 2).map(|k| step(i * n + k * 2, i * n + k * 2 - 1) + step(k * 2 * n + i, (k * 2 - 1) * n + i)).sum::<f32>() / (n / 2 - 1) as f32;
        }
        (mean, dev, edge / inside.max(1e-3))
    }

    #[test]
    #[ignore = "report, not a check"]
    fn report() {
        let registry = DynamicBlockRegistry::load_default();
        let layers = build_layers(&registry);
        let mut rows = Vec::new();
        for id in 1..1400_u16 {
            let Some(d) = crate::items::definition(id) else { continue };
            if !crate::items::is_placeable(id) { continue }
            let t = registry.get(id).texture_index as usize;
            let opaque = layers[t].iter().skip(3).step_by(4).all(|a| *a == 255);
            rows.push((id, d.name, t, opaque, measure(&layers[t])));
        }
        println!("{} blocks, {} layers", rows.len(), layers.len());
        let mut by = |what: &str, f: &dyn Fn(&(u16, String, usize, bool, (f32, f32, f32))) -> f32, high: bool| {
            rows.sort_by(|a, b| if high { f(b).total_cmp(&f(a)) } else { f(a).total_cmp(&f(b)) });
            println!("-- {what}");
            for r in rows.iter().filter(|r| r.3).take(14) {
                println!("  {} {} luz {:.2} contraste {:.3} emenda {:.2}", r.0, r.1, r.4 .0, r.4 .1, r.4 .2);
            }
        };
        by("escuros", &|r| r.4 .0, false);
        by("claros", &|r| r.4 .0, true);
        by("lisos", &|r| r.4 .1, false);
        by("ruidosos", &|r| r.4 .1, true);
        by("emendas", &|r| r.4 .2, true);
    }
}

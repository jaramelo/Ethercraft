//! Data-driven block/material registry.
//!
//! Engine code no longer hard-codes per-material rendering constants: the
//! physical constants stay in `Voxel::properties()` (immutable, test-covered),
//! while *rendering* material metadata — category, roughness, metalness,
//! emission and — most importantly — the texture-layer index lives in
//! `assets/blocks/biomes_blocks.ron` and is loaded at startup. ids without a
//! RON entry are synthesized from the 104-biome catalog by structural class,
//! so the registry answers for *any* u16 id without the RON needing to grow
//! every time the catalog does.
use serde::Deserialize;
use std::collections::HashMap;

/// One rendering material row, straight out of the RON file. Several physics
/// fields are consumed by tooling/HUD, not by the render loop, hence the
/// allow: the asset-pack contract is intentionally exhaustive.
#[allow(dead_code)]
#[derive(Debug, Clone, Deserialize)]
pub struct MaterialDef {
    pub id: u16,
    pub name: String,
    pub category: String,
    pub hardness: f32,
    pub melting_point: f32,
    pub roughness: f32,
    pub metallic: f32,
    pub emission: f32,
    pub corrosive_resistance: f32,
    pub texture_index: u32,
}

pub struct DynamicBlockRegistry {
    overrides: HashMap<u16, MaterialDef>,
    /// Material layer used by ids nobody knows about (impurities, hull plating
    /// variants): layer 0 is always exported as a neutral metal.
    fallback_layer: u32,
}

/// First texture layer reserved for the 10 catalog substrate styles.
pub const CLASS_BASE_LAYER: u32 = 14;

impl DynamicBlockRegistry {
    /// Loads all blocks dynamically from the asset pack string; unknown ids
    /// then synthesize a def from the catalog by biome class.
    pub fn load_from_asset_pack(source: &str) -> Result<Self, ron::Error> {
        let loaded: Vec<MaterialDef> = ron::from_str(source)?;
        let mut overrides = HashMap::new();
        for mat in loaded {
            overrides.insert(mat.id, mat);
        }
        Ok(Self {
            overrides,
            fallback_layer: 0,
        })
    }

    /// Embedded asset-pack load; identical bytes to `assets/blocks/…` on disk.
    pub fn load_default() -> Self {
        const PACK: &str = include_str!("../../assets/blocks/biomes_blocks.ron");
        Self::load_from_asset_pack(PACK).expect("bundled RON asset pack is valid")
    }

    /// Looks up a material; ids not present in the pack are synthesized from
    /// the biome catalog (30..=129) or structural substrates (21..=28), and
    /// anything else resolves to the neutral fallback metal.
    pub fn get(&self, id: u16) -> MaterialDef {
        if let Some(mat) = self.overrides.get(&id) {
            return mat.clone();
        }
        Self::synthesize(id)
    }

    pub fn voxel_texture(&self, voxel: crate::voxel::block::Voxel) -> u32 {
        // Plant colors come from the genome: 8 barks and 16 leaves.
        let first = super::blocks_textures::PLANT_FIRST_LAYER;
        match voxel.id {
            // A display case shows the piece donated into it (state_data is
            // its museum code; 0 is the empty case).
            super::building_blocks::DISPLAY_CASE => super::building_blocks::case_layer(voxel.state_data),
            130 => first + u32::from(voxel.state_data & 7),
            131 | 132 => {
                first
                    + 8
                    + u32::from(
                        voxel.state_data % crate::universe::plant_genome::LEAF_COLORS.len() as u8,
                    )
            }
            _ => self.get(voxel.id).texture_index,
        }
    }

    /// Texture of one face of a block. `up` is 1 for the sky-facing face, -1
    /// for the ground-facing one and 0 for the four sides. Vegetated surfaces
    /// show turf on top, substrate underneath and a fallen turf band on the
    /// sides, so the ground no longer reads as a single flat color.
    pub fn voxel_face_texture(&self, voxel: crate::voxel::block::Voxel, up: i32) -> u32 {
        if voxel.id == crate::universe::vegetation::BARK && up != 0 {
            return super::blocks_textures::log_top_first() + u32::from(voxel.state_data & 7);
        }
        if up != 1 {
            if let Some(side) = super::blocks_textures::turf_side_layer(voxel.id) {
                if up == 0 {
                    return side;
                }
                let substrate = crate::universe::biome::Biome::from_surface_id(voxel.id)
                    .map_or(26, |biome| biome.class().substrate_id());
                return self.get(substrate).texture_index;
            }
        }
        self.voxel_texture(voxel)
    }

    /// All distinct texture layers the array must contain (> max index).
    pub fn layer_count(&self) -> u32 {
        let mut max = self.fallback_layer;
        for id in &[
            1_u16, 2, 3, 5, 10, 12, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28,
        ] {
            max = max.max(self.get(*id).texture_index);
        }
        max = max.max(super::blocks_pixel::LAST_LAYER);
        max = max.max(super::blocks_textures::turf_side_last());
        max = max.max(super::building_blocks::last_layer());
        max = max.max(super::blocks_textures::log_top_first() + 7);
        max = max.max(super::compendium_art::last_layer());
        for biome in crate::universe::biome::CATALOG.iter() {
            max = max.max(self.get(biome.id).texture_index);
        }
        max + 1
    }

    fn synthesize(id: u16) -> MaterialDef {
        if let Some(material) = super::compendium_art::material(id) {
            return material;
        }
        if let Some(material) = super::rock_blocks::material(id) {
            return material;
        }
        if let Some(material) = super::spring_blocks::material(id) {
            return material;
        }
        if super::building_blocks::in_range(id) {
            if let Some(material) = super::building_blocks::material(id) {
                return material;
            }
        }
        if let Some(material) = super::blocks_pixel::material(id) {
            return material;
        }
        if id == crate::voxel::block::LAMP_ID {
            let mut lamp = neutral(
                "Lanterna de Fósforo",
                "Light",
                crate::voxel::block::LAMP_LAYER,
                0.6,
                500.0,
                0.5,
                0.0,
            );
            lamp.emission = 1.0;
            return lamp;
        }
        if let Some(liquid) = crate::universe::liquid::get(id) {
            let layer = crate::universe::liquid::FIRST_LAYER
                + u32::from(id - crate::universe::liquid::LIQUID_BASE);
            return neutral(liquid.name, "Liquid", layer, 0.0, 300.0, 0.14, 0.0);
        }
        match id {
            133 => neutral("Musgo criptobiotico", "Flora", 117, 0.1, 360.0, 0.96, 0.0),
            130 => neutral("Tronco termal", "Flora", 114, 2.0, 600.0, 0.89, 0.0),
            131 => neutral("Folhagem clororrubina", "Flora", 115, 0.2, 400.0, 0.85, 0.0),
            132 => neutral("Cipo fibroso", "Flora", 116, 0.5, 400.0, 0.9, 0.0),
            1 => neutral("Basalto", "Rock_Void", 2, 6.0, 1_473.0, 0.92, 0.0),
            2 => neutral("Chapa de Titânio", "Hull_Metal", 0, 6.5, 1_941.0, 0.35, 1.0),
            3 => neutral("Aço Inoxidável", "Hull_Metal", 1, 5.5, 1_811.0, 0.55, 0.95),
            5 => neutral("Regolito", "Dust_Field", 3, 3.0, 1_600.0, 0.95, 0.05),
            10 => neutral("Gelo", "Cryo_Field", 5, 1.5, 273.0, 0.25, 0.0),
            12 => neutral(
                "Sílica/Quartzo",
                "Crystal_Field",
                6,
                7.0,
                1_983.0,
                0.15,
                0.1,
            ),
            18 => neutral("Lodo Tóxico", "Mud_Field", 7, 0.8, 400.0, 0.98, 0.0),
            20 => neutral("Minério de Ferro", "Ore_Vein", 4, 6.0, 1_473.0, 0.80, 0.6),
            21 => neutral("Tar Criogênico", "Carbon_World", 8, 0.9, 190.0, 0.94, 0.0),
            22 => neutral(
                "Regolito Férrico",
                "Metal_World",
                9,
                3.5,
                1_000.0,
                0.88,
                0.35,
            ),
            23 => neutral("Gelo Criogênico", "Cryo_Field", 5, 1.4, 180.0, 0.30, 0.0),
            24 => neutral("Rocha Vulcânica", "Lava_World", 10, 5.0, 1_200.0, 0.86, 0.2),
            25 => neutral(
                "Basalto Estufado",
                "Tidal_Locked",
                11,
                5.5,
                1_300.0,
                0.90,
                0.1,
            ),
            26 => neutral(
                "Sedimento Compactado",
                "Dense_Atmo",
                12,
                2.6,
                900.0,
                0.97,
                0.05,
            ),
            27 => neutral(
                "Casca Irradiada",
                "Radiation_World",
                13,
                4.2,
                1_100.0,
                0.92,
                0.15,
            ),
            28 => neutral("Micélio Compacto", "Biosphere", 14, 0.7, 320.0, 0.96, 0.0),
            _ => {
                if let Some(biome) = crate::universe::biome::Biome::from_surface_id(id) {
                    let class = biome.class();
                    // Every catalog id gets its own texture layer so tiling
                    // detail (and per-id tint) is unique; the layer index is
                    // stable thanks to the deterministic id offset.
                    MaterialDef {
                        id,
                        name: biome.name().to_owned(),
                        category: class.label().to_owned(),
                        hardness: class.hardness_mohs(),
                        melting_point: class.melting_point_k(),
                        roughness: 0.9,
                        metallic: Self::class_metallic(class),
                        emission: Self::class_emission(class),
                        corrosive_resistance: class.corrosive_resistance(),
                        texture_index: if id >= 160 {
                            146 + u32::from(id - 160)
                        } else if id >= 140 {
                            118 + u32::from(id - 140)
                        } else {
                            CLASS_BASE_LAYER + (u32::from(id) - 30)
                        },
                    }
                } else {
                    neutral(
                        "Impureza Sedimentar",
                        "Impurity",
                        1,
                        2.0,
                        1_100.0,
                        0.93,
                        0.2,
                    )
                }
            }
        }
    }

    fn class_metallic(class: crate::universe::biome::BiomeClass) -> f32 {
        use crate::universe::biome::BiomeClass as C;
        match class {
            C::MetallicWorld => 0.80,
            C::RadiationWorld => 0.35,
            _ => 0.05,
        }
    }

    fn class_emission(class: crate::universe::biome::BiomeClass) -> f32 {
        use crate::universe::biome::BiomeClass as C;
        match class {
            C::VolcanicWorld => 0.55,
            C::ExoticBiosphere => 0.25,
            _ => 0.0,
        }
    }
}

fn neutral(
    name: &str,
    category: &str,
    texture_index: u32,
    hardness: f32,
    melting_point: f32,
    roughness: f32,
    metallic: f32,
) -> MaterialDef {
    MaterialDef {
        id: 0,
        name: name.to_owned(),
        category: category.to_owned(),
        hardness,
        melting_point,
        roughness,
        metallic,
        emission: 0.0,
        corrosive_resistance: 0.4,
        texture_index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_pack_loads_and_carries_legacy_materials() {
        let registry = DynamicBlockRegistry::load_default();
        let titanium = registry.get(2);
        assert_eq!(titanium.name, "Chapa de Titânio");
        assert_eq!(titanium.texture_index, 0);
        assert_eq!(titanium.metallic, 1.0);

        let iron = registry.get(20);
        assert_eq!(iron.texture_index, 4);
        assert_eq!(iron.category, "Ore_Vein");
    }

    #[test]
    fn catalog_ids_synthesize_unique_texture_layers() {
        let registry = DynamicBlockRegistry::load_default();
        let mut seen = std::collections::HashSet::new();
        for id in 30_u16..=129 {
            let mat = registry.get(id);
            assert!(!mat.name.is_empty(), "id {id} has a name");
            assert!(
                (0.0..1.0).contains(&mat.roughness),
                "id {id} roughness in range"
            );
            assert!(seen.insert(mat.texture_index), "unique layer for id {id}");
        }
    }

    #[test]
    fn layer_count_covers_every_known_index() {
        let registry = DynamicBlockRegistry::load_default();
        let count = registry.layer_count();
        for id in [
            1_u16, 2, 3, 5, 10, 12, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 30, 129,
        ] {
            assert!(
                registry.get(id).texture_index < count,
                "id {id} fits {count}"
            );
        }
        // Unknown ids always resolve to a sane fallback layer.
        let unknown = registry.get(9_999);
        assert!(unknown.texture_index < count);
        assert_eq!(unknown.name, "Impureza Sedimentar");
    }
}

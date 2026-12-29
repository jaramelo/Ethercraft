//! Linear normal + roughness maps and per-layer metal/emission parameters.
use super::{
    blocks_registry::DynamicBlockRegistry,
    blocks_textures::{self, TextureStyle, TEX_SIZE},
};
use glam::Vec3;
pub struct SurfaceMaps {
    pub layers: Vec<Vec<u8>>,
    pub materials: Vec<[f32; 4]>,
}
pub fn build(registry: &DynamicBlockRegistry, albedo: &[Vec<u8>]) -> SurfaceMaps {
    let mut layers = Vec::with_capacity(albedo.len());
    let mut materials = Vec::with_capacity(albedo.len());
    for (index, pixels) in albedo.iter().enumerate() {
        let (style, id, _) = match index {
            114 | 138..=141 => (TextureStyle::OrganicTurf, 130, 0),
            115 | 142..=145 => (TextureStyle::OrganicTurf, 131, 0),
            116 => (TextureStyle::OrganicTurf, 132, 0),
            117 => (TextureStyle::OrganicTurf, 133, 0),
            i if blocks_textures::is_log_top(i as u32) => (TextureStyle::OrganicTurf, crate::voxel::block::PLANKS, 0),
            _ => blocks_textures::style_source(index as u32, registry),
        };
        let material = registry.get(id);
        let authored: Option<&[u8]> = match id {
            130 => Some(include_bytes!(
                "../../assets/seed_world/flora/thermal_trunk_normal.png"
            )),
            131 | 132 => Some(include_bytes!(
                "../../assets/seed_world/flora/chlororubin_foliage_normal.png"
            )),
            _ => match style {
                TextureStyle::ScratchedMetal => Some(include_bytes!(
                    "../../assets/seed_world/structures/pressure_bulkhead_normal.png"
                )),
                TextureStyle::CorrodedSteel => Some(include_bytes!(
                    "../../assets/seed_world/structures/oxidized_panel_normal.png"
                )),
                _ => None,
            },
        };
        let mut normal = authored
            .map(blocks_textures::decode_asset)
            .unwrap_or_else(|| derive_normals(pixels));
        for (n, a) in normal.chunks_exact_mut(4).zip(pixels.chunks_exact(4)) {
            let detail = (f32::from(a[0]) + f32::from(a[1]) + f32::from(a[2])) / 765.0;
            n[3] = ((material.roughness + (detail - 0.5) * 0.12).clamp(0.12, 1.0) * 255.0) as u8;
        }
        // Ores: the mineral overlay is the vein. Veins are polished (low
        // roughness) and only they are metallic or self-lit; the host stone
        // around them stays matte dielectric rock.
        if let Some(mask) = super::blocks_pixel::ore_mask(index as u32) {
            use crate::voxel::block::{COAL_ORE, COPPER_ORE, CRYSTAL_ORE, GOLD_ORE, TIN_ORE};
            let (metal, glow, vein_rough) = match id {
                20 => (0.70, 0.0, 0.34),
                COPPER_ORE => (0.90, 0.0, 0.28),
                TIN_ORE => (0.80, 0.0, 0.30),
                GOLD_ORE => (1.00, 0.0, 0.22),
                // Graphitic coal: a dull semimetal sheen.
                COAL_ORE => (0.15, 0.0, 0.40),
                // Crystal is dielectric but glassy and faintly piezo-lit.
                CRYSTAL_ORE => (0.0, 0.55, 0.18),
                _ => (0.0, 0.0, 0.5),
            };
            for (n, &a) in normal.chunks_exact_mut(4).zip(&mask) {
                if a > 128 {
                    n[3] = (vein_rough * 255.0) as u8;
                } else {
                    n[3] = n[3].max(150);
                }
            }
            // Negative metallic flags a masked ore layer for the shader.
            materials.push([-(metal as f32) - 1e-3, glow, 0.6, material.roughness]);
            layers.push(normal);
            continue;
        }
        let biolum_leaf = (blocks_textures::PLANT_FIRST_LAYER + 8 + 18
            ..=blocks_textures::PLANT_LAST_LAYER)
            .contains(&(index as u32));
        let emission = if biolum_leaf {
            1.25
        } else if id == crate::voxel::block::BIOLUM_LAMP {
            0.95
        } else if id == crate::voxel::block::LAMP_ID || style == TextureStyle::VolcanicRock {
            0.85
        } else if id == 131 {
            0.015
        } else {
            material.emission * 0.12
        };
        // W is opacity for the translucent pass; below zero, light passes through
        // an opaque layer: -1 ice, -2 leaves.
        let see_through = if matches!(id, 10 | 23 | super::spring_blocks::BLUE_ICE) {
            Some(-1.0)
        } else if matches!(id, 131 | 132)
            || (blocks_textures::PLANT_FIRST_LAYER + 8..=blocks_textures::PLANT_LAST_LAYER).contains(&(index as u32))
        {
            Some(-2.0)
        } else {
            None
        };
        // Above 1, ground that drinks the rain: 2 turf, 3 soil, sand and snow.
        use crate::audio::mix::Surface;
        let natural = id == crate::simulation::turf::LOAM || crate::universe::biome::Biome::from_surface_id(id).is_some();
        let ground = if id == 133 || crate::simulation::turf::is_grass(id) {
            2.0
        } else if natural && matches!(crate::audio::mix::surface_of(id), Surface::Grass | Surface::Dirt | Surface::Sand | Surface::Snow) {
            3.0
        } else {
            material.roughness
        };
        match crate::universe::liquid::get(id) {
            Some(liquid) => materials.push([
                0.0,
                if liquid.emissive { 0.85 } else { 0.0 },
                0.25,
                liquid.alpha,
            ]),
            None => materials.push([material.metallic, emission, 0.6, see_through.unwrap_or(ground)]),
        }
        layers.push(normal);
    }
    SurfaceMaps { layers, materials }
}
fn derive_normals(pixels: &[u8]) -> Vec<u8> {
    let n = TEX_SIZE as i32;
    let height = |x: i32, y: i32| {
        let i = ((y.rem_euclid(n) * n + x.rem_euclid(n)) * 4) as usize;
        (f32::from(pixels[i]) + f32::from(pixels[i + 1]) + f32::from(pixels[i + 2])) / 765.0
    };
    let mut out = vec![0; pixels.len()];
    for y in 0..n {
        for x in 0..n {
            let v = Vec3::new(
                (height(x - 1, y) - height(x + 1, y)) * 2.0,
                (height(x, y - 1) - height(x, y + 1)) * 2.0,
                1.0,
            )
            .normalize();
            let i = ((y * n + x) * 4) as usize;
            for c in 0..3 {
                out[i + c] = ((v[c] * 0.5 + 0.5) * 255.0).round() as u8;
            }
            out[i + 3] = 220;
        }
    }
    out
}
/// Normals are vectors, not sRGB colors: filter and renormalize each level.
pub fn mip_chain(base: &[u8]) -> Vec<Vec<u8>> {
    let mut out = vec![base.to_vec()];
    let mut size = TEX_SIZE as usize;
    while size > 1 {
        let next_size = size / 2;
        let previous = out.last().unwrap();
        let mut next = vec![0; next_size * next_size * 4];
        for y in 0..next_size {
            for x in 0..next_size {
                let mut normal = Vec3::ZERO;
                let mut rough = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let i = ((y * 2 + dy) * size + x * 2 + dx) * 4;
                        normal += Vec3::new(
                            previous[i] as f32,
                            previous[i + 1] as f32,
                            previous[i + 2] as f32,
                        ) / 127.5
                            - Vec3::ONE;
                        rough += u32::from(previous[i + 3]);
                    }
                }
                normal = normal.normalize_or_zero();
                let i = (y * next_size + x) * 4;
                for c in 0..3 {
                    next[i + c] = ((normal[c] * 0.5 + 0.5) * 255.0).round() as u8;
                }
                next[i + 3] = (rough / 4) as u8;
            }
        }
        out.push(next);
        size = next_size;
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;

    /// Ore layers carry a vein mask: vein texels are polished, host stone is
    /// matte, and the layer is flagged (negative metallic) so the shader
    /// confines metal and glow to the vein. Gold is metal, crystal glows.
    #[test]
    fn ore_veins_are_polished_and_flagged_for_the_shader() {
        let registry = DynamicBlockRegistry::load_default();
        let albedo = blocks_textures::build_layers(&registry);
        let maps = build(&registry, &albedo);
        let mut ores = 0;
        for index in 0..albedo.len() {
            let Some(mask) = super::super::blocks_pixel::ore_mask(index as u32) else {
                continue;
            };
            ores += 1;
            let material = maps.materials[index];
            assert!(material[0] < 0.0, "camada {index} sem marca de minério");
            let rough = |vein: bool| {
                let picked: Vec<f32> = maps.layers[index]
                    .chunks_exact(4)
                    .zip(&mask)
                    .filter(|(_, a)| (**a > 128) == vein)
                    .map(|(n, _)| f32::from(n[3]) / 255.0)
                    .collect();
                picked.iter().sum::<f32>() / picked.len().max(1) as f32
            };
            assert!(mask.iter().any(|a| *a > 128), "camada {index} sem veio");
            assert!(
                rough(true) < 0.42 && rough(false) > 0.55,
                "camada {index}: veio não destacado"
            );
        }
        assert_eq!(ores, 6, "ferro, carvão, cobre, estanho, ouro e cristal");
        let layer_of = |id| {
            (0..albedo.len())
                .find(|i| {
                    super::super::blocks_pixel::ore_mask(*i as u32).is_some()
                        && super::super::blocks_pixel::layer_id(*i as u32) == Some(id)
                })
                .unwrap()
        };
        assert!(maps.materials[layer_of(crate::voxel::block::GOLD_ORE)][0] < -0.9);
        assert!(maps.materials[layer_of(crate::voxel::block::CRYSTAL_ORE)][1] > 0.3);
    }

    #[test]
    fn new_material_sky_and_cloud_shaders_compile_on_gpu() {
        let instance = wgpu::Instance::default();
        let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        else {
            return;
        };
        let (device, _) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("material shader regression"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
            },
            None,
        ))
        .unwrap();
        device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("normal mapped voxels"),
            source: crate::sunlit_wgsl!("voxel_textured.wgsl"),
        });
        for entry in ["fs_main", "fs_liquid"] {
            let _pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("normal materials test"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: "vs_main",
                    compilation_options: Default::default(),
                    buffers: &[crate::voxel::vertex::VoxelVertex::desc()],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: entry,
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::TextureFormat::Rgba8UnormSrgb.into())],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
            });
        }
        let _sky = crate::rendering::sky::Sky::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let _clouds =
            crate::rendering::clouds::Clouds::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        device.poll(wgpu::Maintain::Wait);
        let error = pollster::block_on(device.pop_error_scope());
        assert!(error.is_none(), "{error:?}");
    }
    #[test]
    fn maps_cover_the_array_and_normals_stay_normalized_in_mips() {
        let registry = DynamicBlockRegistry::load_default();
        let a = blocks_textures::build_layers(&registry);
        let s = build(&registry, &a);
        assert_eq!(s.layers.len(), a.len());
        assert_eq!(s.materials.len(), a.len());
        for layer in &s.layers {
            for mip in mip_chain(layer) {
                for p in mip.chunks_exact(4) {
                    let n = Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) / 127.5 - Vec3::ONE;
                    // Authored base maps may be approximate, filtered levels normalized.
                    assert!(n.length() > 0.6 && n.length() < 1.4);
                    assert!(p[3] >= 30);
                }
            }
        }
        assert!(s.materials[0][0] > 0.8);
        assert!(s.materials[10][1] > 0.5);
        // Grass and moss are turf; planks and glass still shine when wet.
        assert_eq!((s.materials[14][3], s.materials[117][3]), (2.0, 2.0));
        for id in [crate::voxel::block::PLANKS, crate::voxel::block::GLASS] {
            assert!(s.materials[registry.get(id).texture_index as usize][3] <= 1.0);
        }
    }
}

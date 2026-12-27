//! Directional sun shadow map. Terrain voxels (including tree trunks and
//! crowns) are rendered depth-only from the sun into a 2048² map that covers
//! a square of `2 * RADIUS_M` around the camera; the terrain shader compares
//! against it with a 3×3 PCF filter.
use glam::{Mat4, Vec3};

pub const SIZE: u32 = 2048;
/// Half-width of the shadowed square around the camera, metres.
pub const RADIUS_M: f32 = 64.0;
/// Distance from the focus to the light "camera" along the sun direction.
const LIFT_M: f32 = 160.0;

pub struct Shadow {
    pub view: wgpu::TextureView,
    params: wgpu::Buffer,
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    /// Group 2 placeholder for pipelines that do not read the water depth.
    pub empty_layout: wgpu::BindGroupLayout,
    pub empty_group: wgpu::BindGroup,
    pub pipeline: wgpu::RenderPipeline,
    light_bind_group: wgpu::BindGroup,
    /// Light view-projection of the current frame; None at night.
    pub matrix: Option<Mat4>,
}

impl Shadow {
    pub fn new(device: &wgpu::Device, texture_layout: &wgpu::BindGroupLayout) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("sun shadow map"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow compare"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        // mat4 + params (x = enabled, y = texel size in uv, z = cloud coverage,
        // w = cloud base).
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow params"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow sampling layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow sampling"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        let empty_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("empty group"),
            entries: &[],
        });
        let empty_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("empty group"),
            layout: &empty_layout,
            entries: &[],
        });
        // Depth-only pass: just the light matrix, positions from the voxel
        // vertex buffer.
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow light layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let light_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow light"),
            layout: &light_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shadow depth"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../assets/shaders/shadow.wgsl").into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow depth layout"),
            bind_group_layouts: &[&light_layout, texture_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow depth pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[crate::voxel::vertex::VoxelVertex::desc()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                // Slope-scaled bias against shadow acne on sun-facing faces.
                bias: wgpu::DepthBiasState {
                    constant: 2,
                    slope_scale: 2.5,
                    clamp: 0.0,
                },
            }),
            multisample: Default::default(),
            multiview: None,
        });
        Self {
            view,
            params,
            layout,
            bind_group,
            empty_layout,
            empty_group,
            pipeline,
            light_bind_group,
            matrix: None,
        }
    }

    /// Fits the light frustum around `focus` (render-local) for a sun at
    /// `sun` (render-local, pointing toward the sun). Snaps the focus to whole
    /// shadow texels so the map does not shimmer as the camera moves.
    pub fn update(&mut self, queue: &wgpu::Queue, focus: Vec3, sun: Vec3, clouds: [f32; 2]) {
        let sun = sun.normalize_or_zero();
        // Below the horizon (or barely above it) shadows are off: the ambient
        // sky light alone shades the scene.
        self.matrix = None;
        let mut data = [0.0_f32; 20];
        if sun.y > 0.03 {
            let up = if sun.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
            let view = Mat4::look_at_rh(Vec3::ZERO, -sun, up);
            let texel = 2.0 * RADIUS_M / SIZE as f32;
            let snapped = view.transform_point3(focus);
            let snapped = Vec3::new(
                (snapped.x / texel).round() * texel,
                (snapped.y / texel).round() * texel,
                snapped.z,
            );
            let center = view.inverse().transform_point3(snapped);
            let view = Mat4::look_at_rh(center + sun * LIFT_M, center, up);
            let proj =
                Mat4::orthographic_rh(-RADIUS_M, RADIUS_M, -RADIUS_M, RADIUS_M, 1.0, LIFT_M * 2.0);
            let matrix = proj * view;
            data[..16].copy_from_slice(&matrix.to_cols_array());
            data[16] = 1.0;
            data[17] = 1.0 / SIZE as f32;
            data[18..].copy_from_slice(&clouds);
            self.matrix = Some(matrix);
        }
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&data));
    }

    /// Depth-only render of the given terrain meshes from the sun.
    pub fn render<'a>(
        &'a self,
        encoder: &mut wgpu::CommandEncoder,
        textures: &'a wgpu::BindGroup,
        meshes: impl Iterator<Item = &'a super::mesh_arena::TerrainGpuMesh>,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun shadow pass"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        if self.matrix.is_none() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.light_bind_group, &[]);
        pass.set_bind_group(1, textures, &[]);
        for mesh in meshes {
            mesh.draw(&mut pass);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The light frustum must contain the focus and every point within the
    /// shadow radius, inside the 0..1 depth range, for any day-time sun.
    #[test]
    fn light_frustum_contains_the_shadowed_square() {
        let focus = Vec3::new(3.0, 1.5, -7.0);
        for sun in [Vec3::new(0.3, 0.9, 0.2), Vec3::new(-0.8, 0.2, 0.5), Vec3::Y] {
            let sun = sun.normalize();
            let up = if sun.y.abs() > 0.95 { Vec3::Z } else { Vec3::Y };
            let view = Mat4::look_at_rh(focus + sun * LIFT_M, focus, up);
            let proj =
                Mat4::orthographic_rh(-RADIUS_M, RADIUS_M, -RADIUS_M, RADIUS_M, 1.0, LIFT_M * 2.0);
            for p in [
                focus,
                focus + Vec3::new(40.0, 0.0, 0.0),
                focus + Vec3::new(0.0, 25.0, 40.0),
            ] {
                let c = (proj * view).project_point3(p);
                assert!(
                    c.z > 0.0 && c.z < 1.0,
                    "profundidade {c:?} para sol {sun:?}"
                );
                assert!(c.x.abs() <= 1.0 && c.y.abs() <= 1.0, "fora do mapa {c:?}");
            }
        }
    }
}

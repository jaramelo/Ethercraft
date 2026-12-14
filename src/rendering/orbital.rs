//! A separate cosmetic planet pass; never changes voxel terrain or map data.
pub struct Orbital {
    pub surface: wgpu::RenderPipeline,
    pub atmosphere: wgpu::RenderPipeline,
    pub group: wgpu::BindGroup,
    buffer: wgpu::Buffer,
}
impl Orbital {
    pub fn new(
        device: &wgpu::Device,
        camera: &wgpu::BindGroupLayout,
        format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("orbital planet parameters"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("orbital parameters"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("orbital presentation"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../assets/shaders/orbital.wgsl").into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[camera, &layout],
            push_constant_ranges: &[],
        });
        let make = |air| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if air {
                    "orbital atmosphere"
                } else {
                    "orbital surface"
                }),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: if air { "vs_air" } else { "vs_main" },
                    buffers: &[super::scene::Vertex::layout()],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: if air { "fs_air" } else { "fs_main" },
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(if air {
                            wgpu::BlendState::ALPHA_BLENDING
                        } else {
                            wgpu::BlendState::REPLACE
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: !air,
                    depth_compare: wgpu::CompareFunction::Less,
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview: None,
            })
        };
        Self {
            surface: make(false),
            atmosphere: make(true),
            group,
            buffer,
        }
    }
    pub fn update(
        &self,
        queue: &wgpu::Queue,
        center: glam::Vec3,
        pressure: f32,
        tint: [f32; 3],
        time: f32,
    ) {
        queue.write_buffer(
            &self.buffer,
            0,
            bytemuck::cast_slice(&[
                center.x, center.y, center.z, pressure, tint[0], tint[1], tint[2], time,
            ]),
        );
    }
}

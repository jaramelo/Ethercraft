//! Procedural clouds drawn over the Rayleigh/Mie sky.
//! Ray-marches a thin shell around the planet camera with 3D noise, tinted by
//! sunlight and faded toward the horizon.
/// Vertical extent of the cloud slab.
pub const CLOUD_THICKNESS_M: f32 = 320.0;
/// Cloud base above the planet's mean radius.
pub const CLOUD_BASE_ALTITUDE_M: f64 = 700.0;

pub struct Clouds {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
    time: f32,
}

impl Clouds {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloud parameters"),
            size: 112,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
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
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("procedural clouds"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../assets/shaders/clouds.wgsl").into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("clouds"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                // Only where nothing was drawn (the depth is still 1).
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        Self {
            buffer,
            group,
            pipeline,
            time: 0.0,
        }
    }

    /// `eye` and `base_y` are in the camera-local frame (Y = planet up at
    /// the render origin); `coverage` in 0..1, `daylight` in 0..1.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        queue: &wgpu::Queue,
        inv_view_proj: &[f32; 16],
        sun: [f32; 3],
        time: f32,
        eye: [f32; 3],
        base_y: f32,
        coverage: f32,
        daylight: f32,
    ) {
        self.time = time;
        let mut data = inv_view_proj.to_vec();
        data.extend([sun[0], sun[1], sun[2], self.time]);
        data.extend([eye[0], eye[1], eye[2], base_y]);
        data.extend([CLOUD_THICKNESS_M, coverage.clamp(0.0, 1.0), daylight, 0.0]);
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&data));
    }

    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

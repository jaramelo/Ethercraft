//! Shared planetary daylight, twilight and seeded star field.
pub struct SkyFrame {
    pub inverse: glam::Mat4,
    pub center: glam::Vec3,
    pub eye: glam::Vec3,
    pub radius: f32,
    pub profile: super::sky_profile::SkyProfile,
    pub sun: glam::Vec3,
    pub elevation: f32,
    pub daylight: f32,
    pub time: f32,
    pub star_seed: u32,
    pub weather: f32,
    pub stellar_light: [f32; 3],
    pub space: bool,
    /// Terrain fog rgb + enable flag.
    pub fog: [f32; 4],
    pub basis: (glam::DVec3, glam::DVec3, glam::DVec3),
    /// v10 companion suns, comet and aurora (`sky_v10::extras`).
    pub bodies: [[f32; 4]; super::sky_v10::SLOTS],
}
pub struct Sky {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}
impl Sky {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("atmosphere parameters"),
            size: 416,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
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
            label: Some("Rayleigh Mie single scattering"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../assets/shaders/atmosphere.wgsl").into(),
            ),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky scattering"),
            layout: Some(&pipeline_layout),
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
                    blend: None,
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
        }
    }
    pub fn update(&self, queue: &wgpu::Queue, frame: SkyFrame) {
        let p = frame.profile;
        let mut data = frame.inverse.to_cols_array().to_vec();
        data.extend([frame.center.x, frame.center.y, frame.center.z, frame.radius]);
        data.extend([
            frame.eye.x,
            frame.eye.y,
            frame.eye.z,
            frame.radius + 80000.0,
        ]);
        data.extend([frame.sun.x, frame.sun.y, frame.sun.z, 18.0]);
        data.extend([
            p.rayleigh[0] * 20e-6 * p.pressure,
            p.rayleigh[1] * 20e-6 * p.pressure,
            p.rayleigh[2] * 20e-6 * p.pressure,
            p.scale_height,
        ]);
        data.extend([
            p.aerosol[0] * 6e-6 * p.pressure,
            p.aerosol[1] * 6e-6 * p.pressure,
            p.aerosol[2] * 6e-6 * p.pressure,
            1200.0,
        ]);
        data.extend([p.zenith[0], p.zenith[1], p.zenith[2], frame.daylight]);
        data.extend([p.horizon[0], p.horizon[1], p.horizon[2], p.pressure]);
        data.extend([0.0015, 0.0025, 0.007, (frame.star_seed & 0xffff) as f32]);
        for (axis, fog) in [frame.basis.0, frame.basis.1, frame.basis.2]
            .into_iter()
            .zip(frame.fog)
        {
            data.extend([axis.x as f32, axis.y as f32, axis.z as f32, fog]);
        }
        data.extend([
            frame.elevation,
            frame.time,
            frame.weather,
            if frame.space { 1.0 } else { 0.0 },
        ]);
        data.extend([
            frame.stellar_light[0],
            frame.stellar_light[1],
            frame.stellar_light[2],
            frame.fog[3],
        ]);
        for v in frame.bodies {
            data.extend(v);
        }
        debug_assert_eq!(data.len() * 4, 416);
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&data));
    }
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

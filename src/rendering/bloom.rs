//! Halo around bright, coloured pixels (plasma, spores, lava, lamps). Works on
//! the finished 3D picture: copy, quarter-size extract, soft additive spread.

struct Targets {
    size: (u32, u32),
    copy: wgpu::Texture,
    small: wgpu::TextureView,
    from_copy: wgpu::BindGroup,
    from_small: wgpu::BindGroup,
}

pub struct Bloom {
    format: wgpu::TextureFormat,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    extract: wgpu::RenderPipeline,
    spread: wgpu::RenderPipeline,
    targets: Option<Targets>,
}

impl Bloom {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("../../assets/shaders/bloom.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Bloom"),
            entries: &[
                entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(2, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Bloom"), bind_group_layouts: &[&layout], push_constant_ranges: &[] });
        let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
        let pipeline = |entry_point, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Bloom"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: "vs", compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point,
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
            })
        };
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Bloom"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let (extract, spread) = (pipeline("extract", None), pipeline("spread", Some(wgpu::BlendState { color: add, alpha: add })));
        Self { format, layout, sampler, params, extract, spread, targets: None }
    }

    fn targets(&self, device: &wgpu::Device, size: (u32, u32)) -> Targets {
        let texture = |(width, height): (u32, u32), usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Bloom"),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let copy = texture(size, wgpu::TextureUsages::COPY_DST);
        let small = texture(((size.0 / 4).max(1), (size.1 / 4).max(1)), wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let group = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Bloom"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: self.params.as_entire_binding() },
                ],
            })
        };
        Targets { size, from_copy: group(&copy.create_view(&Default::default())), from_small: group(&small), copy, small }
    }

    pub fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, screen: &wgpu::Texture, view: &wgpu::TextureView, strength: f32) {
        // Some surfaces cannot be copied from: no halo there.
        if !screen.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return;
        }
        let size = (screen.width(), screen.height());
        if self.targets.as_ref().map_or(true, |t| t.size != size) {
            self.targets = Some(self.targets(device, size));
        }
        let Some(t) = &self.targets else { return };
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&[strength, 0.0, 0.0, 0.0]));
        encoder.copy_texture_to_texture(screen.as_image_copy(), t.copy.as_image_copy(), screen.size());
        for (pipeline, group, target, load) in [
            (&self.extract, &t.from_copy, &t.small, wgpu::LoadOp::Clear(wgpu::Color::BLACK)),
            (&self.spread, &t.from_small, view, wgpu::LoadOp::Load),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Bloom"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

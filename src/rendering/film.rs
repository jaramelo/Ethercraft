//! The picture: the 3D scene is drawn into `scene` with light above white kept,
//! then halo and the ACES curve bring it to the window. The interface is drawn
//! after, in plain window colours.

/// Format of everything drawn in 3D.
pub const SCENE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const EXPOSURE: f32 = 0.92;

struct Targets {
    scene: wgpu::Texture,
    view: wgpu::TextureView,
    small: wgpu::TextureView,
    halo: wgpu::TextureView,
    from_scene: wgpu::BindGroup,
    from_small: wgpu::BindGroup,
    from_halo: wgpu::BindGroup,
}

pub struct Film {
    layout: wgpu::BindGroupLayout,
    halo_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
    extract: wgpu::RenderPipeline,
    spread: wgpu::RenderPipeline,
    develop: wgpu::RenderPipeline,
    targets: Targets,
}

fn picture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}

impl Film {
    pub fn new(device: &wgpu::Device, window: wgpu::TextureFormat, size: (u32, u32)) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("../../assets/shaders/film.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Film"),
            entries: &[
                picture(0),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
                entry(2, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            ],
        });
        let halo_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Film"), entries: &[picture(0)] });
        let pipeline = |entry_point, groups: &[&wgpu::BindGroupLayout], format| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Film"), bind_group_layouts: groups, push_constant_ranges: &[] });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Film"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &shader, entry_point: "vs", compilation_options: Default::default(), buffers: &[] },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point,
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                multiview: None,
            })
        };
        let extract = pipeline("extract", &[&layout], SCENE);
        let spread = pipeline("spread", &[&layout], SCENE);
        let develop = pipeline("develop", &[&layout, &halo_layout], window);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Film"), size: 16, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let targets = Self::targets(device, size, &layout, &halo_layout, &sampler, &params);
        Self { layout, halo_layout, sampler, params, extract, spread, develop, targets }
    }

    fn targets(device: &wgpu::Device, size: (u32, u32), layout: &wgpu::BindGroupLayout, halo_layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, params: &wgpu::Buffer) -> Targets {
        let texture = |(width, height): (u32, u32), usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Film"),
                size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: SCENE,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let quarter = (size.0 / 4, size.1 / 4);
        let scene = texture(size, wgpu::TextureUsages::COPY_SRC);
        let view = scene.create_view(&Default::default());
        let small = texture(quarter, wgpu::TextureUsages::empty()).create_view(&Default::default());
        let halo = texture(quarter, wgpu::TextureUsages::empty()).create_view(&Default::default());
        let group = |view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Film"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                    wgpu::BindGroupEntry { binding: 2, resource: params.as_entire_binding() },
                ],
            })
        };
        let from_halo = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Film"),
            layout: halo_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&halo) }],
        });
        Targets { from_scene: group(&view), from_small: group(&small), from_halo, scene, view, small, halo }
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        self.targets = Self::targets(device, size, &self.layout, &self.halo_layout, &self.sampler, &self.params);
    }

    pub fn scene(&self) -> &wgpu::Texture {
        &self.targets.scene
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.targets.view
    }

    /// `halo` 0 skips the halo passes.
    pub fn draw(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, window: &wgpu::TextureView, halo: f32) {
        let t = &self.targets;
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&[halo, EXPOSURE, 0.0, 0.0]));
        let passes: [(_, &[&wgpu::BindGroup], _); 3] = [
            (&self.extract, &[&t.from_scene], &t.small),
            (&self.spread, &[&t.from_small], &t.halo),
            (&self.develop, &[&t.from_scene, &t.from_halo], window),
        ];
        for (pipeline, groups, target) in passes.into_iter().skip(if halo > 0.0 { 0 } else { 2 }) {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Film"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            for (i, g) in groups.iter().enumerate() {
                pass.set_bind_group(i as u32, g, &[]);
            }
            pass.draw(0..3, 0..1);
        }
    }
}

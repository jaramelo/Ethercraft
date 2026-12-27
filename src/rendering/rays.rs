//! Sunbeams through leaves, doorways and ridges: marched at half size through
//! the sun shadow map, then laid over the finished 3D picture.
use glam::Mat4;

/// Shader source with what `sunlight.wgsl` declares in front.
#[macro_export]
macro_rules! sunlit_wgsl {
    ($file:literal) => {
        wgpu::ShaderSource::Wgsl(concat!(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/shaders/sunlight.wgsl")), include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/shaders/", $file))).into())
    };
}

pub struct Rays {
    format: wgpu::TextureFormat,
    params: wgpu::Buffer,
    params_group: wgpu::BindGroup,
    beams_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    march: wgpu::RenderPipeline,
    lay: wgpu::RenderPipeline,
    target: Option<((u32, u32), wgpu::TextureView, wgpu::BindGroup)>,
}

impl Rays {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, camera: &wgpu::BindGroupLayout, depth: &wgpu::BindGroupLayout, shadow: &wgpu::BindGroupLayout) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("Sunbeams"), source: sunlit_wgsl!("rays.wgsl") });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("Sunbeams"), entries });
        let params_layout = layout(&[entry(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None })]);
        let beams_layout = layout(&[
            entry(1, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
            entry(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
        ]);
        let pipeline = |entry_point, groups: &[&wgpu::BindGroupLayout], blend| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("Sunbeams"), bind_group_layouts: groups, push_constant_ranges: &[] });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Sunbeams"),
                layout: Some(&layout),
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
        // Screen blend: beams never burn what is already bright.
        let screen = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::OneMinusSrc, operation: wgpu::BlendOperation::Add };
        let march = pipeline("march", &[camera, &params_layout, depth, shadow], None);
        let lay = pipeline("lay", &[&beams_layout], Some(wgpu::BlendState { color: screen, alpha: screen }));
        let params = device.create_buffer(&wgpu::BufferDescriptor { label: Some("Sunbeams"), size: 80, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let params_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sunbeams"),
            layout: &params_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: params.as_entire_binding() }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        Self { format, params, params_group, beams_layout, sampler, march, lay, target: None }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        size: (u32, u32),
        inverse: Mat4,
        strength: f32,
        [camera, depth, shadow]: [&wgpu::BindGroup; 3],
    ) {
        let half = ((size.0 / 2).max(1), (size.1 / 2).max(1));
        if self.target.as_ref().map_or(true, |t| t.0 != half) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Sunbeams"),
                size: wgpu::Extent3d { width: half.0, height: half.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let beams = texture.create_view(&Default::default());
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Sunbeams"),
                layout: &self.beams_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&beams) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                ],
            });
            self.target = Some((half, beams, group));
        }
        let Some((_, beams, group)) = &self.target else { return };
        let mut data = [0.0_f32; 20];
        data[..16].copy_from_slice(&inverse.to_cols_array());
        data[16] = strength;
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&data));
        for (pipeline, target, load, groups) in [
            (&self.march, beams, wgpu::LoadOp::Clear(wgpu::Color::BLACK), &[camera, &self.params_group, depth, shadow][..]),
            (&self.lay, view, wgpu::LoadOp::Load, &[group][..]),
        ] {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Sunbeams"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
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

//! Scene depth for the translucent liquid pass. The opaque pass renders into
//! `texture`; before the liquids are drawn it is copied into `copy`, which the
//! water shader reads to know how much water lies between its surface and the
//! bed behind it (Beer–Lambert absorption, shoreline foam).
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub struct WaterDepth {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    copy: wgpu::Texture,
    params: wgpu::Buffer,
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
}

fn target(
    device: &wgpu::Device,
    size: (u32, u32),
    label: &str,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: size.0.max(1),
            height: size.1.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage,
        view_formats: &[],
    })
}

impl WaterDepth {
    pub fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water depth layout"),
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
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water depth params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (texture, view, copy, bind_group) = Self::targets(device, size, &layout, &params);
        Self {
            texture,
            view,
            copy,
            params,
            layout,
            bind_group,
        }
    }

    fn targets(
        device: &wgpu::Device,
        size: (u32, u32),
        layout: &wgpu::BindGroupLayout,
        params: &wgpu::Buffer,
    ) -> (
        wgpu::Texture,
        wgpu::TextureView,
        wgpu::Texture,
        wgpu::BindGroup,
    ) {
        let texture = target(
            device,
            size,
            "depth",
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        let view = texture.create_view(&Default::default());
        let copy = target(
            device,
            size,
            "water depth copy",
            wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let copy_view = copy.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water depth"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&copy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        (texture, view, copy, bind_group)
    }

    pub fn resize(&mut self, device: &wgpu::Device, size: (u32, u32)) {
        let (texture, view, copy, bind_group) =
            Self::targets(device, size, &self.layout, &self.params);
        self.texture = texture;
        self.view = view;
        self.copy = copy;
        self.bind_group = bind_group;
    }

    /// Near and far planes, so the shader can turn depth into metres.
    pub fn set_planes(&self, queue: &wgpu::Queue, near: f32, far: f32, submerged: bool) {
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[near, far, if submerged { 1.0 } else { 0.0 }, 0.0]),
        );
    }

    /// Snapshot of the opaque depth, taken between the two scene passes.
    pub fn snapshot(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            self.copy.as_image_copy(),
            self.texture.size(),
        );
    }
}

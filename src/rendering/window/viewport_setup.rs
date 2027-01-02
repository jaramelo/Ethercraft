//! GPU setup of the surface view: device, pipelines, textures and resize.
use super::*;

impl Viewport {
    /// Presentation waits for the display refresh (vsync).
    pub(super) fn vsync(&self) -> bool {
        self.config.present_mode == wgpu::PresentMode::Fifo
    }

    pub(super) async fn new(
        window: Arc<Window>,
        game: &Game,
        chunks: &ChunkStreamer,
    ) -> Result<Self, Box<dyn Error>> {
        let size = window.inner_size();
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or("no compatible GPU adapter found")?;
        let info = adapter.get_info();
        let gpu_name = format!("{} ({:?}, {:?}, {})", info.name, info.device_type, info.backend, info.driver_info);
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("Aether GPU"),
                    required_features: if crate::rendering::gpu_timer::wanted(&adapter) { crate::rendering::gpu_timer::FEATURES } else { wgpu::Features::empty() },
                    // Liquids take the texture array past the 256-layer default.
                    required_limits: wgpu::Limits {
                        max_texture_array_layers: adapter.limits().max_texture_array_layers,
                        ..Default::default()
                    },
                },
                None,
            )
            .await?;
        let device = Arc::new(device);
        let caps = surface.get_capabilities(&adapter);
        let capture = std::env::var_os("AETHER_CAPTURE_PATH")
            .map(PathBuf::from)
            .filter(|_| caps.usages.contains(wgpu::TextureUsages::COPY_SRC))
            .map(|path| {
                (
                    path,
                    std::env::var("AETHER_CAPTURE_AFTER")
                        .ok()
                        .and_then(|v| v.parse::<f32>().ok())
                        .unwrap_or(5.0),
                )
            });
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                // Needed for F2 screenshots as well as diagnostic captures.
                | if capture.is_some() || caps.usages.contains(wgpu::TextureUsages::COPY_SRC) {
                    wgpu::TextureUsages::COPY_SRC
                } else {
                    wgpu::TextureUsages::empty()
                },
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            // Vsync unless the player asked for no cap: Mailbox renders as
            // fast as the GPU allows and pinned a 4-thread i3 at 90%.
            present_mode: if super::uncapped() && caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
                wgpu::PresentMode::Immediate
            } else if game.graphics.fps_limit == 0 && caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
                wgpu::PresentMode::Mailbox
            } else {
                wgpu::PresentMode::Fifo
            },
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            // One frame in flight: input shows on screen a frame sooner.
            desired_maximum_frame_latency: std::env::var("AETHER_LATENCY").ok().and_then(|v| v.parse().ok()).unwrap_or(1),
        };
        surface.configure(&device, &config);
        let gpu_timer = crate::rendering::gpu_timer::GpuTimer::new(&device, &queue);
        let film = crate::rendering::film::Film::new(&device, config.format, (size.width, size.height));
        // From here on `format` is what the 3D scene is drawn in.
        let format = crate::rendering::film::SCENE;
        let water_depth = crate::rendering::water_depth::WaterDepth::new(&device, (size.width, size.height));
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera"),
            contents: bytemuck::cast_slice(&[0.0_f32; 124]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let camera_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("camera layout"),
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
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera bind group"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../../assets/shaders/voxel_render.wgsl").into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene layout"),
            bind_group_layouts: &[&camera_layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("scene pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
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
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        let orbital = crate::rendering::orbital::Orbital::new(&device, &camera_layout, format);
        let wireframe_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("block outline pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[Vertex::layout()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        // ---- Data-driven materials + procedural texture_2d_array ----
        let blocks = Arc::new(DynamicBlockRegistry::load_default());
        let layers = blocks_textures::build_layers(&blocks);
        let tones: Arc<[[f32; 3]]> = blocks_textures::tones(&layers).into();
        let surface_maps = crate::rendering::blocks_surface::build(&blocks, &layers);
        let item_icons = crate::rendering::item_icons::build(&blocks, &layers);
        let layer_count = layers.len() as u32;
        let fragment_palette: Vec<_> = layers
            .iter()
            .map(|layer| blocks_textures::fragment_palette(layer))
            .collect();
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain texture array"),
            view_formats: &[],
            size: wgpu::Extent3d {
                width: blocks_textures::TEX_SIZE,
                height: blocks_textures::TEX_SIZE,
                depth_or_array_layers: layer_count,
            },
            mip_level_count: blocks_textures::TEX_SIZE.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        });
        for (index, layer) in layers.iter().enumerate() {
            for (mip_level, pixels) in blocks_textures::mip_chain(layer).iter().enumerate() {
                let size = (blocks_textures::TEX_SIZE >> mip_level).max(1);
                queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: &texture,
                        mip_level: mip_level as u32,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: index as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    pixels,
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(size * 4),
                        rows_per_image: Some(size),
                    },
                    wgpu::Extent3d {
                        width: size,
                        height: size,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let normals = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain normal roughness array"),
            size: wgpu::Extent3d {
                width: blocks_textures::TEX_SIZE,
                height: blocks_textures::TEX_SIZE,
                depth_or_array_layers: layer_count,
            },
            mip_level_count: blocks_textures::TEX_SIZE.ilog2() + 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (layer, pixels) in surface_maps.layers.iter().enumerate() {
            for (mip, pixels) in crate::rendering::blocks_surface::mip_chain(pixels).iter().enumerate() {
                let size = (blocks_textures::TEX_SIZE >> mip).max(1);
                queue.write_texture(
                    wgpu::ImageCopyTexture {
                        texture: &normals,
                        mip_level: mip as u32,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: layer as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    pixels,
                    wgpu::ImageDataLayout {
                        offset: 0,
                        bytes_per_row: Some(size * 4),
                        rows_per_image: Some(size),
                    },
                    wgpu::Extent3d {
                        width: size,
                        height: size,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
        let normal_view = normals.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let mut material_params = surface_maps.materials.clone();
        // One vec4 per texture layer; 2048 × 16 B = 32 KiB, well inside the
        // 64 KiB uniform limit. Must match `Materials` in voxel_textured.wgsl.
        assert!(material_params.len() <= 2048, "{} texture layers exceed the material table", material_params.len());
        material_params.resize(2048, [0.0; 4]);
        let materials = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("terrain surface parameters"),
            contents: bytemuck::cast_slice(&material_params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            // Pixel-art nítida de perto, suave de longe: ampliar com Nearest
            // preserva o texel de 1,5 cm como pixel desenhado; reduzir e os
            // mips continuam lineares, senão o terreno distante cintila.
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            // wgpu exige todos os filtros lineares quando há anisotropia; com
            // ampliação Nearest ela cai para 1, como manda a especificação.
            anisotropy_clamp: 1,
            ..Default::default()
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain textures layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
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
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("terrain texture array view"),
            format: None,
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            aspect: wgpu::TextureAspect::All,
            base_mip_level: 0,
            mip_level_count: None,
            base_array_layer: 0,
            array_layer_count: None,
        });
        let texture_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("terrain textures bind group"),
            layout: &texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&normal_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: materials.as_entire_binding(),
                },
            ],
        });
        let shadow = crate::rendering::shadow::Shadow::new(&device, &texture_layout);
        let rays = crate::rendering::rays::Rays::new(&device, format, &camera_layout, &water_depth.layout, &shadow.layout);
        let terrain_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("terrain textured shader"),
            source: crate::sunlit_wgsl!("voxel_textured.wgsl"),
        });
        let terrain_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain pipeline layout"),
            bind_group_layouts: &[
                &camera_layout,
                &texture_layout,
                &shadow.empty_layout,
                &shadow.layout,
            ],
            push_constant_ranges: &[],
        });
        let terrain_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain pipeline"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &terrain_shader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[VoxelVertex::desc()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &terrain_shader,
                entry_point: "fs_main",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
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
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        // The horizon: same materials, own depth range behind every voxel.
        let horizon_group = crate::rendering::horizon_view::layout(&device);
        let horizon_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("horizon pipeline layout"),
            bind_group_layouts: &[&camera_layout, &texture_layout, &horizon_group, &shadow.layout],
            push_constant_ranges: &[],
        });
        let horizon_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("horizon pipeline"),
            layout: Some(&horizon_layout),
            vertex: wgpu::VertexState {
                module: &terrain_shader,
                entry_point: "vs_horizon",
                compilation_options: Default::default(),
                buffers: &[crate::rendering::horizon_view::VERTEX, crate::rendering::horizon_view::INSTANCE],
            },
            fragment: Some(wgpu::FragmentState {
                module: &terrain_shader,
                entry_point: "fs_horizon",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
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
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        let liquid_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("liquid pipeline layout"),
            bind_group_layouts: &[
                &camera_layout,
                &texture_layout,
                &water_depth.layout,
                &shadow.layout,
            ],
            push_constant_ranges: &[],
        });
        let liquid_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("liquid pipeline"),
            layout: Some(&liquid_layout),
            vertex: wgpu::VertexState {
                module: &terrain_shader,
                entry_point: "vs_main",
                compilation_options: Default::default(),
                buffers: &[VoxelVertex::desc()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &terrain_shader,
                entry_point: "fs_liquid",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                // Water carries the refracted bed itself: only the nearest
                // surface may show, whatever order chunks are drawn in.
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        let cover_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ground cover shader"),
            source: crate::sunlit_wgsl!("ground_cover.wgsl"),
        });
        let cover_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("alpha cutout vegetation"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &cover_shader,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[VoxelVertex::desc()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &cover_shader,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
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
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        let crack_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("crack shader"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../../assets/shaders/crack.wgsl").into(),
            ),
        });
        let crack_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("crack pipeline"),
            layout: Some(&terrain_layout),
            vertex: wgpu::VertexState {
                module: &crack_shader,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[VoxelVertex::desc()],
            },
            fragment: Some(wgpu::FragmentState {
                module: &crack_shader,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        let origin = game.position();
        let basis = game.render_basis();
        let terrain = std::collections::HashMap::new();
        let far_anchor = game.position();
        let mesh_arena = MeshArena::new(&device, 128, 32);
        let horizon = crate::rendering::horizon_view::Horizon::new(&device, blocks.clone(), tones, &horizon_group);
        let props = GpuMesh::new(&device, &scene::Mesh::default());
        let actors = GpuMesh::new(&device, &scene::characters(game, origin, basis));
        let mothership = GpuMesh::new(&device, &scene::mothership(game, origin, basis));
        let sky = crate::rendering::sky::Sky::new(&device, format);
        let clouds = crate::rendering::clouds::Clouds::new(&device, format);
        let (globe, orbit_ship) = (None, None);
        let ui = NavUi::new(&window, &device, config.format);
        let menu_ui = MenuUi::new(&window, &device, config.format);
        let mut hud_ui = HudUi::new(&window, &device, config.format);
        hud_ui.set_icons(item_icons);
        let gpu_particles =
            crate::rendering::gpu_particles::GpuParticles::new(&device, &queue, format);
        let terrain_jobs = crate::rendering::terrain_jobs::TerrainJobs::new(blocks.clone());
        let mut viewport = Self {
            surface,
            device,
            queue,
            config,
            water_depth,
            gpu_timer,
            gpu_name,
            film,
            rays,
            shadow,
            window: window.clone(),
            menu_ui,
            hud_ui,
            gpu_particles,
            sky,
            clouds,
            pipeline,
            wireframe_pipeline,
            camera_buffer,
            camera_bind_group,
            texture_bind_group,
            terrain_pipeline,
            horizon_pipeline,
            horizon,
            mask_dirty: true,
            liquid_pipeline,
            crack_pipeline,
            cover_pipeline,
            ground_cover: TerrainGpuMesh::empty(),
            cover_state: (0, 0),
            cover_origin: DVec3::ZERO,
            crack: None,
            crack_key: None,
            blocks: blocks.clone(),
            fragment_palette,
            terrain,
            terrain_planet_seed: game.planet.seed,
            mesh_arena,
            terrain_jobs,
            mesh_pending: Default::default(),
            mesh_epoch: 0,
            far_pending: false,
            visibility_end: lod::SURFACE_VISIBILITY_END_M,
            far_dirty: true,
            far_updated: Instant::now(),
            far_submitted: Instant::now(),
            far_anchor,
            mothership,
            hull_key: None,
            hull_mesh: None,
            props,
            prop_field: crate::rendering::prop_field::PropField::new(),
            hot_springs: Vec::new(),
            steam_clock: 0.0,
            rain_shelter: (DVec3::ZERO, [false; SHELTER_SIDE * SHELTER_SIDE]),
            leaf_canopy: [(0.0, 0); SHELTER_SIDE * SHELTER_SIDE],
            petals: None,
            wetness: 0.0,
            shelter_clock: 0.0,
            actors,
            globe,
            orbital,
            hull_globe: None,
            globe_cache: None,
            globe_job: None,
            orbit_ship,
            outline: None,
            mining: None,
            creative_break: None,
            hull_mining: None,
            ui,
            origin,
            basis,
            cloud_time: 0.0,
            camera_clearance: 1.0,
            capture,
        };
        viewport.remesh(chunks, game);
        Ok(viewport)
    }

    pub(super) fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.config.width = size.width;
        self.config.height = size.height;
        self.surface.configure(&self.device, &self.config);
        self.film.resize(&self.device, (size.width, size.height));
        self.water_depth
            .resize(&self.device, (size.width, size.height));
    }
}

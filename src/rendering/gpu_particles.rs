//! GPU-owned particle lifetime/integration; CPU uploads only new emitters.
pub struct GpuParticles {
    buffer: wgpu::Buffer,
    params: wgpu::Buffer,
    compute: wgpu::ComputePipeline,
    render: wgpu::RenderPipeline,
    simulation: wgpu::BindGroup,
    uniforms: wgpu::BindGroup,
    sprites: wgpu::BindGroup,
    cursor: u64,
    ambient_accumulator: f32,
    firefly_accumulator: f32,
    /// Pollen, falling leaves, embers, breath.
    life_accumulators: [f32; 5],
    weather_accumulator: f32,
    weather_salt: u64,
    /// Scene brightness applied to block fragments.
    pub light: f32,
}
const COUNT: u32 = 16_384;
const STRIDE: u64 = 48;
impl GpuParticles {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("GPU particles"),
            size: u64::from(COUNT) * STRIDE,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&buffer, 0, &vec![0u8; COUNT as usize * STRIDE as usize]);
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle params"),
            size: 112,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let simulation = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        // Render-only group: uniform only, so the render pass does not
        // re-bind the compute STORAGE_READ_WRITE buffer.
        let uniforms_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle uniforms layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let uniforms = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particle uniforms"),
            layout: &uniforms_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: params.as_entire_binding(),
            }],
        });
        let sprite_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("spark sprite"),
            size: wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!(
            "../../assets/seed_world/particles/spark_albedo.png"
        )))
        .read_info()
        .expect("spark PNG");
        let mut pixels = vec![0; reader.output_buffer_size()];
        reader.next_frame(&mut pixels).expect("spark pixels");
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(64),
            },
            wgpu::Extent3d {
                width: 64,
                height: 64,
                depth_or_array_layers: 1,
            },
        );
        let view = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sprites = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &sprite_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particle compute/render"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../assets/shaders/particles.wgsl").into(),
            ),
        });
        let compute_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let compute = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: Some(&compute_layout),
            module: &shader,
            entry_point: "simulate",
            compilation_options: Default::default(),
        });
        let render_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&uniforms_layout, &sprite_layout],
            push_constant_ranges: &[],
        });
        let render = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("textured particles"),
            layout: Some(&render_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[],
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
                depth_compare: wgpu::CompareFunction::LessEqual,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
        });
        Self {
            buffer,
            params,
            compute,
            render,
            simulation,
            uniforms,
            sprites,
            cursor: 0,
            ambient_accumulator: 0.0,
            weather_accumulator: 0.0,
            weather_salt: 0,
            firefly_accumulator: 0.0,
            life_accumulators: [0.0; 5],
            light: 1.0,
        }
    }
    /// One chip of a broken block, in local camera coordinates. It falls under
    /// gravity with `color` taken from a pixel of the block's own texture.
    pub fn emit_fragment(
        &mut self,
        queue: &wgpu::Queue,
        position: [f32; 3],
        velocity: [f32; 3],
        life: f32,
        color: [f32; 3],
    ) {
        let data = [
            position[0],
            position[1],
            position[2],
            life,
            velocity[0],
            velocity[1],
            velocity[2],
            0.0,
            color[0],
            color[1],
            color[2],
            1.0,
        ];
        queue.write_buffer(
            &self.buffer,
            self.cursor % u64::from(COUNT) * STRIDE,
            bytemuck::cast_slice(&data),
        );
        self.cursor += 1;
    }

    pub fn emit_steam(&mut self, queue: &wgpu::Queue, position: [f32; 3]) {
        let hash = crate::core::seed::mix64(self.cursor);
        let jitter = |shift: u32| ((hash >> shift) & 1023) as f32 / 1023.0 - 0.5;
        let data = [
            position[0] + jitter(0) * 4.0,
            position[1] + 0.25,
            position[2] + jitter(10) * 4.0,
            2.4,
            jitter(20) * 0.2,
            0.55,
            jitter(30) * 0.2,
            3.0,
            0.8,
            0.85,
            0.88,
            1.0,
        ];
        queue.write_buffer(
            &self.buffer,
            self.cursor % u64::from(COUNT) * STRIDE,
            bytemuck::cast_slice(&data),
        );
        self.cursor += 1;
    }

    /// Fireflies around the player: a few dozen living points of light that
    /// blink and wander. `fireflies` is 0 on worlds without a biosphere.
    pub fn emit_fireflies(
        &mut self,
        queue: &wgpu::Queue,
        eye: [f32; 3],
        dt: f32,
        seed: u64,
        density: f32,
    ) {
        if density <= 0.0 {
            return;
        }
        self.firefly_accumulator = (self.firefly_accumulator + dt * 9.0 * density).min(6.0);
        while self.firefly_accumulator >= 1.0 {
            self.firefly_accumulator -= 1.0;
            let hash = crate::core::seed::mix64(seed ^ 0x4649_5245 ^ self.cursor);
            let unit = |shift: u32| ((hash >> shift) & 65535) as f32 / 65535.0;
            // Warm yellow-green, or a cold cyan for the odd lineage.
            let tint = if hash & 7 == 0 {
                [0.45, 0.95, 0.90]
            } else {
                [0.85, 0.95, 0.35]
            };
            let data = [
                eye[0] + (unit(0) - 0.5) * 30.0,
                eye[1] + (unit(16) - 0.5) * 3.5 + 0.4,
                eye[2] + (unit(32) - 0.5) * 30.0,
                7.0,
                0.0,
                0.0,
                0.0,
                // Kind 4: the shader hovers and blinks this particle.
                4.0,
                tint[0],
                tint[1],
                tint[2],
                1.0,
            ];
            queue.write_buffer(
                &self.buffer,
                self.cursor % u64::from(COUNT) * STRIDE,
                bytemuck::cast_slice(&data),
            );
            self.cursor += 1;
        }
    }

    /// Precipitation around the eye in the render-local frame (Y = up).
    /// Kinds: 5 rain, 6 acid rain, 7 snow, 8 wind-blown dust. Spawned in a
    /// 36 m box above the camera; the GPU only integrates a constant fall.
    pub fn emit_weather(
        &mut self,
        queue: &wgpu::Queue,
        eye: [f32; 3],
        dt: f32,
        seed: u64,
        weather: crate::simulation::environment::Weather,
        cargo: Option<crate::universe::livestorm::Cargo>,
        // The rain carries lime and falls white.
        lime: bool,
        // Wind of the tide, metres a second: rain falls aslant in it.
        wind: [f32; 3],
        sheltered: &dyn Fn([f32; 3]) -> bool,
    ) {
        use crate::simulation::environment::Weather as W;
        let (kind, rate, fall, tint, life) = match weather {
            // Budget: rate × life must stay under the 4096-particle ring.
            W::Rain => (5.0, 1100.0, [0.0, -11.0, 0.0], [0.62, 0.70, 0.80], 1.4),
            W::AcidRain => (6.0, 1000.0, [0.0, -10.0, 0.0], [0.62, 0.78, 0.22], 1.5),
            W::CryoBlizzard => (7.0, 800.0, [2.2, -1.3, 0.6], [0.92, 0.95, 1.0], 4.0),
            W::DustStorm => (8.0, 300.0, [5.5, -0.3, 1.2], [0.62, 0.42, 0.24], 4.0),
            // v8 family climates.
            W::AshFall => (7.0, 600.0, [0.6, -1.4, 0.3], [0.42, 0.40, 0.38], 5.0),
            W::MethaneRain => (5.0, 700.0, [0.0, -4.5, 0.0], [0.86, 0.58, 0.26], 3.0),
            W::VolatileSnow => (7.0, 650.0, [0.2, -0.9, 0.1], [0.86, 0.92, 1.0], 5.5),
            W::ElectricStorm => (5.0, 1400.0, [1.2, -12.0, 0.4], [0.55, 0.60, 0.70], 1.3),
            W::IonStorm => (8.0, 240.0, [0.8, 0.25, 0.4], [0.45, 1.0, 0.55], 5.0),
            W::Clear | W::Fog => return,
        };
        let mut fall: [f32; 3] = fall;
        if kind < 6.5 {
            (fall[0], fall[2]) = (fall[0] + wind[0] * 0.6, fall[2] + wind[2] * 0.6);
        }
        self.weather_accumulator = (self.weather_accumulator + dt * rate).min(64.0);
        while self.weather_accumulator >= 1.0 {
            self.weather_accumulator -= 1.0;
            // A salt distinct from the ring cursor: rejected (sheltered) drops
            // do not consume a slot but must still move to a new position.
            self.weather_salt = self.weather_salt.wrapping_add(1);
            let hash = crate::core::seed::mix64(seed ^ 0x5745_4154 ^ self.weather_salt);
            let unit = |shift: u32| ((hash >> shift) & 65535) as f32 / 65535.0;
            // A living storm: some drops shine, or some are drifting seeds.
            use crate::universe::livestorm::Cargo;
            let (kind, fall, tint, life, own) = match cargo {
                Some(Cargo::Glow) if hash >> 48 & 3 == 0 => (kind, fall, [0.20, 0.95, 0.80], life, 2.0),
                Some(Cargo::Seeds) if hash >> 48 & 7 == 0 => (7.0, [1.4, -1.5, 0.5], [0.93, 0.84, 0.58], 5.0, 1.0),
                _ if lime && weather == W::Rain => (kind, fall, [0.96, 0.94, 0.88], life, 1.0),
                _ => (kind, fall, tint, life, 1.0),
            };
            // Start upwind for drifting kinds, so the box stays filled.
            let data = [
                eye[0] + (unit(0) - 0.5) * 36.0 - fall[0] * life * 0.5,
                eye[1] + unit(16) * 14.0 + 1.0,
                eye[2] + (unit(32) - 0.5) * 36.0 - fall[2] * life * 0.5,
                life,
                fall[0],
                fall[1],
                fall[2],
                kind,
                tint[0],
                tint[1],
                tint[2],
                own,
            ];
            // Under canopy or roof nothing falls: test where the drop starts
            // and where its drift ends. Wind-blown dust ignores cover.
            let landing = [data[0] + fall[0] * life, eye[1], data[2] + fall[2] * life];
            if kind < 7.5 && (sheltered([data[0], eye[1], data[2]]) || sheltered(landing)) {
                continue;
            }
            queue.write_buffer(
                &self.buffer,
                self.cursor % u64::from(COUNT) * STRIDE,
                bytemuck::cast_slice(&data),
            );
            self.cursor += 1;
        }
    }

    fn push(&mut self, queue: &wgpu::Queue, data: [f32; 12]) {
        queue.write_buffer(
            &self.buffer,
            self.cursor % u64::from(COUNT) * STRIDE,
            bytemuck::cast_slice(&data),
        );
        self.cursor += 1;
    }

    /// Advances accumulator `slot` by `rate`·dt and returns how many
    /// particles to spawn now (bounded so a stall never bursts).
    fn due(&mut self, slot: usize, rate: f32, dt: f32) -> u32 {
        let acc = &mut self.life_accumulators[slot];
        *acc = (*acc + dt * rate.max(0.0)).min(8.0);
        let n = acc.floor();
        *acc -= n;
        n as u32
    }

    fn roll(&self, seed: u64, salt: u64) -> u64 {
        crate::core::seed::mix64(seed ^ salt ^ self.cursor.wrapping_mul(0x9E37_79B9))
    }

    /// Kind 9: pollen and spores drifting in daylight (render-local, Y up).
    pub fn emit_pollen(&mut self, queue: &wgpu::Queue, eye: [f32; 3], dt: f32, seed: u64, rate: f32, tint: [f32; 3]) {
        for _ in 0..self.due(0, rate, dt) {
            let h = self.roll(seed, 0x504f_4c4c);
            let u = |s: u32| ((h >> s) & 65535) as f32 / 65535.0;
            self.push(queue, [
                eye[0] + (u(0) - 0.5) * 22.0,
                eye[1] + (u(16) - 0.4) * 5.0,
                eye[2] + (u(32) - 0.5) * 22.0,
                6.0 + u(48) * 4.0,
                0.0, 0.0, 0.0,
                9.0,
                tint[0], tint[1], tint[2], 1.0,
            ]);
        }
    }

    /// Kind 7: seeds and dust that a strong wind carries past the eye.
    /// `wind` is in metres a second, render-local.
    pub fn emit_gust(&mut self, queue: &wgpu::Queue, eye: [f32; 3], dt: f32, seed: u64, rate: f32, wind: [f32; 3], tint: [f32; 3]) {
        const LIFE_S: f32 = 3.0;
        for _ in 0..self.due(4, rate, dt) {
            let h = self.roll(seed, 0x4755_5354);
            let u = |s: u32| ((h >> s) & 65535) as f32 / 65535.0;
            let pace = 0.8 + u(48) * 0.5;
            // Starts upwind, so that it crosses the view half way through.
            self.push(queue, [
                eye[0] + (u(0) - 0.5) * 26.0 - wind[0] * pace * LIFE_S * 0.5,
                eye[1] + (u(16) - 0.35) * 7.0,
                eye[2] + (u(32) - 0.5) * 26.0 - wind[2] * pace * LIFE_S * 0.5,
                LIFE_S,
                wind[0] * pace, -0.15, wind[2] * pace,
                7.0,
                tint[0], tint[1], tint[2], 1.0,
            ]);
        }
    }

    /// Kind 10: a leaf let go by the canopy overhead. `canopy` holds the
    /// candidate spawn points (render-local) and their leaf colours.
    pub fn emit_leaves(&mut self, queue: &wgpu::Queue, dt: f32, seed: u64, rate: f32, canopy: &[([f32; 3], [f32; 3])]) {
        if canopy.is_empty() {
            return;
        }
        for _ in 0..self.due(1, rate, dt) {
            let h = self.roll(seed, 0x4c45_4146);
            let u = |s: u32| ((h >> s) & 65535) as f32 / 65535.0;
            let (at, tint) = canopy[(h as usize >> 3) % canopy.len()];
            let shade = 0.8 + u(48) * 0.35;
            self.push(queue, [
                at[0] + (u(0) - 0.5) * 3.5,
                at[1] - 0.5,
                at[2] + (u(16) - 0.5) * 3.5,
                9.0 + u(32) * 5.0,
                0.0, 0.0, 0.0,
                10.0,
                tint[0] * shade, tint[1] * shade, tint[2] * shade, 1.0,
            ]);
        }
    }

    /// Kind 11: self-lit embers rising on volcanic worlds.
    pub fn emit_embers(&mut self, queue: &wgpu::Queue, eye: [f32; 3], dt: f32, seed: u64, rate: f32) {
        for _ in 0..self.due(2, rate, dt) {
            let h = self.roll(seed, 0x454d_4252);
            let u = |s: u32| ((h >> s) & 65535) as f32 / 65535.0;
            self.push(queue, [
                eye[0] + (u(0) - 0.5) * 26.0,
                eye[1] - 2.0 + u(16) * 2.0,
                eye[2] + (u(32) - 0.5) * 26.0,
                3.0 + u(48) * 3.0,
                0.0, 0.0, 0.0,
                11.0,
                1.0, 0.45 + u(8) * 0.25, 0.10, 1.0,
            ]);
        }
    }

    /// What `game::blast` and its neighbours ask for (kinds 13 to 17).
    pub fn emit_spark(&mut self, queue: &wgpu::Queue, at: [f32; 3], vel: [f32; 3], life: f32, kind: f32, color: [f32; 3], size: f32) {
        self.push(queue, [at[0], at[1], at[2], life, vel[0], vel[1], vel[2], kind, color[0], color[1], color[2], size]);
    }

    /// Kind 12: burning air behind a falling stone, metres wide and self-lit,
    /// so it is seen from the horizon.
    pub fn emit_fireball(&mut self, queue: &wgpu::Queue, at: [f32; 3], life: f32) {
        self.push(queue, [at[0], at[1], at[2], life, 0.0, 0.0, 0.0, 12.0, 1.0, 0.62, 0.26, 1.0]);
    }

    /// Visible breath in extreme cold: a short puff of vapour (kind 3.3) in
    /// front of the helmet every couple of seconds.
    pub fn emit_breath(&mut self, queue: &wgpu::Queue, mouth: [f32; 3], forward: [f32; 3], dt: f32) {
        for _ in 0..self.due(3, 0.55, dt) {
            for i in 0..3 {
                let k = i as f32 * 0.12;
                self.push(queue, [
                    mouth[0] + forward[0] * (0.35 + k),
                    mouth[1] - 0.05,
                    mouth[2] + forward[2] * (0.35 + k),
                    0.9 + k,
                    forward[0] * 0.5, 0.15, forward[2] * 0.5,
                    3.3,
                    0.92, 0.95, 1.0, 1.0,
                ]);
            }
        }
    }

    /// Rate-limited local dust/spores; integration and drift remain GPU-owned.
    pub fn emit_ambient(&mut self, queue: &wgpu::Queue, eye: [f32; 3], dt: f32, seed: u64) {
        self.ambient_accumulator = (self.ambient_accumulator + dt * 24.0).min(8.0);
        while self.ambient_accumulator >= 1.0 {
            self.ambient_accumulator -= 1.0;
            let hash = crate::core::seed::mix64(seed ^ self.cursor);
            let unit = |shift: u32| ((hash >> shift) & 65535) as f32 / 65535.0;
            let data = [
                eye[0] + (unit(0) - 0.5) * 24.0,
                eye[1] + (unit(16) - 0.5) * 12.0,
                eye[2] + (unit(32) - 0.5) * 24.0,
                7.0,
                0.025,
                0.035,
                -0.018,
                1.0 + (hash & 1) as f32,
            ];
            queue.write_buffer(
                &self.buffer,
                self.cursor % u64::from(COUNT) * STRIDE,
                bytemuck::cast_slice(&data),
            );
            self.cursor += 1;
        }
    }
    pub fn update(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        mvp: &[f32; 16],
        dt: f32,
        right: [f32; 3],
        up: [f32; 3],
    ) {
        let mut data = mvp.to_vec();
        data.extend([
            right[0], right[1], right[2], self.light, up[0], up[1], up[2], 0.0, 0.0, -9.0, 0.0, dt,
        ]);
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&data));
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("particle simulation"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.compute);
        pass.set_bind_group(0, &self.simulation, &[]);
        pass.dispatch_workgroups(COUNT / 64, 1, 1);
    }
    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        pass.set_pipeline(&self.render);
        pass.set_bind_group(0, &self.uniforms, &[]);
        pass.set_bind_group(1, &self.sprites, &[]);
        pass.draw(0..6, 0..COUNT);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn wgsl_pipelines_compile_on_a_device() {
        let instance = wgpu::Instance::default();
        let Some(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: true,
            }))
        else {
            return; // no GPU available; shader validity audited by wgpu in release builds
        };
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("aether test device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
            },
            None,
        ))
        .expect("test device must be creatable");
        let _cover_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ground cover WGSL validation"),
            source: crate::sunlit_wgsl!("ground_cover.wgsl"),
        });
        let _sky = crate::rendering::sky::Sky::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        let _orbital_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("orbital WGSL validation"),
            source: wgpu::ShaderSource::Wgsl(
                include_str!("../../assets/shaders/orbital.wgsl").into(),
            ),
        });
        let _particles =
            super::GpuParticles::new(&device, &queue, wgpu::TextureFormat::Rgba8UnormSrgb);
        let _clouds =
            crate::rendering::clouds::Clouds::new(&device, wgpu::TextureFormat::Rgba8UnormSrgb);
        // Pipelines are created eagerly; shader compilation errors panic here.
    }
}

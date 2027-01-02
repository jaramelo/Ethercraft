//! Per-frame rendering: the menu front end and the in-game frame.
use super::*;

/// Past this the curtain has nothing left to hide.
const CURTAIN_GONE_M: f32 = 6_000.0;

/// Above this the ground is the globe and the sky is black.
pub(super) const SPACE_VIEW_M: f64 = 20_000.0;

impl Viewport {
    /// Menus render only their own backdrop and projected hull model. Do not
    /// rebuild the hidden terrain, actors, orbital planet or weather here.
    pub(super) fn frontend_frame(&mut self, game: &mut Game, fps: f64) -> Result<(), wgpu::SurfaceError> {
        let output = self.surface.get_current_texture()?;
        let view = output.texture.create_view(&Default::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("standalone front end"),
            });
        {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("front end clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }
        self.menu_ui.render(
            [self.config.width, self.config.height],
            &self.window,
            &self.device,
            &self.queue,
            &mut encoder,
            &view,
            game,
            fps,
            MenuMode::MainMenu,
        );
        let capture = if self
            .capture
            .as_ref()
            .is_some_and(|(_, after)| self.cloud_time >= *after)
        {
            let (path, _) = self.capture.take().unwrap();
            Some((
                path,
                crate::rendering::frame_capture::Capture::encode(
                    &self.device,
                    &mut encoder,
                    &output.texture,
                    self.config.width,
                    self.config.height,
                    self.config.format,
                ),
            ))
        } else {
            None
        };
        self.queue.submit(Some(encoder.finish()));
        output.present();
        if let Some((path, capture)) = capture {
            if let Err(error) = capture.write(&self.device, &path) {
                eprintln!("Frame capture failed: {error}");
            }
        }
        Ok(())
    }

    pub(super) fn frame(
        &mut self,
        game: &mut Game,
        app_state: AppState,
        fps: f64,
    ) -> Result<(), wgpu::SurfaceError> {
        if app_state == AppState::MainMenu {
            return self.frontend_frame(game, fps);
        }
        let trace_start = Instant::now();
        self.actors.update(
            &self.device,
            &self.queue,
            &scene::characters(game, self.origin, self.basis),
        );
        let trophies = super::super::ship_art::Trophies::of(game);
        let key = game.mothership.as_ref().map(|g| (g.anchor, g.revision, trophies.clone()));
        // A shift of the drawing origin forgets the key: without a ship there
        // was no other sign that the last one still had to go.
        if key != self.hull_key || key.is_none() && self.mothership.count > 0 {
            if let Some(grid) = game.mothership.as_ref() {
                if !self.hull_mesh.as_ref().is_some_and(|(r, t, _)| *r == grid.revision && *t == trophies) {
                    let hull = scene::mothership_local(grid, &trophies);
                    self.hull_mesh = Some((grid.revision, trophies, hull));
                }
                let (.., hull) = self.hull_mesh.as_ref().expect("built above");
                self.mothership.update(
                    &self.device,
                    &self.queue,
                    &scene::place_ship(hull, grid, self.origin, self.basis),
                );
            } else {
                self.mothership
                    .update(&self.device, &self.queue, &scene::Mesh::default());
            }
            self.hull_key = key;
        }
        let trace_actors = trace_start.elapsed().as_secs_f64() * 1000.0;
        let orbit = game.orbit_view;
        // No ground outside: the mothership, and the SSTO far up.
        let void = game.mode == Mode::Mothership || (game.mode == Mode::Ship && game.altitude() > SPACE_VIEW_M);
        let mut roof = Vec3::Y;
        let (eye, target, far) = if orbit {
            let radial = game.ship.normalize().as_vec3();
            let orbit_pos = radial
                * (6.3
                    + 1.5
                        * (1.0 + (game.ship.length() - game.planet.radius_m).max(0.0) / 500.0).ln()
                            as f32);
            (
                orbit_pos + radial * 9.0 + Vec3::new(5.0, 4.0, 12.0),
                orbit_pos * 0.5,
                50_000.0,
            )
        } else if game.first_person && game.mode == Mode::Ship {
            let (eye, (_, up, ahead)) = game.cabin_view();
            let axis = |v: DVec3| Vec3::new(v.dot(self.basis.0) as f32, v.dot(self.basis.1) as f32, v.dot(self.basis.2) as f32);
            let t = game.environment.time_s as f32;
            let shake = Vec3::new((t * 61.0).sin(), (t * 47.0).cos(), (t * 53.0).sin()) * 0.04 * game.camera_kick as f32;
            let eye = axis(eye - self.origin) + shake;
            roof = axis(up);
            (eye, eye + axis(ahead) * 10.0 + shake * 3.0, 50_000.0)
        } else if let Some(grid) = game.mothership.as_ref().filter(|_| game.space.helm) {
            // The helm looks through a camera on the roof of the hull.
            let axis = |v: DVec3| Vec3::new(v.dot(self.basis.0) as f32, v.dot(self.basis.1) as f32, v.dot(self.basis.2) as f32);
            let eye = axis(grid.hull_center() + grid.frame.1 * (grid.half_sizes[1] as f64 + 26.0) - self.origin);
            (eye, eye + axis(game.forward_direction()) * 10.0, 50_000.0)
        } else if game.first_person && matches!(game.mode, Mode::Foot | Mode::Mothership) {
            let delta = game.astronaut - self.origin;
            let actor = Vec3::new(
                delta.dot(self.basis.0) as f32,
                delta.dot(self.basis.1) as f32,
                delta.dot(self.basis.2) as f32,
            );
            let forward = game.forward_direction();
            let f = Vec3::new(
                forward.dot(self.basis.0) as f32,
                forward.dot(self.basis.1) as f32,
                forward.dot(self.basis.2) as f32,
            );
            let eye_axes = if game.crouched {
                crate::core::player::PLAYER_CROUCH_EYE_HEIGHT_M
            } else {
                crate::core::player::PLAYER_EYE_HEIGHT_M
            };
            let torso = if game.crouched {
                crate::core::player::PLAYER_CROUCH_TORSO_HEIGHT_M
            } else {
                crate::core::player::PLAYER_TORSO_HEIGHT_M
            };
            let motion = (game.foot_velocity.length() as f32 / 3.0).clamp(0.0, 1.0);
            let bob = if game.grounded && !game.swimming {
                (game.walk_phase * 2.0).sin() as f32 * 0.015 * motion * game.view_bob
            } else {
                0.0
            };
            let t = game.environment.time_s as f32;
            let shake = Vec3::new((t * 61.0).sin(), (t * 47.0).cos(), (t * 53.0).sin()) * 0.035 * game.camera_kick as f32 * (game.view_bob / 0.6).min(1.0);
            let eye_local = actor + Vec3::Y * ((eye_axes - torso) as f32 + bob) + shake;
            // Cover the distant terrain. The enclosed-spawn wall was a hull
            // placement bug, not a far-plane issue.
            (eye_local, eye_local + f * 10.0 + shake * 4.0, 50_000.0)
        } else {
            let delta = game.position() - self.origin;
            let actor = Vec3::new(
                delta.dot(self.basis.0) as f32,
                delta.dot(self.basis.1) as f32,
                delta.dot(self.basis.2) as f32,
            );
            let side = if game.camera_front && game.mode == Mode::Foot {
                -1.0
            } else {
                1.0
            };
            let length = if game.mode == Mode::Ship { 19.0 } else { 7.0 };
            let target = actor + Vec3::Y * if game.mode == Mode::Ship { 2.0 } else { 1.0 };
            let wanted = if game.mode == Mode::Ship {
                let (p, y) = (if void { game.pitch as f32 } else { 0.0 }, game.yaw as f32);
                let direction = Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) * side;
                actor - direction * length + Vec3::new(0.0, 6.0, 0.0)
            } else {
                // On foot the camera orbits the head with the mouse, up and
                // down too, as Minecraft's F5 views do.
                let (p, y) = (game.pitch as f32, game.yaw as f32);
                let direction = Vec3::new(y.sin() * p.cos(), p.sin(), y.cos() * p.cos()) * side;
                target - direction * 4.5
            };
            // Pulled in front of terrain by `update_camera_clearance`.
            (
                target + (wanted - target) * self.camera_clearance,
                target,
                50_000.0,
            )
        };
        let lens = (game.fov_deg
                + if game.dynamic_fov && game.mode == Mode::Foot {
                    game.sprint_blend as f32 * 6.0
                } else {
                    0.0
                })
            .to_radians();
        let lens = if game.mode == Mode::Foot { 2.0 * ((lens * 0.5).tan() / game.hands.zoom() as f32).atan() } else { lens };
        let aspect = self.config.width as f32 / self.config.height as f32;
        let projection = Mat4::perspective_rh(lens, aspect, 0.05, far);
        self.water_depth
            .set_planes(&self.queue, 0.05, far, game.eye_liquid.is_some());
        // Damage tilt: the view rolls briefly sideways when hurt.
        let tilt = if game.mode == Mode::Foot && game.hurt_flash > 0.0 && !game.calm_view {
            ((game.hurt_flash / 0.45) as f32 * std::f32::consts::PI).sin() * 0.14
        } else {
            0.0
        };
        let view_up = Quat::from_axis_angle((target - eye).normalize_or_zero(), tilt) * roof;
        let look = Mat4::look_at_rh(eye, target, view_up);
        let mvp = (projection * look).to_cols_array();
        let on_screen = Mat4::from_cols_array(&mvp);
        self.hud_ui.name_tags = game
            .party
            .peers
            .iter()
            .filter_map(|p| {
                let pose = p.pose.filter(|q| q.planet == game.planet.seed && q.mode == u8::from(game.mode == Mode::Mothership) * 2)?;
                let head = p.at + p.at.normalize_or_zero() * 1.45;
                let distance = p.at.distance(game.astronaut);
                let clip = on_screen * crate::rendering::scene::local(head, self.origin, self.basis).extend(1.0);
                (distance < 80.0 && clip.w > 0.1).then(|| (p.name.clone(), [clip.x / clip.w, clip.y / clip.w], pose.health))
            })
            .collect();
        // The landing site, drawn over the world while this side faces it.
        self.hud_ui.target = game.landing_site.map(glam::DVec3::from_array).and_then(|site| {
            let out = site.normalize_or_zero();
            let on_foot = game.mode == Mode::Foot;
            let here = game.position();
            let at = out * if on_foot { here.length() } else { game.planet.radius_m };
            let metres = at.distance(here);
            if game.mode == Mode::Mothership || (on_foot && metres < 30.0) || (!on_foot && (here - at).dot(out) <= 0.0) {
                return None;
            }
            let clip = on_screen * crate::rendering::scene::local(at, self.origin, self.basis).extend(1.0);
            (clip.w > 0.1).then(|| crate::rendering::gameplay_hud::Target { name: if on_foot { "Marcador" } else { "Local de pouso" }, at: [clip.x / clip.w, clip.y / clip.w], metres })
                .filter(|t| t.at.iter().all(|v| v.abs() < 0.95))
        });
        // The echo is drawn over the rock: it shows what the eye cannot see.
        let on_glass = |p: DVec3| {
            let clip = on_screen * crate::rendering::scene::local(p, self.origin, self.basis).extend(1.0);
            let at = [clip.x / clip.w, clip.y / clip.w];
            (clip.w > 0.1 && at[0].abs() < 1.05 && at[1].abs() < 1.05).then_some((at, clip.w))
        };
        self.hud_ui.signs = crate::rendering::space_hud::signs(game, |p| on_glass(p).map(|g| g.0));
        self.hud_ui.echo_walls.clear();
        self.hud_ui.echo_life.clear();
        if game.mode == Mode::Foot {
            let echo = &game.echo;
            self.hud_ui.echo_walls.extend(echo.walls.iter().filter_map(|(p, path, unseen)| {
                let glow = echo.glow(*path);
                (glow > 0.02).then(|| on_glass(*p)).flatten().map(|(at, far)| (at, far, glow, *unseen))
            }));
            self.hud_ui.echo_life.extend(echo.heard.iter().filter_map(|h| {
                let glow = echo.glow(h.path);
                (glow > 0.02).then(|| on_glass(h.at)).flatten().map(|(at, far)| (at, far, glow, h.name.clone()))
            }));
            let scout = &game.scout;
            self.hud_ui.echo_walls.extend(scout.marks.iter().filter_map(|m| {
                let glow = scout.mark_glow(m);
                (glow > 0.02).then(|| on_glass(m.at)).flatten().map(|(at, far)| (at, far, glow, m.unseen))
            }));
            self.hud_ui.echo_life.extend(scout.life.iter().filter_map(|l| {
                let glow = scout.life_glow(l);
                (glow > 0.02).then(|| on_glass(l.at)).flatten().map(|(at, far)| (at, far, glow, l.name.clone()))
            }));
        }
        self.service_globes(game);
        if void && !orbit {
            let seed = game.planet.seed;
            if self.hull_globe.as_ref().map(|g| g.0) != Some(seed) {
                // Until the background build lands, the windows show space only.
                self.hull_globe = self
                    .globe_cache
                    .as_ref()
                    .filter(|cache| cache.0 == seed)
                    .map(|cache| (seed, cache.1.clone(), GpuMesh::new(&self.device, &Mesh::default())));
            }
            if let Some((_, base, gpu)) = self.hull_globe.as_mut() {
                let placed = scene::globe_from_hull(
                    base,
                    game.planet.radius_m,
                    self.origin,
                    self.basis,
                    eye,
                );
                gpu.update(&self.device, &self.queue, &placed);
            }
        }
        let planet_center = Vec3::new(
            (-self.origin).dot(self.basis.0) as f32,
            (-self.origin).dot(self.basis.1) as f32,
            (-self.origin).dot(self.basis.2) as f32,
        );
        let profile = crate::rendering::sky_profile::SkyProfile::for_planet(&game.planet);
        let globe_center = if orbit {
            Vec3::ZERO
        } else {
            // The hull's planet is shrunk toward the eye by the same factor
            // as its geometry (scene::globe_from_hull).
            eye + (planet_center - eye) * 0.001
        };
        self.orbital.update(
            &self.queue,
            globe_center,
            profile.pressure,
            profile.horizon,
            game.environment.time_s as f32,
        );
        let world_sun = game.environment.sun_direction();
        let has_moon = game.has_moon();
        let noon = game.environment.noon_at(game.position().to_array());
        let eclipse = crate::universe::heavens::eclipse(game.planet.seed, has_moon, game.local_day(), noon) as f32;
        let elevation = game.environment.sun_elevation(game.position().to_array()) as f32;
        // Endless dawn: the sky glow lights the ground, not only the low sun.
        let daylight = if crate::universe::twilight::locked(game.planet.seed) {
            crate::universe::twilight::daylight(f64::from(elevation)) as f32
        } else {
            elevation.max(0.0)
        } * eclipse;
        self.gpu_particles.light = 0.3 + 0.7 * daylight;
        let sun_dir = DVec3::new(
            world_sun.dot(self.basis.0),
            world_sun.dot(self.basis.1),
            world_sun.dot(self.basis.2),
        );
        let weather_opacity = match game.environment.weather {
            crate::simulation::environment::Weather::Clear => 0.0,
            crate::simulation::environment::Weather::DustStorm => 0.65,
            crate::simulation::environment::Weather::AcidRain => 0.4,
            crate::simulation::environment::Weather::CryoBlizzard => 0.75,
            crate::simulation::environment::Weather::Rain => 0.45,
            crate::simulation::environment::Weather::Fog => 0.55,
            crate::simulation::environment::Weather::AshFall => 0.6,
            crate::simulation::environment::Weather::MethaneRain => 0.5,
            crate::simulation::environment::Weather::VolatileSnow => 0.45,
            crate::simulation::environment::Weather::ElectricStorm => 0.8,
            crate::simulation::environment::Weather::IonStorm => 0.35,
        };
        // A diver sees the liquid first and the sky through what is above.
        let underwater = game.eye_liquid.and_then(crate::universe::liquid::get);
        let murk = |daylight: f32| underwater.map(|l| l.rgb.map(|c| c * (0.15 + daylight * 0.6)));
        let sunk = underwater.map_or(0.0, |liquid| {
            // The surface hides as much from below as it does from above, here
            // in metres of the fog of the shader.
            let film = -(1.0 - f64::from(liquid.alpha).min(0.95)).ln() / 0.035;
            let up = game.position().normalize();
            game.generator
                .column(crate::core::math::Vec3d::new(up.x, up.y, up.z), game.planet.radius_m)
                .liquid()
                .map_or(1.0, |(_, level)| (level - game.eye_position().length()).clamp(0.2, 500.0))
                + film
        }) as f32;
        self.sky.update(
            &self.queue,
            crate::rendering::sky::SkyFrame {
                // Rotation-only: the sky reconstructs view directions without
                // subtracting a possibly huge eye position in f32.
                inverse: (projection * Mat4::look_at_rh(Vec3::ZERO, target - eye, view_up))
                    .inverse(),
                center: if orbit { Vec3::ZERO } else { planet_center },
                eye,
                radius: game.planet.radius_m as f32,
                profile,
                sun: if orbit {
                    world_sun.as_vec3()
                } else {
                    sun_dir.as_vec3()
                },
                elevation,
                daylight,
                time: game.environment.time_s as f32,
                star_seed: game.navigation.active_system().system_seed as u32,
                weather: weather_opacity,
                stellar_light: crate::rendering::sky_profile::SkyProfile::starlight_for(
                    game.planet.seed,
                    crate::rendering::sky_profile::SkyProfile::stellar_light(
                        game.navigation.active_system().star_kind,
                        elevation,
                        profile.pressure,
                    )
                    .map(|c| c * eclipse),
                ),
                bodies: crate::rendering::sky_v10::extras(
                    game.navigation.active_system().system_seed,
                    game.planet.seed,
                    world_sun,
                    self.basis,
                    game.local_day(),
                    game.environment.moon_at(game.position().to_array()),
                    game.is_moon(),
                    eclipse,
                ),
                // The mothership parks 250 km up: black sky with stars.
                space: orbit || void,
                // The horizon fades into the terrain fog colour so fully
                // fogged distant silhouettes disappear into the sky.
                fog: {
                    let c = murk(daylight).unwrap_or_else(|| profile.fog_color(daylight, elevation, weather_opacity));
                    let on = !orbit && !void;
                    // Above one, the rest is the metres of liquid overhead.
                    [c[0], c[1], c[2], if on { 1.0 + sunk } else { 0.0 }]
                },
                basis: if orbit {
                    (DVec3::X, DVec3::Y, DVec3::Z)
                } else {
                    self.basis
                },
            },
        );
        let inv = Mat4::from_cols_array(&mvp).inverse();
        let inv_arr: [f32; 16] = inv.to_cols_array();
        // Cloud base above the mean radius, never closer than 250 m over the
        // local ground (mountain tops stay below the layer).
        let cloud_base = ((game.planet.radius_m + crate::rendering::clouds::CLOUD_BASE_ALTITUDE_M
            - self.origin.length()) as f32)
            .max(250.0);
        let coverage = match game.environment.weather {
            crate::simulation::environment::Weather::Clear => 0.28,
            crate::simulation::environment::Weather::DustStorm => 0.55,
            crate::simulation::environment::Weather::AcidRain => 0.72,
            crate::simulation::environment::Weather::CryoBlizzard => 0.80,
            crate::simulation::environment::Weather::Rain => 0.78,
            crate::simulation::environment::Weather::Fog => 0.50,
            crate::simulation::environment::Weather::AshFall => 0.70,
            crate::simulation::environment::Weather::MethaneRain => 0.82,
            crate::simulation::environment::Weather::VolatileSnow => 0.65,
            crate::simulation::environment::Weather::ElectricStorm => 0.95,
            crate::simulation::environment::Weather::IonStorm => 0.50,
        } * (game.planet.atmosphere().surface_pressure_pa / 101_325.0)
            .clamp(0.0, 1.0) as f32;
        self.clouds.update(
            &self.queue,
            &inv_arr,
            [sun_dir.x as f32, sun_dir.y as f32, sun_dir.z as f32],
            self.cloud_time,
            eye.to_array(),
            cloud_base,
            coverage,
            daylight,
        );
        let mut camera_data = mvp.to_vec();
        let mut sky = profile.fog_color(daylight, elevation, weather_opacity);
        if let Some(murk) = murk(daylight) {
            sky = murk;
        }
        // What the clouds carry shows in the dark.
        if game.storms.cargo == Some(crate::universe::livestorm::Cargo::Glow) && game.mode != Mode::Mothership {
            let night = (1.0 - daylight).clamp(0.0, 1.0);
            for (c, lit) in sky.iter_mut().zip([0.012, 0.075, 0.070]) {
                *c += lit * night;
            }
        }
        let density = game.planet.air_density_ratio(game.altitude().max(0.0));
        // Haze per metre. Storms close in, but a world's permanent weather
        // (acid rain on acid basins, ash on volcanic worlds) must still let
        // the player read the landscape a few hundred metres out.
        let weather: f64 = match game.environment.weather {
            crate::simulation::environment::Weather::Clear => 0.00012,
            crate::simulation::environment::Weather::DustStorm => 0.009,
            crate::simulation::environment::Weather::AcidRain => 0.0035,
            crate::simulation::environment::Weather::CryoBlizzard => 0.012,
            crate::simulation::environment::Weather::Rain => 0.0030,
            // Ground fog: short visibility, ~60 m before the haze closes.
            crate::simulation::environment::Weather::Fog => 0.030,
            crate::simulation::environment::Weather::AshFall => 0.0075,
            crate::simulation::environment::Weather::MethaneRain => 0.0055,
            crate::simulation::environment::Weather::VolatileSnow => 0.0050,
            crate::simulation::environment::Weather::ElectricStorm => 0.0070,
            crate::simulation::environment::Weather::IonStorm => 0.0035,
        };
        let weather = if game.exo.fog { weather.max(0.030) } else { weather };
        // Bad weather hugs the ground: from the air the eye crosses it only at
        // the end of the way, and a pilot above it still sees the land.
        let weather = if game.mode == Mode::Ship && !orbit {
            const LAYER_M: f64 = 250.0;
            const CLEAR: f64 = 0.00012;
            let h = (game.altitude() / LAYER_M).max(0.01);
            CLEAR.min(weather) + (weather - CLEAR).max(0.0) * (1.0 - (-h).exp()) / h
        } else {
            weather
        };
        // Dense air thickens the haze, but sub-linearly (Venus-like worlds
        // are murky, not blind) and never past ~15 m of visibility.
        let fog_density = |density: f64, weather: f64| (density.max(0.0).sqrt() * weather).min(0.02);
        camera_data.extend([
            sky[0],
            sky[1],
            sky[2],
            if orbit {
                0.0
            } else if underwater.is_some() {
                0.035
            } else {
                fog_density(density, weather) as f32
            },
        ]);
        camera_data.extend([eye.x, eye.y, eye.z, daylight]);
        // Camera axes + origin (mod 4096 m) let the terrain shader recover
        // global voxel cells for per-block variation.
        // The curtain only makes sense from the ground: in flight the camera
        // radius is nowhere near the terrain the sampled chunks represent.
        // On the crown of a giant, kilometres up, there is no terrain to wait for.
        let visibility_end = if !orbit && game.mode == Mode::Foot && game.altitude() < 1500.0 {
            // Visibility follows UPLOADED, contiguous near terrain, not the
            // configured radius or the coarse fallback. Sample spherical
            // ground tracks without procedural sampling on the render thread.
            let up = game.position().normalize();
            let right = up
                .cross(if up.z.abs() > 0.95 {
                    DVec3::X
                } else {
                    DVec3::Z
                })
                .normalize();
            let forward = up.cross(right);
            let grid = crate::voxel::cubesphere::Grid::new(game.planet.radius_m);
            let radius = game.position().length() - 1.5;
            let mut reach = lod::SURFACE_VISIBILITY_END_M;
            // Only the innermost 192 m are required to be resident. The macro
            // ring (never depth-occluding) fills 192..448 m while the streamer
            // catches up, so one late edge chunk cannot fog the whole view.
            for ray in 0..12 {
                let angle = ray as f64 * std::f64::consts::TAU / 12.0;
                let direction = right * angle.cos() + forward * angle.sin();
                for step in 2..=6 {
                    let distance = f64::from(step) * 32.0;
                    let p = (up * radius + direction * distance).normalize() * radius;
                    // Valleys sit below the eye-radius sphere and hills above
                    // it: only declare a gap when the whole local column is
                    // absent, not merely one sampled depth.
                    if [0.0, 16.0, 32.0]
                        .iter()
                        .all(|depth| !self.terrain.contains_key(&grid.chunk(p - up * *depth)))
                    {
                        reach = 192.0;
                        break;
                    }
                }
            }
            // Close immediately when a near chunk is missing; reopen toward the
            // horizon as the streamer catches up. `0` means "curtain disabled"
            // (orbit/cabin), so snap to the real reach instead of easing from 0.
            let previous = self.visibility_end;
            let frame = 1.0 / fps.max(20.0) as f32;
            self.visibility_end = if self.horizon.covers() {
                // Land all the way: the curtain draws back and is gone.
                (previous.max(192.0) * (1.0 + 1.6 * frame)).min(CURTAIN_GONE_M)
            } else if previous <= 0.0 || reach < previous {
                reach
            } else {
                (previous + 240.0 * frame).min(reach)
            };
            if self.visibility_end >= CURTAIN_GONE_M { 0.0 } else { self.visibility_end }
        } else {
            0.0
        };
        // `axis_n.w` carries the hue of the ground patches, 0 = none.
        let accent = if void { 0.0 } else { crate::rendering::sky_profile::ground_accent(profile.horizon) };
        // `axis_u.w` carries the helper drone's lamp.
        for (axis, w) in [(self.basis.0, visibility_end), (self.basis.1, game.drone.light()), (self.basis.2, accent)] {
            camera_data.extend([axis.x as f32, axis.y as f32, axis.z as f32, w]);
        }
        let origin_mod = DVec3::new(
            self.origin.x.rem_euclid(4096.0),
            self.origin.y.rem_euclid(4096.0),
            self.origin.z.rem_euclid(4096.0),
        );
        // Surfaces soak in about two seconds of rain and dry over a minute.
        {
            use crate::simulation::environment::Weather as W;
            let raining = !game.environment.airless
                && matches!(
                    game.environment.weather,
                    W::Rain | W::AcidRain | W::ElectricStorm | W::MethaneRain
                );
            let dt = (1.0 / fps.max(20.0)) as f32;
            let rate = if raining { 0.5 } else { 0.018 };
            let target = if raining { 1.0 } else { 0.0 };
            self.wetness += (target - self.wetness) * (dt * rate).min(1.0);
        }
        camera_data.extend([
            origin_mod.x as f32,
            origin_mod.y as f32,
            origin_mod.z as f32,
            self.wetness,
        ]);
        camera_data.extend([
            sun_dir.x as f32,
            sun_dir.y as f32,
            sun_dir.z as f32,
            daylight.sqrt(),
        ]);
        let ambient = profile.ambient(daylight);
        camera_data.extend([
            ambient[0],
            ambient[1],
            ambient[2],
            if void {
                1.0
            } else {
                0.0
            },
        ]);
        let stellar_base = crate::rendering::sky_profile::SkyProfile::stellar_light(
            game.navigation.active_system().star_kind,
            elevation,
            profile.pressure,
        );
        // v10 ring shadow dims direct sunlight on the terrain.
        let ring_light = crate::rendering::sky_v10::ring_light(
            game.planet.seed,
            game.planet.radius_m,
            game.position(),
            game.environment.sun_direction(),
        );
        let stellar = crate::rendering::sky_profile::SkyProfile::starlight_for(game.planet.seed, stellar_base)
            .map(|c| c * ring_light * eclipse * (1.0 - game.exo.shade * 0.6));
        camera_data.extend([
            stellar[0],
            stellar[1],
            stellar[2],
            game.environment.time_s as f32,
        ]);
        // Bioluminescence and plasma: one real point light, the strongest near.
        let lamp = game.exo.lamp(game.eye_position()).filter(|_| game.mode == Mode::Foot);
        let (at, tint, power) = lamp.unwrap_or((self.origin, [0.0; 3], 0.0));
        let at = scene::local(at, self.origin, self.basis);
        let t = (game.environment.time_s % 3600.0) as f32;
        let flicker = if game.calm_view { 0.86 } else { 0.86 + 0.09 * (t * 9.1).sin() + 0.05 * (t * 23.7).sin() };
        camera_data.extend([at.x, at.y, at.z, power * flicker, tint[0], tint[1], tint[2], self.cloud_time]);
        // The eight strongest lights, as the eye gets them.
        let eye_at = game.eye_position();
        game.wild.lights.sort_by(|a, b| {
            let felt = |l: &(DVec3, [f32; 3], f32)| f64::from(l.2) / (1.0 + l.0.distance_squared(eye_at) * 0.05);
            felt(b).total_cmp(&felt(a))
        });
        for i in 0..8 {
            let (at, tint, power) = game.wild.lights.get(i).copied().unwrap_or((self.origin, [0.0; 3], 0.0));
            let at = scene::local(at, self.origin, self.basis);
            camera_data.extend([at.x, at.y, at.z, power, tint[0], tint[1], tint[2], 0.0]);
        }
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&camera_data));
        let trace_prepare = trace_start.elapsed().as_secs_f64() * 1000.0;
        let output = self.surface.get_current_texture()?;
        let trace_acquire = trace_start.elapsed().as_secs_f64() * 1000.0;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        if let Some(timer) = &mut self.gpu_timer { timer.stamp(&mut encoder, 0); }
        // Sun shadows: fit the light around what the player looks at (the
        // avatar in third person), then render the nearby terrain from the sun.
        if !orbit && !void && game.graphics.shadows {
            let clouds = [if game.graphics.clouds { coverage } else { 0.0 }, cloud_base];
            self.shadow.update(&self.queue, target, sun_dir.as_vec3(), clouds);
            let grid = crate::voxel::cubesphere::Grid::new(game.planet.radius_m);
            let (origin, basis) = (self.origin, self.basis);
            let reach = crate::rendering::shadow::RADIUS_M + lod::CHUNK_METERS as f32;
            let near = self.terrain.iter().filter_map(|(pos, (_, _, mesh, _))| {
                let c = grid.chunk_center(*pos) - origin;
                let c = Vec3::new(
                    c.dot(basis.0) as f32,
                    c.dot(basis.1) as f32,
                    c.dot(basis.2) as f32,
                );
                (c.distance(target) < reach * 1.5).then_some(mesh)
            });
            self.shadow
                .render(&mut encoder, &self.texture_bind_group, near);
        } else {
            self.shadow.update(&self.queue, target, Vec3::NEG_Y, [0.0; 2]);
            self.shadow
                .render(&mut encoder, &self.texture_bind_group, std::iter::empty());
        }
        if let Some(timer) = &mut self.gpu_timer { timer.stamp(&mut encoder, 1); }
        let forward = (target - eye).normalize_or_zero();
        let right = forward.cross(Vec3::Y);
        let right = if right.length_squared() < 1e-6 {
            Vec3::X
        } else {
            right.normalize_or_zero()
        };
        let up = right.cross(forward).normalize_or_zero();
        if !orbit
            && game.mode == Mode::Foot
            && app_state == AppState::Playing
            && profile.pressure > 0.01
        {
            self.gpu_particles.emit_ambient(
                &self.queue,
                eye.to_array(),
                1.0 / fps.max(20.0) as f32,
                game.planet.seed,
            );
            let blowing = game.air.felt();
            let sails = [blowing.dot(self.basis.0) as f32 * 8.0, 0.0, blowing.dot(self.basis.2) as f32 * 8.0];
            if game.eye_liquid.is_none() {
                let (center, covered) = self.rain_shelter;
                let (origin, (east, up, north)) = (self.origin, self.basis);
                let sheltered = |p: [f32; 3]| {
                    let world = origin
                        + east * f64::from(p[0])
                        + up * f64::from(p[1])
                        + north * f64::from(p[2]);
                    let d = world - center;
                    shelter_index(d.dot(east), d.dot(north)).is_some_and(|i| covered[i])
                };
                self.gpu_particles.emit_weather(
                    &self.queue,
                    eye.to_array(),
                    1.0 / fps.max(20.0) as f32,
                    game.planet.seed,
                    game.environment.weather,
                    game.storms.cargo,
                    game.petrifying.raining,
                    sails,
                    &sheltered,
                );
            }
            // Fireflies only where plants grow, and thickest at dusk/night.
            let living = crate::universe::ecology::biosphere(game.planet.seed)
                && crate::universe::formation::subbiomes(game.planet.seed);
            let night = (1.0 - daylight).clamp(0.0, 1.0);
            self.gpu_particles.emit_fireflies(
                &self.queue,
                eye.to_array(),
                1.0 / fps.max(20.0) as f32,
                game.planet.seed,
                if living { 0.25 + night * 0.75 } else { 0.0 },
            );
            let dt = 1.0 / fps.max(20.0) as f32;
            let seed = game.planet.seed;
            let to_local = |world: DVec3| {
                let d = world - self.origin;
                [d.dot(self.basis.0) as f32, d.dot(self.basis.1) as f32, d.dot(self.basis.2) as f32]
            };
            use crate::simulation::environment::Weather as W;
            let calm = matches!(game.environment.weather, W::Clear | W::Fog);
            // Pollen and spores hang in calm daylight on living worlds; each
            // world has its own hue (golden pollen or pale violet spores).
            let pollen_tint = if seed % 3 == 0 { [0.86, 0.78, 1.0] } else { [1.0, 0.93, 0.62] };
            let day = daylight.clamp(0.0, 1.0);
            // Every world has something in its air: pollen where life
            // grows, otherwise its own family's motes.
            let (mote_rate, mote_tint) = if living {
                (if calm { 7.0 * day } else { 0.0 }, pollen_tint)
            } else {
                use crate::universe::biome::BiomeClass as C;
                let class = game
                    .generator
                    .biome_at(crate::core::math::Vec3d::new(game.astronaut.x, game.astronaut.y, game.astronaut.z))
                    .class();
                let cold = game.environment.temperature_k < 250.0;
                match class {
                    // Diamond dust: ice crystals glinting in cold air.
                    C::CryoVolatileWorld | C::OceanIceWorld => (9.0, [0.86, 0.93, 1.0]),
                    _ if cold => (7.0, [0.86, 0.93, 1.0]),
                    C::HydrocarbonWorld => (6.0, [1.0, 0.62, 0.25]),
                    C::HyperAridWorld | C::TidalLockedWorld => (8.0, [0.86, 0.72, 0.55]),
                    C::RadiationWorld => (6.0, [0.55, 1.0, 0.60]),
                    C::MetallicWorld => (4.0, [0.92, 0.92, 0.96]),
                    C::DenseAtmosphereWorld => (5.0, [0.92, 0.82, 0.52]),
                    C::VolcanicWorld => (3.0, [0.45, 0.42, 0.40]),
                    C::ExoticBiosphere => (5.0, pollen_tint),
                }
            };
            self.gpu_particles.emit_pollen(
                &self.queue,
                eye.to_array(),
                dt,
                seed,
                if calm || !living { mote_rate } else { 0.0 },
                mote_tint,
            );
            let gust = (blowing.length() - 0.4).max(0.0) as f32;
            self.gpu_particles.emit_gust(&self.queue, eye.to_array(), dt, seed, if calm { gust * 90.0 } else { 0.0 }, sails, mote_tint);
            // Leaves let go only from real foliage overhead (not roofs).
            let (center, _) = self.rain_shelter;
            let canopy: Vec<([f32; 3], [f32; 3])> = self
                .leaf_canopy
                .iter()
                .enumerate()
                .filter(|(_, (h, _))| *h > 0.0)
                .map(|(i, (h, leaf))| {
                    let (dx, dz) = shelter_offset(i);
                    let world = center
                        + self.basis.0 * dx
                        + self.basis.2 * dz
                        + self.basis.1 * f64::from(*h);
                    let colors = &crate::universe::plant_genome::LEAF_COLORS;
                    (to_local(world), self.petals.filter(|_| i % 3 != 0).unwrap_or(colors[usize::from(*leaf) % colors.len()].1))
                })
                .collect();
            let wind = if calm { 1.0 + gust * 3.0 } else { 2.5 };
            self.gpu_particles.emit_leaves(
                &self.queue,
                dt,
                seed,
                (canopy.len() as f32 * 0.02 * wind).min(4.0) * if self.petals.is_some() { 3.0 } else { 1.0 },
                &canopy,
            );
            // Embers on volcanic ground and under ash fall.
            let volcanic = game.generator.biome_at(crate::core::math::Vec3d::new(
                game.astronaut.x,
                game.astronaut.y,
                game.astronaut.z,
            ))
            .class()
                == crate::universe::biome::BiomeClass::VolcanicWorld
                || game.environment.weather == W::AshFall;
            self.gpu_particles.emit_embers(
                &self.queue,
                eye.to_array(),
                dt,
                seed,
                if volcanic { 6.0 } else { 0.0 },
            );
            // Breath condenses below -5 °C.
            if game.environment.temperature_k < 268.0 && game.eye_liquid.is_none() {
                let forward = game.forward_direction();
                let up = game.astronaut.normalize_or_zero();
                let flat = (forward - up * forward.dot(up)).normalize_or_zero();
                let f = [
                    flat.dot(self.basis.0) as f32,
                    flat.dot(self.basis.1) as f32,
                    flat.dot(self.basis.2) as f32,
                ];
                self.gpu_particles.emit_breath(&self.queue, to_local(game.eye_position()), f, dt);
            }
        }
        if !orbit && game.mode == Mode::Foot && app_state == AppState::Playing {
            self.steam_clock += 1.0 / fps.max(20.0);
            if self.steam_clock >= 0.18 {
                self.steam_clock = 0.0;
                for spring in &self.hot_springs {
                    if spring.distance(game.astronaut) > 48.0 {
                        continue;
                    }
                    let delta = *spring - self.origin;
                    self.gpu_particles.emit_steam(
                        &self.queue,
                        [
                            delta.dot(self.basis.0) as f32,
                            delta.dot(self.basis.1) as f32,
                            delta.dot(self.basis.2) as f32,
                        ],
                    );
                }
            }
        }
        if std::mem::take(&mut game.swing_trail) && game.mode == Mode::Foot {
            // Swing arc: pale streak sweeping right-to-left across the view.
            let to_l = |d: DVec3| [d.dot(self.basis.0) as f32, d.dot(self.basis.1) as f32, d.dot(self.basis.2) as f32];
            let (forward, right, up) = game.directions();
            let eye = game.eye_position() - self.origin;
            for i in 0..12 {
                let a = (i as f64 / 11.0 - 0.5) * 1.6;
                let p = eye + forward * (1.1 + 0.25 * a.cos()) + right * (a.sin() * 0.9) - up * (0.15 + a * 0.18);
                let v = right * (-a.cos() * 1.5) + forward * 0.6;
                self.gpu_particles.emit_fragment(&self.queue, to_l(p), to_l(v), 0.16 + i as f32 * 0.008, [0.92, 0.94, 1.0]);
            }
        }
        for (position, life) in game.heavens.fire.drain(..) {
            let d = position - self.origin;
            let at = [d.dot(self.basis.0) as f32, d.dot(self.basis.1) as f32, d.dot(self.basis.2) as f32];
            self.gpu_particles.emit_fireball(&self.queue, at, life);
        }
        for s in game.wild.sparks.drain(..) {
            let at = scene::local(s.at, self.origin, self.basis).to_array();
            let vel = scene::local(self.origin + s.vel, self.origin, self.basis).to_array();
            self.gpu_particles.emit_spark(&self.queue, at, vel, s.life, s.kind, s.color, s.size);
        }
        for (position, color) in game.feedback_bursts.drain(..) {
            let delta = position - self.origin;
            let position = [
                delta.dot(self.basis.0) as f32,
                delta.dot(self.basis.1) as f32,
                delta.dot(self.basis.2) as f32,
            ];
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::TAU / 8.0;
                self.gpu_particles.emit_fragment(
                    &self.queue,
                    position,
                    [
                        angle.cos() * 1.2,
                        0.7 + (i % 3) as f32 * 0.3,
                        angle.sin() * 1.2,
                    ],
                    0.35 + (i % 3) as f32 * 0.08,
                    color,
                );
            }
        }
        self.gpu_particles.update(
            &self.queue,
            &mut encoder,
            &mvp,
            if app_state == AppState::Playing {
                1.0 / fps.max(20.0) as f32
            } else {
                0.0
            },
            right.to_array(),
            up.to_array(),
        );
        let horizon_seen = if orbit || void {
            Vec::new()
        } else {
            self.horizon.prepare(&self.queue, |near, far| Mat4::perspective_rh(lens, aspect, near, far), look, eye, self.origin, self.basis)
        };
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("planet pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.film.view(),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: game.environment.sky_rgb()[0],
                            g: game.environment.sky_rgb()[1],
                            b: game.environment.sky_rgb()[2],
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.water_depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            // On the ground the sky comes after the terrain, below.
            let on_ground = !orbit && !void;
            if !on_ground { self.sky.draw(&mut pass); }
            // Voxels take the nearer half of the depth range, the horizon the
            // farther one with its own planes: neither fights the other.
            let (wide, high) = (self.config.width as f32, self.config.height as f32);
            pass.set_viewport(0.0, 0.0, wide, high, 0.0, 0.5);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            if orbit {
                if self.globe.is_none() {
                    // Built in the background (see service_globes).
                    let seed = game.planet.seed;
                    if let Some(cache) = self.globe_cache.as_ref().filter(|c| c.0 == seed) {
                        self.globe = Some(GpuMesh::new(&self.device, &cache.2));
                    }
                }
                let ship_mesh = scene::orbit_ship(game);
                if let Some(mesh) = &mut self.orbit_ship {
                    mesh.update(&self.device, &self.queue, &ship_mesh);
                } else {
                    self.orbit_ship = Some(GpuMesh::new(&self.device, &ship_mesh));
                }
                if let Some(globe) = self.globe.as_ref() {
                    pass.set_pipeline(&self.orbital.surface);
                    pass.set_bind_group(1, &self.orbital.group, &[]);
                    globe.draw(&mut pass);
                    pass.set_pipeline(&self.orbital.atmosphere);
                    globe.draw(&mut pass);
                }
                pass.set_pipeline(&self.pipeline);
                self.orbit_ship.as_ref().unwrap().draw(&mut pass);
            } else {
                // AETHER_DEBUG_HIDE=far,terrain,sky,clouds,hull,actors,particles isolates
                // render layers when diagnosing artifacts.
                let hidden = std::env::var("AETHER_DEBUG_HIDE").unwrap_or_default();
                let show = |layer: &str| !hidden.split(',').any(|h| h.trim() == layer);
                pass.set_pipeline(&self.pipeline);
                if void {
                    if let Some((_, _, globe)) = &self.hull_globe {
                        pass.set_pipeline(&self.orbital.surface);
                        pass.set_bind_group(1, &self.orbital.group, &[]);
                        globe.draw(&mut pass);
                        pass.set_pipeline(&self.orbital.atmosphere);
                        globe.draw(&mut pass);
                        pass.set_pipeline(&self.pipeline);
                    }
                }
                if show("hull") {
                    self.mothership.draw(&mut pass);
                }
                pass.set_pipeline(&self.terrain_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_bind_group(1, &self.texture_bind_group, &[]);
                pass.set_bind_group(2, &self.shadow.empty_group, &[]);
                pass.set_bind_group(3, &self.shadow.bind_group, &[]);
                if show("terrain") {
                    let view_proj = Mat4::from_cols_array(&mvp);
                    let r0 = view_proj.row(0);
                    let r1 = view_proj.row(1);
                    let r2 = view_proj.row(2);
                    let r3 = view_proj.row(3);
                    let planes = [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2];
                    let terrain_grid = crate::voxel::cubesphere::Grid::new(game.planet.radius_m);
                    // Nearest first: hidden pixels fail the depth test unshaded.
                    let mut seen: Vec<(f32, &TerrainGpuMesh)> = Vec::with_capacity(self.terrain.len());
                    for (pos, (_, _, mesh, _)) in &self.terrain {
                        if mesh.is_empty() { continue }
                        let world_center = terrain_grid.chunk_center(*pos) - self.origin;
                        let center = Vec3::new(
                            world_center.dot(self.basis.0) as f32,
                            world_center.dot(self.basis.1) as f32,
                            world_center.dot(self.basis.2) as f32,
                        )
                        .extend(1.0);
                        let radius = (lod::CHUNK_METERS * 1.26) as f32;
                        if planes
                            .iter()
                            .all(|p| p.dot(center) >= -radius * p.truncate().length())
                        {
                            seen.push((center.truncate().distance_squared(eye), mesh));
                        }
                    }
                    seen.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                    for (_, mesh) in seen {
                        mesh.draw(&mut pass);
                    }
                }
                // Marching the clouds behind the ground cost more than the ground.
                if on_ground {
                    pass.set_viewport(0.0, 0.0, wide, high, 0.5, 1.0);
                    if show("far") {
                        pass.set_pipeline(&self.horizon_pipeline);
                        self.horizon.draw(&mut pass, &horizon_seen);
                    }
                    if show("sky") { self.sky.draw(&mut pass); }
                    if show("clouds") && game.graphics.clouds && underwater.is_none() { self.clouds.draw(&mut pass); }
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_viewport(0.0, 0.0, wide, high, 0.0, 0.5);
                }
                pass.set_pipeline(&self.pipeline);
                if show("actors") {
                    self.actors.draw(&mut pass);
                }
                if show("props") && !orbit && !void {
                    self.props.draw(&mut pass);
                }
                if show("liquid") && !orbit && !void && game.graphics.ground_cover {
                    pass.set_pipeline(&self.cover_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(1, &self.texture_bind_group, &[]);
                    pass.set_bind_group(2, &self.shadow.empty_group, &[]);
                    pass.set_bind_group(3, &self.shadow.bind_group, &[]);
                    self.ground_cover.draw(&mut pass);
                }
            }
        }
        if let Some(timer) = &mut self.gpu_timer { timer.stamp(&mut encoder, 2); }
        // Liquids read the opaque depth (water thickness, shore foam), and a
        // texture cannot be sampled while it is the bound attachment: snapshot
        // it, then continue the scene in a second pass that loads both targets.
        if !orbit {
            let watery = self.terrain.values().any(|(_, _, _, liquid)| !liquid.is_empty());
            self.water_depth.snapshot(&mut encoder, watery.then(|| self.film.scene()));
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("translucent pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.film.view(),
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.water_depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_viewport(0.0, 0.0, self.config.width as f32, self.config.height as f32, 0.0, 0.5);
            {
                let hidden = std::env::var("AETHER_DEBUG_HIDE").unwrap_or_default();
                let show = |layer: &str| !hidden.split(',').any(|h| h.trim() == layer);
                if show("liquid") {
                    pass.set_pipeline(&self.liquid_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(1, &self.texture_bind_group, &[]);
                    pass.set_bind_group(2, &self.water_depth.bind_group, &[]);
                    pass.set_bind_group(3, &self.shadow.bind_group, &[]);
                    for (_, _, _, liquid) in self.terrain.values() {
                        liquid.draw(&mut pass);
                    }
                }
                if let Some(crack) = &self.crack {
                    pass.set_pipeline(&self.crack_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_bind_group(1, &self.texture_bind_group, &[]);
                    pass.set_bind_group(2, &self.shadow.empty_group, &[]);
                    pass.set_bind_group(3, &self.shadow.bind_group, &[]);
                    crack.draw(&mut pass);
                }
                if let Some(outline) = &self.outline {
                    pass.set_pipeline(&self.wireframe_pipeline);
                    outline.draw(&mut pass);
                }
                // No planetary weather 250 km up in the mothership.
                if show("particles") && game.mode != Mode::Mothership {
                    self.gpu_particles.draw(&mut pass);
                }
            }
        }
        if let Some(timer) = &mut self.gpu_timer { timer.stamp(&mut encoder, 3); }
        if self.shadow.matrix.is_some() && !std::env::var("AETHER_DEBUG_HIDE").unwrap_or_default().contains("rays") {
            // Dense air and a low sun show the beams; a closed sky hides them.
            let low = 1.0 - (elevation * 1.6).clamp(0.0, 1.0);
            let strength = profile.pressure.clamp(0.0, 1.0).sqrt() * (0.9 + 0.8 * low) * (1.0 - weather_opacity * 0.8);
            let groups = [&self.camera_bind_group, &self.water_depth.bind_group, &self.shadow.bind_group];
            self.rays.draw(&self.device, &self.queue, &mut encoder, self.film.view(), (self.config.width, self.config.height), inv, strength, groups);
        }
        // Halos follow the shadows switch, so the low preset pays nothing.
        let dark = 1.0 - (game.environment.daylight as f32 * 2.5).min(1.0);
        self.film.draw(&self.queue, &mut encoder, &view, if game.graphics.shadows { (0.25 + 0.55 * dark) * if game.calm_view { 0.35 } else { 1.0 } } else { 0.0 });
        if let Some(timer) = &mut self.gpu_timer { timer.stamp(&mut encoder, 4); }
        // Nav overlay goes on top of the 3D pass, same encoder, LoadOp::Load.
        let trace_scene = trace_start.elapsed().as_secs_f64() * 1000.0;
        self.ui.render(
            [self.config.width, self.config.height],
            &self.window,
            &self.device,
            &self.queue,
            &mut encoder,
            &view,
            game,
        );
        // CRT menu/terminal overlay above the nav panel, when paused/booting.
        if app_state != AppState::Playing {
            let mode = if app_state == AppState::MainMenu {
                MenuMode::MainMenu
            } else if app_state == AppState::Loading {
                MenuMode::Loading
            } else {
                MenuMode::Pause
            };
            self.menu_ui.render(
                [self.config.width, self.config.height],
                &self.window,
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                game,
                fps,
                mode,
            );
        }
        // Gameplay HUD: dock prompt when the small ship is in vacuum orbit.
        // Behind the navigation panel it would only cover the text, except
        // when the suit is in trouble.
        let reading_map = (game.navigation.panel_open() || self.ui.scanner_open())
            && game.health > 50.0
            && !(game.inventory_open || game.chat.open || game.journal_open || game.controls_open);
        if app_state == AppState::Playing
            && !reading_map
            && (!game.hud_hidden || game.inventory_open || game.chat.open)
        {
            self.hud_ui.render(
                [self.config.width, self.config.height],
                &self.window,
                &self.device,
                &self.queue,
                &mut encoder,
                &view,
                game,
                app_state == AppState::Playing,
            );
        }
        let capture = if self
            .capture
            .as_ref()
            .is_some_and(|(_, after)| self.cloud_time >= *after)
        {
            let (path, _) = self.capture.take().unwrap();
            Some((
                path,
                crate::rendering::frame_capture::Capture::encode(
                    &self.device,
                    &mut encoder,
                    &output.texture,
                    self.config.width,
                    self.config.height,
                    self.config.format,
                ),
            ))
        } else {
            None
        };
        let trace_ui = trace_start.elapsed().as_secs_f64() * 1000.0;
        if let Some(timer) = &mut self.gpu_timer { timer.stamp(&mut encoder, 5); }
        self.queue.submit(Some(encoder.finish()));
        if let Some(timer) = &mut self.gpu_timer { timer.submitted(); }
        let trace_submit = trace_start.elapsed().as_secs_f64() * 1000.0;
        output.present();
        if let Some((path, capture)) = capture {
            if let Err(error) = capture.write(&self.device, &path) {
                eprintln!("Frame capture failed: {error}");
            }
        }
        let trace_present = trace_start.elapsed().as_secs_f64() * 1000.0;
        if trace_present > 50.0 && std::env::var_os("AETHER_FRAME_LOG").is_some() {
            eprintln!("[RENDER SPIKE] actors {:.2}, prepare {:.2}, acquire {:.2}, scene {:.2}, UI {:.2}, submit {:.2}, present {:.2} ms",
                trace_actors, trace_prepare-trace_actors, trace_acquire-trace_prepare, trace_scene-trace_acquire,
                trace_ui-trace_scene, trace_submit-trace_ui, trace_present-trace_submit);
        }
        Ok(())
    }
}

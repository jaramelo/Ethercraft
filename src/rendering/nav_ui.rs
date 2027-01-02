//! egui overlay for the mothership navigation panel.
//!
//! Rendering happens on top of the 3D pass, in the same surface view, with
//! [`wgpu::LoadOp::Load`] so the rest of the frame stays intact. Widgets
//! mutate the [`MothershipNavigationController`] directly for orbit toggles
//! and push [`UiCommand::JumpTo`] for system jumps — the caller re-seeds the
//! world for jumps (it needs the chunk streamer and the viewport).
use super::gameplay_hud as hud;
use crate::{
    game::Game,
    navigation::{MothershipNavigationController, NavTab, PanelAction},
    universe::galaxy::GalaxyCell,
};
use egui_wgpu::ScreenDescriptor;
use winit::event::WindowEvent;

/// Commands deferred to the caller (things the UI can't do itself).
#[derive(Clone, Copy, Debug)]
pub enum UiCommand {
    /// Warp the mothership to this sector and re-seed the world there.
    JumpTo(GalaxyCell),
    /// Leave for this many years and come back to the same star.
    Loop(f64),
}

/// egui context + winit bridge + wgpu renderer for the nav panel.
pub struct NavUi {
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    commands: Vec<UiCommand>,
    panel_actions: Vec<PanelAction>,
    harvest_note: String,
    save_dir: Option<std::path::PathBuf>,
    scanner: super::planet_scanner::PlanetScanner,
}

/// What to know before going down (see `expedition`).
fn expedition(ui: &mut egui::Ui, sheet: &crate::expedition::Sheet, rules: &[String]) {
    ui.horizontal_wrapped(|ui| {
        if sheet.dangers.is_empty() {
            ui.small(egui::RichText::new("Sem perigo ambiental").color(super::good()));
        }
        for d in &sheet.dangers {
            let (tint, say) = if d.covered() { (super::good(), "traje segura") } else { (super::bad(), "traje não segura") };
            ui.small(egui::RichText::new(format!("{} {}: {say}", d.name, d.level)).color(tint))
                .on_hover_text(format!("Perigo nível {} de 5; seu traje cobre até {}", d.level, d.cover));
        }
    });
    for rule in rules {
        ui.small(rule);
    }
    if !sheet.rich.is_empty() {
        let list: Vec<String> = sheet.rich.iter().map(|(e, times, rock)| if *times > 50.0 { format!("{e} em {rock}, quase ausente noutros mundos") } else { format!("{e} {times:.1}× em {rock}") }).collect();
        ui.small(format!("Estimativa orbital, acima do comum: {}", list.join(" · ")));
    }
    if !sheet.reasons.is_empty() {
        ui.small(format!("Motivos para ir: {}", sheet.reasons.join(" · ")));
    }
    ui.horizontal_wrapped(|ui| {
        ui.small("Levar:");
        for item in &sheet.pack {
            let (mark, tint) = if item.have { ("✔", super::good()) } else { ("○", super::bad()) };
            ui.small(egui::RichText::new(format!("{mark} {}", item.what)).color(tint)).on_hover_text(item.why);
        }
    });
}

impl NavUi {
    pub fn new(
        window: &winit::window::Window,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let ctx = super::ui_context();
        let state = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, window, None, None);
        let renderer = egui_wgpu::Renderer::new(device, format, None, 1);
        Self {
            ctx,
            state,
            renderer,
            commands: Vec::new(),
            panel_actions: Vec::new(),
            harvest_note: String::new(),
            save_dir: None,
            scanner: Default::default(),
        }
    }

    pub fn set_save_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.save_dir = dir;
    }
    pub fn scanner_open(&self) -> bool {
        self.scanner.open
    }

    /// M: abre o mapa centrado no jogador, ou fecha se ja estiver aberto.
    pub fn toggle_map(&mut self, direction: glam::DVec3) {
        if self.scanner.open {
            self.scanner.open = false;
        } else {
            self.scanner.open_map(direction);
        }
    }

    pub fn open_scanner(&mut self) {
        self.scanner.open = true;
    }
    pub fn open_scanner_region(&mut self, direction: glam::DVec3) {
        self.scanner.focus_region(direction);
    }
    pub fn open_scanner_local(&mut self, direction: glam::DVec3) {
        self.scanner.focus_local(direction);
    }

    /// Feed a window event to egui; returns whether egui consumed it.
    pub fn on_event(&mut self, window: &winit::window::Window, event: &WindowEvent) -> bool {
        self.state.on_window_event(window, event).consumed
    }

    /// Drain pending deferred commands (the caller applies them).
    pub fn drain_commands(&mut self) -> Vec<UiCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Drain pending panel actions (orbit toggle / planet selection) that the
    /// caller applies to re-seed the world.
    pub fn drain_panel_actions(&mut self) -> Vec<PanelAction> {
        std::mem::take(&mut self.panel_actions)
    }

    /// Draw the panel on top of `view`, if it should be visible. Takes &mut
    /// Game because buttons toggle orbits directly; jumps are pushed as
    /// deferred commands.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        target_size: [u32; 2],
        window: &winit::window::Window,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        game: &mut Game,
    ) {
        if !game.navigation.panel_open() && !self.scanner.open {
            return;
        }
        self.ctx.set_zoom_factor(game.ui_scale);
        let raw_input = self.state.take_egui_input(window);
        let ctx = self.ctx.clone();
        let _save_dir = self.save_dir.clone();
        let mut jump: Option<GalaxyCell> = None;
        let mut away: Option<f64> = None;

        let full_output = ctx.run(raw_input, |ctx| {
            let sector = galaxy_sector_of(&game.navigation);
            if game.navigation.panel_open() { egui::Window::new("Nave Mãe — Painel NAV")
                .title_bar(false)
                .frame(hud::glass(hud::CYAN.gamma_multiply(0.5)).fill(egui::Color32::from_rgba_unmultiplied(7, 14, 24, 250)).rounding(10.0))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .fixed_size(egui::vec2((ctx.screen_rect().width() - 60.0).min(980.0), (ctx.screen_rect().height() - 60.0).min(760.0)))
                .show(ctx, |ui| {
                    egui::TopBottomPanel::top("nav_tabs").frame(egui::Frame::none().inner_margin(egui::Margin { bottom: 8.0, ..Default::default() })).show_separator_line(false).show_inside(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            let current = usize::from(game.navigation.tab() == NavTab::Galaxy);
                            if hud::tabs(ui, &["SISTEMA", "GALÁXIA"], current).is_some_and(|i| i != current) {
                                game.navigation.toggle_tab();
                            }
                        });
                    });
                    egui::SidePanel::right("nav_facts").resizable(false).exact_width(218.0).show_separator_line(false)
                        .frame(egui::Frame::none().inner_margin(egui::Margin { left: 12.0, ..Default::default() }))
                        .show_inside(ui, |ui| facts(ui, game));
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.label(format!(
                        "Setor [{}, {}, {}]   ·   Sistema {}",
                        sector.x,
                        sector.y,
                        sector.z,
                        game.navigation.system_name()
                    ));
                    let (camp_title, _, camp_dir) =
                        crate::campaign::status(&game.progress, game.has_star_core());
                    ui.colored_label(
                        egui::Color32::from_rgb(255, 190, 80),
                        format!(
                            "{camp_title}  ·  Planetas {}/5 · Arquivos {}/18",
                            game.progress.ruin_planets.len(),
                            game.progress.archives.len()
                        ),
                    );
                    ui.small(camp_dir);
                    ui.separator();
                    ui.label(format!(
                        "Planeta ativo: {} | seed {}",
                        game.active_planet, game.planet.seed
                    ));
                    if ui
                        .add_enabled(
                            game.altitude() > 120.0 && game.transfer.is_none(),
                            egui::Button::new("SCANNER PLANETÁRIO · BIOMAS E LOCAL DE POUSO"),
                        )
                        .clicked()
                    {
                        self.scanner.open = true;
                    }
                    if game.transfer.is_some() {
                        if let Some(t) = &game.transfer {
                            ui.label(format!(
                                "SSTO: {} ({:.0}%)",
                                t.phase(),
                                t.progress() * 100.0
                            ));
                        }
                    } else {
                        if game.mode != crate::game::Mode::Mothership
                            && ui
                                .button("RETORNAR E ACOPLAR À NAVE-MÃE (automático)")
                                .clicked()
                        {
                            self.panel_actions.push(PanelAction::LaunchToOrbit);
                        }
                        if game.altitude() > 120.0
                            && ui.button("DESCER PARA A SUPERFICIE - SSTO (8 s)").clicked()
                        {
                            self.panel_actions.push(PanelAction::LandSsto);
                        }
                    }
                    ui.separator();
                    match game.navigation.tab() {
                        NavTab::System => {
                            let system = game.navigation.active_system();
                            if system.generation_version >= 2 {
                                let star = crate::universe::formation::StarPhysics::new(system.system_seed, system.star_kind);
                                ui.small(format!("Estrela: {:.2} M☉ · {:.3} L☉ · {:.1} Ga · [Fe/H] {:+.2}", star.mass_solar, star.luminosity_solar, star.age_gyr, star.metallicity_dex));
                                ui.small(format!("Linha de gelo de referência: {:.2} UA · formação simplificada, não censo astronômico", star.snow_line_au()));
                            }
                            ui.label(
                                "NAVE-MÃE · transferência interplanetária (o SSTO segue acoplado):",
                            );
                            for source in game.harvest_sources() {
                                if ui.button(format!("{} · 40% de energia", source.label())).clicked() {
                                    let note = game.harvest(source).unwrap_or_else(str::to_string);
                                    self.harvest_note = note;
                                }
                            }
                            if !self.harvest_note.is_empty() {
                                ui.small(format!("{} · {}", self.harvest_note, game.ship_systems.label()));
                            }
                            let planets = game.navigation.planets().to_vec();
                            let busy = game.transfer.is_some()
                                || game.mode != crate::game::Mode::Mothership;
                            if busy {
                                ui.label("Reacople o SSTO à nave-mãe para viajar.");
                            }
                            if let Some(index) = crate::rendering::nav_map::system_map(
                                ui,
                                &planets,
                                game.navigation.active_system().star_kind,
                                game.navigation.selected(),
                                game.active_planet,
                                (
                                    &game.progress.ruin_planets,
                                    crate::campaign::next_clue(&planets, game.navigation.galaxy_seed(), &game.progress.ruin_planets),
                                ),
                            ) {
                                game.navigation.set_selected(index);
                            }
                            let selected = game.navigation.selected();
                            if let Some(planet) = planets.get(selected) {
                                ui.group(|ui| {
                                    ui.strong(game.navigation.body_label(selected));
                                    ui.small(format!(
                                        "{} · R {:.0} km · g {:.1} m/s² · {:.2} UA",
                                        planet.class().name,
                                        planet.radius_m / 1_000.0,
                                        planet.surface_gravity_m_s2,
                                        planet.semi_major_axis_m / crate::universe::formation::AU
                                    ));
                                    let sheet = crate::expedition::sheet(
                                        planet,
                                        &game.inventory,
                                        game.progress.landed.contains(&planet.seed),
                                        game.progress.ruin_planets.contains(&planet.seed),
                                    );
                                    expedition(ui, &sheet, &crate::game::planet_rules::rules(planet));
                                    for line in game.briefing(planet) {
                                        ui.small(egui::RichText::new(line).color(super::AMBER));
                                    }
                                    if game.ship_module(crate::ship_modules::SENSOR) {
                                        ui.small(super::workshop_ui::elements(game, planet.seed));
                                    }
                                    if selected == game.active_planet {
                                        ui.small("Você está em órbita deste mundo ou sobre ele.");
                                    } else if ui.add_enabled(!busy, egui::Button::new("VIAJAR PARA ESTE MUNDO")).clicked() {
                                        self.panel_actions.push(PanelAction::EnteredOrbit { planet: selected });
                                    }
                                });
                            }
                            for index in crate::navigation::display_order(&planets) {
                                let planet = &planets[index];
                                let here = index == game.active_planet;
                                let life_tag = if crate::universe::ecology::biosphere(planet.seed) {
                                    "  [VIDA]"
                                } else {
                                    ""
                                };
                                let flesh_tag =
                                    if crate::universe::formation::is_flesh_world(planet.seed) {
                                        "  [QUIMERA · MUNDO DE CARNE]"
                                    } else {
                                        ""
                                    };
                                let ruin_tag = if !planet.landable() {
                                    ""
                                } else if game.progress.ruin_planets.contains(&planet.seed) {
                                    "  [RUÍNAS INVESTIGADAS ✔]"
                                } else {
                                    "  [SINAL DE RUÍNAS]"
                                };
                                let label = format!(
                                    "{}{} {} · R {:.0} km · g {:.1} m/s² · {}{} · {:.2} UA{}{}{}",
                                    if planet.is_moon() { "      ↳ " } else { "" },
                                    if here { "●" } else { "→" },
                                    crate::navigation::body_label(&planets, index),
                                    planet.radius_m / 1_000.0,
                                    planet.surface_gravity_m_s2,
                                    planet.class().name,
                                    if here { "  [ATUAL]" } else { "" },
                                    planet.semi_major_axis_m / crate::universe::formation::AU,
                                    life_tag,
                                    flesh_tag,
                                    ruin_tag
                                );
                                // Choosing shows the sheet; the trip has its own button.
                                if ui.selectable_label(index == selected, label).clicked() {
                                    game.navigation.set_selected(index);
                                }
                            }
                        }
                        NavTab::Galaxy => {
                            ui.label("NAVE-MÃE · cruzeiro relativístico, com hibernação:");
                            let busy = game.transfer.is_some()
                                || game.mode != crate::game::Mode::Mothership;
                            if busy {
                                ui.label("Reacople o SSTO à nave-mãe antes de hibernar.");
                            }
                            away = super::relativity_ui::cruise(ui, game, busy);
                            let cruise = game.progress.memory.time.cruise();
                            let powered = game.ship_systems.energy >= cruise.energy;
                            let here = game.navigation.sector();
                            let systems = game.navigation.neighbor_systems();
                            let neighbors: Vec<GalaxyCell> = systems.iter().map(|s| s.0).collect();
                            let rec = crate::campaign::recommended_neighbor(
                                game.navigation.galaxy_seed(),
                                here,
                                &neighbors,
                            )
                            // The way out is earned: three worlds, or all of this system.
                            .filter(|_| {
                                let found = &game.progress.ruin_planets;
                                found.len() >= 3
                                    || !found.is_empty()
                                        && crate::campaign::next_clue(game.navigation.planets(), game.navigation.galaxy_seed(), found).is_none()
                            });
                            if let Some(index) = crate::rendering::nav_map::galaxy_map(
                                ui,
                                (here, game.navigation.active_system().star_kind),
                                &systems,
                                rec,
                                game.navigation.selected(),
                                cruise.speed,
                            ) {
                                game.navigation.set_selected(index);
                            }
                            if neighbors.is_empty() {
                                ui.label(
                                    "(nenhum sistema ao alcance dos sensores)",
                                );
                            }
                            for (index, (cell, system)) in systems.iter().enumerate() {
                                let cell = *cell;
                                let jumps = ((cell.x - here.x).pow(2)
                                    + (cell.y - here.y).pow(2)
                                    + (cell.z - here.z).pow(2))
                                    as f64;
                                let trail = if rec == Some(cell) {
                                    "  ★ ROTA DO SINAL DA TERRA"
                                } else {
                                    ""
                                };
                                let label = format!(
                                    "→ {} ({}) · Setor [{}, {}, {}] · {:.0} anos-luz · {:.0} anos de viagem{}",
                                    crate::navigation::system_name(system.system_seed),
                                    crate::rendering::nav_map::star_style(system.star_kind).0,
                                    cell.x,
                                    cell.y,
                                    cell.z,
                                    jumps.sqrt() * crate::travel::LIGHT_YEARS_PER_CELL,
                                    jumps.sqrt() * crate::travel::LIGHT_YEARS_PER_CELL
                                        / cruise.speed,
                                    trail
                                );
                                let (go, listen) = ui.horizontal(|ui| {
                                    let listen = ui.add_enabled(!busy && game.may_listen(), egui::Button::new("OUVIR"));
                                    let listen = listen.on_hover_text("Aponta a antena da nave para este sistema: ruído da estrela e instalações antigas que ainda transmitem. Gasta 10% de energia.");
                                    (ui.add_enabled(!busy && powered, egui::Button::new(label)), listen)
                                }).inner;
                                if listen.clicked() {
                                    game.tune_in(cell);
                                }
                                if go.clicked() {
                                    game.navigation.set_selected(index);
                                    if let Ok(PanelAction::JumpedToSystem { sector }) =
                                        game.navigation.confirm_panel_action()
                                    {
                                        jump = Some(sector);
                                    }
                                }
                            }
                        }
                    }
                    ui.separator();
                    ui.label("N: fecha painel  ·  nave-mãe viaja, SSTO desce e retorna");
                    });
                });
            } self.scanner.show(ctx, game);
        });

        // Paint, after the 3D pass was rendered into the same view.
        self.state
            .handle_platform_output(window, full_output.platform_output);
        for (id, image_delta) in &full_output.textures_delta.set {
            self.renderer
                .update_texture(device, queue, *id, image_delta);
        }
        for id in &full_output.textures_delta.free {
            self.renderer.free_texture(id);
        }
        let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen = ScreenDescriptor {
            size_in_pixels: target_size,
            pixels_per_point: full_output.pixels_per_point,
        };
        self.renderer
            .update_buffers(device, queue, encoder, &paint_jobs, &screen);

        {
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui nav overlay pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            self.renderer.render(&mut render_pass, &paint_jobs, &screen);
        }

        if let Some(cell) = jump {
            self.commands.push(UiCommand::JumpTo(cell));
        }
        if let Some(years) = away {
            self.commands.push(UiCommand::Loop(years));
        }
        let _ = full_output.platform_output;
    }
}

/// Where the ship is, where it may go and what that costs in years.
fn facts(ui: &mut egui::Ui, game: &Game) {
    use hud::Icon;
    let nav = &game.navigation;
    hud::glass(hud::CYAN.gamma_multiply(0.5)).show(ui, |ui| {
        ui.set_width(184.0);
        hud::fact(ui, None, "SISTEMA ATUAL", &nav.system_name());
        if nav.tab() == NavTab::System {
            hud::fact(ui, None, "DESTINO", &nav.body_label(nav.selected()));
            if let (Some(to), Some(from)) = (nav.planets().get(nav.selected()), nav.planets().get(game.active_planet)) {
                let au = (to.semi_major_axis_m - from.semi_major_axis_m).abs() / crate::universe::formation::AU;
                hud::fact(ui, Some(Icon::Orbit), "ENTRE AS ÓRBITAS", &format!("{au:.2} UA"));
            }
        } else if let Some((cell, system)) = nav.neighbor_systems().get(nav.selected()) {
            let here = nav.sector();
            let far = (((cell.x - here.x).pow(2) + (cell.y - here.y).pow(2) + (cell.z - here.z).pow(2)) as f64).sqrt() * crate::travel::LIGHT_YEARS_PER_CELL;
            hud::fact(ui, None, "DESTINO", &crate::navigation::system_name(system.system_seed));
            hud::fact(ui, Some(Icon::Orbit), "DISTÂNCIA", &format!("{far:.0} anos-luz"));
            hud::fact(ui, Some(Icon::Clock), "TEMPO DE VIAGEM", &format!("{:.0} anos", far / game.progress.memory.time.cruise().speed));
        }
        hud::fact(ui, Some(Icon::Clock), "TEMPO DECORRIDO", &format!("{:.0} anos", game.progress.years));
        let power = if game.ship_systems.powered() { super::good() } else { super::bad() };
        ui.horizontal(|ui| {
            hud::icon_cell(ui, Icon::Ship, 22.0, hud::CYAN);
            ui.label(egui::RichText::new("Lázaro-09").size(15.0).strong().color(power));
        });
        ui.label(egui::RichText::new(game.ship_systems.label()).size(11.5));
    });
    if let Some(i) = crate::campaign::next_clue(nav.planets(), nav.galaxy_seed(), &game.progress.ruin_planets).filter(|_| nav.tab() == NavTab::System) {
        ui.add_space(8.0);
        let amber = super::AMBER;
        hud::glass(amber).show(ui, |ui| {
            ui.set_width(184.0);
            ui.horizontal(|ui| {
                hud::icon_cell(ui, Icon::Signal, 22.0, amber);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(egui::RichText::new("SINAL DE ECO").size(13.0).strong().color(amber));
                    ui.label(egui::RichText::new(nav.body_label(i)).size(12.0).color(amber));
                });
            });
        });
    }
}

fn galaxy_sector_of(navigation: &MothershipNavigationController) -> GalaxyCell {
    navigation.sector()
}

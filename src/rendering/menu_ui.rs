//! CRT-styled terminal overlays: the main menu (nav computer boot screen)
//! and the pause menu (suit low-power overlay). Both are rendered on top of
//! the frozen world each frame, with a phosphor-green/amber palette and
//! scanline noise for the industrial-contaminated feel.
//!
//! Widgets mutate `game` directly where possible (FOV, turn rate) so engine
//! systems react instantly; world-replacing actions (e.g. loading a save)
//! are pushed as [`MenuCommand`]s handled by the caller after the frame.
use crate::{game::Game, voxel::chunk::CHUNK_SIZE};
use egui_wgpu::ScreenDescriptor;
use std::path::PathBuf;
use winit::event::WindowEvent;

/// Which CRT mode to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMode {
    MainMenu,
    Pause,
    Loading,
}

/// Deferred commands executed by the caller (world re-seeds, real quit).
#[derive(Clone, Debug)]
pub enum MenuCommand {
    Resume,
    /// Criar um universo novo: modo criativo ou sobrevivência, e uma seed
    /// escolhida (texto ou número) ou aleatória.
    NewGame { creative: bool, demiurge: bool, seed: Option<u64> },
    /// The training ground; the open universe waits, saved.
    Training,
    QuitToMenu,
    LoadSave,
    Quit,
    /// The last save failed and the player leaves all the same.
    QuitUnsaved,
    ToggleFullscreen,
    LoadUniverse(PathBuf),
    TrashUniverse(PathBuf),
    /// Let friends into the running world.
    OpenWorld { nearby: bool },
    /// The local network sees the open world, or no longer.
    ShowNearby(bool),
    JoinNear(crate::net::lan::Found),
    JoinWorld(String),
    NewInvite,
    /// Close it to friends, or leave a friend's.
    CloseWorld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum Page {
    #[default]
    System,
    Calibration,
    Save,
    Load,
    Credits,
    Updates,
    NewUniverse,
    Multiplayer,
}

const PHOSPHOR: egui::Color32 = egui::Color32::from_rgb(205, 228, 238);

fn radmin_steps(ui: &mut egui::Ui) {
    ui.collapsing("Como jogar pelo Radmin VPN", |ui| {
        for step in [
            "1. Todos instalam o Radmin VPN e entram na mesma rede dele (criar rede, ou entrar em rede existente).",
            "2. Quem vai receber entra no próprio mundo, aperta Esc, abre Amigos e escolhe \"Abrir com Radmin VPN ou rede local\".",
            "3. Os outros abrem Amigos no menu inicial, esperam o mundo aparecer e clicam em Entrar.",
            "4. Se o Firewall do Windows perguntar, permita o jogo também em redes públicas: é assim que o Windows costuma classificar o Radmin.",
            "5. Se não aparecer, digitem o IP que o Radmin mostra ao lado do nome de quem abriu.",
        ] {
            ui.small(step);
        }
    });
}

/// Shown on the title screen; `tools/package-beta.ps1` names the ZIP the same.
pub(super) const VERSION: &str = "0.02.3";

/// Title backdrop worlds the camera passes while orbiting the ship:
/// temperate, desert, ice, lava, gas giant, ocean. Atmosphere rim per style.
const TITLE_WORLDS: usize = 6;
const TITLE_RIMS: [[u8; 3]; TITLE_WORLDS] =
    [[110, 170, 255], [255, 170, 110], [190, 225, 255], [255, 110, 60], [235, 205, 160], [90, 160, 255]];
/// Seconds each backdrop world stays on screen.
const TITLE_WORLD_S: f32 = 14.0;

/// Original title illustration, not an alternate terrain map. Noise is
/// sampled on a sphere, so the coastlines and clouds curve toward the limb.
fn title_planet(style: usize) -> egui::ColorImage {
    use crate::{core::math::Vec3d, universe::planet::value_noise};
    const SIZE: usize = 512;
    let mut image = egui::ColorImage::new([SIZE, SIZE], egui::Color32::TRANSPARENT);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let a = (x as f64 + 0.5) / SIZE as f64 * 2.0 - 1.0;
            let b = (y as f64 + 0.5) / SIZE as f64 * 2.0 - 1.0;
            let rr = a * a + b * b;
            if rr >= 1.0 {
                continue;
            }
            let z = (1.0 - rr).sqrt();
            let p = Vec3d::new(a, b, z);
            let seed = 4242 + style as u64 * 7919;
            let n = |salt, scale| value_noise(seed, salt, p, scale);
            let coast = n(11, 2.8) * 0.7 + n(17, 6.7) * 0.23 + n(19, 17.0) * 0.07;
            let shelf = |sea: f64| (1.0 - ((coast - sea).abs() * 14.0).min(1.0)) as f32;
            let water = |s: f32| [0.025 + s * 0.04, 0.105 + s * 0.18, 0.25 + s * 0.14];
            // (surface, polar ice from |b|, cloud cover, self-lit glow)
            let (mut c, ice_from, cloud_cover, glow): ([f32; 3], f64, f64, [f32; 3]) = match style {
                // Desert: dune seas and dark rift canyons, no oceans.
                1 => {
                    let dune = (n(31, 5.0) * 0.5 + 0.5).clamp(0.0, 1.0) as f32;
                    let rift = (1.0 - (coast.abs() * 22.0).min(1.0)) as f32;
                    let s = [0.62 + dune * 0.2, 0.36 + dune * 0.14, 0.18 + dune * 0.06];
                    (s.map(|v| v * (1.0 - rift * 0.55)), 0.9, 0.0, [0.0; 3])
                }
                // Ice: fractured white shell over a blue ocean showing in the cracks.
                2 => {
                    let crack = (1.0 - (n(23, 9.0).abs() * 30.0).min(1.0)) as f32;
                    let s = [0.80, 0.88, 0.94].map(|v: f32| v - crack * 0.45);
                    (s, 2.0, 0.15, [0.0; 3])
                }
                // Lava: a molten sea with drifting plates of black crust,
                // cracked by glowing veins; the melt is self-lit.
                3 => {
                    let crust = ((coast - 0.02) * 9.0).clamp(0.0, 1.0) as f32;
                    let vein = (1.0 - (n(29, 7.0).abs() * 18.0).min(1.0)).powi(2) as f32;
                    let heat = (1.0 - crust).max(vein * 0.8);
                    let hot = (n(41, 9.0) * 0.5 + 0.5) as f32;
                    ([0.08, 0.06, 0.05], 2.0, 0.0, [heat, heat * (0.45 + hot * 0.4), heat * 0.12 * hot])
                }
                // Gas giant: latitude bands bent by turbulence, one storm oval.
                4 => {
                    let lat = b + n(37, 5.0) * 0.06;
                    let band = ((lat * 14.0).sin() * 0.5 + 0.5) as f32;
                    let storm = (1.0 - (((a + 0.25) / 0.16).powi(2) + ((b - 0.32) / 0.07).powi(2)).min(1.0)) as f32;
                    let s = [0.78 - band * 0.25, 0.62 - band * 0.22, 0.45 - band * 0.2];
                    let red = [0.72, 0.32, 0.2];
                    (std::array::from_fn(|i| s[i] * (1.0 - storm) + red[i] * storm), 2.0, 0.0, [0.0; 3])
                }
                // Ocean: scattered islands under heavy cloud.
                5 => {
                    let land = coast > 0.32;
                    let s = if land { [0.16, 0.32, 0.17] } else { water(shelf(0.32)) };
                    (s, 0.86, 0.6, [0.0; 3])
                }
                // Temperate (the original title world).
                _ => {
                    let s = if coast > 0.015 {
                        let arid = ((n(31, 4.0) + 0.2) * 0.7 + b.abs() * 0.4).clamp(0.0, 1.0) as f32;
                        [0.12 + arid * 0.30, 0.27 + arid * 0.12, 0.16 + arid * 0.08]
                    } else {
                        water(shelf(0.015))
                    };
                    (s, 0.78, 0.04, [0.0; 3])
                }
            };
            let ice = ((b.abs() - ice_from) * 8.0).clamp(0.0, 1.0) as f32;
            let cloud = if cloud_cover <= 0.0 {
                0.0
            } else {
                ((n(47, 13.0) * 0.7 + n(53, 35.0) * 0.3 - 0.04 + cloud_cover - 0.04) * 3.0).clamp(0.0, 0.9) as f32
            };
            // Sun behind the camera: a full, bright disk that backlights the
            // fleet standing in front of it, darkening only at the limb.
            let light = (z * 0.9 + 0.2 - a * 0.12 - b * 0.08).max(0.0) as f32;
            let rim = (1.0 - z as f32).powf(3.5) * 0.7;
            let tint = TITLE_RIMS[style].map(|v| v as f32 / 255.0);
            for i in 0..3 {
                c[i] = c[i] * (1.0 - ice) + [0.78, 0.86, 0.9][i] * ice;
                c[i] = c[i] * (1.0 - cloud) + [0.88, 0.93, 0.98][i] * cloud;
                c[i] *= 0.05 + light * 1.35;
                c[i] += glow[i] * (1.0 - cloud);
                c[i] = c[i] * (1.0 - rim) + tint[i] * 0.6 * rim * light.sqrt();
            }
            let c = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            image.pixels[y * SIZE + x] = egui::Color32::from_rgb(c[0], c[1], c[2]);
        }
    }
    image
}

/// egui context + winit bridge + wgpu renderer for the CRT overlay.
pub struct MenuUi {
    ctx: egui::Context,
    state: egui_winit::State,
    renderer: egui_wgpu::Renderer,
    commands: Vec<MenuCommand>,
    save_dir: Option<PathBuf>,
    pub library_root: Option<PathBuf>,
    library: Vec<crate::universe_library::Entry>,
    confirm_trash: Option<PathBuf>,
    pub library_message: String,
    /// Leaving was stopped because the save failed.
    pub unsaved: bool,
    page: Page,
    new_seed: String,
    new_mode: u8,
    pub net: crate::net::View,
    /// Looks for open worlds while the friends page is on the screen; the
    /// inner `None` when the network refused.
    pub search: Option<Option<crate::net::lan::Search>>,
    address: String,
    invite: String,
    planet_art: [Option<egui::TextureHandle>; TITLE_WORLDS],
    fps_ema: f64,
    pub loading_title: String,
    pub loading_progress: f32,
    pub loading_elapsed: f32,
    pub loading_transit: bool,
    pub loading_status: String,
    pub loading_tint: [u8; 3],
}

impl MenuUi {
    /// Esc on the title screen: from any page back to the title.
    pub fn back(&mut self) {
        self.page = Page::System;
        self.confirm_trash = None;
    }

    pub fn new(
        window: &winit::window::Window,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> Self {
        let ctx = super::ui_context();
        ctx.style_mut(|style| {
            style.spacing.item_spacing = egui::vec2(10.0, 9.0);
            style.spacing.button_padding = egui::vec2(14.0, 9.0);
            style.spacing.interact_size.y = 32.0;
        });
        let state = egui_winit::State::new(ctx.clone(), egui::ViewportId::ROOT, window, None, None);
        let renderer = egui_wgpu::Renderer::new(device, format, None, 1);
        Self {
            ctx,
            state,
            renderer,
            commands: Vec::new(),
            save_dir: None,
            library_root: None,
            library: Vec::new(),
            confirm_trash: None,
            library_message: String::new(),
            unsaved: false,
            page: Page::default(),
            new_seed: String::new(),
            new_mode: 0,
            net: Default::default(),
            search: None,
            address: String::new(),
            invite: String::new(),
            planet_art: Default::default(),
            fps_ema: 60.0,
            loading_title: String::new(),
            loading_progress: 0.0,
            loading_elapsed: 0.0,
            loading_transit: false,
            loading_status: String::new(),
            loading_tint: [90, 140, 170],
        }
    }

    /// Diagnostic: the settings page, for a capture.
    /// Captures only.
    pub fn open_credits(&mut self) {
        self.page = Page::Credits;
    }

    /// Captures only.
    pub fn open_updates(&mut self) {
        self.page = Page::Updates;
    }

    pub fn open_settings(&mut self) {
        self.page = Page::Calibration;
    }

    /// Diagnostics only.
    pub fn open_modes(&mut self) {
        (self.page, self.new_mode) = (Page::NewUniverse, 2);
    }

    pub fn set_save_dir(&mut self, dir: Option<PathBuf>) {
        self.save_dir = dir;
    }
    pub fn refresh_library(&mut self) {
        self.library = self
            .library_root
            .as_deref()
            .map(crate::universe_library::entries)
            .unwrap_or_default();
    }
    pub fn open_multiplayer(&mut self) {
        self.page = Page::Multiplayer;
    }

    fn draw_multiplayer(&mut self, ui: &mut egui::Ui, game: &mut Game, mode: MenuMode) {
        ui.heading("Jogar com amigos");
        ui.horizontal(|ui| {
            ui.label("Seu nome");
            // Everyone already knows the old one.
            let field = egui::TextEdit::singleline(&mut game.player_name).char_limit(crate::net::proto::MAX_NAME).desired_width(180.0);
            ui.add_enabled(!self.net.active, field);
        });
        ui.separator();
        if self.net.hosting {
            let mut near = self.net.nearby.is_some();
            if ui.checkbox(&mut near, "Aparecer na rede local e no Radmin VPN").on_hover_text("Quem está na mesma rede acha este mundo na lista e entra sem convite.").changed() {
                self.commands.push(MenuCommand::ShowNearby(near));
            }
            if near {
                self.my_address(ui);
                ui.small("Qualquer pessoa nessa rede do Radmin, ou na da casa, consegue entrar enquanto isto estiver marcado.");
            }
            ui.separator();
            ui.label("Pela internet, sem Radmin: mande este convite. Não precisa abrir portas no roteador.");
            ui.add(egui::TextEdit::multiline(&mut self.net.code.as_str()).font(egui::TextStyle::Monospace).desired_rows(2).desired_width(480.0));
            ui.horizontal(|ui| {
                if ui.button("Copiar convite").clicked() {
                    ui.output_mut(|o| o.copied_text.clone_from(&self.net.code));
                }
                if ui.button("Trocar o convite").on_hover_text("O convite atual deixa de valer e quem foi removido pode voltar com o novo.").clicked() {
                    self.commands.push(MenuCommand::NewInvite);
                }
            });
            ui.small("Só passe o convite para quem você confia: quem entra pode construir, quebrar e abrir baús, e os dois computadores ficam sabendo o endereço de internet um do outro.");
        } else if self.net.active {
            ui.label(if self.net.online { "Você está no mundo de um amigo." } else { "Conectando…" });
        } else if mode == MenuMode::Pause {
            ui.label("O mundo é salvo aqui, no seu computador, com a mochila e a nave de cada um. Escolha como os amigos entram:");
            ui.add_space(4.0);
            if ui.button("Abrir com Radmin VPN ou rede local").clicked() {
                self.commands.push(MenuCommand::OpenWorld { nearby: true });
            }
            ui.small("Os amigos acham o mundo numa lista e entram com um clique. O convite também funciona.");
            self.my_address(ui);
            ui.add_space(4.0);
            if ui.button("Abrir só com convite").clicked() {
                self.commands.push(MenuCommand::OpenWorld { nearby: false });
            }
            ui.small("Pela internet, sem Radmin e sem abrir portas no roteador.");
            radmin_steps(ui);
        } else {
            self.nearby_worlds(ui);
            ui.separator();
            ui.label("Ou entre com um convite, pela internet");
            ui.add(egui::TextEdit::multiline(&mut self.invite).font(egui::TextStyle::Monospace).desired_rows(2).desired_width(480.0).hint_text("Cole aqui o convite"));
            if ui.add_enabled(!self.invite.trim().is_empty(), egui::Button::new("Entrar")).clicked() {
                self.commands.push(MenuCommand::JoinWorld(self.invite.trim().to_owned()));
            }
            ui.small("Para receber amigos: entre no seu mundo, aperte Esc e abra esta mesma página.");
            radmin_steps(ui);
        }
        if !self.net.status.is_empty() {
            ui.colored_label(super::AMBER, &self.net.status);
        }
        if !self.net.active {
            return;
        }
        ui.separator();
        for (name, route) in &self.net.players {
            ui.horizontal(|ui| {
                ui.label(name);
                if let Some((ms, relay)) = route {
                    ui.small(format!("{ms} ms · {}", if *relay { "via retransmissor" } else { "conexão direta" }));
                }
                if self.net.hosting && ui.small_button("Remover").clicked() {
                    game.party.kick = Some(name.clone());
                }
            });
        }
        let label = match (self.net.hosting, self.net.online) {
            (true, _) => "Fechar para os amigos",
            (false, true) => "Sair deste mundo",
            (false, false) => "Cancelar",
        };
        if ui.button(label).clicked() {
            self.commands.push(MenuCommand::CloseWorld);
        }
    }

    /// Worlds that answer on this network, and an address to ask by hand.
    fn nearby_worlds(&mut self, ui: &mut egui::Ui) {
        // The answers arrive on their own.
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
        ui.strong("Mundos abertos no Radmin VPN e na rede local");
        self.my_address(ui);
        let Some(Some(search)) = &self.search else {
            ui.colored_label(super::AMBER, "O sistema não deixou procurar na rede. Use o convite.");
            return;
        };
        let worlds = search.worlds();
        if worlds.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Procurando… O amigo precisa estar com o mundo aberto.");
            });
        }
        for world in &worlds {
            ui.horizontal(|ui| {
                let playable = world.other_version.is_none() && !world.full();
                if ui.add_enabled(playable, egui::Button::new("Entrar")).clicked() {
                    self.commands.push(MenuCommand::JoinNear(world.clone()));
                }
                ui.label(egui::RichText::new(format!("{} · mundo {}", world.owner, world.world)).strong());
                let players = if world.players == 1 { "1 jogador".to_owned() } else { format!("{} jogadores", world.players) };
                ui.small(format!("{players} · {}", world.at.ip()));
            });
            if let Some(version) = &world.other_version {
                ui.colored_label(super::AMBER, format!("Versão diferente da sua ({version}). Os dois precisam do mesmo jogo."));
            } else if world.full() {
                ui.colored_label(super::AMBER, "Este mundo está cheio.");
            }
        }
        ui.horizontal(|ui| {
            ui.label("Não apareceu? IP do amigo");
            ui.add(egui::TextEdit::singleline(&mut self.address).desired_width(150.0).hint_text("ex.: 26.10.20.30"));
            let good = search.ask(&self.address);
            if good {
                ui.small("perguntando a esse endereço");
            } else if !self.address.trim().is_empty() {
                ui.small("escreva os quatro números, como 26.10.20.30");
            }
        });
    }

    /// The address of this machine on Radmin, or on the house network.
    fn my_address(&mut self, ui: &mut egui::Ui) {
        let search = self.search.get_or_insert_with(|| crate::net::lan::Search::start().map_err(|e| eprintln!("[REDE] busca local: {e}")).ok());
        let Some(search) = search else { return };
        let radmin = search.mine.iter().find(|ip| crate::net::lan::is_radmin((**ip).into()));
        let again = ui.horizontal(|ui| {
            match (radmin, search.mine.first()) {
                (Some(ip), _) => {
                    ui.label(format!("Radmin VPN ligado. Seu IP: {ip}"));
                    if ui.small_button("Copiar").clicked() {
                        ui.output_mut(|o| o.copied_text = ip.to_string());
                    }
                }
                (None, Some(ip)) => drop(ui.label(format!("Radmin VPN não encontrado. Seu IP na rede da casa: {ip}"))),
                (None, None) => drop(ui.label("Nenhuma rede encontrada neste computador.")),
            }
            ui.small_button("Procurar de novo").on_hover_text("Use depois de ligar o Radmin VPN.").clicked()
        });
        if again.inner {
            self.search = None;
        }
    }

    pub fn open_library(&mut self) {
        self.refresh_library();
        self.page = Page::Load;
    }

    pub fn on_event(&mut self, window: &winit::window::Window, event: &WindowEvent) -> bool {
        self.state.on_window_event(window, event).consumed
    }

    pub fn drain_commands(&mut self) -> Vec<MenuCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Shared cinematic backdrop. `tint` is the destination/current planet's
    /// horizon color, so the front end previews the real seeded atmosphere.
    fn backdrop(
        &mut self,
        ctx: &egui::Context,
        transit: bool,
        silhouette: bool,
        tint: egui::Color32,
    ) {
        use egui::{pos2, vec2, Color32, Stroke};
        let screen = ctx.screen_rect();
        let p = ctx.layer_painter(egui::LayerId::background());
        p.rect_filled(screen, 0.0, Color32::from_rgb(3, 6, 14));
        let fade = |c: Color32, a: f32| {
            Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a.clamp(0.0, 1.0) * 255.0) as u8)
        };
        let t = self.loading_elapsed;
        if !transit && !silhouette {
            // Title orbit: the camera circles the parked ship; stars and the
            // distant world sweep the other way, and every TITLE_WORLD_S a
            // new world crosses the background with a crossfade.
            let time = ctx.input(|i| i.time) as f32;
            ctx.request_repaint();
            let yaw = time * 0.11;
            for i in 0..260u64 {
                let h = crate::core::seed::mix64(i + 947);
                let x = ((h & 65535) as f32 / 65535.0 - yaw / std::f32::consts::TAU * 1.6).rem_euclid(1.0);
                let y = ((h >> 16) & 65535) as f32 / 65535.0;
                let b = 50 + ((h >> 32) & 150) as u8;
                p.circle_filled(
                    screen.min + vec2(x * screen.width(), y * screen.height()),
                    if h & 15 == 0 { 1.4 } else { 0.7 },
                    Color32::from_gray(b),
                );
            }
            let span = time / TITLE_WORLD_S;
            let phase = span.fract();
            let style = span as usize % TITLE_WORLDS;
            let next = (style + 1) % TITLE_WORLDS;
            // Crossfade: the next world fades in over the last 15% of the span.
            let blend = ((phase - 0.85) / 0.15).clamp(0.0, 1.0);
            let mix = |a: u8, b: u8| (f32::from(a) * (1.0 - blend) + f32::from(b) * blend) as u8;
            let rim = std::array::from_fn::<u8, 3, _>(|i| mix(TITLE_RIMS[style][i], TITLE_RIMS[next][i]));
            let glow = Color32::from_rgb(rim[0], rim[1], rim[2]);
            let radius = screen.height().min(screen.width() * 0.5) * 0.46;
            let at = pos2(screen.right() - screen.width() * 0.29, screen.center().y + screen.height() * 0.02);
            // Bright atmospheric halo around the backlighting world.
            for i in 0..14 {
                let k = i as f32 / 14.0;
                p.circle_filled(at, radius * (1.0 + 0.35 * (1.0 - k)), fade(glow, 0.012 + 0.03 * k));
            }
            self.planet(&p, at, radius, glow, style, 1.0);
            if blend > 0.0 {
                self.planet(&p, at, radius, glow, next, blend);
            }
            // The fleet: far ships first, all seen from the same orbiting camera.
            for (dx, dy, size) in [(-0.62, -0.10, 0.42), (0.66, -0.02, 0.38), (-0.30, -0.18, 0.62), (0.40, -0.08, 0.66), (0.02, 0.04, 1.15)] {
                super::frontend_ship::paint_orbit(
                    &p,
                    at + vec2(dx, dy) * radius,
                    radius * size,
                    yaw,
                    glow,
                );
            }
            for i in 0..10 {
                let a = 0.05 * (10 - i) as f32 / 10.0;
                p.rect_stroke(screen.shrink(i as f32 * 14.0), 0.0, Stroke::new(14.0_f32, fade(Color32::BLACK, a)));
            }
            return;
        }
        if !transit {
            // Static star field with a little parallax drift.
            for i in 0..220u64 {
                let h = crate::core::seed::mix64(i + 947);
                let x = ((h & 65535) as f32 / 65535.0 + t * 0.002).fract();
                let y = ((h >> 16) & 65535) as f32 / 65535.0;
                let b = 50 + ((h >> 32) & 150) as u8;
                p.circle_filled(
                    screen.min + vec2(x * screen.width(), y * screen.height()),
                    if h & 15 == 0 { 1.4 } else { 0.7 },
                    Color32::from_gray(b),
                );
            }
            self.planet(
                &p,
                pos2(
                    screen.right() - screen.width() * 0.22,
                    screen.center().y + 30.0,
                ),
                screen.height() * 0.36,
                tint,
                0,
                1.0,
            );
            // The same original mothership silhouette used during transfers,
            // now shown above the planet's limb on the title screen.
            super::frontend_ship::paint(
                &p,
                pos2(
                    screen.right() - screen.width() * 0.25,
                    screen.center().y - screen.height() * 0.22,
                ),
                screen.width().min(screen.height() * 1.8) * 0.36,
                silhouette,
            );
            // Vignette.
            for i in 0..10 {
                let a = 0.05 * (10 - i) as f32 / 10.0;
                p.rect_stroke(
                    screen.shrink(i as f32 * 14.0),
                    0.0,
                    Stroke::new(14.0_f32, fade(Color32::BLACK, a)),
                );
            }
            return;
        }
        // Stylised sublight transfer, not a hyperspace/FTL tunnel.
        let c = screen.center() - vec2(0.0, screen.height() * 0.06);
        let reach = screen.width().max(screen.height()) * 0.75;
        let exit = ((self.loading_progress - 0.65) / 0.35).clamp(0.0, 1.0);
        for i in 0..130u64 {
            let h = crate::core::seed::mix64(i * 31 + 5);
            let speed = 0.25 + ((h >> 16) & 255) as f32 / 255.0 * 0.5;
            let phase = (t * speed + ((h >> 24) & 1023) as f32 / 1023.0).fract();
            let at = screen.min
                + vec2(
                    phase * screen.width(),
                    ((h >> 32) & 65535) as f32 / 65535.0 * screen.height(),
                );
            let len = 2.0 + speed * 12.0;
            let warm = (h >> 40) & 3 == 0;
            let color = if warm {
                Color32::from_rgb(255, 214, 170)
            } else {
                Color32::from_rgb(175, 215, 255)
            };
            p.line_segment(
                [at, at + vec2(len, 0.0)],
                Stroke::new(0.7_f32, fade(color, 0.35 * (1.0 - exit * 0.75))),
            );
        }
        // Arrival preview; decorative motion does not imply FTL travel.
        if exit > 0.0 {
            self.planet(
                &p,
                c + vec2(0.0, reach * 0.05),
                screen.height() * 0.06 + exit * screen.height() * 0.22,
                tint,
                0,
                1.0,
            );
        }
        super::frontend_ship::paint(
            &p,
            pos2(c.x, c.y + screen.height() * 0.08),
            screen.width().min(1100.0) * 0.48,
            true,
        );
    }

    /// Lit sphere: dark disk, offset lit lobes toward the star, atmosphere rim.
    fn planet(&mut self, p: &egui::Painter, center: egui::Pos2, radius: f32, tint: egui::Color32, style: usize, alpha: f32) {
        use egui::{vec2, Color32, Stroke};
        for i in 0..18 {
            let k = i as f32 / 18.0;
            let a = (1.0 - k).powi(2) * 0.10 * alpha;
            p.circle_stroke(
                center,
                radius + 2.0 + k * radius * 0.18,
                Stroke::new(
                    radius * 0.012,
                    Color32::from_rgba_unmultiplied(
                        tint.r(),
                        tint.g(),
                        tint.b(),
                        (a * 255.0) as u8,
                    ),
                ),
            );
        }
        // Precomputed original illustration: no per-frame planet generation.
        let texture = self.planet_art[style].get_or_insert_with(|| {
            p.ctx().load_texture(
                format!("title-planet-{style}"),
                title_planet(style),
                egui::TextureOptions::LINEAR,
            )
        });
        p.image(
            texture.id(),
            egui::Rect::from_center_size(center, vec2(radius * 2.0, radius * 2.0)),
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE.gamma_multiply(alpha),
        );
        // Thin bright limb on the day side.
        p.circle_stroke(
            center,
            radius,
            Stroke::new(
                1.2_f32,
                Color32::from_rgba_unmultiplied(tint.r(), tint.g(), tint.b(), (90.0 * alpha) as u8),
            ),
        );
    }

    fn style_frontend(ui: &mut egui::Ui) {
        let accent = egui::Color32::from_rgb(98, 196, 230);
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(14, 28, 42, 200);
        v.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(38, 66, 84));
        v.widgets.inactive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(210, 228, 238));
        v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgba_unmultiplied(28, 70, 92, 230);
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.5_f32, accent);
        v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
        v.widgets.active.weak_bg_fill = egui::Color32::from_rgb(40, 100, 128);
        v.widgets.active.bg_stroke = egui::Stroke::new(2.0_f32, accent);
        v.widgets.noninteractive.fg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(150, 178, 192));
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.rounding = egui::Rounding::same(2.0);
        }
    }

    fn draw_main(&mut self, ctx: &egui::Context, game: &Game, page: &mut Page) {
        let horizon = crate::rendering::sky_profile::SkyProfile::for_planet(&game.planet).horizon;
        let tint = egui::Color32::from_rgb(
            (horizon[0] * 255.0) as u8,
            (horizon[1] * 255.0) as u8,
            (horizon[2] * 255.0) as u8,
        );
        self.backdrop(ctx, false, false, tint);
        let has_save = self.library_root.is_some();
        // Areas that take clicks are Tab stops of their own, with nothing to show.
        egui::Area::new(egui::Id::new("main_frontend"))
            .sense(egui::Sense::hover())
            .anchor(
                egui::Align2::LEFT_CENTER,
                [ctx.screen_rect().width() * 0.08, 0.0],
            )
            .show(ctx, |ui| {
                Self::style_frontend(ui);
                let width = 330.0_f32.min(ctx.screen_rect().width() * 0.75);
                // A low window gets a tighter menu: the last buttons fell off it.
                let k = (ctx.screen_rect().height() / 720.0).clamp(0.55, 1.0);
                ui.spacing_mut().item_spacing.y *= k;
                ui.set_width(width);
                ui.label(
                    egui::RichText::new("Jaramelocraft")
                        .size(42.0 * k)
                        .color(egui::Color32::from_rgb(228, 240, 246)),
                );
                ui.label(
                    egui::RichText::new(format!("BETA {VERSION}  /  A DIÁSPORA HUMANA"))
                        .size(12.0)
                        .color(egui::Color32::from_rgb(98, 196, 230)),
                );
                ui.add_space(6.0);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, 1.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 0.0, egui::Color32::from_rgb(38, 66, 84));
                ui.add_space(14.0 * k);
                ui.label(
                    egui::RichText::new(
                        "Um universo determinístico. Planetas inteiros por explorar.",
                    )
                    .size(13.0),
                );
                ui.add_space(26.0 * k);
                let entries = [
                    (
                        "CONTINUAR",
                        "Retomar a nave-mãe e a expedição atual",
                        MenuCommand::Resume,
                        true,
                    ),
                    (
                        "NOVO UNIVERSO",
                        "Escolher o modo e a seed de uma galáxia nova",
                        MenuCommand::NewGame { creative: false, demiurge: false, seed: None },
                        true,
                    ),
                    (
                        "CAMPO DE TREINO",
                        "Andar, pular, nadar e construir sem risco; seu universo fica guardado",
                        MenuCommand::Training,
                        true,
                    ),
                    (
                        "JOGAR COM AMIGOS",
                        "Entrar no mundo de um amigo com um convite",
                        MenuCommand::JoinWorld(String::new()),
                        true,
                    ),
                    (
                        "UNIVERSOS SALVOS",
                        "Carregar ou excluir universos antigos",
                        MenuCommand::LoadSave,
                        has_save,
                    ),
                ];
                for (label, hint, command, enabled) in entries {
                    let text = egui::RichText::new(format!("  {label}")).size(17.0);
                    let response = ui.add_enabled(
                        enabled,
                        egui::Button::new(text).min_size(egui::vec2(width, 46.0 * k)),
                    );
                    if response.clicked() {
                        if matches!(command, MenuCommand::LoadSave) {
                            self.refresh_library();
                            *page = Page::Load;
                        } else if matches!(command, MenuCommand::JoinWorld(_)) {
                            *page = Page::Multiplayer;
                        } else if matches!(command, MenuCommand::NewGame { .. }) {
                            *page = Page::NewUniverse;
                        } else {
                            self.commands.push(command);
                        }
                    }
                    response.on_hover_text(hint);
                    ui.add_space(6.0 * k);
                }
                ui.add_space(6.0 * k);
                ui.horizontal(|ui| {
                    let half = (width - ui.spacing().item_spacing.x) / 2.0;
                    if ui
                        .add_sized([half, 34.0 * k], egui::Button::new("CONFIGURAÇÕES"))
                        .clicked()
                    {
                        *page = Page::Calibration;
                    }
                    if ui
                        .add_sized([half, 34.0 * k], egui::Button::new("SAIR"))
                        .clicked()
                    {
                        self.commands.push(MenuCommand::Quit);
                    }
                });
                ui.add_space(30.0 * k);
                ui.horizontal(|ui| {
                    if ui.button("ATUALIZAÇÕES").clicked() {
                        *page = Page::Updates;
                    }
                    if ui.button("CRÉDITOS").clicked() {
                        *page = Page::Credits;
                    }
                });
                let profile = crate::rendering::sky_profile::SkyProfile::for_planet(&game.planet);
                ui.label(
                    egui::RichText::new(format!(
                        "SISTEMA  {}   ·   {}\nATMOSFERA  {}\nSEED  {}",
                        game.navigation.system_name(),
                        game.navigation.body_label(game.active_planet).to_uppercase(),
                        profile.name.to_uppercase(),
                        game.navigation.galaxy_seed()
                    ))
                    .size(11.0)
                    .monospace()
                    .color(egui::Color32::from_rgb(110, 142, 160)),
                );
            });
        egui::Area::new(egui::Id::new("frontend_version"))
            .sense(egui::Sense::hover())
            .anchor(egui::Align2::RIGHT_BOTTOM, [-18.0, -12.0])
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new(format!("Jaramelocraft · Beta {VERSION}"))
                        .size(10.0)
                        .color(egui::Color32::from_rgb(70, 92, 108)),
                );
            });
    }

    fn draw_loading(&mut self, ctx: &egui::Context) {
        let tint = egui::Color32::from_rgb(
            self.loading_tint[0],
            self.loading_tint[1],
            self.loading_tint[2],
        );
        self.backdrop(
            ctx,
            self.loading_transit || std::env::var_os("AETHER_LOADING_SHOT").is_some(),
            true,
            tint,
        );
        ctx.request_repaint();
        let width = (ctx.screen_rect().width() * 0.62).min(620.0);
        egui::Area::new(egui::Id::new("journey_overlay"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -ctx.screen_rect().height() * 0.07])
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(egui::Color32::from_rgba_unmultiplied(4, 10, 20, 205))
                    .stroke(egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(38, 66, 84)))
                    .inner_margin(egui::Margin::symmetric(22.0, 16.0))
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.label(egui::RichText::new(&self.loading_title).size(22.0).color(egui::Color32::from_rgb(228, 240, 246)));
                        ui.add_space(6.0);
                        ui.label(egui::RichText::new(&self.loading_status).size(13.0).color(egui::Color32::from_rgb(160, 190, 205)));
                        ui.add_space(12.0);
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 4.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 0.0, egui::Color32::from_rgb(20, 36, 50));
                        let mut fill = rect;
                        fill.set_width(rect.width() * self.loading_progress.clamp(0.0, 1.0));
                        ui.painter().rect_filled(fill, 0.0, egui::Color32::from_rgb(98, 196, 230));
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("NAVE-MÃE · viagens e base orbital     SSTO · superfície e retorno").size(10.5).color(egui::Color32::from_rgb(90, 120, 138)));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(format!("{:.0}%", self.loading_progress * 100.0)).size(11.0).monospace());
                            });
                        });
                    });
            });
    }

    fn draw_unsaved(&mut self, ctx: &egui::Context) {
        egui::Window::new("O jogo não foi salvo")
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(460.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.colored_label(super::AMBER, "Não consegui gravar seu progresso no disco. Se sair agora, você perde o que fez desde o último save.");
                if let Some(error) = crate::session_save::last_error() {
                    ui.small(error);
                }
                ui.small("Confira se há espaço no disco e se a pasta do save permite gravação.");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Salvar de novo e sair").clicked() {
                        self.commands.push(MenuCommand::Quit);
                    }
                    if ui.button("Voltar ao jogo").clicked() {
                        self.unsaved = false;
                    }
                    if ui.button("Sair sem salvar").clicked() {
                        self.commands.push(MenuCommand::QuitUnsaved);
                    }
                });
            });
    }

    /// Show the overlay if the game is in a menu state; the 3D world behind
    /// is untouched (the sim is simply not stepped while paused).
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
        fps_ema: f64,
        mode: MenuMode,
    ) {
        self.fps_ema = self.fps_ema * 0.9 + fps_ema * 0.1;
        self.ctx.set_zoom_factor(game.ui_scale);
        let mut raw_input = self.state.take_egui_input(window);
        enter_by_arrows(&self.ctx, &mut raw_input);
        let save_dir = self.save_dir.clone();
        // Load page only makes sense in the main menu; fall back otherwise.
        if (self.page == Page::Load) && mode == MenuMode::Pause {
            self.page = Page::System;
        }
        let mut page = self.page;

        // Frozen-world dimmer + CRT scanlines, painted behind the window.
        let ctx = self.ctx.clone();
        let full_output = ctx.run(raw_input, |ctx| {
            if mode == MenuMode::Loading {
                self.draw_loading(ctx);
                return;
            }
            if self.unsaved {
                self.draw_unsaved(ctx);
                return;
            }
            if mode == MenuMode::MainMenu && page == Page::System {
                self.draw_main(ctx, game, &mut page);
                return;
            }
            let screen = ctx.screen_rect();
            let background = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::new("crt_backdrop"),
            ));
            background.rect_filled(screen, 0.0, egui::Color32::from_black_alpha(168));

            egui::Window::new(match mode {
                MenuMode::MainMenu => format!("Jaramelocraft · Beta {VERSION}"),
                MenuMode::Pause => "Pausa".to_owned(),
                MenuMode::Loading => unreachable!(),
            })
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .default_width(520.0)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                if mode == MenuMode::Pause {
                    ui.small(if game.party.on { "O mundo continua andando. Esc volta ao jogo." } else { "O mundo está parado. Esc volta ao jogo." });
                    ui.separator();
                }
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut page, Page::System, "Início");
                    ui.selectable_value(&mut page, Page::Multiplayer, "Amigos");
                    ui.selectable_value(&mut page, Page::Calibration, "Configurações");
                    ui.selectable_value(&mut page, Page::Updates, "Atualizações");
                    ui.selectable_value(&mut page, Page::Credits, "Créditos");
                    ui.selectable_value(&mut page, Page::Save, "Salvar");
                    if mode == MenuMode::MainMenu {
                        ui.selectable_value(&mut page, Page::Load, "Carregar");
                    }
                });
                ui.separator();

                // The settings are taller than a 720p screen.
                egui::ScrollArea::vertical().max_height(ctx.screen_rect().height() - 190.0).show(ui, |ui| {
                if page != Page::Multiplayer {
                    self.search = None;
                }
                match page {
                    Page::NewUniverse => {
                        ui.heading("Novo universo");
                        ui.add_space(6.0);
                        ui.label("Modo de jogo");
                        use super::gameplay_hud::{icon_cell, Icon};
                        for (k, icon, color, text) in [
                            (0, Icon::Heart, [255, 110, 110], "Sobrevivência · traje, fome, O₂, inimigos, fabricação e progressão"),
                            (1, Icon::Diamond, [130, 205, 245], "Criativo · blocos infinitos, voo, sem dano, catálogo completo e construtor"),
                            (2, Icon::Demiurge, [255, 206, 110], "Demiurgo · criativo, com viagem livre pelas estrelas e criação de mundos e espécies (U)"),
                        ] {
                            ui.horizontal(|ui| {
                                icon_cell(ui, icon, 24.0, egui::Color32::from_rgb(color[0], color[1], color[2]));
                                ui.radio_value(&mut self.new_mode, k, text);
                            });
                        }
                        ui.small("Dá para trocar depois com /gamemode, mas o modo escolhido aqui é o do começo.");
                        ui.add_space(8.0);
                        ui.label("Seed (vazio = aleatória; aceita número ou texto)");
                        ui.text_edit_singleline(&mut self.new_seed);
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if ui.button(egui::RichText::new("Criar universo")).clicked() {
                                let text = self.new_seed.trim();
                                let seed = (!text.is_empty()).then(|| text.parse::<u64>().unwrap_or_else(|_| seed_from_text(text)));
                                self.commands.push(MenuCommand::NewGame { creative: self.new_mode > 0, demiurge: self.new_mode == 2, seed });
                                page = Page::System;
                            }
                            if ui.button("Voltar").clicked() {
                                page = Page::System;
                            }
                        });
                    }
                    Page::Multiplayer => self.draw_multiplayer(ui, game, mode),
                    Page::Updates => {
                        ui.heading("Atualizações");
                        for line in include_str!("../../docs/ATUALIZACOES.txt").lines() {
                            match line.strip_prefix("# ") {
                                Some(title) => {
                                    ui.add_space(8.0);
                                    ui.label(egui::RichText::new(title).size(16.0).color(super::AMBER));
                                }
                                None => drop(ui.label(line)),
                            }
                        }
                    }
                    Page::Credits => {
                        ui.heading("Jaramelocraft");
                        ui.label(format!("Beta {VERSION} · uma jornada pela diáspora humana"));
                        ui.separator();
                        ui.label(egui::RichText::new("Jaramelo  ·  Jay  ·  Alisu").size(26.0).color(PHOSPHOR));
                        ui.label("Criação");
                        ui.separator();
                        ui.label(egui::RichText::new("sua mãe").size(26.0).color(PHOSPHOR));
                        ui.label("Agradecimentos especiais");
                        ui.separator();
                        ui.label("Construído com Rust · wgpu · winit · egui · rodio · iroh");
                        ui.label("Arte procedural original e recursos de terceiros creditados em licenses/ no pacote.");
                        ui.small("Sem alienígenas inteligentes ou viagens acima da velocidade da luz.");
                    }
                    Page::System => {
                        ui.label(format!(
                            "Vida {:.0} · Estamina {:.0}\nAltitude {:.1} m\n{} · {} itens na mochila\n{:.0} quadros por segundo\nSeed do mundo {}",
                            game.health,
                            game.stamina,
                            altitude_of(game),
                            match game.mode {
                                crate::game::Mode::Foot => "A pé",
                                crate::game::Mode::Ship => "Na SSTO",
                                crate::game::Mode::Mothership => "Na nave-mãe",
                            },
                            game.inventory.slots.iter().map(|s| s.count as u64).sum::<u64>(),
                            self.fps_ema,
                            game.generator.seed(),
                        ));
                        ui.separator();
                        let (commit_label, commit_cmd) = match mode {
                            MenuMode::MainMenu => ("Continuar", MenuCommand::Resume),
                            MenuMode::Pause => ("Voltar ao jogo", MenuCommand::Resume),
                            MenuMode::Loading => unreachable!(),
                        };
                        if ui.button(commit_label).clicked() {
                            self.commands.push(commit_cmd);
                        }
                        ui.separator();
                        match mode {
                            MenuMode::Loading => unreachable!(),
                            MenuMode::Pause => {
                                if ui
                                    .button(egui::RichText::new("Voltar ao menu inicial"))
                                    .clicked()
                                {
                                    self.commands.push(MenuCommand::QuitToMenu);
                                }
                            }
                            MenuMode::MainMenu => {
                                if ui.button("Campo de treino").on_hover_text("Andar, pular, nadar, mergulhar, quebrar e colocar blocos, sem risco e sem mexer no seu universo.").clicked() {
                                    self.commands.push(MenuCommand::Training);
                                }
                                if ui
                                    .button(egui::RichText::new("Novo universo"))
                                    .clicked()
                                {
                                    page = Page::NewUniverse;
                                }
                                if ui
                                    .button(egui::RichText::new("Sair do jogo"))
                                    .clicked()
                                {
                                    self.commands.push(MenuCommand::Quit);
                                }
                            }
                        }
                    }
                    Page::Calibration => {
                        ui.strong("Imagem");
                        ui.separator();
                        ui.horizontal(|ui| {
                            ui.label("Campo de visão");
                            ui.add(egui::Slider::new(&mut game.fov_deg, 55.0..=95.0).suffix("°"));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Mouse");
                            ui.add(egui::Slider::new(&mut game.look_sensitivity, 0.2..=3.0).suffix("x"));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Giro nas setas");
                            ui.add(egui::Slider::new(&mut game.turn_rate, 0.9..=3.6).suffix(" rad/s"));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Qualidade");
                            use crate::graphics::{Graphics, Preset};
                            egui::ComboBox::from_id_source("graphics_preset")
                                .selected_text(game.graphics.preset.label())
                                .show_ui(ui, |ui| {
                                    for preset in Preset::CHOICES {
                                        if ui.selectable_label(game.graphics.preset == preset, preset.label()).clicked() {
                                            let (graphics, chunks) = Graphics::preset(preset);
                                            game.graphics = graphics;
                                            game.stream_radius = chunks;
                                        }
                                    }
                                });
                        });
                        let before = (game.graphics, game.stream_radius);
                        ui.horizontal(|ui| {
                            ui.label("Distância (chunks)");
                            ui.add(egui::Slider::new(&mut game.stream_radius, 1..=6));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Limite de FPS");
                            egui::ComboBox::from_id_source("fps_limit")
                                .selected_text(crate::graphics::Graphics::fps_label(game.graphics.fps_limit))
                                .show_ui(ui, |ui| {
                                    for limit in crate::graphics::Graphics::FPS_CHOICES {
                                        ui.selectable_value(&mut game.graphics.fps_limit, limit, crate::graphics::Graphics::fps_label(limit));
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut game.graphics.shadows, "Sombras do sol");
                            ui.checkbox(&mut game.graphics.clouds, "Nuvens volumétricas");
                            ui.checkbox(&mut game.graphics.ground_cover, "Grama e vegetação rasteira");
                        });
                        // The FPS cap is not part of a quality preset.
                        let quality = crate::graphics::Graphics { fps_limit: before.0.fps_limit, ..game.graphics };
                        if (quality, game.stream_radius) != before {
                            game.graphics.preset = crate::graphics::Preset::Custom;
                        }
                        ui.separator();
                        if ui.button("Alternar tela cheia / janela · F11").clicked() {
                            self.commands.push(MenuCommand::ToggleFullscreen);
                        }
                         ui.add(egui::Slider::new(&mut game.volume, 0.0..=1.0).text("Volume geral"));
                         ui.add(egui::Slider::new(&mut game.music_volume, 0.0..=1.0).text("Música"));
                         ui.add(egui::Slider::new(&mut game.effects_volume, 0.0..=1.0).text("Efeitos e criaturas"));
                         ui.add(egui::Slider::new(&mut game.ambience_volume, 0.0..=1.0).text("Ambiente e clima"));
                         ui.checkbox(&mut game.auto_jump, "Pulo automático em obstáculos");
                         ui.checkbox(&mut game.dynamic_fov, "FOV dinâmico ao correr/nadar");
                         ui.add(egui::Slider::new(&mut game.view_bob, 0.0..=1.0).text("Balanço e tremor da câmera"));
                         ui.checkbox(&mut game.invert_look, "Inverter o eixo vertical do olhar");
                         ui.checkbox(&mut game.calm_view, "Reduzir clarões, inclinação e brilho");
                         // Applied when the slider is released, so the menu does not resize under the cursor.
                         let mut scale = game.ui_scale;
                         let slider = ui.add(egui::Slider::new(&mut scale, 0.75..=2.0).step_by(0.05).text("Escala da interface"));
                         if slider.drag_stopped() || (slider.changed() && !slider.dragged()) { game.ui_scale = scale; }
                         ui.checkbox(&mut game.show_compass, "Bússola no topo da tela");
                         ui.checkbox(&mut game.full_hud, "Interface completa desde o início (sem revelar aos poucos)");
                         let mut alt = super::alt_colors();
                         if ui.checkbox(&mut alt, "Cores alternativas (azul e laranja no lugar de verde e vermelho)").changed() { super::set_alt_colors(alt); }
                         ui.horizontal(|ui| {
                             ui.label("Dificuldade");
                             egui::ComboBox::from_id_source("difficulty")
                                 .selected_text(game.difficulty.label())
                                 .show_ui(ui, |ui| {
                                     for level in crate::preferences::Difficulty::ALL {
                                         ui.selectable_value(&mut game.difficulty, level, level.label());
                                     }
                                 });
                         });
                         if ui.button("Ver controles").clicked() { game.controls_open = true; }
                         egui::CollapsingHeader::new("Trocar teclas").default_open(game.rebinding.is_some()).show(ui, |ui| {
                             ui.small("Clique na tecla e aperte a nova. Se ela já tiver ação, as duas trocam. Esc cancela.");
                             egui::Grid::new("key_remap").num_columns(4).spacing([12.0, 3.0]).show(ui, |ui| {
                                 for (i, (_, name)) in crate::rendering::keymap::ACTIONS.iter().enumerate() {
                                     ui.label(*name);
                                     let text = if game.rebinding == Some(i) { "aperte…".to_string() } else { game.keymap.key_of(i) };
                                     if ui.button(egui::RichText::new(text).monospace()).clicked() {
                                         game.rebinding = Some(i);
                                     }
                                     if i % 2 == 1 { ui.end_row(); }
                                 }
                             });
                             ui.horizontal(|ui| {
                                 if ui.button("Restaurar teclas padrão").clicked() {
                                     game.keymap.reset();
                                     game.rebinding = None;
                                 }
                                 if ui.button("Usar conjunto para canhoto").on_hover_text("Andar em I J K L e as ações em volta, com o mouse na mão esquerda. Troca as teclas que você mudou.").clicked() {
                                     game.keymap.left_handed();
                                     game.rebinding = None;
                                 }
                             });
                         });
                        let mut tutorial = !game.vesper.muted;
                        if ui.checkbox(&mut tutorial, "Orientação de Vesper").changed() { game.vesper.muted = !tutorial; }
                        ui.label("Configurações salvas automaticamente. VSync ativado.");
                        ui.small(format!("Chunks de {}³ blocos · raio maior exige mais memória e processamento.", CHUNK_SIZE));
                    }
                    Page::Save => {
                        ui.strong("Salvar");
                        ui.separator();
                        ui.monospace(format!(
                            "Destino: {}",
                            save_dir
                                .as_deref()
                                .map(|path| path.display().to_string())
                                .unwrap_or_else(|| "(sem --save-dir)".to_string())
                        ));
                        ui.separator();
                        if ui
                            .button(egui::RichText::new("Salvar agora"))
                            .clicked()
                        {
                            crate::session_save::save(game, save_dir.as_deref(), true);
                            eprintln!("[SAVE] mothership.ron sincronizado; deltas de chunks gravados a cada edição.");
                        }
                    }
                    Page::Load => {
                        if ui.button("Atualizar biblioteca").clicked() {self.refresh_library();}
                        ui.label("Excluir move para .trash e pode ser recuperado manualmente. O universo ativo está protegido.");
                        if self.library.is_empty() {ui.label("Nenhum universo salvo nesta biblioteca.");}
                        for entry in self.library.clone() {
                            let active=self.save_dir.as_ref()==Some(&entry.path);
                            ui.group(|ui| {
                                ui.label(format!("Universo {}{}{}",entry.seed,if entry.legacy {" · legado"} else {""},if active {" · EM USO"} else {""}));
                                ui.small(entry.path.display().to_string());
                                egui::CollapsingHeader::new(format!("Dados · {}",entry.seed)).show(ui,|ui| {ui.monospace(describe_save_logs(&entry.path));});
                                ui.horizontal(|ui| {
                                    if ui.button("Carregar").clicked() {self.commands.push(MenuCommand::LoadUniverse(entry.path.clone()));}
                                    if ui.add_enabled(!active,egui::Button::new("Excluir...")).clicked() {self.confirm_trash=Some(entry.path.clone());}
                                });
                                if self.confirm_trash.as_ref()==Some(&entry.path) {
                                    ui.colored_label(super::AMBER,"Confirmar exclusão deste universo da biblioteca?");
                                    if entry.legacy {ui.label("Legado: somente o registro será arquivado. Dados auxiliares serão preservados.");}
                                    ui.horizontal(|ui| {
                                        if ui.button("SIM, MOVER PARA LIXEIRA").clicked() {
                                            self.commands.push(MenuCommand::TrashUniverse(entry.path.clone()));
                                            self.confirm_trash=None;
                                        }
                                        if ui.button("Cancelar").clicked() {self.confirm_trash=None;}
                                    });
                                }
                            });
                        }
                        ui.label(&self.library_message);
                    }
                }
                });
            });
        });
        self.page = page;

        // Paint over the frozen 3D frame.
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
                label: Some("crt menu overlay pass"),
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
    }
}

/// A text seed, hashed the same way every time (FNV-1a, 64 bit).
/// Arrows move the focus once something has it; this gives the first one.
fn enter_by_arrows(ctx: &egui::Context, input: &mut egui::RawInput) {
    use egui::{Event, Key};
    if ctx.memory(|m| m.focused()).is_some() {
        return;
    }
    for event in &mut input.events {
        if let Event::Key { key, pressed: true, modifiers, .. } = event {
            if matches!(key, Key::ArrowDown | Key::ArrowUp) {
                (*key, modifiers.shift) = (Key::Tab, *key == Key::ArrowUp);
            }
        }
    }
}

fn seed_from_text(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn altitude_of(game: &Game) -> f64 {
    game.altitude_grounded(None)
}

/// Summarize a save directory without touching deltas: mothership.ron plus
/// world-v3/<world_hex>/<planet_hex>/ delta counts.
fn describe_save_logs(save_dir: &std::path::Path) -> String {
    use std::fs;
    let mut out = String::new();
    out.push_str(&format!("Diretório: {}\n", save_dir.display()));
    let mothership = save_dir.join("mothership.ron");
    out.push_str(&format!(
        "mothership.ron: {}\n",
        if mothership.exists() {
            "PRESENTE"
        } else {
            "ausente"
        }
    ));
    let mut delta_groups = Vec::new();
    let world_root = save_dir.join("world-v3");
    if let Ok(worlds) = fs::read_dir(&world_root) {
        for world in worlds.flatten() {
            if let Ok(planets) = fs::read_dir(world.path()) {
                for planet in planets.flatten() {
                    if let Ok(chunks) = fs::read_dir(planet.path()) {
                        let count = chunks
                            .flatten()
                            .filter(|entry| {
                                entry.path().extension().is_some_and(|ext| ext == "delta")
                            })
                            .count();
                        delta_groups.push((
                            format!(
                                "w:{} p:{}",
                                world.file_name().to_string_lossy(),
                                planet.file_name().to_string_lossy()
                            ),
                            count,
                        ));
                    }
                }
            }
        }
    }
    if delta_groups.is_empty() {
        out.push_str("world-v3: nenhum delta gravado\n");
    } else {
        for (label, count) in delta_groups {
            out.push_str(&format!("world-v3 {label}: {count} deltas\n"));
        }
    }
    out
}

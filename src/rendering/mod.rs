/// Interface context. egui's proportional fonts have no arrows, which showed
/// as empty boxes; its bundled monospace font covers them.
fn ui_context() -> egui::Context {
    let mut fonts = egui::FontDefinitions::default();
    fonts.families.entry(egui::FontFamily::Proportional).or_default().push("Hack".into());
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts);
    // One look for menu, HUD and navigation: dark glass, cyan edges, amber accents.
    let mut visuals = egui::Visuals::dark();
    let rgb = egui::Color32::from_rgb;
    visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(12, 19, 27, 230);
    visuals.window_fill = rgb(12, 20, 30);
    visuals.window_stroke = egui::Stroke::new(1.0_f32, rgb(58, 96, 116));
    visuals.widgets.inactive.bg_fill = rgb(26, 39, 50);
    visuals.widgets.inactive.weak_bg_fill = rgb(26, 39, 50);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, rgb(220, 230, 235));
    visuals.widgets.hovered.bg_fill = rgb(35, 63, 76);
    visuals.widgets.hovered.weak_bg_fill = rgb(35, 63, 76);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.5_f32, rgb(100, 205, 215));
    visuals.selection.bg_fill = rgb(30, 93, 110);
    visuals.override_text_color = Some(rgb(222, 232, 238));
    ctx.set_visuals(visuals);
    ctx
}

/// The accents every panel shares (docs/ESTILO_HUD.md). Amber: what asks for
/// attention or is chosen. Cyan: a reading of an instrument. Faint: notes.
/// Right and danger are `good()` and `bad()`, which follow the colour option.
pub const AMBER: egui::Color32 = egui::Color32::from_rgb(0xFF, 0xB0, 0x00);
pub const CYAN: egui::Color32 = egui::Color32::from_rgb(120, 215, 235);
pub const FAINT: egui::Color32 = egui::Color32::from_rgb(160, 168, 178);

/// Colour-blind option: blue and orange instead of green and red.
static ALT_COLORS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn alt_colors() -> bool {
    ALT_COLORS.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn set_alt_colors(on: bool) {
    ALT_COLORS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// "All right" and "danger" in every panel.
pub fn good() -> egui::Color32 {
    if alt_colors() { egui::Color32::from_rgb(110, 180, 255) } else { egui::Color32::from_rgb(140, 210, 155) }
}

pub fn bad() -> egui::Color32 {
    if alt_colors() { egui::Color32::from_rgb(255, 160, 40) } else { egui::Color32::from_rgb(255, 100, 88) }
}

pub mod atmosphere;
pub(crate) mod blocks_pixel;
pub mod blocks_registry;
mod blocks_surface;
pub mod blocks_textures;
pub mod clouds;
mod crack_overlay;
mod catalog_ui;
mod portrait;
mod creative_ui;
mod dome_ui;
mod frame_capture;
pub mod frame_probe;
pub mod frontend_ship;
pub mod gpu_particles;
mod exo_models;
mod ground_cover;
pub mod hud_ui;
mod crafting_ui;
mod flight_ui;
mod marks_ui;
pub mod look_info;
mod item_icons;
mod journey;
pub mod keymap;
pub mod menu_ui;
mod mesh_arena;
pub(crate) mod minimap;
pub mod nav_map;
pub mod nav_ui;
pub mod orbital;
pub mod pipeline;
mod pixel_art;
mod pixel32;
mod planet_scanner;
mod prop_field;
mod relativity_ui;
pub mod rock_blocks;
pub mod scene;
pub mod spring_blocks;
pub mod building_blocks;
mod shadow;
mod ship_art;
mod cabin_art;
pub mod space_hud;
pub mod sky;
pub mod sky_profile;
pub mod sky_v10;
mod herd_ui;
mod plague_ui;
mod feral_ui;
mod fieldwork_ui;
mod memorial_ui;
mod strata_ui;
mod atlas_ui;
mod demiurge_ui;
mod reserve_ui;
mod fieldlab_ui;
mod gameplay_hud;
mod hand_art;
mod base_ui;
mod compendium_art;
mod colossus_art;
mod spider_art;
mod route_ui;
mod workshop_ui;
mod restoration_ui;
mod vesper_ui;
mod sensors_ui;
pub mod horizon_view;
pub mod terrain_jobs;
mod film;
mod gpu_timer;
mod rays;
mod water_depth;
pub mod window;

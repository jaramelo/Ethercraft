//! Sensor do canto da tela: mapa local, bússola e distância até a marcação.
//! A amostragem do terreno roda em segundo plano, nunca no quadro.
use crate::{
    core::math::Vec3d,
    game::{Game, Mode},
    universe::planet::PlanetGenerator,
};
use glam::DVec3;
use std::sync::mpsc;

const PIXELS: usize = 72;
const METERS_PER_PIXEL: f64 = 6.0;
const PANEL: f32 = 156.0;
/// Width it takes from the right side of the screen, margin and frame included.
pub(super) const TAKES: f32 = PANEL + 12.0 + 16.0;

pub(crate) fn local_axes(up: DVec3) -> (DVec3, DVec3) {
    crate::core::compass::axes(up)
}

struct Request {
    seed: u64,
    radius: f64,
    center: DVec3,
    /// Metres across the picture.
    width: f64,
}

/// A finished picture of the land.
pub(super) struct Survey {
    pub seed: u64,
    pub center: DVec3,
    pub width: f64,
    pub image: egui::ColorImage,
    /// Ground radius at the centre.
    ground: f64,
}

/// Draws the land from above on a thread of its own.
pub(super) struct Surveyor {
    input: mpsc::SyncSender<Request>,
    output: mpsc::Receiver<Survey>,
}

impl Surveyor {
    pub fn new(name: &str) -> Self {
        let (input, requests) = mpsc::sync_channel::<Request>(1);
        let (done, output) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                while let Ok(r) = requests.recv() {
                    let (image, ground) = survey(&r);
                    if done.send(Survey { seed: r.seed, center: r.center, width: r.width, image, ground }).is_err() {
                        break;
                    }
                }
            })
            .expect("map worker");
        Self { input, output }
    }

    /// False while it is busy.
    pub fn ask(&self, seed: u64, radius: f64, center: DVec3, width: f64) -> bool {
        self.input.try_send(Request { seed, radius, center, width }).is_ok()
    }

    pub fn answer(&self) -> Option<Survey> {
        self.output.try_recv().ok()
    }
}

pub struct Minimap {
    surveyor: Surveyor,
    requested: Option<(u64, DVec3)>,
    texture: Option<egui::TextureHandle>,
    center: DVec3,
    /// Ground radius under the map center, measured by the worker.
    ground: Option<f64>,
}

/// Image and the ground radius at its center.
fn survey(request: &Request) -> (egui::ColorImage, f64) {
    let generator = PlanetGenerator::new(request.seed);
    let up = request.center.normalize();
    let (east, north) = local_axes(up);
    let half = PIXELS as f64 * 0.5;
    let step = request.width / PIXELS as f64;
    let relief = (0.09 * METERS_PER_PIXEL / step) as f32;
    let mut heights = vec![0.0_f64; PIXELS * PIXELS];
    let mut pixels = Vec::with_capacity(PIXELS * PIXELS);
    for y in 0..PIXELS {
        for x in 0..PIXELS {
            let mut p = request.center
                + east * ((x as f64 + 0.5 - half) * step)
                + north * ((half - y as f64 - 0.5) * step);
            // From this high up it is a globe, not a sheet.
            if request.width > request.radius {
                let flat = (p - request.center).length_squared();
                let Some(depth) = Some(request.radius * request.radius - flat).filter(|d| *d > 0.0) else {
                    pixels.push(egui::Color32::TRANSPARENT);
                    continue;
                };
                p += up * (depth.sqrt() - request.radius);
                // The far field alone, as in the planet seen from orbit:
                // streams and ponds are smaller than a pixel, and slow.
                let d = p.normalize();
                let ground = generator.macro_surface_radius(Vec3d::new(d.x, d.y, d.z), request.radius) - request.radius;
                let sea = generator.sea().filter(|(_, level)| ground < *level);
                let rgb = super::scene::orbital_ground_color(&generator, request.radius, sea.map_or(ground, |s| s.1), sea.map(|s| s.0), d);
                // Lit from the front, a little darker towards the rim.
                let light = 0.45 + 0.55 * (depth.sqrt() / request.radius) as f32;
                pixels.push(egui::Rgba::from_rgb(rgb[0] * light, rgb[1] * light, rgb[2] * light).into());
                continue;
            }
            let d = p.normalize();
            let column = generator.column(Vec3d::new(d.x, d.y, d.z), request.radius);
            let ground = column.ground();
            heights[y * PIXELS + x] = ground;
            let shade = if x > 0 && y > 0 {
                let west = heights[y * PIXELS + x - 1];
                let above = heights[(y - 1) * PIXELS + x];
                (1.0 + ((ground - west) + (ground - above)) as f32 * relief).clamp(0.55, 1.35)
            } else {
                1.0
            };
            let rgb = match column.water_level().filter(|level| *level > ground) {
                Some(_) => [0.12, 0.34, 0.58],
                // Macro-biome colour only: the corner sensor stays readable
                // instead of a mosaic of floors and sub-biome patches.
                None => generator
                    .biome_at(Vec3d::new(p.x, p.y, p.z))
                    .color_rgb()
                    .map(|c| c * shade),
            }
            .map(|c| (c * 255.0).clamp(0.0, 255.0) as u8);
            pixels.push(egui::Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
        }
    }
    (
        egui::ColorImage {
            size: [PIXELS, PIXELS],
            pixels,
        },
        heights[(PIXELS / 2) * PIXELS + PIXELS / 2],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_world_is_drawn_as_a_globe() {
        let nav = crate::navigation::MothershipNavigationController::new(12345);
        let order = crate::universe::demiurge::WorldOrder::default();
        let planet = order.make(nav.active_system(), nav.sector()).unwrap().planet();
        let start = std::time::Instant::now();
        let r = planet.radius_m;
        let (image, _) = survey(&Request { seed: planet.seed, radius: r, center: DVec3::X * r, width: r * 2.0 });
        eprintln!("globe in {:?}", start.elapsed());
        assert!(start.elapsed().as_secs_f64() < 5.0);
        assert_eq!(image.pixels.len(), PIXELS * PIXELS);
        let seen = image.pixels.iter().filter(|p| p.a() > 0).count() as f64;
        assert!((seen / (PIXELS * PIXELS) as f64 - std::f64::consts::FRAC_PI_4).abs() < 0.02);
    }
}

impl Minimap {
    pub fn new() -> Self {
        Self {
            surveyor: Surveyor::new("minimap"),
            requested: None,
            texture: None,
            center: DVec3::ZERO,
            ground: None,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, game: &Game) {
        // Never sample terrain here: the altitude comes from the worker.
        let position = game.position();
        let altitude = self.ground.map_or(0.0, |g| position.length() - g);
        if !matches!(game.mode, Mode::Foot) && altitude > 180.0 && self.requested.is_some() {
            if self
                .requested
                .is_some_and(|(_, at)| at.distance(position) > 400.0)
            {
                self.requested = None;
            }
            return;
        }
        let seed = game.planet.seed;
        // Another planet's picture (and ground height) says nothing here.
        if self.requested.is_some_and(|(s, _)| s != seed) {
            self.texture = None;
            self.ground = None;
        }
        let stale = self
            .requested
            .map_or(true, |(s, at)| s != seed || at.distance(position) > 24.0);
        if stale
            && self.surveyor.ask(seed, game.planet.radius_m, position, PIXELS as f64 * METERS_PER_PIXEL)
        {
            self.requested = Some((seed, position));
        }
        if let Some(Survey { image, center, ground, .. }) = self.surveyor.answer().filter(|done| done.seed == seed) {
            self.ground = Some(ground);
            self.center = center;
            self.texture = Some(ctx.load_texture("minimap", image, egui::TextureOptions::NEAREST));
        }
        let up = position.normalize();
        let (east, north) = local_axes(up);
        let forward = game.forward_direction();
        let heading = forward.dot(east).atan2(forward.dot(north));
        let mark = game.landing_site.map(DVec3::from_array);
        egui::Area::new(egui::Id::new("sensor_map"))
            .anchor(egui::Align2::RIGHT_TOP, [-12.0, 12.0])
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(egui::Color32::from_black_alpha(185))
                    .inner_margin(6.0)
                    .show(ui, |ui| {
                        ui.set_width(PANEL);
                        compass(ui, heading - game.compass_error());
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(PANEL, PANEL), egui::Sense::hover());
                        let painter = ui.painter_at(rect);
                        if let Some(texture) = &self.texture {
                            let span = (PIXELS as f64 * METERS_PER_PIXEL) as f32;
                            let offset = position - self.center;
                            let shift =
                                egui::vec2(offset.dot(east) as f32, -offset.dot(north) as f32)
                                    / span;
                            painter.image(
                                texture.id(),
                                rect,
                                egui::Rect::from_min_size(
                                    egui::pos2(shift.x, shift.y),
                                    egui::Vec2::splat(1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                        }
                        arrow(
                            &painter,
                            rect.center(),
                            heading as f32,
                            9.0,
                            egui::Color32::YELLOW,
                        );
                        // Giants and the footsteps of their migration route.
                        let scale = PANEL as f64 / (PIXELS as f64 * METERS_PER_PIXEL);
                        let violet = egui::Color32::from_rgb(196, 150, 235);
                        let spot = |p: DVec3| {
                            let d = p.normalize() * position.length() - position;
                            egui::vec2((d.dot(east) * scale) as f32, (-d.dot(north) * scale) as f32)
                        };
                        super::reserve_ui::marks(&painter, rect, game, scale as f32, spot);
                        super::restoration_ui::marks(&painter, rect, game, scale as f32, spot);
                        super::plague_ui::marks(&painter, rect, game, scale as f32, spot);
                        super::feral_ui::marks(&painter, rect, game, scale as f32, spot);
                        super::fieldwork_ui::marks(&painter, rect, game, spot);
                        super::fieldlab_ui::marks(&painter, rect, game, spot);
                        super::strata_ui::marks(&painter, rect, game, spot);
                        super::atlas_ui::marks(&painter, rect, game, spot);
                        super::sensors_ui::marks(&painter, rect, game, spot);
                        if let Some(way) = game.route.as_ref().and_then(|r| r.ways.get(r.chosen?).filter(|_| r.planet == game.planet.seed)) {
                            for pair in way.path.windows(2) {
                                let (a, b) = (rect.center() + spot(pair[0]), rect.center() + spot(pair[1]));
                                if rect.contains(a) && rect.contains(b) {
                                    painter.line_segment([a, b], egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(120, 235, 200)));
                                }
                            }
                        }
                        for m in game.marks() {
                            let v = spot(m.at);
                            if rect.shrink(6.0).contains(rect.center() + v) {
                                super::marks_ui::dot(&painter, rect.center() + v, &m);
                            }
                        }
                        for t in &game.exo.titans {
                            for p in t.trail(game.planet.radius_m) {
                                painter.circle_filled(rect.center() + spot(p), 1.5, violet.gamma_multiply(0.7));
                            }
                            let v = spot(t.pose.base);
                            let v = if v.length() > PANEL * 0.46 { v.normalized() * PANEL * 0.46 } else { v };
                            painter.circle_filled(rect.center() + v, 4.0, violet);
                        }
                        if let Some(mark) = mark {
                            let delta = mark.normalize() * position.length() - position;
                            let v = egui::vec2(
                                (delta.dot(east) * scale) as f32,
                                (-delta.dot(north) * scale) as f32,
                            );
                            let limit = PANEL * 0.46;
                            let v = if v.length() > limit {
                                v.normalized() * limit
                            } else {
                                v
                            };
                            painter.circle_stroke(
                                rect.center() + v,
                                5.0,
                                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(255, 90, 70)),
                            );
                            ui.small(format!("Marcação: {:.0} m", delta.length()));
                        }
                        if game.debug_overlay { ui.small(format!(
                            "Lat {:.2}° · Lon {:.2}° · Alt {:.0} m",
                            crate::core::compass::latitude_longitude(up).0,
                            crate::core::compass::latitude_longitude(up).1,
                            altitude
                        )); }
                    });
            });
    }
}

pub(super) fn arrow(painter: &egui::Painter, at: egui::Pos2, heading: f32, size: f32, color: egui::Color32) {
    let (sin, cos) = heading.sin_cos();
    let point = |x: f32, y: f32| at + egui::vec2(x * cos - y * sin, x * sin + y * cos) * size;
    painter.add(egui::Shape::convex_polygon(
        vec![point(0.0, -1.0), point(0.65, 0.8), point(-0.65, 0.8)],
        color,
        egui::Stroke::new(1.0_f32, egui::Color32::BLACK),
    ));
}

/// Fita de bússola: a direção para a qual se olha fica no centro.
fn compass(ui: &mut egui::Ui, heading: f64) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(PANEL, 20.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, egui::Color32::from_black_alpha(120));
    for (degrees, name) in [
        (0.0, "N"),
        (45.0, "NE"),
        (90.0, "L"),
        (135.0, "SE"),
        (180.0, "S"),
        (225.0, "SO"),
        (270.0, "O"),
        (315.0, "NO"),
    ] {
        let relative = (f64::to_radians(degrees) - heading + std::f64::consts::PI)
            .rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        if relative.abs() < 1.2 {
            let x = rect.center().x + (relative / 1.2) as f32 * PANEL * 0.5;
            painter.text(
                egui::pos2(x, rect.center().y),
                egui::Align2::CENTER_CENTER,
                name,
                egui::FontId::monospace(13.0),
                egui::Color32::from_rgb(235, 225, 170),
            );
        }
    }
    painter.vline(
        rect.center().x,
        rect.y_range(),
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 90, 70)),
    );
}

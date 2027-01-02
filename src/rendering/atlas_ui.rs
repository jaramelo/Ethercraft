//! The living atlas in the expedition page: a map of the land around with
//! the places on it, and a list of how they were and how they must be now.
use super::minimap::{local_axes, Surveyor};
use crate::game::{
    atlas::{Kind, Row, Scent},
    sensors::metres,
    Game,
};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, RichText, Stroke};
use glam::DVec3;

const CHANGED: Color32 = Color32::from_rgb(255, 196, 92);
const SIDE: f32 = 300.0;
/// Half of the map's width, metres.
const SPANS: [f64; 4] = [600.0, 2_500.0, 10_000.0, 40_000.0];
const LISTED: usize = 40;

fn color(kind: Kind) -> Color32 {
    let [r, g, b] = match kind {
        Kind::Cave => [150, 132, 226],
        Kind::Nest => [226, 152, 74],
        Kind::Organ => [150, 160, 176],
        Kind::Garden => [112, 214, 128],
        Kind::Hill => [214, 166, 98],
        Kind::Stone => [226, 220, 204],
        Kind::Lode => [150, 156, 214],
        Kind::Woods => [214, 84, 98],
        Kind::Ark => [170, 226, 190],
        Kind::Clearing => [206, 196, 96],
        Kind::Works => [98, 198, 226],
        Kind::Wonder => [226, 130, 206],
        Kind::Spring => [92, 226, 206],
        Kind::Route => [236, 236, 226],
        Kind::Crop => [220, 116, 204],
    };
    Color32::from_rgb(r, g, b)
}

pub struct AtlasView {
    surveyor: Surveyor,
    /// Planet, centre and span of the picture, and of the one on its way.
    shown: Option<(u64, DVec3, f64, egui::TextureHandle)>,
    asked: Option<(u64, DVec3, f64)>,
    span: usize,
    only: Option<Kind>,
}

impl AtlasView {
    pub fn new() -> Self {
        Self { surveyor: Surveyor::new("atlas"), shown: None, asked: None, span: 1, only: None }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, game: &mut Game) {
        let all = &game.atlas.rows;
        let elsewhere = game.progress.memory.atlas.iter().filter(|p| p.planet != game.planet.seed).count();
        if all.is_empty() && elsewhere == 0 && game.planet_waypoints().next().is_none() {
            return;
        }
        let changed = all.iter().filter(|r| r.now.is_some() && r.place.kind != Kind::Route).count();
        let title = format!("Atlas vivo · {} lugar(es) neste mundo{}", all.len(), if changed > 0 { format!(" · {changed} deve(m) ter mudado") } else { String::new() });
        let mut mark = None;
        egui::CollapsingHeader::new(title).id_source("atlas").default_open(true).show(ui, |ui| {
            if !game.atlas.rows.is_empty() {
                self.controls(ui, game);
                let mut rows: Vec<&Row> = game.atlas.rows.iter().filter(|r| self.only.is_none_or(|k| k == r.place.kind)).collect();
                let me = game.position();
                rows.sort_by(|a, b| a.place.position().distance_squared(me).total_cmp(&b.place.position().distance_squared(me)));
                ui.horizontal_top(|ui| {
                    self.map(ui, game, &rows);
                    ui.vertical(|ui| mark = list(ui, game, &rows));
                });
            }
            let marks: Vec<(usize, DVec3)> = game.planet_waypoints().collect();
            if !marks.is_empty() {
                ui.label(RichText::new("Seus marcadores").strong());
            }
            for (n, at) in marks {
                ui.horizontal(|ui| {
                    ui.label(format!("{n}"));
                    let mut name = game.waypoint_name(at).unwrap_or_default().to_owned();
                    if ui.add(egui::TextEdit::singleline(&mut name).hint_text("nome").desired_width(150.0)).changed() {
                        game.name_waypoint(at, &name);
                    }
                    let (kind, kinds) = (game.waypoint_kind(at), &crate::game::gear::MARK_KINDS);
                    let text = |k: usize| RichText::new(format!("{} {}", kinds[k].1, kinds[k].0)).color(Color32::from_rgb(kinds[k].2[0], kinds[k].2[1], kinds[k].2[2]));
                    let mut pick = kind;
                    egui::ComboBox::from_id_source(("mark", n)).selected_text(text(kind)).show_ui(ui, |ui| {
                        for k in 0..kinds.len() {
                            ui.selectable_value(&mut pick, k, text(k));
                        }
                    });
                    if pick != kind {
                        game.set_waypoint_kind(at, pick);
                    }
                    ui.small(game.bearing_text(at));
                    if ui.small_button("Apagar").clicked() {
                        let gone = (game.planet.seed, at.to_array());
                        game.waypoints.retain(|w| *w != gone);
                    }
                });
            }
            if elsewhere > 0 {
                ui.small(format!("Outros mundos: {elsewhere} lugar(es) guardado(s)."));
            }
        });
        if let Some(p) = mark {
            game.mark_place(&p);
        }
    }

    fn controls(&mut self, ui: &mut egui::Ui, game: &Game) {
        ui.horizontal(|ui| {
            ui.small("Largura:");
            for (i, span) in SPANS.iter().enumerate() {
                if ui.selectable_label(self.span == i, metres(span * 2.0)).clicked() {
                    self.span = i;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.only.is_none(), "Tudo").clicked() {
                self.only = None;
            }
            for kind in Kind::ALL {
                let n = game.atlas.rows.iter().filter(|r| r.place.kind == kind).count();
                if n > 0 && ui.selectable_label(self.only == Some(kind), RichText::new(format!("● {} ({n})", kind.label())).color(color(kind))).clicked() {
                    self.only = if self.only == Some(kind) { None } else { Some(kind) };
                }
            }
        });
    }

    fn map(&mut self, ui: &mut egui::Ui, game: &Game, rows: &[&Row]) {
        let (seed, me, half) = (game.planet.seed, game.position(), SPANS[self.span]);
        let far = |at: DVec3| at.distance(me) > half * 0.2;
        if self.asked.is_none_or(|(s, at, h)| s != seed || h != half || far(at)) && self.surveyor.ask(seed, game.planet.radius_m, me, half * 2.0) {
            self.asked = Some((seed, me, half));
        }
        if let Some(done) = self.surveyor.answer() {
            let texture = ui.ctx().load_texture("atlas", done.image, egui::TextureOptions::LINEAR);
            self.shown = Some((done.seed, done.center, done.width * 0.5, texture));
        }
        let (rect, response) = ui.allocate_exact_size(vec2(SIDE, SIDE), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::from_rgb(12, 18, 26));
        let (east, north) = local_axes(me.normalize());
        let scale = f64::from(SIDE) * 0.5 / half;
        let spot = |p: DVec3| {
            let d = p.normalize() * me.length() - me;
            rect.center() + vec2((d.dot(east) * scale) as f32, (-d.dot(north) * scale) as f32)
        };
        if let Some((_, center, _, texture)) = self.shown.as_ref().filter(|s| s.0 == seed && s.2 == half) {
            let picture = Rect::from_center_size(spot(*center), vec2(SIDE, SIDE));
            painter.image(texture.id(), picture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_gray(190));
        }
        let mut hover: Option<(f32, String)> = None;
        // The nearest are drawn last, over the others.
        for r in rows.iter().rev() {
            let at = spot(r.place.position());
            if !rect.shrink(4.0).contains(at) {
                continue;
            }
            painter.circle_filled(at, 5.0, color(r.place.kind));
            painter.circle_stroke(at, 5.0, Stroke::new(1.0_f32, Color32::BLACK));
            if r.now.is_some() && r.place.kind != Kind::Route {
                painter.circle_stroke(at, 8.0, Stroke::new(2.0_f32, CHANGED));
            }
            if let Some(d) = response.hover_pos().map(|p| p.distance(at)).filter(|d| *d < 10.0) {
                if hover.as_ref().is_none_or(|h| d < h.0) {
                    hover = Some((d, format!("{} · {}", r.place.name, metres(r.place.position().distance(me)))));
                }
            }
        }
        for (n, at) in game.planet_waypoints() {
            let [r, g, b] = crate::game::gear::MARK_KINDS[game.waypoint_kind(at)].2;
            let (at, tone) = (spot(at), Color32::from_rgb(r, g, b));
            if rect.contains(at) {
                painter.text(at, Align2::CENTER_CENTER, n.to_string(), FontId::proportional(12.0), tone);
            }
        }
        let forward = game.forward_direction();
        super::minimap::arrow(&painter, rect.center(), forward.dot(east).atan2(forward.dot(north)) as f32, 8.0, Color32::YELLOW);
        painter.text(rect.center_top() + vec2(0.0, 4.0), Align2::CENTER_TOP, "N", FontId::proportional(13.0), Color32::WHITE);
        if let Some((_, text)) = hover {
            response.on_hover_text(text);
        }
    }
}

/// The rows, the nearest first. Returns the one to be marked.
fn list(ui: &mut egui::Ui, game: &Game, rows: &[&Row]) -> Option<crate::game::atlas::Place> {
    let year = game.world_year();
    let mut mark = None;
    for (i, r) in rows.iter().take(LISTED).enumerate() {
        let p = &r.place;
        ui.push_id(("atlas_row", i), |ui| {
            ui.horizontal(|ui| {
                ui.colored_label(color(p.kind), "●");
                ui.label(RichText::new(format!("{} · {}", p.name, game.bearing_text(p.position()))).strong());
                if ui.small_button("Marcar").on_hover_text("Põe um marcador na bússola.").clicked() {
                    mark = Some(p.clone());
                }
            });
            let ago = year - p.seen;
            let when = if ago < 1.0 { "nesta visita".to_owned() } else { format!("há {ago:.0} ano(s)") };
            if p.kind == Kind::Route {
                if let Some(now) = &r.now {
                    ui.small(now);
                }
            } else if !p.state.is_empty() {
                ui.small(format!("Visto {when}: {}.", p.state));
                if let Some(now) = &r.now {
                    ui.colored_label(CHANGED, format!("Estimativa de hoje: {now}. Vale conferir."));
                }
            } else {
                ui.small(format!("Visto {when}."));
            }
        });
    }
    if rows.len() > LISTED {
        ui.small(format!("Mais {} lugar(es) longe daqui.", rows.len() - LISTED));
    }
    mark
}

/// The known places on the small map, and the smell the compass follows.
pub(super) fn marks(painter: &egui::Painter, rect: Rect, game: &Game, spot: impl Fn(DVec3) -> egui::Vec2) {
    let painter = painter.with_clip_rect(rect);
    for r in &game.atlas.rows {
        let at = rect.center() + spot(r.place.position());
        painter.circle_filled(at, 3.0, color(r.place.kind));
        painter.circle_stroke(at, 3.0, Stroke::new(1.0_f32, Color32::from_black_alpha(160)));
    }
    if let Some((at, _)) = &game.compass.trail {
        let v = spot(*at);
        let limit = rect.width() * 0.46;
        let v = if v.length() > limit { v.normalized() * limit } else { v };
        let tint = if game.compass.scent == Scent::Disease { Color32::from_rgb(214, 104, 84) } else { Color32::from_rgb(130, 224, 110) };
        painter.circle_stroke(rect.center() + v, 6.0, Stroke::new(2.0_f32, tint));
    }
}

//! The excavation map of the ruin at hand, in the expedition page, and its
//! marks on the small map.
use crate::{
    fieldwork::{covered, Dig, Fate, Kind, Mark},
    game::{
        fieldwork::{Plan, Tile},
        Game,
    },
    universe::ruins_v9::FLOORS,
};
use egui::{pos2, vec2, Color32, Pos2, Rect, RichText, Stroke};
use glam::DVec3;

const GROUND: Color32 = Color32::from_rgb(30, 34, 34);
const UNREAD: Color32 = Color32::from_rgb(14, 17, 21);
const FLOOR: Color32 = Color32::from_rgb(72, 78, 80);
const WALL: Color32 = Color32::from_rgb(196, 200, 192);
const THING: Color32 = Color32::from_rgb(116, 126, 130);
/// Side of one level's drawing, in points.
const SIDE: f32 = 214.0;

fn color(kind: Kind) -> Color32 {
    match kind {
        Kind::Earth => Color32::from_rgb(240, 170, 84),
        Kind::Chest => Color32::from_rgb(120, 214, 240),
        Kind::Vault => Color32::from_rgb(214, 130, 246),
    }
}

fn sign(painter: &egui::Painter, at: Pos2, m: &Mark, r: f32) {
    match m.fate {
        Fate::Buried if m.kind == Kind::Earth => {
            painter.circle(at, r, color(m.kind), Stroke::new(1.0_f32, Color32::BLACK));
        }
        Fate::Buried => {
            painter.rect(Rect::from_center_size(at, vec2(2.0 * r, 2.0 * r)), 0.0, color(m.kind), Stroke::new(1.0_f32, Color32::BLACK));
        }
        Fate::Recovered => {
            painter.circle_stroke(at, r, Stroke::new(1.5_f32, Color32::from_rgb(126, 214, 120)));
        }
        Fate::Lost => {
            let s = Stroke::new(1.5_f32, Color32::from_rgb(230, 96, 84));
            painter.line_segment([at + vec2(-r, -r), at + vec2(r, r)], s);
            painter.line_segment([at + vec2(-r, r), at + vec2(r, -r)], s);
        }
    }
}

fn draw(ui: &mut egui::Ui, game: &Game, plan: &Plan, dig: &Dig, level: usize, flip: bool) {
    let (rect, reply) = ui.allocate_exact_size(vec2(SIDE, SIDE), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, UNREAD);
    let half = plan.half;
    let size = SIDE / (2 * half + 1) as f32;
    let turn = if flip { -1.0 } else { 1.0 };
    // Cells from the centre to the drawing: the second axis goes up.
    let spot = |a: f64, b: f64| rect.center() + vec2(a as f32 * turn, -b as f32) * size;
    for dx in -half..=half {
        if !covered(half, dig.rows, dx) {
            continue;
        }
        // One rectangle for each run of equal cells of the column.
        let mut from = -half;
        while from <= half {
            let tile = plan.tile(level, dx, from);
            let mut to = from;
            while to < half && plan.tile(level, dx, to + 1) == tile {
                to += 1;
            }
            let fill = match tile {
                Tile::Outside => GROUND,
                Tile::Floor => FLOOR,
                Tile::Wall => WALL,
                Tile::Thing => THING,
            };
            let (p, q) = (spot(dx as f64 - 0.5, from as f64 - 0.5), spot(dx as f64 + 0.5, to as f64 + 0.5));
            painter.rect_filled(Rect::from_two_pos(p, q).expand(0.3), 0.0, fill);
            from = to + 1;
        }
    }
    let here = |m: &&Mark| usize::from(i64::from(m.at.2) < FLOORS[0]) == level;
    for m in dig.marks.iter().filter(here) {
        sign(&painter, spot(f64::from(m.at.0), f64::from(m.at.1)), m, (size * 0.8).clamp(2.5, 4.0));
    }
    if let Some([at, ahead]) = game.on_plan() {
        // Cell centres are drawn on whole numbers.
        let [p, q] = [at, ahead].map(|(a, b)| spot(a - 0.5, b - 0.5));
        if rect.contains(p) {
            painter.arrow(p, q - p, Stroke::new(2.0_f32, Color32::YELLOW));
        }
    }
    if let (Some(p), Some(h)) = (reply.hover_pos(), &game.survey.here) {
        let v = (p - rect.center()) / size;
        let (dx, dy) = ((v.x * turn).round() as i64, (-v.y).round() as i64);
        if let Some(name) = h.site.room_at(level, dx, dy).filter(|_| covered(half, dig.rows, dx)) {
            reply.on_hover_text(name);
        }
    }
}

pub(super) fn show(ui: &mut egui::Ui, game: &mut Game) {
    let all = &game.progress.memory.digs;
    if all.is_empty() {
        return;
    }
    let done = all.iter().filter(|d| d.done).count();
    egui::CollapsingHeader::new(format!("Escavações · {done} sítio(s) documentado(s)")).id_source("digs").default_open(game.dig().is_some()).show(ui, |ui| {
        if let (Some(d), Some(h)) = (game.dig(), &game.survey.here) {
            ui.label(RichText::new(&d.name).strong());
            ui.small(format!("Faixas lidas: {} de {} · recuperados {} · perdidos {} · no chão {}", d.rows, d.of, d.recovered(), d.marks.len() - d.recovered() - d.left(), d.left()));
            let flip = game.plan_mirrored();
            ui.horizontal_top(|ui| {
                for (level, name) in ["Térreo", "Porão"].iter().enumerate().take(h.plan.levels.len()) {
                    if level == 1 && !d.deep {
                        ui.small("Porão: só um drone Mk II ou melhor\nlê através do piso.");
                        continue;
                    }
                    ui.vertical(|ui| {
                        ui.small(*name);
                        draw(ui, game, &h.plan, d, level, flip);
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                for kind in [Kind::Earth, Kind::Chest, Kind::Vault] {
                    let (dot, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
                    sign(ui.painter(), pos2(dot.center().x, dot.center().y), &Mark { at: (0, 0, 0), kind, fate: Fate::Buried }, 4.0);
                    ui.small(kind.label());
                }
            });
            ui.small("Terra fofa sai inteira com o pincel; a picareta a destrói. Passe o mouse na planta para ver o nome das salas.");
            ui.separator();
        }
        let here = game.dig().map(|d| d.site);
        for d in all.iter().rev().filter(|d| d.planet == game.planet.seed && Some(d.site) != here).take(12) {
            let state = if d.done { "documentado".to_string() } else { format!("{} no chão", d.left()) };
            ui.label(format!("{} · {state}  {}", d.name, game.bearing_text(d.at)));
        }
    });
}

/// `spot` turns a place into an offset from the middle of the map.
pub(super) fn marks(painter: &egui::Painter, rect: Rect, game: &Game, spot: impl Fn(DVec3) -> egui::Vec2) {
    let Some(d) = game.dig() else { return };
    let limit = rect.width() * 0.46;
    for m in d.marks.iter().filter(|m| m.fate == Fate::Buried) {
        let v = spot(game.mark_at(m));
        if v.length() <= limit {
            painter.circle_filled(rect.center() + v, 1.5, color(m.kind));
        }
    }
}

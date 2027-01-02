//! The screen while playing: glass cards with drawn icons, vital bars, bare
//! hotbar, reticles, prompts and the flight instruments. Only draws: every
//! number comes from the game.
use super::{hud_ui::{news, HudCommand}, AMBER};
use crate::game::{Game, Mode};
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke};
use std::collections::HashMap;

pub(super) const CYAN: Color32 = Color32::from_rgb(96, 214, 236);
pub(super) const GREEN: Color32 = Color32::from_rgb(92, 224, 112);
const TEXT: Color32 = Color32::from_rgb(232, 240, 244);
const DIM: Color32 = Color32::from_rgb(168, 184, 194);
const EDGE: Color32 = Color32::from_rgb(58, 112, 134);
const MARGIN: f32 = 14.0;

fn ink(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(8, 16, 26, a)
}

/// Dark glass with a thin edge: the one frame of the gameplay screen.
pub(super) fn glass(edge: Color32) -> egui::Frame {
    egui::Frame::none().fill(ink(178)).stroke(Stroke::new(1.0_f32, edge)).rounding(7.0).inner_margin(egui::Margin::symmetric(10.0, 7.0))
}

/// Text with a shadow, readable over sky and snow.
fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, color: Color32) -> Rect {
    let (s, font) = (s.to_string(), FontId::proportional(size));
    p.text(at + vec2(1.0, 1.0), align, &s, font.clone(), Color32::from_black_alpha(200));
    p.text(at, align, s, font, color)
}

// ---- icons ----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Icon {
    Heart,
    Runner,
    Oxygen,
    Bolt,
    Food,
    Sun,
    Moon,
    Cloud,
    Rain,
    Waves,
    Shield,
    Planet,
    Orbit,
    Gauge,
    Peak,
    Down,
    Up,
    Warning,
    Diamond,
    Dose,
    Clock,
    Ship,
    Signal,
    /// The eye that makes worlds.
    Demiurge,
    Paw,
    Leaf,
    Book,
    Brush,
    Ruler,
}

/// One icon in a square of side `s` centred at `c`.
pub(super) fn icon(p: &Painter, kind: Icon, c: Pos2, s: f32, color: Color32) {
    let h = s * 0.5;
    let at = |x: f32, y: f32| c + vec2(x * h, y * h);
    let line = Stroke::new((s * 0.11).max(1.2), color);
    let fill = |points: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(points.iter().map(|q| at(q.0, q.1)).collect(), color, Stroke::NONE));
    };
    let path = |points: &[(f32, f32)]| {
        p.add(Shape::line(points.iter().map(|q| at(q.0, q.1)).collect(), line));
    };
    let arc = |from: f32, to: f32, r: f32| {
        let points = (0..=16).map(|i| {
            let (sin, cos) = (from + (to - from) * i as f32 / 16.0).to_radians().sin_cos();
            at(cos * r, sin * r)
        });
        p.add(Shape::line(points.collect(), line));
    };
    let cloud = |dy: f32| {
        for (x, y, r) in [(-0.42, 0.12, 0.36), (0.05, -0.16, 0.48), (0.5, 0.14, 0.34)] {
            p.circle_filled(at(x, y + dy), r * h, color);
        }
        p.rect_filled(Rect::from_min_max(at(-0.45, 0.1 + dy), at(0.52, 0.48 + dy)), 1.0, color);
    };
    match kind {
        Icon::Heart => {
            p.circle_filled(at(-0.42, -0.28), 0.46 * h, color);
            p.circle_filled(at(0.42, -0.28), 0.46 * h, color);
            fill(&[(-0.84, -0.1), (0.84, -0.1), (0.0, 0.9)]);
        }
        Icon::Runner => {
            p.circle_filled(at(0.34, -0.74), 0.22 * h, color);
            path(&[(-0.5, -0.3), (0.02, -0.44), (0.3, -0.1), (0.72, -0.14)]);
            path(&[(0.06, -0.42), (-0.12, 0.16), (0.36, 0.42), (0.26, 0.92)]);
            path(&[(-0.12, 0.16), (-0.32, 0.52), (-0.84, 0.54)]);
        }
        Icon::Oxygen => {
            text(p, c, Align2::CENTER_CENTER, "O₂", s * 0.78, color);
        }
        Icon::Bolt => {
            fill(&[(0.28, -0.95), (-0.62, 0.16), (0.02, 0.16)]);
            fill(&[(-0.28, 0.95), (0.62, -0.16), (-0.02, -0.16)]);
        }
        Icon::Food => {
            p.circle_filled(at(0.2, -0.24), 0.58 * h, color);
            p.line_segment([at(-0.1, 0.1), at(-0.66, 0.68)], Stroke::new(s * 0.18, color));
            p.circle_filled(at(-0.76, 0.56), 0.18 * h, color);
            p.circle_filled(at(-0.56, 0.78), 0.18 * h, color);
        }
        Icon::Sun => {
            p.circle_filled(c, 0.44 * h, color);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                p.line_segment([at(cos * 0.64, sin * 0.64), at(cos * 0.96, sin * 0.96)], line);
            }
        }
        Icon::Moon => {
            p.circle_filled(c, 0.72 * h, color);
            p.circle_filled(at(0.36, -0.22), 0.6 * h, ink(255));
        }
        Icon::Cloud => cloud(0.0),
        Icon::Rain => {
            cloud(-0.26);
            for x in [-0.4, 0.05, 0.5] {
                p.line_segment([at(x, 0.42), at(x - 0.16, 0.86)], line);
            }
        }
        Icon::Waves => {
            for y in [-0.5, 0.0, 0.5] {
                let points: Vec<_> = (0..=12).map(|i| (i as f32 / 6.0 - 1.0, y + (i as f32 * 1.05).sin() * 0.15)).collect();
                path(&points);
            }
        }
        Icon::Shield => {
            fill(&[(0.0, -0.95), (0.76, -0.6), (0.7, 0.14), (0.0, 0.95), (-0.7, 0.14), (-0.76, -0.6)]);
            p.add(Shape::line(vec![at(-0.32, 0.0), at(-0.06, 0.26), at(0.36, -0.28)], Stroke::new(s * 0.12, ink(255))));
        }
        Icon::Planet => {
            p.circle_filled(c, 0.66 * h, color);
            arc(20.0, 200.0, 0.92);
        }
        Icon::Orbit => {
            arc(0.0, 360.0, 0.8);
            p.circle_filled(c, 0.3 * h, color);
            p.circle_filled(at(0.57, -0.57), 0.22 * h, color);
        }
        Icon::Gauge => {
            arc(150.0, 390.0, 0.84);
            p.line_segment([at(0.0, 0.1), at(0.46, -0.4)], line);
            p.circle_filled(at(0.0, 0.1), 0.15 * h, color);
        }
        Icon::Peak => {
            fill(&[(-0.95, 0.7), (-0.2, -0.7), (0.45, 0.7)]);
            fill(&[(0.05, 0.7), (0.5, -0.1), (0.95, 0.7)]);
        }
        Icon::Down | Icon::Up => {
            let y = if kind == Icon::Down { 1.0 } else { -1.0 };
            p.line_segment([at(0.0, -0.85 * y), at(0.0, 0.2 * y)], Stroke::new(s * 0.2, color));
            fill(&[(-0.58, 0.1 * y), (0.58, 0.1 * y), (0.0, 0.9 * y)]);
        }
        Icon::Warning => {
            fill(&[(0.0, -0.9), (0.95, 0.76), (-0.95, 0.76)]);
            p.line_segment([at(0.0, -0.34), at(0.0, 0.24)], Stroke::new(s * 0.13, ink(255)));
            p.circle_filled(at(0.0, 0.5), s * 0.07, ink(255));
        }
        Icon::Diamond => {
            p.add(Shape::closed_line(vec![at(0.0, -0.95), at(0.95, 0.0), at(0.0, 0.95), at(-0.95, 0.0)], line));
            fill(&[(0.0, -0.48), (0.48, 0.0), (0.0, 0.48), (-0.48, 0.0)]);
        }
        Icon::Dose => {
            p.circle_filled(c, 0.18 * h, color);
            for a in [30.0_f32, 150.0, 270.0] {
                let corner = |d: f32, r: f32| ((a + d).to_radians().cos() * r, (a + d).to_radians().sin() * r);
                fill(&[corner(-26.0, 0.34), corner(-30.0, 0.92), corner(0.0, 1.0), corner(30.0, 0.92), corner(26.0, 0.34)]);
            }
        }
        Icon::Demiurge => {
            p.add(Shape::closed_line(vec![at(0.0, -0.62), at(0.92, 0.86), at(-0.92, 0.86)], line));
            for (x, y) in [(0.0, -1.0), (-0.5, -0.78), (0.5, -0.78), (-0.86, -0.3), (0.86, -0.3)] {
                p.line_segment([at(x, y), at(x * 0.7, y * 0.74)], line);
            }
            fill(&[(-0.5, 0.4), (-0.2, 0.14), (0.2, 0.14), (0.5, 0.4), (0.2, 0.66), (-0.2, 0.66)]);
            p.circle_filled(at(0.0, 0.4), 0.17 * h, ink(255));
        }
        Icon::Paw => {
            p.circle_filled(at(0.0, 0.38), 0.42 * h, color);
            for (x, y) in [(-0.72, -0.02), (-0.28, -0.52), (0.28, -0.52), (0.72, -0.02)] {
                p.circle_filled(at(x, y), 0.22 * h, color);
            }
        }
        Icon::Leaf => {
            fill(&[(-0.7, 0.7), (-0.75, -0.05), (-0.3, -0.65), (0.8, -0.8), (0.65, 0.3), (0.05, 0.75)]);
            p.line_segment([at(-0.9, 0.9), at(0.35, -0.35)], Stroke::new(s * 0.09, ink(255)));
        }
        Icon::Book => {
            fill(&[(-0.9, -0.6), (-0.08, -0.4), (-0.08, 0.75), (-0.9, 0.55)]);
            fill(&[(0.9, -0.6), (0.9, 0.55), (0.08, 0.75), (0.08, -0.4)]);
        }
        Icon::Brush => {
            p.line_segment([at(0.85, -0.85), at(-0.05, 0.05)], Stroke::new(s * 0.14, color));
            fill(&[(-0.1, -0.25), (0.25, 0.1), (-0.2, 0.75), (-0.9, 0.9), (-0.75, 0.2)]);
        }
        Icon::Ruler => {
            p.line_segment([at(-0.6, -0.9), at(-0.6, 0.9)], line);
            for k in 0..5 {
                let y = -0.9 + 0.45 * k as f32;
                p.line_segment([at(-0.6, y), at(if k % 2 == 0 { 0.7 } else { 0.15 }, y)], line);
            }
        }
        Icon::Clock => {
            arc(0.0, 360.0, 0.84);
            path(&[(0.0, -0.46), (0.0, 0.05), (0.38, 0.26)]);
        }
        Icon::Ship => {
            fill(&[(0.95, 0.0), (0.1, -0.3), (-0.8, -0.26), (-0.8, 0.26), (0.1, 0.3)]);
            fill(&[(-0.9, -0.7), (-0.5, -0.7), (0.0, 0.0), (-0.5, 0.7), (-0.9, 0.7)]);
        }
        Icon::Signal => {
            p.circle_filled(c, 0.2 * h, color);
            for r in [0.52, 0.9] {
                arc(-48.0, 48.0, r);
                arc(132.0, 228.0, r);
            }
        }
    }
}

pub(super) fn icon_cell(ui: &mut egui::Ui, kind: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size + 2.0, size), Sense::hover());
    icon(ui.painter(), kind, rect.center(), size, color);
}

/// A line of a card: icon, label and the value that matters.
pub(super) struct Row(pub Icon, pub Color32, pub String, pub String, pub Color32);

fn rows(ui: &mut egui::Ui, rows: &[Row]) {
    ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
    for (i, Row(kind, tint, label, value, color)) in rows.iter().enumerate() {
        if i > 0 {
            let (rect, _) = ui.allocate_exact_size(vec2(1.0, 1.0), Sense::hover());
            let right = ui.min_rect().right().max(rect.left() + 120.0);
            ui.painter().hline(rect.left() + 24.0..=right, rect.center().y, Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
        }
        ui.horizontal(|ui| {
            icon_cell(ui, *kind, 16.0, *tint);
            if !label.is_empty() {
                ui.label(egui::RichText::new(label).size(12.5).color(TEXT));
            }
            ui.label(egui::RichText::new(value).size(12.5).strong().color(*color));
        });
    }
}

pub(super) fn card(ctx: &egui::Context, id: &str, align: Align2, offset: [f32; 2], list: &[Row]) {
    egui::Area::new(egui::Id::new(id)).anchor(align, offset).interactable(false).show(ctx, |ui| {
        glass(EDGE.gamma_multiply(0.6)).show(ui, |ui| rows(ui, list));
    });
}

// ---- top left: the place ---------------------------------------------------

fn metres(m: f64) -> String {
    if m.abs() < 1000.0 { format!("{m:.0} m") } else { format!("{:.1} km", m / 1000.0) }
}

/// Outside air, weather and whatever the suit does not cover; under water,
/// depth and pressure.
pub(super) fn place_card(ctx: &egui::Context, game: &Game) {
    let env = &game.environment;
    let gap = env.hazard_gap();
    let mut list = Vec::new();
    if game.demiurge.on {
        list.push(Row(Icon::Demiurge, AMBER, "Demiurgo".into(), format!("({})", game.keymap.now("U")), AMBER));
    }
    if game.depth_m > 0.5 {
        let pressure = gap[crate::equipment::PRESSURE];
        list.push(Row(Icon::Waves, CYAN, "Profundidade:".into(), format!("{:.0} m", game.depth_m), TEXT));
        list.push(if pressure > 0 {
            Row(Icon::Warning, super::bad(), "Pressão:".into(), format!("acima do traje (+{pressure})"), super::bad())
        } else {
            Row(Icon::Shield, CYAN, "Pressão:".into(), "Segura".into(), super::good())
        });
    } else {
        let day = env.daylight > 0.2;
        list.push(Row(if day { Icon::Sun } else { Icon::Moon }, if day { Color32::from_rgb(255, 206, 84) } else { DIM }, String::new(), format!("{:.1} °C", env.temperature_k - 273.15), TEXT));
        list.push(Row(Icon::Cloud, DIM, "Atmosfera:".into(), format!("{:.2} atm", game.outside_atm()), TEXT));
        if !env.airless {
            let calm = env.weather == crate::simulation::environment::Weather::Clear;
            list.push(Row(if calm { Icon::Cloud } else { Icon::Rain }, CYAN, "Clima:".into(), env.weather.label().into(), TEXT));
        }
    }
    for (i, name) in crate::equipment::HAZARDS.iter().enumerate() {
        if gap[i] > 0 && !(game.depth_m > 0.5 && i == crate::equipment::PRESSURE) {
            list.push(Row(Icon::Warning, super::bad(), format!("Traje não cobre {name}"), format!("{}/{}", env.hazards[i], env.suit.protection[i]), super::bad()));
        }
    }
    let limit = super::hud_ui::DOSE_HARM_MSV;
    if env.dose_msv > limit * 0.1 {
        let color = if env.dose_msv >= limit { super::bad() } else if env.dose_msv >= limit * 0.6 { AMBER } else { TEXT };
        list.push(Row(Icon::Dose, color, "Dose:".into(), format!("{:.0}/{limit:.0} mSv", env.dose_msv), color));
    }
    card(ctx, "suit_telemetry", Align2::LEFT_TOP, [MARGIN, MARGIN], &list);
}

// ---- top right: what to do and what to fear --------------------------------

/// Icon and lines in a card as wide as its words. Painted at a measured size:
/// nested layouts would stretch it across a right-aligned column.
fn note(ui: &mut egui::Ui, kind: Icon, side: f32, tint: Color32, edge: Color32, lines: &[(String, f32, Color32)]) {
    let lines: Vec<_> = lines.iter().map(|(s, size, color)| (ui.painter().layout(s.clone(), FontId::proportional(*size), *color, 216.0), *color)).collect();
    let width = lines.iter().map(|l| l.0.size().x).fold(0.0, f32::max);
    let height: f32 = lines.iter().map(|l| l.0.size().y + 2.0).sum::<f32>() - 2.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width + side + 28.0, height.max(side) + 14.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 7.0, ink(178));
    p.rect_stroke(rect, 7.0, Stroke::new(1.0_f32, edge));
    icon(p, kind, pos2(rect.left() + 10.0 + side * 0.5, rect.center().y), side, tint);
    let mut y = rect.center().y - height * 0.5;
    for (words, color) in lines {
        let high = words.size().y;
        p.galley(pos2(rect.left() + side + 18.0, y), words, color);
        y += high + 2.0;
    }
}

fn chip(ui: &mut egui::Ui, s: String, color: Color32) {
    note(ui, Icon::Warning, 15.0, color, color, &[(s, 12.5, color)]);
}

pub(super) fn objective(ctx: &egui::Context, game: &Game, pinned: Option<(String, String)>, extra: Option<String>) {
    // What the player pinned speaks louder than the campaign.
    let (head, goal) = pinned.unwrap_or_else(|| (game.lesson().map_or(String::new(), |(n, of, _)| format!("TREINO · {n}/{of}")), game.short_objective()));
    let motion = game.motion_nearby();
    // The sky is asked once a second: it samples noise.
    let id = egui::Id::new("storm_ahead");
    let second = game.environment.time_s as i64;
    let storm = match ctx.data(|d| d.get_temp::<(i64, Option<(&'static str, i64)>)>(id)) {
        Some((at, storm)) if at == second => storm,
        _ => {
            let storm = game.storm_ahead().map(|(w, s)| (w.label(), s as i64));
            ctx.data_mut(|d| d.insert_temp(id, (second, storm)));
            storm
        }
    };
    egui::Area::new(egui::Id::new("objective_line")).anchor(Align2::RIGHT_TOP, [-MARGIN, MARGIN]).interactable(false).show(ctx, |ui| {
        ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            if !goal.is_empty() {
                // A lesson already names the keys the player chose.
                let said = if game.training.is_some() { goal.clone() } else { game.keymap.prompt(&goal).into_owned() };
                let mut lines = vec![(said, 13.0, TEXT)];
                if !head.is_empty() {
                    lines.insert(0, (head, 11.5, AMBER));
                }
                if let Some(site) = game.landing_site.filter(|_| game.mode == Mode::Foot) {
                    let far = (glam::DVec3::from_array(site).normalize_or_zero() * game.astronaut.length()).distance(game.astronaut);
                    if far > 30.0 {
                        lines.push((format!("marcador a {}", metres(far)), 12.0, AMBER));
                    }
                }
                lines.extend(extra.map(|e| (e, 11.5, super::good())));
                if news(ctx, "objective", &goal, 14.0) {
                    lines.push((game.keymap.prompt("J: detalhes").into_owned(), 11.0, DIM));
                }
                note(ui, Icon::Diamond, 22.0, AMBER, AMBER.gamma_multiply(0.45), &lines);
            }
            if let Some(why) = game.slowed() {
                chip(ui, format!("▼ {why}"), AMBER);
            }
            if let Some(far) = motion {
                chip(ui, format!("MOVIMENTO DETECTADO · {far:.0} m"), AMBER);
            }
            if let Some((name, s)) = storm {
                chip(ui, format!("{name} em {}:{:02}", s / 60, s % 60), AMBER);
            }
        });
    });
}

// ---- bottom left: the body -------------------------------------------------

pub(super) fn vitals(ctx: &egui::Context, game: &Game) {
    let held = game.inventory.slots[game.inventory.selected];
    let full = held.count > 0;
    let food = full.then(|| crate::tools::nutrition(held.id)).flatten().unwrap_or(0.0);
    let heal = full.then(|| crate::cuisine::dish(held.id).map(|d| d.healing)).flatten().unwrap_or(0.0);
    let red = if super::alt_colors() { super::bad() } else { Color32::from_rgb(232, 58, 62) };
    let bars = [
        (Icon::Heart, game.health, red, heal),
        (Icon::Runner, game.stamina, Color32::from_rgb(70, 152, 240), 0.0),
        (Icon::Oxygen, game.environment.oxygen, Color32::from_rgb(84, 196, 240), 0.0),
        (Icon::Bolt, game.environment.battery, Color32::from_rgb(250, 200, 66), 0.0),
        (Icon::Food, game.hunger, if super::alt_colors() { super::good() } else { GREEN }, food),
    ];
    const ROW: f32 = 25.0;
    egui::Area::new(egui::Id::new("vitals")).anchor(Align2::LEFT_BOTTOM, [MARGIN, -MARGIN]).interactable(false).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(166.0, ROW * bars.len() as f32 + 8.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 7.0, ink(120));
        let time = ui.input(|i| i.time);
        for (i, (kind, value, color, gain)) in bars.into_iter().enumerate() {
            let y = rect.top() + 4.0 + ROW * (i as f32 + 0.5);
            let low = value < 25.0;
            let pulse = 0.65 + 0.35 * (time * 5.0).sin() as f32;
            let tint = if low { super::bad().gamma_multiply(pulse) } else { color };
            // Coming back by itself: the heart beats.
            let healing = kind == Icon::Heart && value < 100.0 && value > 0.0 && game.hunger >= crate::simulation::nutrition::REGEN_HUNGER;
            let beat = if healing { 1.0 + 0.16 * (time * 6.0).sin().max(0.0) as f32 } else { 1.0 };
            icon(p, kind, pos2(rect.left() + 18.0, y), 17.0 * beat, tint);
            let bar = Rect::from_min_size(pos2(rect.left() + 36.0, y - 4.5), vec2(84.0, 9.0));
            p.rect_filled(bar, 2.0, Color32::from_black_alpha(150));
            let x = |v: f64| bar.left() + bar.width() * (v / 100.0).clamp(0.0, 1.0) as f32;
            p.rect_filled(Rect::from_min_max(bar.min, pos2(x(value), bar.bottom())), 2.0, tint);
            p.rect_filled(Rect::from_min_max(bar.min, pos2(x(value), bar.top() + 3.0)), 2.0, Color32::from_white_alpha(46));
            let gain = gain.min(100.0 - value).max(0.0);
            if gain >= 0.5 {
                p.rect_filled(Rect::from_min_max(pos2(x(value), bar.top()), pos2(x(value + gain), bar.bottom())), 2.0, color.gamma_multiply(0.3 + 0.2 * pulse));
            }
            let label = if gain >= 0.5 { format!("+{gain:.0}") } else { format!("{value:.0}%") };
            text(p, pos2(rect.right() - 8.0, y), Align2::RIGHT_CENTER, label, 12.5, if low { super::bad() } else { TEXT });
        }
    });
}

// ---- bottom centre: the hands ----------------------------------------------

pub(super) fn hotbar(ctx: &egui::Context, game: &mut Game, icons: &HashMap<u16, egui::TextureHandle>) {
    // Room for the vitals on one side and the radar on the other.
    let side = ((ctx.screen_rect().width() - 372.0) / 9.0 - 6.0).clamp(30.0, 50.0);
    let accent = if game.swimming { CYAN } else { Color32::WHITE };
    egui::Area::new("hotbar".into()).anchor(Align2::CENTER_BOTTOM, [0.0, -12.0]).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
            let held = game.inventory.slots[game.inventory.selected];
            let (weight, limit) = (game.inventory.weight_kg(), game.inventory.capacity_kg);
            let heavy = weight > limit * 0.85;
            if heavy || game.full_hud || news(ctx, "held", (game.inventory.selected, held.id), 3.0) {
                let mut name = crate::items::definition(held.id).filter(|_| held.count > 0).map_or("Mão vazia".into(), |i| i.name);
                if let Some(tool) = game.inventory.selected_tool() {
                    name += &format!(" {}/{}", tool.durability - held.wear, tool.durability);
                }
                if heavy || game.full_hud {
                    name += &format!(" · {weight:.1}/{limit:.0} kg");
                }
                let (rect, _) = ui.allocate_exact_size(vec2(side * 9.0 + 48.0, 17.0), Sense::hover());
                text(ui.painter(), rect.center(), Align2::CENTER_CENTER, name, 13.0, if heavy { AMBER } else { TEXT });
            }
            if game.hud_stage() < 2 && !game.inventory_open {
                let (rect, _) = ui.allocate_exact_size(vec2(side * 9.0 + 48.0, 14.0), Sense::hover());
                text(ui.painter(), rect.center(), Align2::CENTER_CENTER, game.keymap.prompt("mochila (E) · mapa (M) · arquivos (K) · Esc menu"), 11.0, DIM);
            }
            ui.horizontal(|ui| {
                for i in 0..9 {
                    let stack = game.inventory.slots[i];
                    let on = i == game.inventory.selected;
                    let (cell, response) = ui.allocate_exact_size(vec2(side, side + 15.0), Sense::click());
                    let rect = Rect::from_min_size(cell.min + vec2(0.0, 15.0), vec2(side, side));
                    let p = ui.painter();
                    text(p, pos2(rect.center().x, cell.top() + 7.0), Align2::CENTER_CENTER, i + 1, 11.5, if on { accent } else { DIM });
                    p.rect_filled(rect, 5.0, if on { Color32::from_rgba_unmultiplied(34, 66, 84, 205) } else { ink(168) });
                    if on {
                        p.rect_stroke(rect.expand(2.5), 7.0, Stroke::new(3.0_f32, accent.gamma_multiply(0.22)));
                    }
                    let edge = if on { accent } else if response.hovered() { CYAN } else { Color32::from_white_alpha(60) };
                    p.rect_stroke(rect, 5.0, Stroke::new(if on { 2.0_f32 } else { 1.0 }, edge));
                    if stack.count > 0 {
                        if let Some(texture) = icons.get(&stack.id) {
                            p.image(texture.id(), rect.shrink(side * 0.13), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                        }
                        if stack.count > 1 && !game.inventory.creative {
                            text(p, rect.right_bottom() - vec2(4.0, 2.0), Align2::RIGHT_BOTTOM, stack.count, 12.5, Color32::WHITE);
                        }
                        if let Some(tool) = crate::tools::tool(stack.id).filter(|_| stack.wear > 0) {
                            let left = 1.0 - f32::from(stack.wear) / f32::from(tool.durability.max(1));
                            let bar = Rect::from_min_size(pos2(rect.left() + 5.0, rect.bottom() - 6.0), vec2(side - 10.0, 3.0));
                            p.rect_filled(bar, 1.0, Color32::from_black_alpha(190));
                            p.rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * left.clamp(0.0, 1.0), 3.0)), 1.0, if left < 0.2 { super::bad() } else { super::good() });
                        }
                    }
                    let mut hint = crate::items::definition(stack.id).filter(|_| stack.count > 0).map_or("Vazio".into(), |d| d.name);
                    if game.inventory.creative && stack.count > 0 {
                        hint += &format!("\n{}\nBotão direito: esvaziar", super::creative_ui::whereabouts(stack.id).unwrap_or_default());
                        if response.secondary_clicked() {
                            game.inventory.slots[i] = Default::default();
                        }
                    }
                    if response.on_hover_text(hint).clicked() {
                        game.inventory.selected = i;
                        game.sounds.push(crate::audio::Sfx::Click);
                    }
                }
            });
        });
    });
}

// ---- centre: reticle and prompts -------------------------------------------

pub(super) fn reticle(ctx: &egui::Context, game: &Game) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("crosshair")));
    let c = ctx.screen_rect().center();
    for (d, color) in [(vec2(1.0, 1.0), Color32::from_black_alpha(120)), (vec2(0.0, 0.0), Color32::from_white_alpha(225))] {
        let (c, pen) = (c + d, Stroke::new(1.5_f32, color));
        if game.swimming {
            let arc = |r: f32, from: f32, to: f32| {
                let points = (0..=12).map(|i| {
                    let (sin, cos) = (from + (to - from) * i as f32 / 12.0).to_radians().sin_cos();
                    c + vec2(cos, sin) * r
                });
                p.add(Shape::line(points.collect(), pen));
            };
            p.circle_filled(c, 1.8, color);
            for k in 0..4 {
                arc(14.0, k as f32 * 90.0 + 10.0, k as f32 * 90.0 + 80.0);
            }
            arc(38.0, -22.0, 22.0);
            arc(38.0, 158.0, 202.0);
        } else {
            for v in [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)] {
                p.line_segment([c + v * 4.0, c + v * 11.0], pen);
            }
        }
    }
}

/// Shots left beside the crosshair, and the tube of a scope.
pub(super) fn sights(ctx: &egui::Context, game: &Game) {
    let Some((left, whole)) = game.hands.magazine(game.held_id()).filter(|_| game.mode == Mode::Foot) else { return };
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("sights")));
    let screen = ctx.screen_rect();
    let c = screen.center();
    if game.hands.scoped() {
        let r = screen.height() * 0.44;
        // A ring thick enough to reach the corners.
        let out = screen.size().length() * 0.5 - r + 4.0;
        p.circle_stroke(c, r + out * 0.5, Stroke::new(out, Color32::BLACK));
        p.circle_stroke(c, r, Stroke::new(3.0_f32, Color32::from_gray(60)));
        let pen = Stroke::new(1.0_f32, Color32::from_black_alpha(220));
        for v in [vec2(1.0, 0.0), vec2(0.0, 1.0)] {
            p.line_segment([c - v * r, c - v * 14.0], pen);
            p.line_segment([c + v * 14.0, c + v * r], pen);
        }
        for k in 1..5 {
            let y = k as f32 * r * 0.12;
            p.line_segment([c + vec2(-6.0, y), c + vec2(6.0, y)], pen);
        }
    }
    let text = if game.hands.reload > 0.0 { "recarregando".to_owned() } else { format!("{left} / {whole}") };
    let at = c + vec2(0.0, 44.0);
    p.text(at + vec2(1.0, 1.0), egui::Align2::CENTER_CENTER, &text, egui::FontId::proportional(13.0), Color32::from_black_alpha(190));
    p.text(at, egui::Align2::CENTER_CENTER, text, egui::FontId::proportional(13.0), if left == 0 { Color32::from_rgb(240, 120, 90) } else { Color32::from_white_alpha(225) });
}

/// Splits "F: coletar X" into the key and the rest.
fn keyed(line: &str) -> (Option<&str>, &str) {
    match line.split_once(": ") {
        Some((key, rest)) if key.len() == 1 || ["Space", "Tab", "Enter", "ShiftLeft", "ShiftRight", "ControlLeft", "ControlRight", "AltLeft", "AltRight"].contains(&key) => (Some(key), rest),
        _ => (None, line),
    }
}

/// Actions within reach, right under the reticle, with the key on a cap.
pub(super) fn prompts(ctx: &egui::Context, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let at = ctx.screen_rect().center() + vec2(0.0, 48.0);
    egui::Area::new(egui::Id::new("prompts")).pivot(Align2::CENTER_TOP).fixed_pos(at).interactable(false).show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.set_max_width(560.0);
            ui.spacing_mut().item_spacing.y = 4.0;
            for line in lines.iter().flat_map(|l| l.lines()).filter(|l| !l.is_empty()) {
                let (key, rest) = keyed(line);
                let mut chars = rest.chars();
                let rest = chars.next().map_or(String::new(), |c| c.to_uppercase().chain(chars).collect());
                let font = FontId::proportional(13.5);
                let words = ui.painter().layout(rest, font.clone(), TEXT, 500.0);
                let cap = key.map(|k| ui.painter().layout_no_wrap(k.to_string(), font, Color32::WHITE));
                let left = cap.as_ref().map_or(0.0, |c| c.size().x.max(10.0) + 20.0);
                let size = vec2(left + words.size().x + 18.0, words.size().y.max(16.0) + 8.0);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let p = ui.painter();
                p.rect_filled(rect, 5.0, ink(165));
                if let Some(cap) = cap {
                    let key = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(left - 10.0 + 4.0, rect.height() - 8.0));
                    p.rect_filled(key, 4.0, Color32::from_rgb(38, 122, 190));
                    p.rect_stroke(key, 4.0, Stroke::new(1.0_f32, Color32::from_rgb(132, 204, 250)));
                    p.galley(key.center() - cap.size() * 0.5, cap, Color32::WHITE);
                }
                p.galley(pos2(rect.left() + left + 9.0, rect.center().y - words.size().y * 0.5), words, TEXT);
            }
        });
    });
}

// ---- flight ----------------------------------------------------------------

/// Speed and climb measured from the path itself, so the assisted flights
/// (which do not fly by thrust) read right too.
fn flight(ctx: &egui::Context, at: glam::DVec3) -> (f64, f64) {
    let (id, now) = (egui::Id::new("flight_path"), ctx.input(|i| i.time));
    ctx.data_mut(|d| {
        let seen = d.get_temp_mut_or(id, (now, at, 0.0_f64, 0.0_f64));
        let dt = now - seen.0;
        if dt > 2.0 {
            *seen = (now, at, 0.0, 0.0);
        } else if dt >= 0.25 {
            *seen = (now, at, at.distance(seen.1) / dt, (at.length() - seen.1.length()) / dt);
        }
        (seen.2, seen.3)
    })
}

/// Name and distance of a point on the screen: corner brackets round it.
pub struct Target {
    pub name: &'static str,
    /// Place on the screen, -1..1, y up.
    pub at: [f32; 2],
    pub metres: f64,
}

pub(super) fn target(ctx: &egui::Context, t: &Target) {
    let screen = ctx.screen_rect();
    let c = pos2(screen.center().x + t.at[0] * screen.width() * 0.5, screen.center().y - t.at[1] * screen.height() * 0.5);
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("target")));
    let pen = Stroke::new(1.5_f32, Color32::from_white_alpha(190));
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = c + vec2(x, y) * 34.0;
        p.add(Shape::line(vec![corner - vec2(x * 12.0, 0.0), corner, corner - vec2(0.0, y * 12.0)], pen));
    }
    let r = Rect::from_center_size(c, vec2(22.0, 22.0));
    p.rect_filled(r, 2.0, Color32::from_black_alpha(90));
    p.rect_stroke(r, 2.0, Stroke::new(2.0_f32, GREEN));
    p.add(Shape::convex_polygon(vec![c + vec2(0.0, -7.0), c + vec2(7.0, 0.0), c + vec2(0.0, 7.0), c + vec2(-7.0, 0.0)], GREEN, Stroke::NONE));
    text(&p, c + vec2(42.0, -9.0), Align2::LEFT_CENTER, t.name, 14.0, TEXT);
    text(&p, c + vec2(42.0, 9.0), Align2::LEFT_CENTER, metres(t.metres), 13.5, GREEN);
}

fn gauge(ui: &mut egui::Ui, kind: Icon, tint: Color32, name: &str, value: String, level: Option<f64>) {
    ui.horizontal(|ui| {
        icon_cell(ui, kind, 26.0, tint);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(egui::RichText::new(name).size(11.5).color(DIM));
            ui.label(egui::RichText::new(value).size(15.0).strong().color(TEXT));
            if let Some(level) = level {
                let (bar, _) = ui.allocate_exact_size(vec2(92.0, 6.0), Sense::hover());
                ui.painter().rect_filled(bar, 2.0, Color32::from_black_alpha(170));
                ui.painter().rect_filled(Rect::from_min_size(bar.min, vec2(bar.width() * (level / 100.0).clamp(0.0, 1.0) as f32, 6.0)), 2.0, tint);
            }
        });
    });
}

/// A wide button with an icon, as on a console.
pub(super) fn pill(ui: &mut egui::Ui, kind: Icon, name: &str, tint: Color32) -> bool {
    let words = ui.painter().layout_no_wrap(name.to_string(), FontId::proportional(14.0), TEXT);
    let (rect, response) = ui.allocate_exact_size(vec2(words.size().x + 50.0, 36.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 7.0, if response.hovered() { Color32::from_rgba_unmultiplied(24, 62, 82, 225) } else { ink(195) });
    p.rect_stroke(rect, 7.0, Stroke::new(1.2_f32, if response.hovered() { CYAN } else { EDGE }));
    icon(p, kind, pos2(rect.left() + 20.0, rect.center().y), 16.0, tint);
    p.galley(pos2(rect.left() + 36.0, rect.center().y - words.size().y * 0.5), words, TEXT);
    response.clicked()
}

/// Instruments of the SSTO: path on the left, pilot on the right, and the
/// buttons that hand the flight to the computer.
pub(super) fn cockpit(ctx: &egui::Context, game: &mut Game, may_return: bool, commands: &mut Vec<HudCommand>) {
    let (speed, climb) = flight(ctx, game.position());
    let altitude = game.altitude();
    let place = game.navigation.body_label(game.active_planet);
    card(ctx, "flight_place", Align2::LEFT_TOP, [MARGIN, MARGIN], &[
        Row(Icon::Planet, CYAN, String::new(), place, CYAN),
        Row(Icon::Orbit, CYAN, if altitude > 100_000.0 { "Órbita:" } else { "Altitude:" }.into(), metres(altitude), TEXT),
    ]);
    // Away from the seat these neither matter nor answer.
    if !game.cabin.standing { egui::Area::new(egui::Id::new("flight_path_panel")).anchor(Align2::LEFT_BOTTOM, [MARGIN, -MARGIN]).show(ctx, |ui| {
        glass(EDGE).show(ui, |ui| {
            ui.set_min_width(140.0);
            // The computer's flight skips time: its speed would mean nothing.
            let auto = game.transfer.as_ref().map(|t| t.landing);
            let climb = if climb.abs() < 0.05 { 0.0 } else { climb };
            let fast = if auto.is_some() { "automática".into() } else if speed < 2000.0 { format!("{speed:.0} m/s") } else { format!("{:.1} km/s", speed / 1000.0) };
            gauge(ui, Icon::Gauge, GREEN, "VELOCIDADE", fast, None);
            gauge(ui, Icon::Peak, CYAN, "ALTITUDE", metres(altitude), None);
            let down = auto.unwrap_or(climb < -0.5);
            let (kind, tint) = if down { (Icon::Down, if auto.is_none() && climb < -60.0 && altitude < 300.0 { super::bad() } else { GREEN }) } else { (Icon::Up, CYAN) };
            let rate = match auto {
                Some(true) => "descendo".into(),
                Some(false) => "subindo".into(),
                None => format!("{climb:+.1} m/s"),
            };
            gauge(ui, kind, tint, "V/S", rate, None);
            let craft = &game.ship_systems.craft;
            let tone = |v: f64, c: Color32| if v < 25.0 { super::bad() } else { c };
            gauge(ui, Icon::Bolt, tone(craft.fuel, AMBER), "PROPELENTE", format!("{:.0}%", craft.fuel), Some(craft.fuel));
            let whole = craft.hull.min(craft.engine);
            gauge(ui, Icon::Shield, tone(whole, GREEN), "CASCO · MOTORES", format!("{:.0}% · {:.0}%", craft.hull, craft.engine), Some(whole));
        });
        let landing = game.transfer.as_ref().map(|t| t.landing);
        ui.horizontal(|ui| {
            if landing == Some(true) {
                glass(GREEN).show(ui, |ui| ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                    ui.painter().circle_filled(dot.center(), 6.0, GREEN);
                    ui.label(egui::RichText::new("Pouso assistido ativo").size(14.0).color(TEXT));
                }));
            } else if landing.is_none() && altitude >= 120.0 && pill(ui, Icon::Down, "Pouso assistido (G)", GREEN) {
                game.sounds.push(crate::audio::Sfx::Confirm);
                commands.push(if game.landing_site.is_some() { HudCommand::LandSstoMarker } else { HudCommand::LandSstoBelow });
            }
            if may_return && pill(ui, Icon::Up, "Voltar à nave-mãe (H)", CYAN) {
                game.sounds.push(crate::audio::Sfx::Confirm);
                commands.push(HudCommand::ReturnAndDock);
            }
        });
    }); }
    egui::Area::new(egui::Id::new("flight_pilot")).anchor(Align2::RIGHT_BOTTOM, [-MARGIN, -MARGIN]).interactable(false).show(ctx, |ui| {
        glass(EDGE).show(ui, |ui| {
            let env = &game.environment;
            let tone = |v: f64, c: Color32| if v < 25.0 { super::bad() } else { c };
            gauge(ui, Icon::Bolt, tone(env.battery, GREEN), "ENERGIA DO TRAJE", format!("{:.0}%", env.battery), Some(env.battery));
            gauge(ui, Icon::Oxygen, tone(env.oxygen, CYAN), "OXIGÊNIO", format!("{:.0}%", env.oxygen), Some(env.oxygen));
            gauge(ui, Icon::Heart, tone(game.health, super::good()), "PILOTO", format!("{:.0}%", game.health), Some(game.health));
        });
    });
}

// ---- navigation --------------------------------------------------------------

/// Joined tabs; returns the one clicked.
pub(super) fn tabs(ui: &mut egui::Ui, names: &[&str], current: usize) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(vec2(names.len() as f32 * 132.0, 32.0), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, ink(200));
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, EDGE));
    let mut picked = None;
    for (i, name) in names.iter().enumerate() {
        let cell = Rect::from_min_size(rect.min + vec2(i as f32 * 132.0, 0.0), vec2(132.0, 32.0));
        let response = ui.interact(cell, ui.id().with(("tab", i)), Sense::click());
        if i == current {
            ui.painter().rect_filled(cell.shrink(2.0), 6.0, Color32::from_rgb(20, 78, 106));
            ui.painter().rect_stroke(cell.shrink(1.0), 7.0, Stroke::new(1.5_f32, CYAN));
        }
        let color = if i == current { Color32::WHITE } else if response.hovered() { CYAN } else { DIM };
        text(ui.painter(), cell.center(), Align2::CENTER_CENTER, name, 14.0, color);
        if response.clicked() {
            picked = Some(i);
        }
    }
    picked
}

pub(super) fn fact(ui: &mut egui::Ui, kind: Option<Icon>, name: &str, value: &str) {
    ui.horizontal(|ui| {
        if let Some(kind) = kind {
            icon_cell(ui, kind, 20.0, CYAN);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(egui::RichText::new(name).size(11.0).color(DIM));
            ui.label(egui::RichText::new(value).size(15.0).strong().color(TEXT));
        });
    });
    ui.separator();
}

/// Round frame of the radar: glass, rings and the letters of the compass.
pub(super) fn dish(p: &Painter, c: Pos2, r: f32, edge: Color32) {
    for (ring, a) in [(0.33, 60), (0.66, 60)] {
        p.circle_stroke(c, r * ring, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(edge.r(), edge.g(), edge.b(), a)));
    }
    let hair = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(edge.r(), edge.g(), edge.b(), 46));
    p.line_segment([c - vec2(r, 0.0), c + vec2(r, 0.0)], hair);
    p.line_segment([c - vec2(0.0, r), c + vec2(0.0, r)], hair);
    p.circle_stroke(c, r, Stroke::new(5.0_f32, edge.gamma_multiply(0.18)));
    p.circle_stroke(c, r, Stroke::new(2.0_f32, edge));
    for i in 0..24 {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / 24.0).sin_cos();
        let v = vec2(cos, sin);
        p.line_segment([c + v * (r - if i % 6 == 0 { 7.0 } else { 4.0 }), c + v * r], Stroke::new(1.0_f32, edge));
    }
}

/// A map texture cut in a circle and mirrored, as the world is drawn.
pub(super) fn round_image(p: &Painter, c: Pos2, r: f32, texture: egui::TextureId, shift: egui::Vec2) {
    let mut mesh = egui::Mesh::with_texture(texture);
    let uv = |v: egui::Vec2| pos2(0.5 + shift.x - v.x * 0.5, 0.5 + shift.y + v.y * 0.5);
    let mut add = |v: egui::Vec2| mesh.vertices.push(egui::epaint::Vertex { pos: c + v * r, uv: uv(v), color: Color32::from_white_alpha(235) });
    add(vec2(0.0, 0.0));
    const N: u32 = 48;
    for i in 0..N {
        let (sin, cos) = (i as f32 * std::f32::consts::TAU / N as f32).sin_cos();
        add(vec2(cos, sin));
    }
    for i in 0..N {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % N);
    }
    p.add(Shape::mesh(mesh));
}

pub(super) fn round_back(p: &Painter, c: Pos2, r: f32) {
    p.circle_filled(c, r, ink(205));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_keys_go_on_a_cap() {
        assert_eq!(keyed("F: coletar Grama"), (Some("F"), "coletar Grama"));
        assert_eq!(keyed("Space: subir"), (Some("Space"), "subir"));
        assert_eq!(keyed("Cervo: está com fome: volte"), (None, "Cervo: está com fome: volte"));
        assert_eq!(keyed("Filhote em crescimento"), (None, "Filhote em crescimento"));
    }

    #[test]
    fn every_icon_draws_and_distances_read_short() {
        let ctx = egui::Context::default();
        let all = [
            Icon::Heart, Icon::Runner, Icon::Oxygen, Icon::Bolt, Icon::Food, Icon::Sun, Icon::Moon, Icon::Cloud, Icon::Rain, Icon::Waves, Icon::Shield, Icon::Planet,
            Icon::Orbit, Icon::Gauge, Icon::Peak, Icon::Down, Icon::Up, Icon::Warning, Icon::Diamond, Icon::Dose, Icon::Clock, Icon::Ship, Icon::Signal,
        ];
        let out = ctx.run(Default::default(), |ctx| {
            let p = ctx.layer_painter(egui::LayerId::background());
            all.iter().for_each(|i| icon(&p, *i, pos2(40.0, 40.0), 16.0, CYAN));
        });
        assert!(out.shapes.len() >= all.len());
        assert_eq!((metres(148.4), metres(1234.0)), ("148 m".into(), "1.2 km".into()));
    }
}

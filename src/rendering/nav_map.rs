//! Graphical system and galaxy maps for the NAV panel.
//!
//! Pure layout math (testable without a window) plus egui painting. The
//! text lists and every existing action stay in `nav_ui.rs`; this module only
//! adds a picture on top of the same data.

use egui::{Align2, Color32, FontId, Painter, Pos2, Sense, Stroke, Ui, Vec2};

use crate::{
    navigation::display_order,
    simulation::environment::planet_hazards,
    universe::{galaxy::GalaxyCell, planet::Planet, star_system::{StarKind, StarSystem}},
};

const BG: Color32 = Color32::from_rgb(5, 10, 19);
const STAR: Color32 = Color32::from_rgb(255, 214, 120);
const FAINT: Color32 = Color32::from_rgb(70, 90, 120);

const CLASS_COLORS: [Color32; 8] = [
    Color32::from_rgb(120, 170, 255),
    Color32::from_rgb(110, 220, 180),
    Color32::from_rgb(150, 220, 110),
    Color32::from_rgb(230, 210, 120),
    Color32::from_rgb(240, 160, 90),
    Color32::from_rgb(230, 110, 110),
    Color32::from_rgb(200, 140, 230),
    Color32::from_rgb(200, 200, 210),
];

/// Radii of concentric orbits, square-root compressed so outer planets fit.
pub fn orbit_radii(axes: &[f64], first: f32, last: f32) -> Vec<f32> {
    let max = axes.iter().cloned().fold(0.0f64, f64::max).max(1.0);
    axes.iter()
        .map(|a| {
            let t = (a.max(0.0) / max).sqrt() as f32;
            first + (last - first) * t
        })
        .collect()
}

/// Drawn radius of a body relative to the largest, clamped to 3..=14 px.
pub fn body_radius(radius_m: f64, max_radius_m: f64) -> f32 {
    let t = (radius_m / max_radius_m.max(1.0)).sqrt().clamp(0.0, 1.0) as f32;
    (3.0 + 11.0 * t).clamp(3.0, 14.0)
}

/// Deterministic angle for body `index`, spread by the golden angle.
pub fn body_angle(index: usize) -> f32 {
    index as f32 * 2.399_963
}

/// Orthographic view of a neighbour offset turned by `yaw` (around the
/// vertical) and tilted by `pitch`, for the draggable galaxy map.
pub fn project_view(dx: i64, dy: i64, dz: i64, yaw: f64, pitch: f64) -> (f64, f64) {
    let (x, y, z) = (dx as f64, dy as f64, dz as f64);
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (x1, z1) = (x * cy + z * sy, -x * sy + z * cy);
    (x1, y * cp - z1 * sp)
}

/// Galaxy map camera: yaw, pitch and zoom, kept in egui memory so the map
/// reopens where the player left it.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct GalaxyView {
    yaw: f64,
    pitch: f64,
    zoom: f64,
}

/// Name and dot colour of a star kind.
pub fn star_style(kind: StarKind) -> (&'static str, Color32) {
    match kind {
        StarKind::RedDwarf => ("Anã vermelha", Color32::from_rgb(255, 120, 80)),
        StarKind::YellowDwarf => ("Anã amarela", STAR),
        StarKind::BlueWhite => ("Branco-azulada", Color32::from_rgb(170, 205, 255)),
    }
}

/// Multi-line card painted in the map's top-left corner.
fn corner_card(painter: &Painter, rect: egui::Rect, text: String) {
    let galley = painter.layout_no_wrap(text, FontId::monospace(10.0), Color32::from_gray(220));
    let at = rect.left_top() + Vec2::new(8.0, 8.0);
    painter.rect_filled(
        egui::Rect::from_min_size(at - Vec2::splat(4.0), galley.size() + Vec2::splat(8.0)),
        egui::Rounding::same(3.0),
        Color32::from_rgba_unmultiplied(8, 12, 20, 210),
    );
    painter.galley(at, galley, Color32::from_gray(220));
}

/// Stable color per planet class.
pub fn class_color(class_id: u8) -> Color32 {
    CLASS_COLORS[usize::from(class_id) % CLASS_COLORS.len()]
}

fn backdrop(painter: &Painter, rect: egui::Rect) {
    painter.rect_filled(rect, egui::Rounding::same(4.0), BG);
    // A fixed field of faint stars behind everything.
    for i in 0..150_u64 {
        let h = crate::core::seed::mix64(i);
        let at = rect.min + Vec2::new((h & 0xffff) as f32 / 65_535.0 * rect.width(), (h >> 16 & 0xffff) as f32 / 65_535.0 * rect.height());
        painter.circle_filled(at, if h >> 40 & 7 == 0 { 1.1 } else { 0.6 }, Color32::from_white_alpha(40 + (h >> 32 & 0x5f) as u8));
    }
    painter.rect_stroke(
        rect,
        egui::Rounding::same(4.0),
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 120, 160, 90)),
    );
}

fn nearest(bodies: &[(usize, Pos2, f32)], at: Pos2) -> Option<usize> {
    bodies
        .iter()
        .filter(|(_, pos, radius)| pos.distance(at) <= *radius + 7.0)
        .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
        .map(|(index, _, _)| *index)
}

/// "calor 3 · pressão 1", or that there is nothing to fear.
pub fn hazard_line(hazards: &[u8; 5]) -> String {
    let named: Vec<String> = hazards.iter().zip(crate::equipment::HAZARDS).filter(|(l, _)| **l > 0).map(|(l, n)| format!("{n} {l}")).collect();
    if named.is_empty() { "sem perigo ambiental".into() } else { named.join(" · ") }
}

fn planet_card(planets: &[Planet], index: usize) -> String {
    let Some(p) = planets.get(index) else {
        return String::new();
    };
    let hazards = planet_hazards(p);
    let mark = hazards.iter().copied().max().unwrap_or(0).min(5);
    let roman = ["0", "I", "II", "III", "IV", "V"][usize::from(mark)];
    let mut text = format!(
        "{} · {}\nR {:.0} km · g {:.1} m/s² · {:.2} UA",
        crate::navigation::body_label(planets, index),
        p.class().name,
        p.radius_m / 1_000.0,
        p.surface_gravity_m_s2,
        p.semi_major_axis_m / crate::universe::formation::AU,
    );
    text.push_str(&format!(
        "\n{} · Mark {roman}",
        hazard_line(&hazards)
    ));
    if crate::universe::ecology::biosphere(p.seed) {
        text.push_str("\nVida detectada");
    }
    text
}

/// Draw the active system. Returns the body the player clicked.
/// `trail`: the worlds that already answered, oldest first, and the one the
/// last echo points to.
pub fn system_map(
    ui: &mut Ui,
    planets: &[Planet],
    star: StarKind,
    selected: usize,
    current: usize,
    trail: (&[u64], Option<usize>),
) -> Option<usize> {
    let size = Vec2::new(ui.available_width().max(240.0), 320.0);
    let (response, painter) = ui.allocate_painter(size, Sense::click());
    backdrop(&painter, response.rect);
    let center = response.rect.center();
    let reach = (size.x.min(size.y) * 0.5 - 24.0).max(40.0);
    // Orbits lie flat and use the width of the panel.
    let wide = (size.x / size.y).clamp(1.0, 1.7);

    let order = display_order(planets);
    let parents: Vec<usize> = order
        .iter()
        .copied()
        .filter(|i| planets[*i].moon_of.is_none())
        .collect();
    let axes: Vec<f64> = parents
        .iter()
        .map(|i| planets[*i].semi_major_axis_m)
        .collect();
    let radii = orbit_radii(&axes, reach * 0.22, reach);
    let mut ring_of = vec![0.0_f32; planets.len()];
    for (ring, index) in parents.iter().enumerate() {
        ring_of[*index] = radii[ring];
    }
    let max_radius = planets.iter().map(|p| p.radius_m).fold(1.0_f64, f64::max);
    let orbit_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(86, 168, 214, 92));

    let star_color = star_style(star).1;
    for (r, glow) in [(30.0, 0.05), (22.0, 0.09), (16.0, 0.18), (12.0, 0.35)] {
        painter.circle_filled(center, r, star_color.gamma_multiply(glow));
    }
    painter.circle_filled(center, 9.0, star_color);
    painter.circle_filled(center, 5.5, Color32::from_rgb(255, 250, 232));

    let mut bodies: Vec<(usize, Pos2, f32)> = Vec::new();
    for index in order {
        let planet = &planets[index];
        let parent_ring = match planet.moon_of {
            Some(parent) => ring_of[parent],
            None => ring_of[index],
        };
        let (sin, cos) = body_angle(index).sin_cos();
        let mut pos = center + Vec2::new(cos * parent_ring * wide, sin * parent_ring * 0.78);
        let radius = if planet.moon_of.is_some() {
            painter.circle_stroke(pos, 11.0, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 120, 160, 40)));
            pos += Vec2::new(cos * 11.0, sin * 11.0);
            2.5
        } else {
            let mut points = Vec::with_capacity(49);
            for step in 0..=48 {
                let a = step as f32 / 48.0 * std::f32::consts::TAU;
                points.push(center + Vec2::new(a.cos() * parent_ring * wide, a.sin() * parent_ring * 0.78));
            }
            painter.add(egui::Shape::line(points, orbit_stroke));
            body_radius(planet.radius_m, max_radius)
        };
        // Lit from the star's side.
        let base = class_color(planet.class().id);
        painter.circle_filled(pos, radius, base.gamma_multiply(0.55).to_opaque());
        let lit = (center - pos).normalized() * radius * 0.28;
        painter.circle_filled(pos + lit, radius * 0.72, base);
        if crate::universe::ecology::biosphere(planet.seed) {
            painter.circle_stroke(pos, radius + 1.5, Stroke::new(1.0_f32, super::good()));
        }
        if index == current {
            painter.circle_stroke(pos, radius + 3.0, Stroke::new(1.5_f32, Color32::WHITE));
        } else if index == selected {
            painter.circle_stroke(pos, radius + 3.0, Stroke::new(1.5_f32, super::AMBER));
        }
        painter.text(
            pos + Vec2::new(0.0, -radius - 8.0),
            Align2::CENTER_CENTER,
            if planet.moon_of.is_some() { String::new() } else if index == selected || index == current { crate::navigation::body_label(planets, index) } else { format!("P{index}") },
            FontId::proportional(if index == selected { 13.0 } else { 11.0 }),
            if index == selected { Color32::WHITE } else { Color32::from_gray(190) },
        );
        bodies.push((index, pos, radius));
    }

    let place = |index: usize| bodies.iter().find(|b| b.0 == index).map(|b| b.1);
    let heard: Vec<Pos2> = trail
        .0
        .iter()
        .filter_map(|seed| planets.iter().position(|p| p.seed == *seed).and_then(place))
        .collect();
    for pair in heard.windows(2) {
        painter.line_segment([pair[0], pair[1]], Stroke::new(1.5_f32, super::AMBER));
    }
    if let (Some(from), Some(to)) = (heard.last(), trail.1.and_then(place)) {
        painter.extend(egui::Shape::dashed_line(&[*from, to], Stroke::new(1.5_f32, super::AMBER), 6.0, 5.0));
        painter.text(to + Vec2::new(0.0, 18.0), Align2::CENTER_CENTER, "eco", FontId::monospace(9.0), super::AMBER);
    }

    corner_card(&painter, response.rect, planet_card(planets, selected));
    let clicked = response
        .clicked()
        .then(|| response.interact_pointer_pos().and_then(|p| nearest(&bodies, p)))
        .flatten();
    if let Some(p) = response.hover_pos() {
        if let Some(index) = nearest(&bodies, p) {
            response.on_hover_text(planet_card(planets, index));
        }
    }
    clicked
}

fn system_card(here: GalaxyCell, cell: GalaxyCell, system: &StarSystem, speed: f64) -> String {
    let jumps = ((cell.x - here.x).pow(2) + (cell.y - here.y).pow(2) + (cell.z - here.z).pow(2)) as f64;
    let ly = jumps.sqrt() * crate::travel::LIGHT_YEARS_PER_CELL;
    let worlds = system.planets.iter().filter(|p| p.moon_of.is_none()).count();
    let moons = system.planets.len() - worlds;
    let living = system.planets.iter().filter(|p| crate::universe::ecology::biosphere(p.seed)).count();
    format!(
        "{} · {}\nSetor [{}, {}, {}]\n{} planetas · {} luas · {} com vida\n{:.0} anos-luz · {:.0} anos de viagem",
        crate::navigation::system_name(system.system_seed),
        star_style(system.star_kind).0,
        cell.x,
        cell.y,
        cell.z,
        worlds,
        moons,
        living,
        ly,
        ly / speed
    )
}

/// Draw the neighbouring star systems as points joined to the current one.
/// Returns the neighbour the player clicked.
pub fn galaxy_map(
    ui: &mut Ui,
    here: (GalaxyCell, StarKind),
    systems: &[(GalaxyCell, StarSystem)],
    recommended: Option<GalaxyCell>,
    selected: usize,
    speed: f64,
) -> Option<usize> {
    let (here, here_kind) = here;
    let neighbors: Vec<GalaxyCell> = systems.iter().map(|s| s.0).collect();
    // On short screens the list of systems below must stay clear of the hotbar.
    let size = Vec2::new(ui.available_width().max(240.0), (ui.ctx().screen_rect().height() * 0.3).clamp(180.0, 320.0));
    let (response, painter) = ui.allocate_painter(size, Sense::click_and_drag());
    let painter = painter.with_clip_rect(response.rect);
    backdrop(&painter, response.rect);
    let id = egui::Id::new("nav_galaxy_view");
    let mut view = ui
        .data_mut(|d| d.get_persisted::<GalaxyView>(id))
        .unwrap_or(GalaxyView { yaw: 0.52, pitch: 0.35, zoom: 1.0 });
    let drag = response.drag_delta();
    view.yaw += f64::from(drag.x) * 0.01;
    view.pitch = (view.pitch + f64::from(drag.y) * 0.01).clamp(-1.5, 1.5);
    if response.hovered() {
        let scroll = ui.input(|i| i.raw_scroll_delta.y);
        view.zoom = (view.zoom * (1.0 + f64::from(scroll) * 0.002)).clamp(0.4, 4.0);
    }
    ui.data_mut(|d| d.insert_persisted(id, view));
    let center = response.rect.center();
    let raw: Vec<(f64, f64)> = neighbors
        .iter()
        .map(|c| project_view(c.x - here.x, c.y - here.y, c.z - here.z, view.yaw, view.pitch))
        .collect();
    let max = raw
        .iter()
        .fold(0.0_f64, |m, (x, y)| m.max(x.abs()).max(y.abs()))
        .max(1.0);
    let scale = (size.x.min(size.y) * 0.5 - 30.0) as f64 / max * view.zoom;
    let points: Vec<Pos2> = raw
        .iter()
        .map(|(x, y)| center + Vec2::new((x * scale) as f32, (y * scale) as f32))
        .collect();

    for (index, point) in points.iter().enumerate() {
        let rec = recommended == Some(neighbors[index]);
        painter.line_segment(
            [center, *point],
            Stroke::new(if rec { 2.0_f32 } else { 1.0_f32 }, if rec { super::AMBER } else { FAINT }),
        );
    }
    painter.circle_filled(center, 6.0, star_style(here_kind).1);
    painter.circle_stroke(center, 10.0, Stroke::new(1.0_f32, super::AMBER));
    painter.text(center + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "VOCÊ", FontId::monospace(9.0), super::AMBER);
    let mut bodies: Vec<(usize, Pos2, f32)> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let (cell, system) = &systems[index];
        let rec = recommended == Some(*cell);
        let radius = if rec { 6.0 } else { 4.5 };
        painter.circle_filled(*point, radius, star_style(system.star_kind).1);
        if rec {
            painter.circle_stroke(*point, radius + 2.0, Stroke::new(1.5_f32, super::AMBER));
        }
        if index == selected {
            painter.circle_stroke(*point, radius + 4.0, Stroke::new(1.5_f32, Color32::WHITE));
        }
        painter.text(
            *point + Vec2::new(0.0, radius + 8.0),
            Align2::CENTER_CENTER,
            crate::navigation::system_name(system.system_seed),
            FontId::monospace(9.0),
            Color32::from_gray(180),
        );
        bodies.push((index, *point, radius));
    }
    if let Some((cell, system)) = systems.get(selected) {
        corner_card(&painter, response.rect, system_card(here, *cell, system, speed));
    }
    painter.text(
        response.rect.right_bottom() - Vec2::new(8.0, 8.0),
        Align2::RIGHT_BOTTOM,
        "arraste: girar · roda: zoom",
        FontId::monospace(9.0),
        Color32::from_gray(140),
    );

    let clicked = response
        .clicked()
        .then(|| response.interact_pointer_pos().and_then(|p| nearest(&bodies, p)))
        .flatten();
    if let Some(p) = response.hover_pos() {
        if let Some(index) = nearest(&bodies, p) {
            let (cell, system) = &systems[index];
            response.on_hover_text(system_card(here, *cell, system, speed));
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orbit_radii_are_monotonic_and_bounded() {
        let radii = orbit_radii(&[0.4, 1.0, 5.2, 30.0], 20.0, 200.0);
        assert_eq!(radii.len(), 4);
        for pair in radii.windows(2) {
            assert!(pair[0] <= pair[1]);
        }
        assert!(radii[0] >= 20.0 && radii[3] <= 200.0);
        assert!((radii[3] - 200.0).abs() < 1e-3);
    }

    #[test]
    fn body_radius_is_clamped() {
        assert_eq!(body_radius(0.0, 1.0), 3.0);
        assert_eq!(body_radius(1.0, 1.0), 14.0);
        assert!(body_radius(10.0, 100.0) < body_radius(100.0, 100.0));
    }

    #[test]
    fn default_view_projects_every_neighbor_to_a_distinct_point() {
        let mut seen = std::collections::HashSet::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if (dx, dy, dz) == (0, 0, 0) {
                        continue;
                    }
                    let p = project_view(dx, dy, dz, 0.52, 0.35);
                    let key = ((p.0 * 100.0).round() as i64, (p.1 * 100.0).round() as i64);
                    assert!(seen.insert(key), "colisão em {:?}", (dx, dy, dz));
                }
            }
        }
        assert_eq!(seen.len(), 26);
    }
}

//! Graphical system and galaxy maps for the NAV panel.
//!
//! Pure layout math (testable without a window) plus egui painting. The
//! text lists and every existing action stay in `nav_ui.rs`; this module only
//! adds a picture on top of the same data.

use egui::{Align2, Color32, FontId, Painter, Pos2, Sense, Stroke, Ui, Vec2};

use crate::{
    navigation::display_order,
    simulation::environment::planet_hazards,
    universe::{galaxy::GalaxyCell, planet::Planet},
};

const BG: Color32 = Color32::from_rgb(8, 12, 20);
const STAR: Color32 = Color32::from_rgb(255, 214, 120);
const AMBER: Color32 = Color32::from_rgb(255, 190, 80);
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

/// Oblique projection of a neighbour offset in cell units. Its only 3D kernel
/// is the zero vector inside the 3×3×3 neighbourhood, so no two neighbours
/// land on the same point.
pub fn project(dx: i64, dy: i64, dz: i64) -> (f64, f64) {
    let (x, y, z) = (dx as f64, dy as f64, dz as f64);
    // Cabinet projection (depth at 30°, half scale): no two neighbours coincide.
    (x + 0.433 * z, y + 0.25 * z)
}

/// Stable color per planet class.
pub fn class_color(class_id: u8) -> Color32 {
    CLASS_COLORS[usize::from(class_id) % CLASS_COLORS.len()]
}

fn backdrop(painter: &Painter, rect: egui::Rect) {
    painter.rect_filled(rect, egui::Rounding::same(4.0), BG);
    let grid = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(60, 80, 110, 26));
    let step = 24.0;
    let mut x = rect.left() + step;
    while x < rect.right() {
        painter.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], grid);
        x += step;
    }
    let mut y = rect.top() + step;
    while y < rect.bottom() {
        painter.line_segment([Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)], grid);
        y += step;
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
        "\nPerigos C/F/P/R/Co: {}/{}/{}/{}/{} · Mark {}",
        hazards[0], hazards[1], hazards[2], hazards[3], hazards[4], roman
    ));
    if crate::universe::ecology::biosphere(p.seed) {
        text.push_str("\nVida detectada");
    }
    text
}

/// Draw the active system. Returns the body the player clicked.
pub fn system_map(ui: &mut Ui, planets: &[Planet], selected: usize, current: usize) -> Option<usize> {
    let size = Vec2::new(ui.available_width().max(240.0), 200.0);
    let (response, painter) = ui.allocate_painter(size, Sense::click());
    backdrop(&painter, response.rect);
    let center = response.rect.center();
    let reach = (size.x.min(size.y) * 0.5 - 24.0).max(40.0);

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
    let orbit_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(90, 120, 160, 60));

    painter.circle_filled(center, 6.0, STAR);
    painter.circle_stroke(
        center,
        11.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 214, 120, 70)),
    );

    let mut bodies: Vec<(usize, Pos2, f32)> = Vec::new();
    for index in order {
        let planet = &planets[index];
        let parent_ring = match planet.moon_of {
            Some(parent) => ring_of[parent],
            None => ring_of[index],
        };
        let (sin, cos) = body_angle(index).sin_cos();
        let mut pos = center + Vec2::new(cos * parent_ring, sin * parent_ring * 0.62);
        let radius = if planet.moon_of.is_some() {
            pos += Vec2::new(cos * 9.0, sin * 9.0);
            2.5
        } else {
            let mut points = Vec::with_capacity(49);
            for step in 0..=48 {
                let a = step as f32 / 48.0 * std::f32::consts::TAU;
                points.push(center + Vec2::new(a.cos() * parent_ring, a.sin() * parent_ring * 0.62));
            }
            painter.add(egui::Shape::line(points, orbit_stroke));
            body_radius(planet.radius_m, max_radius)
        };
        painter.circle_filled(pos, radius, class_color(planet.class().id));
        if index == current {
            painter.circle_stroke(pos, radius + 3.0, Stroke::new(1.5_f32, Color32::WHITE));
        } else if index == selected {
            painter.circle_stroke(pos, radius + 3.0, Stroke::new(1.5_f32, AMBER));
        }
        painter.text(
            pos + Vec2::new(0.0, -radius - 8.0),
            Align2::CENTER_CENTER,
            if planet.moon_of.is_some() { "↳".to_string() } else { format!("{}", index + 1) },
            FontId::monospace(9.0),
            Color32::from_gray(190),
        );
        bodies.push((index, pos, radius));
    }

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

/// Draw the neighbouring star systems as points joined to the current one.
/// Returns the neighbour the player clicked.
pub fn galaxy_map(
    ui: &mut Ui,
    here: GalaxyCell,
    neighbors: &[GalaxyCell],
    recommended: Option<GalaxyCell>,
    selected: usize,
) -> Option<usize> {
    let size = Vec2::new(ui.available_width().max(240.0), 260.0);
    let (response, painter) = ui.allocate_painter(size, Sense::click());
    backdrop(&painter, response.rect);
    let center = response.rect.center();
    let raw: Vec<(f64, f64)> = neighbors
        .iter()
        .map(|c| project(c.x - here.x, c.y - here.y, c.z - here.z))
        .collect();
    let max = raw
        .iter()
        .fold(0.0_f64, |m, (x, y)| m.max(x.abs()).max(y.abs()))
        .max(1.0);
    let scale = (size.x.min(size.y) * 0.5 - 30.0) as f64 / max;
    let points: Vec<Pos2> = raw
        .iter()
        .map(|(x, y)| center + Vec2::new((x * scale) as f32, (y * scale) as f32))
        .collect();

    for (index, point) in points.iter().enumerate() {
        let rec = recommended == Some(neighbors[index]);
        painter.line_segment(
            [center, *point],
            Stroke::new(if rec { 2.0_f32 } else { 1.0_f32 }, if rec { AMBER } else { FAINT }),
        );
    }
    painter.circle_filled(center, 5.0, STAR);
    painter.circle_stroke(center, 9.0, Stroke::new(1.0_f32, AMBER));
    let mut bodies: Vec<(usize, Pos2, f32)> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let rec = recommended == Some(neighbors[index]);
        let radius = if rec { 5.0 } else { 3.5 };
        painter.circle_filled(*point, radius, if rec { AMBER } else { Color32::from_rgb(170, 200, 240) });
        if index == selected {
            painter.circle_stroke(*point, 8.0, Stroke::new(1.5_f32, Color32::WHITE));
        }
        bodies.push((index, *point, radius));
    }

    let clicked = response
        .clicked()
        .then(|| response.interact_pointer_pos().and_then(|p| nearest(&bodies, p)))
        .flatten();
    if let Some(p) = response.hover_pos() {
        if let Some(index) = nearest(&bodies, p) {
            let cell = neighbors[index];
            let jumps = ((cell.x - here.x).pow(2) + (cell.y - here.y).pow(2) + (cell.z - here.z).pow(2)) as f64;
            let ly = jumps.sqrt() * crate::travel::LIGHT_YEARS_PER_CELL;
            response.on_hover_text(format!(
                "Setor [{}, {}, {}]\n{:.0} anos-luz · {:.0} anos de viagem",
                cell.x,
                cell.y,
                cell.z,
                ly,
                ly / crate::travel::CRUISE_SPEED_C
            ));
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
    fn every_neighbor_projects_to_a_distinct_point() {
        let mut seen = std::collections::HashSet::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if (dx, dy, dz) == (0, 0, 0) {
                        continue;
                    }
                    let p = project(dx, dy, dz);
                    let key = ((p.0 * 100.0).round() as i64, (p.1 * 100.0).round() as i64);
                    assert!(seen.insert(key), "colisão em {:?}", (dx, dy, dz));
                }
            }
        }
        assert_eq!(seen.len(), 26);
    }
}

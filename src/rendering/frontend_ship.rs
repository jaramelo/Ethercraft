//! Front-end rendering of the SAME 3D hull mesh used by the orbital scene.
//! Cache the projection and depth ordering once; menus never generate terrain.
use glam::Vec3;
use std::sync::OnceLock;

type Triangle = [(Vec3, egui::Color32); 3];

/// Hull triangles centred on the ship, its bounding radius and its long
/// (spine) axis. Built once.
fn hull() -> &'static (Vec<Triangle>, f32, Vec3) {
    static HULL: OnceLock<(Vec<Triangle>, f32, Vec3)> = OnceLock::new();
    HULL.get_or_init(|| {
        let mut hull = super::scene::Mesh::default();
        super::ship_art::orbital_model(&mut hull, crate::voxel::ship_grid::HULL_HALF_CELLS, &|p| p);
        let points = || hull.vertices.iter().map(|v| Vec3::from_array(v.position));
        let (lo, hi) = points().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        let mid = (lo + hi) * 0.5;
        let radius = points().map(|p| p.distance(mid)).fold(0.0, f32::max).max(1e-3);
        let triangles = hull
            .indices
            .chunks_exact(3)
            .map(|i| {
                std::array::from_fn(|k| {
                    let v = hull.vertices[i[k] as usize];
                    let c = v.color.map(|c| (c * 255.0) as u8);
                    (Vec3::from_array(v.position) - mid, egui::Color32::from_rgb(c[0], c[1], c[2]))
                })
            })
            .collect();
        let extent = hi - lo;
        let spine = if extent.x >= extent.y.max(extent.z) {
            Vec3::X
        } else if extent.z >= extent.y {
            Vec3::Z
        } else {
            Vec3::Y
        };
        (triangles, radius, spine)
    })
}

/// Painter's-order projection of the hull seen from `view` (unit vector from
/// the ship toward the camera) with `up` on screen, in hull units.
fn project_view(view: Vec3, up: Vec3) -> egui::Mesh {
    let right = up.cross(view).normalize();
    let up = view.cross(right).normalize();
    let mut order: Vec<_> = hull()
        .0
        .iter()
        .map(|t| (t.iter().map(|(p, _)| p.dot(view)).sum::<f32>(), t))
        .collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut result = egui::Mesh::default();
    for (_, triangle) in order {
        let first = result.vertices.len() as u32;
        for (p, color) in triangle {
            result.vertices.push(egui::epaint::Vertex {
                pos: egui::pos2(p.dot(right), -p.dot(up)),
                uv: egui::epaint::WHITE_UV,
                color: *color,
            });
        }
        result.indices.extend([first, first + 1, first + 2]);
    }
    result
}

fn project() -> egui::Mesh {
    let mut result = project_view(Vec3::new(0.85, 0.42, 0.48).normalize(), Vec3::Y);
    let mut bounds = egui::Rect::NOTHING;
    for v in &result.vertices {
        bounds.extend_with(v.pos);
    }
    let center = bounds.center();
    let width = bounds.width().max(1.0);
    for v in &mut result.vertices {
        v.pos = egui::Pos2::ZERO + (v.pos - center) / width;
    }
    result
}

pub fn paint(painter: &egui::Painter, center: egui::Pos2, width: f32, silhouette: bool) {
    static MODEL: OnceLock<egui::Mesh> = OnceLock::new();
    let mut model = MODEL.get_or_init(project).clone();
    for v in &mut model.vertices {
        v.pos = center + v.pos.to_vec2() * width;
        if silhouette {
            let brightness = f32::from(v.color.r()) / 255.0;
            v.color = egui::Color32::from_rgb(
                (36.0 + brightness * 90.0) as u8,
                (50.0 + brightness * 110.0) as u8,
                (65.0 + brightness * 115.0) as u8,
            );
        }
    }
    painter.add(egui::Shape::mesh(model));
}

/// Title-screen orbit: the ship stands upright (spine vertical, engines
/// down) and the camera circles that spine at `yaw` radians. The ship is a
/// backlit silhouette against the bright world behind it, with `rim` light
/// leaking onto its lit faces. `length` is the on-screen spine length.
pub fn paint_orbit(painter: &egui::Painter, center: egui::Pos2, length: f32, yaw: f32, rim: egui::Color32) {
    let (_, radius, spine) = *hull();
    let side = spine.any_orthonormal_vector();
    let other = spine.cross(side);
    let view = (side * yaw.cos() + other * yaw.sin() + spine * 0.12).normalize();
    let mut model = project_view(view, spine);
    let scale = length * 0.5 / radius;
    for v in &mut model.vertices {
        v.pos = center + v.pos.to_vec2() * scale;
        let lum = f32::from(v.color.r().max(v.color.g()).max(v.color.b())) / 255.0;
        let k = lum * lum * 0.22;
        v.color = egui::Color32::from_rgb(
            (6.0 + f32::from(rim.r()) * k) as u8,
            (5.0 + f32::from(rim.g()) * k) as u8,
            (5.0 + f32::from(rim.b()) * k) as u8,
        );
    }
    painter.add(egui::Shape::mesh(model));
}

#[cfg(test)]
mod tests {
    #[test]
    fn title_model_has_real_tanks_and_truss_geometry() {
        let mesh = super::project();
        assert!(mesh.indices.len() > 10_000);
        assert!(mesh
            .vertices
            .iter()
            .all(|v| v.pos.x.is_finite() && v.pos.y.is_finite()));
        let min = mesh
            .vertices
            .iter()
            .map(|v| v.pos.x)
            .fold(f32::INFINITY, f32::min);
        let max = mesh
            .vertices
            .iter()
            .map(|v| v.pos.x)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((max - min - 1.0).abs() < 0.0001);
    }

    #[test]
    fn orbit_keeps_the_ship_inside_its_bounding_circle() {
        let r = super::hull().1;
        for step in 0..12 {
            let yaw = step as f32 * std::f32::consts::TAU / 12.0;
            let view = glam::Vec3::new(yaw.cos(), 0.4, yaw.sin()).normalize();
            let mesh = super::project_view(view, glam::Vec3::Y);
            assert!(mesh.vertices.iter().all(|v| v.pos.to_vec2().length() <= r * 1.001));
        }
    }
}

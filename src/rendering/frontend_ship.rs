//! Front-end rendering of the SAME 3D hull mesh used by the orbital scene.
//! Cache the projection and depth ordering once; menus never generate terrain.
use glam::Vec3;
use std::sync::OnceLock;

fn project() -> egui::Mesh {
    let mut hull = super::scene::Mesh::default();
    super::ship_art::orbital_model(&mut hull, crate::voxel::ship_grid::HULL_HALF_CELLS, &|p| p);
    let view = Vec3::new(0.85, 0.42, 0.48).normalize();
    let right = Vec3::Y.cross(view).normalize();
    let up = view.cross(right).normalize();
    let mut triangles: Vec<_> = hull
        .indices
        .chunks_exact(3)
        .map(|indices| {
            let points = [
                hull.vertices[indices[0] as usize],
                hull.vertices[indices[1] as usize],
                hull.vertices[indices[2] as usize],
            ];
            let depth = points
                .iter()
                .map(|v| Vec3::from_array(v.position).dot(view))
                .sum::<f32>()
                / 3.0;
            (depth, points)
        })
        .collect();
    triangles.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut result = egui::Mesh::default();
    let mut bounds = egui::Rect::NOTHING;
    for (_, vertices) in triangles {
        let first = result.vertices.len() as u32;
        for v in vertices {
            let p = Vec3::from_array(v.position);
            let position = egui::pos2(p.dot(right), -p.dot(up));
            bounds.extend_with(position);
            result.vertices.push(egui::epaint::Vertex {
                pos: position,
                uv: egui::epaint::WHITE_UV,
                color: egui::Color32::from_rgb(
                    (v.color[0] * 255.0) as u8,
                    (v.color[1] * 255.0) as u8,
                    (v.color[2] * 255.0) as u8,
                ),
            });
        }
        result.indices.extend([first, first + 1, first + 2]);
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
}

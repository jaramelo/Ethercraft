//! Small stills of the catalogued creatures, drawn once on the processor from
//! the same model the world uses.
use super::scene::Mesh;
use egui::{Color32, ColorImage};

pub(super) const WIDTH: usize = 150;
pub(super) const HEIGHT: usize = 120;
/// Looks per side of a pixel.
const FINE: usize = 2;
const BACKDROP: Color32 = Color32::from_rgb(12, 24, 34);

/// The mesh from the front, nearest surface on top, filling the picture.
fn draw(mesh: &Mesh) -> ColorImage {
    let (w, h) = (WIDTH * FINE, HEIGHT * FINE);
    let mut low = [f32::MAX; 2];
    let mut high = [f32::MIN; 2];
    for v in &mesh.vertices {
        for k in 0..2 {
            low[k] = low[k].min(v.position[k]);
            high[k] = high[k].max(v.position[k]);
        }
    }
    let scale = (w as f32 / (high[0] - low[0]).max(1e-3)).min(h as f32 / (high[1] - low[1]).max(1e-3)) * 0.9;
    let middle = [0, 1].map(|k| (low[k] + high[k]) * 0.5);
    let mut depth = vec![f32::MIN; w * h];
    let mut ink = vec![[f32::NAN; 3]; w * h];
    for t in mesh.indices.chunks_exact(3) {
        let p = [0, 1, 2].map(|k| {
            let v = mesh.vertices[t[k] as usize].position;
            [w as f32 * 0.5 + (v[0] - middle[0]) * scale, h as f32 * 0.5 - (v[1] - middle[1]) * scale, v[2]]
        });
        let edge = |a: [f32; 3], b: [f32; 3], x: f32, y: f32| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
        let area = edge(p[0], p[1], p[2][0], p[2][1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let span = |k: usize, most: usize| {
            let (a, b) = (p[0][k].min(p[1][k]).min(p[2][k]), p[0][k].max(p[1][k]).max(p[2][k]));
            (a.floor().max(0.0) as usize, (b.ceil().max(0.0) as usize).min(most))
        };
        let color = mesh.vertices[t[0] as usize].color;
        let ((x0, x1), (y0, y1)) = (span(0, w), span(1, h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let k = [edge(p[1], p[2], px, py) / area, edge(p[2], p[0], px, py) / area, edge(p[0], p[1], px, py) / area];
                if k.iter().any(|k| *k < 0.0) {
                    continue;
                }
                let z = k[0] * p[0][2] + k[1] * p[1][2] + k[2] * p[2][2];
                if z > depth[y * w + x] {
                    depth[y * w + x] = z;
                    ink[y * w + x] = color;
                }
            }
        }
    }
    let back = egui::Rgba::from(BACKDROP);
    let pixels = (0..WIDTH * HEIGHT)
        .map(|i| {
            let (x, y) = (i % WIDTH * FINE, i / WIDTH * FINE);
            let mut sum = egui::Rgba::BLACK;
            for k in 0..FINE * FINE {
                let c = ink[(y + k / FINE) * w + x + k % FINE];
                sum = sum + if c[0].is_nan() { back } else { egui::Rgba::from_rgb(c[0].min(1.0), c[1].min(1.0), c[2].min(1.0)) };
            }
            Color32::from(sum * (1.0 / (FINE * FINE) as f32)).to_opaque()
        })
        .collect();
    ColorImage { size: [WIDTH, HEIGHT], pixels }
}

/// Shows the still of a kind, drawn the first time it is asked for. The world
/// trees are made of the planet's own blocks and have none.
pub(super) fn show(ui: &mut egui::Ui, id: crate::universe::exobio::Id) {
    let key = egui::Id::new(("creature portrait", id));
    let texture = ui.data(|d| d.get_temp::<Option<egui::TextureHandle>>(key)).unwrap_or_else(|| {
        let mesh = super::exo_models::portrait(id);
        let made = (!mesh.vertices.is_empty())
            .then(|| ui.ctx().load_texture(format!("creature {id}"), draw(&mesh), egui::TextureOptions::LINEAR));
        ui.data_mut(|d| d.insert_temp(key, made.clone()));
        made
    });
    if let Some(texture) = texture {
        ui.add(egui::Image::new(&texture).rounding(4.0));
    } else {
        ui.small("sem retrato");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every kind fills a fair part of its picture, touches no edge, and the
    /// whole catalogue does not come out as the same blob.
    #[test]
    fn every_kind_has_a_picture_of_its_own() {
        let mut looks = std::collections::HashSet::new();
        let mut trees = 0;
        for id in 0..crate::universe::exobio::COUNT as u16 {
            let mesh = super::super::exo_models::portrait(id);
            if mesh.vertices.is_empty() {
                trees += 1;
                continue;
            }
            let image = draw(&mesh);
            let drawn = |i: usize| image.pixels[i] != BACKDROP;
            let filled = (0..WIDTH * HEIGHT).filter(|i| drawn(*i)).count();
            assert!(filled > WIDTH * HEIGHT / 40, "{id}: {filled}");
            assert!((0..WIDTH).all(|x| !drawn(x) && !drawn((HEIGHT - 1) * WIDTH + x)), "{id} is cut");
            looks.insert(image.pixels);
        }
        assert_eq!(trees, 8, "only the world trees have no body");
        assert!(looks.len() * 10 > crate::universe::exobio::COUNT * 9, "{}", looks.len());
    }

    /// `cargo test portrait_sheet -- --ignored`: one in twelve on a page.
    #[test]
    #[ignore]
    fn portrait_sheet() {
        const COLUMNS: usize = 9;
        let rows = (crate::universe::exobio::COUNT / 12).div_ceil(COLUMNS);
        let wide = COLUMNS * WIDTH;
        let mut page = vec![0_u8; wide * rows * HEIGHT * 3];
        for k in 0..crate::universe::exobio::COUNT / 12 {
            let still = draw(&super::super::exo_models::portrait((k * 12) as u16));
            for (i, p) in still.pixels.iter().enumerate() {
                let at = (k / COLUMNS * HEIGHT + i / WIDTH) * wide + k % COLUMNS * WIDTH + i % WIDTH;
                page[at * 3..at * 3 + 3].copy_from_slice(&[p.r(), p.g(), p.b()]);
            }
        }
        let mut file = format!("P6 {wide} {} 255\n", rows * HEIGHT).into_bytes();
        file.extend(page);
        std::fs::write(std::env::temp_dir().join("portrait_sheet.ppm"), file).unwrap();
    }
}

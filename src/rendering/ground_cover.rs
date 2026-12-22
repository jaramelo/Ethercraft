//! Original pixel art and crossed, alpha-tested planes for ground vegetation.
use crate::{universe::props::Prop, voxel::vertex::TexturedMesh};
use glam::{DVec3, Vec3};
pub const FIRST_LAYER: u32 = super::blocks_pixel::LAST_LAYER + 1;
/// Hand-drawn legacy variants (props keep using 0..VARIANTS).
pub const VARIANTS: u32 = 23;
pub use crate::universe::props::{FUNGUS_CUTOUT, LITTER_CUTOUT, PETAL_CUTOUT, WILDFLOWER_CUTOUT};
/// First generated decor layer: the v10 catalog packs four sprites per layer.
pub const DECOR_FIRST: u32 = FIRST_LAYER + VARIANTS;
/// First cutout index of the generated decor catalog.
pub const DECOR_BASE: u16 = crate::universe::decor::CUTOUT_BASE;
/// One past the highest valid cutout index.
pub const CUTOUT_COUNT: u16 = DECOR_BASE + crate::universe::decor::COUNT as u16;
pub const LAST_LAYER: u32 = DECOR_FIRST + crate::universe::decor::LAYERS as u32 - 1;

pub fn art(layer: u32) -> Option<Vec<u8>> {
    if (DECOR_FIRST..=LAST_LAYER).contains(&layer) {
        return Some(crate::universe::decor::layer(
            (layer - DECOR_FIRST) as usize,
            super::blocks_textures::TEX_SIZE,
        ));
    }
    if !(FIRST_LAYER..DECOR_FIRST).contains(&layer) {
        return None;
    }
    let kind = layer - FIRST_LAYER;
    let color: [[u8; 3]; 6] = [
        [67, 139, 42],
        [169, 151, 67],
        [119, 151, 88],
        [47, 121, 48],
        [99, 139, 57],
        [70, 137, 48],
    ];
    let mut small = [[0u8; 4]; 16 * 16];
    let mut paint = |x: i32, y: i32, rgb: [u8; 3]| {
        if (0..16).contains(&x) && (0..16).contains(&y) {
            small[y as usize * 16 + x as usize] = [rgb[0], rgb[1], rgb[2], 255];
        }
    };
    if kind == u32::from(PETAL_CUTOUT) {
        // Fallen sakura/blossom petals scattered across a horizontal ground patch.
        for (cx, cy, rgb, accent) in [
            (2_i32, 3_i32, [238, 162, 188], [250, 212, 226]),
            (6, 2, [224, 134, 168], [244, 186, 206]),
            (11, 3, [246, 232, 224], [236, 170, 194]),
            (14, 6, [234, 152, 182], [248, 206, 220]),
            (4, 7, [246, 228, 220], [230, 148, 178]),
            (9, 8, [238, 158, 186], [252, 218, 230]),
            (13, 11, [220, 128, 162], [242, 182, 204]),
            (3, 12, [236, 156, 184], [248, 208, 222]),
            (7, 13, [246, 234, 226], [234, 164, 190]),
            (11, 14, [232, 146, 176], [248, 202, 218]),
        ] {
            paint(cx, cy, accent);
            paint(cx + 1, cy, rgb);
            paint(cx, cy + 1, rgb);
            if (cx + cy) % 2 == 0 {
                paint(cx - 1, cy + 1, accent);
            }
        }
        return Some(upscale(&small));
    }
    if kind == u32::from(WILDFLOWER_CUTOUT) {
        for (sx, top, petal, center) in [
            (2_i32, 7_i32, [246, 204, 74], [212, 132, 36]),
            (6, 10, [246, 242, 224], [242, 196, 68]),
            (10, 6, [244, 194, 66], [206, 122, 34]),
            (13, 9, [246, 240, 222], [240, 190, 64]),
        ] {
            for y in 0..top {
                let bend = if y > top / 2 { (sx % 2) * 2 - 1 } else { 0 };
                paint(sx + bend, y, [76, 136, 52]);
                if y == 2 {
                    paint(sx - 1, y, [62, 118, 44]);
                }
            }
            let bx = sx + ((sx % 2) * 2 - 1);
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                paint(bx + dx, top + dy, petal);
            }
            paint(bx, top, center);
        }
        return Some(upscale(&small));
    }
    if kind == 20 {
        for x in 5..11 {
            for y in 4..10 {
                paint(x, y, if x < 8 { [200, 66, 42] } else { [236, 115, 51] });
            }
        }
        paint(8, 10, [96, 70, 37]);
        paint(9, 11, [78, 137, 52]);
        return Some(upscale(&small));
    }
    if kind >= 8 {
        let form = (kind - 8) / 4;
        let stage = ((kind - 8) % 4) as i32;
        let top = 4 + stage * 3;
        // Original 16-cell art, expanded to 64². Distinct silhouettes:
        // grain ears, a spreading berry bush, and a woody fruit tree.
        let green = [75, 133, 54];
        if form == 0 {
            for x in [3, 7, 11] {
                for y in 0..top {
                    paint(x, y, green);
                    if y % 3 == 1 {
                        paint(x + 1, y, green);
                    }
                }
                if stage >= 2 {
                    for y in top - 3..=top {
                        paint(x, y, if stage == 3 { [208, 171, 72] } else { green });
                        paint(x + 1, y, [170, 154, 67]);
                    }
                }
            }
        } else {
            let trunk = if form == 2 { top / 2 } else { 2 };
            for y in 0..top {
                paint(7, y, [111, 77, 46]);
                paint(8, y, [91, 63, 38]);
            }
            for y in trunk..=top {
                let w = if form == 2 {
                    5 - (y - top + 2).abs().min(3)
                } else {
                    5 - (y - top / 2).abs() / 2
                };
                for x in 7 - w..=8 + w {
                    paint(x, y, green);
                }
            }
            if stage == 3 {
                for (x, y) in [(4, top - 2), (9, top), (11, top - 3), (6, top - 4)] {
                    paint(x, y, [195, 65, 49]);
                    paint(x + 1, y, [227, 111, 60]);
                }
            }
        }
        return Some(upscale(&small));
    }
    // Bioluminescent cluster: three caps of different sizes on pale stalks.
    if kind == u32::from(FUNGUS_CUTOUT) {
        for (cx, stalk, cap) in [(3_i32, 4_i32, 2_i32), (8, 7, 3), (12, 3, 2)] {
            for y in 0..stalk {
                paint(cx, y, [196, 206, 188]);
                paint(cx + 1, y, [152, 166, 150]);
            }
            for dx in -cap..=cap + 1 {
                for dy in 0..2 {
                    let lip = dy == 1 && (dx == -cap || dx == cap + 1);
                    paint(
                        cx + dx,
                        stalk + dy,
                        if lip {
                            [120, 214, 198]
                        } else {
                            [168, 255, 231]
                        },
                    );
                }
            }
            // Glowing spots on the cap.
            paint(cx, stalk + 1, [226, 255, 246]);
        }
        return Some(upscale(&small));
    }
    // Litter: pebbles and a fallen twig, flat against the ground.
    if kind == u32::from(LITTER_CUTOUT) {
        for (cx, cy, r, rgb) in [
            (4_i32, 1_i32, 2_i32, [116, 112, 104]),
            (10, 2, 2, [92, 88, 82]),
            (13, 0, 1, [134, 128, 118]),
        ] {
            for dx in -r..=r {
                for dy in 0..=r {
                    if dx * dx + dy * dy <= r * r + 1 {
                        paint(cx + dx, cy + dy, rgb);
                    }
                }
            }
        }
        for x in 2..12 {
            paint(x, 0, [84, 64, 42]);
        }
        return Some(upscale(&small));
    }
    for blade in 0..7_i32 {
        let base = 2 + blade * 2;
        let tall = if kind == 4 {
            11 + blade % 4
        } else {
            5 + (blade * 7 + kind as i32 * 3) % 11
        };
        let bend = (blade * 5 % 7 - 3) as f32;
        for y in 0..tall {
            let t = y as f32 / tall as f32;
            let x = base + (bend * t * t).round() as i32;
            let shade = 0.70 + 0.30 * t + 0.1 * (blade % 2) as f32;
            let rgb = color[kind as usize].map(|c| (f32::from(c) * shade).min(255.0) as u8);
            paint(x, y, rgb);
            if y < 3 {
                paint(x - 1, y, rgb);
            }
            if kind == 3 && y > 2 && y % 2 == 0 {
                let reach = ((1.0 - t) * 5.0) as i32;
                for dx in -reach..=reach {
                    paint(x + dx, y - (dx.abs() / 2), rgb);
                }
            }
            if kind == 4 && y > tall - 4 {
                paint(x + 1, y, [116, 80, 39]);
                paint(x, y, [132, 96, 48]);
            }
        }
    }
    if kind == 5 {
        for (x, y, petal) in [
            (3, 8, [234, 158, 186]),
            (7, 11, [242, 184, 206]),
            (11, 7, [224, 142, 176]),
            (13, 10, [240, 174, 198]),
        ] {
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                paint(x + dx, y + dy, petal);
            }
            paint(x, y, [248, 219, 87]);
        }
    }
    Some(upscale(&small))
}

/// Nearest-neighbour blow-up of the 16x16 art to the atlas tile size.
fn upscale(small: &[[u8; 4]; 16 * 16]) -> Vec<u8> {
    let size = super::blocks_textures::TEX_SIZE as usize;
    let mut pixels = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            pixels[(y * size + x) * 4..(y * size + x) * 4 + 4]
                .copy_from_slice(&small[(y * 16 / size) * 16 + x * 16 / size]);
        }
    }
    pixels
}

pub fn mesh(
    props: &[Prop],
    harvested: &std::collections::HashSet<u64>,
    sprouts: &std::collections::HashSet<u64>,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) -> TexturedMesh {
    let mut mesh = TexturedMesh::default();
    let local = |p: DVec3| {
        Vec3::new(
            p.dot(basis.0) as f32,
            p.dot(basis.1) as f32,
            p.dot(basis.2) as f32,
        )
        .to_array()
    };
    for p in props
        .iter()
        .filter(|p| p.cutout < CUTOUT_COUNT && !harvested.contains(&p.id))
    {
        let up = p.position.normalize();
        let east = up
            .cross(if up.z.abs() > 0.95 {
                DVec3::X
            } else {
                DVec3::Z
            })
            .normalize();
        let north = up.cross(east);
        let young = if sprouts.contains(&p.id) { 0.35 } else { 1.0 };
        let h = f64::from(p.params.height * p.scale) * young;
        let w = f64::from(p.params.width * p.scale) * 0.5 * young.max(0.6);
        if (18..=19).contains(&p.cutout) {
            // Orchard trees are real volumetric block crowns, not billboards.
            let center = p.position - origin;
            let mut block = |at: DVec3, size: DVec3, texture: u32| {
                let point = |q: DVec3| center + east * q.x + up * q.y + north * q.z;
                for axis in 0..3 {
                    for sign in [-1.0, 1.0] {
                        let u = (axis + 1) % 3;
                        let v = (axis + 2) % 3;
                        let corners =
                            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, b)| {
                                let mut q = at;
                                q[axis] += sign * size[axis] * 0.5;
                                q[u] += a * size[u];
                                q[v] += b * size[v];
                                local(point(q))
                            });
                        let normal = [east, up, north][axis] * sign;
                        mesh.face(corners, local(normal), 1.0, 1.0, texture, [1.0; 4]);
                    }
                }
            };
            let first = super::blocks_textures::PLANT_FIRST_LAYER;
            block(
                DVec3::new(0.0, h * 0.38, 0.0),
                DVec3::new(0.3, h * 0.76, 0.3),
                first,
            );
            for (x, y, z) in [(0.0, 0.78, 0.0), (-0.5, 0.62, 0.0), (0.5, 0.65, 0.25)] {
                block(
                    DVec3::new(x * w, h * y, z * w),
                    DVec3::new(w * 1.4, h * 0.35, w * 1.4),
                    first + 8,
                );
            }
            if p.cutout == 19 {
                for (x, y, z) in [
                    (-0.7, 0.62, -0.5),
                    (0.6, 0.65, -0.5),
                    (0.0, 0.8, 0.7),
                    (0.7, 0.6, 0.5),
                ] {
                    block(
                        DVec3::new(x * w, h * y, z * w),
                        DVec3::splat(0.38),
                        FIRST_LAYER + 20,
                    );
                }
            }
            continue;
        }
        if p.cutout == u16::from(PETAL_CUTOUT) {
            let angle = f64::from(p.yaw);
            let side = east * angle.cos() + north * angle.sin();
            let ortho = up.cross(side);
            let center = p.position - origin + up * 0.032;
            mesh.face(
                [
                    local(center - side * w - ortho * w),
                    local(center + side * w - ortho * w),
                    local(center + side * w + ortho * w),
                    local(center - side * w + ortho * w),
                ],
                local(up),
                1.0,
                1.0,
                FIRST_LAYER + u32::from(p.cutout),
                [1.0 + p.emissive; 4],
            );
            continue;
        }
        // Generated decor is packed four per layer: sample its quadrant.
        let (tex, sub_uv) = if p.cutout < VARIANTS as u16 {
            (FIRST_LAYER + u32::from(p.cutout), None)
        } else if p.cutout >= DECOR_BASE {
            let (packed, u0, v0) = crate::universe::decor::packed(usize::from(p.cutout - DECOR_BASE));
            (DECOR_FIRST + packed as u32, Some((u0, v0)))
        } else {
            // Reserved gap between the hand-drawn set and the catalog.
            continue;
        };
        let genes = p.species.map(|s| s.genes);
        // The leaf colour of a species rides above the layer index.
        let tex = tex | genes.map_or(0, |g| u32::from(g.tint) << 16);
        let planes = genes.map_or(2, |g| g.planes);
        for plane in 0..planes {
            let angle = f64::from(p.yaw) + std::f64::consts::PI * f64::from(plane) / f64::from(planes);
            let side = east * angle.cos() + north * angle.sin();
            let center = p.position - origin;
            let tip = up * h + side.cross(up) * (h * genes.map_or(0.0, |g| f64::from(g.arch)));
            mesh.face(
                [
                    local(center - side * w),
                    local(center + side * w),
                    local(center + side * w + tip),
                    local(center - side * w + tip),
                ],
                local(side.cross(up)),
                1.0,
                1.0,
                tex,
                // The shader reads anything above 1 as self-emission, so the
                // emissive factor of a bioluminescent variant rides here.
                [1.0 + p.emissive; 4],
            );
            let first = mesh.vertices.len() - 4;
            // Only the tips move: the shader reads the bend from how much
            // longer than 1 the normal is.
            let bend = 1.0 + genes.map_or(0.8, |g| g.supple);
            for v in &mut mesh.vertices[first + 2..] {
                v.normal = v.normal.map(|n| n * bend);
            }
            if let Some((u0, v0)) = sub_uv {
                for (k, (du, dv)) in [(0.0_f32, 0.0_f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                    .into_iter()
                    .enumerate()
                {
                    mesh.vertices[first + k].uv = [u0 + du * 0.5, v0 + dv * 0.5];
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ground_cover_art_is_original_deterministic_and_cut_out() {
        for layer in FIRST_LAYER..=LAST_LAYER {
            let pixels = art(layer).unwrap();
            assert_eq!(Some(pixels.clone()), art(layer));
            let opaque = pixels.chunks_exact(4).filter(|p| p[3] == 255).count();
            // Generated layers pack four sprites, so they are naturally denser.
            let bound = if layer >= DECOR_FIRST {
                pixels.len() / 2
            } else {
                pixels.len() / 8
            };
            assert!(opaque > 200 && opaque < bound, "layer {layer}: {opaque}");
            assert!(pixels.chunks_exact(4).all(|p| p[3] == 0 || p[3] == 255));
        }
    }
}

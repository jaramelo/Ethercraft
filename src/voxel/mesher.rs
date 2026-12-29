use super::{
    block::Voxel,
    chunk::{ChunkData, CHUNK_SIZE},
};

/// An axis-aligned rectangle in voxel-grid coordinates. Vertices have to be wound
/// according to `normal` when uploaded to a renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quad {
    pub origin: [u8; 3],
    pub normal: [i8; 3],
    pub width: u8,
    pub height: u8,
    pub material: Voxel,
    /// Light of the cell in front of the face, as `light::LightField::packed` gives it.
    pub light: u16,
}

/// Greedy mesh of opaque blocks. `outside` samples neighboring chunks in local
/// coordinates (-1 or CHUNK_SIZE on the relevant axis), avoiding seam faces.
/// A missing neighbor can be treated as air, but must be remeshed when loaded.
pub fn greedy_mesh(chunk: &ChunkData, outside: impl Fn(i32, i32, i32) -> Voxel) -> Vec<Quad> {
    greedy_mesh_lit(chunk, outside, |_, _, _| super::light::FULL_SKY)
}

/// Opaque mesh that keeps faces of different brightness in separate quads.
pub fn greedy_mesh_lit(
    chunk: &ChunkData,
    outside: impl Fn(i32, i32, i32) -> Voxel,
    light: impl Fn(i32, i32, i32) -> u16,
) -> Vec<Quad> {
    greedy(
        chunk,
        outside,
        // Adjacent panes of glass merge into one window: no inner faces.
        |b, n| {
            b.is_cube()
                && (!n.is_cube() || n.is_see_through())
                && !(b.id == super::block::GLASS && n.id == super::block::GLASS)
        },
        light,
    )
}

/// Liquid faces that touch open air; the translucent pass draws these.
pub fn liquid_mesh(chunk: &ChunkData, outside: impl Fn(i32, i32, i32) -> Voxel) -> Vec<Quad> {
    greedy(
        chunk,
        outside,
        |b, n| b.is_liquid() && n == Voxel::AIR,
        |_, _, _| super::light::FULL_SKY,
    )
}

fn greedy(
    chunk: &ChunkData,
    outside: impl Fn(i32, i32, i32) -> Voxel,
    exposed: impl Fn(Voxel, Voxel) -> bool,
    light: impl Fn(i32, i32, i32) -> u16,
) -> Vec<Quad> {
    let mut quads = Vec::new();
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for side in [-1_i32, 1] {
            for plane in 0..CHUNK_SIZE {
                let mut mask = [None; CHUNK_SIZE * CHUNK_SIZE];
                for j in 0..CHUNK_SIZE {
                    for i in 0..CHUNK_SIZE {
                        let mut p = [0_i32; 3];
                        p[axis] = plane as i32;
                        p[u] = i as i32;
                        p[v] = j as i32;
                        let block = chunk.get(p[0] as usize, p[1] as usize, p[2] as usize);
                        let own = p;
                        p[axis] += side;
                        let neighbor = if p[axis] < 0 || p[axis] >= CHUNK_SIZE as i32 {
                            outside(p[0], p[1], p[2])
                        } else {
                            chunk.get(p[0] as usize, p[1] as usize, p[2] as usize)
                        };
                        if exposed(block, neighbor) {
                            // The cell in front of a vertical step is often a
                            // solid slab, whose stored light is zero. The face
                            // actually sees the air just above that slab, so
                            // sample it too instead of drawing a black wall.
                            let mut face_light = light(p[0], p[1], p[2]);
                            if axis != 2 {
                                face_light = face_light.max(light(p[0], p[1], p[2] + 1));
                            }
                            // A face is lit by the brighter of its two sides. The
                            // neighbour may be solid (a lower slab, a step), whose
                            // cell light is zero; using it alone painted the step
                            // sides black.
                            let mut lit = light(own[0], own[1], own[2]).max(face_light);
                            // Leaf cells store no light; through the holes of a
                            // crown they showed as black dots.
                            if matches!(block.id, 131 | 132) {
                                lit = lit.max(0x9000);
                            }
                            mask[j * CHUNK_SIZE + i] = Some((block, lit));
                        }
                    }
                }

                for j in 0..CHUNK_SIZE {
                    let mut i = 0;
                    while i < CHUNK_SIZE {
                        let Some(key) = mask[j * CHUNK_SIZE + i] else {
                            i += 1;
                            continue;
                        };
                        let mut width = 1;
                        while i + width < CHUNK_SIZE
                            && mask[j * CHUNK_SIZE + i + width] == Some(key)
                        {
                            width += 1;
                        }
                        let mut height = 1;
                        'height: while j + height < CHUNK_SIZE {
                            for x in i..i + width {
                                if mask[(j + height) * CHUNK_SIZE + x] != Some(key) {
                                    break 'height;
                                }
                            }
                            height += 1;
                        }
                        for row in j..j + height {
                            for col in i..i + width {
                                mask[row * CHUNK_SIZE + col] = None;
                            }
                        }
                        let mut origin = [0_u8; 3];
                        origin[axis] = (plane as i32 + (side == 1) as i32) as u8;
                        origin[u] = i as u8;
                        origin[v] = j as u8;
                        let mut normal = [0_i8; 3];
                        normal[axis] = side as i8;
                        quads.push(Quad {
                            origin,
                            normal,
                            width: width as u8,
                            height: height as u8,
                            material: key.0,
                            light: key.1,
                        });
                        i += width;
                    }
                }
            }
        }
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_sides_see_the_air_above_the_lower_slab() {
        let mut chunk = ChunkData::empty();
        chunk.set(1, 1, 1, Voxel::BASALT);
        chunk.set(2, 1, 1, Voxel::BASALT.with_quarters(1));
        // Solid cells store no light; the air one cell above the slab does.
        let light = |_: i32, _: i32, z: i32| if z >= 2 { 0xF000 } else { 0 };
        let quads = greedy_mesh_lit(&chunk, |_, _, _| Voxel::AIR, light);
        let face = quads
            .iter()
            .find(|q| q.normal == [1, 0, 0] && q.origin[0] == 2)
            .expect("cube face toward the low slab");
        assert_eq!(face.light, 0xF000, "step side must not be pitch black");
    }

    #[test]
    fn adjacent_blocks_merge_to_six_quads() {
        let mut chunk = ChunkData::empty();
        for x in 2..6 {
            for y in 2..5 {
                chunk.set(x, y, 2, Voxel::BASALT);
            }
        }
        let mesh = greedy_mesh(&chunk, |_, _, _| Voxel::AIR);
        assert_eq!(mesh.len(), 6);
        assert_eq!(
            mesh.iter()
                .map(|q| q.width as usize * q.height as usize)
                .sum::<usize>(),
            38
        );
    }

    #[test]
    fn neighboring_chunk_hides_shared_face() {
        let mut chunk = ChunkData::empty();
        chunk.set(31, 0, 0, Voxel::BASALT);
        assert_eq!(greedy_mesh(&chunk, |_, _, _| Voxel::AIR).len(), 6);
        assert_eq!(
            greedy_mesh(&chunk, |x, _, _| if x == 32 {
                Voxel::BASALT
            } else {
                Voxel::AIR
            })
            .len(),
            5
        );
    }

    #[test]
    fn different_light_splits_quads_but_equal_light_merges() {
        let mut chunk = ChunkData::empty();
        chunk.set(1, 1, 1, Voxel::BASALT);
        chunk.set(2, 1, 1, Voxel::BASALT);
        let air = |_: i32, _: i32, _: i32| Voxel::AIR;
        assert_eq!(greedy_mesh_lit(&chunk, air, |_, _, _| 7).len(), 6);
        assert_eq!(
            greedy_mesh_lit(&chunk, air, |x, _, _| if x > 1 { 9 } else { 3 }).len(),
            10
        );
    }

    #[test]
    fn materials_are_not_merged() {
        let mut chunk = ChunkData::empty();
        chunk.set(1, 1, 1, Voxel::BASALT);
        chunk.set(2, 1, 1, Voxel::TITANIUM_PLATE);
        assert_eq!(greedy_mesh(&chunk, |_, _, _| Voxel::AIR).len(), 10);
    }
}

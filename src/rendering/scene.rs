//! Meshes for generated terrain, an astronaut, a landed/flying ship and a
//! low-poly orbital view of the *same* procedurally seeded planet.
use crate::{
    core::math::Vec3d,
    game::{Game, Mode},
    universe::planet::PlanetGenerator,
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE, VOXEL_SIZE_M},
        lod,
    },
};
use bytemuck::{Pod, Zeroable};
use glam::{DVec3, Mat3, Vec3};
use std::collections::HashMap;
use std::sync::Arc;

/// Voxel color by material id, shared by terrain meshing and the orbit globe.
pub fn voxel_color(id: u16) -> [f32; 3] {
    // Biome catalog entries carry their own (class-derived) colors; legacy ids
    // 5/10/12/18 resolve the same way and reproduce the historical palette.
    if let Some(biome) = crate::universe::biome::Biome::from_surface_id(id) {
        return biome.color_rgb();
    }
    if let Some(color) = super::rock_blocks::color(id) {
        return color;
    }
    if super::building_blocks::in_range(id) {
        if let Some(color) = super::building_blocks::color(id) {
            return color;
        }
    }
    if let Some(color) = super::spring_blocks::color(id) {
        return color;
    }
    match id {
        2 => [0.62, 0.66, 0.70],
        3 => [0.25, 0.29, 0.34],
        crate::voxel::block::LAMP_ID => [1.0, 0.94, 0.76],
        crate::voxel::block::FLESH_TISSUE => [0.62, 0.16, 0.20],
        crate::voxel::block::OSSIFIED_BONE => [0.88, 0.85, 0.76],
        crate::voxel::block::STAINED_GLASS => [0.76, 0.34, 0.56],
        crate::voxel::block::SACRED_BRONZE => [0.84, 0.64, 0.26],
        crate::voxel::block::BOOKSHELF => [0.46, 0.30, 0.18],
        crate::voxel::block::HEARTWOOD_AMBER => [0.98, 0.76, 0.26],
        20 => [0.58, 0.44, 0.26],
        _ => [0.37, 0.31, 0.27],
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub uv_pat: [f32; 4],
}

impl Vertex {
    pub const ATTRS: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Self>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &Self::ATTRS,
        }
    }
}

#[derive(Default, Clone)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn quad(&mut self, points: [Vec3; 4], color: [f32; 3]) {
        let start = self.vertices.len() as u32;
        self.vertices.extend(points.map(|point| Vertex {
            position: point.to_array(),
            color,
            uv_pat: [0.0; 4],
        }));
        self.indices
            .extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
    }

    pub fn triangle(&mut self, points: [Vec3; 3], color: [f32; 3]) {
        let start = self.vertices.len() as u32;
        self.vertices.extend(points.map(|point| Vertex {
            position: point.to_array(),
            color,
            uv_pat: [0.0; 4],
        }));
        self.indices
            .extend_from_slice(&[start, start + 1, start + 2]);
    }

    pub fn line(&mut self, a: Vec3, b: Vec3, color: [f32; 3]) {
        let start = self.vertices.len() as u32;
        self.vertices.push(Vertex {
            position: a.to_array(),
            color,
            uv_pat: [0.0; 4],
        });
        self.vertices.push(Vertex {
            position: b.to_array(),
            color,
            uv_pat: [0.0; 4],
        });
        self.indices.push(start);
        self.indices.push(start + 1);
    }

    pub fn block(
        &mut self,
        center: Vec3,
        size: Vec3,
        color: [f32; 3],
        transform: impl Fn(Vec3) -> Vec3,
    ) {
        self.creature_block(center, size, color, 0.0, 0.0, transform);
    }

    pub fn creature_block(
        &mut self,
        center: Vec3,
        size: Vec3,
        color: [f32; 3],
        pattern_code: f32,
        emissive: f32,
        transform: impl Fn(Vec3) -> Vec3,
    ) {
        let half = size * 0.5;
        for (axis, side, shade) in [
            (0, -1.0, 0.72),
            (0, 1.0, 0.80),
            (1, -1.0, 0.56),
            (1, 1.0, 1.02),
            (2, -1.0, 0.68),
            (2, 1.0, 0.90),
        ] {
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            let start = self.vertices.len() as u32;
            let face_color = color.map(|c| c * shade);
            for (du, dv) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut p = center;
                p[axis] += half[axis] * side;
                p[u] += half[u] * du;
                p[v] += half[v] * dv;
                let uv_u = p[u] + center[axis] * 0.37;
                let uv_v = p[v] + center[1] * 0.23;
                self.vertices.push(Vertex {
                    position: transform(p).to_array(),
                    color: face_color,
                    uv_pat: [uv_u, uv_v, pattern_code, emissive],
                });
            }
            self.indices.extend_from_slice(&[
                start,
                start + 1,
                start + 2,
                start,
                start + 2,
                start + 3,
            ]);
        }
    }
}

pub(super) fn local(p: DVec3, origin: DVec3, basis: (DVec3, DVec3, DVec3)) -> Vec3 {
    let delta = p - origin;
    Vec3::new(
        delta.dot(basis.0) as f32,
        delta.dot(basis.1) as f32,
        delta.dot(basis.2) as f32,
    )
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let h = hue.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = lightness - c / 2.0;
    [r + m, g + m, b + m]
}

/// Geometry of the non-voxel objects, built off the render thread.
pub fn props_mesh(
    props: &[crate::universe::props::Prop],
    harvested: &std::collections::HashSet<u64>,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) -> Mesh {
    use crate::universe::props::PropKind as K;
    let mut mesh = Mesh::default();
    for prop in props
        .iter()
        .filter(|p| !harvested.contains(&p.id) && p.cutout == crate::universe::props::SOLID_PROP)
    {
        let up = prop.position.normalize();
        let reference = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let east = reference.cross(up).normalize();
        let north = up.cross(east);
        let (sin, cos) = (f64::from(prop.yaw).sin(), f64::from(prop.yaw).cos());
        let (right, forward) = (east * cos - north * sin, east * sin + north * cos);
        let transform = |p: Vec3| {
            local(
                prop.position
                    + right * f64::from(p.x)
                    + up * f64::from(p.y)
                    + forward * f64::from(p.z),
                origin,
                basis,
            )
        };
        let g = &prop.params;
        let (h, w) = (g.height * prop.scale, g.width * prop.scale);
        let body = hsl(g.base_hue, g.saturation, 0.34 + g.luminosity * 0.25);
        let accent = hsl(g.base_hue + 40.0, g.saturation, 0.55 + g.luminosity * 0.3);
        let dark = body.map(|c| c * 0.55);
        let sink = -g.anchor_depth * 0.5;
        let mut add = |c: [f32; 3], s: [f32; 3], color: [f32; 3]| {
            mesh.block(Vec3::from_array(c), Vec3::from_array(s), color, transform);
        };
        let angle = |i: u32, n: u32| i as f32 / n as f32 * std::f32::consts::TAU + g.flexibility;
        let branches = 2 + g.fractal_complexity as u32;
        match prop.kind {
            K::Grass | K::Fern | K::Flower => {
                // A patch of small blades, not a single giant reed. Sparse
                // geometry keeps ground cover affordable on the mesh worker.
                for i in 0..12 {
                    let a = angle(i, 12) * 2.4;
                    let r = 0.25 + (i % 4) as f32 * 0.42;
                    let tall = 0.18 + (i % 5) as f32 * 0.09;
                    add(
                        [a.cos() * r, tall * 0.5, a.sin() * r],
                        [0.045, tall, 0.065],
                        if i % 3 == 0 { accent } else { body },
                    );
                }
            }
            K::Shrub => {
                add(
                    [0.0, h * 0.25 + sink, 0.0],
                    [0.12, h * 0.5 - sink, 0.12],
                    dark,
                );
                for i in 0..branches + 2 {
                    let a = angle(i, branches + 2);
                    let at = 0.25 * w;
                    let y = h * (0.45 + 0.1 * (i % 3) as f32);
                    add(
                        [a.cos() * at, y, a.sin() * at],
                        [w * 0.42, h * 0.32, w * 0.42],
                        body,
                    );
                }
                add([0.0, h * 0.85, 0.0], [w * 0.4, h * 0.3, w * 0.4], accent);
            }
            K::Reeds => {
                for i in 0..branches + 3 {
                    let a = angle(i, branches + 3) * 2.3;
                    let r = w * 0.4 * ((i % 3 + 1) as f32 / 3.0);
                    let tall = h * (0.6 + 0.2 * (i % 3) as f32);
                    add(
                        [a.cos() * r, tall * 0.5 + sink, a.sin() * r],
                        [0.07, tall - sink, 0.07],
                        body,
                    );
                    add(
                        [a.cos() * r, tall + sink, a.sin() * r],
                        [0.12, 0.25, 0.12],
                        accent,
                    );
                }
            }
            K::Fungus => {
                add(
                    [0.0, h * 0.4 + sink, 0.0],
                    [w * 0.2, h * 0.8 - sink, w * 0.2],
                    accent,
                );
                add([0.0, h * 0.85, 0.0], [w, h * 0.16, w], body);
                add(
                    [0.0, h, 0.0],
                    [w * 0.62, h * 0.16, w * 0.62],
                    body.map(|c| c * 1.15),
                );
                add([0.0, h * 0.76, 0.0], [w * 0.8, 0.04, w * 0.8], accent);
            }
            K::Crystal | K::IceShard => {
                for i in 0..branches + 1 {
                    let a = angle(i, branches + 1);
                    let r = if i == 0 { 0.0 } else { w * 0.45 };
                    let tall = if i == 0 {
                        h
                    } else {
                        h * (0.45 + 0.1 * (i % 3) as f32)
                    };
                    let base = if i == 0 { w * 0.42 } else { w * 0.26 };
                    for s in 0..g.segment_count.min(4) {
                        let t = s as f32 / g.segment_count.min(4) as f32;
                        let size = base * (1.0 - t * (1.0 - g.taper_factor * 0.5));
                        let piece = tall / g.segment_count.min(4) as f32;
                        add(
                            [a.cos() * r, piece * (s as f32 + 0.5) + sink, a.sin() * r],
                            [size, piece, size],
                            if s + 1 == g.segment_count.min(4) {
                                accent
                            } else {
                                body
                            },
                        );
                    }
                }
            }
            K::Coral => {
                // Three reef growth forms from the colony's symmetry gene:
                // branching staghorn, flat table, rounded brain coral.
                match g.symmetry_axis % 3 {
                    0 => {
                        for i in 0..branches + 3 {
                            let a = angle(i, branches + 3);
                            let lean = 0.15 + (i % 3) as f32 * 0.12;
                            let tall = h * (0.55 + 0.15 * (i % 3) as f32);
                            for s in 0..4 {
                                let t = s as f32 / 4.0;
                                add(
                                    [
                                        a.cos() * lean * t * w,
                                        tall * t + sink * (1.0 - t),
                                        a.sin() * lean * t * w,
                                    ],
                                    [0.11, tall / 4.0 + 0.04, 0.11],
                                    if s == 3 { accent } else { body },
                                );
                            }
                        }
                    }
                    1 => {
                        add(
                            [0.0, h * 0.3 + sink, 0.0],
                            [0.18, h * 0.6 - sink, 0.18],
                            dark,
                        );
                        add([0.0, h * 0.62, 0.0], [w, 0.12, w], body);
                        add([0.0, h * 0.70, 0.0], [w * 0.7, 0.06, w * 0.7], accent);
                    }
                    _ => {
                        for layer in 0..3 {
                            let s = w * (0.9 - layer as f32 * 0.25);
                            add(
                                [0.0, h * 0.18 * layer as f32 + h * 0.15, 0.0],
                                [s, h * 0.3, s],
                                if layer == 2 { accent } else { body },
                            );
                        }
                    }
                }
            }
            K::Kelp => {
                // A few fronds swaying as stacked blades; gas bladders on top.
                for i in 0..branches {
                    let a = angle(i, branches) * 1.7;
                    let r = 0.2 + (i % 3) as f32 * 0.15;
                    let tall = h * (0.7 + 0.15 * (i % 3) as f32);
                    let segments = 6;
                    for s in 0..segments {
                        let t = s as f32 / segments as f32;
                        let sway = (t * 2.6 + i as f32).sin() * 0.25 * t;
                        add(
                            [
                                a.cos() * r + sway,
                                tall * t + tall / segments as f32 * 0.5,
                                a.sin() * r,
                            ],
                            [0.05, tall / segments as f32, 0.26],
                            body,
                        );
                    }
                    add([a.cos() * r, tall, a.sin() * r], [0.14, 0.14, 0.14], accent);
                }
            }
            K::Seagrass => {
                for i in 0..14 {
                    let a = angle(i, 14) * 2.4;
                    let r = 0.15 + (i % 4) as f32 * 0.3 * w;
                    let tall = h * (0.5 + (i % 5) as f32 * 0.15);
                    add(
                        [a.cos() * r, tall * 0.5, a.sin() * r],
                        [0.035, tall, 0.06],
                        if i % 4 == 0 { accent } else { body },
                    );
                }
            }
            K::Spire => {
                let n = g.segment_count + 2;
                for s in 0..n {
                    let t = s as f32 / n as f32;
                    let size = w * (1.0 - t * (1.0 - g.taper_factor * 0.3));
                    add(
                        [
                            t * g.flexibility * 0.4,
                            h * (s as f32 + 0.5) / n as f32 + sink,
                            0.0,
                        ],
                        [size, h / n as f32, size],
                        if s % 2 == 0 { body } else { dark },
                    );
                }
            }
            K::Boulder => {
                add([0.0, h * 0.35, 0.0], [w, h * 0.9, w * 0.85], body);
                add(
                    [w * 0.3, h * 0.2, w * 0.25],
                    [w * 0.55, h * 0.55, w * 0.6],
                    dark,
                );
                add(
                    [-w * 0.25, h * 0.75, -w * 0.1],
                    [w * 0.5, h * 0.4, w * 0.45],
                    body.map(|c| c * 1.1),
                );
            }
            K::Vent => {
                for i in 0..6 {
                    let a = angle(i, 6);
                    let tall = h * (0.7 + 0.15 * (i % 3) as f32);
                    add(
                        [a.cos() * w * 0.45, tall * 0.5, a.sin() * w * 0.45],
                        [w * 0.36, tall, w * 0.36],
                        dark,
                    );
                }
                add(
                    [0.0, h * 0.5, 0.0],
                    [w * 0.45, h * 0.3, w * 0.45],
                    hsl(24.0, 0.9, 0.55),
                );
            }
        }
    }
    mesh
}

/// Highlight the actual one-metre block/partial model under the cursor.
pub fn block_outline(
    grid: crate::voxel::cubesphere::Grid,
    cell: crate::voxel::interaction::Cell,
    block: Voxel,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    connects: impl Fn(i32, i32) -> bool,
) -> Mesh {
    let mut mesh = Mesh::default();
    let [cx, cy, cz] = cell.xyz.map(f64::from);
    let edges = [
        (0usize, 1),
        (2, 3),
        (4, 5),
        (6, 7), // X edges
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7), // Y edges
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7), // Z edges
    ];
    let color = [0.86, 0.92, 0.42];
    for (lo, hi) in block.boxes(connects) {
        let mut v = [Vec3::ZERO; 8];
        for (i, point) in v.iter_mut().enumerate() {
            let side = |axis: usize| {
                if i & (1 << axis) == 0 {
                    lo[axis] - 0.006
                } else {
                    hi[axis] + 0.006
                }
            };
            *point = local(
                grid.chunk_point(cell.chunk, cx + side(0), cy + side(1), cz + side(2)),
                origin,
                basis,
            );
        }
        for (a, b) in edges {
            mesh.line(v[a], v[b], color);
        }
    }
    mesh
}

/// Chunk mesh positions are transformed from integer planet voxels in f64,
/// then narrowed to local f32, including when crossing a chunk boundary.
/// Chunks farther than `lod::CHUNK_LOD_DISTANCE_M` from the camera origin are
/// meshed at stride-2 (1 m blocks) via `ChunkData::downsampled`, cutting their
/// quad count â‰ˆ4Ã— â€” continuous LOD inside the streamed neighborhood.
/// Mesh the streamed neighborhood into a textured mesh with per-corner
/// ambient occlusion. Chunk work is fanned out over rayon and concatenated in
/// deterministic `(x, y, z)` order.
/// Mesh one dirty chunk; called in parallel by the viewport mesh cache.
pub fn chunk_textured_mesh(
    chunks: &HashMap<ChunkPos, Arc<ChunkData>>,
    pos: &ChunkPos,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
    coarse: bool,
    world: (&PlanetGenerator, f64),
) -> (
    crate::voxel::vertex::TexturedMesh,
    crate::voxel::vertex::TexturedMesh,
) {
    let mut mesh = crate::voxel::vertex::TexturedMesh::default();
    let mut liquid = crate::voxel::vertex::TexturedMesh::default();
    let chunk = &chunks[pos];
    let grid = crate::voxel::cubesphere::Grid::new(world.1);
    let has_crops = chunk
        .voxels()
        .iter()
        .any(|v| v.id == crate::voxel::block::CROP);
    if coarse && !has_crops {
        push_coarse_chunk(
            &mut mesh,
            &mut liquid,
            grid,
            *pos,
            chunks,
            origin,
            basis,
            registry,
        );
        return (mesh, liquid);
    }
    let chunk_voxels = |x: i32, y: i32, z: i32| -> Voxel {
        let (neighbor, nx, ny, nz) = neighbor_cell(pos, x, y, z);
        // A chunk that is not loaded must read as air, never as terrain: the
        // raw field disagrees with ChunkData::generate (quarter rounding,
        // vegetation, patch ownership), and guessing "solid" culled the
        // border faces, leaving a one-block gap between chunks. The streamer
        // invalidates all 26 neighbors when a chunk arrives, so the extra
        // faces last only until the remesh.
        chunks
            .get(&neighbor)
            .map_or(Voxel::AIR, |other| other.get(nx, ny, nz))
    };
    let chunk_solid = |x: i32, y: i32, z: i32| -> bool { chunk_voxels(x, y, z).is_solid() };
    let field = crate::voxel::light::for_chunk(chunks, *pos, grid, world.0, world.1);
    let mut quads = crate::voxel::mesher::greedy_mesh_lit(chunk, chunk_voxels, |x, y, z| {
        field
            .as_ref()
            .map_or(crate::voxel::light::FULL_SKY, |f| f.packed(x, y, z))
    });
    quads.retain(|q| q.material.id != crate::voxel::block::CROP);
    if has_crops {
        let mut plants = Vec::new();
        for z in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let voxel = chunk.get(x, y, z);
                    if voxel.id != crate::voxel::block::CROP {
                        continue;
                    }
                    let s = crate::universe::food_plants::species(
                        world.0.seed(),
                        voxel.orientation.saturating_sub(1),
                    );
                    let p = grid.chunk_point(*pos, x as f64 + 0.5, y as f64 + 0.5, z as f64);
                    let b = world.0.biome_at(Vec3d::new(p.x, p.y, p.z));
                    let mut params = crate::universe::props::genome(
                        world.0.seed(),
                        b,
                        crate::universe::props::PropKind::Shrub,
                    );
                    let sapling = voxel.orientation == crate::voxel::block::SAPLING_ORIENTATION;
                    if sapling {
                        // The biome's own shrub, sapling-sized.
                        params.height = 0.7;
                        params.width = 0.55;
                        if let Some(kind) = voxel.state_data.checked_sub(1).and_then(|k| crate::universe::arbor::ARBORS.get(usize::from(k))) {
                            let look = kind.build as u8;
                            params.height = 0.55 + f32::from(look % 4) * 0.12;
                            params.width = 0.40 + f32::from(look / 4) * 0.14;
                        }
                    } else {
                        params.height = s.height * (0.3 + f32::from(voxel.state_data.min(3)) * 0.23);
                        params.base_hue = s.hue;
                        if s.form != crate::universe::food_plants::Form::Grain && voxel.state_data >= 2
                        {
                            params.height = s.height;
                        }
                        params.width = if s.form == crate::universe::food_plants::Form::Orchard {
                            1.7
                        } else {
                            0.85
                        };
                    }
                    plants.push(crate::universe::props::Prop {
                        id: 0,
                        cutout: u16::from(s.cutout(voxel.state_data)),
                        species: None,
                        position: p,
                        yaw: 0.0,
                        scale: 1.0,
                        kind: crate::universe::props::PropKind::Shrub,
                        params,
                        yields: if sapling { crate::orchard::sapling(voxel.state_data) } else { s.seed_id() },
                        emissive: 0.0,
                    });
                }
            }
        }
        let art = super::ground_cover::mesh(&plants, &Default::default(), &Default::default(), origin, basis);
        let offset = mesh.vertices.len() as u32;
        mesh.indices
            .extend(art.indices.into_iter().map(|i| i + offset));
        mesh.vertices.extend(art.vertices);
    }
    emit_quads(
        &mut mesh,
        grid,
        *pos,
        &quads,
        origin,
        basis,
        VOXEL_SIZE_M,
        registry,
        &chunk_solid,
    );
    emit_slabs(
        &mut mesh,
        grid,
        *pos,
        chunk,
        &chunk_voxels,
        origin,
        basis,
        registry,
        &|x, y, z| {
            field
                .as_ref()
                .map_or(crate::voxel::light::FULL_SKY, |f| f.packed(x, y, z))
        },
    );
    let surface = crate::voxel::mesher::liquid_mesh(chunk, chunk_voxels);
    emit_quads(
        &mut liquid,
        grid,
        *pos,
        &surface,
        origin,
        basis,
        VOXEL_SIZE_M,
        registry,
        &|_, _, _| false,
    );
    (mesh, liquid)
}

fn neighbor_cell(pos: &ChunkPos, x: i32, y: i32, z: i32) -> (ChunkPos, usize, usize, usize) {
    (
        ChunkPos::new(
            pos.x + (x.div_euclid(CHUNK_SIZE as i32)) as i64,
            pos.y + (y.div_euclid(CHUNK_SIZE as i32)) as i64,
            pos.z + (z.div_euclid(CHUNK_SIZE as i32)) as i64,
        ),
        x.rem_euclid(CHUNK_SIZE as i32) as usize,
        y.rem_euclid(CHUNK_SIZE as i32) as usize,
        z.rem_euclid(CHUNK_SIZE as i32) as usize,
    )
}

/// Per-cell face emission for a stride-2 downsampled chunk. Across a chunk
/// seam the wall is kept unless the neighbour fills the whole shared face: the
/// neighbour may be drawn at full detail, one metre lower than this cell.
#[allow(clippy::too_many_arguments)]
fn push_coarse_chunk(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    liquid: &mut crate::voxel::vertex::TexturedMesh,
    grid: crate::voxel::cubesphere::Grid,
    pos: ChunkPos,
    chunks: &HashMap<ChunkPos, Arc<ChunkData>>,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
) {
    const STRIDE: i32 = 2;
    let Some(chunk) = chunks.get(&pos) else {
        return;
    };
    let Some(coarse) = chunk.downsampled(STRIDE as usize) else {
        return;
    };
    let cells = (CHUNK_SIZE / STRIDE as usize) as i32;
    // Solid faces show through liquid and leaves; liquid faces only meet air.
    let open = |own: [i32; 3], axis: usize, dir: i32, voxel: Voxel| -> bool {
        let clear = |v: Voxel| {
            if voxel.is_liquid() {
                v == Voxel::AIR
            } else {
                !v.is_solid() || v.is_see_through() && !voxel.is_see_through()
            }
        };
        let mut n = own;
        n[axis] += dir;
        let [x, y, z] = n;
        if !(0..cells).contains(&x) || !(0..cells).contains(&y) || !(0..cells).contains(&z) {
            let (neighbor, nx, ny, nz) = neighbor_cell(&pos, x * STRIDE, y * STRIDE, z * STRIDE);
            let Some(other) = chunks.get(&neighbor) else {
                // Overhead is open sky. Sideways, a skirt under the surface
                // hides the step down to the far ring.
                let [cx, cy, cz] = own;
                return z >= cells
                    || axis != 2
                        && !voxel.is_liquid()
                        && (cz + 1..=cz + 4).any(|z| z >= cells || clear(coarse.get(cx as usize, cy as usize, z as usize)));
            };
            let mut touching = (0..STRIDE as usize).flat_map(|i| (0..STRIDE as usize).map(move |j| (i, j))).map(|(i, j)| {
                let mut c = [nx, ny, nz];
                c[axis] += if dir < 0 { STRIDE as usize - 1 } else { 0 };
                c[(axis + 1) % 3] += i;
                c[(axis + 2) % 3] += j;
                other.get(c[0], c[1], c[2])
            });
            return if voxel.is_liquid() { touching.all(clear) } else { touching.any(|v| clear(v) || !v.is_cube()) };
        }
        clear(coarse.get(x as usize, y as usize, z as usize))
    };
    for cz in 0..cells {
        for cy in 0..cells {
            for cx in 0..cells {
                let voxel = coarse.get(cx as usize, cy as usize, cz as usize);
                if voxel == Voxel::AIR {
                    continue;
                }
                for axis in 0..3 {
                    for dir in [-1_i32, 1] {
                        if !open([cx, cy, cz], axis, dir, voxel) {
                            continue;
                        }
                        let u = (axis + 1) % 3;
                        let v = (axis + 2) % 3;
                        let mut corners = [Vec3::ZERO; 4];
                        for (index, (du, dv)) in
                            [(0_i32, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate()
                        {
                            let mut block = [cx, cy, cz].map(|c| f64::from(c * STRIDE));
                            let grow = if voxel.is_liquid() { 0.0 } else { SEAM_M * 4.0 };
                            block[u] += f64::from(du * STRIDE) + f64::from(du * 2 - 1) * grow;
                            block[v] += f64::from(dv * STRIDE) + f64::from(dv * 2 - 1) * grow;
                            block[axis] += if dir > 0 { f64::from(STRIDE) } else { 0.0 };
                            let world = grid.chunk_point(pos, block[0], block[1], block[2]);
                            corners[index] = local(world, origin, basis);
                        }
                        let shade = 1.0;
                        let up = if axis == 2 { dir } else { 0 };
                        let texture_index = super::blocks_pixel::face_layer(voxel, up > 0).unwrap_or_else(|| registry.voxel_face_texture(voxel, up));
                        let target = if voxel.is_liquid() {
                            &mut *liquid
                        } else {
                            &mut *mesh
                        };
                        target.face(
                            corners.map(|c| c.to_array()),
                            local(
                                grid_normal(
                                    grid,
                                    pos,
                                    [cx, cy, cz].map(|c| (c * STRIDE + STRIDE / 2) as f64),
                                    axis,
                                    dir,
                                ),
                                DVec3::ZERO,
                                basis,
                            )
                            .to_array(),
                            STRIDE as f32 * VOXEL_SIZE_M as f32,
                            STRIDE as f32 * VOXEL_SIZE_M as f32,
                            texture_index,
                            [shade; 4],
                        );
                        let side = STRIDE as f32 * VOXEL_SIZE_M as f32;
                        let fine = [cx, cy, cz].map(|c| c * STRIDE);
                        set_face_uvs(target, axis, grid_uv(pos, u, fine), grid_uv(pos, v, fine), side, side);
                    }
                }
            }
        }
    }
}

/// Sky darkness, block light and its colour, in the upper bits of the flat
/// texture index.
fn light_bits(light: u16) -> u32 {
    let light = u32::from(light);
    (15 - (light >> 12)) << 16 | (light >> 8 & 15) << 20 | (light & 255) << 24
}

/// Shared quad emission for greedy meshes (full-resolution chunks).
#[allow(clippy::too_many_arguments)]
fn emit_quads(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    grid: crate::voxel::cubesphere::Grid,
    pos: ChunkPos,
    quads: &[crate::voxel::mesher::Quad],
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    voxel_size: f64,
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
    solid: &dyn Fn(i32, i32, i32) -> bool,
) {
    for quad in quads {
        let axis = quad
            .normal
            .iter()
            .position(|&value| value != 0)
            .expect("face normal");
        let normal_dir = quad.normal[axis] as i32;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut corners = [Vec3::ZERO; 4];
        for (index, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
            let mut voxel = quad.origin.map(|c| c as f64);
            let grow = if quad.material.is_liquid() { 0.0 } else { SEAM_M };
            voxel[u] += du as f64 * quad.width as f64 + f64::from(du * 2 - 1) * grow;
            voxel[v] += dv as f64 * quad.height as f64 + f64::from(dv * 2 - 1) * grow;
            // Flowing liquid stands lower the farther it is from its spring.
            if quad.material.is_liquid() && (1..=7).contains(&quad.material.state_data) && voxel[2] > quad.origin[2] as f64 {
                voxel[2] -= f64::from(quad.material.state_data) * 0.11;
            }
            corners[index] = local(
                grid.chunk_point(pos, voxel[0], voxel[1], voxel[2]),
                origin,
                basis,
            );
        }
        let up = if axis == 2 { normal_dir } else { 0 };
        let top = super::blocks_pixel::face_layer(quad.material, up > 0);
        let texture_index = top.unwrap_or_else(|| registry.voxel_face_texture(quad.material, up))
            | light_bits(quad.light);
        // AO per corner: sample the three cells diagonally in front of the
        // exposed face, at the extreme cell of the greedy quad.
        // Static occlusion only: solar lighting follows the moving sun.
        let ao = ao_for_quad(quad, solid);
        let mut middle = quad.origin.map(|c| c as f64);
        middle[u] += quad.width as f64 * 0.5;
        middle[v] += quad.height as f64 * 0.5;
        let world_normal = grid_normal(grid, pos, middle, axis, normal_dir);
        let normal = [
            world_normal.dot(basis.0) as f32,
            world_normal.dot(basis.1) as f32,
            world_normal.dot(basis.2) as f32,
        ];
        let w_m = quad.width as f32 * voxel_size as f32;
        let h_m = quad.height as f32 * voxel_size as f32;
        // Foliage reads finer: two texture tiles per metre instead of one.
        let uv_scale = if matches!(quad.material.id, 131 | 132) { 2.0 } else { 1.0 };
        mesh.face(
            corners.map(|c| c.to_array()),
            normal,
            w_m,
            h_m,
            texture_index,
            ao,
        );
        // UVs carry global grid cells so the shader can vary each block.
        // On vertical faces (`axis` 0 or 1), radial UP is axis 2: map `uv.x`
        // horizontally and `uv.y` top-down (`0` at top edge) so hanging turf
        // fringes, doors, and furnaces stand upright on all four sides.
        let origin_cell = quad.origin.map(i32::from);
        let (offset_u, offset_v) = (grid_uv(pos, u, origin_cell), grid_uv(pos, v, origin_cell));
        let first = mesh.vertices.len() - 4;
        // Smooth terrain normals: top faces take their normal from the
        // height gradient of neighbouring columns, so 1 m steps shade like
        // a slope instead of alternating bright tops and dark walls. The
        // silhouette stays voxel (mining/building keep exact cells); caves
        // and flat roofs are unaffected where the gradient is zero.
        if axis == 2 && normal_dir > 0 {
            for (i, (du, dv)) in [(0.0_f32, 0.0_f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                .into_iter()
                .enumerate()
            {
                let cu = quad.origin[u] as i32
                    + if du == 0.0 { 0 } else { quad.width as i32 - 1 };
                let cv = quad.origin[v] as i32
                    + if dv == 0.0 { 0 } else { quad.height as i32 - 1 };
                let z0 = quad.origin[2] as i32;
                let sample = |ou: i32, ov: i32| {
                    let mut c = [0; 3];
                    c[u] = cu + ou;
                    c[v] = cv + ov;
                    c[2] = z0;
                    solid(c[0], c[1], c[2])
                };
                let dhu = (sample(1, 0) as i32 - sample(-1, 0) as i32) as f64 * 0.5;
                let dhv = (sample(0, 1) as i32 - sample(0, -1) as i32) as f64 * 0.5;
                let mut ln = [0.0_f64; 3];
                ln[u] = -dhu;
                ln[v] = -dhv;
                ln[2] = 1.0;
                let mut p = quad.origin.map(|c| c as f64);
                p[u] += du as f64 * f64::from(quad.width);
                p[v] += dv as f64 * f64::from(quad.height);
                p[2] += 1.0;
                let base = grid.chunk_point(pos, p[0], p[1], p[2]);
                let mut world = DVec3::ZERO;
                for a in 0..3 {
                    if ln[a] != 0.0 {
                        let mut q = p;
                        q[a] += 0.5;
                        world += (grid.chunk_point(pos, q[0], q[1], q[2]) - base) * ln[a];
                    }
                }
                let wn = world.normalize_or_zero();
                mesh.vertices[first + i].normal = [
                    wn.dot(basis.0) as f32,
                    wn.dot(basis.1) as f32,
                    wn.dot(basis.2) as f32,
                ];
            }
        }
        set_face_uvs(mesh, axis, offset_u, offset_v, w_m * uv_scale, h_m * uv_scale);
    }
}

/// Opaque faces overlap their neighbours by this much: merged quads of
/// different lengths otherwise leave hairline cracks along block edges.
const SEAM_M: f64 = 0.001;

/// Global grid coordinate of a chunk cell along `a`, wrapped for f32.
fn grid_uv(pos: ChunkPos, a: usize, cell: [i32; 3]) -> f32 {
    ([pos.x, pos.y, pos.z][a] * CHUNK_SIZE as i64 + i64::from(cell[a])).rem_euclid(1024) as f32
}

/// UVs of the face just pushed; walls run top-down so textures stand upright.
fn set_face_uvs(mesh: &mut crate::voxel::vertex::TexturedMesh, axis: usize, at_u: f32, at_v: f32, w: f32, h: f32) {
    let first = mesh.vertices.len() - 4;
    for (i, (du, dv)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)].into_iter().enumerate() {
        let (a, b) = (at_u + du * w, at_v + dv * h);
        mesh.vertices[first + i].uv = match axis {
            0 => [a, 1024.0 - b],
            1 => [b, 1024.0 - a],
            _ => [a, b],
        };
    }
}

/// Lajes (1/4, 1/2 e 3/4 de bloco): caixas apoiadas no fundo da célula.
#[allow(clippy::too_many_arguments)]
fn emit_slabs(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    grid: crate::voxel::cubesphere::Grid,
    pos: ChunkPos,
    chunk: &ChunkData,
    voxel: &dyn Fn(i32, i32, i32) -> Voxel,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
    light: &dyn Fn(i32, i32, i32) -> u16,
) {
    let size = CHUNK_SIZE as i32;
    for (x, y, z) in
        (0..size).flat_map(|x| (0..size).flat_map(move |y| (0..size).map(move |z| (x, y, z))))
    {
        let block = &chunk.get(x as usize, y as usize, z as usize);
        if !block.is_solid() || block.is_cube() || block.id == crate::voxel::block::CROP {
            continue;
        }
        let cell = [x, y, z];
        // Fences join other fences and any full block beside them.
        let boxes = block.boxes(|dx, dy| {
            let n = voxel(x + dx, y + dy, z);
            n.accepts_rail()
        });
        for (lo, hi) in boxes {
            for axis in 0..3 {
                for dir in [-1_i32, 1] {
                    let mut n = cell;
                    n[axis] += dir;
                    let neighbor = voxel(n[0], n[1], n[2]);
                    let boundary = if dir > 0 {
                        hi[axis] >= 1.0
                    } else {
                        lo[axis] <= 0.0
                    };
                    let mut covered = boundary && neighbor.is_cube() && !neighbor.is_see_through();
                    let slab = neighbor.is_solid() && !neighbor.is_shaped() && !neighbor.is_see_through() && neighbor.id != crate::voxel::block::CROP;
                    // Slab sides hidden by an equal or taller neighbouring slab.
                    if !block.is_shaped()
                        && axis != 2
                        && slab
                        && neighbor.quarters() >= block.quarters()
                    {
                        covered = true;
                    }
                    if covered {
                        continue;
                    }
                    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                    let extent = |a: usize| hi[a] - lo[a];
                    let mut corners = [Vec3::ZERO; 4];
                    for (i, (du, dv)) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                        .into_iter()
                        .enumerate()
                    {
                        let mut p = cell.map(f64::from);
                        p[axis] += if dir > 0 { hi[axis] } else { lo[axis] };
                        p[u] += lo[u] + du * extent(u);
                        p[v] += lo[v] + dv * extent(v);
                        corners[i] = local(grid.chunk_point(pos, p[0], p[1], p[2]), origin, basis);
                    }
                    let mut middle = cell.map(|c| f64::from(c) + 0.5);
                    for a in 0..3 {
                        middle[a] = f64::from(cell[a]) + (lo[a] + hi[a]) * 0.5;
                    }
                    let world_normal = grid_normal(grid, pos, middle, axis, dir);
                    // Vertical step sides used to take the light of the solid
                    // neighbour, which is zero, painting a black lattice between
                    // raised slabs. The visible part of a side face sees the air
                    // cell just above the lower slab, so sample that.
                    let shine = light_bits(
                        if axis == 2 {
                            light(n[0], n[1], n[2])
                        } else {
                            light(n[0], n[1], n[2]).max(light(n[0], n[1], n[2] + 1))
                        }
                        .max(if block.is_shaped() {
                            light(x, y, z + 1)
                        } else {
                            0
                        }),
                    );
                    let up = if axis == 2 { dir } else { 0 };
                    let layer = super::blocks_pixel::face_layer(*block, up > 0)
                        .unwrap_or_else(|| registry.voxel_face_texture(*block, up));
                    let eu = extent(u) as f32;
                    let ev = extent(v) as f32;
                    mesh.face(
                        corners.map(|c| c.to_array()),
                        [
                            world_normal.dot(basis.0) as f32,
                            world_normal.dot(basis.1) as f32,
                            world_normal.dot(basis.2) as f32,
                        ],
                        eu,
                        ev,
                        layer | shine,
                        [1.0; 4],
                    );
                    if axis != 2 {
                        let first = mesh.vertices.len() - 4;
                        for (i, (du, dv)) in
                            [(0.0_f32, 0.0_f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                                .into_iter()
                                .enumerate()
                        {
                            mesh.vertices[first + i].uv = if axis == 0 {
                                [lo[u] as f32 + du * eu, 1.0 - (lo[v] as f32 + dv * ev)]
                            } else {
                                [lo[v] as f32 + dv * ev, 1.0 - (lo[u] as f32 + du * eu)]
                            };
                        }
                    }
                }
            }
        }
    }
}

/// Outward direction of a face at grid coordinates inside a chunk.
fn grid_normal(
    grid: crate::voxel::cubesphere::Grid,
    pos: ChunkPos,
    at: [f64; 3],
    axis: usize,
    dir: i32,
) -> DVec3 {
    let mut ahead = at;
    ahead[axis] += f64::from(dir) * 0.5;
    (grid.chunk_point(pos, ahead[0], ahead[1], ahead[2])
        - grid.chunk_point(pos, at[0], at[1], at[2]))
    .normalize()
}

/// Ambient occlusion for one greedy-meshed quad. `solid` samples *world*
/// voxel coordinates in the chunk-local frame (-1/CHUNK_SIZE = neighbor).
fn ao_for_quad(
    quad: &crate::voxel::mesher::Quad,
    solid: &dyn Fn(i32, i32, i32) -> bool,
) -> [f32; 4] {
    let axis = quad
        .normal
        .iter()
        .position(|&value| value != 0)
        .expect("face normal");
    let dir = quad.normal[axis] as i32;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let mut out = [1.0_f32; 4];
    for (index, (du, dv)) in [(0usize, 0usize), (1, 0), (1, 1), (0, 1)]
        .into_iter()
        .enumerate()
    {
        // Extreme cell of the quad adjacent to this corner.
        let mut cell = [
            quad.origin[0] as i32,
            quad.origin[1] as i32,
            quad.origin[2] as i32,
        ];
        cell[u] += if du == 0 {
            0
        } else {
            i32::from(quad.width) - 1
        };
        cell[v] += if dv == 0 {
            0
        } else {
            i32::from(quad.height) - 1
        };
        let su: i32 = if du == 0 { -1 } else { 1 };
        let sv: i32 = if dv == 0 { -1 } else { 1 };
        let mut c_u = cell;
        c_u[u] += su;
        c_u[axis] += dir;
        let mut c_v = cell;
        c_v[v] += sv;
        c_v[axis] += dir;
        let mut c_uv = cell;
        c_uv[u] += su;
        c_uv[v] += sv;
        c_uv[axis] += dir;
        let occlusion = (solid(c_u[0], c_u[1], c_u[2]) as u8
            + solid(c_v[0], c_v[1], c_v[2]) as u8
            + if solid(c_u[0], c_u[1], c_u[2]) && solid(c_v[0], c_v[1], c_v[2]) {
                1
            } else {
                solid(c_uv[0], c_uv[1], c_uv[2]) as u8
            }) as f32;
        // Calibrated curve: corners stay readable instead of going near-black.
        out[index] = AO_CURVE[(occlusion as usize).min(3)];
    }
    out
}

/// Light multiplier per occlusion level (0 = open, 3 = closed corner).
const AO_CURVE: [f32; 4] = [1.0, 0.75, 0.58, 0.42];

/// Mothership hull: per-face emission over the sparse grid cells with
/// neighbor-aware culling, positioned in the *grid* rigid frame so the mesh
/// follows the craft when the anchor advances.
/// Mothership mesh in the hull's own frame (meters from its anchor). Built
/// only when the hull changes; `place_ship` moves it every frame.
pub fn mothership_local(grid: &crate::voxel::ship_grid::ShipGrid, trophies: &super::ship_art::Trophies) -> Mesh {
    let mut mesh = Mesh::default();
    let project = |p: DVec3| -> Vec3 { p.as_vec3() };
    // Window cells keep collision but draw nothing: the real sky and the
    // planet below show through, framed by the surrounding hull faces.
    let window = |cell: [i64; 3]| super::ship_art::is_window(grid, cell);
    let neighbor_air = |cell: [i64; 3]| -> bool { !grid.is_solid(cell) || window(cell) };
    for (&cell, &voxel) in &grid.cells {
        if voxel == Voxel::AIR || window(cell) {
            continue;
        }
        for axis in 0..3 {
            for dir in [-1_i64, 1] {
                let mut neighbor = cell;
                neighbor[axis] += dir;
                if !neighbor_air(neighbor) {
                    continue;
                }
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                let mut corners = [Vec3::ZERO; 4];
                for (index, (du, dv)) in [(-0.5_f64, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                    .into_iter()
                    .enumerate()
                {
                    let mut slot = [cell[0] as f64, cell[1] as f64, cell[2] as f64];
                    slot[0] += 0.5;
                    slot[1] += 0.5;
                    slot[2] += 0.5;
                    slot[axis] += if dir > 0 { 0.5 } else { -0.5 };
                    slot[u] += du;
                    slot[v] += dv;
                    let meters = DVec3::new(slot[0], slot[1], slot[2]) * VOXEL_SIZE_M;
                    corners[index] = project(meters);
                }
                let shade = if dir > 0 { 0.95 } else { 0.5 };
                // Inset panel faces expose a thin seam on the same collision
                // geometry; the old constant hull color read as a blank wall.
                let base = voxel_color(voxel.id).map(|c| c * shade);
                let variation = 0.78
                    + ((cell[0] * 17 + cell[1] * 7 + cell[2] * 11).rem_euclid(5) as f32) * 0.035;
                // Panel = coplanar but NON-overlapping pieces: a thin seam
                // frame around an inner plate. The old version stacked a
                // second quad 2 mm above the first, which z-fought (flicker).
                let center = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
                let inner = corners.map(|c| center + (c - center) * 0.94);
                let seam = base.map(|c| c * 0.55);
                for k in 0..4 {
                    let n = (k + 1) % 4;
                    mesh.quad([corners[k], corners[n], inner[n], inner[k]], seam);
                }
                let stripe = axis != 1 && cell[1] == -grid.half_sizes[1] + 3;
                let color = if stripe {
                    [0.10, 0.30, 0.37]
                } else {
                    base.map(|c| c * variation)
                };
                mesh.quad(inner, color);
            }
        }
    }
    super::ship_art::build(&mut mesh, grid, trophies, &|p: Vec3| p);
    mesh
}

/// Built and placed in one go, for the first frame.
pub fn mothership(game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) -> Mesh {
    game.mothership.as_ref().map_or_else(Mesh::default, |grid| {
        place_ship(&mothership_local(grid, &super::ship_art::Trophies::of(game)), grid, origin, basis)
    })
}

/// Hull-frame mesh placed relative to the camera origin: one affine map
/// computed in f64, then applied to every vertex.
pub fn place_ship(
    hull: &Mesh,
    grid: &crate::voxel::ship_grid::ShipGrid,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) -> Mesh {
    let to = |v: DVec3| {
        Vec3::new(
            v.dot(basis.0) as f32,
            v.dot(basis.1) as f32,
            v.dot(basis.2) as f32,
        )
    };
    let (x, y, z) = (to(grid.frame.0), to(grid.frame.1), to(grid.frame.2));
    let t = local(grid.anchor, origin, basis);
    Mesh {
        vertices: hull
            .vertices
            .iter()
            .map(|v| {
                let p = Vec3::from_array(v.position);
                Vertex {
                    position: (t + x * p.x + y * p.y + z * p.z).to_array(),
                    ..*v
                }
            })
            .collect(),
        indices: hull.indices.clone(),
    }
}

/// Textured exterior fallback on the spherical planet, outside loaded voxels.
pub fn far_terrain(
    generator: &PlanetGenerator,
    radius_m: f64,
    player: DVec3,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    loaded: &HashMap<ChunkPos, Arc<ChunkData>>,
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
) -> crate::voxel::vertex::TexturedMesh {
    let mut mesh = crate::voxel::vertex::TexturedMesh::default();
    let up = player.normalize();
    if matches!(
        crate::universe::planet_class::class_of(generator.seed()).id,
        41 | 42
    ) {
        return mesh;
    }
    let reference = if up.z.abs() > 0.95 {
        DVec3::X
    } else {
        DVec3::Z
    };
    let east = reference.cross(up).normalize();
    let north = up.cross(east).normalize();
    // The ring writes no depth (voxels must win over it), so it is painted
    // from the horizon inward.
    // Transitional third band: 128 m columns out to 2.5 km, blending toward
    // the analytic globe palette so the eye never sees a hard mesh seam.
    push_macro_ring(
        &mut mesh,
        generator,
        radius_m,
        player,
        up,
        east,
        north,
        origin,
        basis,
        lod::FAR_RING_OUTER_M,
        lod::GLOBE_BLEND_M,
        lod::macro_cell_m(190.0) * 4.0,
        loaded,
        registry,
    );
    push_macro_ring(
        &mut mesh,
        generator,
        radius_m,
        player,
        up,
        east,
        north,
        origin,
        basis,
        lod::FAR_RING_MID_M,
        lod::FAR_RING_OUTER_M,
        lod::macro_cell_m(190.0),
        loaded,
        registry,
    );
    push_macro_ring(
        &mut mesh,
        generator,
        radius_m,
        player,
        up,
        east,
        north,
        origin,
        basis,
        0.0,
        lod::FAR_RING_MID_M,
        lod::macro_cell_m(1.0),
        loaded,
        registry,
    );
    let ground = mesh.indices.len();
    push_mineral_silhouettes(&mut mesh, generator, radius_m, player, origin, basis, loaded, registry);
    push_wonder_silhouettes(&mut mesh, generator, radius_m, player, origin, basis, loaded, registry);
    slot_silhouettes(&mut mesh, ground, local(player, origin, basis));
    mesh
}

/// Moves the silhouettes (indices from `ground` on) among the ring cells, so
/// a nearer hill is painted over a crystal or tower behind it.
fn slot_silhouettes(mesh: &mut crate::voxel::vertex::TexturedMesh, ground: usize, eye: Vec3) {
    let away = |i: &u32| Vec3::from_array(mesh.vertices[*i as usize].position).distance(eye);
    let mut tall: Vec<(f32, [u32; 3])> = mesh.indices[ground..]
        .chunks_exact(3)
        .map(|t| (t.iter().map(away).sum::<f32>() / 3.0, [t[0], t[1], t[2]]))
        .collect();
    tall.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut tall = tall.into_iter().peekable();
    let mut painted = Vec::with_capacity(mesh.indices.len());
    for cell in mesh.indices[..ground].chunks_exact(3) {
        // The cell something stands on reaches past it and comes first.
        let edge = cell.iter().map(away).fold(0.0, f32::max);
        while let Some((_, t)) = tall.next_if(|(d, _)| *d > edge) {
            painted.extend(t);
        }
        painted.extend(cell);
    }
    painted.extend(tall.flat_map(|(_, t)| t));
    mesh.indices = painted;
}

/// Worldgen v9: wonders and citadels as low-poly frustums out to the globe
/// blend, so arches, spires, domes, mesas and citadel keeps rise on the
/// horizon before their chunks load. Each part hides once its chunk is resident.
#[allow(clippy::too_many_arguments)]
fn push_wonder_silhouettes(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    generator: &PlanetGenerator,
    radius_m: f64,
    player: DVec3,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    loaded: &HashMap<ChunkPos, Arc<ChunkData>>,
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
) {
    if !crate::universe::formation::v9(generator.seed()) {
        return;
    }
    let grid = crate::voxel::cubesphere::Grid::new(radius_m);
    let citadels = crate::universe::ruins_v9::silhouettes(generator, radius_m, player, lod::GLOBE_BLEND_M);
    let towers_v10 = crate::universe::structures_v10::silhouettes(generator, radius_m, player, lod::GLOBE_BLEND_M);
    let wonders = crate::universe::landmarks_v9::sites_within(generator, radius_m, player, lod::GLOBE_BLEND_M)
        .into_iter()
        .flat_map(|site| site.silhouette());
    let trees = crate::universe::megaslots::silhouettes(generator, radius_m, player, 6_000.0);
    for part in wonders.chain(citadels).chain(towers_v10).chain(trees) {
        let mid = part.base + part.axis * (part.length * 0.5);
        if loaded.contains_key(&grid.chunk(mid)) || loaded.contains_key(&grid.chunk(part.base + part.axis * 1.5)) {
            continue;
        }
        let texture = registry.get(part.block).texture_index;
        push_frustum(mesh, part.base, part.axis, part.length, part.base_r, part.top_r, texture, origin, basis);
    }
}

/// An eight-sided tapered column with a top cap, both windings.
#[allow(clippy::too_many_arguments)]
fn push_frustum(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    base: DVec3,
    axis: DVec3,
    length: f64,
    base_r: f64,
    top_r: f64,
    texture: u32,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) {
    const SIDES: usize = 8;
    let fe = axis.cross(if axis.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
    let fn_ = axis.cross(fe);
    let top = base + axis * length;
    let to_local = |p: DVec3| local(p, origin, basis).to_array();
    let dir_local = |d: DVec3| (local(origin + d, origin, basis)).normalize_or_zero().to_array();
    let ring = |angle: f64, r: f64, at: DVec3| at + (fe * angle.cos() + fn_ * angle.sin()) * r;
    let slope = (base_r - top_r) / length.max(0.1);
    for side in 0..SIDES {
        let a0 = side as f64 * std::f64::consts::TAU / SIDES as f64;
        let a1 = (side + 1) as f64 * std::f64::consts::TAU / SIDES as f64;
        let quad = [ring(a0, base_r, base), ring(a1, base_r, base), ring(a1, top_r, top), ring(a0, top_r, top)];
        let mid = (a0 + a1) * 0.5;
        let normal = ((fe * mid.cos() + fn_ * mid.sin()) + axis * slope).normalize();
        let width = (quad[1] - quad[0]).length().max(0.5);
        let start = mesh.vertices.len() as u32;
        for (p, uv) in quad.into_iter().zip([[0.0, 0.0], [width, 0.0], [width, length], [0.0, length]]) {
            mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
                position: to_local(p),
                normal: dir_local(normal),
                uv: [uv[0] as f32, uv[1] as f32],
                texture_index: texture,
                ao_light: 0.92,
            });
        }
        mesh.indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
        mesh.indices.extend_from_slice(&[start, start + 2, start + 1, start, start + 3, start + 2]);
    }
    let center = mesh.vertices.len() as u32;
    mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
        position: to_local(top),
        normal: dir_local(axis),
        uv: [0.0, 0.0],
        texture_index: texture,
        ao_light: 1.0,
    });
    for side in 0..SIDES {
        let angle = side as f64 * std::f64::consts::TAU / SIDES as f64;
        mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
            position: to_local(ring(angle, top_r, top)),
            normal: dir_local(axis),
            uv: [(angle.cos() * top_r) as f32, (angle.sin() * top_r) as f32],
            texture_index: texture,
            ao_light: 1.0,
        });
    }
    for side in 0..SIDES as u32 {
        let a = center + 1 + side;
        let b = center + 1 + (side + 1) % SIDES as u32;
        mesh.indices.extend_from_slice(&[center, a, b, center, b, a]);
    }
}

/// Worldgen v8: tall mineral landforms (spires, buttes, cones, chimneys)
/// beyond the loaded voxels, as low-poly textured frustums so they draw the
/// eye from a distance. Hidden as soon as their own chunk is resident.
#[allow(clippy::too_many_arguments)]
fn push_mineral_silhouettes(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    generator: &PlanetGenerator,
    radius_m: f64,
    player: DVec3,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    loaded: &HashMap<ChunkPos, Arc<ChunkData>>,
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
) {
    const SIDES: usize = 6;
    let grid = crate::voxel::cubesphere::Grid::new(radius_m);
    let up = player.normalize();
    let ground = up
        * generator.surface_radius(crate::core::math::Vec3d::new(up.x, up.y, up.z), radius_m);
    for f in crate::universe::minerals::discover_tall_cached(generator, radius_m, ground, lod::FAR_RING_OUTER_M, 9.0) {
        let distance = f.root.distance(player);
        if distance < 40.0 || loaded.contains_key(&grid.chunk(f.root + f.root.normalize() * 1.0)) {
            continue;
        }
        let fu = f.root.normalize();
        let fe = fu.cross(if fu.z.abs() > 0.95 { DVec3::X } else { DVec3::Z }).normalize();
        let fn_ = fu.cross(fe);
        let (base_r, top_r) = f.silhouette();
        let base = f.root - fu * 1.0;
        let top = f.root + fu * f.height;
        let texture = registry.get(f.body_block()).texture_index;
        let to_local = |p: DVec3| local(p, origin, basis).to_array();
        let dir_local = |d: DVec3| (local(origin + d, origin, basis)).normalize_or_zero().to_array();
        for side in 0..SIDES {
            let a0 = side as f64 * std::f64::consts::TAU / SIDES as f64;
            let a1 = (side + 1) as f64 * std::f64::consts::TAU / SIDES as f64;
            let ring = |angle: f64, r: f64, at: DVec3| at + (fe * angle.cos() + fn_ * angle.sin()) * r;
            let quad = [
                ring(a0, base_r, base),
                ring(a1, base_r, base),
                ring(a1, top_r, top),
                ring(a0, top_r, top),
            ];
            let mid = (a0 + a1) * 0.5;
            let slope = (base_r - top_r) / f.height.max(0.1);
            let normal = ((fe * mid.cos() + fn_ * mid.sin()) + fu * slope).normalize();
            let width = (quad[1] - quad[0]).length().max(0.5);
            let start = mesh.vertices.len() as u32;
            for (p, uv) in quad.into_iter().zip([[0.0, 0.0], [width, 0.0], [width, f.height], [0.0, f.height]]) {
                mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
                    position: to_local(p),
                    normal: dir_local(normal),
                    uv: [uv[0] as f32, uv[1] as f32],
                    texture_index: texture,
                    ao_light: 0.92,
                });
            }
            // Both windings: correct from any side, whatever the cull mode.
            mesh.indices.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
            mesh.indices.extend_from_slice(&[start, start + 2, start + 1, start, start + 3, start + 2]);
        }
        // Top cap.
        let center = mesh.vertices.len() as u32;
        mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
            position: to_local(top),
            normal: dir_local(fu),
            uv: [0.0, 0.0],
            texture_index: texture,
            ao_light: 1.0,
        });
        for side in 0..SIDES {
            let angle = side as f64 * std::f64::consts::TAU / SIDES as f64;
            let p = top + (fe * angle.cos() + fn_ * angle.sin()) * top_r;
            mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
                position: to_local(p),
                normal: dir_local(fu),
                uv: [(angle.cos() * top_r) as f32, (angle.sin() * top_r) as f32],
                texture_index: texture,
                ao_light: 1.0,
            });
        }
        for side in 0..SIDES as u32 {
            let a = center + 1 + side;
            let b = center + 1 + (side + 1) % SIDES as u32;
            mesh.indices.extend_from_slice(&[center, a, b, center, b, a]);
        }
    }
}


/// Vesper, moe style: a chibi bat (big head, big shiny eyes, blush) or, with
/// her synthetic body, a small humanoid girl with bat ears and wings. Her
/// mouth opens and closes while her line is being typed.
fn add_vesper_bat(mesh: &mut Mesh, bat: &crate::vesper::Bat, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    if bat.position == DVec3::ZERO {
        return;
    }
    let scale = if bat.humanoid { 1.0 } else { 1.4 };
    let up = bat.position.normalize();
    let fwd = (bat.facing - up * bat.facing.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    let right = up.cross(fwd);
    let tilt = if bat.humanoid { 0.0 } else { (bat.velocity.dot(fwd) * 0.06).clamp(-0.35, 0.35) };
    let to_world = move |p: DVec3| {
        let (y, z) = (p.y * tilt.cos() - p.z * tilt.sin(), p.y * tilt.sin() + p.z * tilt.cos());
        bat.position + (right * p.x + up * y + fwd * z) * scale
    };
    let mut part = |c: [f64; 3], size: [f32; 3], color: [f32; 3], glow: f32| {
        let c = DVec3::from_array(c);
        mesh.creature_block(Vec3::ZERO, Vec3::from_array(size), color, 0.0, glow, |q| {
            local(to_world(c + q.as_dvec3()), origin, basis)
        });
    };
    let fur = [0.24, 0.18, 0.30];
    let pink = [0.86, 0.50, 0.62];
    let iris = [0.18, 0.62, 0.86];
    let blush = [0.98, 0.56, 0.64];
    let blinking = bat.blink > 4.05;
    // A moe face: big eyes with a highlight, blush, a small talking mouth.
    let face = |part: &mut dyn FnMut([f64; 3], [f32; 3], [f32; 3], f32), y: f64, z: f64, gap: f64, eye: [f32; 2]| {
        for side in [-1.0, 1.0] {
            if blinking {
                part([side * gap, y - 0.01, z], [eye[0], 0.012, 0.01], [0.10, 0.06, 0.12], 0.0);
            } else {
                part([side * gap, y, z], [eye[0], eye[1], 0.01], iris, 0.55);
                part([side * gap, y - eye[1] as f64 * 0.18, z + 0.003], [eye[0] * 0.55, eye[1] * 0.45, 0.008], [0.06, 0.16, 0.30], 0.2);
                part([side * gap - side * eye[0] as f64 * 0.2, y + eye[1] as f64 * 0.22, z + 0.006], [eye[0] * 0.32, eye[0] * 0.32, 0.006], [1.0, 1.0, 1.0], 1.0);
            }
            part([side * (gap + eye[0] as f64 * 0.75), y - eye[1] as f64 * 0.75, z], [eye[0] * 0.65, eye[1] * 0.28, 0.008], blush, 0.25);
        }
        let open = bat.mouth as f32;
        part([0.0, y - eye[1] as f64 * 1.15 - open as f64 * 0.012, z], [eye[0] * 0.55, 0.008 + 0.032 * open, 0.008], [0.30, 0.08, 0.14], 0.0);
    };
    if !bat.humanoid {
        // Chibi bat: small fluffy body, big head.
        part([0.0, 0.0, 0.0], [0.17, 0.17, 0.15], fur, 0.0);
        part([0.0, 0.03, 0.078], [0.10, 0.08, 0.03], [0.94, 0.87, 0.82], 0.0);
        part([0.0, 0.20, 0.02], [0.27, 0.23, 0.22], fur, 0.0);
        for side in [-1.0, 1.0] {
            part([side * 0.085, 0.36, 0.01], [0.075, 0.13, 0.05], fur, 0.0);
            part([side * 0.085, 0.355, 0.038], [0.045, 0.09, 0.01], pink, 0.0);
            part([side * 0.035, -0.11, 0.0], [0.03, 0.04, 0.03], [0.12, 0.09, 0.14], 0.0);
        }
        face(&mut part, 0.205, 0.132, 0.06, [0.065, 0.075]);
        if bat.mouth < 0.15 {
            part([0.018, 0.125, 0.134], [0.012, 0.018, 0.006], [0.97, 0.97, 0.94], 0.0);
        }
        let a = bat.flap.sin() * 0.85;
        let a2 = (bat.flap - 0.6).sin() * 0.5;
        let membrane = [0.36, 0.23, 0.42];
        for side in [-1.0_f64, 1.0] {
            let shoulder = DVec3::new(side * 0.085, 0.05, 0.0);
            let rot = |v: DVec3, ang: f64| {
                let ang = side * ang;
                DVec3::new(v.x * ang.cos() - v.y * ang.sin(), v.x * ang.sin() + v.y * ang.cos(), v.z)
            };
            let inner_center = DVec3::new(side * 0.13, -0.07, 0.0);
            mesh.creature_block(Vec3::ZERO, Vec3::new(0.26, 0.16, 0.03), membrane, 0.0, 0.0, |q| {
                local(to_world(shoulder + rot(inner_center + q.as_dvec3(), a)), origin, basis)
            });
            let elbow = shoulder + rot(DVec3::new(side * 0.26, 0.0, 0.0), a);
            let outer_center = DVec3::new(side * 0.12, -0.05, -0.005);
            mesh.creature_block(Vec3::ZERO, Vec3::new(0.24, 0.12, 0.03), membrane, 0.0, 0.0, |q| {
                local(to_world(elbow + rot(outer_center + q.as_dvec3(), a + a2)), origin, basis)
            });
            mesh.creature_block(Vec3::ZERO, Vec3::new(0.48, 0.025, 0.025), fur, 0.0, 0.0, |q| {
                local(to_world(shoulder + rot(DVec3::new(side * 0.24, 0.012, 0.0) + q.as_dvec3(), a + a2 * 0.5)), origin, basis)
            });
        }
        return;
    }
    // Upright form: still a moe bat, standing on two short legs (~0.85 m),
    // big furry head, muzzle, huge ears, wings as arms, a pink scarf.
    let cream = [0.94, 0.87, 0.82];
    let speed = bat.velocity.length();
    let stride = if speed > 0.3 { (bat.flap * 0.45).sin() * 0.05 } else { 0.0 };
    for side in [-1.0, 1.0] {
        let swing = stride * side;
        part([side * 0.055, 0.08, swing], [0.07, 0.16, 0.08], [0.17, 0.13, 0.21], 0.0);
        part([side * 0.055, 0.015, 0.03 + swing], [0.08, 0.03, 0.11], [0.12, 0.09, 0.14], 0.0);
    }
    part([0.0, 0.27, 0.0], [0.22, 0.24, 0.18], fur, 0.0);
    part([0.0, 0.26, 0.092], [0.15, 0.17, 0.02], cream, 0.0);
    part([0.0, 0.40, 0.0], [0.24, 0.045, 0.20], pink, 0.0);
    part([0.07, 0.36, 0.105], [0.05, 0.08, 0.02], pink, 0.0);
    part([0.0, 0.54, 0.01], [0.32, 0.28, 0.28], fur, 0.0);
    part([0.0, 0.475, 0.15], [0.13, 0.07, 0.02], cream, 0.0);
    part([0.0, 0.50, 0.162], [0.03, 0.018, 0.01], pink, 0.0);
    for side in [-1.0, 1.0] {
        part([side * 0.10, 0.74, 0.0], [0.09, 0.19, 0.05], fur, 0.0);
        part([side * 0.10, 0.735, 0.028], [0.05, 0.13, 0.01], pink, 0.0);
    }
    face(&mut part, 0.565, 0.16, 0.075, [0.075, 0.085]);
    if bat.mouth < 0.15 {
        part([0.022, 0.445, 0.162], [0.012, 0.02, 0.006], [0.97, 0.97, 0.94], 0.0);
    }
    // Wing-arms: folded at rest, opening and gesturing while she talks.
    let open = 0.25 + bat.excited * (0.55 + 0.25 * (bat.flap * 0.6).sin());
    let membrane = [0.36, 0.23, 0.42];
    for side in [-1.0_f64, 1.0] {
        let shoulder = DVec3::new(side * 0.11, 0.36, 0.0);
        let rot = |v: DVec3| {
            let ang = side * (std::f64::consts::FRAC_PI_2 - open);
            DVec3::new(v.x * ang.cos() + v.y * ang.sin(), -v.x * ang.sin() + v.y * ang.cos(), v.z)
        };
        mesh.creature_block(Vec3::ZERO, Vec3::new(0.30, 0.03, 0.03), fur, 0.0, 0.0, |q| {
            local(to_world(shoulder + rot(DVec3::new(side * 0.15, 0.0, 0.02) + q.as_dvec3())), origin, basis)
        });
        mesh.creature_block(Vec3::ZERO, Vec3::new(0.28, 0.16, 0.02), membrane, 0.0, 0.0, |q| {
            local(to_world(shoulder + rot(DVec3::new(side * 0.14, -0.085, 0.0) + q.as_dvec3())), origin, basis)
        });
    }
}

/// Exterior radius independent of coarse cell size and underground caves.
fn macro_corner_height(
    generator: &PlanetGenerator,
    radius_m: f64,
    direction: DVec3,
    _cell_m: f64,
) -> f64 {
    let core = crate::core::math::Vec3d::new(direction.x, direction.y, direction.z);
    // Underground caves must not pull the distant exterior hundreds of meters
    // down. Caves are represented by the actual voxel mesh, not this shell.
    generator.exterior_radius(core, radius_m)
}

/// One macro-column band of the far ring.
#[allow(clippy::too_many_arguments)]
fn push_macro_ring(
    mesh: &mut crate::voxel::vertex::TexturedMesh,
    generator: &PlanetGenerator,
    radius_m: f64,
    player: DVec3,
    up: DVec3,
    east: DVec3,
    north: DVec3,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    start_m: f64,
    end_m: f64,
    cell_m: f64,
    loaded: &HashMap<ChunkPos, Arc<ChunkData>>,
    registry: &crate::rendering::blocks_registry::DynamicBlockRegistry,
) {
    let high = (end_m / cell_m).ceil() as i32;
    let low = -high;
    let count = (high - low + 1) as usize;
    // Surface radius at every grid corner, probing the cave field so cave
    // mouths appear as dips in the coarse band too. On hydrology worlds one
    // column sample yields both the exterior height and the surface texture;
    // asking for them separately ran the same expensive column three times.
    let hydrology = crate::universe::formation::hydrology(generator.seed());
    let mut heights = vec![0.0_f64; count * count];
    let mut textures = hydrology.then(|| vec![0u32; count * count]);
    let mut wet = vec![false; count * count];
    for gi in low..=high {
        for gj in low..=high {
            let direction =
                (player + east * (gi as f64 * cell_m) + north * (gj as f64 * cell_m)).normalize();
            let index = (gi - low) as usize + (gj - low) as usize * count;
            if let Some(textures) = textures.as_mut() {
                let core = crate::core::math::Vec3d::new(direction.x, direction.y, direction.z);
                let column = generator.column(core, radius_m);
                let level = column.water_level();
                heights[index] = level.map_or(column.ground(), |level| column.ground().max(level));
                let liquid = column.liquid().filter(|(_, level)| column.ground() < *level);
                wet[index] = liquid.is_some();
                let id = liquid.map_or_else(|| column.surface_block(), |(id, _)| id);
                textures[index] = registry.get(id).texture_index;
            } else {
                heights[index] = macro_corner_height(generator, radius_m, direction, cell_m);
            }
        }
    }
    let corner = |gi: i32, gj: i32| -> DVec3 {
        let index = (gi - low) as usize + (gj - low) as usize * count;
        let direction =
            (player + east * (gi as f64 * cell_m) + north * (gj as f64 * cell_m)).normalize();
        direction * heights[index]
    };
    // Surface color from the biome sampled at the column base, blended toward
    // the analytic globe palette on the outermost band.
    let column_texture = |gi: i32, gj: i32| -> u32 {
        let index = (gi - low) as usize + (gj - low) as usize * count;
        if let Some(textures) = &textures {
            // The commonest of the four corners: one odd column no longer
            // paints a whole cell.
            let at = [index, index + 1, index + count, index + count + 1];
            // A river narrower than a cell stays one line, not a checkerboard.
            if let Some(i) = at.into_iter().find(|i| cell_m <= 32.0 && wet[*i]) {
                return textures[i];
            }
            let four = at.map(|i| textures[i]);
            return four.into_iter().rev().max_by_key(|t| four.iter().filter(|o| *o == t).count()).unwrap_or(four[0]);
        }
        // Sample the biome half a voxel below the real exterior, exactly as
        // the voxel crust does, so far and near terrain share one material.
        let direction = corner(gi, gj).normalize();
        let p = direction * (heights[index] - VOXEL_SIZE_M * 0.5);
        // The sample really is half a voxel below the exterior (the old code
        // discarded `p` and sampled the surface itself).
        let core = crate::core::math::Vec3d::new(p.x, p.y, p.z);
        if let Some(id) = generator.liquid_over(core, radius_m) {
            return registry.get(id).texture_index;
        }
        // Same column rule as the voxel crust (cliff rock, soil patches,
        // scenic surfaces), so the far band matches the chunks it borders.
        let id = generator.column(core, radius_m).surface_block();
        registry.get(id).texture_index
    };
    let corner_local = |gi: i32, gj: i32| -> Vec3 {
        let world = corner(gi, gj);
        local(world, origin, basis)
    };
    let local_up = local(up, DVec3::ZERO, basis);
    let corner_normal = |gi: i32, gj: i32| -> Vec3 {
        let (i0, i1) = ((gi - 1).max(low), (gi + 1).min(high));
        let (j0, j1) = ((gj - 1).max(low), (gj + 1).min(high));
        let du = corner_local(i1, gj) - corner_local(i0, gj);
        let dv = corner_local(gi, j1) - corner_local(gi, j0);
        let n = du.cross(dv).normalize_or_zero();
        if n.dot(local_up) < 0.0 {
            -n
        } else {
            n
        }
    };
    let grid = crate::voxel::cubesphere::Grid::new(radius_m);
    let side = (high - low) as usize;
    let mut drawn = vec![false; side * side];
    for gi in low..high {
        for gj in low..high {
            // Square bands share grid-aligned borders at every resolution.
            let center_dist = (gi as f64 + 0.5).abs().max((gj as f64 + 0.5).abs()) * cell_m;
            if center_dist < start_m || center_dist >= end_m {
                continue;
            }
            // Loaded voxels own their surface, including player-dug holes. A cell
            // can span several chunks and the real ground differs from this
            // coarse height, so sample across it and a little below.
            let (p00, p10, p11, p01) = (
                corner(gi, gj),
                corner(gi + 1, gj),
                corner(gi + 1, gj + 1),
                corner(gi, gj + 1),
            );
            let owned = (0..=2).all(|ti| {
                (0..=2).all(|tj| {
                    let (u, v) = (f64::from(ti) * 0.5, f64::from(tj) * 0.5);
                    let p =
                        (p00 * (1.0 - u) + p10 * u) * (1.0 - v) + (p01 * (1.0 - u) + p11 * u) * v;
                    [VOXEL_SIZE_M, 14.0]
                        .iter()
                        .all(|depth| loaded.contains_key(&grid.chunk(p - up * *depth)))
                })
            });
            drawn[(gi - low) as usize + (gj - low) as usize * side] = !owned;
        }
    }
    let shown = |gi: i32, gj: i32| (low..high).contains(&gi) && (low..high).contains(&gj) && drawn[(gi - low) as usize + (gj - low) as usize * side];
    let drop = local_up * (cell_m as f32).clamp(10.0, 32.0);
    let mut order: Vec<(i32, i32)> = (low..high).flat_map(|gi| (low..high).map(move |gj| (gi, gj))).filter(|c| shown(c.0, c.1)).collect();
    order.sort_by_key(|(gi, gj)| -((2 * gi + 1).pow(2) + (2 * gj + 1).pow(2)));
    for (gi, gj) in order {
        let (a, b, c, d) = (
            corner_local(gi, gj),
            corner_local(gi + 1, gj),
            corner_local(gi + 1, gj + 1),
            corner_local(gi, gj + 1),
        );
        // Smooth (per-corner) normals from central differences: shared
        // corners get identical normals, so the band reads as continuous
        // relief instead of low-poly facets.
        let texture = column_texture(gi, gj);
        let start = mesh.vertices.len() as u32;
        let size = (b - a).length().max(1.0);
        for (point, (i, j), uv) in [
            (a, (gi, gj), [0.0, 0.0]),
            (b, (gi + 1, gj), [size, 0.0]),
            (c, (gi + 1, gj + 1), [size, size]),
            (d, (gi, gj + 1), [0.0, size]),
        ] {
            let normal = corner_normal(i, j);
            mesh.vertices.push(crate::voxel::vertex::VoxelVertex {
                position: point.to_array(),
                normal: normal.to_array(),
                uv,
                texture_index: texture,
                ao_light: 1.0,
            });
        }
        // Where another resolution or the voxels take over, a skirt hangs
        // from the edge: the two surfaces never match to the metre.
        for (side, (from, to), next) in [
            (0, (a, b), (gi, gj - 1)),
            (1, (b, c), (gi + 1, gj)),
            (2, (c, d), (gi, gj + 1)),
            (3, (d, a), (gi - 1, gj)),
        ] {
            if shown(next.0, next.1) {
                continue;
            }
            let first = mesh.vertices.len() as u32;
            for (point, along, down) in [(from, 0.0, 0.0), (to, size, 0.0), (to - drop, size, drop.length()), (from - drop, 0.0, drop.length())] {
                // Lit like the ground above, so the seam does not read as a wall.
                let normal = mesh.vertices[start as usize + side].normal;
                mesh.vertices.push(crate::voxel::vertex::VoxelVertex { position: point.to_array(), normal, uv: [along, down], texture_index: texture, ao_light: 1.0 });
            }
            mesh.indices.extend_from_slice(&[first, first + 1, first + 2, first, first + 2, first + 3]);
        }
        mesh.indices.extend_from_slice(&[
            start,
            start + 1,
            start + 2,
            start,
            start + 2,
            start + 3,
        ]);
    }
}

pub fn characters(game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) -> Mesh {
    let mut mesh = Mesh::default();
    super::exo_models::add(&mut mesh, game, origin, basis);
    for (cell, liquid) in game.fluids.cells() {
        let world = (DVec3::new(cell[0] as f64, cell[1] as f64, cell[2] as f64)
            + DVec3::splat(0.5))
            * VOXEL_SIZE_M;
        if world.distance_squared(origin) > 150.0_f64.powi(2) {
            continue;
        }
        let color = match liquid.kind {
            crate::simulation::fluids::FluidKind::Brine => [0.08, 0.36, 0.45],
            crate::simulation::fluids::FluidKind::Methane => [0.35, 0.22, 0.07],
            crate::simulation::fluids::FluidKind::Acid => [0.5, 0.55, 0.12],
            crate::simulation::fluids::FluidKind::Nitrogen => [0.46, 0.7, 0.82],
        };
        let gravity = crate::simulation::fluids::radial_down(*cell);
        let axis = gravity.iter().position(|v| *v != 0).unwrap();
        let mut size = DVec3::splat(VOXEL_SIZE_M);
        size[axis] *= f64::from(liquid.volume) / 8.0;
        let center = world
            + DVec3::new(gravity[0] as f64, gravity[1] as f64, gravity[2] as f64)
                * (VOXEL_SIZE_M - size[axis])
                * 0.5;
        // Transform every corner from planet axes into the current camera basis.
        mesh.block(Vec3::ZERO, size.as_vec3(), color, |p| {
            local(center + p.as_dvec3(), origin, basis)
        });
    }
    for drop in &game.drops.items {
        if drop.position.distance_squared(origin) > 64.0_f64.powi(2) {
            continue;
        }
        let up = drop.position.normalize();
        let reference = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        let east = reference.cross(up).normalize();
        let north = up.cross(east);
        let (sin, cos) = (drop.age * 1.6).sin_cos();
        let lift = 0.2 + (drop.age * 2.2).sin().abs() * 0.08;
        mesh.block(Vec3::ZERO, Vec3::splat(0.26), voxel_color(drop.id), |p| {
            let (x, y, z) = (f64::from(p.x), f64::from(p.y), f64::from(p.z));
            let world = drop.position
                + up * (y + lift)
                + east * (x * cos - z * sin)
                + north * (x * sin + z * cos);
            local(world, origin, basis)
        });
    }
    for tame in game
        .livestock
        .iter()
        .filter(|t| t.planet == game.planet.seed)
    {
        if tame.animal.position.distance_squared(game.astronaut) < 110.0_f64.powi(2) {
            add_fauna(
                &mut mesh,
                &tame.animal,
                f64::from(tame.growth),
                game.environment.time_s,
                origin,
                basis,
            );
        }
    }
    for enemy in &game.enemies.items {
        add_enemy(
            &mut mesh,
            enemy,
            game.astronaut,
            game.environment.time_s,
            origin,
            basis,
        );
    }
    for villager in &game.villagers.items {
        add_villager(&mut mesh, villager, game.environment.time_s, origin, basis);
    }
    if game.mode == Mode::Foot && !game.spectator {
        add_vesper_bat(&mut mesh, &game.bat, origin, basis);
        add_drone(&mut mesh, game, origin, basis);
    }
    if let Some(line) = &game.line {
        let up = line.at.normalize();
        let dip = if line.bite > 0.0 { -0.12 + (game.environment.time_s * 30.0).sin() * 0.05 } else { (game.environment.time_s * 2.0).sin() * 0.03 };
        let float = line.at + up * (0.08 + dip);
        mesh.block(local(float, origin, basis), Vec3::splat(0.16), [0.80, 0.14, 0.10], |p| p);
        mesh.block(local(float + up * 0.11, origin, basis), Vec3::splat(0.10), [0.92, 0.90, 0.86], |p| p);
        let tip = game.eye_position() + game.forward_direction() * 0.9 + game.right_direction() * 0.35;
        for i in 1..24 {
            let u = f64::from(i) / 24.0;
            let at = tip.lerp(float, u) - up * ((1.0 - (2.0 * u - 1.0).powi(2)) * 0.5);
            mesh.block(local(at, origin, basis), Vec3::splat(0.025), [0.86, 0.88, 0.90], |p| p);
        }
    }
    for tree in &game.falling_trees {
        add_falling_tree(&mut mesh, tree, origin, basis);
    }
    if game.mode != Mode::Foot {
        if let Some(grid) = &game.mothership {
            add_asteroids(&mut mesh, game, |center, p| local(grid.anchor + center + p, origin, basis));
        }
    }
    for animal in &game.biosphere.animals {
        if animal.active && animal.position.distance_squared(game.astronaut) < 110.0_f64.powi(2) {
            add_fauna(
                &mut mesh,
                animal,
                animal.spawn.maturity_scale(),
                game.environment.time_s,
                origin,
                basis,
            );
        }
    }
    for (position, stack) in &game.dropped_items {
        if position.distance_squared(origin) > 100.0_f64.powi(2) {
            continue;
        }
        let p = local(*position + position.normalize() * 0.2, origin, basis);
        mesh.block(p, Vec3::splat(0.24), voxel_color(stack.id), |v| v);
    }
    // In first person the same body shows, without head and arms, once the
    // player looks down.
    let own_body = game.first_person && game.pitch < -0.6 && game.swim_blend < 0.5 && !game.spectator;
    if game.mode == Mode::Foot && (!game.first_person || own_body) {
        let up = game.astronaut.normalize_or_zero();
        let velocity = game.foot_velocity - up * game.foot_velocity.dot(up);
        add_astronaut(&mut mesh, &Figure {
            at: local(game.astronaut, origin, basis),
            yaw: game.yaw as f32,
            crouched: game.crouched,
            speed: velocity.length() as f32,
            sprint: game.sprint_blend as f32,
            swim: game.swim_blend as f32,
            walk: game.walk_phase,
            arm: game.arm_active as f32 * (game.arm_phase as f32 * std::f32::consts::TAU).sin(),
            worn: game.inventory.suit,
            cloth: CLOTH,
            held: 0,
            headless: own_body,
        });
    }
    for peer in &game.party.peers {
        add_peer(&mut mesh, game, peer, origin, basis);
    }
    if game.mode == Mode::Foot && game.first_person {
        first_person_arm(&mut mesh, game, origin, basis);
    }
    add_horizon_call(&mut mesh, game, origin, basis);
    let ship_position = local(game.ship, origin, basis);
    add_ship(
        &mut mesh,
        ship_position,
        Mat3::from_rotation_y(game.yaw as f32),
        1.0,
    );
    mesh
}

const CLOTH: [f32; 3] = [0.25, 0.36, 0.43];

/// One astronaut as drawn: this player's or somebody else's.
struct Figure {
    at: Vec3,
    yaw: f32,
    crouched: bool,
    speed: f32,
    /// Eased 0..1.
    sprint: f32,
    swim: f32,
    walk: f64,
    /// Swing of the right arm, -1..1.
    arm: f32,
    worn: [u16; crate::equipment::SUIT_SLOTS],
    cloth: [f32; 3],
    held: u16,
    /// Seen from inside: no head and no arms.
    headless: bool,
}

/// Another player: on foot, or flying their own SSTO.
fn add_peer(mesh: &mut Mesh, game: &Game, peer: &crate::net::party::Peer, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    use crate::net::proto::flag;
    const CLOTHS: [[f32; 3]; 6] = [CLOTH, [0.52, 0.20, 0.18], [0.20, 0.42, 0.24], [0.56, 0.42, 0.14], [0.38, 0.24, 0.50], [0.16, 0.44, 0.48]];
    let Some(pose) = peer.pose.filter(|p| p.planet == game.planet.seed) else { return };
    // Yaw is measured against the north of where they stand.
    let turned = |at: DVec3| {
        let forward = crate::net::party::heading(at, pose.yaw).0;
        forward.dot(basis.0).atan2(forward.dot(basis.2)) as f32
    };
    let aboard = |mode: u8, own: Mode| pose.mode == mode && game.mode == own;
    if peer.at.distance_squared(origin) < 600.0_f64.powi(2) && (pose.mode == 0 || aboard(2, Mode::Mothership)) {
        let up = peer.at.normalize_or_zero();
        let velocity = pose.velocity - up * pose.velocity.dot(up);
        add_astronaut(mesh, &Figure {
            at: local(peer.at, origin, basis),
            yaw: if pose.mode == 2 { pose.yaw as f32 } else { turned(peer.at) },
            crouched: pose.flags & flag::CROUCHED != 0,
            speed: velocity.length() as f32,
            sprint: peer.sprint as f32,
            swim: peer.swim as f32,
            walk: peer.walk_phase,
            arm: pose.arm,
            worn: pose.suit,
            cloth: CLOTHS[usize::from(peer.id) % CLOTHS.len()],
            held: pose.held,
            headless: false,
        });
    }
    if pose.flags & flag::SHIP_OUT != 0 && peer.ship.distance_squared(origin) < 3000.0_f64.powi(2) {
        add_ship(mesh, local(peer.ship, origin, basis), Mat3::from_rotation_y(turned(peer.ship)), 1.0);
    }
}

fn add_astronaut(mesh: &mut Mesh, who: &Figure) {
    let rotation = Mat3::from_rotation_y(who.yaw);
    let crouch = if who.crouched {
        crate::core::player::CROUCH_SQUASH
    } else {
        1.0
    };
    // Native model proportions are ~2.16 m tall; rescale to the 1.85 m spec.
    let s = (crate::core::player::PLAYER_HEIGHT_M / 2.16) as f32;
    let transform = |p: Vec3| {
        let p = Vec3::new(p.x, p.y * crouch, p.z);
        let lean = who.swim * 1.3
            + who.sprint * (1.0 - who.swim) * 0.10;
        let back = Vec3::new(0.0, 0.0, if who.headless { -0.24 } else { 0.0 });
        who.at + rotation * (Mat3::from_rotation_x(lean) * p + back)
    };
    let block = |mesh: &mut Mesh, center: Vec3, size: Vec3, color: [f32; 3]| {
        mesh.block(center * s, size * s, color, transform);
    };
    let worn = who.worn;
    let skin = [0.78, 0.58, 0.46];
    let shade = skin.map(|c| c * 0.86);
    let hair = [0.17, 0.12, 0.09];
    let suit = [0.72, 0.73, 0.68];
    let dark = [0.18, 0.22, 0.24];
    let orange = [0.82, 0.38, 0.12];
    let stride = (who.speed / 3.0).clamp(0.0, 1.0);
    let mut part = |center: [f32; 3], size: [f32; 3], color: [f32; 3]| {
        // Bare arm and sleeve share the same shoulder pivot, so clothing
        // follows the limb rather than remaining rigid on the torso.
        let arm = center[0].abs() > 0.3 && (0.05..0.9).contains(&center[1]);
        let leg = center[1] < -0.1 && center[0].abs() > 0.08 && center[0].abs() < 0.3;
        if who.headless && (center[1] > 0.8 || center[0].abs() > 0.3) {
            return;
        }
        if arm || leg {
            let side = center[0].signum();
            let pivot = Vec3::new(center[0], if arm { 0.86 } else { 0.1 }, 0.0);
            let walk = who.walk.sin() as f32
                * stride
                * side
                * if arm { 0.55 } else { -0.70 }
                * (1.0 + who.sprint * 0.35);
            let swim = if arm {
                (who.walk as f32 + side * 1.5).sin() * 1.6 - 0.8
            } else {
                (who.walk * 1.7).sin() as f32 * side * 0.35
            };
            let mut angle = walk + (swim - walk) * who.swim;
            if arm && side > 0.0 {
                angle += who.arm * 0.9;
            }
            let swing = Mat3::from_rotation_x(angle);
            mesh.block(
                Vec3::from_array(center) * s,
                Vec3::from_array(size) * s,
                color,
                |p| transform(pivot * s + swing * (p - pivot * s)),
            );
            return;
        }
        block(
            mesh,
            Vec3::from_array(center),
            Vec3::from_array(size),
            color,
        );
    };
    // Colonist undersuit: shirt, belt, trousers and boots, with a real
    // face (whites, irises, brows, nose, mouth) and hair that wraps the
    // head instead of a flat cap.
    let cloth = who.cloth;
    let cloth_dark = cloth.map(|c| c * 0.72);
    let trousers = [0.21, 0.22, 0.29];
    let leather = [0.32, 0.21, 0.12];
    part([0.0, 0.52, 0.0], [0.50, 0.70, 0.26], cloth);
    part([0.0, 0.86, 0.0], [0.30, 0.06, 0.28], cloth_dark);
    part([0.0, 0.58, 0.133], [0.06, 0.52, 0.01], cloth_dark);
    part([0.0, 0.11, 0.0], [0.52, 0.24, 0.28], trousers);
    part([0.0, 0.20, 0.0], [0.53, 0.07, 0.29], leather);
    part([0.0, 0.20, 0.148], [0.08, 0.06, 0.01], [0.86, 0.68, 0.30]);
    part([0.0, 0.92, 0.0], [0.16, 0.12, 0.16], shade);
    part([0.0, 1.14, 0.02], [0.40, 0.44, 0.40], skin);
    part([0.0, 1.33, -0.02], [0.42, 0.12, 0.42], hair);
    part([0.0, 1.17, -0.17], [0.42, 0.36, 0.08], hair);
    part([0.0, 1.29, 0.21], [0.42, 0.07, 0.04], hair);
    part([0.0, 1.12, 0.235], [0.06, 0.07, 0.04], shade);
    part([0.0, 1.035, 0.222], [0.13, 0.03, 0.01], [0.52, 0.28, 0.26]);
    for side in [-1.0_f32, 1.0] {
        part([side * 0.205, 1.21, -0.03], [0.02, 0.24, 0.34], hair);
        part([side * 0.09, 1.17, 0.215], [0.09, 0.06, 0.02], [0.94, 0.93, 0.90]);
        part([side * 0.07, 1.17, 0.226], [0.045, 0.06, 0.01], [0.20, 0.33, 0.46]);
        part([side * 0.09, 1.222, 0.224], [0.10, 0.025, 0.01], hair);
        part([side * 0.35, 0.66, 0.0], [0.17, 0.42, 0.21], cloth);
        part([side * 0.35, 0.32, 0.0], [0.16, 0.30, 0.20], skin);
        part([side * 0.35, 0.13, 0.0], [0.15, 0.10, 0.19], shade);
        part([side * 0.14, -0.30, 0.0], [0.22, 0.64, 0.25], trousers);
        part([side * 0.14, -0.66, 0.035], [0.23, 0.18, 0.31], leather);
        part([side * 0.14, -0.745, 0.045], [0.24, 0.04, 0.33], [0.12, 0.09, 0.07]);
    }
    // Each suit piece is drawn only while it is worn.
    if worn[0] != 0 {
        part([0.0, 1.14, 0.03], [0.58, 0.54, 0.56], suit);
        part([0.0, 1.16, 0.32], [0.45, 0.26, 0.04], [0.12, 0.30, 0.32]);
    }
    if worn[1] != 0 {
        part([0.0, 0.50, 0.0], [0.62, 0.84, 0.36], suit);
        part([0.0, 0.62, 0.19], [0.30, 0.20, 0.03], dark);
        for side in [-1.0_f32, 1.0] {
            part([side * 0.42, 0.48, 0.0], [0.23, 0.78, 0.29], suit);
        }
    }
    for side in [-1.0_f32, 1.0] {
        if worn[2] != 0 {
            part([side * 0.17, -0.30, 0.0], [0.27, 0.72, 0.31], suit);
            part([side * 0.17, -0.30, 0.17], [0.12, 0.40, 0.03], orange);
        }
        if worn[3] != 0 {
            part([side * 0.17, -0.71, 0.11], [0.29, 0.20, 0.46], dark);
        }
    }
    if worn[4] != 0 {
        part([0.0, 0.52, -0.30], [0.48, 0.68, 0.24], orange);
    }
    if worn[5] != 0 {
        part([0.20, 0.40, 0.21], [0.16, 0.20, 0.06], [0.30, 0.72, 0.90]);
    }
    if worn[6] != 0 {
        for side in [-1.0_f32, 1.0] {
            part([side * 0.44, 0.92, 0.0], [0.26, 0.10, 0.34], dark);
        }
    }
    if worn[7] != 0 {
        part([-0.56, 0.40, 0.08], [0.08, 0.26, 0.16], [0.25, 0.85, 0.40]);
    }
    if worn[8] != 0 {
        part([0.0, 0.26, -0.20], [0.26, 0.20, 0.10], [1.0, 0.70, 0.24]);
    }
        if who.held != 0 {
        part([0.38, 0.12, 0.22], [0.16, 0.16, 0.30], voxel_color(who.held));
    }
}

/// The light on the horizon (see `game::horizon`). Emissive 2 tells the
/// shader to keep it above the fog.
fn add_horizon_call(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    use crate::game::horizon::CallKind;
    let Some(call) = game.horizon.call.filter(|_| game.mode == Mode::Foot && !game.hud_hidden) else {
        return;
    };
    let away = call.at.distance(game.astronaut);
    if away < 60.0 {
        return;
    }
    let up = call.at.normalize();
    let put = |p: Vec3| local(call.at + up * f64::from(p.y) + basis.0 * f64::from(p.x) + basis.2 * f64::from(p.z), origin, basis);
    let wide = (away as f32 * 0.0035).clamp(0.4, 3.0);
    let beat = 0.75 + 0.25 * (game.environment.time_s * 1.6).sin() as f32;
    let (color, tall) = match call.kind {
        CallKind::Echo => ([0.50, 0.36, 0.14], 150.0),
        CallKind::Wonder => ([0.36, 0.30, 0.52], 60.0),
        CallKind::Peak => ([0.40, 0.46, 0.50], 14.0),
    };
    let color = color.map(|c| c * beat);
    mesh.creature_block(Vec3::Y * tall * 0.5, Vec3::new(wide, tall, wide), color, 0.0, 2.0, put);
    mesh.creature_block(Vec3::Y * tall * 0.8, Vec3::new(wide * 0.4, tall * 1.2, wide * 0.4), color, 0.0, 2.0, put);
}

/// Right forearm and the held item, posed in camera space: x right, y up,
/// z forward. While mining the arm strikes from the shoulder (fast down,
/// slower recovery); while walking it bobs with the stride.
fn first_person_arm(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    // Work in render-local space with the camera's own convention
    // (`right = forward × Y`), so the arm sits on the screen's right side
    // whatever the handedness of the planet basis.
    let dir = |d: DVec3| {
        Vec3::new(
            d.dot(basis.0) as f32,
            d.dot(basis.1) as f32,
            d.dot(basis.2) as f32,
        )
    };
    let forward = dir(game.forward_direction()).normalize_or_zero();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    if right == Vec3::ZERO {
        return;
    }
    let up = right.cross(forward);
    let eye = local(game.eye_position(), origin, basis);
    // Pickaxe chop: the cycle starts wound up (raised), drives down and in
    // toward the crosshair by 35%, then lifts back for the next blow.
    let t = game.arm_phase as f32;
    let s = if t < 0.35 {
        (t / 0.35).powf(0.6)
    } else {
        1.0 - ((t - 0.35) / 0.65)
    };
    let active = game.arm_active as f32;
    let motion = (game.foot_velocity.length() as f32 / 3.0).clamp(0.0, 1.0);
    let running = game.sprint_blend as f32;
    let swimming = game.swim_blend as f32 * (1.0 - active);
    let bob = (game.walk_phase.sin() as f32) * (0.012 + running * 0.012) * motion * game.view_bob;
    // Negative pitch raises the hand, positive lowers it; negative yaw
    // brings it in toward the screen centre.
    let pitch = active * (-0.28 + 0.42 * s) - running * 0.12
        + swimming * (game.walk_phase.sin() as f32) * 0.25;
    let yaw = active * (-0.30 * s) + swimming * 0.2;
    let shoulder = Vec3::new(0.30, -0.24 + bob - running * 0.025, 0.10);
    let pose = Mat3::from_rotation_y(yaw) * Mat3::from_rotation_x(pitch);
    let thrust = if crate::tools::is_spear(game.inventory.slots[game.inventory.selected].id) {
        active * s * 0.16
    } else {
        0.0
    };
    let place = |p: Vec3| {
        let q = shoulder + pose * (p - shoulder) + Vec3::Z * thrust;
        eye + right * q.x + up * q.y + forward * q.z
    };
    let suited = game.inventory.suit[1] != 0;
    let sleeve = if suited {
        [0.72, 0.73, 0.68]
    } else {
        [0.20, 0.24, 0.30]
    };
    let skin = [0.78, 0.58, 0.46];
    // Forearm reaching forward from below the camera, then the hand.
    mesh.block(
        Vec3::new(0.30, -0.30, 0.32),
        Vec3::new(0.10, 0.10, 0.42),
        sleeve,
        place,
    );
    let glove = if suited { [0.18, 0.22, 0.24] } else { skin };
    mesh.block(
        Vec3::new(0.30, -0.28, 0.56),
        Vec3::new(0.09, 0.10, 0.10),
        glove,
        place,
    );
    if swimming > 0.05 {
        let stroke = (game.walk_phase + std::f64::consts::PI).sin() as f32;
        mesh.block(
            Vec3::new(-0.30, -0.30 + stroke * 0.05, 0.30 + stroke * 0.08),
            Vec3::new(0.10, 0.10, 0.40),
            sleeve,
            place,
        );
        mesh.block(
            Vec3::new(-0.30, -0.28 + stroke * 0.05, 0.52 + stroke * 0.08),
            Vec3::new(0.09, 0.10, 0.10),
            glove,
            place,
        );
    }
    let held = game.inventory.slots[game.inventory.selected];
    if held.count == 0 {
        return;
    }
    let color = voxel_color(held.id);
    if let Some(tool) = crate::tools::tool(held.id) {
        use crate::tools::ToolKind;
        let color = crate::tools::material_color(held.id);
        let guard_shift = if game.guard_timer > 0.0 {
            Vec3::new(-0.14, 0.10, -0.04)
        } else {
            Vec3::ZERO
        };
        if crate::tools::is_spear(held.id) {
            mesh.block(
                Vec3::new(0.30, -0.20, 0.80) + guard_shift,
                Vec3::new(0.025, 0.025, 0.65),
                [0.42, 0.30, 0.18],
                place,
            );
            mesh.block(
                Vec3::new(0.30, -0.20, 1.17) + guard_shift,
                Vec3::new(0.06, 0.025, 0.16),
                color,
                place,
            );
            return;
        }
        if tool.kind == ToolKind::Shield {
            mesh.block(
                Vec3::new(0.28, -0.10, 0.56) + guard_shift,
                Vec3::new(0.30, 0.36, 0.04),
                color,
                place,
            );
            mesh.block(
                Vec3::new(0.28, -0.10, 0.59) + guard_shift,
                Vec3::new(0.10, 0.10, 0.03),
                [0.82, 0.86, 0.90],
                place,
            );
            return;
        }
        // Tool: a handle out of the fist and a head across its tip.
        mesh.block(
            Vec3::new(0.30, -0.20, 0.58) + guard_shift,
            Vec3::new(0.03, 0.26, 0.03),
            [0.42, 0.30, 0.18],
            place,
        );
        // Dark grip wraps and a pommel cap so the handle is not one flat bar.
        for dy in [-0.09_f32, -0.03, 0.03] {
            mesh.block(
                Vec3::new(0.30, -0.20 + dy, 0.58) + guard_shift,
                Vec3::new(0.036, 0.018, 0.036),
                [0.24, 0.17, 0.11],
                place,
            );
        }
        mesh.block(
            Vec3::new(0.30, -0.345, 0.58) + guard_shift,
            Vec3::new(0.045, 0.03, 0.045),
            [0.55, 0.45, 0.30],
            place,
        );
        let (center, size) = match tool.kind {
            ToolKind::Pick => (Vec3::new(0.30, -0.07, 0.58), Vec3::new(0.05, 0.05, 0.25)),
            ToolKind::Axe => (Vec3::new(0.30, -0.04, 0.63), Vec3::new(0.05, 0.14, 0.17)),
            ToolKind::Shovel => (Vec3::new(0.30, 0.01, 0.58), Vec3::new(0.12, 0.17, 0.025)),
            ToolKind::Sword => (Vec3::new(0.30, 0.10, 0.58), Vec3::new(0.065, 0.38, 0.025)),
            ToolKind::Blaster => (Vec3::new(0.30, -0.12, 0.67), Vec3::new(0.12, 0.10, 0.35)),
            ToolKind::Shield => unreachable!("handled above"),
        };
        mesh.block(center + guard_shift, size, color, place);
        // Stepped silhouettes so the head reads as a tool, not a plain bar.
        let bright = color.map(|c| (c * 1.3).min(1.0));
        match tool.kind {
            ToolKind::Pick => {
                for s in [-1.0_f32, 1.0] {
                    mesh.block(
                        center + Vec3::new(0.0, -0.035, s * 0.155) + guard_shift,
                        Vec3::new(0.045, 0.045, 0.09),
                        bright,
                        place,
                    );
                }
            }
            ToolKind::Axe => {
                mesh.block(
                    center + Vec3::new(0.0, 0.0, 0.105) + guard_shift,
                    Vec3::new(0.055, 0.16, 0.035),
                    bright,
                    place,
                );
            }
            ToolKind::Shovel => {
                mesh.block(
                    Vec3::new(0.30, -0.05, 0.58) + guard_shift,
                    Vec3::new(0.05, 0.06, 0.05),
                    [0.30, 0.22, 0.14],
                    place,
                );
            }
            ToolKind::Sword => {
                mesh.block(
                    center + Vec3::new(0.0, 0.22, 0.0) + guard_shift,
                    Vec3::new(0.045, 0.08, 0.022),
                    bright,
                    place,
                );
            }
            ToolKind::Blaster => {
                mesh.block(
                    center + Vec3::new(0.0, 0.03, 0.20) + guard_shift,
                    Vec3::new(0.05, 0.05, 0.10),
                    bright,
                    place,
                );
            }
            ToolKind::Shield => {}
        }
        if tool.kind == ToolKind::Sword {
            mesh.block(
                Vec3::new(0.30, -0.07, 0.58) + guard_shift,
                Vec3::new(0.18, 0.035, 0.035),
                color,
                place,
            );
        }
    } else {
        // Block or item: a small cube held in the fist.
        mesh.block(
            Vec3::new(0.30, -0.22, 0.60),
            Vec3::splat(0.14),
            color,
            place,
        );
    }
}

fn add_enemy(
    mesh: &mut Mesh,
    enemy: &crate::simulation::enemies::Enemy,
    player: DVec3,
    time: f64,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) {
    use crate::simulation::enemies::{rig, spec, special, EnemyKind, Move, Rig};
    let sp = spec(enemy.kind);
    let up = enemy.position.normalize();
    let delta = player - enemy.position;
    let flat = delta - up * delta.dot(up);
    let forward = flat.try_normalize().unwrap_or_else(|| {
        let r = if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        };
        r.cross(up).normalize()
    });
    let right = forward.cross(up).normalize_or_zero();
    let color = if enemy.flash > 0.0 {
        [1.0, 0.42, 0.36]
    } else if enemy.windup > 0.0 {
        // Telegraph: the body pulses orange until the blow lands.
        let pulse = (time as f32 * 18.0).sin() * 0.5 + 0.5;
        [1.0, 0.55 + 0.35 * pulse, 0.10 + 0.25 * pulse]
    } else {
        sp.color
    };
    let dark = color.map(|c| c * 0.68);
    let s = sp.size;
    let stride = (time as f32 * sp.speed as f32 * 2.2).sin();
    let transform = |p: Vec3| {
        local(
            enemy.position
                + right * f64::from(p.x)
                + up * f64::from(p.y)
                + forward * f64::from(p.z),
            origin,
            basis,
        )
    };
    let (surf, pat, glow): (u32, u32, f32) = match enemy.kind {
        EnemyKind::Wolf | EnemyKind::Wendigo | EnemyKind::FrostWolf | EnemyKind::CaveBat => (1, 3, 0.0),
        EnemyKind::Spider | EnemyKind::DuneScorpion | EnemyKind::TarWeaver => (3, 1, 0.0),
        EnemyKind::ScoutDrone
        | EnemyKind::ScrapHound
        | EnemyKind::EnforcerMech
        | EnemyKind::Marksman
        | EnemyKind::Ram
        | EnemyKind::Harpy
        | EnemyKind::BastionTurret => (3, 4, 0.12),
        EnemyKind::LavaBeast | EnemyKind::EmberHound => (6, 6, 0.72),
        EnemyKind::MeseWraith | EnemyKind::Wisp => (6, 6, 0.85),
        EnemyKind::Guardian => (6, 4, 0.35),
        EnemyKind::SandStalker | EnemyKind::MudCrawler => (2, 2, 0.0),
        _ => (6, 0, 0.0),
    };
    let code = (surf * 16 + pat) as f32 + 0.29;
    let eye_col = match enemy.kind {
        EnemyKind::MeseWraith | EnemyKind::Wisp => [0.65, 1.0, 0.35],
        EnemyKind::ScoutDrone | EnemyKind::Harpy | EnemyKind::FrostWolf => [0.25, 0.92, 1.0],
        EnemyKind::ScrapHound
        | EnemyKind::EnforcerMech
        | EnemyKind::BastionTurret
        | EnemyKind::Marksman
        | EnemyKind::Ram => {
            [1.0, 0.44, 0.14]
        }
        EnemyKind::Guardian => [0.85, 0.32, 1.0],
        EnemyKind::LavaBeast | EnemyKind::EmberHound => [1.0, 0.82, 0.20],
        _ => [0.98, 0.18, 0.12],
    };
    match rig(enemy.kind) {
        Rig::Drone => {
            let bob = (time * 4.2).sin() as f32 * 0.08 * s;
            mesh.creature_block(
                Vec3::new(0.0, s * 0.45 + bob, 0.0),
                Vec3::new(s * 0.58, s * 0.42, s * 0.58),
                color,
                code,
                glow,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, s * 0.45 + bob, s * 0.31),
                Vec3::new(s * 0.24, s * 0.16, 0.05),
                eye_col,
                0.0,
                0.98,
                transform,
            );
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * s * 0.48, s * 0.50 + bob, 0.0),
                    Vec3::new(s * 0.34, s * 0.10, s * 0.44),
                    dark,
                    code,
                    0.0,
                    transform,
                );
                mesh.creature_block(
                    Vec3::new(side * s * 0.16, s * 0.20 + bob, s * 0.18),
                    Vec3::new(s * 0.08, s * 0.10, s * 0.28),
                    dark,
                    code,
                    0.0,
                    transform,
                );
            }
        }
        Rig::Turret => {
            // Anchored armored pedestal + rotating twin-cannon turret head
            mesh.creature_block(
                Vec3::new(0.0, s * 0.18, 0.0),
                Vec3::new(s * 0.78, s * 0.36, s * 0.78),
                dark,
                code,
                0.0,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, s * 0.58, 0.0),
                Vec3::new(s * 0.56, s * 0.42, s * 0.58),
                color,
                code,
                glow,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, s * 0.68, s * 0.31),
                Vec3::new(s * 0.22, s * 0.10, 0.04),
                eye_col,
                0.0,
                0.98,
                transform,
            );
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * s * 0.18, s * 0.54, s * 0.48),
                    Vec3::new(s * 0.10, s * 0.10, s * 0.52),
                    dark,
                    code,
                    0.0,
                    transform,
                );
                mesh.creature_block(
                    Vec3::new(side * s * 0.18, s * 0.54, s * 0.76),
                    Vec3::new(s * 0.08, s * 0.08, 0.04),
                    eye_col,
                    0.0,
                    0.95,
                    transform,
                );
            }
        }
        Rig::Quadruped => {
            // Fierce quadrupedal hunter
            mesh.creature_block(
                Vec3::new(0.0, s * 0.52, 0.0),
                Vec3::new(s * 0.46, s * 0.40, s * 0.98),
                color,
                code,
                glow,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, s * 0.68, s * 0.56),
                Vec3::new(s * 0.38, s * 0.36, s * 0.38),
                color,
                code,
                glow,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, s * 0.60, s * 0.82),
                Vec3::new(s * 0.22, s * 0.20, s * 0.26),
                dark,
                code,
                glow,
                transform,
            );
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * s * 0.14, s * 0.90, s * 0.52),
                    Vec3::new(s * 0.09, s * 0.16, s * 0.08),
                    dark,
                    code,
                    0.0,
                    transform,
                );
                mesh.creature_block(
                    Vec3::new(side * s * 0.14, s * 0.72, s * 0.74),
                    Vec3::new(s * 0.06, s * 0.05, 0.03),
                    eye_col,
                    0.0,
                    0.95,
                    transform,
                );
                for (fz, ph) in [(0.34_f32, 1.0_f32), (-0.34, -1.0)] {
                    let sw = stride * side * ph * s * 0.10;
                    mesh.creature_block(
                        Vec3::new(side * s * 0.17, s * 0.24, s * fz + sw),
                        Vec3::new(s * 0.13, s * 0.46, s * 0.14),
                        dark,
                        code,
                        0.0,
                        transform,
                    );
                }
            }
            mesh.creature_block(
                Vec3::new(0.0, s * 0.50, -s * 0.68),
                Vec3::new(s * 0.14, s * 0.14, s * 0.46),
                dark,
                code,
                0.0,
                transform,
            );
        }
        Rig::Spider => {
            // Eight-legged cavern arachnid
            mesh.creature_block(
                Vec3::new(0.0, s * 0.36, -s * 0.26),
                Vec3::new(s * 0.62, s * 0.44, s * 0.68),
                color,
                code,
                0.0,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, s * 0.32, s * 0.26),
                Vec3::new(s * 0.44, s * 0.34, s * 0.42),
                dark,
                code,
                0.0,
                transform,
            );
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * s * 0.11, s * 0.36, s * 0.48),
                    Vec3::new(s * 0.07, s * 0.07, 0.04),
                    eye_col,
                    0.0,
                    0.95,
                    transform,
                );
                for leg in 0..4 {
                    let z = -0.24 + leg as f32 * 0.18;
                    let sw = (time as f32 * 9.0 + leg as f32 * 1.3).sin() * s * 0.07;
                    mesh.creature_block(
                        Vec3::new(side * s * 0.48, s * 0.28, s * z + sw),
                        Vec3::new(s * 0.52, s * 0.08, s * 0.09),
                        dark,
                        code,
                        0.0,
                        transform,
                    );
                    mesh.creature_block(
                        Vec3::new(side * s * 0.72, s * 0.13, s * z + sw),
                        Vec3::new(s * 0.09, s * 0.26, s * 0.09),
                        dark,
                        code,
                        0.0,
                        transform,
                    );
                }
            }
        }
        Rig::Biped => {
            // Bipedal colossus / wraith / magma brute (Guardian, Golem, Ogre, Wraith, LavaBeast)
            let hover = if enemy.kind == EnemyKind::MeseWraith {
                ((time * 3.0).sin() as f32 * 0.12 + 0.18) * s
            } else {
                0.0
            };
            mesh.creature_block(
                Vec3::new(0.0, s * 0.54 + hover, 0.0),
                Vec3::new(s * 0.68, s * 0.56, s * 0.42),
                color,
                code,
                glow,
                transform,
            );
            // Glowing core on Guardian, LavaBeast and MeseWraith
            if matches!(
                enemy.kind,
                EnemyKind::Guardian | EnemyKind::LavaBeast | EnemyKind::MeseWraith
            ) {
                mesh.creature_block(
                    Vec3::new(0.0, s * 0.58 + hover, s * 0.22),
                    Vec3::new(s * 0.22, s * 0.22, 0.04),
                    eye_col,
                    0.0,
                    0.98,
                    transform,
                );
            }
            mesh.creature_block(
                Vec3::new(0.0, s * 0.96 + hover, s * 0.04),
                Vec3::new(s * 0.42, s * 0.34, s * 0.38),
                dark,
                code,
                glow * 0.6,
                transform,
            );
            if enemy.kind == EnemyKind::Guardian {
                // Guardian crest horns and heavy shoulder pauldrons
                for side in [-1.0_f32, 1.0] {
                    mesh.creature_block(
                        Vec3::new(side * s * 0.22, s * 1.18, 0.0),
                        Vec3::new(s * 0.08, s * 0.22, s * 0.10),
                        eye_col,
                        code,
                        0.85,
                        transform,
                    );
                    mesh.creature_block(
                        Vec3::new(side * s * 0.46, s * 0.76, 0.0),
                        Vec3::new(s * 0.26, s * 0.20, s * 0.46),
                        dark,
                        code,
                        0.2,
                        transform,
                    );
                }
            }
            for side in [-1.0_f32, 1.0] {
                let sw = stride * side * s * 0.10;
                mesh.creature_block(
                    Vec3::new(side * s * 0.44, s * 0.50 + hover, -sw),
                    Vec3::new(s * 0.18, s * 0.52, s * 0.20),
                    dark,
                    code,
                    glow * 0.5,
                    transform,
                );
                if enemy.kind != EnemyKind::MeseWraith {
                    mesh.creature_block(
                        Vec3::new(side * s * 0.20, s * 0.16, sw),
                        Vec3::new(s * 0.22, s * 0.32, s * 0.24),
                        dark,
                        code,
                        0.0,
                        transform,
                    );
                }
                mesh.creature_block(
                    Vec3::new(side * s * 0.11, s * 0.98 + hover, s * 0.20),
                    Vec3::new(s * 0.09, s * 0.06, 0.03),
                    eye_col,
                    0.0,
                    0.98,
                    transform,
                );
            }
        }
    }
    if enemy.kind == EnemyKind::Marksman {
        mesh.creature_block(Vec3::new(s * 0.36, s * 0.62, s * 0.42), Vec3::new(s * 0.08, s * 0.10, s * 0.80), dark, code, 0.0, transform);
    }
    if enemy.kind == EnemyKind::Ram {
        mesh.creature_block(Vec3::new(0.0, s * 0.62, s * 0.38), Vec3::new(s * 0.84, s * 0.30, s * 0.22), eye_col, code, 0.25, transform);
    }
    let Some(plan) = special(enemy.kind, enemy.phase).filter(|_| enemy.windup > 0.0) else {
        return;
    };
    let warn = [1.0, 0.45, 0.12];
    match plan.attack {
        // Where the blast or the smash reaches.
        Move::Slam | Move::Quake => {
            let reach = plan.range.1 as f32;
            for i in 0..28 {
                let (sin, cos) = (i as f32 * std::f32::consts::TAU / 28.0).sin_cos();
                mesh.creature_block(Vec3::new(sin * reach, 0.12, cos * reach), Vec3::new(0.35, 0.10, 0.35), warn, 0.0, 0.95, transform);
            }
        }
        // Aim line from the muzzle to the target, or the charge lane.
        Move::Shot | Move::Charge => {
            let muzzle = enemy.position + up * f64::from(s * 0.62);
            let target = if plan.attack == Move::Shot { player } else { enemy.position + forward * plan.range.1 + up * 0.15 };
            for i in 1..16 {
                let p = local(muzzle.lerp(target, f64::from(i) / 16.0), origin, basis);
                mesh.creature_block(Vec3::ZERO, Vec3::splat(0.06), warn, 0.0, 0.95, |q| p + q);
            }
        }
    }
}

/// A felled tree turning around its base until it lies on the ground.
fn add_falling_tree(mesh: &mut Mesh, tree: &crate::game::marks::FallingTree, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    let turn = glam::DQuat::from_axis_angle(tree.axis, tree.angle());
    let up = tree.base.normalize();
    let side = tree.axis;
    let front = side.cross(up);
    for (offset, id) in &tree.blocks {
        let color = if *id == crate::universe::vegetation::FOLIAGE { [0.27, 0.42, 0.16] } else { [0.36, 0.25, 0.15] };
        mesh.block(Vec3::ZERO, Vec3::splat(0.96), color, |p| {
            let q = *offset + side * f64::from(p.x) + up * f64::from(p.y) + front * f64::from(p.z);
            local(tree.base + turn * q, origin, basis)
        });
    }
}

fn add_drone(mesh: &mut Mesh, game: &Game, origin: DVec3, basis: (DVec3, DVec3, DVec3)) {
    let drone = &game.drone;
    if !drone.out || drone.position == DVec3::ZERO {
        return;
    }
    let up = drone.position.normalize();
    let look = game.forward_direction();
    let front = (look - up * look.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
    let right = up.cross(front);
    let bob = (game.environment.time_s * 2.6).sin() * 0.05;
    let mut part = |center: [f32; 3], size: [f32; 3], color: [f32; 3], glow: f32| {
        mesh.creature_block(Vec3::from_array(center), Vec3::from_array(size), color, 0.0, glow, |p| {
            let world = drone.position + right * f64::from(p.x) + up * (f64::from(p.y) + bob) + front * f64::from(p.z);
            local(world, origin, basis)
        });
    };
    part([0.0, 0.0, 0.0], [0.24, 0.16, 0.26], [0.80, 0.82, 0.80], 0.0);
    part([0.0, 0.01, 0.135], [0.12, 0.08, 0.02], [0.25, 0.85, 1.0], 0.95);
    for side in [-1.0_f32, 1.0] {
        part([side * 0.20, 0.06, 0.0], [0.16, 0.03, 0.16], [0.24, 0.28, 0.32], 0.0);
    }
    if drone.mark >= 2 {
        part([0.0, -0.10, 0.06], [0.08, 0.05, 0.08], [1.0, 0.92, 0.72], 0.98);
    }
    if drone.mark >= 3 {
        part([0.0, -0.13, -0.08], [0.22, 0.12, 0.14], [0.82, 0.38, 0.12], 0.0);
    }
    if drone.mark >= 4 {
        part([0.0, 0.14, -0.04], [0.03, 0.14, 0.03], [0.85, 0.32, 1.0], 0.6);
    }
}

/// Rocks drifting around the mothership in belt and ring systems. `place` gets
/// the rock's offset from the ship and the vertex's offset from the rock.
fn add_asteroids(mesh: &mut Mesh, game: &Game, place: impl Fn(DVec3, DVec3) -> Vec3) {
    use crate::core::seed::{mix64, unit_float};
    use crate::game::space_harvest::Source;
    if !game.sources_nearby().iter().any(|s| matches!(s, Source::Belt | Source::Ring)) {
        return;
    }
    for i in 0..48_u64 {
        let h = mix64(game.planet.seed ^ 0x524f_434b ^ (i << 32));
        let roll = |salt: u64| unit_float(mix64(h ^ salt));
        let z = roll(1) * 2.0 - 1.0;
        let a = roll(2) * std::f64::consts::TAU;
        let ring = (1.0 - z * z).sqrt();
        let center = DVec3::new(ring * a.cos(), ring * a.sin(), z) * (160.0 + roll(3) * 420.0);
        let axis = DVec3::new(roll(4) - 0.5, roll(5) - 0.5, roll(6) - 0.5).normalize_or(DVec3::X);
        let turn = glam::DQuat::from_axis_angle(axis, game.environment.time_s * (0.03 + roll(7) * 0.12));
        let size = 2.0 + roll(8) as f32 * 9.0;
        let grey = 0.24 + roll(9) as f32 * 0.22;
        for (offset, scale) in [([0.0, 0.0, 0.0], [1.0, 0.8, 0.9]), ([0.4, 0.2, -0.2], [0.6, 0.7, 0.6]), ([-0.35, -0.2, 0.3], [0.6, 0.5, 0.7_f32])] {
            mesh.block(Vec3::from_array(offset) * size, Vec3::from_array(scale) * size, [grey, grey * 0.93, grey * 0.84], |p| {
                place(center, turn * p.as_dvec3())
            });
        }
    }
}

fn add_villager(
    mesh: &mut Mesh,
    v: &crate::simulation::villagers::Villager,
    time: f64,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) {
    use crate::simulation::villagers::Clade;
    let h = v.clade.height_m();
    let up = v.position.normalize();
    let ref_v = if up.z.abs() > 0.95 {
        DVec3::X
    } else {
        DVec3::Z
    };
    let east = ref_v.cross(up).normalize();
    let north = up.cross(east);
    let forward = east * v.heading.sin() + north * v.heading.cos();
    let right = east * v.heading.cos() - north * v.heading.sin();
    let transform = |p: Vec3| {
        local(
            v.position + right * f64::from(p.x) + up * f64::from(p.y) + forward * f64::from(p.z),
            origin,
            basis,
        )
    };
    let walk = if v.speed > 0.05 {
        (v.phase as f32).sin() * 0.10 * h
    } else {
        0.0
    };
    let variant = (v.id % 3) as usize;
    let (skin, tunic, accent, surf, glow): ([f32; 3], [f32; 3], [f32; 3], u32, f32) = match v.clade
    {
        Clade::Kobold => (
            [[0.68, 0.28, 0.20], [0.58, 0.36, 0.18], [0.48, 0.24, 0.22]][variant],
            [0.24, 0.24, 0.28],
            [0.88, 0.68, 0.30],
            2, // Scales
            0.0,
        ),
        Clade::Goblin => (
            [[0.38, 0.52, 0.34], [0.42, 0.48, 0.38], [0.34, 0.46, 0.36]][variant],
            [0.36, 0.28, 0.20],
            [0.98, 0.76, 0.22],
            5,
            0.0,
        ),
        Clade::Gnome => (
            [[0.82, 0.64, 0.52], [0.76, 0.58, 0.46], [0.85, 0.68, 0.56]][variant],
            [[0.22, 0.38, 0.62], [0.56, 0.26, 0.24], [0.24, 0.48, 0.34]][variant],
            [0.86, 0.62, 0.28],
            5,
            0.0,
        ),
        Clade::Fairy => (
            [[0.82, 0.88, 0.94], [0.88, 0.82, 0.92], [0.80, 0.92, 0.86]][variant],
            [[0.24, 0.64, 0.58], [0.54, 0.34, 0.68], [0.32, 0.58, 0.42]][variant],
            [0.38, 0.96, 0.86],
            5,
            0.35,
        ),
        Clade::Therian => (
            [[0.62, 0.64, 0.68], [0.74, 0.44, 0.24], [0.68, 0.56, 0.36]][variant],
            [[0.26, 0.36, 0.28], [0.32, 0.28, 0.42], [0.44, 0.30, 0.22]][variant],
            [0.92, 0.88, 0.82],
            1, // Fur
            0.0,
        ),
    };
    let code = (surf * 16 + 3) as f32 + 0.17;
    // Legs, torso, arms and head shared humanoid chassis, scaled by clade height
    for side in [-1.0_f32, 1.0] {
        let sw = walk * side;
        mesh.creature_block(
            Vec3::new(side * h * 0.10, h * 0.19, sw),
            Vec3::new(h * 0.12, h * 0.38, h * 0.13),
            skin,
            code,
            0.0,
            transform,
        );
        mesh.creature_block(
            Vec3::new(side * h * 0.23, h * 0.53, -sw * 0.8),
            Vec3::new(h * 0.10, h * 0.34, h * 0.11),
            skin,
            code,
            0.0,
            transform,
        );
        mesh.creature_block(
            Vec3::new(side * h * 0.08, h * 0.83, h * 0.13),
            Vec3::new(h * 0.04, h * 0.035, 0.02),
            if v.clade == Clade::Goblin {
                accent
            } else {
                [0.10, 0.12, 0.14]
            },
            0.0,
            if matches!(v.clade, Clade::Goblin | Clade::Fairy) {
                0.85
            } else {
                0.0
            },
            transform,
        );
    }
    mesh.creature_block(
        Vec3::new(0.0, h * 0.54, 0.0),
        Vec3::new(h * 0.32, h * 0.36, h * 0.20),
        tunic,
        0.0,
        0.0,
        transform,
    );
    mesh.creature_block(
        Vec3::new(0.0, h * 0.82, 0.01),
        Vec3::new(h * 0.24, h * 0.23, h * 0.24),
        skin,
        code,
        glow * 0.5,
        transform,
    );

    // Clade-specific anatomical traits (no aliens: engineered terrestrial traits!)
    match v.clade {
        Clade::Kobold => {
            // Reptilian snout, swept horns and counter-balancing scaled tail
            mesh.creature_block(
                Vec3::new(0.0, h * 0.78, h * 0.18),
                Vec3::new(h * 0.15, h * 0.11, h * 0.16),
                skin,
                code,
                0.0,
                transform,
            );
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * h * 0.09, h * 0.96, -h * 0.06),
                    Vec3::new(h * 0.05, h * 0.10, h * 0.14),
                    accent,
                    0.0,
                    0.0,
                    transform,
                );
            }
            mesh.creature_block(
                Vec3::new(0.0, h * 0.34, -h * 0.26),
                Vec3::new(h * 0.10, h * 0.10, h * 0.38),
                skin,
                code,
                0.0,
                transform,
            );
        }
        Clade::Goblin => {
            // Wide horizontal pinnae (ears) & salvage tool pack
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * h * 0.22, h * 0.84, 0.0),
                    Vec3::new(h * 0.18, h * 0.07, h * 0.05),
                    skin,
                    code,
                    0.0,
                    transform,
                );
            }
            mesh.creature_block(
                Vec3::new(0.0, h * 0.56, -h * 0.16),
                Vec3::new(h * 0.24, h * 0.26, h * 0.12),
                [0.44, 0.34, 0.22],
                0.0,
                0.0,
                transform,
            );
        }
        Clade::Gnome => {
            // Thick braided beard & forehead brass optical goggles
            mesh.creature_block(
                Vec3::new(0.0, h * 0.70, h * 0.13),
                Vec3::new(h * 0.18, h * 0.18, h * 0.08),
                [0.68, 0.48, 0.28],
                17.0,
                0.0,
                transform,
            );
            mesh.creature_block(
                Vec3::new(0.0, h * 0.90, h * 0.13),
                Vec3::new(h * 0.22, h * 0.06, h * 0.05),
                accent,
                0.0,
                0.4,
                transform,
            );
        }
        Clade::Fairy => {
            // Bio-engineered dorsal gliding patagia / bioluminescent wings
            let flutter = ((time * 7.5 + v.phase).sin() as f32) * 0.06 * h;
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * h * 0.28, h * 0.64 + flutter, -h * 0.14),
                    Vec3::new(h * 0.36, h * 0.26, 0.03),
                    accent,
                    0.0,
                    0.82,
                    transform,
                );
                mesh.creature_block(
                    Vec3::new(side * h * 0.20, h * 0.44 - flutter * 0.6, -h * 0.14),
                    Vec3::new(h * 0.22, h * 0.18, 0.03),
                    accent,
                    0.0,
                    0.72,
                    transform,
                );
            }
        }
        Clade::Therian => {
            // Lupine/vulpes muzzle, upright pointed fur ears, chest ruff and bushy tail
            mesh.creature_block(
                Vec3::new(0.0, h * 0.79, h * 0.18),
                Vec3::new(h * 0.13, h * 0.10, h * 0.14),
                accent,
                code,
                0.0,
                transform,
            );
            for side in [-1.0_f32, 1.0] {
                mesh.creature_block(
                    Vec3::new(side * h * 0.08, h * 0.99, 0.01),
                    Vec3::new(h * 0.06, h * 0.13, h * 0.05),
                    skin,
                    code,
                    0.0,
                    transform,
                );
            }
            mesh.creature_block(
                Vec3::new(0.0, h * 0.36, -h * 0.24),
                Vec3::new(h * 0.14, h * 0.15, h * 0.36),
                accent,
                code,
                0.0,
                transform,
            );
        }
    }
}

fn add_fauna(
    mesh: &mut Mesh,
    animal: &crate::simulation::biosphere::Animal,
    growth: f64,
    time: f64,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
) {
    use crate::universe::{animal_genome::Anatomy, species::BodyPlan};
    let s = &animal.spawn.species;
    let effective_size = s.size_m * growth.clamp(0.5, 1.15);
    let genome = crate::universe::animal_genome::compose(&s.taxon, s.id);
    let (behind, turn, stride) = animal.motion.lag;
    let (position, heading) = (animal.position + behind, animal.heading + turn);
    let up = position.normalize();
    let reference = if up.z.abs() > 0.95 {
        DVec3::X
    } else {
        DVec3::Z
    };
    let east = reference.cross(up).normalize();
    let north = up.cross(east);
    let forward = east * heading.sin() + north * heading.cos();
    let right = east * heading.cos() - north * heading.sin();
    let m = &animal.motion;
    let phase = if s.body == BodyPlan::Glider && m.airborne > 0.3 {
        time * 9.5 + animal.spawn.phase
    } else {
        m.phase + stride + animal.spawn.phase
    };
    let movement = if s.body == BodyPlan::Glider && m.airborne > 0.3 {
        m.airborne
    } else {
        (m.speed / s.speed_m_s.max(0.1)).clamp(0.0, 1.0) as f32
    };
    let bounce = if s.body == BodyPlan::Hopper {
        phase.sin().max(0.0) * 0.15 * f64::from(movement)
    } else if s.body == BodyPlan::Glider && m.airborne > 0.25 {
        (phase * 0.9).sin() * 0.05 * f64::from(m.airborne)
    } else {
        (phase * 2.0).cos() * 0.012 * f64::from(movement)
    };
    let breath = (time * (2.1 - f64::from(m.resting) * 0.9) + animal.spawn.phase).sin() * 0.004;
    let fall = (m.dying / 0.35).min(1.0) as f32;
    // Nose up in a hop, down in a fall.
    let pitch = Mat3::from_rotation_x((m.fall as f32 * -0.05).clamp(-0.35, 0.35) - m.slope * 0.8);
    let roll = pitch * Mat3::from_rotation_z(fall * fall * std::f32::consts::FRAC_PI_2 + m.bank);
    let lunge = if m.strike > 1.1 {
        ((1.4 - m.strike) / 0.3 * std::f64::consts::PI).sin() * 0.35
    } else {
        0.0
    };
    let hop = if m.hurt > 0.0 && !m.dead() {
        (m.hurt / 0.4 * std::f64::consts::PI).sin() * 0.12
    } else {
        0.0
    };
    let rest_drop = f64::from(m.resting)
        * if genome.anatomy == Anatomy::Shelled {
            0.14
        } else {
            0.24
        };
    let transform = |p: Vec3| {
        let p = roll * p;
        local(
            position
                + (right * f64::from(p.x)
                    + up * (f64::from(p.y) + bounce + breath + hop
                        - rest_drop
                        - f64::from(fall) * 0.05)
                    + forward * (f64::from(p.z) + lunge))
                    * effective_size,
            origin,
            basis,
        )
    };
    // Minecraft-style damage tint: the whole body flashes red.
    let tint = if m.hurt > 0.0 || m.dead() && m.dying < crate::simulation::biosphere::DEATH_SECONDS { 0.65 } else { 0.0 };
    let parts =
        crate::universe::animal_model::build(&s.taxon, &genome, genome.models[4], phase as f32);
    let rest = crate::universe::animal_model::build(&s.taxon, &genome, genome.models[4], 0.0);
    let beast = crate::universe::wildlife::find(s.taxon.genus);
    // The new animals move their own legs; only real walkers swing from the hip.
    let articulated = beast.map_or(matches!(genome.anatomy, Anatomy::Hoofed | Anatomy::Quadruped | Anatomy::Carnivore), |b| b.shape.legs == 4 && b.shape.leg >= 0.20);
    let leg_height =
        [0.60, 0.48, 0.82, 0.46, 0.65][usize::from(genome.models[4] % 5)];
    let leg_height = beast.map_or(leg_height, |b| b.shape.leg) * genome.proportions[1];
    let grazing = if m.alert <= 0.0 && movement < 0.15 && m.resting < 0.2 {
        ((time * 0.45 + animal.spawn.phase).sin() * 2.0).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let seed_frac = ((s.id & 1023) as f32 / 1024.0).clamp(0.01, 0.99);
    let coat_code = (genome.surface as u32 * 16 + genome.pattern as u32) as f32 + seed_frac;
    let accent_code = (genome.surface as u32 * 16) as f32 + seed_frac;

    for (mut part, rest) in parts.into_iter().zip(rest) {
        for axis in 0..3 {
            part.center[axis] =
                rest.center[axis] + (part.center[axis] - rest.center[axis]) * movement;
            part.size[axis] = rest.size[axis] + (part.size[axis] - rest.size[axis]) * movement;
        }
        // Perched birds fold their wings neatly against their flanks; flying birds spread wide.
        if genome.anatomy == Anatomy::Winged
            && part.limb
            && part.center[1] > 0.40 * genome.proportions[1]
            && m.airborne < 0.35
        {
            let fold = 1.0 - (m.airborne / 0.35).clamp(0.0, 1.0);
            part.center[0] *= 1.0 - 0.68 * fold;
            part.size[0] *= 1.0 - 0.72 * fold;
            part.size[2] *= 1.0 + 0.55 * fold;
        }
        // Shelled tortoises retract limbs and head when startled (`resting > 0`).
        if genome.anatomy == Anatomy::Shelled
            && m.resting > 0.05
            && (part.limb || part.center[2] > 0.35 * genome.proportions[2])
        {
            let tuck = m.resting;
            part.center[0] *= 1.0 - 0.45 * tuck;
            part.center[2] *= 1.0 - 0.42 * tuck;
            part.size[1] *= 1.0 - 0.35 * tuck;
        }
        let (base_col, pat_code, emissive) = match part.material {
            0 => (
                s.color,
                coat_code,
                if s.bioluminescent { 0.22 } else { 0.0 },
            ),
            1 => (
                s.accent,
                accent_code,
                if s.bioluminescent { 0.85 } else { 0.0 },
            ),
            2 => ([0.16, 0.13, 0.11], 0.0, 0.0),
            4 => ([0.92, 0.90, 0.84], 0.0, 0.0),
            5 => (
                s.color.map(|c| (c * 1.25 + 0.16).min(0.95)),
                accent_code,
                if s.bioluminescent { 0.22 } else { 0.0 },
            ),
            _ => {
                if s.bioluminescent || s.nocturnal {
                    ([0.38, 0.92, 0.76], 0.0, 0.92)
                } else {
                    ([0.03, 0.04, 0.05], 0.0, 0.0)
                }
            }
        };
        let red = [0.95, 0.12, 0.10];
        let color: [f32; 3] = std::array::from_fn(|c| base_col[c] + (red[c] - base_col[c]) * tint);
        let center = Vec3::from_array(part.center);
        let (pivot, rotation) = if articulated && part.limb {
            let diagonal = (center.x < 0.0) == (center.z > 0.0);
            let swing = (phase as f32 + if diagonal { 0.0 } else { std::f32::consts::PI }).sin();
            let fold = m.resting * 1.15;
            // Wings beat hard on takeoff and settle into a spread glide as
            // airborne rises; legs keep the full gait swing.
            let is_wing = genome.anatomy == Anatomy::Winged
                && center.y > 0.40 * genome.proportions[1];
            let wing_atten = if is_wing { 1.0 - 0.75 * m.airborne } else { 1.0 };
            let glide_lift = if is_wing { m.airborne * 0.22 } else { 0.0 };
            (
                Vec3::new(center.x, leg_height, center.z),
                Mat3::from_rotation_x(swing * 0.48 * movement * wing_atten + fold + glide_lift + if is_wing { 0.0 } else { m.slope * 0.8 }),
            )
        } else if articulated
            && center.z > 0.38 * genome.proportions[2]
            && center.y > leg_height + 0.08 * genome.proportions[1]
        {
            (
                Vec3::new(0.0, leg_height + 0.18, 0.35 * genome.proportions[2]),
                Mat3::from_rotation_y(m.head_yaw) * Mat3::from_rotation_x(grazing * 0.60),
            )
        } else if articulated && center.z < -0.60 * genome.proportions[2] && !part.limb {
            (
                Vec3::new(0.0, center.y, center.z + part.size[2] * 0.4),
                Mat3::from_rotation_y((time as f32 * 1.8 + animal.spawn.phase as f32).sin() * 0.24 + m.bank * 1.3)
                    * Mat3::from_rotation_x((m.fall as f32 * 0.09).clamp(-0.5, 0.5)),
            )
        } else {
            (center, Mat3::IDENTITY)
        };
        // A short, individual blink; no texture or external model dependency.
        if matches!(part.material, 3 | 4) && (time + animal.spawn.phase).rem_euclid(5.3) < 0.12 {
            part.size[1] *= 0.18;
        }
        mesh.creature_block(
            Vec3::from_array(part.center),
            Vec3::from_array(part.size),
            color,
            pat_code,
            emissive,
            |p| transform(pivot + rotation * (p - pivot)),
        );
    }
}

/// SSTO: wedge-shaped lifting body with a flat heat-shielded belly, short
/// delta wings, two canted fins and a wide engine block across the stern.
/// Original model; +z is the nose, +y the top.
fn add_ship(mesh: &mut Mesh, position: Vec3, rotation: Mat3, scale: f32) {
    let transform = |p: Vec3| position + rotation * (p * scale);
    const SKIN: [f32; 3] = [0.82, 0.84, 0.86];
    const TILES: [f32; 3] = [0.10, 0.10, 0.11];
    const TRIM: [f32; 3] = [0.40, 0.44, 0.48];
    const GLASS: [f32; 3] = [0.05, 0.10, 0.14];
    // Fuselage stations: z, half width, height above the belly.
    const STATIONS: [(f32, f32, f32); 8] = [
        (-1.60, 1.25, 0.62),
        (-1.20, 1.30, 0.66),
        (-0.40, 1.24, 0.64),
        (0.40, 1.04, 0.56),
        (1.20, 0.78, 0.44),
        (1.90, 0.48, 0.30),
        (2.40, 0.24, 0.16),
        (2.70, 0.04, 0.05),
    ];
    const RING: usize = 12;
    let ring = |(z, w, h): (f32, f32, f32), k: usize| {
        let a = k as f32 / RING as f32 * std::f32::consts::TAU;
        let (sin, cos) = a.sin_cos();
        // Rounded top, nearly flat belly.
        let y = if sin >= 0.0 { sin * h } else { sin * h * 0.25 };
        Vec3::new(cos * w, y, z)
    };
    let both = |mesh: &mut Mesh, q: [Vec3; 4], color: [f32; 3]| {
        let q = q.map(transform);
        mesh.quad(q, color);
        mesh.quad([q[3], q[2], q[1], q[0]], color);
    };
    for pair in STATIONS.windows(2) {
        for k in 0..RING {
            let quad = [
                ring(pair[0], k),
                ring(pair[0], k + 1),
                ring(pair[1], k + 1),
                ring(pair[1], k),
            ];
            let mid = (k as f32 + 0.5) / RING as f32 * std::f32::consts::TAU;
            let belly = mid.sin() < 0.0;
            // The nose cap is heat shield too.
            let color = if belly || pair[0].0 > 2.2 {
                TILES
            } else {
                // Subtle hull-panel tones break the featureless white shell.
                let tone = if k % 3 == 0 {
                    0.88
                } else if pair[0].0 < -0.5 {
                    0.95
                } else {
                    1.0
                };
                SKIN.map(|c| c * tone)
            };
            both(mesh, quad, color);
        }
    }
    // Stern: engine block with a glowing linear nozzle.
    let tail = STATIONS[0];
    for k in 0..RING {
        let t = [
            ring(tail, k),
            ring(tail, k + 1),
            Vec3::new(0.0, 0.2, tail.0),
        ]
        .map(transform);
        mesh.triangle(t, TRIM);
        mesh.triangle([t[2], t[1], t[0]], TRIM);
    }
    mesh.block(
        Vec3::new(0.0, 0.08, -1.72),
        Vec3::new(2.0, 0.34, 0.24),
        TRIM,
        transform,
    );
    mesh.block(
        Vec3::new(0.0, 0.08, -1.86),
        Vec3::new(1.8, 0.18, 0.06),
        TILES,
        transform,
    );
    // Canopy windows near the nose.
    both(
        mesh,
        [
            Vec3::new(-0.30, 0.47, 1.35),
            Vec3::new(0.30, 0.47, 1.35),
            Vec3::new(0.18, 0.36, 1.80),
            Vec3::new(-0.18, 0.36, 1.80),
        ],
        GLASS,
    );
    for side in [-1.0_f32, 1.0] {
        // Raised cockpit cheeks and side glazing sit outside the sloping
        // shell, avoiding the old window being hidden inside the fuselage.
        mesh.block(
            Vec3::new(side * 0.38, 0.49, 0.90),
            Vec3::new(0.08, 0.24, 0.75),
            TRIM,
            transform,
        );
        mesh.block(
            Vec3::new(side * 0.425, 0.53, 0.98),
            Vec3::new(0.025, 0.13, 0.48),
            GLASS,
            transform,
        );
        // Rear service bay/radiator panels, kept within the original span.
        mesh.block(
            Vec3::new(side * 0.79, 0.43, -0.55),
            Vec3::new(0.44, 0.06, 0.90),
            TRIM,
            transform,
        );
        for fin in 0..6 {
            mesh.block(
                Vec3::new(side * 0.79, 0.475, -0.91 + fin as f32 * 0.14),
                Vec3::new(0.39, 0.035, 0.045),
                TILES,
                transform,
            );
        }
        // Engine bells: layered refractory housings with a recessed throat.
        mesh.block(
            Vec3::new(side * 0.58, 0.10, -1.83),
            Vec3::new(0.60, 0.46, 0.28),
            TILES,
            transform,
        );
        mesh.block(
            Vec3::new(side * 0.58, 0.10, -1.985),
            Vec3::new(0.50, 0.37, 0.07),
            TRIM,
            transform,
        );
        mesh.block(
            Vec3::new(side * 0.58, 0.10, -2.025),
            Vec3::new(0.34, 0.23, 0.02),
            [0.07, 0.08, 0.09],
            transform,
        );
        // Identification stripe; original art, not an external decal.
        mesh.block(
            Vec3::new(side * 1.12, 0.06, -0.60),
            Vec3::new(0.06, 0.08, 0.65),
            [0.72, 0.30, 0.09],
            transform,
        );
        // Short delta wing from the body side.
        let wing = [
            Vec3::new(side * 1.20, 0.02, -1.55),
            Vec3::new(side * 2.25, -0.02, -1.62),
            Vec3::new(side * 1.95, 0.0, -1.05),
            Vec3::new(side * 1.05, 0.04, 0.55),
        ];
        both(mesh, wing, SKIN);
        let under = wing.map(|p| p - Vec3::Y * 0.05);
        both(mesh, under, TILES);
        // Canted vertical fin.
        both(
            mesh,
            [
                Vec3::new(side * 0.85, 0.55, -1.55),
                Vec3::new(side * 0.80, 0.58, -0.75),
                Vec3::new(side * 1.25, 1.35, -1.45),
                Vec3::new(side * 1.30, 1.35, -1.80),
            ],
            SKIN,
        );
        // Landing legs.
        mesh.block(
            Vec3::new(side * 0.80, -0.30, -0.6),
            Vec3::new(0.12, 0.45, 0.12),
            TRIM,
            transform,
        );
        mesh.block(
            Vec3::new(side * 0.80, -0.54, -0.6),
            Vec3::new(0.46, 0.09, 0.54),
            TILES,
            transform,
        );
        mesh.block(
            Vec3::new(side * 0.80, -0.39, -0.6),
            Vec3::new(0.18, 0.13, 0.18),
            [0.55, 0.58, 0.59],
            transform,
        );
    }
    mesh.block(
        Vec3::new(0.0, -0.30, 1.4),
        Vec3::new(0.12, 0.45, 0.12),
        TRIM,
        transform,
    );
    mesh.block(
        Vec3::new(0.0, -0.54, 1.4),
        Vec3::new(0.34, 0.09, 0.46),
        TILES,
        transform,
    );
    // Framed forward canopy and a low communications blister.
    mesh.block(
        Vec3::new(0.0, 0.57, 0.91),
        Vec3::new(0.68, 0.06, 0.08),
        TRIM,
        transform,
    );
    mesh.block(
        Vec3::new(0.0, 0.48, 1.43),
        Vec3::new(0.42, 0.045, 0.06),
        TRIM,
        transform,
    );
    mesh.block(
        Vec3::new(0.0, 0.69, -0.53),
        Vec3::new(0.18, 0.14, 0.32),
        TRIM,
        transform,
    );
}
/// Orbital globe uses the same planet seed and the same exterior terrain field
/// as voxel chunks; elevation is exaggerated for readability at this LOD.
/// The orbit globe seen from the mothership windows. Vertices are placed in
/// the camera-relative render frame and then shrunk toward the eye by 1/1000:
/// identical angular size, but within the far plane and f32 precision.
pub fn globe_from_hull(
    base: &Mesh,
    radius_m: f64,
    origin: DVec3,
    basis: (DVec3, DVec3, DVec3),
    eye: Vec3,
) -> Mesh {
    const SHRINK: f64 = 1.0e-3;
    let eye = eye.as_dvec3();
    let vertices = base
        .vertices
        .iter()
        .map(|v| {
            // Orbit globe exaggerates relief ~100×; from the hull it must be
            // a true sphere or mountains become huge triangular spikes.
            let world = Vec3::from_array(v.position).as_dvec3().normalize() * radius_m;
            let rel = world - origin;
            let local = DVec3::new(rel.dot(basis.0), rel.dot(basis.1), rel.dot(basis.2));
            Vertex {
                position: (eye + (local - eye) * SHRINK).as_vec3().to_array(),
                color: v.color,
                uv_pat: [0.0; 4],
            }
        })
        .collect();
    Mesh {
        vertices,
        indices: base.indices.clone(),
    }
}

pub fn globe(generator: &PlanetGenerator, radius_m: f64) -> Mesh {
    globe_detailed(generator, radius_m, 64)
}

/// `lat` rows, twice as many columns. The hull window uses a finer globe
/// because from 250 km one 24-row facet fills the whole floor window.
pub fn globe_detailed(generator: &PlanetGenerator, radius_m: f64, lat_rows: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let lat_n = lat_rows;
    let lon_n = lat_rows * 2;
    #[allow(non_snake_case)]
    let (LAT, LON) = (lat_n, lon_n);
    for lat in 0..LAT {
        for lon in 0..LON {
            let point = |row: usize, col: usize| {
                let latitude =
                    -std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * row as f64 / LAT as f64;
                let longitude = std::f64::consts::TAU * col as f64 / LON as f64;
                let d = DVec3::new(
                    latitude.cos() * longitude.cos(),
                    latitude.sin(),
                    latitude.cos() * longitude.sin(),
                );
                let core = Vec3d::new(d.x, d.y, d.z);
                // At globe scale a 4 m stream is sub-pixel. Keep hydrology
                // queries in the local terrain workers, not the render thread.
                let ground = generator.macro_surface_radius(core, radius_m);
                let sea = generator.sea();
                let elevation =
                    sea.map_or(ground, |(_, level)| ground.max(radius_m + level)) - radius_m;
                let liquid = sea
                    .filter(|(_, level)| ground < radius_m + level)
                    .map(|(id, _)| id);
                (
                    // True-scale relief: old 100× exaggeration made the
                    // continents look like crumpled polygons from orbit.
                    (d * (6.0 + elevation / radius_m * 6.0)).as_vec3(),
                    elevation,
                    liquid,
                    d,
                )
            };
            let (a, elevation, liquid, direction) = point(lat, lon);
            let bv = point(lat + 1, lon);
            let cv = point(lat + 1, lon + 1);
            let dv = point(lat, lon + 1);
            let t = 0.7 + ((elevation + 200.0) / 400.0).clamp(0.0, 1.0) as f32 * 0.5;
            // The orbital view now shows the same seas and biomes as the map.
            let class = crate::universe::planet_class::class_of(generator.seed()).id;
            let color = if matches!(class, 41 | 42) {
                let band = (direction.y * 46.0 + direction.x * 1.5).sin() as f32 * 0.10;
                let base = if class == 41 {
                    [0.64, 0.46, 0.30]
                } else {
                    [0.24, 0.55, 0.66]
                };
                base.map(|v| (v + band).clamp(0.0, 1.0))
            } else {
                liquid.and_then(crate::universe::liquid::get).map_or_else(
                    || {
                        let p = direction * radius_m;
                        generator.biome_at(Vec3d::new(p.x, p.y, p.z)).color_rgb()
                    },
                    |l| l.rgb,
                )
            };
            // Shared corner colours interpolate across triangles instead of
            // painting one unrelated biome colour over each huge orbital tile.
            let first = mesh.vertices.len() as u32;
            for (position, h, wet, dir) in [(a, elevation, liquid, direction), bv, cv, dv] {
                let tint = if matches!(class, 41 | 42) {
                    color.map(|v| v * t)
                } else {
                    orbital_ground_color(generator, radius_m, h, wet, dir)
                };
                mesh.vertices.push(Vertex {
                    position: position.to_array(),
                    color: tint,
                    uv_pat: [0.0; 4],
                });
            }
            mesh.indices
                .extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    mesh
}

/// At global scale local floor patches are subpixel. Use regional climate
/// colours for living worlds while preserving the real sampled sea mask.
fn orbital_ground_color(
    generator: &PlanetGenerator,
    radius: f64,
    elevation: f64,
    liquid: Option<u16>,
    d: DVec3,
) -> [f32; 3] {
    if let Some(water) = liquid.and_then(crate::universe::liquid::get) {
        return water.rgb;
    }
    if crate::universe::formation::is_flesh_world(generator.seed()) {
        let ridge = crate::universe::planet::value_noise(
            generator.seed(),
            0x4f53_5349,
            Vec3d::new(d.x, d.y, d.z),
            8.5,
        );
        return if ridge > 0.42 {
            [0.86, 0.82, 0.72]
        } else {
            [0.58, 0.14, 0.19]
        };
    }
    let p = d * radius;
    let biome = generator.biome_at(Vec3d::new(p.x, p.y, p.z));
    if !crate::universe::ecology::biosphere(generator.seed()) {
        return biome.color_rgb();
    }
    let n = crate::universe::planet::value_noise(
        generator.seed(),
        0x4f52_4249,
        Vec3d::new(d.x, d.y, d.z),
        3.8,
    );
    let dryness = ((n + 0.2) * 0.9).clamp(0.0, 1.0) as f32;
    let temp = crate::universe::planet::Planet::atmosphere_from_seed(generator.seed())
        .surface_temperature_k
        - d.y.abs().powf(1.6) * 18.0
        - elevation.max(0.0) * 0.0045;
    let ice = ((276.0 - temp) / 6.0).clamp(0.0, 1.0) as f32;
    [0, 1, 2].map(|i| {
        let ground = [0.14, 0.29, 0.15][i] * (1.0 - dryness) + [0.48, 0.39, 0.23][i] * dryness;
        ground * (1.0 - ice) + [0.74, 0.82, 0.88][i] * ice
    })
}

pub fn orbit_ship(game: &Game) -> Mesh {
    let mut mesh = Mesh::default();
    let radial = game.ship.normalize();
    let altitude = (game.ship.length() - game.planet.radius_m).max(0.0);
    let position = (radial * (6.3 + 1.5 * (1.0 + altitude / 500.0).ln())).as_vec3();
    let up = radial.as_vec3();
    let reference = if up.z.abs() > 0.95 { Vec3::X } else { Vec3::Z };
    let east = reference.cross(up).normalize();
    let north = up.cross(east).normalize();
    let rotation = Mat3::from_cols(east, up, north) * Mat3::from_rotation_y(game.yaw as f32);
    add_ship(&mut mesh, position, rotation, 0.35);
    if let Some(grid) = game
        .mothership
        .as_ref()
        .filter(|g| super::ship_art::has_new_layout(g))
    {
        const MODEL_SCALE: f32 = 0.012;
        let center = grid.hull_center();
        let height = (center.length() - game.planet.radius_m).max(0.0);
        let at = (center.normalize() * (6.3 + 1.5 * (1.0 + height / 500.0).ln())).as_vec3();
        let frame = Mat3::from_cols(
            grid.frame.0.as_vec3(),
            grid.frame.1.as_vec3(),
            grid.frame.2.as_vec3(),
        );
        let place = |p: Vec3| at + frame * (p * MODEL_SCALE);
        super::ship_art::orbital_model(&mut mesh, grid.half_sizes, &place);
        // Pulled in and enlarged: at true scale they would be single pixels.
        add_asteroids(&mut mesh, game, |center, p| at + center.as_vec3() * 0.005 + p.as_vec3() * 0.018);
    }
    mesh
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_cells_are_not_drawn() {
        use glam::DVec3;
        let grid = crate::voxel::ship_grid::ShipGrid::docked_hull(
            DVec3::ZERO,
            (DVec3::X, DVec3::Y, DVec3::Z),
        );
        let bare = super::super::ship_art::Trophies::default();
        let mesh = super::mothership_local(&grid, &bare);
        let home = super::super::ship_art::Trophies { worlds: vec![1, 2], greenhouse: true, ..Default::default() };
        assert!(super::mothership_local(&grid, &home).vertices.len() > mesh.vertices.len(), "expeditions show aboard");
        let inside = mesh.vertices.iter().filter(|v| {
            let [x, y, z] = v.position;
            (y + 3.0).abs() < 0.01 && x > 2.01 && x < 2.99 && z > 21.01 && z < 21.99
        });
        assert_eq!(inside.count(), 0);
    }

    #[test]
    fn detailed_ssto_mesh_is_finite_and_stays_compact() {
        let mut mesh = super::Mesh::default();
        super::add_ship(&mut mesh, glam::Vec3::ZERO, glam::Mat3::IDENTITY, 1.0);
        assert!(!mesh.vertices.is_empty());
        for vertex in &mesh.vertices {
            let p = glam::Vec3::from_array(vertex.position);
            assert!(p.is_finite());
            assert!(p.x.abs() < 2.4 && p.y.abs() < 1.5 && p.z.abs() < 2.9);
        }
    }
    use super::*;
    use crate::universe::planet::Planet;
    #[test]
    fn coarse_mesh_preserves_cell_extent_and_radial_normals() {
        let grid = crate::voxel::cubesphere::Grid::new(5_000_000.0);
        let pos = grid.chunk(DVec3::X * 5_000_000.0);
        let mut chunk = ChunkData::empty();
        chunk.set(28, 12, 20, Voxel::BASALT);
        let chunks = HashMap::from([(pos, Arc::new(chunk))]);
        let origin = grid.chunk_point(pos, 28.0, 12.0, 20.0);
        // At +X on a spherical planet, X is up, not Y.
        let basis = (DVec3::Y, DVec3::X, -DVec3::Z);
        let mut mesh = crate::voxel::vertex::TexturedMesh::default();
        let mut liquid = crate::voxel::vertex::TexturedMesh::default();
        push_coarse_chunk(
            &mut mesh,
            &mut liquid,
            grid,
            pos,
            &chunks,
            origin,
            basis,
            &crate::rendering::blocks_registry::DynamicBlockRegistry::load_default(),
        );
        assert_eq!(mesh.vertices.len(), 24);
        let points = || mesh.vertices.iter().map(|v| Vec3::from_array(v.position));
        let min = points().fold(Vec3::splat(f32::INFINITY), Vec3::min);
        let max = points().fold(Vec3::splat(f32::NEG_INFINITY), Vec3::max);
        let size = max - min;
        assert!(
            (size - Vec3::splat(2.0)).abs().max_element() < 0.05,
            "{size:?}"
        );
        for vertex in &mesh.vertices {
            let n = Vec3::from_array(vertex.normal);
            assert!((n.length() - 1.0).abs() < 1e-3);
            assert!(n.abs().max_element() > 0.999, "{n:?}");
        }
    }

    #[test]
    fn a_near_hill_is_painted_over_a_tower_behind_it() {
        let mut mesh = crate::voxel::vertex::TexturedMesh::default();
        for x in [300.0, 100.0, 200.0] {
            for k in 0..3 {
                mesh.vertices.push(crate::voxel::vertex::VoxelVertex { position: [x + k as f32, 0.0, 0.0], normal: [0.0, 1.0, 0.0], uv: [0.0; 2], texture_index: 0, ao_light: 1.0 });
            }
        }
        mesh.indices = (0..9).collect();
        slot_silhouettes(&mut mesh, 6, Vec3::ZERO);
        assert_eq!(mesh.indices, [0, 1, 2, 6, 7, 8, 3, 4, 5]);
    }

    #[test]
    fn far_ring_covers_all_quadrants_with_only_short_seam_skirts() {
        let game = Game::new(Planet::generate(12345, 0), 12345);
        let mesh = far_terrain(
            &game.generator,
            game.planet.radius_m,
            game.astronaut,
            game.astronaut,
            game.basis(),
            &HashMap::new(),
            &crate::rendering::blocks_registry::DynamicBlockRegistry::load_default(),
        );
        for sx in [-1.0, 1.0] {
            for sz in [-1.0, 1.0] {
                assert!(mesh
                    .vertices
                    .iter()
                    .any(|v| v.position[0] * sx > 200.0 && v.position[2] * sz > 200.0));
            }
        }
        for face in mesh.vertices.chunks_exact(4) {
            // The upper edge must be on the actual spherical exterior; the
            // lower one there too, or on a seam skirt of 32 m at most (a
            // 240-meter one once stood out as a wall).
            for (i, v) in face.iter().enumerate() {
                let p = game.astronaut
                    + game.basis().0 * f64::from(v.position[0])
                    + game.basis().1 * f64::from(v.position[1])
                    + game.basis().2 * f64::from(v.position[2]);
                let depth = game.generator.surface_radius(Vec3d::new(p.x, p.y, p.z), game.planet.radius_m) - p.length();
                assert!(depth > -0.01 && depth < if i < 2 { 0.01 } else { 40.0 }, "corner {i} hangs {depth:.2} m");
            }
        }
    }
    #[test]
    fn globe_and_character_have_nonempty_geometry() {
        let game = Game::new(Planet::generate(12, 0), 5);
        assert_eq!(
            globe(&game.generator, game.planet.radius_m).indices.len(),
            64 * 128 * 6
        );
        assert!(!characters(&game, game.astronaut, game.basis())
            .indices
            .is_empty());
        assert!(!orbit_ship(&game).indices.is_empty());
    }


    #[test]
    fn far_ring_raises_v9_wonders_above_the_horizon() {
        use crate::universe::{formation::V9_MARKER, landmarks_v9};
        let generator = PlanetGenerator::new(V9_MARKER | 0x5eed);
        let radius = 2_000_000.0;
        let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
        let site = (0..400)
            .flat_map(|k| {
                let t = k as f64 * 0.37;
                let at = DVec3::new(t.cos(), t.sin(), 0.3 + (k as f64 * 0.11).sin() * 0.5).normalize() * radius;
                landmarks_v9::sites_within(&generator, radius, at, 2_000.0)
            })
            .find(|s| s.def().size >= 60.0 && !s.silhouette().is_empty())
            .expect("a tall v9 wonder somewhere");
        let up = site.center.normalize();
        let side = up.cross(DVec3::Z).normalize();
        let player = site.center + side * 900.0 + up * 10.0;
        let basis = (side, up.cross(side), up);
        let mut mesh = crate::voxel::vertex::TexturedMesh::default();
        push_wonder_silhouettes(&mut mesh, &generator, radius, player, player, basis, &HashMap::new(), &registry);
        assert!(!mesh.indices.is_empty(), "{} has no far silhouette", site.def().name);
        let ground = site.center.length();
        let peak = mesh
            .vertices
            .iter()
            .map(|v| {
                assert!(v.position.iter().all(|c| c.is_finite()));
                (player + basis.0 * f64::from(v.position[0]) + basis.1 * f64::from(v.position[1]) + basis.2 * f64::from(v.position[2])).length()
            })
            .fold(f64::MIN, f64::max);
        assert!(peak > ground + 10.0, "{}: silhouette peaks {:.1} m above ground", site.def().name, peak - ground);
        // A v8 world draws none.
        let mut v8 = crate::voxel::vertex::TexturedMesh::default();
        let old = PlanetGenerator::new(0xA378_0000_0000_5eed);
        push_wonder_silhouettes(&mut v8, &old, radius, player, player, basis, &HashMap::new(), &registry);
        assert!(v8.indices.is_empty());
    }

    #[test]
    #[ignore = "timing probe: far ring over open sea on v9 worlds"]
    fn probe_far_ring_over_sea() {
        let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
        let mut tried = 0;
        for seed in 0..60_u64 {
            let mut planet = Planet::generate(seed * 7919 + 3, 0);
            planet.seed = (planet.seed & 0x0000_ffff_ffff_ffff) | 0xA379_0000_0000_0000;
            let generator = PlanetGenerator::new(planet.seed);
            let radius = planet.radius_m;
            if generator.sea().is_none() {
                continue;
            }
            // First sea point along a meridian.
            let Some(dir) = (0..200).map(|k| DVec3::new((k as f64 * 0.031).cos(), (k as f64 * 0.031).sin(), 0.2).normalize())
                .find(|d| generator.liquid_over(crate::core::math::Vec3d::new(d.x, d.y, d.z), radius).is_some()) else { continue };
            let at = dir * radius;
            let basis = (DVec3::X, DVec3::Y, DVec3::Z);
            let t = std::time::Instant::now();
            let mesh = far_terrain(&generator, radius, at, at, basis, &HashMap::new(), &registry);
            let first = t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let _ = far_terrain(&generator, radius, at + dir.cross(DVec3::Z).normalize() * 200.0, at, basis, &HashMap::new(), &registry);
            let second = t.elapsed().as_secs_f64();
            eprintln!("seed {seed} r {radius:.0}: sea far ring {first:.2} s, moved 200 m {second:.2} s, {} idx", mesh.indices.len());
            tried += 1;
            if tried >= 6 {
                break;
            }
        }
    }

    #[test]
    #[ignore = "stress probe: far ring on many worlds, reports slow or hung builds"]
    fn probe_far_ring_never_hangs() {
        let registry = std::sync::Arc::new(crate::rendering::blocks_registry::DynamicBlockRegistry::load_default());
        for seed in 0..40_u64 {
            let mut planet = Planet::generate(seed * 7919 + 3, 0);
            planet.seed = (planet.seed & 0x0000_ffff_ffff_ffff) | 0xA378_0000_0000_0000;
            let game = Game::new(planet, seed);
            let (generator_seed, radius, at, basis) = (game.planet.seed, game.planet.radius_m, game.astronaut, game.basis());
            let registry = registry.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let generator = PlanetGenerator::new(generator_seed);
                let started = std::time::Instant::now();
                let mesh = far_terrain(&generator, radius, at, at, basis, &HashMap::new(), &registry);
                let _ = tx.send((started.elapsed().as_secs_f64(), mesh.indices.len()));
            });
            match rx.recv_timeout(std::time::Duration::from_secs(30)) {
                Ok((s, n)) => eprintln!("seed {seed} planet {generator_seed:x} r {radius:.0}: {s:.2} s, {n} idx"),
                Err(_) => panic!("far ring hung > 30 s on seed {seed} planet {generator_seed:x} at {at:?}"),
            }
        }
    }

    #[test]
    fn far_ring_holds_both_lod_bands_and_stays_finite() {
        let game = Game::new(Planet::generate(12, 0), 5);
        let mesh = far_terrain(
            &game.generator,
            game.planet.radius_m,
            game.astronaut,
            game.astronaut,
            game.basis(),
            &HashMap::new(),
            &crate::rendering::blocks_registry::DynamicBlockRegistry::load_default(),
        );
        assert!(!mesh.indices.is_empty(), "far ring produced no geometry");
        assert!(mesh
            .vertices
            .iter()
            .all(|v| v.position.iter().all(|c| c.is_finite())));
        // Its reach must stay past the streamed chunk neighborhood by config.
        use crate::voxel::lod;
        const { assert!(lod::FAR_RING_INNER_M > 2.0 * lod::CHUNK_METERS) };
    }

    #[test]
    #[ignore = "timing probe: orbital globe build cost per worldgen version"]
    fn probe_globe_cost() {
        use crate::universe::star_system::StarSystem;
        for (version, class) in [(7u8, 0u8), (8, 1), (8, 9), (8, 13), (8, 34), (8, 50)] {
            let planet = (0..3000u64)
                .flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x6B), version, false).planets)
                .find(|p| p.landable() && (class == 0 || p.class().id == class))
                .unwrap();
            let generator = PlanetGenerator::new(planet.seed);
            let t = std::time::Instant::now();
            let _ = globe_detailed(&generator, planet.radius_m, 96);
            let detailed = t.elapsed();
            let t = std::time::Instant::now();
            let _ = globe(&generator, planet.radius_m);
            println!("GLOBE v{version} class {:>2}: detailed {detailed:?}, globe {:?}", planet.class().id, t.elapsed());
        }
    }

    #[test]
    fn far_ring_shows_distant_mineral_spires_on_v8_crystal_worlds() {
        use crate::universe::star_system::StarSystem;
        let planet = (0..6000u64)
            .flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x4D49), 8, false).planets)
            .find(|p| p.class().id == 55 && !crate::universe::formation::is_flesh_world(p.seed))
            .expect("a v8 crystal-needle world");
        let game = Game::new(planet, 5);
        let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
        let build = |at: DVec3| {
            let started = std::time::Instant::now();
            let mesh = far_terrain(&game.generator, game.planet.radius_m, at, at, game.basis(), &HashMap::new(), &registry);
            (mesh, started.elapsed())
        };
        let (_, warm) = build(game.astronaut);
        let (with, elapsed) = build(game.astronaut);
        let t = std::time::Instant::now();
        let _ = crate::universe::minerals::discover_tall_cached(&game.generator, game.planet.radius_m, game.astronaut, lod::FAR_RING_OUTER_M, 9.0);
        println!("FAR cold {warm:?}, warm {elapsed:?}, silhouettes search {:?}", t.elapsed());
        let spires = crate::universe::minerals::discover_tall(
            &game.generator,
            game.planet.radius_m,
            game.astronaut,
            lod::FAR_RING_OUTER_M,
            9.0,
        );
        assert!(!spires.is_empty(), "no tall features within 512 m");
        let body = registry.get(spires[0].body_block()).texture_index;
        assert!(
            with.vertices.iter().any(|v| v.texture_index == body),
            "silhouette texture missing from the far ring"
        );
        assert!(with.vertices.iter().all(|v| v.position.iter().all(|c| c.is_finite())));
        println!("FAR ring with silhouettes built in {elapsed:?}, {} spires", spires.len());
        use crate::voxel::lod;
    }

    /// A reduced chunk next to ground one metre lower must keep the wall
    /// between them, or the sky shows through a strip of the step.
    #[test]
    fn reduced_chunk_keeps_the_wall_over_a_lower_neighbour() {
        let ground = |top: usize| {
            let mut c = ChunkData::empty();
            for i in 0..CHUNK_SIZE * CHUNK_SIZE * top {
                c.set(i % CHUNK_SIZE, i / CHUNK_SIZE % CHUNK_SIZE, i / CHUNK_SIZE / CHUNK_SIZE, Voxel::BASALT);
            }
            Arc::new(c)
        };
        let radius = 500_000.0;
        let generator = PlanetGenerator::new(5);
        let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
        let pos = crate::voxel::cubesphere::Grid::new(radius).chunk(DVec3::Y * radius);
        let walls = |lower: usize| {
            let mut chunks: HashMap<ChunkPos, Arc<ChunkData>> = HashMap::new();
            for (dx, dy, dz) in (0..27).map(|i| (i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1)) {
                let top = match dz { 0 => if dx == 1 { lower } else { 10 }, -1 => CHUNK_SIZE, _ => 0 };
                chunks.insert(ChunkPos::new(pos.x + dx, pos.y + dy, pos.z + dz), ground(top));
            }
            let center = crate::voxel::cubesphere::Grid::new(radius).chunk_center(pos);
            let up = center.normalize();
            let east = up.any_orthonormal_vector();
            let (mesh, _) = chunk_textured_mesh(&chunks, &pos, center, (east, up, up.cross(east)), &registry, true, (&generator, radius));
            mesh.vertices.iter().filter(|v| v.normal[1].abs() < 0.5).count() / 4
        };
        assert_eq!(walls(10), 0, "level ground needs no seam wall");
        assert_eq!(walls(9), CHUNK_SIZE / 2, "one row of cells closes the step");
    }
}

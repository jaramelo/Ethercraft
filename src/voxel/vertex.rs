//! GPU-ready voxels: block data becomes real graphics through this vertex
//! format. Each vertex carries its position, the face normal for shading, its
//! per-meter texture coordinates, the layer index into the procedural
//! `texture_2d_array` and an ambient-occlusion light factor.
//!
//! Total stride is 40 bytes, tightly packed (12 + 12 + 8 + 4 + 4).
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct VoxelVertex {
    /// Position local 3D to the rebased camera origin (f32 after f64 rebase).
    pub position: [f32; 3],
    /// Face normal, for the diffuse term in the shader (ex: `[0.0, 1.0, 0.0]`).
    pub normal: [f32; 3],
    /// Texture coordinates in meters, so one tile spans 2 m and face quads
    /// merged by greedy meshing keep seamless tiling.
    pub uv: [f32; 2],
    /// Layer index into the texture array (ex: 0 = titânio riscado).
    pub texture_index: u32,
    /// Ambient occlusion / face shade in 0..=1; corners darken toward edges.
    pub ao_light: f32,
}

impl VoxelVertex {
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        use std::mem;
        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<Self>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Uint32,
                },
                wgpu::VertexAttribute {
                    offset: 36,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// A mesh composed of [`VoxelVertex`] data: the greedy mesher output converted
/// to triangles the GPU understands.
#[derive(Default)]
pub struct TexturedMesh {
    pub vertices: Vec<VoxelVertex>,
    pub indices: Vec<u32>,
}

impl TexturedMesh {
    /// Push one axis-aligned rectangular face. `points` are the four corners
    /// in winding order; `u_size`/`v_size` span the face in meters.
    pub fn face(
        &mut self,
        points: [[f32; 3]; 4],
        normal: [f32; 3],
        u_size: f32,
        v_size: f32,
        texture_index: u32,
        ao: [f32; 4],
    ) {
        let start = self.vertices.len() as u32;
        let uvs = [[0.0, 0.0], [u_size, 0.0], [u_size, v_size], [0.0, v_size]];
        for (i, position) in points.into_iter().enumerate() {
            self.vertices.push(VoxelVertex {
                position,
                normal,
                uv: uvs[i],
                texture_index,
                ao_light: ao[i],
            });
        }
        // Anisotropy fix: split along the diagonal that joins the two brighter
        // corners, or dark triangular blotches appear on uneven occlusion.
        if ao[0] + ao[2] >= ao[1] + ao[3] {
            self.indices.extend_from_slice(&[
                start,
                start + 1,
                start + 2,
                start,
                start + 2,
                start + 3,
            ]);
        } else {
            self.indices.extend_from_slice(&[
                start + 1,
                start + 2,
                start + 3,
                start + 1,
                start + 3,
                start,
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_is_tightly_packed() {
        assert_eq!(std::mem::size_of::<VoxelVertex>(), 40);
        // 12 + 12 + 8 + 4 + 4.
        let v = VoxelVertex {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.5, 1.5],
            texture_index: 7,
            ao_light: 0.75,
        };
        assert_eq!(v.texture_index, 7);
        assert_eq!(v.position[1], 2.0);
    }

    #[test]
    fn face_pushes_six_indices_and_meter_uvs() {
        let mut mesh = TexturedMesh::default();
        mesh.face(
            [
                [0.0, 1.0, 0.0],
                [2.0, 1.0, 0.0],
                [2.0, 1.0, 3.0],
                [0.0, 1.0, 3.0],
            ],
            [0.0, 1.0, 0.0],
            1.0,
            1.5,
            3,
            [1.0; 4],
        );
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.indices, vec![0, 1, 2, 0, 2, 3]);
        assert_eq!(mesh.vertices[1].uv, [1.0, 0.0]);
        assert_eq!(mesh.vertices[3].uv, [0.0, 1.5]);
        assert!(mesh.vertices.iter().all(|v| v.ao_light.is_finite()));
    }

    #[test]
    fn quad_face_lod_order_is_stable() {
        // Two faces get pushed in the same order every run: the merged index
        // stream is deterministic by construction (greedy traversal order).
        let mut mesh = TexturedMesh::default();
        for i in 0..2 {
            let d = i as f32 * 2.0;
            mesh.face(
                [
                    [d, 1.0, 0.0],
                    [d + 1.0, 1.0, 0.0],
                    [d + 1.0, 1.0, 1.0],
                    [d, 1.0, 1.0],
                ],
                [0.0, 1.0, 0.0],
                1.0,
                1.0,
                3 + i,
                [1.0 - 0.1 * i as f32; 4],
            );
        }
        assert_eq!(mesh.vertices.len(), 8);
        assert_eq!(mesh.indices.len(), 12);
        assert_eq!(mesh.indices[0], 0);
        assert_eq!(mesh.vertices[4].texture_index, 4);
    }
}

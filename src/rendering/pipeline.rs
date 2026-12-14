use crate::{
    core::math::Vec3d,
    voxel::{chunk::VOXEL_SIZE_M, mesher::Quad},
};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
};

/// Export chunk-local geometry for inspection in any OBJ viewer. This is not a
/// wgpu render pipeline and deliberately emits no global-space f32 positions.
pub fn export_obj(path: &Path, quads: &[Quad]) -> io::Result<()> {
    let mut output = BufWriter::new(File::create(path)?);
    writeln!(output, "# Aether-Voxel chunk mesh; units: meters")?;
    for (index, quad) in quads.iter().enumerate() {
        let axis = quad
            .normal
            .iter()
            .position(|&n| n != 0)
            .expect("quad has normal");
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let mut coords = [[0.0_f64; 3]; 4];
        for (vertex, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
            coords[vertex] = quad
                .origin
                .map(|coordinate| coordinate as f64 * VOXEL_SIZE_M);
            coords[vertex][u] += du as f64 * quad.width as f64 * VOXEL_SIZE_M;
            coords[vertex][v] += dv as f64 * quad.height as f64 * VOXEL_SIZE_M;
        }
        for [x, y, z] in coords {
            writeln!(output, "v {x} {y} {z}")?;
        }
        let i = index * 4 + 1;
        writeln!(output, "usemtl block_{}", quad.material.id)?;
        if quad.normal[axis] > 0 {
            writeln!(output, "f {i} {} {} {}", i + 1, i + 2, i + 3)?;
        } else {
            writeln!(output, "f {i} {} {} {}", i + 3, i + 2, i + 1)?;
        }
    }
    output.flush()
}

// Keep the precision boundary explicit for future wgpu integration.
pub fn camera_relative(position: Vec3d, camera: Vec3d) -> [f32; 3] {
    position.relative_to(camera)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_origin_preserves_fraction() {
        assert_eq!(
            camera_relative(
                Vec3d::new(1.0e12 + 0.5, 0.0, 0.0),
                Vec3d::new(1.0e12, 0.0, 0.0)
            ),
            [0.5, 0.0, 0.0]
        );
    }
}

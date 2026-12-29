//! Persistent GPU arenas: streaming updates write into reusable ranges instead
//! of allocating/destroying driver buffers per chunk. Old meshes retain their
//! ranges until replaced; no concurrent GPU resource creation by CPU workers.
use crate::voxel::vertex::TexturedMesh;
use std::{
    collections::BTreeMap,
    ops::Range,
    sync::{Arc, Mutex},
};

struct Ranges {
    free: BTreeMap<u64, u64>,
}
impl Ranges {
    fn new(size: u64) -> Self {
        Self {
            free: BTreeMap::from([(0, size)]),
        }
    }
    fn allocate(&mut self, bytes: u64) -> Option<Range<u64>> {
        let bytes = (bytes.max(4) + 255) & !255;
        let (&offset, &size) = self.free.iter().find(|(_, size)| **size >= bytes)?;
        self.free.remove(&offset);
        if size > bytes {
            self.free.insert(offset + bytes, size - bytes);
        }
        Some(offset..offset + bytes)
    }
    fn release(&mut self, range: Range<u64>) {
        let (mut start, mut end) = (range.start, range.end);
        if let Some((&p, &len)) = self.free.range(..start).next_back() {
            if p + len == start {
                start = p;
                self.free.remove(&p);
            }
        }
        if let Some(&len) = self.free.get(&end) {
            self.free.remove(&end);
            end += len;
        }
        self.free.insert(start, end - start);
    }
}
struct Inner {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    ranges: Mutex<(Ranges, Ranges)>,
}
pub struct TerrainGpuMesh {
    lease: Option<Lease>,
    pub(crate) count: u32,
}
struct Lease {
    arena: Arc<Inner>,
    vertices: Range<u64>,
    indices: Range<u64>,
}
impl Drop for Lease {
    fn drop(&mut self) {
        let mut ranges = self.arena.ranges.lock().expect("mesh arena");
        ranges.0.release(self.vertices.clone());
        ranges.1.release(self.indices.clone());
    }
}
impl TerrainGpuMesh {
    pub fn empty() -> Self {
        Self {
            lease: None,
            count: 0,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.lease.is_none()
    }

    pub fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        self.draw_as(pass, 0);
    }
    pub fn draw_as<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, instance: u32) {
        let Some(lease) = &self.lease else { return };
        pass.set_vertex_buffer(0, lease.arena.vertices.slice(lease.vertices.clone()));
        pass.set_index_buffer(
            lease.arena.indices.slice(lease.indices.clone()),
            wgpu::IndexFormat::Uint32,
        );
        pass.draw_indexed(0..self.count, 0, instance..instance + 1);
    }
}
pub struct MeshArena {
    inner: Arc<Inner>,
}
impl MeshArena {
    pub fn new(device: &wgpu::Device, vertices_mb: u64, indices_mb: u64) -> Self {
        let (vb, ib) = (vertices_mb << 20, indices_mb << 20);
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        Self {
            inner: Arc::new(Inner {
                vertices: buffer(
                    "terrain vertex arena",
                    vb,
                    wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                ),
                indices: buffer(
                    "terrain index arena",
                    ib,
                    wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                ),
                ranges: Mutex::new((Ranges::new(vb), Ranges::new(ib))),
            }),
        }
    }
    /// Vertex megabytes in use.
    pub fn used_mb(&self) -> f64 {
        let free: u64 = self.inner.ranges.lock().expect("mesh arena").0.free.values().sum();
        (self.inner.vertices.size() - free) as f64 / f64::from(1 << 20)
    }
    pub fn upload(&self, queue: &wgpu::Queue, mesh: &TexturedMesh) -> Option<TerrainGpuMesh> {
        self.upload_as(queue, bytemuck::cast_slice(&mesh.vertices), &mesh.indices)
    }
    /// Vertices of whatever layout the caller draws them with.
    pub fn upload_as(&self, queue: &wgpu::Queue, vertices: &[u8], indices: &[u32]) -> Option<TerrainGpuMesh> {
        if indices.is_empty() {
            return Some(TerrainGpuMesh::empty());
        }
        let count = indices.len() as u32;
        let indices: &[u8] = bytemuck::cast_slice(indices);
        let mut ranges = self.inner.ranges.lock().expect("mesh arena");
        let v = ranges.0.allocate(vertices.len() as u64)?;
        let Some(i) = ranges.1.allocate(indices.len() as u64) else {
            ranges.0.release(v);
            return None;
        };
        drop(ranges);
        queue.write_buffer(&self.inner.vertices, v.start, vertices);
        queue.write_buffer(&self.inner.indices, i.start, indices);
        Some(TerrainGpuMesh {
            lease: Some(Lease {
                arena: self.inner.clone(),
                vertices: v,
                indices: i,
            }),
            count,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges_reuse_and_coalesce_after_chunk_replacement() {
        let mut r = Ranges::new(2048);
        let a = r.allocate(257).unwrap();
        let b = r.allocate(40).unwrap();
        assert_eq!(a, 0..512);
        assert_eq!(b, 512..768);
        r.release(a);
        r.release(b);
        assert_eq!(r.allocate(2048).unwrap(), 0..2048);
        assert!(r.allocate(1).is_none());
    }
}

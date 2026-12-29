//! GPU time per stage of a frame, printed when the game closes. Runs only with
//! AETHER_FRAME_LOG: vsync hides the real cost in the frame time.
use std::sync::{atomic::{AtomicU8, Ordering::*}, Arc};

pub const FEATURES: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY.union(wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
const STAGES: [&str; 5] = ["shadow", "opaque", "liquid", "film", "ui"];
const STAMPS: u32 = STAGES.len() as u32 + 1;
const BYTES: u64 = STAMPS as u64 * 8;
const IDLE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;

pub struct GpuTimer {
    set: wgpu::QuerySet,
    resolved: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// Whether the frame being encoded is measured (the last one was read).
    active: bool,
    period_ms: f64,
    samples: Vec<[f64; STAGES.len()]>,
}

pub fn wanted(adapter: &wgpu::Adapter) -> bool {
    std::env::var_os("AETHER_FRAME_LOG").is_some() && adapter.features().contains(FEATURES)
}

/// Milliseconds between neighbouring stamps; None when the clock went back.
fn stages(ticks: &[u64], period_ms: f64) -> Option<[f64; STAGES.len()]> {
    let mut out = [0.0; STAGES.len()];
    for (slot, pair) in out.iter_mut().zip(ticks.windows(2)) {
        *slot = pair[1].checked_sub(pair[0])? as f64 * period_ms;
    }
    Some(out)
}

impl GpuTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        device.features().contains(FEATURES).then(|| {
            let buffer = |usage| device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("GPU timer"), size: BYTES, usage, mapped_at_creation: false,
            });
            Self {
                set: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("GPU timer"), ty: wgpu::QueryType::Timestamp, count: STAMPS,
                }),
                resolved: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                read: buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ),
                state: Arc::new(AtomicU8::new(IDLE)),
                active: false,
                period_ms: f64::from(queue.get_timestamp_period()) / 1e6,
                samples: Vec::new(),
            }
        })
    }

    /// Stamp 0 opens the frame; stamp n closes stage n - 1.
    pub fn stamp(&mut self, encoder: &mut wgpu::CommandEncoder, index: u32) {
        if index == 0 {
            if self.state.load(Acquire) == READY {
                let ticks: Vec<u64> = self.read.slice(..).get_mapped_range().chunks_exact(8)
                    .map(|b| u64::from_le_bytes(b.try_into().expect("8 bytes"))).collect();
                self.read.unmap();
                self.state.store(IDLE, Release);
                if self.samples.len() < 18_000 {
                    self.samples.extend(stages(&ticks, self.period_ms));
                }
            }
            self.active = self.state.load(Acquire) == IDLE;
        }
        if !self.active { return }
        encoder.write_timestamp(&self.set, index);
        if index + 1 == STAMPS {
            encoder.resolve_query_set(&self.set, 0..STAMPS, &self.resolved, 0);
            encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.read, 0, BYTES);
        }
    }

    pub fn submitted(&mut self) {
        if !std::mem::take(&mut self.active) { return }
        self.state.store(WAITING, Release);
        let state = self.state.clone();
        self.read.slice(..).map_async(wgpu::MapMode::Read, move |result| {
            state.store(if result.is_ok() { READY } else { IDLE }, Release);
        });
    }
}

impl Drop for GpuTimer {
    fn drop(&mut self) {
        if self.samples.is_empty() { return }
        // The end of the run: orbit and loading would hide the walk.
        self.samples.drain(..self.samples.len().saturating_sub(300));
        let line = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
            format!("{:.2}/{:.2}", q(0.5), q(0.95))
        };
        let parts: Vec<String> = STAGES.iter().enumerate()
            .map(|(i, name)| format!("{name} {}", line(self.samples.iter().map(|s| s[i]).collect()))).collect();
        eprintln!("[GPU] last {} frames, p50/p95 ms: total {}, {}", self.samples.len(),
            line(self.samples.iter().map(|s| s.iter().sum()).collect()), parts.join(", "));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stamps_become_stage_times_and_a_reset_clock_is_dropped() {
        assert_eq!(super::stages(&[10, 20, 50, 50, 60, 100], 0.5), Some([5.0, 15.0, 0.0, 5.0, 20.0]));
        assert_eq!(super::stages(&[10, 5, 50, 50, 60, 100], 0.5), None);
    }
}

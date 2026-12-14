//! Optional real-frame capture, buffered in RAM; disk IO only on exit.
//! AETHER_FRAME_LOG=<new.csv>, AETHER_BENCHMARK_SECONDS=40 runs a reproducible
//! forward walk after a three-second warmup, without synthesizing OS input.
use std::{path::PathBuf, time::Instant};
pub struct FrameProbe {
    start: Instant,
    path: Option<PathBuf>,
    pub seconds: Option<f64>,
    samples: Vec<[f64; 9]>,
}
impl FrameProbe {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            path: std::env::var_os("AETHER_FRAME_LOG").map(PathBuf::from),
            seconds: std::env::var("AETHER_BENCHMARK_SECONDS")
                .ok()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|n| n.is_finite() && *n > 3.0),
            samples: Vec::new(),
        }
    }
    pub fn walking(&self) -> bool {
        self.seconds.is_some() && self.start.elapsed().as_secs_f64() >= 3.0
    }
    pub fn finished(&self) -> bool {
        self.seconds
            .is_some_and(|s| self.start.elapsed().as_secs_f64() >= s)
    }
    pub fn record(
        &mut self,
        frame_ms: f64,
        streaming_ms: f64,
        meshing_ms: f64,
        chunks: usize,
        distance: f64,
        diagnostics: [f64; 3],
    ) {
        if self.path.is_some() && self.samples.len() < 18_000 {
            self.samples.push([
                self.start.elapsed().as_secs_f64(),
                frame_ms,
                streaming_ms,
                meshing_ms,
                chunks as f64,
                distance,
                diagnostics[0],
                diagnostics[1],
                diagnostics[2],
            ]);
        }
    }
}
impl Drop for FrameProbe {
    fn drop(&mut self) {
        use std::io::Write;
        let Some(path) = &self.path else { return };
        let result = (|| -> std::io::Result<()> {
            let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
            writeln!(
                file,
                "elapsed_s,frame_ms,stream_main_ms,mesh_main_ms,chunks,distance_m,game_ms,receive_ms,render_ms"
            )?;
            for s in &self.samples {
                writeln!(
                    file,
                    "{:.4},{:.4},{:.4},{:.4},{:.0},{:.3},{:.4},{:.4},{:.4}",
                    s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8]
                )?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            eprintln!("Frame log failed: {e}");
        }
        let mut frames: Vec<_> = self
            .samples
            .iter()
            .filter(|s| s[0] >= 3.0)
            .map(|s| s[1])
            .collect();
        frames.sort_by(f64::total_cmp);
        if !frames.is_empty() {
            let q = |p: f64| frames[((frames.len() - 1) as f64 * p) as usize];
            let main_mesh = self.samples.iter().map(|s| s[3]).fold(0.0, f64::max);
            eprintln!("[PERF] {} frames, p50 {:.2} ms, p95 {:.2} ms, p99 {:.2} ms, max {:.2} ms; mesh-main max {:.2} ms", frames.len(),q(0.5),q(0.95),q(0.99),q(1.0),main_mesh);
        }
    }
}

use super::chunk::{ChunkData, ChunkPos};
use crate::universe::planet::PlanetGenerator;
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};

/// Finite batch generator with a bounded number of CPU workers. Results preserve
/// input order regardless of completion order. Call off the render thread.
pub fn generate_batch(
    positions: &[ChunkPos],
    generator: &PlanetGenerator,
    radius_m: f64,
) -> Vec<ChunkData> {
    if positions.is_empty() {
        return Vec::new();
    }
    let workers = thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(positions.len());
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel();
    thread::scope(|scope| {
        for _ in 0..workers {
            let tx = tx.clone();
            let next = &next;
            scope.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= positions.len() {
                    break;
                }
                if tx
                    .send((i, ChunkData::generate(positions[i], generator, radius_m)))
                    .is_err()
                {
                    break;
                }
            });
        }
        drop(tx);
        let mut results = vec![None; positions.len()];
        for (i, chunk) in rx {
            results[i] = Some(chunk);
        }
        results
            .into_iter()
            .map(|chunk| chunk.expect("worker failed to generate chunk"))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parallel_results_match_serial_order() {
        let generator = PlanetGenerator::new(5);
        let positions = [
            ChunkPos::new(-1, 0, 0),
            ChunkPos::new(0, 0, 0),
            ChunkPos::new(1, 0, 0),
        ];
        let result = generate_batch(&positions, &generator, 100.0);
        for (i, pos) in positions.into_iter().enumerate() {
            assert_eq!(result[i], ChunkData::generate(pos, &generator, 100.0));
        }
        assert!(generate_batch(&[], &generator, 100.0).is_empty());
    }
}

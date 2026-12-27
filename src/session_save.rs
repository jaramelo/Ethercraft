//! Serialize and write snapshots off the drawing thread. A flush waits only
//! during exit/explicit travel, never while walking or receiving chunks.
use crate::{game::Game, mothership_store, simulation::fluids::FluidWorld};
use std::{
    path::{Path, PathBuf},
    sync::{mpsc, OnceLock},
};
pub type Drops = Vec<([f64; 3], crate::inventory::Stack)>;
struct WriteJob {
    dir: PathBuf,
    state: mothership_store::MothershipSave,
    seed: u64,
    fluids: FluidWorld,
    drops: Drops,
    ack: Option<mpsc::Sender<bool>>,
}
static WRITER: OnceLock<mpsc::SyncSender<WriteJob>> = OnceLock::new();
static SAVE_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn last_error() -> Option<String> {
    SAVE_ERROR.lock().ok().and_then(|error| error.clone())
}

fn report(result: &std::io::Result<()>) {
    if let Ok(mut error) = SAVE_ERROR.lock() {
        *error = result.as_ref().err().map(ToString::to_string);
    }
}
/// Everything lying on the ground, including the pack left by a death.
fn ground_items(game: &Game) -> Drops {
    let mut all: Drops = game
        .dropped_items
        .iter()
        .map(|(p, s)| (p.to_array(), *s))
        .collect();
    for drop in &game.drops.items {
        all.extend(stacks(drop.position, drop.id, drop.count, drop.wear));
    }
    all
}
/// A pile, in the pieces a file can hold.
pub fn stacks(at: glam::DVec3, id: u16, mut left: u32, wear: u16) -> Drops {
    let mut all = Drops::new();
    while left > 0 {
        let count = left.min(u32::from(u16::MAX)) as u16;
        left -= u32::from(count);
        all.push((at.to_array(), crate::inventory::Stack { id, count, wear }));
    }
    all
}

/// False when a flushed save did not reach the disk.
pub fn save(game: &Game, dir: Option<&Path>, flush: bool) -> bool {
    let Some(dir) = dir else { return true };
    let Some(state) = mothership_store::snapshot(game) else {
        return true;
    };
    let sender = WRITER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<WriteJob>(8);
        std::thread::Builder::new()
            .name("session-save".into())
            .spawn(move || {
                crate::core::threads::lower_current_priority();
                while let Ok(job) = rx.recv() {
                    let result = (|| -> std::io::Result<()> {
                        mothership_store::write_snapshot(&job.state, &job.dir)?;
                        job.fluids
                            .save(&job.dir.join(format!("fluids-{:016x}.ron", job.seed)))?;
                        crate::core::save_file::write(&drops_path(&job.dir, job.seed), &job.drops)?;
                        Ok(())
                    })();
                    report(&result);
                    if let Err(error) = &result {
                        eprintln!("Save failed: {error}");
                    }
                    if let Some(ack) = job.ack {
                        let _ = ack.send(result.is_ok());
                    }
                }
            })
            .expect("snapshot writer");
        tx
    });
    let (ack, done) = mpsc::channel();
    let job = WriteJob {
        dir: dir.into(),
        state,
        seed: game.planet.seed,
        fluids: game.fluids.clone(),
        drops: ground_items(game),
        ack: flush.then_some(ack),
    };
    if flush {
        if sender.send(job).is_ok() {
            if let Ok(written) = done.recv() {
                return written;
            }
            report(&Err(std::io::Error::other(
                "O serviço de salvamento foi interrompido.",
            )));
        } else {
            report(&Err(std::io::Error::other(
                "O serviço de salvamento não está disponível.",
            )));
        }
        return false;
    }
    if sender.try_send(job).is_err() {
        eprintln!("Save queue busy; retrying at next autosave.");
    }
    true
}
pub fn drops_path(dir: &Path, planet: u64) -> std::path::PathBuf {
    dir.join(format!("items-{planet:016x}.ron"))
}

/// What lies on a planet; nothing when it was never saved.
pub fn read_drops(dir: &Path, planet: u64) -> std::io::Result<Drops> {
    let mut drops = match crate::core::save_file::read::<Drops>(&drops_path(dir, planet)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        other => other?,
    };
    drops.retain(|(p, s)| p.iter().all(|v| v.is_finite()) && s.count > 0 && crate::items::definition(s.id).is_some());
    Ok(drops)
}

pub fn load_drops(game: &mut Game, dir: Option<&Path>) {
    let Some(dir) = dir else { return };
    match read_drops(dir, game.planet.seed) {
        Ok(drops) if drops.is_empty() => {}
        Ok(drops) => game.dropped_items = drops.into_iter().map(|(p, s)| (glam::DVec3::from_array(p), s)).collect(),
        Err(error) => eprintln!("Item drops ignored: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pack_left_by_a_death_survives_save_and_load() {
        let mut game = Game::new(crate::universe::planet::Planet::generate(12, 0), 42);
        crate::rendering::window::dock_mothership(&mut game);
        game.inventory.slots[20] = crate::inventory::Stack { id: 505, count: 1, wear: 7 };
        let total: u32 = game.inventory.slots.iter().map(|s| u32::from(s.count)).sum();
        game.respawn();
        let dir = std::env::temp_dir().join(format!("aether-death-{}", std::process::id()));
        assert!(save(&game, Some(&dir), true));
        // A folder that cannot exist: under a file.
        assert!(!save(&game, Some(&drops_path(&dir, game.planet.seed).join("x")), true));
        assert!(last_error().is_some());
        let mut back = Game::new(game.planet.clone(), 42);
        load_drops(&mut back, Some(&dir));
        let found: u32 = back.dropped_items.iter().map(|(_, s)| u32::from(s.count)).sum();
        assert_eq!(found, total);
        assert!(back.dropped_items.iter().any(|(_, s)| s.id == 505 && s.wear == 7));
        let _ = std::fs::remove_dir_all(dir);
    }
}

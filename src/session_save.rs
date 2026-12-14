//! Serialize and write snapshots off the drawing thread. A flush waits only
//! during exit/explicit travel, never while walking or receiving chunks.
use crate::{game::Game, mothership_store, simulation::fluids::FluidWorld};
use std::{
    path::{Path, PathBuf},
    sync::{mpsc, OnceLock},
};
type Drops = Vec<([f64; 3], crate::inventory::Stack)>;
struct WriteJob {
    dir: PathBuf,
    state: mothership_store::MothershipSave,
    seed: u64,
    fluids: FluidWorld,
    drops: Drops,
    ack: Option<mpsc::Sender<()>>,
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
pub fn save(game: &Game, dir: Option<&Path>, flush: bool) {
    let Some(dir) = dir else { return };
    let Some(state) = mothership_store::snapshot(game) else {
        return;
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
                        let path = job.dir.join(format!("items-{:016x}.ron", job.seed));
                        crate::core::save_file::write(&path, &job.drops)?;
                        Ok(())
                    })();
                    report(&result);
                    if let Err(error) = result {
                        eprintln!("Save failed: {error}");
                    }
                    if let Some(ack) = job.ack {
                        let _ = ack.send(());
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
        drops: game
            .dropped_items
            .iter()
            .map(|(p, s)| (p.to_array(), *s))
            .collect(),
        ack: flush.then_some(ack),
    };
    if flush {
        if sender.send(job).is_ok() {
            if done.recv().is_err() {
                report(&Err(std::io::Error::other(
                    "O serviço de salvamento foi interrompido.",
                )));
            }
        } else {
            report(&Err(std::io::Error::other(
                "O serviço de salvamento não está disponível.",
            )));
        }
    } else if sender.try_send(job).is_err() {
        eprintln!("Save queue busy; retrying at next autosave.");
    }
}
pub fn load_drops(game: &mut Game, dir: Option<&Path>) {
    let Some(dir) = dir else { return };
    let path = dir.join(format!("items-{:016x}.ron", game.planet.seed));
    match crate::core::save_file::read::<Drops>(&path) {
        Ok(drops) => {
            game.dropped_items = drops
                .into_iter()
                .filter(|(p, s)| {
                    p.iter().all(|v| v.is_finite())
                        && s.count > 0
                        && crate::items::definition(s.id).is_some()
                })
                .map(|(p, s)| (glam::DVec3::from_array(p), s))
                .collect()
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => eprintln!("Item drops ignored: {error}"),
    }
}

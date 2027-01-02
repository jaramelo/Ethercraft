//! Scoped universe library. Only recognized saves can be loaded/trashed;
//! symlinks and arbitrary paths are rejected. Trash is reversible, no broad
//! recursive deletion and no deletion of the active writer's directory.
use std::{
    fs, io,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub seed: u64,
    pub legacy: bool,
}

/// Two games in one folder would write over each other. Holds it until the
/// file is dropped; a disk without locks lets everybody in.
pub fn claim(root: &Path) -> io::Result<fs::File> {
    fs::create_dir_all(root)?;
    let file = fs::File::create(root.join("em-uso.lock"))?;
    match file.try_lock() {
        Err(fs::TryLockError::WouldBlock) => Err(io::Error::new(io::ErrorKind::ResourceBusy, "O jogo já está aberto com esta pasta de mundos. Feche a outra janela primeiro.")),
        _ => Ok(file),
    }
}

pub fn entries(root: &Path) -> Vec<Entry> {
    let mut list = Vec::new();
    if let Ok(Some(save)) = crate::mothership_store::load(root) {
        list.push(Entry {
            path: root.into(),
            seed: save.master_seed.unwrap_or(0),
            legacy: true,
        });
    }
    if let Ok(dirs) = fs::read_dir(root.join("universes")) {
        for dir in dirs.flatten() {
            let Ok(kind) = dir.file_type() else {
                continue;
            };
            if !kind.is_dir()
                || kind.is_symlink()
                || !dir.file_name().to_string_lossy().starts_with("universe-")
            {
                continue;
            }
            let contained = fs::canonicalize(dir.path())
                .ok()
                .zip(fs::canonicalize(root).ok())
                .is_some_and(|(path, base)| {
                    path.parent() == Some(base.join("universes").as_path())
                });
            if !contained {
                continue;
            }
            if let Ok(Some(save)) = crate::mothership_store::load(&dir.path()) {
                list.push(Entry {
                    path: dir.path(),
                    seed: save.master_seed.unwrap_or(0),
                    legacy: false,
                });
            }
        }
    }
    list.sort_by_key(|e| e.seed);
    list
}
pub fn create(root: &Path, seed: u64) -> io::Result<PathBuf> {
    let base = root.join("universes");
    fs::create_dir_all(&base)?;
    let path = base.join(format!("universe-{seed:016x}"));
    fs::create_dir(&path)?;
    Ok(path)
}
pub fn validated(root: &Path, path: &Path) -> io::Result<Entry> {
    let target = fs::canonicalize(path)?;
    entries(root)
        .into_iter()
        .find(|e| fs::canonicalize(&e.path).is_ok_and(|p| p == target))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Universo fora da biblioteca ou save inválido",
            )
        })
}
pub fn select(root: &Path, path: &Path) -> io::Result<()> {
    let entry = validated(root, path)?;
    let id = if entry.legacy {
        "legacy".into()
    } else {
        entry
            .path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    };
    fs::write(root.join("active-universe.txt"), id)
}
pub fn active(root: &Path) -> PathBuf {
    if let Ok(id) = fs::read_to_string(root.join("active-universe.txt")) {
        if id == "legacy" {
            return root.into();
        }
        if id.starts_with("universe-") && !id.contains(['/', '\\', ':']) {
            let path = root.join("universes").join(id);
            if validated(root, &path).is_ok() {
                return path;
            }
        }
    }
    root.into()
}
pub fn trash(root: &Path, path: &Path, active: &Path) -> io::Result<PathBuf> {
    let entry = validated(root, path)?;
    if fs::canonicalize(active).ok() == fs::canonicalize(path).ok() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "O universo em uso está protegido. Carregue outro primeiro.",
        ));
    }
    let base = root.join(".trash");
    fs::create_dir_all(&base)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dest = base.join(format!("universe-{:016x}-{nonce}", entry.seed));
    if entry.legacy {
        // Legacy roots may also contain user files and other old seeds. Only
        // archive the recognized snapshot; never move/delete the whole root.
        fs::create_dir(&dest)?;
        fs::rename(root.join("mothership.ron"), dest.join("mothership.ron"))?;
        // Its rotated backups go too, or the save loader would revive it from them.
        for backup in ["mothership.ron.bak", "mothership.ron.bak2"] {
            if root.join(backup).exists() {
                fs::rename(root.join(backup), dest.join(backup))?;
            }
        }
        fs::write(dest.join("RESTORE.txt"),"Registro legado arquivado. Deltas e arquivos auxiliares permanecem na pasta original para evitar perda de outros mundos. Restaure mothership.ron manualmente para recuperar.")?;
    } else {
        fs::rename(&entry.path, &dest)?;
    }
    Ok(dest)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_isolates_universes_protects_active_and_trashes_only_selected_save() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = PathBuf::from(format!("target/library-test-{nonce}"));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("user-notes.txt"), "preserve").unwrap();
        let nav = crate::navigation::MothershipNavigationController::new(42);
        let mut game = crate::game::Game::new(nav.planets()[0].clone(), 42);
        crate::rendering::window::dock_mothership(&mut game);
        game.park_in_orbit();
        let save = crate::mothership_store::snapshot(&game).unwrap();
        let a = create(&root, 42).unwrap();
        let b = create(&root, 43).unwrap();
        crate::mothership_store::write_snapshot(&save, &a).unwrap();
        crate::mothership_store::write_snapshot(&save, &b).unwrap();
        assert_eq!(entries(&root).len(), 2);
        select(&root, &a).unwrap();
        assert_eq!(active(&root), a);
        assert!(trash(&root, &a, &a).is_err());
        assert!(a.join("mothership.ron").exists());
        let archived = trash(&root, &b, &a).unwrap();
        assert!(!b.exists() && archived.join("mothership.ron").exists());
        assert!(root.join("user-notes.txt").exists());
        assert_eq!(entries(&root).len(), 1);
        assert!(trash(&root, Path::new("Cargo.toml"), &a).is_err());
        // Legacy root save: its rotated backups leave with it.
        crate::mothership_store::write_snapshot(&save, &root).unwrap();
        crate::mothership_store::write_snapshot(&save, &root).unwrap();
        assert!(root.join("mothership.ron.bak").exists());
        let legacy = entries(&root).into_iter().find(|e| e.legacy).expect("legacy entry").path;
        let archived = trash(&root, &legacy, &a).unwrap();
        assert!(archived.join("mothership.ron.bak").exists());
        assert!(!root.join("mothership.ron.bak").exists());
        assert!(entries(&root).iter().all(|e| !e.legacy));
    }
    #[test]
    fn one_game_at_a_time_holds_the_folder() {
        let root = PathBuf::from(format!("target/claim-test-{}", std::process::id()));
        let first = claim(&root).unwrap();
        assert_eq!(claim(&root).unwrap_err().kind(), io::ErrorKind::ResourceBusy);
        drop(first);
        drop(claim(&root).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unknown_paths_are_rejected() {
        let root = Path::new("target/nonexistent-library");
        assert!(validated(root, Path::new("Cargo.toml")).is_err());
    }
}

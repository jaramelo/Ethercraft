//! Small RON snapshots: sync before replacement, retain two valid generations,
//! and recover without modifying the damaged original. One writer per path.
use serde::{de::DeserializeOwned, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

fn read_one<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    ron::from_str(&fs::read_to_string(path)?)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

pub fn read<T: DeserializeOwned>(path: &Path) -> io::Result<T> {
    let mut error = match read_one(path) {
        Ok(value) => return Ok(value),
        Err(error) => error,
    };
    for suffix in [".bak", ".bak2"] {
        let backup = sibling(path, suffix);
        match read_one(&backup) {
            Ok(value) => {
                eprintln!(
                    "Recovered save from {} (primary: {error})",
                    backup.display()
                );
                return Ok(value);
            }
            Err(e)
                if error.kind() == io::ErrorKind::NotFound
                    && e.kind() != io::ErrorKind::NotFound =>
            {
                error = e
            }
            Err(_) => {}
        }
    }
    Err(error)
}

fn synced_copy(from: &Path, to: &Path) -> io::Result<()> {
    let temp = sibling(to, ".tmp");
    fs::copy(from, &temp)?;
    fs::OpenOptions::new().write(true).open(&temp)?.sync_all()?;
    fs::rename(temp, to)
}

pub fn write<T: Serialize + DeserializeOwned>(path: &Path, value: &T) -> io::Result<()> {
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::new())
        .map_err(io::Error::other)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let temp = sibling(path, ".tmp");
    let mut file = fs::File::create(&temp)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    match fs::metadata(path) {
        Ok(_) => {
            if read_one::<T>(path).is_ok() {
                let backup = sibling(path, ".bak");
                if read_one::<T>(&backup).is_ok() {
                    synced_copy(&backup, &sibling(path, ".bak2"))?;
                }
                synced_copy(path, &backup)?;
            } else {
                // Preserve damaged data for manual recovery; never rotate it
                // over a known-good backup.
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(io::Error::other)?
                    .as_nanos();
                synced_copy(path, &sibling(path, &format!(".corrupt-{stamp}")))?;
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    fs::rename(temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshots_rotate_recover_and_never_backup_corruption() {
        let root = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!(
                "save-recovery-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        let path = root.join("state.ron");
        assert_eq!(
            read::<Vec<u32>>(&path).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        for n in 1..=3 {
            write(&path, &vec![n]).unwrap();
        }
        assert_eq!(read::<Vec<u32>>(&path).unwrap(), vec![3]);
        assert_eq!(
            read_one::<Vec<u32>>(&sibling(&path, ".bak")).unwrap(),
            vec![2]
        );
        assert_eq!(
            read_one::<Vec<u32>>(&sibling(&path, ".bak2")).unwrap(),
            vec![1]
        );
        fs::write(&path, "broken(").unwrap();
        assert_eq!(read::<Vec<u32>>(&path).unwrap(), vec![2]);
        assert_eq!(fs::read_to_string(&path).unwrap(), "broken(");
        write(&path, &vec![4_u32]).unwrap();
        assert_eq!(
            read_one::<Vec<u32>>(&sibling(&path, ".bak")).unwrap(),
            vec![2]
        );
        assert!(fs::read_dir(&root).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .contains(".corrupt-")));
        fs::remove_file(&path).unwrap();
        fs::write(sibling(&path, ".bak"), "broken").unwrap();
        assert_eq!(read::<Vec<u32>>(&path).unwrap(), vec![1]);
        fs::remove_dir_all(root).unwrap();
    }
}

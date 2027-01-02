//! Append-only player edits. This is a versioned prototype format, not a database.
//! One `DeltaStore` instance owns writes to a given root; multi-process writers
//! require an OS file lock or transactional database in a later phase.
use super::{
    block::Voxel,
    chunk::{ChunkData, ChunkPos, CHUNK_SIZE, CHUNK_VOLUME},
};
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::PathBuf,
    sync::Mutex,
};

const MAGIC: &[u8; 8] = b"AETHDEL1";
const HEADER_LEN: usize = 48;
const RECORD_LEN: usize = 10;

pub struct DeltaStore {
    root: PathBuf,
    world_seed: u64,
    writes: Mutex<()>,
    /// A guest keeps the host's world only while connected.
    memory: Option<Mutex<Memory>>,
    /// Chunks asked about lately, so that one question a block is not one file a block.
    lately: Mutex<std::collections::HashMap<(u64, ChunkPos), Known>>,
}

/// What was changed in a chunk.
pub type Known = std::sync::Arc<BTreeMap<u16, Voxel>>;

type Memory = std::collections::HashMap<(u64, ChunkPos), BTreeMap<u16, Voxel>>;

impl DeltaStore {
    pub fn in_memory() -> Self {
        Self { memory: Some(Mutex::default()), ..Self::new(PathBuf::new(), 0) }
    }

    /// Every edited chunk of a planet.
    pub fn list(&self, planet_seed: u64) -> io::Result<Vec<ChunkPos>> {
        if let Some(memory) = &self.memory {
            let memory = memory.lock().map_err(|_| io::Error::other("delta store lock poisoned"))?;
            return Ok(memory.keys().filter(|k| k.0 == planet_seed).map(|k| k.1).collect());
        }
        let path = self.path(planet_seed, ChunkPos::new(0, 0, 0));
        let files = match fs::read_dir(path.parent().expect("delta path has parent")) {
            Ok(files) => files,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut out = Vec::new();
        for file in files {
            let name = file?.file_name().to_string_lossy().into_owned();
            let Some(stem) = name.strip_suffix(".delta") else { continue };
            let at: Vec<i64> = stem.split('_').filter_map(|n| n.parse().ok()).collect();
            if let [x, y, z] = at[..] {
                out.push(ChunkPos::new(x, y, z));
            }
        }
        Ok(out)
    }

    pub fn new(root: impl Into<PathBuf>, world_seed: u64) -> Self {
        Self {
            root: root.into(),
            world_seed,
            writes: Mutex::new(()), lately: Mutex::default(),
            memory: None,
        }
    }

    fn path(&self, planet_seed: u64, pos: ChunkPos) -> PathBuf {
        self.root
            .join("world-v3")
            .join(format!("{:016x}", self.world_seed))
            .join(format!("{planet_seed:016x}"))
            .join(format!("{}_{}_{}.delta", pos.x, pos.y, pos.z))
    }

    fn header(&self, planet_seed: u64, pos: ChunkPos) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER_LEN);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.world_seed.to_le_bytes());
        bytes.extend_from_slice(&planet_seed.to_le_bytes());
        for coordinate in [pos.x, pos.y, pos.z] {
            bytes.extend_from_slice(&coordinate.to_le_bytes());
        }
        bytes
    }

    /// Latest edits per voxel. Incomplete final records (e.g. crash during append)
    /// are ignored; a damaged log keeps the edits before the first bad record and
    /// a copy of the whole file is set aside as `.corrupt` (never fatal).
    /// As `load`, kept in memory until the chunk changes.
    pub fn known(&self, planet_seed: u64, pos: ChunkPos) -> io::Result<Known> {
        let _guard = self.writes.lock().map_err(|_| io::Error::other("delta store lock poisoned"))?;
        let mut lately = self.lately.lock().map_err(|_| io::Error::other("delta store lock poisoned"))?;
        if let Some(known) = lately.get(&(planet_seed, pos)) {
            return Ok(known.clone());
        }
        if lately.len() >= 512 {
            lately.clear();
        }
        let known = Known::new(self.load(planet_seed, pos)?);
        lately.insert((planet_seed, pos), known.clone());
        Ok(known)
    }

    pub fn load(&self, planet_seed: u64, pos: ChunkPos) -> io::Result<BTreeMap<u16, Voxel>> {
        if let Some(memory) = &self.memory {
            let memory = memory.lock().map_err(|_| io::Error::other("delta store lock poisoned"))?;
            return Ok(memory.get(&(planet_seed, pos)).cloned().unwrap_or_default());
        }
        let path = self.path(planet_seed, pos);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(error) => return Err(error),
        };
        Ok(self.parse(&path, &bytes, planet_seed, pos).0)
    }

    pub fn apply(&self, planet_seed: u64, pos: ChunkPos, chunk: &mut ChunkData) -> io::Result<()> {
        for (index, voxel) in self.load(planet_seed, pos)? {
            let index = index as usize;
            let x = index % CHUNK_SIZE;
            let y = index / CHUNK_SIZE % CHUNK_SIZE;
            let z = index / (CHUNK_SIZE * CHUNK_SIZE);
            chunk.set(x, y, z, voxel);
        }
        Ok(())
    }

    pub fn edit(
        &self,
        planet_seed: u64,
        pos: ChunkPos,
        xyz: [u8; 3],
        voxel: Voxel,
    ) -> io::Result<()> {
        self.edit_many(planet_seed, pos, &[(xyz, voxel)])
    }

    /// Several edits of one chunk in a single read, append and sync (the
    /// creative builder fills thousands at once). A log that grew past
    /// twice the chunk volume is rewritten compactly, latest edit per voxel.
    pub fn edit_many(&self, planet_seed: u64, pos: ChunkPos, edits: &[([u8; 3], Voxel)]) -> io::Result<()> {
        let done = self.append(planet_seed, pos, edits);
        self.lately.lock().map_err(|_| io::Error::other("delta store lock poisoned"))?.remove(&(planet_seed, pos));
        done
    }

    fn append(&self, planet_seed: u64, pos: ChunkPos, edits: &[([u8; 3], Voxel)]) -> io::Result<()> {
        if edits.iter().any(|(xyz, _)| xyz.iter().any(|&axis| axis as usize >= CHUNK_SIZE)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "voxel coordinate outside chunk",
            ));
        }
        if let Some(memory) = &self.memory {
            let mut memory = memory.lock().map_err(|_| io::Error::other("delta store lock poisoned"))?;
            let known = memory.entry((planet_seed, pos)).or_default();
            known.extend(edits.iter().map(|(xyz, v)| (ChunkData::index(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize) as u16, *v)));
            return Ok(());
        }
        let _guard = self
            .writes
            .lock()
            .map_err(|_| io::Error::other("delta store lock poisoned"))?;
        let path = self.path(planet_seed, pos);
        fs::create_dir_all(path.parent().expect("delta path has parent"))?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let (mut known, valid_len) = self.parse(&path, &bytes, planet_seed, pos);
        if valid_len < bytes.len() || bytes.is_empty() {
            file.set_len(valid_len as u64)?;
            if valid_len == 0 {
                file.seek(SeekFrom::Start(0))?;
                file.write_all(&self.header(planet_seed, pos))?;
            }
        }
        let mut out = Vec::new();
        for (xyz, voxel) in edits {
            let index = ChunkData::index(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize) as u16;
            if known.get(&index) == Some(voxel) {
                continue;
            }
            known.insert(index, *voxel);
            out.extend_from_slice(&record(index, *voxel));
        }
        if out.is_empty() {
            return Ok(());
        }
        let records = bytes.len().saturating_sub(HEADER_LEN) / RECORD_LEN + out.len() / RECORD_LEN;
        if records > CHUNK_VOLUME * 2 {
            let mut compact = self.header(planet_seed, pos);
            for (index, voxel) in &known {
                compact.extend_from_slice(&record(*index, *voxel));
            }
            // Write-then-rename: a crash mid-compaction leaves the old log intact.
            drop(file);
            let temp = path.with_extension("delta.tmp");
            let mut out = fs::File::create(&temp)?;
            out.write_all(&compact)?;
            out.sync_data()?;
            drop(out);
            return fs::rename(&temp, &path);
        }
        // No fsync per append: the OS flushes it, a process crash loses nothing
        // and a torn tail after power loss is dropped by `parse`. An fsync here
        // stalled the render thread on every block break.
        file.seek(SeekFrom::End(0))?;
        file.write_all(&out)
    }

    /// Edits up to the first damaged record and the byte length they cover.
    /// Damage beyond a torn tail sets the file aside once as `.corrupt`.
    fn parse(
        &self,
        path: &std::path::Path,
        bytes: &[u8],
        planet_seed: u64,
        pos: ChunkPos,
    ) -> (BTreeMap<u16, Voxel>, usize) {
        let mut edits = BTreeMap::new();
        if bytes.len() < HEADER_LEN
            || &bytes[..HEADER_LEN] != self.header(planet_seed, pos).as_slice()
        {
            if !bytes.is_empty() {
                set_aside(path, bytes, "invalid delta header or world identity");
            }
            return (edits, 0);
        }
        let complete = (bytes.len() - HEADER_LEN) / RECORD_LEN;
        for (n, record) in bytes[HEADER_LEN..HEADER_LEN + complete * RECORD_LEN]
            .chunks_exact(RECORD_LEN)
            .enumerate()
        {
            let index = u16::from_le_bytes([record[0], record[1]]);
            let expected = u32::from_le_bytes(record[6..10].try_into().expect("record size"));
            if index as usize >= CHUNK_VOLUME || checksum(&record[0..6]) != expected {
                set_aside(path, bytes, "corrupt voxel delta record");
                return (edits, HEADER_LEN + n * RECORD_LEN);
            }
            edits.insert(
                index,
                Voxel {
                    id: u16::from_le_bytes([record[2], record[3]]),
                    orientation: record[4],
                    state_data: record[5],
                },
            );
        }
        (edits, HEADER_LEN + complete * RECORD_LEN)
    }
}

/// Keeps the first damaged copy for inspection; later loads reuse it.
fn set_aside(path: &std::path::Path, bytes: &[u8], why: &str) {
    let copy = path.with_extension("delta.corrupt");
    if !copy.exists() {
        eprintln!("{why}: {} (copy kept as .corrupt)", path.display());
        let _ = fs::write(copy, bytes);
    }
}

fn record(index: u16, voxel: Voxel) -> [u8; RECORD_LEN] {
    let mut record = [0_u8; RECORD_LEN];
    record[0..2].copy_from_slice(&index.to_le_bytes());
    record[2..4].copy_from_slice(&voxel.id.to_le_bytes());
    record[4] = voxel.orientation;
    record[5] = voxel.state_data;
    let digest = checksum(&record[0..6]);
    record[6..10].copy_from_slice(&digest.to_le_bytes());
    record
}

fn checksum(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5_u32, |hash, &byte| {
        (hash ^ byte as u32).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static TEST_ID: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        let id = TEST_ID.fetch_add(1, Ordering::Relaxed);
        std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("delta_test_{}_{}", std::process::id(), id))
    }

    #[test]
    fn save_reload_and_apply_over_generated_terrain() {
        let root = temp_root();
        let pos = ChunkPos::new(-42, 7, 1);
        let store = DeltaStore::new(&root, 99);
        store
            .edit(123, pos, [1, 2, 3], Voxel::TITANIUM_PLATE)
            .unwrap();
        store.edit(123, pos, [1, 2, 3], Voxel::AIR).unwrap();
        let size = fs::metadata(store.path(123, pos)).unwrap().len();
        store.edit(123, pos, [1, 2, 3], Voxel::AIR).unwrap();
        assert_eq!(fs::metadata(store.path(123, pos)).unwrap().len(), size);
        let reopened = DeltaStore::new(&root, 99);
        let mut chunk = ChunkData::empty();
        chunk.set(1, 2, 3, Voxel::BASALT);
        reopened.apply(123, pos, &mut chunk).unwrap();
        assert_eq!(chunk.get(1, 2, 3), Voxel::AIR);
        assert!(reopened.load(124, pos).unwrap().is_empty());
        assert!(reopened.edit(123, pos, [32, 0, 0], Voxel::AIR).is_err());
        assert_eq!(reopened.list(123).unwrap(), [pos]);
        assert!(reopened.list(7).unwrap().is_empty());
        let guest = DeltaStore::in_memory();
        guest.edit(123, pos, [1, 2, 3], Voxel::BASALT).unwrap();
        assert_eq!((guest.load(123, pos).unwrap(), guest.list(123).unwrap()), (BTreeMap::from([(ChunkData::index(1, 2, 3) as u16, Voxel::BASALT)]), vec![pos]));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn truncated_record_recovers_before_next_append() {
        let root = temp_root();
        let pos = ChunkPos::new(0, 0, 0);
        let store = DeltaStore::new(&root, 5);
        store.edit(6, pos, [0, 0, 0], Voxel::BASALT).unwrap();
        let path = store.path(6, pos);
        OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(&[1, 2, 3])
            .unwrap();
        assert_eq!(store.load(6, pos).unwrap().len(), 1);
        store
            .edit(6, pos, [1, 0, 0], Voxel::TITANIUM_PLATE)
            .unwrap();
        assert_eq!(store.load(6, pos).unwrap().len(), 2);
        let mut bytes = fs::read(&path).unwrap();
        bytes[HEADER_LEN + RECORD_LEN + 2] ^= 1;
        fs::write(&path, &bytes).unwrap();
        // A bad record keeps the edits before it and sets the file aside.
        assert_eq!(store.load(6, pos).unwrap().len(), 1);
        assert_eq!(fs::read(path.with_extension("delta.corrupt")).unwrap(), bytes);
        store.edit(6, pos, [2, 0, 0], Voxel::BASALT).unwrap();
        assert_eq!(store.load(6, pos).unwrap().len(), 2);
        // A damaged header (or an empty leftover) starts a fresh log.
        fs::write(&path, b"garbage").unwrap();
        assert!(store.load(6, pos).unwrap().is_empty());
        store.edit(6, pos, [3, 0, 0], Voxel::BASALT).unwrap();
        assert_eq!(store.load(6, pos).unwrap().len(), 1);
        fs::write(&path, b"").unwrap();
        store.edit(6, pos, [4, 0, 0], Voxel::BASALT).unwrap();
        assert_eq!(store.load(6, pos).unwrap().len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn compaction_rewrites_through_a_temp_file() {
        let root = temp_root();
        let pos = ChunkPos::new(1, 1, 1);
        let store = DeltaStore::new(&root, 8);
        let cells: Vec<_> = (0..CHUNK_VOLUME as u32)
            .map(|i| ([(i % 32) as u8, (i / 32 % 32) as u8, (i / 1024) as u8], Voxel::BASALT))
            .collect();
        let air: Vec<_> = cells.iter().map(|(xyz, _)| (*xyz, Voxel::AIR)).collect();
        store.edit_many(8, pos, &cells).unwrap();
        store.edit_many(8, pos, &air).unwrap();
        store.edit_many(8, pos, &cells[..10]).unwrap();
        let path = store.path(8, pos);
        assert_eq!(fs::metadata(&path).unwrap().len() as usize, HEADER_LEN + CHUNK_VOLUME * RECORD_LEN);
        assert!(!path.with_extension("delta.tmp").exists());
        let edits = store.load(8, pos).unwrap();
        assert_eq!(edits.len(), CHUNK_VOLUME);
        assert_eq!(edits[&0], Voxel::BASALT);
        assert_eq!(edits[&(CHUNK_VOLUME as u16 - 1)], Voxel::AIR);
        fs::remove_dir_all(root).unwrap();
    }
}

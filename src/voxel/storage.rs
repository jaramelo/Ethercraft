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
}

impl DeltaStore {
    pub fn new(root: impl Into<PathBuf>, world_seed: u64) -> Self {
        Self {
            root: root.into(),
            world_seed,
            writes: Mutex::new(()),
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
    /// are ignored; checksum failures on complete records are reported as errors.
    pub fn load(&self, planet_seed: u64, pos: ChunkPos) -> io::Result<BTreeMap<u16, Voxel>> {
        let path = self.path(planet_seed, pos);
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
            Err(error) => return Err(error),
        };
        Ok(self.parse(&bytes, planet_seed, pos)?.0)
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
        if edits.iter().any(|(xyz, _)| xyz.iter().any(|&axis| axis as usize >= CHUNK_SIZE)) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "voxel coordinate outside chunk",
            ));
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
            .open(path)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let mut known = if bytes.is_empty() {
            file.write_all(&self.header(planet_seed, pos))?;
            BTreeMap::new()
        } else {
            let (known, valid_len) = self.parse(&bytes, planet_seed, pos)?;
            if valid_len < bytes.len() {
                file.set_len(valid_len as u64)?;
            }
            known
        };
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
            file.set_len(0)?;
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&compact)?;
        } else {
            file.seek(SeekFrom::End(0))?;
            file.write_all(&out)?;
        }
        file.sync_data()
    }

    fn parse(
        &self,
        bytes: &[u8],
        planet_seed: u64,
        pos: ChunkPos,
    ) -> io::Result<(BTreeMap<u16, Voxel>, usize)> {
        if bytes.len() < HEADER_LEN
            || &bytes[..HEADER_LEN] != self.header(planet_seed, pos).as_slice()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid delta header or world identity",
            ));
        }
        let mut edits = BTreeMap::new();
        let complete = (bytes.len() - HEADER_LEN) / RECORD_LEN;
        for record in bytes[HEADER_LEN..HEADER_LEN + complete * RECORD_LEN].chunks_exact(RECORD_LEN)
        {
            let index = u16::from_le_bytes([record[0], record[1]]);
            let expected = u32::from_le_bytes(record[6..10].try_into().expect("record size"));
            if index as usize >= CHUNK_VOLUME || checksum(&record[0..6]) != expected {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "corrupt voxel delta record",
                ));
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
        Ok((edits, HEADER_LEN + complete * RECORD_LEN))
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
        bytes[HEADER_LEN + 2] ^= 1;
        fs::write(&path, bytes).unwrap();
        assert_eq!(
            store.load(6, pos).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        fs::remove_dir_all(root).unwrap();
    }
}

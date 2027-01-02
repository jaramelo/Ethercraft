//! Everything that crosses the wire, and the checks on what arrives.
use crate::{
    inventory::Stack,
    mothership_store::{MothershipSave, SavedTame},
    simulation::enemies::EnemyKind,
    stations::{Station, StationKey},
    voxel::{
        block::Voxel,
        chunk::{ChunkPos, CHUNK_SIZE, CHUNK_VOLUME},
    },
};
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub type PlayerId = u8;
pub const HOST: PlayerId = 0;
/// Everybody but the sender.
pub const ALL: PlayerId = 255;
/// Players of different builds would decode each other's messages wrongly.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), "/25");
pub const MAX_PLAYERS: usize = 16;
/// A profile carries a whole hull; nothing else comes close.
pub const MAX_MESSAGE: usize = 16 << 20;
pub const MAX_NAME: usize = 20;
const MAX_LIST: usize = 100_000;

pub type CellEdit = (ChunkPos, [u8; 3], Voxel);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Msg {
    Hello { version: String, token: [u8; 8], name: String },
    Refused(String),
    Welcome { you: PlayerId, players: Vec<(PlayerId, String)>, save: Box<MothershipSave> },
    /// `None`: the player left.
    Player(PlayerId, Option<String>),
    /// A guest needs the edits of this planet; the answer ends in `Ready`.
    Planet(u64),
    Deltas { planet: u64, pos: ChunkPos, cells: Vec<(u16, Voxel)> },
    Ready(u64),
    Edits { by: PlayerId, planet: u64, cells: Vec<CellEdit> },
    Rows { by: PlayerId, rows: Vec<(Key, Option<Row>)> },
    Chat(String),
    Clock { time_s: f64, frozen: bool },
    /// A guest slept or changed the hour.
    SetTime(f64),
    Profile(Box<MothershipSave>),
    To { to: PlayerId, by: PlayerId, deed: Deed },
    Pose(PlayerId, Pose),
    Mobs { by: PlayerId, seq: u32, planet: u64, list: Vec<Mob> },
    Drop(Drop),
    /// A guest walked over this drop.
    Grab(u64),
    /// The drop is gone; whoever is named keeps it.
    Taken(u64, Option<(PlayerId, Stack)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    Station(StationKey),
    Crop(StationKey),
    Producer(StationKey),
    Harvest(u64),
    Tame(u64, u64),
    Village(u64),
    /// Planet, biome and region.
    Fauna(u64, crate::ecomemory::PlaceId),
    Stump(StationKey),
    /// Planet and site of an installation.
    Works(u64, u64),
    /// An instrument left on the ground.
    Sensor(StationKey),
    /// A restoration station.
    Plot(StationKey),
    /// The marker of a nature reserve.
    Reserve(StationKey),
    /// Planet and outbreak of a plant disease.
    Plague(u64, u64),
    /// The planets and species made by the owner of the universe.
    Creations,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Row {
    Station(Station),
    /// Age of a crop or fill of a producer.
    Clock(f64),
    Harvest,
    Tame(SavedTame),
    Village(crate::simulation::villagers::Village),
    Fauna(crate::ecomemory::Patch),
    Stump(crate::ecomemory::Stump),
    Works(crate::automata::Works),
    Sensor(crate::sensors::Instrument),
    Plot(crate::restoration::Plot),
    Reserve(crate::reserve::Reserve),
    Plague(crate::plague::Outbreak),
    Creations(crate::universe::demiurge::Works),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drop {
    pub uid: u64,
    pub planet: u64,
    pub id: u16,
    pub count: u32,
    pub wear: u16,
    pub at: DVec3,
    pub velocity: DVec3,
    pub thrown: bool,
    /// Left by a death or a full pack: it waits until somebody takes it.
    pub kept: bool,
}

/// What others see of a player, 20 times a second.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pose {
    pub planet: u64,
    /// 0 on foot, 1 in the SSTO, 2 aboard the mothership.
    pub mode: u8,
    pub at: DVec3,
    pub velocity: DVec3,
    pub yaw: f64,
    pub pitch: f64,
    pub ship: DVec3,
    pub ship_velocity: DVec3,
    pub flags: u8,
    pub arm: f32,
    pub held: u16,
    pub suit: [u16; crate::equipment::SUIT_SLOTS],
    pub health: f32,
    pub vibration: f32,
    /// Container this player has open: nobody else may use it meanwhile.
    pub open: Option<StationKey>,
}

pub mod flag {
    pub const CROUCHED: u8 = 1;
    pub const SWIMMING: u8 = 2;
    pub const SPRINTING: u8 = 4;
    pub const PEACEFUL: u8 = 8;
    pub const SHIP_OUT: u8 = 16;
    /// Only for drawing: a gun at the eye, its reload, a raised guard.
    pub const AIMING: u8 = 32;
    pub const RELOADING: u8 = 64;
    pub const GUARDING: u8 = 128;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MobId {
    Enemy(u64),
    Animal(u64),
    Creature(u64),
    Villager(u64),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Mob {
    Enemy { uid: u64, kind: EnemyKind, at: DVec3, health: f64, windup: f32, flash: f32, phase: u8, trial: bool },
    Animal { id: u64, biome: u16, species: u64, home: DVec3, at: DVec3, heading: f64, hurt: f32, dying: f32, strike: f32, resting: f32, mind: u8 },
    Creature { key: u64, id: u16, at: DVec3, heading: DVec3, size: f64, health: f64, state: u8, clock: f64, flash: f32, aim: DVec3, tilt: (f64, f64) },
    Villager { id: u64, at: DVec3, heading: f64 },
}

impl Mob {
    pub fn id(&self) -> MobId {
        match self {
            Self::Enemy { uid, .. } => MobId::Enemy(*uid),
            Self::Animal { id, .. } => MobId::Animal(*id),
            Self::Creature { key, .. } => MobId::Creature(*key),
            Self::Villager { id, .. } => MobId::Villager(*id),
        }
    }
}

/// What one player's world does to another player or to its creatures.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Deed {
    Hit { mob: MobId, damage: f64, push: DVec3, stun: f64 },
    Harm(Harm),
    Reward { xp: u32, flags: u32 },
    /// It died or burst: nobody brings it back.
    Gone(MobId),
    /// A creature changes hands when its keeper walks away from it.
    Adopt(Mob),
    /// The worm of this nest was woken and will break out at `at`.
    Worm { slot: u64, at: DVec3 },
    /// A mark shown to the others.
    Mark(crate::game::waypoints::MarkNote),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Harm {
    pub damage: f64,
    pub thermal: f64,
    pub battery: f64,
    pub bites: f64,
    pub blow: f64,
    /// One dose per suit hazard (`equipment::HAZARDS`).
    pub hazards: [f64; 5],
    pub push: DVec3,
    /// Who struck, and the player who keeps it: a parry stuns it back.
    pub attacker: Option<(MobId, PlayerId)>,
}

impl Harm {
    pub fn add(&mut self, o: &Self) {
        self.damage += o.damage;
        self.thermal += o.thermal;
        self.battery += o.battery;
        self.bites += o.bites;
        self.blow += o.blow;
        for (a, b) in self.hazards.iter_mut().zip(o.hazards) {
            *a += b;
        }
        self.push += o.push;
        self.attacker = o.attacker.or(self.attacker);
    }
}

fn known(id: u16) -> bool {
    crate::items::definition(id).is_some()
}
fn place(v: DVec3) -> bool {
    v.is_finite() && v.length_squared() < 1e20
}
fn cell(pos: &ChunkPos, xyz: &[u8; 3]) -> bool {
    // `x` also carries the patch of the planet's surface.
    let (patch, a) = crate::voxel::cubesphere::split(pos.x);
    patch < 1 << 20 && [a, pos.y, pos.z].iter().all(|v| v.abs() < 1 << 24) && xyz.iter().all(|a| usize::from(*a) < CHUNK_SIZE)
}
fn key(k: &StationKey) -> bool {
    cell(&k.1, &k.2)
}
fn stack(s: &Stack) -> bool {
    s.count == 0 || known(s.id) && s.count <= crate::items::max_stack(s.id)
}

impl Mob {
    fn valid(&self) -> bool {
        match self {
            Self::Enemy { at, health, .. } => place(*at) && health.is_finite(),
            Self::Villager { at, heading, .. } => place(*at) && heading.is_finite(),
            Self::Animal { at, home, heading, .. } => place(*at) && place(*home) && heading.is_finite(),
            Self::Creature { at, heading, size, health, clock, aim, tilt, id, .. } => {
                place(*at) && heading.is_finite() && aim.is_finite() && [*size, *health, *clock, tilt.0, tilt.1].iter().all(|v| v.is_finite())
                    && (0.0..2000.0).contains(size) && usize::from(*id) < crate::universe::exobio::COUNT
            }
        }
    }
}

impl Msg {
    /// Friends are trusted to play fair, not to send well-formed data: a
    /// number that is not finite or an item that does not exist would crash
    /// or corrupt the world it is saved into.
    pub fn valid(&self) -> bool {
        match self {
            Self::Hello { version, name, .. } => version.len() < 64 && name.len() < 256,
            Self::Refused(text) | Self::Chat(text) => text.len() < 2048,
            Self::Welcome { players, save, .. } => players.len() <= MAX_PLAYERS && profile(save),
            Self::Player(_, name) => name.as_ref().map_or(true, |n| n.len() < 256),
            Self::Deltas { pos, cells, .. } => cell(pos, &[0; 3]) && cells.len() <= CHUNK_VOLUME && cells.iter().all(|(i, _)| usize::from(*i) < CHUNK_VOLUME),
            Self::Edits { cells, .. } => cells.len() <= MAX_LIST && cells.iter().all(|(p, xyz, _)| cell(p, xyz)),
            Self::Rows { rows, .. } => rows.len() <= MAX_LIST && rows.iter().all(row),
            Self::Clock { time_s, .. } | Self::SetTime(time_s) => time_s.is_finite() && *time_s >= 0.0,
            Self::Profile(save) => profile(save),
            Self::To { deed, .. } => match deed {
                Deed::Hit { damage, push, stun, .. } => (0.0..1e5).contains(damage) && push.is_finite() && push.length() < 1e3 && stun.is_finite(),
                Deed::Harm(h) => {
                    [h.damage, h.thermal, h.battery, h.bites, h.blow].iter().chain(&h.hazards).all(|v| v.is_finite() && v.abs() < 1e4) && h.push.is_finite() && h.push.length() < 1e3
                }
                Deed::Reward { xp, .. } => *xp < 100_000,
                Deed::Adopt(mob) => mob.valid(),
                Deed::Gone(_) => true,
                Deed::Worm { at, .. } => place(*at) && at.length() > 1.0,
                Deed::Mark(m) => m.valid() && place(DVec3::from(m.at)),
            },
            Self::Pose(_, p) => {
                p.mode < 3 && [p.at, p.ship].iter().all(|v| place(*v)) && [p.velocity, p.ship_velocity].iter().all(|v| v.is_finite())
                    && [p.yaw, p.pitch, f64::from(p.arm), f64::from(p.health), f64::from(p.vibration)].iter().all(|v| v.is_finite())
                    && p.open.as_ref().map_or(true, key)
            }
            Self::Mobs { list, .. } => list.len() < 1024 && list.iter().all(Mob::valid),
            Self::Drop(d) => known(d.id) && (1..100_000).contains(&d.count) && place(d.at) && d.velocity.is_finite(),
            Self::Taken(_, to) => to.as_ref().map_or(true, |(_, s)| stack(s)),
            Self::Planet(_) | Self::Ready(_) | Self::Grab(_) => true,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("messages are plain data")
    }
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        postcard::from_bytes::<Self>(bytes).ok().filter(Self::valid)
    }
}

fn row((k, row): &(Key, Option<Row>)) -> bool {
    let (Key::Station(at) | Key::Crop(at) | Key::Producer(at) | Key::Stump(at) | Key::Sensor(at) | Key::Plot(at) | Key::Reserve(at)) = k else {
        return match (k, row) {
            (_, None) | (Key::Harvest(_), Some(Row::Harvest)) => true,
            (Key::Tame(planet, id), Some(Row::Tame(t))) => {
                t.planet == *planet && t.id == *id && t.home.iter().chain(&t.position).all(|v| v.is_finite()) && t.phase.is_finite() && t.cooldown.is_finite() && t.product_in.is_finite() && (t.niche < crate::universe::wildlife::land_niches(t.planet) || crate::universe::demiurge::is_made(t.niche))
            }
            (Key::Village(site), Some(Row::Village(v))) => v.site == *site && v.level <= 3 && v.since.is_finite() && v.thanks.is_finite(),
            (Key::Fauna(planet, place), Some(Row::Fauna(p))) => p.planet == *planet && p.place == *place && p.valid(),
            (Key::Plague(planet, id), Some(Row::Plague(o))) => o.planet == *planet && o.key() == *id && o.valid(),
            (Key::Creations, Some(Row::Creations(w))) => w.valid(),
            (Key::Works(planet, site), Some(Row::Works(w))) => w.planet == *planet && w.site == *site && w.valid(),
            _ => false,
        };
    };
    key(at)
        && match (k, row) {
            (_, None) => true,
            (Key::Station(_), Some(Row::Station(s))) => s.valid(),
            (Key::Crop(_) | Key::Producer(_), Some(Row::Clock(t))) => t.is_finite(),
            (Key::Sensor(at), Some(Row::Sensor(i))) => i.key == *at && i.valid(),
            (Key::Reserve(at), Some(Row::Reserve(r))) => r.key == *at && r.valid(),
            (Key::Plot(at), Some(Row::Plot(p))) => p.key == *at && p.valid(),
            (Key::Stump(at), Some(Row::Stump(s))) => s.key == *at && s.clock.is_finite() && s.lineage.is_none_or(|l| usize::from(l) < crate::universe::arbor::ARBORS.len()),
            _ => false,
        }
}

/// The save loader already repairs vitals and the pack; this refuses what it
/// would take at face value.
pub fn profile(save: &MothershipSave) -> bool {
    let place3 = |p: &[f64; 3]| place(DVec3::from_array(*p));
    save.cells.len() < 400_000
        && save.cells.iter().all(|c| [c.x, c.y, c.z].iter().all(|v| v.abs() < 4096))
        && save.location.as_ref().map_or(true, |l| {
            place3(&l.astronaut) && place3(&l.ship) && place3(&l.hull_anchor) && l.velocity.iter().all(|v| v.is_finite())
                && l.hull_frame.iter().flatten().all(|v| v.is_finite()) && l.yaw.is_finite() && l.pitch.is_finite()
        })
        && save.inventory.iter().all(|s| s.count == 0 || known(s.id))
        && save.stations.iter().all(|s| s.station.valid())
        && save.works.valid()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_or_hostile_messages_are_refused() {
        let at = ChunkPos::new(1, 2, 3);
        let good = Msg::Edits { by: 1, planet: 9, cells: vec![(at, [31, 0, 5], Voxel::BASALT)] };
        assert!(Msg::decode(&good.encode()).is_some());
        for bad in [
            Msg::Edits { by: 1, planet: 9, cells: vec![(at, [32, 0, 5], Voxel::BASALT)] },
            Msg::Drop(Drop { uid: 1, planet: 9, id: 65_000, count: 1, wear: 0, at: DVec3::X, velocity: DVec3::ZERO, thrown: false, kept: false }),
            Msg::SetTime(f64::NAN),
            Msg::Pose(1, Pose { at: DVec3::new(f64::INFINITY, 0.0, 0.0), ..Default::default() }),
            Msg::To { to: 0, by: 1, deed: Deed::Harm(Harm { bites: f64::NAN, ..Default::default() }) },
            Msg::Rows { by: 1, rows: vec![(Key::Harvest(3), Some(Row::Clock(1.0)))] },
        ] {
            assert!(Msg::decode(&bad.encode()).is_none(), "{bad:?}");
        }
        let bytes = good.encode();
        assert!(Msg::decode(&bytes[..bytes.len() - 1]).is_none());
        assert!(Msg::decode(&[255; 40]).is_none());
    }
}

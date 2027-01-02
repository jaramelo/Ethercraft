//! Friends in the same world, without opening ports. The host's machine keeps
//! and saves the world; guests keep nothing on disk but their identity.
pub mod lan;
pub mod link;
mod mobs;
pub mod party;
pub mod proto;
mod tables;
#[cfg(test)]
mod tests;
pub mod track;

use crate::{
    game::{Game, Mode},
    inventory::Stack,
    session_save::{self, Drops},
    mothership_store::{self, MothershipSave},
    voxel::{chunk::ChunkPos, streamer::ChunkStreamer},
};
use glam::DVec3;
use link::{Access, Conn, Event, Lane, Link};
use party::Peer;
use proto::{flag, CellEdit, Deed, Drop, Msg, PlayerId, Pose, ALL, HOST, MAX_NAME, MAX_PLAYERS};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use tables::Tables;
use track::Track;

/// Terrain sent to newcomers, per frame.
const UPLOAD_BUDGET: Duration = Duration::from_millis(4);
const DROP_LIFE_S: f64 = 600.0;
const MAX_DROPS: usize = 4000;
/// Longest a crash may set a guest's pack back after a pickup.
const HURRY: Duration = Duration::from_secs(2);
const CELLS_PER_MESSAGE: usize = 20_000;

/// Kept beside the world, so that its invite survives between sessions.
#[derive(Clone, Serialize, Deserialize)]
struct Room {
    secret: [u8; 32],
    token: [u8; 8],
    #[serde(default)]
    banned: Vec<[u8; 32]>,
}

impl Room {
    fn path(dir: &Path) -> PathBuf {
        dir.join("multiplayer.ron")
    }
    fn open(dir: &Path) -> std::io::Result<Self> {
        match crate::core::save_file::read(&Self::path(dir)) {
            Ok(room) => Ok(room),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let room = Self { secret: link::new_key(), token: link::new_token(), banned: Vec::new() };
                room.save(dir)?;
                Ok(room)
            }
            Err(e) => Err(e),
        }
    }
    fn save(&self, dir: &Path) -> std::io::Result<()> {
        crate::core::save_file::write(&Self::path(dir), self)
    }
    fn access(&self) -> Access {
        Access { token: self.token, banned: self.banned.clone() }
    }
}

/// This player's key: the host finds their profile by it.
pub fn identity(dir: &Path) -> std::io::Result<[u8; 32]> {
    let path = dir.join("identidade.ron");
    match crate::core::save_file::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let key = link::new_key();
            crate::core::save_file::write(&path, &key)?;
            Ok(key)
        }
        // Never a new key over one that merely failed to open.
        other => other,
    }
}

struct Guest {
    id: PlayerId,
    key: [u8; 32],
    planet: u64,
}

struct Host {
    dir: PathBuf,
    room: Room,
    guests: HashMap<Conn, Guest>,
    uploads: VecDeque<(Conn, u64, Vec<ChunkPos>)>,
    /// Everything lying on any ground: who takes one is decided here.
    drops: HashMap<u64, (Drop, f64)>,
    /// Planets whose saved ground items are already in `drops`, and what
    /// their files hold; `None` when one did not open and must stay as it is.
    grounds: HashMap<u64, Option<Drops>>,
    /// Newest profile of each guest: the disk may still be writing it when
    /// they come back.
    packs: HashMap<[u8; 32], Box<MothershipSave>>,
    profiles: Option<std::sync::mpsc::Sender<(PathBuf, Box<MothershipSave>)>>,
    writer: Option<std::thread::JoinHandle<()>>,
}

#[derive(Default)]
struct Visitor {
    /// Planets whose edits were asked for, and those that came whole.
    asked: HashSet<u64>,
    ready: HashSet<u64>,
    /// Edits sent and not yet seen back.
    pending: HashMap<(u64, ChunkPos, [u8; 3]), u32>,
    station: Option<crate::stations::StationKey>,
    /// The pack gave to or took from the ground since the last profile.
    dirty: bool,
}

enum Role {
    Host(Host),
    Visitor(Visitor),
}

/// What the window has to do about it.
pub enum Signal {
    /// Leave the own world and build this one; then call `entered`.
    Enter(Box<MothershipSave>),
    Remesh,
    /// The session is over, and why.
    Ended(String),
}

/// What the menus show.
#[derive(Clone, Default, Debug)]
pub struct View {
    /// Open, connecting or visiting.
    pub active: bool,
    pub hosting: bool,
    pub online: bool,
    pub code: String,
    pub status: String,
    /// Name, round trip in ms, through a relay.
    pub players: Vec<(String, Option<(u32, bool)>)>,
    /// The door it answers at on the local network.
    pub nearby: Option<u16>,
}

struct Beat(Instant, Duration);
impl Beat {
    fn every(ms: u64) -> Self {
        Self(Instant::now(), Duration::from_millis(ms))
    }
    fn due(&mut self) -> bool {
        let due = self.0.elapsed() >= self.1;
        if due {
            self.0 = Instant::now();
        }
        due
    }
}

pub struct Session {
    link: Link,
    /// Answers on the local network, when the host asked for it.
    beacon: Option<lan::Beacon>,
    role: Role,
    me: PlayerId,
    /// Between the welcome and the world being built: news must wait.
    waiting: bool,
    online: bool,
    status: String,
    tables: Tables,
    roster: Vec<(PlayerId, String)>,
    told_dead: HashSet<u64>,
    seq: u32,
    heard: HashMap<PlayerId, u32>,
    planet: u64,
    time: f64,
    rows: Beat,
    slow_rows: Beat,
    poses: Beat,
    mobs: Beat,
    clock: Beat,
    profile: Beat,
}

fn clean_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let name: String = name.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-')).take(MAX_NAME).collect();
    let name = if name.trim().is_empty() { "Astronauta" } else { name.trim() };
    (1..).map(|n| if n == 1 { name.to_owned() } else { format!("{name} {n}") }).find(|n| !taken(n)).expect("endless names")
}

fn hex(key: &[u8]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

/// The world's share of a save: it lives with the host, not in a profile.
fn strip(save: &mut MothershipSave) {
    save.stations.clear();
    save.crops.clear();
    save.producers.clear();
    save.harvested.clear();
    save.livestock.clear();
    save.works = Default::default();
}

/// A first visit: a fresh astronaut beside the host, with their own ships.
fn newcomer(game: &Game) -> Option<MothershipSave> {
    let mut fresh = Game::new(game.planet.clone(), game.navigation.galaxy_seed());
    crate::rendering::window::dock_mothership(&mut fresh);
    fresh.park_in_orbit();
    if game.mode == Mode::Foot {
        fresh.mode = Mode::Foot;
        fresh.astronaut = game.astronaut;
        (fresh.yaw, fresh.pitch) = (game.yaw, 0.0);
        let up = game.ship.normalize_or(DVec3::X);
        let beside = (game.ship + surface_side(up) * 7.0).normalize();
        fresh.ship = if game.ship.length() > game.planet.radius_m + 5_000.0 {
            game.ship
        } else {
            beside * (game.generator.exterior_radius(crate::game::to_core(beside), game.planet.radius_m) + 1.3)
        };
    }
    fresh.inventory.set_creative(game.inventory.creative);
    let mut save = mothership_store::snapshot(&fresh)?;
    let world = mothership_store::snapshot(game)?;
    (save.generation_version, save.master_seed, save.active_planet) = (world.generation_version, world.master_seed, world.active_planet);
    (save.sector, save.orbit) = (world.sector, world.orbit);
    // Free to roam like the host; creating stays with the host.
    save.demiurge = world.demiurge;
    Some(save)
}
fn surface_side(up: DVec3) -> DVec3 {
    crate::game::surface_axes(up).0
}

impl Session {
    fn new(link: Link, role: Role, status: &str) -> Self {
        Self {
            link,
            beacon: None,
            role,
            me: HOST,
            waiting: false,
            online: false,
            status: status.into(),
            tables: Tables::default(),
            roster: Vec::new(),
            told_dead: HashSet::new(),
            seq: 0,
            heard: HashMap::new(),
            planet: 0,
            time: 0.0,
            rows: Beat::every(400),
            slow_rows: Beat::every(3000),
            poses: Beat::every(50),
            mobs: Beat::every(100),
            clock: Beat::every(2000),
            profile: Beat::every(25_000),
        }
    }

    /// Opens the running world to friends.
    pub fn host(game: &mut Game, chunks: &mut ChunkStreamer, dir: &Path) -> std::io::Result<Self> {
        let room = Room::open(dir)?;
        let link = Link::host(room.secret, room.access());
        Self::host_on(link, room, game, chunks, dir)
    }

    fn host_on(link: Link, room: Room, game: &mut Game, chunks: &mut ChunkStreamer, dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir.join("players"))?;
        let (profiles, jobs) = std::sync::mpsc::channel::<(PathBuf, Box<MothershipSave>)>();
        let writer = std::thread::Builder::new().name("profiles".into()).spawn(move || {
            while let Ok(job) = jobs.recv() {
                // A slow disk skips to the newest of each player.
                let mut last = HashMap::from([job]);
                last.extend(jobs.try_iter());
                for (path, save) in last {
                    if let Err(e) = crate::core::save_file::write(&path, &*save) {
                        eprintln!("[REDE] perfil não salvo: {e}");
                    }
                }
            }
        })?;
        let host = Host { dir: dir.into(), room, guests: HashMap::new(), uploads: VecDeque::new(), drops: HashMap::new(), grounds: HashMap::new(), packs: HashMap::new(), profiles: Some(profiles), writer: Some(writer) };
        let mut session = Self::new(link, Role::Host(host), "Abrindo o mundo…");
        session.begin(game, chunks, HOST);
        session.arrive(game);
        Ok(session)
    }

    /// Dials a friend's world.
    pub fn join(identity: [u8; 32], code: &str, name: &str) -> Result<Self, String> {
        let (host, token) = link::parse_code(code).ok_or("Esse código não é um convite. Copie de novo, inteiro.")?;
        let name = clean_name(name, |_| false);
        Ok(Self::new(Link::join(identity, host, token, name), Role::Visitor(Visitor::default()), "Procurando o anfitrião…"))
    }

    /// Dials a world found on the local network.
    pub fn join_near(identity: [u8; 32], world: &lan::Found, name: &str) -> Self {
        let link = Link::join_at(identity, world.host, world.at, world.token, clean_name(name, |_| false));
        Self::new(link, Role::Visitor(Visitor::default()), "Procurando o anfitrião…")
    }

    /// Shows this world to everyone on the local network and lets them in
    /// without an invite, or stops doing so.
    pub fn show_nearby(&mut self, on: bool, world: &str, owner: &str) -> std::io::Result<()> {
        self.beacon = None;
        if let (true, Role::Host(h)) = (on, &self.role) {
            let beacon = lan::Beacon::open(link::public(&h.room.secret), self.link.access.clone(), self.link.bound.clone(), world, owner)?;
            self.beacon = Some(beacon);
        }
        self.count_nearby();
        Ok(())
    }

    fn count_nearby(&self) {
        if let (Some(beacon), Role::Host(h)) = (&self.beacon, &self.role) {
            beacon.count(h.guests.len() + 1);
        }
    }

    fn begin(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, me: PlayerId) {
        game.party = party::Party::joined(me);
        game.drops.shared = true;
        chunks.outbox = Some(Vec::new());
        self.tables = Tables::agreed(game);
        self.planet = game.planet.seed;
        self.time = game.environment.time_s;
    }

    /// The window finished building the host's world.
    pub fn entered(&mut self, game: &mut Game, chunks: &mut ChunkStreamer) {
        self.waiting = false;
        self.begin(game, chunks, self.me);
        for (id, name) in self.roster.clone() {
            self.meet(game, id, name);
        }
        self.arrive(game);
    }

    pub fn is_host(&self) -> bool {
        matches!(self.role, Role::Host(_))
    }
    /// Before moving to another planet: what was done here must go out first.
    pub fn depart(&mut self, game: &Game, chunks: &mut ChunkStreamer) {
        self.flush_edits(game, chunks);
        self.flush_rows(game, true);
        // The trip may end on this same planet: it is an arrival all the same.
        self.planet = 0;
    }
    /// The edits of this planet are all here.
    pub fn ready(&self, planet: u64) -> bool {
        match &self.role {
            Role::Host(_) => true,
            Role::Visitor(v) => v.ready.contains(&planet),
        }
    }

    pub fn view(&self, game: &Game) -> View {
        let route = |id: PlayerId| match &self.role {
            Role::Host(h) => h.guests.iter().find(|g| g.1.id == id).and_then(|g| self.link.route(*g.0)),
            Role::Visitor(_) => (id == HOST).then(|| self.link.route(0)).flatten(),
        };
        View {
            active: true,
            hosting: self.is_host(),
            online: self.online,
            code: match &self.role {
                Role::Host(h) => link::code(&link::public(&h.room.secret), &h.room.token),
                Role::Visitor(_) => String::new(),
            },
            status: self.status.clone(),
            nearby: self.beacon.as_ref().map(|b| b.door),
            players: game.party.peers.iter().map(|p| (p.name.clone(), route(p.id))).collect(),
        }
    }

    // —— Sending ——

    fn cast(&self, lane: Lane, msg: &Msg, except: Option<Conn>) {
        match &self.role {
            Role::Visitor(_) => self.link.send(0, lane, Arc::new(msg.encode())),
            Role::Host(h) if h.guests.is_empty() => {}
            Role::Host(h) => {
                let bytes = Arc::new(msg.encode());
                for conn in h.guests.keys().filter(|c| Some(**c) != except) {
                    self.link.send(*conn, lane, bytes.clone());
                }
            }
        }
    }
    fn tell(&self, conn: Conn, msg: &Msg) {
        self.link.send(conn, Lane::Ordered, Arc::new(msg.encode()));
    }

    fn flush_edits(&mut self, game: &Game, chunks: &mut ChunkStreamer) {
        let Some(outbox) = chunks.outbox.as_mut().filter(|o| !o.is_empty()) else { return };
        // Several changes of one cell within a beat: the last one counts.
        let mut last: HashMap<(ChunkPos, [u8; 3]), usize> = HashMap::new();
        for (i, (pos, xyz, _)) in outbox.iter().enumerate() {
            last.insert((*pos, *xyz), i);
        }
        let mut order: Vec<usize> = last.into_values().collect();
        order.sort_unstable();
        let cells: Vec<CellEdit> = order.into_iter().map(|i| outbox[i]).collect();
        outbox.clear();
        let planet = game.planet.seed;
        if let Role::Visitor(v) = &mut self.role {
            for (pos, xyz, _) in &cells {
                *v.pending.entry((planet, *pos, *xyz)).or_default() += 1;
            }
        }
        for part in cells.chunks(CELLS_PER_MESSAGE) {
            self.cast(Lane::Ordered, &Msg::Edits { by: game.party.me, planet, cells: part.to_vec() }, None);
        }
    }

    fn flush_rows(&mut self, game: &Game, slow: bool) {
        let rows = self.tables.changes(game, slow);
        for part in rows.chunks(2000) {
            self.cast(Lane::Ordered, &Msg::Rows { by: game.party.me, rows: part.to_vec() }, None);
        }
        if self.is_host() {
            self.tables.settle();
        }
    }

    fn send_profile(&self, game: &Game) {
        if let Some(mut save) = mothership_store::snapshot(game) {
            strip(&mut save);
            self.cast(Lane::Ordered, &Msg::Profile(Box::new(save)), None);
        }
    }

    // —— Every frame ——

    /// Before the simulation: hear the others.
    pub fn receive(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, dt: f64) -> Vec<Signal> {
        let mut out = Vec::new();
        if self.waiting {
            return out;
        }
        // Own edits leave first: the host's order is the order of the world,
        // and a guest only knows to ignore older news about what it has sent.
        self.flush_edits(game, chunks);
        let mut changed = false;
        while let Ok(event) = self.link.events.try_recv() {
            let done = match event {
                Event::Failed(why) => {
                    out.push(Signal::Ended(why));
                    true
                }
                Event::Online(anywhere) => {
                    self.online = true;
                    self.status = if anywhere { "Mundo aberto. Mande o convite para os amigos." } else { "Sem internet: só entra quem está na mesma rede, da casa ou do Radmin VPN." }.into();
                    false
                }
                Event::Joined(conn, key, name) => {
                    if self.is_host() {
                        self.welcome(game, conn, key, &name);
                    } else {
                        self.online = true;
                        self.status = "Conectado. Recebendo o mundo…".into();
                    }
                    false
                }
                Event::Closed(conn, why) => {
                    if self.is_host() {
                        self.goodbye(game, conn);
                        false
                    } else {
                        out.push(Signal::Ended(format!("Você saiu do mundo do anfitrião ({why}).")));
                        true
                    }
                }
                Event::Got(conn, msg) => match if self.is_host() { self.from_guest(game, chunks, conn, msg) } else { self.from_host(game, chunks, msg) } {
                    Some(Signal::Remesh) => {
                        changed = true;
                        false
                    }
                    Some(signal) => {
                        out.push(signal);
                        // The rest belongs to the world about to be built.
                        true
                    }
                    None => false,
                },
            };
            if done {
                break;
            }
        }
        if changed {
            out.push(Signal::Remesh);
        }
        if game.party.on {
            self.arrange(game, dt);
        }
        out
    }

    fn arrange(&mut self, game: &mut Game, dt: f64) {
        for peer in &mut game.party.peers {
            let Some(pose) = &peer.pose else { continue };
            peer.at = peer.track.glide(dt).0;
            peer.ship = peer.ship_track.glide(dt).0;
            if pose.mode == 1 {
                peer.ship_way = party::heading(peer.ship, pose.yaw).0;
            }
            let up = peer.at.normalize_or_zero();
            let speed = (pose.velocity - up * pose.velocity.dot(up)).length();
            peer.walk_phase = (peer.walk_phase + speed.min(10.0) * dt * 2.4).rem_euclid(std::f64::consts::TAU);
            let blend = 1.0 - (-dt * 9.0).exp();
            peer.sprint += (f64::from(u8::from(pose.flags & flag::SPRINTING != 0)) - peer.sprint) * blend;
            peer.swim += (f64::from(u8::from(pose.flags & flag::SWIMMING != 0)) - peer.swim) * blend;
        }
        let walks = game.mode == Mode::Foot && game.health > 0.0;
        let at = if game.mode == Mode::Foot { game.astronaut } else { game.ship };
        game.party.arrange(game.planet.seed, at, walks);
        let follows = !game.party.leads();
        let prey = game.party.prey.clone();
        (game.enemies.prey, game.enemies.follows) = (prey.clone(), follows);
        (game.exo.prey, game.exo.follows) = (prey.clone(), follows);
        game.biosphere.prey = prey;
        if walks {
            mobs::tend(game);
        }
        // Two opened the same chest at once: the first player keeps it.
        if let Some(rival) = game.open_station.and_then(|key| game.party.using(&key)) {
            if rival < game.party.me {
                game.open_station = None;
                game.inventory_open = false;
                let line = format!("{} abriu primeiro.", game.party.name(rival));
                game.chat.print(line);
            }
        }
    }

    /// After the simulation: tell the others.
    pub fn send(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, dt: f64) {
        if !game.party.on {
            return;
        }
        if game.planet.seed != self.planet {
            self.planet = game.planet.seed;
            game.drops.shared = true;
            self.heard.clear();
            self.arrive(game);
        }
        let slow = self.slow_rows.due();
        if self.rows.due() || slow {
            self.flush_rows(game, slow);
        }
        mobs::collect_harm(game);
        mobs::obituaries(game, &mut self.told_dead);
        self.send_deeds(game);
        self.send_drops(game, dt);
        for line in std::mem::take(&mut game.party.say) {
            let line = if self.is_host() { format!("{}: {line}", game.player_name) } else { line };
            self.cast(Lane::Ordered, &Msg::Chat(line), None);
        }
        self.keep_time(game);
        if self.poses.due() {
            self.cast(Lane::Datagram, &Msg::Pose(game.party.me, pose(game)), None);
        }
        if self.mobs.due() {
            if game.mode == Mode::Foot && game.party.watched(game.planet.seed, game.astronaut) {
                self.seq += 1;
                let msg = Msg::Mobs { by: game.party.me, seq: self.seq, planet: game.planet.seed, list: mobs::pack(game) };
                self.cast(Lane::Snapshot, &msg, None);
            }
        }
        let mut closed = false;
        if let Role::Visitor(v) = &mut self.role {
            closed = v.station.is_some() && v.station != game.open_station;
            v.station = game.open_station;
            closed |= v.dirty && self.profile.0.elapsed() >= HURRY;
        }
        // What left a chest is in a pack: the profile must know at once.
        if !self.is_host() && (closed || self.profile.due()) {
            self.flush_rows(game, false);
            self.send_profile(game);
            self.profile.0 = Instant::now();
            if let Role::Visitor(v) = &mut self.role {
                v.dirty = false;
            }
        }
        if self.is_host() && self.profile.due() {
            self.store_grounds(game);
        }
        if let Some(name) = game.party.kick.take() {
            let said = self.kick(game, &name);
            game.chat.print(said);
        }
        self.upload(chunks);
    }

    fn send_deeds(&mut self, game: &mut Game) {
        // Wounds are gathered over a beat instead of one message a step.
        if self.mobs.0.elapsed() >= self.mobs.1 {
            for (to, harm) in std::mem::take(&mut game.party.harm) {
                game.party.deeds.push((to, Deed::Harm(harm)));
            }
        }
        let me = game.party.me;
        for (to, deed) in std::mem::take(&mut game.party.deeds) {
            if to == me {
                mobs::suffer(game, me, deed);
                continue;
            }
            let msg = Msg::To { to, by: me, deed };
            match &self.role {
                Role::Host(h) if to != ALL => {
                    if let Some((conn, _)) = h.guests.iter().find(|g| g.1.id == to) {
                        self.tell(*conn, &msg);
                    }
                }
                _ => self.cast(Lane::Ordered, &msg, None),
            }
        }
    }

    /// The hour is the host's; a jump made here (bed, `/time`) is told.
    fn keep_time(&mut self, game: &mut Game) {
        let now = game.environment.time_s;
        let jumped = (now - self.time).abs() > 5.0;
        self.time = now;
        if self.is_host() {
            if jumped || self.clock.due() {
                self.cast(Lane::Ordered, &Msg::Clock { time_s: now, frozen: game.environment.time_frozen }, None);
            }
        } else if jumped {
            self.cast(Lane::Ordered, &Msg::SetTime(now), None);
            // The host's clocks already on the way are older than this.
            self.clock.0 = Instant::now();
        }
    }

    // —— Things on the ground ——

    fn send_drops(&mut self, game: &mut Game, dt: f64) {
        let planet = game.planet.seed;
        for (at, stack) in std::mem::take(&mut game.dropped_items) {
            let count = u32::from(stack.count);
            game.drops.lay(Drop { uid: 0, planet, id: stack.id, count, wear: stack.wear, at, velocity: DVec3::ZERO, thrown: false, kept: true }, 0.0);
        }
        for i in 0..game.drops.items.len() {
            if game.drops.items[i].uid != 0 {
                continue;
            }
            let uid = game.party.fresh_id();
            let d = &mut game.drops.items[i];
            d.uid = uid;
            let drop = Drop { uid, planet, id: d.id, count: d.count, wear: d.wear, at: d.position, velocity: d.velocity, thrown: d.owner_drop > 0.0, kept: d.kept };
            match &mut self.role {
                Role::Host(h) => {
                    h.drops.insert(uid, (drop, 0.0));
                }
                Role::Visitor(v) => v.dirty = true,
            }
            self.cast(Lane::Ordered, &Msg::Drop(drop), None);
        }
        for uid in std::mem::take(&mut game.drops.grabs) {
            if self.is_host() {
                self.award(game, HOST, uid);
            } else {
                self.cast(Lane::Ordered, &Msg::Grab(uid), None);
            }
        }
        let Role::Host(h) = &mut self.role else { return };
        let mut old = Vec::new();
        for (uid, (drop, age)) in &mut h.drops {
            *age += dt;
            if *age > DROP_LIFE_S && !drop.kept {
                old.push(*uid);
            }
        }
        if h.drops.len() > MAX_DROPS {
            old.extend(h.drops.iter().filter(|d| !d.1 .0.kept).max_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|d| *d.0));
        }
        for uid in old {
            if let Role::Host(h) = &mut self.role {
                h.drops.remove(&uid);
            }
            self.taken(game, uid, None);
            self.cast(Lane::Ordered, &Msg::Taken(uid, None), None);
        }
    }

    /// The first to ask gets it, once.
    fn award(&mut self, game: &mut Game, to: PlayerId, uid: u64) {
        let Role::Host(h) = &mut self.role else { return };
        let prize = h.drops.remove(&uid).map(|(d, _)| d);
        let max = prize.map_or(0, |d| u32::from(crate::items::max_stack(d.id)));
        let given = prize.map(|d| (to, Stack { id: d.id, count: d.count.min(max) as u16, wear: d.wear }));
        self.taken(game, uid, given);
        self.cast(Lane::Ordered, &Msg::Taken(uid, given), None);
        // Piles larger than a stack leave the rest where it was.
        if let Some(d) = prize.filter(|d| d.count > max) {
            let rest = Drop { uid: game.party.fresh_id(), count: d.count - max, ..d };
            self.lay(game, rest, 0.0);
            self.cast(Lane::Ordered, &Msg::Drop(rest), None);
        }
    }

    fn lay(&mut self, game: &mut Game, d: Drop, age: f64) {
        if let Role::Host(h) = &mut self.role {
            h.drops.insert(d.uid, (d, age));
        }
        if d.planet == game.planet.seed && !game.drops.items.iter().any(|i| i.uid == d.uid) {
            game.drops.lay(d, age);
        }
    }

    fn taken(&mut self, game: &mut Game, uid: u64, to: Option<(PlayerId, Stack)>) {
        let at = game.drops.items.iter().position(|d| d.uid == uid).map(|i| game.drops.items.remove(i).position);
        let Some((_, mut stack)) = to.filter(|t| t.0 == game.party.me) else { return };
        if let Role::Visitor(v) = &mut self.role {
            v.dirty = true;
        }
        game.sounds.push(crate::audio::Sfx::Pickup);
        while stack.count > 0 && game.inventory.add_worn(stack.id, stack.wear) {
            stack.count -= 1;
        }
        // The pack filled up meanwhile: back to the ground, never lost.
        game.drops.spawn_thrown(stack.id, u32::from(stack.count), stack.wear, at.unwrap_or(game.astronaut), DVec3::ZERO);
    }

    /// This player is now on `self.planet`.
    fn arrive(&mut self, game: &mut Game) {
        match &mut self.role {
            Role::Host(h) => {
                if h.grounds.contains_key(&self.planet) {
                    game.dropped_items.clear();
                } else {
                    h.grounds.insert(self.planet, Some(Vec::new()));
                }
                let here: Vec<_> = h.drops.values().filter(|d| d.0.planet == self.planet).copied().collect();
                for (d, age) in here {
                    self.lay(game, d, age);
                }
            }
            Role::Visitor(v) => {
                v.asked.insert(self.planet);
                let ask = Msg::Planet(self.planet);
                self.cast(Lane::Ordered, &ask, None);
            }
        }
    }

    // —— Host ——

    /// What lies on a planet the host is not on, read from its file once.
    fn load_ground(&mut self, game: &mut Game, planet: u64) {
        let Role::Host(h) = &mut self.role else { return };
        if planet == self.planet || h.grounds.contains_key(&planet) {
            return;
        }
        let saved = session_save::read_drops(&h.dir, planet);
        for (at, s) in saved.iter().flatten() {
            let uid = game.party.fresh_id();
            let d = Drop { uid, planet, id: s.id, count: s.count.into(), wear: s.wear, at: DVec3::from_array(*at), velocity: DVec3::ZERO, thrown: false, kept: true };
            h.drops.insert(uid, (d, 0.0));
        }
        h.grounds.insert(planet, saved.map_err(|e| eprintln!("[REDE] itens do planeta {planet:016x} não abriram: {e}")).ok());
    }

    /// Writes what changed on the planets the world's own save does not cover.
    fn store_grounds(&mut self, game: &mut Game) {
        let Role::Host(h) = &mut self.role else { return };
        for (planet, stored) in h.grounds.iter_mut().filter(|g| *g.0 != game.planet.seed) {
            let Some(stored) = stored else { continue };
            let mut lying: Vec<&Drop> = h.drops.values().map(|d| &d.0).filter(|d| d.planet == *planet).collect();
            lying.sort_by_key(|d| d.uid);
            let now: Drops = lying.iter().flat_map(|d| session_save::stacks(d.at, d.id, d.count, d.wear)).collect();
            if now == *stored {
                continue;
            }
            match crate::core::save_file::write(&session_save::drops_path(&h.dir, *planet), &now) {
                Ok(()) => *stored = now,
                Err(e) => game.chat.print(format!("Itens no chão de outro planeta não foram salvos: {e}")),
            }
        }
    }

    fn welcome(&mut self, game: &mut Game, conn: Conn, key: [u8; 32], name: &str) {
        let Role::Host(h) = &mut self.role else { return };
        // The same player again: their old connection is a ghost.
        if let Some(old) = h.guests.iter().find(|g| g.1.key == key).map(|g| *g.0) {
            self.link.close(old, "Você entrou de outro lugar.");
            self.goodbye(game, old);
        }
        let Role::Host(h) = &mut self.role else { return };
        let id = (1..MAX_PLAYERS as PlayerId).find(|id| !h.guests.values().any(|g| g.id == *id));
        let path = h.dir.join("players").join(format!("{}.ron", hex(&key)));
        let newest = h.packs.get(&key).map(|save| Ok((**save).clone()));
        let stored = match newest.unwrap_or_else(|| crate::core::save_file::read::<MothershipSave>(&path)) {
            Ok(save) => Ok(save),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => newcomer(game).ok_or("O mundo ainda não está pronto.".to_owned()),
            // Never start over on top of a profile that merely failed to open.
            Err(e) => Err(format!("Seu perfil neste mundo não abriu: {e}")),
        };
        let (id, mut save) = match (id, stored) {
            (Some(id), Ok(save)) => (id, save),
            (None, _) => return self.link.close(conn, "O mundo está cheio."),
            (_, Err(why)) => return self.link.close(conn, &why),
        };
        let Some(world) = mothership_store::snapshot(game) else { return self.link.close(conn, "O mundo ainda não está pronto.") };
        save.stations = world.stations;
        save.crops = world.crops;
        save.producers = world.producers;
        save.harvested = world.harvested;
        save.livestock = world.livestock;
        save.works = world.works;
        // Villages belong to the world: those this guest knew alone are kept.
        for v in save.progress.villages {
            if !game.progress.villages.iter().any(|w| w.site == v.site) {
                game.progress.villages.push(v);
            }
        }
        save.progress.villages = game.progress.villages.clone();
        // So do its wildlife, its forests and its calendar.
        save.progress.memory.patches = game.progress.memory.patches.clone();
        save.progress.memory.stumps = game.progress.memory.stumps.clone();
        save.progress.memory.works = game.progress.memory.works.clone();
        save.progress.memory.instruments = game.progress.memory.instruments.clone();
        save.progress.memory.reserves = game.progress.memory.reserves.clone();
        save.progress.memory.plots = game.progress.memory.plots.clone();
        save.progress.memory.plague.outbreaks = game.progress.memory.plague.outbreaks.clone();
        save.progress.memory.genetics.refuges = game.progress.memory.genetics.refuges.clone();
        save.progress.years = game.progress.years;
        save.environment_time_s = world.environment_time_s;
        save.master_seed = world.master_seed;
        save.generation_version = world.generation_version;
        let name = clean_name(name, |n| n == game.player_name || game.party.peers.iter().any(|p| p.name == n));
        let mut players = vec![(HOST, game.player_name.clone())];
        players.extend(game.party.peers.iter().map(|p| (p.id, p.name.clone())));
        players.push((id, name.clone()));
        // What the host changed since the last beat is in this copy already.
        self.flush_rows(game, true);
        self.tell(conn, &Msg::Welcome { you: id, players, save: Box::new(save) });
        self.cast(Lane::Ordered, &Msg::Player(id, Some(name.clone())), None);
        let Role::Host(h) = &mut self.role else { return };
        h.guests.insert(conn, Guest { id, key, planet: 0 });
        self.count_nearby();
        self.meet(game, id, name.clone());
        game.chat.print(format!("{name} entrou no mundo."));
    }

    fn goodbye(&mut self, game: &mut Game, conn: Conn) {
        let Role::Host(h) = &mut self.role else { return };
        h.uploads.retain(|u| u.0 != conn);
        let Some(guest) = h.guests.remove(&conn) else { return };
        self.link.close(conn, "");
        self.count_nearby();
        self.part(game, guest.id);
        self.cast(Lane::Ordered, &Msg::Player(guest.id, None), None);
    }

    fn kick(&mut self, game: &mut Game, name: &str) -> String {
        let Role::Host(h) = &mut self.role else { return "Só o anfitrião remove jogadores.".into() };
        let Some(id) = game.party.peers.iter().find(|p| p.name.eq_ignore_ascii_case(name.trim())).map(|p| p.id) else {
            return format!("Ninguém chamado {name} está aqui.");
        };
        let Some((conn, key)) = h.guests.iter().find(|g| g.1.id == id).map(|g| (*g.0, g.1.key)) else { return "Já saiu.".into() };
        h.room.banned.push(key);
        // A new key costs them nothing; the old invite must not open the door.
        h.room.token = link::new_token();
        let saved = h.room.save(&h.dir);
        if let Ok(mut access) = self.link.access.lock() {
            *access = h.room.access();
        }
        self.link.close(conn, "O anfitrião removeu você deste mundo.");
        self.goodbye(game, conn);
        match saved {
            Ok(()) if self.beacon.is_some() => format!("{name} foi removido e o convite mudou. Mas o mundo está aberto na rede local: dali ainda dá para entrar."),
            Ok(()) => format!("{name} foi removido. O convite mudou: mande o novo aos amigos."),
            Err(e) => format!("{name} foi removido, mas a lista não foi salva: {e}"),
        }
    }

    /// The old invite stops working; everyone removed may be invited again.
    pub fn new_invite(&mut self) {
        let Role::Host(h) = &mut self.role else { return };
        h.room.token = link::new_token();
        h.room.banned.clear();
        self.status = match h.room.save(&h.dir) {
            Ok(()) => "Convite novo. O antigo não vale mais.".into(),
            Err(e) => format!("O convite novo vale só até fechar o jogo: {e}"),
        };
        if let Ok(mut access) = self.link.access.lock() {
            *access = h.room.access();
        }
    }

    fn upload(&mut self, chunks: &ChunkStreamer) {
        let start = Instant::now();
        while start.elapsed() < UPLOAD_BUDGET {
            let Role::Host(h) = &mut self.role else { return };
            let Some((conn, planet, left)) = h.uploads.front_mut() else { return };
            let (conn, planet) = (*conn, *planet);
            let Some(pos) = left.pop() else {
                h.uploads.pop_front();
                let here: Vec<Drop> = h.drops.values().filter(|d| d.0.planet == planet).map(|d| d.0).collect();
                for d in here {
                    self.tell(conn, &Msg::Drop(d));
                }
                self.tell(conn, &Msg::Ready(planet));
                continue;
            };
            match chunks.store.as_ref().map(|s| s.load(planet, pos)) {
                Some(Ok(cells)) => self.tell(conn, &Msg::Deltas { planet, pos, cells: cells.into_iter().collect() }),
                Some(Err(e)) => eprintln!("[REDE] trecho {pos:?} não enviado: {e}"),
                None => {}
            }
        }
    }

    fn from_guest(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, conn: Conn, msg: Msg) -> Option<Signal> {
        let Role::Host(h) = &mut self.role else { return None };
        // Late words of somebody already gone.
        let by = h.guests.get(&conn)?.id;
        match msg {
            Msg::Planet(planet) => {
                h.guests.get_mut(&conn)?.planet = planet;
                self.load_ground(game, planet);
                let Role::Host(h) = &mut self.role else { return None };
                let list = match chunks.store.as_ref().map(|s| s.list(planet)) {
                    Some(Ok(list)) => list,
                    Some(Err(e)) => {
                        self.link.close(conn, &format!("O terreno não abriu no anfitrião: {e}"));
                        return None;
                    }
                    None => Vec::new(),
                };
                h.uploads.push_back((conn, planet, list));
            }
            Msg::Edits { planet, cells, .. } => {
                let changed = match chunks.accept(planet, &cells) {
                    Ok(changed) => changed,
                    Err(e) => {
                        game.chat.print(format!("Um bloco de {} não foi salvo: {e}", game.party.name(by)));
                        false
                    }
                };
                self.cast(Lane::Ordered, &Msg::Edits { by, planet, cells }, None);
                return changed.then_some(Signal::Remesh);
            }
            Msg::Rows { mut rows, .. } => {
                // Only the owner of a universe adds planets and species.
                rows.retain(|r| r.0 != proto::Key::Creations);
                self.flush_rows(game, false);
                self.tables.accept(game, false, &rows);
                self.cast(Lane::Ordered, &Msg::Rows { by, rows }, None);
            }
            Msg::Chat(text) => {
                let line = format!("{}: {}", game.party.name(by), text.chars().take(300).collect::<String>());
                game.chat.print(line.clone());
                self.cast(Lane::Ordered, &Msg::Chat(line), Some(conn));
            }
            Msg::SetTime(t) => {
                game.environment.time_s = t;
                self.time = t;
                let line = format!("{} mudou a hora do mundo.", game.party.name(by));
                game.chat.print(line.clone());
                self.cast(Lane::Ordered, &Msg::Chat(line), Some(conn));
                self.cast(Lane::Ordered, &Msg::Clock { time_s: t, frozen: game.environment.time_frozen }, None);
            }
            Msg::Profile(mut save) => {
                strip(&mut save);
                let key = h.guests.get(&conn)?.key;
                let path = h.dir.join("players").join(format!("{}.ron", hex(&key)));
                h.packs.insert(key, save.clone());
                if let Some(profiles) = &h.profiles {
                    let _ = profiles.send((path, save));
                }
            }
            Msg::To { to, deed, .. } => {
                let msg = Msg::To { to, by, deed: deed.clone() };
                match h.guests.iter().find(|g| g.1.id == to).map(|g| *g.0) {
                    Some(other) => self.tell(other, &msg),
                    None if to == ALL => self.cast(Lane::Ordered, &msg, Some(conn)),
                    None => {}
                }
                if to == HOST || to == ALL {
                    mobs::suffer(game, by, deed);
                }
            }
            Msg::Pose(_, pose) => {
                self.cast(Lane::Datagram, &Msg::Pose(by, pose), Some(conn));
                see(game, by, pose);
            }
            Msg::Mobs { seq, planet, list, .. } => {
                let msg = Msg::Mobs { by, seq, planet, list };
                let bytes = Arc::new(msg.encode());
                for other in h.guests.iter().filter(|g| *g.0 != conn && g.1.planet == planet) {
                    self.link.send(*other.0, Lane::Snapshot, bytes.clone());
                }
                if let Msg::Mobs { list, .. } = msg {
                    self.hear_mobs(game, by, seq, planet, &list);
                }
            }
            Msg::Drop(d) if d.uid >> 40 == u64::from(by) + 1 => {
                self.lay(game, d, 0.0);
                self.cast(Lane::Ordered, &Msg::Drop(d), Some(conn));
            }
            Msg::Grab(uid) => self.award(game, by, uid),
            // Only a host says the rest.
            _ => {}
        }
        None
    }

    // —— Guest ——

    fn from_host(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, msg: Msg) -> Option<Signal> {
        let Role::Visitor(v) = &mut self.role else { return None };
        match msg {
            Msg::Refused(why) => return Some(Signal::Ended(why)),
            Msg::Welcome { you, players, save } => {
                (self.me, self.waiting) = (you, true);
                self.roster = players.into_iter().filter(|p| p.0 != you).collect();
                return Some(Signal::Enter(save));
            }
            _ if !game.party.on => {}
            Msg::Player(id, Some(name)) if id != game.party.me => {
                game.chat.print(format!("{name} entrou no mundo."));
                self.meet(game, id, name);
            }
            Msg::Player(id, None) => self.part(game, id),
            Msg::Deltas { planet, pos, cells } => {
                let side = crate::voxel::chunk::CHUNK_SIZE as u16;
                let xyz = |i: u16| [(i % side) as u8, (i / side % side) as u8, (i / side / side) as u8];
                // What this player did meanwhile is newer.
                let cells: Vec<CellEdit> = cells.into_iter().map(|(i, voxel)| (pos, xyz(i), voxel)).filter(|(pos, xyz, _)| !v.pending.contains_key(&(planet, *pos, *xyz))).collect();
                return self.take_edits(game, chunks, planet, &cells);
            }
            Msg::Ready(planet) => {
                v.ready.insert(planet);
            }
            Msg::Edits { by, planet, mut cells } => {
                let mine = by == game.party.me;
                cells.retain(|(pos, xyz, _)| {
                    let key = (planet, *pos, *xyz);
                    let Some(n) = v.pending.get_mut(&key) else { return !mine };
                    if mine {
                        *n -= 1;
                        if *n == 0 {
                            v.pending.remove(&key);
                        }
                    }
                    false
                });
                if v.asked.contains(&planet) && !cells.is_empty() {
                    return self.take_edits(game, chunks, planet, &cells);
                }
            }
            Msg::Rows { by, rows } => {
                self.flush_rows(game, false);
                self.tables.accept(game, by == game.party.me, &rows);
            }
            Msg::Chat(text) => game.chat.print(text),
            Msg::Clock { time_s, frozen } => {
                game.environment.time_frozen = frozen;
                let settled = self.clock.0.elapsed() > Duration::from_secs(2);
                if settled && (time_s - game.environment.time_s).abs() > 0.5 {
                    game.environment.time_s = time_s;
                    self.time = time_s;
                }
            }
            Msg::To { by, deed, .. } => mobs::suffer(game, by, deed),
            Msg::Pose(id, pose) => see(game, id, pose),
            Msg::Mobs { by, seq, planet, list } => self.hear_mobs(game, by, seq, planet, &list),
            Msg::Drop(d) => self.lay(game, d, 0.0),
            Msg::Taken(uid, to) => self.taken(game, uid, to),
            _ => {}
        }
        None
    }

    fn take_edits(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, planet: u64, cells: &[CellEdit]) -> Option<Signal> {
        match chunks.accept(planet, cells) {
            Ok(changed) => changed.then_some(Signal::Remesh),
            Err(e) => {
                game.chat.print(format!("Um trecho do mundo não abriu: {e}"));
                None
            }
        }
    }

    // —— Both ——

    fn hear_mobs(&mut self, game: &mut Game, by: PlayerId, seq: u32, planet: u64, list: &[proto::Mob]) {
        let last = self.heard.entry(by).or_default();
        if seq <= *last {
            return;
        }
        *last = seq;
        if planet == game.planet.seed && game.mode == Mode::Foot {
            mobs::absorb(game, by, list);
            return;
        }
        // Away from there, only where the herd stands is worth keeping.
        for mob in list {
            if let proto::Mob::Animal { id, at, .. } = mob {
                if let Some(t) = game.livestock.iter_mut().find(|t| t.planet == planet && t.animal.spawn.id == *id) {
                    t.animal.position = *at;
                }
            }
        }
    }

    fn meet(&mut self, game: &mut Game, id: PlayerId, name: String) {
        game.party.peers.retain(|p| p.id != id);
        game.party.peers.push(Peer { id, name, pose: None, track: Track::default(), ship_track: Track::default(), at: DVec3::ZERO, ship: DVec3::ZERO, ship_way: DVec3::ZERO, walk_phase: 0.0, sprint: 0.0, swim: 0.0 });
        game.party.peers.sort_by_key(|p| p.id);
        self.heard.remove(&id);
    }
    fn part(&mut self, game: &mut Game, id: PlayerId) {
        let line = format!("{} saiu.", game.party.name(id));
        game.chat.print(line);
        game.party.peers.retain(|p| p.id != id);
        self.heard.remove(&id);
    }

    /// Ends the session: a guest leaves their profile with the host, the host
    /// waits for the profiles to reach the disk.
    pub fn leave(mut self, game: &mut Game, chunks: &mut ChunkStreamer) {
        if game.party.on {
            self.flush_edits(game, chunks);
            self.flush_rows(game, true);
            if !self.is_host() {
                self.send_profile(game);
            }
        }
        if let Role::Host(h) = &mut self.role {
            // Guests hand in their packs before the door shuts.
            let bytes = Arc::new(Msg::Refused("O anfitrião fechou o mundo.".into()).encode());
            let waiting: HashSet<Conn> = h.guests.keys().copied().collect();
            for conn in &waiting {
                self.link.send(*conn, Lane::Ordered, bytes.clone());
            }
            self.last_profiles(game, chunks, waiting);
        }
        self.store_grounds(game);
        drop(self.link);
        if let Role::Host(mut h) = self.role {
            h.profiles = None;
            if let Some(writer) = h.writer.take() {
                let _ = writer.join();
            }
        }
        game.party = Default::default();
        game.drops.shared = false;
        // The next session does not know these names.
        for drop in &mut game.drops.items {
            drop.uid = 0;
        }
        (game.enemies.prey, game.enemies.follows) = (Vec::new(), false);
        (game.exo.prey, game.exo.follows) = (Vec::new(), false);
        game.biosphere.prey = Vec::new();
        chunks.outbox = None;
        for track in game.enemies.items.iter_mut().map(|e| &mut e.remote).chain(game.exo.creatures.iter_mut().map(|c| &mut c.remote)) {
            *track = None;
        }
        for a in game.biosphere.animals.iter_mut().chain(game.livestock.iter_mut().map(|t| &mut t.animal)) {
            a.motion.remote = None;
        }
    }

    fn last_profiles(&mut self, game: &mut Game, chunks: &mut ChunkStreamer, mut waiting: HashSet<Conn>) {
        let until = Instant::now() + Duration::from_secs(3);
        while !waiting.is_empty() {
            match self.link.events.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Event::Got(conn, msg)) => {
                    let _ = self.from_guest(game, chunks, conn, msg);
                }
                Ok(Event::Closed(conn, _)) => {
                    waiting.remove(&conn);
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
    }
}

fn see(game: &mut Game, id: PlayerId, pose: Pose) {
    let Some(peer) = game.party.peers.iter_mut().find(|p| p.id == id) else { return };
    if peer.pose.is_some_and(|p| p.planet == pose.planet) {
        peer.track.report(id, (peer.at, 0.0), pose.at, 0.0);
        peer.ship_track.report(id, (peer.ship, 0.0), pose.ship, 0.0);
    } else {
        (peer.track, peer.ship_track) = (Track::new(id, pose.at, 0.0), Track::new(id, pose.ship, 0.0));
        (peer.at, peer.ship) = (pose.at, pose.ship);
    }
    peer.pose = Some(pose);
}

fn pose(game: &Game) -> Pose {
    let mark = |on: bool, bit: u8| if on { bit } else { 0 };
    let held = game.inventory.slots[game.inventory.selected];
    Pose {
        planet: game.planet.seed,
        mode: match game.mode {
            Mode::Foot => 0,
            Mode::Ship => 1,
            Mode::Mothership => 2,
        },
        at: game.astronaut,
        velocity: game.foot_velocity,
        yaw: game.yaw,
        pitch: game.pitch,
        ship: game.ship,
        ship_velocity: game.ship_velocity,
        flags: mark(game.crouched, flag::CROUCHED)
            | mark(game.swimming, flag::SWIMMING)
            | mark(game.sprint_blend > 0.5, flag::SPRINTING)
            | mark(game.mode != Mode::Foot || game.inventory.creative && !game.creative_mobs, flag::PEACEFUL)
            | mark(game.mode != Mode::Mothership && !game.ssto_orbiting, flag::SHIP_OUT)
            | mark(game.hands.aim > 0.5, flag::AIMING)
            | mark(game.hands.reload > 0.0, flag::RELOADING)
            | mark(game.guard_timer > 0.0, flag::GUARDING),
        arm: game.arm_sway(),
        held: if held.count > 0 { held.id } else { 0 },
        suit: game.inventory.suit,
        health: game.health as f32,
        // A shot travels as a stronger tremor (see `Senses::of`).
        vibration: (game.senses().noise / crate::simulation::exobio::CARRY_M) as f32,
        open: game.open_station,
    }
}

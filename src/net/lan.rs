//! Finding friends without an invite, on a network everyone is already in:
//! the house, or a virtual one such as Radmin VPN. The host answers "who is
//! open?" over UDP; the game itself then goes over the same encrypted
//! connection as always, straight to the address that answered.
use super::{
    link::Access,
    proto::{MAX_NAME, MAX_PLAYERS, VERSION},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// First of the doors a host answers at; a second game on the same machine
/// takes the next one.
pub const PORT: u16 = 24570;
const DOORS: u16 = 4;
const ASK: &[u8; 8] = b"JCRAFT?1";
const ANSWER: &[u8; 8] = b"JCRAFT!1";
/// Questions are at least as long as answers, so a host cannot be used to
/// flood somebody else.
const SIZE: usize = 512;
const EVERY: Duration = Duration::from_millis(1500);
const FORGET: Duration = Duration::from_secs(6);
const MAX_WORLDS: usize = 64;

/// The addresses of Radmin VPN.
pub fn is_radmin(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(v) if v.octets()[0] == 26)
}

/// House networks and the usual virtual ones (Radmin 26/8, Hamachi 25/8,
/// Tailscale and the like 100.64/10). The open internet gets no answer.
fn friendly(ip: IpAddr) -> bool {
    let IpAddr::V4(v) = ip else { return ip.is_loopback() };
    let [a, b, ..] = v.octets();
    v.is_private() || v.is_loopback() || v.is_link_local() || a == 26 || a == 25 || a == 100 && (64..128).contains(&b)
}

/// This machine's address on each such network. No packet leaves: the system
/// only says which address it would use.
pub fn addresses() -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    for to in [[26, 0, 0, 1], [26, 255, 255, 254], [25, 0, 0, 1], [192, 168, 0, 1], [192, 168, 1, 1], [10, 0, 0, 1], [172, 16, 0, 1], [100, 64, 0, 1], [8, 8, 8, 8]] {
        let found = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|s| s.connect((Ipv4Addr::from(to), 9)).and_then(|()| s.local_addr()));
        if let Ok(SocketAddr::V4(at)) = found {
            if friendly(IpAddr::V4(*at.ip())) && !at.ip().is_loopback() && !out.contains(at.ip()) {
                out.push(*at.ip());
            }
        }
    }
    out.sort_by_key(|ip| !is_radmin(IpAddr::V4(*ip)));
    out
}

/// What a host says about itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Card {
    version: String,
    host: [u8; 32],
    token: [u8; 8],
    /// Where the game's own connection listens.
    port: u16,
    world: String,
    owner: String,
    players: u8,
}

impl Card {
    fn valid(&self) -> bool {
        self.version.len() < 32 && self.world.chars().count() <= 48 && self.owner.chars().count() <= MAX_NAME && self.port != 0
    }
}

/// An open world somewhere on the network.
#[derive(Clone, Debug)]
pub struct Found {
    pub world: String,
    pub owner: String,
    pub players: u8,
    pub at: SocketAddr,
    /// The other side runs another version of the game.
    pub other_version: Option<String>,
    pub(super) host: [u8; 32],
    pub(super) token: [u8; 8],
}

impl Found {
    pub fn full(&self) -> bool {
        usize::from(self.players) >= MAX_PLAYERS
    }
}

struct Worker {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Worker {
    fn start(name: &str, work: impl FnOnce(&AtomicBool) + Send + 'static) -> std::io::Result<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::Builder::new().name(name.into()).spawn(move || work(&seen))?;
        Ok(Self { stop, thread: Some(thread) })
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Answers for an open world for as long as it lives.
pub struct Beacon {
    _worker: Worker,
    players: Arc<AtomicUsize>,
    pub door: u16,
}

impl Beacon {
    /// `sockets` are those of the game's connection, once it has any.
    pub(super) fn open(host: [u8; 32], access: Arc<Mutex<Access>>, sockets: Arc<Mutex<Vec<SocketAddr>>>, world: &str, owner: &str) -> std::io::Result<Self> {
        let mut result = Err(std::io::ErrorKind::AddrInUse.into());
        for door in PORT..PORT + DOORS {
            result = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, door)).map(|s| (s, door));
            if result.is_ok() {
                break;
            }
        }
        let (socket, door) = result?;
        socket.set_read_timeout(Some(Duration::from_millis(300)))?;
        let players = Arc::new(AtomicUsize::new(1));
        let (world, owner, count) = (world.chars().take(48).collect::<String>(), owner.to_owned(), players.clone());
        let worker = Worker::start("beacon", move |stop| {
            let mut buffer = [0; SIZE + 1];
            while !stop.load(Ordering::Relaxed) {
                let Ok((size, from)) = socket.recv_from(&mut buffer) else { continue };
                if size != SIZE || !friendly(from.ip()) || buffer[..8] != *ASK {
                    continue;
                }
                let port = sockets.lock().ok().and_then(|s| s.iter().find(|a| a.is_ipv4()).map(SocketAddr::port));
                let (Some(port), Some(token)) = (port, access.lock().ok().map(|a| a.token)) else { continue };
                let card = Card { version: VERSION.into(), host, token, port, world: world.clone(), owner: owner.clone(), players: count.load(Ordering::Relaxed) as u8 };
                let Ok(card) = postcard::to_stdvec(&card) else { continue };
                let answer = [&ANSWER[..], &buffer[8..16], &card].concat();
                if answer.len() <= SIZE {
                    let _ = socket.send_to(&answer, from);
                }
            }
        })?;
        Ok(Self { _worker: worker, players, door })
    }
    pub fn count(&self, players: usize) {
        self.players.store(players, Ordering::Relaxed);
    }
}

/// Asks around while the page of open worlds is on the screen.
pub struct Search {
    _worker: Worker,
    found: Arc<Mutex<HashMap<[u8; 32], (Found, Instant)>>>,
    /// An address typed by the player, asked directly.
    direct: Arc<Mutex<Option<Ipv4Addr>>>,
    pub mine: Vec<Ipv4Addr>,
}

impl Search {
    pub fn start() -> std::io::Result<Self> {
        let found = Arc::<Mutex<HashMap<_, _>>>::default();
        let direct = Arc::<Mutex<Option<Ipv4Addr>>>::default();
        let mine = addresses();
        // One socket for each network: a broadcast leaves through one only.
        let mut sockets = Vec::new();
        for ip in mine.iter().copied().chain([Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED]) {
            let Ok(s) = UdpSocket::bind((ip, 0)) else { continue };
            s.set_broadcast(true)?;
            s.set_nonblocking(true)?;
            sockets.push((ip, s));
        }
        let (list, typed) = (found.clone(), direct.clone());
        let worker = Worker::start("search", move |stop| {
            let mut asked: Option<Instant> = None;
            let nonce: [u8; 8] = super::link::new_token();
            let mut question = [0; SIZE];
            question[..8].copy_from_slice(ASK);
            question[8..16].copy_from_slice(&nonce);
            let mut buffer = [0; SIZE + 1];
            while !stop.load(Ordering::Relaxed) {
                if asked.map_or(true, |a| a.elapsed() >= EVERY) {
                    asked = Some(Instant::now());
                    let friend = typed.lock().ok().and_then(|t| *t);
                    for (ip, socket) in &sockets {
                        let mut to = Vec::new();
                        if ip.is_unspecified() {
                            to.extend(friend);
                        } else if ip.is_loopback() {
                            to.push(*ip);
                        } else {
                            to.push(Ipv4Addr::BROADCAST);
                            if is_radmin(IpAddr::V4(*ip)) {
                                to.push(Ipv4Addr::new(26, 255, 255, 255));
                            }
                        }
                        for (to, door) in to.iter().flat_map(|to| (PORT..PORT + DOORS).map(move |d| (*to, d))) {
                            let _ = socket.send_to(&question, (to, door));
                        }
                    }
                }
                for (_, socket) in &sockets {
                    // Windows reports the closed doors here too: go on.
                    for _ in 0..MAX_WORLDS {
                        let (size, from) = match socket.recv_from(&mut buffer) {
                            Ok(got) => got,
                            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                            Err(_) => continue,
                        };
                        let Some(world) = read(&buffer[..size], &nonce, from) else { continue };
                        let Ok(mut list) = list.lock() else { return };
                        keep(&mut list, world);
                    }
                }
                if let Ok(mut list) = list.lock() {
                    list.retain(|_, (_, seen)| seen.elapsed() < FORGET);
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        })?;
        Ok(Self { _worker: worker, found, direct, mine })
    }

    /// Also asks this address, for networks that carry no broadcast. True
    /// when the text is an address.
    pub fn ask(&self, text: &str) -> bool {
        let ip = text.trim().parse::<Ipv4Addr>().ok();
        if let Ok(mut direct) = self.direct.lock() {
            *direct = ip;
        }
        ip.is_some()
    }

    pub fn worlds(&self) -> Vec<Found> {
        let mut out: Vec<Found> = self.found.lock().map(|l| l.values().map(|f| f.0.clone()).collect()).unwrap_or_default();
        out.sort_by(|a, b| (&a.owner, &a.world, a.host).cmp(&(&b.owner, &b.world, b.host)));
        out
    }
}

/// The same world may answer from two networks: this machine first, then
/// Radmin, then whichever came first.
fn keep(list: &mut HashMap<[u8; 32], (Found, Instant)>, world: Found) {
    let rank = |at: SocketAddr| if at.ip().is_loopback() { 0 } else if is_radmin(at.ip()) { 1 } else { 2 };
    if let Some((old, seen)) = list.get(&world.host) {
        if old.at != world.at && rank(old.at) <= rank(world.at) && seen.elapsed() < EVERY * 2 {
            return;
        }
    }
    if list.len() < MAX_WORLDS || list.contains_key(&world.host) {
        list.insert(world.host, (world, Instant::now()));
    }
}

fn read(bytes: &[u8], nonce: &[u8; 8], from: SocketAddr) -> Option<Found> {
    let card = bytes.strip_prefix(ANSWER)?.strip_prefix(nonce)?;
    let card = postcard::from_bytes::<Card>(card).ok().filter(Card::valid)?;
    Some(Found {
        other_version: (card.version != VERSION).then_some(card.version),
        world: card.world,
        owner: card.owner,
        players: card.players,
        at: SocketAddr::new(from.ip(), card.port),
        host: card.host,
        token: card.token,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_neighbours_get_an_answer() {
        for ip in ["26.14.3.9", "192.168.0.7", "10.1.2.3", "172.20.0.1", "25.3.3.3", "100.100.1.1", "127.0.0.1"] {
            assert!(friendly(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "200.147.3.157", "100.20.1.1", "172.40.0.1", "2001:db8::1"] {
            assert!(!friendly(ip.parse().unwrap()), "{ip}");
        }
        assert!(is_radmin("26.1.1.1".parse().unwrap()) && !is_radmin("192.168.0.1".parse().unwrap()));
    }

    /// Real sockets on this machine: a host is found without an invite, told
    /// how many are in, and entered through the address that answered.
    #[test]
    fn an_open_world_is_found_and_entered_without_an_invite() {
        use super::super::link::{new_key, new_token, public, Event, Link};
        let secret = new_key();
        let access = Access { token: new_token(), ..Default::default() };
        let host = Link::start(secret, access, None, true);
        let beacon = Beacon::open(public(&secret), host.access.clone(), host.bound.clone(), "Vega", "Bia").unwrap();
        beacon.count(3);
        let search = Search::start().unwrap();
        assert!(search.ask(" 127.0.0.1 ") && !search.ask("casa"));
        let until = Instant::now() + Duration::from_secs(15);
        let world = loop {
            if let Some(w) = search.worlds().into_iter().find(|w| w.host == public(&secret)) {
                break w;
            }
            assert!(Instant::now() < until, "never answered");
            std::thread::sleep(Duration::from_millis(50));
        };
        assert_eq!((world.world.as_str(), world.owner.as_str(), world.players), ("Vega", "Bia", 3));
        assert!(world.other_version.is_none() && !world.full());
        let _guest = Link::join_at(new_key(), world.host, world.at, world.token, "Ana".into());
        loop {
            match host.events.recv_timeout(until.saturating_duration_since(Instant::now())).expect("the guest in time") {
                Event::Joined(_, _, name) => break assert_eq!(name, "Ana"),
                Event::Failed(why) => panic!("{why}"),
                _ => {}
            }
        }
        drop(beacon);
        assert!(UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).is_ok());
    }

    #[test]
    fn an_answer_to_somebody_else_or_a_broken_one_is_ignored() {
        let from = "26.1.2.3:24570".parse().unwrap();
        let card = Card { version: VERSION.into(), host: [3; 32], token: [4; 8], port: 5555, world: "Lar".into(), owner: "Ana".into(), players: 2 };
        let answer = |c: &Card| [&ANSWER[..], &[7; 8], &postcard::to_stdvec(c).unwrap()].concat();
        let good = read(&answer(&card), &[7; 8], from).unwrap();
        assert_eq!((good.at, good.other_version, good.host), ("26.1.2.3:5555".parse().unwrap(), None, [3; 32]));
        assert!(read(&answer(&card), &[8; 8], from).is_none());
        assert!(read(&answer(&card)[..20], &[7; 8], from).is_none());
        assert!(read(&answer(&Card { owner: "x".repeat(400), ..card.clone() }), &[7; 8], from).is_none());
        assert!(read(&answer(&Card { version: "1/2".into(), ..card }), &[7; 8], from).unwrap().other_version.is_some());
    }
}

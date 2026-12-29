//! The wire: a QUIC endpoint on its own thread, spoken to through channels.
//!
//! Players dial the host by its public key. iroh finds the way through both
//! routers (hole punching, UPnP) and falls back to an encrypted relay, so
//! nobody opens a port.
use super::proto::{Msg, MAX_MESSAGE, MAX_PLAYERS, VERSION};
use iroh::{
    endpoint::{presets, Connection, QuicTransportConfig, RecvStream, SendStream},
    Endpoint, EndpointAddr, PublicKey, SecretKey,
};
use iroh_mdns_address_lookup::MdnsAddressLookup;
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
    time::Duration,
};
use tokio::sync::mpsc as chan;

const ALPN: &[u8] = b"jaramelocraft/1";
const HELLO_WAIT: Duration = Duration::from_secs(12);
/// A machine that vanished is noticed after this long.
const SILENCE: Duration = Duration::from_secs(14);
const DIAL_WAIT: Duration = Duration::from_secs(40);
/// Unread snapshots of a slow connection are skipped, never queued.
const MAX_SNAPSHOTS: usize = 3;

pub type Conn = u32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// In order, nothing lost.
    Ordered,
    /// Whole, but may arrive late or be skipped.
    Snapshot,
    /// One packet, may be lost.
    Datagram,
}

pub enum Event {
    /// Friends can dial: from anywhere once the relay knows this host, until
    /// then from the same local network.
    Online(bool),
    Joined(Conn, [u8; 32], String),
    Got(Conn, Msg),
    Closed(Conn, String),
    /// Nothing works; the session is over.
    Failed(String),
}

enum Order {
    Send(Conn, Lane, Arc<Vec<u8>>),
    Close(Conn, String),
}

/// Who may come in; changed while the endpoint runs.
#[derive(Clone, Default)]
pub struct Access {
    pub token: [u8; 8],
    pub banned: Vec<[u8; 32]>,
}

pub struct Link {
    /// `None` once closing.
    orders: Option<chan::UnboundedSender<Order>>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub events: mpsc::Receiver<Event>,
    pub access: Arc<Mutex<Access>>,
    routes: Routes,
    /// Local sockets, for whoever dials an address (`lan`).
    pub(super) bound: Arc<Mutex<Vec<std::net::SocketAddr>>>,
}

type Routes = Arc<Mutex<HashMap<Conn, Connection>>>;

/// Host key and room token, as the text a friend pastes.
pub fn code(host: &[u8; 32], token: &[u8; 8]) -> String {
    host.iter().chain(token).map(|b| format!("{b:02x}")).collect()
}
pub fn parse_code(text: &str) -> Option<([u8; 32], [u8; 8])> {
    let hex: Vec<u8> = text.chars().filter(char::is_ascii_hexdigit).map(|c| c.to_digit(16).expect("filtered") as u8).collect();
    let clean = text.chars().all(|c| c.is_ascii_hexdigit() || c.is_whitespace() || c == '-');
    if hex.len() != 80 || !clean {
        return None;
    }
    let bytes: Vec<u8> = hex.chunks(2).map(|p| p[0] << 4 | p[1]).collect();
    let key: [u8; 32] = bytes[..32].try_into().ok()?;
    PublicKey::from_bytes(&key).ok()?;
    Some((key, bytes[32..].try_into().ok()?))
}

pub fn new_key() -> [u8; 32] {
    SecretKey::generate().to_bytes()
}
pub fn new_token() -> [u8; 8] {
    new_key()[..8].try_into().expect("8 of 32 bytes")
}
pub fn public(secret: &[u8; 32]) -> [u8; 32] {
    *SecretKey::from_bytes(secret).public().as_bytes()
}

impl Link {
    pub fn host(secret: [u8; 32], access: Access) -> Self {
        Self::start(secret, access, None, false)
    }
    pub fn join(secret: [u8; 32], host: [u8; 32], token: [u8; 8], name: String) -> Self {
        let to = PublicKey::from_bytes(&host).map(EndpointAddr::from).ok();
        Self::start(secret, Access { token, ..Default::default() }, Some((to, name)), false)
    }

    /// To a host whose address is known: no server on the internet is asked.
    pub fn join_at(secret: [u8; 32], host: [u8; 32], at: std::net::SocketAddr, token: [u8; 8], name: String) -> Self {
        let to = PublicKey::from_bytes(&host).map(|key| EndpointAddr::from_parts(key, [iroh::TransportAddr::Ip(at)])).ok();
        Self::start(secret, Access { token, ..Default::default() }, Some((to, name)), true)
    }

    pub(super) fn start(secret: [u8; 32], access: Access, dial: Option<(Option<EndpointAddr>, String)>, offline: bool) -> Self {
        let (orders, inbox) = chan::unbounded_channel();
        let (out, events) = mpsc::channel();
        let access = Arc::new(Mutex::new(access));
        let routes = Routes::default();
        let bound = Arc::<Mutex<Vec<_>>>::default();
        let (shared, known, sockets) = (access.clone(), routes.clone(), bound.clone());
        let failed = out.clone();
        let spawned = std::thread::Builder::new().name("net".into()).spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
                Ok(r) => r,
                Err(e) => return drop(out.send(Event::Failed(format!("Rede indisponível: {e}")))),
            };
            if let Err(why) = runtime.block_on(serve(secret, shared, known, sockets, dial, offline, inbox, out.clone())) {
                let _ = out.send(Event::Failed(why));
            }
            runtime.shutdown_timeout(Duration::from_secs(1));
        });
        let thread = spawned.map_err(|e| failed.send(Event::Failed(e.to_string()))).ok();
        Self { orders: Some(orders), thread, events, access, routes, bound }
    }

    /// Where another endpoint on this machine finds this one.
    #[cfg(test)]
    pub(super) fn nearby(&self, secret: &[u8; 32]) -> EndpointAddr {
        let port = self.bound.lock().unwrap().iter().find(|a| a.is_ipv4()).expect("bound").port();
        let at = iroh::TransportAddr::Ip(([127, 0, 0, 1], port).into());
        EndpointAddr::from_parts(PublicKey::from_bytes(&public(secret)).unwrap(), [at])
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            let _ = orders.send(order);
        }
    }
    pub fn send(&self, to: Conn, lane: Lane, bytes: Arc<Vec<u8>>) {
        self.order(Order::Send(to, lane, bytes));
    }
    /// Says why, then hangs up.
    pub fn close(&self, conn: Conn, why: &str) {
        self.order(Order::Close(conn, why.into()));
    }
    /// Round trip in ms, and whether the data goes through a relay.
    pub fn route(&self, conn: Conn) -> Option<(u32, bool)> {
        let routes = self.routes.lock().ok()?;
        let paths = routes.get(&conn)?.paths();
        let best = paths.iter().find(|p| p.is_selected())?;
        Some((best.rtt().as_millis() as u32, best.is_relay()))
    }
}

impl Drop for Link {
    /// Waits for what was queued (the last profile, the last edits) to leave,
    /// a few seconds at most.
    fn drop(&mut self) {
        self.orders = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

async fn serve(
    secret: [u8; 32],
    access: Arc<Mutex<Access>>,
    routes: Routes,
    sockets: Arc<Mutex<Vec<std::net::SocketAddr>>>,
    dial: Option<(Option<EndpointAddr>, String)>,
    offline: bool,
    mut inbox: chan::UnboundedReceiver<Order>,
    out: mpsc::Sender<Event>,
) -> Result<(), String> {
    let builder = if offline { Endpoint::builder(presets::Minimal).relay_mode(iroh::RelayMode::Disabled) } else { Endpoint::builder(presets::N0) };
    let endpoint = builder
        .secret_key(SecretKey::from_bytes(&secret))
        .alpns(vec![ALPN.to_vec()])
        .transport_config(QuicTransportConfig::builder().max_idle_timeout(SILENCE.try_into().ok()).build())
        .bind()
        .await
        .map_err(|e| format!("Rede indisponível: {e}"))?;
    // Friends in the same house find each other without internet.
    if !offline {
        match MdnsAddressLookup::builder().advertise(dial.is_none()).build(endpoint.id()) {
            Ok(near) => drop(endpoint.address_lookup().map(|all| all.add(near))),
            Err(e) => eprintln!("[REDE] busca na rede local indisponível: {e}"),
        }
    }
    if let Ok(mut s) = sockets.lock() {
        *s = endpoint.bound_sockets();
    }
    let (ready, mut arrivals) = chan::channel::<(Conn, Connection, SendStream)>(MAX_PLAYERS);
    match dial {
        Some((to, name)) => {
            let to = to.ok_or("Código de convite inválido.")?;
            let token = access.lock().map_err(|e| e.to_string())?.token;
            let call = async {
                let conn = endpoint.connect(to, ALPN).await.map_err(|e| format!("Não achei o anfitrião: {e}"))?;
                let (mut send, recv) = conn.open_bi().await.map_err(|e| e.to_string())?;
                let hello = Msg::Hello { version: VERSION.into(), token, name };
                write(&mut send, &hello.encode()).await.map_err(|e| e.to_string())?;
                Ok::<_, String>((conn, send, recv))
            };
            let (conn, send, recv) = tokio::time::timeout(DIAL_WAIT, call).await.map_err(|_| "O anfitrião não respondeu. Ele está com o mundo aberto?".to_owned())??;
            let id = *conn.remote_id().as_bytes();
            let _ = ready.send((0, conn.clone(), send)).await;
            let _ = out.send(Event::Joined(0, id, String::new()));
            tokio::spawn(listen(0, conn, recv, out.clone()));
        }
        None => {
            let (host, online) = (endpoint.clone(), out.clone());
            tokio::spawn(async move {
                if !offline && tokio::time::timeout(Duration::from_secs(10), host.online()).await.is_err() {
                    let _ = online.send(Event::Online(false));
                    host.online().await;
                }
                let _ = online.send(Event::Online(true));
            });
            tokio::spawn(admit(endpoint.clone(), access, ready.clone(), out.clone()));
        }
    }
    let mut writers = tokio::task::JoinSet::new();
    let mut lines: HashMap<Conn, (Connection, chan::UnboundedSender<Option<Arc<Vec<u8>>>>, Arc<AtomicUsize>)> = HashMap::new();
    loop {
        tokio::select! {
            biased;
            Some((id, conn, mut send)) = arrivals.recv() => {
                let (line, mut queue) = chan::unbounded_channel::<Option<Arc<Vec<u8>>>>();
                if let Ok(mut r) = routes.lock() {
                    r.insert(id, conn.clone());
                }
                lines.insert(id, (conn, line, Arc::default()));
                writers.spawn(async move {
                    while let Some(Some(bytes)) = queue.recv().await {
                        if write(&mut send, &bytes).await.is_err() {
                            return;
                        }
                    }
                    let _ = send.finish();
                    let _ = tokio::time::timeout(Duration::from_secs(3), send.stopped()).await;
                });
            }
            order = inbox.recv() => match order {
                // The game dropped the link: say goodbye and stop.
                None => break,
                Some(Order::Close(id, why)) => if let Some((conn, line, _)) = lines.remove(&id) {
                    if let Ok(mut r) = routes.lock() {
                        r.remove(&id);
                    }
                    let _ = line.send(Some(Arc::new(Msg::Refused(why).encode())));
                    let _ = line.send(None);
                    tokio::spawn(async move {
                        // Lets the reason arrive before the line goes dead.
                        tokio::time::sleep(Duration::from_millis(1500)).await;
                        conn.close(1_u32.into(), b"closed");
                    });
                },
                Some(Order::Send(id, lane, bytes)) => if let Some((conn, line, busy)) = lines.get(&id) {
                    match lane {
                        Lane::Ordered => drop(line.send(Some(bytes))),
                        Lane::Datagram => drop(conn.send_datagram(bytes.to_vec().into())),
                        Lane::Snapshot if busy.load(Ordering::Relaxed) < MAX_SNAPSHOTS => {
                            busy.fetch_add(1, Ordering::Relaxed);
                            let (conn, busy) = (conn.clone(), busy.clone());
                            tokio::spawn(async move {
                                if let Ok(mut s) = conn.open_uni().await {
                                    let sent = s.write_all(&bytes).await.is_ok() && s.finish().is_ok();
                                    if sent {
                                        let _ = tokio::time::timeout(Duration::from_secs(2), s.stopped()).await;
                                    }
                                }
                                busy.fetch_sub(1, Ordering::Relaxed);
                            });
                        }
                        Lane::Snapshot => {}
                    }
                },
            },
        }
    }
    for (_, line, _) in lines.values() {
        let _ = line.send(None);
    }
    let _ = tokio::time::timeout(Duration::from_secs(4), async { while writers.join_next().await.is_some() {} }).await;
    for (conn, ..) in lines.values() {
        conn.close(0_u32.into(), b"bye");
    }
    let _ = tokio::time::timeout(Duration::from_secs(2), endpoint.close()).await;
    Ok(())
}

/// Lets in whoever shows the room token and runs the same build.
async fn admit(endpoint: Endpoint, access: Arc<Mutex<Access>>, ready: chan::Sender<(Conn, Connection, SendStream)>, out: mpsc::Sender<Event>) {
    let seats = Arc::new(tokio::sync::Semaphore::new(MAX_PLAYERS - 1));
    let mut next = 0;
    while let Some(incoming) = endpoint.accept().await {
        // Strangers hold a seat for `HELLO_WAIT` at most.
        let Ok(seat) = seats.clone().try_acquire_owned() else {
            incoming.refuse();
            continue;
        };
        next += 1;
        let (id, access, ready, out) = (next, access.clone(), ready.clone(), out.clone());
        tokio::spawn(async move {
            let _seat = seat;
            let greet = async {
                let conn = incoming.accept().ok()?.await.ok()?;
                let (mut send, mut recv) = conn.accept_bi().await.ok()?;
                let hello = Msg::decode(&read(&mut recv, 1024).await?)?;
                let Msg::Hello { version, token, name } = hello else { return None };
                let key = *conn.remote_id().as_bytes();
                let why = {
                    let a = access.lock().ok()?;
                    if token != a.token {
                        Some("Convite vencido: peça o código novo.".to_owned())
                    } else if a.banned.contains(&key) {
                        Some("O anfitrião removeu você deste mundo.".to_owned())
                    } else {
                        (version != VERSION).then(|| format!("Versões diferentes: o anfitrião usa {VERSION} e você {version}."))
                    }
                };
                if let Some(why) = why {
                    let _ = write(&mut send, &Msg::Refused(why).encode()).await;
                    let _ = send.finish();
                    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
                    conn.close(1_u32.into(), b"refused");
                    return None;
                }
                Some((conn, send, recv, key, name))
            };
            let Ok(Some((conn, send, recv, key, name))) = tokio::time::timeout(HELLO_WAIT, greet).await else { return };
            // Known to the writer before the game can answer it.
            if ready.send((id, conn.clone(), send)).await.is_ok() {
                let _ = out.send(Event::Joined(id, key, name));
                listen(id, conn, recv, out).await;
            }
        });
    }
}

/// Everything that arrives on one connection, until it ends.
async fn listen(id: Conn, conn: Connection, mut recv: RecvStream, out: mpsc::Sender<Event>) {
    let got = |bytes: &[u8]| match Msg::decode(bytes) {
        Some(msg) => out.send(Event::Got(id, msg)).map_err(|_| "fim".to_owned()),
        None => Err(format!("mensagem {} inválida", bytes.first().copied().unwrap_or_default())),
    };
    let ordered = async {
        loop {
            match read(&mut recv, MAX_MESSAGE).await {
                Some(bytes) => got(&bytes)?,
                None => return Err::<(), String>("conexão encerrada".into()),
            }
        }
    };
    let snapshots = async {
        loop {
            let Ok(mut s) = conn.accept_uni().await else { return std::future::pending::<Result<(), String>>().await };
            // One that was cut short is simply skipped.
            if let Ok(bytes) = s.read_to_end(1 << 20).await {
                got(&bytes)?;
            }
        }
    };
    let datagrams = async {
        loop {
            let Ok(bytes) = conn.read_datagram().await else { return std::future::pending::<Result<(), String>>().await };
            got(&bytes)?;
        }
    };
    let ended = tokio::select! { r = ordered => r, r = snapshots => r, r = datagrams => r };
    conn.close(0_u32.into(), b"");
    let _ = out.send(Event::Closed(id, ended.err().unwrap_or_default()));
}

async fn write(send: &mut SendStream, bytes: &[u8]) -> Result<(), iroh::endpoint::WriteError> {
    send.write_all(&(bytes.len() as u32).to_le_bytes()).await?;
    send.write_all(bytes).await
}

async fn read(recv: &mut RecvStream, limit: usize) -> Option<Vec<u8>> {
    let mut size = [0; 4];
    recv.read_exact(&mut size).await.ok()?;
    let size = u32::from_le_bytes(size) as usize;
    if size > limit {
        return None;
    }
    let mut bytes = vec![0; size];
    recv.read_exact(&mut bytes).await.ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn wait<T>(link: &Link, mut pick: impl FnMut(Event) -> Option<T>) -> T {
        let until = Instant::now() + Duration::from_secs(20);
        loop {
            let event = link.events.recv_timeout(until.saturating_duration_since(Instant::now())).expect("an event in time");
            if let Event::Failed(why) = &event {
                panic!("{why}");
            }
            if let Some(v) = pick(event) {
                return v;
            }
        }
    }

    #[test]
    fn an_invite_survives_copy_and_paste_and_rejects_the_rest() {
        let (key, token) = (public(&new_key()), new_token());
        let text = code(&key, &token);
        assert_eq!(parse_code(&format!("  {}\n{} ", &text[..40], &text[40..].to_uppercase())), Some((key, token)));
        assert!(parse_code(&text[1..]).is_none());
        assert!(parse_code(&format!("g{}", &text[1..])).is_none());
    }

    /// Two real endpoints on this machine: greeting, the three lanes, a wrong
    /// token and a goodbye that still delivers what was queued.
    #[test]
    fn two_endpoints_meet_talk_and_part() {
        let secret = new_key();
        let token = new_token();
        let host = Link::start(secret, Access { token, banned: Vec::new() }, None, true);
        wait(&host, |e| matches!(e, Event::Online(_)).then_some(()));
        let to = host.nearby(&secret);
        let wrong = Link::start(new_key(), Access::default(), Some((Some(to.clone()), "intruso".into())), true);
        let why = wait(&wrong, |e| match e {
            Event::Got(0, Msg::Refused(why)) => Some(why),
            _ => None,
        });
        assert!(why.contains("Convite"));
        let me = new_key();
        let guest = Link::start(me, Access { token, ..Default::default() }, Some((Some(to), "Ana".into())), true);
        let (conn, key, name) = wait(&host, |e| match e {
            Event::Joined(c, k, n) => Some((c, k, n)),
            _ => None,
        });
        assert_eq!((key, name.as_str()), (public(&me), "Ana"));
        wait(&guest, |e| matches!(e, Event::Joined(..)).then_some(()));
        let send = |link: &Link, to, lane, msg: Msg| link.send(to, lane, Arc::new(msg.encode()));
        let long = "x".repeat(2000);
        for i in 0..50 {
            send(&host, conn, Lane::Ordered, Msg::Chat(format!("{i}{long}")));
        }
        for i in 0..50 {
            wait(&guest, |e| match e {
                Event::Got(0, Msg::Chat(t)) => {
                    assert_eq!(t, format!("{i}{long}"));
                    Some(())
                }
                _ => None,
            });
        }
        send(&host, conn, Lane::Snapshot, Msg::SetTime(7.0));
        wait(&guest, |e| matches!(e, Event::Got(0, Msg::SetTime(t)) if t == 7.0).then_some(()));
        for _ in 0..20 {
            send(&host, conn, Lane::Datagram, Msg::Ready(9));
        }
        wait(&guest, |e| matches!(e, Event::Got(0, Msg::Ready(9))).then_some(()));
        assert!(host.route(conn).is_some_and(|(_, relay)| !relay));
        send(&guest, 0, Lane::Ordered, Msg::Chat("tchau".into()));
        drop(guest);
        wait(&host, |e| matches!(e, Event::Got(_, Msg::Chat(t)) if t == "tchau").then_some(()));
        wait(&host, |e| matches!(e, Event::Closed(..)).then_some(()));
    }

}

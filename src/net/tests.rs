//! Two whole games on this machine, joined by the real transport.
use super::*;
use crate::{
    rendering::window::restore,
    simulation::enemies::EnemyKind,
    stations::Station,
    voxel::{block::{Voxel, CHEST}, storage::DeltaStore},
};

struct Side {
    game: Game,
    chunks: ChunkStreamer,
    net: Session,
}

impl Side {
    fn beat(&mut self) {
        let signals = self.net.receive(&mut self.game, &mut self.chunks, 0.005);
        self.net.send(&mut self.game, &mut self.chunks, 0.005);
        let _ = self.chunks.receive();
        for signal in &signals {
            if let Signal::Ended(why) = signal {
                panic!("{}: {why}", if self.net.is_host() { "host" } else { "guest" });
            }
        }
    }
    fn voxel(&self, cell: (ChunkPos, [u8; 3])) -> Option<Voxel> {
        self.chunks.chunks.get(&cell.0).map(|c| c.get(cell.1[0].into(), cell.1[1].into(), cell.1[2].into()))
    }
    fn edit(&mut self, cell: (ChunkPos, [u8; 3]), id: u16) {
        assert!(matches!(self.chunks.edit(cell.0, cell.1, Voxel { id, ..Default::default() }), Ok(true)));
    }
    fn carried(&self, id: u16) -> u32 {
        self.game.inventory.slots.iter().filter(|s| s.id == id).map(|s| u32::from(s.count)).sum()
    }
}

fn until(what: &str, a: &mut Side, b: &mut Side, done: impl Fn(&Side, &Side) -> bool) {
    let start = Instant::now();
    while !done(a, b) {
        assert!(start.elapsed() < Duration::from_secs(20), "never happened: {what}");
        a.beat();
        b.beat();
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn enter(host: &mut Side, key: [u8; 32]) -> Side {
    let Role::Host(h) = &host.net.role else { unreachable!() };
    let to = host.net.link.nearby(&h.room.secret);
    let link = Link::start(key, Access { token: h.room.token, ..Default::default() }, Some((Some(to), "Ana".into())), true);
    let mut net = Session::new(link, Role::Visitor(Visitor::default()), "");
    let own = Planet::generate(3, 0);
    let mut game = Game::new(own.clone(), 3);
    let mut chunks = ChunkStreamer::new(3, own.seed, own.radius_m, None);
    let start = Instant::now();
    let save = loop {
        assert!(start.elapsed() < Duration::from_secs(20), "no welcome");
        host.beat();
        let mut signals = net.receive(&mut game, &mut chunks, 0.005).into_iter();
        if let Some(Signal::Enter(save)) = signals.next() {
            break save;
        }
        std::thread::sleep(Duration::from_millis(3));
    };
    let (game, chunks) = restore(&save, 3, Some(Arc::new(DeltaStore::in_memory())));
    let mut side = Side { game, chunks, net };
    side.net.entered(&mut side.game, &mut side.chunks);
    let planet = host.game.planet.seed;
    assert_eq!(side.game.planet.seed, planet, "the same world");
    until("the terrain arrives", host, &mut side, |_, g| g.net.ready(planet));
    side
}

/// Three at once: what one guest does reaches the other through the host.
#[test]
fn three_players_share_villages_worms_villagers_and_far_ground() {
    use crate::{simulation::{titans::{Worm, WormState}, villagers::{self, Clade, Villager}}, universe::{exobio, megaslots::{Slot, Use}}};
    let dir = std::env::temp_dir().join(format!("aether-net3-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let nav = crate::navigation::MothershipNavigationController::new(777);
    let planet = nav.planets()[0].clone();
    let far = nav.planets()[1].seed;
    let mut game = Game::new(planet.clone(), 777);
    crate::rendering::window::dock_mothership(&mut game);
    game.mode = Mode::Foot;
    game.ship = game.astronaut + DVec3::Y * 9.0;
    // Left there on another day.
    let item = crate::tools::MEAT;
    let old: Drops = vec![([planet.radius_m, 5.0, 5.0], Stack { id: item, count: 7, wear: 0 })];
    crate::core::save_file::write(&session_save::drops_path(&dir, far), &old).unwrap();
    let mut chunks = ChunkStreamer::new(777, planet.seed, planet.radius_m, Some(dir.clone()));
    let room = Room::open(&dir).unwrap();
    let net = Session::host_on(Link::start(room.secret, room.access(), None, true), room, &mut game, &mut chunks, &dir).unwrap();
    let mut host = Side { game, chunks, net };
    let start = Instant::now();
    while !host.net.online {
        assert!(start.elapsed() < Duration::from_secs(20));
        host.beat();
    }
    let mut ana = enter(&mut host, link::new_key());
    let mut bia = enter(&mut host, link::new_key());
    let all = |what: &str, host: &mut Side, ana: &mut Side, bia: &mut Side, done: &dyn Fn(&Side, &Side, &Side) -> bool| {
        let start = Instant::now();
        while !done(host, ana, bia) {
            assert!(start.elapsed() < Duration::from_secs(20), "never happened: {what}");
            host.beat();
            ana.beat();
            bia.beat();
            std::thread::sleep(Duration::from_millis(3));
        }
    };
    let here = host.game.astronaut;
    (ana.game.astronaut, bia.game.astronaut) = (here + DVec3::Z * 2.0, here - DVec3::Z * 2.0);
    all("everybody sees everybody", &mut host, &mut ana, &mut bia, &|h, a, b| {
        [h, a, b].iter().all(|s| s.game.party.peers.iter().filter(|p| p.pose.is_some()).count() == 2)
    });
    assert!(host.game.party.leads() && !ana.game.party.leads() && !bia.game.party.leads());

    // One guest trades: the shelf is emptier for the other.
    villagers::record_trade(&mut ana.game.progress.villages, 42, 100.0);
    all("the trade", &mut host, &mut ana, &mut bia, &|h, _, b| {
        [h, b].iter().all(|s| villagers::stock(&s.game.progress.villages, 42, 100.0) == villagers::STOCK - 1)
    });

    // One guest wakes the worm: it rises for all, at the same spot.
    let slot = Slot { hash: 9, center: here, phylum: exobio::find("Shai-Hulud-Mega"), kind: Use::Nest, floor: 0.0 };
    for s in [&mut host, &mut ana, &mut bia] {
        s.game.exo.worms.push(Worm::new(slot.clone()));
        let home = here + DVec3::X * 6.0;
        s.game.villagers.items.push(Villager { id: 3, clade: Clade::Gnome, home, position: home, heading: 0.0, speed: 0.0, phase: 0.0, fall: 0.0, remote: None });
    }
    ana.game.party.deeds.push((ALL, Deed::Worm { slot: 9, at: here }));
    all("the worm", &mut host, &mut ana, &mut bia, &|h, _, b| {
        [h, b].iter().all(|s| matches!(s.game.exo.worms[0].state, WormState::Rumble { at, .. } if at == here))
    });

    // The host walks the villagers of this place.
    host.game.villagers.items[0].position += DVec3::X * 2.0;
    all("the villager", &mut host, &mut ana, &mut bia, &|h, a, b| {
        h.game.villagers.items[0].remote.is_none() && [a, b].iter().all(|s| s.game.villagers.items[0].remote.is_some_and(|mut t| t.glide(0.12).0.distance(h.game.villagers.items[0].position) < 1.0))
    });

    // A planet the host is not on: what lay there is found, what is added stays.
    ana.net.cast(Lane::Ordered, &Msg::Planet(far), None);
    let uid = ana.game.party.fresh_id();
    let new = Drop { uid, planet: far, id: item, count: 2, wear: 0, at: DVec3::X * planet.radius_m, velocity: DVec3::ZERO, thrown: false, kept: true };
    ana.net.cast(Lane::Ordered, &Msg::Drop(new), None);
    all("far ground", &mut host, &mut ana, &mut bia, &|h, _, _| matches!(&h.net.role, Role::Host(h) if h.drops.values().filter(|d| d.0.planet == far).count() == 2));
    drop((ana, bia));
    let Side { mut game, mut chunks, net } = host;
    net.leave(&mut game, &mut chunks);
    let kept = session_save::read_drops(&dir, far).unwrap();
    assert_eq!(kept.iter().map(|(_, s)| s.count).sum::<u16>(), 9, "{kept:?}");
    let _ = std::fs::remove_dir_all(dir);
}

use crate::universe::planet::Planet;

#[test]
fn an_identity_that_does_not_open_is_never_replaced() {
    let dir = std::env::temp_dir().join(format!("aether-id-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let key = identity(&dir).unwrap();
    assert_eq!(identity(&dir).unwrap(), key);
    std::fs::write(dir.join("identidade.ron"), "broken").unwrap();
    assert!(identity(&dir).is_err());
    assert_eq!(std::fs::read_to_string(dir.join("identidade.ron")).unwrap(), "broken");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn two_players_share_one_saved_world() {
    let dir = std::env::temp_dir().join(format!("aether-net-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let nav = crate::navigation::MothershipNavigationController::new(777);
    let planet = nav.planets()[0].clone();
    let mut game = Game::new(planet.clone(), 777);
    crate::rendering::window::dock_mothership(&mut game);
    game.player_name = "Beto".into();
    game.mode = Mode::Foot;
    game.ship = game.astronaut + DVec3::Y * 9.0;
    let mut chunks = ChunkStreamer::new(777, planet.seed, planet.radius_m, Some(dir.clone()));
    chunks.set_radius(1);
    let home = chunks.grid.chunk(game.astronaut);
    let start = Instant::now();
    while !chunks.chunks.contains_key(&home) {
        assert!(start.elapsed() < Duration::from_secs(60), "spawn chunk");
        chunks.request(game.astronaut);
        let _ = chunks.receive();
        std::thread::sleep(Duration::from_millis(5));
    }
    let cell = |x: u8| (home, [x, 5, 31]);
    assert!(matches!(chunks.edit(home, cell(1).1, Voxel { id: 7, ..Default::default() }), Ok(true)));

    let room = Room::open(&dir).unwrap();
    let link = Link::start(room.secret, room.access(), None, true);
    let net = Session::host_on(link, room, &mut game, &mut chunks, &dir).unwrap();
    let mut host = Side { game, chunks, net };
    let start = Instant::now();
    while !host.net.online {
        assert!(start.elapsed() < Duration::from_secs(20));
        host.beat();
    }
    let key = link::new_key();
    let mut guest = enter(&mut host, key);
    guest.chunks.set_radius(1);
    let g = &mut guest;
    let near = host.game.astronaut;
    g.game.astronaut = near + DVec3::Z * 2.0;
    g.chunks.request(near);
    until("both see each other", &mut host, g, |h, g| {
        h.game.party.peers.iter().any(|p| p.name == "Ana" && p.pose.is_some()) && g.game.party.peers.iter().any(|p| p.name == "Beto" && p.pose.is_some())
    });
    until("what was built before", &mut host, g, |_, g| g.voxel(cell(1)).is_some_and(|v| v.id == 7));

    // Blocks, both ways, and a dispute that ends the same on both sides.
    g.edit(cell(2), 8);
    host.edit(cell(3), 9);
    until("each other's blocks", &mut host, g, |h, g| h.voxel(cell(2)).is_some_and(|v| v.id == 8) && g.voxel(cell(3)).is_some_and(|v| v.id == 9));
    for round in 0..5_u16 {
        host.edit(cell(4), 20 + round);
        g.edit(cell(4), 40 + round);
        host.beat();
        g.beat();
    }
    let calm = |h: &Side, g: &Side| matches!(&g.net.role, Role::Visitor(v) if v.pending.is_empty()) && h.voxel(cell(4)) == g.voxel(cell(4));
    until("one winner", &mut host, g, calm);

    // A chest filled by one is emptied by the other.
    let chest = (planet.seed, home, [6, 5, 31]);
    let mut station = Station::new(CHEST);
    station.slots[0] = Stack { id: 5, count: 12, wear: 0 };
    host.game.stations.map.insert(chest, station);
    until("the chest", &mut host, g, |_, g| g.game.stations.map.get(&chest).is_some_and(|s| s.slots[0].count == 12));
    g.game.stations.map.get_mut(&chest).unwrap().slots[0].count = 2;
    until("the chest again", &mut host, g, |h, _| h.game.stations.map[&chest].slots[0].count == 2);

    // Both step on the same item: one gets it, once.
    let item = crate::tools::MEAT;
    let had = host.carried(item) + g.carried(item);
    host.game.drops.spawn(item, 3, near, DVec3::ZERO);
    until("the item is seen", &mut host, g, |h, g| h.game.drops.items.len() == 1 && g.game.drops.items.len() == 1 && g.game.drops.items[0].uid != 0);
    host.game.drops.grab(0);
    g.game.drops.grab(0);
    until("the item is gone", &mut host, g, |h, g| h.game.drops.items.is_empty() && g.game.drops.items.is_empty() && h.carried(item) + g.carried(item) > had);
    for _ in 0..30 {
        host.beat();
        g.beat();
        std::thread::sleep(Duration::from_millis(3));
    }
    assert_eq!(host.carried(item) + g.carried(item), had + 3);

    // What the guest throws down leaves the saved pack within seconds.
    let profile = dir.join("players").join(format!("{}.ron", hex(&link::public(&key))));
    let stamp = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    std::thread::sleep(HURRY);
    let old = stamp(&profile);
    g.game.drops.spawn(item, 1, near + DVec3::X * 50.0, DVec3::ZERO);
    until("the pack is saved soon", &mut host, g, |_, _| stamp(&profile) != old);
    g.game.drops.items.clear();
    host.game.drops.items.clear();

    // An enemy kept by the host, killed by the guest.
    host.game.enemies.spawn(EnemyKind::Wisp, near + DVec3::Z * 5.0);
    until("the enemy is seen", &mut host, g, |_, g| g.game.enemies.items.iter().any(|e| e.remote.is_some()));
    let uid = g.game.enemies.items[0].uid;
    let xp = g.game.progress.xp;
    g.game.party.deeds.push((HOST, Deed::Hit { mob: proto::MobId::Enemy(uid), damage: 9999.0, push: DVec3::ZERO, stun: 0.0 }));
    until("it dies for both", &mut host, g, |h, g| h.game.enemies.items.is_empty() && g.game.enemies.items.is_empty() && g.game.progress.xp > xp);

    // The hour and the chat.
    let later = g.game.environment.time_s + 5000.0;
    g.beat();
    g.game.environment.time_s = later;
    g.game.party.say.push("oi".into());
    until("the hour", &mut host, g, |h, _| (h.game.environment.time_s - later).abs() < 5.0 && h.game.chat.log.iter().any(|l| l == "Ana: oi"));

    // Leaving saves the pack with the host; coming back finds it.
    g.game.inventory.slots[30] = Stack { id: 159, count: 3, wear: 0 };
    let Side { mut game, mut chunks, net } = guest;
    let bye = std::thread::spawn(move || {
        net.leave(&mut game, &mut chunks);
        assert!(!game.party.on && chunks.outbox.is_none());
    });
    let start = Instant::now();
    while !(bye.is_finished() && host.game.party.peers.is_empty()) {
        assert!(start.elapsed() < Duration::from_secs(20), "goodbye");
        host.beat();
        std::thread::sleep(Duration::from_millis(3));
    }
    bye.join().unwrap();
    let guest = enter(&mut host, key);
    assert_eq!(guest.game.inventory.slots[30].count, 3, "the pack waited here");
    assert_eq!(guest.game.stations.map[&chest].slots[0].count, 2, "the world is the host's");
    drop(guest);

    // Sent away: neither the key nor the old invite opens the door again.
    let (old, gone) = (host.net.view(&host.game).code, host.game.party.peers[0].name.clone());
    assert!(host.net.kick(&mut host.game, &gone).contains("convite mudou"));
    assert_ne!(host.net.view(&host.game).code, old);

    // Leaving orbit and entering the same one again is an arrival too: the
    // items on the ground, read back from the save, are still the same ones.
    let bait = DVec3::Y * (planet.radius_m + 900.0);
    host.game.drops.items.clear();
    if let Role::Host(h) = &mut host.net.role {
        h.drops.clear();
    }
    host.game.drops.spawn(item, 3, bait, DVec3::ZERO);
    host.beat();
    let named = |s: &Side| s.game.drops.items.iter().filter(|d| d.id == item).map(|d| (d.uid, d.count)).collect::<Vec<_>>();
    let before = named(&host);
    assert!(matches!(before[..], [(uid, 3)] if uid != 0), "{before:?}");
    host.net.depart(&host.game, &mut host.chunks);
    host.game.travel_planet(host.game.active_planet).unwrap();
    assert_eq!(host.game.planet.seed, planet.seed);
    host.game.dropped_items.push((bait, Stack { id: item, count: 3, wear: 0 }));
    host.beat();
    assert!(host.game.drops.shared);
    assert_eq!(named(&host).iter().filter(|d| **d == before[0]).count(), 1);
    assert!(host.game.dropped_items.is_empty() && named(&host).len() == 1, "{:?}", named(&host));

    // Closed and opened again in the same sitting: what lies there can still
    // be picked up.
    let Side { mut game, mut chunks, net } = host;
    net.leave(&mut game, &mut chunks);
    let room = Room::open(&dir).unwrap();
    let link = Link::start(room.secret, room.access(), None, true);
    let net = Session::host_on(link, room, &mut game, &mut chunks, &dir).unwrap();
    let mut host = Side { game, chunks, net };
    host.beat();
    let had = host.carried(item);
    let at = host.game.drops.items.iter().position(|d| d.id == item).unwrap();
    host.game.drops.grab(at);
    host.beat();
    assert_eq!(host.carried(item), had + 3, "picked up, not destroyed");

    // The host closes and opens again: the guest's block is on disk.
    let winner = host.voxel(cell(4)).unwrap();
    let Side { mut game, mut chunks, net } = host;
    net.leave(&mut game, &mut chunks);
    let stored = DeltaStore::new(dir.clone(), 777).load(planet.seed, home).unwrap();
    let at = |x: u16| x + 5 * 32 + 31 * 32 * 32;
    assert_eq!((stored[&at(2)].id, stored[&at(4)]), (8, winner));
    let _ = std::fs::remove_dir_all(dir);
}

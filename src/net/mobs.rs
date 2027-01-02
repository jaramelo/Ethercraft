//! Creatures seen by everyone: one machine runs each, the others follow.
use super::{
    proto::{Deed, Harm, Mob, MobId, PlayerId, ALL},
    track::Track,
};
use crate::{
    game::Game,
    simulation::{
        biosphere::{Animal, Motion, Spawn},
        exobio::{Creature, State},
        titans::WormState,
    },
};
use glam::DVec3;

/// A keeper that says nothing for this long lost the creature.
const SILENT_S: f64 = 2.5;

fn state(code: u8) -> State {
    match code {
        1 => State::Alert,
        2 => State::Strike,
        3 => State::Recharge,
        _ => State::Idle,
    }
}
fn animal(a: &Animal) -> Mob {
    let m = &a.motion;
    Mob::Animal {
        id: a.spawn.id,
        biome: a.spawn.species.biome_id,
        species: a.spawn.species.id,
        home: a.spawn.home,
        at: a.position,
        heading: a.heading,
        hurt: m.hurt as f32,
        dying: m.dying as f32,
        strike: m.strike as f32,
        resting: m.resting,
        mind: m.mind.code(),
    }
}
fn creature(c: &Creature) -> Mob {
    let state = match c.state {
        State::Idle => 0,
        State::Alert => 1,
        State::Strike => 2,
        State::Recharge => 3,
    };
    Mob::Creature { key: c.key, id: c.id, at: c.position, heading: c.heading, size: c.size, health: c.health, state, clock: c.clock, flash: c.flash as f32, aim: c.aim(), tilt: c.tilt }
}
fn enemy(e: &crate::simulation::enemies::Enemy) -> Mob {
    Mob::Enemy { uid: e.uid, kind: e.kind, at: e.position, health: e.health, windup: e.windup as f32, flash: e.flash as f32, phase: e.phase, trial: e.trial }
}

/// Everything this machine runs that somebody else can see.
pub fn pack(game: &Game) -> Vec<Mob> {
    let seen = |at: DVec3| game.party.watched(game.planet.seed, at);
    let wild = game.biosphere.animals.iter().filter(|a| a.active && a.motion.remote.is_none() && a.motion.meat <= 0.0 && seen(a.position));
    let herd = game.livestock.iter().filter(|t| t.planet == game.planet.seed && t.animal.motion.remote.is_none() && seen(t.animal.position));
    game.enemies
        .items
        .iter()
        .filter(|e| e.remote.is_none() && seen(e.position))
        .map(enemy)
        .chain(wild.map(animal))
        .chain(herd.map(|t| animal(&t.animal)))
        .chain(game.exo.creatures.iter().filter(|c| c.remote.is_none() && seen(c.position)).map(creature))
        .chain(game.villagers.items.iter().filter(|v| game.party.keeper(v.home) == game.party.me && seen(v.position)).map(|v| Mob::Villager { id: v.id, at: v.position, heading: v.heading }))
        .take(1000)
        .collect()
}

fn follow(track: &mut Option<Track>, by: PlayerId, now: (DVec3, f64), at: DVec3, heading: f64) {
    match track {
        Some(t) => t.report(by, now, at, heading),
        None => {
            let mut t = Track::new(by, now.0, now.1);
            t.report(by, now, at, heading);
            *track = Some(t);
        }
    }
}

/// A list from another player: `by` runs these, all of them and only them.
pub fn absorb(game: &mut Game, by: PlayerId, list: &[Mob]) {
    for mob in list {
        // Both think it is theirs: each keeps its own until one walks away.
        let mine = |game: &Game, at: DVec3| game.party.keeper(at) == game.party.me;
        match mob {
            Mob::Enemy { uid, at, health, windup, flash, phase, .. } => {
                let i = game.enemies.items.iter().position(|e| e.uid == *uid);
                if i.is_some_and(|i| game.enemies.items[i].remote.is_none() && mine(game, *at)) {
                    continue;
                }
                let i = i.unwrap_or_else(|| place(game, mob).unwrap_or(0));
                let e = &mut game.enemies.items[i];
                follow(&mut e.remote, by, (e.position, 0.0), *at, 0.0);
                e.health = *health;
                e.windup = f64::from(*windup);
                e.flash = e.flash.max(f64::from(*flash));
                e.phase = *phase;
            }
            Mob::Animal { id, at, heading, hurt, dying, strike, resting, mind, .. } => {
                let known = |a: &Animal| a.spawn.id == *id;
                let planet = game.planet.seed;
                let here = game.livestock.iter().any(|t| t.planet == planet && known(&t.animal)) || game.biosphere.animals.iter().any(known);
                if !here && place(game, mob).is_none() {
                    continue;
                }
                let my_ground = mine(game, *at);
                let tame = game.livestock.iter_mut().filter(|t| t.planet == planet).map(|t| &mut t.animal);
                let Some(a) = tame.chain(&mut game.biosphere.animals).find(|a| a.spawn.id == *id) else { continue };
                if a.motion.remote.is_none() && my_ground {
                    continue;
                }
                follow(&mut a.motion.remote, by, (a.position, a.heading), *at, *heading);
                a.motion.hurt = a.motion.hurt.max(f64::from(*hurt));
                a.motion.dying = a.motion.dying.max(f64::from(*dying));
                a.motion.strike = f64::from(*strike);
                a.motion.resting = *resting;
                let (species, at) = (a.spawn.species.id, a.position);
                if let Some(sign) = a.motion.mind.watch(*mind).filter(|_| game.biosphere.signs.len() < 32) {
                    game.biosphere.signs.push((species, at, sign));
                }
            }
            Mob::Villager { id, at, heading } => {
                // Each machine knows its villages; one of them walks the people.
                let Some(i) = game.villagers.items.iter().position(|v| v.id == *id) else { continue };
                if !mine(game, game.villagers.items[i].home) {
                    let v = &mut game.villagers.items[i];
                    follow(&mut v.remote, by, (v.position, v.heading), *at, *heading);
                }
            }
            Mob::Creature { key, at, heading, health, state: s, clock, flash, aim, tilt, .. } => {
                if game.exo.dead.contains(key) {
                    continue;
                }
                let i = game.exo.creatures.iter().position(|c| c.key == *key);
                if i.is_some_and(|i| game.exo.creatures[i].remote.is_none() && mine(game, *at)) {
                    continue;
                }
                let i = i.unwrap_or_else(|| place(game, mob).unwrap_or(0));
                let c = &mut game.exo.creatures[i];
                follow(&mut c.remote, by, (c.position, 0.0), *at, 0.0);
                c.watch(*heading, *health, state(*s), *clock, *aim, *tilt);
                c.flash = c.flash.max(f64::from(*flash));
            }
        }
    }
    let told = |id: MobId| list.iter().any(|m| m.id() == id);
    let lost = |t: &Option<Track>, id: MobId| t.is_some_and(|t| t.owner == by && (t.known || t.silence > 1.0)) && !told(id);
    game.enemies.items.retain(|e| !lost(&e.remote, MobId::Enemy(e.uid)));
    game.exo.creatures.retain(|c| !lost(&c.remote, MobId::Creature(c.key)));
    game.biosphere.animals.retain(|a| a.motion.dead() || !lost(&a.motion.remote, MobId::Animal(a.spawn.id)));
}

/// Adds a creature this machine did not know; its index in its list.
fn place(game: &mut Game, mob: &Mob) -> Option<usize> {
    match mob {
        Mob::Enemy { uid, kind, at, health, phase, trial, .. } => {
            game.enemies.spawn(*kind, *at);
            let e = game.enemies.items.last_mut()?;
            (e.uid, e.health, e.phase, e.trial) = (*uid, *health, *phase, *trial);
            Some(game.enemies.items.len() - 1)
        }
        Mob::Animal { id, biome, species, home, at, heading, .. } => {
            let home_biome = crate::universe::biome::Biome::from_surface_id(*biome)?;
            // Swimmers and flyers appear by themselves when this player's own
            // machine looks at their site.
            let found = crate::universe::demiurge::niche_of(game.planet.seed, *species).into_iter().chain(0..crate::universe::wildlife::land_niches(game.planet.seed)).map(|n| crate::universe::species::fauna(game.planet.seed, home_biome, n)).find(|s| s.id == *species)?;
            let spawn = Spawn { id: *id, home: *home, species: found, phase: *heading, water: None }.dressed();
            game.biosphere.animals.push(Animal { position: *at, heading: *heading, active: true, motion: Motion::default(), spawn });
            Some(game.biosphere.animals.len() - 1)
        }
        Mob::Creature { key, id, at, size, health, .. } => {
            let mut c = Creature::seen(*id, *key, *at);
            (c.size, c.health) = (*size, *health);
            game.exo.creatures.push(c);
            Some(game.exo.creatures.len() - 1)
        }
        Mob::Villager { .. } => None,
    }
}

/// Names the new ones, hands over those whose nearest player is kept by
/// somebody else, and takes in the abandoned.
pub fn tend(game: &mut Game) {
    for i in 0..game.enemies.items.len() {
        if game.enemies.items[i].uid == 0 {
            game.enemies.items[i].uid = game.party.fresh_id();
        }
    }
    let planet = game.planet.seed;
    let mut deeds = Vec::new();
    let party = &game.party;
    let mut given = |track: &mut Option<Track>, at: DVec3, heading: f64, mob: &dyn Fn() -> Mob| match track {
        None => {
            if let Some(to) = party.heir(at) {
                deeds.push((to, Deed::Adopt(mob())));
                *track = Some(Track::new(to, at, heading));
            }
        }
        Some(t) if t.silence > SILENT_S && party.keeper(at) == party.me => *track = None,
        _ => {}
    };
    for e in &mut game.enemies.items {
        let copy = e.clone();
        given(&mut e.remote, copy.position, 0.0, &|| enemy(&copy));
    }
    for c in &mut game.exo.creatures {
        let mut track = c.remote;
        given(&mut track, c.position, 0.0, &|| creature(c));
        c.remote = track;
    }
    let herd = game.livestock.iter_mut().filter(|t| t.planet == planet).map(|t| &mut t.animal);
    for a in game.biosphere.animals.iter_mut().filter(|a| a.active && !a.motion.dead()).chain(herd) {
        let mut track = a.motion.remote;
        given(&mut track, a.position, a.heading, &|| animal(a));
        a.motion.remote = track;
    }
    game.party.deeds.append(&mut deeds);
    let quiet = |t: &Option<Track>| t.is_some_and(|t| t.silence > 3.0 * SILENT_S);
    game.enemies.items.retain(|e| !quiet(&e.remote));
    game.exo.creatures.retain(|c| !quiet(&c.remote));
    game.biosphere.animals.retain(|a| !quiet(&a.motion.remote));
}

/// Gathers what this machine's creatures did to the other players.
pub fn collect_harm(game: &mut Game) {
    let me = game.party.me;
    for (id, mut harm) in game.enemies.harm.drain(..).chain(game.exo.harm.drain(..)).chain(game.biosphere.harm.drain(..)) {
        if let Some((_, keeper)) = &mut harm.attacker {
            *keeper = me;
        }
        game.party.hurt(id, harm);
    }
    for (keeper, key) in std::mem::take(&mut game.exo.burst) {
        game.party.deeds.push((keeper, Deed::Gone(MobId::Creature(key))));
    }
}

/// Something another player did to this one or to a creature kept here.
pub fn suffer(game: &mut Game, by: PlayerId, deed: Deed) {
    match deed {
        Deed::Harm(harm) => game.party.wound.add(&sane(harm)),
        Deed::Reward { xp, flags } => {
            game.progress.xp += xp;
            game.progress.flags |= flags;
        }
        Deed::Adopt(mob) => {
            let id = mob.id();
            let known = match id {
                MobId::Enemy(uid) => game.enemies.items.iter_mut().find(|e| e.uid == uid).map(|e| &mut e.remote),
                MobId::Creature(key) if game.exo.dead.contains(&key) => return,
                MobId::Creature(key) => game.exo.creatures.iter_mut().find(|c| c.key == key).map(|c| &mut c.remote),
                MobId::Villager(_) => return,
                MobId::Animal(id) => {
                    let herd = game.livestock.iter_mut().map(|t| &mut t.animal);
                    herd.chain(&mut game.biosphere.animals).find(|a| a.spawn.id == id).map(|a| &mut a.motion.remote)
                }
            };
            match known {
                Some(track) => *track = None,
                None => drop(place(game, &mob)),
            }
        }
        Deed::Worm { slot, at } => {
            if let Some(w) = game.exo.worms.iter_mut().find(|w| w.slot.hash == slot && w.state == WormState::Quiet) {
                w.call(at);
            }
        }
        Deed::Mark(note) => {
            let who = game.party.name(by).to_owned();
            game.receive_mark(&who, &note);
        }
        Deed::Gone(id) => match id {
            MobId::Villager(_) => {}
            MobId::Enemy(uid) => {
                // Just struck: it died rather than walked away.
                let dead = game.enemies.items.iter().find(|e| e.uid == uid && e.flash > 0.0).cloned();
                if let Some(e) = dead {
                    game.hands.fell(e, game.astronaut);
                }
                game.enemies.items.retain(|e| e.uid != uid);
            }
            MobId::Animal(id) => game.biosphere.animals.retain(|a| a.spawn.id != id),
            MobId::Creature(key) => {
                game.exo.dead.insert(key);
                game.exo.creatures.retain(|c| c.key != key);
            }
        },
        Deed::Hit { mob, damage, push, stun } => {
            let (xp, flags) = strike(game, mob, damage, push, stun);
            if xp > 0 {
                game.party.deeds.push((by, Deed::Reward { xp, flags }));
            }
        }
    }
}

fn sane(mut h: Harm) -> Harm {
    h.push = h.push.clamp_length_max(20.0);
    h
}

fn strike(game: &mut Game, mob: MobId, damage: f64, push: DVec3, stun: f64) -> (u32, u32) {
    match mob {
        MobId::Villager(_) => (0, 0),
        MobId::Enemy(uid) => {
            let Some(i) = game.enemies.items.iter().position(|e| e.uid == uid && e.remote.is_none()) else { return (0, 0) };
            let e = &mut game.enemies.items[i];
            e.health -= damage;
            e.flash = 0.18;
            e.knock = push;
            (e.chase, e.disengage) = (0.0, 0.0);
            if stun > 0.0 {
                (e.windup, e.dash_left) = (0.0, 0.0);
                e.cooldown = e.cooldown.max(stun);
            }
            if e.health > 0.0 {
                return (0, 0);
            }
            game.fell_enemy(i)
        }
        MobId::Animal(id) => match game.biosphere.animals.iter().position(|a| a.spawn.id == id && a.motion.remote.is_none() && !a.motion.dead()) {
            Some(i) if game.animal_spared(i) => (0, 0),
            Some(i) => (game.wound_animal(i, damage, push), 0),
            None => (0, 0),
        },
        MobId::Creature(key) => {
            let i = game.exo.creatures.iter().position(|c| c.key == key && c.remote.is_none()).filter(|i| !game.creature_spared(*i));
            i.and_then(|i| game.exo.hurt(i, damage, push)).map_or((0, 0), |dead| (game.fell_creature(&dead), 0))
        }
    }
}

/// Tells everyone about creatures that died for good since the last call.
pub fn obituaries(game: &mut Game, told: &mut std::collections::HashSet<u64>) {
    for key in game.exo.dead.difference(told) {
        game.party.deeds.push((ALL, Deed::Gone(MobId::Creature(*key))));
    }
    told.clone_from(&game.exo.dead);
}

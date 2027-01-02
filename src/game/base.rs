//! Colony bases: placed devices of the Compendium that stand near each other
//! share power and one stock, make things, defend the place and keep working
//! while the owner is away.
use super::gear::Gear;
use super::*;
use crate::{
    compendium::{self as comp, Pack, Shot, Stats, Sun, Work},
    core::seed::mix64,
    inventory::Stack,
    stations::StationKey,
    voxel::interaction::Cell,
};
use std::collections::BTreeMap;

/// Devices this close belong to the same base.
pub const LINK_M: f64 = 48.0;
const ROOM: u32 = 300;
const ROOM_PER_BOX: u32 = 400;
/// Absence is worked out in minutes, and only so far back.
const AWAY_STEP_S: f64 = 60.0;
const AWAY_MAX_S: f64 = 21_600.0;
/// Units of each item the automatic shipment to the ship never touches.
const KEEP: u32 = 64;
const MAX_LOG: usize = 12;
const WATER_CHECK_ROUNDS: u64 = 10;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Device {
    pub key: StationKey,
    pub id: u16,
    /// Seconds into the current batch, or left until a trap is set again.
    #[serde(default)]
    pub clock: f64,
    /// Seconds of fuel left burning.
    #[serde(default)]
    pub fuel: f64,
    #[serde(default)]
    pub off: bool,
    /// Gets its energy before the others.
    #[serde(default)]
    pub first: bool,
    /// 0 makes whatever it can; n makes only its n-th recipe.
    #[serde(default)]
    pub pick: u8,
    /// Share of the place's water, heat or sea it can use (see `Site`).
    #[serde(default)]
    pub site: Site,
}

/// What the ground around a device offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Site {
    pub known: bool,
    pub sea: bool,
    pub water: bool,
    pub heat: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Contract {
    pub item: u16,
    pub need: u32,
    pub given: u32,
    pub xp: u32,
    pub reward: u16,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Base {
    pub planet: u64,
    pub devices: Vec<Device>,
    pub stock: BTreeMap<u16, u32>,
    /// kJ in the batteries.
    pub charge: f64,
    pub log: Vec<String>,
    pub contract: Option<Contract>,
    /// Contracts finished, which also picks the next one.
    pub served: u32,
    /// World clock of the last round.
    pub seen: f64,
}

/// Weather and ground for one round.
struct Around {
    sun: f64,
    wind: f64,
    /// What a drill brings up here.
    ores: Vec<u16>,
    salt: u64,
    /// Samples the owner studied: work with them goes faster.
    known: Vec<u16>,
}

/// How much faster a batch goes when all it takes was studied.
const KNOWN_PACE: f64 = 0.4;

/// What the last round measured, for the panel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Power {
    pub made: f64,
    pub used: f64,
    /// Share of the demand that was met.
    pub met: f64,
    pub bank: f64,
}

#[derive(Default)]
struct Round {
    made: BTreeMap<u16, u32>,
    /// Shipped to the mothership depot.
    sent: BTreeMap<u16, u32>,
    power: Power,
}

/// Runtime of every base, never saved.
#[derive(Default)]
pub struct Network {
    clock: f64,
    rounds: u64,
    power: Vec<Power>,
    warned: f64,
    /// Ores under the drill of a planet, drawn once.
    ores: Option<(u64, Vec<u16>)>,
    pub(super) anchored: bool,
}

fn works(id: u16) -> impl Iterator<Item = &'static Work> {
    comp::get(id).into_iter().flat_map(|i| i.works())
}

pub fn recipes_of(id: u16) -> Vec<(&'static Pack, &'static Pack, f64)> {
    works(id).filter_map(|w| if let Work::Make(a, b, s) = w { Some((a, b, *s)) } else { None }).collect()
}

/// Plain walls and lamps stand on their own.
fn joins(id: u16) -> bool {
    works(id).any(|w| !matches!(w, Work::Wall(_) | Work::Light))
}

fn load_of(id: u16) -> f64 {
    works(id).filter_map(|w| if let Work::Load(n) = w { Some(*n) } else { None }).sum()
}

impl Device {
    fn center(&self, grid: crate::voxel::cubesphere::Grid) -> DVec3 {
        Cell { chunk: self.key.1, xyz: self.key.2 }.center(grid)
    }
}

impl Base {
    pub(super) fn sanitize(&mut self) {
        self.devices.retain(|d| comp::is_device(d.id) && d.clock.is_finite() && d.fuel.is_finite());
        self.stock.retain(|id, n| *n > 0 && crate::items::definition(*id).is_some());
        if !self.charge.is_finite() || !self.seen.is_finite() {
            (self.charge, self.seen) = (0.0, 0.0);
        }
        if self.contract.as_ref().is_some_and(|c| crate::items::definition(c.item).is_none() || crate::items::definition(c.reward).is_none()) {
            self.contract = None;
        }
    }

    pub fn has(&self, test: impl Fn(&Work) -> bool) -> bool {
        self.devices.iter().any(|d| !d.off && works(d.id).any(&test))
    }

    pub fn terminal(&self, kind: &str) -> bool {
        self.has(|w| matches!(w, Work::Terminal(k) if *k == kind))
    }

    fn sum(&self, value: impl Fn(&Work) -> f64) -> f64 {
        self.devices.iter().filter(|d| !d.off).flat_map(|d| works(d.id)).map(value).sum()
    }

    pub fn room(&self) -> u32 {
        ROOM + ROOM_PER_BOX * self.sum(|w| f64::from(u8::from(*w == Work::Store))) as u32
    }

    pub fn free(&self) -> u32 {
        self.room().saturating_sub(self.stock.values().sum())
    }

    /// Puts in as much as fits and says how much that was.
    pub fn put(&mut self, id: u16, n: u32) -> u32 {
        let n = n.min(self.free());
        if n > 0 {
            *self.stock.entry(id).or_insert(0) += n;
        }
        n
    }

    fn holds(&self, pack: &[(u16, u32)]) -> bool {
        pack.iter().all(|(id, n)| self.stock.get(id).is_some_and(|have| have >= n))
    }

    pub fn take(&mut self, id: u16, n: u32) -> u32 {
        let Some(have) = self.stock.get_mut(&id) else { return 0 };
        let n = n.min(*have);
        *have -= n;
        if *have == 0 {
            self.stock.remove(&id);
        }
        n
    }

    fn note(&mut self, line: String) {
        self.log.push(line);
        if self.log.len() > MAX_LOG {
            self.log.remove(0);
        }
    }

    /// The recipe a machine would run now.
    fn recipe(&self, d: &Device) -> Option<(&'static Pack, &'static Pack, f64)> {
        let all = recipes_of(d.id);
        match usize::from(d.pick) {
            0 => all.into_iter().find(|r| self.holds(r.0)),
            n => all.into_iter().nth(n - 1).filter(|r| self.holds(r.0)),
        }
    }

    fn busy(&self, d: &Device) -> bool {
        !d.off && works(d.id).any(|w| match w {
            Work::Make(..) => self.free() > 0 && self.recipe(d).is_some(),
            Work::Sea(..) => d.site.sea && self.free() > 0,
            Work::Drill(..) => self.free() > 0,
            Work::Load(_) | Work::Light | Work::Wall(_) | Work::Store => false,
            _ => true,
        })
    }

    /// One line on what a device is doing.
    pub fn status(&self, d: &Device, power: &Power) -> String {
        if d.off {
            return "desligado".into();
        }
        for w in works(d.id) {
            match w {
                Work::Fuel(_, id, _) if d.fuel <= 0.0 => return if self.stock.contains_key(id) { "pronto".into() } else { format!("sem {}", comp::item_name(*id)) },
                Work::Sea(..) if !d.site.sea => return "longe do mar".into(),
                Work::Power(_, Sun::Sea) if !d.site.sea => return "longe do mar".into(),
                Work::Power(_, Sun::River) if !d.site.water => return "sem água perto".into(),
                Work::Power(_, Sun::Hot) if !d.site.heat => return "sem calor perto".into(),
                _ => {}
            }
        }
        if let Some(seconds) = self.batch_seconds(d) {
            if self.free() == 0 {
                return "estoque cheio".into();
            }
            if load_of(d.id) > 0.0 && power.met <= 0.01 {
                return "sem energia".into();
            }
            return format!("{:.0}%", (d.clock / seconds * 100.0).clamp(0.0, 99.0));
        }
        let recipes = recipes_of(d.id);
        if let Some((from, ..)) = recipes.get(usize::from(d.pick).saturating_sub(1)) {
            let missing = from.iter().find(|(id, n)| self.stock.get(id).is_none_or(|have| have < n));
            return missing.map_or("parado".into(), |(id, n)| format!("falta {n} {}", comp::item_name(*id)));
        }
        if load_of(d.id) > 0.0 && power.met <= 0.01 { "sem energia".into() } else { "ativo".into() }
    }

    fn batch_seconds(&self, d: &Device) -> Option<f64> {
        works(d.id)
            .find_map(|w| match w {
                Work::Drill(_, s) => Some(*s),
                Work::Sea(_, s) if d.site.sea => Some(*s),
                _ => None,
            })
            .or_else(|| self.recipe(d).map(|r| r.2))
    }

    /// Runs the whole base for `dt` seconds: power first, then the machines.
    fn step(&mut self, dt: f64, around: &Around) -> Round {
        let mut round = Round::default();
        let mut devices = std::mem::take(&mut self.devices);
        self.devices.clone_from(&devices);
        // Demand.
        let saving = if self.terminal("power") { 0.9 } else { 1.0 };
        let used: f64 = devices.iter().filter(|d| self.busy(d)).map(|d| load_of(d.id)).sum::<f64>() * saving;
        let bank = self.sum(|w| if let Work::Bank(n) = w { *n } else { 0.0 });
        // Supply; fuel burns only when somebody needs it.
        let mut made = 0.0;
        let wanted = used > 0.0 || self.charge < bank;
        for d in devices.iter_mut().filter(|d| !d.off) {
            for w in works(d.id) {
                match w {
                    Work::Power(n, sun) => {
                        made += n * match sun {
                            Sun::Sun => around.sun,
                            Sun::Wind => around.wind,
                            Sun::Sea => f64::from(u8::from(d.site.sea)),
                            Sun::River => f64::from(u8::from(d.site.water)),
                            Sun::Hot => f64::from(u8::from(d.site.heat)),
                            Sun::Any => 1.0,
                        }
                    }
                    Work::Fuel(n, id, seconds) if wanted => {
                        while d.fuel < dt && self.take(*id, 1) == 1 {
                            d.fuel += seconds;
                        }
                        made += n * (d.fuel / dt).min(1.0);
                        d.fuel = (d.fuel - dt).max(0.0);
                    }
                    _ => {}
                }
            }
        }
        made *= 1.0 + self.sum(|w| if let Work::Boost(n) = w { *n } else { 0.0 }).min(0.6);
        let have = made * dt + self.charge;
        let met = if used > 0.0 { (have / (used * dt)).min(1.0) } else if have > 0.0 { 1.0 } else { 0.0 };
        self.charge = (have - used * dt * met).clamp(0.0, bank);
        round.power = Power { made, used, met, bank };
        // What is there goes to the chosen ones first.
        let chosen: f64 = devices.iter().filter(|d| d.first && self.busy(d)).map(|d| load_of(d.id)).sum::<f64>() * saving;
        let share = if used > 0.0 { used * met } else { 0.0 };
        let met_first = if chosen > 0.0 { (share / chosen).min(1.0) } else { met };
        let met_rest = if used - chosen > 1e-9 { ((share - chosen * met_first) / (used - chosen)).clamp(0.0, 1.0) } else { met };
        // Machines.
        let haul = (self.sum(|w| if let Work::Haul(n) = w { *n } else { 0.0 }) / 100.0).min(1.0) + if self.terminal("fab") { 0.25 } else { 0.0 };
        let anchored = self.has(|w| matches!(w, Work::Anchor(_)));
        for (i, d) in devices.iter_mut().enumerate().filter(|(_, d)| !d.off) {
            let speed = if load_of(d.id) > 0.0 { if d.first { met_first } else { met_rest } } else { 1.0 } * (1.0 + haul);
            let mut left = dt * speed;
            for w in works(d.id) {
                match w {
                    Work::Drill(n, seconds) => {
                        d.clock += left * if anchored { 1.5 } else { 1.0 };
                        while d.clock >= *seconds && self.free() > 0 && !around.ores.is_empty() {
                            d.clock -= seconds;
                            for k in 0..*n {
                                let roll = mix64(around.salt ^ (i as u64) << 32 ^ u64::from(k) << 8 ^ d.clock.to_bits());
                                let ore = around.ores[(roll % around.ores.len() as u64) as usize];
                                *round.made.entry(ore).or_insert(0) += self.put(ore, 1);
                            }
                        }
                        d.clock = d.clock.min(*seconds);
                    }
                    Work::Sea(pack, seconds) if d.site.sea => {
                        d.clock += left;
                        while d.clock >= *seconds && self.free() > 0 {
                            d.clock -= seconds;
                            for (id, n) in pack {
                                *round.made.entry(*id).or_insert(0) += self.put(*id, *n);
                            }
                        }
                        d.clock = d.clock.min(*seconds);
                    }
                    _ => {}
                }
            }
            // A batch takes its materials when it is done, so stopping or
            // breaking the machine never loses them.
            while left > 0.0 {
                let Some((from, to, seconds)) = self.recipe(d) else {
                    if !recipes_of(d.id).is_empty() {
                        d.clock = 0.0;
                    }
                    break;
                };
                let known = from.iter().filter(|p| around.known.contains(&p.0)).count() as f64 / from.len().max(1) as f64;
                let seconds = seconds / (1.0 + KNOWN_PACE * known);
                let need = (seconds - d.clock).max(0.0);
                if left < need {
                    d.clock += left;
                    break;
                }
                let freed: u32 = from.iter().map(|p| p.1).sum();
                if self.free() + freed < to.iter().map(|p| p.1).sum() {
                    d.clock = seconds;
                    break;
                }
                left -= need;
                d.clock = 0.0;
                for (id, n) in from {
                    self.take(*id, *n);
                }
                for (id, n) in to {
                    *round.made.entry(*id).or_insert(0) += self.put(*id, *n);
                }
            }
        }
        // The surplus goes up to the ship.
        let mut lift = self.sum(|w| if let Work::Depot(n) = w { *n } else { 0.0 }) * dt / 60.0 * met;
        if lift > 0.0 {
            let whole = lift.fract();
            lift = lift.floor() + f64::from(u8::from((mix64(around.salt ^ 0xDE) % 1000) as f64 / 1000.0 < whole));
            for id in self.stock.keys().copied().collect::<Vec<_>>() {
                let spare = self.stock[&id].saturating_sub(KEEP).min(lift as u32);
                if spare > 0 {
                    lift -= f64::from(self.take(id, spare));
                    *round.sent.entry(id).or_insert(0) += spare;
                }
            }
        }
        self.devices = devices;
        round
    }

    /// The next request: something its machines make, or a sample of nature.
    fn next_contract(&self) -> Contract {
        let roll = mix64(self.planet ^ u64::from(self.served).wrapping_mul(0x9E37_79B9));
        let mut wanted: Vec<u16> = self.devices.iter().flat_map(|d| recipes_of(d.id)).flat_map(|r| r.1.iter().map(|p| p.0)).collect();
        let raw = wanted.is_empty();
        if raw {
            wanted = ["sed", "ign", "soil", "vein"].iter().flat_map(|g| comp::natural(g)).map(|n| n.0).collect();
        }
        wanted.sort_unstable();
        wanted.dedup();
        let prizes = prizes();
        Contract {
            item: wanted[(roll % wanted.len() as u64) as usize],
            need: if raw { 3 + (roll >> 20) as u32 % 4 } else { 12 + (roll >> 20) as u32 % 13 },
            given: 0,
            xp: 60 + 10 * self.served.min(24),
            reward: prizes[((roll >> 32) % prizes.len() as u64) as usize],
        }
    }

    /// Today's exchanges: `(give, count, get)`.
    pub fn offers(&self, day: u64) -> Vec<(u16, u32, u16)> {
        const COMMON: [u16; 6] = [530, 531, 532, 534, 540, 541];
        let prizes = prizes();
        (0..3)
            .map(|i| {
                let roll = mix64(self.planet ^ day << 8 ^ i);
                (COMMON[(roll % 6) as usize], 24 + (roll >> 8) as u32 % 17, prizes[((roll >> 24) % prizes.len() as u64) as usize])
            })
            .collect()
    }
}

/// The rarest third of what nature gives.
fn prizes() -> Vec<u16> {
    let mut all: Vec<(u32, u16)> = comp::ids().filter_map(|id| if let comp::Source::Nature(_, odds) = comp::get(id)?.source { Some((odds, id)) } else { None }).collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    all.truncate((all.len() / 3).max(1));
    all.into_iter().map(|a| a.1).collect()
}

fn pack_line(pack: &BTreeMap<u16, u32>) -> String {
    let mut all: Vec<(u16, u32)> = pack.iter().filter(|p| *p.1 > 0).map(|(id, n)| (*id, *n)).collect();
    all.sort_by_key(|p| std::cmp::Reverse(p.1));
    let more = all.len().saturating_sub(4);
    all.truncate(4);
    let text = comp::pack_text(&all);
    if more > 0 { format!("{text} e mais {more} tipos") } else { text }
}

impl Game {
    fn grid(&self) -> crate::voxel::cubesphere::Grid {
        crate::voxel::cubesphere::Grid::new(self.planet.radius_m)
    }

    /// A placed device joins the base it stands by; several bases it bridges
    /// become one.
    pub(super) fn set_device(&mut self, cell: Cell, id: u16) {
        if !joins(id) {
            return;
        }
        let (key, grid, planet, now) = (self.station_key(cell), self.grid(), self.planet.seed, self.world_clock());
        let at = cell.center(grid);
        let gear: &mut Gear = &mut self.progress.gear;
        let near = |b: &Base| b.planet == planet && b.devices.iter().any(|d| d.center(grid).distance(at) < LINK_M);
        let mut joined: Option<Base> = None;
        let mut i = 0;
        let mut place = gear.bases.len();
        while i < gear.bases.len() {
            if !near(&gear.bases[i]) {
                i += 1;
                continue;
            }
            let other = gear.bases.remove(i);
            place = place.min(i);
            match &mut joined {
                None => joined = Some(other),
                Some(base) => {
                    base.devices.extend(other.devices);
                    other.stock.into_iter().for_each(|(id, n)| *base.stock.entry(id).or_insert(0) += n);
                    base.charge += other.charge;
                }
            }
        }
        let new = joined.is_none();
        let mut base = joined.unwrap_or_else(|| Base { planet, seen: now, ..Default::default() });
        base.devices.retain(|d| d.key != key);
        base.devices.push(Device { key, id, clock: 0.0, fuel: 0.0, off: false, first: false, pick: 0, site: Site::default() });
        let place = place.min(gear.bases.len());
        gear.bases.insert(place, base);
        self.kit.base.power.clear();
        if new {
            self.chat.print("Base fundada. Aparelhos a até 48 m dividem energia e estoque (aba Base).".to_owned());
        }
    }

    pub(super) fn base_spots(&self) -> Vec<(String, DVec3)> {
        let grid = self.grid();
        let here = self.progress.gear.bases.iter().filter(|b| b.planet == self.planet.seed);
        here.enumerate().filter_map(|(i, b)| b.devices.first().map(|d| (format!("Base {}", i + 1), d.center(grid)))).collect()
    }

    /// Lit beacons of this planet, for the compass.
    pub fn beacons(&self) -> impl Iterator<Item = DVec3> + '_ {
        let grid = self.grid();
        let here = self.progress.gear.bases.iter().filter(|b| b.planet == self.planet.seed);
        here.flat_map(|b| &b.devices).filter(|d| !d.off && works(d.id).any(|w| *w == Work::Beacon)).map(move |d| d.center(grid))
    }

    /// The base the panel shows: the one around the astronaut, else one of
    /// this planet with a terminal that reaches anywhere.
    pub fn base_here(&self) -> Option<usize> {
        let (grid, me) = (self.grid(), self.astronaut);
        let here = || self.progress.gear.bases.iter().enumerate().filter(|(_, b)| b.planet == self.planet.seed);
        let near = |b: &Base| b.devices.iter().map(|d| d.center(grid).distance(me)).fold(f64::MAX, f64::min);
        here()
            .map(|(i, b)| (near(b), i))
            .filter(|n| self.mode == Mode::Foot && n.0 < LINK_M)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|n| n.1)
            .or_else(|| here().find(|(_, b)| b.terminal("stock") || b.terminal("colony")).map(|b| b.0))
    }

    /// Can items be moved in and out of it from here?
    pub fn base_reach(&self, i: usize) -> bool {
        let (grid, me) = (self.grid(), self.astronaut);
        let Some(b) = self.progress.gear.bases.get(i).filter(|b| b.planet == self.planet.seed) else { return false };
        b.terminal("stock") || self.mode == Mode::Foot && b.devices.iter().any(|d| d.center(grid).distance(me) < LINK_M)
    }

    pub fn base_power(&self, i: usize) -> Power {
        self.kit.base.power.get(i).copied().unwrap_or_default()
    }

    /// Right click on a placed device.
    pub fn open_device(&mut self, cell: Cell, block: crate::voxel::block::Voxel) -> bool {
        if !joins(block.id) {
            return false;
        }
        let key = self.station_key(cell);
        self.open_base = true;
        if !self.progress.gear.bases.iter().any(|b| b.devices.iter().any(|d| d.key == key)) {
            // Set by somebody else, or by a building tool: it is run from here now.
            self.set_device(cell, block.id);
        }
        self.sounds.push(crate::audio::Sfx::ChestOpen);
        self.inventory_open = true;
        true
    }

    // ---- panel actions ----------------------------------------------------

    /// Moves a backpack slot into the stock.
    pub fn base_store(&mut self, i: usize, slot: usize) -> u32 {
        if !self.base_reach(i) || self.inventory.creative {
            return 0;
        }
        let s = self.inventory.slots[slot];
        if !crate::depot::Depot::accepts(s) {
            return 0;
        }
        let n = self.progress.gear.bases[i].put(s.id, u32::from(s.count));
        let left = s.count - n as u16;
        self.inventory.slots[slot] = if left == 0 { Stack::default() } else { Stack { count: left, ..s } };
        n
    }

    /// Everything of the backpack (not the hotbar) its machines can use.
    pub fn base_store_useful(&mut self, i: usize) -> u32 {
        let Some(base) = self.progress.gear.bases.get(i) else { return 0 };
        let mut wanted: std::collections::HashSet<u16> = base.devices.iter().flat_map(|d| recipes_of(d.id)).flat_map(|r| r.0.iter().map(|p| p.0)).collect();
        wanted.extend(base.devices.iter().flat_map(|d| works(d.id)).filter_map(|w| match w {
            Work::Fuel(_, id, _) => Some(*id),
            Work::Turret { ammo, .. } => *ammo,
            _ => None,
        }));
        wanted.extend(base.contract.as_ref().map(|c| c.item));
        (9..crate::inventory::PACK_SLOTS).filter(|s| wanted.contains(&self.inventory.slots[*s].id)).collect::<Vec<_>>().into_iter().map(|s| self.base_store(i, s)).sum()
    }

    pub fn base_take(&mut self, i: usize, id: u16, n: u32) -> u32 {
        if !self.base_reach(i) || self.inventory.creative {
            return 0;
        }
        let have = self.progress.gear.bases[i].stock.get(&id).copied().unwrap_or(0);
        let mut taken = 0;
        while taken < n.min(have) && self.inventory.add_block(id) {
            taken += 1;
        }
        self.progress.gear.bases[i].take(id, taken)
    }

    /// Delivers what the stock has for the current request; partial counts.
    pub fn base_deliver(&mut self, i: usize) -> bool {
        let Some(base) = self.progress.gear.bases.get_mut(i).filter(|b| b.terminal("mission")) else { return false };
        let Some(mut c) = base.contract.clone() else { return false };
        let given = base.take(c.item, c.need - c.given);
        c.given += given;
        if c.given < c.need {
            base.contract = Some(c);
            return given > 0;
        }
        base.served += 1;
        base.contract = None;
        base.note(format!("Pedido {} entregue: {} {}.", base.served, c.need, comp::item_name(c.item)));
        self.progress.xp += c.xp;
        self.gain(c.reward);
        self.chat.print(format!("Pedido entregue: +{} de experiência e {}.", c.xp, comp::item_name(c.reward)));
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    /// Another request, for the price of starting over.
    pub fn base_skip_contract(&mut self, i: usize) {
        if let Some(base) = self.progress.gear.bases.get_mut(i) {
            base.served += 1;
            base.contract = None;
        }
    }

    /// Reads one sample of each kind not yet studied; the sample is spent.
    pub fn base_study(&mut self, i: usize) -> u32 {
        let gear = &mut self.progress.gear;
        let Some(base) = gear.bases.get_mut(i).filter(|b| b.terminal("study")) else { return 0 };
        let new: Vec<u16> = base.stock.keys().copied().filter(|id| comp::found_in(*id).is_some() && !gear.studied.contains(id)).collect();
        for id in &new {
            base.take(*id, 1);
        }
        gear.studied.extend(&new);
        let xp = 30 * new.len() as u32;
        self.progress.xp += xp;
        if xp > 0 {
            self.chat.print(format!("{} amostras estudadas: +{xp} de experiência. As máquinas trabalham mais rápido com elas.", new.len()));
            self.sounds.push(crate::audio::Sfx::Confirm);
        }
        xp
    }

    pub fn trade_day(&self) -> u64 {
        (self.environment.time_s / 1200.0) as u64
    }

    pub fn base_trade(&mut self, i: usize, offer: usize) -> bool {
        let day = self.trade_day();
        let Some(base) = self.progress.gear.bases.get_mut(i).filter(|b| b.terminal("trade")) else { return false };
        let Some((give, n, get)) = base.offers(day).get(offer).copied() else { return false };
        if !base.holds(&[(give, n)]) {
            return false;
        }
        base.take(give, n);
        base.put(get, 1);
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    // ---- rounds -----------------------------------------------------------

    fn around(&mut self, at: DVec3) -> Around {
        let seed = self.planet.seed;
        if self.kit.base.ores.as_ref().is_none_or(|o| o.0 != seed) {
            let mut ores = vec![534, 534, 534, 534, 530, 530, 530, 531, 531, 531, 532, 532, 533];
            ores.extend((0..12).filter_map(|i| self.local_raw(at, true, mix64(i))));
            self.kit.base.ores = Some((seed, ores));
        }
        Around {
            sun: self.environment.sun_elevation(at.to_array()).clamp(0.0, 1.0).sqrt(),
            wind: if self.environment.airless { 0.0 } else { (self.air.wind.length() / 0.6).clamp(0.15, 1.0) },
            ores: self.kit.base.ores.as_ref().map(|o| o.1.clone()).unwrap_or_default(),
            salt: self.environment.time_s.to_bits(),
            known: self.progress.gear.studied.clone(),
        }
    }

    /// Water, sea and heat within four cells of a device.
    fn survey_site(&self, d: &Device, chunks: &ChunkStreamer) -> Site {
        let at = d.center(chunks.grid);
        let mut site = Site { known: true, ..Default::default() };
        for a in -4..=4 {
            for b in -4..=4 {
                for c in -3..=2 {
                    let (p, xyz) = chunks.grid.offset(d.key.1, d.key.2, [a, b, c]);
                    let Some(v) = chunks.chunks.get(&p).map(|ch| ch.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize)) else { continue };
                    site.water |= v.is_liquid() && !matches!(v.id, 273 | 276);
                    site.heat |= matches!(v.id, 273 | 275 | 276);
                }
            }
        }
        site.sea = site.water && self.generator.sea().is_some_and(|(_, level)| (at.length() - self.planet.radius_m - level).abs() < 12.0);
        site.heat |= self.generator.biome_at(to_core(at)).class() == crate::universe::biome::BiomeClass::VolcanicWorld;
        site
    }

    /// One second of every base of this planet.
    pub(super) fn tick_bases(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let net = &mut self.kit.base;
        net.warned = (net.warned - dt).max(0.0);
        net.clock += dt;
        if net.clock < 1.0 {
            return 0;
        }
        net.clock = 0.0;
        net.rounds += 1;
        let rounds = net.rounds;
        let (planet, now) = (self.planet.seed, self.world_clock());
        let mut bases = std::mem::take(&mut self.progress.gear.bases);
        let mut power = vec![Power::default(); bases.len()];
        let mut aura = Stats::default();
        let mut changed = 0;
        self.kit.base.anchored = false;
        for (i, base) in bases.iter_mut().enumerate().filter(|(_, b)| b.planet == planet) {
            self.prune(base, chunks);
            let Some(at) = base.devices.first().map(|d| d.center(chunks.grid)) else { continue };
            for (k, d) in base.devices.iter_mut().enumerate() {
                if (!d.site.known || (rounds + k as u64) % WATER_CHECK_ROUNDS == 0) && chunks.chunks.contains_key(&d.key.1) {
                    d.site = self.survey_site(d, chunks);
                }
            }
            if base.contract.is_none() && base.terminal("mission") {
                base.contract = Some(base.next_contract());
            }
            let around = self.around(at);
            let elapsed = now - base.seen;
            base.seen = now;
            if elapsed > AWAY_STEP_S {
                self.recover(base, elapsed, around);
                continue;
            }
            let round = base.step(elapsed.clamp(0.0, AWAY_STEP_S).max(0.01), &around);
            self.ship_out(base, round.sent);
            power[i] = round.power;
            if self.mode == Mode::Foot && at.distance(self.astronaut) < 300.0 {
                changed += self.live(base, &round.power, &mut aura, chunks);
            }
        }
        bases.retain(|b| !b.devices.is_empty());
        self.progress.gear.bases = bases;
        self.kit.base.power = power;
        self.kit.aura = aura;
        changed
    }

    /// Forgets devices that were broken; the last one spills the stock.
    fn prune(&mut self, base: &mut Base, chunks: &ChunkStreamer) {
        let last = base.devices.first().map(|d| d.center(chunks.grid));
        base.devices.retain(|d| {
            let [x, y, z] = d.key.2.map(usize::from);
            chunks.chunks.get(&d.key.1).is_none_or(|c| c.get(x, y, z).id == d.id)
        });
        if let (true, Some(at)) = (base.devices.is_empty(), last) {
            let up = at.normalize_or_zero();
            for (id, n) in std::mem::take(&mut base.stock) {
                self.drops.spawn(id, n, at + up * 0.5, up * 2.0);
            }
        }
    }

    /// Surplus that reached the ship; what does not fit comes back.
    fn ship_out(&mut self, base: &mut Base, sent: BTreeMap<u16, u32>) {
        for (id, n) in sent {
            let fits = if self.mothership.is_some() { n.min(self.depot.free()) } else { 0 };
            if fits > 0 {
                *self.depot.items.entry(id).or_insert(0) += fits;
            }
            if n > fits {
                *base.stock.entry(id).or_insert(0) += n - fits;
            }
        }
    }

    /// The hours the owner was away, minute by minute, and the report.
    fn recover(&mut self, base: &mut Base, elapsed: f64, mut around: Around) {
        // Half the time it is night, and the wind comes and goes.
        (around.sun, around.wind) = (0.35, around.wind.min(0.5));
        let steps = (elapsed.min(AWAY_MAX_S) / AWAY_STEP_S) as u64;
        let (mut made, mut sent) = (BTreeMap::new(), BTreeMap::new());
        for k in 0..steps {
            around.salt = mix64(around.salt ^ k);
            let round = base.step(AWAY_STEP_S, &around);
            round.made.into_iter().for_each(|(id, n)| *made.entry(id).or_insert(0) += n);
            round.sent.into_iter().for_each(|(id, n)| *sent.entry(id).or_insert(0) += n);
        }
        let mut line = format!("Ausência de {:.0} min", elapsed / 60.0);
        line += &if made.is_empty() { ": nada produzido".to_owned() } else { format!(": produziu {}", pack_line(&made)) };
        if !sent.is_empty() {
            line += &format!("; mandou à nave {}", pack_line(&sent));
        }
        if base.free() == 0 {
            line += "; o estoque encheu";
        }
        self.ship_out(base, sent);
        base.note(format!("{line}."));
        if !made.is_empty() {
            self.chat.print(format!("Base: {line}."));
        }
    }

    /// Everything that needs the astronaut near: defence, auras, farming.
    fn live(&mut self, base: &mut Base, power: &Power, aura: &mut Stats, chunks: &mut ChunkStreamer) -> usize {
        let (grid, me) = (chunks.grid, self.astronaut);
        let mut changed = 0;
        for k in 0..base.devices.len() {
            let (id, off) = (base.devices[k].id, base.devices[k].off);
            let share = if load_of(id) > 0.0 { power.met } else { 1.0 };
            if off || share < 0.2 {
                continue;
            }
            let at = base.devices[k].center(grid);
            let up = at.normalize_or_zero();
            for w in works(id) {
                match w {
                    Work::Aura(r, stats) if at.distance(me) < *r => aura.add(stats, share),
                    Work::Anchor(r) if at.distance(me) < *r => self.kit.base.anchored = true,
                    Work::Turret { damage, range, every, shot, ammo } => {
                        let d = &mut base.devices[k];
                        d.clock = (d.clock + share).min(every.max(1.0) + 1.0);
                        if d.clock < *every || !self.enemies.items.iter().any(|e| e.remote.is_none() && e.position.distance(at) < *range) {
                            continue;
                        }
                        let shots = (d.clock / every).floor();
                        d.clock = 0.0;
                        if ammo.is_some_and(|a| base.take(a, 1) == 0) {
                            continue;
                        }
                        match shot {
                            Shot::Kill => drop(self.shoot_nearest(at + up, *range, damage * shots)),
                            Shot::Sleep => self.zap(at, *range, *damage, 8.0, 0.0, true),
                            Shot::Stun => self.zap(at, *range, *damage, 3.0, 0.0, true),
                            Shot::Push => self.zap(at, *range, *damage, 1.0, 12.0, true),
                        }
                    }
                    Work::Trap { damage, radius, hold, rearm, machines } => {
                        let d = &mut base.devices[k];
                        d.clock = (d.clock - 1.0).max(0.0);
                        let caught = self.enemies.items.iter().find(|e| e.remote.is_none() && e.position.distance(at) < radius + 0.8);
                        if let Some(e) = caught.filter(|_| d.clock <= 0.0) {
                            let twice = if *machines && crate::simulation::enemies::is_robot(e.kind) { 2.0 } else { 1.0 };
                            d.clock = *rearm;
                            self.zap(at, radius + 0.8, damage * twice, hold * twice, 0.0, false);
                            self.feedback_bursts.push((at + up * 0.6, [0.95, 0.75, 0.35]));
                        }
                    }
                    Work::Repel(r) => {
                        self.zap(at, *r, 0.0, 2.0, 7.0, false);
                        for a in self.biosphere.animals.iter_mut().filter(|a| a.position.distance(at) < *r) {
                            a.motion.alert = 3.0;
                            a.motion.knock = (a.position - at).normalize_or_zero() * 3.0;
                        }
                    }
                    Work::Lure(r) => {
                        for a in self.biosphere.animals.iter_mut().filter(|a| a.position.distance(at) < *r && a.position.distance(at) > 3.0) {
                            a.motion.alert = 0.0;
                            a.motion.knock = (at - a.position).normalize_or_zero() * 1.5;
                        }
                    }
                    Work::Alarm(r) => {
                        let near = self.enemies.items.iter().find(|e| e.health > 0.0 && e.position.distance(at) < *r).map(|e| e.position);
                        if let Some(p) = near.filter(|_| self.kit.base.warned <= 0.0) {
                            self.kit.base.warned = 20.0;
                            self.chat.print(format!("Alarme da base: hostil {}.", self.bearing_text(p)));
                            self.sounds.push(crate::audio::Sfx::Cancel);
                        }
                    }
                    Work::Catch(r) => {
                        for i in 0..self.biosphere.animals.len() {
                            let a = &self.biosphere.animals[i];
                            if a.active && !a.motion.dead() && a.position.distance(at) < *r {
                                for item in self.sample_of(i).unwrap_or_default() {
                                    base.put(item, 1);
                                }
                            }
                        }
                    }
                    Work::Farm(r, more) => {
                        let keys: Vec<_> = self.crops_near(at, *r).collect();
                        for key in keys {
                            *self.crops.entry(key).or_insert(0.0) += more * share;
                        }
                    }
                    Work::Pick(r) => {
                        let keys: Vec<_> = self.crops_near(at, *r).collect();
                        for key in keys {
                            let cell = Cell { chunk: key.1, xyz: key.2 };
                            let [x, y, z] = key.2.map(usize::from);
                            let Some(v) = chunks.chunks.get(&key.1).map(|c| c.get(x, y, z)) else { continue };
                            if v.id == crate::voxel::block::CROP && self.pick_crop(cell, v, chunks) {
                                changed += 1;
                                self.sweep_up(base, cell.center(grid), 1.5, 0.0);
                            }
                        }
                    }
                    Work::Collect(r) => self.sweep_up(base, at, *r, 1.5),
                    _ => {}
                }
            }
        }
        changed
    }

    /// Loose items around `at`, older than `age`, go into the stock.
    fn sweep_up(&mut self, base: &mut Base, at: DVec3, reach: f64, age: f64) {
        if self.drops.shared {
            return;
        }
        for d in &mut self.drops.items {
            if d.age >= age && d.owner_drop <= 0.0 && d.wear == 0 && !d.kept && d.position.distance(at) < reach {
                d.count -= base.put(d.id, d.count);
            }
        }
        self.drops.items.retain(|d| d.count > 0);
    }

    /// Hurts, holds and shoves the hostiles in range (`one`: only the nearest).
    fn zap(&mut self, at: DVec3, range: f64, damage: f64, hold: f64, push: f64, one: bool) {
        let mut hit: Vec<(f64, usize)> = self.enemies.items.iter().enumerate().filter(|(_, e)| e.remote.is_none()).map(|(i, e)| (e.position.distance(at), i)).filter(|h| h.0 < range).collect();
        hit.sort_by(|a, b| a.0.total_cmp(&b.0));
        hit.truncate(if one { 1 } else { usize::MAX });
        // From the last: a death takes its place out of the list.
        hit.sort_by_key(|h| std::cmp::Reverse(h.1));
        for (_, i) in hit {
            let e = &mut self.enemies.items[i];
            let boss = if e.kind == crate::simulation::enemies::EnemyKind::Guardian { 0.2 } else { 1.0 };
            e.health -= damage;
            e.disengage = e.disengage.max(hold * boss);
            e.cooldown = e.cooldown.max(hold * boss);
            e.windup = 0.0;
            if push > 0.0 {
                let up = e.position.normalize();
                let away = e.position - at;
                e.knock = (away - up * away.dot(up)).normalize_or_zero() * push * boss;
            }
            if e.health <= 0.0 {
                let (xp, flags) = self.fell_enemy(i);
                self.progress.xp += xp / 2;
                self.progress.flags |= flags;
            }
        }
    }

    /// Climb speed beside a ladder or lift, when asked to go up or down.
    pub(super) fn lift_speed(&self) -> Option<f64> {
        if !(self.input.up || self.input.crouch) || self.mode != Mode::Foot {
            return None;
        }
        let (grid, me, up) = (self.grid(), self.astronaut, self.astronaut.normalize_or_zero());
        for (i, base) in self.progress.gear.bases.iter().enumerate().filter(|(_, b)| b.planet == self.planet.seed) {
            for d in base.devices.iter().filter(|d| !d.off) {
                let Some(h) = works(d.id).find_map(|w| if let Work::Lift(h) = w { Some(*h) } else { None }) else { continue };
                let powered = load_of(d.id) <= 0.0 || self.base_power(i).met > 0.2;
                let to = me - d.center(grid);
                let high = to.dot(up);
                if powered && (to - up * high).length() < 1.8 && (-1.5..h + 1.0).contains(&high) {
                    let speed = if load_of(d.id) > 0.0 { 6.0 } else { 3.0 };
                    return Some(if self.input.up { if high < h { speed } else { 0.0 } } else { -speed });
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(code: &str) -> u16 {
        comp::FIRST + comp::entries().iter().position(|i| i.code == code).expect("in the table") as u16
    }

    fn base(codes: &[&str]) -> Base {
        let chunk = crate::voxel::chunk::ChunkPos::new(0, 0, 0);
        Base {
            devices: codes.iter().enumerate().map(|(i, c)| Device { key: (1, chunk, [i as u8, 0, 0]), id: id(c), clock: 0.0, fuel: 0.0, off: false, first: false, pick: 0, site: Site::default() }).collect(),
            ..Default::default()
        }
    }

    fn day() -> Around {
        Around { sun: 1.0, wind: 1.0, ores: vec![534], salt: 7, known: vec![] }
    }

    /// A generator that always runs, whatever it is called.
    fn plant() -> &'static str {
        comp::entries().iter().filter(|i| i.works().any(|w| matches!(w, Work::Power(_, Sun::Sun)))).max_by(|a, b| {
            let kw = |i: &&comp::Item| i.works().map(|w| if let Work::Power(n, _) = w { *n } else { 0.0 }).sum::<f64>();
            kw(a).total_cmp(&kw(b))
        }).expect("a solar plant").code
    }

    #[test]
    fn a_furnace_needs_power_and_ore_and_loses_nothing() {
        let mut b = base(&["MAC-002"]);
        b.put(534, 10);
        for _ in 0..40 {
            b.step(1.0, &day());
        }
        assert_eq!(b.stock[&534], 10, "no power, no work");
        b.devices.extend(base(&[plant()]).devices);
        for _ in 0..200 {
            b.step(1.0, &day());
        }
        assert_eq!((b.stock.get(&534), b.stock.values().sum::<u32>()), (None, 15), "2 ores give 3 irons");
    }

    #[test]
    fn short_power_slows_instead_of_stopping_and_the_absence_matches_the_presence() {
        let run = |step: f64, n: usize| {
            let mut b = base(&["FER-009", plant()]);
            for _ in 0..n {
                b.step(step, &Around { sun: 0.2, ..day() });
            }
            b.stock.values().sum::<u32>()
        };
        let (live, away) = (run(1.0, 600), run(60.0, 10));
        assert!(live > 0 && live.abs_diff(away) <= 24, "{live} {away}");
    }

    #[test]
    fn the_chosen_machine_is_fed_first_and_studied_ore_goes_faster() {
        let run = |first: bool, known: bool| {
            let mut b = base(&["MAC-002", "MAC-002", "MAC-002", plant()]);
            b.devices[0].first = first;
            let need = recipes_of(b.devices[0].id)[0].0;
            let known = if known { need.iter().map(|p| p.0).collect() } else { vec![] };
            for (id, n) in need {
                b.put(*id, n * 20);
            }
            // A trickle: not enough for all three.
            let mut clocks = 0.0;
            for _ in 0..4 {
                b.step(1.0, &Around { sun: 0.05, wind: 0.05, known: known.clone(), ..day() });
                clocks = b.devices[0].clock;
            }
            (clocks, b.devices[1].clock)
        };
        let (even, chosen) = (run(false, false), run(true, false));
        assert!((even.0 - even.1).abs() < 1e-9);
        assert!(chosen.0 >= even.0 && chosen.1 <= even.1, "{even:?} {chosen:?}");
        let made = |known: Vec<u16>| {
            let mut b = base(&["MAC-002", plant(), plant()]);
            b.devices[0].pick = 1;
            for (id, n) in recipes_of(b.devices[0].id)[0].0 {
                b.put(*id, n * 20);
            }
            let before: u32 = b.stock.values().sum();
            (0..3000).find(|_| { b.step(0.5, &Around { known: known.clone(), ..day() }); b.stock.values().sum::<u32>() != before || b.devices[0].clock == 0.0 })
        };
        let need: Vec<u16> = recipes_of(base(&["MAC-002"]).devices[0].id)[0].0.iter().map(|p| p.0).collect();
        assert!(made(need) < made(vec![]));
    }

    #[test]
    fn stock_has_a_limit_and_every_machine_can_finish_a_batch() {
        let mut b = base(&["FER-009"]);
        assert_eq!(b.put(534, 9999), ROOM);
        for item in comp::entries().iter().filter(|i| i.works().any(|w| matches!(w, Work::Make(..)))) {
            for (n, (from, to, seconds)) in recipes_of(id(item.code)).into_iter().enumerate() {
                let mut b = base(&[item.code, plant(), plant(), plant()]);
                b.devices[0].pick = n as u8 + 1;
                for (id, n) in from {
                    b.put(*id, *n);
                }
                for _ in 0..seconds as usize * 3 + 5 {
                    b.step(1.0, &day());
                }
                assert!(to.iter().all(|(id, _)| b.stock.contains_key(id)), "{} recipe {n}", item.code);
            }
        }
    }

    #[test]
    fn a_contract_takes_partial_deliveries_and_pays_once() {
        let mut g = Game::new(Planet::generate(42, 0), 7);
        g.mode = Mode::Foot;
        g.inventory.capacity_kg = 500.0;
        let code = comp::entries().iter().find(|i| i.works().any(|w| *w == Work::Terminal("mission"))).expect("a mission terminal").code;
        let mut b = base(&[code]);
        b.planet = g.planet.seed;
        let c = b.next_contract();
        b.put(c.item, 1);
        b.contract = Some(c.clone());
        g.progress.gear.bases.push(b);
        assert!(g.base_deliver(0));
        assert_eq!(g.progress.gear.bases[0].contract.as_ref().map(|c| c.given), Some(1));
        g.progress.gear.bases[0].put(c.item, c.need + 5);
        let xp = g.progress.xp;
        assert!(g.base_deliver(0) && !g.base_deliver(0));
        assert_eq!((g.progress.xp - xp, g.progress.gear.bases[0].stock[&c.item]), (c.xp, 6));
    }
}

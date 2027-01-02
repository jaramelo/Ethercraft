//! Ten charges, from a stick of TNT to a warhead: thrown, they wait for the
//! fuse, dig their hole a chunk at a time, throw rubble that lands as blocks,
//! and hurt what stands near. Also holds what fire and gas share with them.
use super::*;
use crate::{
    arsenal::{self, CHARGES},
    audio::mix::Clip,
    core::seed::mix64,
    universe::v10::frame,
    voxel::{block::Voxel, chunk::{ChunkPos, CHUNK_SIZE}, interaction::Cell, streamer::ChunkStreamer},
};

pub(super) const BOOM: &[Clip] = &[Clip::File("ambience/thunder.ogg")];
pub type Key = (ChunkPos, [u8; 3]);
/// Chunks dug per frame.
const DIG_A_FRAME: usize = 2;
const MAX_DEBRIS: usize = 160;
/// The front of a big blast, metres a second.
const FRONT_M_S: f64 = 340.0;
pub const SCORCHED: u16 = Voxel::SCORCHED_BASALT.id;
/// Glass of melted sand.
const TRINITITE: u16 = 1093;
const FROST: u16 = crate::rendering::spring_blocks::N2_FROST;

// Kinds of particle drawn for this module (see `particles.wgsl`).
pub const FLAME: f32 = 13.0;
pub const SMOKE: f32 = 14.0;
pub const BUBBLE: f32 = 15.0;
pub const CLOUD: f32 = 16.0;
pub const VAPOUR: f32 = 17.0;

/// One particle waiting to be sent to the GPU.
pub struct Spark {
    pub at: DVec3,
    pub vel: DVec3,
    pub life: f32,
    pub kind: f32,
    pub size: f32,
    pub color: [f32; 3],
}

pub struct Thrown {
    /// A charge, or `100 + z` for an open canister.
    pub kind: usize,
    pub at: DVec3,
    vel: DVec3,
    pub fuse: f64,
    still: bool,
}

struct Blast {
    kind: usize,
    at: DVec3,
    age: f64,
    dig: Vec<ChunkPos>,
    rim: Vec<Cell>,
    struck: bool,
}

pub struct Debris {
    pub at: DVec3,
    vel: DVec3,
    pub block: Voxel,
    age: f64,
    /// Landed: waits to become a block again.
    pub rests: bool,
}

#[derive(Default)]
pub struct Wild {
    pub sparks: Vec<Spark>,
    /// Lights of this frame: place, colour, strength.
    pub lights: Vec<(DVec3, [f32; 3], f32)>,
    /// White of a near detonation over the whole view, 0..=1.
    pub flash: f32,
    pub thrown: Vec<Thrown>,
    live: Vec<Blast>,
    pub debris: Vec<Debris>,
    /// Blocks that fire and debris still have to write, by chunk.
    pub(super) pending: std::collections::HashMap<ChunkPos, Vec<([u8; 3], Voxel)>>,
    pending_clock: f64,
    /// Blocks that rise from the ground, where they find only air.
    pub(super) grown: std::collections::HashMap<ChunkPos, Vec<([u8; 3], Voxel)>>,
    pub falls: Vec<super::collapse::Fall>,
    /// Ground that stays radioactive: place, radius, seconds left.
    pub fallout: Vec<(DVec3, f64, f64)>,
    pub fires: super::fire::Fires,
    pub gases: super::gas::Gases,
    /// Was swimming a moment ago.
    pub wet: bool,
    salt: std::cell::Cell<u64>,
}

impl Wild {
    pub fn roll(&self) -> f64 {
        self.salt.set(self.salt.get().wrapping_add(0x9E37_79B9_7F4A_7C15));
        (mix64(self.salt.get()) >> 11) as f64 / (1_u64 << 53) as f64
    }

    /// A random vector inside the unit ball.
    pub fn ball(&self) -> DVec3 {
        loop {
            let v = DVec3::new(self.roll(), self.roll(), self.roll()) * 2.0 - 1.0;
            if v.length_squared() <= 1.0 {
                return v;
            }
        }
    }

    pub fn spark(&mut self, at: DVec3, vel: DVec3, life: f32, kind: f32, size: f32, color: [f32; 3]) {
        // Past this the ring of the GPU would overwrite what is still alive.
        if self.sparks.len() < 260 {
            self.sparks.push(Spark { at, vel, life, kind, size, color });
        }
    }
}

/// The loaded chunks that a ball reaches.
fn chunks_within(chunks: &ChunkStreamer, at: DVec3, reach: f64) -> Vec<ChunkPos> {
    let mut all = Vec::new();
    let n = (reach / 14.0).ceil() as i32;
    let step = reach / f64::from(n);
    for (x, y, z) in (-n..=n).flat_map(|x| (-n..=n).flat_map(move |y| (-n..=n).map(move |z| (x, y, z)))) {
        let pos = chunks.grid.chunk(at + DVec3::new(f64::from(x), f64::from(y), f64::from(z)) * step);
        if !all.contains(&pos) && chunks.chunks.contains_key(&pos) {
            all.push(pos);
        }
    }
    all
}

/// Holds something, or is known by its place: no blast takes it.
pub fn blast_proof(id: u16) -> bool {
    use crate::voxel::block::CHEST;
    id == CHEST || crate::tools::is_station(id) || crate::compendium::in_range(id) || (1174..=1178).contains(&id) || id == crate::rendering::building_blocks::DISPLAY_CASE
}

impl Game {
    /// Right click with something of `arsenal` in the hand.
    pub(super) fn use_arsenal(&mut self) -> Option<bool> {
        let stack = self.inventory.slots[self.inventory.selected];
        let id = stack.id;
        if stack.count == 0 || !arsenal::in_range(id) {
            return None;
        }
        let ahead = self.forward_direction();
        let from = self.eye_position() + ahead * 0.6;
        match id {
            arsenal::LIGHTER => {
                self.wild.fires.asked.push((from, ahead));
                self.sounds.push(crate::audio::Sfx::Fire);
                return Some(true);
            }
            arsenal::EXTINGUISHER => {
                self.wild.fires.doused.push((from + ahead * 3.0, 4.0));
                for _ in 0..24 {
                    let v = ahead * 7.0 + self.wild.ball() * 1.6;
                    self.wild.spark(from, v, 1.1, VAPOUR, 0.35, [0.92, 0.95, 1.0]);
                }
                return Some(true);
            }
            _ => {}
        }
        if id == arsenal::LAUNCHER {
            return Some(false); // the right button aims it
        }
        if let Some(spent) = self.use_war_item(id) {
            if !spent {
                return Some(true);
            }
        } else if let Some(k) = id.checked_sub(arsenal::BEACON_FIRST).map(usize::from).filter(|k| *k < arsenal::BEACONS.len()) {
            let said = self.call_colossus(k);
            self.chat.print(said);
        } else {
            let (kind, fuse) = match arsenal::gas_of(id) {
                Some(z) => (100 + usize::from(z), 8.0),
                None => {
                    let k = arsenal::charge_of(id)?;
                    (k, CHARGES[k].fuse)
                }
            };
            self.wild.thrown.push(Thrown { kind, at: from, vel: ahead * 11.0 + self.foot_velocity, fuse, still: false });
            self.sounds.push(crate::audio::Sfx::Swing);
        }
        if !self.inventory.creative {
            let slot = &mut self.inventory.slots[self.inventory.selected];
            slot.count -= 1;
            if slot.count == 0 {
                slot.id = 0;
            }
        }
        Some(true)
    }

    /// Charges, fire, gas and giants. Returns how many blocks changed.
    pub(super) fn tick_wild(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.wild.lights.clear();
        self.wild.flash = (self.wild.flash - dt as f32 * 0.6).max(0.0);
        let mut changed = self.tick_hands(dt, chunks);
        self.tick_war(dt, chunks);
        changed += self.tick_thrown(dt, chunks);
        changed += self.tick_blasts(dt, chunks);
        changed += self.tick_debris(dt, chunks);
        changed += self.tick_falls(dt, chunks);
        self.tick_fire(dt, chunks);
        changed += self.write_pending(dt, chunks);
        changed += self.tick_gas(dt, chunks);
        self.tick_bubbles(dt);
        let here = self.astronaut;
        let mut dose = 0.0;
        self.wild.fallout.retain_mut(|(at, r, left)| {
            *left -= dt;
            dose += 6.0 * (1.0 - at.distance(here) / *r).max(0.0) * (*left / 120.0).clamp(0.0, 1.0);
            *left > 0.0
        });
        if dose > 0.0 && self.mode == Mode::Foot && !self.inventory.creative {
            self.environment.dose_msv += dose * dt * (1.0 - 0.17 * f64::from(self.environment.suit.protection[3].min(5)));
        }
        changed
    }

    /// Creative: a charge on the ground ahead, far enough to watch.
    pub fn place_charge(&mut self, k: usize) -> String {
        let c = &CHARGES[k];
        let far = (c.hole * 2.2 + 14.0).min(95.0);
        let at = self.spot_ahead(far);
        self.wild.thrown.push(Thrown { kind: k, at, vel: DVec3::ZERO, fuse: c.fuse, still: false });
        format!("{} a {far:.0} m, {:.0} s.", c.name, c.fuse)
    }

    pub fn open_canister(&mut self, z: u8) -> String {
        let at = self.spot_ahead(6.0);
        self.wild.thrown.push(Thrown { kind: 100 + usize::from(z), at, vel: DVec3::ZERO, fuse: 8.0, still: false });
        format!("{} aberto a 6 m. {}", arsenal::element(z).name, arsenal::note(arsenal::GAS_BASE + u16::from(z)).unwrap_or_default())
    }

    pub(super) fn spot_ahead(&self, far: f64) -> DVec3 {
        let (look, up) = (self.forward_direction(), self.astronaut.normalize());
        let flat = (look - up * look.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let d = (self.astronaut + flat * far).normalize();
        d * (self.generator.surface_radius(to_core(d), self.planet.radius_m).max(self.astronaut.length() - 3.0) + 2.0)
    }

    pub(super) fn solid_at(&self, chunks: &ChunkStreamer, p: DVec3) -> bool {
        chunks.voxel_at(p, &self.generator, self.planet.radius_m).is_solid()
    }

    fn tick_thrown(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let g = self.player_gravity();
        let mut burst = Vec::new();
        let mut thrown = std::mem::take(&mut self.wild.thrown);
        thrown.retain_mut(|t| {
            let up = t.at.normalize();
            if !t.still {
                t.vel -= up * g * dt;
                let next = t.at + t.vel * dt;
                if self.solid_at(chunks, next) {
                    // It drops from where it hit, and rests on the ground.
                    let down = -up * t.vel.dot(-up).max(0.5);
                    t.still = self.solid_at(chunks, t.at - up * 0.3);
                    t.vel = down;
                } else {
                    t.at = next;
                }
            }
            t.fuse -= dt;
            if t.kind >= 100 {
                let z = (t.kind - 100) as u8;
                self.wild.gases.pour(chunks, t.at + up * 0.5, z, 14.0 * dt);
            } else {
                let beat = (t.fuse * 6.0).sin() > 0.0;
                if beat {
                    self.wild.lights.push((t.at + up * 0.4, [1.0, 0.35, 0.15], 0.8));
                }
                let v = up * 1.2 + self.wild.ball() * 0.5;
                if self.wild.roll() < dt * 20.0 {
                    self.wild.spark(t.at + up * 0.4, v, 0.5, 11.0, 0.05, [1.0, 0.7, 0.2]);
                }
            }
            if t.fuse <= 0.0 && t.kind < 100 {
                burst.push((t.kind, t.at));
            }
            t.fuse > 0.0
        });
        self.wild.thrown.append(&mut thrown);
        // A falling stone shows before its charge goes off.
        for t in self.wild.thrown.iter().filter(|t| t.kind == arsenal::METEOR && t.fuse < 5.0) {
            let up = t.at.normalize();
            let at = t.at + (up * 170.0 + up.any_orthonormal_vector() * 90.0) * t.fuse;
            self.heavens.fire.extend((0..4).map(|k| (at + up * f64::from(k) * 2.0, 1.4)));
            self.wild.lights.push((at, [1.0, 0.6, 0.25], 40.0));
        }
        let n = burst.len();
        for (kind, at) in burst {
            self.detonate(kind, at, chunks);
        }
        n
    }

    /// Somebody changed this block. Yes when the file does not open.
    pub(super) fn touched(&self, chunks: &ChunkStreamer, k: &Key) -> bool {
        let index = crate::voxel::chunk::ChunkData::index(k.1[0].into(), k.1[1].into(), k.1[2].into()) as u16;
        chunks.store.as_ref().is_some_and(|s| !s.known(self.planet.seed, k.0).is_ok_and(|e| !e.contains_key(&index)))
    }

    /// Nobody left a block here.
    pub(super) fn is_wild(&self, chunks: &ChunkStreamer, at: DVec3, radius: f64) -> bool {
        let Some(store) = &chunks.store else { return true };
        let side = CHUNK_SIZE as u16;
        chunks_within(chunks, at, radius).into_iter().all(|chunk| {
            store.known(self.planet.seed, chunk).is_ok_and(|edits| {
                edits.iter().all(|(i, v)| {
                    let xyz = [i % side, i / side % side, i / side / side].map(|a| a as u8);
                    *v == Voxel::AIR || v.is_liquid() || Cell { chunk, xyz }.center(chunks.grid).distance(at) > radius
                })
            })
        })
    }

    /// An explosion that no player asked for: what was built stays whole, and
    /// only who leads this place writes its hole.
    pub(super) fn wild_blast(&mut self, kind: usize, at: DVec3, chunks: &ChunkStreamer) {
        let leads = self.party.leads();
        // The rim is broken too.
        let digs = leads && self.is_wild(chunks, at, CHARGES[kind].hole + 2.0);
        self.explode(kind, at, chunks, digs, leads, true);
    }

    pub fn detonate(&mut self, kind: usize, at: DVec3, chunks: &ChunkStreamer) {
        self.explode(kind, at, chunks, true, true, false);
    }

    pub(super) fn explode(&mut self, kind: usize, at: DVec3, chunks: &ChunkStreamer, digs: bool, burns: bool, wild: bool) {
        let c = &CHARGES[kind];
        let up = at.normalize();
        let far = at.distance(self.astronaut);
        if let Some(sound) = self.sound_at(BOOM, 1.0, at, 200.0 + c.wave * 8.0) {
            self.sounds.push(sound);
        }
        self.camera_kick = self.camera_kick.max((1.2 - far / (c.wave * 3.0)).clamp(0.0, 1.0));
        let pale = match kind {
            arsenal::CRYO => [0.7, 0.9, 1.0],
            arsenal::PULSE => [0.4, 0.5, 1.0],
            _ => [1.0, 0.62, 0.26],
        };
        let size = (c.hole.max(4.0) * 0.45) as f32;
        for _ in 0..60 {
            let d = self.wild.ball();
            self.wild.spark(at + d * c.hole * 0.4, d * (4.0 + c.hole), 0.7 + self.wild.roll() as f32 * 0.6, if kind == arsenal::CRYO { VAPOUR } else { CLOUD }, size, pale);
        }
        for _ in 0..40 {
            let d = self.wild.ball();
            let v = d * c.hole * 0.5 + up * 2.0;
            self.wild.spark(at + d * c.hole * 0.5, v, 2.5 + self.wild.roll() as f32 * 2.5, SMOKE, size * 0.9, [0.16, 0.15, 0.15]);
        }
        self.biosphere.bang = Some((at, c.wave * 5.0));
        if chunks.voxel_at(at + up, &self.generator, self.planet.radius_m).is_liquid() {
            // A column of white water.
            for _ in 0..50 {
                let b = self.wild.ball();
                self.wild.spark(at + up * 2.0 + b * c.hole * 0.5, up * (8.0 + c.hole * self.wild.roll() * 1.5) + b * 3.0, 2.2, VAPOUR, size, [0.90, 0.97, 1.0]);
            }
        }
        // What lies ready near goes off too, one after the other.
        for t in self.wild.thrown.iter_mut().filter(|t| t.at.distance(at) < c.hole + 2.0) {
            if t.kind < 100 {
                t.fuse = t.fuse.min(0.12 + t.at.distance(at) * 0.03);
            }
        }
        if burns && c.sparks > 0 && !self.environment.airless {
            self.wild.fires.rain(at, c.hole * 1.3 + f64::from(c.sparks).sqrt() * if kind == arsenal::INCENDIARY { 0.5 } else { 1.6 }, c.sparks, kind == arsenal::INCENDIARY, wild);
        }
        self.wild.gases.spark_at(at, c.hole + 3.0);
        if burns {
            self.light_blood(at, c.hole + 1.0);
        }
        match kind {
            arsenal::CLUSTER => {
                let (east, north) = frame(up);
                for k in 0..8 {
                    let a = f64::from(k) * std::f64::consts::FRAC_PI_4;
                    let vel = (east * a.cos() + north * a.sin()) * (5.0 + self.wild.roll() * 5.0) + up * 7.0;
                    self.wild.thrown.push(Thrown { kind: arsenal::TNT, at: at + up, vel, fuse: 1.5 + self.wild.roll() * 1.5, still: false });
                }
            }
            arsenal::CRYO => self.wild.fires.doused.push((at, c.hole * 1.5)),
            arsenal::PULSE => {
                for i in (0..self.enemies.items.len()).rev() {
                    let e = &self.enemies.items[i];
                    if crate::simulation::enemies::is_robot(e.kind) && e.position.distance(at) < c.wave {
                        self.strike(i, 400.0, true, 2.0);
                    }
                }
                if far < c.wave && !self.inventory.creative {
                    self.environment.battery *= 0.3;
                }
            }
            arsenal::NUCLEAR => {
                self.wild.flash = self.wild.flash.max((1.6 - far / 1500.0).clamp(0.0, 1.0) as f32);
                self.wild.fallout.push((at, 110.0, 180.0));
                self.vesper.announce("nuclear", crate::vesper::Mood::Warn, "Detonação nuclear. A cratera fica radioativa por uns três minutos: afaste-se e vigie a dose.".to_owned());
            }
            _ => {}
        }
        self.blast_colossi(at, c.hole, c.power);
        let reach = if kind == arsenal::PIERCER { 32.0 } else { c.hole * 1.25 + 1.0 };
        let mut dig: Vec<ChunkPos> = Vec::new();
        if digs && c.hole > 0.0 {
            dig = chunks_within(chunks, at, reach);
            // The last one is taken first: the middle opens before the rim.
            dig.sort_by(|a, b| chunks.grid.chunk_center(*b).distance(at).total_cmp(&chunks.grid.chunk_center(*a).distance(at)));
        }
        self.wild.live.push(Blast { kind, at, age: 0.0, dig, rim: Vec::new(), struck: false });
    }

    fn tick_blasts(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let mut changed = 0;
        let mut live = std::mem::take(&mut self.wild.live);
        for b in &mut live {
            let c = &CHARGES[b.kind];
            let was = b.age * FRONT_M_S;
            b.age += dt;
            let front = (b.age * FRONT_M_S).min(c.wave);
            self.wild.lights.push((b.at + b.at.normalize() * (2.0 + c.hole * 0.3), c.tint, (c.hole.max(4.0).powi(2) * 2.0 * (-b.age * if b.kind == arsenal::NUCLEAR { 0.25 } else { 3.0 }).exp()) as f32));
            if c.harm > 0.0 && was < c.wave {
                self.wave(b.at, was, front, c.wave, c.harm);
            }
            let here = self.astronaut.distance(b.at);
            if !b.struck && here <= front.max(c.hole) {
                b.struck = true;
                self.hit_by_wave(b.at, c.wave, c.harm);
            }
            if b.kind == arsenal::NUCLEAR {
                self.mushroom(b.at, b.age);
            }
            for _ in 0..DIG_A_FRAME {
                let Some(pos) = b.dig.pop() else { break };
                changed += self.dig_chunk(pos, b.kind, b.at, &mut b.rim, chunks);
                if b.dig.is_empty() {
                    let rim = std::mem::take(&mut b.rim);
                    let step = rim.len().div_ceil(12).max(1);
                    let some: Vec<Cell> = rim.into_iter().step_by(step).collect();
                    changed += self.collapse(chunks, &some);
                }
            }
        }
        live.retain(|b| !b.dig.is_empty() || b.age < if b.kind == arsenal::NUCLEAR { 45.0 } else { 2.0 });
        live.append(&mut self.wild.live);
        self.wild.live = live;
        changed
    }

    /// Hurts who the front passed during this frame.
    fn wave(&mut self, at: DVec3, from: f64, to: f64, reach: f64, harm: f64) {
        let share = |p: DVec3| {
            let d = p.distance(at);
            (from <= d && d < to).then(|| harm * (1.0 - d / reach).max(0.05).powi(2))
        };
        for i in (0..self.enemies.items.len()).rev() {
            if let Some(h) = share(self.enemies.items[i].position) {
                self.strike(i, h, false, 9.0);
            }
        }
        for i in 0..self.biosphere.animals.len() {
            let a = &self.biosphere.animals[i];
            if a.active && !a.motion.dead() && a.motion.remote.is_none() {
                if let Some(h) = share(a.position) {
                    let push = (a.position - at).normalize_or_zero() * 8.0;
                    self.wound_animal(i, h, push);
                }
            }
        }
    }

    fn hit_by_wave(&mut self, at: DVec3, reach: f64, harm: f64) {
        let d = self.astronaut.distance(at);
        let k = (1.0 - d / reach).max(0.0);
        if k <= 0.0 || harm <= 0.0 || self.mode != Mode::Foot {
            return;
        }
        self.suffer(harm * k * k, None);
        if !self.creative_flying {
            self.foot_velocity += (self.astronaut - at).normalize_or_zero() * (16.0 * k);
            self.vertical_speed = self.vertical_speed.max(8.0 * k);
            self.grounded = false;
        }
    }

    fn mushroom(&mut self, at: DVec3, age: f64) {
        let up = at.normalize();
        let (east, north) = frame(up);
        let top = 190.0 * (1.0 - (-age / 7.0).exp());
        let heat = (1.0 - age / 14.0).clamp(0.0, 1.0) as f32;
        let fade = (1.0 - age / 45.0).max(0.0);
        let color = [0.34 + 0.66 * heat, 0.30 + 0.28 * heat, 0.28 - 0.08 * heat];
        for _ in 0..(5.0 * fade) as u32 + 1 {
            let a = self.wild.roll() * std::f64::consts::TAU;
            let out = east * a.cos() + north * a.sin();
            // The cap rolls: it rises inside and falls outside.
            let turn = self.wild.roll() * std::f64::consts::TAU;
            let wide = 34.0 + top * 0.32;
            let p = at + up * (top + turn.sin() * wide * 0.32) + out * (wide * 0.7 + turn.cos() * wide * 0.4);
            self.wild.spark(p, up * (3.0 + turn.cos() * -6.0) + out * 1.5, 4.5, if heat > 0.25 { CLOUD } else { SMOKE }, 17.0, color);
            let h = self.wild.roll();
            let p = at + up * top * h + out * (9.0 + 12.0 * (h - 0.4).powi(2) * 4.0);
            self.wild.spark(p, up * 14.0, 3.5, SMOKE, 11.0, color);
        }
        // Dust runs along the ground ahead of it.
        let r = age * 60.0;
        if r < 260.0 {
            for _ in 0..5 {
                let a = self.wild.roll() * std::f64::consts::TAU;
                let d = (at + (east * a.cos() + north * a.sin()) * r).normalize();
                let floor = self.generator.surface_radius(to_core(d), self.planet.radius_m);
                self.wild.spark(d * (floor + 3.0), (d * floor - at).normalize_or_zero() * 30.0, 2.5, SMOKE, 9.0, [0.55, 0.48, 0.40]);
            }
        }
    }

    fn dig_chunk(&mut self, pos: ChunkPos, kind: usize, at: DVec3, rim: &mut Vec<Cell>, chunks: &mut ChunkStreamer) -> usize {
        let c = &CHARGES[kind];
        let Some(chunk) = chunks.chunks.get(&pos).cloned() else { return 0 };
        let grid = chunks.grid;
        let up = at.normalize();
        let salt = mix64(self.planet.seed ^ at.length().to_bits() ^ at.x.to_bits());
        // Near one chunk the grid is flat: three axes are enough.
        let o = grid.chunk_point(pos, 0.5, 0.5, 0.5);
        let axis = |x, y, z| grid.chunk_point(pos, 0.5 + x, 0.5 + y, 0.5 + z) - o;
        let (ax, ay, az) = (axis(1.0, 0.0, 0.0), axis(0.0, 1.0, 0.0), axis(0.0, 0.0, 1.0));
        let mut edits = Vec::new();
        for z in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let v = chunk.get(x, y, z);
                    if v == Voxel::AIR || blast_proof(v.id) {
                        continue;
                    }
                    let d = o + ax * x as f64 + ay * y as f64 + az * z as f64 - at;
                    let rough = (mix64(salt ^ ((x / 3) << 20 | (y / 3) << 10 | z / 3) as u64 ^ pos.x as u64 ^ (pos.y as u64) << 21 ^ (pos.z as u64) << 42) % 1000) as f64 / 1000.0;
                    let edge = c.hole * (0.84 + 0.16 * rough);
                    let r = if kind == arsenal::PIERCER {
                        // A narrow shaft with a room at its end.
                        let deep = -d.dot(up);
                        let side = (d + up * deep).length();
                        let room = (d + up * 24.0).length();
                        if (-2.0..24.0).contains(&deep) && side < 2.6 { 0.0 } else { room }
                    } else {
                        d.length()
                    };
                    let cell = |v: Voxel| (pos, [x as u8, y as u8, z as u8], v);
                    if kind == arsenal::CRYO {
                        let bare = z + 1 < CHUNK_SIZE && chunk.get(x, y, z + 1) == Voxel::AIR;
                        if r < edge && v.is_liquid() {
                            edits.push(cell(Voxel::ICE));
                        } else if r < edge && v.is_solid() && bare && v.id != FROST {
                            edits.push(cell(Voxel { id: FROST, orientation: 0, state_data: 0 }));
                        }
                        continue;
                    }
                    if r < edge {
                        if v.is_liquid() && c.hole < 15.0 {
                            continue;
                        }
                        edits.push(cell(Voxel::AIR));
                        if v.is_solid() && self.wild.debris.len() < MAX_DEBRIS && self.wild.roll() < 30.0 / c.hole.powi(3).max(60.0) {
                            let out = d.normalize_or_zero();
                            let vel = out * (5.0 + self.wild.roll() * c.hole.min(20.0)) + up * (6.0 + self.wild.roll() * 9.0);
                            self.wild.debris.push(Debris { at: at + d, vel, block: Voxel { orientation: 0, state_data: 0, ..v }, age: 0.0, rests: false });
                        }
                    } else if r < edge + 1.6 && v.is_solid() {
                        rim.push(Cell { chunk: pos, xyz: [x as u8, y as u8, z as u8] });
                        let new = match kind {
                            arsenal::NUCLEAR => TRINITITE,
                            arsenal::METEOR | arsenal::COMET if rough > 0.8 => crate::universe::minerals::fallen_ore(self.planet.seed, salt),
                            arsenal::METEOR | arsenal::COMET | arsenal::THERMOBARIC => SCORCHED,
                            _ => continue,
                        };
                        edits.push(cell(Voxel { id: new, orientation: 0, state_data: 0 }));
                    }
                }
            }
        }
        // Water beside the new hole is told by the list of edits.
        chunks.edit_many(&edits).unwrap_or(0)
    }

    fn tick_debris(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let g = self.player_gravity();
        let mut lay = Vec::new();
        let mut debris = std::mem::take(&mut self.wild.debris);
        debris.retain_mut(|d| {
            if d.rests {
                return true;
            }
            let up = d.at.normalize();
            d.age += dt;
            d.vel -= up * g * dt;
            let next = d.at + d.vel * dt;
            if !self.solid_at(chunks, next) {
                d.at = next;
                return d.age < 12.0;
            }
            if d.vel.dot(up) > 0.0 {
                d.vel = -up;
                return true;
            }
            let (pos, xyz) = chunks.grid.cell(d.at);
            let free = chunks.chunks.get(&pos).is_some_and(|c| c.get(xyz[0].into(), xyz[1].into(), xyz[2].into()) == Voxel::AIR);
            if free && d.at.distance(self.astronaut) > 1.6 {
                lay.push((pos, xyz, d.block));
                d.rests = true;
            }
            d.rests
        });
        self.wild.debris = debris;
        for (pos, xyz, block) in lay {
            self.wild.pending.entry(pos).or_default().push((xyz, block));
        }
        0
    }

    /// Every written chunk is lit and meshed anew: the two fullest, four
    /// times a second, leave room for the frames.
    fn write_pending(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let ready: Vec<ChunkPos> = self.wild.grown.keys().filter(|p| chunks.chunks.contains_key(p)).copied().collect();
        for pos in ready {
            let c = &chunks.chunks[&pos];
            let mut cells = self.wild.grown.remove(&pos).expect("just listed");
            cells.retain(|(x, _)| !c.get(x[0].into(), x[1].into(), x[2].into()).is_solid());
            self.wild.pending.entry(pos).or_default().append(&mut cells);
        }
        self.wild.pending_clock += dt;
        if self.wild.pending_clock < 0.25 || self.wild.pending.is_empty() {
            return 0;
        }
        self.wild.pending_clock = 0.0;
        let mut fullest: Vec<(usize, ChunkPos)> = self.wild.pending.iter().map(|(p, c)| (c.len(), *p)).collect();
        fullest.sort_by_key(|f| std::cmp::Reverse(f.0));
        let (mut edits, mut gone) = (Vec::new(), Vec::new());
        for (_, pos) in fullest.into_iter().take(2) {
            let grid = chunks.grid;
            self.wild.debris.retain(|d| !d.rests || grid.cell(d.at).0 != pos);
            for (xyz, v) in self.wild.pending.remove(&pos).expect("just listed") {
                if v == Voxel::AIR && gone.len() < 4 {
                    gone.push(Cell { chunk: pos, xyz });
                }
                edits.push((pos, xyz, v));
            }
        }
        let n = chunks.edit_many(&edits).unwrap_or(0);
        n + self.collapse(chunks, &gone)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::voxel::{chunk::ChunkData, storage::DeltaStore};

    /// A player over a slab of rock sixty metres thick, all loaded.
    pub fn slab(floor: Voxel) -> (Game, ChunkStreamer, DVec3) {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g.party.me = Default::default();
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(std::sync::Arc::new(DeltaStore::in_memory())));
        let ground = DVec3::X * (g.planet.radius_m + 5000.0);
        let mid = s.grid.chunk(ground);
        for x in -3..=3 {
            for y in -3..=3 {
                for z in -3..=3 {
                    let pos = s.grid.offset(mid, [16; 3], [x * 32, y * 32, z * 32]).0;
                    let mut c = ChunkData::empty();
                    if z < 0 {
                        for i in 0..32 * 32 * 32 {
                            c.set(i % 32, i / 32 % 32, i / 1024, floor);
                        }
                    }
                    s.chunks.insert(pos, std::sync::Arc::new(c));
                }
            }
        }
        let top = s.grid.chunk_point(mid, 16.5, 16.5, 0.0);
        g.astronaut = top + top.normalize() * 1.2;
        (g, s, top)
    }

    fn holes(s: &ChunkStreamer, top: DVec3, r: f64) -> usize {
        let n = r as i32;
        let c = Cell::at(s.grid, top - top.normalize() * 0.5);
        (-n..=n).flat_map(|x| (-n..=n).flat_map(move |y| (-n..=0).map(move |z| [x, y, z]))).filter(|d| {
            let (p, x) = s.grid.offset(c.chunk, c.xyz, *d);
            s.chunks.get(&p).is_some_and(|k| k.get(x[0].into(), x[1].into(), x[2].into()) == Voxel::AIR)
        }).count()
    }

    #[test]
    fn every_charge_does_its_own_harm() {
        let mut dug = Vec::new();
        for kind in 0..CHARGES.len() {
            let (mut g, mut s, top) = slab(Voxel::BASALT);
            g.inventory.creative = false;
            g.astronaut += g.astronaut.normalize().any_orthonormal_vector() * (CHARGES[kind].hole + 4.0);
            let started = std::time::Instant::now();
            g.detonate(kind, top, &s);
            let mut worst: f64 = 0.0;
            for _ in 0..300 {
                let t = std::time::Instant::now();
                g.tick_wild(1.0 / 60.0, &mut s);
                g.wild.sparks.clear();
                worst = worst.max(t.elapsed().as_secs_f64() * 1000.0);
            }
            dug.push(holes(&s, top, 44.0));
            println!("CHARGE {} dug {} worst frame {worst:.1} ms, all {:.0} ms, health {:.0}", CHARGES[kind].name, dug[kind], started.elapsed().as_secs_f64() * 1000.0, g.health);
            assert_eq!(g.health < 100.0, CHARGES[kind].harm > 0.0, "{}", CHARGES[kind].name);
        }
        assert!(dug[arsenal::TNT] > 100 && dug[arsenal::BUNDLE] > 2 * dug[arsenal::TNT]);
        assert!(dug[arsenal::CLUSTER] > dug[arsenal::INCENDIARY] && dug[arsenal::PULSE] == 0 && dug[arsenal::CRYO] == 0);
        assert!(dug[arsenal::NUCLEAR] > 8 * dug[arsenal::METEOR] && dug[arsenal::METEOR] > 3 * dug[arsenal::THERMOBARIC]);
    }

    #[test]
    fn a_comet_opens_wild_ground_and_spares_a_wooden_house() {
        for (far, opens) in [(8.0, false), (30.0, true)] {
            let (mut g, mut s, top) = slab(Voxel::BASALT);
            g.environment.airless = false;
            g.inventory.creative = true;
            let up = top.normalize();
            let side = up.any_orthonormal_vector();
            let planks = Voxel { id: crate::voxel::block::PLANKS, orientation: 0, state_data: 0 };
            let house: Vec<_> = (0..5).map(|k| s.grid.cell(top + up * (0.5 + f64::from(k)))).collect();
            for (pos, xyz) in &house {
                s.edit(*pos, *xyz, planks).unwrap();
            }
            let at = top + side * far;
            g.wild_blast(arsenal::COMET, at, &s);
            for _ in 0..600 {
                g.tick_wild(1.0 / 60.0, &mut s);
                g.wild.sparks.clear();
                g.sounds.clear();
            }
            assert!(house.iter().all(|(pos, x)| s.chunks[pos].get(x[0].into(), x[1].into(), x[2].into()) == planks), "{far}");
            assert_eq!(!g.solid_at(&s, at - up * 4.0), opens, "{far}");
        }
    }

    #[test]
    fn a_chest_outlives_the_blast_and_a_thrown_charge_goes_off_by_itself() {
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        g.inventory.creative = true;
        let chest = s.grid.cell(top - top.normalize() * 1.5);
        s.edit(chest.0, chest.1, Voxel { id: crate::voxel::block::CHEST, orientation: 0, state_data: 0 }).unwrap();
        g.inventory.slots[g.inventory.selected] = crate::inventory::Stack { id: arsenal::FIRST, count: 1, wear: 0 };
        g.pitch = -1.4;
        assert_eq!(g.use_arsenal(), Some(true));
        for _ in 0..400 {
            g.tick_wild(1.0 / 60.0, &mut s);
        }
        assert!(g.wild.thrown.is_empty() && holes(&s, top, 9.0) > 60);
        let (p, [x, y, z]) = chest;
        assert_eq!(s.chunks[&p].get(x.into(), y.into(), z.into()).id, crate::voxel::block::CHEST);
    }
}

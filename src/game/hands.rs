//! What the hands are doing: drawing, aiming, kicking, reloading, throwing and
//! eating; and what leaves them: bolts, nets, plasma, grenades.
use super::{blast::{FLAME, SMOKE, VAPOUR}, *};
use crate::{
    compendium::{self as comp, Effect, Stats, K},
    handling::{self, Does, Make},
    simulation::enemies::Enemy,
    voxel::{interaction::raycast, streamer::ChunkStreamer},
};

/// A bolt longer in the air than this is lost.
const MAX_DARTS: usize = 120;
const STUCK_S: f64 = 15.0;
pub const DEATH_S: f64 = 2.6;
/// A full pull of the bow.
const PULL_S: f64 = 0.8;
/// Kind of particle: a hot spark that falls.
const SPARK: f32 = 11.0;

/// Something on its way, or stuck where it hit.
pub struct Dart {
    pub id: u16,
    pub at: DVec3,
    pub vel: DVec3,
    /// From the eye's line to the muzzle; fades as it flies.
    pub aside: DVec3,
    drop: f64,
    damage: f64,
    hit: &'static Stats,
    left: f64,
    /// Seconds it stays where it stuck; 0 while it flies.
    pub stuck: f64,
}

/// The streak of a shot that hits at once.
pub struct Streak {
    pub from: DVec3,
    pub to: DVec3,
    pub left: f64,
    pub wide: f32,
    pub color: [f32; 3],
}

/// The dead, on their way down: the body, its age, and who it faced.
pub struct Fallen {
    pub enemy: Enemy,
    pub age: f64,
    pub faced: DVec3,
}

#[derive(Default)]
pub struct Hands {
    /// The item drawn in the hand; follows the slot after a dip.
    pub shown: u16,
    /// 0 out of sight, 1 up and ready.
    pub raise: f64,
    /// 0 at the hip, 1 at the eye.
    pub aim: f64,
    /// 1 right after a shot, 0 at rest.
    pub kick: f64,
    /// How far the bow is pulled, 0..=1.
    pub pull: f64,
    /// Seconds of reloading left.
    pub reload: f64,
    /// Shots since the last reload, by weapon. Ammunition leaves the backpack
    /// shot by shot, so nothing is lost if this is.
    spent: std::collections::HashMap<u16, u16>,
    /// A blow under way: 0..1 through it, and how long it lasts.
    pub swing: Option<(f64, f64)>,
    /// Which blow of the sequence.
    pub combo: u8,
    combo_left: f64,
    /// Seconds left of a throw, and of a bite with what is eaten.
    pub throw: f64,
    pub eat: (f64, u16),
    /// The view still has to come down this much, radians.
    climb: f64,
    shot: Option<u16>,
    /// Shots to follow through the blocks: weapon, towards, how far.
    traces: Vec<(u16, DVec3, f64)>,
    pub darts: Vec<Dart>,
    pub streaks: Vec<Streak>,
    /// The line of the cable launcher: its far end, seconds left.
    pub cable: Option<(DVec3, f64)>,
    pub fallen: Vec<Fallen>,
    /// Empty cases in the air: place, speed, seconds left.
    pub cases: Vec<(DVec3, DVec3, f64)>,
}

impl Hands {
    pub fn zoom(&self) -> f64 {
        1.0 + (handling::gun(self.shown).map_or(1.0, |g| g.zoom) - 1.0) * self.aim
    }

    /// Looking through a scope.
    pub fn scoped(&self) -> bool {
        self.aim > 0.85 && handling::gun(self.shown).is_some_and(|g| g.zoom >= 3.0)
    }

    /// Shots left and how many it takes.
    pub fn magazine(&self, id: u16) -> Option<(u16, u16)> {
        let g = handling::gun(id)?;
        Some((g.shots.saturating_sub(self.spent.get(&id).copied().unwrap_or(0)), g.shots))
    }

    /// 0..=1 through the reload, 0 when there is none.
    pub fn reloading(&self) -> f64 {
        let whole = handling::gun(self.shown).map_or(1.0, |g| g.reload);
        if self.reload > 0.0 { 1.0 - self.reload / whole } else { 0.0 }
    }

    /// A weapon went off: the magazine, the kick and the view.
    pub(super) fn went_off(&mut self, id: u16) {
        self.shot = Some(id);
    }

    pub fn fell(&mut self, mut enemy: Enemy, faced: DVec3) {
        enemy.windup = 0.0;
        enemy.flash = 0.0;
        if self.fallen.len() < 24 {
            self.fallen.push(Fallen { enemy, age: 0.0, faced });
        }
    }
}

pub fn tint(id: u16) -> [f32; 3] {
    match handling::gun(id).map(|g| g.does) {
        Some(Does::Douse) => [0.65, 0.9, 1.0],
        Some(Does::Bore) => [1.0, 0.45, 0.15],
        _ => match handling::make(id) {
            Make::Ray | Make::RayRifle => [0.35, 0.85, 1.0],
            _ => [1.0, 0.80, 0.42],
        },
    }
}

impl Game {
    /// The id in the selected slot, 0 for bare hands.
    pub fn held_id(&self) -> u16 {
        let s = self.inventory.slots[self.inventory.selected];
        if s.count > 0 { s.id } else { 0 }
    }

    /// Starts the motion of one blow; three in a row differ.
    pub fn swing_arm(&mut self) {
        let h = &mut self.hands;
        h.combo = if h.combo_left > 0.0 { (h.combo + 1) % 3 } else { 0 };
        h.combo_left = 1.3;
        let id = self.inventory.slots[self.inventory.selected].id;
        h.swing = Some((0.0, (crate::tools::attack_delay(id) * 0.85).clamp(0.25, 0.9)));
        self.arm_active = 1.0;
        self.arm_phase = 0.0;
    }

    /// The blow under way: how much of it, and how far through.
    pub fn arm_motion(&self) -> (f64, f64) {
        match self.hands.swing {
            Some((t, _)) => (((1.0 - t) * 5.0).min(1.0), t),
            None => (self.arm_active, self.arm_phase),
        }
    }

    /// The right arm as others see it, -1..=1: a blow, or the kick of a gun.
    pub fn arm_sway(&self) -> f32 {
        let (active, t) = self.arm_motion();
        let kick = if handling::gun(self.hands.shown).is_some() { self.hands.kick } else { 0.0 };
        (active * (t * std::f64::consts::TAU).sin()).max(kick) as f32
    }

    pub fn start_reload(&mut self) {
        let id = self.held_id();
        let Some(g) = handling::gun(id) else { return };
        if self.hands.reload <= 0.0 && self.hands.spent.get(&id).is_some_and(|n| *n > 0) {
            self.hands.reload = g.reload;
            self.hands.pull = 0.0;
            self.sounds.push(crate::audio::Sfx::Switch);
        }
    }

    /// Where a shot seems to leave from.
    pub fn muzzle(&self) -> DVec3 {
        // `directions` names its second vector for the mirrored view.
        let (forward, left, up) = self.directions();
        let hip = 1.0 - self.hands.aim;
        self.eye_position() + forward * 0.9 - left * (0.24 * hip) - up * (0.07 + 0.09 * hip)
    }

    pub(super) fn launch_dart(&mut self, id: u16, speed: f64, drop: f64, damage: f64, reach: f64, hit: &'static Stats) {
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        if self.hands.darts.len() < MAX_DARTS {
            self.hands.darts.push(Dart { id, at: eye, vel: forward * speed, aside: self.muzzle() - eye - forward * 0.9, drop, damage, hit, left: reach, stuck: 0.0 });
        }
    }

    pub(super) fn trace_shot(&mut self, id: u16, flown: f64) {
        self.hands.traces.push((id, self.forward_direction(), flown));
    }

    /// Once a step, after the lights of the frame are cleared. Returns how many
    /// blocks changed.
    pub(super) fn tick_hands(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let held = self.held_id();
        let gun = handling::gun(held);
        let free = self.mode == Mode::Foot && !self.spectator && !self.paused_by_panel() && self.health > 0.0;
        if !free {
            self.input.trigger = false;
            self.input.aim = false;
        }
        let h = &mut self.hands;
        if h.shown != held {
            h.raise -= dt * 8.0;
            (h.reload, h.pull) = (0.0, 0.0);
            if h.raise <= 0.0 {
                h.shown = held;
            }
        } else {
            h.raise = (h.raise + dt * 5.0).min(1.0);
        }
        h.raise = h.raise.max(0.0);
        let aiming = self.input.aim && gun.is_some() && h.reload <= 0.0 && h.shown == held;
        h.aim += (f64::from(u8::from(aiming)) - h.aim) * (1.0 - (-dt * 12.0).exp());
        h.kick *= (-dt * 11.0).exp();
        let down = h.climb * (1.0 - (-dt * 7.0).exp());
        h.climb -= down;
        self.pitch -= down;
        h.throw = (h.throw - dt).max(0.0);
        h.eat.0 = (h.eat.0 - dt).max(0.0);
        h.combo_left = (h.combo_left - dt).max(0.0);
        h.swing = h.swing.map(|(t, s)| (t + dt / s, s)).filter(|s| s.0 < 1.0);
        h.cable = h.cable.map(|(p, left)| (p, left - dt)).filter(|c| c.1 > 0.0);
        h.streaks.retain_mut(|s| {
            s.left -= dt;
            s.left > 0.0
        });
        if h.reload > 0.0 {
            h.reload -= dt;
            if h.reload <= 0.0 {
                h.spent.remove(&held);
                self.sounds.push(crate::audio::Sfx::Click);
            }
        }
        if gun.is_some() && self.hands.raise > 0.6 {
            if handling::make(held) == Make::Bow {
                if self.input.trigger && self.hands.reload <= 0.0 && self.attack_cooldown <= 0.0 {
                    self.hands.pull = (self.hands.pull + dt / PULL_S).min(1.0);
                } else if self.hands.pull > 0.0 {
                    if !self.input.trigger && free && self.hands.pull > 0.25 {
                        self.pull_trigger(chunks);
                    }
                    self.hands.pull = 0.0;
                }
            } else if self.input.trigger {
                self.pull_trigger(chunks);
            }
        }
        let down = self.player_gravity();
        self.hands.cases.retain_mut(|(at, v, left)| {
            *v -= at.normalize() * down * dt;
            *at += *v * dt;
            *left -= dt;
            *left > 0.0
        });
        let changed = self.follow_shots(chunks);
        self.tick_darts(dt, chunks);
        self.tick_fallen(dt);
        changed
    }

    fn pull_trigger(&mut self, chunks: &ChunkStreamer) {
        let (eye, ahead) = (self.eye_position(), self.forward_direction());
        let wall = raycast(eye, ahead, chunks, 200.0).map_or(f64::MAX, |h| h.cell.center(chunks.grid).distance(eye));
        self.try_fire(wall);
    }

    /// Takes the last shot into account: magazine, kick, light, casing.
    pub(super) fn recoil(&mut self) {
        let Some(id) = self.hands.shot.take() else { return };
        let Some(g) = handling::gun(id) else { return };
        let spent = self.hands.spent.entry(id).or_insert(0);
        *spent += 1;
        let empty = *spent >= g.shots;
        self.hands.kick = 1.0;
        let rise = g.kick * 0.055 * (1.0 - 0.4 * self.hands.aim);
        let before = self.pitch;
        self.pitch = (self.pitch + rise).min(1.55);
        self.hands.climb += (self.pitch - before) * 0.75;
        self.camera_kick = (self.camera_kick + g.kick * 0.35).min(1.0);
        let (at, ahead, up) = (self.muzzle(), self.forward_direction(), self.astronaut.normalize());
        let make = handling::make(id);
        if matches!(make, Make::Pistol | Make::Revolver | Make::Rifle | Make::Carbine | Make::Sniper | Make::Shotgun) {
            let puff = self.wild.ball() * 0.3 + ahead * 1.2 + up * 0.4;
            self.wild.spark(at, puff, 0.5, SMOKE, 0.10, [0.55, 0.55, 0.55]);
            if make != Make::Revolver {
                let side = -self.directions().1;
                let v = side * 2.2 + up * 1.8 + self.wild.ball() * 0.4;
                self.hands.cases.push((at - ahead * 0.35, v, 0.8));
            }
        }
        if empty {
            self.start_reload();
        }
    }

    /// Shots that hit at once: the streak, the mark on the block, and what
    /// fire, frost and the mining cannon do there.
    fn follow_shots(&mut self, chunks: &mut ChunkStreamer) -> usize {
        let mut changed = 0;
        for (id, ahead, flown) in std::mem::take(&mut self.hands.traces) {
            let Some(g) = handling::gun(id) else { continue };
            let (eye, from) = (self.eye_position(), self.muzzle());
            let hit = raycast(eye, ahead, chunks, flown + 1.0);
            let to = eye + ahead * flown.min(160.0);
            let make = handling::make(id);
            if make == Make::Flamer {
                for _ in 0..4 {
                    let v = ahead * (11.0 + self.wild.roll() * 4.0) + self.wild.ball() * 1.4;
                    let (kind, color) = if g.does == Does::Ignite { (FLAME, [1.0, 0.55, 0.16]) } else { (VAPOUR, [0.80, 0.93, 1.0]) };
                    self.wild.spark(from + ahead * (0.5 + self.wild.roll()), v, 0.55, kind, 0.30, color);
                }
            } else {
                let (wide, left) = match make {
                    Make::Cannon => (0.10, 0.25),
                    Make::RayRifle => (0.045, 0.20),
                    Make::Ray => (0.030, 0.12),
                    _ => (0.014, 0.05),
                };
                self.hands.streaks.push(Streak { from, to, left, wide, color: tint(id) });
            }
            match g.does {
                Does::Ignite => {
                    if let Some(h) = &hit {
                        self.ignite(chunks, (h.cell.chunk, h.cell.xyz), [1.0, 0.55, 0.16]);
                    }
                    self.wild.gases.spark_at(to, 1.5);
                }
                Does::Douse => self.wild.fires.doused.push((to, 2.5)),
                Does::Bore => {
                    if let Some(h) = hit.as_ref().filter(|h| !super::blast::blast_proof(h.block.id)) {
                        if !self.digging_refused(chunks, h.cell, h.block) && self.finish_break(chunks, h.cell, h.block) {
                            changed += 1;
                        }
                    }
                }
                Does::Nothing => {}
            }
            if let (Some(h), true) = (hit, make != Make::Flamer) {
                let at = eye + ahead * (h.cell.center(chunks.grid).distance(eye) - 0.6);
                self.mark_impact(at, -ahead, h.block);
            }
        }
        changed
    }

    /// Chips in the colour of the block, and sparks off metal.
    fn mark_impact(&mut self, at: DVec3, back: DVec3, block: crate::voxel::block::Voxel) {
        use crate::crafting::Family;
        let metal = block.is_ore() || matches!(crate::crafting::family_of(block.id), Some(Family::Metal | Family::Alloy));
        let color = crate::rendering::scene::voxel_color(block.id);
        for i in 0..if metal { 12 } else { 8 } {
            let v = (back + self.wild.ball() * 0.9) * 2.4 + at.normalize();
            if metal && i > 3 {
                self.wild.spark(at, v * 1.8, 0.4, SPARK, 0.05, [1.0, 0.72, 0.30]);
            } else {
                self.wild.spark(at, v, 0.6, 0.0, 1.0, color);
            }
        }
        self.wild.spark(at, back * 0.6, 0.7, SMOKE, 0.16, color.map(|c| c * 0.5 + 0.25));
        if at.distance(self.astronaut) < 40.0 {
            self.sounds.push(crate::audio::Sfx::Dig(crate::audio::mix::surface_of(block.id)));
        }
    }

    pub(super) fn tick_darts(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let g = self.player_gravity();
        let mut darts = std::mem::take(&mut self.hands.darts);
        darts.retain_mut(|d| {
            if d.stuck > 0.0 {
                d.stuck -= dt;
                return d.stuck > 0.0;
            }
            d.vel -= d.at.normalize() * g * d.drop * dt;
            d.aside *= (-dt * 9.0).exp();
            let speed = d.vel.length();
            let ahead = d.vel / speed.max(1e-6);
            // Half a metre at a time, so that no wall is jumped over.
            let n = (speed * dt / 0.5).ceil().max(1.0);
            let bit = speed * dt / n;
            let wide = d.hit.get(K::Area) > 0.0 || d.hit.get(K::Lure) > 0.0;
            for _ in 0..n as usize {
                let next = d.at + ahead * bit;
                let block = chunks.voxel_at(next, &self.generator, self.planet.radius_m);
                let body = self.enemies.aimed(d.at, ahead, bit);
                let animal = body.is_none().then(|| self.animal_on(d.at, ahead, bit)).flatten();
                let other = (body.is_none() && animal.is_none()).then(|| self.exo.aimed(d.at, ahead, bit)).flatten();
                let struck = body.is_some() || animal.is_some() || other.is_some();
                d.left -= bit;
                if !struck && !block.is_solid() && d.left > 0.0 {
                    d.at = next;
                    continue;
                }
                if block.is_solid() && !struck {
                    self.mark_impact(d.at, -ahead, block);
                }
                if handling::gun(d.id).is_some_and(|g| g.does == Does::Douse) {
                    self.wild.fires.doused.push((d.at, 2.5));
                }
                if wide {
                    self.burst_hit(d.at, d.damage, d.hit, None);
                    self.puff(d.at, d.hit);
                } else if let Some(i) = body {
                    self.hit_enemy(i, d.damage, d.hit);
                } else if let Some(i) = animal {
                    self.hit_animal(i, d.damage, d.hit, self.astronaut);
                } else if let Some((i, _)) = other {
                    self.wound_life(i, d.damage);
                } else if block.is_solid() || d.hit.get(K::Mark) > 0.0 {
                    self.burst_hit(d.at, 0.0, d.hit, Some(0.0));
                }
                // Only what has a point stays in the wall.
                d.stuck = if block.is_solid() && !struck && !wide && d.drop > 0.0 { STUCK_S } else { 0.0 };
                return d.stuck > 0.0;
            }
            let bright = d.drop == 0.0 || d.hit.get(K::Mark) > 0.0;
            if bright {
                self.wild.lights.push((d.at + d.aside, if d.drop == 0.0 { [0.35, 0.8, 1.0] } else { [1.0, 0.45, 0.2] }, 3.0));
                let v = self.wild.ball() * 0.4;
                self.wild.spark(d.at + d.aside, v, 0.35, SPARK, 0.05, if d.drop == 0.0 { [0.4, 0.9, 1.0] } else { [1.0, 0.5, 0.2] });
            }
            true
        });
        // A hit may have thrown something new meanwhile.
        darts.append(&mut self.hands.darts);
        self.hands.darts = darts;
        if self.hands.kick > 0.35 && handling::gun(self.hands.shown).is_some() && !matches!(handling::make(self.hands.shown), Make::Bow | Make::Crossbow | Make::Launcher) {
            // Ahead of the barrel, so that it lights the place and not the gun.
            let at = self.muzzle() + self.forward_direction() * 1.5;
            self.wild.lights.push((at, tint(self.hands.shown), 2.5 * self.hands.kick as f32));
        }
    }

    /// The cloud a grenade leaves: thick for smoke, white for foam, a flash
    /// for light and pulse.
    fn puff(&mut self, at: DVec3, hit: &Stats) {
        let up = at.normalize();
        let size = hit.get(K::Area).max(1.5);
        let (kind, color, life) = if hit.get(K::Hold) > 0.0 {
            (VAPOUR, [0.95, 0.95, 0.90], 2.5)
        } else if hit.get(K::Blind) > 0.0 && size > 7.5 || hit.get(K::Sleep) > 0.0 {
            (SMOKE, [0.55, 0.56, 0.58], 5.0)
        } else {
            self.wild.lights.push((at + up, [0.8, 0.9, 1.0], 30.0));
            (SPARK, [0.7, 0.9, 1.0], 0.7)
        };
        for _ in 0..36 {
            let b = self.wild.ball();
            self.wild.spark(at + b * size * 0.3 + up * 0.5, b * size * 0.45 + up * 0.6, life * (0.6 + 0.4 * self.wild.roll() as f32), kind, size as f32 * 0.22, color);
        }
    }

    fn tick_fallen(&mut self, dt: f64) {
        let mut fallen = std::mem::take(&mut self.hands.fallen);
        fallen.retain_mut(|f| {
            if f.age == 0.0 && crate::simulation::enemies::is_robot(f.enemy.kind) {
                let sp = crate::simulation::enemies::spec(f.enemy.kind);
                let at = f.enemy.position + f.enemy.position.normalize() * f64::from(sp.size) * 0.5;
                for i in 0..34 {
                    let v = self.wild.ball() * 4.0 + at.normalize() * 2.5;
                    if i % 2 == 0 {
                        self.wild.spark(at, v, 0.9, SPARK, 0.05, [1.0, 0.72, 0.30]);
                    } else {
                        self.wild.spark(at, v, 1.3, 0.0, 1.0, sp.color);
                    }
                }
                self.wild.spark(at, at.normalize(), 2.0, SMOKE, 0.5, [0.14, 0.14, 0.15]);
                self.wild.lights.push((at, [1.0, 0.7, 0.3], 12.0));
            }
            f.age += dt;
            f.age < DEATH_S
        });
        self.hands.fallen = fallen;
    }

    /// Shows a bite or a throw of `id`, whatever took it from the hand.
    pub fn show_use(&mut self, id: u16) {
        if handling::make(id) == Make::Bomb {
            self.hands.throw = 0.35;
        } else if crate::tools::nutrition(id).is_some() || comp::effects(id).iter().any(|e| matches!(e, Effect::Use(_))) {
            self.hands.eat = (0.8, id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Stack, simulation::enemies::EnemyKind, voxel::{block::Voxel, chunk::ChunkData, interaction::Cell}};

    fn id(code: &str) -> u16 {
        comp::FIRST + comp::entries().iter().position(|i| i.code == code).expect("in the table") as u16
    }

    /// A room of air with a wall of `wall` from x = 24 on, looking at it.
    fn range(code: &str, wall: u16) -> (Game, ChunkStreamer) {
        let mut g = Game::new(Planet::generate(12, 0), 5);
        let mut chunks = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = chunks.grid.cell(DVec3::X * 1000.5);
        let mut data = ChunkData::empty();
        for x in 24..32 {
            for y in 0..32 {
                for z in 0..32 {
                    data.set(x, y, z, Voxel { id: wall, orientation: 0, state_data: 0 });
                }
            }
        }
        chunks.seed([(pos, data)]);
        g.mode = Mode::Foot;
        g.inventory.slots.fill(Stack::default());
        g.inventory.selected = 0;
        g.inventory.slots[0] = Stack { id: id(code), count: 1, wear: 0 };
        g.environment.battery = 100.0;
        g.environment.airless = false;
        g.astronaut = chunks.grid.chunk_point(pos, 16.5, 16.5, 16.0);
        let to = chunks.grid.chunk_point(pos, 24.5, 16.5, 16.0) - g.eye_position();
        let (east, up, north) = g.basis();
        g.yaw = to.dot(east).atan2(to.dot(north));
        g.pitch = to.normalize().dot(up).asin();
        g.hands.shown = g.held_id();
        g.hands.raise = 1.0;
        (g, chunks)
    }

    fn run(g: &mut Game, chunks: &mut ChunkStreamer, seconds: f64) -> usize {
        let mut changed = 0;
        for _ in 0..(seconds * 60.0) as usize {
            g.attack_cooldown = (g.attack_cooldown - 1.0 / 60.0).max(0.0);
            g.wild.lights.clear();
            changed += g.tick_hands(1.0 / 60.0, chunks);
        }
        changed
    }

    #[test]
    fn a_magazine_empties_reloads_by_itself_and_wastes_nothing() {
        let (mut g, mut chunks) = range("ARM-007", 1);
        g.inventory.slots[3] = Stack { id: 2100, count: 20, wear: 0 };
        let pitch = g.pitch;
        g.input.trigger = true;
        let mut seen = false;
        for _ in 0..600 {
            run(&mut g, &mut chunks, 1.0 / 60.0);
            if g.hands.reload > 0.0 {
                seen = true;
                break;
            }
        }
        assert!(seen && g.hands.kick > 0.5);
        assert_eq!(g.inventory.slots[3].count, 14, "six chambers, six rounds");
        assert!(g.pitch > pitch, "it jumps");
        g.input.trigger = false;
        run(&mut g, &mut chunks, 2.0);
        assert_eq!(g.hands.magazine(g.held_id()), Some((6, 6)));
        assert_eq!(g.inventory.slots[3].count, 14);
        assert!((g.pitch - pitch).abs() < 0.08, "and comes back");
    }

    #[test]
    fn the_bow_shoots_on_release_and_harder_when_pulled_longer() {
        let shot = |seconds: f64| {
            let (mut g, mut chunks) = range("ARM-004", 1);
            g.inventory.slots[3] = Stack { id: 2103, count: 2, wear: 0 };
            g.input.trigger = true;
            run(&mut g, &mut chunks, seconds);
            assert!(g.hands.darts.is_empty());
            g.input.trigger = false;
            run(&mut g, &mut chunks, 1.0 / 60.0);
            assert_eq!(g.inventory.slots[3].count, 1);
            let speed = g.hands.darts[0].vel.length();
            run(&mut g, &mut chunks, 1.0);
            assert!(g.hands.darts[0].stuck > 0.0, "stays in the wall");
            run(&mut g, &mut chunks, STUCK_S);
            assert!(g.hands.darts.is_empty());
            speed
        };
        assert!(shot(1.0) > shot(0.4) * 1.3);
    }

    #[test]
    fn a_bolt_hits_what_stands_before_the_wall_and_leaves_a_body() {
        let (mut g, mut chunks) = range("ARM-019", 1);
        let at = g.eye_position() + g.forward_direction() * 5.0 - g.astronaut.normalize() * 0.4;
        g.enemies.spawn(EnemyKind::ScoutDrone, at);
        g.enemies.items[0].health = 1.0;
        g.input.trigger = true;
        run(&mut g, &mut chunks, 1.0 / 60.0);
        assert_eq!(g.enemies.items.len(), 1, "it takes time to get there");
        g.input.trigger = false;
        run(&mut g, &mut chunks, 0.3);
        assert!(g.enemies.items.is_empty());
        assert_eq!(g.hands.fallen.len(), 1);
        run(&mut g, &mut chunks, DEATH_S + 0.1);
        assert!(g.hands.fallen.is_empty());
    }

    #[test]
    fn fire_lights_wood_and_not_stone_and_the_cannon_opens_a_way() {
        for (wall, burns) in [(crate::voxel::block::PLANKS, true), (1, false)] {
            let (mut g, mut chunks) = range("ARM-015", wall);
            g.inventory.slots[3] = Stack { id: 2645, count: 50, wear: 0 };
            g.input.trigger = true;
            run(&mut g, &mut chunks, 0.3);
            assert_eq!(g.wild.fires.len() > 0, burns, "{wall}");
        }
        let (mut g, mut chunks) = range("ARM-023", 1);
        g.input.trigger = true;
        assert_eq!(run(&mut g, &mut chunks, 1.0 / 60.0), 1);
        let (pos, _) = chunks.grid.cell(DVec3::X * 1000.5);
        let gone = 8 * 32 * 32 - chunks.chunks[&pos].voxels().iter().filter(|v| v.is_solid()).count();
        assert_eq!(gone, 18);
    }

    #[test]
    fn a_grenade_falls_in_an_arc_and_bursts_where_it_lands() {
        let (mut g, mut chunks) = range("ARM-026", 1);
        let at = g.eye_position() + g.forward_direction() * 6.5;
        g.enemies.spawn(EnemyKind::Wolf, at - at.normalize() * 1.5);
        assert_eq!(g.use_compendium(), Some(true));
        assert_eq!((g.hands.darts.len(), g.held_id()), (1, 0));
        assert!(g.enemies.items[0].disengage <= 0.0);
        run(&mut g, &mut chunks, 2.0);
        assert!(g.hands.darts.is_empty());
        assert!(g.enemies.items[0].disengage > 0.0, "blinded");
    }

    #[test]
    fn drills_go_deep_hammers_go_wide_and_saws_take_the_tree() {
        for (code, want) in [("FER-005", 2), ("FER-008", 4), ("FER-014", 9), ("FER-002", 1)] {
            let (mut g, mut chunks) = range(code, 1);
            let hit = raycast(g.eye_position(), g.forward_direction(), &chunks, 20.0).expect("the wall");
            assert!(g.finish_break(&mut chunks, hit.cell, hit.block));
            let left = chunks.chunks[&hit.cell.chunk].voxels().iter().filter(|v| v.is_solid()).count();
            assert_eq!(8 * 32 * 32 - left, want, "{code}");
            assert_eq!(usize::from(g.inventory.slots[0].wear), want, "{code}: each block wears it");
        }
        let (mut g, mut chunks) = range("FER-024", 0);
        let (pos, _) = chunks.grid.cell(DVec3::X * 1000.5);
        let mut data = ChunkData::empty();
        for z in 10..16 {
            data.set(20, 16, z, Voxel { id: crate::universe::vegetation::BARK, orientation: 0, state_data: 0 });
        }
        for (x, y) in (19..22).flat_map(|x| (15..18).map(move |y| (x, y))) {
            data.set(x, y, 16, Voxel { id: crate::universe::vegetation::FOLIAGE, orientation: 0, state_data: 0 });
        }
        chunks.seed([(pos, data)]);
        let cell = Cell { chunk: pos, xyz: [20, 16, 10] };
        let bark = Voxel { id: crate::universe::vegetation::BARK, orientation: 0, state_data: 0 };
        assert!(g.finish_break(&mut chunks, cell, bark));
        assert!(chunks.chunks[&pos].voxels().iter().all(|v| !v.is_solid()));
        assert_eq!(g.falling_trees.len(), 1);
    }
}

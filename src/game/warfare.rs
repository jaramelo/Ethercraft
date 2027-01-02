//! What flies and goes off where it hits: missiles of the player, shells of
//! the war spiders, bombs of a volcano. And the blood of giants, which all of
//! them draw.
use super::{blast::{CLOUD, FLAME, SMOKE, VAPOUR}, *};
use crate::{
    arsenal,
    audio::mix::Clip,
    simulation::{colossus::State, enemies::{is_war_spider, spec, EnemyKind, MAX_ENEMIES}},
    voxel::{interaction::Cell, streamer::ChunkStreamer},
};

const LAUNCH: &[Clip] = &[Clip::File("monsters/mobs_fireball.ogg")];
const MAX_ROCKETS: usize = 64;
const MAX_POOLS: usize = 24;
const POOL_S: f64 = 120.0;
/// Farther than this a spider does not open fire on a giant.
const SIEGE_M: f64 = 130.0;
/// Particle that falls as a drop.
const DROP: f32 = 0.0;
pub const BLOOD: [f32; 3] = [0.62, 0.02, 0.05];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    Charge(usize),
    Fire,
    Frost,
}

#[derive(Clone, Copy, Debug)]
pub struct Rocket {
    pub load: Load,
    pub at: DVec3,
    pub vel: DVec3,
    /// Share of the gravity it feels.
    pub drop: f64,
    /// Metres it still flies.
    pub left: f64,
    /// Radians a second it turns towards its target.
    pub turn: f64,
    /// Of the player. The others never dig where somebody built.
    pub mine: bool,
}

pub struct Pool {
    pub at: DVec3,
    pub radius: f64,
    pub left: f64,
}

#[derive(Default)]
pub struct War {
    pub rockets: Vec<Rocket>,
    pub pools: Vec<Pool>,
    /// Fresh wounds of giants: place and how much they bleed.
    wounds: Vec<(DVec3, f64)>,
    /// Kind of missile the launcher takes first.
    loaded: usize,
    /// Seconds left of a shower of comets somebody called.
    pub comets: f64,
    pub eruption: super::eruptions::Awake,
}

impl Game {
    pub(super) fn send_rocket(&mut self, r: Rocket) {
        if self.war.rockets.len() < MAX_ROCKETS {
            self.war.rockets.push(r);
        }
    }

    /// Left click with the launcher.
    pub(super) fn fire_missile(&mut self) -> bool {
        if self.mode != Mode::Foot || self.attack_cooldown > 0.0 || self.war.rockets.len() >= MAX_ROCKETS {
            return true;
        }
        let mut k = self.war.loaded;
        if !self.inventory.creative {
            let slot = |k: usize| self.inventory.slots.iter().position(|s| s.count > 0 && s.id == arsenal::MISSILE_FIRST + k as u16);
            let Some((found, i)) = std::iter::once(k).chain(0..arsenal::MISSILES.len()).find_map(|k| slot(k).map(|i| (k, i))) else {
                self.chat.print("Sem mísseis na mochila.");
                self.sounds.push(crate::audio::Sfx::Cancel);
                self.attack_cooldown = 0.5;
                return true;
            };
            k = found;
            let s = &mut self.inventory.slots[i];
            s.count -= 1;
            if s.count == 0 {
                *s = Default::default();
            }
        }
        let ahead = self.forward_direction();
        let at = self.eye_position() + ahead * 1.2;
        self.send_rocket(Rocket { load: Load::Charge(arsenal::MISSILES[k].1), at, vel: ahead * 46.0, drop: 0.04, left: 320.0, turn: 1.5, mine: true });
        // The blast out of the back of the tube.
        for _ in 0..14 {
            let v = ahead * -5.0 + self.wild.ball() * 1.5;
            self.wild.spark(at - ahead * 1.8, v, 1.0, SMOKE, 0.35, [0.6, 0.6, 0.6]);
        }
        self.attack_cooldown = 0.55;
        self.hands.went_off(arsenal::LAUNCHER);
        self.sounds.push(crate::audio::Sfx::Fire);
        true
    }

    /// Right click with something of this module in the hand. True when one
    /// of them is spent.
    pub(super) fn use_war_item(&mut self, id: u16) -> Option<bool> {
        Some(match id {
            arsenal::LAUNCHER => false,
            arsenal::BLOOD => {
                self.health = (self.health + 40.0).min(100.0);
                self.stamina = 100.0;
                self.environment.dose_msv += 4.0;
                self.sounds.push(crate::audio::Sfx::Confirm);
                self.chat.print("O sangue do colosso fecha suas feridas. Ele também irradia: +4 mSv.");
                true
            }
            arsenal::COMETS => {
                let said = self.call_comets();
                self.chat.print(said);
                true
            }
            arsenal::VOLCANO => {
                let said = self.plant_volcano();
                self.chat.print(said);
                true
            }
            _ => {
                if let Some(k) = id.checked_sub(arsenal::SPIDER_FIRST).map(usize::from).filter(|k| *k < arsenal::SPIDERS.len()) {
                    let said = self.call_spider(k);
                    self.chat.print(said);
                    return Some(true);
                }
                let k = id.checked_sub(arsenal::MISSILE_FIRST).map(usize::from).filter(|k| *k < arsenal::MISSILES.len())?;
                self.war.loaded = k;
                self.sounds.push(crate::audio::Sfx::Switch);
                self.chat.print(format!("Lança-mísseis carregado com: {}.", arsenal::MISSILES[k].0));
                false
            }
        })
    }

    pub fn call_spider(&mut self, k: usize) -> String {
        let kind = arsenal::SPIDERS[k.min(3)];
        if self.enemies.items.len() >= MAX_ENEMIES {
            return "Já há inimigos demais por perto. Use /limpar_inimigos.".into();
        }
        let at = self.spot_ahead(16.0);
        self.enemies.spawn(kind, at);
        let idle = self.inventory.creative && !self.creative_mobs;
        format!("{} a 16 m.{}", spec(kind).name, if idle { " No criativo ela só ataca colossos; /regra inimigos on faz ela atacar você." } else { "" })
    }

    pub fn call_comets(&mut self) -> String {
        if self.mode == Mode::Mothership || self.altitude() > 3000.0 {
            return "Os cometas só caem perto do chão de um planeta.".into();
        }
        self.war.comets = 40.0;
        self.vesper.announce("comets", crate::vesper::Mood::Warn, "Fragmentos de cometa na atmosfera! Quarenta segundos de impactos: cada um explode, abre cratera e acende o que queima.".to_owned());
        "Chuva de cometas a caminho.".into()
    }

    /// A war spider lets go of what it carries.
    pub(super) fn spider_fires(&mut self, kind: EnemyKind, from: DVec3, to: DVec3) {
        let up = from.normalize();
        let size = f64::from(spec(kind).size);
        let flat = to - from;
        let flat = (flat - up * flat.dot(up)).normalize_or_zero();
        let at = from + up * size * 0.95 + flat * size * 0.55;
        let way = to - at;
        let (d, dir) = (way.length(), way.normalize_or_zero());
        let g = self.player_gravity();
        let shell = Load::Charge(arsenal::SHELL);
        match kind {
            EnemyKind::SpiderMissile => {
                let side = flat.cross(up);
                for k in -1..=1 {
                    let vel = (dir + up * 0.55 + side * 0.35 * f64::from(k)).normalize() * 17.0;
                    self.send_rocket(Rocket { load: shell, at: at + side * 0.3 * f64::from(k), vel, drop: 0.0, left: 150.0, turn: 2.6, mine: false });
                }
            }
            EnemyKind::SpiderFlame => {
                for _ in 0..12 {
                    let vel = dir * (11.0 + 3.0 * self.wild.roll()) + self.wild.ball() * 1.8;
                    self.send_rocket(Rocket { load: Load::Fire, at, vel, drop: 0.15, left: 11.0, turn: 0.0, mine: false });
                }
            }
            EnemyKind::SpiderCryo => self.send_rocket(Rocket { load: Load::Frost, at, vel: dir * 26.0, drop: 0.0, left: 150.0, turn: 0.3, mine: false }),
            _ => {
                let vel = dir * 36.0 + up * (0.25 * g * d / 36.0);
                self.send_rocket(Rocket { load: shell, at, vel, drop: 0.5, left: 200.0, turn: 0.0, mine: false });
            }
        }
        for _ in 0..8 {
            let v = dir * 3.0 + self.wild.ball() * 1.5;
            self.wild.spark(at, v, 0.8, SMOKE, 0.3, [0.45, 0.45, 0.47]);
        }
        self.wild.lights.push((at, [1.0, 0.6, 0.25], 10.0));
        if let Some(sound) = self.sound_at(LAUNCH, 0.8, at, 60.0) {
            self.sounds.push(sound);
        }
    }

    pub(super) fn tick_war(&mut self, dt: f64, chunks: &ChunkStreamer) {
        self.besiege();
        self.tick_rockets(dt, chunks);
        self.tick_blood(dt, chunks);
    }

    /// Spiders with no prey turn on the giants.
    fn besiege(&mut self) {
        if self.colossi.is_empty() {
            return;
        }
        for i in 0..self.enemies.items.len() {
            let e = &self.enemies.items[i];
            if !is_war_spider(e.kind) || e.remote.is_some() || e.cooldown > 0.0 || e.windup > 0.0 || e.chase > 0.0 {
                continue;
            }
            let (kind, from) = (e.kind, e.position);
            let reach = if kind == EnemyKind::SpiderFlame { 12.0 } else { SIEGE_M };
            // At the height of a leg, over the swells of the ground.
            let eye = from + from.normalize() * 8.0;
            let alive = self.colossi.iter().filter(|c| !matches!(c.state, State::Dead(_)));
            let parts = alive.flat_map(|c| &c.parts).map(|p| p.frame.world(p.frame.local(eye).clamp(p.lo.as_dvec3() + 0.5, p.hi.as_dvec3() - 0.5)));
            let near = parts.map(|p| (p.distance(from), p)).min_by(|a, b| a.0.total_cmp(&b.0));
            self.enemies.items[i].cooldown = 0.5;
            if let Some((_, to)) = near.filter(|n| n.0 < reach) {
                self.enemies.items[i].cooldown = 2.4;
                self.spider_fires(kind, from, to);
            }
        }
    }

    /// Where a rocket that turns is going.
    fn quarry(&self, r: &Rocket, ahead: DVec3) -> Option<DVec3> {
        if r.turn == 0.0 {
            return None;
        }
        let seen = |p: DVec3, least: f64| ((p - r.at).normalize_or_zero().dot(ahead) > least).then_some(p);
        if !r.mine {
            return (!self.inventory.creative || self.creative_mobs).then(|| seen(self.astronaut, 0.0)).flatten();
        }
        let bodies = self.enemies.items.iter().map(|e| e.position + e.position.normalize() * f64::from(spec(e.kind).size) * 0.5);
        bodies.filter(|p| p.distance(r.at) < 90.0).filter_map(|p| seen(p, 0.95)).min_by(|a, b| a.distance(r.at).total_cmp(&b.distance(r.at)))
    }

    fn tick_rockets(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let g = self.player_gravity();
        let mut rockets = std::mem::take(&mut self.war.rockets);
        rockets.retain_mut(|r| {
            r.vel -= r.at.normalize() * g * r.drop * dt;
            let speed = r.vel.length().max(1e-6);
            let mut ahead = r.vel / speed;
            if let Some(to) = self.quarry(r, ahead) {
                ahead = (ahead + (to - r.at).normalize_or_zero() * r.turn * dt).normalize();
                r.vel = ahead * speed;
            }
            let n = (speed * dt / 0.5).ceil().max(1.0);
            let bit = speed * dt / n;
            for _ in 0..n as usize {
                let next = r.at + ahead * bit;
                r.left -= bit;
                if r.left <= 0.0 || self.solid_at(chunks, next) || self.meets_body(r, ahead, bit) {
                    self.lands(r, chunks);
                    return false;
                }
                r.at = next;
            }
            let (kind, size, life, color, light) = match r.load {
                Load::Fire => (FLAME, 0.55, 0.5, [1.0, 0.5, 0.14], 2.0),
                Load::Frost => (VAPOUR, 0.35, 0.7, [0.7, 0.9, 1.0], 3.0),
                Load::Charge(arsenal::LAVA) => (FLAME, 0.9, 0.8, [1.0, 0.42, 0.10], 8.0),
                Load::Charge(_) => (FLAME, 0.28, 0.25, [1.0, 0.65, 0.25], 4.0),
            };
            self.wild.spark(r.at - ahead * 0.5, ahead * -2.0, life, kind, size, color);
            if matches!(r.load, Load::Charge(_)) {
                let v = self.wild.ball() * 0.4;
                self.wild.spark(r.at - ahead * 0.8, v, 1.6, SMOKE, 0.28, [0.55, 0.55, 0.56]);
            }
            self.wild.lights.push((r.at, color, light));
            true
        });
        rockets.append(&mut self.war.rockets);
        self.war.rockets = rockets;
    }

    fn meets_body(&self, r: &Rocket, ahead: DVec3, bit: f64) -> bool {
        if self.colossi.iter().any(|c| c.aimed(r.at, ahead, bit + 0.1).is_some()) {
            return true;
        }
        if r.mine {
            return self.enemies.aimed(r.at, ahead, bit).is_some() || self.animal_on(r.at, ahead, bit).is_some();
        }
        self.mode == Mode::Foot && !self.spectator && self.astronaut.distance(r.at) < 1.1
    }

    fn lands(&mut self, r: &Rocket, chunks: &ChunkStreamer) {
        let (at, up) = (r.at, r.at.normalize());
        let near = self.astronaut.distance(at);
        match r.load {
            Load::Charge(kind) if r.mine => self.detonate(kind, at, chunks),
            Load::Charge(kind) => {
                self.wild_blast(kind, at, chunks);
                if kind == arsenal::LAVA && self.party.leads() {
                    // The rock that comes down still gives off its sulfur.
                    self.wild.gases.pour(chunks, at + up, 16, 3.0);
                    if self.wild.roll() < 0.3 && near < 120.0 {
                        self.drops.spawn(crate::fabrication::el::S, 1, at + up, up * 3.0);
                    }
                }
            }
            Load::Fire => {
                self.wild.gases.spark_at(at, 1.5);
                if self.party.leads() {
                    self.wild.fires.rain(at, 1.5, 2, false, true);
                }
                if near < 1.8 {
                    self.suffer(3.0, Some(0));
                }
            }
            Load::Frost => {
                self.wild.fires.doused.push((at, 4.0));
                for _ in 0..24 {
                    let b = self.wild.ball();
                    self.wild.spark(at + b, b * 4.0 + up, 1.4, VAPOUR, 0.8, [0.75, 0.92, 1.0]);
                }
                if near < 4.0 && self.mode == Mode::Foot && !self.inventory.creative {
                    self.suffer(9.0, Some(1));
                    self.foot_velocity *= 0.2;
                    self.environment.battery = (self.environment.battery - 8.0).max(0.0);
                }
            }
        }
    }

    // —— Blood ——

    pub(super) fn bleed(&mut self, at: DVec3, much: f64) {
        if self.war.wounds.len() < 16 {
            self.war.wounds.push((at, much));
        }
    }

    fn tick_blood(&mut self, dt: f64, chunks: &ChunkStreamer) {
        // Open holes go on dripping while the giant lives.
        for i in 0..self.colossi.len() {
            let c = &self.colossi[i];
            if matches!(c.state, State::Dead(_)) || self.wild.roll() > dt * 8.0 {
                continue;
            }
            let holes: Vec<DVec3> = c.parts.iter().flat_map(|p| p.holes.iter().map(|(q, _)| p.frame.world(*q))).filter(|q| q.distance(self.astronaut) < 400.0).collect();
            if !holes.is_empty() {
                let q = holes[(self.wild.roll() * holes.len() as f64) as usize % holes.len()];
                self.bleed(q, 0.2);
            }
        }
        for (at, much) in std::mem::take(&mut self.war.wounds) {
            let up = at.normalize();
            for _ in 0..(6.0 + much * 9.0).min(60.0) as u32 {
                let b = self.wild.ball();
                let v = b * (2.0 + much * 1.5) + up * (1.5 + much);
                self.wild.spark(at + b * 0.4, v, 2.2, DROP, (0.10 + 0.03 * much) as f32, BLOOD);
            }
            let floor = chunks.ground_below(up, at.length(), &self.generator, self.planet.radius_m);
            let pool = up * floor;
            let size = (0.8 + 0.9 * much).min(7.0);
            match self.war.pools.iter_mut().find(|p| p.at.distance(pool) < p.radius.max(1.5)) {
                Some(p) => (p.radius, p.left) = ((p.radius.powi(2) + 0.25 * size * size).sqrt().clamp(size, 9.0), POOL_S),
                None => {
                    if self.war.pools.len() >= MAX_POOLS {
                        self.war.pools.remove(0);
                    }
                    self.war.pools.push(Pool { at: pool, radius: size, left: POOL_S });
                }
            }
            if much >= 1.0 && self.party.leads() {
                self.drops.spawn(arsenal::BLOOD, (much / 3.0).ceil() as u32, pool + up, up * 2.0);
            }
        }
        let (feet, foot) = (self.feet(), self.mode == Mode::Foot);
        let mut bathed = false;
        let mut lit = Vec::new();
        let fires = &self.wild.fires;
        self.war.pools.retain_mut(|p| {
            p.left -= dt;
            let up = p.at.normalize();
            bathed |= foot && feet.distance(p.at) < p.radius && (feet - p.at).dot(up).abs() < 1.5;
            let under = Cell::at(chunks.grid, p.at - up * 0.5);
            if fires.contains(&(under.chunk, under.xyz)) {
                lit.push((p.at, p.radius));
                return false;
            }
            p.left > 0.0
        });
        for (at, r) in lit {
            self.burn_blood(at, r);
        }
        if bathed && !self.inventory.creative && self.health > 0.0 {
            self.health = (self.health + 4.0 * dt).min(100.0);
            self.environment.dose_msv += 0.25 * dt;
        }
    }

    /// A pool goes up in flames: it burns on any ground.
    fn burn_blood(&mut self, at: DVec3, radius: f64) {
        let up = at.normalize();
        self.wild.fires.rain(at + up, radius, (radius * radius * 2.0) as u32 + 4, true, true);
        for _ in 0..20 {
            let b = self.wild.ball();
            self.wild.spark(at + b * radius, up * 5.0 + b, 1.1, CLOUD, 0.8, [1.0, 0.25, 0.10]);
        }
    }

    pub(super) fn light_blood(&mut self, at: DVec3, reach: f64) {
        let (lit, rest) = std::mem::take(&mut self.war.pools).into_iter().partition::<Vec<_>, _>(|p| p.at.distance(at) < reach + p.radius);
        self.war.pools = rest;
        for p in lit {
            self.burn_blood(p.at, p.radius);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::blast::tests::slab, *};
    use crate::{inventory::Stack, voxel::block::Voxel};

    fn run(g: &mut Game, s: &mut ChunkStreamer, frames: usize) {
        for _ in 0..frames {
            g.tick_wild(1.0 / 60.0, s);
            g.attack_cooldown = 0.0;
            g.wild.sparks.clear();
            g.sounds.clear();
        }
    }

    #[test]
    fn a_missile_is_spent_flies_and_breaks_a_spider() {
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        g.inventory.creative = false;
        g.inventory.slots.fill(Stack::default());
        g.inventory.slots[g.inventory.selected] = Stack { id: arsenal::LAUNCHER, count: 1, wear: 0 };
        assert!(g.try_fire(200.0) && g.war.rockets.is_empty(), "no missile, no shot");
        g.attack_cooldown = 0.0;
        let pack = (g.inventory.selected + 1) % g.inventory.slots.len();
        g.inventory.slots[pack] = Stack { id: arsenal::MISSILE_FIRST, count: 2, wear: 0 };
        let up = top.normalize();
        g.enemies.spawn(EnemyKind::SpiderCannon, top + g.forward_direction() * 25.0 + up * 0.2);
        let (e, u, n) = g.basis();
        let to = (g.enemies.items[0].position + up * 1.2 - g.eye_position()).normalize();
        (g.yaw, g.pitch) = (to.dot(e).atan2(to.dot(n)), to.dot(u).asin());
        assert!(g.try_fire(200.0) && g.war.rockets.len() == 1 && g.inventory.slots[pack].count == 1);
        let flying = g.war.rockets[0];
        g.war.rockets.resize(MAX_ROCKETS, flying);
        g.attack_cooldown = 0.0;
        assert!(g.try_fire(200.0) && g.inventory.slots[pack].count == 1, "a full sky spends nothing");
        g.war.rockets.truncate(1);
        let health = g.enemies.items[0].health;
        run(&mut g, &mut s, 90);
        assert!(g.war.rockets.is_empty());
        assert!(g.enemies.items.is_empty() || g.enemies.items[0].health < health - 30.0);
    }

    #[test]
    fn every_spider_hurts_with_its_own_weapon() {
        for kind in arsenal::SPIDERS {
            let (mut g, mut s, top) = slab(Voxel::BASALT);
            g.inventory.creative = false;
            let side = top.normalize().any_orthonormal_vector();
            g.spider_fires(kind, top + side * 9.0, g.astronaut);
            run(&mut g, &mut s, 150);
            assert!(g.health < 100.0 && g.war.rockets.is_empty(), "{kind:?} {}", g.health);
        }
    }

    #[test]
    fn spiders_wound_a_giant_it_bleeds_and_the_blood_burns() {
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        g.inventory.creative = true;
        g.environment.airless = false;
        let side = top.normalize().any_orthonormal_vector();
        g.colossi.push(crate::simulation::colossus::Colossus::new(crate::simulation::colossus::KINDS[0], 1, top + side * 60.0, -side, g.planet.radius_m));
        g.call_spider(0);
        g.enemies.items[0].cooldown = 0.0;
        run(&mut g, &mut s, 240);
        assert!(g.colossi[0].parts.iter().any(|p| !p.holes.is_empty()), "the shell hits the giant");
        assert!(!g.war.pools.is_empty(), "and it bleeds");
        g.war.pools.clear();
        let at = g.astronaut;
        g.bleed(at, 3.0);
        run(&mut g, &mut s, 2);
        assert!(!g.war.pools.is_empty() && g.drops.items.iter().any(|d| d.id == arsenal::BLOOD));
        g.light_blood(at, 6.0);
        assert!(g.war.pools.iter().all(|p| p.at.distance(at) > 5.0));
        run(&mut g, &mut s, 5);
        assert!(g.wild.fires.len() > 0, "blood burns on bare rock");
    }
}

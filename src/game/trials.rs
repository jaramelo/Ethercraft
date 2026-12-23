//! Challenges the player asks for: a ruin's chest, or raiders at a village.
use super::*;
use crate::{
    core::seed::{mix64, spatial_seed, unit_float},
    simulation::enemies::EnemyKind as K,
    voxel::interaction::Cell,
};

/// A finished chest challenge can be repeated after this long.
const REST_S: f64 = 1800.0;
const LEAVE_M: f64 = 40.0;
const AT_ONCE: usize = 3;
const RUIN: [K; 3] = [K::ScrapHound, K::ScoutDrone, K::Spider];
const RAID: [K; 3] = [K::Wolf, K::SandStalker, K::Ogre];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Prize {
    Chest { hard: bool },
    Village,
}

#[derive(Clone, Debug)]
pub struct Trial {
    key: u64,
    center: DVec3,
    /// Still to come out.
    pub waiting: u32,
    timer: f64,
    tries: u32,
    prize: Prize,
}

impl Game {
    fn dismiss_challengers(&mut self) {
        use crate::net::proto::{Deed, MobId};
        let kept_elsewhere = self.enemies.items.iter().filter(|e| e.trial).filter_map(|e| Some((e.remote?.owner, Deed::Gone(MobId::Enemy(e.uid)))));
        self.party.deeds.extend(kept_elsewhere);
        self.enemies.items.retain(|e| !e.trial);
    }

    /// Crouched click on a ruin's chest. A crystal in hand buys the harder one.
    pub fn start_trial(&mut self, cell: Cell, center: DVec3) -> bool {
        if self.inventory.creative || self.trial.is_some() {
            return false;
        }
        let key = spatial_seed(self.planet.seed, 0x5452_4941, cell.chunk.x, cell.chunk.y, cell.chunk.z * 32_768 + i64::from(cell.xyz[0]) * 1024 + i64::from(cell.xyz[1]) * 32 + i64::from(cell.xyz[2]));
        let clock = self.world_clock();
        self.progress.trials.retain(|(_, won)| clock - won < REST_S);
        if let Some((_, won)) = self.progress.trials.iter().find(|(k, _)| *k == key) {
            let left = ((REST_S - (clock - won)) / 60.0).ceil();
            self.vesper.announce("trial_rest", crate::vesper::Mood::Info, format!("Esta provação volta em {left:.0} min."));
            return false;
        }
        let held = self.inventory.slots[self.inventory.selected];
        let hard = held.count > 0 && held.id == crate::tools::CRYSTAL && self.inventory.consume_selected();
        self.begin(key, center, if hard { 10 } else { 6 }, Prize::Chest { hard });
        true
    }

    /// The village here, if it can be raided now.
    pub(super) fn raid_site(&self) -> Option<u64> {
        let clock = self.world_clock();
        self.villagers.site().filter(|s| {
            !self.inventory.creative && self.trial.is_none() && !crate::simulation::villagers::grateful(&self.progress.villages, *s, clock)
        })
    }

    /// Crouched F with empty hands beside a villager.
    pub(super) fn start_raid(&mut self, center: DVec3) -> bool {
        use crate::preferences::Difficulty as D;
        let Some(site) = self.raid_site() else { return false };
        let waves = match self.difficulty { D::Explorer => 2, D::Survivor => 3, D::Hard => 4 };
        self.begin(site, center, waves * AT_ONCE as u32, Prize::Village);
        true
    }

    fn begin(&mut self, key: u64, center: DVec3, waiting: u32, prize: Prize) {
        self.trial = Some(Trial { key, center, waiting, timer: 3.0, tries: 0, prize });
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.vesper.announce("trial", crate::vesper::Mood::Warn, format!("Lá vêm {waiting} inimigos! Afaste-se {LEAVE_M:.0} m para desistir."));
    }

    /// Foes of the running challenge, out and waiting.
    pub fn trial_left(&self) -> Option<u32> {
        let out = self.enemies.items.iter().filter(|e| e.trial).count() as u32;
        self.trial.as_ref().map(|t| t.waiting + out)
    }

    pub(super) fn tick_trial(&mut self, dt: f64, stream: &ChunkStreamer) {
        let Some(mut t) = self.trial.take() else { return };
        if self.mode != Mode::Foot || self.inventory.creative || self.health <= 0.0 || t.center.distance(self.astronaut) > LEAVE_M {
            self.dismiss_challengers();
            self.vesper.announce("trial_lost", crate::vesper::Mood::Info, "Provação abandonada. Dá para tentar de novo.");
            return;
        }
        let out = self.enemies.items.iter().filter(|e| e.trial).count();
        if t.waiting == 0 && out == 0 {
            self.win(&t);
            return;
        }
        t.timer -= dt;
        // Raiders come wave by wave; the ruin keeps sending one more.
        let room = if t.prize == Prize::Village { out == 0 || t.waiting as usize % AT_ONCE != 0 } else { out < AT_ONCE };
        if t.waiting > 0 && t.timer <= 0.0 && room {
            t.timer = 1.5;
            t.tries += 1;
            let roll = mix64(t.key ^ u64::from(t.tries) ^ self.environment.time_s.to_bits());
            if let Some(at) = self.arena_spot(&t, roll, stream) {
                let hard = t.prize == (Prize::Chest { hard: true });
                let list = if t.prize == Prize::Village { RAID } else { RUIN };
                let kind = if hard && t.waiting == 1 { K::Guardian } else { list[(roll >> 40) as usize % 3] };
                self.enemies.spawn(kind, at);
                self.enemies.items.last_mut().expect("just pushed").trial = true;
                t.waiting -= 1;
                t.tries = 0;
                if self.feedback_bursts.len() < 30 {
                    self.feedback_bursts.push((at + at.normalize(), [0.95, 0.45, 0.20]));
                }
            } else if t.tries > 20 {
                self.dismiss_challengers();
                self.vesper.announce("trial_room", crate::vesper::Mood::Info, "Não há espaço livre aqui para a provação.");
                return;
            }
        }
        self.trial = Some(t);
    }

    /// Standing room within sight of the centre and not on top of the player.
    fn arena_spot(&self, t: &Trial, roll: u64, stream: &ChunkStreamer) -> Option<DVec3> {
        let radius = self.planet.radius_m;
        let solid = |p: DVec3| stream.voxel_at(p, &self.generator, radius).is_solid();
        let up = t.center.normalize();
        let (a, b) = crate::universe::v10::frame(up);
        (0..16_u64).find_map(|i| {
            let h = mix64(roll ^ i);
            let (angle, reach) = (unit_float(h) * std::f64::consts::TAU, 3.0 + unit_float(h >> 9) * 9.0);
            let d = (t.center + (a * angle.cos() + b * angle.sin()) * reach).normalize();
            let r = stream.ground_below(d, t.center.length() + 2.0, &self.generator, radius);
            let at = d * r;
            let eye = t.center + up * 1.5;
            let clear = (1..24).all(|k| !solid(eye.lerp(at + d * 1.5, f64::from(k) / 24.0)));
            ((r - t.center.length()).abs() < 3.5 && at.distance(self.astronaut) > 3.0 && !solid(at + d * 0.5) && !solid(at + d * 1.5) && clear).then_some(at)
        })
    }

    fn win(&mut self, t: &Trial) {
        let clock = self.world_clock();
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.progress.xp += 40;
        match t.prize {
            Prize::Village => {
                crate::simulation::villagers::defend(&mut self.progress.villages, t.key, clock);
                self.vesper.announce("raid_won", crate::vesper::Mood::Info, "A vila está salva! Por 20 minutos, cada troca rende mais.");
            }
            Prize::Chest { hard } => {
                self.progress.trials.push((t.key, clock));
                let hash = mix64(t.key ^ clock.to_bits());
                let mut prize: Vec<(u16, u16)> = crate::universe::ruins::loot(hash).into_iter().collect();
                if hard {
                    prize.extend(crate::universe::ruins::loot(hash >> 5));
                    prize.push((crate::codices::relic_for_hash(hash >> 9), 1));
                }
                for (id, count) in prize {
                    self.drops.spawn(id, u32::from(count), t.center + t.center.normalize(), DVec3::ZERO);
                }
                self.vesper.announce("trial_won", crate::vesper::Mood::Info, "Provação vencida! O prêmio está sobre o baú.");
            }
        }
    }

    /// One looted chest in three holds a map to another ruin, never one
    /// already marked.
    pub(super) fn find_map(&mut self, hash: u64) {
        if hash % 3 != 0 {
            return;
        }
        let here = self.astronaut;
        let known: Vec<DVec3> = self.planet_waypoints().map(|(_, p)| p).collect();
        let next = crate::universe::ruins::discover(&self.generator, self.planet.radius_m, here, 2)
            .into_iter()
            .map(|(p, _)| p)
            .filter(|p| p.distance(here) > 120.0 && known.iter().all(|k| k.distance(*p) > 60.0))
            .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)));
        if let Some(p) = next {
            self.mark_waypoint(p);
            self.vesper.announce("chest_map", crate::vesper::Mood::Info, format!("Tinha um mapa no baú! Marquei outra ruína, a {:.0} m.", p.distance(here)));
        }
    }

    /// Now and then a grazing pet digs up an old seed.
    pub(super) fn tick_sniffer(&mut self, dt: f64) {
        self.sniff_timer -= dt;
        if self.sniff_timer > 0.0 {
            return;
        }
        self.sniff_timer = 480.0;
        let here = self.astronaut;
        let pet = self.livestock.iter().find(|t| {
            t.planet == self.planet.seed && t.growth >= 0.95 && t.animal.position.distance(here) < 40.0 && crate::simulation::livestock::product_of(&t.animal.spawn.species).is_some()
        });
        if let Some(at) = pet.map(|t| t.animal.position) {
            let seed = crate::universe::food_plants::seed_id((mix64(self.environment.time_s.to_bits()) % 42) as u8);
            self.drops.spawn(seed, 1, at + at.normalize() * 0.4, DVec3::ZERO);
            self.vesper.announce("sniffer", crate::vesper::Mood::Info, "Um dos seus animais desenterrou uma semente!");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{block::Voxel, chunk::ChunkData};

    #[test]
    fn a_defended_village_is_not_raided_again_while_it_is_grateful() {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.inventory.creative = false;
        g.villagers.active_site = Some(9);
        assert!(g.start_raid(g.astronaut));
        let won = g.trial.take().unwrap();
        g.win(&won);
        assert!(!g.start_raid(g.astronaut) && g.trial.is_none());
        g.environment.time_s += 1201.0;
        assert!(g.start_raid(g.astronaut));
    }

    #[test]
    fn a_chest_challenge_sends_six_foes_pays_once_and_rests() {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.inventory.creative = false;
        g.mode = Mode::Foot;
        let mut stream = ChunkStreamer::new(72, g.planet.seed, g.planet.radius_m, None);
        let pos = stream.grid.chunk(g.astronaut.normalize() * (g.planet.radius_m + 6_000.0));
        let mut chunk = ChunkData::empty();
        for i in 0..32 * 32 * 2 {
            chunk.set(i % 32, i / 32 % 32, i / 1024, Voxel::BASALT);
        }
        stream.seed([(pos, chunk)]);
        let center = stream.grid.chunk_point(pos, 16.5, 16.5, 2.0);
        g.astronaut = stream.grid.chunk_point(pos, 14.0, 16.0, 3.4);
        let cell = Cell { chunk: pos, xyz: [16, 16, 2] };
        assert!(g.start_trial(cell, center));
        let (mut seen, mut most) = (0, 0);
        for i in 0..4000 {
            if g.trial.is_none() {
                break;
            }
            g.tick_trial(0.05, &stream);
            let out = g.enemies.items.iter().filter(|e| e.trial).count();
            most = most.max(out);
            if i % 60 == 0 && out > 0 {
                g.enemies.items.pop();
                seen += 1;
            }
        }
        assert!(g.trial.is_none() && seen == 6 && most <= AT_ONCE, "{seen} seen, {most} at once");
        assert!(!g.drops.items.is_empty() && g.progress.trials.len() == 1);
        assert!(!g.start_trial(cell, center), "rests after a win");
        // Walking away ends it without a prize.
        g.progress.trials.clear();
        assert!(g.start_trial(cell, center));
        g.astronaut *= 1.001;
        g.tick_trial(0.05, &stream);
        assert!(g.trial.is_none() && g.progress.trials.is_empty());
    }
}

//! Meeting the giants of `simulation::colossus`: who called them, what their
//! feet do, how they are stood on, dug and brought down.
use super::*;
use crate::{
    audio::mix::Clip,
    core::seed::mix64,
    simulation::colossus::{Colossus, Kind, Role, State, Touch, KINDS},
    vesper::Mood,
    voxel::streamer::ChunkStreamer,
};

const STEP: &[Clip] = &[Clip::File("ambience/thunder.ogg")];
/// Wild ones live on a lattice this wide, metres.
const LATTICE: f64 = 26_000.0;
const MAX: usize = 3;

/// Where its feet rest. Over deep water it treads, and keeps most of itself
/// in the air.
fn footing(generator: &crate::universe::planet::PlanetGenerator, radius: f64, kind: Kind, d: DVec3) -> f64 {
    let c = generator.column(to_core(d), radius);
    c.liquid().map_or(c.ground(), |(_, level)| c.ground().max(level - f64::from(kind.size()) * 0.15))
}

impl Game {
    /// Ahead of the player, as far as its size asks.
    pub fn call_colossus(&mut self, k: usize) -> String {
        let kind = KINDS[k.min(4)];
        let (radius, up) = (self.planet.radius_m, self.astronaut.normalize());
        let look = self.forward_direction();
        let ahead = (look - up * look.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let far = f64::from(kind.size()) * if kind == Kind::Atlas { 0.85 } else { 0.9 } + 30.0;
        let mut at = (self.astronaut + ahead * if kind == Kind::Leviathan { 480.0 } else { far }).normalize();
        let mut level = radius;
        if kind == Kind::Leviathan {
            let Some((d, l)) = self.deep_sea(at, 70.0, 180.0) else {
                return "O Leviatã precisa de mar com 70 m de fundo. Use /tp abismo e tente de novo.".into();
            };
            (at, level) = (d, l);
        }
        if self.colossi.len() >= MAX {
            self.colossi.remove(0);
        }
        let land = footing(&self.generator, radius, kind, at);
        let key = mix64(self.planet.seed ^ self.environment.time_s.to_bits());
        self.colossi.push(Colossus::new(kind, key, at * land, -ahead, level));
        format!("{} responde ao farol, a {:.0} m daqui.", kind.name(), (at * radius).distance(up * radius))
    }

    pub(super) fn look_toward(&mut self, at: DVec3) {
        let (east, up, north) = self.basis();
        let to = (at - self.eye_position()).normalize_or_zero();
        (self.yaw, self.pitch) = (to.dot(east).atan2(to.dot(north)), to.dot(up).asin());
    }

    /// Direction and level of water at least so deep, near a direction. Looks
    /// at 1500 places, farther apart with a longer `step`.
    pub(super) fn deep_sea(&self, near: DVec3, depth: f64, step: f64) -> Option<(DVec3, f64)> {
        let r = self.planet.radius_m;
        let (e, n) = crate::universe::v10::frame(near);
        (0..1500).find_map(|i| {
            let (far, turn) = (f64::from(i).sqrt() * step, f64::from(i) * 2.399_963);
            let d = (near * r + (e * turn.cos() + n * turn.sin()) * far).normalize();
            let c = self.generator.column(to_core(d), r);
            c.liquid().filter(|(_, l)| l - c.ground() > depth).map(|(_, l)| (d, l))
        })
    }

    /// Creative: to open water, for the submarine and the great serpent.
    pub fn visit_abyss(&mut self) -> String {
        let Some((d, level)) = self.deep_sea(self.astronaut.normalize(), 90.0, 1000.0) else { return "Nenhum mar fundo a menos de 38 km.".into() };
        self.astronaut = d * (level + 1.0);
        self.foot_velocity = DVec3::ZERO;
        "Mar aberto com mais de 90 m de fundo.".into()
    }

    /// Creative: on top of the nearest giant.
    pub fn visit_crown(&mut self) -> String {
        let here = self.astronaut;
        let Some(c) = self.colossi.iter().min_by(|a, b| a.base.distance(here).total_cmp(&b.base.distance(here))) else {
            return "Nenhum colosso por perto. Use /colosso ou um farol da aba Explosivos e colossos.".into();
        };
        let top = c.parts.iter().filter(|p| !matches!(p.role, Role::Limb { .. })).map(|p| {
            let m = (p.lo + p.hi).as_dvec3() * 0.5;
            p.frame.world(DVec3::new(m.x, f64::from(p.hi.y), m.z))
        }).max_by(|a, b| a.length().total_cmp(&b.length())).expect("has parts");
        self.astronaut = top + top.normalize() * 3.0;
        // Whoever flies is not carried, and it walks 80 m a second.
        self.creative_flying = false;
        self.foot_velocity = DVec3::ZERO;
        self.vertical_speed = 0.0;
        format!("No alto de {}, a {:.0} m do chão.", c.kind.name(), top.length() - c.base.length())
    }

    pub(super) fn tick_colossi(&mut self, dt: f64, chunks: &ChunkStreamer) {
        self.colossus_clock -= dt;
        if self.colossus_clock <= 0.0 {
            self.colossus_clock = 5.0;
            self.wake_colossi();
        }
        if self.colossi.is_empty() {
            return;
        }
        let (radius, here, feet) = (self.planet.radius_m, self.astronaut, self.feet());
        let prey = (self.mode == Mode::Foot && !self.inventory.creative).then_some(here);
        let mut all = std::mem::take(&mut self.colossi);
        all.retain(|c| !c.gone() && c.base.distance(here) < c.reach() * 4.0 + 6000.0);
        for c in &mut all {
            let rides = self.mode == Mode::Foot && !self.creative_flying && (c.touch(feet, DVec3::ZERO) != Touch::Free || self.exo.gripping);
            let was = c.state;
            let generator = &self.generator;
            let kind = c.kind;
            let blows = c.advance(dt, prey, |d| footing(generator, radius, kind, d));
            if rides {
                if let Some(p) = c.carry(feet, self.astronaut) {
                    // A limb swings fast at its tip; nobody is thrown by it.
                    self.astronaut += (p - self.astronaut).clamp_length_max(60.0 * dt + 0.5);
                }
            }
            for b in blows {
                self.feel_blow(b.at, b.radius, f64::from(c.kind.size()), rides, chunks);
            }
            if let Some((at, left)) = c.aim {
                self.wild.lights.push((at + at.normalize(), [1.0, 0.25, 0.1], (4.0 * (2.0 - left)) as f32));
            }
            let core = c.core();
            let glow = core.frame.world((core.lo + core.hi).as_dvec3() * 0.5 + DVec3::new(0.0, 0.0, f64::from(core.hi.z - core.lo.z)));
            self.wild.lights.push((glow, [1.0, 0.7, 0.3], core.reach() as f32 * 2.0));
            if c.swims() {
                self.churn(c);
            }
            if was == State::Up && self.heard_colossi.insert(c.key) {
                self.vesper.announce("colossus", Mood::Warn, match c.kind {
                    Kind::Leviathan => "Leviatã Milenar: mil blocos do focinho à cauda. O núcleo brilha nas costas, no sexto anel.".to_owned(),
                    k => format!("{}: {} blocos de altura, todos de verdade. Quebre uma perna e ele cai de costas, com o núcleo exposto.", k.name(), k.size()),
                });
            }
        }
        all.append(&mut self.colossi);
        self.colossi = all;
    }

    fn feel_blow(&mut self, at: DVec3, radius: f64, size: f64, rides: bool, chunks: &ChunkStreamer) {
        let here = self.astronaut;
        let d = at.distance(here);
        let felt = (1.0 - d / (size * 2.0 + 60.0)).max(0.0);
        self.camera_kick = (self.camera_kick + felt * felt * 0.7).min(1.0);
        if let Some(sound) = self.sound_at(STEP, 0.9, at, size * 2.5 + 120.0) {
            self.sounds.push(sound);
        }
        if d < 1500.0 {
            let up = at.normalize();
            let (e, n) = crate::universe::v10::frame(up);
            for k in 0..24 {
                let a = f64::from(k) * 0.2618;
                let out = e * a.cos() + n * a.sin();
                self.wild.spark(at + out * radius + up, out * (2.0 + radius * 0.3) + up * 2.0, 2.4, super::blast::SMOKE, (radius * 0.35).clamp(0.8, 14.0) as f32, [0.50, 0.44, 0.37]);
            }
        }
        // Its print stays where the land is loaded.
        if d < 140.0 && chunks.chunks.contains_key(&chunks.grid.chunk(at)) {
            self.exo.edits.push(crate::simulation::exobio::Edit::Print { at, radius: radius.min(9.0) });
        }
        // What is under the foot is crushed, machines too, and charges go off.
        for i in (0..self.enemies.items.len()).rev() {
            let e = &mut self.enemies.items[i];
            if e.remote.is_none() && e.position.distance(at) < radius * 1.15 {
                e.health -= 120.0;
                e.flash = 0.18;
                if e.health <= 0.0 {
                    self.fell_enemy(i);
                }
            }
        }
        for t in self.wild.thrown.iter_mut().filter(|t| t.kind < 100 && t.at.distance(at) < radius * 1.15) {
            t.fuse = t.fuse.min(0.1);
        }
        let flat = d.min((here - at).length());
        if !rides && flat < radius * 1.15 {
            self.suffer(55.0, None);
            self.foot_velocity += (here - at).normalize_or_zero() * 16.0;
        }
    }

    /// White water where a serpent breaks the surface.
    fn churn(&mut self, c: &Colossus) {
        let here = self.astronaut;
        for p in &c.parts {
            if !matches!(p.role, Role::Segment(_)) || self.wild.roll() > 0.25 || p.frame.at.distance(here) > 500.0 {
                continue;
            }
            let at = p.frame.world(DVec3::new(f64::from(p.hi.x) * (self.wild.roll() * 2.0 - 1.0), 0.0, 25.0));
            let Some((_, level)) = self.generator.column(to_core(at.normalize()), self.planet.radius_m).liquid() else { continue };
            let up = at.normalize();
            if (at.length() - level).abs() < 34.0 {
                self.wild.spark(up * (level + 0.5), up * 4.0 + self.wild_ball(), 1.8, super::blast::VAPOUR, 4.0, [0.92, 0.97, 1.0]);
            }
        }
    }

    fn wild_ball(&self) -> DVec3 {
        self.wild.ball() * 2.0
    }

    /// The wild ones of v23 worlds, when one comes near their ground.
    fn wake_colossi(&mut self) {
        let (seed, radius, here) = (self.planet.seed, self.planet.radius_m, self.astronaut);
        if !crate::universe::formation::v23(seed) || self.mode != Mode::Foot || self.colossi.len() >= MAX {
            return;
        }
        let cell = (here / LATTICE).floor();
        for i in 0..27 {
            let at = cell + DVec3::new(f64::from(i % 3 - 1), f64::from(i / 3 % 3 - 1), f64::from(i / 9 - 1));
            let hash = crate::core::seed::spatial_seed(seed, 0x434f_4c4f, at.x as i64, at.y as i64, at.z as i64);
            let d = ((at + 0.5) * LATTICE).normalize_or_zero();
            if (d * radius / LATTICE).floor() != at || hash % 100 >= 45 || self.progress.gear.slain.contains(&hash) || self.colossi.iter().any(|c| c.key == hash) {
                continue;
            }
            let c = self.generator.column(to_core(d), radius);
            let (kind, level) = match c.liquid() {
                Some((_, l)) if l - c.ground() > 70.0 => (Kind::Leviathan, l),
                Some((_, l)) if l > c.ground() => continue,
                _ => (KINDS[[0, 0, 1, 1, 1, 2, 2, 3][(hash >> 20) as usize % 8]], radius),
            };
            let sees = f64::from(kind.size()) * 1.6 + 700.0;
            let ground = d * footing(&self.generator, radius, kind, d);
            if ground.distance(here) < sees {
                self.colossi.push(Colossus::new(kind, hash, ground, here - ground, level));
            }
        }
    }

    pub(super) fn blast_colossi(&mut self, at: DVec3, hole: f64, power: f64) {
        for i in 0..self.colossi.len() {
            let was = self.colossi[i].state;
            // A charge on the skin counts for its whole wave.
            if self.colossi[i].blast(at, hole.max(2.0), power) {
                self.bleed(at, (power / 400.0).clamp(1.0, 8.0));
                self.colossus_news(i, was);
            }
        }
    }

    fn colossus_news(&mut self, i: usize, was: State) {
        let c = &self.colossi[i];
        let (name, now, key, size) = (c.kind.name(), c.state, c.key, c.kind.size());
        match (was, now) {
            (State::Up, State::Down(_)) => self.vesper.announce("colossus_down", Mood::Info, format!("{name} perdeu a perna e vai cair. Saia de trás dele; depois, o núcleo!")),
            (_, State::Dead(_)) if !matches!(was, State::Dead(_)) => {
                let core = c.core();
                let at = core.frame.world((core.lo + core.hi).as_dvec3() * 0.5);
                let up = at.normalize();
                for (id, n) in [(crate::progression::STAR_CORE, 1), (crate::fabrication::POWER_CORE, 2), (crate::tools::GOLD_INGOT, 8 + size.min(1000) as u32 / 40)] {
                    self.drops.spawn(id, n, self.astronaut + up, up);
                }
                self.bleed(at, 12.0);
                self.drops.spawn(crate::arsenal::BLOOD, 4 + size.min(1000) as u32 / 100, self.astronaut + up, up);
                let xp = 200 + size.min(5000) as u32 / 4;
                self.progress.xp += xp;
                self.progress.gear.slain.push(key);
                self.chronicle(format!("Derrubei {name}, de {size} blocos."));
                self.vesper.announce("colossus_dead", Mood::Info, format!("{name} parou. +{xp} XP. Os despojos estão a seus pés."));
            }
            _ => {}
        }
    }

    /// Movement hook: the floor or wall of a giant at the feet.
    pub(super) fn meet_colossi(&mut self, feet: DVec3, ahead: DVec3) -> Touch {
        self.colossi.iter().map(|c| c.touch(feet, ahead)).find(|t| *t != Touch::Free).unwrap_or(Touch::Free)
    }

    fn aimed_colossus(&self, reach: f64) -> Option<(usize, usize, glam::IVec3, f64)> {
        let (eye, ahead) = (self.eye_position(), self.forward_direction());
        self.colossi.iter().enumerate().find_map(|(i, c)| c.aimed(eye, ahead, reach).map(|(p, cell, d)| (i, p, cell, d)))
    }

    /// How far the first block of a giant is under the crosshair.
    pub fn colossus_ahead(&self, reach: f64) -> Option<f64> {
        if self.colossi.is_empty() { None } else { self.aimed_colossus(reach).map(|a| a.3) }
    }

    /// Digs one block of a giant. False when none is in reach.
    pub fn dig_colossus(&mut self, reach: f64, harm: f64) -> bool {
        let Some((i, p, cell, d)) = self.aimed_colossus(reach) else { return false };
        let was = self.colossi[i].state;
        let id = self.colossi[i].dig(p, cell, harm);
        let at = self.eye_position() + self.forward_direction() * d;
        self.feedback_bursts.push((at, [0.6, 0.6, 0.62]));
        // One blow in five opens a vein.
        let vein = self.wild.roll() < 0.2;
        self.bleed(at - self.forward_direction() * 0.5, if vein { 1.0 } else { 0.3 });
        self.sounds.push(crate::audio::Sfx::Dug(crate::audio::mix::surface_of(id)));
        if !self.inventory.creative {
            self.gain(id);
        }
        self.colossus_news(i, was);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{super::blast::tests::slab, *};
    use crate::voxel::block::Voxel;

    #[test]
    fn called_dug_and_brought_down_it_pays_once() {
        let (mut g, mut s, _) = slab(Voxel::BASALT);
        g.inventory.creative = false;
        assert!(g.call_colossus(0).starts_with("Sentinela"));
        let leg = g.colossi[0].parts.iter().find(|p| matches!(p.role, Role::Limb { leg: true, .. })).unwrap();
        // Facing the front of a leg, two metres away.
        let m = (leg.lo + leg.hi).as_dvec3() * 0.5;
        let face = leg.frame.world(DVec3::new(m.x, 10.0, f64::from(leg.hi.z) + 2.0));
        let to = -leg.frame.axes[2];
        g.astronaut = face;
        let (e, u, n) = g.basis();
        (g.yaw, g.pitch) = (to.dot(e).atan2(to.dot(n)), to.dot(u).asin());
        g.inventory.slots.fill(crate::inventory::Stack::default());
        assert!(g.colossus_ahead(6.0).is_some() && g.dig_colossus(6.0, 2.0));
        assert!(g.inventory.slots.iter().any(|s| s.count > 0));
        let at = g.colossi[0].base + g.colossi[0].base.normalize() * 4.0;
        for _ in 0..40 {
            g.blast_colossi(at + g.colossi[0].parts[5].frame.axes[0] * -6.0, 5.0, 150.0);
        }
        assert!(matches!(g.colossi[0].state, State::Down(_)), "{:?}", g.colossi[0].state);
        let core = g.colossi[0].core();
        let heart = core.frame.world((core.lo + core.hi).as_dvec3() * 0.5);
        let xp = g.progress.xp;
        g.blast_colossi(heart, 5.0, 1e5);
        g.blast_colossi(heart, 5.0, 1e5);
        assert!(g.progress.xp > xp && g.progress.gear.slain.len() == 1);
        for _ in 0..900 {
            g.tick_colossi(0.05, &s);
            g.wild.sparks.clear();
        }
        assert!(g.colossi.is_empty());
        g.tick_wild(0.05, &mut s);
    }

    #[test]
    fn called_over_the_sea_it_stands_out_of_the_water() {
        let planet = crate::navigation::MothershipNavigationController::new(42).planets()[0].clone();
        let mut g = Game::new(planet, 42);
        g.visit_abyss();
        let sea = g.astronaut.length() - 1.0;
        g.call_colossus(0);
        let top = g.colossi[0].base.length() + 60.0;
        assert!(top > sea + 45.0, "{}", top - sea);
    }

    #[test]
    fn the_crown_of_the_greatest_carries_whoever_stands_on_it() {
        let planet = crate::navigation::MothershipNavigationController::new(11).planets()[0].clone();
        let mut g = Game::new(planet, 11);
        g.mode = Mode::Foot;
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, None);
        g.call_colossus(3);
        g.visit_crown();
        for frame in 0..600 {
            g.step_grounded(1.0 / 60.0, Some(&s));
            g.tick_world(1.0 / 60.0, &mut s);
            if frame % 60 == 0 {
                let c = &g.colossi[0];
                let q = c.parts[1].frame.local(g.feet());
                println!("CROWN {frame} over the head {:.2} at {:.0} {:.0}, grounded {}", q.y - f64::from(c.parts[1].hi.y), q.x, q.z, g.grounded);
            }
        }
        let c = &g.colossi[0];
        let q = c.parts[1].frame.local(g.feet());
        assert!(g.grounded && (q.y - f64::from(c.parts[1].hi.y)).abs() < 1.0, "{q}");
    }
}

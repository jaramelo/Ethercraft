//! Volcanoes at work. v10 eruptions write their lava flows into the world
//! through the chunk streamer, so the changes are saved like player edits;
//! the smoke, the ash, the tremors and the bombs are of whoever is near.
use super::{blast::{BOOM, CLOUD, FLAME, SCORCHED, SMOKE}, warfare::{Load, Rocket}, *};
use crate::{
    arsenal,
    universe::{tectonics::{self, Eruption, Kind, Volcano}, v10::frame},
    vesper::Mood,
    voxel::{block::Voxel, cubesphere::Grid, streamer::ChunkStreamer},
};

const REACH_M: f64 = 160.0;
/// Smoke is seen, and ash falls, this far from the mouth.
const SEEN_M: f64 = 4000.0;
const LAVA: u16 = 273;
/// Seconds that an eruption somebody called lasts.
const AWAKE_S: f64 = 180.0;
/// A volcano grown from a seed.
const CONE_M: f64 = 20.0;
const CONE_HIGH_M: f64 = 15.0;
const CONE_MOUTH_M: f64 = 3.5;

/// An eruption out of its time.
#[derive(Default)]
pub struct Awake {
    /// World, volcano, seconds left, and if it was grown by somebody.
    now: Option<(u64, Volcano, f64, bool)>,
    /// Seconds to the next burst of the mouth.
    burst: f64,
}

/// Height of a grown cone over the ground, and if lava fills it there.
fn cone(d: f64) -> (f64, bool) {
    let high = |d: f64| CONE_HIGH_M * (1.0 - d / CONE_M).max(0.0);
    if d < CONE_MOUTH_M { (high(CONE_MOUTH_M) - 1.0, true) } else { (high(d), false) }
}

impl Game {
    /// The eruption of this moment: one that was called, or of the calendar.
    fn erupting(&self) -> Option<(Eruption, bool)> {
        if let Some((_, volcano, left, grown)) = self.war.eruption.now {
            return Some((Eruption { volcano, progress: (1.0 - left / AWAKE_S).clamp(0.0, 1.0) }, grown));
        }
        tectonics::eruption(self.planet.seed, self.position(), self.planet.radius_m, self.local_day()).map(|e| (e, false))
    }

    /// Returns how many voxels the eruption near the player wrote.
    pub fn tick_eruption(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.eruption_clock += dt;
        if self.eruption_clock < 2.0 {
            return 0;
        }
        self.eruption_clock = 0.0;
        if !self.party.leads() {
            return 0;
        }
        // The lava of a grown one stays in its mouth.
        let Some((e, false)) = self.erupting() else { return 0 };
        let (radius, player) = (self.planet.radius_m, self.position());
        let generator = &self.generator;
        let grid = Grid::new(radius);
        let edits: Vec<_> = tectonics::flow_cells(&e.volcano, e.progress, |d| generator.surface_radius(to_core(d), radius))
            .into_iter()
            .filter(|(p, _)| p.distance(player) < REACH_M)
            .map(|(p, id)| {
                let (pos, xyz) = grid.cell(p);
                (p, pos, xyz, Voxel { id, orientation: 0, state_data: 0 })
            })
            // It runs in the open, over nothing and over itself: never through a wall or under a roof.
            .filter(|(p, pos, xyz, new)| {
                let Some(now) = chunks.chunks.get(pos).map(|c| c.get(xyz[0].into(), xyz[1].into(), xyz[2].into())) else { return false };
                now != *new && (now == Voxel::AIR || now.id == LAVA) && (1..6).all(|k| !self.solid_at(chunks, *p + p.normalize() * f64::from(k)))
            })
            .map(|(_, pos, xyz, new)| (pos, xyz, new))
            .collect();
        chunks.edit_many(&edits).unwrap_or(0)
    }

    /// The mouth of a volcano, at its level.
    fn mouth(&self, v: &Volcano, grown: bool) -> DVec3 {
        let up = v.center.normalize();
        if grown { v.center } else { up * (self.generator.surface_radius(to_core(up), self.planet.radius_m) + 1.0) }
    }

    /// What is seen, heard and thrown.
    pub(super) fn tick_volcano(&mut self, dt: f64) {
        let seed = self.planet.seed;
        if let Some((world, _, left, _)) = &mut self.war.eruption.now {
            *left -= dt;
            if *left <= 0.0 || *world != seed {
                self.war.eruption.now = None;
            }
        }
        self.environment.ash = false;
        if self.mode == Mode::Mothership {
            return;
        }
        let Some((e, grown)) = self.erupting() else { return };
        let v = e.volcano;
        let mouth = self.mouth(&v, grown);
        let up = mouth.normalize();
        let here = self.position();
        let far = mouth.distance(here);
        if far > SEEN_M {
            return;
        }
        self.environment.ash = far < v.radius * 2.0 + 150.0;
        let wide = if grown { CONE_MOUTH_M } else { (v.radius * 0.05).clamp(10.0, 45.0) };
        let (east, north) = frame(up);
        let rate = |per_s: f64, roll: f64| (per_s * dt + roll) as u32;
        for _ in 0..rate(14.0, self.wild.roll()) {
            let b = self.wild.ball();
            let p = mouth + up * wide + b * wide * 0.7;
            self.wild.spark(p, up * (9.0 + wide * 0.9) + b * 2.5, 6.0, SMOKE, (wide * 0.9) as f32, [0.15, 0.13, 0.13]);
        }
        for _ in 0..rate(22.0, self.wild.roll()) {
            let b = self.wild.ball();
            self.wild.spark(mouth + b * wide * 0.5, up * (8.0 + wide * 0.6) + b * 4.0, 1.2, FLAME, (wide * 0.22).max(0.7) as f32, [1.0, 0.45, 0.10]);
        }
        self.wild.lights.push((mouth + up * (2.0 + wide * 0.5), [1.0, 0.42, 0.12], (30.0 * wide) as f32));

        self.war.eruption.burst -= dt;
        if self.war.eruption.burst > 0.0 {
            return;
        }
        self.war.eruption.burst = 1.5 + 2.5 * self.wild.roll();
        self.vesper.announce("eruption", Mood::Warn, format!("Vulcão em erupção a {far:.0} m. Cai cinza, e as bombas de lava explodem onde batem. O enxofre que elas deixam serve para pólvora."));
        if let Some(sound) = self.sound_at(BOOM, 0.9, mouth, 2500.0) {
            self.sounds.push(sound);
        }
        self.camera_kick = self.camera_kick.max((0.55 - far / 1800.0).clamp(0.0, 0.5));
        for _ in 0..16 {
            let b = self.wild.ball();
            self.wild.spark(mouth + b * wide * 0.4, up * (14.0 + wide) + b * (6.0 + wide * 0.3), 1.6, CLOUD, (wide * 0.5) as f32, [1.0, 0.5, 0.16]);
        }
        let g = self.player_gravity().max(0.5);
        for k in 0..5 {
            let turn = self.wild.roll() * std::f64::consts::TAU;
            let side = east * turn.cos() + north * turn.sin();
            // Two of them come down around who watches.
            let to = if k < 2 && far < 600.0 { here + side * (14.0 + 40.0 * self.wild.roll()) } else { mouth + side * (v.radius * 0.1 + 20.0 + 110.0 * self.wild.roll()) };
            let to = to.normalize();
            let to = to * self.generator.surface_radius(to_core(to), self.planet.radius_m);
            let time = 2.5 + to.distance(mouth) / 70.0;
            let from = mouth + up * 2.0;
            let vel = (to - from) / time + up * (0.5 * g * time);
            self.send_rocket(Rocket { load: Load::Charge(arsenal::LAVA), at: from, vel, drop: 1.0, left: 4000.0, turn: 0.0, mine: false });
        }
    }

    /// Grows a small volcano ahead; only the air is filled.
    pub fn plant_volcano(&mut self) -> String {
        if self.mode != Mode::Foot {
            return "Desça a pé no planeta primeiro.".into();
        }
        let foot = self.spot_ahead(48.0);
        let up = foot.normalize();
        let (east, north) = frame(up);
        let radius = self.planet.radius_m;
        let grid = Grid::new(radius);
        let mut cells = std::collections::HashMap::new();
        let steps = (CONE_M * 2.0) as i32;
        for (x, y) in (-steps..=steps).flat_map(|x| (-steps..=steps).map(move |y| (f64::from(x) * 0.5, f64::from(y) * 0.5))) {
            let (high, lava) = cone(x.hypot(y));
            if high < 0.5 {
                continue;
            }
            let d = (foot + east * x + north * y).normalize();
            let ground = self.generator.surface_radius(to_core(d), radius);
            for k in 0..=high as u32 {
                let (pos, xyz) = grid.cell(d * (ground + 0.5 + f64::from(k)));
                let id = if lava && k + 1 >= high as u32 { LAVA } else if (xyz[0] ^ xyz[1] ^ xyz[2]) % 3 == 0 { SCORCHED } else { 1 };
                cells.insert((pos, xyz), Voxel { id, orientation: 0, state_data: 0 });
            }
        }
        for ((pos, xyz), v) in cells {
            self.wild.grown.entry(pos).or_default().push((xyz, v));
        }
        let ground = self.generator.surface_radius(to_core(up), radius);
        let center = up * (ground + cone(0.0).0 + 1.0);
        let volcano = Volcano { center, radius: CONE_M * 2.0, height: CONE_HIGH_M, kind: Kind::Cone, active: true, hash: center.x.to_bits() };
        self.war.eruption = Awake { now: Some((self.planet.seed, volcano, AWAKE_S, true)), burst: 3.0 };
        "O chão se abre a 48 m: um vulcão nasce, e entra em erupção por três minutos.".into()
    }

    /// Creative: to the nearest volcano of nature, which wakes up.
    pub fn visit_volcano(&mut self) -> String {
        if self.mode != Mode::Foot {
            return "Desça a pé no planeta primeiro.".into();
        }
        let (seed, radius) = (self.planet.seed, self.planet.radius_m);
        let here = self.astronaut.normalize() * radius;
        let (east, north) = frame(here.normalize());
        let found = (0..5000).find_map(|i| {
            let (far, turn) = (f64::from(i).sqrt() * 2400.0, f64::from(i) * 2.399_963);
            tectonics::volcano_near(seed, (here + (east * turn.cos() + north * turn.sin()) * far).normalize() * radius, radius)
        });
        let Some(v) = found else { return "Nenhum vulcão a menos de 170 km. Use /vulcao aqui para fazer nascer um.".into() };
        let mouth = self.mouth(&v, false);
        let (east, _) = frame(mouth.normalize());
        let d = (mouth + east * (v.radius * 0.05 + 90.0)).normalize();
        self.astronaut = d * (self.generator.surface_radius(to_core(d), radius).max(mouth.length()) + 14.0);
        self.foot_velocity = DVec3::ZERO;
        self.creative_flying = true;
        self.look_toward(mouth + mouth.normalize() * 20.0);
        self.war.eruption = Awake { now: Some((seed, v, AWAKE_S, false)), burst: 2.0 };
        format!("O {} de {:.0} m acorda e entra em erupção por três minutos.", v.kind.label(), v.height)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::blast::tests::slab, *};

    #[test]
    fn a_called_eruption_throws_bombs_that_burst_and_ends() {
        let (mut g, mut s, top) = slab(Voxel::BASALT);
        g.inventory.creative = true;
        assert!(g.plant_volcano().contains("vulcão"));
        assert!(!g.wild.grown.is_empty());
        g.wild.grown.clear();
        // Over the slab of this test, not over the ground of the generator.
        let (world, mut v, left, grown) = g.war.eruption.now.unwrap();
        v.center = top + top.normalize() * 10.0;
        g.war.eruption.now = Some((world, v, left, grown));
        let mut most = 0;
        for _ in 0..600 {
            g.tick_wild(1.0 / 60.0, &mut s);
            g.tick_volcano(1.0 / 60.0);
            most = most.max(g.war.rockets.len());
            g.wild.sparks.clear();
            g.sounds.clear();
        }
        assert!(most >= 5 && g.environment.ash);
        g.war.eruption.now.as_mut().unwrap().2 = 0.01;
        g.tick_volcano(0.1);
        assert!(g.war.eruption.now.is_none() && !g.environment.ash);
    }

    #[test]
    fn lava_goes_round_what_was_built_and_is_written_once() {
        let mut g = Game::new(Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        let radius = g.planet.radius_m;
        let d = g.astronaut.normalize();
        g.astronaut = d * (g.generator.surface_radius(to_core(d), radius) + 1.0);
        let v = Volcano { center: d * radius, radius: 100.0, height: 30.0, kind: Kind::Cone, active: true, hash: 7 };
        g.war.eruption.now = Some((g.planet.seed, v, 0.0, false));
        let grid = Grid::new(radius);
        let cells: Vec<_> = tectonics::flow_cells(&v, 1.0, |d| g.generator.surface_radius(to_core(d), radius)).into_iter().map(|(p, _)| grid.cell(p)).collect();
        let mut s = ChunkStreamer::with_store(g.planet.seed, radius, Some(std::sync::Arc::new(crate::voxel::storage::DeltaStore::in_memory())));
        s.seed(cells.iter().map(|c| (c.0, crate::voxel::chunk::ChunkData::empty())).collect::<std::collections::HashMap<_, _>>());
        let (wall, free) = (cells[0], *cells.iter().find(|c| **c != cells[0]).unwrap());
        s.edit(wall.0, wall.1, Voxel::TITANIUM_PLATE).unwrap();
        assert!(g.tick_eruption(2.0, &mut s) > 0);
        let at = |s: &ChunkStreamer, c: (crate::voxel::chunk::ChunkPos, [u8; 3])| s.chunks[&c.0].get(c.1[0].into(), c.1[1].into(), c.1[2].into());
        assert_eq!(at(&s, wall), Voxel::TITANIUM_PLATE);
        assert_ne!(at(&s, free), Voxel::AIR);
        assert_eq!(g.tick_eruption(2.0, &mut s), 0, "nothing new, nothing written");
    }

    #[test]
    fn the_cone_rises_to_a_mouth_full_of_lava() {
        assert!(cone(0.0).1 && !cone(5.0).1);
        assert!(cone(0.0).0 < cone(CONE_MOUTH_M).0 && cone(CONE_M).0 == 0.0);
    }
}

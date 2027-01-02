//! The sky at work around the player: eclipses, stones that fall, days of
//! flowers (see `universe::heavens`).
use super::*;
use crate::{
    arsenal,
    universe::{atlas::{self, SkyEvent}, climate_v10, heavens::{self, Fall, BURN_S}, minerals, space_v10},
    vesper::Mood,
    voxel::block::Voxel,
};

/// Stones farther than this are only a light in the sky.
const SEEN_M: f64 = 900.0;
/// Craters are dug this close, where the land is loaded.
const DIG_M: f64 = 220.0;
/// Animals this close run from a blow.
const FRIGHT_M: f64 = 160.0;
/// From this size on a stone is the piece of a comet.
const COMET_SIZE: f64 = 3.2;
/// Puffs of fire drawn per frame.
const MAX_FIRE: usize = 40;
const WITNESS_XP: u32 = 25;
/// Days of warning before an eclipse.
const WARN_DAYS: f64 = 0.12;

#[derive(Default)]
pub struct Heavens {
    /// World and local day of the last look.
    last: Option<(u64, f64)>,
    /// Stones in the air.
    burning: Vec<Fall>,
    /// The stones themselves: place and size.
    pub rocks: Vec<(DVec3, f64)>,
    /// Puffs of fire for this frame: place and seconds they last.
    pub fire: Vec<(DVec3, f32)>,
    /// Share of the land in flower here, looked up now and then.
    pub bloom: f64,
    round: f64,
    /// What was announced: world, event and its day.
    told: std::collections::HashSet<(u64, u8, i64)>,
}

impl Game {
    /// A body large in this sky, which can cover the sun: a moon of this
    /// world, or the gas giant that this world goes round.
    pub fn has_moon(&self) -> bool {
        let planets = self.navigation.planets();
        planets.iter().position(|p| p.seed == self.planet.seed).is_some_and(|i| planets[i].moon_of.is_some() || planets.iter().any(|m| m.moon_of == Some(i)))
    }

    /// This world is a moon of a gas giant.
    pub fn is_moon(&self) -> bool {
        self.planet.is_moon()
    }

    /// Name of an event of the calendar as it looks from here.
    pub fn sky_label(&self, event: SkyEvent) -> &'static str {
        match event {
            SkyEvent::GiantMoon if self.is_moon() => "gigante gasoso no ponto mais próximo",
            e => e.label(),
        }
    }

    /// Days since the clock of this world started.
    pub fn local_day(&self) -> f64 {
        self.environment.time_s / self.environment.day_period_s().max(1.0)
    }

    /// Changes when the flowers around the player open or close.
    pub(super) fn bloom_stamp(&self) -> usize {
        (self.heavens.bloom * 4.0).round() as usize
    }

    /// Share of the plants drawn in flower, in the same steps.
    pub fn bloom_share(&self) -> f64 {
        self.bloom_stamp() as f64 / 4.0
    }

    /// Plants in full flower give twice.
    pub(super) fn bloom_yield(&self, prop: &crate::universe::props::Prop) -> u32 {
        use crate::universe::props::PropKind as K;
        let green = matches!(prop.kind, K::Grass | K::Fern | K::Flower | K::Shrub | K::Reeds);
        let known = self.lab_plant(prop) && crate::core::seed::mix64(prop.id ^ 0x4c41_4250) % 3 == 0;
        if green && self.heavens.bloom > 0.3 { 2 } else { 1 + u32::from(known) }
    }

    pub fn giant_moon(&self) -> bool {
        atlas::happens(self.planet.seed, self.environment.moon, false, SkyEvent::GiantMoon, self.local_day().floor() as i64)
    }

    /// Returns how many blocks the stones changed.
    pub(super) fn tick_heavens(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        let (seed, day) = (self.planet.seed, self.local_day());
        let near = self.position();
        self.heavens.rocks.clear();
        self.heavens.round -= dt;
        if self.heavens.round <= 0.0 {
            self.heavens.round = 2.0;
            self.heavens.bloom = heavens::bloom(seed, self.environment.moon, near.normalize_or_zero(), day);
            self.tell_sky(day);
        }
        let before = self.heavens.last.replace((seed, day));
        let period = self.environment.day_period_s().max(1.0);
        // A clock that jumped, or another world, brings no stones along.
        let Some((_, was)) = before.filter(|(s, d)| *s == seed && (0.0..5.0 / period).contains(&(day - d))) else {
            self.heavens.burning.clear();
            return 0;
        };
        if self.mode == Mode::Mothership || self.altitude() > 3000.0 {
            return 0;
        }
        let ahead = BURN_S / period;
        let radius = self.planet.radius_m;
        let fresh = heavens::falls(seed, radius, near, was + ahead, day + ahead);
        self.heavens.burning.extend(fresh.into_iter().filter(|f| (f.to * near.length()).distance(near) < SEEN_M));
        if self.war.comets > 0.0 {
            self.war.comets -= dt;
            if self.wild.roll() < dt * 0.8 {
                let (east, north) = crate::universe::v10::frame(near.normalize());
                let (turn, away) = (self.wild.roll() * std::f64::consts::TAU, 22.0 + 150.0 * self.wild.roll());
                let to = (near + (east * turn.cos() + north * turn.sin()) * away).normalize();
                self.heavens.burning.push(Fall { hash: self.wild.roll().to_bits(), to, day: day + ahead, size: 4.5 });
            }
        }
        let mut changed = 0;
        for f in std::mem::take(&mut self.heavens.burning) {
            let left = (f.day - day) * period;
            if left > 0.0 {
                self.burn(&f, left, dt);
                self.heavens.burning.push(f);
            } else {
                changed += self.land_stone(&f, chunks);
            }
        }
        changed
    }

    /// Where a stone is, so many seconds before it lands.
    fn path(&self, f: &Fall, left: f64, ground: f64) -> DVec3 {
        let side = f.to.any_orthonormal_vector();
        let side = side * (f.hash % 7 - 3) as f64 + f.to.cross(side) * ((f.hash >> 8) % 7) as f64;
        f.to * (ground + left * 110.0) + side.normalize_or_zero() * left * 60.0
    }

    fn burn(&mut self, f: &Fall, left: f64, dt: f64) {
        let ground = self.generator.surface_radius(to_core(f.to), self.planet.radius_m);
        let at = self.path(f, left, ground);
        self.heavens.rocks.push((at, f.size));
        if f.size >= COMET_SIZE {
            self.wild.lights.push((at, [0.8, 0.85, 1.0], 60.0));
            for _ in 0..2 {
                let v = self.wild.ball() * 3.0;
                self.wild.spark(at + v, v, 2.6, super::blast::SMOKE, 2.6, [0.62, 0.68, 0.78]);
                self.wild.spark(at, v, 0.9, super::blast::FLAME, 2.4, [1.0, 0.62, 0.26]);
            }
        }
        // One puff every few metres, however long the frame was.
        let puffs = (dt / 0.03).ceil().clamp(1.0, 8.0);
        for k in 0..puffs as u32 {
            if self.heavens.fire.len() < MAX_FIRE {
                let at = self.path(f, left + dt * f64::from(k) / puffs, ground);
                self.heavens.fire.push((at, 1.4));
            }
        }
    }

    fn land_stone(&mut self, f: &Fall, chunks: &mut ChunkStreamer) -> usize {
        let floor = chunks.ground_below(f.to, self.position().length() + 60.0, &self.generator, self.planet.radius_m);
        let at = f.to * floor;
        let far = at.distance(self.astronaut);
        let (east, north) = crate::universe::v10::frame(f.to);
        for k in 0..8_u32 {
            let (s, c) = (f64::from(k) * std::f64::consts::FRAC_PI_4).sin_cos();
            if self.heavens.fire.len() < MAX_FIRE {
                self.heavens.fire.push((at + f.to * (1.0 + f64::from(k % 3)) + (east * c + north * s) * f.size, 0.9));
            }
            if self.feedback_bursts.len() < 30 {
                self.feedback_bursts.push((at + f.to * 0.8, [0.5, 0.42, 0.35]));
            }
        }
        let loaded = far < DIG_M && chunks.chunks.contains_key(&chunks.grid.chunk(at - f.to * 0.5));
        let ore = minerals::fallen_ore(self.planet.seed, f.hash);
        // Nothing is dug where somebody built, nor in water.
        let mut cells = if loaded { self.dent(chunks, at, f.size, f.size * 0.45, None, [ore; 3]) } else { Vec::new() };
        // Only who leads this place writes; the others receive it.
        let leads = self.party.leads();
        let free = !cells.is_empty() && leads;
        let comet = f.size >= COMET_SIZE;
        let kind = if comet { arsenal::COMET } else { arsenal::STONE };
        let digs = free && comet && self.is_wild(chunks, at, arsenal::CHARGES[kind].hole + 2.0);
        self.explode(kind, at, chunks, digs, leads, true);
        self.biosphere.bang = Some((at, FRIGHT_M));
        if !free {
            return 0;
        }
        // Measured as `dent` does it: the floor may be the top of a thin slab.
        let deepest = f.to * (floor - (f.size * 0.45).round().max(1.0) - 0.1);
        for (a, b) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)].into_iter().take(2 + (f.size as usize)) {
            let (pos, xyz) = chunks.grid.cell(deepest + east * a + north * b);
            cells.retain(|c| (c.0, c.1) != (pos, xyz));
            cells.push((pos, xyz, Voxel { id: ore, orientation: 0, state_data: 0 }));
        }
        let written = chunks.edit_many(&cells).unwrap_or(0);
        if written > 0 {
            let name = crate::items::definition(ore).map_or(String::new(), |d| d.name);
            self.once(SkyEvent::MeteorShower as u8 + 10, (f.day.floor()) as i64, Mood::Info, || {
                format!("Um meteorito abriu uma cratera a {far:.0} m daqui. No fundo há {name}, que veio do espaço.")
            });
        }
        written
    }

    /// Says something once per event of the sky, when Vesper is free: a line
    /// over another would be lost.
    fn once(&mut self, kind: u8, day: i64, mood: Mood, text: impl FnOnce() -> String) -> bool {
        if self.vesper.current.is_some() {
            return false;
        }
        let first = self.heavens.told.insert((self.planet.seed, kind, day));
        if first {
            self.vesper.announce("sky", mood, text());
        }
        first
    }

    fn tell_sky(&mut self, day: f64) {
        let (seed, moon) = (self.planet.seed, self.environment.moon);
        if self.mode == Mode::Mothership || self.altitude() > 3000.0 || !crate::universe::formation::v10(seed) {
            return;
        }
        let noon = self.environment.noon_at(self.astronaut.to_array());
        let today = day.floor() as i64;
        let minutes = |d: f64| (d * self.environment.day_period_s() / 60.0).max(1.0);
        if let Some(at) = heavens::next_eclipse(seed, moon, day - heavens::ECLIPSE_HALF, noon, 1) {
            let left = at - day;
            if left > 0.02 && left < heavens::ECLIPSE_HALF + WARN_DAYS {
                let min = minutes(left);
                self.once(0, at.floor() as i64, Mood::Warn, || format!("Eclipse total em uns {min:.0} min. Vai escurecer e esfriar, e o que caça à noite sai mais cedo."));
            } else if left.abs() < 0.015 && self.environment.sun_elevation(self.astronaut.to_array()) > 0.1 && self.once(1, at.floor() as i64, Mood::Info, || format!("Totalidade! +{WITNESS_XP} XP por testemunhar o eclipse.")) {
                self.progress.xp += WITNESS_XP;
                self.chronicle("Eclipse total observado da superfície.".into());
            }
        }
        if atlas::happens(seed, false, false, SkyEvent::MeteorShower, today)
            && self.once(2, today, Mood::Warn, || "Hoje este mundo cruza um rastro de detritos: vão cair pedras do céu o dia todo. Fique perto de um abrigo, e olho nas crateras.".into())
        {
            self.progress.xp += WITNESS_XP;
            self.chronicle("Chuva de meteoros sobre este mundo.".into());
        }
        if self.giant_moon() {
            let body = if self.is_moon() { "O gigante gasoso" } else { "A lua" };
            self.once(3, today, Mood::Info, || format!("{body} está no ponto mais próximo daqui: hoje os peixes mordem mais e vêm aos pares."));
        }
        if self.heavens.bloom > 0.3 {
            // One flowering lasts a few days: counted by year, or by moon.
            let which = if climate_v10::seasons(seed) == 0 { today } else { (day / climate_v10::year_days(seed)).floor() as i64 };
            if self.once(4, which, Mood::Info, || "O planeta entrou em florada: os campos se cobriram de flores. As abelhas trabalham até sem lavoura, e cada planta colhida rende o dobro.".into()) {
                self.progress.xp += WITNESS_XP;
                self.chronicle("Florada: os campos deste mundo se cobriram de flores.".into());
            }
        }
        if space_v10::ring(seed).is_some() && self.environment.shaded {
            self.once(5, 0, Mood::Info, || "Essa penumbra é a sombra dos anéis passando por aqui. Esfria, e as plantas crescem mais devagar.".into());
        }
    }

    /// Lines about the sky of this place for the dossier.
    pub fn sky_reading(&self) -> Vec<String> {
        let (seed, moon, day) = (self.planet.seed, self.environment.moon, self.local_day());
        let mut lines = Vec::new();
        let light = self.environment.light_at(self.astronaut.to_array());
        if light < 0.98 {
            lines.push(format!("Luz do Sol agora: {:.0}%", light * 100.0));
        }
        let noon = self.environment.noon_at(self.astronaut.to_array());
        if let Some(at) = heavens::next_eclipse(seed, moon, day, noon, 30) {
            lines.push(if at - day < heavens::ECLIPSE_HALF {
                "Eclipse em curso aqui".into()
            } else {
                format!("Eclipse visto daqui em {:.1} dias, ao meio-dia", at - day).replace('.', ",")
            });
        }
        let dir = self.astronaut.normalize_or_zero();
        if self.heavens.bloom > 0.3 {
            lines.push("Florada em curso nesta região".into());
        } else if let Some(at) = heavens::next_bloom(seed, moon, dir, day, 30.0) {
            lines.push(format!("Próxima florada aqui em uns {:.0} dias", (at - day).ceil()));
        }
        lines
    }

    /// `/ceu`: the clock goes on to the next event of the sky here.
    pub fn await_sky(&mut self, what: &str) -> String {
        (self.environment.moon, self.environment.giant) = (self.has_moon(), self.is_moon());
        let (seed, moon, day) = (self.planet.seed, self.environment.moon, self.local_day());
        let noon = self.environment.noon_at(self.astronaut.to_array());
        let next = |e: SkyEvent| (day.ceil() as i64..day.ceil() as i64 + 400).find(|d| atlas::happens(seed, moon, false, e, *d));
        let to = match what {
            "eclipse" => heavens::next_eclipse(seed, moon, day + 0.1, noon, 400).map(|d| d - heavens::ECLIPSE_HALF - 0.02),
            // By night, when they are best seen.
            "meteoros" => next(SkyEvent::MeteorShower).map(|d| d as f64 + (noon + 0.45).rem_euclid(1.0)),
            "lua" => next(SkyEvent::GiantMoon).map(|d| d as f64 + (noon + 0.4).rem_euclid(1.0)),
            "florada" => {
                let dir = self.astronaut.normalize_or_zero();
                // The first morning in full flower, or as close as it gets.
                heavens::next_bloom(seed, moon, dir, day + 0.1, 400.0).map(|d| {
                    let full = |t: &f64| heavens::bloom(seed, moon, dir, *t) > 0.7;
                    let hours = (0..60).map(|i| d + f64::from(i) * 0.05);
                    hours.clone().find(|t| full(t) && ((t - noon + 0.5).rem_euclid(1.0) - 0.42).abs() < 0.08).or_else(|| hours.clone().find(full)).unwrap_or(d)
                })
            }
            "vento" => self.day_of_wind(),
            _ => return "Use: /ceu eclipse | meteoros | lua | florada | vento".into(),
        };
        let Some(to) = to.filter(|t| *t > day) else { return "Isso não acontece no céu deste mundo.".into() };
        self.environment.time_s = to * self.environment.day_period_s();
        self.environment.daylight = self.environment.daylight_at(self.astronaut.to_array());
        self.heavens.round = 0.0;
        format!("O relógio andou {} dias.", format!("{:.1}", to - day).replace('.', ","))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{navigation::MothershipNavigationController, universe::props::PropKind, voxel::chunk::ChunkData};

    /// A player on the ground of a real world that passes the test.
    fn on(test: impl Fn(&Planet, bool) -> bool) -> Game {
        for seed in 0..80 {
            let nav = MothershipNavigationController::new(seed);
            for (i, p) in nav.planets().iter().enumerate() {
                let moon = p.is_moon() || nav.planets().iter().any(|m| m.moon_of == Some(i));
                if p.landable() && !crate::universe::twilight::locked(p.seed) && test(p, moon) {
                    let mut g = Game::new(p.clone(), seed);
                    g.travel_planet(i).unwrap();
                    g.mode = Mode::Foot;
                    g.astronaut = DVec3::X * (g.generator.surface_radius(to_core(DVec3::X), p.radius_m) + 1.0);
                    (g.environment.moon, g.environment.giant) = (g.has_moon(), g.is_moon());
                    assert_eq!(g.environment.moon, moon);
                    return g;
                }
            }
        }
        panic!("no such world");
    }

    #[test]
    fn an_eclipse_brings_night_and_cold_at_noon_but_no_bedtime() {
        let mut g = on(|p, moon| moon && p.is_moon());
        let at = g.astronaut.to_array();
        let said = g.await_sky("eclipse");
        assert!(said.contains("andou"), "{said}");
        let period = g.environment.day_period_s();
        let step = |g: &mut Game| g.environment.tick(0.01, at, 0.0, 290.0, false);
        step(&mut g);
        let (light, warm) = (g.environment.daylight, g.environment.temperature_k);
        g.environment.time_s += (heavens::ECLIPSE_HALF + 0.02) * period;
        step(&mut g);
        assert!(light > 0.7 && g.environment.daylight < 0.1, "{light} then {}", g.environment.daylight);
        assert!(g.environment.sun_elevation(at) > 0.95, "the sun is up there");
        assert!(g.environment.temperature_k < warm - 15.0 || g.environment.weather != crate::simulation::environment::Weather::Clear);
        assert!(g.environment.shaded && !g.environment.resting_time(0.25));
        g.tell_sky(g.local_day());
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("Eclipse")));
        // The drawn moon stands on the sun.
        let (d, _) = g.environment.moon_at(at).unwrap();
        assert!(d.dot(g.environment.sun_direction()) > 0.9999);
        g.environment.time_s += 0.1 * period;
        step(&mut g);
        assert!(g.environment.daylight > 0.6 && !g.environment.shaded);
    }

    /// Ground around the player, as the generator makes it.
    fn land(g: &Game, reach: f64) -> ChunkStreamer {
        let mut s = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
        let grid = s.grid;
        let (e, n) = crate::universe::v10::frame(g.astronaut.normalize());
        let steps = (reach / 12.0) as i32;
        let mut found = std::collections::BTreeSet::new();
        for a in -steps..=steps {
            for b in -steps..=steps {
                for h in -2..=1 {
                    let c = grid.chunk(g.astronaut + e * f64::from(a) * 12.0 + n * f64::from(b) * 12.0 + g.astronaut.normalize() * f64::from(h) * 12.0);
                    found.insert((c.x, c.y, c.z));
                }
            }
        }
        for (x, y, z) in found {
            let pos = crate::voxel::chunk::ChunkPos { x, y, z };
            s.seed([(pos, ChunkData::generate(pos, &g.generator, g.planet.radius_m))]);
        }
        s
    }

    #[test]
    fn a_stone_digs_wild_ground_leaves_foreign_ore_and_spares_buildings() {
        let mut g = on(|p, _| crate::universe::ecology::biosphere(p.seed) && !PlanetGenerator::new(p.seed).sea().is_some_and(|(_, level)| {
            PlanetGenerator::new(p.seed).surface_radius(to_core(DVec3::X), p.radius_m) < p.radius_m + level + 5.0
        }));
        let mut chunks = land(&g, 36.0);
        let up = g.astronaut.normalize();
        let (e, _) = crate::universe::v10::frame(up);
        let mut dug = None;
        for k in 0..16 {
            let a = f64::from(k) * 0.39;
            let to = (g.astronaut + (e * a.cos() + up.cross(e) * a.sin()) * 20.0).normalize();
            let f = Fall { hash: 77, to, day: g.local_day(), size: 3.0 };
            g.health = 100.0;
            if g.land_stone(&f, &mut chunks) > 0 {
                dug = Some(f);
                break;
            }
        }
        let f = dug.expect("no open ground around");
        assert_eq!(g.health, 100.0, "twenty metres away is far enough");
        assert!(g.biosphere.bang.is_some() && g.camera_kick > 0.0);
        let ore = minerals::fallen_ore(g.planet.seed, 77);
        let floor = chunks.ground_below(f.to, g.astronaut.length() + 20.0, &g.generator, g.planet.radius_m);
        let below = chunks.voxel_at(f.to * (floor - 0.2), &g.generator, g.planet.radius_m);
        assert_eq!(below.id, ore, "the stone lies at the bottom");
        // Wild moss gives way like the ground it covers; laid moss does not.
        let moss = Voxel { id: crate::simulation::block_ticks::MOSS, orientation: 0, state_data: 0 };
        let mut mossy = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(std::sync::Arc::new(crate::voxel::storage::DeltaStore::in_memory())));
        let under = f.to * (g.generator.surface_radius(to_core(f.to), g.planet.radius_m) - 0.5);
        let (pos, x) = mossy.grid.cell(under);
        let mut wood = ChunkData::generate(pos, &g.generator, g.planet.radius_m);
        wood.set(x[0].into(), x[1].into(), x[2].into(), moss);
        mossy.seed([(pos, wood)]);
        assert_eq!(g.natural(&mossy, under), Some(moss));
        mossy.edit(pos, x, Voxel::AIR).unwrap();
        mossy.edit(pos, x, moss).unwrap();
        assert_eq!(g.natural(&mossy, under), None);
        // The hole is no longer wild ground, like any place somebody changed.
        assert_eq!(g.land_stone(&f, &mut chunks), 0);
        // One too close hurts.
        g.astronaut = f.to * (floor + 1.0) + e * 6.0;
    }

    #[test]
    fn showers_reach_the_player_as_the_clock_runs() {
        let mut g = on(|p, _| crate::universe::formation::v10(p.seed) && p.atmosphere().surface_pressure_pa > 0.0);
        assert!(g.await_sky("meteoros").contains("andou"));
        let mut chunks = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
        let mut seen = 0;
        for _ in 0..8000 {
            g.environment.time_s += 0.05;
            g.tick_heavens(0.05, &mut chunks);
            seen = seen.max(g.heavens.burning.len());
            assert!(g.heavens.fire.len() <= MAX_FIRE && (g.heavens.burning.is_empty() || !g.heavens.fire.is_empty()));
            g.heavens.fire.clear();
            g.feedback_bursts.clear();
            g.sounds.clear();
        }
        assert!(seen > 0, "no stone in 400 s");
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("meteoros")));
        // A jump of the clock drops nothing at once.
        g.environment.time_s += 500.0;
        g.tick_heavens(0.05, &mut chunks);
        assert!(g.heavens.burning.is_empty());
    }

    #[test]
    fn the_flowering_pays_twice_and_redraws_the_land() {
        let mut g = on(|p, _| crate::universe::ecology::biosphere(p.seed) && climate_v10::seasons(p.seed) == 4);
        let mut chunks = ChunkStreamer::new(17, g.planet.seed, g.planet.radius_m, None);
        g.environment.time_s = 0.0;
        g.tick_heavens(0.05, &mut chunks);
        let (closed, version) = (g.bloom_share(), g.cover_version());
        assert!(g.await_sky("florada").contains("andou"));
        g.tick_heavens(0.05, &mut chunks);
        assert!(closed == 0.0 && g.bloom_share() > 0.5 && g.cover_version() != version);
        let biome = g.generator.biome_at(to_core(g.astronaut));
        let plant = |kind| crate::universe::props::Prop { cutout: 5, id: 9, species: None, position: g.astronaut, yaw: 0.0, scale: 1.0, kind, params: crate::universe::props::genome(1, biome, kind), yields: 400, emissive: 0.0 };
        assert_eq!((g.bloom_yield(&plant(PropKind::Flower)), g.bloom_yield(&plant(PropKind::Boulder))), (2, 1));
    }
}

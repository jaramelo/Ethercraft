//! Living storms in play: what falls now, what the last ones left on the
//! ground around the player, and the seeds that can be gathered meanwhile
//! (see `universe::livestorm`).
use super::*;
use crate::{
    ecomemory::YEAR_S,
    universe::{cover_species, ecology as habitats, food_plants, livestorm::{self, Bed, Cargo, Sown, GLOW_DAYS, SHIFT_S, SPROUT_DAYS}, props::Prop},
    vesper::Mood,
};
use std::sync::Arc;

const ROUND_S: f64 = 1.0;
/// Moving this far looks the land up again.
const STEP_M: f64 = 250.0;
const REACH_M: f64 = 200.0;
/// Passing rains whose plants are followed at once.
const RAINS: usize = 2;
/// Seconds between two seeds that land beside the player, and how many a rain has.
const SEED_EVERY_S: f64 = 22.0;
const SEEDS: u32 = 4;
const WITNESS_XP: u32 = 25;
const NEWCOMER_XP: u32 = 15;
/// Glow spores a shining plant gives.
const SPORES: u16 = crate::items::HARVEST_BASE + 2;

#[derive(Default)]
pub struct Storms {
    round: f64,
    /// Planet, shift, year, place and flags the lists below were made for.
    seen: Option<(u64, i64, i64, DVec3, bool)>,
    pub cargo: Option<Cargo>,
    /// `/clima` holds one kind; since when.
    pub forced: Option<(Cargo, f64)>,
    /// Newcomers around, the strongest first.
    pub sown: Arc<[Sown]>,
    /// Part of the plants that shine, 0..1, in steps.
    pub glow: f64,
    /// Changes with the two above.
    pub stamp: usize,
    origins: std::collections::HashMap<u64, Option<(DVec3, u16)>>,
    fall: f64,
    fallen: (u64, u32),
}

/// Shares change in steps: each one rebuilds the plants.
fn step(x: f64) -> f64 {
    (x * 8.0).round() / 8.0
}

/// Compass point and distance from one place to a far one.
pub(super) fn whence(at: DVec3, from: DVec3) -> String {
    let (east, north) = crate::universe::v10::frame(at.normalize());
    let d = from.normalize() - at.normalize();
    const POINTS: [&str; 8] = ["norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste"];
    let turn = d.dot(east).atan2(d.dot(north)).to_degrees().rem_euclid(360.0);
    format!("{:.0} km a {}", at.normalize().angle_between(from.normalize()) * at.length() / 1000.0, POINTS[(turn / 45.0).round() as usize % 8])
}

impl Game {
    fn origin_of(&mut self, key: u64, at: DVec3) -> Option<(DVec3, u16)> {
        if self.storms.origins.len() > 64 {
            self.storms.origins.clear();
        }
        let (generator, radius) = (&self.generator, self.planet.radius_m);
        *self.storms.origins.entry(key).or_insert_with(|| livestorm::origin(generator, radius, at, key))
    }

    fn rain_cargo(&self, at: DVec3, time_s: f64) -> Option<Cargo> {
        let day = time_s / self.environment.day_period_s().max(1.0);
        let sky = self.environment.sky_at(time_s, at.to_array(), self.air_at(at, day));
        livestorm::cargo(self.planet.seed, at, time_s, sky)
    }

    /// Newcomers of the great storm of a bed, in the given year.
    fn settlers(&mut self, bed: &Bed, year: f64) -> Option<Sown> {
        let share = step(livestorm::settled(bed.since(year).0));
        if share <= 0.0 {
            return None;
        }
        let key = bed.key(year);
        let (from, biome) = self.origin_of(key, bed.center)?;
        Some(Sown { key, from, biome, share, bed: Some((bed.center, bed.reach)) })
    }

    /// Everything that storms left within reach of the player.
    fn look_for_newcomers(&mut self) {
        let (planet, radius, at, now, year) = (self.planet.seed, self.planet.radius_m, self.astronaut, self.environment.time_s, self.world_year());
        let day = self.environment.day_period_s().max(1.0);
        let mut found: Vec<Sown> = Vec::new();
        let mut glow = 0.0_f64;
        if self.environment.living {
            for bed in livestorm::beds(planet, radius, at, REACH_M) {
                found.extend(self.settlers(&bed, year));
            }
            let shift = (now / SHIFT_S).floor();
            let back = (SPROUT_DAYS * day / SHIFT_S).ceil() as i64;
            let mut rains = 0;
            for k in 0..=back {
                let began = (shift - k as f64) * SHIFT_S;
                if began < 0.0 || rains >= RAINS {
                    break;
                }
                let days = (now - began) / day;
                match self.rain_cargo(at, began + 0.5) {
                    Some(Cargo::Glow) if days < GLOW_DAYS => glow = glow.max(0.7 * (1.0 - days / GLOW_DAYS)),
                    Some(Cargo::Seeds) => {
                        let key = livestorm::shift_key(planet, at, began + 0.5);
                        if let Some((from, biome)) = self.origin_of(key, at) {
                            rains += 1;
                            found.push(Sown { key, from, biome, share: step(livestorm::sprouting(days)), bed: None });
                        }
                    }
                    _ => {}
                }
            }
            if let Some((cargo, since)) = self.storms.forced {
                let days = (now - since).max(0.0) / day;
                match cargo {
                    Cargo::Glow => glow = 0.7,
                    Cargo::Seeds => {
                        let key = crate::core::seed::mix64(planet ^ since.to_bits());
                        if let Some((from, biome)) = self.origin_of(key, at) {
                            found.push(Sown { key, from, biome, share: step(livestorm::sprouting(days.min(1.0))), bed: None });
                        }
                    }
                }
            }
        }
        found.retain(|s| s.share > 0.0);
        found.sort_by(|a, b| b.share.total_cmp(&a.share).then(a.key.cmp(&b.key)));
        let glow = step(glow);
        if found[..] != self.storms.sown[..] || glow != self.storms.glow {
            self.storms.sown = found.into();
            self.storms.glow = glow;
            self.storms.stamp += 1;
        }
    }

    pub(super) fn tick_livestorm(&mut self, dt: f64) {
        self.storms.round += dt;
        if self.storms.round < ROUND_S {
            return;
        }
        let past = std::mem::take(&mut self.storms.round);
        let (planet, now) = (self.planet.seed, self.environment.time_s);
        if self.environment.weather_lock.is_none() {
            self.storms.forced = None;
        }
        self.storms.cargo = match self.storms.forced {
            Some((cargo, _)) if self.environment.living => Some(cargo),
            _ if self.environment.weather_lock.is_some() => None,
            _ => livestorm::cargo(planet, self.astronaut, now, (self.environment.weather, self.environment.extreme)),
        };
        // Steps inside a shift are looked at four times.
        let slot = (now / SHIFT_S * 4.0).floor() as i64;
        let here = (planet, slot, self.world_year() as i64, self.astronaut, self.storms.forced.is_some());
        let same = self.storms.seen.is_some_and(|s| (s.0, s.1, s.2, s.4) == (here.0, here.1, here.2, here.4) && s.3.distance(here.3) < STEP_M);
        if !same {
            self.storms.seen = Some(here);
            self.look_for_newcomers();
        }
        if self.mode != Mode::Foot || self.cave_depth() > 3.0 {
            return;
        }
        let Some(cargo) = self.storms.cargo else { return };
        self.tell_storm(cargo);
        if cargo == Cargo::Seeds {
            self.drop_seeds(past);
        }
    }

    fn tell_storm(&mut self, cargo: Cargo) {
        let from = self.storms.sown.iter().find(|s| s.bed.is_none()).map(|s| s.from);
        // Told once the first ones sprout; barren skies bring nothing to tell.
        if cargo == Cargo::Seeds && from.is_none() {
            return;
        }
        let key = livestorm::shift_key(self.planet.seed, self.astronaut, self.environment.time_s) ^ cargo as u64;
        if self.vesper.current.is_some() || !self.seen_changes.insert(key) {
            return;
        }
        let first = self.awakened_ruins.insert(crate::sensors::found_key(self.planet.seed, 0x4c53 ^ cargo as u64));
        let text = match cargo {
            Cargo::Glow => "Esta chuva está viva: as nuvens trazem microrganismos que brilham no escuro. Até amanhã as plantas molhadas ficam acesas e dão esporos luminosos.".into(),
            Cargo::Seeds => {
                let place = from.map_or("de longe".into(), |f| format!("de {} daqui", whence(self.astronaut, f)));
                format!("O vento trouxe sementes {place}. Algumas caem perto de você, e plantas novas vão brotar por uns {SPROUT_DAYS:.0} dias.")
            }
        };
        self.vesper.announce("live_storm", Mood::Info, text);
        if first {
            self.progress.xp += WITNESS_XP;
            self.chronicle(format!("Primeira {} vista neste mundo.", cargo.label()));
        }
    }

    /// Seeds of crops that grow where the rain comes from.
    fn drop_seeds(&mut self, past: f64) {
        let Some(s) = self.storms.sown.iter().find(|s| s.bed.is_none()).copied() else { return };
        if self.storms.fallen.0 != s.key {
            self.storms.fallen = (s.key, 0);
        }
        self.storms.fall += past;
        if self.storms.fall < SEED_EVERY_S || self.storms.fallen.1 >= SEEDS {
            return;
        }
        self.storms.fall = 0.0;
        self.storms.fallen.1 += 1;
        let (planet, radius) = (self.planet.seed, self.planet.radius_m);
        let c = habitats::community(&self.generator, radius, s.from);
        let k = food_plants::temperature(planet, radius, s.from);
        let hash = crate::core::seed::mix64(s.key ^ u64::from(self.storms.fallen.1));
        let slot = (0..food_plants::COUNT).map(|i| ((hash % u64::from(food_plants::COUNT)) as u8 + i) % food_plants::COUNT).find(|i| food_plants::species(planet, *i).suits(c.kind, k, c.moisture));
        // Wild land without crops sends the seeds of its grasses: fibre.
        let id = slot.map_or(crate::items::HARVEST_BASE, food_plants::seed_id);
        let (east, north) = crate::universe::v10::frame(self.astronaut.normalize());
        let turn = crate::universe::v10::unit(hash, 3) * std::f64::consts::TAU;
        let at = self.astronaut + (east * turn.cos() + north * turn.sin()) * 3.0 + self.astronaut.normalize() * 3.0;
        self.drops.spawn(id, 1, at, DVec3::ZERO);
    }

    /// Changes when the plants around must be drawn again.
    pub(super) fn storm_stamp(&self) -> usize {
        self.storms.stamp
    }

    /// Harvest of a plant that a storm touched.
    pub(super) fn storm_harvest(&mut self, prop: &Prop) {
        if prop.emissive > 1.0 && self.storms.glow > 0.0 && livestorm::shines(prop.id, self.storms.glow) {
            self.inventory.add_block(SPORES);
        }
        let planet = self.planet.seed;
        let Some(s) = self.storms.sown.iter().find(|s| s.owns(planet, prop)).copied() else { return };
        let Some(species) = prop.species else { return };
        if self.awakened_ruins.insert(crate::sensors::found_key(planet, species.id)) {
            self.progress.xp += NEWCOMER_XP;
            self.chat.print(format!("{}: espécie que veio de {} daqui. +{NEWCOMER_XP} XP", cover_species::name(species.id, prop.kind), whence(self.astronaut, s.from)));
        }
    }

    /// `/clima brilho` and `/clima sementes`.
    pub fn force_storm(&mut self, cargo: Cargo) -> String {
        use crate::simulation::environment::Weather;
        if !self.environment.living {
            return "Só chove vida em mundos vivos.".into();
        }
        self.environment.weather_lock = Some(Weather::Rain);
        self.environment.weather = Weather::Rain;
        self.storms.forced = Some((cargo, self.environment.time_s));
        self.storms.seen = None;
        format!("Clima: {}", cargo.label())
    }

    /// Great storms that passed over the landing while the player was away.
    pub(super) fn storm_news(&mut self, left: f64) -> Vec<String> {
        let (then, now, at) = (left / YEAR_S, self.world_year(), self.astronaut);
        if !self.environment.living {
            return Vec::new();
        }
        let beds = livestorm::beds(self.planet.seed, self.planet.radius_m, at, 400.0);
        let mut news = Vec::new();
        for b in beds {
            let since = b.since(now).0;
            if since > now - then {
                continue;
            }
            let Some(s) = self.settlers(&b, now) else { continue };
            let text = format!("Uma grande tempestade semeou esta região há {since:.0} ano(s): plantas de {} ocupam até {:.0}% do campo.", whence(at, s.from), s.share * 100.0);
            self.chronicle(text.clone());
            news.push(text);
        }
        news.truncate(1);
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{simulation::environment::Weather, universe::ground_cover};

    fn meadow() -> Game {
        for planet in (0..60_u64).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x4c56), 17, true).planets) {
            if !planet.landable() || !habitats::biosphere(planet.seed) || crate::universe::twilight::locked(planet.seed) {
                continue;
            }
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            for i in 0..10 {
                let up = DVec3::new(1.0, 0.03 * f64::from(i), 0.1).normalize();
                g.astronaut = up * (g.generator.surface_radius(to_core(up), g.planet.radius_m) + 1.0);
                g.nearby_props = ground_cover::discover(g.planet.seed, g.planet.radius_m, g.astronaut);
                let plants = g.nearby_props.iter().filter(|p| p.species.is_some()).count();
                if plants > 150 && livestorm::origin(&g.generator, g.planet.radius_m, g.astronaut, 1).is_some() {
                    return g;
                }
            }
        }
        panic!("no meadow");
    }

    fn run(g: &mut Game, seconds: usize) {
        for _ in 0..seconds {
            g.environment.time_s += 1.0;
            g.vesper.current = None;
            g.tick_livestorm(1.0);
        }
    }

    #[test]
    fn a_rain_of_seeds_changes_the_meadow_for_some_days() {
        let mut g = meadow();
        g.tick_livestorm(1.0);
        assert!(g.force_storm(Cargo::Seeds).contains("sementes"));
        let version = g.cover_version();
        run(&mut g, 400);
        assert_eq!(g.storms.cargo, Some(Cargo::Seeds));
        let s = *g.storms.sown.iter().find(|s| s.bed.is_none()).expect("nothing sprouted");
        assert!(s.share >= 0.375 && g.cover_version() != version);
        assert_eq!(g.storms.fallen.1, SEEDS, "seeds fell beside the player, and only so many");
        let mut props = g.nearby_props.clone();
        livestorm::sow(&mut props, g.planet.seed, &g.storms.sown);
        let new = *props.iter().find(|p| s.owns(g.planet.seed, p)).expect("no newcomer");
        let xp = g.progress.xp;
        g.storm_harvest(&new);
        assert_eq!(g.progress.xp, xp + NEWCOMER_XP);
        g.storm_harvest(&new);
        assert_eq!(g.progress.xp, xp + NEWCOMER_XP, "a species counts once");
        // The sky let go: what was forced is gone with it.
        g.environment.weather_lock = None;
        g.environment.weather = Weather::Clear;
        run(&mut g, 2);
        assert!(g.storms.forced.is_none());
    }

    #[test]
    fn after_a_glowing_rain_plants_give_spores() {
        let mut g = meadow();
        g.force_storm(Cargo::Glow);
        run(&mut g, 3);
        assert!(g.storms.glow > 0.5);
        let mut props = g.nearby_props.clone();
        livestorm::light(&mut props, g.storms.glow);
        let lit: Vec<_> = props.iter().filter(|p| p.emissive > 1.0 && livestorm::shines(p.id, g.storms.glow)).copied().collect();
        assert!(lit.len() > 50);
        let spores = |g: &Game| g.inventory.slots.iter().filter(|s| s.id == SPORES).map(|s| u32::from(s.count)).sum::<u32>();
        let had = spores(&g);
        g.storm_harvest(&lit[0]);
        g.storm_harvest(&g.nearby_props[0].clone());
        assert_eq!(spores(&g), had + 1);
        assert!(g.force_storm(Cargo::Glow).contains("luminosa"));
        g.environment.living = false;
        assert!(g.force_storm(Cargo::Glow).contains("vivos"));
    }

    #[test]
    fn natural_rains_do_it_too_and_everybody_sees_the_same() {
        let mut g = meadow();
        let at = g.astronaut;
        let first = (0..6000).map(|k| f64::from(k) * SHIFT_S + 1.0).find(|t| g.rain_cargo(at, *t) == Some(Cargo::Seeds) && livestorm::origin(&g.generator, g.planet.radius_m, at, livestorm::shift_key(g.planet.seed, at, *t)).is_some()).expect("it never rains seeds");
        g.environment.time_s = first + 110.0;
        g.storms.seen = None;
        g.look_for_newcomers();
        let during = g.storms.sown.iter().find(|s| s.bed.is_none()).map(|s| s.key);
        assert_eq!(during, Some(livestorm::shift_key(g.planet.seed, at, first)));
        let mut other = Game::new(g.planet.clone(), 17);
        (other.astronaut, other.environment.time_s, other.mode) = (at, first + 110.0, Mode::Foot);
        other.progress.years = g.progress.years;
        other.look_for_newcomers();
        assert_eq!(other.storms.sown, g.storms.sown);
    }

    #[test]
    fn decades_later_the_landing_has_other_plants() {
        let mut g = meadow();
        let (planet, radius) = (g.planet.seed, g.planet.radius_m);
        let year = g.world_year();
        let beds = livestorm::beds(planet, radius, g.astronaut, 20_000.0);
        // One that is about to be sown, in land that takes the seeds.
        let bed = beds.into_iter().filter(|b| { let (s, e) = b.since(year); s > 61.0 && livestorm::origin(&g.generator, radius, b.center, b.key(year + e - s + 1.0)).is_some() }).min_by(|a, b| (a.since(year).1 - a.since(year).0).total_cmp(&(b.since(year).1 - b.since(year).0))).expect("no bed");
        g.astronaut = bed.center;
        g.look_for_newcomers();
        assert!(!g.storms.sown.iter().any(|s| s.bed == Some((bed.center, bed.reach))));
        let left = g.world_clock();
        let (since, every) = bed.since(year);
        g.progress.years += every - since + 10.0;
        let news = g.storm_news(left).join(" ");
        assert!(news.contains("há 10 ano(s)"), "{news}");
        g.look_for_newcomers();
        assert!(g.storms.sown.iter().any(|s| s.bed == Some((bed.center, bed.reach)) && s.share > 0.5));
    }
}

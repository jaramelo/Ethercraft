//! The caves as a world of their own: who lives in each province, what the
//! player's hunt does to it and what the years changed down there.
use super::*;
use crate::{
    ecomemory::{Toll, YEAR_S},
    simulation::exobio::Creature,
    universe::{
        caves,
        exobio::{self, ExobiologySpawnContext, Id},
        underworld::{self, Community, DEEP_M},
    },
    voxel::block::Voxel,
};

/// Provinces remembered for the news of a return.
const MAX_CAVES: usize = 256;
/// One site in four still takes a wanderer from the general draw.
const WANDERERS: u64 = 4;

impl Game {
    fn cave_year(&self) -> f64 {
        self.world_clock() / YEAR_S
    }

    /// The cave community at `at`; none at the surface or before v14.
    pub fn cave_community(&self, at: DVec3) -> Option<Community> {
        let (planet, radius) = (self.planet.seed, self.planet.radius_m);
        if !crate::universe::formation::v14(planet) || self.in_nest(at) || self.in_hill(at) {
            return None;
        }
        let depth = self.generator.surface_radius(to_core(at.normalize()), radius) - at.length();
        if depth < DEEP_M {
            return None;
        }
        let cave = caves::biome_at(planet, to_core(at), depth, self.generator.biome_at(to_core(at)));
        Community::new(planet, underworld::place(cave, at))
    }

    fn cave_numbers(&self, c: &Community) -> Vec<f64> {
        let left = self.biosphere.thinned.get(&c.place).map_or(&[][..], Vec::as_slice);
        c.numbers(self.cave_year(), left)
    }

    /// Who lives at a site of the caves. None leaves it to the general draw.
    pub(super) fn cave_resident(&self, hash: u64, rooted: bool, at: DVec3, context: &ExobiologySpawnContext) -> Option<Option<Id>> {
        if !context.place.underground || crate::core::seed::mix64(hash ^ 0x5741_4e44) % WANDERERS == 0 {
            return None;
        }
        let c = self.cave_community(at)?;
        // Fed by the rock: a dead surface does not matter here.
        let fed = ExobiologySpawnContext { living: true, ..*context };
        Some(c.settler(hash, rooted, self.cave_year(), &self.cave_numbers(&c)).filter(|id| exobio::viability(*id, &fed) > 0.0))
    }

    pub(super) fn record_cave_kill(&mut self, dead: &Creature) {
        let Some(c) = self.cave_community(dead.position) else { return };
        let Some(slot) = c.slot(dead.id) else { return };
        let (planet, clock) = (self.planet.seed, self.world_clock());
        let (role, name) = (c.cast[usize::from(slot)].1, dead.phylum().name);
        let toll = self.progress.memory.thin(planet, c.place, slot, underworld::toll(role), clock);
        self.biosphere.thinned = self.progress.memory.thinned(planet, clock).into();
        match toll {
            Toll::Fine => {}
            Toll::Falling => self.vesper.announce(
                "cave_falling",
                crate::vesper::Mood::Warn,
                format!("Já restam menos da metade de {name} nestas cavernas. Aqui embaixo, quem come depende de poucos."),
            ),
            Toll::Extinct => {
                self.vesper.announce(
                    "cave_extinct",
                    crate::vesper::Mood::Warn,
                    format!("Esse era o último {name} desta província. Só outra caverna pode repovoar esta, e leva décadas."),
                );
                self.chronicle(format!("Extinção no subsolo: {name}."));
            }
        }
    }

    /// Greets a province the first time it is walked.
    pub(super) fn enter_cave(&mut self) {
        let Some(c) = self.cave_community(self.astronaut) else { return };
        let key = (self.planet.seed, c.place);
        if self.progress.memory.caves.contains(&key) {
            return;
        }
        let known = &mut self.progress.memory.caves;
        if known.len() >= MAX_CAVES {
            known.remove(0);
        }
        known.push(key);
        self.progress.xp += 15;
        let year = self.cave_year();
        let state = if c.dormant(year) { "Agora está quase tudo dormindo" } else { "Está tudo desperto" };
        self.vesper.announce(
            "cave_province",
            crate::vesper::Mood::Info,
            format!("{}: a vida daqui não precisa do sol. A energia vem de {}. {state}, e isso muda em uns {} anos.", c.cave.label(), underworld::source(c.cave), c.turns_in(year)),
        );
    }

    /// The cave around the player for the field guide: cast, plenty and year.
    pub fn cave_reading(&self) -> Option<(Community, Vec<f64>, f64)> {
        let c = self.cave_community(self.astronaut).filter(|_| self.mode == Mode::Foot)?;
        let numbers = self.cave_numbers(&c);
        Some((c, numbers, self.cave_year()))
    }

    /// Known provinces that fell asleep or woke since `left`.
    pub(super) fn cave_news(&self, left: f64) -> Vec<String> {
        let (then, now) = (left / YEAR_S, self.cave_year());
        let (mut woke, mut slept) = (0, 0);
        for c in self.progress.memory.caves.iter().filter(|k| k.0 == self.planet.seed).filter_map(|k| Community::new(k.0, k.1)) {
            match (c.dormant(then), c.dormant(now)) {
                (true, false) => woke += 1,
                (false, true) => slept += 1,
                _ => {}
            }
        }
        let line = |n: usize, one: &str, many: &str| match n {
            0 => None,
            1 => Some(format!("Uma caverna que você conheceu {one}.")),
            _ => Some(format!("{n} cavernas que você conheceu {many}.")),
        };
        line(woke, "despertou", "despertaram").into_iter().chain(line(slept, "adormeceu", "adormeceram")).collect()
    }

    /// `/tp caverna`: to the closest open cave with room to stand.
    pub fn visit_cave(&mut self) -> String {
        let radius = self.planet.radius_m;
        let (east, north) = crate::universe::v10::frame(self.astronaut.normalize());
        let real = |p: DVec3| self.generator.sample_voxel(to_core(p), radius);
        for ring in 0..40 {
            for turn in 0..12 {
                let a = f64::from(turn) * std::f64::consts::TAU / 12.0;
                let up = (self.astronaut + (east * a.cos() + north * a.sin()) * f64::from(ring) * 12.0).normalize();
                let surface = self.generator.macro_surface_radius(to_core(up), radius);
                for depth in (14..70).step_by(2) {
                    let feet = up * (surface - f64::from(depth));
                    // The cave noise alone rules out nearly every point.
                    let carved = |p: DVec3| caves::is_carved(self.planet.seed, to_core(p), radius, surface - p.length());
                    if ![0.0, 2.0, 4.0].iter().all(|h| carved(feet + up * *h)) || ![east, -east, north, -north].iter().all(|d| carved(feet + *d * 5.0 + up)) {
                        continue;
                    }
                    let Some(drop) = (1..10).find(|d| !carved(feet - up * f64::from(*d))) else { continue };
                    if real(feet) != Voxel::AIR || real(feet + up * 2.0) != Voxel::AIR || !real(feet - up * f64::from(drop + 1)).is_solid() || self.cave_community(feet).is_none() {
                        continue;
                    }
                    self.astronaut = feet;
                    self.creative_flying = true;
                    self.foot_velocity = DVec3::ZERO;
                    return format!("Caverna a {depth} m de profundidade.");
                }
            }
        }
        "Nenhuma caverna espaçosa a menos de 500 m (só em universos v14).".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::underworld::{Role, CAST};

    /// A player inside a cave of a real v14 world.
    fn in_a_cave(living: bool) -> Game {
        for planet in (0..40_u64).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x4341), 14, true).planets) {
            if !planet.landable() || crate::universe::ecology::biosphere(planet.seed) != living {
                continue;
            }
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            if g.visit_cave().starts_with("Caverna a") {
                return g;
            }
        }
        panic!("no cave near any landing site");
    }

    fn residents(g: &Game) -> Vec<Id> {
        let context = g.exo_context(g.astronaut, true);
        (0..4000_u64).filter_map(|h| g.cave_resident(crate::core::seed::mix64(h), h % 2 == 0, g.astronaut, &context)?).collect()
    }

    fn body(g: &Game, id: Id) -> Creature {
        Creature::seen(id, 16, g.astronaut)
    }

    #[test]
    fn caves_keep_their_own_life_even_under_a_dead_surface() {
        for living in [true, false] {
            let g = in_a_cave(living);
            let c = g.cave_community(g.astronaut).unwrap();
            let found = residents(&g);
            assert!(!found.is_empty(), "living={living}");
            assert!(found.iter().all(|id| c.slot(*id).is_some()));
            let up = g.astronaut.normalize();
            assert!(g.cave_community(up * (g.planet.radius_m + 9000.0)).is_none(), "the open air is no cave");
        }
    }

    #[test]
    fn a_hunt_underground_stays_there_and_heals_in_decades() {
        let mut g = in_a_cave(true);
        g.enter_cave();
        g.enter_cave();
        assert_eq!(g.progress.memory.caves.len(), 1);
        let (c, _, _) = g.cave_reading().unwrap();
        let hunter = c.cast[CAST - 1];
        assert_eq!(hunter.1, Role::Hunter);
        for _ in 0..5 {
            g.fell_creature(&body(&g, hunter.0));
        }
        assert_eq!(g.cave_reading().unwrap().1[CAST - 1], 0.0);
        assert!(!residents(&g).iter().any(|id| c.slot(*id) == Some(CAST as u8 - 1)));
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("subsolo")));
        // Next door the same kind is untouched, and so is the land above.
        assert_eq!(g.progress.memory.patches.len(), 1);
        assert_eq!(g.progress.memory.patches[0].place, c.place);
        g.pass_years(90.0);
        g.biosphere.thinned = g.progress.memory.thinned(g.planet.seed, g.world_clock()).into();
        assert!(g.cave_reading().unwrap().1[CAST - 1] > 0.0);
    }

    #[test]
    fn a_return_tells_which_caves_turned() {
        let mut g = in_a_cave(true);
        g.enter_cave();
        let (c, _, year) = g.cave_reading().unwrap();
        let turn = f64::from(c.turns_in(year));
        g.pass_years(turn);
        assert!(g.progress.memory.chronicle.iter().any(|e| e.text.contains("caverna que você conheceu")));
        let text = ron::to_string(&g.progress).unwrap();
        let back: crate::progression::Progress = ron::from_str(&text).unwrap();
        assert_eq!(back.memory.caves, g.progress.memory.caves);
    }

    #[test]
    fn a_kind_kept_aboard_returns_to_the_cave_that_lost_it() {
        let mut g = in_a_cave(true);
        let (c, ..) = g.cave_reading().unwrap();
        let (planet, clock) = (g.planet.seed, g.world_clock());
        let mut sample = crate::vivarium::Sample { id: c.cast[0].0, key: 0, planet, wait: 0.0, sick: true };
        g.ship_systems.dome.samples.push(sample);
        assert!(g.homecoming().is_none(), "nothing was lost here");
        g.progress.memory.thin(planet, c.place, 0, 1.0, clock);
        assert!(g.homecoming().is_none() && !g.send_home(), "a sick founder stays in its capsule");
        sample.sick = false;
        g.ship_systems.dome.samples[0] = sample;
        assert!(g.send_home());
        assert!(g.ship_systems.dome.samples.is_empty() && !g.send_home());
        let left = &g.progress.memory.thinned(planet, g.world_clock())[&c.place];
        assert!(left[0] > 0.0, "{left:?}");
    }
}

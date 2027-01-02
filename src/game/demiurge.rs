//! Demiurge mode: going to any star at once, and making planets and species.
//! What is made lives in the navigator (`universe::demiurge::Works`), which
//! follows the player from world to world and into the save.
use super::*;
use crate::universe::{
    demiurge::{Beast, World, WorldOrder, Works, MAX_BEASTS, MAX_WORLDS},
    galaxy::GalaxyCell,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Demiurge {
    pub on: bool,
    /// Its menu is on the screen.
    pub open: bool,
    /// Land as soon as the journey ends.
    pub land: bool,
    /// And leave the ship as soon as it stands on the ground.
    pub walk: bool,
}

impl Game {
    /// Creative with the menu of the demiurge, or back out of it.
    pub fn set_demiurge(&mut self, on: bool) {
        self.demiurge = Demiurge { on, ..Default::default() };
        if on {
            self.inventory.set_creative(true);
            self.spectator = false;
        }
    }

    /// Only the owner of a universe adds to it.
    pub fn may_create(&self) -> Result<(), &'static str> {
        if !self.demiurge.on {
            Err("Só no modo demiurgo (/gamemode demiurgo).")
        } else if self.party.on && self.party.me != crate::net::proto::HOST {
            Err("Neste mundo só o anfitrião pode criar.")
        } else if self.navigation.active_system().generation_version < crate::universe::demiurge::LEAST_VERSION {
            Err("Este universo é de uma versão antiga do gerador: nele não dá para criar.")
        } else {
            Ok(())
        }
    }

    /// Adds a planet to this system. Its place in the list, which never
    /// changes: planets are saved by it.
    pub fn create_world(&mut self, order: &WorldOrder) -> Result<usize, &'static str> {
        self.may_create()?;
        if self.navigation.works().worlds.len() >= MAX_WORLDS {
            return Err("Este universo já tem todos os planetas criados que cabem.");
        }
        let world: World = order.make(self.navigation.active_system(), self.navigation.sector())?;
        let mut works = self.navigation.works().clone();
        works.worlds.push(world);
        self.navigation.set_works(works);
        self.chronicle(format!("Um planeta novo foi criado: {}.", order.name.trim()));
        Ok(self.navigation.planets().len() - 1)
    }

    /// Adds a species, or changes one that exists: its slot stays, so tame
    /// animals of the kind go on being of the kind.
    pub fn create_beast(&mut self, mut beast: Beast, replaces: Option<u8>) -> Result<u8, &'static str> {
        self.may_create()?;
        let mut works = self.navigation.works().clone();
        let slot = match replaces.filter(|s| works.beasts.iter().any(|b| b.slot == *s)) {
            Some(slot) => slot,
            None => (0..MAX_BEASTS as u8).find(|s| works.beasts.iter().all(|b| b.slot != *s)).ok_or("Este universo já tem todas as espécies criadas que cabem.")?,
        };
        beast.slot = slot;
        beast.name = beast.name.trim().to_owned();
        // The number is its identity in the hunt, the herds and the books.
        while works.beasts.iter().any(|b| b.slot != slot && b.id == beast.id) {
            beast.id = crate::core::seed::mix64(beast.id);
        }
        if !beast.valid() {
            return Err("Dê um nome à espécie (até 32 letras).");
        }
        works.beasts.retain(|b| b.slot != slot);
        works.beasts.push(beast);
        works.beasts.sort_by_key(|b| b.slot);
        self.navigation.set_works(works);
        self.renew_fauna(slot);
        Ok(slot)
    }

    /// Lets a made species live on planet `seed`, or takes it from there.
    pub fn release(&mut self, slot: u8, seed: u64, live: bool) -> Result<(), &'static str> {
        self.may_create()?;
        let mut works = self.navigation.works().clone();
        let Some(beast) = works.beasts.iter_mut().find(|b| b.slot == slot) else { return Err("Essa espécie não existe mais.") };
        beast.planets.retain(|p| *p != seed);
        if live {
            beast.planets.push(seed);
        }
        self.navigation.set_works(works);
        self.renew_fauna(slot);
        Ok(())
    }

    /// A group of a made species, born ahead of the player.
    pub fn spawn_beast(&mut self, slot: u8, herd: u32) -> String {
        use crate::simulation::biosphere::{Animal, Motion, Spawn};
        let Some(beast) = self.navigation.works().beasts.iter().find(|b| b.slot == slot).cloned() else { return "Essa espécie não existe mais.".into() };
        if self.mode != Mode::Foot {
            return format!("{} já vive neste planeta. Desça a pé para encontrá-la.", beast.name);
        }
        if beast.body() == crate::universe::species::BodyPlan::Swimmer {
            return self.visit_beast(&beast.name);
        }
        let Some(species) = beast.species(self.generator.biome_at(to_core(self.astronaut))) else { return "Esse corpo não existe mais.".into() };
        let (up, look) = (self.astronaut.normalize(), self.forward_direction());
        let ahead = (look - up * look.dot(up)).try_normalize().unwrap_or_else(|| up.any_orthonormal_vector());
        let (east, north) = surface_axes(up);
        let middle = self.astronaut + ahead * (6.0 + 3.0 * beast.size_m);
        let now = self.environment.time_s.to_bits();
        for k in 0..herd {
            let (far, turn) = (f64::from(k).sqrt() * (1.0 + beast.size_m), f64::from(k) * 2.4);
            let d = (middle + (east * turn.cos() + north * turn.sin()) * far).normalize();
            let home = d * self.generator.exterior_radius(to_core(d), self.planet.radius_m);
            // The top bits mark calves.
            let id = crate::core::seed::mix64(beast.id ^ now ^ u64::from(k)) >> 3;
            let spawn = Spawn { id, home, species: species.clone(), phase: turn, water: None }.dressed();
            self.biosphere.animals.push(Animal { position: home, heading: turn, active: false, motion: Motion::default(), spawn });
        }
        self.look_toward(middle);
        self.demiurge.open = false;
        format!("{herd} de {} nasceram à sua frente.", beast.name)
    }

    /// Beside the nearest wild one of a made species, up to 2.4 km away.
    pub fn visit_beast(&mut self, name: &str) -> String {
        if self.mode != Mode::Foot {
            return "Desça a pé no planeta primeiro.".into();
        }
        let wanted = name.trim().to_lowercase();
        let ids: Vec<u64> = crate::universe::demiurge::beasts(self.planet.seed).iter().filter(|b| wanted.is_empty() || b.name.to_lowercase() == wanted).map(|b| b.id).collect();
        if ids.is_empty() {
            return "Nenhuma espécie criada com esse nome vive neste planeta.".into();
        }
        let radius = self.planet.radius_m;
        let (east, north) = surface_axes(self.astronaut.normalize());
        let mut places: Vec<(i32, i32)> = (-12..=12).flat_map(|x| (-12..=12).map(move |y| (x, y))).collect();
        places.sort_by_key(|(x, y)| x * x + y * y);
        // Open ground first: on a cliff there is nothing to see.
        let mut steep = None;
        for (x, y) in places {
            let d = (self.astronaut + (east * f64::from(x) + north * f64::from(y)) * 200.0).normalize();
            let site = (d * self.generator.surface_radius(to_core(d), radius) / 48.0).floor();
            let when = crate::simulation::biosphere::When { day: 0, year: self.progress.years };
            let met = crate::simulation::biosphere::discover(&self.planet, (site.x as i64, site.y as i64, site.z as i64), when, &Default::default(), &[], &[]);
            for spawn in met.into_iter().filter(|s| ids.contains(&s.species.id)) {
                let (east, north) = surface_axes(spawn.home.normalize());
                let back = 4.0 + 2.0 * spawn.species.size_m;
                let sides = [-north, north, -east, east].map(|side| {
                    let up = (spawn.home + side * back).normalize();
                    (self.generator.exterior_radius(to_core(up), radius), up)
                });
                let level = spawn.home.length();
                let slope = sides.iter().map(|s| (s.0 - level).abs()).fold(0.0, f64::max);
                let near = sides.into_iter().min_by(|a, b| (a.0 - level).abs().total_cmp(&(b.0 - level).abs())).expect("four sides");
                if slope < 2.5 {
                    return self.watch(&spawn, near);
                }
                steep = steep.or(Some((spawn, near)));
            }
        }
        match steep {
            Some((spawn, side)) => self.watch(&spawn, side),
            None => "Nenhuma a menos de 2,4 km. Ande um pouco, aumente a abundância ou confira o clima que ela aguenta.".into(),
        }
    }

    /// Hovering at `side` (its ground and direction), eyes on the animal.
    fn watch(&mut self, spawn: &crate::simulation::biosphere::Spawn, (ground, up): (f64, DVec3)) -> String {
        self.astronaut = up * (ground.max(spawn.home.length()) + 1.5);
        let (east, north) = surface_axes(up);
        let to = spawn.home - self.eye_position();
        self.yaw = to.dot(east).atan2(to.dot(north));
        self.pitch = (to.dot(up) / to.length()).clamp(-1.0, 1.0).asin();
        self.first_person = true;
        self.foot_velocity = DVec3::ZERO;
        self.creative_flying = true;
        self.demiurge.open = false;
        format!("{} vive por aqui.", spawn.species.name)
    }

    /// The wild ones of a changed kind give way to new ones.
    fn renew_fauna(&mut self, slot: u8) {
        let ids: Vec<u64> = self.navigation.works().beasts.iter().filter(|b| b.slot == slot).map(|b| b.id).collect();
        self.biosphere.animals.retain(|a| !ids.contains(&a.spawn.species.id));
        self.biosphere.look_again();
    }

    /// What the host of this universe made, as it is now.
    pub fn receive_works(&mut self, works: Works) {
        self.navigation.set_works(works);
        self.biosphere.look_again();
    }

    /// To body `planet` of any system, without the years of the road.
    pub fn leap(&mut self, sector: GalaxyCell, planet: usize) -> Result<(), &'static str> {
        if !self.demiurge.on {
            return Err("Só no modo demiurgo (/gamemode demiurgo).");
        }
        if sector != self.navigation.sector() {
            if !self.navigation.has_system(sector) {
                return Err("Não há estrela nesse setor.");
            }
            self.navigation.jump_to_new_stellar_system(sector);
            self.progress.last_sector = [sector.x, sector.y, sector.z];
        }
        let planet = planet.min(self.navigation.planets().len() - 1);
        self.travel_planet(planet).map_err(|_| "Esse planeta não existe.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{demiurge, species::Diet, wildlife};

    fn game(seed: u64) -> Game {
        let nav = MothershipNavigationController::new(seed);
        let mut g = Game::new(nav.planets()[0].clone(), seed);
        crate::rendering::window::dock_mothership(&mut g);
        g.set_demiurge(true);
        g
    }
    fn beast(genus: &str) -> Beast {
        Beast {
            slot: 0, id: demiurge::beast_id(genus, 1, false, 9), name: "Lume".into(), genus: genus.into(), diet: Diet::Herbivore, size_m: 1.5, speed: 2.0,
            color: [0.9, 0.1, 0.1], accent: [1.0; 3], glows: false, nocturnal: false, celsius: [-80.0, 90.0], plenty: 1.0, planets: vec![],
        }
    }

    #[test]
    fn a_created_world_can_be_reached_saved_and_opened_again() {
        let mut g = game(0xDE42_0001);
        let first = g.navigation.planets().to_vec();
        let index = g.create_world(&WorldOrder { class: 3, celsius: 26.0, ..Default::default() }).unwrap();
        assert_eq!(index, first.len());
        assert_eq!(g.navigation.planets()[..index], first[..]);
        assert_eq!(g.navigation.body_label(index), "Novo Éden");
        g.leap(g.navigation.sector(), index).unwrap();
        assert!(g.demiurge.on && g.active_planet == index);
        let slot = g.create_beast(beast("Alces"), None).unwrap();
        g.release(slot, g.planet.seed, true).unwrap();
        let save = crate::mothership_store::snapshot(&g).unwrap();
        demiurge::install(0xDE42_0001, &Works::default());
        let (back, _) = crate::rendering::window::restore(&save, 1, None);
        assert_eq!(back.planet, g.planet);
        assert_eq!(back.navigation.works(), g.navigation.works());
        assert!(back.demiurge.on);
    }

    #[test]
    fn a_leap_to_another_star_takes_no_time_and_needs_the_mode() {
        let mut g = game(0xDE42_0002);
        let (to, _) = g.navigation.systems_around(GalaxyCell::ORIGIN, 1).into_iter().find(|s| s.0 != GalaxyCell::ORIGIN).unwrap();
        let years = g.progress.years;
        g.leap(to, 1).unwrap();
        assert_eq!((g.navigation.sector(), g.active_planet, g.progress.years), (to, 1, years));
        assert_eq!(g.progress.last_sector, [to.x, to.y, to.z]);
        g.set_demiurge(false);
        assert!(g.leap(GalaxyCell::ORIGIN, 0).is_err() && g.create_beast(beast("Alces"), None).is_err());
    }

    #[test]
    fn a_released_species_is_met_on_the_ground_and_native_ones_do_not_move() {
        let mut g = game(0xDE42_0003);
        let index = g.create_world(&WorldOrder { class: 3, celsius: 26.0, ..Default::default() }).unwrap();
        g.leap(g.navigation.sector(), index).unwrap();
        let find = |g: &Game| {
            let mut met = Vec::new();
            // Forty places on dry land, wherever this world has it.
            let ways = (0..4000).map(|k| DVec3::new((f64::from(k) * 0.02).cos(), (f64::from(k) * 0.02).sin(), 0.01 + f64::from(k) * 1e-4).normalize());
            let dry = |d: &DVec3| {
                let c = g.generator.column(to_core(*d), g.planet.radius_m);
                c.liquid().is_none_or(|(_, level)| level <= c.ground())
            };
            for d in ways.filter(dry).take(40) {
                let p = d * g.generator.surface_radius(to_core(d), g.planet.radius_m);
                let site = (p / 48.0).floor();
                met.extend(crate::simulation::biosphere::discover(&g.planet, (site.x as i64, site.y as i64, site.z as i64), Default::default(), &Default::default(), &[], &[]));
            }
            met
        };
        let before = find(&g);
        let slot = g.create_beast(beast("Alces"), None).unwrap();
        g.release(slot, g.planet.seed, true).unwrap();
        let after = find(&g);
        g.mode = Mode::Foot;
        g.astronaut = DVec3::X * (g.generator.surface_radius(to_core(DVec3::X), g.planet.radius_m) + 1.0);
        assert!(g.spawn_beast(slot, 5).starts_with("5 de Lume") && !g.demiurge.open);
        let born = g.biosphere.animals.iter().filter(|a| a.spawn.species.name == "Lume" && a.position.distance(g.astronaut) < 60.0 && !a.spawn.is_juvenile());
        assert_eq!(born.count(), 5);
        let mine = after.iter().filter(|s| s.species.name == "Lume").count();
        assert!(mine > 5, "{mine} of {}", after.len());
        // Whatever still fits under the limit stands where it stood.
        let native: Vec<_> = after.iter().filter(|s| s.species.name != "Lume").collect();
        assert!(!native.is_empty() && native.iter().all(|s| before.iter().any(|b| b == *s)));
        g.mode = Mode::Foot;
        g.astronaut = after.iter().find(|s| s.species.name == "Lume").unwrap().home;
        assert_eq!(g.visit_beast("lume"), "Lume vive por aqui.");
        assert!(g.visit_beast("outra").starts_with("Nenhuma espécie"));
        g.release(slot, g.planet.seed, false).unwrap();
        assert_eq!(find(&g).len(), before.len());
        assert!(wildlife::find("Alces").is_some());
    }

    #[test]
    fn life_can_be_put_on_a_sterile_world() {
        let mut g = game(0xDE42_0004);
        let index = g.create_world(&WorldOrder { class: 6, celsius: -90.0, atm: 0.5, ..Default::default() }).unwrap();
        g.leap(g.navigation.sector(), index).unwrap();
        assert!(!crate::universe::ecology::biosphere(g.planet.seed));
        let slot = g.create_beast(Beast { celsius: [-200.0, 0.0], ..beast("Ursus") }, None).unwrap();
        g.release(slot, g.planet.seed, true).unwrap();
        let met = (0..60).flat_map(|k| {
            let d = (DVec3::X + DVec3::new(0.0, f64::from(k) * 0.02, 0.01)).normalize();
            let site = (d * g.generator.surface_radius(to_core(d), g.planet.radius_m) / 48.0).floor();
            crate::simulation::biosphere::discover(&g.planet, (site.x as i64, site.y as i64, site.z as i64), Default::default(), &Default::default(), &[], &[])
        }).count();
        assert!(met > 20, "{met}");
    }
}

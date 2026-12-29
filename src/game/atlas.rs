//! The living atlas: every remarkable place the player reached, how it was
//! that day and how it must be now. The states come from the same rules that
//! move each system, so the estimate is what a visitor would really find.
//! Also the biological compass, which leads to what is not in it yet.
use super::*;
use crate::{
    comfort::BIO_COMPASS,
    ecomemory::{PlaceId, YEAR_S},
    simulation::environment::Weather,
    universe::{
        airtide, builders, formations, foodweb, landmarks_v9, megaslots, resonance,
        succession::{self, Stage, Upset},
        lodestone, petrify, tell, terragarden,
        underworld::Community,
    },
    vesper::Mood,
};
use serde::{Deserialize, Serialize};

pub const MAX_PLACES: usize = 400;
const ROUND_S: f64 = 1.25;
const WALKED_M: f64 = 75.0;
/// A herd's way is one place for this many metres.
const ROUTE_M: f64 = 1500.0;
/// Years without a visit after which a change is news.
const NEWS_YEARS: f64 = 1.0;
const NAME_LEN: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Cave,
    Nest,
    Organ,
    Garden,
    Clearing,
    Works,
    Wonder,
    Spring,
    Route,
    Crop,
    Hill,
    Stone,
    Lode,
    Woods,
    Ark,
}

impl Kind {
    pub const ALL: [Self; 15] = [Self::Cave, Self::Nest, Self::Organ, Self::Garden, Self::Clearing, Self::Works, Self::Wonder, Self::Spring, Self::Route, Self::Crop, Self::Hill, Self::Stone, Self::Lode, Self::Woods, Self::Ark];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Cave => "Cavernas com vida",
            Self::Nest => "Colônias construtoras",
            Self::Organ => "Montanhas ressonantes",
            Self::Garden => "Jardins abandonados",
            Self::Clearing => "Clareiras",
            Self::Works => "Instalações",
            Self::Wonder => "Maravilhas",
            Self::Spring => "Fontes",
            Self::Route => "Rotas de migração",
            Self::Crop => "Cultivos fugidos",
            Self::Hill => "Colinas de ruínas",
            Self::Stone => "Matas de pedra",
            Self::Lode => "Montanhas magnéticas",
            Self::Woods => "Donas-da-mata",
            Self::Ark => "Arcas caídas",
        }
    }
}

/// One page of the atlas, in `ecomemory::Memory`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub planet: u64,
    pub kind: Kind,
    pub key: u64,
    pub at: [f64; 3],
    pub name: String,
    /// World years of the first and of the last visit.
    pub first: f64,
    pub seen: f64,
    /// Its state on the last visit, as a number and in words.
    pub code: u32,
    pub state: String,
    /// The province, for caves only.
    #[serde(default)]
    pub cave: Option<PlaceId>,
}

impl Place {
    pub fn valid(&self) -> bool {
        self.at.iter().all(|x| x.is_finite()) && self.at != [0.0; 3] && self.first.is_finite() && self.seen.is_finite() && self.name.len() <= NAME_LEN && self.state.len() <= NAME_LEN
    }

    pub fn position(&self) -> DVec3 {
        DVec3::from_array(self.at)
    }
}

/// A page with the estimate for today.
#[derive(Clone, Debug)]
pub struct Row {
    pub place: Place,
    /// `None` when it should be as it was left.
    pub now: Option<String>,
}

#[derive(Default)]
pub struct Atlas {
    round: f64,
    /// The pages of this planet, worked out once per round.
    pub rows: Vec<Row>,
}

/// What the biological compass looks for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scent {
    #[default]
    Colonies,
    Animals,
    Giants,
    Disease,
}

impl Scent {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Colonies => "colônias",
            Self::Animals => "animais",
            Self::Giants => "gigantes",
            Self::Disease => "doença nas plantas",
        }
    }

    const fn next(self) -> Self {
        match self {
            Self::Colonies => Self::Animals,
            Self::Animals => Self::Giants,
            Self::Giants => Self::Disease,
            Self::Disease => Self::Colonies,
        }
    }

    /// Farthest it is smelled in dry air, metres.
    pub const fn reach(self) -> f64 {
        match self {
            Self::Colonies => 1800.0,
            Self::Animals => 120.0,
            Self::Giants => 4000.0,
            Self::Disease => 1200.0,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Compass {
    pub scent: Scent,
    round: f64,
    /// Where the smell comes from, and the name of who made it.
    pub trail: Option<(DVec3, String)>,
}

/// Rain washes the air.
fn carried(weather: Weather) -> f64 {
    match weather {
        Weather::Rain | Weather::AcidRain | Weather::MethaneRain | Weather::ElectricStorm => 0.5,
        _ => 1.0,
    }
}

impl Game {
    /// How a place is in a year: a number that changes when it does, and the
    /// words for it. `None` when the land no longer knows the place.
    fn place_state(&self, p: &Place, year: f64) -> Option<(u32, String)> {
        let (planet, radius, at) = (self.planet.seed, self.planet.radius_m, p.position());
        let still = Some((0, String::new()));
        match p.kind {
            Kind::Cave => {
                let c = Community::new(planet, p.cave?)?;
                let asleep = c.dormant(year);
                Some((u32::from(asleep), if asleep { "quase tudo dormindo" } else { "vida desperta" }.into()))
            }
            Kind::Nest => {
                let c = builders::near(&self.generator, radius, at, 200.0).into_iter().find(|c| c.hash == p.key)?;
                let alive = self.environment.living && c.thrives(year) && self.nest_left(&c) > 0.0;
                let works = c.works(year);
                let (one, many) = c.kind.work();
                Some((works << 1 | u32::from(alive), format!("{works} {}, {}", if works == 1 { one } else { many }, if alive { "com moradores" } else { "vazia" })))
            }
            Kind::Organ => {
                let f = resonance::near(&self.generator, radius, at, 200.0).into_iter().find(|f| f.hash == p.key)?;
                let shut = f.silted(year);
                Some((u32::from(shut), if shut { "tubo entupido" } else { "tubo aberto" }.into()))
            }
            Kind::Garden => {
                let g = terragarden::near(&self.generator, radius, at, 200.0).into_iter().find(|g| g.hash == p.key)?;
                let key = self.station_key(g.core(radius));
                let plot = self.progress.memory.plots.iter().find(|q| q.key == key);
                let green = plot.map_or_else(|| g.wild(year).count_ones(), |q| (q.at(year * YEAR_S).plants * f64::from(terragarden::BEDS) + 1e-6) as u32);
                Some((green, format!("{green} de {} canteiros verdes", terragarden::BEDS)))
            }
            Kind::Ark => self.ark_state(p.key),
            Kind::Woods => {
                use crate::universe::strangler::{self, Tree};
                let r = strangler::at(&self.generator, radius, at)?;
                let cut = self.progress.memory.grips.iter().find(|g| g.planet == planet && g.hash == r.hash).and_then(|g| g.cut);
                Some(match r.tree(r.center, year, cut) {
                    Tree::Bare => (1000, "raiz cortada, troncos secos de pé".into()),
                    Tree::Fallen => (1001, "raiz cortada, clareira".into()),
                    Tree::Recovered | Tree::Returned => (1002, "mata livre de novo".into()),
                    _ => ((r.reach(year) / 10.0) as u32, format!("parasita em {:.0} m; {:.0}% vive dele", r.reach(year), r.held_share(year) * 100.0)),
                })
            }
            Kind::Lode => {
                let l = lodestone::at(&self.generator, radius, at)?;
                Some((l.turns(year).rem_euclid(2) as u32, format!("a bússola aponta {}", if l.draws(year) { "para ela" } else { "para longe dela" })))
            }
            Kind::Stone => {
                let r = petrify::at(planet, radius, at)?;
                let reach = r.reach(year);
                Some(((reach / 10.0) as u32, format!("pedra em {reach:.0} m{}", if r.grows(year) { "" } else { ", parou de crescer" })))
            }
            Kind::Hill => {
                let t = tell::near(&self.generator, radius, at, 200.0).into_iter().find(|t| t.hash == p.key)?;
                let known = self.progress.memory.annals.iter().find(|a| a.planet == planet && a.hash == p.key);
                let (read, stage) = known.map_or((0, 0), |a| (a.read.count_ones(), u32::from(a.stage(year))));
                let state = match stage {
                    0 => format!("{read} de {} placas lidas", t.layers().len()),
                    1 => "posto de estudo com um cômodo".into(),
                    _ => "posto de estudo com três cômodos".into(),
                };
                Some((stage << 4 | read, state))
            }
            Kind::Clearing => {
                let s = succession::near(planet, radius, at, 0.0).into_iter().find(|s| s.hash == p.key)?;
                let stage = s.stage(year);
                Some((stage as u32, stage.label().into()))
            }
            Kind::Works => {
                let known = self.progress.memory.works.iter().find(|w| w.planet == planet && w.site == p.key).copied();
                let on = known.unwrap_or_else(|| crate::automata::Works::wild(planet, p.key)).at(year * YEAR_S).powered();
                Some((u32::from(on), if on { "máquinas ligadas" } else { "tudo apagado" }.into()))
            }
            Kind::Crop => {
                let crop = crate::universe::feral::Crop::of(planet, p.key)?;
                let known = self.progress.memory.works.iter().find(|w| w.planet == planet && w.site == p.key).copied();
                let reach = crop.reach(&known.unwrap_or_else(|| crate::automata::Works::wild(planet, p.key)).at(year * YEAR_S));
                Some(((reach / 20.0).ceil() as u32, if reach > 0.0 { format!("{reach:.0} m tomados em volta") } else { "contido".into() }))
            }
            // The season turns too often to be news.
            Kind::Route => {
                let today = self.ecology_day();
                let next = (0..400).find(|d| foodweb::passage(planet, at, today + d).is_some());
                Some((0, match next {
                    Some(0) => "manadas passando".into(),
                    Some(d) => format!("próxima passagem em uns {d} dias"),
                    None => String::new(),
                }))
            }
            Kind::Wonder | Kind::Spring => still,
        }
    }

    /// Every remarkable place under the player's eyes.
    fn places_here(&self) -> Vec<Place> {
        let (planet, radius, me) = (self.planet.seed, self.planet.radius_m, self.astronaut);
        let year = self.world_year();
        let page = |kind, key, at: DVec3, name: String| Place { planet, kind, key, at: at.to_array(), name, first: year, seen: year, code: 0, state: String::new(), cave: None };
        let mut out = Vec::new();
        if let Some(c) = self.cave_community(me) {
            let key = c.place.1.iter().fold(u64::from(c.place.0), |h, x| crate::core::seed::mix64(h ^ *x as u64));
            out.push(Place { cave: Some(c.place), ..page(Kind::Cave, key, me, c.cave.label().into()) });
            // Nothing of the surface is seen from down there.
            return out;
        }
        if let Some(c) = self.nest.as_ref().map(|n| n.colony).filter(|c| c.base.distance(me) < WALKED_M) {
            out.push(page(Kind::Nest, c.hash, c.base, c.kind.label().into()));
        }
        if let Some(f) = self.organ.as_ref().map(|o| o.at).filter(|f| f.base.distance(me) < f.radius_m() + 30.0) {
            out.push(page(Kind::Organ, f.hash, f.base, "Montanha ressonante".into()));
        }
        if let Some(g) = self.yard.as_ref().map(|y| y.at).filter(|g| g.base.distance(me) < WALKED_M) {
            out.push(page(Kind::Garden, g.hash, g.base, "Jardim abandonado".into()));
        }
        if let Some(h) = self.arks.hulk.as_ref() {
            let at = h.position(crate::voxel::cubesphere::Grid::new(radius), (0, 0, 8));
            if at.distance(me) < 90.0 {
                out.push(page(Kind::Ark, h.hash, at, format!("Arca {}", h.name())));
            }
        }
        if let Some(r) = self.strangling.region.filter(|r| r.age(me, year) >= 0.0) {
            let up = r.center.normalize();
            out.push(page(Kind::Woods, r.hash, up * self.generator.surface_radius(to_core(up), radius), "Dona-da-mata".into()));
        }
        if let Some(l) = self.magnetism.lode.as_ref().filter(|l| l.base.distance(me) < 60.0) {
            out.push(page(Kind::Lode, l.hash, l.base, "Montanha magnética".into()));
        }
        if let Some(r) = petrify::at(planet, radius, me).filter(|r| r.age(me, year) >= 0.0) {
            let up = r.center.normalize();
            out.push(page(Kind::Stone, r.hash, up * self.generator.surface_radius(to_core(up), radius), "Mata de pedra".into()));
        }
        for t in tell::near(&self.generator, radius, me, WALKED_M) {
            let at = t.position(crate::voxel::cubesphere::Grid::new(radius), (0, 0, tell::RISE));
            out.push(page(Kind::Hill, t.hash, at, "Colina de ruínas".into()));
        }
        if self.environment.living {
            let open = succession::near(planet, radius, me, 0.0).into_iter().find(|s| s.covers(me) && s.stage(year) != Stage::Mature);
            let plants = self.nearby_props.iter().filter(|p| p.kind != crate::universe::props::PropKind::Boulder).count();
            if let Some(s) = open.filter(|_| plants > 90) {
                let name = match s.upset {
                    Upset::Fire => "Clareira de incêndio",
                    Upset::Gale => "Clareira de vendaval",
                    _ => "Clareira de praga",
                };
                out.push(page(Kind::Clearing, s.hash, s.center.normalize() * me.length(), name.into()));
            }
            if let Some(f) = self.field_at(me).filter(|_| plants > 90) {
                out.push(page(Kind::Crop, f.crop.site, f.scar.center, f.crop.name()));
            }
            if self.herds_moving() && self.passage().is_some() {
                // Close to a known crossing it is the same way.
                let known = self.progress.memory.atlas.iter().find(|p| p.planet == planet && p.kind == Kind::Route && p.position().distance(me) < ROUTE_M);
                let (key, at) = known.map_or((crate::core::seed::mix64(me.x.to_bits() ^ me.y.to_bits().rotate_left(21) ^ me.z.to_bits().rotate_left(42)), me), |p| (p.key, p.position()));
                out.push(page(Kind::Route, key, at, "Passagem de manadas".into()));
            }
        }
        if let Some(w) = self.works.as_ref().map(|w| &w.site).filter(|s| s.core.distance(me) < WALKED_M) {
            out.push(page(Kind::Works, w.key, w.core, w.name.clone()));
        }
        if let Some(s) = landmarks_v9::nearest(&self.generator, radius, me, 600.0).filter(|s| s.center.distance(me) < s.radius() + 40.0) {
            out.push(page(Kind::Wonder, s.key, s.center, s.def().name.clone()));
        }
        if let Some(f) = formations::discover(&self.generator, radius, me).into_iter().find(|f| f.spring && f.center.distance(me) < f.radius + 20.0) {
            let c = f.center.round().as_i64vec3();
            let key = [c.x, c.y, c.z].iter().fold(0x5350, |h, x| crate::core::seed::mix64(h ^ *x as u64));
            out.push(page(Kind::Spring, key, f.center, if f.dry { "Fonte seca" } else if f.prismatic { "Fonte prismática" } else { "Fonte quente" }.into()));
        }
        out
    }

    /// Writes down where the player stands and works out the estimates.
    pub(super) fn tick_atlas(&mut self, dt: f64) {
        self.atlas.round -= dt;
        if self.atlas.round > 0.0 {
            return;
        }
        self.atlas.round = ROUND_S;
        if self.mode == Mode::Foot {
            for p in self.places_here() {
                self.write_page(p);
            }
        }
        let (planet, year) = (self.planet.seed, self.world_year());
        self.atlas.rows = self
            .progress
            .memory
            .atlas
            .iter()
            .filter(|p| p.planet == planet)
            .map(|p| {
                let now = self.place_state(p, year).filter(|(code, text)| if p.kind == Kind::Route { !text.is_empty() } else { *code != p.code });
                Row { place: p.clone(), now: now.map(|n| n.1) }
            })
            .collect();
    }

    fn write_page(&mut self, mut p: Place) {
        let Some((code, state)) = self.place_state(&p, p.seen) else { return };
        (p.code, p.state) = (code, state);
        if !p.valid() {
            return;
        }
        let atlas = &mut self.progress.memory.atlas;
        if let Some(known) = atlas.iter_mut().find(|k| k.planet == p.planet && k.kind == p.kind && k.key == p.key) {
            let (away, was) = (p.seen - known.seen, std::mem::replace(&mut known.state, p.state.clone()));
            let changed = std::mem::replace(&mut known.code, p.code) != p.code;
            known.seen = p.seen;
            if changed && away >= NEWS_YEARS {
                self.progress.xp += 20;
                let text = format!("{}: era {was}, {away:.0} ano(s) depois é {}.", p.name, p.state);
                self.speak_of_atlas("atlas_change", format!("Conferi com o atlas. {text}"));
                self.chronicle(text);
            }
            return;
        }
        let first = atlas.is_empty();
        if atlas.len() >= MAX_PLACES {
            // The page longest unread makes room.
            if let Some(i) = (0..atlas.len()).min_by(|a, b| atlas[*a].seen.total_cmp(&atlas[*b].seen)) {
                atlas.remove(i);
            }
        }
        atlas.push(p);
        self.progress.xp += 5;
        if first {
            self.speak_of_atlas("atlas", "Comecei um atlas dos lugares que a gente encontra. Ele guarda como cada um estava e estima como deve estar hoje. Fica na página Expedição.".into());
        }
    }

    /// Never over another line, which would be lost.
    fn speak_of_atlas(&mut self, key: &'static str, text: String) {
        if self.vesper.current.is_some() {
            self.chat.print(text);
        } else {
            self.say_calmly(key, Mood::Info, text);
        }
    }

    /// Marks a place of the atlas on the compass.
    pub fn mark_place(&mut self, p: &Place) {
        if p.planet != self.planet.seed {
            return;
        }
        if !self.planet_waypoints().any(|w| w.1.distance(p.position()) < 4.0) {
            self.mark_waypoint(p.position());
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chat.print(format!("{} marcado na bússola.", p.name));
    }

    /// Which known places must have changed since `left`.
    pub(super) fn atlas_news(&self, left: f64) -> Vec<String> {
        let (planet, then, now) = (self.planet.seed, left / YEAR_S, self.world_year());
        let changed: Vec<&str> = self
            .progress
            .memory
            .atlas
            .iter()
            .filter(|p| p.planet == planet && matches!((self.place_state(p, then), self.place_state(p, now)), (Some(a), Some(b)) if a.0 != b.0))
            .map(|p| p.name.as_str())
            .collect();
        match changed[..] {
            [] => Vec::new(),
            [one] => vec![format!("O atlas estima que um lugar conhecido mudou: {one}.")],
            [one, two, ..] => vec![format!("O atlas estima que {} lugares conhecidos mudaram, entre eles {one} e {two}.", changed.len())],
        }
    }

    fn holds_compass(&self) -> bool {
        let stack = self.inventory.slots[self.inventory.selected];
        stack.count > 0 && stack.id == BIO_COMPASS
    }

    /// Right click with the compass: another smell.
    pub(super) fn turn_compass(&mut self) -> bool {
        self.compass = Compass { scent: self.compass.scent.next(), ..Default::default() };
        self.sounds.push(crate::audio::Sfx::Click);
        true
    }

    pub(super) fn tick_compass(&mut self, dt: f64) {
        if !self.holds_compass() || self.mode != Mode::Foot {
            self.compass.trail = None;
            self.compass.round = 0.0;
            return;
        }
        self.compass.round -= dt;
        if self.compass.round > 0.0 {
            return;
        }
        self.compass.round = 0.5;
        let me = self.astronaut;
        let reach = self.compass.scent.reach() * carried(self.environment.weather);
        self.compass.trail = self.sources(reach * 1.9).into_iter().filter(|s| s.0.distance(me) < reach * airtide::scent(self.air.felt(), me - s.0)).min_by(|a, b| a.0.distance_squared(me).total_cmp(&b.0.distance_squared(me)));
    }

    /// Everything that gives off the smell the compass is set to.
    fn sources(&self, reach: f64) -> Vec<(DVec3, String)> {
        let (planet, radius, me) = (self.planet.seed, self.planet.radius_m, self.astronaut);
        match self.compass.scent {
            Scent::Colonies => builders::near(&self.generator, radius, me, reach).into_iter().filter(|c| self.nest_lives(c)).map(|c| (c.base, c.kind.label().into())).collect(),
            Scent::Animals => self.living(false).into_iter().filter(|(key, ..)| !(0x464f_4500..0x464f_4600).contains(key)).map(|(_, at, name)| (at, name)).collect(),
            Scent::Giants if !self.environment.living => Vec::new(),
            Scent::Giants => {
                let slots = megaslots::near(&self.generator, radius, me, reach);
                slots.into_iter().map(|s| (s.center.normalize() * (radius + s.floor), crate::universe::exobio::get(s.phylum).name.to_owned())).collect()
            }
            Scent::Disease if !self.environment.living => Vec::new(),
            Scent::Disease => {
                let year = self.world_year();
                let sick = |s: &succession::Scar| !matches!(s.upset, Upset::Fire | Upset::Gale) && s.stage(year) == Stage::Bare;
                succession::near(planet, radius, me, reach).iter().chain(self.plague.scars.iter()).filter(|s| sick(s)).map(|s| (s.center.normalize() * me.length(), "plantas doentes".into())).collect()
            }
        }
    }

    /// Line over the hotbar while the compass is in hand.
    pub fn compass_hint(&self) -> Option<String> {
        if !self.holds_compass() {
            return None;
        }
        let c = &self.compass;
        let reach = c.scent.reach() * carried(self.environment.weather);
        let washed = if carried(self.environment.weather) < 1.0 { " · a chuva atrapalha" } else { "" };
        let found = c.trail.as_ref().map_or("nenhum cheiro por perto · botão direito troca".into(), |(at, name)| {
            let strength = match at.distance(self.astronaut) / reach {
                d if d < 0.2 => "forte",
                d if d < 0.55 => "médio",
                _ => "fraco",
            };
            format!("{name} · {} · {strength}", self.bearing_text(*at))
        });
        Some(format!("Bússola biológica, {}: {found}{washed}", c.scent.label()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::seed::mix64, universe::{formation::V18, star_system::StarSystem}};

    /// A player on foot at the door of a living nest.
    fn at_a_nest() -> Game {
        for planet in (0..200_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4154), V18, true).planets).filter(|p| p.landable()) {
            let mut g = Game::new(planet, 11);
            g.mode = Mode::Foot;
            g.environment.living = crate::universe::ecology::biosphere(g.planet.seed);
            if g.environment.living && g.visit_nest().ends_with("colônia viva.") {
                g.find_nest();
                return g;
            }
        }
        panic!("no living nest");
    }

    fn look(g: &mut Game) {
        g.vesper.current = None;
        g.tick_atlas(ROUND_S);
    }

    fn nest(g: &Game) -> Row {
        g.atlas.rows.iter().find(|r| r.place.kind == Kind::Nest).unwrap().clone()
    }

    #[test]
    fn a_place_is_written_estimated_and_checked_on_the_return() {
        let mut g = at_a_nest();
        look(&mut g);
        let page = nest(&g);
        assert!(page.now.is_none() && page.place.state.contains("com moradores"), "{:?}", page.place);
        assert!(g.vesper.current.as_ref().is_some_and(|l| l.text.contains("atlas")));
        let xp = g.progress.xp;
        look(&mut g);
        assert_eq!((g.progress.memory.atlas.iter().filter(|p| p.kind == Kind::Nest).count(), g.progress.xp), (1, xp), "written once");
        // Away, the page only estimates.
        let (home, left) = (g.astronaut, g.world_clock());
        g.astronaut = (home + crate::universe::v10::frame(home.normalize()).0 * 30_000.0).normalize() * home.length();
        g.find_nest();
        let years = (1..400).find(|y| g.place_state(&page.place, f64::from(*y)).unwrap().0 != page.place.code).expect("it never changes");
        g.progress.years += f64::from(years);
        look(&mut g);
        let away = nest(&g);
        let guess = away.now.expect("no estimate");
        assert_eq!(away.place, page.place);
        assert!(g.atlas_news(left).iter().any(|n| n.contains(&page.place.name) || n.contains("lugares")));
        // Back there, what is found is what was estimated.
        g.astronaut = home;
        g.find_nest();
        let xp = g.progress.xp;
        look(&mut g);
        let back = nest(&g);
        assert!(back.now.is_none() && back.place.state == guess && back.place.first == page.place.first);
        assert!(g.progress.xp >= xp + 20 && g.progress.memory.chronicle.iter().any(|e| e.text.contains(&guess)));
    }

    #[test]
    fn the_estimate_agrees_with_each_system() {
        let mut g = at_a_nest();
        for years in [0.0, 37.0, 90.0, 210.0] {
            g.progress.years = years;
            g.find_nest();
            g.atlas.rows.clear();
            g.progress.memory.atlas.clear();
            look(&mut g);
            let (page, n) = (nest(&g), g.nest.as_ref().unwrap());
            assert_eq!(page.place.code, n.works << 1 | u32::from(g.nest_lives(&n.colony)));
        }
        let garden = crate::universe::terragarden::tests::gardens().into_iter().find(|x| x.2.cause == terragarden::Cause::War).unwrap();
        let planet = crate::universe::terragarden::tests::worlds().find(|p| p.seed == garden.0.seed()).unwrap();
        let mut g = Game::new(planet, 11);
        g.mode = Mode::Foot;
        g.astronaut = garden.2.world(DVec3::new(2.0, 0.0, 1.2));
        g.find_garden();
        look(&mut g);
        let page = g.atlas.rows.iter().find(|r| r.place.kind == Kind::Garden).unwrap().place.clone();
        for year in [0.0, 50.0, 120.0, 260.0] {
            assert_eq!(g.place_state(&page, year).unwrap().0, garden.2.wild(year).count_ones());
        }
    }

    #[test]
    fn the_atlas_is_saved_and_never_grows_without_end() {
        let mut g = at_a_nest();
        look(&mut g);
        let page = nest(&g).place;
        for i in 0..MAX_PLACES as u64 + 20 {
            g.write_page(Place { kind: Kind::Wonder, key: i, seen: 5.0 + i as f64, ..page.clone() });
        }
        let atlas = &g.progress.memory.atlas;
        assert_eq!(atlas.len(), MAX_PLACES);
        assert!(!atlas.contains(&page) && atlas.iter().all(|p| p.key >= 20 || p.kind != Kind::Wonder), "the oldest left");
        let text = ron::to_string(&g.progress).unwrap();
        assert_eq!(&ron::from_str::<crate::progression::Progress>(&text).unwrap().memory.atlas, atlas);
        assert!(page.valid() && !Place { at: [f64::NAN, 0.0, 1.0], ..page.clone() }.valid() && !Place { name: "x".repeat(500), ..page }.valid());
        // One of another world is neither shown nor marked here.
        let foreign = Place { planet: 1, ..g.progress.memory.atlas[0].clone() };
        g.progress.memory.atlas = vec![foreign.clone()];
        look(&mut g);
        assert!(g.atlas.rows.iter().all(|r| r.place.planet != 1));
        g.mark_place(&foreign);
        assert!(g.waypoints.is_empty());
    }

    #[test]
    fn the_compass_smells_what_it_is_set_to() {
        let mut g = at_a_nest();
        let slot = g.inventory.selected;
        (g.inventory.slots[slot].id, g.inventory.slots[slot].count) = (BIO_COMPASS, 1);
        g.environment.weather = Weather::Clear;
        g.tick_compass(0.1);
        let door = g.nest.as_ref().unwrap().colony.base;
        assert_eq!(g.compass.trail.as_ref().unwrap().0, door);
        assert!(g.compass_hint().unwrap().ends_with("forte"));
        // Far enough, and the rain takes it away.
        let home = g.astronaut;
        let (east, north) = crate::universe::v10::frame(home.normalize());
        let far = [east, -east, north, -north].into_iter().map(|d| (home + d * 1300.0).normalize() * home.length());
        let mut lost = 0;
        for at in far {
            g.astronaut = at;
            g.compass.round = 0.0;
            g.environment.weather = Weather::Clear;
            g.tick_compass(0.1);
            assert!(g.compass.trail.is_some());
            g.compass.round = 0.0;
            g.environment.weather = Weather::Rain;
            g.tick_compass(0.1);
            lost += usize::from(g.compass.trail.is_none());
        }
        assert!(lost > 0);
        let turned: Vec<Scent> = (0..4).map(|_| (g.turn_compass(), g.compass.scent).1).collect();
        assert_eq!(turned, [Scent::Animals, Scent::Giants, Scent::Disease, Scent::Colonies]);
        g.inventory.slots[slot].count = 0;
        g.tick_compass(0.1);
        assert!(g.compass.trail.is_none() && g.compass_hint().is_none());
    }

    #[test]
    #[ignore]
    fn cost_of_a_round() {
        let mut g = at_a_nest();
        look(&mut g);
        let page = nest(&g).place;
        for i in 0..100 {
            g.progress.memory.atlas.push(Place { first: f64::from(i), ..page.clone() });
        }
        let t = std::time::Instant::now();
        (0..100).for_each(|_| look(&mut g));
        println!("ROUND {:?}", t.elapsed() / 100);
        let t = std::time::Instant::now();
        (0..100).for_each(|_| { g.places_here(); });
        println!("HERE {:?}", t.elapsed() / 100);
    }
}

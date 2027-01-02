//! The memorial garden and the expedition museum in play: cuttings taken on
//! foot, the beds and glass cases of the aft rooms, and the groves that go
//! back to open ground (see `memorial`).
use super::*;
use crate::{
    comfort::CUTTING_CASE,
    memorial::{self, bed_at, case_at, Cutting, Grove, Leaf, News, Stand, BEARS_K, BEDS, CASE, CASES, MAX_GROVES},
    relativity::calendar,
    universe::{biome::Biome, exobio, feral::Crop, food_plants, props::Prop},
    vesper::Mood,
};
use std::sync::Arc;

const ROUND_S: f64 = 1.0;
/// How close to a bed or a case one has to stand.
const REACH_M: f64 = 1.9;
/// Groves farther than this change nothing that is drawn.
const SEEN_M: f64 = 400.0;
/// Two groves of the player do not share the same ground.
const APART_M: f64 = 20.0;
const FIRST_XP: u32 = 10;
const GROWN_XP: u32 = 25;
const GROVE_XP: u32 = 40;
const HOME_XP: u32 = 100;

#[derive(Default)]
pub struct Groves {
    round: f64,
    pub stands: Arc<[Stand]>,
    /// Changes with `stands`.
    pub stamp: usize,
    /// Case looked at last, and which of its pieces.
    shown: (usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Bed(usize),
    Case(usize),
}

/// One glass case: what it is about, and a line for each piece.
pub struct Exhibit {
    pub title: &'static str,
    pub empty: &'static str,
    pub pieces: Vec<String>,
}

fn biome_name(id: u16) -> &'static str {
    Biome::from_surface_id(id).map_or("bioma desconhecido", |b| b.name())
}

impl Game {
    pub(crate) fn world_name(&self, planet: u64) -> String {
        self.progress.memory.time.visits.iter().find(|v| v.planet == planet).map_or_else(|| "mundo sem registro".into(), |v| v.name.clone())
    }

    fn here_name(&self) -> String {
        format!("{} · {}", self.navigation.body_label(self.active_planet), self.navigation.system_name())
    }

    /// Lets the plants aboard live through some ship years.
    pub(super) fn age_garden(&mut self, years: f64) {
        let powered = self.ship_systems.powered();
        let news = self.ship_systems.garden.pass(years, powered);
        let mut dead = Vec::new();
        for item in news {
            match item {
                News::Died(i) => dead.extend(self.ship_systems.garden.bed(i).map(|b| b.plant.name())),
                News::Grown(i) => {
                    let Some(b) = self.ship_systems.garden.bed(i) else { continue };
                    let (name, world) = (b.plant.name(), b.plant.world.clone());
                    self.progress.xp += GROWN_XP;
                    self.vesper.announce("memorial_grown", Mood::Info, format!("{name}, de {world}, está adulta no jardim memorial. Já dá para tirar uma muda enraizada e plantar em terra firme."));
                    self.chronicle(format!("{name} cresceu a bordo, no jardim memorial."));
                }
            }
        }
        if !dead.is_empty() {
            let names = dead.join(", ");
            self.vesper.announce("memorial_lost", Mood::Warn, format!("Sem energia as lâmpadas apagaram, e perdemos no jardim memorial: {names}. As placas ficaram."));
            self.chronicle(format!("Morreu no jardim memorial, no escuro: {names}."));
        }
    }

    fn holds_case(&self) -> bool {
        let s = self.inventory.slots[self.inventory.selected];
        s.count > 0 && s.id == CUTTING_CASE
    }

    /// The plant at hand, as a cutting of it would be.
    fn cutting_here(&self) -> Option<(Prop, Cutting)> {
        let p = *self.nearest_prop()?;
        let (leaf, species) = (Leaf::of(p.kind)?, p.species?);
        let c = Cutting {
            species: species.id,
            leaf,
            planet: self.planet.seed,
            world: self.here_name(),
            at: p.position,
            biome: self.generator.biome_at(to_core(p.position)).surface_id(),
            year: calendar(self.world_year()),
            warm: food_plants::temperature(self.planet.seed, self.planet.radius_m, p.position),
            rooted: false,
        };
        Some((p, c))
    }

    /// Plants that are not from here: their genes were not made by this
    /// world, or by no world at all.
    fn foreign(&self, p: &Prop) -> bool {
        self.feral.fields.iter().any(|f| f.owns(p)) || self.progress.memory.groves.iter().any(|g| g.planet == self.planet.seed && !g.home() && p.species.is_some_and(|q| q.id == g.plant.species))
    }

    fn refusal(&self, p: &Prop, c: &Cutting) -> Option<String> {
        let name = c.name();
        if self.foreign(p) {
            Some(format!("{name} não nasceu aqui: foi plantada ou criada em laboratório"))
        } else if self.ship_systems.garden.has(c) {
            Some(format!("{name} já está com você ou no jardim da nave"))
        } else if self.ship_systems.garden.held.len() >= CASE {
            Some(format!("o estojo está cheio, com {CASE} mudas"))
        } else {
            None
        }
    }

    /// Right-click with the case: a cutting, or crouched, a grove.
    pub(super) fn use_cutting_case(&mut self) -> bool {
        if self.mode != Mode::Foot {
            self.chat.print("O estojo colhe e planta em terra firme. A bordo, use F junto de um canteiro.");
            return false;
        }
        if self.input.crouch {
            return self.found_grove();
        }
        let Some((p, c)) = self.cutting_here() else {
            self.chat.print("Chegue perto de um capim, junco, samambaia ou flor silvestre.");
            return false;
        };
        if let Some(why) = self.refusal(&p, &c) {
            self.chat.print(format!("Sem muda: {why}."));
            return false;
        }
        let first = self.awakened_ruins.insert(crate::sensors::found_key(self.planet.seed, c.species ^ 0x4d55_4441));
        if first {
            self.progress.xp += FIRST_XP;
        }
        let garden = &mut self.ship_systems.garden;
        garden.held.push(c.clone());
        let n = garden.held.len();
        self.take_prop(&p);
        self.sounds.push(crate::audio::Sfx::Pickup);
        self.chat.print(format!("Muda de {} ({}) no estojo: {n} de {CASE}.", c.name(), c.leaf.label()));
        if n == 1 && self.ship_systems.garden.planted().next().is_none() && self.progress.memory.groves.is_empty() {
            self.vesper.announce("memorial_first", Mood::Info, "Guardei de onde ela veio. Na sala de popa, à esquerda do corredor, há doze canteiros vazios esperando por isso.");
        }
        true
    }

    fn rooted(&self) -> Option<usize> {
        self.ship_systems.garden.held.iter().position(|c| c.rooted)
    }

    /// Why cutting `c` would not take where the player stands.
    fn unfit(&self, c: &Cutting) -> Option<String> {
        let (planet, at) = (self.planet.seed, self.astronaut);
        let warm = food_plants::temperature(planet, self.planet.radius_m, at);
        if !self.grounded || self.swimming || self.cave_depth() > 3.0 {
            return Some("ela precisa de chão firme a céu aberto".into());
        }
        if !self.environment.living {
            return Some("nada vivo cresce neste ar".into());
        }
        if (warm - c.warm).abs() > BEARS_K {
            return Some(format!("aqui faz {:.0} °C, e no lugar dela, {:.0} °C", warm - 273.15, c.warm - 273.15));
        }
        if self.progress.memory.groves.iter().any(|g| g.planet == planet && g.at.distance(at) < APART_M) {
            return Some(format!("já existe um bosque seu a menos de {APART_M:.0} m"));
        }
        if self.progress.memory.groves.len() >= MAX_GROVES {
            return Some(format!("você já mantém {MAX_GROVES} bosques"));
        }
        (!self.verdant(at)).then(|| "o chão daqui não segura plantas".into())
    }

    fn found_grove(&mut self) -> bool {
        let Some(i) = self.rooted() else {
            self.chat.print("Nenhuma muda enraizada no estojo. Só as que cresceram no jardim da nave pegam em terra firme.");
            return false;
        };
        let plant = self.ship_systems.garden.held[i].clone();
        if let Some(why) = self.unfit(&plant) {
            self.chat.print(format!("{} não pega aqui: {why}.", plant.name()));
            return false;
        }
        self.ship_systems.garden.held.remove(i);
        let grove = Grove { planet: self.planet.seed, at: self.astronaut, clock: self.world_clock(), plant };
        let (home, name) = (grove.home(), grove.plant.name());
        let known = self.progress.memory.groves.iter().any(|g| g.planet == grove.planet && g.plant.same(&grove.plant));
        if !known {
            self.progress.xp += if home { HOME_XP } else { GROVE_XP };
        }
        self.sounds.push(crate::audio::Sfx::Plant);
        if home {
            self.vesper.announce("memorial_home", Mood::Info, format!("{name} voltou para o lugar de onde saiu. Em {:.0} anos ela toma 60 m em volta e protege este chão.", memorial::GROVE_YEARS));
            self.chronicle(format!("{name} voltou ao lugar de origem, vinda do jardim memorial."));
        } else {
            self.vesper.announce("memorial_grove", Mood::Info, format!("{name}, de {}, agora também vive aqui. Volte daqui a alguns anos para ver.", grove.plant.world));
            self.chronicle(format!("{name}, de {}, foi plantada em terra firme.", grove.plant.world));
        }
        self.progress.memory.groves.push(grove);
        self.refresh_groves();
        true
    }

    fn refresh_groves(&mut self) {
        let (planet, clock, me) = (self.planet.seed, self.world_clock(), self.astronaut);
        let stands: Vec<Stand> = self.progress.memory.groves.iter().filter(|g| g.planet == planet && g.at.distance(me) < SEEN_M).map(|g| g.stand(clock)).collect();
        if stands[..] != self.groves.stands[..] {
            self.groves.stands = stands.into();
            self.groves.stamp += 1;
        }
    }

    pub(super) fn tick_groves(&mut self, dt: f64) {
        self.groves.round += dt;
        if self.groves.round >= ROUND_S {
            self.groves.round = 0.0;
            self.refresh_groves();
        }
    }

    /// Land that the groves of this planet keep.
    pub(super) fn grove_care(&self) -> impl Iterator<Item = crate::restoration::Care> + '_ {
        let (planet, clock) = (self.planet.seed, self.world_clock());
        self.progress.memory.groves.iter().filter(move |g| g.planet == planet).filter_map(move |g| g.care(clock))
    }

    pub fn groves_here(&self) -> Vec<(&Grove, f64)> {
        let clock = self.world_clock();
        self.progress.memory.groves.iter().filter(|g| g.planet == self.planet.seed).map(|g| (g, g.reach(clock))).collect()
    }

    /// What the groves of this planet did since `left`.
    pub(super) fn grove_news(&self, left: f64) -> Vec<String> {
        let (planet, clock, me) = (self.planet.seed, self.world_clock(), self.astronaut);
        let mut near: Vec<&Grove> = self.progress.memory.groves.iter().filter(|g| g.planet == planet && g.reach(clock) - g.reach(left) >= 5.0).collect();
        near.sort_by(|a, b| a.at.distance(me).total_cmp(&b.at.distance(me)));
        near.into_iter().take(2).map(|g| format!("O bosque de {} que você plantou já cobre {:.0} m em volta.", g.plant.name(), g.reach(clock))).collect()
    }

    pub fn cutting_hint(&self) -> Option<String> {
        if !self.holds_case() || self.mode != Mode::Foot {
            return None;
        }
        let garden = &self.ship_systems.garden;
        let mut text = format!("Estojo de mudas: {} de {CASE}", garden.held.len());
        if let Some(i) = self.rooted() {
            text.push_str(&format!(" · agachado + botão direito planta {} aqui", garden.held[i].name()));
        }
        if let Some((p, c)) = self.cutting_here() {
            text.push_str(&match self.refusal(&p, &c) {
                Some(why) => format!(" · {why}"),
                None => format!(" · botão direito colhe muda de {}", c.name()),
            });
        }
        Some(text)
    }

    /// The bed or case beside the player, aboard.
    fn deck_spot(&self) -> Option<Spot> {
        let grid = self.mothership.as_ref().filter(|_| self.mode == Mode::Mothership && self.transfer.is_none())?;
        // What the player faces wins over what is behind.
        let at = grid.to_local(self.astronaut + self.forward_direction() * 0.9);
        let far = |[x, z]: [f32; 2]| (at.x - f64::from(x)).hypot(at.z - f64::from(z));
        let beds = (0..BEDS).map(|i| (far(bed_at(i)), Spot::Bed(i)));
        let cases = (0..CASES).map(|i| (far(case_at(i)), Spot::Case(i)));
        beds.chain(cases).filter(|(d, _)| *d < REACH_M).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, s)| s)
    }

    /// The first cutting that is not alive in some bed yet.
    fn next_to_plant(&self) -> Option<usize> {
        let garden = &self.ship_systems.garden;
        garden.held.iter().position(|c| !garden.planted().any(|(_, b)| b.alive() && b.plant.same(c)))
    }

    /// Words of the plate over a bed.
    pub fn plate(&self, i: usize) -> Option<String> {
        let b = self.ship_systems.garden.bed(i)?;
        let c = &b.plant;
        let state = if !b.alive() {
            "morreu no escuro".into()
        } else if b.vigor < 0.95 {
            format!("murcha, {:.0}% de vigor", b.vigor * 100.0)
        } else if b.ripe() {
            "adulta".into()
        } else {
            format!("{:.0}% crescida", b.grown() * 100.0)
        };
        Some(format!("{} ({}) · {state}\nDe {}, {}, a {:.0} °C, no ano {:.0}", c.name(), c.leaf.label(), c.world, biome_name(c.biome).to_lowercase(), c.warm - 273.15, c.year))
    }

    pub fn deck_prompt(&self) -> Option<String> {
        let garden = &self.ship_systems.garden;
        Some(match self.deck_spot()? {
            Spot::Case(i) => {
                let e = self.exhibit(i);
                let n = e.pieces.len();
                if n == 0 {
                    return Some(format!("{}\n{}", e.title, e.empty));
                }
                let k = if self.groves.shown.0 == i { self.groves.shown.1 % n } else { 0 };
                let more = if n > 1 { "\nF: próxima peça" } else { "" };
                format!("{} · {} de {n}\n{}{more}", e.title, k + 1, e.pieces[k])
            }
            Spot::Bed(i) => match (garden.bed(i), self.plate(i)) {
                (Some(b), Some(plate)) => {
                    let ask = if self.input.crouch || !b.alive() {
                        "F: esvaziar o canteiro"
                    } else if !b.ripe() {
                        "Agachado, F esvazia o canteiro"
                    } else if garden.held.len() >= CASE {
                        "O estojo está cheio"
                    } else if garden.held.iter().any(|h| h.rooted && h.same(&b.plant)) {
                        "Muda enraizada no estojo: plante em terra firme"
                    } else {
                        "F: tirar uma muda enraizada"
                    };
                    format!("{plate}\n{ask}")
                }
                _ => match self.next_to_plant() {
                    Some(k) => format!("Canteiro {} do jardim memorial\nF: plantar {}, de {}", i + 1, garden.held[k].name(), garden.held[k].world),
                    None => format!("Canteiro {} do jardim memorial\nVazio. Traga mudas no Estojo de mudas", i + 1),
                },
            },
        })
    }

    /// F beside a bed or a case. True keeps the player aboard.
    pub(super) fn tend_deck(&mut self) -> bool {
        let Some(spot) = self.deck_spot() else { return false };
        let i = match spot {
            Spot::Case(i) => {
                let n = self.exhibit(i).pieces.len();
                let now = if self.groves.shown.0 == i { self.groves.shown.1 } else { 0 };
                self.groves.shown = (i, if n == 0 { 0 } else { (now + 1) % n });
                self.sounds.push(crate::audio::Sfx::Click);
                return true;
            }
            Spot::Bed(i) => i,
        };
        let next = self.next_to_plant();
        let crouch = self.input.crouch;
        let garden = &mut self.ship_systems.garden;
        match garden.bed(i) {
            None => {
                let Some(k) = next else { return true };
                let c = garden.held.remove(k);
                let text = format!("{}, de {}, foi para o jardim memorial.", c.name(), c.world);
                garden.plant(i, c);
                self.sounds.push(crate::audio::Sfx::Plant);
                self.chronicle(text);
            }
            Some(b) if crouch || !b.alive() => {
                garden.beds[i] = None;
                self.sounds.push(crate::audio::Sfx::Cancel);
            }
            Some(b) if b.ripe() && garden.held.len() < CASE && !garden.held.iter().any(|h| h.rooted && h.same(&b.plant)) => {
                let c = Cutting { rooted: true, ..b.plant.clone() };
                self.chat.print(format!("Muda enraizada de {} no estojo. Em terra firme, com o Estojo de mudas na mão, agache e use o botão direito.", c.name()));
                garden.held.push(c);
                self.sounds.push(crate::audio::Sfx::Pickup);
            }
            Some(_) => {}
        }
        true
    }

    /// What stands in a glass case, the newest first: all of it is read from
    /// what the expeditions really recorded.
    pub fn exhibit(&self, i: usize) -> Exhibit {
        let m = &self.progress.memory;
        match i {
            0 => Exhibit {
                title: "Testemunhos do solo",
                empty: "Vazio. A sonda de testemunhos traz colunas do chão",
                pieces: m.cores.iter().rev().map(|c| {
                    let clear = c.layers.iter().max_by(|a, b| a.cm.total_cmp(&b.cm)).map_or("sem camadas legíveis".into(), |l| format!("mais clara: {}", l.trace.label().to_lowercase()));
                    format!("Testemunho {} · {}, ano {:.0}\n{} camada(s), {clear}", c.number, self.world_name(c.planet), calendar(c.year), c.layers.len())
                }).collect(),
            },
            1 => Exhibit {
                title: "Achados arqueológicos",
                empty: "Vazio. O que você puser em uma vitrine aparece aqui também",
                pieces: self.progress.museum.iter().rev().map(|id| crate::items::definition(*id).map_or_else(|| "Peça sem nome".into(), |d| d.name)).chain(m.digs.iter().rev().filter(|d| d.done).map(|d| {
                    format!("Sítio documentado · {}\n{}, {} de {} achado(s) recuperados", self.world_name(d.planet), d.name, d.recovered(), d.marks.len())
                })).collect(),
            },
            2 => Exhibit {
                title: "Vida extinta",
                empty: "Vazio. Fósseis e bancos genéticos contam quem viveu antes",
                pieces: m.genetics.genomes.iter().rev().map(|g| {
                    format!("{} · {}\n{} de {} trechos do genoma lidos", exobio::get(g.id).name, self.world_name(g.planet), g.known(), crate::genetics::LOCI)
                }).collect(),
            },
            3 => Exhibit {
                title: "Raças criadas",
                empty: "Vazio. Escolher os pais por gerações fixa uma raça",
                pieces: m.breeds.iter().rev().map(|b| {
                    format!("Raça {} · {}, ano {:.0}", b.gene.breed(b.high).unwrap_or_default(), self.world_name(b.planet), calendar(b.year))
                }).collect(),
            },
            4 => Exhibit {
                title: "Cultivos de laboratório",
                empty: "Vazio. Estude um cultivo fugido até entender para que servia",
                pieces: m.feral.iter().rev().filter(|s| s.samples >= feral::SAMPLES).filter_map(|s| {
                    let c = Crop::of(s.planet, s.site)?;
                    let end = if s.contained { "contido pelos drones" } else { "ainda solto" };
                    Some(format!("{} · {}\n{}, {end}", c.name(), self.world_name(s.planet), c.design.label()))
                }).collect(),
            },
            _ => Exhibit {
                title: "Diário das viagens",
                empty: "Vazio. A primeira viagem entre estrelas abre o diário",
                pieces: m.time.voyages.iter().rev().map(|v| {
                    let route = if v.returns() { "ida e volta à mesma estrela" } else { "para outra estrela" };
                    format!("Partida no ano {:.0}, {route}\n{:.0} anos lá fora, {:.0} a bordo", v.year, v.outside, v.aboard)
                }).collect(),
            },
        }
    }

    /// `/jardim`: a planted garden, to see it at work (creative).
    pub fn stock_garden(&mut self) -> String {
        let mut found: Vec<Cutting> = Vec::new();
        for p in crate::universe::ground_cover::discover(self.planet.seed, self.planet.radius_m, self.astronaut) {
            let (Some(leaf), Some(s)) = (Leaf::of(p.kind), p.species) else { continue };
            let c = Cutting {
                species: s.id,
                leaf,
                planet: self.planet.seed,
                world: self.here_name(),
                at: p.position,
                biome: self.generator.biome_at(to_core(p.position)).surface_id(),
                year: calendar(self.world_year()),
                warm: food_plants::temperature(self.planet.seed, self.planet.radius_m, p.position),
                rooted: false,
            };
            if !found.iter().any(|f| f.same(&c)) {
                found.push(c);
            }
        }
        // One of each shape before a second of any.
        let mut turn = [0; 4];
        // Cached: the key counts, so each plant is asked for it once.
        found.sort_by_cached_key(|c| {
            turn[c.leaf as usize] += 1;
            (turn[c.leaf as usize], c.leaf as usize)
        });
        if found.is_empty() {
            return "Nenhuma planta silvestre por perto. Use em solo, onde haja vegetação.".into();
        }
        found.truncate(BEDS);
        let n = found.len();
        for (i, c) in found.into_iter().enumerate() {
            let need = c.grows_in();
            self.ship_systems.garden.plant(i, c);
            // From sprouts to grown ones.
            self.ship_systems.garden.beds[i].as_mut().expect("just planted").age = need * (0.25 + i as f64 / 7.0);
        }
        format!("Jardim memorial com {n} espécies deste lugar.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::seed::mix64,
        ecomemory::YEAR_S,
        universe::{ecology as habitats, formation::V18, ground_cover, star_system::StarSystem},
        voxel::ship_grid::ShipGrid,
    };

    /// On foot in a meadow of a living world, case in hand.
    fn in_a_meadow() -> Game {
        for planet in (0..60_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4d45), V18, true).planets).filter(|p| p.landable() && habitats::biosphere(p.seed)) {
            let mut g = Game::new(planet, 17);
            g.mode = Mode::Foot;
            g.inventory.set_creative(false);
            g.environment.living = true;
            g.grounded = true;
            let radius = g.planet.radius_m;
            for k in 0..12 {
                let up = DVec3::new(1.0, f64::from(k) * 0.05, 0.3).normalize();
                g.astronaut = up * (g.generator.surface_radius(to_core(up), radius) + 0.1);
                look(&mut g);
                if g.verdant(g.astronaut) && kinds(&g) >= 2 {
                    g.inventory.selected = 0;
                    (g.inventory.slots[0].id, g.inventory.slots[0].count) = (CUTTING_CASE, 1);
                    return g;
                }
            }
        }
        panic!("no meadow");
    }

    fn look(g: &mut Game) {
        let mut props = ground_cover::discover(g.planet.seed, g.planet.radius_m, g.astronaut);
        memorial::settle(&mut props, &g.groves.stands);
        g.nearby_props = props;
    }

    fn kinds(g: &Game) -> usize {
        g.nearby_props.iter().filter(|p| Leaf::of(p.kind).is_some()).filter_map(|p| p.species).map(|s| s.id).collect::<std::collections::HashSet<_>>().len()
    }

    /// Walks to a plant whose species is not kept yet and cuts it.
    fn cut(g: &mut Game) -> Cutting {
        let all = g.nearby_props.clone();
        for p in all {
            g.astronaut = p.position;
            if g.cutting_here().is_some_and(|(p, c)| g.refusal(&p, &c).is_none()) {
                assert!(g.try_eat());
                return g.ship_systems.garden.held.last().unwrap().clone();
            }
        }
        panic!("nothing to cut");
    }

    fn board(g: &mut Game) {
        g.mothership = Some(ShipGrid::docked_hull(g.astronaut * 1.01, (DVec3::X, DVec3::Y, DVec3::Z)));
        g.mode = Mode::Mothership;
    }

    fn stand_by(g: &mut Game, [x, z]: [f32; 2]) {
        let grid = g.mothership.as_ref().unwrap();
        g.astronaut = grid.to_world(DVec3::new(f64::from(x) + 1.2, (1 - grid.half_sizes[1]) as f64 + 1.0, f64::from(z)));
    }

    #[test]
    fn a_plant_goes_aboard_grows_and_goes_home() {
        let mut g = in_a_meadow();
        let ground = g.astronaut;
        let c = cut(&mut g);
        assert!(!c.rooted && c.planet == g.planet.seed && c.world == g.here_name());
        look(&mut g);
        // One of each kind, and a wild cutting does not take in the ground.
        g.astronaut = c.at;
        assert!(!g.nearby_props.iter().filter(|p| p.species.is_some_and(|s| s.id == c.species)).any(|p| {
            g.refusal(p, &c).is_none()
        }));
        g.input.crouch = true;
        assert!(!g.try_eat() && g.progress.memory.groves.is_empty());
        g.input.crouch = false;

        board(&mut g);
        stand_by(&mut g, bed_at(4));
        assert!(g.deck_prompt().unwrap().contains("F: plantar"));
        assert!(g.interact() && g.mode == Mode::Mothership, "F tends the bed instead of leaving");
        assert!(g.ship_systems.garden.held.is_empty() && g.plate(4).unwrap().contains(&c.world));
        let water = g.ship_systems.garden.recycling();
        assert!(g.interact() && g.ship_systems.garden.held.is_empty(), "too young to give");
        g.pass_years(20.0);
        g.mode = Mode::Mothership;
        stand_by(&mut g, bed_at(4));
        assert!(g.ship_systems.garden.bed(4).unwrap().ripe() && g.ship_systems.garden.recycling() > water);
        assert!(g.interact() && g.interact(), "a second press takes no second one");
        assert_eq!(g.ship_systems.garden.held.iter().filter(|c| c.rooted).count(), 1);

        g.mode = Mode::Foot;
        g.grounded = true;
        g.environment.living = true;
        g.astronaut = ground;
        g.input.crouch = true;
        let xp = g.progress.xp;
        assert!(g.try_eat(), "{:?}", g.unfit(&c));
        assert_eq!((g.progress.memory.groves.len(), g.progress.xp - xp), (1, HOME_XP));
        assert!(g.grove_care().next().is_none(), "nothing kept yet");
        let stamp = (g.cover_version(), g.groves.stands[0].reach);
        g.progress.years += 30.0;
        g.tick_groves(ROUND_S);
        assert!(g.cover_version() != stamp.0 && g.groves.stands[0].reach > 9.0 * stamp.1);
        assert_eq!(g.grove_care().next().unwrap().years, 40.0);
        assert_eq!(g.grove_news(g.world_clock() - 30.0 * YEAR_S).len(), 1);
        assert!(g.grove_news(g.world_clock() - YEAR_S).is_empty());
        // The plants around are of its kind, and none became another object.
        let wild = ground_cover::discover(g.planet.seed, g.planet.radius_m, ground);
        look(&mut g);
        let own = |props: &[Prop]| props.iter().filter(|p| p.position.distance(ground) < 30.0 && p.species.is_some_and(|s| s.id == c.species)).count();
        assert!(own(&g.nearby_props) > own(&wild) + 20, "{} {}", own(&g.nearby_props), own(&wild));
        assert!(wild.iter().zip(&g.nearby_props).all(|(a, b)| (a.id, a.position, a.yields) == (b.id, b.position, b.yields)));
    }

    #[test]
    fn a_grove_mends_burnt_land_like_a_station() {
        let mut g = in_a_meadow();
        let at = g.astronaut;
        let c = cut(&mut g);
        g.progress.memory.groves.push(Grove { planet: g.planet.seed, at, clock: g.world_clock() - 12.0 * YEAR_S, plant: c });
        let care: Vec<_> = g.grove_care().collect();
        assert!(crate::restoration::head_start(&care, at) >= 40.0 && crate::restoration::head_start(&care, at + g.basis().0 * 90.0) == 0.0);
    }

    #[test]
    fn groves_refuse_dead_air_and_the_wrong_climate() {
        let mut g = in_a_meadow();
        let c = cut(&mut g);
        assert_eq!(g.unfit(&c), None);
        assert!(g.unfit(&Cutting { warm: c.warm + 30.0, ..c.clone() }).unwrap().contains("°C"));
        g.environment.living = false;
        assert!(g.unfit(&c).is_some());
        g.environment.living = true;
        g.progress.memory.groves.push(Grove { planet: g.planet.seed, at: g.astronaut, clock: 0.0, plant: c.clone() });
        assert!(g.unfit(&c).unwrap().contains("bosque"));
    }

    #[test]
    fn the_dark_kills_the_garden_and_the_plates_stay() {
        let mut g = in_a_meadow();
        let c = cut(&mut g);
        g.ship_systems.garden.held.clear();
        g.ship_systems.garden.plant(0, c.clone());
        g.ship_systems.energy = 0.0;
        g.age_garden(30.0);
        assert!(g.plate(0).unwrap().contains("morreu"));
        assert!(g.progress.memory.chronicle.last().unwrap().text.contains(&c.name()));
        board(&mut g);
        stand_by(&mut g, bed_at(0));
        assert!(g.interact() && g.ship_systems.garden.bed(0).is_none());
    }

    #[test]
    fn the_stocked_garden_starts_with_different_shapes() {
        let mut g = in_a_meadow();
        assert!(g.stock_garden().starts_with("Jardim memorial com"));
        let garden = &g.ship_systems.garden;
        let all: Vec<_> = garden.planted().map(|(_, b)| b.plant.clone()).collect();
        assert!((2..=BEDS).contains(&all.len()));
        assert!(all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().all(|b| !a.same(b))));
        let leaves: std::collections::HashSet<_> = all.iter().map(|c| c.leaf as usize).collect();
        let first: std::collections::HashSet<_> = all.iter().take(leaves.len()).map(|c| c.leaf as usize).collect();
        assert_eq!(first, leaves);
    }

    #[test]
    fn cases_show_what_was_recorded_and_nothing_else() {
        let mut g = in_a_meadow();
        assert!((0..CASES).all(|i| g.exhibit(i).pieces.is_empty()));
        let sherd = crate::archaeology::museum_pieces()[0];
        g.progress.museum.extend([sherd, crate::archaeology::museum_pieces()[1]]);
        g.progress.memory.breeds.push(crate::lineage::Breed { planet: 1, species: 2, gene: crate::lineage::Gene::Size, high: true, year: 3.0 });
        assert_eq!((g.exhibit(1).pieces.len(), g.exhibit(3).pieces.len(), g.exhibit(0).pieces.len()), (2, 1, 0));
        board(&mut g);
        stand_by(&mut g, case_at(1));
        let first = g.deck_prompt().unwrap();
        assert!(first.contains("1 de 2") && g.interact());
        assert!(g.deck_prompt().unwrap().contains("2 de 2") && g.interact());
        assert_eq!(g.deck_prompt().unwrap(), first);
        // Away from everything, F leaves the ship as before.
        g.astronaut = g.mothership.as_ref().unwrap().hull_center();
        assert!(g.deck_prompt().is_none() && !g.tend_deck());
    }

    #[test]
    fn deck_places_are_clear_of_walls_doors_and_each_other() {
        let grid = ShipGrid::docked_hull(DVec3::ZERO, (DVec3::X, DVec3::Y, DVec3::Z));
        let floor = 1 - grid.half_sizes[1];
        let spots: Vec<[f32; 2]> = (0..BEDS).map(bed_at).chain((0..CASES).map(case_at)).collect();
        for (i, [x, z]) in spots.iter().enumerate() {
            for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                for y in floor..floor + 3 {
                    assert!(!grid.is_solid([(x + dx).round() as i64, y, (z + dz).round() as i64]), "{x} {z}");
                }
            }
            assert!((z + 14.0).abs() > 3.0, "door");
            assert!(spots[i + 1..].iter().all(|[a, b]| (a - x).abs() > 3.0 || (b - z).abs() > 3.0));
        }
    }
}

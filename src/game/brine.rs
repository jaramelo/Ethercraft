//! The liquids of other worlds in play: what they do to a swimmer and to what
//! falls in them, and the sampling flask that brings them back for use.
use super::*;
use crate::{
    comfort::{FLASK, FLASK_NITROGEN},
    crafting::Family,
    inventory::Stack,
    universe::{geology::SULFUR, liquid::{self, Nature}},
    vesper::Mood,
    voxel::{block::Voxel, chunk::ChunkPos},
};

const REACH_M: f64 = 5.0;
/// Molten blocks around the aimed one that a flask of nitrogen makes solid.
const FREEZE_M: f64 = 2.3;
const LAVA: u16 = 273;
const MOLTEN_SULFUR: u16 = 276;
/// Seconds in acid that cost the metal in hand a point of wear.
const BITE_S: f64 = 5.0;
/// Speed at which what is lighter comes up.
const RISE_M_S: f64 = 1.2;
const DROPS_M: f64 = 48.0;

#[derive(Default)]
pub struct Brine {
    /// A flask was used; aimed on the next tick, when the land is at hand.
    pub asked: bool,
    bitten: f64,
}

/// Density of a thing in the backpack, by its family.
fn density(id: u16) -> f64 {
    match crate::crafting::family_of(id) {
        Some(Family::Organic) => 650.0,
        Some(Family::Ice) => 917.0,
        Some(Family::Metal) => 7800.0,
        _ => 2500.0,
    }
}

impl Game {
    /// The liquid around the torso; water where nobody looked.
    pub(super) fn bath(&self) -> Nature {
        liquid::nature(self.torso_liquid.unwrap_or(liquid::LIQUID_BASE))
    }

    /// Line under the crosshair while swimming in something else than water.
    pub fn bath_reading(&self) -> Option<String> {
        let id = self.torso_liquid.filter(|id| self.swimming && *id != liquid::LIQUID_BASE)?;
        let n = liquid::nature(id);
        let heat = n.temperature_k.map_or(String::new(), |k| format!(" · {:.0} °C", k - 273.15));
        Some(format!("{}{heat} · {}", liquid::get(id)?.name, n.describe()))
    }

    pub fn use_flask(&mut self) -> bool {
        self.brine.asked = self.mode == Mode::Foot;
        self.brine.asked
    }

    pub(super) fn tick_brine(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        if self.mode == Mode::Foot && self.swimming && !self.inventory.creative {
            self.soak(dt);
        } else {
            self.brine.bitten = 0.0;
        }
        self.float_drops(chunks);
        if std::mem::take(&mut self.brine.asked) { self.pour_flask(chunks) } else { 0 }
    }

    /// Cold liquids take heat from the suit, and acid eats metal.
    fn soak(&mut self, dt: f64) {
        let Some(id) = self.torso_liquid.filter(|id| *id != liquid::LIQUID_BASE) else { return };
        let n = liquid::nature(id);
        self.environment.battery = (self.environment.battery - n.chill() * dt).max(0.0);
        if id == 274 {
            self.brine.bitten += dt;
            let held = self.inventory.slots[self.inventory.selected];
            if self.brine.bitten >= BITE_S {
                self.brine.bitten = 0.0;
                if held.count > 0 && crate::tools::tool(held.id).is_some() && self.inventory.wear_selected() {
                    self.sounds.push(crate::audio::Sfx::ToolBreak);
                }
            }
        }
        let text = match id {
            271 => "Metano líquido pesa metade da água: você não boia, só sobe nadando. E está a menos 179 graus, a bateria vai embora aquecendo o traje.",
            272 => "Isto é nitrogênio líquido, a menos 196 graus. Você afunda e o traje gasta muita bateria. Saia logo.",
            277 => "Amônia líquida. É mais leve que a água, então você afunda, e fria o bastante para gastar bateria.",
            274 => "Ácido! Ele é denso e empurra você para cima. Tire a ferramenta da mão ou guarde uma que não faça falta, porque o metal está sendo corroído.",
            275 => "Salmoura. É tão densa que você boia sem esforço, mas mergulhar cansa.",
            _ => "Isto está fundido! Saia já!",
        };
        self.vesper.announce(["bath_methane", "bath_nitrogen", "bath_lava", "bath_acid", "bath_brine", "bath_sulfur", "bath_ammonia"][usize::from(id - 271).min(6)], if id == 275 { Mood::Info } else { Mood::Warn }, text);
    }

    /// What is lighter than the liquid comes up and stays on it.
    fn float_drops(&mut self, chunks: &ChunkStreamer) {
        for i in 0..self.drops.items.len() {
            let d = &self.drops.items[i];
            if d.position.distance_squared(self.astronaut) > DROPS_M * DROPS_M {
                continue;
            }
            let v = chunks.voxel_at(d.position, &self.generator, self.planet.radius_m);
            if v.is_liquid() && liquid::nature(v.id).floats(density(d.id)) {
                let d = &mut self.drops.items[i];
                d.velocity = d.position.normalize_or_zero() * RISE_M_S;
                d.settled = false;
            }
        }
    }

    /// An empty flask takes the liquid in the crosshair; one of nitrogen
    /// makes stone of what is molten.
    fn pour_flask(&mut self, chunks: &mut ChunkStreamer) -> usize {
        let held = self.inventory.slots[self.inventory.selected];
        if held.count == 0 {
            return 0;
        }
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        let seen = (0..(REACH_M / 0.1) as usize).map(|k| eye + forward * (k as f64 * 0.1)).find_map(|p| {
            let v = chunks.voxel_at(p, &self.generator, self.planet.radius_m);
            (v.is_liquid() || v.is_solid()).then_some((p, v))
        });
        let Some((at, v)) = seen.filter(|(_, v)| v.is_liquid()) else {
            self.chat.print("Aponte o frasco para um líquido a até 5 m.");
            return 0;
        };
        if held.id == FLASK {
            let Some(full) = crate::comfort::flask_of(v.id) else {
                self.chat.print(format!("O frasco não serve para isto: {}.", liquid::get(v.id).map_or("líquido", |l| l.name).to_lowercase()));
                return 0;
            };
            self.swap_flask(full);
            return 0;
        }
        if held.id != FLASK_NITROGEN {
            return 0;
        }
        if !matches!(v.id, LAVA | MOLTEN_SULFUR) {
            self.chat.print("O nitrogênio endurece lava e enxofre fundido. Aqui não faria nada.");
            return 0;
        }
        let (home, xyz) = chunks.grid.cell(at);
        let mut cells: Vec<(ChunkPos, [u8; 3], Voxel)> = Vec::new();
        for x in -2..=2_i32 {
            for y in -2..=2_i32 {
                for z in -2..=2_i32 {
                    if f64::from(x * x + y * y + z * z) > FREEZE_M * FREEZE_M {
                        continue;
                    }
                    let (pos, c) = chunks.grid.offset(home, xyz, [x, y, z]);
                    let id = chunks.chunks.get(&pos).map_or(0, |k| k.get(c[0].into(), c[1].into(), c[2].into()).id);
                    let hard = match id {
                        LAVA => Voxel::BASALT,
                        MOLTEN_SULFUR => Voxel { id: SULFUR, orientation: 0, state_data: 0 },
                        _ => continue,
                    };
                    cells.push((pos, c, hard));
                }
            }
        }
        let changed = self.lay(&cells, chunks);
        if changed > 0 {
            self.swap_flask(FLASK);
            for k in 0..6 {
                self.feedback_bursts.push((at + at.normalize_or_zero() * f64::from(k) * 0.3, [0.92, 0.96, 1.0]));
            }
            self.vesper.announce("lava_frozen", Mood::Info, "Endureceu! Dá para andar por cima, mas o que está fundido em volta continua quente.");
        }
        changed
    }

    /// Turns one held flask into another; what does not fit falls at the feet.
    fn swap_flask(&mut self, into: u16) {
        if self.inventory.creative {
            // Nothing runs out there, but a filled flask is seen in the hand.
            if into != FLASK {
                self.inventory.slots[self.inventory.selected] = Stack { id: into, count: 1, wear: 0 };
            }
            self.sounds.push(crate::audio::Sfx::Confirm);
            return;
        }
        {
            let slot = &mut self.inventory.slots[self.inventory.selected];
            slot.count -= 1;
            if slot.count == 0 {
                *slot = Stack::default();
            }
        }
        if !self.inventory.add_worn(into, 0) {
            self.drops.spawn(into, 1, self.astronaut, DVec3::ZERO);
        }
        self.sounds.push(crate::audio::Sfx::Confirm);
    }

    /// The closest pool of some liquid and what fills it, looking at `looks`
    /// places ever farther away.
    fn pool_nearby(&self, looks: u32) -> Option<(DVec3, u16)> {
        let (radius, up) = (self.planet.radius_m, self.astronaut.normalize());
        let (e, n) = crate::universe::v10::frame(up);
        (0..looks).find_map(|i| {
            let (r, turn) = (f64::from(i).sqrt() * 700.0, f64::from(i) * 2.399_963);
            let at = (up * radius + (e * turn.cos() + n * turn.sin()) * r).normalize() * radius;
            crate::universe::formations::discover(&self.generator, radius, at)
                .into_iter()
                .filter_map(|f| f.liquid().map(|id| (f.center, f.radius, id)))
                .min_by(|a, b| a.0.distance_squared(at).total_cmp(&b.0.distance_squared(at)))
                .map(|(c, r, id)| (c + crate::universe::v10::frame(c.normalize()).0 * r * 1.6, id))
        })
    }

    /// `/tp mar`: to the closest shore of a sea of this world, or to the
    /// closest pool where there is none.
    pub fn visit_sea(&mut self) -> String {
        let radius = self.planet.radius_m;
        let up = self.astronaut.normalize();
        let (east, north) = crate::universe::v10::frame(up);
        let wet = |up: DVec3| self.generator.liquid_over(to_core(up), radius);
        let found = (1..6000).find_map(|i| {
            let (r, turn) = (f64::from(i).powi(2) * 0.05 + f64::from(i) * 20.0, f64::from(i) * 2.399_963);
            let there = (up * radius + (east * turn.cos() + north * turn.sin()) * r.min(radius * 2.0)).normalize();
            let column = self.generator.column(to_core(there), radius);
            column.liquid().filter(|(_, level)| level - column.ground() > 4.0).map(|l| (there, l.0))
        });
        let Some((sea, id)) = found else {
            let Some((at, id)) = self.pool_nearby(200) else { return "Nenhum mar nem poça de líquido por perto neste mundo.".into() };
            self.astronaut = at.normalize() * (self.generator.exterior_radius(to_core(at.normalize()), radius) + 2.0);
            self.foot_velocity = DVec3::ZERO;
            return format!("Sem mar por perto. Teleportado para uma poça: {}.", liquid::get(id).map_or("líquido", |l| l.name).to_lowercase());
        };
        // Back toward dry land, if there is some within 3 km.
        let (e, n) = crate::universe::v10::frame(sea);
        let shore = (0..16).filter_map(|k| {
            let turn = f64::from(k) * std::f64::consts::FRAC_PI_8;
            (1..300).map(|m| (f64::from(m) * 10.0, (sea * radius + (e * turn.cos() + n * turn.sin()) * f64::from(m) * 10.0).normalize())).find(|(_, p)| wet(*p).is_none())
        }).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(sea, |s| s.1);
        self.astronaut = shore * (self.generator.exterior_radius(to_core(shore), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado para a beira de um mar: {}.", liquid::get(id).map_or("líquido", |l| l.name).to_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        comfort::{FLASK_METHANE, FLASK_SULFUR},
        voxel::{chunk::ChunkData, storage::DeltaStore},
    };
    use std::sync::Arc;

    /// A player in the middle of three chunks full of one liquid.
    fn bathed(id: u16) -> (Game, ChunkStreamer) {
        let mut g = Game::new(crate::universe::planet::Planet::generate(72, 0), 17);
        g.mode = Mode::Foot;
        g.inventory.set_creative(false);
        let mut s = ChunkStreamer::with_store(g.planet.seed, g.planet.radius_m, Some(Arc::new(DeltaStore::in_memory())));
        let (home, _) = s.grid.cell(g.astronaut);
        let mut full = ChunkData::empty();
        for i in 0..32 * 32 * 32 {
            full.set(i % 32, i / 32 % 32, i / 1024, Voxel { id, orientation: 0, state_data: 0 });
        }
        s.seed((-1..=1).map(|z| (ChunkPos { z: home.z + z, ..home }, full.clone())));
        g.astronaut = s.grid.chunk_point(home, 16.5, 16.5, 16.5);
        g.grounded = false;
        (g, s)
    }

    fn held(g: &Game, id: u16) -> u32 {
        g.inventory.slots.iter().filter(|s| s.id == id).map(|s| u32::from(s.count)).sum()
    }

    /// Height gained and distance swum in two seconds.
    fn swum(id: u16, keys: impl Fn(&mut Game)) -> (f64, f64) {
        let (mut g, s) = bathed(id);
        keys(&mut g);
        let from = g.astronaut;
        for _ in 0..40 {
            g.health = 100.0;
            g.step_grounded(0.05, Some(&s));
        }
        assert_eq!((g.swimming, g.torso_liquid), (true, Some(id)));
        (g.astronaut.length() - from.length(), (g.astronaut.normalize() * from.length()).distance(from))
    }

    #[test]
    fn each_liquid_carries_a_swimmer_in_its_own_way() {
        let rest = |id| swum(id, |_| ()).0;
        assert!((-0.5..-0.1).contains(&rest(270)), "{}", rest(270));
        assert!(rest(271) < -2.0 && rest(277) < rest(272) && rest(272) < -1.0);
        assert!(rest(275) > 0.8 && rest(274) > rest(275));
        let ahead = |id| swum(id, |g| g.input.forward = true).1;
        assert!(ahead(271) > ahead(270) * 1.1 && ahead(276) < ahead(270) * 0.8, "{} {} {}", ahead(271), ahead(270), ahead(276));
        // One can always swim up.
        assert!([271, 272, 273, 274, 275, 276, 277].iter().all(|id| swum(*id, |g| g.input.up = true).0 > 2.0));
        assert!(swum(276, |g| g.input.down = true).0 > swum(270, |g| g.input.down = true).0 + 1.0, "hard to dive");
    }

    #[test]
    fn one_leaves_the_bottom_of_a_light_sea() {
        for id in [270, 271, 272, 277] {
            let (mut g, mut s) = bathed(id);
            let (home, _) = s.grid.cell(g.astronaut);
            let mut floor = s.chunks[&home].as_ref().clone();
            for i in 0..32 * 32 * 16 {
                floor.set(i % 32, i / 32 % 32, i / 1024, Voxel::BASALT);
            }
            s.seed([(home, floor)]);
            let height = |g: &mut Game, s: &ChunkStreamer, steps| {
                let from = g.astronaut.length();
                for _ in 0..steps {
                    g.health = 100.0;
                    g.step_grounded(0.05, Some(s));
                }
                g.astronaut.length() - from
            };
            height(&mut g, &s, 60);
            assert!(height(&mut g, &s, 20).abs() < 0.05, "{id}: lies on the bottom");
            g.input.up = true;
            assert!(height(&mut g, &s, 40) > 2.0, "{id}: cannot leave the bottom");
        }
    }

    #[test]
    fn cold_takes_the_battery_and_acid_the_tool() {
        let after = |id| {
            let (mut g, mut s) = bathed(id);
            g.inventory.slots[0] = Stack { id: 500, count: 1, wear: 0 };
            g.inventory.selected = 0;
            g.step_grounded(0.05, Some(&s));
            g.environment.battery = 100.0;
            (0..30).for_each(|_| { g.tick_brine(1.0, &mut s); });
            (100.0 - g.environment.battery, g.inventory.slots[0].wear)
        };
        assert_eq!(after(270), (0.0, 0));
        let (nitrogen, ammonia, acid) = (after(272), after(277), after(274));
        assert!(nitrogen.0 > 15.0 && ammonia.0 > 1.0 && ammonia.0 < nitrogen.0 && nitrogen.1 == 0);
        assert!(acid.0 == 0.0 && acid.1 >= 5);
    }

    #[test]
    fn light_things_float_and_heavy_ones_sink() {
        let height = |id: u16, item: u16| {
            let (mut g, mut s) = bathed(id);
            let at = g.astronaut + g.astronaut.normalize() * 6.0;
            g.drops.spawn(item, 1, at, DVec3::ZERO);
            for _ in 0..40 {
                g.tick_brine(0.05, &mut s);
                let (me, planet) = (g.astronaut * 2.0, g.planet.radius_m);
                let mut bag = g.inventory.clone();
                let ground = |p: DVec3| s.voxel_at(p, &g.generator, planet).is_solid();
                g.drops.tick(0.05, me, 9.8, &mut bag, ground);
            }
            g.drops.items[0].position.length() - at.length()
        };
        let (wood, iron) = (crate::voxel::block::PLANKS, crate::tools::IRON_INGOT);
        assert!(height(270, wood) > 1.0 && height(270, iron) < -5.0);
        assert!(height(271, wood) < -5.0, "wood sinks in methane");
    }

    #[test]
    fn a_flask_fills_and_nitrogen_hardens_what_is_molten() {
        let hold = |g: &mut Game, id| {
            g.inventory.slots.iter_mut().for_each(|s| *s = Stack::default());
            g.inventory.slots[0] = Stack { id, count: 1, wear: 0 };
            g.inventory.selected = 0;
        };
        for (id, full) in [(271, FLASK_METHANE), (272, FLASK_NITROGEN), (276, FLASK_SULFUR)] {
            let (mut g, mut s) = bathed(id);
            hold(&mut g, FLASK);
            assert!(g.try_eat());
            assert_eq!(g.tick_brine(0.05, &mut s), 0);
            assert_eq!((held(&g, full), held(&g, FLASK)), (1, 0));
        }
        let (mut g, mut s) = bathed(270);
        hold(&mut g, FLASK);
        g.use_flask();
        g.tick_brine(0.05, &mut s);
        assert_eq!(held(&g, FLASK), 1, "water needs no such flask");
        for (id, stone) in [(LAVA, Voxel::BASALT.id), (MOLTEN_SULFUR, SULFUR)] {
            let (mut g, mut s) = bathed(id);
            hold(&mut g, FLASK_NITROGEN);
            assert!(g.try_eat());
            let n = g.tick_brine(0.05, &mut s);
            let (pos, x) = s.grid.cell(g.eye_position());
            assert!(n > 30 && s.chunks[&pos].get(x[0].into(), x[1].into(), x[2].into()).id == stone);
            assert_eq!((held(&g, FLASK), held(&g, FLASK_NITROGEN)), (1, 0));
        }
    }

    /// The kinds of sea that new universes really have, and the way to them.
    #[test]
    fn new_universes_have_strange_seas_and_the_way_leads_to_their_shore() {
        use crate::universe::galaxy::{Galaxy, GalaxyCell};
        let mut found = std::collections::BTreeMap::new();
        for seed in 0..400_u64 {
            let Some(system) = Galaxy::with_version(seed, crate::universe::formation::new_universe_version()).system_at(GalaxyCell::ORIGIN) else { continue };
            for p in system.planets {
                if let Some((id, _)) = crate::universe::planet::PlanetGenerator::new(p.seed).sea().filter(|_| p.landable()) {
                    found.entry(id).or_insert((0, p)).0 += 1;
                }
            }
        }
        for (id, (n, _)) in &found {
            println!("{} {n}", liquid::get(*id).unwrap().name);
        }
        assert!(found.keys().filter(|id| **id != 270).count() >= 2, "{:?}", found.keys());
        for (id, (_, planet)) in found {
            let mut g = Game::new(planet, 17);
            let said = g.visit_sea();
            assert!(said.contains(&liquid::get(id).unwrap().name.to_lowercase()), "{id} {said}");
            let (up, radius) = (g.astronaut.normalize(), g.planet.radius_m);
            let (e, n) = crate::universe::v10::frame(up);
            let near = (0..32).any(|k| {
                let t = f64::from(k) * 0.196;
                g.generator.liquid_over(to_core((up * radius + (e * t.cos() + n * t.sin()) * 25.0).normalize()), radius).is_some()
            });
            assert!(near, "{id}: no liquid at the shore");
        }
    }

    /// Every flask has somewhere to be filled in the universes made today.
    #[test]
    fn every_liquid_of_a_flask_exists_in_new_universes() {
        use crate::universe::galaxy::{Galaxy, GalaxyCell};
        let mut missing: std::collections::BTreeSet<u16> = [271, 272, 274, 276, 277].into();
        // Universes of v21 that hold them, found by a sweep of 0..2400: acid is
        // the rare one. A new worldgen version needs a new sweep.
        for seed in [0, 2, 213, 1822_u64] {
            let Some(system) = Galaxy::with_version(seed, crate::universe::formation::new_universe_version()).system_at(GalaxyCell::ORIGIN) else { continue };
            for p in system.planets.into_iter().filter(|p| p.landable()) {
                let mut g = Game::new(p, 17);
                if let Some(id) = g.generator.sea().map(|s| s.0).or_else(|| g.pool_nearby(20).map(|p| p.1)) {
                    if missing.remove(&id) && g.generator.sea().is_none() {
                        let said = g.visit_sea();
                        assert!(said.contains(&liquid::get(id).unwrap().name.to_lowercase()), "{id} {said}");
                    }
                }
            }
            if missing.is_empty() {
                return;
            }
        }
        panic!("nowhere to be found: {missing:?}");
    }
}

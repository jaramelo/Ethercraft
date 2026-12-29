//! Fishing with a rod, the compost bin and fertiliser.
use super::*;
use crate::{
    comfort::{FERTILIZER, FISH, ROD},
    core::seed::{mix64, unit_float},
    rendering::building_blocks::COMPOSTER,
    voxel::{block::Voxel, interaction::Cell},
};

const CAST_M: f64 = 16.0;
/// How long the fish holds the hook.
const BITE_S: f64 = 1.2;
const FULL: u8 = 7;
const SPLASH: &[crate::audio::mix::Clip] = &[
    crate::audio::mix::Clip::File("steps/water_splash_1.ogg"),
    crate::audio::mix::Clip::File("steps/water_splash_2.ogg"),
];

/// A line in the water.
#[derive(Clone, Debug)]
pub struct Line {
    pub at: DVec3,
    wait: f64,
    /// Seconds left to pull; 0 while nothing bites.
    pub bite: f64,
    /// Open, still-looking water (5 x 5 by 2 deep) may hide treasure.
    rich: bool,
    slow: f64,
    casts: u64,
}

impl Line {
    fn rest(&mut self) {
        let roll = mix64(self.at.x.to_bits() ^ self.at.y.to_bits().rotate_left(17) ^ self.casts);
        self.casts += 1;
        self.bite = 0.0;
        self.wait = (5.0 + unit_float(roll) * 25.0) * self.slow;
    }
}

/// Chance (percent) that a scrap adds a layer to the bin.
fn compost_chance(id: u16) -> Option<u64> {
    use crate::tools as t;
    if crate::universe::food_plants::seed_slot(id).is_some() || crate::orchard::sapling_slot(id).is_some() || matches!(id, 131 | 132 | crate::items::HARVEST_BASE) {
        return Some(30);
    }
    if matches!(id, t::FRUIT | t::MUSHROOM | t::ROAST) || (590..=595).contains(&crate::cuisine::base_produce(id)) || crate::orchard::fruit_of(id).is_some() {
        return Some(65);
    }
    if id == crate::cuisine::BREAD {
        return Some(85);
    }
    crate::cuisine::dish(id).map(|_| 100)
}

impl Game {
    fn holds(&self, id: u16) -> bool {
        let s = self.inventory.slots[self.inventory.selected];
        s.count > 0 && s.id == id
    }

    /// Right click with the rod: cast, pull, or bring the line back.
    pub fn use_rod(&mut self, stream: &ChunkStreamer) -> bool {
        if !self.holds(ROD) || self.mode != Mode::Foot {
            return false;
        }
        self.sounds.push(crate::audio::Sfx::Swing);
        if let Some(line) = self.line.take() {
            if line.bite > 0.0 {
                self.land(&line);
            }
            return true;
        }
        let at = |p: DVec3| stream.voxel_at(p, &self.generator, self.planet.radius_m);
        let (eye, look) = (self.eye_position(), self.forward_direction());
        let hit = (2..=(CAST_M / 0.25) as i32).map(|i| eye + look * (f64::from(i) * 0.25)).find(|p| at(*p) != Voxel::AIR);
        let Some(mut spot) = hit.filter(|p| at(*p).id == 270) else {
            self.vesper.announce("rod_dry", crate::vesper::Mood::Info, "Mire na água para lançar a linha.");
            return true;
        };
        let up = spot.normalize();
        while at(spot + up * 0.1).is_liquid() {
            spot += up * 0.1;
        }
        let (a, b) = crate::universe::v10::frame(up);
        let rich = (0..50).all(|i| at(spot + a * f64::from(i % 5 - 2) + b * f64::from(i / 5 % 5 - 2) - up * (0.3 + f64::from(i / 25))).id == 270);
        let roofed = (2..24).any(|h| at(spot + up * f64::from(h)).is_solid());
        let rain = self.environment.weather == crate::simulation::environment::Weather::Rain;
        let tide = if self.giant_moon() { 0.55 } else { 1.0 };
        let slow = if roofed { 2.0 } else if rain { 0.8 } else { 1.0 } * tide * if self.air.falling() { 0.65 } else { 1.0 };
        let mut line = Line { at: spot, wait: 0.0, bite: 0.0, rich, slow, casts: self.environment.time_s.to_bits() };
        line.rest();
        self.splash(spot, 0.5);
        self.line = Some(line);
        true
    }

    fn splash(&mut self, at: DVec3, volume: f32) {
        if let Some(sound) = self.sound_at(SPLASH, volume, at, 30.0) {
            self.sounds.push(sound);
        }
        for i in 0..3 {
            if self.feedback_bursts.len() < 30 {
                self.feedback_bursts.push((at + at.normalize() * (0.1 + 0.15 * f64::from(i)), [0.62, 0.80, 0.92]));
            }
        }
    }

    pub(super) fn tick_line(&mut self, dt: f64, stream: &ChunkStreamer) {
        let Some(mut line) = self.line.take() else { return };
        let wet = stream.voxel_at(line.at - line.at.normalize() * 0.2, &self.generator, self.planet.radius_m).is_liquid();
        if !wet || !self.holds(ROD) || self.mode != Mode::Foot || line.at.distance(self.astronaut) > CAST_M + 6.0 {
            return;
        }
        if line.bite > 0.0 {
            line.bite -= dt;
            if line.bite <= 0.0 {
                line.rest();
            }
        } else {
            line.wait -= dt;
            if line.wait <= 0.0 {
                line.bite = BITE_S;
                self.splash(line.at, 0.9);
            }
        }
        self.line = Some(line);
    }

    fn land(&mut self, line: &Line) {
        use crate::{items::HARVEST_BASE, tools};
        let roll = mix64(line.casts ^ line.at.z.to_bits());
        let pick = |n: u64| (roll >> 20) % n;
        let alive = crate::universe::ecology::biosphere(self.planet.seed)
            && crate::universe::ecology_v10::fish_water(self.planet.seed, self.planet.atmosphere().surface_temperature_k, line.at, self.planet.radius_m);
        let (id, what) = match roll % 100 {
            0..=4 if line.rich => {
                let id = match pick(4) {
                    0 => crate::codices::relic_for_hash(roll >> 8),
                    1 => crate::codices::book_for_hash(roll >> 8),
                    2 => tools::CRYSTAL,
                    _ => tools::GOLD_INGOT,
                };
                (id, crate::items::definition(id).map_or_else(String::new, |d| d.name))
            }
            r if alive && r < 90 => {
                let biome = self.generator.biome_at(to_core(line.at));
                (FISH, crate::universe::species::aquatic(self.planet.seed, biome, pick(u64::from(crate::universe::wildlife::sea_niches(self.planet.seed))) as u8).name)
            }
            _ => {
                let id = [HARVEST_BASE, HARVEST_BASE + 4, crate::voxel::block::PLANKS, tools::COAL_LUMP][pick(4) as usize];
                (id, crate::items::definition(id).map_or_else(String::new, |d| d.name))
            }
        };
        let count = if id == FISH && self.giant_moon() { 2 } else { 1 };
        self.drops.spawn(id, count, self.feet() + self.astronaut.normalize() * 0.6, DVec3::ZERO);
        self.splash(line.at, 0.7);
        self.sounds.push(crate::audio::Sfx::Pickup);
        self.progress.xp += 3;
        self.chat.print(format!("Pescou: {what}"));
    }

    /// Right click on the bin: scraps go in; a full bin gives fertiliser.
    /// `None` when the click was for something else.
    pub fn use_composter(&mut self, cell: Cell, voxel: Voxel, chunks: &mut ChunkStreamer) -> Option<bool> {
        if voxel.id != COMPOSTER {
            return None;
        }
        let fill = if voxel.state_data >= FULL {
            self.drop_block(FERTILIZER, cell.center(chunks.grid));
            self.sounds.push(crate::audio::Sfx::Pickup);
            0
        } else {
            let held = self.inventory.slots[self.inventory.selected];
            let Some(chance) = compost_chance(held.id).filter(|_| held.count > 0) else {
                self.vesper.announce("compost", crate::vesper::Mood::Info, format!("Composteira: {} de {FULL} camadas. Sementes, folhas, frutas e pão viram adubo.", voxel.state_data));
                return Some(false);
            };
            self.inventory.consume_selected();
            self.sounds.push(crate::audio::Sfx::Plant);
            let roll = mix64(self.environment.time_s.to_bits() ^ u64::from(held.count));
            voxel.state_data + u8::from(roll % 100 < chance)
        };
        Some(fill != voxel.state_data && matches!(chunks.edit(cell.chunk, cell.xyz, Voxel { state_data: fill, ..voxel }), Ok(true)))
    }

    /// Fertiliser on a young crop: one stage at once.
    pub fn fertilize(&mut self, cell: Cell, voxel: Voxel, chunks: &mut ChunkStreamer) -> bool {
        use crate::voxel::block::{CROP, SAPLING_ORIENTATION};
        if voxel.id != CROP || !self.holds(FERTILIZER) || voxel.state_data >= 3 && voxel.orientation != SAPLING_ORIENTATION {
            return false;
        }
        let key = self.station_key(cell);
        if voxel.orientation == SAPLING_ORIENTATION {
            // Trees grow by age alone (at most three minutes).
            *self.crops.entry(key).or_insert(0.0) += 90.0;
        } else {
            let stage = voxel.state_data + 1;
            if !matches!(chunks.edit(cell.chunk, cell.xyz, Voxel { state_data: stage, ..voxel }), Ok(true)) {
                return false;
            }
            let species = crate::universe::food_plants::species(self.planet.seed, voxel.orientation.saturating_sub(1));
            self.crops.insert(key, species.stage_seconds * f64::from(stage));
        }
        self.inventory.consume_selected();
        self.sounds.push(crate::audio::Sfx::CropGrown);
        true
    }
}

/// Is there block light at `p`? Ambient hostiles never rise in it.
/// shortcut: walls do not stop this light, use the chunk's light field if a
/// lamp behind a wall should not protect.
pub(super) fn lit(stream: &ChunkStreamer, generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    lamp_over(stream, generator, radius, p).is_some()
}

/// A block whose light reaches `p`.
pub(super) fn lamp_over(stream: &ChunkStreamer, generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<DVec3> {
    let up = p.normalize();
    let (a, b) = crate::universe::v10::frame(up);
    (-13_i32..=13).find_map(|x| {
        (-13_i32..=13).find_map(|y| {
            let flat = x.abs() + y.abs();
            (-6_i32..=6).filter(|z| flat + z.abs() <= 13).find_map(|z| {
                let at = p + a * f64::from(x) + b * f64::from(y) + up * (f64::from(z) + 0.5);
                (i32::from(stream.voxel_at(at, generator, radius).emission()) > flat + z.abs()).then_some(at)
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Stack, voxel::chunk::{ChunkData, ChunkPos}};

    /// A pond of water under open air, in one chunk far from any other.
    fn pond() -> (Game, ChunkStreamer, ChunkPos) {
        let planet = Planet::generate(72, 0);
        let mut g = Game::new(planet, 17);
        let mut stream = ChunkStreamer::new(72, g.planet.seed, g.planet.radius_m, None);
        let up = g.astronaut.normalize();
        let pos = stream.grid.chunk(up * (g.planet.radius_m + 6_000.0));
        let mut chunk = ChunkData::empty();
        for i in 0..32 * 32 * 8 {
            chunk.set(i % 32, i / 32 % 32, i / 1024, Voxel { id: if i / 1024 < 2 { 26 } else { 270 }, orientation: 0, state_data: 0 });
        }
        stream.seed([(pos, chunk)]);
        g.astronaut = stream.grid.chunk_point(pos, 16.0, 16.0, 11.0);
        g.mode = Mode::Foot;
        g.pitch = -1.0;
        g.inventory.slots[0] = Stack { id: ROD, count: 1, wear: 0 };
        g.inventory.selected = 0;
        (g, stream, pos)
    }

    #[test]
    fn a_cast_waits_bites_and_lands_something_only_in_time() {
        let (mut g, stream, _) = pond();
        assert!(g.use_rod(&stream));
        assert!(g.line.as_ref().is_some_and(|l| l.rich), "{:?}", g.line);
        let mut waited = 0.0;
        while g.line.as_ref().unwrap().bite <= 0.0 {
            g.tick_line(0.05, &stream);
            waited += 0.05;
        }
        assert!((4.9..31.0).contains(&waited), "{waited}");
        assert!(g.use_rod(&stream) && g.line.is_none() && g.drops.items.len() == 1);
        // Pulling early brings back an empty hook; so does putting it away.
        g.use_rod(&stream);
        g.use_rod(&stream);
        assert!(g.line.is_none() && g.drops.items.len() == 1);
        g.use_rod(&stream);
        g.inventory.selected = 1;
        g.tick_line(0.05, &stream);
        assert!(g.line.is_none());
    }

    #[test]
    fn scraps_fill_the_bin_and_fertiliser_ages_a_crop() {
        let (mut g, mut stream, pos) = pond();
        let set = |s: &mut ChunkStreamer, v| assert!(s.edit(pos, [3, 3, 12], v).unwrap());
        let cell = Cell { chunk: pos, xyz: [3, 3, 12] };
        let read = |s: &ChunkStreamer| s.chunks[&pos].get(3, 3, 12);
        set(&mut stream, Voxel { id: COMPOSTER, orientation: 0, state_data: 0 });
        g.inventory.slots[0] = Stack { id: crate::cuisine::BREAD, count: 60, wear: 0 };
        for _ in 0..40 {
            g.environment.time_s += 1.0;
            let v = read(&stream);
            if v.state_data == FULL {
                break;
            }
            g.use_composter(cell, v, &mut stream).unwrap();
        }
        assert_eq!(read(&stream).state_data, FULL);
        assert_eq!(g.use_composter(cell, read(&stream), &mut stream), Some(true));
        assert!(read(&stream).state_data == 0 && g.drops.items.iter().any(|d| d.id == FERTILIZER));
        set(&mut stream, Voxel { id: crate::voxel::block::CROP, orientation: 1, state_data: 0 });
        g.inventory.slots[0] = Stack { id: FERTILIZER, count: 1, wear: 0 };
        assert!(g.fertilize(cell, read(&stream), &mut stream));
        assert!(read(&stream).state_data == 1 && g.inventory.slots[0].count == 0);
    }

    #[test]
    fn a_lamp_lights_its_surroundings_and_no_farther() {
        let (g, mut stream, pos) = pond();
        stream.edit(pos, [16, 16, 12], Voxel { id: crate::voxel::block::LAMP_ID, orientation: 0, state_data: 0 }).unwrap();
        let at = |x: f64| stream.grid.chunk_point(pos, x, 16.5, 12.0);
        let lit = |p| lit(&stream, &g.generator, g.planet.radius_m, p);
        assert!(lit(at(18.5)) && lit(at(24.5)) && !lit(at(31.4)) && !lit(at(1.5)));
    }
}

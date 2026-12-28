//! Helper drone Mk I to IV. Each Mark keeps the previous functions: I picks up
//! drops, II lights the way, III carries more, IV reads ore and threats.
use super::{Game, Mode};
use crate::voxel::streamer::ChunkStreamer;
use glam::DVec3;

pub const CARGO_KG: f64 = 20.0;
const COLLECT_M: f64 = 8.0;
const LEASH_M: f64 = 12.0;
const ANALYSIS_M: f64 = 16.0;
const THREAT_M: f64 = 40.0;
/// A full charge lasts 15 minutes outside.
const DRAIN_PER_S: f64 = 100.0 / 900.0;
const CHARGE_PER_S: f64 = 5.0;

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Drone {
    /// 0 = none yet, 1..=4 = Mk I..IV.
    pub mark: u8,
    pub out: bool,
    pub battery: f64,
    #[serde(skip)]
    pub position: DVec3,
    #[serde(skip)]
    timer: f64,
    #[serde(skip)]
    analysis: String,
}

impl Drone {
    /// Values from a save file, brought back into range.
    pub fn sanitized(mut self) -> Self {
        self.mark = self.mark.min(4);
        self.battery = if self.battery.is_finite() { self.battery.clamp(0.0, 100.0) } else { 0.0 };
        self.out &= self.mark > 0;
        self
    }

    pub fn cargo_kg(&self) -> f64 {
        if self.mark >= 3 { CARGO_KG } else { 0.0 }
    }

    /// Strength of the drone's lamp for the terrain shader.
    pub fn light(&self) -> f32 {
        f32::from(self.out && self.mark >= 2)
    }

    pub fn charge(&mut self, dt: f64) {
        if self.mark > 0 {
            self.battery = (self.battery + CHARGE_PER_S * dt).min(100.0);
        }
    }
}

impl Game {
    /// Right click with a drone core: activates it or upgrades the drone.
    pub(super) fn install_drone(&mut self, id: u16) -> bool {
        let mark = (id - crate::tools::DRONE_FIRST) as u8 + 1;
        if mark <= self.drone.mark {
            self.chat.print("Você já tem um drone igual ou melhor.");
            return true;
        }
        if !self.inventory.consume_selected() {
            return false;
        }
        let before = self.drone.cargo_kg();
        self.drone.mark = mark;
        self.drone.out = true;
        self.drone.battery = 100.0;
        self.drone.position = DVec3::ZERO;
        self.inventory.capacity_kg += self.drone.cargo_kg() - before;
        self.sounds.push(crate::audio::Sfx::Confirm);
        self.chat.print(format!("Drone Mk {mark} ativo. X recolhe e solta."));
        true
    }

    pub fn toggle_drone(&mut self) {
        if self.drone.mark == 0 {
            return;
        }
        if !self.drone.out && self.drone.battery < 1.0 {
            self.chat.print("Drone sem bateria: recarregue na nave-mãe.");
            return;
        }
        self.drone.out = !self.drone.out;
        self.survey.flying = false;
        self.drone.position = DVec3::ZERO;
        self.sounds.push(crate::audio::Sfx::Click);
    }

    pub fn tick_drone(&mut self, dt: f64, chunks: &ChunkStreamer) {
        if !self.drone.out {
            return;
        }
        if !self.inventory.creative {
            self.drone.battery = (self.drone.battery - DRAIN_PER_S * if self.survey.flying { super::fieldwork::EFFORT } else { 1.0 } * dt).max(0.0);
            if self.drone.battery <= 0.0 {
                self.drone.out = false;
                self.survey.flying = false;
                self.chat.print("Drone recolhido: bateria esgotada. Recarregue na nave-mãe.");
                return;
            }
        }
        if self.fly_survey(dt, chunks) {
            // It maps or it serves: no fetching and no reading of ore.
            self.drone.analysis.clear();
            return;
        }
        let up = self.astronaut.normalize_or_zero();
        let look = self.forward_direction();
        let front = (look - up * look.dot(up)).normalize_or_zero();
        // The render frame is mirrored: this side is the left of the screen,
        // opposite to Vesper.
        let post = self.astronaut + up * 0.9 + front * 2.4 + front.cross(up) * 1.5;
        self.drone.position = if self.drone.position.distance(post) > LEASH_M {
            post
        } else {
            self.drone.position.lerp(post, 1.0 - (-3.0 * dt).exp())
        };
        self.drone.timer -= dt;
        if self.drone.timer > 0.0 {
            return;
        }
        self.drone.timer = 0.5;
        let room = self.inventory.capacity_kg - self.inventory.weight_kg();
        let (player, seen) = (self.astronaut, 3.0..COLLECT_M);
        // Handing the drop to the suit magnet keeps every pickup rule it has.
        if let Some(drop) = self.drops.items.iter_mut().find(|d| {
            d.age > 0.5
                && d.owner_drop <= 0.0
                && seen.contains(&d.position.distance(player))
                && crate::inventory::block_weight(d.id) <= room
        }) {
            drop.position = player + up * 0.3;
            drop.settled = false;
        }
        self.drone.analysis = if self.drone.mark >= 4 { self.analyse(chunks) } else { String::new() };
    }

    fn analyse(&self, chunks: &ChunkStreamer) -> String {
        let (eye, forward) = (self.eye_position(), self.forward_direction());
        let ore = (1..=(ANALYSIS_M * 2.0) as i32).find_map(|i| {
            let along = f64::from(i) * 0.5;
            let voxel = chunks.voxel_at(eye + forward * along, &self.generator, self.planet.radius_m);
            voxel.is_ore().then_some((voxel.id, along))
        });
        let threat = self
            .enemies
            .items
            .iter()
            .map(|e| (e.position.distance(self.astronaut), e.kind))
            .filter(|(d, _)| *d < THREAT_M)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let mut text = ore.map_or_else(
            || " · mira: sem minério".to_string(),
            |(id, d)| format!(" · mira: {} a {d:.0} m", crate::items::definition(id).map_or(String::new(), |i| i.name)),
        );
        if let Some((d, kind)) = threat {
            text.push_str(&format!(" · perigo: {} a {d:.0} m", crate::simulation::enemies::spec(kind).name));
        }
        text
    }

    pub fn drone_hint(&self) -> Option<String> {
        let d = &self.drone;
        (d.out && self.mode == Mode::Foot).then(|| format!("Drone Mk {} · {:.0}%{}", d.mark, d.battery, d.analysis))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inventory::Stack, simulation::enemies::EnemyKind, voxel::{block::Voxel, chunk::ChunkData}};

    fn with_drone(mark: u16) -> (Game, ChunkStreamer) {
        let mut game = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        let mut chunks = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = chunks.grid.cell(DVec3::X * 1000.5);
        chunks.seed([(pos, ChunkData::empty())]);
        game.mode = Mode::Foot;
        game.astronaut = chunks.grid.chunk_point(pos, 16.5, 16.5, 16.5);
        game.inventory.slots.fill(Stack::default());
        game.inventory.slots[game.inventory.selected] = Stack { id: crate::tools::DRONE_FIRST + mark - 1, count: 1, wear: 0 };
        assert!(game.try_eat());
        (game, chunks)
    }

    #[test]
    fn it_fetches_ground_drops_in_range_only_while_there_is_room() {
        let (mut game, chunks) = with_drone(1);
        let side = game.astronaut.normalize().any_orthonormal_vector();
        for far in [6.0, 20.0] {
            game.drops.spawn(1, 1, game.astronaut + side * far, DVec3::ZERO);
        }
        game.drops.items.iter_mut().for_each(|d| d.age = 1.0);
        let capacity = std::mem::replace(&mut game.inventory.capacity_kg, 0.0);
        game.tick_drone(0.1, &chunks);
        assert!(game.drops.items[0].position.distance(game.astronaut) > 5.0, "no room, no fetching");
        game.inventory.capacity_kg = capacity;
        game.tick_drone(0.6, &chunks);
        assert!(game.drops.items[0].position.distance(game.astronaut) < 1.0);
        assert!(game.drops.items[1].position.distance(game.astronaut) > 19.0);
    }

    #[test]
    fn upgrades_add_light_and_cargo_once_and_recall_keeps_the_state() {
        let (mut game, chunks) = with_drone(3);
        assert_eq!(game.inventory.capacity_kg, crate::inventory::Inventory::default().capacity_kg + CARGO_KG);
        assert_eq!(game.drone.light(), 1.0);
        game.tick_drone(90.0, &chunks);
        let battery = game.drone.battery;
        assert!((battery - 90.0).abs() < 1e-6);
        game.toggle_drone();
        assert_eq!(game.drone.light(), 0.0);
        game.tick_drone(90.0, &chunks);
        game.toggle_drone();
        assert_eq!((game.drone.mark, game.drone.battery, game.drone.out), (3, battery, true));
        let saved: Drone = ron::from_str(&ron::to_string(&game.drone).unwrap()).unwrap();
        assert_eq!((saved.mark, saved.battery, saved.out), (3, battery, true));
        assert_eq!(Drone { mark: 99, battery: f64::NAN, ..saved }.sanitized().mark, 4);
    }

    #[test]
    fn mark_four_reads_ore_through_rock_and_the_closest_threat() {
        let (mut game, mut chunks) = with_drone(4);
        let (pos, xyz) = chunks.grid.cell(game.eye_position() + game.forward_direction() * 6.0);
        if !chunks.chunks.contains_key(&pos) {
            chunks.seed([(pos, ChunkData::empty())]);
        }
        chunks.edit(pos, xyz, Voxel { id: 20, orientation: 0, state_data: 0 }).unwrap();
        game.enemies.spawn(EnemyKind::Wolf, game.astronaut + DVec3::Y * 10.0);
        game.tick_drone(0.1, &chunks);
        let hint = game.drone_hint().unwrap();
        assert!(hint.contains("ferro") && hint.contains("Lobo"), "{hint}");
    }
}

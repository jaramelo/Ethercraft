//! Ore detector: a hand-held tool. Right-click sweeps the loaded ground in a
//! sphere around the player for the chosen ore and points the HUD at the
//! nearest vein; crouch + right-click picks the next ore.
use super::Game;
use crate::voxel::{chunk::CHUNK_SIZE, streamer::ChunkStreamer};
use glam::DVec3;

/// Ores that the sweep knows by name. A pinned goal adds the rock it needs.
pub const TARGETS: [(u16, &str); 11] = [
    (20, "Ferro"),
    (crate::voxel::block::COPPER_ORE, "Cobre"),
    (crate::voxel::block::TIN_ORE, "Estanho"),
    (crate::voxel::block::COAL_ORE, "Carvão"),
    (crate::voxel::block::GOLD_ORE, "Ouro"),
    (crate::voxel::block::CRYSTAL_ORE, "Cristal"),
    (292, "Enxofre"),
    (296, "Fluorita"),
    (297, "Bismuto"),
    (298, "Urânio"),
    (299, "Nódulos"),
];
const COOLDOWN_S: f64 = 5.0;
const BATTERY_COST: f64 = 2.0;
/// How long the arrow keeps pointing after a sweep.
const PING_S: f64 = 45.0;
/// Up to here a sweep tells the very block; past it, only the region.
pub const SHARP_M: f64 = 16.0;
/// Metres of doubt for each metre past that.
const BLUR: f64 = 0.3;

#[derive(Clone, Debug, Default)]
pub struct OreDetector {
    pub target: usize,
    /// Rock that the pinned goal is waiting for, if the ground gives it.
    pub goal_rock: Option<u16>,
    cooldown: f64,
    pending: bool,
    /// Nearest vein found: (cell centre, ore id, seconds since the sweep).
    pub ping: Option<(DVec3, u16, f64)>,
    /// Metres that the echo may be off by; 0 when it is the block itself.
    pub doubt: f64,
    /// Last sweep found nothing (shown until the next sweep).
    pub empty: bool,
    /// Host rock of the vein (Mark VI pick only).
    pub layer: Option<u16>,
}

impl OreDetector {
    /// Block looked for and its name.
    pub fn aim(&self) -> (u16, String) {
        match (TARGETS.get(self.target), self.goal_rock) {
            (Some((id, name)), _) => (*id, (*name).to_owned()),
            (None, Some(id)) => (id, format!("Meta: {}", crate::items::definition(id).map_or_else(String::new, |d| d.name))),
            (None, None) => (TARGETS[0].0, TARGETS[0].1.to_owned()),
        }
    }

    /// The pinned goal changed what it needs from the ground.
    pub fn follow_goal(&mut self, rock: Option<u16>, pinned_now: bool) {
        self.goal_rock = rock;
        if rock.is_none() && self.target >= TARGETS.len() {
            self.target = 0;
        } else if pinned_now && rock.is_some() {
            self.target = TARGETS.iter().position(|t| Some(t.0) == rock).unwrap_or(TARGETS.len());
        }
    }
}

impl Game {
    /// Sweep radius grows with the surveyed biomes, like the suit scanner.
    pub fn ore_detector_radius(&self) -> f64 {
        (48.0 + f64::from(self.progress.scanner_depth() - 64) * 0.75) * self.detector_keeps()
    }

    /// Right-click with the detector in hand.
    pub fn use_ore_detector(&mut self) -> bool {
        if self.crouched {
            let d = &mut self.ore_detector;
            // The goal's rock, when there is one, comes after the named ores.
            d.target = (d.target + 1) % (TARGETS.len() + usize::from(d.goal_rock.is_some()));
            d.ping = None;
            d.empty = false;
            self.sounds.push(crate::audio::Sfx::Click);
            return true;
        }
        if self.ore_detector.cooldown > 0.0 {
            return false;
        }
        if !self.inventory.creative {
            if self.environment.battery < BATTERY_COST {
                self.vesper.announce("detector_battery", crate::vesper::Mood::Warn, "O detector precisa de bateria do traje, e ela acabou.");
                return false;
            }
            self.environment.battery -= BATTERY_COST;
        }
        self.ore_detector.cooldown = COOLDOWN_S;
        self.ore_detector.pending = true;
        self.sounds.push(crate::audio::Sfx::Confirm);
        true
    }

    /// Runs a requested sweep (needs the loaded chunks) and ages the ping.
    pub fn tick_ore_detector(&mut self, dt: f64, chunks: &ChunkStreamer) {
        let d = &mut self.ore_detector;
        d.cooldown = (d.cooldown - dt).max(0.0);
        if let Some(ping) = &mut d.ping {
            ping.2 += dt;
            if ping.2 > PING_S {
                d.ping = None;
            }
        }
        if !std::mem::take(&mut d.pending) {
            return;
        }
        let ore = d.aim().0;
        let found = nearest_ore(chunks, self.astronaut, self.ore_detector_radius(), |v| v.id == ore);
        let me = self.astronaut;
        let d = &mut self.ore_detector;
        d.layer = None;
        d.empty = found.is_none();
        d.doubt = found.map_or(0.0, |(at, _)| (at.distance(me) - SHARP_M).max(0.0) * BLUR);
        d.ping = found.map(|(at, _)| (at + blur(at) * d.doubt, ore, 0.0));
    }

    /// HUD line: arrow toward the vein relative to where the player looks,
    /// distance and depth. None when there is nothing to show.
    pub fn ore_detector_hint(&self) -> Option<String> {
        let holding = self.inventory.slots[self.inventory.selected].id == crate::tools::ORE_DETECTOR;
        let name = self.ore_detector.aim().1;
        let Some((at, ore, _)) = self.ore_detector.ping else {
            return holding.then(|| {
                if self.ore_detector.empty {
                    format!("Detector · {name}: nada em {:.0} m", self.ore_detector_radius())
                } else {
                    format!("Detector · {name} · botão direito varre, agachado troca o minério")
                }
            });
        };
        let name = TARGETS.iter().find(|t| t.0 == ore).map_or_else(
            || crate::items::definition(ore).map_or(String::new(), |d| d.name),
            |t| t.1.to_string(),
        );
        let layer = self.ore_detector.layer.and_then(crate::items::definition).map_or(String::new(), |d| format!(" · camada: {}", d.name));
        let doubt = self.ore_detector.doubt;
        // A far echo gives the region; a sweep from closer gives the block.
        let sure = if doubt < 1.0 { String::new() } else { format!(" (±{doubt:.0} m) · varra de novo mais perto") };
        Some(self.bearing_line(&name, at) + &sure + &layer)
    }

    /// "↗ a 12 m, 5 m abaixo".
    pub(crate) fn bearing_text(&self, at: DVec3) -> String {
        let line = self.bearing_line("", at);
        line.replacen("  ", " ", 1)
    }

    /// Arrow toward `at` relative to where the player looks, distance, depth.
    fn bearing_line(&self, name: &str, at: DVec3) -> String {
        // From the pilot's seat while flying, not from where the body was left.
        let eye = self.body();
        let up = eye.normalize_or_zero();
        let to = at - eye;
        let depth = -to.dot(up);
        let flat = to + up * depth;
        let forward = {
            let f = self.forward_direction();
            (f - up * f.dot(up)).normalize_or_zero()
        };
        let right = crate::core::compass::right_of(forward, up);
        let angle = flat.dot(right).atan2(flat.dot(forward));
        const ARROWS: [&str; 8] = ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"];
        let sector = ((angle / std::f64::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize;
        let arrow = if flat.length() < 1.5 { "•" } else { ARROWS[sector] };
        let vertical = if depth > 1.0 {
            format!(", {depth:.0} m abaixo")
        } else if depth < -1.0 {
            format!(", {:.0} m acima", -depth)
        } else {
            String::new()
        };
        format!("{arrow} {name} a {:.0} m{vertical}", to.length())
    }
}

/// Which way the echo of a far vein is off: the same for the same block.
fn blur(at: DVec3) -> DVec3 {
    use crate::core::seed::{mix64, unit_float};
    let h = mix64(at.x.floor().to_bits() ^ at.y.floor().to_bits().rotate_left(21) ^ at.z.floor().to_bits().rotate_left(42));
    let part = |k: u64| unit_float(mix64(h ^ k)) * 2.0 - 1.0;
    DVec3::new(part(1), part(2), part(3)).normalize_or_zero()
}

/// Closest loaded voxel accepted by `wanted` within `radius` of `from`, and its id.
pub(super) fn nearest_ore(chunks: &ChunkStreamer, from: DVec3, radius: f64, wanted: impl Fn(crate::voxel::block::Voxel) -> bool) -> Option<(DVec3, u16)> {
    let grid = chunks.grid;
    let reach = radius + CHUNK_SIZE as f64 * 0.9;
    let mut best: Option<(f64, DVec3, u16)> = None;
    for (&pos, chunk) in &chunks.chunks {
        if grid.chunk_center(pos).distance(from) > reach {
            continue;
        }
        for z in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let voxel = chunk.get(x, y, z);
                    if !wanted(voxel) {
                        continue;
                    }
                    let at = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    let d = at.distance(from);
                    if d <= radius && best.is_none_or(|(b, _, _)| d < b) {
                        best = Some((d, at, voxel.id));
                    }
                }
            }
        }
    }
    best.map(|(_, at, id)| (at, id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{block::Voxel, chunk::ChunkData};

    #[test]
    fn a_far_echo_is_a_region_and_a_close_one_the_block() {
        let mut game = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = stream.grid.cell(DVec3::X * 1000.5);
        let mut chunk = ChunkData::empty();
        chunk.set(30, 5, 5, Voxel { id: 20, orientation: 0, state_data: 0 });
        stream.seed([(pos, chunk)]);
        let vein = stream.grid.chunk_point(pos, 30.5, 5.5, 5.5);
        let sweep = |game: &mut Game, stream: &ChunkStreamer, x: f64| {
            game.astronaut = stream.grid.chunk_point(pos, x, 5.5, 5.5);
            game.environment.battery = 100.0;
            game.ore_detector.cooldown = 0.0;
            assert!(game.use_ore_detector());
            game.tick_ore_detector(0.1, stream);
            game.ore_detector.ping.expect("vein found").0.distance(vein)
        };
        let far = sweep(&mut game, &stream, -10.0);
        assert!(far > 3.0 && far < 12.0, "{far}");
        assert!(game.ore_detector_hint().unwrap().contains('±'));
        assert_eq!(sweep(&mut game, &stream, -10.0), far, "standing still teaches nothing new");
        assert!(sweep(&mut game, &stream, 5.0) < far && sweep(&mut game, &stream, 16.5) < 0.01);
        assert!(!game.ore_detector_hint().unwrap().contains('±'));
    }

    #[test]
    fn sweep_points_at_the_nearest_vein_and_crouch_cycles_the_ore() {
        let mut game = Game::new(crate::universe::planet::Planet::generate(12, 0), 5);
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = stream.grid.cell(DVec3::X * 1000.5);
        let mut chunk = ChunkData::empty();
        let iron = Voxel { id: 20, orientation: 0, state_data: 0 };
        chunk.set(20, 5, 5, iron);
        chunk.set(30, 5, 5, iron);
        stream.seed([(pos, chunk)]);
        game.astronaut = stream.grid.chunk_point(pos, 5.5, 5.5, 5.5);
        game.inventory.slots[game.inventory.selected] = crate::inventory::Stack { id: crate::tools::ORE_DETECTOR, count: 1, wear: 0 };
        game.environment.battery = 100.0;
        assert!(game.try_eat());
        assert!(!game.try_eat(), "cooldown");
        game.tick_ore_detector(0.1, &stream);
        let (at, ore, _) = game.ore_detector.ping.expect("vein found");
        assert_eq!(ore, 20);
        assert!((at.distance(game.astronaut) - 15.0).abs() < 1.0);
        assert!(game.ore_detector_hint().unwrap().contains("Ferro"));
        game.crouched = true;
        assert!(game.use_ore_detector());
        assert_eq!(TARGETS[game.ore_detector.target].1, "Cobre");
        assert!(game.ore_detector.ping.is_none());
    }
}

//! The world's share of a frame: everything that changes without a window.
//! No rendering type enters here, so a session can run headless.
use super::*;

impl Game {
    /// A panel is open: the single-player world waits.
    pub fn paused_by_panel(&self) -> bool {
        self.inventory_open || self.journal_open || self.open_book.is_some() || self.core_open || self.demiurge.open || self.space.shop || self.navigation.panel_open()
    }

    /// Runs `steps` fixed steps. Returns the astronaut and ship before the
    /// last one, for the renderer to interpolate from.
    pub fn advance(&mut self, steps: u32, chunks: &mut ChunkStreamer) -> Option<(DVec3, DVec3)> {
        let mut before = None;
        for _ in 0..steps {
            before = Some((self.astronaut, self.ship));
            self.step_grounded(crate::core::clock::STEP_S, Some(chunks));
            self.tick_bot(crate::core::clock::STEP_S, chunks);
        }
        before
    }

    /// Crops, machines, falling blocks and villages. True when blocks changed.
    pub fn tick_world(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> bool {
        if self.demiurge.walk && self.mode == Mode::Ship && self.transfer.is_none() && self.altitude() < 5.0 && self.ship_velocity.length() < 3.0 {
            self.demiurge.walk = !self.step_out();
        }
        let mut changed = self.tick_crops(dt, chunks);
        changed += self.tick_producers(dt, chunks);
        changed += self.tick_bases(dt, chunks);
        changed += self.tick_ecology(dt, chunks);
        changed += self.tick_rebuilding(dt, chunks);
        changed += self.tick_nest(dt, chunks);
        changed += self.tick_organ(dt, chunks);
        changed += self.tick_garden(dt, chunks);
        changed += self.tick_hill(dt, chunks);
        changed += self.tick_petrify(dt, chunks);
        changed += self.tick_lodestone(dt, chunks);
        changed += self.tick_strangler(dt, chunks);
        changed += self.tick_brine(dt, chunks);
        changed += self.tick_hulk(dt, chunks);
        self.tick_echo(dt, chunks);
        self.tick_sensors(dt, chunks);
        self.tick_scout(dt, chunks);
        self.tick_radio(dt);
        self.tick_feral(dt);
        self.tick_groves(dt);
        self.tick_plague(dt);
        self.tick_core_drill(dt, chunks);
        self.tick_lab(dt, chunks);
        self.tick_livestorm(dt);
        self.tick_atlas(dt);
        self.tick_compass(dt);
        self.tick_airtide(dt);
        changed += self.tick_wild(dt, chunks);
        self.tick_colossi(dt, chunks);
        changed += self.tick_heavens(dt, chunks);
        self.tick_volcano(dt);
        self.tick_reserves(dt, chunks);
        changed += self.tick_restoration(dt, chunks);
        if self.party.leads() {
            changed += self.tick_eruption(dt, chunks);
            changed += self.tick_exo_ground(dt, chunks);
        } else {
            // Whoever leads here makes the same marks.
            self.exo.edits.clear();
        }
        if self.mode == Mode::Foot {
            self.tick_ore_detector(dt, chunks);
            self.tick_marks(dt);
            self.tick_survey(dt, chunks);
            self.tick_drone(dt, chunks);
            self.tick_horizon(dt);
            changed += self.light_village(chunks);
            self.block_ticks.loose_falls = self.gravity_ratio() >= planet_rules::LOOSE_HOLDS_G;
            self.block_ticks.follows = !self.party.leads();
            self.tick_currents(dt, chunks);
            self.tick_regrowth();
            self.water.gravity_g = self.gravity_ratio();
            // Before the block ticks, which consume the list of edits.
            for cell in &chunks.updates {
                self.water.wake(chunks, *cell);
            }
            changed += self.water.tick(dt, chunks);
            changed += self.block_ticks.tick(dt, chunks, self.astronaut);
        }
        changed > 0
    }
}

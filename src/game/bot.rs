//! In-game bot: the QA agent drives the astronaut under the game's own
//! survival rules. Toggle with the `/bot` chat command. Runtime only, never
//! saved.

use crate::{agent::Agent, voxel::streamer::ChunkStreamer};

use super::Game;

/// A bot-driven trip: board the SSTO, dock with the mothership, optionally
/// ask for another planet. The flight itself is the game's own transfer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Voyage {
    /// Walk to the SSTO (recalling it if parked in orbit) and board.
    Board { target: Option<usize> },
    /// Wait out the ascent and docking transfer.
    Ascend { target: Option<usize> },
    /// Aboard: request the window to load `target`.
    Travel { target: usize },
}

impl Voyage {
    pub const fn label(self) -> &'static str {
        match self {
            Voyage::Board { .. } => "indo para a SSTO",
            Voyage::Ascend { .. } => "subindo e acoplando",
            Voyage::Travel { .. } => "pedindo viagem",
        }
    }
}

pub struct Bot {
    pub agent: Agent,
    /// Seconds the bot has been driving; its timers use this clock.
    pub clock: f64,
    pub voyage: Option<Voyage>,
    /// Clock at the last stage change, for the timeout.
    voyage_since: f64,
}

impl Bot {
    fn new(seed: u64) -> Self {
        Self {
            agent: Agent::new("Vesper-bot", seed),
            clock: 0.0,
            voyage: None,
            voyage_since: 0.0,
        }
    }
}

impl Game {
    /// Turn the bot on or off; returns the message shown in chat.
    pub fn set_bot(&mut self, on: bool) -> String {
        if on {
            if self.bot.is_none() {
                self.bot = Some(Bot::new(self.planet.seed));
            }
            "Bot ligado. Ele joga no seu lugar; /bot off desliga.".into()
        } else {
            match self.bot.take() {
                Some(bot) => format!(
                    "Bot desligado. Quebrou {}, colocou {}, fabricou {}.",
                    bot.agent.stats.broken, bot.agent.stats.placed, bot.agent.stats.crafted
                ),
                None => "O bot já estava desligado.".into(),
            }
        }
    }

    pub fn bot_status(&self) -> String {
        match &self.bot {
            Some(bot) => format!(
                "Bot ligado ({:.0} s) · objetivo: {} · quebrou {} · colocou {} · fabricou {} · fundiu {} · comeu {} · setores: {} ({} refeitos)",
                bot.clock,
                bot.agent.goal,
                bot.agent.stats.broken,
                bot.agent.stats.placed,
                bot.agent.stats.crafted,
                bot.agent.stats.smelted,
                bot.agent.stats.meals,
                bot.agent.memory.sectors_seen(),
                bot.agent.memory.sectors_revisited()
            ),
            None => "Bot desligado. Use /bot on.".into(),
        }
    }

    /// One fixed step of the bot. It drives the astronaut on foot or walks
    /// the mothership deck (benches only; no terrain work aboard).
    pub fn tick_bot(&mut self, dt: f64, chunks: &mut ChunkStreamer) {
        let Some(mut bot) = self.bot.take() else {
            return;
        };
        bot.clock += dt;
        if bot.voyage.is_some() {
            // A voyage observes transfers and mode changes every step.
            self.tick_voyage(&mut bot, chunks);
        } else if matches!(self.mode, super::Mode::Foot | super::Mode::Mothership)
            && self.transfer.is_none()
        {
            bot.agent.tick(self, chunks, dt, bot.clock);
        }
        self.bot = Some(bot);
    }

    /// Starts a bot voyage: reach the SSTO, dock with the mothership and, if
    /// `target` is given, ask for that planet.
    pub fn start_voyage(&mut self, target: Option<usize>) -> bool {
        let Some(bot) = self.bot.as_mut() else {
            return false;
        };
        bot.voyage = Some(Voyage::Board { target });
        bot.voyage_since = bot.clock;
        true
    }

    pub fn voyage_status(&self) -> Option<&'static str> {
        self.bot.as_ref().and_then(|b| b.voyage).map(Voyage::label)
    }

    fn tick_voyage(&mut self, bot: &mut Bot, chunks: &mut ChunkStreamer) {
        let Some(voyage) = bot.voyage else {
            return;
        };
        let t = bot.clock;
        if t - bot.voyage_since > 420.0 {
            self.chat.print("Bot: viagem abandonada por demora.".to_string());
            bot.voyage = None;
            return;
        }
        match voyage {
            Voyage::Board { target } => {
                if self.mode == super::Mode::Mothership {
                    bot.voyage = target.map(|target| Voyage::Travel { target });
                    bot.voyage_since = t;
                    if bot.voyage.is_none() {
                        self.chat.print("Bot: já está na nave-mãe.".to_string());
                    }
                    return;
                }
                if self.mode == super::Mode::Foot && self.transfer.is_none() {
                    if self.ssto_orbiting {
                        let _ = self.request_ssto_recall(chunks);
                        return;
                    }
                    let to = self.ship;
                    let up = self.astronaut.normalize_or_zero();
                    let delta = to - self.astronaut;
                    let near = (delta - up * delta.dot(up)).length() < 3.5;
                    if near {
                        if self.begin_return_and_dock() {
                            bot.voyage = Some(Voyage::Ascend { target });
                            bot.voyage_since = t;
                            self.chat.print("Bot: embarcou; subindo para acoplar.".to_string());
                        }
                    } else {
                        bot.agent.go_to(self, chunks, to, 2.0, t);
                    }
                }
            }
            Voyage::Ascend { target } => {
                if self.mode == super::Mode::Mothership {
                    bot.voyage = target.map(|target| Voyage::Travel { target });
                    bot.voyage_since = t;
                    if bot.voyage.is_none() {
                        self.chat.print("Bot: acoplado à nave-mãe.".to_string());
                    }
                } else if self.transfer.is_none() && self.mode == super::Mode::Foot {
                    // Never boarded or fell out: retry.
                    bot.voyage = Some(Voyage::Board { target });
                    bot.voyage_since = t;
                }
            }
            Voyage::Travel { target } => {
                if self.mode == super::Mode::Mothership && self.transfer.is_none() {
                    self.pending_travel = Some(target);
                    bot.voyage = None;
                    self.chat.print(format!("Bot: pediu viagem para o planeta {target}."));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fabrication::{station, CHEM_BENCH},
        game::Mode,
        universe::planet::Planet,
        voxel::{block::Voxel, ship_grid::ShipGrid},
    };
    use glam::DVec3;

    #[test]
    fn voyage_requests_travel_from_the_mothership() {
        use crate::voxel::streamer::ChunkStreamer;
        let mut game = Game::new(Planet::generate(12, 0), 42);
        game.mode = Mode::Mothership;
        game.bot = Some(Bot::new(game.planet.seed));
        assert!(game.start_voyage(Some(2)));
        let mut chunks = ChunkStreamer::new(42, game.planet.seed, game.planet.radius_m, None);
        // First step promotes Board -> Travel; the second asks for the planet.
        game.tick_bot(0.05, &mut chunks);
        game.tick_bot(0.05, &mut chunks);
        assert_eq!(game.pending_travel, Some(2), "asks the window to load planet 2");
        assert!(game.bot.as_ref().unwrap().voyage.is_none(), "voyage finished");
    }

    #[test]
    fn hull_benches_unlock_stations_aboard() {
        let mut game = Game::new(Planet::generate(12, 0), 42);
        game.mode = Mode::Mothership;
        game.mothership = Some(ShipGrid::docked_hull(DVec3::ZERO, (DVec3::X, DVec3::Y, DVec3::Z)));
        assert!(game.aboard_stations().is_empty(), "empty hull has no bench");
        game.mothership.as_mut().unwrap().cells.insert(
            [0, 0, 0],
            Voxel { id: CHEM_BENCH, orientation: 0, state_data: 0 },
        );
        assert!(game.aboard_stations().contains(&station::CHEMISTRY));
        // A selection only counts while its bench is really installed.
        game.aboard_station = Some(station::CHEMISTRY);
        assert_eq!(game.crafting_tier(), station::CHEMISTRY);
        game.aboard_station = Some(station::MASTER);
        assert_eq!(
            game.crafting_tier(),
            crate::fabrication::printer_tier(game.progress.fab_core.clamp(1, 4)),
            "missing bench falls back to the printer"
        );
    }
}

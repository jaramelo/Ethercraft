//! In-game bot: the QA agent drives the astronaut under the game's own
//! survival rules. Toggle with the `/bot` chat command. Runtime only, never
//! saved.

use crate::{agent::Agent, voxel::streamer::ChunkStreamer};

use super::Game;

pub struct Bot {
    pub agent: Agent,
    /// Seconds the bot has been driving; its timers use this clock.
    pub clock: f64,
}

impl Bot {
    fn new(seed: u64) -> Self {
        Self {
            agent: Agent::new("Vesper-bot", seed),
            clock: 0.0,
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

    /// One fixed step of the bot. It only drives the astronaut on foot; in
    /// every other mode it is a no-op.
    pub fn tick_bot(&mut self, dt: f64, chunks: &mut ChunkStreamer) {
        if self.mode != super::Mode::Foot || self.transfer.is_some() {
            return;
        }
        let Some(mut bot) = self.bot.take() else {
            return;
        };
        bot.clock += dt;
        bot.agent.tick(self, chunks, dt, bot.clock);
        self.bot = Some(bot);
    }
}

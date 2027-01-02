//! What gravity and air change on each planet: blows, beams, fire, food, tools.
use super::*;
use crate::voxel::{
    chunk::ChunkPos,
    interaction::Cell,
};

/// Below this gravity (Earth = 1) loose sand stays where it is.
pub const LOOSE_HOLDS_G: f64 = 0.35;
const HEAVY_G: f64 = 1.3;
/// Oxygen pressure a person can breathe without the suit.
const BREATHABLE_PA: f64 = 10_000.0;
const MEAL_OXYGEN: f64 = 4.0;

/// Light worlds throw a struck enemy further.
pub fn shove_factor(g: f64) -> f64 {
    (1.0 / g.max(0.05)).sqrt().clamp(0.7, 1.8)
}

/// Heavy worlds make a falling blow hit harder.
pub fn drop_blow(g: f64) -> f64 {
    1.5 * g.max(0.0).sqrt().clamp(0.8, 1.5)
}

/// Blocks a beam may reach past its last support; `None` = no limit.
pub fn beam_limit(g: f64) -> Option<usize> {
    (g > HEAVY_G).then(|| ((5.0 / g) as usize).max(1))
}

/// How long fuel lasts: half without oxygen, more in rich air.
pub fn fuel_yield(oxygen_pa: f64) -> f64 {
    (0.5 + 0.5 * oxygen_pa / 21_000.0).clamp(0.5, 1.25)
}

pub fn oxygen_pa(planet: &Planet) -> f64 {
    let air = planet.atmosphere();
    air.surface_pressure_pa * air.oxygen_fraction
}

/// Can the air be breathed, and does it eat metal?
pub fn air_verdict(planet: &Planet) -> &'static str {
    let acid = crate::simulation::environment::planet_hazards(planet)[4] >= 2;
    match (oxygen_pa(planet) >= BREATHABLE_PA, acid) {
        (true, false) => "Respirável: dá para comer de capacete aberto sem gastar O₂.",
        (true, true) => "Tem oxigênio, mas corrói metal: a ferramenta gasta mais rápido.",
        (false, false) => "Não dá para respirar.",
        (false, true) => "Não dá para respirar, e corrói metal: a ferramenta gasta mais rápido.",
    }
}

/// The planet's own rules, in the player's words.
pub fn rules(planet: &Planet) -> Vec<String> {
    let g = planet.surface_gravity_m_s2 / movement::EARTH_G;
    let oxygen = oxygen_pa(planet);
    let mut out = Vec::new();
    if crate::universe::twilight::locked(planet.seed) {
        out.push("Presa à estrela pela maré: um lado sempre queima, o outro sempre congela, e só a faixa entre os dois é amena.".into());
    }
    if g < LOOSE_HOLDS_G {
        out.push("Gravidade mínima: pulo muito alto, golpes jogam longe e areia não cai.".into());
    } else if g < 0.8 {
        out.push("Gravidade leve: pulo alto e golpes jogam mais longe.".into());
    } else if let Some(limit) = beam_limit(g) {
        out.push(format!("Gravidade forte: viga sem coluna só avança {limit} bloco(s); golpe em queda bate mais."));
    }
    if oxygen < BREATHABLE_PA {
        out.push("Ar sem oxigênio: combustível rende metade e comer gasta O₂ do traje.".into());
    } else if oxygen > 23_000.0 {
        out.push("Ar rico em oxigênio: combustível rende mais.".into());
    }
    if crate::simulation::environment::planet_hazards(planet)[4] >= 2 {
        out.push("Ar corrosivo: ferramenta de metal gasta mais rápido.".into());
    }
    out
}

/// Can a block at `cell` stand? Something solid below or above it, or a
/// chain of at most `limit` side blocks that ends on such a cell.
pub fn supported(chunks: &ChunkStreamer, cell: Cell, limit: usize) -> bool {
    let solid = |(pos, xyz): (ChunkPos, [u8; 3])| {
        // Terrain still loading counts as support: never refuse by mistake.
        chunks.chunks.get(&pos).map_or(true, |c| {
            c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize).is_solid()
        })
    };
    let mut seen = std::collections::HashSet::from([(cell.chunk, cell.xyz)]);
    let mut ring = vec![(cell.chunk, cell.xyz)];
    for _ in 0..=limit {
        let mut next = Vec::new();
        for at in ring {
            if [-1, 1].iter().any(|d| solid(chunks.grid.offset(at.0, at.1, [0, 0, *d]))) {
                return true;
            }
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]] {
                let side = chunks.grid.offset(at.0, at.1, d);
                if solid(side) && seen.insert(side) {
                    next.push(side);
                }
            }
        }
        ring = next;
    }
    false
}

impl Game {
    /// Surface gravity, Earth = 1.
    pub fn gravity_ratio(&self) -> f64 {
        self.planet.surface_gravity_m_s2 / movement::EARTH_G
    }

    /// Heavy worlds refuse a beam that goes too far without a column.
    pub(super) fn beam_holds(&mut self, chunks: &ChunkStreamer, cell: Cell) -> bool {
        let Some(limit) = beam_limit(self.gravity_ratio()).filter(|_| !self.inventory.creative) else {
            return true;
        };
        if supported(chunks, cell, limit) {
            return true;
        }
        self.vesper.announce(
            "beam",
            crate::vesper::Mood::Info,
            format!("Com essa gravidade a viga cede. Ponha uma coluna a cada {limit} bloco(s)."),
        );
        false
    }

    /// Eating means opening the helmet: without breathable air it costs O₂.
    pub(super) fn meal_air(&mut self) -> bool {
        if self.inventory.creative || self.mode != Mode::Foot || oxygen_pa(&self.planet) >= BREATHABLE_PA {
            return true;
        }
        if self.environment.oxygen < MEAL_OXYGEN * 2.0 {
            self.vesper.announce(
                "meal_air",
                crate::vesper::Mood::Warn,
                "Não abre o capacete agora: falta O₂. Recarregue o traje antes de comer.",
            );
            return false;
        }
        self.environment.oxygen -= MEAL_OXYGEN;
        true
    }

    /// Uses the held tool once; corrosive air and acid rain eat metal faster.
    /// True when it broke.
    pub(super) fn wear_tool(&mut self, roll: u64) -> bool {
        if chance(roll ^ 0x5745_4152, self.kit.stats.get(crate::compendium::K::Upkeep)) {
            return false;
        }
        let rain = matches!(self.environment.weather, crate::simulation::environment::Weather::AcidRain);
        let acid = u64::from(self.environment.hazards[4]).max(u64::from(rain) * 3);
        let metal = crate::tools::mark(self.inventory.slots[self.inventory.selected].id) >= 2;
        self.inventory.wear_selected()
            || metal && crate::core::seed::mix64(roll) % 6 < acid && self.inventory.wear_selected()
    }
}

/// True in `share` of the rolls.
pub(super) fn chance(roll: u64, share: f64) -> bool {
    share > 0.0 && (crate::core::seed::mix64(roll) % 10_000) as f64 / 10_000.0 < share
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{block::Voxel, chunk::ChunkData};

    #[test]
    fn gravity_and_air_change_blows_beams_and_fuel() {
        assert!(shove_factor(0.3) > shove_factor(1.0) && shove_factor(1.0) > shove_factor(2.0));
        assert!((drop_blow(1.0) - 1.5).abs() < 1e-9 && drop_blow(2.0) > drop_blow(1.0));
        assert_eq!((beam_limit(1.0), beam_limit(1.5), beam_limit(9.0)), (None, Some(3), Some(1)));
        assert_eq!(fuel_yield(0.0), 0.5);
        assert!((fuel_yield(21_000.0) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_beam_holds_only_near_its_column() {
        let mut stream = ChunkStreamer::new(1, 1, 1000.0, None);
        let pos = stream.grid.chunk(DVec3::X * 1000.0);
        let mut data = ChunkData::empty();
        data.set(4, 10, 9, Voxel::BASALT);
        for x in 4..8 {
            data.set(x, 10, 10, Voxel::BASALT);
        }
        stream.seed([(pos, data)]);
        let at = |x: u8| Cell { chunk: pos, xyz: [x, 10, 10] };
        assert!(supported(&stream, at(6), 2));
        assert!(!supported(&stream, at(8), 3), "four blocks past the column");
        assert!(supported(&stream, at(8), 4));
        assert!(!supported(&stream, at(20), 3), "floating");
    }
}

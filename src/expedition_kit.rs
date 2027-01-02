//! Field gear from the "Compêndio de 1.000 itens": what an expedition packs
//! against one world's dangers, and the controller that revives the ship.
use crate::{
    crafting::{exact, Recipe},
    equipment::{COLD, HAZARDS, HEAT, PRESSURE, RADIATION, TOXIC},
    fabrication::{self as fab, el, station},
    items::HARVEST_BASE,
    tools,
};

pub const FIRST: u16 = 1400;
pub const CONTROLLER: u16 = FIRST + 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Use {
    /// Extra protection against these hazards, for a while.
    Guard(&'static [usize], u8, f64),
    Oxygen(f64),
    Battery(f64),
    Health(f64),
    Stamina(f64),
    /// Full stamina and speed now, a crash later (seconds of each).
    Rush(f64, f64),
    Food(f64),
    /// Millisieverts removed.
    Dose(f64),
    /// Share of durability given back to the most worn tool.
    Repair(f64),
    CargoPod,
    Probe,
    Part,
}

pub struct Gear {
    pub name: &'static str,
    pub category: &'static str,
    /// Entry in the compendium.
    #[cfg_attr(not(test), allow(dead_code))]
    pub code: &'static str,
    pub effect: Use,
    pub station: u8,
    pub amount: u16,
    pub cost: &'static [(u16, u16)],
}

const fn g(name: &'static str, code: &'static str, effect: Use, station: u8, amount: u16, cost: &'static [(u16, u16)]) -> Gear {
    let category = if matches!(effect, Use::Part) { "Recursos" } else { "Sobrevivência" };
    Gear { name, category, code, effect, station, amount, cost }
}

const FIBRE: u16 = HARVEST_BASE;
const RESIN: u16 = HARVEST_BASE + 1;
const ICE: u16 = HARVEST_BASE + 5;

/// In id order from [`FIRST`]: saves keep the ids, so new gear goes last.
pub const GEAR: [Gear; 17] = [
    g("Fita vedante", "JC-CON-033", Use::Guard(&[PRESSURE], 1, 300.0), station::BACKPACK, 2, &[(RESIN, 1), (FIBRE, 2)]),
    g("Bastão térmico", "JC-CON-038", Use::Guard(&[COLD], 1, 300.0), station::BACKPACK, 2, &[(tools::COAL_LUMP, 1), (tools::COPPER_LUMP, 1)]),
    g("Cartucho de resfriamento", "JC-CON-026", Use::Guard(&[HEAT], 1, 300.0), station::BACKPACK, 2, &[(ICE, 3), (tools::COPPER_LUMP, 1)]),
    g("Filtro de gases ácidos", "JC-VES-007", Use::Guard(&[TOXIC], 2, 300.0), station::BACKPACK, 2, &[(tools::COAL_LUMP, 2), (FIBRE, 2)]),
    g("Módulo antirradiação", "JC-VES-041", Use::Guard(&[RADIATION], 2, 300.0), station::ASSEMBLER, 2, &[(el::PB, 2), (fab::FILAMENT, 1)]),
    g("Soro de adaptação térmica", "JC-MED-035", Use::Guard(&[HEAT, COLD], 2, 240.0), station::CHEMISTRY, 2, &[(tools::WATER, 1), (el::K, 1), (FIBRE, 2)]),
    g("Dose antirradiação", "JC-MED-015", Use::Dose(150.0), station::CHEMISTRY, 2, &[(tools::WATER, 1), (el::S, 1), (el::K, 1)]),
    g("Bandagem simples", "JC-MED-001", Use::Health(15.0), station::BACKPACK, 2, &[(FIBRE, 3)]),
    g("Estimulante de emergência", "JC-MED-018", Use::Rush(60.0, 45.0), station::CHEMISTRY, 1, &[(tools::WATER, 1), (el::NA, 1), (tools::HONEY, 1)]),
    g("Bebida eletrolítica", "JC-CON-019", Use::Stamina(70.0), station::BACKPACK, 2, &[(tools::WATER, 1), (el::NA, 1)]),
    g("Ração de alta energia", "JC-CON-002", Use::Food(60.0), station::BACKPACK, 1, &[(tools::RATION, 1), (tools::HONEY, 1)]),
    g("Bateria descartável", "JC-CON-034", Use::Battery(25.0), station::BACKPACK, 1, &[(tools::COPPER_LUMP, 1), (tools::IRON_LUMP, 1), (tools::COAL_LUMP, 1)]),
    g("Bateria portátil", "JC-CON-035", Use::Battery(70.0), station::ASSEMBLER, 1, &[(fab::LITHIUM_BATTERY, 1), (fab::FILAMENT, 1)]),
    g("Tanque de oxigênio pequeno", "JC-VES-001", Use::Oxygen(80.0), station::ASSEMBLER, 1, &[(tools::O2_CANISTER, 3), (fab::SEALED_VALVES, 1)]),
    g("Pasta de reparo", "JC-CON-032", Use::Repair(0.34), station::BACKPACK, 2, &[(RESIN, 1), (tools::IRON_LUMP, 2)]),
    g("Sonda meteorológica descartável", "JC-EXP-010", Use::Probe, station::BACKPACK, 2, &[(fab::COPPER_COIL, 1), (crate::voxel::block::GLASS, 1)]),
    g("Controlador de bordo", "JC-ELE", Use::Part, station::ELECTRONICS, 1, &[(fab::CIRCUIT_BOARD, 4), (fab::SPECTRO_SENSOR, 1)]),
];

/// A capsule that lifts the whole backpack to the depot without the suit's
/// battery; kept apart because it is the one item that empties the pack.
pub const CARGO_POD: u16 = FIRST + 17;
const POD: Gear = g("Cápsula de carga", "JC-NAV-049", Use::CargoPod, station::BACKPACK, 1, &[(tools::IRON_INGOT, 1), (tools::COAL_LUMP, 3), (RESIN, 1)]);

pub fn ids() -> std::ops::RangeInclusive<u16> {
    FIRST..=CARGO_POD
}

pub fn get(id: u16) -> Option<&'static Gear> {
    if id == CARGO_POD {
        return Some(&POD);
    }
    GEAR.get(usize::from(id.checked_sub(FIRST)?))
}

/// The cheapest gear that covers a hazard.
pub fn against(hazard: usize) -> u16 {
    FIRST + GEAR.iter().position(|g| matches!(g.effect, Use::Guard(h, ..) if h.contains(&hazard))).unwrap_or(0) as u16
}

pub fn describe(id: u16) -> Option<String> {
    let what = match get(id)?.effect {
        Use::Guard(hazards, levels, seconds) => {
            let names: Vec<&str> = hazards.iter().map(|h| HAZARDS[*h]).collect();
            format!("+{levels} de proteção contra {} por {:.0} min", names.join(" e "), seconds / 60.0)
        }
        Use::Oxygen(n) => format!("+{n:.0}% de O₂ no traje"),
        Use::Battery(n) => format!("+{n:.0}% de bateria do traje"),
        Use::Health(n) => format!("+{n:.0} de vida"),
        Use::Stamina(n) => format!("+{n:.0} de fôlego"),
        Use::Rush(now, later) => format!("fôlego cheio e mais velocidade por {now:.0} s; depois, {later:.0} s de cansaço"),
        Use::Food(n) => format!("+{n:.0} de alimento"),
        Use::Dose(n) => format!("remove {n:.0} mSv da dose acumulada"),
        Use::Repair(n) => format!("devolve {:.0}% da durabilidade à ferramenta mais gasta", n * 100.0),
        Use::CargoPod => "manda a mochila (menos a barra) para o depósito da nave sem gastar bateria".into(),
        Use::Probe => "mede o céu e diz o tempo dos próximos minutos".into(),
        Use::Part => return Some("Cérebro de um sistema de nave. Vem dos baús de ruínas ou da Bancada de Eletrônica.\nInstala módulos na Lázaro-09 e na SSTO (aba Nave).".into()),
    };
    Some(format!("Uso (botão direito): {what}."))
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        ids()
            .map(|id| {
                let gear = get(id).expect("listed");
                let parts: Vec<_> = gear.cost.iter().map(|(id, n)| exact(*id, *n)).collect();
                Recipe { result: id, amount: gear.amount, tier: gear.station, ingredients: Box::leak(parts.into_boxed_slice()) }
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_gear_is_an_item_with_a_source_an_effect_and_free_ids() {
        let catalog = crate::items::catalog();
        for id in ids() {
            let gear = get(id).unwrap();
            assert!(gear.code.starts_with("JC-"));
            assert_eq!(catalog.iter().filter(|d| d.id == id).count(), 1, "{id}");
            assert_eq!(crate::items::definition(id).unwrap().name, gear.name, "another table owns {id}");
            assert!(!crate::items::is_placeable(id) && describe(id).is_some());
            assert!(crate::crafting::all_recipes().any(|r| r.result == id));
            for (part, _) in gear.cost {
                assert!(crate::items::definition(*part).is_some(), "{} asks for {part}", gear.name);
            }
        }
        for hazard in 0..HAZARDS.len() {
            assert!(matches!(get(against(hazard)).unwrap().effect, Use::Guard(h, ..) if h.contains(&hazard)));
        }
    }
}

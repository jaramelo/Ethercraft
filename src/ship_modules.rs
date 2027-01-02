//! Modules that bring the Lázaro-09 back and make the SSTO more than a lift.
//! The effects live where each system is; this is only the catalogue.
use crate::{
    expedition_kit::CONTROLLER,
    fabrication as fab,
    tools::{MEDKIT, WATER},
};

pub struct Module {
    pub name: &'static str,
    pub effect: &'static str,
    pub cost: &'static [(u16, u16)],
    /// Installed first.
    pub needs: Option<u8>,
}

// Positions are saved as bits: new modules go last.
pub const AUX_POWER: u8 = 0;
pub const CARGO_CONTROL: u8 = 1;
pub const WATER_LOOP: u8 = 2;
pub const WORKSHOP: u8 = 3;
pub const SENSOR: u8 = 4;
pub const DOCK: u8 = 5;
pub const UPKEEP: u8 = 6;
pub const RESCUE: u8 = 7;
pub const HOLD: u8 = 8;
pub const AIRLOCK: u8 = 9;
pub const THRUST: u8 = 10;
pub const LIDAR: u8 = 11;
pub const SHELTER: u8 = 12;
/// From here on the modules belong to the SSTO.
pub const SSTO_FIRST: u8 = HOLD;

/// Reach of what the landed SSTO gives, metres.
pub const SSTO_REACH_M: f64 = 15.0;

const fn m(name: &'static str, effect: &'static str, cost: &'static [(u16, u16)], needs: Option<u8>) -> Module {
    Module { name, effect, cost, needs }
}

pub const MODULES: [Module; 13] = [
    m("Energia auxiliar", "O núcleo recarrega também enquanto você está no planeta, e a linha de produção não para.", &[(CONTROLLER, 1), (fab::SIMPLE_BATTERY, 3), (fab::COPPER_COIL, 4)], None),
    m("Controle de carga", "Enviar carga do planeta ao depósito gasta metade da bateria.", &[(CONTROLLER, 1), (fab::COPPER_COIL, 4), (fab::CIRCUIT_BOARD, 2)], Some(AUX_POWER)),
    m("Recuperação hídrica", "A água do núcleo se recompõe sozinha.", &[(WATER, 2), (fab::SEALED_VALVES, 4), (fab::FILAMENT, 4)], Some(AUX_POWER)),
    m("Módulo de fabricação", "A linha de produção atende dois pedidos ao mesmo tempo.", &[(CONTROLLER, 1), (fab::BENCH_MODULE, 1), (fab::ELECTRIC_MOTOR, 2)], Some(AUX_POWER)),
    m("Sensor planetário", "O mapa do sistema mostra os elementos mais comuns de cada mundo, e os que faltam ao seu projeto.", &[(CONTROLLER, 1), (fab::SPECTRO_SENSOR, 2), (fab::CIRCUIT_BOARD, 2)], Some(AUX_POWER)),
    m("Docagem da SSTO", "Oficina para instalar módulos na SSTO.", &[(CONTROLLER, 1), (fab::ALLOY_CHASSIS, 2), (fab::SEALED_VALVES, 2)], Some(CARGO_CONTROL)),
    m("Manutenção", "O núcleo não desalinha abaixo de 50% e desmontar devolve 75% das peças, em vez de 50%.", &[(CONTROLLER, 1), (fab::ELECTRIC_MOTOR, 1), (fab::ALLOY_CHASSIS, 1)], Some(WORKSHOP)),
    m("Recuperação de emergência", "Ao ser resgatado, você fica com o que estava na barra rápida.", &[(CONTROLLER, 2), (fab::LITHIUM_BATTERY, 2), (MEDKIT, 2)], Some(DOCK)),
    m("Compartimento de carga", "A até 15 m da SSTO pousada, enviar carga não gasta bateria.", &[(fab::ALLOY_CHASSIS, 2), (fab::ALUMINIUM_SHELL, 4)], Some(DOCK)),
    m("Módulo de oxigênio", "A até 15 m da SSTO pousada, o traje recarrega O₂ e bateria.", &[(fab::SEALED_VALVES, 4), (fab::LITHIUM_BATTERY, 2), (crate::tools::ELECTROLYZER, 1)], Some(DOCK)),
    m("Propulsão reforçada", "Empuxo 35% maior; a SSTO atende ao chamado em pouco mais da metade do tempo.", &[(CONTROLLER, 1), (fab::REACTION_CHAMBER, 1), (fab::THERMAL_FILAMENT, 2)], Some(DOCK)),
    m("Lidar de aproximação", "Ao pousar, marca a ruína mais próxima na bússola.", &[(CONTROLLER, 1), (fab::SPECTRO_SENSOR, 1), (fab::ELECTRIC_MOTOR, 1)], Some(DOCK)),
    m("Campo de abrigo", "A até 15 m da SSTO pousada, +2 de proteção contra todos os perigos.", &[(fab::POWER_CORE, 1), (fab::SUPERCONDUCTING_COIL, 1), (CONTROLLER, 1)], Some(AIRLOCK)),
];

pub const ALL: u32 = (1 << MODULES.len()) - 1;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_module_can_be_reached_and_asks_for_real_parts() {
        for (i, module) in MODULES.iter().enumerate() {
            assert!(module.needs.map_or(true, |n| usize::from(n) < i), "{}: nothing waits for a later one", module.name);
            for (id, _) in module.cost {
                assert!(crate::crafting::all_recipes().any(|r| r.result == *id) || *id == WATER, "{}: {id}", module.name);
            }
        }
        // The first repair is within reach of a Mk I printer.
        for (id, _) in MODULES[usize::from(AUX_POWER)].cost.iter().filter(|c| c.0 != CONTROLLER) {
            assert!(crate::crafting::all_recipes().any(|r| r.result == *id && r.tier <= fab::printer_tier(1)));
        }
    }
}

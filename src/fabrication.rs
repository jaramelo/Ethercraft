//! Element economy and the ship's 3D printer (Fab-Core), progression phases
//! P1–P2 of `docs/PROGRESSAO.md` (design: "Progressão minuciosa — do
//! recoletor de elementos à impressora 3D da nave").
//!
//! - **Elements are backpack items** (ids 310..=350), one per industrially
//!   useful element. Mining a natural block drops a few element units drawn
//!   from its real geochemical assay (`universe::geochemistry`), so the same
//!   granite yields lithium on a dry cold world and almost none on a wet one.
//! - **The Fab-Core printer** (aboard the mothership) turns elements into
//!   functional components (ids 360..=377). Its print heads are upgraded
//!   Mk I → Mk IV by printing and installing head modules (378..=380).
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, unit_float},
    },
    crafting::{exact, Family, Ingredient, Recipe},
    universe::geochemistry::{self, Geophysics, Host},
};

/// First element item id; `ELEMENT_BASE + index` into [`ELEMENTS`].
pub const ELEMENT_BASE: u16 = 310;
/// Atomic numbers of the element items, in id order. Gases bound in rock
/// (O, N) are not collectable; H and He come from ice and irradiated regolith.
pub const ELEMENTS: [u8; 41] = [
    1, 2, 3, 5, 6, 9, 11, 12, 13, 14, 15, 16, 17, 19, 20, 22, 23, 24, 25, 26, 27, 28, 29, 30, 40,
    41, 42, 46, 47, 50, 60, 74, 76, 77, 78, 79, 82, 83, 90, 92, 45,
];
pub const ELEMENT_LAST: u16 = ELEMENT_BASE + ELEMENTS.len() as u16 - 1;

pub const fn element_item(z: u8) -> Option<u16> {
    let mut i = 0;
    while i < ELEMENTS.len() {
        if ELEMENTS[i] == z {
            return Some(ELEMENT_BASE + i as u16);
        }
        i += 1;
    }
    None
}

pub fn element_of(item: u16) -> Option<u8> {
    ELEMENTS.get(usize::from(item.checked_sub(ELEMENT_BASE)?)).copied()
}

/// Short handles for recipes. Several are only consumed by the bench and
/// suit tiers of phase P3 onward.
#[allow(dead_code)]
pub mod el {
    use super::element_item as e;
    macro_rules! ids {
        ($($name:ident = $z:expr),* $(,)?) => { $(pub const $name: u16 = match e($z) { Some(id) => id, None => 0 };)* };
    }
    ids! {
        H = 1, HE = 2, LI = 3, B = 5, C = 6, F = 9, NA = 11, MG = 12, AL = 13, SI = 14, P = 15,
        S = 16, CL = 17, K = 19, CA = 20, TI = 22, V = 23, CR = 24, MN = 25, FE = 26, CO = 27,
        NI = 28, CU = 29, ZN = 30, ZR = 40, NB = 41, MO = 42, PD = 46, AG = 47, SN = 50, ND = 60,
        W = 74, OS = 76, IR = 77, PT = 78, AU = 79, PB = 82, BI = 83, TH = 90, U = 92, RH = 45,
    }
}

/// Crafting family of an element item.
pub fn element_family(z: u8) -> Family {
    match z {
        1 | 2 => Family::Ice,
        6 => Family::Carbon,
        90 | 92 => Family::Radioactive,
        3 | 5 | 9 | 11 | 14 | 15 | 16 | 17 | 19 | 20 => Family::Sediment,
        _ => Family::Metal,
    }
}

// —— Components printed by the Fab-Core (ids 360..=377) ——
pub const FILAMENT: u16 = 360;
pub const TOOL_HOUSING: u16 = 361;
pub const COPPER_COIL: u16 = 362;
pub const SIMPLE_BATTERY: u16 = 363;
pub const BENCH_FRAME: u16 = 364;
pub const ALUMINIUM_SHELL: u16 = 365;
pub const CIRCUIT_BOARD: u16 = 366;
pub const LITHIUM_BATTERY: u16 = 367;
pub const SEALED_VALVES: u16 = 368;
pub const BENCH_MODULE: u16 = 369;
pub const ALLOY_CHASSIS: u16 = 370;
pub const ELECTRIC_MOTOR: u16 = 371;
pub const SPECTRO_SENSOR: u16 = 372;
pub const THERMAL_FILAMENT: u16 = 373;
pub const SUPERCONDUCTING_COIL: u16 = 374;
pub const REACTION_CHAMBER: u16 = 375;
pub const POWER_CORE: u16 = 376;
pub const PRESSURE_MODULE: u16 = 377;
// —— Print-head upgrades: installed on craft, raising the Fab-Core Mk ——
pub const HEAD_MK2: u16 = 378;
pub const HEAD_MK3: u16 = 379;
pub const HEAD_MK4: u16 = 380;

pub const COMPONENT_FIRST: u16 = FILAMENT;
pub const COMPONENT_LAST: u16 = HEAD_MK4;

/// (id, name, description) of every printed part.
pub const COMPONENTS: [(u16, &str, &str); 21] = [
    (FILAMENT, "Filamento polimérico", "Extrusão de carbono e fibras: carcaças, vedações, isolantes"),
    (TOOL_HOUSING, "Carcaça de ferramenta", "Polímero sobre ferro: base de ferramentas manuais"),
    (COPPER_COIL, "Bobina de fio de cobre", "Enrolamento para motores, ímãs e sensores"),
    (SIMPLE_BATTERY, "Célula de bateria simples", "Ferro, cobre e eletrólito de enxofre"),
    (BENCH_FRAME, "Estrutura de bancada de campo", "Esqueleto das bancadas de montagem"),
    (ALUMINIUM_SHELL, "Carcaça de alumínio leve", "Alumínio sinterizado a laser"),
    (CIRCUIT_BOARD, "Placa de circuito de baixa tensão", "Trilhas de cobre em silício, solda de estanho"),
    (LITHIUM_BATTERY, "Bateria de íon-lítio", "Lítio, níquel e cobre: energia leve"),
    (SEALED_VALVES, "Válvulas e tubos selados", "Polímero e alumínio para fluidos e gases"),
    (BENCH_MODULE, "Módulo de bancada", "Núcleo das bancadas química e de trajes"),
    (ALLOY_CHASSIS, "Chassi estrutural de liga", "Ferro, alumínio e titânio"),
    (ELECTRIC_MOTOR, "Motor elétrico de torque médio", "Bobinas, ferro e níquel"),
    (SPECTRO_SENSOR, "Sensor espectrográfico", "Silício, cobre e vidro óptico"),
    (THERMAL_FILAMENT, "Filamento de alta resistência térmica", "Polímero fluorado"),
    (SUPERCONDUCTING_COIL, "Bobina supercondutora", "Neodímio, nióbio e cobre"),
    (REACTION_CHAMBER, "Câmara de reação de alta temperatura", "Tungstênio e molibdênio refratários"),
    (POWER_CORE, "Núcleo de energia de alta densidade", "Baterias de lítio e um combustível nuclear"),
    (PRESSURE_MODULE, "Módulo pressurizado", "Chassi, válvulas e isolamento térmico"),
    (HEAD_MK2, "Cabeçote de sinterização Mk II", "Instala-se na Fab-Core: libera alumínio e circuitos"),
    (HEAD_MK3, "Cabeçote de precisão Mk III", "Instala-se na Fab-Core: libera ligas e motores"),
    (HEAD_MK4, "Cabeçote de deposição Mk IV", "Instala-se na Fab-Core: libera supercondutores"),
];

pub fn component(id: u16) -> Option<&'static (u16, &'static str, &'static str)> {
    COMPONENTS.iter().find(|c| c.0 == id)
}

/// Recipe tiers of the printer: `PRINTER_TIER + mk - 1` for Mk I..IV.
pub const PRINTER_TIER: u8 = 10;
pub const fn printer_tier(mk: u8) -> u8 {
    PRINTER_TIER + mk - 1
}

/// Print-head upgrade carried by an item: `Some(new Mk)`.
pub const fn head_upgrade(id: u16) -> Option<u8> {
    match id {
        HEAD_MK2 => Some(2),
        HEAD_MK3 => Some(3),
        HEAD_MK4 => Some(4),
        _ => None,
    }
}

const fn n(id: u16, count: u16) -> Ingredient {
    exact(id, count)
}
const fn print(result: u16, amount: u16, mk: u8, ingredients: &'static [Ingredient]) -> Recipe {
    Recipe {
        result,
        amount,
        tier: printer_tier(mk),
        ingredients,
    }
}

pub static PRINTER_RECIPES: &[Recipe] = &[
    // Mk I — polymer extrusion and basic sintering.
    print(FILAMENT, 4, 1, &[n(el::C, 2), crate::crafting::any_of(Family::Organic, 1)]),
    print(TOOL_HOUSING, 1, 1, &[n(FILAMENT, 1), n(el::FE, 2)]),
    print(COPPER_COIL, 2, 1, &[n(el::CU, 2)]),
    print(SIMPLE_BATTERY, 1, 1, &[n(el::FE, 1), n(el::CU, 1), n(el::S, 1)]),
    print(BENCH_FRAME, 1, 1, &[n(FILAMENT, 2), n(el::FE, 3)]),
    print(HEAD_MK2, 1, 1, &[n(el::FE, 4), n(el::CU, 2), n(el::SI, 2), n(COPPER_COIL, 1)]),
    // Mk II — aluminium sintering and micro-circuit deposition.
    print(ALUMINIUM_SHELL, 1, 2, &[n(el::AL, 3)]),
    print(CIRCUIT_BOARD, 1, 2, &[n(el::CU, 1), n(el::SI, 1), n(el::SN, 1)]),
    print(LITHIUM_BATTERY, 1, 2, &[n(el::LI, 1), n(el::NI, 1), n(el::CU, 1)]),
    print(SEALED_VALVES, 2, 2, &[n(FILAMENT, 1), n(el::AL, 1)]),
    print(BENCH_MODULE, 1, 2, &[n(CIRCUIT_BOARD, 1), n(SEALED_VALVES, 1), n(el::AL, 2)]),
    print(HEAD_MK3, 1, 2, &[n(el::TI, 2), n(el::AL, 2), n(CIRCUIT_BOARD, 2), n(COPPER_COIL, 2)]),
    // Mk III — alloys, motors and optics.
    print(ALLOY_CHASSIS, 1, 3, &[n(el::FE, 2), n(el::AL, 2), n(el::TI, 1)]),
    print(ELECTRIC_MOTOR, 1, 3, &[n(COPPER_COIL, 2), n(el::FE, 2), n(el::NI, 1)]),
    print(SPECTRO_SENSOR, 1, 3, &[n(el::SI, 2), n(el::CU, 1), n(crate::voxel::block::GLASS, 1)]),
    print(THERMAL_FILAMENT, 2, 3, &[n(FILAMENT, 2), n(el::F, 1)]),
    print(HEAD_MK4, 1, 3, &[n(el::W, 2), n(el::NI, 2), n(CIRCUIT_BOARD, 2), n(SPECTRO_SENSOR, 1)]),
    // Mk IV — superconductors, refractories and high-density power.
    print(SUPERCONDUCTING_COIL, 1, 4, &[n(el::ND, 1), n(el::NB, 1), n(el::CU, 2)]),
    print(REACTION_CHAMBER, 1, 4, &[n(el::W, 2), n(el::MO, 1)]),
    print(POWER_CORE, 1, 4, &[n(LITHIUM_BATTERY, 2), crate::crafting::any_of(Family::Radioactive, 1)]),
    print(PRESSURE_MODULE, 1, 4, &[n(ALLOY_CHASSIS, 2), n(SEALED_VALVES, 2), n(THERMAL_FILAMENT, 1)]),
];

// ———————————————————————— P3: benches and complex materials ————————————————————————

/// Station codes used as `Recipe::tier`. A station grants exactly what
/// [`satisfies`] allows: benches are specialised, not a linear ladder.
pub mod station {
    /// Backpack: always available.
    pub const BACKPACK: u8 = 1;
    /// Bancada de Montagem (Camp Assembler) — the original workbench block.
    pub const ASSEMBLER: u8 = 2;
    /// Forja de Ligas (Alloy Forge) — the original forge block.
    pub const ALLOY_FORGE: u8 = 3;
    pub const CHEMISTRY: u8 = 20;
    pub const SUIT_GEAR: u8 = 21;
    pub const ELECTRONICS: u8 = 22;
    pub const REFINERY: u8 = 23;
    pub const SUPERALLOY: u8 = 24;
    pub const ISOTOPE_LAB: u8 = 25;
    pub const SALVAGE_JUMP: u8 = 26;
    pub const MASTER: u8 = 27;
    /// Bancada de Artesão: crafts, toys, instruments, art, substances.
    pub const ARTISAN: u8 = 28;
}

/// Can a crafter at station `have` make a recipe that needs `need`?
/// - the backpack recipes work everywhere;
/// - the Alloy Forge also covers the Assembler (as the old forge did);
/// - the Master Frontier Fabricator unifies every surface bench;
/// - the ship printer covers its own Mk level and below, nothing else.
pub const fn satisfies(have: u8, need: u8) -> bool {
    use station::*;
    if need <= BACKPACK || have == need {
        return true;
    }
    match need {
        ASSEMBLER => matches!(have, ALLOY_FORGE | MASTER),
        ALLOY_FORGE | CHEMISTRY | SUIT_GEAR | ELECTRONICS | REFINERY | SUPERALLOY | ISOTOPE_LAB
        | SALVAGE_JUMP | ARTISAN => have == MASTER,
        10..=13 => have >= need && have <= 13,
        _ => false,
    }
}

// Bench blocks (placeable, 809..=816).
pub const CHEM_BENCH: u16 = 809;
pub const SUIT_STATION: u16 = 810;
pub const ELECTRONICS_BENCH: u16 = 811;
pub const REFINERY: u16 = 812;
pub const SUPERALLOY_STATION: u16 = 813;
pub const ISOTOPE_LAB: u16 = 814;
pub const SALVAGE_JUMP: u16 = 815;
pub const MASTER_FABRICATOR: u16 = 816;
/// Ground of the electrum ridges of metallic worlds (surface biome 264).
pub const ELECTRUM_RIDGE: u16 = 264;
pub const BENCH_FIRST: u16 = CHEM_BENCH;
pub const BENCH_LAST: u16 = MASTER_FABRICATOR;

/// (block, station code, name, what it unlocks) for every new bench.
pub const BENCHES: [(u16, u8, &str, &str); 8] = [
    (CHEM_BENCH, station::CHEMISTRY, "Bancada Química", "Solventes, ácidos, resinas e liga Al-Mg"),
    (SUIT_STATION, station::SUIT_GEAR, "Estação de Trajes e Exoesqueleto", "Peças do traje e módulos de mochila"),
    (ELECTRONICS_BENCH, station::ELECTRONICS, "Bancada de Eletrônica e Robótica", "Disparador, sensores e controladores"),
    (REFINERY, station::REFINERY, "Refinaria Química e de Destilação", "Concentra platinoides e neodímio de rocha comum"),
    (SUPERALLOY_STATION, station::SUPERALLOY, "Fabricador de Superligas e Compósitos", "Superligas, fibra de carbono, ímãs e óptica"),
    (ISOTOPE_LAB, station::ISOTOPE_LAB, "Laboratório de Energia e Isótopos", "Supercondutores, blindagem e combustíveis"),
    (SALVAGE_JUMP, station::SALVAGE_JUMP, "Engenharia de Salvamento e Salto", "Circuitos de precisão e tecnologia recuperada"),
    (MASTER_FABRICATOR, station::MASTER, "Fabricador Mestre de Fronteira", "Unifica todas as bancadas; ligas de platinoides"),
];

pub fn bench(block: u16) -> Option<&'static (u16, u8, &'static str, &'static str)> {
    BENCHES.iter().find(|b| b.0 == block)
}

/// Station code a placed block grants (0 = not a crafting station).
pub fn station_code(block: u16) -> u8 {
    match block {
        crate::voxel::block::WORKBENCH => station::ASSEMBLER,
        crate::voxel::block::FORGE => station::ALLOY_FORGE,
        crate::rendering::building_blocks::ARTISAN_BENCH => station::ARTISAN,
        _ => bench(block).map_or_else(|| crate::compendium::bench(block), |b| b.1),
    }
}

/// Display name of a station code.
pub fn station_name(code: u8) -> &'static str {
    match code {
        station::BACKPACK => "Mochila",
        station::ASSEMBLER => "Bancada de Montagem",
        station::ALLOY_FORGE => "Forja de Ligas",
        station::ARTISAN => "Bancada de Artesão",
        10..=13 => match code {
            10 => "Impressora 3D Fab-Core Mk I (nave-mãe)",
            11 => "Impressora 3D Fab-Core Mk II (nave-mãe)",
            12 => "Impressora 3D Fab-Core Mk III (nave-mãe)",
            _ => "Impressora 3D Fab-Core Mk IV (nave-mãe)",
        },
        _ => BENCHES.iter().find(|b| b.1 == code).map_or("Estação desconhecida", |b| b.2),
    }
}

// Complex materials (ids 381..=396), produced at the benches.
pub const AL_MG_ALLOY: u16 = 381;
pub const EPOXY: u16 = 382;
pub const SULFURIC_ACID: u16 = 383;
pub const STAINLESS: u16 = 384;
pub const TITANIUM_ALLOY: u16 = 385;
pub const REFRACTORY: u16 = 386;
pub const SUPERALLOY: u16 = 387;
pub const CARBON_COMPOSITE: u16 = 388;
pub const MAGNET: u16 = 389;
pub const OPTICAL_GLASS: u16 = 390;
pub const SUPERCONDUCTOR: u16 = 391;
pub const RAD_SHIELDING: u16 = 392;
pub const FUEL: u16 = 393;
pub const PRECISION_CIRCUIT: u16 = 394;
pub const PGM_SUPERALLOY: u16 = 395;
pub const EXOTIC_COMPOSITE: u16 = 396;

pub const MATERIALS: [(u16, &str, &str); 16] = [
    (AL_MG_ALLOY, "Liga de alumínio-magnésio", "Leve e resistente: estruturas e trajes"),
    (EPOXY, "Resina epóxi", "Polímero selante, alta aderência"),
    (SULFURIC_ACID, "Ácido sulfúrico", "Lixiviação e preparo de superfícies"),
    (STAINLESS, "Aço inoxidável", "Fe-Cr-Ni: resiste à corrosão"),
    (TITANIUM_ALLOY, "Liga de titânio", "Ti-Al-V: resistência e leveza"),
    (REFRACTORY, "Cerâmica refratária", "Suporta altas temperaturas e agentes químicos"),
    (SUPERALLOY, "Superliga de níquel-cromo-titânio", "Calor extremo e estresse mecânico"),
    (CARBON_COMPOSITE, "Compósito de fibra de carbono", "Matriz epóxi reforçada"),
    (MAGNET, "Ímã permanente de neodímio", "Nd-Fe-B de alta potência"),
    (OPTICAL_GLASS, "Vidro óptico especial", "Borossilicato para sensores e lentes"),
    (SUPERCONDUCTOR, "Liga supercondutora", "Nióbio-titânio"),
    (RAD_SHIELDING, "Blindagem antirradiação", "Chumbo borado em camadas"),
    (FUEL, "Combustível de alta energia", "Pastilha de actinídeo com moderador de hidrogênio"),
    (PRECISION_CIRCUIT, "Circuito de alta precisão", "Ouro e paládio sobre placa multicamada"),
    (PGM_SUPERALLOY, "Superliga de platinoides", "Pt-Ir-Os-Rh: o ápice da metalurgia"),
    (EXOTIC_COMPOSITE, "Compósito exótico", "Superliga, carbono e ímãs em núcleo estável"),
];

pub fn material(id: u16) -> Option<&'static (u16, &'static str, &'static str)> {
    MATERIALS.iter().find(|m| m.0 == id)
}

const fn at(result: u16, amount: u16, station: u8, ingredients: &'static [Ingredient]) -> Recipe {
    Recipe {
        result,
        amount,
        tier: station,
        ingredients,
    }
}

/// Benches, complex materials, and the tools/weapons/suit parts that replace
/// the old ingot recipes. Element ingredients are exact items; earlier
/// components come from the ship printer.
pub static BENCH_RECIPES: &[Recipe] = &[
    // —— Tier 0: assembler and smelter ——
    at(crate::voxel::block::WORKBENCH, 1, station::BACKPACK, &[n(BENCH_FRAME, 1), crate::crafting::any_of(Family::Rock, 2)]),
    // Hand-built alternative: planks and stone, no printer needed.
    at(crate::voxel::block::WORKBENCH, 1, station::BACKPACK, &[n(crate::voxel::block::PLANKS, 4), crate::crafting::terrain(2)]),
    // —— Tier 1 benches (built at the assembler) ——
    at(CHEM_BENCH, 1, station::ASSEMBLER, &[n(BENCH_MODULE, 1), n(SEALED_VALVES, 2), n(crate::voxel::block::GLASS, 2)]),
    at(SUIT_STATION, 1, station::ASSEMBLER, &[n(BENCH_MODULE, 1), n(FILAMENT, 4), n(TOOL_HOUSING, 1)]),
    // —— Tier 2 benches ——
    at(crate::voxel::block::FORGE, 1, station::ASSEMBLER, &[n(BENCH_FRAME, 2), n(crate::tools::IRON_INGOT, 4), n(ALUMINIUM_SHELL, 1), n(COPPER_COIL, 2)]),
    at(ELECTRONICS_BENCH, 1, station::ALLOY_FORGE, &[n(CIRCUIT_BOARD, 3), n(ELECTRIC_MOTOR, 1), n(ALLOY_CHASSIS, 1)]),
    // —— Tier 3 benches ——
    at(REFINERY, 1, station::ELECTRONICS, &[n(PRESSURE_MODULE, 1), n(SEALED_VALVES, 4), n(THERMAL_FILAMENT, 2), n(STAINLESS, 2)]),
    at(SUPERALLOY_STATION, 1, station::ALLOY_FORGE, &[n(REACTION_CHAMBER, 1), n(ALLOY_CHASSIS, 2), n(SPECTRO_SENSOR, 1), n(REFRACTORY, 2)]),
    // —— Tier 4 benches ——
    at(ISOTOPE_LAB, 1, station::SUPERALLOY, &[n(POWER_CORE, 1), n(PRESSURE_MODULE, 1), n(SUPERCONDUCTING_COIL, 1), n(SUPERALLOY, 2)]),
    at(SALVAGE_JUMP, 1, station::SUPERALLOY, &[n(SUPERCONDUCTING_COIL, 2), n(SPECTRO_SENSOR, 2), n(3, 4)]),
    // —— Tier 5 ——
    at(MASTER_FABRICATOR, 1, station::SALVAGE_JUMP, &[n(POWER_CORE, 2), n(REACTION_CHAMBER, 2), n(SUPERCONDUCTOR, 2), n(PRECISION_CIRCUIT, 2), n(el::IR, 2), n(el::OS, 2)]),
    // —— Complex materials ——
    at(AL_MG_ALLOY, 2, station::CHEMISTRY, &[n(el::AL, 2), n(el::MG, 1)]),
    at(EPOXY, 2, station::CHEMISTRY, &[n(el::C, 2), n(el::H, 1), n(FILAMENT, 1)]),
    at(SULFURIC_ACID, 2, station::CHEMISTRY, &[n(el::S, 1), n(crate::tools::WATER, 1)]),
    at(STAINLESS, 2, station::ALLOY_FORGE, &[n(el::FE, 3), n(el::CR, 1), n(el::NI, 1)]),
    at(TITANIUM_ALLOY, 2, station::ALLOY_FORGE, &[n(el::TI, 3), n(el::AL, 1), n(el::V, 1)]),
    at(REFRACTORY, 2, station::ALLOY_FORGE, &[n(el::ZR, 1), n(el::SI, 2), n(el::AL, 1)]),
    at(SUPERALLOY, 2, station::SUPERALLOY, &[n(el::NI, 2), n(el::CR, 1), n(el::TI, 1), n(el::CO, 1)]),
    at(CARBON_COMPOSITE, 2, station::SUPERALLOY, &[n(el::C, 3), n(EPOXY, 1)]),
    at(MAGNET, 2, station::SUPERALLOY, &[n(el::ND, 1), n(el::FE, 2), n(el::B, 1)]),
    at(OPTICAL_GLASS, 2, station::SUPERALLOY, &[n(el::SI, 2), n(el::B, 1), n(crate::voxel::block::GLASS, 1)]),
    at(SUPERCONDUCTOR, 1, station::ISOTOPE_LAB, &[n(el::NB, 2), n(el::TI, 1)]),
    at(RAD_SHIELDING, 2, station::ISOTOPE_LAB, &[n(el::PB, 3), n(el::B, 1)]),
    at(FUEL, 1, station::ISOTOPE_LAB, &[crate::crafting::any_of(Family::Radioactive, 2), n(el::H, 1)]),
    at(PRECISION_CIRCUIT, 2, station::SALVAGE_JUMP, &[n(CIRCUIT_BOARD, 2), n(el::AU, 1), n(el::PD, 1)]),
    at(PGM_SUPERALLOY, 1, station::MASTER, &[n(el::PT, 1), n(el::IR, 1), n(el::OS, 1), n(el::RH, 1)]),
    at(EXOTIC_COMPOSITE, 1, station::MASTER, &[n(SUPERALLOY, 1), n(CARBON_COMPOSITE, 1), n(MAGNET, 1)]),
    // —— Refinery: the traces of common rock, concentrated. One unit by the
    // pick alone takes hundreds of blocks; metallic worlds are the short way. ——
    at(el::PD, 1, station::REFINERY, &[n(crate::universe::geology::PERIDOTITE, 10), n(SULFURIC_ACID, 1)]),
    at(el::PT, 1, station::REFINERY, &[n(crate::universe::geology::PERIDOTITE, 12), n(SULFURIC_ACID, 1)]),
    at(el::IR, 1, station::REFINERY, &[n(ELECTRUM_RIDGE, 8), n(SULFURIC_ACID, 1)]),
    at(el::IR, 1, station::REFINERY, &[n(crate::universe::geology::PERIDOTITE, 20), n(SULFURIC_ACID, 2)]),
    at(el::OS, 1, station::REFINERY, &[n(ELECTRUM_RIDGE, 8), n(SULFURIC_ACID, 2)]),
    at(el::OS, 1, station::REFINERY, &[n(crate::universe::geology::PERIDOTITE, 20), n(SULFURIC_ACID, 3)]),
    at(el::RH, 1, station::REFINERY, &[n(ELECTRUM_RIDGE, 12), n(SULFURIC_ACID, 2)]),
    at(el::RH, 1, station::REFINERY, &[n(crate::universe::geology::PERIDOTITE, 24), n(SULFURIC_ACID, 3)]),
    at(el::ND, 2, station::REFINERY, &[n(crate::universe::geology::SANDSTONE, 12), n(SULFURIC_ACID, 1)]),
    // —— Tools and weapons (replace the ingot recipes) ——
    at(505, 1, station::ASSEMBLER, &[n(TOOL_HOUSING, 1), n(crate::tools::BRONZE_INGOT, 2)]),
    at(506, 1, station::ASSEMBLER, &[n(TOOL_HOUSING, 1), n(crate::tools::BRONZE_INGOT, 1)]),
    at(507, 1, station::ASSEMBLER, &[n(TOOL_HOUSING, 1), n(crate::tools::BRONZE_INGOT, 2)]),
    at(508, 1, station::ASSEMBLER, &[n(TOOL_HOUSING, 1), n(crate::tools::BRONZE_INGOT, 2)]),
    at(510, 1, station::ALLOY_FORGE, &[n(TOOL_HOUSING, 1), n(STAINLESS, 2)]),
    at(511, 1, station::ALLOY_FORGE, &[n(TOOL_HOUSING, 1), n(STAINLESS, 1)]),
    at(512, 1, station::ALLOY_FORGE, &[n(TOOL_HOUSING, 1), n(STAINLESS, 2)]),
    at(513, 1, station::ALLOY_FORGE, &[n(TOOL_HOUSING, 1), n(STAINLESS, 2)]),
    at(crate::tools::STEEL_SPEAR, 1, station::ALLOY_FORGE, &[n(STAINLESS, 1), n(crate::voxel::block::PLANKS, 2)]),
    at(crate::tools::SHIELD, 1, station::ALLOY_FORGE, &[n(STAINLESS, 2), n(crate::voxel::block::PLANKS, 2)]),
    at(520, 1, station::SUPERALLOY, &[n(ALLOY_CHASSIS, 1), n(TITANIUM_ALLOY, 2), n(crate::tools::CRYSTAL, 2)]),
    at(521, 1, station::SUPERALLOY, &[n(ALLOY_CHASSIS, 1), n(TITANIUM_ALLOY, 1), n(crate::tools::CRYSTAL, 1)]),
    at(522, 1, station::SUPERALLOY, &[n(ALLOY_CHASSIS, 1), n(TITANIUM_ALLOY, 2), n(crate::tools::CRYSTAL, 3)]),
    at(523, 1, station::SUPERALLOY, &[n(ALLOY_CHASSIS, 1), n(TITANIUM_ALLOY, 1), n(crate::tools::CRYSTAL, 2)]),
    at(515, 1, station::ASSEMBLER, &[n(crate::tools::BRONZE_INGOT, 1), n(crate::voxel::block::PLANKS, 2)]),
    at(516, 1, station::SUPERALLOY, &[n(ALLOY_CHASSIS, 1), n(TITANIUM_ALLOY, 1), n(crate::tools::CRYSTAL, 1)]),
    at(525, 1, station::SUPERALLOY, &[n(520, 1), n(SUPERALLOY, 3), n(CARBON_COMPOSITE, 1)]),
    at(526, 1, station::SUPERALLOY, &[n(521, 1), n(SUPERALLOY, 2), n(CARBON_COMPOSITE, 1)]),
    at(527, 1, station::SUPERALLOY, &[n(522, 1), n(SUPERALLOY, 3), n(CARBON_COMPOSITE, 1)]),
    at(528, 1, station::SUPERALLOY, &[n(523, 1), n(SUPERALLOY, 3), n(CARBON_COMPOSITE, 1)]),
    at(529, 1, station::SUPERALLOY, &[n(516, 1), n(SUPERALLOY, 2), n(CARBON_COMPOSITE, 2)]),
    at(573, 1, station::MASTER, &[n(525, 1), n(EXOTIC_COMPOSITE, 2), n(PGM_SUPERALLOY, 1)]),
    at(574, 1, station::MASTER, &[n(526, 1), n(EXOTIC_COMPOSITE, 2), n(PGM_SUPERALLOY, 1)]),
    at(575, 1, station::MASTER, &[n(527, 1), n(EXOTIC_COMPOSITE, 2), n(PGM_SUPERALLOY, 1)]),
    at(576, 1, station::MASTER, &[n(528, 1), n(EXOTIC_COMPOSITE, 2), n(PGM_SUPERALLOY, 1)]),
    at(577, 1, station::MASTER, &[n(529, 1), n(EXOTIC_COMPOSITE, 2), n(PGM_SUPERALLOY, 1)]),
    // —— Helper drone: each core is built around the previous one ——
    at(536, 1, station::ELECTRONICS, &[n(ALLOY_CHASSIS, 1), n(ELECTRIC_MOTOR, 2), n(CIRCUIT_BOARD, 1), n(LITHIUM_BATTERY, 1)]),
    at(537, 1, station::ELECTRONICS, &[n(536, 1), n(OPTICAL_GLASS, 2), n(LITHIUM_BATTERY, 1)]),
    at(538, 1, station::ELECTRONICS, &[n(537, 1), n(TITANIUM_ALLOY, 3), n(ELECTRIC_MOTOR, 2)]),
    at(539, 1, station::ELECTRONICS, &[n(538, 1), n(SPECTRO_SENSOR, 1), n(PRECISION_CIRCUIT, 1)]),
    at(crate::tools::BLASTER, 1, station::ELECTRONICS, &[n(CIRCUIT_BOARD, 2), n(LITHIUM_BATTERY, 1), n(COPPER_COIL, 2), n(TITANIUM_ALLOY, 1)]),
    // —— Suit parts (Estação de Trajes) ——
    at(300, 1, station::SUIT_GEAR, &[n(AL_MG_ALLOY, 2), n(EPOXY, 1), n(crate::voxel::block::GLASS, 1), n(SEALED_VALVES, 1)]),
    // —— Mark suits (P4): the chest piece; the old thermal suit (301) is
    // no longer made and counts as Mark I in old saves. ——
    at(crate::equipment::MARK_BASE, 1, station::ASSEMBLER, &[n(FILAMENT, 3), n(400, 4)]),
    at(crate::equipment::MARK_BASE + 1, 1, station::SUIT_GEAR, &[n(AL_MG_ALLOY, 3), n(EPOXY, 2), n(SEALED_VALVES, 1)]),
    at(crate::equipment::MARK_BASE + 2, 1, station::SUIT_GEAR, &[n(TITANIUM_ALLOY, 3), n(REFRACTORY, 2), n(SEALED_VALVES, 2), n(LITHIUM_BATTERY, 1)]),
    at(crate::equipment::MARK_BASE + 3, 1, station::SUIT_GEAR, &[n(SUPERALLOY, 2), n(CARBON_COMPOSITE, 2), n(PRESSURE_MODULE, 1), n(THERMAL_FILAMENT, 2)]),
    at(crate::equipment::MARK_BASE + 4, 1, station::SUIT_GEAR, &[n(RAD_SHIELDING, 3), n(SUPERCONDUCTOR, 1), n(POWER_CORE, 1), n(CARBON_COMPOSITE, 2)]),
    at(crate::equipment::MARK_BASE + 5, 1, station::MASTER, &[n(PGM_SUPERALLOY, 2), n(EXOTIC_COMPOSITE, 2), n(POWER_CORE, 1)]),
    at(302, 1, station::SUIT_GEAR, &[n(TITANIUM_ALLOY, 2), n(ELECTRIC_MOTOR, 2)]),
    at(303, 1, station::SUIT_GEAR, &[n(STAINLESS, 2), n(MAGNET, 1)]),
    at(304, 1, station::SUIT_GEAR, &[n(TITANIUM_ALLOY, 2), n(LITHIUM_BATTERY, 2), n(SEALED_VALVES, 2)]),
    at(305, 1, station::SUIT_GEAR, &[n(REFRACTORY, 2), n(SEALED_VALVES, 2), n(THERMAL_FILAMENT, 2)]),
    at(306, 1, station::SUIT_GEAR, &[n(RAD_SHIELDING, 3), n(EPOXY, 1)]),
    at(307, 1, station::SUIT_GEAR, &[n(SPECTRO_SENSOR, 1), n(CIRCUIT_BOARD, 1), n(AL_MG_ALLOY, 1)]),
    at(308, 1, station::SUIT_GEAR, &[n(POWER_CORE, 1), n(SUPERCONDUCTING_COIL, 1), n(SUPERALLOY, 2)]),
    // —— Field path: the first steel pickaxe without the mothership. Costs
    // more iron than the printed parts, so the ship stays the cheaper route. ——
    at(BENCH_FRAME, 1, station::BACKPACK, &[n(crate::tools::IRON_INGOT, 2), n(crate::voxel::block::PLANKS, 2)]),
    at(TOOL_HOUSING, 1, station::BACKPACK, &[n(crate::tools::IRON_INGOT, 1), n(crate::voxel::block::PLANKS, 1)]),
    at(crate::voxel::block::FORGE, 1, station::ASSEMBLER, &[n(BENCH_FRAME, 2), n(crate::tools::IRON_INGOT, 6), crate::crafting::any_of(Family::Rock, 4)]),
    at(510, 1, station::ALLOY_FORGE, &[n(TOOL_HOUSING, 1), n(crate::tools::IRON_INGOT, 3)]),
];

/// Results whose old recipes (ingot-only, in `crafting.rs`) were replaced
/// by [`BENCH_RECIPES`].
#[cfg(test)]
pub fn replaced(result: u16) -> bool {
    BENCH_RECIPES.iter().any(|r| r.result == result)
}

/// Geochemical host of a block for extraction. Geology rocks, ice, regolith
/// and iron ore are mapped by `geochemistry`; ores, v8 resources and biome
/// surfaces are mapped here.
pub fn host_of(block: u16) -> Option<Host> {
    if let Some(host) = Host::of_block(block) {
        return Some(host);
    }
    use crate::universe::biome::{Biome, BiomeClass};
    Some(match block {
        crate::voxel::block::COAL_ORE | 21 | 293 => Host::Uraniferous,
        7 | 9 => Host::HydrothermalSulfide,
        8 => Host::Granitic,
        11 | 294 | 295 => Host::Granitic,
        296 => Host::Carbonate,
        297 | 292 => Host::HydrothermalSulfide,
        298 => Host::Uraniferous,
        299 => Host::Chondrite,
        22 => Host::Laterite,
        27 => Host::Uraniferous,
        _ => match Biome::from_surface_id(block)?.class() {
            BiomeClass::VolcanicWorld | BiomeClass::TidalLockedWorld | BiomeClass::DenseAtmosphereWorld => {
                Host::Basaltic
            }
            BiomeClass::MetallicWorld => Host::Chondrite,
            BiomeClass::HyperAridWorld => Host::Sandstone,
            BiomeClass::OceanIceWorld | BiomeClass::CryoVolatileWorld => Host::GlacialIce,
            BiomeClass::HydrocarbonWorld | BiomeClass::RadiationWorld => Host::Uraniferous,
            BiomeClass::ExoticBiosphere => Host::Laterite,
        },
    })
}

/// Ores carry their metal explicitly on top of the host rock's chemistry.
fn ore_bonus(block: u16) -> &'static [(u8, f64)] {
    match block {
        crate::voxel::block::COAL_ORE => &[(6, 3.0)],
        7 => &[(29, 2.0), (16, 0.6)],
        8 => &[(50, 2.0)],
        9 => &[(79, 1.2), (47, 0.6), (29, 0.3)],
        11 => &[(14, 1.5), (3, 0.3), (5, 0.2)],
        20 => &[(26, 1.5), (28, 0.4)],
        294 | 295 => &[(14, 2.5)],
        296 => &[(9, 1.5), (20, 1.0)],
        297 => &[(83, 2.0)],
        // Helium is what decaying uranium leaves, and the crystal keeps it.
        298 => &[(92, 0.8), (90, 0.8), (14, 1.0), (2, 0.3)],
        299 => &[(25, 2.0), (28, 0.5), (27, 0.4), (29, 0.3)],
        _ => &[],
    }
}

/// Chance of each element item when `block` is mined, before the draw.
fn weights(block: u16, depth_m: f64, planet_seed: u64, p: Vec3d) -> Vec<(u16, f64)> {
    let Some(host) = host_of(block) else {
        return Vec::new();
    };
    let geo = Geophysics::of_planet(planet_seed);
    let mut weights: Vec<(u16, f64)> = geochemistry::assay_host(host, depth_m.max(0.0), &geo, planet_seed, p)
        .map(|a| a.yields)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(z, f)| Some((element_item(z)?, f.powf(0.55))))
        .collect();
    for &(z, w) in ore_bonus(block) {
        if let Some(id) = element_item(z) {
            match weights.iter_mut().find(|(i, _)| *i == id) {
                Some(entry) => entry.1 += w,
                None => weights.push((id, w)),
            }
        }
    }
    weights
}

/// Share of each element item in what `block` gives on a planet, near the
/// surface: what the route and the planetary sensor tell the player.
pub fn shares(block: u16, planet_seed: u64) -> Vec<(u16, f64)> {
    let weights = weights(block, 8.0, planet_seed, Vec3d::new(4.0e6, 0.0, 0.0));
    let total: f64 = weights.iter().map(|w| w.1).sum();
    weights.into_iter().filter(|_| total > 0.0).map(|(id, w)| (id, w / total)).collect()
}

/// The most common useful elements of a planet, over its natural rocks.
pub fn common_elements(planet_seed: u64) -> Vec<(u16, f64)> {
    let mut sum: Vec<(u16, f64)> = Vec::new();
    for (id, share) in (278..=293).flat_map(|rock| shares(rock, planet_seed)) {
        match sum.iter_mut().find(|(i, _)| *i == id) {
            Some(entry) => entry.1 += share / 16.0,
            None => sum.push((id, share / 16.0)),
        }
    }
    sum.sort_by(|a, b| b.1.total_cmp(&a.1));
    sum
}

/// Element items released by mining `block` at `p` (planet-local metres,
/// `depth_m` below the surface). Deterministic in `roll`. Two to three units
/// are drawn from the assay, weighted by `fraction^0.55` so trace elements
/// (lithium in granite, platinoids in chondrite) turn up now and then.
pub fn extract(block: u16, depth_m: f64, planet_seed: u64, p: Vec3d, roll: u64) -> Vec<u16> {
    let weights = weights(block, depth_m, planet_seed, p);
    let total: f64 = weights.iter().map(|(_, w)| w).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let draws = 2 + (mix64(roll ^ 0xD4A3) % 2) as usize;
    (0..draws)
        .filter_map(|k| {
            let mut pick = unit_float(mix64(roll ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9))) * total;
            weights.iter().find_map(|(id, w)| {
                if pick < *w {
                    Some(*id)
                } else {
                    pick -= w;
                    None
                }
            })
        })
        .collect()
}

/// Is this one of the blocks that carry a metal of their own?
pub fn is_ore(block: u16) -> bool {
    !ore_bonus(block).is_empty()
}

/// Chance of each unit mined from `block`, ten metres down, being `item`.
pub fn share(block: u16, item: u16, planet_seed: u64) -> Option<f64> {
    let weights = weights(block, 10.0, planet_seed, Vec3d::new(0.0, 0.0, 0.0));
    let total: f64 = weights.iter().map(|(_, w)| w).sum();
    Some(weights.iter().find(|w| w.0 == item)?.1 / total)
}

/// "Ferro (Fe)"-style label for an element item.
pub fn element_name(item: u16) -> Option<String> {
    let z = element_of(item)?;
    let e = geochemistry::element(z)?;
    Some(format!("{} ({})", e.name, e.symbol))
}

/// Tooltip line: what a block is made of on this planet (top 4 elements).
pub fn composition_hint(block: u16, planet_seed: u64) -> Option<String> {
    let host = host_of(block)?;
    let geo = Geophysics::of_planet(planet_seed);
    let assay = geochemistry::assay_host(host, 2.0, &geo, planet_seed, Vec3d::new(0.0, 0.0, 0.0))?;
    let top: Vec<String> = assay
        .yields
        .iter()
        .filter(|(z, _)| element_item(*z).is_some())
        .take(4)
        .filter_map(|(z, f)| Some(format!("{} {:.0}%", geochemistry::element(*z)?.symbol, f * 100.0)))
        .collect();
    (!top.is_empty()).then(|| format!("Contém: {}", top.join(" · ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_ids_are_unique_contiguous_and_named() {
        for (i, z) in ELEMENTS.iter().enumerate() {
            let id = ELEMENT_BASE + i as u16;
            assert_eq!(element_item(*z), Some(id));
            assert_eq!(element_of(id), Some(*z));
            assert!(element_name(id).is_some(), "element {z} missing from geochemistry");
        }
        assert!(ELEMENT_LAST < COMPONENT_FIRST && COMPONENT_LAST < 400, "id ranges must not overlap");
        let mut zs = ELEMENTS.to_vec();
        zs.sort_unstable();
        zs.dedup();
        assert_eq!(zs.len(), ELEMENTS.len());
    }

    #[test]
    fn mining_yields_real_chemistry() {
        let seed = 0xA378_0100_0000_0042;
        let p = Vec3d::new(4.0e6, 0.0, 0.0);
        let count = |block: u16, z: u8| {
            (0..400u64)
                .flat_map(|r| extract(block, 3.0, seed, p, r))
                .filter(|id| *id == element_item(z).unwrap())
                .count()
        };
        // Iron ore gives iron, copper ore copper, basalt silicon and iron.
        assert!(count(20, 26) > 300, "iron ore");
        assert!(count(7, 29) > 250, "copper ore");
        assert!(count(1, 14) > 50 && count(1, 26) > 30, "basalt");
        // A plain block (planks) yields nothing.
        assert!(extract(crate::voxel::block::PLANKS, 1.0, seed, p, 7).is_empty());
        // Deterministic per roll.
        assert_eq!(extract(1, 3.0, seed, p, 99), extract(1, 3.0, seed, p, 99));
    }

    #[test]
    fn every_element_the_printer_needs_can_be_mined_somewhere() {
        use std::collections::HashMap;
        // Every block that has a geochemical host: rocks, ores, ice, v8 resources.
        let blocks: Vec<u16> = (1..300u16).filter(|b| host_of(*b).is_some()).collect();
        // A spread of real v8 planets (temperature, hydrosphere, metallicity vary).
        let seeds: Vec<u64> = (0..60u64)
            .flat_map(|s| {
                crate::universe::star_system::StarSystem::generate_version(mix64(s ^ 0xE7), 8, false).planets
            })
            .filter(|p| p.landable())
            .map(|p| p.seed)
            .take(40)
            .collect();
        let mut sources: HashMap<u16, (u16, usize)> = HashMap::new();
        for &block in &blocks {
            for &seed in &seeds {
                for r in 0..30u64 {
                    for id in extract(block, 20.0, seed, Vec3d::new(4.0e6, 0.0, 0.0), r ^ seed) {
                        let entry = sources.entry(id).or_insert((block, 0));
                        entry.1 += 1;
                    }
                }
            }
        }
        for recipe in PRINTER_RECIPES {
            for ingredient in recipe.ingredients {
                if let Some(z) = element_of(ingredient.exact) {
                    assert!(
                        sources.contains_key(&ingredient.exact),
                        "printer needs {} (Z={z}) for {} but no block ever yields it",
                        element_name(ingredient.exact).unwrap(),
                        component(recipe.result).map_or("?", |c| c.1)
                    );
                }
            }
        }
    }

    #[test]
    fn every_printer_recipe_is_reachable_from_elements() {
        // Ingredients are elements, earlier components, or common blocks.
        for recipe in PRINTER_RECIPES {
            for ingredient in recipe.ingredients {
                if ingredient.exact != 0 {
                    let id = ingredient.exact;
                    let earlier = PRINTER_RECIPES
                        .iter()
                        .any(|r| r.result == id && r.tier <= recipe.tier);
                    assert!(
                        element_of(id).is_some() || earlier || id == crate::voxel::block::GLASS,
                        "recipe {} needs unreachable {id}",
                        recipe.result
                    );
                }
            }
        }
        // Each Mk tier has a head that unlocks the next.
        for mk in 1..=3u8 {
            assert!(PRINTER_RECIPES
                .iter()
                .any(|r| r.tier == printer_tier(mk) && head_upgrade(r.result) == Some(mk + 1)));
        }
    }
}

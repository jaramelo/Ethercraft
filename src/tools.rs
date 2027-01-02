//! Tools, mining rules and food. Item ids 500.. are non-placeable goods.
use crate::{
    crafting::{family_of, Family},
    voxel::block::{CHEST, COAL_ORE, COPPER_ORE, CRYSTAL_ORE, FURNACE, GOLD_ORE, TIN_ORE},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Pick,
    Shovel,
    Axe,
    Sword,
    Blaster,
    Shield,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tool {
    pub kind: ToolKind,
    pub level: u8,
    pub speed: f64,
    pub durability: u16,
}

pub const COAL_LUMP: u16 = 530;
pub const COPPER_LUMP: u16 = 531;
pub const TIN_LUMP: u16 = 532;
pub const GOLD_LUMP: u16 = 533;
pub const IRON_LUMP: u16 = 534;
pub const CRYSTAL: u16 = 535;
pub const IRON_INGOT: u16 = 540;
pub const COPPER_INGOT: u16 = 541;
pub const TIN_INGOT: u16 = 542;
pub const GOLD_INGOT: u16 = 543;
pub const BRONZE_INGOT: u16 = 544;
/// Tree sapling: planted on soil, it grows into a log-and-leaves tree.
pub const SAPLING: u16 = 586;
pub const FRUIT: u16 = 550;
pub const MUSHROOM: u16 = 551;
pub const ROAST: u16 = 552;
pub const RATION: u16 = 553;
pub const MILK: u16 = 556;
pub const MEAT: u16 = 557;
pub const COOKED_MEAT: u16 = 558;
pub const ENERGY_CELL: u16 = 559;
/// Melted, boiled ice: feed for electrolysis.
pub const WATER: u16 = 563;
/// Pressurised oxygen for the suit, made by electrolysis when it is full.
pub const O2_CANISTER: u16 = 564;
/// Portable electrolysis cell: water + suit battery → oxygen.
pub const ELECTROLYZER: u16 = 565;
/// Field trauma dressing: restores 35 HP immediately when wounded.
pub const MEDKIT: u16 = 566;
/// Hand-held ore detector (see `game::ore_detector`).
pub const ORE_DETECTOR: u16 = 571;
/// Climbing kit: grips a vertical wall while forward is held.
pub const CLIMBING_GEAR: u16 = 572;
/// Roasted native avian egg: high-protein cooked ration.
pub const COOKED_EGG: u16 = 567;
/// Radioisotope battery pack: restores +50% suit battery or burns hot in a furnace.
pub const RTG_CELL: u16 = 568;
/// Native egg laid by domesticated avian fauna.
pub const EGG: u16 = 569;
/// Suit battery spent per litre of water split (2 H₂O → 2 H₂ + O₂).
pub const ELECTROLYSIS_BATTERY: f64 = 8.0;
/// Oxygen percentage restored by one water ration or one canister.
pub const ELECTROLYSIS_OXYGEN: f64 = 25.0;
pub const BLASTER: u16 = 504;
pub const STEEL_SPEAR: u16 = 514;
pub const SHIELD: u16 = 524;
pub const BLASTER_RANGE_M: f64 = 28.0;
pub const BLASTER_DAMAGE: f64 = 9.0;
pub const MELEE_REACH_M: f64 = 3.4;

/// Every non-placeable good with its display name and category.
/// Vesper's synthetic humanoid body: use it to switch her form.
pub const VESPER_BODY: u16 = 930;
/// Farm goods: honey from hives, beeswax, wool from tamed mammals.
pub const HONEY: u16 = 931;
pub const WAX: u16 = 932;
pub const WOOL: u16 = 933;

/// Helper drone cores, Mk I to IV (see `game::drone`).
pub const DRONE_FIRST: u16 = 536;
pub const DRONE_LAST: u16 = 539;

pub const GOODS: [(u16, &str, &str); 76] = [
    (515, "Lança de bronze", "Armas"),
    (516, "Lança de cristal", "Armas"),
    (525, "Picareta de superliga Atlas", "Ferramentas"),
    (526, "Pá de superliga Atlas", "Ferramentas"),
    (527, "Machado de superliga Atlas", "Ferramentas"),
    (528, "Espada de superliga Atlas", "Armas"),
    (529, "Lança de superliga Atlas", "Armas"),
    (573, "Picareta exótica Horizonte", "Ferramentas"),
    (574, "Pá exótica Horizonte", "Ferramentas"),
    (575, "Machado exótico Horizonte", "Ferramentas"),
    (576, "Espada exótica Horizonte", "Armas"),
    (577, "Lança exótica Horizonte", "Armas"),
    (DRONE_FIRST, "Drone auxiliar Mk I", "Companheira"),
    (DRONE_FIRST + 1, "Drone auxiliar Mk II", "Companheira"),
    (DRONE_FIRST + 2, "Drone auxiliar Mk III", "Companheira"),
    (DRONE_LAST, "Drone auxiliar Mk IV", "Companheira"),
    (VESPER_BODY, "Corpo sintético da Vesper", "Companheira"),
    (HONEY, "Mel", "Comida"),
    (WAX, "Cera de abelha", "Recursos"),
    (WOOL, "Lã", "Recursos"),
    (505, "Picareta de bronze", "Ferramentas"),
    (506, "Pá de bronze", "Ferramentas"),
    (507, "Machado de bronze", "Ferramentas"),
    (508, "Espada de bronze", "Armas"),
    (509, "Lança de pedra", "Armas"),
    (STEEL_SPEAR, "Lança de aço", "Armas"),
    (SHIELD, "Escudo compósito", "Armas"),
    (
        crate::codices::RELIC_TUBAL_BLADE,
        "Lâmina de Tubal-Caim",
        "Relíquias",
    ),
    (
        crate::codices::RELIC_GOPHER_TABLET,
        "Tábua de Gofer Antediluviana",
        "Relíquias",
    ),
    (
        crate::codices::RELIC_ENOCH_ASTROLABE,
        "Astrolábio de Enoque",
        "Relíquias",
    ),
    (
        crate::codices::RELIC_MANNA_AMPHORA,
        "Ânfora Selada do Maná",
        "Relíquias",
    ),
    (521, "Pá de cristal", "Ferramentas"),
    (522, "Machado de cristal", "Ferramentas"),
    (WATER, "Água destilada", "Recursos"),
    (O2_CANISTER, "Cilindro de O₂", "Sobrevivência"),
    (ELECTROLYZER, "Célula de eletrólise", "Sobrevivência"),
    (MEDKIT, "Kit médico de campo", "Sobrevivência"),
    (ORE_DETECTOR, "Detector de minério", "Ferramentas"),
    (CLIMBING_GEAR, "Kit de escalada", "Ferramentas"),
    (RTG_CELL, "Célula de radioisótopo", "Sobrevivência"),
    (EGG, "Ovo nativo", "Comida"),
    (COOKED_EGG, "Ovo assado", "Comida"),
    (503, "Espada de pedra", "Armas"),
    (513, "Espada de aço", "Armas"),
    (523, "Espada de cristal", "Armas"),
    (BLASTER, "Disparador de energia", "Armas"),
    (ENERGY_CELL, "Célula de energia", "Armas"),
    (MEAT, "Carne crua", "Comida"),
    (COOKED_MEAT, "Carne assada", "Comida"),
    (500, "Picareta de pedra", "Ferramentas"),
    (501, "Pá de pedra", "Ferramentas"),
    (502, "Machado de pedra", "Ferramentas"),
    (510, "Picareta de aço", "Ferramentas"),
    (511, "Pá de aço", "Ferramentas"),
    (512, "Machado de aço", "Ferramentas"),
    (520, "Picareta de cristal", "Ferramentas"),
    (COAL_LUMP, "Carvão", "Recursos"),
    (COPPER_LUMP, "Cobre bruto", "Recursos"),
    (TIN_LUMP, "Estanho bruto", "Recursos"),
    (GOLD_LUMP, "Ouro bruto", "Recursos"),
    (IRON_LUMP, "Ferro bruto", "Recursos"),
    (CRYSTAL, "Cristal lapidável", "Recursos"),
    (IRON_INGOT, "Lingote de aço", "Lingotes"),
    (COPPER_INGOT, "Lingote de cobre", "Lingotes"),
    (TIN_INGOT, "Lingote de estanho", "Lingotes"),
    (GOLD_INGOT, "Lingote de ouro", "Lingotes"),
    (BRONZE_INGOT, "Lingote de bronze", "Lingotes"),
    (FRUIT, "Fruto nativo", "Comida"),
    (MUSHROOM, "Cogumelo comestível", "Comida"),
    (ROAST, "Fruto assado", "Comida"),
    (RATION, "Ração de bordo", "Comida"),
    (MILK, "Leite nativo", "Comida"),
    (560, "Estimulante", "Poções"),
    (561, "Foco", "Poções"),
    (562, "Antitóxico", "Poções"),
    (570, "Núcleo Estelar", "Objetivo"),
];

pub fn tool(id: u16) -> Option<Tool> {
    if crate::compendium::in_range(id) {
        return crate::compendium::tool(id);
    }
    let (kind, level, speed, durability) = match id {
        500 => (ToolKind::Pick, 1, 2.5, 130),
        501 => (ToolKind::Shovel, 1, 2.5, 130),
        502 => (ToolKind::Axe, 1, 2.5, 130),
        505 => (ToolKind::Pick, 2, 3.8, 280),
        506 => (ToolKind::Shovel, 2, 3.8, 280),
        507 => (ToolKind::Axe, 2, 3.8, 280),
        508 => (ToolKind::Sword, 2, 1.0, 240),
        509 => (ToolKind::Sword, 1, 1.0, 100),
        510 => (ToolKind::Pick, 2, 5.0, 500),
        511 => (ToolKind::Shovel, 2, 5.0, 500),
        512 => (ToolKind::Axe, 2, 5.0, 500),
        520 => (ToolKind::Pick, 3, 9.0, 1500),
        521 => (ToolKind::Shovel, 3, 9.0, 1500),
        522 => (ToolKind::Axe, 3, 9.0, 1500),
        503 => (ToolKind::Sword, 1, 1.0, 120),
        513 => (ToolKind::Sword, 2, 1.0, 400),
        STEEL_SPEAR => (ToolKind::Sword, 2, 1.0, 360),
        523 => (ToolKind::Sword, 3, 1.0, 1200),
        crate::codices::RELIC_TUBAL_BLADE => (ToolKind::Sword, 3, 1.0, 2400),
        515 => (ToolKind::Sword, 2, 1.0, 220),
        516 => (ToolKind::Sword, 3, 1.0, 1000),
        525 => (ToolKind::Pick, 4, 12.0, 2400),
        526 => (ToolKind::Shovel, 4, 12.0, 2400),
        527 => (ToolKind::Axe, 4, 12.0, 2400),
        528 => (ToolKind::Sword, 4, 1.0, 2000),
        529 => (ToolKind::Sword, 4, 1.0, 1800),
        573 => (ToolKind::Pick, 5, 16.0, 4000),
        574 => (ToolKind::Shovel, 5, 16.0, 4000),
        575 => (ToolKind::Axe, 5, 16.0, 4000),
        576 => (ToolKind::Sword, 5, 1.0, 3400),
        577 => (ToolKind::Sword, 5, 1.0, 3000),
        SHIELD => (ToolKind::Shield, 2, 1.0, 480),
        BLASTER => (ToolKind::Blaster, 2, 1.0, 600),
        _ => return None,
    };
    Some(Tool {
        kind,
        level,
        speed,
        durability,
    })
}

/// Mark I to VI of a pick, shovel, axe, sword or spear; 0 for anything else.
pub const fn mark(id: u16) -> u8 {
    match id {
        500..=503 | 509 => 1,
        505..=508 | 515 => 2,
        510..=514 => 3,
        516 | 520..=523 | crate::codices::RELIC_TUBAL_BLADE => 4,
        525..=529 => 5,
        573..=577 => 6,
        _ => 0,
    }
}

pub const fn is_spear(id: u16) -> bool {
    matches!(id, 509 | STEEL_SPEAR | 515 | 516 | 529 | 577)
}

/// Seconds after raising the guard that still count as a parry.
pub fn parry_window(id: u16) -> f64 {
    0.35 + 0.05 * f64::from(mark(id).saturating_sub(1))
}

/// Melee damage of a held item; bare hands still hurt a little.
pub fn melee_damage(id: u16) -> f64 {
    if let Some((damage, ..)) = crate::compendium::melee(id) {
        return damage;
    }
    match id {
        503 => 5.0,
        502 => 4.0,
        507 | 509 => 5.0,
        508 | 512 => 6.0,
        522 | STEEL_SPEAR => 9.0,
        513 => 8.0,
        523 => 13.0,
        crate::codices::RELIC_TUBAL_BLADE => 15.0,
        515 => 6.5,
        516 => 12.0,
        527 => 11.0,
        528 => 17.0,
        529 => 15.0,
        575 => 13.0,
        576 => 21.0,
        577 => 20.0,
        SHIELD => 4.0,
        // Picks and shovels hit by tier, like Minecraft's tools.
        500 => 3.0,
        501 => 2.5,
        505 | 510 => 4.0,
        506 | 511 => 3.5,
        520 => 5.0,
        521 => 4.5,
        525 | 526 => 6.0,
        573 | 574 => 7.0,
        _ => 2.0,
    }
}

pub fn melee_reach(id: u16) -> f64 {
    if let Some((_, reach, ..)) = crate::compendium::melee(id) {
        return reach;
    }
    match id {
        STEEL_SPEAR | 516 => 4.6,
        529 => 4.8,
        577 => 5.6,
        509 | 515 => 4.2,
        crate::codices::RELIC_TUBAL_BLADE => 4.0,
        _ => MELEE_REACH_M,
    }
}

pub fn attack_delay(id: u16) -> f64 {
    if let Some((_, _, delay, _)) = crate::compendium::melee(id) {
        return delay;
    }
    match id {
        509 | 515 => 0.85,
        _ if is_spear(id) => 0.75,
        _ => match tool(id).map(|t| t.kind) {
            Some(ToolKind::Axe) => 0.8,
            Some(ToolKind::Sword) => 0.55,
            Some(ToolKind::Shield) => 0.65,
            _ => 0.45,
        },
    }
}

pub fn material_color(id: u16) -> [f32; 3] {
    match id {
        505..=508 | 515 => [0.76, 0.48, 0.25],
        525..=529 => [0.93, 0.52, 0.26],
        573..=577 => [0.62, 0.36, 0.95],
        510..=514 => [0.69, 0.78, 0.82],
        516 | 520..=523 => [0.28, 0.82, 0.87],
        crate::codices::RELIC_TUBAL_BLADE => [0.88, 0.74, 0.36],
        SHIELD => [0.36, 0.52, 0.64],
        BLASTER => [0.30, 0.43, 0.52],
        _ if crate::arsenal::in_range(id) => crate::arsenal::color(id),
        _ if crate::compendium::in_range(id) => {
            let v = crate::core::seed::mix64(u64::from(id));
            [0, 8, 16].map(|s| 0.35 + (v >> s & 0xFF) as f32 / 255.0 * 0.55)
        }
        _ => [0.53, 0.55, 0.52],
    }
}

pub fn nutrition(id: u16) -> Option<f64> {
    if let Some(food) = crate::cuisine::nutrition(id) {
        return Some(food);
    }
    if let Some(food) = crate::crafts::nutrition(id).or_else(|| crate::orchard::nutrition(id)) {
        return Some(food);
    }
    Some(match id {
        FRUIT => 20.0,
        MUSHROOM => 12.0,
        HONEY => 30.0,
        ROAST => 45.0,
        RATION => 35.0,
        MILK => 25.0,
        EGG => 18.0,
        COOKED_EGG => 44.0,
        MEAT => 10.0,
        COOKED_MEAT => 50.0,
        crate::comfort::FISH => 8.0,
        crate::comfort::GRILLED_FISH => 42.0,
        _ => return None,
    })
}

pub fn best_tool_for(block: u16) -> ToolKind {
    if matches!(
        block,
        130..=132
            | 135
            | 136
            | 138
            | 139
            | crate::voxel::block::BED
            | crate::voxel::block::BOOKSHELF
    ) {
        return ToolKind::Axe;
    }
    match family_of(block) {
        Some(Family::Sediment | Family::Ice | Family::Carbon | Family::Organic) => {
            if matches!(block, COAL_ORE | 21) {
                ToolKind::Pick
            } else {
                ToolKind::Shovel
            }
        }
        _ => ToolKind::Pick,
    }
}

/// Pickaxe level a block needs to yield anything; rock works bare-handed so a
/// fresh astronaut can always make the first pick.
pub const fn required_level(block: u16) -> u8 {
    match block {
        COAL_ORE | COPPER_ORE | TIN_ORE | 20 => 1,
        GOLD_ORE | CRYSTAL_ORE | 2 | 3 => 2,
        _ => 0,
    }
}

pub fn mining_seconds(block: u16, held: Option<Tool>) -> f64 {
    let base = crate::voxel::interaction::hardness_seconds(block);
    let kind = best_tool_for(block);
    match held.filter(|t| t.kind == kind) {
        Some(t) => base / t.speed,
        None if kind == ToolKind::Pick => base * 2.0,
        None => base,
    }
}

/// What a mined block leaves behind, if the held tool is good enough.
pub fn loot(block: u16, held: Option<Tool>) -> Option<u16> {
    // Suspicious earth broken by force loses what it held.
    if block == crate::rendering::building_blocks::SUSPICIOUS {
        return None;
    }
    let need = required_level(block);
    if need > 0 && !held.is_some_and(|t| t.kind == ToolKind::Pick && t.level >= need) {
        return None;
    }
    Some(match block {
        COAL_ORE => COAL_LUMP,
        COPPER_ORE => COPPER_LUMP,
        TIN_ORE => TIN_LUMP,
        GOLD_ORE => GOLD_LUMP,
        20 => IRON_LUMP,
        CRYSTAL_ORE => CRYSTAL,
        grass if crate::simulation::turf::is_grass(grass) => crate::simulation::turf::soil_of(grass),
        _ => block,
    })
}

pub fn is_station(block: u16) -> bool {
    crate::compendium::bench(block) > 0
        || matches!(
        block,
        FURNACE
            | CHEST
            | crate::voxel::block::FUNNEL
            | crate::voxel::block::WORKBENCH
            | crate::voxel::block::FORGE
            | crate::fabrication::BENCH_FIRST..=crate::fabrication::BENCH_LAST
            | crate::rendering::building_blocks::ARTISAN_BENCH
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bronze_and_crystal_sets_are_complete_and_spear_trades_speed_for_reach() {
        for id in [505, 506, 507, 508, 509, 521, 522] {
            assert!(tool(id).is_some());
            assert_eq!(crate::items::max_stack(id), 1);
        }
        assert!(tool(500).unwrap().speed < tool(505).unwrap().speed);
        assert!(tool(505).unwrap().speed < tool(510).unwrap().speed);
        assert!(melee_reach(509) > melee_reach(503));
        assert!(attack_delay(509) > attack_delay(503));
        assert_eq!(best_tool_for(crate::voxel::block::WORKBENCH), ToolKind::Axe);
    }

    #[test]
    fn every_mark_has_a_full_set_and_beats_the_previous_one() {
        let sets = [
            [500, 501, 502, 503, 509],
            [505, 506, 507, 508, 515],
            [510, 511, 512, 513, STEEL_SPEAR],
            [520, 521, 522, 523, 516],
            [525, 526, 527, 528, 529],
            [573, 574, 575, 576, 577],
        ];
        for (i, set) in sets.iter().enumerate() {
            for (slot, id) in set.iter().enumerate() {
                assert_eq!(usize::from(mark(*id)), i + 1, "{id}");
                assert!(crate::crafting::repair_material(*id).is_some());
                assert_eq!(is_spear(*id), slot == 4);
                if i > 0 {
                    let (old, new) = (sets[i - 1][slot], *id);
                    assert!(tool(new).unwrap().speed > tool(old).unwrap().speed || melee_damage(new) > melee_damage(old));
                }
            }
        }
        assert!(parry_window(576) > parry_window(513) && parry_window(513) > parry_window(503));
    }

    #[test]
    fn matching_tools_are_faster_and_better_tiers_faster_still() {
        let (stone, steel) = (tool(500), tool(510));
        let hand = mining_seconds(1, None);
        assert!(mining_seconds(1, stone) < hand);
        assert!(mining_seconds(1, steel) < mining_seconds(1, stone));
        // An axe does nothing special for rock.
        assert_eq!(mining_seconds(1, tool(502)), hand);
    }

    #[test]
    fn rock_drops_bare_handed_but_ores_need_the_right_pick() {
        assert_eq!(loot(1, None), Some(1));
        assert_eq!(loot(COAL_ORE, None), None);
        assert_eq!(loot(COAL_ORE, tool(502)), None, "an axe is not a pick");
        assert_eq!(loot(COAL_ORE, tool(500)), Some(COAL_LUMP));
        assert_eq!(loot(20, tool(500)), Some(IRON_LUMP));
        assert_eq!(loot(GOLD_ORE, tool(500)), None);
        assert_eq!(loot(CRYSTAL_ORE, tool(510)), Some(CRYSTAL));
    }

    #[test]
    fn every_good_is_a_real_item() {
        for (id, _, _) in GOODS {
            assert_eq!(crate::items::definition(id).unwrap().id, id);
            assert!(!crate::items::is_placeable(id));
        }
    }
}

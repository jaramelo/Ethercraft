//! One stable item ID for every registered placeable block (air is not an item).
use crate::{
    universe::biome::{Biome, CATALOG},
    voxel::block::Voxel,
};
pub const MAX_STACK: u16 = 64;
/// Elements, printed components and complex materials stack higher.
pub const SAMPLE_STACK: u16 = 256;
#[derive(Clone, Debug)]
pub struct ItemDef {
    pub id: u16,
    pub name: String,
    pub category: &'static str,
}
/// Harvested non-block resources, ids 400..; name and crafting family.
pub const HARVEST_BASE: u16 = 400;
pub const HARVEST: [(&str, crate::crafting::Family); 8] = [
    ("Fibra vegetal", crate::crafting::Family::Organic),
    ("Resina polimérica", crate::crafting::Family::Carbon),
    ("Esporos luminosos", crate::crafting::Family::Organic),
    ("Fragmento de cristal", crate::crafting::Family::Sediment),
    ("Sucata metálica natural", crate::crafting::Family::Metal),
    ("Lasca de gelo", crate::crafting::Family::Ice),
    ("Escória mineral", crate::crafting::Family::Rock),
    ("Isótopo cristalizado", crate::crafting::Family::Radioactive),
];

/// Only world blocks can be placed; suit parts and harvested goods cannot.
pub const fn is_placeable(id: u16) -> bool {
    (id != 0 && id < crate::universe::liquid::LIQUID_BASE)
        || (id >= 580 && id <= crate::tools::SAPLING)
        || (id >= 700 && id < 736)
        || (id >= 800 && id <= 808)
        // Hot-spring crusts and wonder minerals, and the building families.
        || (id >= 817 && id <= 847)
        || crate::rendering::building_blocks::in_range(id)
        || (id >= crate::fabrication::BENCH_FIRST && id <= crate::fabrication::BENCH_LAST)
}

pub const fn max_stack(id: u16) -> u16 {
    if crate::tools::tool(id).is_some()
        || matches!(
            id,
            crate::codices::RELIC_GOPHER_TABLET | crate::codices::RELIC_ENOCH_ASTROLABE | crate::tools::ORE_DETECTOR
        )
    {
        1
    } else if crate::inventory::is_sample(id) {
        SAMPLE_STACK
    } else {
        MAX_STACK
    }
}

pub fn definition(id: u16) -> Option<ItemDef> {
    if let Some(slot) = crate::universe::food_plants::seed_slot(id) {
        let s = crate::universe::food_plants::species(0, slot);
        return Some(ItemDef {
            id,
            name: format!(
                "Semente · {} · {}",
                s.taxon.genus,
                crate::universe::food_plants::CULTIVAR_NAMES[usize::from(s.cultivar)]
            ),
            category: "Cultivo",
        });
    }
    if let Some(c) = crate::codices::codex(id) {
        return Some(ItemDef {
            id,
            name: c.title.into(),
            category: "Livros",
        });
    }
    if let Some((_, name, category)) = crate::comfort::GOODS.iter().find(|g| g.0 == id) {
        return Some(ItemDef { id, name: (*name).into(), category });
    }
    if let Some((_, name, category)) = crate::archaeology::GOODS.iter().find(|g| g.0 == id) {
        return Some(ItemDef { id, name: (*name).into(), category });
    }
    if let Some((_, name, category)) = crate::crafts::GOODS.iter().find(|g| g.0 == id) {
        return Some(ItemDef { id, name: (*name).into(), category });
    }
    if let Some((_, name, category)) = crate::tools::GOODS.iter().find(|g| g.0 == id) {
        return Some(ItemDef {
            id,
            name: (*name).into(),
            category,
        });
    }
    if let Some(name) = crate::cuisine::name(id) {
        return Some(ItemDef {
            id,
            name,
            category: "Comida",
        });
    }
    if id == crate::tools::SAPLING {
        return Some(ItemDef {
            id,
            name: "Muda de árvore".into(),
            category: "Vegetacao",
        });
    }
    if id == crate::voxel::block::LAMP_ID {
        return Some(ItemDef {
            id,
            name: "Lanterna de Fósforo".into(),
            category: "Luz",
        });
    }
    if let Some(name) = crate::fabrication::element_name(id) {
        return Some(ItemDef {
            id,
            name,
            category: "Elementos",
        });
    }
    if let Some((_, name, _)) = crate::fabrication::component(id) {
        return Some(ItemDef {
            id,
            name: (*name).into(),
            category: "Componentes",
        });
    }
    if let Some((_, name, _)) = crate::fabrication::material(id) {
        return Some(ItemDef {
            id,
            name: (*name).into(),
            category: "Materiais",
        });
    }
    if let Some((_, _, name, _)) = crate::fabrication::bench(id) {
        return Some(ItemDef {
            id,
            name: (*name).into(),
            category: "Estacoes",
        });
    }
    if let Some(mark) = crate::equipment::suit_mark(id).filter(|_| id >= crate::equipment::MARK_BASE) {
        return Some(ItemDef {
            id,
            name: crate::equipment::MARKS[usize::from(mark)].0.into(),
            category: "Traje",
        });
    }
    if let Some(slot) = crate::equipment::slot_of(id) {
        return Some(ItemDef {
            id,
            name: crate::equipment::PIECES[slot].1.into(),
            category: "Traje",
        });
    }
    if let Some((name, _)) = id
        .checked_sub(HARVEST_BASE)
        .and_then(|i| HARVEST.get(usize::from(i)))
    {
        return Some(ItemDef {
            id,
            name: (*name).into(),
            category: "Coleta",
        });
    }
    if let Some(b) = Biome::from_surface_id(id) {
        return Some(ItemDef {
            id,
            name: b.name().into(),
            category: b.class().label(),
        });
    }
    if let Some(name) = crate::rendering::rock_blocks::name(id) {
        return Some(ItemDef {
            id,
            name: name.into(),
            category: "Rochas",
        });
    }
    if crate::rendering::building_blocks::in_range(id) {
        if let (Some(name), Some(category)) = (crate::rendering::building_blocks::name(id), crate::rendering::building_blocks::category(id)) {
            return Some(ItemDef { id, name: name.to_string(), category });
        }
    }
    if let Some(name) = crate::rendering::spring_blocks::name(id) {
        return Some(ItemDef {
            id,
            name: name.into(),
            category: "Fontes termais",
        });
    }
    let (name, category) = match id {
        1 => ("Basalto", "Rochas"),
        2 => ("Chapa de titanio", "Construcao"),
        3 => ("Aco", "Construcao"),
        20 => ("Minerio de ferro", "Minerios"),
        21 => ("Piche criogenico", "Substratos"),
        22 => ("Regolito ferrico", "Substratos"),
        23 => ("Gelo criogenico", "Substratos"),
        24 => ("Rocha vulcanica", "Substratos"),
        25 => ("Basalto estufado", "Substratos"),
        26 => ("Sedimento", "Substratos"),
        27 => ("Casca irradiada", "Substratos"),
        28 => ("Micelio compacto", "Substratos"),
        6 => ("Minerio de carvao", "Minerios"),
        7 => ("Minerio de cobre", "Minerios"),
        8 => ("Minerio de estanho", "Minerios"),
        9 => ("Minerio de ouro", "Minerios"),
        11 => ("Veio de cristal", "Minerios"),
        13 => ("Fornalha", "Estacoes"),
        15 => ("Semente nativa", "Agricultura"),
        16 => ("Interruptor", "Automacao"),
        17 => ("Fio de cobre", "Automacao"),
        19 => ("Lampada de sinal", "Automacao"),
        29 => ("Funil", "Automacao"),
        14 => ("Bau", "Estacoes"),
        130 => ("Tronco termal", "Vegetacao"),
        131 => ("Folhagem", "Vegetacao"),
        132 => ("Cipo fibroso", "Vegetacao"),
        133 => ("Musgo", "Vegetacao"),
        134 => ("Vidro", "Construcao"),
        135 => ("Tabuas", "Construcao"),
        136 => ("Cerca", "Construcao"),
        137 => ("Escada de pedra", "Construcao"),
        138 => ("Porta", "Construcao"),
        139 => ("Bancada de trabalho", "Estacoes"),
        800 => ("Forja de precisão", "Estacoes"),
        801 => ("Leito de abrigo", "Construcao"),
        802 => ("Biolâmpada de esporos", "Luz"),
        803 => ("Tecido Miogênico Quimera", "Biomassa"),
        804 => ("Matriz Óssea Calcificada", "Biomassa"),
        805 => ("Vitral Litúrgico", "Construcao"),
        806 => ("Bronze Litúrgico", "Construcao"),
        807 => ("Estante de Códices", "Estacoes"),
        808 => ("Âmbar de Seiva Colossal", "Luz"),
        _ => return None,
    };
    Some(ItemDef {
        id,
        name: name.into(),
        category,
    })
}
pub fn catalog() -> Vec<ItemDef> {
    let mut ids = vec![
        Voxel::BASALT.id,
        2,
        3,
        20,
        21,
        22,
        23,
        24,
        25,
        26,
        27,
        28,
        130,
        131,
        132,
        133,
        134,
        135,
        136,
        137,
        138,
    ];
    ids.extend(CATALOG.iter().map(|b| b.id));
    ids.push(crate::voxel::block::LAMP_ID);
    ids.extend([6, 7, 8, 9, 11, 13, 14, 15, 16, 17, 19, 29]);
    ids.extend(crate::tools::GOODS.iter().map(|g| g.0));
    ids.extend(crate::crafts::GOODS.iter().map(|g| g.0));
    ids.extend(crate::archaeology::GOODS.iter().map(|g| g.0));
    ids.extend(crate::comfort::GOODS.iter().map(|g| g.0));
    ids.extend(580..=crate::tools::SAPLING);
    ids.extend(700..736);
    ids.push(139);
    ids.extend(800..=808);
    ids.extend(
        crate::codices::BOOK_FIRST..crate::codices::BOOK_FIRST + crate::codices::BOOK_COUNT as u16,
    );
    ids.extend(crate::cuisine::all_ids());
    ids.extend(300..309);
    ids.extend(crate::rendering::rock_blocks::all_ids());
    ids.extend(crate::rendering::spring_blocks::all_ids());
    ids.extend(crate::rendering::building_blocks::all_ids());
    ids.extend(HARVEST_BASE..HARVEST_BASE + HARVEST.len() as u16);
    ids.extend(crate::fabrication::ELEMENT_BASE..=crate::fabrication::ELEMENT_LAST);
    ids.extend(crate::fabrication::COMPONENTS.iter().map(|c| c.0));
    ids.extend(crate::fabrication::MATERIALS.iter().map(|m| m.0));
    ids.extend(crate::fabrication::BENCH_FIRST..=crate::fabrication::BENCH_LAST);
    ids.extend(crate::equipment::MARK_BASE..=crate::equipment::MARK_LAST);
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter().filter_map(definition).collect()
}

/// Shared inventory/chest details: explain consequences before consuming or
/// crafting, using the same numbers as the simulation.
pub fn tooltip(stack: crate::inventory::Stack) -> String {
    if stack.count == 0 {
        return "Vazio".into();
    }
    let mut text = definition(stack.id).map_or_else(|| format!("Item {}", stack.id), |d| d.name);
    if let Some(food) = crate::tools::nutrition(stack.id) {
        text.push_str(&format!("\nAlimento: +{food:.0}/100"));
    }
    if let Some(dish) = crate::cuisine::dish(stack.id) {
        text.push_str(&format!("\nCura: +{:.0}/100", dish.healing));
        if let Some((effect, seconds)) = dish.effect {
            text.push_str(&format!(
                "\n{}: {seconds:.0} s",
                crate::progression::EFFECTS[effect]
            ));
        }
    }
    if let Some(tool) = crate::tools::tool(stack.id) {
        if tool.kind == crate::tools::ToolKind::Shield {
            text.push_str("\nDefesa ativa (botão direito): -75% dano · aparar perfeito em 0,35 s\nCom movimento lateral/recuo: executa esquiva curta.");
        } else {
            text.push_str(&format!("\nNível {} · mineração adequada ×{:.1}\nDano corpo a corpo: {:.0} · alcance {:.1} m · intervalo {:.2} s",
                tool.level, tool.speed, crate::tools::melee_damage(stack.id),
                crate::tools::melee_reach(stack.id), crate::tools::attack_delay(stack.id)));
        }
        text.push_str(&format!(
            "\nDurabilidade: {}/{}",
            tool.durability.saturating_sub(stack.wear),
            tool.durability
        ));
    }
    match stack.id {
        crate::tools::MEDKIT => text.push_str("\nUso (botão direito): restaura +35 de vida imediatamente."),
        crate::tools::ORE_DETECTOR => text.push_str("\nUso (botão direito): varre o terreno carregado em ~48 m e aponta o veio mais próximo no HUD (gasta 2% de bateria, recarga de 5 s).\nAgachado + botão direito: troca o minério (ferro, cobre, estanho, carvão)."),
        crate::tools::CLIMBING_GEAR => text.push_str("\nUso: mantenha o kit na mão e segure a frente contra uma parede para subir (gasta estamina; solta no topo)."),
        crate::tools::RTG_CELL => text.push_str("\nUso (botão direito): recarrega +50% da bateria do traje.\nNa fornalha: combustível limpo de 1950 K por 120 s."),
        crate::comfort::RECALL_FLARE => text.push_str("
Uso (botão direito) debaixo da terra: fique parado 2 s e suba à superfície logo acima.
Reutilizável; gasta 20% da bateria do traje."),
        crate::comfort::SLEEPING_BAG => text.push_str("
Uso (botão direito) à noite: dorme até o amanhecer em qualquer lugar.
Não muda o ponto de retorno; não funciona com criaturas hostis por perto."),
        crate::voxel::block::BED => text.push_str("\nEm abrigo coberto: registra ponto de retorno e descansa até o amanhecer."),
        crate::voxel::block::BIOLUM_LAMP => text.push_str("\nLuz viva (nível 15): sustenta estufas de vidro em mundos hostis ou escuros."),
        crate::voxel::block::BOOKSHELF => text.push_str("\nEstante de arquivo: clique direito para recuperar ou ler códices da diáspora."),
        crate::voxel::block::HEARTWOOD_AMBER => text.push_str("\nSeiva cristalizada luminosa (nível 13) colhida em Árvores Colossais."),
        _ => {}
    }
    if let Some(mark) = crate::equipment::suit_mark(stack.id) {
        text.push_str(&format!(
            "\n{}\nProteção Mark {mark}: protege até o nível {mark} de calor, frio, pressão, radiação e corrosão.\nAcima disso o ambiente fere aos poucos e drena a bateria.",
            crate::equipment::MARKS[usize::from(mark)].1
        ));
    }
    if let Some((_, _, description)) = crate::fabrication::material(stack.id) {
        text.push('\n');
        text.push_str(description);
    }
    if let Some((_, _, _, unlocks)) = crate::fabrication::bench(stack.id) {
        text.push_str(&format!("\nBancada: {unlocks}.\nColoque no chão e abra com o botão direito."));
    }
    if let Some((_, _, description)) = crate::fabrication::component(stack.id) {
        text.push('\n');
        text.push_str(description);
        if crate::fabrication::head_upgrade(stack.id).is_some() {
            text.push_str("\nInstala-se automaticamente na impressora ao ser impresso.");
        }
    }
    if let Some(z) = crate::fabrication::element_of(stack.id) {
        if let Some(e) = crate::universe::geochemistry::element(z) {
            text.push_str(&format!(
                "\nElemento {} · Z = {}\nMatéria-prima da impressora 3D da nave (Fab-Core).",
                e.symbol, e.z
            ));
        }
    }
    if let Some(c) = crate::codices::codex(stack.id) {
        text.push_str(&format!(
            "\n{}\nUso (botão direito): abre o leitor de páginas ({} páginas).",
            c.subtitle,
            c.pages.len()
        ));
    }
    if let Some(relic_info) = crate::codices::relic_tooltip(stack.id) {
        text.push('\n');
        text.push_str(relic_info);
    }
    if let Some(slot) = crate::universe::food_plants::seed_slot(stack.id) {
        let s = crate::universe::food_plants::species(0, slot);
        text.push_str(&format!("\nClima ideal: {:.0} °C · umidade {:.0}%\nTempo varia conforme planeta, clima e irrigação.",
            s.ideal_temperature - 273.15, s.ideal_moisture * 100.0));
    }
    text.push_str(&format!(
        "\nPeso: {:.1} kg",
        f64::from(stack.count) * crate::inventory::block_weight(stack.id)
    ));
    text
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tooltips_explain_food_effects_wear_and_seed_climate() {
        let text = |id, wear| tooltip(crate::inventory::Stack { id, count: 1, wear });
        assert!(text(600, 0).contains("Cura:"));
        assert!(text(590, 0).contains("Alimento:"));
        assert!(text(500, 10).contains("120/130"));
        assert!(text(700, 0).contains("Clima ideal:"));
    }
    #[test]
    fn every_block_has_an_item_and_air_does_not() {
        assert!(definition(0).is_none());
        for id in CATALOG.iter().map(|b| b.id).chain(130..=133).chain(20..=28) {
            assert_eq!(definition(id).unwrap().id, id);
        }
        assert!(catalog().windows(2).all(|w| w[0].id < w[1].id));
    }
}

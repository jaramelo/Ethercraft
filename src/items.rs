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

/// Lower case without accents, so "cera" finds "Cerâmica".
pub fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' => 'a',
            'é' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ô' | 'õ' => 'o',
            'ú' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Only world blocks can be placed; suit parts and harvested goods cannot.
pub fn is_placeable(id: u16) -> bool {
    crate::compendium::is_device(id)
        || (id != 0 && id < crate::universe::liquid::LIQUID_BASE)
        // Natural rocks sit right after the liquids.
        || (id >= crate::universe::geology::GRANITE && id < 300)
        || (id >= 580 && id <= crate::tools::SAPLING)
        || (id >= crate::orchard::SAPLING_FIRST && id < crate::orchard::FRUIT_FIRST)
        || (id >= 700 && id < 736)
        || (id >= 800 && id <= 808)
        // Hot-spring crusts and wonder minerals, and the building families.
        || (id >= 817 && id <= 847)
        || crate::rendering::building_blocks::in_range(id)
        || (id >= crate::fabrication::BENCH_FIRST && id <= crate::fabrication::BENCH_LAST)
}

pub fn max_stack(id: u16) -> u16 {
    if crate::tools::tool(id).is_some()
        || crate::compendium::is_single(id)
        || matches!(
            id,
            crate::codices::RELIC_GOPHER_TABLET | crate::codices::RELIC_ENOCH_ASTROLABE | crate::tools::ORE_DETECTOR | crate::comfort::ROD | crate::comfort::FORK..=crate::comfort::MODULE_SOCIAL | crate::comfort::CORE_DRILL | crate::comfort::BIO_COMPASS | crate::comfort::CUTTING_CASE | crate::comfort::PORTABLE_LAB
                | crate::tools::DRONE_FIRST..=crate::tools::DRONE_LAST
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
    if let Some((name, category)) = crate::arsenal::definition(id) {
        return Some(ItemDef { id, name, category });
    }
    if let Some(item) = crate::compendium::get(id) {
        return Some(ItemDef { id, name: item.name.into(), category: item.category() });
    }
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
    if let Some(gear) = crate::expedition_kit::get(id) {
        return Some(ItemDef { id, name: gear.name.into(), category: gear.category });
    }
    if let Some((name, category)) = crate::orchard::definition(id) {
        return Some(ItemDef { id, name, category });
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
    if let Some((_, name, category)) = crate::biomatter::GOODS.iter().find(|g| g.0 == id) {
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
            category: "Vegetação",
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
            category: "Estações",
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
        2 => ("Chapa de titânio", "Construção"),
        3 => ("Aço", "Construção"),
        20 => ("Minério de ferro", "Minérios"),
        21 => ("Piche criogênico", "Substratos"),
        22 => ("Regolito férrico", "Substratos"),
        23 => ("Gelo criogênico", "Substratos"),
        24 => ("Rocha vulcânica", "Substratos"),
        25 => ("Basalto estufado", "Substratos"),
        26 => ("Sedimento", "Substratos"),
        27 => ("Casca irradiada", "Substratos"),
        28 => ("Micélio compacto", "Substratos"),
        6 => ("Minério de carvão", "Minérios"),
        7 => ("Minério de cobre", "Minérios"),
        8 => ("Minério de estanho", "Minérios"),
        9 => ("Minério de ouro", "Minérios"),
        11 => ("Veio de cristal", "Minérios"),
        13 => ("Fornalha", "Estações"),
        15 => ("Semente nativa", "Agricultura"),
        16 => ("Interruptor", "Automação"),
        17 => ("Fio de cobre", "Automação"),
        19 => ("Lâmpada de sinal", "Automação"),
        29 => ("Funil", "Automação"),
        14 => ("Baú", "Estações"),
        130 => ("Tronco termal", "Vegetação"),
        131 => ("Folhagem", "Vegetação"),
        132 => ("Cipó fibroso", "Vegetação"),
        133 => ("Musgo", "Vegetação"),
        134 => ("Vidro", "Construção"),
        135 => ("Tábuas", "Construção"),
        136 => ("Cerca", "Construção"),
        137 => ("Escada de pedra", "Construção"),
        138 => ("Porta", "Construção"),
        139 => ("Bancada de trabalho", "Estações"),
        800 => ("Forja de precisão", "Estações"),
        801 => ("Leito de abrigo", "Construção"),
        802 => ("Biolâmpada de esporos", "Luz"),
        803 => ("Tecido Miogênico Quimera", "Biomassa"),
        804 => ("Matriz Óssea Calcificada", "Biomassa"),
        805 => ("Vitral Litúrgico", "Construção"),
        806 => ("Bronze Litúrgico", "Construção"),
        807 => ("Estante de Códices", "Estações"),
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
    ids.extend(crate::biomatter::GOODS.iter().map(|g| g.0));
    ids.extend(crate::archaeology::GOODS.iter().map(|g| g.0));
    ids.extend(crate::comfort::GOODS.iter().map(|g| g.0));
    ids.extend(crate::expedition_kit::ids());
    ids.extend(580..=crate::tools::SAPLING);
    ids.extend(crate::orchard::all_ids());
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
    ids.extend(crate::compendium::ids());
    ids.extend(crate::arsenal::ids());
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
        } else if stack.id == crate::tools::BLASTER {
            text.push_str("\nBotão esquerdo atira, direito mira, R recarrega.");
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
    let effect = crate::tools::mark(stack.id);
    if effect > 0 {
        use crate::tools::ToolKind as K;
        text.push_str(&format!("\nMark {}: ", ["I", "II", "III", "IV", "V", "VI"][usize::from(effect) - 1]));
        text.push_str(&match crate::tools::tool(stack.id).map(|t| t.kind) {
            _ if crate::tools::is_spear(stack.id) => if effect >= 3 { "interrompe o ataque do alvo" } else { "empurra o alvo" }.to_string(),
            Some(K::Pick) => format!("ao quebrar rocha, revela veios a {:.0} m{}", crate::game::marks::vein_radius(effect), if effect == 6 { " e a camada" } else { "" }),
            Some(K::Shovel) => match effect { 6 => "cava 3×3 com 2 de profundidade", 3..=5 => "cava 3×3", _ => "cava 1 bloco" }.to_string() + if effect >= 3 { " (agachado: 1 bloco)" } else { "" },
            Some(K::Axe) => match effect { 6 => "derruba a árvore inteira (agachado: 1 bloco)", 3..=5 => "derruba os galhos junto (agachado: 1 bloco)", _ => "derruba mais rápido" }.to_string(),
            _ => format!("aparo de {:.2} s{}", crate::tools::parry_window(stack.id), if effect == 6 { ", esquiva gasta metade" } else { "" }),
        });
    }
    match stack.id {
        crate::tools::DRONE_FIRST..=crate::tools::DRONE_LAST => text.push_str("\nUso (botão direito): ativa o drone ou melhora o que você tem. X solta e recolhe; Shift+X mapeia uma ruína (o porão pede Mk II); recarrega na nave-mãe.\nI coleta itens do chão · II ilumina · III +20 kg de carga · IV analisa minério e perigos."),
        crate::tools::MEDKIT => text.push_str("\nUso (botão direito): restaura +35 de vida imediatamente."),
        crate::tools::ORE_DETECTOR => text.push_str("\nUso (botão direito): varre o terreno carregado em ~48 m e aponta o veio mais próximo no HUD (gasta 2% de bateria, recarga de 5 s).\nAgachado + botão direito: troca o minério (ferro, cobre, estanho, carvão)."),
        crate::tools::CLIMBING_GEAR => text.push_str("\nUso: mantenha o kit na mão e segure a frente contra uma parede para subir (gasta estamina; solta no topo)."),
        crate::tools::RTG_CELL => text.push_str("\nUso (botão direito): recarrega +50% da bateria do traje.\nNa fornalha: combustível limpo de 1950 K por 120 s."),
        crate::rendering::building_blocks::SEISMOGRAPH => text.push_str("\nColoque no chão: escuta terremotos, magma e gigantes a quilômetros e avisa antes de o chão tremer.\nUm só dá a distância. Três em triângulo, a pelo menos 250 m um do outro, marcam a origem no mapa."),
        crate::rendering::building_blocks::RESTORATION => text.push_str("\nColoque no chão, a céu aberto: com 4 adubos e 8 tipos de semente ou muda, recupera o solo, planta a mata e traz os animais de volta ao longo dos anos. Onde o solo vive congelado, pede também uma célula de radioisótopo.\nEstações a menos de 600 m uma da outra se ajudam. Quatro ligadas e completas formam uma reserva."),
        crate::rendering::building_blocks::PETRIFIED_WOOD => text.push_str("\nTronco que ficou uns doze anos na chuva de calcário. Um tronco comum, deixado no tempo onde chove pedra, também vira isto."),
        crate::rendering::building_blocks::MAGNETITE => text.push_str("\nPedra de ímã. Duas dão uma pepita de ferro na mochila. As agulhas de onde ela sai crescem de volta em algumas décadas."),
        crate::rendering::building_blocks::MOTHER_ROOT => text.push_str("\nDela sai o parasita que toma a mata em volta. Cortada, a mata nova se salva e a velha, que vivia dela, morre junto."),
        crate::rendering::building_blocks::SHIP_HEART => text.push_str("\nIlumina muito e alimenta a mata de uma arca caída. Fora do pedestal dela, a mata da nave seca. De volta no mesmo lugar, rebrota. Uma Célula de radioisótopo (botão direito no núcleo) faz a mata crescer quatro vezes mais depressa por 60 anos."),
        crate::rendering::building_blocks::LANTERN_CAP => text.push_str("\nFungo que brilha no porão das arcas caídas. Serve de luz."),
        crate::rendering::building_blocks::HOLLOW_TRUNK => text.push_str("\nÁrvore que o parasita esvaziou. Rende uma tábua só."),
        crate::rendering::building_blocks::PLAQUE => text.push_str("\nFora da colina onde estava, não conta nada: ela fala da camada em que foi achada. Leia (botão direito) antes de tirar."),
        crate::rendering::building_blocks::RESERVE_MARK => text.push_str("\nColoque no chão: a 100 m em volta ninguém caça nem escava, nem os amigos. Agachado + botão direito muda o raio (100, 200 ou 400 m); aumentar recomeça a contagem.\nCom os anos os animais ficam mais numerosos e mansos, e as espécies perdidas da região voltam três vezes mais cedo. Tirar o marco encerra a reserva."),
        crate::rendering::building_blocks::WEATHER_STATION => text.push_str("\nColoque no chão: mede o ar, prevê o tempo e as tempestades dos próximos dias e acompanha a vida em volta.\nA leitura chega a você em qualquer lugar deste planeta, na página Expedição."),
        crate::comfort::FORK => text.push_str("\nUso (botão direito): toca uma nota. Ao pé de uma montanha de basalto, ouça o batimento: quanto mais lento, mais perto da nota dela.\nAgachado + roda do mouse (ou botão direito): afina. Na nota certa, a rocha selada cede e o minério próximo responde.\nNuma caverna, o eco desenha o que está atrás das curvas; na nota da sala, vai mais longe. O som atrai criaturas."),
        id if crate::game::scouting::Module::of(id).is_some() => {
            let effect = crate::game::scouting::Module::of(id).map_or("", crate::game::scouting::Module::effect);
            text.push_str(&format!("\nUso (botão direito): encaixa no corpo sintético da Vesper, que passa a ter este efeito: {effect}.\nCabem dois módulos. Eles só funcionam enquanto ela usa esse corpo; retire na página Expedição."));
        }
        crate::comfort::BIOFUNGICIDE => text.push_str("\nUso (botão direito) sobre terra doente: para uma praga das plantas que se espalha. Antes é preciso estudar a praga, colhendo 5 plantas na borda doente.\nPragas grandes pedem até 4 doses."),
        crate::comfort::CORE_DRILL => text.push_str("\nUso (botão direito): fique 6 s parado sobre terra natural. A sonda tira uma coluna de 60 m e lê o que já aconteceu ali: incêndios, pragas, cinza, ruínas próximas.\nMostra vazios e minérios, prevê o próximo evento e, com três furos a pelo menos 250 m um do outro, acha a origem das camadas. Gasta 8% da bateria."),
        crate::comfort::BIO_COMPASS => text.push_str("\nNa mão, aponta para a fonte de um cheiro: colônias a até 1,8 km, animais a 120 m (também debaixo da terra), gigantes a 4 km ou plantas doentes a 1,2 km. A chuva reduz o alcance à metade.\nUso (botão direito): troca o que ela procura."),
        crate::comfort::FLASK => text.push_str("\nUso (botão direito) olhando para um líquido de outro mundo a até 5 m: colhe metano, nitrogênio, amônia, ácido ou enxofre fundido."),
        crate::comfort::FLASK_METHANE => text.push_str("\nNa fornalha queima por 90 s. Precisa de ar com oxigênio."),
        crate::comfort::FLASK_NITROGEN => text.push_str("\nUso (botão direito) olhando para lava ou enxofre fundido: endurece uns 2 m em volta. O frasco volta vazio."),
        crate::comfort::FLASK_AMMONIA => text.push_str("\nCom uma fibra vegetal rende 4 adubos."),
        crate::comfort::PORTABLE_LAB => text.push_str("\nUso (botão direito): analisa o que está na mira. Lê rocha, planta, inseto, tecido de bicho, líquido e, no céu aberto, o ar.\nCada leitura ensina algo que vale naquele mundo. As do mesmo lugar formam um dossiê (EXPEDIÇÃO).\nAnos depois, repetir a amostra mostra o que mudou."),
        crate::comfort::CUTTING_CASE => text.push_str("\nUso (botão direito) perto de um capim, junco, samambaia ou flor silvestre: guarda uma muda viva com o lugar de origem. Cabem 6.\nNa Lázaro-09, F junto de um canteiro da sala de popa planta a muda. Adulta, ela dá mudas enraizadas.\nAgachado + botão direito em terra firme: planta a muda enraizada, que forma um bosque ao longo dos anos."),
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
    if let Some(note) = crate::arsenal::note(stack.id) {
        text.push('\n');
        text.push_str(&note);
    }
    if let Some(use_of) = crate::compendium::describe(stack.id) {
        text.push('\n');
        text.push_str(&use_of);
    }
    if let Some(gear) = crate::expedition_kit::describe(stack.id) {
        text.push('\n');
        text.push_str(&gear);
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
    fn natural_rocks_go_back_to_the_ground_and_search_ignores_accents() {
        for id in crate::rendering::rock_blocks::all_ids() {
            assert!(is_placeable(id), "{id}");
        }
        assert!(!is_placeable(300));
        assert!(!is_placeable(crate::universe::liquid::LIQUID_BASE));
        assert_eq!(fold("Minério de CARVÃO"), "minerio de carvao");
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

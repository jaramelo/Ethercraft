//! Chat window and slash commands (T or /). Plain text goes to the log and to
//! the other players; commands act on the game.
use crate::{builder::Op, game::Game, voxel::block::Voxel};

pub const COMMANDS: [&str; 55] = [
    "/help",
    "/give",
    "/meta",
    "/peso",
    "/bioma",
    "/time",
    "/gamemode",
    "/xp",
    "/clear",
    "/volume",
    "/clima",
    "/regra",
    "/tp",
    "/filo",
    "/anos",
    "/biosfera",
    "/jardim",
    "/dna",
    "/tremor",
    "/ceu",
    "/praga",
    "/explodir",
    "/espaco",
    "/gas",
    "/colosso",
    "/robo",
    "/cometas",
    "/vulcao",
    "/velocidade",
    "/hotbar",
    "/limpar_inimigos",
    "/curar",
    "/seed",
    "/coords",
    "/vesper",
    "/bot",
    "/construtor",
    "/pos1",
    "/pos2",
    "/sel",
    "/preencher",
    "/trocar",
    "/paredes",
    "/oco",
    "/esvaziar",
    "/esfera",
    "/cilindro",
    "/setblock",
    "/copiar",
    "/colar",
    "/girar",
    "/desfazer",
    "/refazer",
    "/ir",
    "/expulsar",
];
const MAX_LOG: usize = 100;

/// Grupos só para a apresentação do `/help`; `COMMANDS` continua sendo a
/// fonte única da tabulação. O teste `help_lists_every_command_once` cobra
/// que os dois conjuntos sejam iguais.
const HELP_GROUPS: [(&str, &[&str]); 5] = [
    ("Mundo e jornada", &[
        "/help", "/clear", "/seed", "/coords", "/bioma", "/time", "/clima", "/regra",
        "/volume", "/gamemode", "/xp", "/curar", "/limpar_inimigos", "/tp", "/filo", "/anos", "/biosfera", "/jardim", "/dna", "/tremor", "/ceu", "/praga", "/explodir", "/espaco", "/gas", "/colosso", "/robo", "/cometas", "/vulcao", "/velocidade", "/hotbar",
    ]),
    ("Com amigos", &["/ir", "/expulsar"]),
    ("Itens e mochila", &["/give", "/meta", "/peso"]),
    ("Bot e Vesper", &["/bot", "/vesper"]),
    ("Construção", &[
        "/construtor", "/pos1", "/pos2", "/sel", "/preencher", "/trocar", "/paredes", "/oco",
        "/esvaziar", "/esfera", "/cilindro", "/setblock", "/copiar", "/colar", "/girar",
        "/desfazer", "/refazer",
    ]),
];

#[derive(Default)]
pub struct Chat {
    pub open: bool,
    pub input: String,
    pub log: Vec<String>,
    history: Vec<String>,
    cursor: Option<usize>,
}

impl Chat {
    pub fn open_with(&mut self, text: &str) {
        self.open = true;
        self.input = text.to_string();
        self.cursor = None;
    }

    pub fn print(&mut self, line: impl Into<String>) {
        self.log.push(line.into());
        if self.log.len() > MAX_LOG {
            self.log.remove(0);
        }
    }

    /// Tab: completes a command name, or an item name after `/give `.
    pub fn autocomplete(&mut self) {
        if let Some((command, query)) = ["/give", "/meta"].into_iter().find_map(|c| Some((c, self.input.strip_prefix(c)?.strip_prefix(' ')?))) {
            let query = crate::items::fold(query);
            if let Some(item) = crate::items::catalog()
                .into_iter()
                .find(|i| crate::items::fold(&i.name).starts_with(&query))
            {
                self.input = format!("{command} {}", item.name);
            }
            return;
        }
        if let Some(command) = COMMANDS.iter().find(|c| c.starts_with(self.input.as_str())) {
            self.input = format!("{command} ");
        }
    }

    /// Arrow keys: -1 goes to older commands, +1 back toward the newest.
    pub fn browse_history(&mut self, step: i32) {
        if self.history.is_empty() {
            return;
        }
        let last = self.history.len() - 1;
        self.cursor = match (self.cursor, step < 0) {
            (None, true) => Some(last),
            (None, false) => None,
            (Some(i), true) => Some(i.saturating_sub(1)),
            (Some(i), false) if i < last => Some(i + 1),
            (Some(_), false) => None,
        };
        self.input = self
            .cursor
            .map_or(String::new(), |i| self.history[i].clone());
    }

    fn remember(&mut self, line: &str) {
        self.history.push(line.to_string());
        self.cursor = None;
    }
}

fn find_item(query: &str) -> Option<u16> {
    if let Ok(id) = query.parse::<u16>() {
        return crate::items::definition(id).map(|d| d.id);
    }
    let query = crate::items::fold(query.trim());
    if query.is_empty() {
        return None;
    }
    let catalog = crate::items::catalog();
    catalog
        .iter()
        .find(|i| crate::items::fold(&i.name) == query)
        .or_else(|| catalog.iter().find(|i| crate::items::fold(&i.name).starts_with(&query)))
        .or_else(|| catalog.iter().find(|i| crate::items::fold(&i.name).contains(&query)))
        .map(|i| i.id)
}

/// A placeable block by name or id; empty means the block in hand.
fn find_block(game: &Game, query: &str) -> Result<Voxel, String> {
    let query = query.trim();
    if query.is_empty() {
        return game
            .inventory
            .selected_block()
            .ok_or_else(|| "Segure um bloco na mão ou diga qual (nome ou número).".to_string());
    }
    if matches!(query, "ar" | "air" | "0") {
        return Ok(Voxel::AIR);
    }
    match find_item(query) {
        Some(id) if crate::items::is_placeable(id) => Ok(Voxel { id, orientation: 0, state_data: 0 }),
        Some(id) => Err(format!("{} não é um bloco.", crate::items::definition(id).map_or("Isso".to_string(), |d| d.name))),
        None => Err(format!("Bloco desconhecido: {query}")),
    }
}

fn creative_only(game: &Game) -> Option<String> {
    (!game.inventory.creative).then(|| "Só no modo criativo (/gamemode criativo).".to_string())
}

/// Runs what was typed and clears the input.
pub fn submit(game: &mut Game) {
    let line = game.chat.input.trim().to_string();
    game.chat.input.clear();
    game.chat.open = false;
    if line.is_empty() {
        return;
    }
    game.chat.remember(&line);
    if !line.starts_with('/') {
        game.chat.print(format!("Você: {line}"));
        if game.party.on {
            // Longer than this the others refuse the message and hang up.
            game.party.say.push(line.chars().take(300).collect());
        }
        return;
    }
    let reply = execute(game, &line);
    if !reply.is_empty() {
        game.chat.print(reply);
    }
}

fn execute(game: &mut Game, line: &str) -> String {
    let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    match command {
        "/help" => {
            let mut out = String::from("Comandos por área:");
            for (grupo, cmds) in HELP_GROUPS {
                out.push_str(&format!("\n{grupo}: {}", cmds.join(" · ")));
            }
            out
        }
        "/ir" => {
            let names = || game.party.peers.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(", ");
            let Some(friend) = game.party.peers.iter().find(|p| !rest.is_empty() && crate::items::fold(&p.name) == crate::items::fold(rest)) else {
                return format!("Use: /ir <nome>. Aqui agora: {}", names());
            };
            let Some(pose) = friend.pose.filter(|p| p.planet == game.planet.seed) else {
                return format!("{} está em outro planeta.", friend.name);
            };
            if game.mode != crate::game::Mode::Foot || pose.mode != 0 {
                return "Os dois precisam estar a pé na superfície.".into();
            }
            let (name, at) = (friend.name.clone(), friend.at);
            game.astronaut = at + at.normalize() * 0.5;
            (game.foot_velocity, game.vertical_speed) = (glam::DVec3::ZERO, 0.0);
            format!("Você foi até {name}.")
        }
        "/expulsar" => {
            if rest.is_empty() {
                return "Use: /expulsar <nome>".into();
            }
            game.party.kick = Some(rest.into());
            String::new()
        }
        "/clear" => {
            game.chat.log.clear();
            "Chat limpo.".into()
        }
        "/give" => {
            // The count is optional and comes last, since names have spaces.
            let (name, count) = match rest.rsplit_once(' ') {
                Some((name, n)) if n.parse::<u16>().is_ok() => (name, n.parse().unwrap_or(1)),
                _ => (rest, 1_u16),
            };
            let Some(id) = find_item(name) else {
                return format!("Item desconhecido: {name}");
            };
            let given = (0..count)
                .take_while(|_| game.inventory.give(id))
                .count();
            if given < usize::from(count) {
                format!("Recebido: {given} de {count} de {name} (mochila cheia; /peso mostra o que está pesando)")
            } else {
                format!("Recebido: {given} de {name}")
            }
        }
        "/meta" => {
            if rest.trim().is_empty() {
                game.progress.goal = None;
                return "Meta solta. Use: /meta <item>".into();
            }
            let Some(id) = find_item(rest) else {
                return format!("Item desconhecido: {rest}");
            };
            let name = crate::items::definition(id).map_or(String::new(), |d| d.name);
            game.toggle_goal(id);
            if game.progress.goal.is_some() { format!("Meta: {name}. O próximo passo aparece no canto da tela.") } else { format!("Meta solta: {name}") }
        }
        "/peso" | "/mochila" => {
            let inv = &game.inventory;
            if inv.creative {
                "Modo criativo: sem peso.".into()
            } else {
                let total = inv.weight_kg();
                let livre = (inv.capacity_kg - total).max(0.0);
                let usados = inv.slots.iter().filter(|s| s.count > 0).count();
                let pesado = inv
                    .heaviest()
                    .map(|(id, count, kg)| {
                        let nome = crate::items::definition(id).map_or_else(|| format!("#{id}"), |d| d.name);
                        format!(" · mais pesado: {nome} ×{count} ({kg:.1} kg)")
                    })
                    .unwrap_or_default();
                format!(
                    "Mochila: {total:.1} / {:.1} kg ({livre:.1} kg livres) · {usados}/{} espaços usados{pesado}",
                    inv.capacity_kg,
                    inv.slots.len()
                )
            }
        }
        "/bioma" => {
            let p = crate::core::math::Vec3d::new(game.astronaut.x, game.astronaut.y, game.astronaut.z);
            let bioma = game.generator.biome_at(p).name();
            let grav = crate::universe::planet_context::get(game.planet.seed)
                .map(|c| format!(" · gravidade {:.2} g", c.gravity_g))
                .unwrap_or_default();
            format!("Bioma aqui: {bioma} · planeta de raio {:.0} km{grav}", game.planet.radius_m / 1000.0)
        }
        "/time" => {
            let phase = match rest {
                "dia" => Some(0.0),
                "crepusculo" => Some(0.25),
                "noite" => Some(0.5),
                other => other
                    .parse::<f64>()
                    .ok()
                    .filter(|v| (0.0..=1.0).contains(v)),
            };
            match phase {
                Some(phase) => {
                    let at = game.astronaut.to_array();
                    game.environment.set_day_fraction(phase, at);
                    if crate::universe::twilight::locked(game.planet.seed) {
                        "Hora alterada, mas o Sol deste planeta só balança no lugar.".into()
                    } else {
                        "Hora alterada.".into()
                    }
                }
                None => "Use: /time dia | crepusculo | noite | 0..1".into(),
            }
        }
        "/gamemode" => match rest {
            "demiurgo" | "d" => {
                game.set_demiurge(true);
                game.creative_flying = true;
                "Modo: demiurgo. U abre o menu: viajar para qualquer estrela, criar planetas e espécies.".into()
            }
            "criativo" | "sobrevivencia" | "sobrevivência" | "espectador" | "c" | "s" | "e" => {
                let creative = !matches!(rest, "sobrevivencia" | "sobrevivência" | "s");
                game.spectator = matches!(rest, "espectador" | "e");
                game.set_demiurge(false);
                game.inventory.set_creative(creative);
                game.creative_flying = creative;
                format!(
                    "Modo: {}",
                    if game.spectator {
                        "espectador (atravessa blocos, não mexe no mundo)"
                    } else if creative {
                        "criativo"
                    } else {
                        "sobrevivência"
                    }
                )
            }
            _ => "Use: /gamemode criativo | sobrevivencia | espectador | demiurgo".into(),
        },
        "/clima" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            use crate::simulation::environment::Weather as W;
            match rest {
                "brilho" => return game.force_storm(crate::universe::livestorm::Cargo::Glow),
                "sementes" => return game.force_storm(crate::universe::livestorm::Cargo::Seeds),
                "ima" | "ímã" => return game.force_magnetic_storm(),
                _ => game.storms.forced = None,
            }
            let lock = match rest {
                "limpo" => Some(W::Clear),
                "chuva" => Some(W::Rain),
                "neblina" => Some(W::Fog),
                "tempestade" => Some(W::ElectricStorm),
                "neve" => Some(W::CryoBlizzard),
                "geada" => Some(W::VolatileSnow),
                "poeira" => Some(W::DustStorm),
                "cinzas" => Some(W::AshFall),
                "acida" | "ácida" => Some(W::AcidRain),
                "metano" => Some(W::MethaneRain),
                "ions" | "íons" => Some(W::IonStorm),
                "auto" => None,
                _ => {
                    return "Use: /clima limpo | chuva | neblina | tempestade | neve | geada | poeira | cinzas | acida | metano | ions | brilho | sementes | auto".into()
                }
            };
            game.environment.weather_lock = lock;
            if let Some(w) = lock {
                game.environment.weather = w;
            }
            format!("Clima: {}", if lock.is_some() { rest } else { "natural do planeta" })
        }
        "/regra" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            let (rule, value) = rest.split_once(' ').unwrap_or((rest, ""));
            let on = match value {
                "on" | "sim" | "1" => true,
                "off" | "nao" | "não" | "0" => false,
                _ => return "Use: /regra ciclo_dia on|off  ·  /regra inimigos on|off".into(),
            };
            match rule {
                "ciclo_dia" => {
                    game.environment.time_frozen = !on;
                    format!("Ciclo do dia {}.", if on { "ligado" } else { "parado" })
                }
                "inimigos" => {
                    game.creative_mobs = on;
                    if !on {
                        game.enemies.items.clear();
                    }
                    format!("Inimigos no criativo {}.", if on { "ligados" } else { "desligados" })
                }
                _ => "Regras: ciclo_dia, inimigos".into(),
            }
        }
        "/filo" => game.phylum_command(rest),
        "/biosfera" => creative_only(game).unwrap_or_else(|| game.stock_dome()),
        "/jardim" => creative_only(game).unwrap_or_else(|| game.stock_garden()),
        "/dna" => creative_only(game).unwrap_or_else(|| game.read_all_strands()),
        "/tremor" => creative_only(game).unwrap_or_else(|| match rest {
            "" => game.force_quake(5.5),
            _ => match rest.replace(',', ".").parse::<f64>() {
                Ok(m) if (3.0..=6.6).contains(&m) => game.force_quake(m),
                _ => "Use: /tremor 3..6.6 (magnitude)".into(),
            },
        }),
        "/anos" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match rest.parse::<f64>() {
                _ if !game.party.peers.is_empty() => "Com amigos no mundo o calendário não pula.".into(),
                Ok(years) if (1.0..=500.0).contains(&years) => {
                    game.pass_years(years);
                    format!("Passaram {years:.0} anos neste mundo.")
                }
                _ => "Use: /anos 1..500 (o mundo envelhece como se você tivesse viajado)".into(),
            }
        }
        "/ceu" | "/céu" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            if !game.party.peers.is_empty() {
                return "Com amigos no mundo o calendário não pula.".into();
            }
            game.await_sky(rest)
        }
        "/praga" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match rest {
                "" => game.force_outbreak(0.0),
                _ => match rest.parse::<f64>() {
                    Ok(years) if (0.0..=60.0).contains(&years) => game.force_outbreak(years),
                    _ => "Use: /praga [0..60] (anos desde que ela chegou aqui)".into(),
                },
            }
        }
        "/espaco" => creative_only(game).unwrap_or_else(|| game.visit_space(rest.trim())),
        "/explodir" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match rest.parse::<usize>() {
                Ok(n) if (1..=10).contains(&n) => game.place_charge(n - 1),
                _ => {
                    let names: Vec<String> = crate::arsenal::CHARGES[..10].iter().enumerate().map(|(i, c)| format!("{} {}", i + 1, c.name)).collect();
                    format!("Use: /explodir <1..10> ({})", names.join(", "))
                }
            }
        }
        "/gas" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match (1..=118).map(crate::arsenal::element).find(|g| g.symbol.eq_ignore_ascii_case(rest) || rest.parse() == Ok(g.z)) {
                Some(g) => game.open_canister(g.z),
                None => "Use: /gas <símbolo ou número atômico> (ex.: /gas Cl)".into(),
            }
        }
        "/colosso" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match rest.parse::<usize>() {
                Ok(n @ 1..=5) => game.call_colossus(n - 1),
                _ => "Use: /colosso <1 Sentinela 60 | 2 Portador 250 | 3 Jardim 1200 | 4 Atlas-Zero 10000 | 5 Leviatã 1000>".into(),
            }
        }
        "/robo" => creative_only(game).unwrap_or_else(|| match rest.parse::<usize>() {
            Ok(n @ 1..=4) => game.call_spider(n - 1),
            _ => "Use: /robo <1 canhão | 2 mísseis | 3 lança-chamas | 4 criogênica>".into(),
        }),
        "/cometas" => creative_only(game).unwrap_or_else(|| game.call_comets()),
        "/vulcao" => creative_only(game).unwrap_or_else(|| if rest == "aqui" { game.plant_volcano() } else { game.visit_volcano() }),
        "/tp" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            let up = game.astronaut.normalize();
            match rest {
                _ if rest.starts_with("gigante") => game.visit_giant(rest["gigante".len()..].trim()),
                _ if rest.starts_with("especie") => game.visit_beast(&rest["especie".len()..]),
                "nave" => {
                    game.astronaut = game.ship + game.ship.normalize() * 3.0;
                    "Teleportado para a nave.".into()
                }
                "costas" => game.visit_back(),
                "caverna" => game.visit_cave(),
                "clareira" => game.visit_scar(),
                "basalto" => game.visit_organ(),
                "jardim" => game.visit_garden(),
                "colina" => game.visit_hill(),
                "pedra" => game.visit_stone(),
                "parasita" => game.visit_woods(),
                "mar" => game.visit_sea(),
                "fundo" => game.visit_deep(),
                "arca" => game.visit_ark(),
                "enterrada" => game.visit_town(),
                "topo" => game.visit_crown(),
                "abismo" => game.visit_abyss(),
                "termal" => game.visit_vents(),
                _ if rest.starts_with("metropole") || rest.starts_with("metrópole") => game.visit_metropolis(rest.split_once(' ').map_or("", |r| r.1.trim())),
                "ima" | "ímã" => game.visit_lode(),
                "cultivo" => game.visit_field(),
                "colonia" => game.visit_nest(),
                "crepusculo" | "crepúsculo" => game.visit_twilight(crate::universe::twilight::Zone::Belt),
                "dia" => game.visit_twilight(crate::universe::twilight::Zone::Day),
                "noite" => game.visit_twilight(crate::universe::twilight::Zone::Night),
                "nucleo" | "núcleo" => game.visit_core(),
                "tunel" | "túnel" => game.visit_tunnel(),
                "cima" => {
                    game.astronaut += up * 40.0;
                    game.creative_flying = true;
                    "Subiu 40 m.".into()
                }
                "maravilha" => match crate::universe::landmarks_v9::nearest(
                    &game.generator,
                    game.planet.radius_m,
                    game.astronaut,
                    4_000.0,
                ) {
                    Some(site) => {
                        let def = site.def();
                        game.astronaut = site.center
                            + site.center.normalize() * (def.size * 0.4 + 12.0)
                            + game.right_direction() * (def.size * 0.8 + 10.0);
                        game.creative_flying = true;
                        format!("Teleportado para nº {} {}.", def.id, def.name)
                    }
                    None => "Nenhuma maravilha a menos de 4 km (só em universos v9).".into(),
                },
                _ => {
                    let n: Vec<f64> = rest.split_whitespace().filter_map(|v| v.parse().ok()).collect();
                    if n.len() != 3 {
                        return "Use: /tp nave | nucleo | caverna | clareira | colonia | basalto | jardim | colina | pedra | parasita | mar | fundo | arca | enterrada | metropole [floresta/seca] | termal | abismo | topo | ima | cultivo | crepusculo | dia | noite | maravilha | gigante [nome] | especie [nome] | costas | tunel | cima | <frente> <direita> <cima> (metros)".into();
                    }
                    let flat = |v: glam::DVec3| (v - up * v.dot(up)).normalize_or_zero();
                    game.astronaut +=
                        flat(game.forward_direction()) * n[0] + flat(game.right_direction()) * n[1] + up * n[2];
                    game.creative_flying = true;
                    format!("Movido {:.0} m.", (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt())
                }
            }
        }
        "/velocidade" => match rest.parse::<f64>() {
            Ok(v) if (1.0..=10.0).contains(&v) => {
                game.fly_speed = v;
                format!("Velocidade de voo ×{v}")
            }
            _ => "Use: /velocidade 1..10".into(),
        },
        "/hotbar" => {
            let (verb, n) = rest.split_once(' ').unwrap_or((rest, ""));
            let Some(slot) = n.parse::<usize>().ok().filter(|n| (1..=9).contains(n)).map(|n| n - 1) else {
                return "Use: /hotbar salvar 1..9 | carregar 1..9".into();
            };
            match verb {
                "salvar" => {
                    game.saved_hotbars[slot] = Some(
                        game.inventory.slots[..9]
                            .iter()
                            .map(|s| if s.count > 0 { s.id } else { 0 })
                            .collect(),
                    );
                    format!("Hotbar salva no espaço {}.", slot + 1)
                }
                "carregar" => {
                    if let Some(no) = creative_only(game) {
                        return no;
                    }
                    let Some(ids) = game.saved_hotbars[slot].clone() else {
                        return format!("Espaço {} vazio.", slot + 1);
                    };
                    let keep = game.inventory.selected;
                    for (i, id) in ids.into_iter().enumerate() {
                        game.inventory.selected = i;
                        if id == 0 {
                            game.inventory.slots[i] = Default::default();
                        } else {
                            game.inventory.equip_creative(id);
                        }
                    }
                    game.inventory.selected = keep;
                    format!("Hotbar {} carregada.", slot + 1)
                }
                _ => "Use: /hotbar salvar 1..9 | carregar 1..9".into(),
            }
        }
        "/limpar_inimigos" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            let n = game.enemies.items.len();
            game.enemies.items.clear();
            format!("{n} inimigos removidos.")
        }
        "/curar" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            game.health = 100.0;
            game.hunger = 100.0;
            game.environment.oxygen = 100.0;
            game.environment.battery = 100.0;
            game.environment.dose_msv = 0.0;
            "Vida, alimento, O₂ e energia cheios.".into()
        }
        "/vesper" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match rest {
                "corpo" => game.progress.vesper_humanoid = true,
                "morcega" => game.progress.vesper_humanoid = false,
                _ => return "Use: /vesper corpo | morcega".into(),
            }
            format!("Vesper: {}", if game.progress.vesper_humanoid { "corpo humanoide" } else { "morcega" })
        }
        "/bot" => match rest {
            "on" | "ligar" => game.set_bot(true),
            "off" | "desligar" => game.set_bot(false),
            "status" => game.bot_status(),
            "" => {
                let on = game.bot.is_none();
                game.set_bot(on)
            }
            other if other.starts_with("viajar") => {
                let target = other
                    .split_whitespace()
                    .nth(1)
                    .and_then(|n| n.parse::<usize>().ok());
                if game.bot.is_none() {
                    "Ligue o bot antes: /bot on".into()
                } else if game.start_voyage(target) {
                    format!(
                        "Bot: indo para a nave{}…",
                        target.map(|p| format!(" e pedindo o planeta {p}")).unwrap_or_default()
                    )
                } else {
                    "Viagem não iniciada.".into()
                }
            }
            _ => "Use: /bot on | off | status | viajar [planeta]".into(),
        },
        "/seed" => format!("Seed do planeta: {}", game.planet.seed),
        "/coords" => {
            let g = crate::voxel::cubesphere::Grid::new(game.planet.radius_m).locate(game.astronaut);
            format!(
                "Face {} · a {:.0} · b {:.0} · raio {:.0} (alt {:.0} m)",
                g.face,
                g.a,
                g.b,
                g.r,
                game.altitude()
            )
        }
        "/sel" => match (game.builder.size(), game.builder.pos1, game.builder.pos2) {
            (Some(s), _, _) => format!(
                "Seleção {}×{}×{} = {} blocos · copiados {} · histórico {}/{}",
                s[0],
                s[1],
                s[2],
                s[0] * s[1] * s[2],
                game.builder.clipboard_len(),
                game.builder.history().0,
                game.builder.history().1
            ),
            (None, Some(_), Some(_)) => "Os cantos estão em faces diferentes do planeta.".into(),
            _ => "Marque /pos1 e /pos2 mirando nos blocos.".into(),
        },
        "/construtor" => "Construtor: /pos1 /pos2 /sel · /preencher [bloco] · /trocar <de> > <para> · /paredes · /oco · /esvaziar · /esfera <raio> [bloco] · /cilindro <raio> <altura> [bloco] · /setblock [bloco] · /copiar /colar /girar · /desfazer /refazer. Sem bloco = o da mão.".into(),
        "/pos1" | "/pos2" | "/preencher" | "/trocar" | "/paredes" | "/oco" | "/esvaziar" | "/esfera" | "/cilindro"
        | "/setblock" | "/copiar" | "/colar" | "/girar" | "/desfazer" | "/refazer" => {
            if let Some(no) = creative_only(game) {
                return no;
            }
            match builder_op(game, command, rest) {
                Ok(op) => {
                    game.builder.queue(op);
                    String::new()
                }
                Err(e) => e,
            }
        }
        "/volume" => match rest.parse::<u32>() {
            Ok(percent) if percent <= 100 => {
                game.volume = percent as f32 / 100.0;
                format!("Volume: {percent}%")
            }
            _ => "Use: /volume 0..100".into(),
        },
        "/xp" => match rest.parse::<u32>() {
            Ok(xp) => {
                game.progress.xp += xp;
                format!("Nível atual: {}", game.progress.level())
            }
            Err(_) => "Use: /xp <quantidade>".into(),
        },
        _ => format!("Comando desconhecido: {command}"),
    }
}

fn builder_op(game: &Game, command: &str, rest: &str) -> Result<Op, String> {
    let numbers = |n: usize| -> Result<(Vec<f64>, String), String> {
        let mut parts = rest.splitn(n + 1, ' ');
        let values: Vec<f64> = (0..n).filter_map(|_| parts.next()?.parse().ok()).collect();
        if values.len() != n {
            return Err(format!("Use: {command} {}[bloco]", "<n> ".repeat(n)));
        }
        Ok((values, parts.next().unwrap_or("").to_string()))
    };
    Ok(match command {
        "/pos1" => Op::Pos1,
        "/pos2" => Op::Pos2,
        "/preencher" => Op::Fill(find_block(game, rest)?),
        "/paredes" => Op::Walls(find_block(game, rest)?),
        "/oco" => Op::Hollow(find_block(game, rest)?),
        "/esvaziar" => Op::Fill(Voxel::AIR),
        "/setblock" => Op::SetBlock(find_block(game, rest)?),
        "/trocar" => {
            let Some((from, to)) = rest.split_once('>') else {
                return Err("Use: /trocar <bloco de> > <bloco para>".into());
            };
            let from = find_block(game, from)?;
            Op::Replace(from.id, find_block(game, to)?)
        }
        "/esfera" => {
            let (n, block) = numbers(1)?;
            Op::Sphere(n[0], find_block(game, &block)?)
        }
        "/cilindro" => {
            let (n, block) = numbers(2)?;
            Op::Cylinder(n[0], n[1], find_block(game, &block)?)
        }
        "/copiar" => Op::Copy,
        "/colar" => Op::Paste,
        "/girar" => Op::Rotate,
        "/desfazer" => Op::Undo,
        _ => Op::Redo,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::planet::Planet;

    fn game() -> Game {
        Game::new(Planet::generate(72, 0), 17)
    }

    fn run(game: &mut Game, line: &str) {
        game.chat.open_with(line);
        submit(game);
    }

    #[test]
    fn a_pasted_wall_of_text_is_cut_before_it_reaches_the_others() {
        let mut g = Game::new(crate::universe::planet::Planet::generate(12, 0), 42);
        g.party.on = true;
        g.chat.input = "ç".repeat(5000);
        submit(&mut g);
        let line = format!("{}: {}", "ç".repeat(crate::net::proto::MAX_NAME), g.party.say[0]);
        assert!(crate::net::proto::Msg::Chat(line).valid());
    }

    #[test]
    fn help_lists_every_command_once() {
        let mut vistos: Vec<&str> = HELP_GROUPS.iter().flat_map(|(_, c)| c.iter().copied()).collect();
        let mut esperado: Vec<&str> = COMMANDS.to_vec();
        vistos.sort_unstable();
        esperado.sort_unstable();
        assert_eq!(vistos, esperado);
    }

    #[test]
    fn give_accepts_ids_names_and_counts() {
        let mut g = game();
        let before = g.inventory.slots.iter().filter(|s| s.id == 500).count();
        run(&mut g, "/give 500");
        assert_eq!(
            g.inventory.slots.iter().filter(|s| s.id == 500).count(),
            before + 1
        );
        run(&mut g, "/give Picareta de pedra");
        assert_eq!(
            g.inventory.slots.iter().filter(|s| s.id == 500).count(),
            before + 2
        );
        run(&mut g, "/give Carvão 5");
        let coal: u16 = g
            .inventory
            .slots
            .iter()
            .filter(|s| s.id == crate::tools::COAL_LUMP)
            .map(|s| s.count)
            .sum();
        assert_eq!(coal, 5);
        run(&mut g, "/give inexistente");
        assert!(g.chat.log.last().unwrap().contains("desconhecido"));
    }

    #[test]
    fn bot_command_toggles_the_agent() {
        let mut g = game();
        run(&mut g, "/bot on");
        assert!(g.bot.is_some());
        run(&mut g, "/bot status");
        assert!(g.chat.log.last().unwrap().contains("Bot ligado"));
        run(&mut g, "/bot off");
        assert!(g.bot.is_none());
        run(&mut g, "/bot off");
        assert!(g.chat.log.last().unwrap().contains("já estava desligado"));
    }

    #[test]
    fn commands_change_the_game_and_close_the_window() {
        let mut g = game();
        run(&mut g, "/peso");
        assert!(g.chat.log.last().unwrap().contains("kg livres"));
        run(&mut g, "/gamemode criativo");
        assert!(g.inventory.creative && g.creative_flying && !g.chat.open);
        run(&mut g, "/xp 80");
        assert_eq!(g.progress.level(), 2);
        run(&mut g, "/bioma");
        assert!(g.chat.log.last().unwrap().contains("Bioma aqui:"));
        run(&mut g, "/clear");
        assert_eq!(g.chat.log.len(), 1);
    }

    #[test]
    fn tab_completes_and_arrows_walk_the_history() {
        let mut g = game();
        g.chat.input = "/ga".into();
        g.chat.autocomplete();
        assert_eq!(g.chat.input, "/gamemode ");
        g.chat.input = "/give pica".into();
        g.chat.autocomplete();
        assert_eq!(g.chat.input, "/give Picareta de pedra");
        run(&mut g, "/help");
        run(&mut g, "ola");
        g.chat.browse_history(-1);
        assert_eq!(g.chat.input, "ola");
        g.chat.browse_history(-1);
        assert_eq!(g.chat.input, "/help");
        g.chat.browse_history(1);
        assert_eq!(g.chat.input, "ola");
        g.chat.browse_history(1);
        assert_eq!(g.chat.input, "");
    }

    #[test]
    fn creative_commands_change_rules_and_queue_builder_ops() {
        let mut g = game();
        run(&mut g, "/clima chuva");
        assert!(g.environment.weather_lock.is_none(), "survival cannot pin weather");
        run(&mut g, "/gamemode espectador");
        assert!(g.inventory.creative && g.spectator);
        run(&mut g, "/gamemode criativo");
        assert!(!g.spectator);
        run(&mut g, "/clima chuva");
        assert_eq!(g.environment.weather_lock, Some(crate::simulation::environment::Weather::Rain));
        run(&mut g, "/regra ciclo_dia off");
        assert!(g.environment.time_frozen);
        run(&mut g, "/anos 0");
        assert_eq!(g.progress.years, 0.0);
        run(&mut g, "/anos 20");
        assert!(g.progress.years == 20.0 && !g.progress.memory.chronicle.is_empty());
        run(&mut g, "/velocidade 4");
        assert_eq!(g.fly_speed, 4.0);
        run(&mut g, "/give Picareta de pedra");
        run(&mut g, "/hotbar salvar 2");
        g.inventory.slots[0] = Default::default();
        run(&mut g, "/hotbar carregar 2");
        assert!(g.inventory.slots[..9].iter().any(|s| s.count > 0));
        run(&mut g, "/esfera 4 basalto");
        run(&mut g, "/desfazer");
        run(&mut g, "/trocar sem seta");
        assert_eq!(g.builder.pending.len(), 2, "{:?}", g.chat.log);
        assert!(g.chat.log.last().unwrap().contains("/trocar"));
    }
}

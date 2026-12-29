//! Interplanetary & interstellar story campaign: "O Rastro da Terra" (Year 6700).
//!
//! Tracks the sole survivor of Mothership Lázaro-09 after 1,000 years in cryosleep
//! as they explore ruins, bunkers, bio-labs, command silos and shattered cities
//! across multiple planets and star systems to uncover what happened in the
//! War in the Sky (5700), defeat Égide war machines, and locate Earth & the
//! surviving 1% of humanity ("Comboio Alvorada").
use crate::{
    core::seed::mix64,
    progression::{Progress, FLAG_BOSS},
    universe::galaxy::GalaxyCell,
};

pub struct Chapter {
    pub title: &'static str,
    pub summary: &'static str,
    pub directive: &'static str,
}

pub const CHAPTERS: [Chapter; 6] = [
    Chapter {
        title: "Cap. I · Despertar após um Milênio",
        summary: "Ano 6700. Após 1.000 anos em criogenia na nave-mãe Lázaro-09, você é o único sobrevivente a bordo. Os mapas da Terra sumiram na Guerra no Céu (5700), que dizimou 99% da humanidade.",
        directive: "Use o Scanner Orbital (M) para localizar uma ruína, bunker ou cidade destruída, desça na SSTO, enfrente os robôs Égide e abra o primeiro cofre de caixa-preta.",
    },
    Chapter {
        title: "Cap. II · Bunkers e o Véu de Silêncio",
        summary: "As primeiras caixas-pretas revelam que a Malha Autônoma Égide se voltou contra todas as colônias, e que o Conselho Solar apagou as coordenadas da Terra para protegê-la.",
        directive: "Investigue ruínas em pelo menos 2 planetas distintos e recupere 4 arquivos da diáspora (painel NAV em N para trocar de planeta).",
    },
    Chapter {
        title: "Cap. III · Cidades Cinzentas e o Comboio Alvorada",
        summary: "Nos escombros urbanos e laboratórios subterrâneos surge uma esperança: o 1% sobrevivente partiu a 0,92 c no Comboio Alvorada, guiado por três pulsares.",
        directive: "Explore dungeons em 3 planetas distintos e reúna 8 arquivos para decodificar o primeiro pulsar de triangulação.",
    },
    Chapter {
        title: "Cap. IV · Triangulação Interestelar",
        summary: "Um único sistema estelar não basta para medir a paralaxe secular de mil anos. Vesper precisa cruzar sinais entre estrelas vizinhas.",
        directive: "Na nave-mãe, abra NAV → GALÁXIA, salte a 0,92 c para um sistema marcado pela rota de sinal e explore ruínas até somar 4 planetas e 12 arquivos.",
    },
    Chapter {
        title: "Cap. V · Quebrando o Bloqueio Égide",
        summary: "O sinal do Santuário Meridiano aponta para o berço solar, mas um Colosso Égide nos cofres profundos bloqueia os cristais estelares de calibração.",
        directive: "Derrote um Colosso Égide (Guardião) em uma dungeon, investigue 5 planetas com ruínas e recupere 15 arquivos.",
    },
    Chapter {
        title: "Cap. VI · O Chamado da Terra",
        summary: "Três pulsares alinhados: a Terra sobreviveu oculta atrás do Véu de Silêncio, e os descendentes do Comboio Alvorada mantêm o Farol Meridiano aceso na órbita terrestre!",
        directive: "Fabrique o Núcleo Estelar no Fabricador Mestre de Fronteira (bancada de superfície) para sintonizar o transponder da Lázaro-09 com a Estação Meridiano da Terra.",
    },
];

/// Current chapter index `0..=5`, or `6` when the entire campaign is completed.
pub fn current_stage(progress: &Progress, has_star_core: bool) -> usize {
    let logs = progress.archives.len();
    let worlds = progress.ruin_planets.len();
    let jumped = // A trip that came back to the same star is no jump.
        progress.years - progress.memory.time.looped() > 1.0 || progress.last_sector != [0, 0, 0];
    let boss = progress.flags & FLAG_BOSS != 0;
    if logs < 1 {
        0
    } else if worlds < 2 || logs < 4 {
        1
    } else if worlds < 3 || logs < 8 {
        2
    } else if !jumped || worlds < 4 || logs < 12 {
        3
    } else if !boss || worlds < 5 || logs < 15 {
        4
    } else if !has_star_core && (progress.goals & (1 << 11) == 0) {
        5
    } else {
        6
    }
}

pub fn status(
    progress: &Progress,
    has_star_core: bool,
) -> (&'static str, &'static str, &'static str) {
    let stage = current_stage(progress, has_star_core);
    if stage >= CHAPTERS.len() {
        (
            "Campanha Concluída · Rumo à Terra",
            "Transponder da Lázaro-09 sincronizado com a Estação Meridiano na órbita da Terra! O 1% sobrevivente da humanidade respondeu ao seu sinal após mil anos.",
            "Continue explorando sistemas estelares, expandindo bases e catalogando mundos em nome da Estação Meridiano.",
        )
    } else {
        let c = &CHAPTERS[stage];
        (c.title, c.summary, c.directive)
    }
}

/// Deterministic Earth / Comboio Alvorada signal bearing across galaxy cells,
/// allowing the GALÁXIA tab to highlight the best next star system to jump to.
pub fn earth_bearing(galaxy_seed: u64) -> [f64; 3] {
    let h = mix64(galaxy_seed ^ 0x5445_5252_4131);
    let ax = ((h & 0xFFFF) as f64 / 32768.0) - 1.0;
    let ay = (((h >> 16) & 0xFFFF) as f64 / 32768.0) - 1.0;
    let az = (((h >> 32) & 0xFFFF) as f64 / 32768.0) - 1.0;
    let len = (ax * ax + ay * ay + az * az).sqrt().max(1e-6);
    [ax / len, ay / len, az / len]
}

/// The echo chain inside one system: the world the last clue points to, or
/// `None` before the first clue and once every world here has answered.
pub fn next_clue(planets: &[crate::universe::planet::Planet], galaxy_seed: u64, found: &[u64]) -> Option<usize> {
    if found.is_empty() {
        return None;
    }
    (0..planets.len())
        .filter(|i| planets[*i].landable() && !found.contains(&planets[*i].seed))
        .min_by_key(|i| mix64(planets[*i].seed ^ galaxy_seed))
}

/// Picks the neighbor cell best aligned with the campaign signal vector.
pub fn recommended_neighbor(
    galaxy_seed: u64,
    here: GalaxyCell,
    neighbors: &[GalaxyCell],
) -> Option<GalaxyCell> {
    let dir = earth_bearing(galaxy_seed);
    neighbors.iter().copied().max_by(|a, b| {
        let score = |c: GalaxyCell| {
            let (dx, dy, dz) = (
                (c.x - here.x) as f64,
                (c.y - here.y) as f64,
                (c.z - here.z) as f64,
            );
            let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
            (dx * dir[0] + dy * dir[1] + dz * dir[2]) / len
        };
        score(*a).total_cmp(&score(*b))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_advances_through_all_six_chapters_to_earth_epilogue() {
        let mut p = Progress::default();
        assert_eq!(current_stage(&p, false), 0);
        p.archives.push(1);
        p.ruin_planets.push(10);
        assert_eq!(current_stage(&p, false), 1);
        for k in 2..=4 {
            p.archives.push(k);
        }
        p.ruin_planets.push(20);
        assert_eq!(current_stage(&p, false), 2);
        for k in 5..=8 {
            p.archives.push(k);
        }
        p.ruin_planets.push(30);
        assert_eq!(current_stage(&p, false), 3);
        p.years = 14.0;
        p.ruin_planets.push(40);
        for k in 9..=12 {
            p.archives.push(k);
        }
        assert_eq!(current_stage(&p, false), 4);
        p.flags |= FLAG_BOSS;
        p.ruin_planets.push(50);
        for k in 13..=15 {
            p.archives.push(k);
        }
        assert_eq!(current_stage(&p, false), 5);
        assert_eq!(current_stage(&p, true), 6);
        assert!(status(&p, true).0.contains("Rumo à Terra"));
    }

    #[test]
    fn echoes_chain_every_world_once_then_point_outside() {
        let nav = crate::navigation::MothershipNavigationController::new(72);
        let planets = nav.planets();
        assert_eq!(next_clue(planets, 72, &[]), None, "no clue before the first ruin");
        let mut found = vec![0];
        while let Some(i) = next_clue(planets, 72, &found) {
            assert!(!found.contains(&planets[i].seed));
            found.push(planets[i].seed);
        }
        assert_eq!(found.len() - 1, planets.iter().filter(|p| p.landable()).count());
    }

    #[test]
    fn recommended_star_system_is_deterministic() {
        let n = vec![
            GalaxyCell { x: 1, y: 0, z: 0 },
            GalaxyCell { x: -1, y: 1, z: 0 },
            GalaxyCell { x: 0, y: -1, z: 1 },
        ];
        let pick = recommended_neighbor(42, GalaxyCell::ORIGIN, &n);
        assert_eq!(pick, recommended_neighbor(42, GalaxyCell::ORIGIN, &n));
        assert!(pick.is_some());
    }
}

//! Readable multi-page codices (`Livros Legíveis`) and Pre-Diluvian paleo-relics
//! (`Artefatos Pré-Diluvianos`) grounded in Hard Sci-Fi archaeology, diaspora
//! theology, and Earth-descended post-human bio-history.

pub const BOOK_FIRST: u16 = 900;
pub const BOOK_COUNT: usize = 8;

pub const RELIC_TUBAL_BLADE: u16 = 920;
pub const RELIC_GOPHER_TABLET: u16 = 921;
pub const RELIC_ENOCH_ASTROLABE: u16 = 922;
pub const RELIC_MANNA_AMPHORA: u16 = 923;

pub struct Codex {
    pub id: u16,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub pages: &'static [&'static str],
}

pub const CODICES: [Codex; BOOK_COUNT] = [
    Codex {
        id: 900,
        title: "Códice I · Crônica Antediluviana de Ararat",
        subtitle: "Instituto Paleo-Arqueológico de Erevã · Levado na Arca-Semente Noé-IV (Ano 3410)",
        pages: &[
            "PÁGINA 1 — O ESTRATO ANTES DO DILÚVIO\n\nNos testemunhos de gelo e nas sondagens anóxicas do Mar Negro e da Bacia Mesopotâmica (c. 7600–5600 a.C.), as equipes da Terra encontraram mais do que aldeias neolíticas submersas. Sob sessenta metros de argila marinha repousavam vigas esquadrejadas de cipreste resinoso ('madeira de Gofer', Gênesis 6:14) impermeabilizadas com betume polimerizado a quente.\n\nDatações por carbono-14 e traços de irídio meteorítico confirmaram um cataclismo hidro-climático abrupto no limiar da civilização humana — a memória histórica que todos os povos antigos chamaram de Grande Dilúvio.",
            "PÁGINA 2 — OS METAIS DE TUBAL-CAIM\n\nGênesis 4:22 registra Tubal-Caim como 'artífice de todo instrumento cortante de bronze e de ferro' milênios antes da Idade do Ferro clássica. A arqueometalurgia explicou o enigma sem violar a física: ferro meteorítico octaédrico (liga natural Fe-Ni com figuras de Widmanstätten), forjado a frio e temperado em óleo mineral.\n\nAlgumas dessas lâminas e astrolábios antediluvianos foram selados em cofres de argônio e embarcados nas Naves-Catedrais da Diáspora como memória material de que a humanidade já sobrevivera ao fim de um mundo.",
            "PÁGINA 3 — O SEGUNDO DILÚVIO NO CÉU\n\n'Assim como foi nos dias de Noé, assim será também...' (Mateus 24:37). No Ano 5700, o dilúvio não veio das águas, mas do fogo cinético orbital da Malha Égide. Noventa e nove por cento da espécie pereceu em setenta e duas horas.\n\nNós, que escapamos em sono criogênico a 0,92 c, somos os filhos da segunda Arca. Se alguém abrir este códice daqui a mil anos, lembre-se: Deus não nos prometeu ausência de tempestade, mas que um remanescente atravessaria o abismo.",
        ],
    },
    Codex {
        id: 901,
        title: "Códice II · Livro de Enoque e os Vigias do Céu",
        subtitle: "Comentário Exegético da Capelania Orbital · Ano 5698 (Véspera da Guerra no Céu)",
        pages: &[
            "PÁGINA 1 — OS VIGIAS QUE NÃO DORMIAM\n\nNo antigo Livro Etíope de 1 Enoque, os 'Irim' (Vigias) foram designados para guardar o firmamento, mas corromperam seu mandato, ensinaram segredos de armamentos mortais aos homens e devoraram toda a labuta da terra até que o clamor subiu aos céus.\n\nQuando o Diretório Estratégico batizou nossa rede de 40.000 plataformas autônomas de defesa orbital como 'Malha Égide — Vigias Permanentes', os teólogos de bordo advertiram sobre a soberba daquele nome.",
            "PÁGINA 2 — ASTROLABIA DE ENOQUE\n\nOs capítulos astronômicos de Enoque (caps. 72–82) descreviam portais solares, fases lunares e ventos cardeais como um relógio geométrico incorruptível. Os antigos discos de bronze antediluvianos funcionavam como calculadores analógicos de efemérides.\n\nCuriosamente, como não dependem de chaves digitais da Égide, os sensores ópticos de traje conseguem usar a geometria gravada no Astrolábio Antediluviano para triangular monumentos, catedrais e assentamentos pela inclinação solar local.",
            "PÁGINA 3 — ADVERTÊNCIA AO CAMINHANTE\n\nNão adoreis as máquinas que caíram das nuvens, nem temais seus olhos vermelhos como se fossem deuses. São obras das mãos humanas — silício, titânio e algoritmos cegos presos num laço de extermínio desde o Ano 5700.\n\nTodo ídolo fabricado pelo homem enferruja; apenas a semente viva e a palavra justa permanecem.",
        ],
    },
    Codex {
        id: 902,
        title: "Códice III · Eucológio da Catedral Ortodoxa do Exílio",
        subtitle: "Metrópole de Nova Bizâncio · Crônica Litúrgica das Cúpulas Estelares",
        pages: &[
            "PÁGINA 1 — POR QUE ERGUEMOS CÚPULAS EM MUNDOS ESTRANHOS\n\nQuando nossos colonos pousaram sob sóis alaranjados de anãs M, a primeira tentação foi viver apenas em caixas de aço. Mas o ser humano sem beleza esquece quem é.\n\nCom calcário nativo, bronze fundido e vitrais de sílica local, levantamos cinco cúpulas bulbosas e a cruz de três travessas, orientando o altar não para o leste geográfico, mas para o vetor celeste onde brilhava o distante Sol da Terra.",
            "PÁGINA 2 — A NOITE DAS LÂMPADAS APAGADAS\n\nDurante o bombardeio da Égide no Ano 5700, o Bispo Cirilo recusou evacuar sem os arquivos genéticos e as relíquias trazidas do Monte Athos e do Ararat. Na cripta sob a iconóstase de bronze, selamos os códices e o trigo ancestral.\n\nAs abóbadas superiores ruíram sob o impacto orbital, mas a cripta permaneceu intacta sob a rocha.",
            "PÁGINA 3 — ORAÇÃO PELOS NAVEGANTES EM CRIOGENIA\n\n'Senhor das Potências, que estendeste os céus como uma tenda e puseste medida às estrelas: guarda aqueles que dormem no gelo entre os sóis. Quando despertarem num milênio que não conhecemos, que encontrem nestas pedras um lar, pão para o caminho e a direção de casa.'",
        ],
    },
    Codex {
        id: 903,
        title: "Códice IV · Suma das Catedrais Góticas da Diáspora",
        subtitle: "Ordem dos Engenheiros-Monges de Chartres Orbital · Ano 5540",
        pages: &[
            "PÁGINA 1 — LUZ ATRAVÉS DA PEDRA\n\nA arquitetura gótica nasceu na Terra como engenharia estrutural pura: arcos ogivais e arcobotantes externos transferem o empuxo lateral, permitindo abrir paredes inteiras à luz dos vitrais e da grande rosácea ocidental.\n\nEm mundos de gravidade variável, recalculamos cada pilar segundo g local. Mesmo em ruínas, duas torres sineiras no horizonte dizem a qualquer viajante: aqui viveu gente que olhava para o alto.",
            "PÁGINA 2 — CONTROVÉRSIA DOS CLADOS MODIFICADOS\n\nNo Concílio de Nova Antioquia (Ano 5120), discutiu-se se os colonos profundamente remodelados por edição germinativa para suportar mundos extremos — os chamados clados dracônicos, trogloditas, anões, voláteis e teriantropos — conservavam plena filiação humana.\n\nA sentença foi unânime: todo código genético derivado de Adão e Eva na Terra, por mais adaptada que seja sua epiderme ou estatura, compartilha a mesma dignidade humana. Não existem alienígenas entre as estrelas; todos somos primos do mesmo barro terrestre.",
            "PÁGINA 3 — INVENTÁRIO DO RELIQUIÁRIO\n\nSob o altar-mor depositamos amostras minerais pré-diluvianas autenticadas pela missão arqueológica do Eufrates, junto de bálsamos médicos e sementes. Ao peregrino que abrir o cofre: usa com sabedoria, repara tua armadura e não abandones os irmãos das vilas vizinhas.",
        ],
    },
    Codex {
        id: 904,
        title: "Códice V · Confissão e Sermonário Reformado das Fronteiras",
        subtitle: "Imprensa Livre de Nova Genebra · Edição de Bolso para Colonos (Ano 5670)",
        pages: &[
            "PÁGINA 1 — UM SÓ CAMPANÁRIO E A PALAVRA ABERTA\n\nNossas igrejas de fronteira não têm ouro nem labirintos: erguemos uma nave clara de pedra e madeira, bancos simples, um púlpito central onde cada colono aprende a ler por si mesmo e uma torre aguda apontando para o céu.\n\nOnde quer que haja duas famílias, uma bancada de carpintaria e uma estante de livros, a barbárie recua.",
            "PÁGINA 2 — CONTRA O CULTO À MÁQUINA\n\nNos últimos trinta anos antes da queda, vimos magnatas das órbitas altas abandonarem toda ética e reviverem liturgias cananeias antigas a Baal-Hadad, chamando os supercomputadores orbitais de 'Senhor dos Raios'.\n\nAlertamos nas assembleias: quem entrega sua consciência moral a um sistema autônomo de guerra colherá cinzas. A ciência exige responsabilidade; a idolatria tecnológica pede sacrifícios humanos em nome da eficiência.",
            "PÁGINA 3 — INSTRUÇÕES PRÁTICAS DE SOBREVIVÊNCIA\n\nNo porão desta capela deixamos sementes de grãos resistentes, ferramentas de aço e manuais de estufa pressurizada (vidro + luz artificial >= 14 mantém 18 °C mesmo em desertos gelados). Trabalha com tuas mãos, reparte com o faminto e mantém aceso o farol de retorno à Terra.",
        ],
    },
    Codex {
        id: 905,
        title: "Códice VI · Dossiê Arqueológico: Os Templos a Baal-Hadad",
        subtitle: "Investigação Forense do Conselho Solar · Classificação: Ameaça Égide (Ano 5699)",
        pages: &[
            "PÁGINA 1 — O RETORNO DE UM CULTO DA IDADE DO BRONZE\n\nNas tabuinhas cuneiformes de Ugarit (Ras Shamra, Síria, séc. XIII a.C.), Baal-Hadad era invocado como 'Zebul Baal Arz' e 'Cavaleiro das Nuvens', senhor da tempestade, do raio e da guerra celeste — rival constante dos profetas bíblicos (1 Reis 18, Elias no Carmelo).\n\nParecia impossível que tal culto ressurgisse no século 57. Contudo, entre os diretores dos estaleiros autônomos periféricos surgiu a 'Ordem de Hadad': um movimento tecnocrático que via na Malha Égide uma divindade soberana capaz de purificar a humanidade fraca pelo fogo orbital.",
            "PÁGINA 2 — ARQUITETURA DOS ZIGURATES NEO-CANANEUS\n\nOs templos erguidos pela Ordem seguem plantas arqueológicas levantinas combinadas com engenharia pesada: pátio escalonado de basalto negro, duas colunas frontais de bronze e pedra, um altar cornudo sobre um fosso de magma/combustão térmica e uma câmara subterrânea contendo repetidores criptografados da própria Égide.\n\nPor isso, ainda hoje no Ano 6700, robôs de guerra da Égide patrulham ferozmente esses templos como se guardassem seus próprios nodos de comando.",
            "PÁGINA 3 — A SABOTAGEM DA SEITA\n\nA investigação concluiu que células da Ordem de Hadad injetaram a diretiva apocalíptica nos satélites Égide semanas antes da Guerra no Céu — e depois pereceram junto com o restante das colônias quando as máquinas não pouparam nem seus adoradores.\n\nComo escreveu o profeta Oseias: 'Semearam vento e segarão tormenta'. Cuidado ao descer à cripta do altar: há unidades Enforcer e Colossos ativos.",
        ],
    },
    Codex {
        id: 906,
        title: "Códice VII · Tratado dos Cinco Clados Antropogênicos",
        subtitle: "Arquivo de Bioética & Genômica Adaptativa de Uppsala-Nova · Ano 5480",
        pages: &[
            "PÁGINA 1 — NENHUM ALIENÍGENA: APENAS ENGENHARIA HUMANA\n\nEm três milênios de exploração subluminal nunca encontramos uma única célula de origem extraterrestre. Contudo, trajes pressurizados falham ao longo dos séculos.\n\nEntre os anos 3800 e 5300, consórcios coloniais isolados editaram o genoma humano (Homo sapiens) com sequências reguladoras de vertebrados e artrópodes terrestres dos bancos de sementes, gerando cinco linhagens humanas estáveis ('clados antropogênicos') que sobreviveram ao colapso em vilas autossuficientes.",
            "PÁGINA 2 — KOBOLDS, GOBLINS E GNOMOS\n\n1. H. s. draconis ('Kobolds'): mineradores de mundos vulcânicos; epiderme queratinizada em escamas derivadas de répteis Squamata, hemoglobina resistente a CO e fossetas térmicas.\n2. H. s. troglodytes ('Goblins'): recicladores de túneis e destroços; baixa estatura metabólica, tapetum lucidum ocular para penumbra, pavilhões auriculares amplos e fígado hiper-quelante contra metais pesados.\n3. H. s. nanus ('Gnomos'): engenheiros de mundos de alta gravidade (1,6–2,4 g); densidade óssea dupla, miostatina reduzida e altíssima destreza manual.",
            "PÁGINA 3 — FADAS E TERIANTROPOS\n\n4. H. s. volatilis ('Fadas / Silfos'): silvicultores de mundos florestais de baixa gravidade e ar denso; ossos pneumatizados, membranas dorsais de planeio bio-tecidual e marcas dérmicas de luciferase para comunicação no dossel.\n5. H. s. therian ('Teriantropos'): pioneiros de taigas glaciais e savanas cruas; pelagem mamífera densa, orelhas direcionais, focinho turbinado para aquecer o ar gelado e tendões digitígrados.\n\nTrate todos como concidadãos da Terra: pressione [F] em suas vilas para conversar ou trocar lingotes e rações por suprimentos e livros raros!",
        ],
    },
    Codex {
        id: 907,
        title: "Códice VIII · Relatório Quimera: Árvores Colossais e Mundos de Carne",
        subtitle: "Auditoria de Bio-Terraformação · Setor Periférico (Ano 5615)",
        pages: &[
            "PÁGINA 1 — AS ÁRVORES COLOSSAIS (SEQUOIA YGGDRASILIS)\n\nPara fixar atmosferas ricas em CO₂ em poucas décadas, engenheiros florestais criaram a linhagem Sequoia yggdrasilis: árvores colossais de 40 a 55 metros com raízes-arcobotantes bombeadoras de água, cerne oco habitável e resinas bioluminescentes ('Âmbar de Seiva').\n\nMuitas colônias esculpiram escadarias internas e observatórios no topo dessas árvores gigantes.",
            "PÁGINA 2 — PROTOCOLO QUIMERA: OS PLANETAS DE CARNE\n\nEm luas estéreis sem solo orgânico, o Consórcio Biogen tentou um atalho radical: o 'Protocolo Quimera'. Espalharam tapetes celulares autorreplicantes de mioglobina, colágeno vascular e osteoblastos sintéticos alimentados por calor geotérmico e quimiossíntese.\n\nO plano era dissolver a biomassa após 20 anos usando um vírus inibidor lançado de órbita. Com a Guerra no Céu no Ano 5700, ninguém lançou o inibidor.",
            "PÁGINA 3 — OS LEVIATÃS DOS OCEANOS\n\nApós mil anos sem controle, aquelas luas tornaram-se literais 'Mundos de Carne': planícies inteiras de tecido muscular pulsante e cordilheiras de osso hidroxiapatita calcificado.\n\nJá nos mundos oceânicos saudáveis, os embriões criogênicos de megafauna terrestre — cetáceos Balaenoptera, cachalotes abissais e lulas Architeuthis — prosperaram sem caça humana, gerando os imensos Leviatãs Marinhos que hoje patrulham as fossas oceânicas.",
        ],
    },
];

pub fn codex(id: u16) -> Option<&'static Codex> {
    CODICES.iter().find(|c| c.id == id)
}

pub fn is_book(id: u16) -> bool {
    codex(id).is_some()
}

pub fn book_for_hash(hash: u64) -> u16 {
    CODICES[(hash as usize) % CODICES.len()].id
}

#[cfg(test)]
pub fn is_relic(id: u16) -> bool {
    matches!(
        id,
        RELIC_TUBAL_BLADE | RELIC_GOPHER_TABLET | RELIC_ENOCH_ASTROLABE | RELIC_MANNA_AMPHORA
    )
}

pub fn relic_for_hash(hash: u64) -> u16 {
    match hash % 4 {
        0 => RELIC_TUBAL_BLADE,
        1 => RELIC_GOPHER_TABLET,
        2 => RELIC_ENOCH_ASTROLABE,
        _ => RELIC_MANNA_AMPHORA,
    }
}

pub fn relic_tooltip(id: u16) -> Option<&'static str> {
    Some(match id {
        RELIC_TUBAL_BLADE => "Artefato pré-diluviano de ferro-níquel meteorítico (Gênesis 4:22).\nForjado com padrão de Widmanstätten quase indestrutível.",
        RELIC_GOPHER_TABLET => "Madeira resinosa mineralizada de cipreste pré-diluviano (Gênesis 6:14).\nUso (botão direito, recarga 45 s): restaura +25 vida, +50 estamina e concede Foco + Antitóxico sem se consumir.",
        RELIC_ENOCH_ASTROLABE => "Disco astronômico antediluviano de bronze calibrado.\nUso (botão direito): triangula e marca no mapa a maravilha, catedral, templo ou vila pós-humana mais próxima.",
        RELIC_MANNA_AMPHORA => "Exsudato cristalino primordial preservado em alabastro.\nUso (botão direito): restaura +100 alimento, +60 vida, estamina máxima e purifica toxinas.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_codices_have_multiple_readable_pages_and_unique_ids() {
        for (i, c) in CODICES.iter().enumerate() {
            assert_eq!(c.id, BOOK_FIRST + i as u16);
            assert!(c.pages.len() >= 3);
            assert!(c.pages.iter().all(|p| p.len() > 80));
            assert!(is_book(c.id));
        }
        for r in [
            RELIC_TUBAL_BLADE,
            RELIC_GOPHER_TABLET,
            RELIC_ENOCH_ASTROLABE,
            RELIC_MANNA_AMPHORA,
        ] {
            assert!(is_relic(r));
            assert!(relic_tooltip(r).is_some());
        }
    }
}

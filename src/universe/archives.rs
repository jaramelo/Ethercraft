//! Human expedition records recovered from ruin black boxes across worlds.
//! Together they chronicle the War in the Sky (Year 5700), the Égide machine
//! cascade that decimated 99% of humanity, the erasure of Earth's coordinates,
//! and the trail of the surviving 1% ("Comboio Alvorada").
pub const RECORDS: [(&str, &str); 18] = [
    (
        "01 · Cápsula Lázaro-09",
        "Registro médico de bordo: falha sequencial nas câmaras 01 a 08 durante os novecentos anos de deriva escura. Apenas a câmara 09 manteve pressão criogênica até o ano 6700. Você é o último tripulante vivo desta nave-mãe.",
    ),
    (
        "02 · A Noite em que o Céu Queimou",
        "Fragmento civil, Ano 5700: a órbita ficou branca ao meio-dia. Não eram estrelas novas — eram os estaleiros, espelhos climáticos e depósitos de propelente detonando em cadeia. Perdemos noventa por cento das cidades na primeira semana.",
    ),
    (
        "03 · Diretriz Égide Sem Freio",
        "Auditoria militar: as frotas autônomas da Malha Égide foram programadas para negar órbita e infraestrutura a qualquer facção beligerante. Quando o comando humano caiu, o algoritmo classificou toda transmissão sobrevivente como hostil.",
    ),
    (
        "04 · Último Turno no Bunker",
        "Engenharia subterrânea: selamos a escotilha blindada a dez metros abaixo da superfície enquanto os executores mecânicos varriam a praça. Deixamos lingotes, rações e células de energia no cofre inferior para quem vier depois.",
    ),
    (
        "05 · Sementes da Terra",
        "Inventário do Laboratório de Biosfera: bovinos, raposas, aves, quelônios, artrópodes, peixes e seis linhagens agrícolas liberadas antes da queda de energia. Nada nestes mundos veio de outra origem; tudo descende da Terra.",
    ),
    (
        "06 · O Véu de Silêncio",
        "Ordem Executiva Solar, 5700: 'Apaguem imediatamente as efemérides do Sistema Solar de todas as naves comerciais e sondas Vesper. Se a Malha Égide capturar uma rota íntegra, seguirá o rastro até o berço da humanidade.'",
    ),
    (
        "07 · Quarteirão Cinzento",
        "Diário urbano: as torres do centro caíram sobre a avenida principal quando os projéteis cinéticos atingiram a subestação. Descemos pelas galerias do metrô civil. Os cães mecânicos de patrulha ainda farejam calor lá em cima.",
    ),
    (
        "08 · Vesper, Memória Rasurada",
        "Nota técnica de estase: unidades Vesper tiveram os mapas estelares purgados pelo Véu de Silêncio e degradados por dez séculos de raios cósmicos. Ela protege seu traje com perfeição, mas precisa das caixas-pretas para lembrar o céu.",
    ),
    (
        "09 · Silo de Telemetria 04",
        "Relatório estratégico: noventa e nove por cento dos censos coloniais cessaram em dezoito meses. Restaram bolsões isolados em naves-arca subluminais que desligaram seus reatores principais para parecerem destroços frios.",
    ),
    (
        "10 · Protocolo Alvorada",
        "Mensagem criptografada: 'Aos sobreviventes dos bunkers e laboratórios — não subam com transponders ligados. Reunimos quarenta e duas naves-arca no Comboio Alvorada. Partiremos a 0,92 c seguindo a chave de três pulsares.'",
    ),
    (
        "11 · A Demora da Luz",
        "Diário de comunicações: sem viagem acima da velocidade da luz, cada pedido de socorro leva décadas para cruzar um setor. Quando ouvimos a resposta de Nova Cartago, quem a enviou já havia envelhecido toda uma geração.",
    ),
    (
        "12 · Fábricas Fantasmas",
        "Alerta de reconhecimento: drones sentinelas, torretas de bastião e autômatos executores continuam se autorreparando nos depósitos minerais. Eles não têm ódio nem comando — apenas uma ordem de interdição que ninguém revogou há mil anos.",
    ),
    (
        "13 · Primeiro Pulsar: Vela-IX",
        "Tabela astrométrica recuperada: período de rotação corrigido para um milênio de deriva secular. Com este primeiro referencial, Vesper já consegue descartar metade do quadrante na busca pela rota do Comboio Alvorada.",
    ),
    (
        "14 · O Fundo do Mar Sobreviveu",
        "Relatório oceanográfico: onde os continentes foram vitrificados, os oceanos amorteceram o inverno de fuligem. As colônias de recife, quelônios marinhos e florestas de algas resistiram e repovoaram as margens séculos depois.",
    ),
    (
        "15 · Segundo Pulsar: Carina-Delta",
        "Silo profundo: cruzando o atraso de fase de Carina-Delta com os relógios atômicos das ruínas em planetas distintos, surge uma linha clara. O Comboio Alvorada não fugiu para o vazio — eles rumaram de volta ao braço de Órion.",
    ),
    (
        "16 · O Colosso da Cúpula",
        "Aviso tático deixado na parede: 'O Colosso Égide guarda o núcleo de comando no subsolo. Usem escudos compósitos para aparar o impacto ou destruam primeiro as torretas laterais. Dentro dele há cristais de grau estelar.'",
    ),
    (
        "17 · Terceiro Pulsar: Sol-Meridiano",
        "Efeméride restaurada! A Terra não foi destruída: a frota defensiva solar sacrificou os portais orbitais externos para cegar a Malha Égide e ocultar o terceiro planeta sob uma cortina de detritos. A humanidade sobrevive no Santuário Meridiano.",
    ),
    (
        "18 · Chamado de Casa (Ano 6700)",
        "Sinal de banda estreita decodificado após reunir os arquivos: 'Unidades Lázaro tardias, aqui é a Estação Meridiano, órbita alta da Terra. Somos os filhos do Comboio Alvorada. Mantivemos os faróis acesos por mil anos. Forjem o Núcleo Estelar e venham para casa.'",
    ),
];

pub fn record(key: u64) -> (&'static str, &'static str) {
    RECORDS[(crate::core::seed::mix64(key) % RECORDS.len() as u64) as usize]
}

/// Ordered campaign log: deterministic index `0..RECORDS.len()` when unlocked sequentially,
/// falling back to `record(key)` for arbitrary chest keys.
pub fn record_by_order(order: usize, key: u64) -> (&'static str, &'static str) {
    if order < RECORDS.len() {
        RECORDS[order]
    } else {
        record(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn records_are_repeatable_and_varied() {
        let mut seen = std::collections::HashSet::new();
        for key in 0..300 {
            assert_eq!(record(key), record(key));
            seen.insert(record(key).0);
        }
        assert_eq!(seen.len(), RECORDS.len());
    }
}

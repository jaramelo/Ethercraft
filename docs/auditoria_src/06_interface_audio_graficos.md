---

# CAPÍTULO 6 — INTERFACE, ÁUDIO E GRÁFICOS

## 6.1 O HUD

O HUD permanente é enxuto:

| Elemento | Onde | O que mostra |
|---|---|---|
| **Quatro barras** | Centro inferior | Vida, O₂, Energia, Alimento (0–100) |
| **Hotbar** | Centro inferior | 9 slots, ícone, quantidade, seleção |
| **Item na mão** | Abaixo da hotbar | Nome e durabilidade (`usos/durabilidade`) |
| **Peso** | Abaixo da hotbar | `kg atual / capacidade` |
| **Dica de contexto** | Centro | "F: domesticar", "F: trocar", etc. |
| **Canal da Vesper** | Canto superior | Falas, avisos e objetivo atual |
| **Alvo** | Topo central | Nome e vida do inimigo mirado |
| **Progresso de pesquisa** | Topo | Barra de 120 s no planeta |
| **Transferência** | Centro | Barra de voo e fase |
| **Geoscan** | Canto inferior direito | Composição da rocha sob os pés |
| **Debug** | Canto superior esquerdo | FPS, XYZ, face, altitude, bioma, seed (F3) |

**O que está bom:** o HUD responde à pergunta "eu consigo sobreviver agora?" com quatro barras grandes e legíveis. A hotbar mostra durabilidade e peso no mesmo lugar. A Vesper ocupa pouco espaço e pode ser silenciada.

**O que falta:**
- **Dose e temperatura** só aparecem dentro do painel do traje, não no HUD. Em um mundo radioativo, o jogador precisa abrir o inventário para saber se está morrendo.
- **Perigos P4** não têm HUD nenhum. O jogador vê a vida caindo, mas não vê "calor 4, proteção 2".
- **Bússola:** não há indicador de norte, de nave ou de marcador. O jogador se orienta pelo terreno e pelo mapa.
- **Marcadores no mundo:** ruínas, baús, morte e nave não têm waypoint persistente na tela.
- **Escala de UI:** não há opção de aumentar fonte ou HUD. Em 4K, os textos pequenos ficam minúsculos.

**Recomendação:** uma linha de "telemetria do traje" no canto inferior direito, com os cinco perigos, a dose e a temperatura. Custa pouco e resolve o maior buraco de informação do jogo.

## 6.2 Mochila, fabricação e equipamento

A tecla E abre três janelas ao mesmo tempo:

1. **Traje e progresso** (direita): 9 slots de equipamento, resumo de O₂/bateria/dose/temperatura e o painel de progresso/objetivos.
2. **Fabricação** (esquerda): estação atual, busca, categoria, "somente disponíveis", lista de receitas e o botão de reparo.
3. **Mochila** (centro): 36 slots, organização, transferência e descarte.

**Recursos da interface:**
- Busca por receita ou material.
- Sete categorias: Tudo, Ferramentas, Armas, Traje, Comida, Construção, Recursos.
- Filtro "somente disponíveis".
- Shift+clique transfere pilha; clique direito divide.
- Arrastar da mochila para o slot do traje equipa.
- Botão "Reparar ferramenta da mão" com prévia e custo no tooltip.
- Catálogo criativo (F6) para equipar qualquer item na hotbar.

**O que está bom:** a busca e o filtro são essenciais e funcionam. O botão de reparo com prévia é uma boa solução para uma ação destrutiva. A separação em três janelas mantém o contexto.

**O que falta:**
- **36 slots para 78 tipos de recurso.** É a conta que não fecha (capítulo 3). A mochila vira um quebra-cabeça de gestão.
- **Sem abas:** as três janelas ficam abertas ao mesmo tempo, competindo por espaço em telas pequenas.
- **Sem comparação:** ao equipar um traje, o jogador não vê lado a lado a proteção atual e a nova.
- **Sem "guardar tudo":** a mochila não tem um botão de depósito rápido em baú (o baú tem "Guardar tudo", mas a mochila não tem "Enviar para a nave").
- **Sem ordenação automática da mochila:** o baú tem "Organizar"; a mochila não.
- **Sem atalho para a nave:** o jogador não pode acessar o armazenamento da nave à distância.

**Recomendação:** uma aba "Recursos" separada, com pilhas de 256/999 para elementos e materiais, e um botão "Enviar para a nave" que funcione a partir de qualquer lugar (com custo de tempo ou energia). Isso reduz a fricção sem remover a decisão de carga.

## 6.3 Mapa, navegação e arquivos

### Mapa (M)

- Scanner orbital do planeta atual.
- Mostra relevo, biomas, ruínas, maravilhas, naufrágios e o local de pouso.
- Permite marcar um destino e pousar nele.
- O marcador é preservado após o pouso.

### Navegação (N)

- **Aba Sistema:** planetas e luas, com classe, temperatura, pressão, vida e recursos.
- **Aba Galáxia:** células vizinhas, rota do sinal e o salto a 0,92 c.
- A Rota do Sinal recomenda o vizinho mais alinhado com a direção da Terra.
- O painel mostra anos de viagem e tempo a bordo.

### Dossiê (K)

- Campanha: capítulo atual, resumo, diretriz e progresso.
- Caixas-pretas recuperadas: 18 registros.
- Leitor de códices: 8 livros.
- Objetivos: 20 marcos com XP.
- Seleção de faixa: 20 músicas, com opção automática.

**O que está bom:** o mapa e a navegação são a melhor parte da interface. A Rota do Sinal dá propósito ao salto, e o dossiê reúne a narrativa em um lugar. A seleção de faixa é um luxo raro em betas.

**O que falta:**
- **Ficha de ameaça:** o painel de sistema mostra classe e vida, mas não os cinco perigos nem o Mark recomendado. O jogador descobre o calor de um mundo depois de pousar.
- **Filtro:** não há como filtrar planetas por recurso, perigo ou vida.
- **Marcadores:** não há como anotar "aqui tem titânio" ou "voltar depois".
- **Histórico:** não há registro de onde o jogador já esteve, o que já coletou ou quais ruínas já abriu.
- **Comparação:** não há como comparar dois planetas lado a lado.

**Recomendação:** a ficha de ameaça no painel de sistema é a melhoria de interface com melhor custo-benefício do jogo. Ela existe em dados (`planet_hazards`) e só precisa ser desenhada.

## 6.4 Acessibilidade e conforto

O jogo tem opções reais de conforto:

| Opção | Faixa | Padrão |
|---|---|---|
| Tela cheia | liga/desliga | ligada |
| FOV | 55–95° | 70° |
| Sensibilidade | 0,9–3,6 | 1,8 |
| Chunks de renderização | 1–6 | 3 |
| Volume | 0–100% | 70% |
| Tutorial da Vesper | liga/desliga | ligado |
| Pulo automático | liga/desliga | ligado |
| Balanço de câmera | 0–1 | 0,6 |
| FOV dinâmico | liga/desliga | ligado |

**O que está bom:** o balanço de câmera ajustável e o FOV dinâmico opcional são escolhas de conforto que muitos jogos comerciais não têm. O pulo automático ajuda em terreno acidentado.

**O que falta:**
- **Remapeamento de teclas:** não existe. O jogador precisa decorar WASD, E, M, N, K, J, F, Ctrl, Shift.
- **Controle:** não há suporte a gamepad.
- **Escala de UI:** não há.
- **Daltonismo:** não há modos de cor; os perigos usam vermelho/verde.
- **Legendas:** a Vesper é texto, mas não há legendas para sons de criatura, passos ou combate.
- **Aviso de fotossensibilidade:** relâmpagos e flashes não têm aviso.
- **Pausa tátil:** não há indicador de "jogo pausado" claro fora do menu.

**Recomendação:** remapeamento e escala de UI são as duas mais importantes. Depois, um modo de alto contraste para os perigos. Nada disso exige engine nova.

## 6.5 Áudio

### Música

O jogo tem **20 faixas procedurais** compostas em tempo real, mais faixas OGG de tema. As 20 são organizadas por humor:

| # | Título | Humor |
|---|---|---|
| 01 | Alvorada em Lázaro-09 | Espaço & Despertar |
| 02 | Brisa nas Clareiras | Campos & Bosques |
| 03 | Pétalas Sob Dois Sóis | Bosques Floridos |
| 04 | Deriva Relativística (0,92 c) | Cruzeiro Interestelar |
| 05 | Marés Tranquilas | Costas & Recifes |
| 06 | Fossa Bioluminescente | Oceano Profundo |
| 07 | Cristais na Penumbra | Subsolo & Geodos |
| 08 | Águas Subterrâneas | Cavernas & Grutas |
| 09 | Neve Sobre o Escudo Antigo | Tundra & Taiga |
| 10 | Aurora Criogênica | Mundos Gelados |
| 11 | Dunas ao Luar | Savana & Deserto |
| 12 | Oásis Termal | Piscinas Minerais |
| 13 | Cinzas Que Esfriam | Basalto & Bruma |
| 14 | Cerne da Árvore Colossal | Dossel & Âmbar |
| 15 | Cúpulas do Exílio | Catedral Ortodoxa |
| 16 | Luz na Rosácea | Catedral Gótica |
| 17 | Coral das Estrelas | Capela Reformada |
| 18 | Lareira dos Clados | Vilas Pós-Humanas |
| 19 | Memórias Antes do Dilúvio | Relíquias & Noite |
| 20 | O Chamado da Terra | Horizonte & Esperança |

**Como a música é escolhida:** o contexto (`AudioCtx`) define um tema: Combate, Sagrado, Santuário, Espaço, Caverna, Oceano, Frio, Deserto, Selva, Vulcânico ou Fronteira. Cada tema tem uma lista de faixas. Em temas pacíficos, 3 de 4 vezes o jogo usa uma das 20 procedurais; nas catedrais e vilas, sempre. Combate corta a música antiga rápido (fade 3,0) e usa `combat_loop`.

**O que está bom:** a música procedural é original, leve e não repete samples. A transição para combate é rápida. A seleção manual de faixa é um bom recurso. As 20 faixas cobrem os biomas principais.

**O que falta:**
- **Música reativa:** não há camadas que entram e saem com perigo, saúde ou descoberta. A faixa é trocada inteira.
- **Áudio espacial:** os efeitos não têm posição 3D nem atenuação por distância. Um inimigo atrás do jogador soa igual a um na frente.
- **Voz:** a Vesper é texto; não há voz sintetizada.
- **Mixagem:** não há controle separado de música, efeitos e ambiente; só o volume master.
- **Silêncio:** não há momentos de silêncio planejados; o jogo sempre tem uma cama sonora.

**Recomendação:** o áudio espacial é a melhoria mais impactante. Um sistema simples de pan e atenuação por distância para passos, criaturas e máquinas já mudaria a sensação de presença. Depois, camadas de música por perigo.

### Ambiente e efeitos

- Até **3 camadas** de ambiente: base, detalhe local e clima.
- Camadas sintetizadas para vácuo, pressão, blizzard, vulcão, metano, radiação, metal.
- Arquivos para vento, folhas, rio, caverna, fogo, casco.
- Trovões ocasionais em chuva ácida e quase constantes em tempestade permanente.
- Passos, mineração, colocação, quebra, baú, dano, golpe, tiro, planta, colheita, comer, UI.

**O que está bom:** a ambientação por bioma é coerente e o vácuo tem tratamento próprio (sem vento, só o traje). O trovão por clima é um detalhe que vende a tempestade.

**O que falta:**
- **Distinção de superfície:** passos em pedra, areia, metal e água usam sons diferentes, mas o volume e o timbre não variam com o material de forma dramática.
- **Fauna:** os sons de animais são genéricos e não localizados.
- **Máquinas:** a impressora, a fornalha e as bancadas não têm loop próprio; a fornalha tem som próximo, mas a impressora não.
- **Sobrecarga:** em combate com muitos inimigos, os clips competem sem priorização.

## 6.6 Gráficos

### Pipeline

- **API:** wgpu com Vulkan ou DirectX 12; não há modo CPU.
- **Mundo:** voxels de **1,0 m** (`VOXEL_SIZE_M = 1.0`), chunks de 32³ (32 m), malhas por chunk com greedy meshing.
- **Streaming:** casca de superfície — o bloco 3×3×3 ao redor do jogador (para escavação e cavernas) mais todos os chunks que cruzam a superfície num raio horizontal de `2 × raio`. O menu oferece raio 1–6 e o padrão é **3**, o que dá **6 chunks = 192 m de raio / 384 m de diâmetro**. No máximo (6) são 12 chunks = 384 m de raio / 768 m de diâmetro. `Game::stream_radius` nasce com 5, mas `Preferences::default().chunks = 3` sobrescreve o valor no início da partida (`window.rs:1868`); o comentário “menu radius 5 → 10 chunks = 320 m” em `streamer.rs:295` está defasado. A medição de **1.331 chunks** após 10 s de caminhada foi feita com raio 5, não com o padrão atual.
- **LOD:** terreno distante com malhas grosseiras, normais suaves e material amostrado na superfície real.
- **Nuvens:** camada volumétrica a 700 m, 320 m de espessura, ray-march com fBm de 5 oitavas e sombra Beer–Lambert.
- **Sombras:** mapa direcional de **2048²**, cobrindo um quadrado ao redor da câmera, com bias por inclinação.
- **Partículas:** pipeline de compute na GPU.
- **Personagem:** primeira e terceira pessoa, com colisão de câmera contra voxels.
- **Arte:** texturas pixel-art por bloco, ícones de item, arte de nave, scanner planetário, vista orbital.

**O que está bom:** para uma beta em Rust, o pipeline é ambicioso. As nuvens volumétricas, o shadow map e o LOD dão profundidade ao mundo. A terceira pessoa com colisão é um detalhe que muitos jogos indie erram. O céu por classe e o clima por família vendem a fantasia.

**O que falta:**
- **Equivalência visual:** as malhas de atores e casco são simples; não há animação facial, tecido ou cabelo.
- **LOD:** as transições podem aparecer, principalmente em relevo íngreme.
- **Iluminação:** não há GI, reflexos ou refração; a água é uma superfície com cor e profundidade.
- **Pós-processamento:** não há bloom, DOF, motion blur ou TAA descritos no código.
- **Escala:** não há montanhas de 2 km nem fossas abissais; o relevo máximo é de algumas centenas de metros.
- **Performance:** o último p99 medido foi 18,3 ms em um i5-4590/RX 580, **antes da v8**. A v8 adicionou relevo, luas, feições e clima; não há benchmark atualizado.

### O problema da medição

O benchmark antigo (seed 12345, 45 s de caminhada) mostrava:

| Versão | p50 | p95 | p99 | Máx | Quadros > 50 ms |
|---|---|---|---|---|---|
| Final | 16,7 ms | 17,9 ms | 18,3 ms | 92,8 ms | 1 de 2.515 |

Isso é bom para 60 Hz, mas foi medido em **uma** máquina e **antes** da v8. A v8 aumentou a carga de geração, o número de classes, as luas e o clima. É provável que o p99 atual seja maior. Sem um benchmark novo, qualquer promessa de desempenho é fé.

**Recomendação:** rodar o benchmark existente (`tools/bench-v8.ps1`) em três máquinas: uma integrada, uma intermediária e uma de alto desempenho. Publicar p50/p95/p99 e o pior frame. Se o p99 passar de 25 ms, priorizar otimização antes de conteúdo.

## 6.7 A apresentação da primeira hora

O jogador vê, nesta ordem:

1. **Menu principal** com planeta animado, título e botões.
2. **Biblioteca de universos** com saves, tamanho e data.
3. **Tela de carregamento** com dica e barra.
4. **Despertar na nave**, com a Vesper falando.
5. **Mapa orbital** e escolha de destino.
6. **Descida** de 8 s com fases nomeadas.
7. **Superfície**, com HUD, hotbar e dicas.

**O que está bom:** a sequência é cinematográfica para um jogo indie. O menu com planeta, a descida com fases e a voz da Vesper criam expectativa.

**O que falta:**
- **Transição:** o carregamento pode ser longo na primeira execução (compilação de shaders).
- **Tutorial:** a Vesper fala, mas não há uma tela de controles.
- **Primeiro objetivo:** o jogador não sabe o que fazer depois de pousar além de "minerar".
- **Feedback de progresso:** a primeira bancada é um salto de fé (capítulo 1).

## 6.8 Veredito do capítulo

A camada visual e sonora é **melhor do que a média das betas**, e a interface é funcional. O problema não é falta de recursos: é **falta de hierarquia e feedback**. O jogador tem informação demais escondida em menus e informação de menos no HUD. Os cinco perigos, a dose, a temperatura e o Mark recomendado existem nos dados, mas não chegam ao lugar onde o jogador decide.

**As cinco correções de maior impacto:**
1. **Telemetria do traje no HUD** (perigos, dose, temperatura). (P1, S)
2. **Ficha de ameaça no painel de sistema** (Mark recomendado). (P1, S)
3. **Áudio espacial** para criaturas, passos e máquinas. (P1, M)
4. **Remapeamento de teclas e escala de UI.** (P1, M)
5. **Benchmark pós-v8** em três máquinas. (P1, M)

O capítulo 7 trata da qualidade técnica: arquitetura, dívida, testes, saves e empacotamento.

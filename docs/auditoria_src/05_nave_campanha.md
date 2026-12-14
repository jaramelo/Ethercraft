---

# CAPÍTULO 5 — NAVE, VIAGEM E CAMPANHA

## 5.1 A nave-mãe Lázaro-09

A nave-mãe não é um cenário decorativo: é uma **grade de voxels móvel**, com coordenadas locais próprias, gravidade local e um casco que pode ser furado, construído e atravessado. As dimensões reais:

| Propriedade | Valor |
|---|---|
| Células internas (meio-extensão) | 18 × 4 × 30 |
| Tamanho total | 37 × 9 × 61 células |
| Tamanho em metros (célula de 1 m) | **37 × 9 × 61 m** |
| Conveses | 1 (com pé-direito de ~4 m) |
| Corredor central | 6 células de largura (3 m) |
| Salas | Ponte à proa, câmara criogênica, três salas laterais vazias |
| Portas | 3 m de largura e altura |
| Casco | Titânio, com costelas de aço e faixas de piso |
| Iluminação | Lâmpadas embutidas no teto a cada 6 células |

**O que existe a bordo:**
- A **impressora Fab-Core**, acessível pelo menu de fabricação (não é um bloco físico; é uma estação abstrata).
- A **ponte**, com o painel de navegação (N) e o mapa (M).
- A **câmara criogênica**, cenário do despertar.
- **Salas vazias** que o jogador pode mobiliar com blocos.
- A **SSTO** acoplada ao lado externo.

**O que não existe a bordo:**
- Bancadas de fabricação (química, trajes, forja, eletrônica).
- Cama ou leito de descanso.
- Baú ou contêiner dedicado.
- Cozinha, estufa ou agricultura.
- Qualquer máquina funcional além da impressora.

O LEIA-ME é honesto: "O mobiliário decorativo da nave não implica máquinas funcionais". Mas o jogador que vê três salas vazias e uma impressora espera poder montar uma oficina. Hoje, a nave é um **menu com corredor**: o jogador entra, imprime, sai.

**Diagnóstico:** a nave é o lugar mais visitado do jogo e o menos jogável. Ela não tem loop próprio. A P6 promete "a nave cresce", mas o problema não é tamanho: é **função**. Uma sala de 3×3 m com uma bancada já mudaria o ritmo.

**Recomendação:** na P6, permitir **módulos de sala** imprimíveis:
- **Oficina:** uma bancada de campo que cobre Montagem e Forja.
- **Laboratório:** Química e Eletrônica.
- **Enfermaria:** cura passiva e antitoxinas.
- **Estufa:** crescimento de cultivos com luz artificial.
- **Depósito:** 40 slots virtuais para recursos.

Cada módulo seria um bloco grande, impresso na Fab-Core, instalado numa sala. Isso dá à nave uma progressão própria e resolve o problema das bancadas só na superfície.

## 5.2 A SSTO

A nave de pouso é um veículo assistido, não um simulador. O perfil de voo é explícito:

| Parâmetro | Valor |
|---|---|
| Duração do trânsito assistido | 8 s |
| Distância horizontal no perfil | 40 km |
| Órbita | 250 km de altitude |
| Teto de serviço (atmosfera) | 200 km |
| Arrasto atmosférico | 1,4 × 10⁻⁴ linear na velocidade, escalado pela densidade |
| Velocidade terminal na superfície (1 g) | ~200 m/s |
| Tempo máximo de espera por terreno | 6 s |
| Candidatos de pouso remoto | 7 posições em anel (12–28 m) |

**Fases do voo:**
- **Descida:** queima de desórbita → reentrada → descida propulsada → pouso final.
- **Subida:** decolagem vertical → giro gravitacional → queima de circularização → acoplagem (ou órbita livre).

**Pouso remoto:** o jogador a pé pode chamar a SSTO. O jogo procura um pad seco e livre num anel de até 28 m, testando uma pegada de 6×6 m e 10 m de altura livre. Se não houver, recusa com uma mensagem clara. O desvio de pouso também evita cristais, mesas e lava.

**Órbita livre:** a SSTO pode ficar em órbita independente e acelerar o tempo em 1–128×. Qualquer entrada de movimento cancela o timewarp. Isso é útil para esperar o amanhecer ou uma tempestade passar.

**O que está bom:** o perfil de 8 s é curto o suficiente para não irritar e longo o suficiente para dar espetáculo. A espera máxima de 6 s resolve o bug de ficar preso a 21 km. O pouso remoto é generoso e funciona.

**O que falta:**
- **Combustível:** a SSTO não gasta nada. O jogador pode descer e subir infinitas vezes sem custo. Isso remove a tensão logística da fantasia.
- **Dano:** a SSTO não pode ser destruída, nem por lava, nem por tempestade, nem por colisão.
- **Interior:** o jogador não anda dentro da SSTO; ela é uma transição.
- **Personalização:** não há pintura, módulos ou upgrades.
- **Risco:** pousar em um mundo hostil não exige preparação de voo, só de traje.

**Recomendação:** um custo baixo de propelente (fabricado com H e O₂) e um "checklist de voo" no mapa (traje, oxigênio, bateria, combustível) já criariam a sensação de expedição. Não é preciso simular química de propelente; basta um recurso e uma barra.

## 5.3 Viagem interestelar

O universo é dividido em células de **12 anos-luz**. A nave viaja a **0,92 c** — nada mais rápido que a luz. Cada salto para uma célula vizinha leva:

```
anos = distância_em_células × 12 / 0,92
tempo_a_bordo = anos × sqrt(1 − 0,92²) = anos × 0,392
```

| Distância | Anos no calendário | Anos a bordo |
|---|---|---|
| 1 célula | 13,0 | 5,1 |
| 2 células | 26,1 | 10,2 |
| 3 células | 39,1 | 15,3 |
| 10 células | 130,4 | 51,1 |

O jogo começa no **ano 6700**, exatamente mil anos após a Guerra no Céu (5700). Cada salto soma anos ao calendário e o tempo a bordo é descontado pelo fator de Lorentz. A Vesper anuncia "Despertar concluído: X anos no calendário, Y a bordo".

**O que está bom:** a escolha de 0,92 c é coerente com a lore e com a escala. O tempo a bordo dá peso à viagem sem exigir simulação. O ano 6700 e a diáspora de mil anos são uma boa fundação narrativa.

**O que falta:**
- **Custo:** o salto é gratuito. Não há combustível, energia, desgaste ou risco.
- **Escolha:** o jogador só pode saltar para células vizinhas; a yet "Rota do Sinal" recomenda a melhor direção, mas não há razão para visitar outra.
- **Eventos:** nada acontece durante os 13 anos. Não há encontros, avarias, sinais ou desvios.
- **Mapa:** a galáxia é uma grade de células com sistemas gerados; não há nomes, história ou marcos visíveis antes de chegar.
- **Consequência:** como o universo é regenerado a cada salto e o tempo não afeta nada, viajar é abrir um menu.

**Recomendação:** transformar o salto em uma **expedição de 3 escolhas**:
1. **Rota:** rápida (mais anos, menos desgaste), segura (mais tempo, menos risco) ou desconhecida (evento aleatório).
2. **Carga:** quanto mais massa, mais lento e mais caro.
3. **Sinal:** a Rota do Sinal dá um bônus de precisão; seguir às cegas pode levar a um sistema vazio.

Não é preciso um minijogo longo. Um cartão de três escolhas e um evento por salto já dariam textura à viagem.

## 5.4 A campanha "O Rastro da Terra"

A campanha tem **seis capítulos** e é dirigida por marcos, não por missões:

| Capítulo | Título | Requisitos para avançar |
|---|---|---|
| I | Despertar após um Milênio | 1 arquivo de caixa-preta |
| II | Bunkers e o Véu de Silêncio | 2 planetas com ruínas + 4 arquivos |
| III | Cidades Cinzentas e o Comboio Alvorada | 3 planetas + 8 arquivos |
| IV | Triangulação Interestelar | 1 salto interestelar + 4 planetas + 12 arquivos |
| V | Quebrando o Bloqueio Égide | 1 Colosso derrotado + 5 planetas + 15 arquivos |
| VI | O Chamado da Terra | Forjar o Núcleo Estelar |
| — | Epílogo | Núcleo Estelar no inventário + objetivo 11 concluído |

**Conteúdo narrativo:**
- **18 registros de arquivo** (`universe/archives.rs`), do registro médico da Lázaro-09 ao chamado da Estação Meridiano.
- **8 códices** (900–907), sobre Ararat, Enoque, catedrais ortodoxa/católica/protestante, Baal, clados antropogênicos e mundos de carne.
- **4 relíquias** (920–923): Lâmina de Tubal-Caim, Tábua de Gofer, Astrolábio de Enoque, Ânfora do Maná.
- **7 tipos de ruína:** Abrigo, Laboratório, Destroço, Bunker, Cidade em Ruínas, Cofre de Comando, Torre de Relé.
- **10 maravilhas:** Árvore Colossal, 3 catedrais, Templo de Baal e 5 vilas (Kobold, Goblin, Gnomo, Fada, Teriantropo).

**Como uma caixa-preta funciona:**
1. O jogador abre um baú de ruína.
2. O baú recebe 8 slots de loot determinístico.
3. Em 1 de cada 3 baús, um slot recebe um códice.
4. Na primeira abertura, o arquivo é registrado, o diário abre e o jogador ganha 25 XP.
5. Em 1 de cada 3 baús, um defensor surge: 1/6 de chance de ser um **Colosso Égide** (140 HP), o resto um **Autômato Executor** (48 HP).
6. O progresso de capítulo é recalculado; se avançou, a Vesper anuncia o novo capítulo.

**O que está bom:** a estrutura é elegante. O jogador não precisa aceitar missões; ele explora e a história avança. Os 18 registros contam uma história coerente e com um final esperançoso. A ligação entre arquivos, planetas e salto interestelar força uma travessia real pelo universo.

**O que está fraco:**
- **A campanha ignora a progressão industrial.** Nenhum capítulo exige elemento, impressora, bancada ou traje Mark. Um jogador com equipamento de pedra pode chegar ao capítulo VI.
- **O Núcleo Estelar está no lugar errado.** O capítulo VI diz "Forje o Núcleo Estelar na Forja de Precisão ou nave-mãe". Essa "Forja de Precisão" não existe. A receita real (570) é da **Bancada de Montagem**: 8 lingotes de ouro + 8 cristais lapidáveis + 16 lingotes de bronze. É uma receita de tier 2, acessível cedo.
- **O final é texto.** Forjar o Núcleo Estelar não dispara cutscene, créditos, conquista ou mudança no universo. A tela de campanha passa a dizer "Rumo à Terra", e o jogo continua.
- **Os arquivos são aleatórios.** `record(key)` usa hash; o jogador pode receber o registro 18 antes do 1. O `record_by_order` só é usado na interface, não na coleta. A ordem narrativa se perde.
- **Os códices são opcionais e raros.** 1/3 dos baús, 8 títulos; um jogador pode terminar a campanha sem ler nenhum.
- **As vilas não têm papel.** Os clados trocam itens, mas não dão missões, informação ou consequência.

**Recomendação (a mais importante do documento):** amarrar a campanha à progressão:

| Capítulo | Novo requisito |
|---|---|
| I | 1 arquivo |
| II | 2 planetas, 4 arquivos **e Mark I** |
| III | 3 planetas, 8 arquivos **e Bancada Química + Estação de Trajes** |
| IV | salto, 4 planetas, 12 arquivos **e Mark III** |
| V | Colosso, 5 planetas, 15 arquivos **e Mark IV** |
| VI | **Fabricador Mestre** e Núcleo Estelar fabricado nele |

Isso não bloqueia o jogador que quer explorar; ele continua podendo pousar em qualquer mundo. Só impede que a história termine sem que ele tenha visto a parte mais original do jogo. E dá ao Fabricador Mestre o papel de ápice que hoje falta.

## 5.5 Ruínas, maravilhas e o que há dentro

### Ruínas

| Tipo | O que o jogador encontra |
|---|---|
| **Abrigo** | Estrutura pequena, baú, cama, sometimes suprimentos |
| **Laboratório** | Salas, equipamento, caixa-preta, robôs |
| **Destroço** | Nave caída, sucata, loot, perigo |
| **Bunker** | Escotilha blindada, corredores, cofre, autômato |
| **Cidade em Ruínas** | Quarteirões, torres, cães mecânicos, saque |
| **Cofre de Comando** | Câmara profunda, Colosso, cristais |
| **Torre de Relé** | Antena, caixa-preta, vista, sinal |

### Maravilhas

| Tipo | Papel |
|---|---|
| **Árvore Colossal** | Marco visual, santuário, madeira |
| **Catedral Ortodoxa** | Cúpulas, cripta, relicário, códice |
| **Catedral Católica** | Nave central, vitrais, cripta |
| **Catedral Protestante** | Auditorio, biblioteca, relicário |
| **Templo de Baal** | Zigurate, câmara selada, relíquia |
| **Vila Kobold / Goblin / Gnomo / Fada / Teriantropo** | Habitantes, troca, cultura |

**O que está bom:** a variedade e o tom. As catedrais no espaço, os clados antropogênicos e os templos de Baal dão ao universo uma história reconhecível, que não depende de alienígenas. As relíquias bíblicas (Tubal-Caim, Gofer, Enoque, Maná) são um toque de estilo.

**O que falta:**
- **Interior:** muitas estruturas são fachadas. As catedrais têm cripta, mas as vilas são casas genéricas.
- **Puzzle:** não há enigma, chave, sequência ou plataforma. O jogador entra, pega e sai.
- **Consequência:** destruir uma vila ou uma catedral não muda nada. Não há reputação, medo, comércio persistente ou reação.
- **Variação:** as mesmas plantas aparecem em planetas diferentes. O relevo muda, a estrutura não.
- **Chefe:** o Colosso é o único chefe e não tem arena, fases ou telegrafia.

**Recomendação:** escolher **uma** estrutura para aprofundar antes de adicionar a décima primeira. Uma catedral com cripta de três níveis, um puzzle de energia e um Colosso com duas fases valeria mais do que cinco tipos novos.

## 5.6 A economia da nave

A nave tem três funções econômicas:

1. **Impressão:** transforma elementos em componentes, cabeçotes e materiais.
2. **Viagem:** troca de planeta e de sistema.
3. **Armazenamento:** o inventário do jogador é o armazenamento; não há baú dedicado.

**O que isso significa:** a nave não tem economia própria. Ela não produz comida, não gasta combustível, não precisa de energia, não tem tripulação. O jogador pode viver nela indefinidamente sem consequência. A única coisa que o obriga a descer é a matéria-prima.

**Recomendação:** dar à nave **consumo e produção**:
- **Energia:** a nave consome bateria/células para manter a vida a bordo e a impressora. Se faltar, a impressão para e a nave fica escura.
- **Água e comida:** a nave recicla parcialmente; o jogador precisa repor.
- **Produção:** uma estufa e uma recicladora a bordo fecham o ciclo lentamente.
- **Consequência:** a nave deixa de ser um menu e vira um organismo que o jogador mantém.

Isso é a P6 de verdade. A P6 não deveria ser "a nave fica maior"; deveria ser "a nave fica viva".

## 5.7 O Núcleo Estelar e o fim do jogo

O Núcleo Estelar (570) é o único item de objetivo do catálogo. Ele:

- é fabricado na **Bancada de Montagem** (tier 2);
- custa 8 lingotes de ouro + 8 cristais lapidáveis + 16 lingotes de bronze;
- marca o objetivo 11 ("Forjar o Núcleo Estelar");
- é exigido pelo capítulo VI da campanha;
- **não tem uso** depois de fabricado.

Não há transmissão, não há viagem à Terra, não há créditos. A campanha termina em texto. Isso é aceitável para uma beta, mas é o momento em que o jogador mais precisa de recompensa.

**Recomendação:** uma sequência final de 60–90 segundos:
1. O jogador instala o Núcleo Estelar na ponte.
2. A nave alinha o transponder; a câmera sai do casco e mostra a galáxia.
3. Um salto final para a órbita terrestre, com a Estação Meridiano no horizonte.
4. Créditos com o registro 18 e o ano 6700.
5. Depois dos créditos, o jogo continua no modo livre, com um marcador "Campanha concluída".

Isso não exige engine nova: é uma sequência de câmera, texto e um salto. Mas transforma o fim em memória.

## 5.8 Veredito do capítulo

A nave, a viagem e a campanha formam a espinha dorsal narrativa do jogo, e a espinha é boa: a Lázaro-09, o Véu de Silêncio, o Comboio Alvorada e a Estação Meridiano contam uma história coerente e emotiva. O problema é que **a espinha não está ligada aos músculos**. A campanha pode ser concluída sem a progressão industrial; a nave não tem loop; a viagem não tem custo; o Núcleo Estelar não tem final.

**As cinco correções de maior impacto:**
1. **Amarra a campanha à progressão** (Mark I/III/IV e Fabricador Mestre). (P0, S)
2. **Mover o Núcleo Estelar para o Fabricador Mestre** e corrigir o texto do capítulo VI. (P0, S)
3. **Sequência final de 60–90 s** com a Terra e créditos. (P1, M)
4. **Custo e escolha na viagem** (combustível, rota, evento). (P1, M)
5. **Módulos funcionais na nave** (oficina, laboratório, enfermaria, estufa). (P1/P6, L)

O capítulo 6 trata da camada que o jogador vê e ouve: interface, áudio e gráficos.

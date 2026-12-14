# Mundos melhores: referências de worldbuilding aplicadas ao Jaramelocraft

Base: a lista de projetos de evolução especulativa e astrobiologia que você enviou em 28/11/2026, cruzada com o que a worldgen v8 já gera (60 classes, 233 biomas, feições minerais, formações e maravilhas).

Este documento usa só **conceitos** dessas obras: mundo semeado por uma espécie, ecologia ditada pela física, paisagens extremas. Não copia criaturas, nomes nem arte de nenhuma delas.

---

## 1. A regra que filtra tudo

A lore já fixa duas coisas:
- **Não existem alienígenas.** Toda vida descende da Terra.
- **A física é real.** Nada viaja mais rápido que a luz, e os perigos vêm de temperatura, pressão, radiação e química.

Uma ideia entra no jogo se passar em três perguntas:
1. **Origem terrestre:** a vida desse mundo pode descender de algo que a humanidade levou?
2. **Física plausível:** o mecanismo funciona com a gravidade, a estrela e a atmosfera do planeta?
3. **Voxel e desempenho:** dá para gerar de forma determinística, por chunk, sem estourar 16 ms por quadro no i5-4590 com RX 580?

**Alerta de escala de tempo.** Os projetos "seed world" usam milhões de anos de evolução. No jogo, a guerra foi no ano 5700 e o jogador acorda no ano 6700. As colônias são mais antigas, mas não passam de alguns milhares de anos.

A saída coerente com a lore é **radiação adaptativa projetada**: pacotes genéticos pré-guerra, da mesma família do Protocolo Quimera, que aceleraram a especiação de propósito. Isso precisa constar nos códices, senão um jogador atento vê a incoerência.

---

## 2. O que já existe e só precisa ganhar força

| Ideia da lista | Já existe no jogo | O que falta |
|---|---|---|
| Cinturão do crepúsculo eterno | Classe 22, Mundo de Crepúsculo Eterno | Flora escura voltada ao infravermelho; vida só no anel do terminador |
| Mundo de metano (tipo Titã) | Classe 21, Análogo de Titã; chuva de metano | Dunas orgânicas pretas e névoa laranja mais forte |
| Jangadas de pedra-pomes | Classe 30, Oceano de Pedra-Pomes | Ilhas que derivam e rangem; vida sobre elas |
| Yardangs e cogumelos de pedra | Classe 34; feições `Yardang`, `MushroomRock`, `Butte` | Escala maior, campos de milhares de pilares |
| Planaltos de fluorita fluorescente | Classe 25; recurso "Fluorita luminosa" | Brilho noturno verde, azul e roxo na paisagem |
| Planeta-tempestade elétrica | Classe 57; clima `ElectricStorm` | Raios que caem no chão e fulguritos (tubos de vidro na areia) |
| Continente de micélio | Classe 56, Colmeia Fungoide | Redes de tubos e corpos de frutificação gigantes |
| Planeta bioluminescente | Classe 51, Onírico Bioluminescente | Mais brilho (bloom) e plantas emissivas |
| Basalto colunar | Classe 60; feição `BasaltColumns` | Muralhas de colunas hexagonais em escala de quilômetro |
| Oceano sob o gelo (tipo Europa) | Classe 8, Lua Oceânica Subglacial | Fissuras quentes com oásis lineares |
| Marés de lava (tipo Io) | Classes 9 e 10 | Planícies de enxofre amarelo e neve de SO₂ |
| Manguezal global | Classe 49, Pantanal e Manguezais | Raízes-escora e água rasa contínua |
| Salinas e evaporitos | Classe 32; província `Evaporite` | Planícies de sal ofuscantes e poças de salmoura |
| Crateras de impacto | Uma cratera-assinatura por planeta; feição `ImpactCrater` | Bacias de múltiplos anéis |

---

## 3. Novas, viáveis e de alto impacto (em ordem de prioridade)

Esforço: **S** = até um dia · **M** = dois a cinco dias · **L** = uma a duas semanas.

### 3.1 Pigmento da flora pela estrela · S
- **Física:** a fotossíntese evolui para o pico de luz que chega ao chão. Sob anã vermelha (M), folhas quase pretas ou roxas absorvem tudo. Sob anã laranja (K), vermelho e carmim. Sob estrela branca ou azul (F/A), folhas que refletem azul e prata.
- **No jogo:** `star_kind` já existe no sistema estelar. As paletas de folha (`LEAF_PALETTES` e `plant_genome`) passam a ser sorteadas de uma família por estrela.
- **Impacto:** cada sistema ganha uma "cor de floresta" própria, reconhecível do pouso.
- **Cuidado:** muda o visual dos mundos v8 vivos. Não afeta a geração de terreno.

### 3.2 Altura das árvores pela gravidade · S/M
- **Física:** a altura máxima cai com a gravidade, porque a água precisa subir até a copa e o tronco tem de aguentar o próprio peso. Com 0,3–0,5 g e ar denso, árvores de 2 a 4 vezes a altura terrestre são plausíveis.
- **No jogo:** a gravidade do planeta multiplica a altura e o raio de copa em `vegetation.rs`, com teto para o chunk e o desempenho.
- **Impacto:** florestas colossais em luas leves e arbustos baixos em super-Terras.

### 3.3 Mundos-semente: linhagem fundadora · M
- **Ideia:** cada planeta vivo recebe uma ou duas linhagens fundadoras trazidas pela Diáspora (roedor, ave canora, quelônio, bovino, felino, anfíbio, primata, bivalve, anta…). Todos os nichos (pastador, predador, planador, nadador) descendem delas.
- **No jogo:** `Taxon` já tem o campo `ancestor`. Basta sortear um ancestral por planeta e derivar os `BodyPlan` dele. O dossiê (K) ganha uma página "Linhagem fundadora deste mundo".
- **Impacto:** cada planeta conta uma história evolutiva, o tom do gênero, sem quebrar a regra de que nada é alienígena.

### 3.4 Fontes termais em anéis coloridos · M
- **Física:** em fontes quentes, tapetes microbianos formam faixas por temperatura: azul no centro fervente, depois verde, amarelo, laranja e vermelho na borda fria. As bordas são de sílica (sinter).
- **No jogo:** a mecânica de fonte termal já existe. Basta pintar anéis concêntricos de blocos coloridos em volta, com terraços de sinter.
- **Impacto:** é exatamente a última imagem de referência que você mandou.

### 3.5 Arcos naturais, pilares marinhos e musgo pendurado · M/L
- **Física:** a erosão por ondas abre arcos em rocha estratificada e isola pilares (sea stacks). Em clima úmido, musgos e cipós cobrem tudo.
- **No jogo:** uma formação nova em costas e mares rasos: arcos de 20–60 m, pilares e paredes cobertas de musgo e cipós.
- **Impacto:** é a terceira imagem de referência que você mandou.

### 3.6 Cipós, dossel e copas cheias · M
- Já estava na fila: cortinas de cipó pendendo das copas, copas mais densas e luz atravessando a folhagem.

### 3.7 Estromatólitos em mares rasos · S/M
- **Física:** em mares calmos sem raspadores, tapetes microbianos calcificam em domos e colunas.
- **No jogo:** decoração marinha (`marine.rs`) em água rasa de mundos com biosfera jovem; domos de 1–6 m.

### 3.8 Fenômenos de céu · M cada
- **Auroras** em mundos com campo magnético forte e estrela ativa.
- **Anéis planetários** no céu, com sombra sazonal no chão.
- **Lua gigante e eclipses diários** em planetas duplos.
- **Chuva de meteoros** constante em mundos com anéis instáveis.

### 3.9 Novas classes de bioma único · M cada
Cada uma vira uma classe nova da galáxia, por trás de um marcador de versão novo (`0xA379`), para não alterar universos antigos.

| Classe proposta | Física em uma linha |
|---|---|
| Mundo-Monção | Oceanos rasos e quentes com rotação rápida: chuva em 90% da superfície e cachoeiras por toda parte |
| Mundo de Sargaço | Oceano sem correntes coberto por um tapete de algas em que dá para andar |
| Mundo de Líquen | Frio, seco e de baixa gravidade; só líquens e musgos coloridos sobre rocha |
| Mundo-Pradaria | Seco e ventoso, com fogo sazonal; gramíneas de polo a polo e nenhuma árvore |
| Mundo de Neblina | Ar denso condensando orvalho sem parar; plantas em forma de funil |
| Mundo de Torres Cársticas | Arenito fraturado e erodido em milhares de pilares verticais, sem planícies |
| Mundo de Tepuis | Mesas de topo plano acima de um mar de nuvens; cada topo é uma ilha evolutiva |
| Mundo Cárstico Oco | Superfície estéril, toda a vida em cavernas com bioluminescência |
| Mundo-Recife | Oceano raso e claro com um recife contínuo e ilhas de areia branca |
| Mundo de Musgo-Esponja | Chão inteiro de musgo encharcado e fofo |

---

## 4. Fora de escopo, ou só como lore

Ficam como códices, cartões de exploração ou cenário visto da órbita, mas não como mundos jogáveis:
- **Vida em estrela de nêutrons, em buraco negro e na coroa estelar:** química exótica que o motor voxel não representa.
- **Ecossistemas dentro de gigantes gasosos, baleias de vácuo e ilhas de hidrogênio:** as classes 41 e 42 são só de órbita. Uma versão "plataforma flutuante" seria um projeto à parte (L+).
- **Árvores de Dyson em cometas e teias entre asteroides:** exigem gravidade zero e um mundo sem superfície.
- **Mares de mercúrio e de fluido não-newtoniano:** possíveis como líquidos novos, mas de valor baixo perto do custo de física de fluidos.
- **Planetas em forma de ovo (limite de Roche):** o terreno é uma esfera cúbica; a deformação quebraria a geração.

---

## 5. Ordem sugerida

1. **3.1 Pigmento por estrela + 3.2 Árvores pela gravidade:** S/M, visuais, só exigem ajustar a flora.
2. **3.6 Cipós e copas:** já estava na fila.
3. **3.4 Fontes termais coloridas e 3.7 Estromatólitos.**
4. **3.3 Mundos-semente:** muda a identidade da fauna; vale fazer junto com a página no dossiê e um códice que explique a radiação projetada.
5. **3.5 Arcos e pilares marinhos.**
6. **3.8 Céu**, depois de resolver o céu cinza.
7. **3.9 Classes novas**, uma por vez, cada uma com seu teste de determinismo.

---

## 6. Micro-detalhes: triagem da segunda lista

Esta seção cobre as três listas de micro-detalhes: mundo vivo (40 itens), visual (27) e objetos no chão (50). Cada item foi conferido no código.

### 6.1 Já existe (só afinar)
- **Vaga-lumes noturnos** em mundos com biosfera (partícula tipo 4, que paira e pisca).
- **Clima com partículas:** chuva, chuva ácida, neve e poeira ao vento. Neve e poeira balançam.
- **Grama e tufos ao vento** (`ground_cover.wgsl`), ainda sem ondas sincronizadas.
- **Espuma de margem** na água, com ondulação animada.
- **Oclusão de ambiente nas quinas e luz de lâmpadas/brilho** no mesh do voxel.
- **Estratos** nas paredes (texturas novas) e **fendas de brasa** nas rochas vulcânicas.
- **Objetos no chão:** seixos, gravetos e serapilheira perto de troncos; pétalas sob árvores floridas; cogumelos na sombra úmida.
- **Gêiseres, fumarolas e fontes termais** como feições minerais.
- **Som:** passos por superfície, fauna que se cala na chuva e de dia/noite, trovões.
- **Luz rebatida quente nas paredes** (feita nesta sessão).

### 6.2 Lote 1 · visual, barato e de alto impacto (S cada)
| Detalhe | Onde entra |
|---|---|
| Pólen e esporos flutuando de dia em florestas e pântanos | Novo emissor de partícula (o movimento de deriva já existe) |
| Folhas e pétalas caindo em zigue-zague das copas | Novo tipo de partícula + posição das copas (`footprints_near`) |
| Névoa baixa em vales ao amanhecer, com picos nítidos | Shader do terreno: névoa pela altura relativa ao chão local |
| Pedras e troncos com brilho molhado durante e depois da chuva | Shader: menos rugosidade e mais especular enquanto chove |
| Estrelas cadentes ocasionais | Shader do céu |
| Respiração visível em frio extremo | Partícula na boca do astronauta abaixo de −5 °C |
| Distorção de calor sobre lava e fontes quentes | Partícula de "ar quente" ou leve ondulação perto de lava |

### 6.3 Lote 2 · objetos no chão por bioma (S/M)
Vários tipos novos de recorte (planos cruzados ou chatos, como os tufos atuais), sorteados no mesmo laço de `ground_cover::discover`:
- **Floresta:** folhas secas, pinhas, tocos com musgo, raízes aparentes, orelhas-de-pau nos troncos.
- **Pedra e caverna:** cascalho nas quinas, lascas na base de penhascos, pontas de estalactite, cristais de fenda, teias nos cantos.
- **Praia e rio:** conchas, estrelas-do-mar, madeira encalhada, linha de algas, juncos na borda da água, vitórias-régias.
- **Deserto e vulcão:** ossos e crânios semienterrados, lascas de obsidiana, pedra-pomes, crostas de sal e enxofre, capim seco.
- **Gelo e mundos estranhos:** pingentes de gelo, cacos de gelo azul, bolsas de esporos, gotas de âmbar, cascas de ovo.

Cada bioma recebe uma tabela de distribuição; um teste garante que nenhum bioma fica sem objetos.

### 6.4 Lote 3 · mundo que reage (M cada)
- **Plantas tímidas** que se fecham quando o jogador corre perto.
- **Flores bioluminescentes** que abrem e acendem ao anoitecer.
- **Musgo e plantas que brilham** mais forte quando pisados à noite.
- **Pegadas temporárias** em areia, neve, lama e cinza, que somem com o vento ou a chuva.
- **Animais curiosos ou com medo:** observam de longe, se aproximam se você segura comida e fogem se você corre ou saca arma.
- **Animais que buscam abrigo** à noite e na chuva.
- **Silêncio dos insetos** antes de um predador grande ou de uma tempestade.
- **Gêiser cíclico** que lança o jogador para cima.
- **Cristais que soam** quando o jogador passa ou minera perto.
- **Eco em cavernas** (reverberação pelo tamanho do espaço fechado).
- **Poças temporárias** depois de chuva forte.

### 6.5 Lote 4 · pesado (L) ou adiado
- **Raios de luz volumétricos (god rays) e cáusticas no fundo da água:** passes de shader novos; conferir o custo na RX 580.
- **Nuvens em duas camadas com sombra no terreno:** a sombra de nuvem é cara.
- **Neve e cinza acumulando nos blocos; erosão e avalanches de areia:** mexem no voxel em tempo real e nos saves.
- **Cadeia alimentar visível, simbiose entre animais, necrófagos, ninhos e territórios:** IA de fauna; combina com os Mundos-semente (3.3).
- **Comida que estraga com o clima e água que congela no cantil:** mecânica de sobrevivência; entra junto com doença leve (Fase 3).
- **Raio que incendeia árvores e funde areia em fulgurito:** exige fogo que se espalha.
- **Fumaça com colisão, cicatrizes permanentes e vegetação voltando sobre construções:** simulação persistente, custo alto.
- **Luz colorida refletida de verdade (GI):** fora do alcance do motor; a luz rebatida quente desta sessão é a aproximação barata.

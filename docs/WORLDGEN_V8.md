# Worldgen v8 — "Worldgen V5" (desenho)

Status:
- **Etapas 1 e 2 implementadas** (base, snapshot de v0–v7, formação, biosfera
  plena) em `src/universe/formation_v8.rs`. Ver o teste
  `v8_population_meets_the_design_targets`.
- **Etapa 3 implementada (luas):**
  - **Quantidade:** gigantes têm de 1 a 3 luas e sub-Netunos de 1 a 2, cerca
    de 1,16 por sistema.
  - **Na lista do sistema:** as luas ficam no fim, com `Planet::moon_of`, então
    os índices dos planetas nos saves não mudam.
  - **Nomes:** "Lua II de Planeta 3", pelo `navigation::body_label`.
  - **Tipos:** luas internas aquecidas por maré podem ser vulcânicas (Io), e
    luas geladas podem ter oceano (Europa) ou metano (Titã).
- **Etapa 4 implementada (ecologia mineral, parte 1)** em `src/universe/minerals.rs`:
  - **Tipos de feição:** 15 tipos em 4 famílias.
    - Vulcânica: chaminé de fumarola, colunas basálticas, lago de lava, cone
      de escória, bomba vulcânica.
    - Gelada: gêiser, penitentes, agulha de gelo, lago congelado ou de
      metano/amônia/ácido.
    - Desértica: duna, yardang, mesa (butte), rocha-cogumelo.
    - Cristalina: aglomerado de cristais, agulha de cristal.
  - **Onde aparecem:** só em mundos v8 sem biosfera plena. Cada classe tem
    sua mistura e densidade (`mix`), e as feições se agrupam em campos.
  - **Integração:**
    - Chaminés e gêiseres soltam vapor pelo emissor das fontes termais.
    - O pouso da SSTO é desviado para fora das feições
      (`minerals::clear_landing`).
  - **Custo:** de 2% a 6% do tempo de geração de chunk, abaixo do orçamento
    de 15% (`probe_chunk_cost`).
  - **QA visual:** `AETHER_SMOKE_SCENARIO=offsite`, com
    `AETHER_WORLDGEN_SCENE=mineral`, `AETHER_PLANET_CLASS=<id>`,
    `AETHER_MINERAL_KIND=<tipo>` e `AETHER_CAPTURE_PATH`.
- **Etapa 4, parte 2, implementada:**
  - **Famílias novas:** 4 tipos.
    - Metálica: veio exposto de minério.
    - Radiação/sem ar: cratera de impacto com vidro radioativo.
    - Hidrocarboneto: poço de piche.
    - Abissal: campo de nódulos de manganês, inclusive no fundo do mar da
      classe 24.
  - **Pontos de interesse:** grade esparsa de 320 m.
    - Meteorito: cratera com núcleo de recurso de outro mundo.
    - Destroço do Comboio Alvorada, com baú de loot.
    - Sonda antiga, com farol e baú.
    - Os baús usam `LOOT_CHEST`, que dá códices, arquivo da campanha e XP.
  - **Recursos exclusivos** (blocos 294–299, textura procedural): Quartzo
    prismático (17), Silício púrpura (18), Fluorita luminosa (25, emite luz),
    Bismuto iridescente (20), Vidro de impacto radioativo (16, emite luz) e
    Nódulo de manganês (24). Entram nas famílias de crafting (Sedimento,
    Metal, Radioativo), mas **ainda não há receitas exclusivas**.
  - **Silhuetas distantes:** feições de 9 m ou mais aparecem no anel distante
    (até 512 m) como troncos de cone texturizados.
    - A busca fica em cache por célula de 128 m.
    - Custo frio de cerca de 30 ms na thread de trabalho; com cache,
      menos de 0,1 ms.
  - **Não feito:** família de travamento de maré. A única classe dela (22)
    tem vida plena e não recebe ecologia mineral.
- **Etapa 5 implementada (relevo por perfil)** em `src/universe/relief_v8.rs`:
  - **Ligação:** entra em `macro_surface_density`, então chunks, anel distante
    e globo orbital mostram o mesmo relevo. Só seeds v8 usam.
  - **Perfis por classe:**

    | Perfil | Classes | O que gera |
    |---|---|---|
    | Cânion | 11, 28, 34, 36 | Planalto cortado por cânions de 50–72 m, com ledges em degrau |
    | Mesa | 32, 35, 45 | Mesas com paredes de 34–56 m e um segundo andar |
    | Crateras sobrepostas | 13, 14, 15, 16, 20, 31 | Duas escalas, de 22–70 m e de 6–20 m, além das grandes que já existiam |
    | Vulcânico | 9, 10, 40, 43, 60 | Cones de 110–260 m com caldeira no topo |
    | Cordilheira | 47, 50 | Cristas dobradas de até cerca de 285 m, em faixas |
    | Planície gelada | 5, 7, 38, 59 | Relevo achatado a 35%, com sulcos de fratura e domos |

  - **Planner de chunks:** a checagem de penhasco passou de 4 para 16 pontos
    (8 direções × 2 distâncias). O teste
    `v8_steep_relief_streams_every_surface_chunk` garante que nenhuma célula
    da superfície fique fora da área carregada em cânions, mesas, vulcões e
    cordilheiras. Antes da correção, 2 de 18.818 células ficavam fora.
- **Etapa 6 implementada (ambiente por família), só em mundos v8:**
  - **Clima:** a tabela por classe fica em `environment::v8_climate`. Climas
    novos:
    - `AshFall`: cinzas cinzentas nos mundos vulcânicos.
    - `MethaneRain`: gotas lentas e alaranjadas em Titã.
    - `VolatileSnow`: neve sem vento nos mundos gelados (−8 K).
    - `ElectricStorm`: 85% do tempo em Tempestade Permanente, com trovões
      frequentes.
    - `IonStorm`: partículas verdes luminosas nos mundos radioativos; soma
      +0,2 mSv/s à dose.
  - **Chance de tempestade por família:** de 35% a 85%. Mundos sem ar ficam
    sempre limpos. Mundos v0–v7 mantêm as regras antigas.
  - **Para cada clima novo:** partículas (cor, queda, vento, densidade),
    neblina, nuvens, camada de som, trovões e aviso da Vesper (íon e
    relâmpagos). Forçar no QA: `AETHER_WEATHER=ash|methane|frost|lightning|ion`.
  - **Céu:** em v8, cada classe tem uma família de céu fixa, sem sorteio.
    Famílias novas: Cinza vulcânico, Laranja de tolinas, Verde ionizado,
    Azul glacial e Tempestade de chumbo.
  - **Não feito:** clarão visual dos relâmpagos (só há o som), estações do
    ano e transições suaves entre climas.
- **Etapa 7 concluída (benchmark):**
  - **Como rodar:** `powershell -ExecutionPolicy Bypass -File tools\bench-v8.ps1`.
    Ele leva o jogo a um mundo de cada classe (`AETHER_PLANET_CLASS`), pousa
    e corre 40 s em frente (`AETHER_BENCH_WALK`), num save temporário.
  - **Resultado na máquina de desenvolvimento** (60 Hz com vsync; p50 de
    16,7 ms em todos):

    | Mundo | p95 | p99 | Pior frame |
    |---|---|---|---|
    | Terrestre (base, antes das correções) | 19,3 | 24,1 | 54 ms |
    | Lua Anortosítica (crateras) | 17,9 | 18,6 | 89 ms |
    | Hiperárido (dunas e mesas) | 17,8 | 18,3 | 83 ms |
    | Yardangs (cânions) | 17,7 | 18,2 | 40 ms |
    | Magma, Quartzo, Tempestade, Titã (1ª rodada) | 18,8–19,7 | 19,9–22,8 | 24–78 ms |

    Os picos restantes de 70–90 ms vêm da espera do driver ao pegar a
    imagem da tela (swapchain acquire), não da geração.
  - **Dois problemas que o benchmark achou e já estão corrigidos:**
    1. **A tela de chegada esperava sempre 30 s** ao entrar em órbita (no
       início do jogo e em cada viagem). Em órbita o carregamento de terreno
       fica desligado, então o chunk esperado nunca chegava. Agora a chegada
       em órbita é imediata (1,2 s).
    2. **Engasgo de 300–600 ms ao chegar em cada planeta:** os globos
       (órbita e janela da nave-mãe) eram montados na thread principal.
       Agora são montados numa thread de segundo plano (`service_globes`).
       Na v7 já custava cerca de 330 ms.
- **Etapa 8 concluída (pacote):**
  - **ZIP:** `dist\Jaramelocraft-Beta-0.01-20261121-073054.zip`, com 80,5 MB e
    verificado por `tools\verify-package.ps1`.
  - **LEIA-ME:** ganhou a seção "NOVOS UNIVERSOS (GERAÇÃO DE MUNDOS V8)".
  - **Teste do pacote:** o executável extraído roda sozinho, cria universos
    v8 e completa a viagem com pouso.

## Ainda pendente depois da v8
- Receitas exclusivas para os recursos 294–299 (decisão de balanceamento).
- Clarão visual dos relâmpagos; estações do ano; transição suave de clima.
- Família de travamento de maré (a classe 22 tem vida plena).
- Benchmark em outras GPUs.
- Itens do `PENDENCIAS.md` fora da worldgen: hidrologia continental,
  cavernas maiores (salões, túneis e aquíferos), fluidos, `run()` e
  `frame()` ainda grandes.
- **Número no código:** `formation::VERSION = 8`, marcador de seed `0xA378`.
- **Por que não 5:** saves antigos já gravam `generation_version = 5`, então o
  número 5 está ocupado.
- **Regra de ouro:** universos v0–v7 continuam idênticos. Tudo que é novo fica
  atrás de `formation::v8(seed)` (marcador A378).

Medição de partida, a v7 atual (`probe_v7_planet_census`, 20.000 sistemas):
- **Planetas por sistema:** 5,5 em média.
- **Classes chatas:** Sub-Netuno, Abrasado e Vênus somam 51%. Somadas às rochas
  sem ar e aos gelos, 85% dos planetas ficam em 14 classes.
- **Classes raras:** cerca de 44 classes ficam entre 0,06% e 0,4% cada.
  - A mais rara aparece em 1 de cada 290 sistemas.
  - Magma (9) e Fumarolas (10) nunca aparecem.
- **Vida:** só 2,3% dos planetas têm vida.

---

## 1. Metas mensuráveis

O censo de v8 precisa cumprir todas antes de liberar a versão:

| Métrica | v7 hoje | Meta v8 |
|---|---|---|
| Corpos por sistema (planetas + luas pousáveis) | 5,5 | **8 ± 2** de média |
| Sub-Netuno + Gigante + Abrasado + Vênus | 53% | **≤ 25%** |
| Classes que nunca aparecem | 2 (9 e 10) | **0** |
| Classe pousável mais rara | 1 a cada 290 sistemas | **pelo menos 1 a cada 40 sistemas** |
| Sistemas com 2 ou mais classes "assinatura" (§3) pousáveis distintas | não medido | **100%** |
| Planetas com vida | 2,3% | **8–12%** |
| Sistemas com pelo menos 1 mundo com vida | cerca de 12% | **50–70%** (era 35–45%; ver nota) |

**Nota sobre a vida por sistema:** a meta inicial de 35–45% conflita com
"toda classe pousável a cada 40 sistemas no máximo". Para isso, todo sistema
precisa de órbitas amenas, e um terço das classes amenas tem vida. Na
primeira implementação, baixar para 45% fazia as classes vivas raras (3, 51,
54, 56) voltarem a sumir. A vida por planeta continua na meta (8–12%).

O censo da v8 vira um teste normal, não ignorado, com essas metas como
`assert`. Assim uma mudança futura não volta a esconder classes.

---

## 2. Novo algoritmo de formação (v8)

### 2.1 Corpos do sistema
1. **Número de planetas:** `6 + hash % 5`, ou seja, de 6 a 10 (média 8). As
   órbitas usam a mesma razão de espaçamento de hoje.
2. **Luas:** gigantes gasosos e sub-Netunos ganham de 1 a 3 luas pousáveis.
   - Luas não contam na meta de 8 planetas, mas contam como "corpos" no
     navegador.
   - A lua herda a temperatura de equilíbrio do planeta mãe, com um bônus
     de maré de +0 a +60 K para a lua mais interna.
   - Isso cria Fumarolas, Lua Oceânica Subglacial e Vulcânicas geladas, como
     Io e Europa.
3. **Estrelas:** a mistura vai para 60% anã vermelha, 32% anã amarela e
   8% branco-azulada. Hoje é 76 / 23 / 1. Estrelas quentes são o que gera
   mundos de magma e fumarolas fora de órbitas coladas na estrela.

### 2.2 Regime físico (passo 1)
Cada corpo entra num **regime** a partir da temperatura de equilíbrio, da
massa, da distância até a linha de neve e se é lua:

| Regime | Condição (aproximada) | Classes candidatas |
|---|---|---|
| Gasoso | gigante ou Netuno (sorteio físico de hoje) | 41, 42 |
| Infernal | eq > 900 K | 9, 43, 26 |
| Quente | 390–900 K | 10, 12, 19, 28, 40, 43, 11 |
| Morno | 300–390 K | 4, 11, 16, 26, 32, 35, 37, 39, 45, 48, 52, 57, 58, 60 |
| Temperado | 240–300 K | 1, 2, 3, 17, 18, 22, 23, 24, 25, 27, 29, 30, 33, 34, 36, 44, 46, 49, 50, 51, 53, 54, 55, 56 |
| Frio | 145–240 K | 6, 8, 13, 15, 47, 59 |
| Criogênico | < 145 K | 5, 7, 21, 38, 59 |
| Sem ar | massa pequena (planetoide/asteroide), qualquer temperatura | 13, 14, 15, 20, 31, 16 |

Os limites cruzam de propósito: uma classe pode estar em dois regimes quando
a faixa de temperatura dela permite. Isso conserta a classe 10, cuja faixa
(120–350 °C) cai no regime Quente.

### 2.3 Escolha da classe (passo 2): sorteio com pesos
Dentro do regime, cada classe candidata recebe um peso:

```
peso = raridade(classe)                      // comum 6, incomum 3, rara 1,5
     × compat_temperatura(eq, min_c, max_c)  // 1 no centro da faixa, 0,25 na borda
     × compat_estrela(classe, tipo_estrela)  // ex.: 22 Crepúsculo ×3 em anã vermelha
     × compat_pressão(classe, massa)         // 12 Vênus e 24 Abissal exigem massa alta
     × penalidade_repetição(sistema)         // ×0,2 se a classe já saiu neste sistema
```

- **`compat_pressão`** finalmente usa `min_atm`/`max_atm`, que já existem na
  tabela e hoje são ignorados.
- **`penalidade_repetição`** é o que mais muda a sensação de variedade: dois
  planetas iguais no mesmo sistema ficam raros.

### 2.4 Garantia por sistema (passo 3)
Depois do sorteio:
- **Duas assinaturas:** se o sistema tiver menos de 2 classes "assinatura"
  pousáveis (§3) distintas, o corpo pousável de pior encaixe é ressorteado
  só entre assinaturas do seu regime.
- **Vida:** com 40% de chance, se nenhum corpo tiver vida e houver um corpo
  Temperado ou Morno, ele é ressorteado entre as classes com vida.
- **Sistema inicial:** mantém a regra de hoje (planeta 0 = Terrestre) e ganha
  as mesmas garantias.

### 2.5 Vida (biosfera)
A biosfera v8 deixa de ser uma lista fixa de 7 classes e passa a ser um
**nível**:

| Nível | Classes | O que gera |
|---|---|---|
| Plena | 1, 2, 3, 4, 22, 29, 33, 44, 46, 48, 49, 51, 54, 56 | Fauna, flora, cobertura, recifes, cavernas vivas |
| Rala | 47, 50, 45, 23, 27, 55 | Flora baixa, liquens, poucos animais resistentes, esteiras bacterianas |
| Extinta | 52, 53, 58 | Sem fauna; restos fósseis, plantas mortas, robôs da Égide, ruínas |
| Nenhuma | todas as outras | Ecologia mineral (§4) |

**Mundos de carne:** continuam exclusivos da v7 e da v8, com a mesma regra.

---

## 3. Tiers de raridade e lista de classes

**Assinatura** é uma classe com identidade visual forte, que vale a viagem.
Comuns ainda têm decoração própria, mas são o "fundo" do universo.

- **C** = comum, **I** = incomum, **R** = rara.
- **Vida:** P = plena, R = rala, E = extinta, N = nenhuma.
- **A** = assinatura.

| ID | Nome | Tier | Vida | A | Identidade v8 (o que você vê ao pousar) |
|---|---|---|---|---|---|
| 1 | Terrestre | I | P | | Continentes, rios até o mar, florestas mistas |
| 2 | Aquaplaneta | I | P | A | Arquipélagos, recifes, ilhas vulcânicas |
| 3 | Floresta Super-Habitável | R | P | A | Árvores colossais, dossel em camadas |
| 4 | Savana Árida | C | P | | Planícies, cupinzeiros, rebanhos |
| 5 | Núcleo Criogênico | C | N | | Planícies de gelo azul, fraturas, penitentes |
| 6 | Lua de Tundra de Amônia | C | N | | Lagos de amônia, neve amarelada |
| 7 | Ermo de Nitrogênio | C | N | | Gêiseres de N₂ com plumas escuras (Tritão) |
| 8 | Lua Oceânica Subglacial | I | N | A | Crosta de gelo rachada, plumas, caverna até o oceano |
| 9 | Mundo de Magma | R | N | A | Mares de lava, ilhas de crosta, céu laranja |
| 10 | Mundo de Fumarolas | I | N | A | Campos de chaminés, terraços de sílica, lagoas ácidas coloridas |
| 11 | Bacia Ácida | I | N | | Cânions corroídos, lagos verdes, nevoeiro ácido |
| 12 | Venusiano Corrosivo | C | N | | Planaltos de tesselas, coroas vulcânicas, luz difusa |
| 13 | Lua Anortosítica | C | N | | Mares e terras altas, crateras com raios |
| 14 | Asteroide Ferro-Níquel | C | N | | Superfície metálica, padrão de Widmanstätten exposto |
| 15 | Planetoide de Poeira | C | N | | Dunas cinzentas, blocos rolados |
| 16 | Crateras Radioativas | I | N | A | Vidro de impacto verde brilhante, minério radioativo |
| 17 | Quartzo Prismático | R | N | A | Florestas de cristais de 20–40 m |
| 18 | Silício Púrpura | R | N | A | Torres de silício em espiral, solo roxo |
| 19 | Titã de Grafite | I | N | | Planícies negras, diamantes em geodos |
| 20 | Asteroide de Bismuto | I | N | A | Terraços iridescentes em degrau |
| 21 | Análogo de Titã | I | N | A | Rios e lagos de metano, dunas orgânicas |
| 22 | Crepúsculo Eterno | I | P | A | Faixa do terminador habitável, lado noturno congelado |
| 23 | Pântano de Cloro | R | R | A | Névoa verde, pântano tóxico, flora resistente |
| 24 | Abissal de Manganês | R | N | A | Fundo oceânico emerso, nódulos, chaminés negras |
| 25 | Fluorita | R | N | A | Cristais fluorescentes à noite |
| 26 | Crosta de Metais Pesados | I | N | | Placas metálicas, lagos de chumbo |
| 27 | Zeólita | R | R | A | Favos minerais, cavernas esponjosas |
| 28 | Ermos de Obsidiana | I | N | A | Campos de vidro vulcânico negro, lâminas |
| 29 | Carste de Fósforo | R | P | A | Torres cársticas, cavernas bioluminescentes |
| 30 | Oceano de Pedra-Pomes | R | N | A | Jangadas de pedra flutuante |
| 31 | Planetoide de Tório | I | N | | Rocha densa, minério nuclear |
| 32 | Salinas de Bórax | I | N | A | Salinas hexagonais rachadas, miragens |
| 33 | Serpentina | R | P | A | Rochas verdes, fontes alcalinas, chaminés brancas |
| 34 | Yardangs | I | N | A | Cristas esculpidas pelo vento, corredores |
| 35 | Deserto de Kieserita | I | N | | Sulfatos claros, ventos |
| 36 | Xisto Azul | R | N | A | Montanhas azuis dobradas em camadas |
| 37 | Fulereno | I | N | | Esferas de carbono, solo fuliginoso |
| 38 | Anã de Formaldeído | C | N | | Gelo orgânico rosado |
| 39 | Electrum | R | N | A | Veios de ouro e prata à mostra |
| 40 | Soerguimento do Manto | I | N | A | Rocha verde do manto, fissuras ativas |
| 41 | Gigante Gasoso | C | N | | Só órbita; ganha luas |
| 42 | Sub-Netuno | C | N | | Só órbita; ganha luas |
| 43 | Rochoso Abrasado | C | N | | Rocha fundida e recongelada, rachaduras incandescentes |
| 44 | Selva Primitiva | I | P | A | Selva densa, rios largos, samambaias gigantes |
| 45 | Deserto Hiperárido | C | R | | Dunas de estrela, oásis raros |
| 46 | Floresta Temperada | I | P | | Florestas de estação, lagos |
| 47 | Tundra e Permafrost | C | R | | Pingos, polígonos de gelo, liquens |
| 48 | Savana Tropical | I | P | | Baobás, manadas |
| 49 | Pantanal e Manguezais | I | P | A | Planícies alagadas, raízes aéreas |
| 50 | Alpino de Orogênese | I | R | A | Cordilheiras, geleiras, vales em U |
| 51 | Onírico Bioluminescente | R | P | A | Noite luminosa, flora emissiva |
| 52 | Colônia Arrasada | I | E | A | Domos quebrados, crateras de batalha |
| 53 | Ecumenópole em Ruínas | R | E | A | Cidade planetária em ruínas |
| 54 | Recifes Emersos | R | P | A | Recifes fósseis a céu aberto, lagoas rasas |
| 55 | Agulhas Cristalinas | R | R | A | Agulhas finas de cristal, vento que assobia |
| 56 | Colmeia Fungoide | R | P | A | Fungos gigantes, esporos no ar |
| 57 | Tempestade Permanente | I | N | A | Raios constantes, chuva lateral, vidro de raio (fulgurito) |
| 58 | Necrópole Mineral | R | E | A | Fósseis mineralizados gigantes |
| 59 | Vazio Abissal | C | N | | Escuridão, gelo negro, sem estrela visível |
| 60 | Monólitos de Basalto | I | N | A | Colunas basálticas, calçadas de gigantes |

Contagem: 15 comuns, 26 incomuns, 19 raras; 36 assinaturas.

---

## 4. Ecologia mineral (mundos sem vida)

É o equivalente da vegetação para mundos mortos, gerado por **sítios** como
as árvores de hoje (`vegetation.rs`). É determinístico por posição e entra nos
chunks como voxels, para poder ser minerado.

### 4.1 Arquitetura
- **Módulo novo:** `src/universe/mineral_ecology.rs`.
  - `fn feature_at(seed, site) -> Option<MineralFeature>`, com sítios numa
    grade de 24–64 m conforme o tamanho da feição.
  - `fn place(feature, chunk)` escreve voxels, como as árvores fazem hoje.
- **Densidade:** uma máscara de 3 escalas (campo, aglomerado, indivíduo), igual
  a de floresta, para formar campos de cristais, não pontos isolados.
- **Escolha:** cada **família de bioma** tem um catálogo de feições, e cada
  **classe** escolhe 3 a 5 delas com pesos, o que dá a identidade da §3.
- **LOD distante:** feições com mais de 12 m entram como silhueta no anel
  de macro-colunas, para serem vistas de longe e atraírem exploração.

### 4.2 Catálogo de feições por família

| Família | Feições |
|---|---|
| Vulcânico | Chaminé de fumarola (3–8 m, com partícula de vapor) · cone de escória · tubo de lava (caverna rasa) · lago de lava com crosta · coluna basáltica · bomba vulcânica · fissura incandescente |
| Crio-Voláteis | Gêiser (erupção periódica com partícula) · penitente de gelo · lago de metano ou nitrogênio · domo de gelo · fratura azul · ponte de gelo |
| Metálico | Veio exposto (minério visível na parede) · meteorito metálico · terraço de bismuto · placa de "pele" metálica · cristal metálico |
| Radiação | Vidro de impacto brilhante · cratera fresca · geodo radioativo · rochas emissivas à noite |
| HiperÁrido | Campo de dunas (barcana, estrela, linear) · yardang · arco · mesa e butte · salina hexagonal · rocha cogumelo · pavimento desértico |
| Hidrocarboneto | Lago de alcatrão · dunas orgânicas · rio de metano · poço de piche |
| Oceano/Gelo | Pluma de criovulcão · gelo flutuante · caverna de gelo · costa de gelo |
| Travamento de maré | Faixa de terminador · muralhas de gelo do lado noturno · planície derretida do lado diurno |
| Atmosfera Densa | Tessela (relevo enrugado) · coroa vulcânica · pancake dome |
| Cristalino (classes 17, 18, 25, 55) | Cristal gigante · campo de agulhas · geodo aberto · drusa |

### 4.3 Pontos de interesse (POIs) para mundos mortos
Raros (1 a cada 300–800 m) e sempre com recompensa:
- **Meteorito:** minério de outro tipo de planeta, que dá motivo para visitar.
- **Geodo aberto gigante,** que é uma caverna de cristal na superfície.
- **Destroço de nave do Comboio Alvorada,** usando a lore: baú e registro.
- **Sonda antiga,** com codex e coordenadas de outro sistema.
- **Fonte termal mineral,** que recarrega oxigênio ou bateria.

### 4.4 Ambiente
- **Clima por família:** tempestade de poeira (HiperÁrido), chuva ácida
  (classes 11 e 12), neve de CO₂/N₂ (Crio), cinza (Vulcânico), raios (57).
- **Céu:** cor e névoa por atmosfera. Sem ar, o céu é negro com estrelas
  de dia.
- **Som:** vento por pressão, silêncio no vácuo, borbulho de lava, estalo de
  gelo.

### 4.5 Recursos exclusivos
Cada classe assinatura ganha 1 recurso que só existe nela, ou em meteoritos:
cristais de quartzo (17), silício púrpura (18), bismuto (20), fluorita (25),
zeólita (27), electrum (39), vidro radioativo (16), nódulo de manganês (24),
pedra-pomes (30), bórax (32).

Estes recursos alimentam a progressão: ferramentas, peças de nave e
upgrades do traje. Isso dá um motivo real para visitar mundos sem vida.

---

## 5. Relevo por classe (v8)

Hoje `relief_scale` só escala a altura. Na v8 cada classe escolhe um
**perfil de relevo**:

| Perfil | Classes | Forma |
|---|---|---|
| Cânion | 11, 28, 34, 36 | Planalto cortado por vales profundos |
| Mesas | 32, 35, 45 | Platôs com bordas abruptas |
| Crateras sobrepostas | 13, 14, 15, 16, 20, 31 | Impactos de vários tamanhos sobrepostos |
| Vulcânico | 9, 10, 40, 43, 60 | Cones, caldeiras, derrames |
| Cordilheira | 36, 50 | Cristas longas dobradas |
| Plano gelado | 5, 7, 38, 59 | Planícies com fraturas e domos |
| Ondulado (atual) | demais | Como hoje |

Isso depende do limite de relevo ampliado (ver `PENDENCIAS.md` §1.2).

---

## 6. Compatibilidade e riscos

- **Universos antigos:** v0–v7 continuam idênticos. Novos testes:
  - `v7_universes_are_unchanged_by_v8`: snapshot de classes, órbitas e um
    hash de chunks em seeds fixas.
  - O censo da v8 com as metas da §1.
- **Navegador:**
  - Precisa listar luas e talvez rolar com 8 a 13 corpos.
  - O scanner planetário funciona em luas sem mudança, porque usa o mesmo
    gerador.
- **Desempenho:** a ecologia mineral adiciona escrita de voxels por chunk,
  como as árvores. Orçamento: no máximo +15% no tempo de geração de chunk,
  medido no benchmark de caminhada.
- **Saves:** a v8 vale só para universos novos. O seletor de universos pode
  mostrar "v8" no nome.
- **Bug da v5:** não será corrigido (§0.1 de `PENDENCIAS.md`).

---

## 7. Ordem de implementação

1. **Base**
   - `VERSION = 8`, marcador A378, a função `formation::v8()`.
   - O snapshot de v7 e o censo v8 como teste com metas.
2. **Formação:** 6–10 planetas, nova mistura de estrelas, regimes, pesos,
   garantias e biosfera por nível. O censo precisa passar.
3. **Luas:** geração, navegador e pouso.
4. **Ecologia mineral, parte 1:** framework, Vulcânico, Crio e HiperÁrido.
5. **Ecologia mineral, parte 2:** demais famílias, POIs e recursos exclusivos.
6. **Relevo por perfil** (exige o limite de relevo ampliado).
7. **Ambiente:** clima, céu e som por família.
8. **Benchmark, pacote e atualização do `BETA` / `LEIA-ME`.**

Cada etapa fecha com: testes, censo, cenário automático de pouso e
caminhada, e build release.

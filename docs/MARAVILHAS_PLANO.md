# Update das 700 Maravilhas — plano

## Estado (19/12/2026)
- Fase 5 (ids gerados): nomes repetidos ganham lugar próprio em vez de "Maior/Antigo"; textos com 3 variantes por forma + frase de escala e de contexto (vida, gravidade, líquido). Geometria idêntica.
- v10: crateras com borda mais alta e raios de ejeção; fendas com bordas e marcos nas bocas. v9 congelada (`Site::v10`).
- Atlas do scanner orbital mostra as maravilhas do catálogo (zoom regional).
- Ainda não feito: eventos de céu (fase 5 do plano) e comportamentos especiais (fase 6); as listas originais das 425 não estão no repositório.

## Estado (14/12/2026): catálogo em 710, sem ids faltando
- **710 entradas** no `assets/wonders/maravilhas.ron`, ids únicos 1–710:
  - 275 originais (fases 1–4);
  - 425 geradas por `tools/gen_phase5.py` (fase 5), presas a bioma e sub-bioma do ponto exato;
  - 10 titânicas (701–710): árvore de ~4 km, poço até o núcleo do planeta, ilhas flutuantes e ossada de leviatã de ~7 km, em duas escalas cada.
- **Todas constroem geometria**, verificado por `--wonder-report` no executável release.
- A fase 5 e as titânicas são **v10-only** (`v10_only` no catálogo + filtro em `landmarks_v9.rs`): a v9 continua gerando exatamente as mesmas maravilhas.
- Pendente: inspeção visual em jogo e o polimento estético das formas geradas.

## Estado anterior (29/11/2026): fases 1 a 4 entregues, 275 maravilhas
- **Fase 4 (água, fogo e gelo):**
  - 5 formas novas:
    - campo de gêiseres e fumarolas: cones com crosta e respiro cheio do líquido do mundo (água, salmoura, ácido, enxofre fundido);
    - lago especial: bacia lobada com jangadas de crosta, gelo-panqueca ou placas de sal, ou, se seco ou congelado, polígonos de rachadura;
    - penitentes: lâminas de gelo inclinadas; o nº 186 vira torres de gelo ocas;
    - tubo de lava ou caverna de gelo subterrânea: claraboias, rampa de entrada, piso vitrificado e pingentes;
    - meteorito: bloco metálico meio enterrado com bandas, bacia de vidro de impacto e fragmentos.
  - **27 maravilhas novas** da sua lista (`tools/wonders_phase4.py`).
  - **8 antigas ganharam a forma fiel:** nº 63, 67, 75, 79 e 553 viraram lagos de verdade, nº 72 e 186 penitentes e nº 87 meteorito.
  - Foto: `docs/visual/maravilhas_fase4.png`.

## Estado anterior: fases 1 a 3, 248 maravilhas
- **Fase 3 (vida e restos):**
  - 5 formas novas:
    - árvore colossal: raízes em sapopema, galhos, copas e variante oca com porta;
    - campo de cogumelos gigantes, em grade ou em anel de fadas;
    - ossada colossal: espinha, costelas (algumas quebradas), crânio com órbitas e poça de piche ou âmbar;
    - recife de estromatólitos e conchas, com variante de atol;
    - cachoeira petrificada: penhasco, cortina em lóbulos e leque de bordas no pé.
  - **29 maravilhas novas** com o número da sua lista (`tools/wonders_phase3.py`).
  - Todas as formas altas entram no LOD distante.
- **Ferramenta nova:** `cargo test --release write_wonder_contact_sheet -- --ignored` desenha as maravilhas de lado e de cima num PNG (`AETHER_WONDER_IDS`, `AETHER_WONDER_SHEET`). Fotos em `docs/visual/maravilhas_fase3_*.png`.

## Estado anterior (28/11/2026): fases 1 e 2 entregues, 219 maravilhas
- **Fase 2:**
  - 8 formas novas: floresta de pilares, mesa em estratos, anéis concêntricos, terraços com piscinas, fenda/cânion, feixes de cristais gigantes, campo de esferas e duna monumental;
  - **18 blocos minerais novos** (ids 830–847): opala, selenita, ametista, jade, lápis-lazúli, malaquita, crisocola, quartzo rosa, mica, pirita, labradorita, serpentinito, travertino, turmalina negra, calcita azul, celestina, jaspe e arenito ondulado;
  - crateras com borda mais alta e anel de ejeção colorido;
  - **104 maravilhas novas**, todas com o número da sua lista (`tools/wonders_phase2.py`).
- **Testes:** cada uma das 219 entradas constrói algo dentro do seu raio.
- **LOD distante (entregue depois da fase 2):** cada forma alta vira algumas colunas low-poly no anel distante, até 2,5 km, e cada parte some quando o chunk dela carrega. Arcos, agulhas, domos, mesas, colunas, geodos, florestas de pilares, feixes de cristal, dunas e bordas de cratera aparecem no horizonte; anéis, terraços, fendas e campos de esferas ficam só no terreno. Teste: `far_ring_raises_v9_wonders_above_the_horizon`. A névoa do horizonte (a partir de ~450 m) ainda as deixa pálidas, como as montanhas.
- **Ainda pendente:**
  - floresta de pilares confusa vista de muito perto;
  - fendas pouco visíveis da borda.

## Estado anterior: fase 1
- **Camada de maravilhas** `universe/landmarks_v9.rs`, só na v9 (universo novo com `AETHER_WORLDGEN=9`):
  - grade de 1 km, com uma maravilha em 42% das células e margem de 220 m das bordas;
  - nunca no mar;
  - cache das células já resolvidas.
- **Catálogo** em `assets/wonders/maravilhas.ron`, gerado por `tools/gen_wonders.py`:
  - **115 maravilhas** com o número da sua lista e 6 formas (arco, pilar, cratera, domo, domo com cratera, campo de colunas, geodo);
  - toda família de planeta tem pelo menos 3;
  - os mundos de carne recebem só o conjunto de horror biológico.
- **Escolha:** família do bioma, vida, mundo de carne, baixa gravidade, presença de ar (para líquidos) e raridade.
- **Descoberta:**
  - marcador ◈ na bússola a menos de 600 m;
  - ao chegar, a Vesper anuncia a maravilha, o chat mostra o número e o progresso, e o jogador ganha +40 XP na primeira vez e +10 nas seguintes;
  - dossiê (K) com a seção "Maravilhas catalogadas · n/115" e o texto de cada uma.
  - Salvo em `Progress` (`wonder_sites`, `wonder_ids`); saves antigos carregam vazios.
- **Testes:** catálogo válido (números únicos 1–700, blocos e líquidos existentes, famílias conhecidas), toda família com maravilhas, formas que constroem algo, nenhuma maravilha na v8, v8 ainda congelada.
- **Ainda não feito:**
  - a altura das maravilhas não entra no LOD distante, então elas só aparecem quando os chunks carregam;
  - crateras ainda leem pouco vistas de lado.

**Origem:** as sete listas de maravilhas que você enviou em 28/11/2026 (1–700): botânicas, zoológicas, geológicas, hidrológicas, atmosféricas, estéticas, horrendas e de física-limite.

**Meta:** todas as maravilhas viáveis aparecem no jogo, cada uma no tipo de planeta onde faz sentido, como marcos que se avistam de longe, se marcam no mapa e se catalogam no dossiê.

---

## 1. Por que não fazer uma por uma
Setecentas estruturas modeladas à mão levariam meses e ficariam inconsistentes entre si. A lista, porém, se repete em **formas**: "arco de arenito", "arco de basalto marinho" e "arco de quartzo translúcido" são o mesmo arco com outro material e outro tamanho.

Então o update constrói:
1. **Um kit de arquétipos.** São cerca de 24 geradores de forma, determinísticos e escritos em código.
2. **Um catálogo de dados com as 700 entradas.** Cada entrada diz: arquétipo, tamanho, paleta de blocos, líquido, brilho, famílias de planeta permitidas, raridade e um texto curto para o dossiê.

Isso permite acrescentar a maravilha 701 sem tocar no motor.

## 2. Arquétipos (formas)
| # | Arquétipo | Cobre, por exemplo |
|---|---|---|
| A1 | Arco / ponte natural (simples, duplo, marinho) | 42, 254, 354, 449, 263 |
| A2 | Agulha / pilar isolado / monólito | 46, 55, 360, 365, 89 |
| A3 | Floresta de pilares (karst, chaminés, pináculos, yardangs) | 47, 152, 270, 288 |
| A4 | Mesa / tepui / escadaria de estratos | 353, 9 da lista de planetas, 165 |
| A5 | Anéis concêntricos (Richat, cratera de líquen, fonte arco-íris) | 44, 109, 84 |
| A6 | Cratera com lago e/ou pico central (impacto duplo, gelo) | 52, 160, 195, 480 |
| A7 | Domo / inselberg / domo esfoliado / domo de sal | 46, 157, 256, 356 |
| A8 | Campo de colunas hexagonais (calçada, catarata em escada) | 41, 282, 430, 443 |
| A9 | Terraços em degraus com piscinas (travertino, Pamukkale) | 53, 377, 428, 253 |
| A10 | Fenda / cânion estreito (com magma, cristal, eco, sombra eterna) | 45, 50, 193, 429, 437 |
| A11 | Câmara oca / geodo / caverna de cristal | 43, 148, 426, 259, 642 |
| A12 | Feixe de cristais gigantes (selenita, bismuto, quartzo) | 43, 248, 447, 688 |
| A13 | Árvore colossal (variantes: âmbar, cristal, oca, poço) | 1, 10, 222, 601 |
| A14 | Campo de fungos ou plantas gigantes (anel de fadas, cogumelos-medusa) | 4, 213, 408 |
| A15 | Ossada colossal (costelas, crânio, cemitério de leviatãs) | 21, 509, 534, 344 |
| A16 | Recife / campo de conchas / estromatólitos | 7, 25, 142, 245 |
| A17 | Campo de respiros / gêiseres / fumarolas | 69, 186, 284, 311 |
| A18 | Lago especial (lava, ácido, salmoura, piche, espelho de sal) | 63, 67, 75, 79, 553 |
| A19 | Campo de esferas / ovos / bombas vulcânicas | 49, 151, 131, 366 |
| A20 | Penitentes / torres de gelo / sincelos | 72, 186, 460 |
| A21 | Duna monumental (estrelada, cantante, de gipsita, de tolina) | 62, 196, 266, 648 |
| A22 | Tubo de lava / túnel com claraboias | 56, 649, 295 |
| A23 | Cachoeira petrificada / cortina mineral | 60, 351, 320 |
| A24 | Meteorito / bloco metálico enterrado | 87, 629 |

**Fenômenos de céu e ar** (auroras, pilares de luz, miragens, eclipses, nuvem lenticular) não são estruturas. Viram **eventos de céu por região** no shader de atmosfera e entram numa fase própria.

## 3. Regras de encaixe
- **Lore:** "nenhum alienígena".
  - Maravilhas biológicas são descendentes da Terra ou bioengenharia da Diáspora (âmbar, árvores colossais, fungos e bambus modificados), ou fósseis de linhagens-semente.
  - As de "horror biológico" (501–550) combinam com os **mundos de carne** do Protocolo Quimera.
- **Física por família:** cada entrada lista as famílias permitidas.
  - Gelo de nitrogênio só em mundo criogênico.
  - Lago de lava só em mundo vulcânico.
  - Mercúrio só em mundo quente e metálico.
  - As de **baixa gravidade** (601, 626, 644, 649) exigem g < 0,4, usando o contexto do planeta já existente.
- **Fora do mapa jogável:** estrela de nêutrons, buraco negro, toro de gás e planeta-ovo (664, 672, 657) viram **códices e cartões de exploração**, não blocos.

## 4. Estimativa do que entra
- **Estruturas de voxel por arquétipo:** cerca de 560 das 700.
- **Eventos de céu e ar:** cerca de 70.
- **Só códice ou cartão:** cerca de 30.
- **Exigem mecânica própria** (som que responde ao vento, gelo super-resfriado que congela ao toque, pedras que deslizam): cerca de 40. Entram como estrutura agora e ganham comportamento depois.

## 5. Técnica
- **Camada nova `universe/landmarks_v9.rs`:** grade de **1 km**, com no máximo uma maravilha por célula e chance por raridade. As pegadas vão até ~100 m de raio, e cada chunk avalia as células vizinhas, como as formações já fazem.
- **Visíveis de longe:** a altura de cada maravilha entra na amostragem do LOD distante, para que arcos, pilares e domos apareçam no horizonte antes de os chunks carregarem.
- **Catálogo:** `assets/wonders/maravilhas.ron`, com 700 entradas e nomes e textos em português, carregado como o registro de blocos.
- **Blocos novos** só onde nenhum existente serve (opala, selenita, ametista, jade, lápis-lazúli, malaquita, bismuto, âmbar…), cada um com arte em pixel art e nome.
- **Descoberta:**
  - marcador na bússola quando a maravilha está a menos de 400 m;
  - Vesper anuncia a primeira visita;
  - dossiê (K) com a seção "Maravilhas catalogadas" e contagem por planeta e no total;
  - XP por descoberta.
- **v9 apenas:** tudo atrás de `formation::v9`; a v8 continua congelada pelo teste.

## 6. Fases
1. **Fundação:** camada de 1 km, catálogo RON, descoberta, dossiê, bússola e 6 arquétipos (A1, A2, A6, A7, A8, A11), com cerca de 150 maravilhas jogáveis.
2. **Geologia:** A3–A5, A9, A10, A12, A19, A21, mais os blocos minerais novos, com cerca de 300 no total.
3. **Vida e restos:** A13–A16, A23, com variantes para os mundos de carne, cerca de 450.
4. **Água, fogo e gelo:** A17, A18, A20, A22, A24, cerca de 560.
5. **Céu:** eventos atmosféricos por região, cerca de 630.
6. **Comportamentos especiais e códices**, chegando a 700.

**Cada fase termina com:**
- um teste de que toda entrada do catálogo tem arquétipo, paleta válida e família compatível;
- um teste de determinismo;
- fotos em `docs/visual`;
- a v8 ainda congelada.

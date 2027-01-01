# Jaramelocraft — Levantamento completo de pendências (21/11/2026)

Base para a próxima versão da worldgen. Tudo aqui foi conferido no código
(`src/`) e nos documentos (`docs/`). Cada item diz onde está, por que importa
e o que falta.

---

## Revisão de 01/01/2027

Feito nas [95 teses](REVISAO_95_TESES.md). Continua pendente, por prioridade: restaurar blocos junto com
a cópia antiga do save; cardume e partes vulneráveis dos gigantes; falha e manutenção da SSTO;
som abafado por parede; imagem da criatura no catálogo; dividir `run()` e `frame()`.

## Revisão de 29/12/2026

O texto abaixo é de 21/11 e parte dele já foi resolvida. Conferido no código:

- **Já existem:** luas (`planet.moon_of`), anéis e estações do ano (v10),
  ecótono, reprodução, migração e teia alimentar, cadeia de versões até a v21 com
  testes de terreno congelado, multiplayer (`net/`), e inimigos que param em
  paredes (`enemies.rs::stride`).
- **Feito agora:** modo Demiurgo ([DEMIURGO.md](DEMIURGO.md)), multiplayer pelo
  Radmin VPN ([MULTIPLAYER_RADMIN.md](MULTIPLAYER_RADMIN.md)), guia de espécies em
  português (mostrava os nomes internos em inglês), e doenças de plantas que já
  existiam no mundo agora chegam a quem entra depois.
- **Continua pendente:** peças encaixáveis para estruturas; restaurar edições de blocos junto com os
  backups; a lista das 425 maravilhas que faltam; dividir `run()` e `frame()`.

---

## 0. Duas correções antes de tudo

### 0.1 A "versão 5" da worldgen já existe no código, e está quebrada

`formation::VERSION` vale **7** (`src/universe/formation.rs:10`). Universos
novos já nascem em v7. Os números de versão funcionam assim:

| Versão | Marcador no seed | O que adiciona |
|---|---|---|
| v0/v1 | — | Legado: 40 classes antigas, 6–10 planetas por sistema |
| v2 | A372 | Formação por física estelar, linha de neve, gigantes gasosos, províncias geológicas, veios, afloramentos, fontes termais |
| v3 | A373 | Drenagem local: córregos, lagoas, leitos, raízes expostas, árvores mortas |
| v4 | A374 | Sub-biomas |
| **v5** | **A376 (deveria ser A375)** | **Nada próprio** |
| v6 | A376 | Paleta "curada" de 40 macro-biomas por classe compatível |
| v7 | A377 | Paisagem cênica, cavernas com biomas, ruínas enterradas, maravilhas, mundos de carne |

**Bug:** `star_system.rs:48-57` só reescreve o marcador para as versões 2 a 4
e para 7 ou mais. As versões 5 e 6 caem no marcador padrão A376. Resultado:

- v5 e v6 geram mundos **idênticos**.
- O marcador A375 (geologia: lajes suaves, crateras, micro-relevo e relevo
  marinho) **nunca é escrito** por nenhuma versão. Ele só funciona porque
  A376 e A377 também passam no teste `geology()`.

**Como numerar a próxima versão:** tem que ser a **v8**, com o marcador
**A378**. Usar "5" colidiria com saves que já registram `generation_version = 5`.
Dá para chamar o projeto de "Worldgen V5" nos documentos, mas no código o
número precisa ser 8. Sugestão: o nome "Worldgen V5" fica só para comunicação.

### 0.2 A média de 8 planetas por sistema não foi entregue

Em sessões anteriores eu disse que a média de 8 planetas "já estava
correta". **Estava errado.** A fórmula `6 + hash % 5` (6 a 10, média 8) em
`star_system.rs:41` só vale para universos **legados** (v0/v1). Universos
novos (v2 ou mais) usam `formation::planets` (`formation.rs:98`), onde:

```rust
let count = 4 + (mix64(seed ^ 0x0043_4f55_4e54) % 4) as usize; // 4 a 7, média 5,5
```

Corrigir isso **muda os sistemas existentes**: a quantidade de planetas,
as órbitas e possivelmente a identidade dos planetas. Por isso a correção
tem que entrar só a partir da v8, nunca mexendo em v2 a v7.

---

## 1. Worldgen: pendências de conteúdo e de sistema

### 1.1 Sistemas estelares e planetas
- **Planetas por sistema:** média de 8 na v8 (6 a 10, ou 5 a 11 com mais
  peso no meio). É preciso conferir se a formação física (linha de neve,
  zonas habitáveis) continua plausível com mais órbitas.
- **Luas:** não existem. Estão pendentes nos documentos V2 e V3.
- **Anéis planetários e cinturões de asteroides:** não existem.
- **Órbitas:** sem época orbital nem inclinação (`star_system.rs:74`, "epoch
  and inclinations are deferred"). Sem simulação de N corpos.
- **População calibrada:** a formação é "not a calibrated population
  synthesis" (`formation.rs:1`).
- **Coleta atmosférica em gigantes gasosos:** não existe. As classes 41 e 42
  geram chunks vazios (`chunk.rs:60-65`) e não dá para pousar nelas.
- **Saltos entre sistemas:** são instantâneos, sem viagem física
  (`docs/items-travel-streaming.md`).

### 1.2 Relevo e escala do planeta
- **Relevo limitado** a +500 m / −130 m (`planet.rs:627-629`). Não há
  cordilheiras reais, platôs altos nem fossas profundas. O comentário avisa
  que o limite fixo só "é suficiente para a versão atual". Uma v8 com relevo
  maior precisa rever esse limite, o `surface_radius` e o planner de chunks
  (que corta a mais de 200 m da superfície).
- **Sem tectônica de placas** (`geology.rs:3`): as províncias geológicas são
  manchas, não placas com bordas, falhas, cadeias de montanhas e vulcões
  alinhados.
- **Falhas e intrusões detalhadas:** pendentes (`WORLDGEN_V3.md`).
- **Erosão e sedimentação:** não existem. Encostas e margens ficam abruptas
  em voxel (`WORLDGEN_V3.md`).
- **Horizonte (27/12/2026, `voxel/horizon.rs`):** 14 km em blocos de terreno de
  4 a 256 m, com cache em `cache/horizon` (descartável). Faltam: blocos
  retirados e árvores derrubadas não somem de longe; ao cruzar a emenda de
  um patch (~100 km) o horizonte fica sob os voxels sem máscara.

### 1.3 Hidrologia
- **Rios continentais:** não existem. Os córregos são limitados a 24 trechos
  ou 900 m numa grade de 32 m (`hydrology.rs:4`, `WORLDGEN_V3.md`).
- **Caminho garantido até o oceano:** não existe. A água pode terminar no meio
  do terreno.
- **Balanço de vazão:** não existe. Afluentes não engrossam o rio.
- **Cachoeiras:** não existem.
- **Lagos grandes com saída:** não existem. Só há lagoas de cabeceira.
- **Deltas, estuários, pântanos de planície:** não existem.
- **Gelo:** a água não congela nem evapora (`fluids-particles-status.md`).
  Mundos frios não ganham lagos congelados dinâmicos.

### 1.4 Cavernas (pedido seu que não foi feito)
O pedido de melhorar as cavernas veio desde o início destas sessões e **não
foi executado**. Hoje `caves.rs` tem 749 linhas, com redes de várias
arquiteturas, bocas em encostas, 5 biomas de caverna (Karst, Gruta
Bioluminescente, Geodo de Cristal, Câmara de Magma, Cripto-caverna),
espeleotemas e ruínas enterradas (só v7). Pendências:
- **Cavernas não aparecem no LOD distante** (`lod.rs:14`). Isso é
  esperado, mas bocas de caverna em penhascos longe ficam invisíveis.
- **Faltam:** grandes salões (estilo "cheese cave"), túneis longos e
  conectados (estilo "spaghetti"), aquíferos e lagos subterrâneos com nível
  próprio, rios subterrâneos ligados à hidrologia da superfície, e o
  "noodle" fino.
- **Cavernas e ruínas enterradas só na v7:** mundos v2 a v6 têm cavernas
  pobres.
- **Iluminação:** cavernas fundas não usam propagação de luz de verdade.
  A propagação de luz é pendência geral (`environment-status.md`).
- **Mobs de caverna:** os hostis já têm a regra "underground", mas não há
  fauna própria de caverna (morcegos, peixes cegos).

### 1.5 Biomas, ecologia e vegetação
- **Esteiras bacterianas:** pendentes (V2 e V3).
- **Transições de bioma:** as bordas são ruído; não há ecótonos com gradiente
  de espécies.
- **Latitude e inclinação axial:** não influenciam o clima de forma física
  (`environment-status.md`). Não há estações do ano.
- **Clima suave:** as mudanças de tempo são bruscas.
- **Fauna e flora sistêmicas:** pendentes. `species.rs:1-2` diz "not an
  evolution or food-web simulation". Não há cadeia alimentar, reprodução
  selvagem nem migração (`biosphere.rs:3`: "No planet-wide population,
  combat, breeding or persistent animal mutations yet").
- **Picos de malha:** uma floresta já gerou pico de 716 ms no mesh-main
  (`WORLDGEN_V2.md`). Precisa medir de novo com a v7.

### 1.6 Geoquímica e recursos
- **Química quantitativa de minerais:** não existe (`WORLDGEN_V2.md`).
- **Elementos:** a tabela cobre só os elementos do jogo, com valores em
  ordem de grandeza (`geochemistry.rs:9-12`).
- **Distribuição de minérios:** não se liga à tectônica, porque ela não
  existe (ver 1.2).

### 1.7 Estruturas
- **Ruínas** (`ruins.rs`, 881 linhas) e **maravilhas** (`wonders.rs`, 1200
  linhas): só v7 tem maravilhas e ruínas enterradas.
- **Sem sistema de peças encaixáveis** (o "jigsaw" do Horizon): cada estrutura
  é construída por código próprio. Isso limita a variedade e dificulta
  adicionar estruturas novas.
- **Pouso da SSTO perto de estruturas:** o `landing_marker` desvia para
  clareiras, mas as estruturas não reservam espaço no terreno.

---

## 2. Desempenho da worldgen e do streaming

- **`surface_radius` repetido:** cada chamada recalcula macro-superfície,
  hidrologia, bioma, região ecológica, micro-relevo e relevo marinho
  (`planet.rs:630`).
  - O planner chama isso de 1 a 5 vezes por chunk candidato, num cubo de
    (4r+1)³ chunks: cerca de **9.261 candidatos** no raio padrão 5.
  - Isso torna lenta a troca de região ao andar rápido.
  - Solução para a v8: cache de colunas por célula, ou um mapa de altura
    grosso por tile, para o planner.
- **Seeds legados chamam `sample_voxel` voxel a voxel** (`chunk.rs:100`),
  muito mais caro. Seeds modernos usam a coluna uma vez para os 32 voxels.
- **Cache de hidrologia:** um só `Mutex` global com LRU de 48 planos
  (`hydrology.rs:22`). Com 64 jobs simultâneos agora, pode haver disputa
  pelo lock. Precisa medir.
- **Iluminação** amostra a cada 8 colunas porque "o campo de terreno é a
  parte cara" (`voxel/light.rs:146`).
- **Sem benchmark de FPS** em GPUs diferentes (`graphics-streaming-status.md`).
  O último p99 de frame medido foi 18,3 ms (`items-travel-streaming.md`).
- **Uploads de malha:** no máximo 2 por frame e 2 ms. Com a nova fila de
  chunks (8 recebidos por frame), o gargalo pode ter passado a ser o upload
  de malhas. Precisa medir.
- **"Chunks de atmosfera":** o pedido original de otimizar isso já está
  atendido. Ar puro acima e rocha sólida abaixo nunca são pedidos
  (`streamer.rs:420-473`), e em órbita o raio vai a 0. A partir desta
  sessão o local de pouso é carregado durante a descida. Nada pendente
  aqui, a não ser rever o corte de 200 m se a v8 tiver relevo maior.

---

## 3. Compatibilidade de saves (regra para a v8)

- **A versão do universo fica gravada no save:** `MothershipSave.generation_version`
  (`mothership_store.rs:28-30`), carregada com `Galaxy::with_version`
  (`window/session.rs:182`, `:352`).
- **A v8 não pode mudar nada nas versões 0 a 7.** Os testes
  `legacy_universes_keep_the_exact_old_planet_identity_and_orbits`
  (`galaxy.rs:63`) e `v2_saves_keep_their_seed_and_do_not_receive_v3_drainage`
  (`star_system.rs:102`) já protegem isso, mas falta um teste equivalente
  para v7 → v8.
- **Edições de bloco desalinhadas:** mudanças de relevo não foram migradas
  (`graphics-streaming-status.md`). Se uma versão mudasse o relevo de um
  planeta existente, os blocos editados ficariam no lugar errado. Por isso
  a v8 vale só para universos novos.
- **Backups:** os arquivos de edições de bloco não são restaurados junto com
  os backups `.bak` em RON (`BETA-0.01.txt`).
- **Corrigir a v5:** consertar o bug de 0.1 nos saves v5 existentes mudaria
  os mundos deles. A recomendação é **não mexer**: deixar v5 = v6 como
  estão e documentar.

---

## 4. Pendências de engenharia desta sessão

O que ficou faltando nos itens que entreguei hoje:

### 4.1 Tick fixo
- **Resolvido em 31/12/2026:** animais (`Motion::lag`), inimigos e criaturas
  exóticas (`mobs_between`) são desenhados entre dois passos. Texto antigo:
- **Só o astronauta e a SSTO são interpolados.** Inimigos, animais e a
  nave-mãe andam em passos de 60 Hz, o que pode tremer um pouco em monitores
  de 144 Hz.
- **Mineração, plantações e ticks de bloco** ainda usam o tempo do frame,
  não o tick fixo.
- **Rotação da câmera pelo teclado** (yaw por tecla) também anda em passos.
- **Não testado no jogo** com limites de 30 e 144 FPS.

### 4.2 Colisão por caixa
- **Animais não se empurram entre si,** e o jogador não empurra os animais;
  só o contrário.
- **Inimigos** ainda usam o movimento antigo, presos ao chão analítico
  (`enemies.rs`), e não o novo módulo `simulation/body.rs`. Eles podem
  atravessar paredes construídas pelo jogador.
- **Animais grandes** agora não passam em vãos de 1 bloco. Isso é o correto,
  mas precisa conferir se rebanhos ficam presos em florestas densas.
- **Custo:** animais grandes testam até cerca de 100 pontos por eixo. Não
  medi o custo com 24 animais.
- **Não testado no jogo.**

### 4.3 Fila de chunks
- **Sem medição real** de quantos chunks por segundo entram agora, nem do
  efeito no FPS em PCs fracos.
- **Pool de buffers de malha** (o `MeshPool` do Horizon) não foi feito.
- **Descarregamento em duas fases** (planejar e depois confirmar) não foi
  feito.

### 4.4 Divisão do código
- **`run()` em `window.rs`** continua com cerca de 1500 linhas, com os
  cenários de teste automático (smoke) misturados ao loop.
- **`Viewport::new`** tem cerca de 680 linhas, e **`frame()`** cerca de 800.
- **`game/movement.rs`:** `step_foot` tem cerca de 300 linhas, e o modo
  nave-mãe cerca de 135.
- **Proposta:** extrair os cenários de smoke para `window/smoke.rs`, com
  uma struct de estado, e dividir `frame()` em passes (céu, terreno, atores,
  líquidos, interface).

### 4.5 Qualidade
- **`cargo clippy --all-targets -- -D warnings`** não foi rodado nesta
  sessão.
- **Testes de diagnóstico ignorados:** há 12, todos `probe_*` (sondas de
  diagnóstico, sem asserções de regressão). Nenhum garante que a worldgen
  continua igual entre versões. Falta um teste do tipo "snapshot": gerar
  chunks fixos de cada versão, calcular um hash e comparar.
- **Sem teste de integração** que ande pelo mundo, por exemplo 2 km a pé
  medindo frames.

---

## 5. Pendências fora da worldgen (registradas nos docs)

### 5.1 Ambiente e sobrevivência (`environment-status.md`)
- Detecção de abrigo, recarga e persistência desses recursos.
- Exposição real a gases e ácido, com dano por dose acumulada.
- Integração de sombra do terreno no clima e na temperatura.
- Céu de vácuo orbital correto.
- PBR completo, propagação de luz e áudio espacial.

### 5.2 Fluidos e partículas (`fluids-particles-status.md`)
- Fluidos são cubos opacos: sem translucidez, evaporação ou congelamento.
- Sem interação com canos e portas, e sem bombeamento.
- Partículas não colidem com chunks e ignoram a gravidade radial.
- Faltam partículas de reentrada e de ignição.
- A gravidade dos fluidos usa o eixo dominante (`fluids.rs:126`), o que fica
  impreciso perto das quinas do cubo-esfera.

### 5.3 Gráficos (`graphics-streaming-status.md`)
- As transições de LOD podem ficar visíveis.
- As nuvens não são volumétricas de verdade.
- A atmosfera é uma aproximação de Beer-Lambert com caminho uniforme
  (`atmosphere.rs:1`).
- A sombra tem um bind group provisório (`shadow.rs:18`).

### 5.4 Física e jogabilidade
- A física é uma aproximação de densidade uniforme, sem corpo rígido
  (`physics.rs:3`).
- "Ainda não há bunny-hop contra paredes" (`core/player.rs:10`).
- As temperaturas das estações são simplificadas (`stations.rs:49`).
- Subida e descida da SSTO são interpolações, não simulação orbital.
- Sem multiplayer.

### 5.5 Pacote
- Falta um teste longo de progressão de sobrevivência (`WORLDGEN_V3.md`).

---

## 6. Proposta de escopo para a Worldgen v8 ("V5" no nome)

Ordem sugerida. Cada etapa fica atrás de `formation::scenic_v8(seed)`
(marcador A378), sem tocar nas versões 0 a 7.

1. **Base e proteção**
   - Criar `VERSION = 8` e o marcador A378, e conferir que A377 continua
     passando em todos os testes de recurso da v7.
   - Escrever o teste de snapshot (hash de chunks fixos por versão).
   - Documentar o bug da v5 sem corrigi-lo.
2. **Sistemas estelares**
   - Média de 8 planetas, mantendo a física de formação.
   - Luas, inicialmente só visuais e no navegador.
3. **Relevo**
   - Placas tectônicas simples: bordas convergentes geram cordilheiras,
     bordas divergentes geram vales de rifte.
   - Limite de relevo ampliado, por exemplo +2 km / −1 km, revendo o planner
     de chunks.
4. **Hidrologia**
   - Rios continentais com caminho garantido até o mar e vazão acumulada.
   - Lagos com saída e cachoeiras nos degraus de relevo.
5. **Cavernas**
   - Grandes salões, túneis "spaghetti" e "noodle".
   - Aquíferos com nível próprio e rios subterrâneos ligados aos da
     superfície.
   - Tudo disponível na v8, não só no modo cênico.
6. **Desempenho**
   - Cache de coluna e mapa de altura grosso para o planner.
   - Medir disputa no lock do cache de hidrologia.
   - Benchmark de caminhada de 2 km.
7. **Estruturas**
   - Sistema de peças encaixáveis para ruínas novas, reservando espaço
     no terreno.

Para cada etapa: testes unitários, o snapshot de versão, um cenário
automático de pouso e caminhada, e o build release.

- 12/12/2026 · v10 loop #1: raio mínimo 650 km (anões), torre da estrutura única dentro da praça; 457 testes verdes. Próximo: atlas.rs e anomalies.rs. Régua visual: Vintage Story / Minecraft / mods.
- 12/12/2026 · v10 loop #2: atlas.rs (toponímia única, estratos datados, calendário) e anomalies.rs (ovo/colmeia/carne/errante, zonas extremas); 462 testes verdes. Próximo: ligar módulos v10 ao terreno/clima/céu.
- 12/12/2026 · v10 loop #3: relevo v10 (formas, erosão, crateras, vulcões) ligado a `macro_surface_radius`; arcos e estruturas v10 carimbados nos chunks; 463 testes verdes, v9 intacta. Próximo: materiais de superfície (vulcão, estratos, sal, gelo), clima e céu.
- 12/12/2026 · v10 loop #4: `surface_v10.rs` — lava/cinza nos vulcões, geleira e neve pelo clima v10, sal/gipsita em bacias secas, falésias com as cores dos estratos nomeados; 464 testes verdes. Próximo: temperatura/clima v10 no ambiente e céu (sóis extras, anéis, cometas, cor).
- 12/12/2026 · v10 loop #5: temperatura do jogador segue latitude, altitude, estação e zonas extremas (`climate_v10::ambient_k`); cor do céu pela composição do ar em `sky_profile`; 465 testes verdes. Próximo: sóis extras/anéis/cometas no céu, eventos de clima, ecologia.
- 12/12/2026 · v10 loop #6: reprodução selvagem na fauna (`biosphere::wild_breeding`, a cada 45 s, limite por espécie e por vizinhança, sem cadeia alimentar); 466 testes verdes. Próximo: sóis extras/anéis/cometas no céu, ferramentas de debug.
- 12/12/2026 · v10 loop #7: ferramentas de debug (`--dump-planet sistema índice pasta`: texto, JSON, mapas de bioma/temperatura/relevo em PPM, tempo por etapa). Medido: relevo 8 µs/coluna, clima 3,5 µs. 467 testes verdes. Próximo: corpos no céu (sóis extras, anéis, cometas), depois maravilhas.
- 12/12/2026 · v10 loop #8: céu v10 (`rendering/sky_v10.rs` + `atmosphere.wgsl`): sóis companheiros em binários/triplos, cometa com cauda perto do periélio, aurora pela magnetosfera v10. Novo teste valida todos os shaders WGSL com naga (dev-dependency). 469 testes verdes. Próximo: maravilhas (700), anel com sombra.
- 12/12/2026 · v10 loop #9: anel planetário visto do chão (faixa com divisões e vão, escondida atrás do planeta) e sombra do anel escurecendo a luz do sol no terreno; 469 testes verdes, shaders validados. **Bloqueio:** as 700 maravilhas dependem da lista original do usuário (só 275 ids existem em `maravilhas.ron`, nenhum arquivo com as outras 425); fica para quando a lista for enviada. Próximo: desempenho (cache de colunas, LOD).
- 12/12/2026 · v10 loop #10: benchmark `chunk_cost_v9_vs_v10` (ignorado; `-- --ignored --nocapture`): v9 65 ms/chunk, v10 45 ms/chunk em 75 chunks. **Loop parado:** C: com 38 MB livres (limite 100 MB). Falta: itens de desempenho no jogo (p99, travadas), maravilhas (lista original), docs.
- 12/12/2026 · v10 loop #11 (retomado, C: 2,9 GB): planeta errante sem luz de estrela (noite permanente, só brilho geotérmico fraco); marcados 3 itens já cobertos por testes verdes (seis formas, lago salino, calota). 470 testes verdes. Próximo: erupção salva, rios/bacias, peixes por bioma.
- 12/12/2026 · v10 loop #12: eclipse do calendário escurece o sol no jogo (céu e terreno, 8 % na totalidade, ao meio-dia do dia anunciado, só com lua); testes: 60 classes alcançáveis na v10 e companheiras de binários fora do limite de estabilidade. 473 testes verdes. Próximo: peixes por bioma, ecótono, rios/bacias.
- 12/12/2026 · v10 loop #13: ecótono (até metade dos animais na faixa de borda vem do bioma vizinho) e peixes só em água que não congela pelo clima v10; 474 testes verdes. Próximo: rios sem fim no nada, erupção salva, atlas no dossiê.
- 12/12/2026 · v10 loop #14: erupções gravam no mundo (`game/eruptions.rs` + `tectonics::flow_cells`): três línguas de lava descem a encosta, frente de lava e basalto frio atrás, até 160 m do jogador, via `edit_many` (salvo como edição do jogador). 475 testes verdes. Próximo: rios/bacias, atlas no dossiê, escalada.
- 12/12/2026 · v10 loop #15: riacho v10 que esgota os passos termina num lago de bacia fechada; teste em planos sem corte confere que todo fim de riacho segue, empoça ou chega ao mar (passou também sem a correção: no planeta amostrado nenhum riacho morria; a correção cobre o caso raro). 476 testes verdes. Loop pausado a pedido: foco passa a ser progressão das primeiras 2 horas.
- 12/12/2026 · Primeiras 2 horas, parte 1: pouso assistido procura terra firme até 8 km (`Game::dry_ground`); picareta de pedra no kit inicial; caminho de superfície até a picareta de aço sem a nave-mãe (estrutura de campo 2 lingotes + 2 tábuas, carcaça 1 + 1, forja 2 estruturas + 6 lingotes + 4 rochas, picareta carcaça + 3 lingotes); Vesper e objetivo descrevem esse caminho. 479 testes verdes. Próximo: marcos com recompensa, eventos a cada 10–15 min, bot de 2 h.
- 2026-12-12: Beta 0.02 empacotada (dist\Jaramelocraft-Beta-0.02-20261212-182501.zip). Bot/agente (src/agent) pausado: 16-35 blocos colocados em 600 s headless, nao integrado ao autoplay.
- 2026-12-12: bot com ajustes de player: chão/parede de pedra sem madeira, não acumula material, larga só o que pesa. Headless 600 s: 131 colocados, base 180/382 (antes 16-35, ~75).
- 2026-12-12: playtest do bot 1h (seeds 12345/2026) em docs/BOT_PLAYTEST_1H.md; achados: vida só regenera com fome>=80, comida do kit ~1h, mochila lota em 4-6 min, sem madeira no pouso.
- 2026-12-12: bot 1h rodada 2: casa 81% (12345), fornalha, portas, 28 fundições; bancada não feita em 60 min. Ver docs/BOT_PLAYTEST_1H.md.
- 2026-12-13: otimização: limite de FPS (padrão 60, vsync/Fifo em vez de Mailbox), timer 1 ms, 2 geradores em 4 CPUs, horizonte atualiza em voo baixo, chunks não somem acima de 120 m (só >1500 m), vegetação/colunas com cache (mundo idêntico, 487 testes ok). Bench 4 CPUs: p95 19.9 ms, pior trava 153 ms (antes 336), chunks 1345 vs 736.
- 2026-12-13: Beta 0.02.1 (desempenho) empacotada: dist\Jaramelocraft-Beta-0.02.1-20261213-004150.zip, verificada.
- 2026-12-13 · v10 loop #16: atlas no dossiê (estratos com nome/idade/profundidade, anomalia catalogada e calendário de 30 dias; `Gazetteer` persistido em `Progress`) e escalada (`Kit de escalada` 572: sobe parede com estamina, sem atravessar; teste de movimento). 493 testes verdes. Beta 0.02.2 empacotada e verificada: dist\Jaramelocraft-Beta-0.02.2-20261213-142431.zip. Próximo: maravilhas (lista original), atlas no scanner orbital, desempenho no jogo.
- 2026-12-13: benchmark pós-v10 na máquina-alvo (i5-4590 + RX 580), 7 classes, 40 s de caminhada: p50 16,7 ms em todas; p95 17,6-24,1 ms; p99 19,0-76,4 ms; pior quadro 442 ms (classe 57). 30 FPS atendido no p95 em todas; p99 acima de 33 ms só na classe 1 (Terrestre). Ver docs/BENCHMARK_V10.md.
- 27/12/2026: horizonte de 14 km no lugar do anel de 2,5 km; enche em ~20 s na primeira visita, 55 a 72 MB de vértices. Quadro em caminhada: Terrestre 14,7 → 13,0 ms; Aquaplaneta 29,6 → 17,6 ms (criaturas só com as faces voltadas para a câmera). Streaming contra `b90b5c4^`, a 60 FPS: ~380 chunks desenhados após 20 s contra ~290. Em túnel o terreno custa 0,8 ms de GPU: oclusão extra não compensa. Caminhada de 4 min: memória estável em ~410 MB.

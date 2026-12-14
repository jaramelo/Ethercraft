---

# CAPÍTULO 7 — QUALIDADE TÉCNICA

## 7.1 Tamanho e forma do código

O projeto é um único binário Rust (`Jaramelocraft`, pacote `aether_engine` 0.0.1-beta.1), edição 2021, MSRV 1.80. A contagem exata do código-fonte:

| Métrica | Valor |
|---|---|
| Arquivos `.rs` | **140** |
| Linhas de Rust | **60.544** |
| Módulos com mais de 1.000 linhas | **13** |
| Testes unitários | **389** (373 executados, 16 ignorados) |
| Tempo da suíte | **94,11 s** |
| Documentos `.md` em `docs/` | 10 (1.336 linhas) |
| Receitas no catálogo | 166 |
| Itens/blocos catalogados | 600 |
| Classes de mundo | 60 |
| Biomas | 233 |
| Bens não-posicionáveis | 54 |
| Marcas de traje | 6 |
| Elementos químicos | 41 (ids 310–350) |

Os 13 módulos maiores, em linhas:

| Linhas | Arquivo |
|---|---|
| 3.441 | `src/rendering/window.rs` |
| 3.298 | `src/rendering/scene.rs` |
| 1.915 | `src/universe/biome.rs` |
| 1.774 | `src/universe/ecology.rs` |
| 1.291 | `src/game.rs` |
| 1.279 | `src/universe/minerals.rs` |
| 1.241 | `src/rendering/hud_ui.rs` |
| 1.216 | `src/universe/vegetation.rs` |
| 1.201 | `src/universe/wonders.rs` |
| 1.094 | `src/rendering/blocks_textures.rs` |
| 1.086 | `src/universe/geochemistry.rs` |
| 1.039 | `src/simulation/biosphere.rs` |
| 1.018 | `src/universe/animal_model.rs` |

**Leitura:** a distribuição é saudável. O maior arquivo é a janela de renderização (entrada, eventos, tiques e integração), seguido pela cena (malhas e desenho). Nenhum módulo passa de 3.500 linhas, e os subsistemas de mundo foram divididos entre bioma, ecologia, mineral, geochemia, vegetação e maravilhas. A dívida não é de tamanho; é de **acoplamento e documentação**.

## 7.2 Árvore de módulos

```
src/
├── main.rs                 configuração, CLI, boot, loop de testes
├── core/                   seed, clock, math, save_file, threads, player
├── game.rs                 estado central do jogo
├── game/                   actions, combat, farming, fauna, life,
│                           movement, survival, world_events, tests
├── universe/               geração determinística de mundos
│   ├── formation.rs        versões e congelamento de universos antigos
│   ├── formation_v8.rs     regime orbital, classes, marcador A378
│   ├── star_system.rs      sistemas, planetas, luas, órbitas
│   ├── planet.rs           colunas, cavernas, minérios, atmosfera
│   ├── planet_class.rs     tabela de 60 classes
│   ├── biome.rs            catálogo de 233 biomas
│   ├── ecology.rs          comunidades e 40 variantes por bioma
│   ├── geochemistry.rs     tabela periódica e ensaios
│   ├── minerals.rs         famílias de minério e pontos de interesse
│   ├── relief_v8.rs        perfis de relevo da v8
│   ├── ruins.rs / wonders.rs / landmarks.rs
│   └── animal_genome.rs, animal_model.rs, plant_genome.rs,
│       vegetation.rs, species.rs, taxonomy.rs, food_plants.rs ...
├── simulation/             biosphere, física, fluidos, clima, ambiente,
│                           nutrição, inimigos, gado, aldeões, sinal
├── voxel/                  bloco, chunk, cubesphere, mesher, LOD,
│                           streamer, workers, armazenamento, ship_grid
├── rendering/              wgpu, câmera, céu, nuvens, sombras, partículas,
│                           UI (egui), ícones, texturas, mapa, nave, SSTO
├── audio/                  mix, soundtrack (20 faixas), synth, saída rodio
├── crafting.rs / fabrication.rs / stations.rs / cuisine.rs / tools.rs
├── equipment.rs / items.rs / inventory.rs / progression.rs
├── campaign.rs / codices.rs / vesper.rs / chat.rs / navigation.rs
├── travel.rs / ssto.rs / preferences.rs
├── session_save.rs / mothership_store.rs / universe_library.rs
└── core/save_file.rs       RON atômico com rotação de backups
```

### Dependências

| Crate | Versão | Papel |
|---|---|---|
| `wgpu` | 0.20.1 | Renderização Vulkan/DX12 |
| `winit` | 0.29.15 | Janela e eventos |
| `egui`, `egui-winit`, `egui-wgpu` | 0.28 | Interface e HUD |
| `glam` | 0.27 | Álgebra vetorial (f64 no mundo, f32 na GPU) |
| `rodio` | 0.19 | Áudio (vorbis + wav) |
| `ron`, `serde` | 0.8, 1.0 | Saves e configuração |
| `rayon` | 1.10 | Paralelismo de geração de malhas |
| `png` | 0.17 | Texturas incorporadas |
| `bytemuck` | 1.16 | Conversão de vértices para GPU |
| `pollster` | 0.3 | Bloqueio de futures na inicialização |

**Observação:** não há dependência de motor de jogo, física, áudio espacial, ECS, rede ou scripting. Tudo é implementado no projeto. Isso explica tanto a originalidade quanto a dívida em áreas como animação e áudio posicional.

## 7.3 Determinismo e compatibilidade de universos

A geração é baseada em sementes de 64 bits. Cada aspecto usa `mix64`/`unit_float` com constantes distintas, de modo que mudar a altitude não altera o bioma e vice-versa. Os testes cobrem isso explicitamente:

- `same_seed_and_coordinates_same_biome` — bioma estável.
- `same_cell_same_system` — mesma célula galáctica, mesmo sistema.
- `inside_and_outside_and_deterministic` — planeta estável.
- `features_are_deterministic` — feições de minério estáveis.
- `records_are_repeatable_and_varied` — arquivos narrativos estáveis.
- `parallel_results_match_serial_order` — Rayon não muda o resultado.

### Congelamento das versões antigas

`universe/formation.rs` mantém uma escada de versões identificada pelos 16 bits altos da semente:

| Marcador | Versão | Significado |
|---|---|---|
| `0xA372` | v2 | Primeira geração com sistemas extraídos |
| `0xA373` | v3 | Drenagem e hidrologia |
| `0xA374` | v4 | — |
| `0xA375` | v5 | — |
| `0xA376` | v6 | Tabela de mega-biomas curada |
| `0xA377` | v7 | Bancadas, elementos e manufactura |
| `0xA378` | v8 | Relevo, famílias climáticas e luas |

`VERSION = 8` para jogos novos. O teste **`universes_before_v8_are_frozen`** é o contrato mais importante do projeto: ele garante que um save v2–v7 continua gerando exatamente o mesmo planeta, com o mesmo índice e a mesma órbita. `v2_saves_keep_their_seed_and_do_not_receive_v3_drainage` e `legacy_universes_keep_the_exact_old_planet_identity_and_orbits` reforçam o contrato.

**Importante para esta auditoria:** nenhuma recomendação deste documento pode alterar `formation.rs`, `formation_v8.rs` ou as funções de geração usadas por sementes `0xA372..=0xA377`. Conteúdo novo deve entrar por trás de um marcador `0xA379` ou de camadas puramente apresentacionais. Se uma melodia, um bioma ou um material novo mudar o valor de um voxel antigo, o teste de congelamento deve falhar — e isso é feature, não bug.

## 7.4 Saves

### O que é salvo

- **Nave-mãe:** grade de voxels completa (incluindo células AIR, para rastrear remoções), setor galáctico, órbita, hotbar, vitais, modo criativo e inventário (`mothership_store.rs`).
- **Planeta:** alterações de voxels em `DeltaStore` com RLE, separadas da geração procedural; fluidos; drops; bancadas.
- **Progressão:** nível, XP, perks, arquivos, códices, objetivos já pagos, efeitos ativos, expedições.
- **Preferências:** fora dos saves, para que um universo novo herde as configurações.

### Como é salvo

`core/save_file.rs` escreve um RON temporário, sincroniza, substitui o arquivo e mantém **duas gerações válidas**: `.bak` e `.bak2`. Um arquivo corrompido é renomeado para `.corrupt-*`; o original danificado nunca é sobrescrito silenciosamente. O teste `snapshots_rotate_recover_and_never_backup_corruption` cobre o fluxo.

`session_save.rs` envia snapshots para uma thread de escrita via canal e **nunca bloqueia** o loop de jogo durante caminhada ou recebimento de chunks. A espera (`flush`) acontece só na saída e em viagens explícitas. `SAVE_ERROR` guarda o último erro para a interface avisar.

A biblioteca de universos (`universe_library.rs`) aceita apenas diretórios `universe-*` reconhecidos, rejeita symlinks e caminhos arbitrários, protege o diretório ativo e move itens para lixeira de forma reversível. Os testes `library_isolates_universes_protects_active_and_trashes_only_selected_save` e `unknown_paths_are_rejected` cobrem isso.

**Veredito:** o sistema de save é o ponto mais sólido do projeto. É atômico, versionado, tolerante a corrupção, não bloqueante e seguro contra path traversal. A auditoria não encontrou nenhuma operação de exclusão ampla. **Nenhuma recomendação deste documento deve tocar `D:\aether_engine\saves\`.**

### Lacunas restantes

- Não há exportação/importação de um universo inteiro (apenas cópia de diretório manual).
- Não há versionamento explícito das preferências antigas além do `#[serde(default)]`.
- O erro de save aparece em log/chat, mas não há um indicador persistente na HUD.
- O `flush` na saída pode atrasar o fechamento se o disco estiver lento; não há timeout.
- Não há compressão dos `DeltaStore`; um universo com muitas edições pode crescer bastante.

## 7.5 Testes

A suíte tem **389 testes**, dos quais **373 passam** e **16 são ignorados** (sondas exploratórias de bioma, geologia, relevo e vegetação que imprimem amostras em vez de afirmar valores fixos). Tempo total: 94,11 s.

Distribuição por área (contagem real de nomes de teste):

| Área | Quantidade aproximada | O que cobre |
|---|---|---|
| `universe/*` | ~90 | determinismo, classes, biomas, relevo, luas, arquivos, genealogy |
| `rendering/*` | ~50 | compilação WGSL, texturas, ícones, câmera, mapa, LOD |
| `simulation/*` | ~50 | física, fluidos, inimigos, gado, ambiente, nutrição |
| `voxel/*` | ~35 | malha, cubesphere, LOD, streamer, saving, ship grid |
| `game/*` | ~30 | movimento, mineração, combate, fabricação, viagem, colheita |
| `crafting/fabrication/stations` | ~25 | receitas, reparo, bancadas, fornalha |
| `audio/*` | ~9 | tema por contexto, 20 faixas, arquivos no disco |
| `core/*`, `inventory`, `items` | ~20 | seed, clock, save, pilhas, tooltips |
| demais | ~40 | navegação, progressão, campanha, preferências, biblioteca |

**Pontos fortes:** os testes são de comportamento, não de implementação. Eles verificam conservação de itens (`slabs_neither_create_nor_lose_material`, `splitting_and_single_moves_conserve_items_and_wear`), ausência de cycles (`every_bench_recipe_is_reachable_without_cycles`) e contratos de compatibilidade. Há testes de GPU (`wgsl_pipelines_compile_on_a_device`, `new_material_sky_and_cloud_shaders_compile_on_gpu`) que exigem dispositivo e pulam quando não há.

**Pontos fracos:**
- **16 testes ignorados** acumulados. Sondas são úteis, mas deveriam virar testes de intervalo com limites, ou ser movidas para uma ferramenta separada.
- **Nenhum teste de integração de campanha com progressão industrial.** `campaign_advances_through_all_six_chapters_to_earth_epilogue` passa mesmo com equipamento de pedra — o que é exatamente o defeito de design descrito no capítulo 5.
- **Nenhum teste de desempenho automatizado.** O benchmark é um script PowerShell manual.
- **Nenhum teste de interface.** Todas as janelas egui são verificadas por leitura de código, não por teste.
- **Nenhum teste de Caminho crítico de primeiros 10 minutos** (despertar → pouso → primeira picareta → primeira bancada).

**Recomendação:** transformar os 16 ignorados em testes com intervalos concretos e adicionar um teste de "campanha exige progressão" que **falhe hoje**, para guiar a correção P0.

## 7.6 Desempenho e streaming

O streamer mantém uma casca de superfície em torno do jogador. A fila de trabalho é priorizada por distância e reconstruída a cada frame; chunks que o jogador deixou para trás são descartados antes de um worker gastar tempo neles. `MAX_PENDING_JOBS = 64`, no máximo 8 chunks aceitos por frame, com orçamento de ~1,5 ms. Edições usam copy-on-write para snapshots de malha em voo. Vizinhas diagonais são invalidadas para AO e sombra.

O LOD tem quatro bandas, com anel macro que começa fora da vizinhança carregada e fecha antes da banda mais grossa. As malhas grossas preservam extensão celular e normais radiais.

### Números medidos

| Cenário | p50 | p95 | p99 | Máx | > 50 ms |
|---|---|---|---|---|---|
| Caminhada 45 s, seed 12345, i5-4590 + RX 580 | 16,7 | 17,9 | 18,3 | 92,8 | 1 / 2.515 |

**Problema:** essa medição é **anterior à v8**. A v8 acrescentou relevo mais íngreme, duas famílias climáticas novas, luas pousáveis e mais classes. O benchmark `tools/bench-v8.ps1` existe, mas não há registro de execução pós-v8 nos documentos. O número de 1.331 chunks citado no código corresponde ao raio interno 5, não ao padrão de menu 3 (192 m de raio). Em outras palavras: **o jogo está otimizado para uma configuração que o jogador não usa**.

**Recomendação:** medir de novo em três máquinas e publicar os números. Se o p99 passar de 25 ms, reduzir o custo de geração de relevo antes de adicionar conteúdo. A v8 vendeu mais mundo; precisa pagar a conta.

## 7.7 Empacotamento e distribuição

`tools/package-beta.ps1` exige um executável release e um ícone, cria um diretório de staging **novo a cada execução** com timestamp, copia assets, licenças, `JOGAR.bat` e `LEIA-ME.txt`, e comprime em ZIP. Nenhuma execução apaga builds anteriores, saves de desenvolvedor ou dados de jogador. `verify-package.ps1` confere o conteúdo.

Último pacote: `dist\Jaramelocraft-Beta-0.01-20261121-073054.zip`, **84.375.965 bytes**, de 21/11/2026.

**O que está bom:** o empacotamento é determinístico, não destrutivo e verificável. O `JOGAR.bat` permite jogar sem instalar Rust.

**O que falta:**
- Não há assinatura digital nem checksum publicado.
- Não há notas de versão dentro do ZIP (só `LEIA-ME.txt`).
- Não há instalador; para o público amplo, o ZIP com ~84 MB e caminhos longos pode ser um obstáculo.
- O ícone é obrigatório, mas `prepare-icon.ps1` depende de geração manual.

## 7.8 Comentários e afirmações defasadas

Esta é a dívida mais barata de pagar e a mais perigosa para a confiança no código. Encontrei quatro afirmações que não batem com o comportamento atual:

| Local | Afirmação | Realidade |
|---|---|---|
| `src/voxel/ship_grid.rs:5` | “células de 0,5 m” | `VOXEL_SIZE_M = 1.0`; casco 37 × 9 × 61 m |
| `src/game.rs:638` | a impressora cobre “toda receita de bancada de superfície” | `fabrication::satisfies` só aceita impressora nos tiers 10–13 |
| `src/voxel/streamer.rs:295` | “menu radius 5 → 10 chunks = 320 m” | padrão de menu é 3 → 6 chunks = 192 m |
| `src/progression.rs:59` | meta “Forjar o Núcleo Estelar” como ápice | receita é tier 2, disponível cedo; capítulo VI cita “Forja de Precisão” inexistente |

Além disso, `docs/PENDENCIAS.md` e `docs/BETA-0.01.txt` descrevem corretamente os perigos P4 e os trajes Mark, mas `docs/PROGRESSAO.md` ainda ensina cadeias antigas de elementos e não menciona a impressora Mk IV nem o Fabricador Mestre. A documentação não está errada por omissão: está **desatualizada por camadas**, como o próprio projeto (v2 → v8).

**Regra recomendada:** toda afirmação numérica em comentário deve virar constante ou teste. Se o texto diz “320 m”, deve haver um `assert_eq!(horizontal_chunks() * CHUNK_METERS, 320.0)` — ou o texto deve ser corrigido.

## 7.9 Riscos técnicos

| Risco | Severidade | Mitigação |
|---|---|---|
| Quebrar universos v0–v7 ao adicionar conteúdo | **Alta** | Manter `universes_before_v8_are_frozen`;novo conteúdo atrás de marcador novo |
| Perda de save por erro de escrita | Baixa | Já há rotação atômica; adicionar aviso persistente na HUD |
| p99 pós-v8 acima de 25 ms | Média | Benchmark em 3 máquinas antes de novas features |
| Crescingo 3.441 linhas em `window.rs` | Média | Extrair manipuladores de evento e painéis para módulos |
| 16 testes ignorados virando dívida | Baixa | Converter em testes de faixa ou mover para ferramenta |
| Receitas órfãs (12 elementos sem uso) | Média | Conectar a novas cadeias P6 ou documentar como reserva |
| Documentação desatualizada enganando jogador | **Alta** | Revisão única de `PROGRESSAO.md`, `PENDENCIAS.md` e textos da Vesper |

## 7.10 Veredito do capítulo

Tecnicamente, o Jaramelocraft é **surpreendentemente sólido para uma beta**: 60 mil linhas, 389 testes, determinismo verificado, saves atômicos, empacotamento não destrutivo e um pipeline gráfico real. O que ameaça o projeto não é qualidade de código — é **desalinhamento entre código, documentação e promessa ao jogador**. Os quatro comentários defasados e a campanha desconectada da progressão são sintomas do mesmo problema: cresceu rápido, em camadas, sem reescrever as camadas antigas.

**As cinco correções técnicas de maior impacto:**
1. **Congelar os fatos:** corrigir os quatro comentários/testes defasados. (P0, S)
2. **Benchmark pós-v8** em três máquinas, com números publicados. (P1, M)
3. **Converter 16 testes ignorados** em verificações com limites. (P1, M)
4. **Aviso de erro de save** persistente na HUD. (P2, S)
5. **Extrair painéis de `window.rs`** para módulos menores. (P2, M)

O capítulo 8 reúne todas as propostas em uma lista priorizada de melhorias.

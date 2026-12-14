# Mods do Minecraft como inspiração

**Data:** 28/11/2026.
**Regra:** inspiração de **ideias e estrutura**, nunca de arte, nomes, criaturas ou estruturas copiadas. Tudo passa pela lore (descendentes da Terra, Diáspora, Guerra no Céu) e pela física de cada família de planeta.

## 1. Os mods mais citados e o que cada um ensina

### Biomas e relevo
| Mod | O que faz bem | O que levar para o Jaramelocraft |
|---|---|---|
| **Terralith** | ~100 biomas com blocos quase só vanilla; relevo dramático (picos, cânions, ilhas flutuantes) | Variedade vem de **forma do relevo + combinação de blocos existentes**, não de blocos novos. Combina com os sub-biomas v8 e as maravilhas |
| **Tectonic** | Continentes, cordilheiras e rios em escala grande, sem biomas novos | Mostra que relevo bom sozinho já é exploração. Ideia: **cordilheiras contínuas e vales de rio** como estrutura de macro-relevo v9 |
| **Biomes O' Plenty** | 50+ biomas com flora própria, estável e leve | Cada bioma com **uma planta assinatura** reconhecível de longe. Já temos o genoma vegetal; falta "a árvore deste lugar" |
| **Regions Unexplored**, **Nature's Spirit** | Biomas com paletas fortes (outono, cerejeira, pântano de cipreste) | **Paletas sazonais por estrela e eixo**, e biomas "postal" raros (1 a 3% do mapa) para surpreender |
| **Oh The Biomes You'll Go** | Biomas exóticos, árvores gigantes | Árvores colossais como marco: é a fase 3 das maravilhas |
| **Twilight Forest** | Uma dimensão com progressão por chefes e estruturas | **Planeta-masmorra:** um mundo da campanha cuja exploração é uma sequência de estruturas trancadas |
| **Alex's Caves** | Cavernas-bioma raras e enormes, cada uma com tema, mob e recompensa | **Cavernas-maravilha:** câmaras de 100 m+ com tema por família (geodo gigante, caverna de ácido, mundo de fungos subterrâneo) |
| **Lush/Dripstone (vanilla 1.17+)** | Cavernas com vegetação e espeleotemas | Estalactites, cortinas minerais e lagos subterrâneos dentro das cavernas existentes |

### Estruturas e ruínas
| Mod | O que faz bem | O que levar |
|---|---|---|
| **When Dungeons Arise** | Estruturas enormes (castelos, navios, torres) com chefes e muito loot | **Ruínas grandes e raras** como destino de expedição, visíveis de longe |
| **YUNG's Better Dungeons / Strongholds / Mineshafts** | Reformula estruturas existentes: salas variadas, armadilhas, iluminação, decoração por tema | **Montagem modular de salas** (corredores, salas, escadas, câmara final) em vez de um bloco fixo por tipo |
| **Dungeons and Taverns**, **Structory** | Estruturas pequenas e médias que parecem parte do mundo | Muitas **ruínas pequenas de ambiente** (marcos, muros, postos, sinais) espalhadas entre as grandes |
| **Repurposed Structures** | Variantes de cada estrutura por bioma | **Uma variante de material por família de planeta**: bunker de gelo no criogênico, de basalto no vulcânico |
| **Towns and Towers** | Variação de vilas | Vilas dos clados com plantas diferentes por bioma |
| **Recurrent Complex** | Centenas de estruturas por dados | **Estruturas descritas em dados** (como o catálogo RON das maravilhas): dá para chegar a centenas sem tocar no motor |

### Criaturas e vida
| Mod | O que levar |
|---|---|
| **Alex's Mobs** | Cada animal com **um comportamento assinatura** (pescar, cavar, planar, imitar) e um uso para o jogador. Nossa fauna procedural pode ganhar um "verbo" por ordem taxonômica |
| **Create** | Máquinas visíveis e mecânicas, satisfatórias de ver funcionar. Ideia para depois: esteiras e engrenagens sobre os sinais elétricos |

## 2. Princípios tirados dos mods
1. **Raridade em camadas:** muito comum (rochas e plantas), comum (ruínas pequenas), incomum (sub-bioma, ruína média), raro (maravilha, ruína grande), lendário (1 por planeta).
2. **Legível de longe:** toda estrutura rara precisa de silhueta no horizonte. Para as maravilhas, o anel distante já faz isso.
3. **Recompensa proporcional:** quanto mais longe e mais difícil, melhor o loot e o códice.
4. **Variante por bioma:** a mesma estrutura em materiais da família do planeta parece nova sem custo de modelagem.
5. **Dados, não código:** catálogos RON para maravilhas e, agora, para salas de ruínas.

## 3. Plano: terminar as maravilhas
| Fase | Conteúdo | Estado |
|---|---|---|
| 1–2 | 15 formas geológicas, 219 maravilhas, blocos minerais, LOD distante | ✅ |
| 3 | Vida e restos: árvore colossal, campo de fungos gigantes, ossada colossal, recife, cachoeira petrificada (29 maravilhas, total 248) | ✅ |
| 4 | Água, fogo e gelo: gêiseres, lagos especiais, penitentes, tubos de lava e cavernas de gelo, meteoritos (27 novas + 8 refeitas, total 275) | ✅ |
| 5 | Céu: eventos atmosféricos por região (aurora, pilares de luz, miragem) | pendente |
| 6 | Comportamentos e códices | pendente |

## 4. Ruínas v9 (inspirado em YUNG's, When Dungeons Arise e Structory) — ✅ entregue em 29/11/2026
Módulo `universe/ruins_v9.rs` e catálogo de salas `assets/ruins/salas.ron` (14 salas: dormitório, laboratório, estufa morta, arquivo, arsenal, depósito, oficina, enfermaria, capela da Diáspora, sala de comando, reator, hangar desabado, refeitório e cofre da caixa-preta).
- **Posto:** 1 ou 2 salas na superfície.
- **Complexo:** 3 a 9 salas com portas entre elas, cantos desabados, porão com escada e, em metade deles, o cofre.
- **Cidadela:** cerca de 12% das ruínas v9.
  - Muralha com ameias, quatro torres de canto e portão.
  - Torre central de 30 a 40 m com janelas.
  - Porão com cofre sempre.
  - Guarnição extra (Colosso, Executor e Torreta).
  - Torre e muralhas aparecem no horizonte distante.
- **Materiais por família:**
  - basalto no vulcânico;
  - gnaisse com gelo no criogênico;
  - aço com ferrugem no metálico;
  - arenito com areia no árido;
  - osso e tecido nos mundos de carne;
  - titânio com musgo nos mundos vivos.
- **Decadência:** paredes e tetos caídos, janelas quebradas, crescimento por cima.
- **Integração:**
  - baús de loot e de relíquia (códices, XP, campanha);
  - guarnição Égide ao chegar;
  - scanner orbital;
  - nunca sobre ruínas antigas nem maravilhas.
- **Verificação:**
  - 4 testes;
  - folha de contato (`write_ruin_contact_sheet`, ignorado por padrão);
  - captura no jogo com `AETHER_GOTO_RUIN=1` e `AETHER_RUIN_SCALE=Cidadela`.
  - Fotos: `docs/visual/ruinas_v9.png` e `ruinas_v9_cidadela.png`.

### Plano original
Tudo atrás de `formation::v9`; as ruínas v8 continuam congeladas.
1. **Montagem modular:** cada ruína v9 é um grafo de salas (entrada, corredor, sala, escada, cofre) montado por semente. As salas são descritas num catálogo RON (`assets/ruins/salas.ron`).
2. **Três escalas:**
   - **Postos (pequena):** um muro, um sinal de socorro, uma cápsula caída. Muito comuns e com loot leve.
   - **Complexos (média):** os 7 tipos atuais, agora com 3 a 8 salas e subsolo.
   - **Cidadelas (grande):** rara (1 a cada ~4 km), 60 a 120 m, torre visível no horizonte, chefe Égide e códice garantido.
3. **Variante por família:** a paleta de materiais muda com o mundo (gelo, basalto, metal, coral, carne).
4. **Narrativa ambiental:** salas com "cenas" (laboratório abandonado às pressas, barricada, dormitório) e terminais com fragmentos da Guerra no Céu.
5. **Silhueta distante:** cidadelas entram no anel distante como as maravilhas.

## Fontes
- [CurseForge: top biome mods](https://blog.curseforge.com/top-minecraft-biome-mods/)
- [CurseForge: top world generation mods](https://blog.curseforge.com/top-minecraft-world-generation-mods/)
- [CurseForge: top exploration mods](https://blog.curseforge.com/top-minecraft-exploration-mods/)
- [CurseForge: best dungeon mods](https://blog.curseforge.com/best-minecraft-dungeon-mods/)
- [minecraft.how: biome mods guide 2026](https://minecraft.how/blog/post/minecraft-biome-mods-guide-2026)
- [GameRant: best biome mods](https://gamerant.com/minecraft-best-biome-mods/)
- [Terralith (CurseForge)](https://www.curseforge.com/minecraft/mc-mods/terralith)
- [YUNG's Better Dungeons (CurseForge)](https://curseforge.com/minecraft/mc-mods/yungs-better-dungeons)
- [8bittoast: structure mods](https://8bittoast.com/minecraft-structures-mods/)
- [Sportskeeda: world generation mods](https://www.sportskeeda.com/minecraft/minecraft-world-generation-mods)

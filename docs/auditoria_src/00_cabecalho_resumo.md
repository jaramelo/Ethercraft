# JARAMELOCRAFT — AUDITORIA GERAL DO JOGO

**Versão auditada:** Beta 0.01 · build local de 28/11/2026  
**Escopo:** código em `src/`, documentos em `docs/`, catálogo real de itens e receitas extraído do próprio jogo.  
**Método:** leitura do código, dos documentos de estado e dos testes; extração do catálogo (`items::catalog`) e de todas as receitas (`crafting::all_recipes`); análise do grafo de dependências; contagem de módulos, linhas e testes.  
**O que este documento não é:** não é um teste de balanceamento jogado de ponta a ponta. Onde não houve medição em jogo, o texto diz isso explicitamente.

Este arquivo tem duas metades. A primeira é uma leitura crítica do jogo: o que ele é, como as peças se encaixam, o que já está bom e onde o jogador se perde. A segunda é um acervo de referência: fichas dos 600 itens, das 166 receitas, das 60 classes de planeta, dos 233 biomas e dos testes, além dos documentos originais. A intenção é que ele sirva tanto para decidir o próximo passo quanto para consultar "o que é este item e para que serve".

---

## Como ler as prioridades

| Código | Significado | Quando atacar |
|---|---|---|
| **P0** | Corrige uma mentira, um risco de perda de save ou um bloqueio de progressão | Antes de qualquer build pública |
| **P1** | Melhora direta da primeira hora e da progressão principal | Próxima milestone |
| **P2** | Profundidade, variedade e polimento | Depois de P1 |
| **P3** | Visão de longo prazo, depende de outras frentes | Quando houver base |

**Esforço:** `S` = até um dia; `M` = dois a cinco dias; `L` = uma a duas semanas; `XL` = mais de duas semanas.

---

## Sumário executivo

Jaramelocraft já não é um protótipo de voxel com planetas. É um jogo de exploração e sobrevivência com uma identidade rara: ficção científica dura, humanidade dispersa, nenhum alienígena, mundos gerados por física e uma progressão industrial que começa em elementos químicos e termina em um traje Mark V. A worldgen v8 entrega 60 classes de planeta, 233 biomas, luas, relevo por perfil, ecologia mineral, clima por família e estruturas; a progressão P1–P4 entrega 41 elementos, uma impressora 3D de quatro níveis, onze estações de fabricação, dezesseis materiais complexos e seis trajes. Isso é muito conteúdo para uma beta 0.01.

O problema não é falta de conteúdo. É **falta de costura entre os conteúdos**. O jogo tem três camadas que ainda não conversam bem:

1. **A camada de sobrevivência clássica** (pedra, fornalha, lingote, picareta, comida, oxigênio) continua sendo a que o jogador entende e a que a Vesper ensina.
2. **A camada industrial nova** (elementos, impressora, bancadas especializadas, trajes Mark) é mais profunda, mas chega por receitas e menus, não por uma narrativa de descoberta.
3. **A camada de campanha** (caixas-pretas, ruínas, Núcleo Estelar, Rota do Sinal) pode ser concluída sem passar pela camada 2. O Núcleo Estelar ainda é fabricado na Bancada de Montagem com ouro, cristal e bronze.

O resultado é um jogo em que o caminho mais curto para "terminar" ignora a parte mais original. A correção mais importante desta auditoria não é adicionar uma sexta fase: é **fazer a campanha exigir a progressão industrial** e fazer a progressão industrial ser ensinada pelo mundo, não só pelo menu.

### O que está claramente bom

- **Identidade:** o universo é coerente. Nada de alienígenas; tudo é humano, pós-humano ou bioengenharia. Isso dá personalidade a cada planeta, ruína e livro.
- **Worldgen:** 60 classes, 233 biomas, luas, perfis de relevo, feições minerais e clima por família. A variedade de paisagem é o maior ativo do jogo.
- **Determinismo:** universos antigos continuam idênticos; o save guarda a versão; há testes de compatibilidade. Isso é raro e valioso.
- **Progressão industrial:** a ideia de extrair elementos da rocha, imprimir componentes e subir bancadas é sólida e combina com o tom hard sci-fi.
- **Trajes e perigos:** o sistema Mark 0–V com dano progressivo (em vez de bloqueio) é uma boa decisão de design: respeita o jogador e mantém o risco.
- **Documentação:** `PROGRESSAO.md`, `PENDENCIAS.md`, `WORLDGEN_V8.md` e o LEIA-ME são detalhados e honestos. Isso é uma vantagem competitiva do projeto.
- **Testes:** 373 testes aprovados, incluindo alcançabilidade de receitas, determinismo e compatibilidade de saves.

### Os dez riscos principais

1. **A orientação da Vesper ficou velha depois da P3.** Ela ainda manda fazer a bancada com 4 tábuas e 2 rochas e a forja com 6 lingotes de aço e 8 rochas. As receitas mudaram. É a primeira coisa que o jogador vê e a primeira quebra de confiança. **(P0)**
2. **A campanha não exige a progressão nova.** O Núcleo Estelar sai na Bancada de Montagem. Um jogador pode ignorar elementos, impressora, bancadas e trajes Mark e ainda assim "zerar". **(P0)**
3. **O inventário de 36 slots não foi desenhado para 41 elementos + 21 componentes + 16 materiais.** O jogador passa a administrar o menu em vez de explorar. **(P1)**
4. **As bancadas só existem na superfície.** A nave-mãe é o lugar onde o jogador vive, mas não pode fabricar lá além da impressora. Isso força viagens e quebra o ritmo. **(P1, previsto para P6)**
5. **Muitos elementos não têm uso.** 12 dos 41 não aparecem em nenhuma receita exata; outros só entram como família genérica. O jogador minera sódio, cálcio e cloro e não sabe para quê. **(P1)**
6. **Os recursos exclusivos da v8 não têm receitas próprias.** Quartzo prismático, silício púrpura, fluorita, bismuto, vidro radioativo e nódulo de manganês entram só como família. A promessa de "cada mundo tem um recurso" fica pela metade. **(P1)**
7. **O custo do Mark V e do Fabricador Mestre é altíssimo e opaco.** A cadeia exige platina, irídio, ósmio e ródio, que são raros e não têm caminho garantido. Sem uma forma de mirar esses recursos, o fim da progressão vira sorte. **(P1)**
8. **A interface concentra informação demais em janelas pequenas.** Fabricação, mochila, trajes, mapa, navegação, códices e progresso competem pelo mesmo espaço. Não há um "modo expedição" limpo. **(P2)**
9. **A performance ainda não foi medida nas máquinas-alvo.** O último p99 conhecido é 18,3 ms em um i5-4590/RX 580, mas a v8 adicionou relevo, luas, feições e clima. Falta benchmark atualizado. **(P1)**
10. **O áudio e a apresentação não acompanham o conteúdo.** 20 faixas relaxantes e efeitos sintetizados são um começo, mas não há áudio espacial, música reativa a bioma ou mistura por distância. **(P2)**

### Métricas do estado atual

| Métrica | Valor |
|---|---|
| Arquivos Rust | 140 |
| Linhas de Rust | 60.544 |
| Módulos com mais de 1.000 linhas | 12 |
| Itens no catálogo | 600 |
| Receitas fixas + cozinha | 166 |
| Elementos coletáveis | 41 |
| Componentes impressos | 21 (18 partes + 3 cabeçotes) |
| Materiais complexos | 16 |
| Bancadas e estações | 11 (2 antigas + 8 novas + fornalha) |
| Trajes Mark | 6 (0 a V) |
| Classes de planeta | 60 |
| Biomas | 233 |
| Faixas de música | 20 |
| Testes aprovados | 373 |
| Testes ignorados | 16 |
| Documentos de projeto | 11 arquivos Markdown, ~1.400 linhas |

### Se você só puder fazer cinco coisas

1. **Reescreva a orientação da Vesper e os objetivos para a progressão P1–P4.** Ela é o tutorial inteiro. (P0, S/M)
2. **Coloque a campanha atrás da progressão:** o Núcleo Estelar e as caixas-pretas finais exigem o Fabricador Mestre ou pelo menos a Estação de Trajes. (P0, S)
3. **Dê um lar para os elementos:** um baú de amostras ou um "coletor de elementos" na nave, com pilhas maiores e filtro por família. (P1, M)
4. **Leve as bancadas para a nave-mãe** ou permita uma bancada portátil de campo. (P1, M/L)
5. **Faça uma passagem de balanceamento jogada**, com um diário de 10 horas: quanto tempo até a primeira bancada, até o Mark I, até o Mark III, até o Núcleo Estelar. Sem isso, todos os números desta auditoria são hipóteses. (P1, L)

---

## O jogo em uma página

**Fantasia central:** você é o último sobrevivente acordado de uma nave-mãe à deriva. Desce a planetas inóspitos numa SSTO, coleta matéria, sobrevive, encontra vestígios da humanidade e sobe de novo. A nave é a base; o universo é o mapa; a Terra é o destino.

**Loop principal:**

1. Acordar na Lázaro-09, ouvir a Vesper, escolher um destino no painel de navegação.
2. Descer na SSTO, pousar, sair a pé.
3. Coletar rocha, minério, fibra, água, sementes e elementos.
4. Sobreviver: oxigênio, bateria, comida, temperatura, radiação, fauna.
5. Fabricar: fornalha, ferramentas, abrigo, bancada, componentes, bancadas melhores.
6. Explorar: ruínas, maravilhas, vilas, cavernas, estruturas Égide.
7. Voltar à nave, imprimir componentes, viajar para outro planeta ou sistema.
8. Repetir com equipamento melhor e mundos mais hostis.

**O que o loop promete e o que ele entrega hoje:**

| Promessa | Entrega atual | Lacuna |
|---|---|---|
| "Cada planeta é um problema" | Perigos, clima, gravidade, recursos e classes distintas | O problema ainda é resolvido principalmente com roupa e comida, não com preparação específica |
| "Sua nave é sua base" | Casco, armazenamento, impressora, SSTO, órbita | Bancadas, cama e vida a bordo são limitadas; a nave é um menu com corredor |
| "Você constrói a civilização de novo" | Bancadas, estufas, luz, portas, funis | A base não cresce para além de uma cabana; não há defesa, energia ou automação profunda |
| "A humanidade deixou um rastro" | Ruínas, catedrais, vilas, códices, caixas-pretas | O rastro é conteúdo opcional; a campanha pode ser concluída sem ele |
| "Hard sci-fi" | Elementos, química, trajes, pressão, radiação | A maior parte da química é decoração; só 29 elementos têm uso exato |

**Público provável:** jogadores de Minecraft técnico, Starbound, Astroneer e survival espacial que gostam de ler, explorar e montar cadeias de produção. Não é um jogo de ação rápida nem um simulador de voo.

**Duração ideal de sessão:** 40–90 minutos. O ciclo "descer, coletar, voltar, imprimir, descer de novo" funciona nessa escala. Sessões muito curtas ficam dominadas por viagem e menu; muito longas, pela repetição de mineração.

**Onde está a diversão hoje:** na primeira descida, no primeiro horizonte novo, no primeiro cristal, na primeira ruína, no momento em que a impressora começa a produzir componentes. **Onde ela vaza:** na segunda mineração do mesmo minério, no menu de fabricação com 84 receitas de mochila, na viagem de volta sem nada para fazer, na falta de um objetivo claro depois do primeiro Mark.

---

## O que este documento cobre

- **Capítulo 1 — O jogo como ele é:** modos, controles, loop, progressão, economia, público.
- **Capítulo 2 — Mundos:** worldgen v8, classes, biomas, relevo, clima, cavernas, hidrologia, estruturas, recursos.
- **Capítulo 3 — Progressão e economia:** P1 a P4, grafo de receitas, elementos, componentes, bancadas, trajes, custos, gargalos.
- **Capítulo 4 — Sobrevivência, traje e combate:** oxigênio, bateria, fome, temperatura, radiação, dano, ferramentas, armas, fauna.
- **Capítulo 5 — Nave, viagem e campanha:** nave-mãe, SSTO, órbita, saltos, ruínas, vilas, códices, Núcleo Estelar.
- **Capítulo 6 — Interface, áudio e gráficos:** HUD, menus, acessibilidade, música, efeitos, renderização.
- **Capítulo 7 — Qualidade técnica:** arquitetura, dívida técnica, testes, saves, performance, empacotamento.
- **Capítulo 8 — Melhorias priorizadas:** 70 propostas com problema, solução, impacto, esforço e arquivos.
- **Capítulo 9 — Roadmap:** P5, P6, P7, critérios de aceite e riscos.
- **Apêndices:** módulos, fichas de itens, fichas de receitas, classes, biomas, testes, glossário e documentos originais.

---

## Uma nota sobre os números

Os números de itens, receitas, classes e biomas vêm do jogo em execução, não de estimativa. Os números de linhas vêm da contagem de arquivos. Os tempos de jogo e custos de progressão são **estimativas de projeto** baseadas nas receitas e nas taxas atuais; não foram medidos com jogadores. Onde o texto diz "cerca de", é estimativa. Onde diz "hoje", é comportamento observado no código.

A auditoria foi escrita depois da P4. Isso significa que ela já enxerga os trajes Mark, mas ainda não enxerga a P5 (ferramentas Mark I–VI e drone) nem a P6 (nave que cresce). Essas duas fases aparecem como recomendação, não como estado.

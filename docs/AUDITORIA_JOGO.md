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

---

# CAPÍTULO 1 — O JOGO COMO ELE É

## 1.1 Três modos, um só corpo

O jogo tem três modos de controle, e a transição entre eles é o eixo da experiência:

| Modo | O que você controla | O que muda | O que não muda |
|---|---|---|---|
| **A pé** (`Mode::Foot`) | O astronauta | Colisão, oxigênio, bateria, fome, temperatura, radiação, perigos, combate, mineração, construção | Inventário, progresso, traje, itens |
| **SSTO** (`Mode::Ship`) | A nave de pouso | Voo atmosférico e vácuo, acoplamento, pouso, inventário da nave | Inventário do astronauta, progresso |
| **Nave-mãe** (`Mode::Mothership`) | O astronauta dentro do casco | Grade de voxels própria, impressora, armazenamento, mapa, viagem | Quase tudo o mais |

A nave-mãe é o único lugar onde a impressora 3D funciona. A SSTO é o único veículo que desce e sobe. O astronauta é o único que sofre perigo ambiental. Essa separação é clara e funciona; o problema é que o jogador passa tempo demais no modo errado para a tarefa que quer fazer.

**Recomendação estrutural:** trate os três modos como "telas de uma mesma base", não como minijogos separados. A nave-mãe deveria permitir fabricar (bancada portátil ou bancadas instaláveis), dormir, cozinhar e organizar o inventário sem obrigar uma descida. A SSTO deveria permitir acessar o inventário da base e o mapa. Hoje, cada troca de modo é uma troca de contexto mental.

## 1.2 Controles

| Ação | Tecla / botão | Observações |
|---|---|---|
| Mover | WASD | Relativo à câmera |
| Olhar | Mouse | Sensibilidade configurável |
| Pular | Espaço | Pulo automático opcional |
| Correr | Ctrl | Gasta mais comida e estamina |
| Agachar | Shift | Também desce no nado |
| Nadar rápido | Ctrl + W | Gasta estamina; recupera até 20% para outra arrancada |
| Subir/descer na água | Espaço / Shift | Olhar para cima/baixo também direciona |
| Minerar | Botão esquerdo | Depende da ferramenta e da dureza |
| Colocar / usar / colher | Botão direito | Contextual |
| Hotbar | 1–9 / roda | Nove slots |
| Mochila e fabricação | E | Também acessa equipamentos |
| Transferir pilha | Shift + clique | Entre hotbar, mochila e baú |
| Dividir pilha | Clique direito | Uma unidade por vez |
| Coletar planta | F | Também entra/sai da SSTO |
| Mapa e destino | M | Scanner orbital, ruínas, maravilhas |
| Navegação | N | Sistema, galáxia, Rota do Sinal |
| Arquivos | K | Códices e dossiê |
| Chamar SSTO | E → controle remoto | Pousar, subir, pousar sob a nave ou no marcador |
| Repetir orientação | J | Shift + J silencia a Vesper |
| Tela cheia | F11 | |
| Pausa / salvar | Esc | Configurações e save |
| Criativo | F6 | Catálogo, voo, mineração instantânea |

**O que falta:** remapeamento de teclas, suporte a controle, alternância de "segurar para minerar" e uma tela de controles dentro do jogo. O LEIA-ME lista as teclas, mas o jogo não.

## 1.3 A primeira hora, passo a passo

O que o jogador realmente faz hoje, na ordem em que o jogo o empurra:

1. **Despertar.** A Vesper fala. O jogador está na nave-mãe, sem saber o que é impressora, bancada ou elemento.
2. **Primeira descida.** A SSTO desce. O jogador vê um planeta, coleta rocha, faz uma picareta de pedra.
3. **Fornalha.** Oito rochas viram fornalha. O jogador minera ferro e carvão, funde o primeiro lingote.
4. **Oxigênio.** Derrete gelo, faz água, fabrica a célula de eletrólise, recarrega o O₂.
5. **Bancada.** A orientação manda 4 tábuas + 2 rochas. A receita real pede uma **estrutura de bancada impressa** + 2 rochas. O jogador não tem a estrutura, não sabe que precisa voltar à nave e não entende por que a receita "não existe".
6. **Impressora.** Se o jogador descobrir sozinho, volta à nave, abre a fabricação, vê a impressora, imprime a estrutura. Se não, fica preso.
7. **Forja.** A orientação manda 6 lingotes de aço + 8 rochas. A receita real pede 2 estruturas, 4 lingotes de ferro, 1 carcaça de alumínio e 2 bobinas de cobre. O jogador precisa de componentes que ainda não sabe imprimir.
8. **Bancadas novas.** Química, trajes, eletrônica, refinaria, superligas, isótopos, salvamento, mestre. Cada uma exige componentes de uma bancada anterior.
9. **Trajes Mark.** Mark 0 na Montagem; Mark I–IV na Estação de Trajes; Mark V no Mestre.
10. **Campanha.** Caixas-pretas, Núcleo Estelar, Rota do Sinal. O Núcleo Estelar não exige nada disso.

**Diagnóstico:** o passo 5 é o ponto de ruptura. O jogador que não entende a impressora não chega ao passo 8. A orientação da Vesper precisa ser reescrita junto com a progressão. Não é um detalhe de texto; é o tutorial inteiro.

## 1.4 A progressão real vs. a progressão ensinada

O jogo tem duas progressões paralelas:

**Progressão ensinada (Vesper + objetivos):**

```
pedra → fornalha → ferro → oxigênio → bancada → forja → cristal → comida → ruína
```

**Progressão real (receitas P1–P4):**

```
elementos → impressora Mk I → componentes → estrutura de bancada → Montagem
→ Química / Trajes → Forja → Eletrônica → Refinaria / Superligas
→ Isótopos / Salvamento → Mestre → Mark V
```

A segunda é mais interessante, mais coerente com o tom do jogo e mais longa. A primeira é a que o jogador vê. **Unificar as duas é a tarefa de design mais importante do próximo ciclo.**

Uma forma simples de fazer isso: cada etapa da Vesper deve pedir um item que só existe na progressão real, e cada bancada nova deve anunciar a seguinte. Exemplo:

| Etapa | Objetivo atual | Objetivo proposto |
|---|---|---|
| 1 | Picareta de pedra | Picareta de pedra |
| 2 | Fornalha | Fornalha |
| 3 | Primeiro metal | Primeiro metal |
| 4 | Oxigênio | Oxigênio |
| 5 | Bancada | **Imprimir a estrutura de bancada na nave** e montar a Montagem |
| 6 | Forja | **Imprimir carcaça de alumínio e bobinas** e montar a Forja |
| 7 | Ferramentas | **Bancada Química + Estação de Trajes** |
| 8 | Comida | Comida (mantém) |
| 9 | Ruína | **Primeiro traje Mark I** |
| 10 | — | **Eletrônica + Refinaria** |
| 11 | — | **Superligas + Isótopos** |
| 12 | — | **Salvamento + Mestre** |
| 13 | — | **Mark V + Núcleo Estelar** |

Isso transforma a progressão industrial em espinha dorsal, em vez de conteúdo opcional.

## 1.5 Os objetivos existentes

O jogo tem 20 objetivos (`progression::GOALS`), cada um valendo 25 XP:

1. Primeira picareta
2. Fabricar uma fornalha
3. Fundir ferro
4. Picareta de aço
5. Encontrar ouro
6. Encontrar cristal
7. Picareta de cristal
8. Colher um canteiro
9. Domesticar um animal
10. Criar um filhote
11. Saquear uma ruína
12. Forjar o Núcleo Estelar
13. Derrotar um Colosso Égide
14. Produzir oxigênio
15. Construir um abrigo com porta
16. Descansar em leito de abrigo
17. Aparar um golpe em combate
18. Banhar-se em fonte termal
19. Cultivar em estufa iluminada
20. Neutralizar um robô Égide

**O que está bom:** os objetivos cobrem estilos diferentes (combate, agricultura, construção, exploração) e não são só "colete X".

**O que falta:** nenhum objetivo menciona elementos, impressora, bancadas novas, trajes Mark ou a campanha. A lista foi escrita antes da P1. Um jogador que faz todos os 20 pode nunca ter visto a impressora.

**Recomendação:** adicione 12 objetivos novos, um por marco industrial, e reordene a lista para que os primeiros seis ensinem a progressão real. Como os saves guardam objetivos por posição, os novos vão no fim (o código já documenta essa regra).

## 1.6 XP, perks e efeitos

- **XP:** 20 XP por nível; objetivos dão 25; biomas novos dão 15; dois minutos em um planeta novo dão 50.
- **Perks:** Minerador (+15% de mineração por nível), Conservação (15% de não gastar ferramenta), Metabolismo (-10% de fome), Estiva (+4 kg de carga).
- **Efeitos temporários:** Estimulante (+35% de velocidade), Foco (mineração em dobro), Antitóxico (-50% de dano), 120 segundos.
- **Pesquisa de campo:** catalogar biomas reduz o gasto de bateria em até 20% e aumenta o alcance do scanner de 64 m para 96 m.
- **Expedições:** até oito planetas distintos, +2 kg de carga cada.

**Diagnóstico:** o sistema de XP é funcional, mas desconectado da progressão industrial. Nenhum perk ajuda a imprimir, a minerar elementos ou a sobreviver a perigos. O jogador pode maximizar Minerador e Estiva sem nunca montar uma bancada química.

**Recomendação:** adicione perks ou bônus ligados à nova economia:
- **Metalurgia:** +10% de rendimento de elementos por nível.
- **Impressão:** -10% de tempo/custo de componentes.
- **Isolamento:** +1 de proteção contra um perigo escolhido.
- **Logística:** +1 slot de inventário por nível (ou pilhas de 128 para elementos).

## 1.7 Sessão, ritmo e dificuldade

**Sessão típica de 60 minutos hoje:**

| Minuto | Atividade | Sensação |
|---|---|---|
| 0–5 | Menu, nave, escolha de destino | Expectativa |
| 5–10 | Descida, pouso, primeira caminhada | Encantamento |
| 10–25 | Mineração e coleta | Prazer mecânico, começa a repetir |
| 25–35 | Volta à nave, menu de fabricação | Fricção |
| 35–45 | Impressão, nova descida | Progresso |
| 45–55 | Combate ou ruína | Pico de tensão |
| 55–60 | Volta, save, menu | Encerramento |

**Onde o ritmo quebra:**
- A viagem de volta à nave é longa e sem eventos.
- O menu de fabricação tem 84 receitas de mochila, muitas irrelevantes.
- A primeira bancada exige uma volta à nave que o jogo não anuncia.
- A segunda descida no mesmo planeta é repetitiva; não há eventos dinâmicos suficientes.

**Dificuldade:** o jogo é mais punitivo no começo (oxigênio, bateria, fome, noite) e mais fácil no fim (traje Mark V, armas de cristal, comida abundante). O pico de dificuldade está no meio, quando o jogador ainda não tem traje adequado e já encontrou mundos hostis. A progressão P4 ajuda, mas o jogador pode pousar em um mundo de calor 5 com Mark 0 e morrer em segundos.

**Recomendação:** aviso claro no mapa antes do pouso ("este mundo exige Mark III; seu traje é Mark I") e uma opção de "pouso de emergência" que não bloqueia, mas informa. O dano progressivo continua; só a informação melhora.

## 1.8 Pilares de design inferidos

O código e os documentos sugerem cinco pilares:

1. **Hard sci-fi humanista:** nada de alienígenas; tudo é consequência da história humana.
2. **Mundos como problemas:** cada planeta tem clima, química, perigo e recursos próprios.
3. **Progresso material:** o jogador constrói a infraestrutura que o mantém vivo.
4. **Exploração com rastro:** ruínas, códices e vilas contam o que aconteceu.
5. **Determinismo e continuidade:** o universo é persistente e as escolhas ficam.

**Onde o jogo trai os próprios pilares:**
- O pilar 2 é enfraquecido quando a solução para todos os mundos é a mesma (traje melhor, comida, bateria).
- O pilar 3 é enfraquecido quando a campanha ignora a infraestrutura.
- O pilar 4 é enfraquecido quando as ruínas são opcionais e repetitivas.
- O pilar 5 é fortalecido pelos saves, mas enfraquecido pela falta de consequências persistentes (bases abandonadas, criaturas extintas, vilas que reagem).

## 1.9 O que o jogo não é (e não precisa ser)

- **Não é multiplayer.** Não há servidor, sincronização ou persistência compartilhada. Tentar adicionar isso agora seria um projeto separado.
- **Não é um simulador orbital.** A SSTO é assistida; os saltos são instantâneos. Isso é uma escolha válida para o público.
- **Não é um RPG narrativo.** A história é ambiental e fragmentada; não há diálogos ramificados com consequências profundas.
- **Não é um jogo de construção livre.** A construção existe, mas não é o foco; não há energia, lógica complexa ou defesa de base.
- **Não é competitivo.** Não há ranking, tempo ou morte permanente.

Saber o que o jogo não é ajuda a priorizar: qualquer melhoria deve reforçar a fantasia de explorador solitário que constrói sua sobrevivência, não transformá-lo em outra coisa.

## 1.10 Veredito do capítulo

O jogo tem uma fantasia forte e um conteúdo enorme, mas a **primeira hora** ainda é governada por uma progressão antiga que não conversa com a nova. O jogador que entra hoje vê um jogo de pedra e ferro; o jogo que existe por baixo é de elementos, impressoras e trajes. A distância entre os dois é o maior problema de design do projeto — e também a maior oportunidade, porque a correção é de texto, ordem e alguns gates, não de engine.

---

# CAPÍTULO 2 — MUNDOS: A WORLDGEN V8

## 2.1 O que a v8 se propôs a fazer

A v8 nasceu de um censo incômodo da v7: 5,5 planetas por sistema, 85% deles concentrados em 14 classes, duas classes (Magma e Fumarolas) que nunca apareciam e apenas 2,3% dos planetas com vida. O universo era grande, mas repetitivo. A v8 estabeleceu metas mensuráveis:

| Métrica | v7 | Meta v8 | Situação |
|---|---|---|---|
| Corpos por sistema (planetas + luas) | 5,5 | 8 ± 2 | Implementado |
| Sub-Netuno + Gigante + Abrasado + Vênus | 53% | ≤ 25% | Implementado |
| Classes que nunca aparecem | 2 | 0 | Implementado |
| Classe pousável mais rara | 1 em 290 sistemas | 1 em 40 | Implementado |
| Sistemas com 2 classes-assinatura | não medido | 100% | Implementado |
| Planetas com vida | 2,3% | 8–12% | Implementado |
| Sistemas com vida | ~12% | 50–70% | Implementado com ressalva |

O resultado é um universo mais variado e mais generoso. As classes-assinatura (Mundo de Magma, Floresta Super-Habitável, Oceano de Pedra-Pomes, Abissal de Manganês, Crepúsculo Eterno, entre outras) agora aparecem com frequência suficiente para o jogador planejar viagens em torno delas.

**O que a v8 não resolveu:** a variedade de *paisagem* aumentou, mas a variedade de *experiência* ainda depende de quão diferente é o loop em cada mundo. Pousar em um deserto de bórax e em uma salina de carbonato pode parecer a mesma coisa depois de dez minutos: minerar, encher a mochila, voltar. A worldgen entrega cenários; o design de gameplay ainda não entrega problemas distintos.

## 2.2 As oito etapas da v8

| Etapa | Entrega | Estado |
|---|---|---|
| 1 | Base, versão 8, marcador A378, snapshot v0–v7 | Feita |
| 2 | Formação, população, biosfera plena | Feita |
| 3 | Luas de gigantes e sub-Netunos | Feita |
| 4 | Ecologia mineral, feições, pontos de interesse, recursos exclusivos | Feita |
| 5 | Relevo por perfil (cânion, mesa, crateras, vulcânico, cordilheira, planície gelada) | Feita |
| 6 | Clima, céu e partículas por família | Feita |
| 7 | Benchmark e correções de chegada/globos | Feita |
| 8 | Pacote, LEIA-ME e teste do ZIP | Feita |

**Regra de ouro:** universos v0–v7 continuam idênticos. Tudo que é novo fica atrás de `formation::v8(seed)`, com o marcador `0xA378`. Essa disciplina é uma das melhores coisas do projeto e deve ser mantida em qualquer fase futura.

## 2.3 As 60 classes

As classes se organizam em sete regimes físicos:

| Regime | Exemplos | Faixa de temperatura | Pressão | O que o jogador espera |
|---|---|---|---|---|
| Temperado | Terrestre, Aquaplaneta, Floresta, Pantanal, Recifes | 0–36 °C | 0,8–1,8 atm | Vida, água, clima ameno |
| Quente | Savana, Deserto Hiperárido, Bacia Ácida, Fumarolas | 25–350 °C | 0,3–4,5 atm | Calor, escassez de água, química agressiva |
| Infernal | Magma, Venusiano, Crosta de Metais Pesados | 400–1300 °C | 0,1–95 atm | Lava, pressão, corrosão |
| Criogênico | Núcleo Criogênico, Ermo de N₂, Titã, Anã de Formaldeído | -230 a -70 °C | 0,01–12 atm | Frio extremo, gelo, metano |
| Sem ar | Lua Anortosítica, Asteroides, Planetoide de Poeira | -180 a 120 °C | ~0 atm | Vácuo, radiação, minério |
| Exótico | Quartzo, Silício Púrpura, Fluorita, Bismuto, Fulereno | 0–60 °C | 0,3–1,8 atm | Paisagem alienígena, recursos únicos |
| Gasoso | Gigante Gasoso, Sub-Netuno | -230 a 1800 °C | 100–1000 atm | Apenas órbita; sem pouso |

**Cada classe tem 3 ou 4 biomas próprios.** As classes de vida plena têm 4; as demais, 3. Isso significa que 60 classes × ~3,5 biomas = 210 combinações, e o catálogo tem 233 biomas. A conta fecha: alguns biomas são compartilhados e alguns são legados.

**O que está bom:** a identidade visual de cada classe é forte. O jogador reconhece um Mundo de Magma no horizonte, um campo de cristais de quartzo, uma planície de gelo com fraturas. O trabalho de cor, relevo e feição mineral vale a pena.

**O que falta:** uma "ficha de ameaça" no mapa. Hoje o jogador vê o nome da classe e talvez um ícone de vida, mas não vê os perigos, a temperatura, a pressão ou o traje recomendado antes de descer. A informação existe (`planet_hazards`), mas não chega à interface de navegação.

## 2.4 Biomas: 233 superfícies

Os 233 biomas se dividem em 10 classes estruturais:

| Classe de bioma | Biomas | Exemplos |
|---|---|---|
| HyperAridWorld | 34 | Dunas, yardangs, salinas, desertos de vidro |
| ExoticBiosphere | 31 | Florestas de cristal, jardins de quartzo, selvas bioluminescentes |
| TidalLockedWorld | 24 | Terminador, lado noturno, estepes de crepúsculo |
| MetallicWorld | 23 | Planícies de ferro, mesas de cobre, escarpas de hematita |
| CryoVolatileWorld | 22 | Tundras de amônia, gêiseres criogênicos, fiordes de cobalto |
| RadiationWorld | 22 | Crateras de vidro, campos de tório, ermos irradiados |
| HydrocarbonWorld | 21 | Lagos de metano, dunas de tolinas, pântanos de acetileno |
| OceanIceWorld | 20 | Mares subglaciais, recifes, plataformas de gelo |
| VolcanicWorld | 20 | Basalto, obsidiana, cinzas, lagos de lava |
| DenseAtmosphereWorld | 16 | Vênus, pântanos de cloro, atmosferas supercríticas |

**O que está bom:** cada bioma tem cor, textura, item e posição climática próprios. O catálogo é grande o suficiente para o jogador passar horas sem ver a mesma paisagem.

**O que falta:**
- **Transições:** as bordas entre biomas são ruído, não ecótonos. Não há gradiente de espécies, solo ou clima.
- **Identidade funcional:** a maioria dos biomas é decoração. O jogador minera o bloco, usa como construção e segue. Poucos têm um recurso ou uma regra própria.
- **Vida:** só 14 classes têm biosfera plena; 6 têm biosfera rala; 3 têm vida extinta; o resto é mineral. Isso é coerente com o tom, mas faz a maior parte dos planetas parecer "morta" depois de alguns minutos.

**Recomendação:** dê a cada família de bioma pelo menos uma **regra de jogo** própria. Exemplos:
- HyperArid: tempestades de poeira reduzem a visão e o scanner.
- CryoVolatile: o gelo pode ser colhido como água, mas derrete e volta a congelar.
- Hydrocarbon: lagos inflamáveis; fogo se espalha.
- Radiation: dose sobe perto de veios; precisa de abrigo.
- OceanIce: o gelo racha e abre caminho para cavernas subglaciais.
- Volcanic: lava flui e solidifica; pontes de basalto.

Sem isso, 233 biomas são 233 cenários, não 233 problemas.

## 2.5 Relevo por perfil

A v8 liga o relevo à classe do planeta:

| Perfil | Classes | O que gera |
|---|---|---|
| Cânion | 11, 28, 34, 36 | Planalto cortado por cânions de 50–72 m, com degraus |
| Mesa | 32, 35, 45 | Mesas de paredes verticais de 34–56 m, com segundo andar |
| Crateras sobrepostas | 13, 14, 15, 16, 20, 31 | Duas escalas de crateras, 22–70 m e 6–20 m |
| Vulcânico | 9, 10, 40, 43, 60 | Cones de 110–260 m com caldeira |
| Cordilheira | 47, 50 | Cristas dobradas de até 285 m |
| Planície gelada | 5, 7, 38, 59 | Relevo achatado, sulcos de fratura e domos |

**O que está bom:** o relevo é visível de longe e muda a navegação. Um cânion não é uma textura; é uma parede que você precisa contornar. O planner de chunks foi ajustado para não deixar a superfície fora da área carregada.

**O que falta:**
- **Escala:** o relevo ainda é limitado. Não há montanhas de 2 km nem fossas abissais. O limite atual é suficiente para a beta, mas não para a fantasia de "mundo".
- **Erosão:** encostas e margens são abruptas. Não há sedimentação, deltas ou praias largas.
- **Tectônica:** as províncias geológicas são manchas, não placas com bordas, falhas e cadeias alinhadas.
- **Transição de LOD:** o relevo distante pode "saltar" ao se aproximar. O micro-relevo não aparece longe.

## 2.6 Clima, céu e estações

A v8 tem clima por família:

| Clima | Onde | Efeito |
|---|---|---|
| AshFall | Vulcânicos | Cinzas, visão reduzida, cinza no ar |
| MethaneRain | Titã | Gotas lentas e alaranjadas |
| VolatileSnow | Gelados | Neve sem vento, -8 K |
| ElectricStorm | Tempestade Permanente | 85% do tempo, trovões frequentes |
| IonStorm | Radioativos | +0,2 mSv/s de dose |
| AcidRain | Úmidos hostis | Corrosão |
| CryoBlizzard | Frios | -20 K, vento, bateria |
| DustStorm | Áridos | Poeira, visão |
| Rain / Fog | Temperados vivos | Água, neblina |

**O que está bom:** cada clima tem partículas, neblina, nuvens, som e aviso da Vesper. O céu de cada classe é fixo, não sorteado, o que dá identidade.

**O que falta:**
- **Estações do ano:** não existem. A inclinação axial e a latitude não afetam o clima.
- **Transições suaves:** o tempo muda de forma discreta, às vezes brusca.
- **Relâmpagos visuais:** há som, mas não clarão.
- **Sombra do terreno no clima:** a temperatura não considera sombra de montanha ou caverna.
- **Céu orbital de vácuo:** o espaço ainda não tem tratamento próprio.

## 2.7 Ecologia mineral e pontos de interesse

A v8 adicionou 15 tipos de feição mineral em 4 famílias:

| Família | Feições |
|---|---|
| Vulcânica | Chaminé de fumarola, colunas basálticas, lago de lava, cone de escória, bomba vulcânica |
| Gelada | Gêiser, penitentes, agulha de gelo, lago congelado/metano/amônia/ácido |
| Desértica | Duna, yardang, mesa, rocha-cogumelo |
| Cristalina | Aglomerado de cristais, agulha de cristal |
| Metálica | Veio exposto de minério |
| Radiação/sem ar | Cratera de impacto com vidro radioativo |
| Hidrocarboneto | Poço de piche |
| Abissal | Campo de nódulos de manganês |

**Pontos de interesse:** meteoritos com minério de outro mundo, destroços do Comboio Alvorada e sondas antigas com farol e baú. Aparecem numa grade esparsa de 320 m.

**Recursos exclusivos:** quartzo prismático (17), silício púrpura (18), fluorita luminosa (25), bismuto iridescente (20), vidro de impacto radioativo (16) e nódulo de manganês (24). Eles brilham, têm textura própria e entram nas famílias de crafting — **mas ainda não têm receitas exclusivas**. Esse é o maior fio solto da v8.

**Recomendação:** cada recurso exclusivo deveria ser a chave de uma receita de prestígio:
- Quartzo prismático → vidro óptico de qualidade superior / lente de precisão.
- Silício púrpura → circuito de alta precisão / célula fotovoltaica.
- Fluorita → filamento térmico / laser de mineração.
- Bismuto → ímã de alto gradiente / trocador de calor.
- Vidro radioativo → blindagem ativa / detector de dose.
- Nódulo de manganês → bateria de estado sólido / catalisador.

Isso transforma "mais um bloco bonito" em "um motivo para pousar naquele mundo".

## 2.8 Cavernas e hidrologia

**Cavernas:** 5 biomas (Karst, Gruta Bioluminescente, Geodo de Cristal, Câmara de Magma, Cripto-caverna), redes de várias arquiteturas, bocas em encostas, espeleotemas e ruínas enterradas. A v7 já tinha isso; a v8 não mudou o núcleo.

**O que falta (pendência antiga):**
- Grandes salões estilo "cheese cave".
- Túneis longos e conectados estilo "spaghetti".
- Aquíferos e lagos subterrâneos com nível próprio.
- Rios subterrâneos ligados à hidrologia da superfície.
- Túneis finos "noodle".
- Cavernas no LOD distante (bocas em penhascos ficam invisíveis).
- Iluminação real nas profundezas.

**Hidrologia:** córregos limitados a 24 trechos ou 900 m numa grade de 32 m; lagoas de cabeceira; sem rios continentais, sem caminho garantido até o mar, sem vazão acumulada, sem cachoeiras, sem deltas. A água não congela nem evapora.

**Recomendação:** tratar cavernas e rios como um sistema único. Um rio que nasce numa caverna, atravessa um aquífero e sai numa cachoeira na encosta vale mais do que dez biomas novos.

## 2.9 Estruturas, ruínas e maravilhas

**Ruínas (7 tipos):** Abrigo, Laboratório, Destroço, Bunker, Cidade em Ruínas, Cofre de Comando, Torre de Relé.

**Maravilhas (10 tipos):** Árvore Colossal, Catedral Ortodoxa, Catedral Católica, Catedral Protestante, Templo de Baal, Vila Kobold, Vila Goblin, Vila Gnomo, Vila Fada, Vila Teriantropo.

**O que está bom:** a variedade é grande e o tom é coerente. As catedrais, os zigurates e as vilas dão ao universo uma história reconhecível. As caixas-pretas e os códices dão razão para explorar.

**O que falta:**
- **Sistema de peças encaixáveis:** cada estrutura é construída por código próprio, o que limita a variedade e dificulta adicionar novas.
- **Reserva de espaço:** as estruturas não reservam terreno; a SSTO desvia para clareiras, mas pode pousar em cima de uma ruína.
- **Interior:** muitas estruturas são fachadas; poucas têm salas internas memoráveis.
- **Consequência:** destruir uma vila ou uma catedral não muda nada no mundo. Não há reputação, medo ou comércio persistente.
- **Repetição:** as mesmas plantas aparecem em planetas diferentes, com pouca variação.

**Recomendação:** antes de adicionar mais tipos, aprofunde três: uma ruína com puzzle de energia, uma catedral com cripta e chefe, uma vila com comércio e missão. Profundidade vence quantidade.

## 2.10 Perigos planetários (P4)

Cada planeta tem cinco níveis de perigo, de 0 a 5:

| Perigo | Fonte | Como o jogador vê |
|---|---|---|
| Calor | Temperatura da superfície | Termômetro, dano, bateria |
| Frio | Temperatura da superfície | Termômetro, dano, bateria |
| Pressão | Atmosfera (vácuo = 2; densa até 5) | Dano, bateria |
| Radiação | Classe, vácuo, tempestades iônicas | Dose acumulada, dano |
| Corrosão | Classe, chuva ácida, carne | Dano, bateria |

**O que está bom:** o sistema é simples de entender (Mark N protege até N), progressivo (nunca bloqueia o pouso) e verificável (a Vesper avisa). A decisão de não bloquear o pouso foi acertada.

**O que falta:**
- **HUD de perigo:** o jogador não vê os cinco níveis nem a proteção atual em um lugar só.
- **Aviso antes do pouso:** o mapa não mostra "Mark recomendado".
- **Feedback de dano:** o dano progressivo é lento; o jogador pode não perceber que está perdendo vida.
- **Traje como item:** trocar de Mark exige abrir o inventário; não há comparação lado a lado.
- **Acessórios:** o efeito de capacete, refrigeração e escudo não aparece na interface de forma clara.

## 2.11 O que eu faria primeiro nos mundos

1. **Ficha de ameaça no mapa** (P1, M): classe, temperatura, pressão, cinco perigos, Mark recomendado, recursos exclusivos.
2. **Receitas para os seis recursos exclusivos** (P1, M): cada um vira um componente de prestígio.
3. **Uma regra de jogo por família de bioma** (P2, L): poeira, gelo, metano, radiação, lava.
4. **Rios continentais e cavernas grandes** (P2, XL): a pendência mais antiga e a que mais muda a sensação de mundo.
5. **Reserva de terreno para estruturas** (P2, M): evita pousos em cima de ruínas e melhora a leitura do horizonte.
6. **Transições de bioma** (P3, L): ecótonos com gradiente de solo e vegetação.
7. **Estações do ano e clima suave** (P3, L): se o jogo quiser sessões longas no mesmo planeta.

## 2.12 Veredito do capítulo

A worldgen é o maior ativo técnico e artístico do jogo. A v8 cumpriu as metas que se propôs e criou um universo visualmente variado, determinístico e compatível com saves antigos. O que falta não é mais variedade de cenário: é **variedade de consequência**. Os mundos precisam cobrar do jogador de formas diferentes, e os recursos exclusivos precisam ser a chave dessa cobrança. Hoje, 233 biomas são um museu; o próximo passo é transformá-los em 233 problemas.

---

# CAPÍTULO 3 — PROGRESSÃO E ECONOMIA

## 3.1 As quatro fases entregues

| Fase | Entrega | Estado | Onde vive |
|---|---|---|---|
| P1 | 41 elementos como itens, extração por mineração, scanner geofísico | Feita | `fabrication.rs`, `window/mining.rs` |
| P2 | Impressora Fab-Core Mk I–IV, 21 componentes, cabeçotes | Feita | `fabrication.rs`, `game.rs` |
| P3 | 11 estações, 16 materiais, receitas substituídas | Feita | `fabrication.rs`, `crafting.rs` |
| P4 | 6 trajes Mark, 5 perigos, dano progressivo | Feita | `equipment.rs`, `environment.rs` |
| P5 | Ferramentas Mark I–VI e drone auxiliar | Pendente | — |
| P6 | Nave que cresce, módulos visíveis, bancadas a bordo | Pendente | — |

A ambição é grande e a execução técnica é sólida. O problema é de **ritmo e clareza**, não de código.

## 3.2 P1 — Elementos

**Como funciona:**
- Minerar um bloco natural solta de 2 a 3 unidades de elementos, além do bloco.
- O sorteio usa a composição real da rocha (`geochemistry::assay`), que depende do planeta, da profundidade e da posição.
- O peso de cada elemento é `fração^0,55`, para traços raros aparecerem de vez em quando.
- Minérios somam o próprio metal: cobre, estanho, ouro, carvão e ferro.
- Recursos exclusivos da v8 também entram: quartzo → Si, fluorita → Ca/F, bismuto → Bi, vidro radioativo → U/Th, nódulos → Mn/Ni/Co/Cu.
- Blocos colocados pelo jogador não rendem elementos (anti-farm).
- O scanner geofísico mostra a composição da rocha sob os pés.

**O que está bom:** a ideia é excelente e cientificamente coerente. O jogador aprende que granito, basalto e gelo têm química diferente. O anti-farm é necessário e está bem resolvido.

**O que está fraco:**
- **Feedback:** o jogador vê "Ferro (Fe) ×2" no chão, mas não vê a composição da rocha sem o scanner. A ligação entre "minerei basalto" e "ganhei magnésio" não é óbvia.
- **Acúmulo:** 41 elementos, cada um um item, com pilha de 64. O inventário de 36 slots não foi feito para isso.
- **Uso:** 29 elementos têm receita exata; 12 não têm (He, Na, P, Cl, K, Ca, Mn, Zn, Ag, Bi, Th, U). Alguns ainda servem como família genérica, mas o jogador não sabe quais.
- **Raridade:** não há uma forma de mirar um elemento. Se o jogador precisa de ródio para o Mark V, ele minera e torce.
- **Gases:** O e N não são coletáveis; H e He vêm de gelo e regolito irradiado. Isso é uma escolha, mas o jogador que espera "coletar oxigênio" estranha.

**Recomendação:** criar um **Caderno de Elementos** (ou uma aba no scanner) que mostre, para cada elemento:
- onde é comum (tipos de rocha/planeta);
- para que serve (receitas);
- quanto o jogador tem;
- se é raro, incomum ou comum.

Isso resolve a sensação de "lixo" sem mudar a química.

## 3.3 P2 — A impressora Fab-Core

**Como funciona:**
- A impressora só funciona a bordo da nave-mãe.
- O nível de crafting a bordo é `10 + Mk − 1`.
- 18 componentes + 3 cabeçotes.
- Cabeçotes Mk II, III e IV são impressos no nível anterior e se instalam sozinhos ao serem impressos.
- O nível fica salvo em `Progress.fab_core`; saves antigos começam em Mk I.

**Componentes por nível:**

| Mk | Componentes |
|---|---|
| I | Filamento polimérico, carcaça de ferramenta, bobina de cobre, bateria simples, estrutura de bancada |
| II | Carcaça de alumínio, placa de circuito, bateria de íon-lítio, válvulas seladas, módulo de bancada |
| III | Chassi de liga, motor elétrico, sensor espectrográfico, filamento térmico |
| IV | Bobina supercondutora, câmara de reação, núcleo de energia, módulo pressurizado |

**O que está bom:** a progressão Mk I → IV é clara e cada nível tem uma função. Os cabeçotes são uma boa ideia: o jogador sente que a impressora "cresce" com ele.

**O que está fraco:**
- **A nave é o único lugar onde a impressora funciona.** O jogador precisa voltar à nave para cada componente, mesmo que esteja com uma base montada no planeta.
- **Não há fila de impressão.** Cada componente é um clique; cadeias longas (Mark V) exigem dezenas de cliques.
- **Não há custo de tempo.** A impressão é instantânea, o que tira o peso da infraestrutura.
- **Não há visual da impressora.** O jogador abre um menu; não vê a máquina trabalhando.
- **Cabeçote desperdiçado:** se o jogador imprime um cabeçote de nível igual ou inferior, ele é consumido sem efeito.

**Recomendação:** transformar a impressora em uma estação física com fila, tempo e visual. Mesmo que o tempo seja curto (5–30 s), ele dá peso e permite que o jogador faça outra coisa enquanto espera.

## 3.4 P3 — Bancadas e materiais

**As 11 estações:**

| Código | Estação | Bloco | Feita em | Receitas |
|---|---|---|---|---|
| 1 | Mochila | — | — | 84 |
| 2 | Bancada de Montagem | 139 | Mochila | 15 |
| 3 | Forja de Ligas | 800 | Montagem | 11 |
| 20 | Bancada Química | 809 | Montagem | 3 |
| 21 | Estação de Trajes e Exoesqueleto | 810 | Montagem | 12 |
| 22 | Bancada de Eletrônica e Robótica | 811 | Forja | 2 |
| 23 | Refinaria Química | 812 | Eletrônica | 3 |
| 24 | Fabricador de Superligas e Compósitos | 813 | Forja | 10 |
| 25 | Laboratório de Energia e Isótopos | 814 | Superligas | 3 |
| 26 | Engenharia de Salvamento e Salto | 815 | Superligas | 2 |
| 27 | Fabricador Mestre de Fronteira | 816 | Salvamento | 3 |
| 10–13 | Impressora Fab-Core Mk I–IV | — | Nave | 21 |

**Regras de acesso:**
- A mochila sempre funciona.
- A Forja de Ligas também cobre a Montagem.
- O Fabricador Mestre cobre todas as bancadas.
- A impressora cobre só o seu nível e abaixo.
- A nave-mãe não libera mais receitas de bancada.

**Os 16 materiais:**

| Material | Onde | Ingredientes principais |
|---|---|---|
| Liga Al-Mg | Química | Al + Mg |
| Resina epóxi | Química | C + H + filamento |
| Ácido sulfúrico | Química | S + água |
| Aço inoxidável | Forja | Fe + Cr + Ni |
| Liga de titânio | Forja | Ti + Al + V |
| Cerâmica refratária | Forja | Zr + Si + Al |
| Superliga Ni-Cr-Ti | Superligas | Ni + Cr + Ti + Co |
| Compósito de carbono | Superligas | C + epóxi |
| Ímã de neodímio | Superligas | Nd + Fe + B |
| Vidro óptico | Superligas | Si + B + vidro |
| Supercondutor | Isótopos | Nb + Ti |
| Blindagem antirradiação | Isótopos | Pb + B |
| Combustível de alta energia | Isótopos | radioativo + H |
| Circuito de precisão | Salvamento | placa + Au + Pd |
| Superliga de platinoides | Mestre | Pt + Ir + Os + Rh |
| Compósito exótico | Mestre | superliga + carbono + ímã |

**O que está bom:** a árvore é coerente e cada bancada tem uma personalidade. A ideia de especialização (em vez de "nível maior libera tudo") é mais interessante e mais difícil de equilibrar, mas vale a pena.

**O que está fraco:**
- **A cadeia é longa e opaca.** O jogador não vê "para chegar ao Mark V, faltam 7 componentes e 3 bancadas". Ele vê uma lista de receitas.
- **As bancadas novas exigem componentes de níveis altos.** A Refinaria exige módulo pressurizado (Mk IV); o Laboratório exige núcleo de energia (Mk IV); o Mestre exige Ir e Os. Isso está correto, mas não é comunicado.
- **A Estação de Trajes tem 12 receitas, mas só 6 são trajes.** As outras 6 são peças antigas (302–308), algumas delas pouco úteis.
- **A Forja de Ligas tem 11 receitas, mas a maioria é de materiais.** Ferramentas de aço são só 4.
- **O Mestre tem só 3 receitas.** O ápice da progressão é uma bancada que faz três coisas: PGM, compósito exótico e Mark V. Isso é anticlimático.

**Recomendação:** dar ao Mestre um papel mais amplo: ele deveria ser a única bancada capaz de fazer **componentes de precisão** e **módulos de nave**, não só três receitas. Ou então transformá-lo em uma bancada de "projetos" que desbloqueia a P5/P6.

## 3.5 O grafo de receitas em números

| Estação | Receitas | Observação |
|---|---|---|
| Mochila | 84 | 46+ são cozinha e construção; ainda é muita coisa para um menu inicial |
| Montagem | 15 | Ferramentas de bronze, bancadas químicas/trajes, forja, Mark 0 |
| Trajes | 12 | 6 Mark + 6 peças antigas |
| Forja | 11 | Aço, titânio, refratária, ferramentas, lança, escudo |
| Superligas | 10 | Materiais e ferramentas de cristal |
| Impressora Mk I | 6 | Componentes básicos |
| Impressora Mk II | 6 | Alumínio, circuitos, baterias, válvulas |
| Impressora Mk III | 5 | Chassi, motor, sensor, filamento, cabeçote |
| Impressora Mk IV | 4 | Supercondutor, câmara, núcleo, módulo |
| Química | 3 | Al-Mg, epóxi, ácido |
| Isótopos | 3 | Supercondutor, blindagem, combustível |
| Mestre | 3 | PGM, exótico, Mark V |
| Eletrônica | 2 | Bancada de refinaria, disparador |
| Salvamento | 2 | Bancada de isótopos, circuito de precisão |

**Resultados distintos:** 165 (uma receita, o kit médico, tem duas variantes).  
**Itens sem receita:** 435, dos quais 385 também não são ingrediente exato. A maioria são blocos de mundo, comida colhida e sementes.  
**Itens mais usados como ingrediente exato:** lingote de bronze (25), tábuas (20), ferro (19), válvulas seladas (17), cristal lapidável (16), filamento (14), alumínio (14), aço inoxidável (14), liga de titânio (14), placa de circuito (13).

**Leitura:** a economia tem dois centros de gravidade:
1. **Bronze/tábuas/ferro** — a base clássica, usada em quase tudo.
2. **Válvulas, filamento, placas, ligas** — a base industrial, usada nas bancadas e trajes.

O jogador passa a vida alternando entre os dois. Isso é bom para a fantasia de "construir a infraestrutura", mas ruim para o inventário: ele precisa manter estoques dos dois mundos.

## 3.6 Elementos sem uso exato

Dos 41 elementos, 29 aparecem em receitas exatas. Os 12 restantes:

| Elemento | ID | Situação |
|---|---|---|
| Hélio (He) | 311 | Nenhuma receita exata; família Ice |
| Sódio (Na) | 316 | Nenhuma receita exata; família Sediment |
| Fósforo (P) | 320 | Nenhuma receita exata; família Sediment |
| Cloro (Cl) | 322 | Nenhuma receita exata; família Sediment |
| Potássio (K) | 323 | Nenhuma receita exata; família Sediment |
| Cálcio (Ca) | 324 | Nenhuma receita exata; família Sediment |
| Manganês (Mn) | 328 | Nenhuma receita exata; família Metal |
| Zinco (Zn) | 333 | Nenhuma receita exata; família Metal |
| Prata (Ag) | 338 | Nenhuma receita exata; família Metal |
| Bismuto (Bi) | 347 | Nenhuma receita exata; família Metal |
| Tório (Th) | 348 | Nenhuma receita exata; família Radioactive |
| Urânio (U) | 349 | Nenhuma receita exata; família Radioactive |

**Nuance:** alguns desses elementos podem satisfazer ingredientes de família (por exemplo, U e Th contam como "radioativo" no núcleo de energia). Mas o jogador não tem como saber disso, e a maioria não tem uso dedicado.

**Recomendação:** dar a cada um uma receita ou um efeito:
- **He:** gás de pressurização / solda fria / isolamento criogênico.
- **Na:** sal / eletrólito / vidro.
- **P:** fertilizante / fósforo / biolâmpada.
- **Cl:** ácido clorídrico / PVC / purificação de água.
- **K:** fertilizante / pólvora / células.
- **Ca:** cimento / ossos / cerâmica.
- **Mn:** aço-manganês / baterias.
- **Zn:** galvanização / latão.
- **Ag:** contatos elétricos / espelhos / antimicrobiano.
- **Bi:** termopares / ligas de baixo ponto de fusão.
- **Th/U:** combustível nuclear / blindagem / RTG.

Isso não exige novas mecânicas; só novas receitas nos bancos existentes.

## 3.7 Custos e gargalos

**Mark V:**
- 2× Superliga de platinoides (cada: 1 Pt + 1 Ir + 1 Os + 1 Rh)
- 2× Compósito exótico (cada: 1 superliga + 1 compósito de carbono + 1 ímã)
- 1× Núcleo de energia (2 baterias de lítio + 1 radioativo)

**Fabricador Mestre:**
- 2× Núcleo de energia
- 2× Câmara de reação
- 2× Supercondutor
- 2× Circuito de precisão
- 2× Ir
- 2× Os

**Gargalos identificados:**
- **Pt, Ir, Os, Rh:** não têm caminho garantido. Só aparecem como traços na química. O jogador pode minerar durante horas sem ver um.
- **Pd, Au:** o circuito de precisão exige ambos; o ouro é comum, o paládio não.
- **Nb:** o supercondutor exige nióbio; é um elemento de traço.
- **Nd:** o ímã exige neodímio; também é traço.
- **W, Mo:** a câmara de reação exige tungstênio e molibdênio; são traços.
- **Cr, Ni:** o aço inoxidável e a superliga exigem ambos; são mais comuns, mas ainda dependem de rocha máfica.
- **Ti, V, Zr:** a liga de titânio e a refratária exigem traços.

**O que isso significa:** o fim da progressão é uma loteria geológica. O jogador que teve azar no planeta inicial pode precisar visitar cinco mundos para achar platina. Isso não é necessariamente ruim — é uma razão para explorar —, mas precisa ser **planejável**.

**Recomendação:** criar um **mapa de traços** no scanner orbital:
- Cada planeta mostra os elementos prováveis (não garantidos).
- O scanner geofísico mostra a concentração local.
- Meteoritos e nódulos têm composições garantidas.
- O jogador pode plantar uma sonda para amostrar uma região.

## 3.8 Inventário: a conta que não fecha

- 36 slots, pilha de 64.
- 41 elementos + 21 componentes + 16 materiais = 78 tipos.
- Se o jogador mantiver uma pilha de cada, precisa de 78 slots.
- Além disso: ferramentas (9+), traje (6), comida (várias), blocos de construção (várias), sementes (42), códices (8), relíquias (4).

**Conclusão:** o inventário não comporta a economia que o jogo criou. O jogador é forçado a escolher entre carregar material ou equipamento, e a volta à nave se torna uma necessidade constante.

**Soluções possíveis:**
1. **Baú de amostras na nave** (P1): um contêiner dedicado a elementos, com 41 slots virtuais e pilha de 999.
2. **Pilhas maiores para elementos** (P1): 256 ou 999 por pilha, como minérios em outros jogos.
3. **Mochila de expedição** (P2): um item equipável que adiciona 12 slots só para recursos.
4. **Coletores no campo** (P2): o jogador deixa um baú no planeta e volta depois.
5. **Filtro por família** (P1): a interface mostra "metais", "sedimentos", "radioativos", não 41 nomes.

A opção 1 é a mais simples e a que mais resolve.

## 3.9 P5 e P6: o que vem depois

**P5 — Ferramentas Mark I–VI e drone auxiliar:**
- Ferramentas com nível, velocidade, durabilidade e efeito por Mark.
- Drone que coleta, ilumina ou transporta.
- Hoje as ferramentas são 500–523, com nomes genéricos (pedra, bronze, aço, cristal). A P5 deve dar nomes, visuais e efeitos por Mark.
- **Risco:** se as ferramentas Mark forem só "mais dano", a P5 é uma atualização de números. O drone é a parte interessante: ele muda o loop.

**P6 — A nave cresce:**
- Módulos visíveis, bancadas a bordo, talvez novos compartimentos.
- Hoje a nave-mãe é um casco com corredor e impressora. A P6 deve transformá-la em base.
- **Risco:** a nave é o lugar mais visitado do jogo; qualquer mudança precisa preservar saves e a sensação de escala.

**Recomendação de ordem:** P5 antes de P6. O drone e as ferramentas mudam o loop de coleta, que é o gargalo atual. A nave cresce depois, quando houver o que colocar nela.

## 3.10 Veredito do capítulo

A progressão P1–P4 é a parte mais original do jogo e a que mais sofre com a falta de costura. A árvore é coerente, os materiais são plausíveis e os trajes Mark são uma boa solução para perigos. Mas o jogador não é convidado a entrar nela: a Vesper ensina a progressão antiga, a campanha ignora a nova, o inventário não comporta os materiais e os elementos raros não têm caminho garantido.

**As três correções de maior impacto:**
1. **Reescrever a orientação e os objetivos** para a progressão real.
2. **Dar um lar para os elementos** (baú de amostras/pilhas maiores).
3. **Ligar a campanha à progressão** (Núcleo Estelar no Mestre, caixas-pretas finais exigindo Mark III+).

Sem essas três, a P1–P4 continua sendo um jogo dentro do jogo.

---

# CAPÍTULO 4 — SOBREVIVÊNCIA, TRAJE E COMBATE

## 4.1 O corpo do astronauta em números

O astronauta tem quatro recursos principais e cinco perigos ambientais. Todos os valores abaixo vêm do código; são ajustes de gameplay, não fisiologia calibrada.

| Recurso | Faixa | O que consome | O que restaura | Morte / penalidade |
|---|---|---|---|---|
| **Vida** | 0–100 | Fome zero, oxigênio zero, bateria zero no frio/calor, dose > 300 mSv, perigos sem proteção, líquidos, quedas, fauna | Comida (pratos), kit médico (+35), fontes termais, descanso, cura natural | Vida 0 → respawn |
| **Fome** | 0–100 | 0,025/s parado; 0,05/s andando; 0,10/s correndo (antes de perks) | Comida (12–50 por item), ânfora | Fome 0 → −0,15 vida/s |
| **Oxigênio** | 0–100 | 0,012/s × (1 + massa) × multiplicador do capacete | Cilindro (+25), eletrólise (+25 por 8 de bateria) | Oxigênio 0 → 4 de dano/s |
| **Bateria** | 0–100 | 0,003/s base + aquecimento × 0,02/s + lacunas térmicas × 0,02/s | Célula RTG (+50), fusão (+0,08/s), nave (+2/s) | Bateria 0 com frio/calor → dano igual ao aquecimento |
| **Dose** | 0+ mSv | Radiação de fundo, tempestade iônica, lacuna de radiação | Abrigo (−5 mSv/s) | > 300 mSv → até 2 de dano/s |
| **Estamina** | 0–100 | Corrida, nado rápido, esquiva (−10) | Descanso, comida, fontes termais | Sem estamina: sem corrida/nado/esquiva |

### A conta da fome

O comentário do módulo é explícito: **~67 minutos parado, ~33 minutos andando e ~17 minutos correndo** para esvaziar uma barra cheia, antes de perks e cura. A cura natural só acontece com fome ≥ 80 e consome fome na mesma proporção (0,18 de vida/s). Isso cria uma decisão interessante: comer para curar reduz o tempo até a próxima refeição.

**Problema:** a fome é o único recurso com ritmo bem calibrado. Oxigênio e bateria duram horas em mundos amenos e minutos em mundos hostis, o que faz a dificuldade saltar de "irrelevante" para "urgente" sem estados intermediários.

### A conta do oxigênio

```
consumo = 0,012/s × (1 + massa_normalizada) × multiplicador_do_capacete
```

- Sem capacete: 0,012/s → **~139 minutos** para esvaziar 100.
- Com capacete (300): 0,0072/s → **~231 minutos**.
- A massa normalizada soma no máximo 1,0, ou seja, dobra o consumo no pior caso.
- Um cilindro de O₂ devolve 25; uma água com célula de eletrólise devolve 25 e custa 8 de bateria.

**Diagnóstico:** o oxigênio quase nunca é uma ameaça no começo e vira urgente apenas em mundos sem ar, onde a pressão já é um perigo. O jogador raramente morre por oxigênio; ele morre por radiação, calor ou queda. O recurso existe mais como flavor do que como sistema.

**Recomendação:** aumentar o consumo base para 0,03/s (~55 min) e tornar o capacete e a eletrólise realmente necessários. Ou manter o consumo e adicionar eventos que forcem o gasto (correr, lutar, tempestades). Hoje o número é generoso demais para gerar tensão.

### A conta da bateria

```
gasto = 0,003/s + aquecimento × 0,02/s
aquecimento = max(0, (273 − T)/60) × fator_frio
            + clamp((T − 330)/60, 0, 6) × fator_calor
```

- Em 290 K: 0,003/s → **~9,3 horas**.
- Em 200 K com traje térmico (fator 0,5): aquecimento 0,61 → 0,015/s → **~1,8 hora**.
- Em 900 K com módulo criotérmico (fator 0,25): aquecimento 2,375 → 0,0505/s → **~33 minutos**.
- Lacunas de calor/frio/pressão somam até 15 níveis × 0,02 = 0,3/s → **~5,5 minutos** no pior caso.

**Diagnóstico:** a bateria é o recurso mais bem calibrado dos três. Ela pune mundos extremos, recompensa o gerador de fusão e cria uma razão para voltar à nave. O problema é a falta de feedback: o jogador vê a barra cair, mas não vê "você está gastando 12× mais por causa do frio".

### A conta da radiação

```
dose += dt × fator_radiação × (radiação_local + íon + (0,1 + 0,9 × luz)/3600)
```

- Radiação de fundo em um mundo vivo: ~0,00028 mSv/s → **~1 mSv/hora**.
- Tempestade iônica: +0,2 mSv/s → **~720 mSv/hora** sem escudo; com escudo (0,2) → ~144 mSv/hora.
- Lacuna de radiação nível 5: +0,3 mSv/s → **~1.080 mSv/hora**.
- Dano: `clamp((dose − 300)/300, 0, 2)` → começa em 300 mSv e chega a 2 de dano/s em 900 mSv.
- Abrigo: −5 mSv/s → limpa 300 mSv em 60 s.

**Diagnóstico:** a radiação é o perigo mais interessante e o mais mal comunicado. O jogador não vê a dose subindo em tempo real com clareza, não sabe qual é o limiar e não tem uma forma óbvia de limpá-la no campo (só voltando à nave ou a um abrigo). Em um mundo radioativo, a escolha real é "ficar 25 minutos ou ir embora", o que é binário demais.

**Recomendação:** mostrar a dose como um segundo relógio, com marcos em 100/300/600 mSv, e permitir que a Estação de Trajes fabrique **bloqueadores de dose** (consumíveis) que reduzam a dose em 50%. Isso transforma radiação em planejamento, não em cronômetro.

## 4.2 Os cinco perigos e o traje Mark

A P4 definiu cinco perigos: **calor, frio, pressão, radiação e corrosão**. Cada planeta recebe níveis de 0 a 5, derivados da temperatura, pressão, classe e química. Um traje Mark N protege até o nível N em todos os perigos.

### Como o nível é calculado

| Perigo | Regra |
|---|---|
| **Calor** | < 330 K = 0; 330–370 = 1; 370–430 = 2; 430–600 = 3; 600–900 = 4; ≥ 900 = 5 |
| **Frio** | ≥ 255 K = 0; 220–255 = 1; 180–220 = 2; 130–180 = 3; 80–130 = 4; < 80 = 5 |
| **Pressão** | < 0,01 atm = 2 (vácuo); < 0,3 = 1; 0,3–3 = 0; 3–10 = 1; 10–30 = 2; 30–60 = 3; 60–90 = 4; ≥ 90 = 5 |
| **Radiação** | Classes 16 e 31 = 4; 13, 14, 15, 20, 43 = 2; 9, 10, 40, 57 = 1; sem ar = no mínimo 2 |
| **Corrosão** | Classes 11, 12, 23 = 4; 10 = 3; 6, 19, 21, 26, 37, 38 = 2; 24 = 1; mundo de carne = +1 |

**Observação importante:** vácuo não é "pressão zero", é **pressão 2**. A decisão é boa: um traje Mark 0 não sobrevive ao espaço, mas um Mark II sim. Isso dá sentido ao Mark II sem criar uma parede no início.

### Os seis trajes

| Mark | Item | Onde é feito | Proteção | Papel |
|---|---|---|---|---|
| 0 | Macacão de Sobrevivência Leve (EVA-0) | Bancada de Montagem | 0 em tudo | Primeiro traje; sobrevive em mundos amenos |
| I | Traje de Explorador Climático | Estação de Trajes | 1 em tudo | Calor/frio moderados, chuva, poeira, toxicidade leve |
| II | Traje de Reconhecimento Avançado | Estação de Trajes | 2 em tudo | Atmosferas tóxicas/corrosivas, extremos maiores |
| III | Traje Ambiental de Expedição | Estação de Trajes | 3 em tudo | Calor intenso, frio criogênico, alta pressão, radiação moderada |
| IV | Exotraje de Assalto e Radiação | Estação de Trajes | 4 em tudo | Radiação alta, corrosão severa, gravidade extrema |
| V | Traje Guardião da Diáspora | Fabricador Mestre | 5 em tudo | Qualquer mundo no caminho até a Terra |

**Acessórios que somam proteção:**

| Item | Slot | Bônus |
|---|---|---|
| Capacete de suporte vital (300) | Cabeça | +1 pressão, +1 corrosão; −40% de O₂ |
| Módulo Cryo-Thermal (305) | Acessório 2 | +2 calor; −75% de gasto com calor; lava fere menos |
| Escudo anti-radiação (306) | Acessório 3 | +2 radiação; −80% de dose |

O limite é 5 por perigo. Um Mark III com capacete, criotérmico e escudo chega a [5, 3, 4, 5, 4] — cobre calor, radiação e quase tudo o mais, mas continua vulnerável a frio nível 4–5 e corrosão nível 5. Essa combinação é o "traje de expedição" ideal antes do Mark V.

### O dano progressivo

Para cada perigo não coberto, seja `e` a diferença entre o nível do planeta e a proteção:

```
dano/s = e × (0,06 + 0,03 × e)        (calor, frio, pressão, corrosão)
dose/s = e × 0,06                      (radiação)
bateria/s = soma das lacunas de calor, frio e pressão × 0,02
```

| Lacuna | Dano/s | Tempo para matar 100 HP |
|---|---|---|
| 1 | 0,09 | ~18,5 minutos |
| 2 | 0,24 | ~7 minutos |
| 3 | 0,45 | ~3,7 minutos |
| 4 | 0,72 | ~2,3 minutos |
| 5 | 1,05 | ~1,6 minuto |

**O que está bom:** a progressão é superlinear, então "quase protegido" ainda dói, mas não mata instantaneamente. A decisão de nunca bloquear o pouso é excelente: o jogador pode visitar um mundo hostil, pegar o que precisa e sair antes de morrer. Isso é muito melhor do que uma tela de "traje insuficiente".

**O que está fraco:**
- **Feedback:** o dano é lento e contínuo; o jogador pode não perceber que está perdendo vida. O flash de dano ajuda, mas não explica a causa.
- **Bateria:** a drenagem por lacuna térmica é forte (0,02/s por nível), mas não aparece em lugar nenhum da HUD.
- **Morte súbita:** em um mundo de calor 5 com Mark 0, o jogador perde 1,05 HP/s e morre em ~1,6 minuto. É tempo suficiente para reagir, mas não para explorar. A Vesper avisa, mas o aviso compete com tudo o mais.
- **Traje como item:** trocar de Mark exige abrir o inventário e arrastar; não há comparação lado a lado nem "equipar recomendado".

**Recomendação:** uma linha de HUD dedicada aos cinco perigos, com o nível do planeta, a proteção atual e a lacuna em vermelho. Exemplo:

```
CALOR 4/2  FRIO 0/2  PRESS 2/2  RAD 3/2  CORR 1/2
        ↑ lacuna 2: −0,24 HP/s e −0,04 bateria/s
```

Isso resolve 80% do problema sem mudar nenhuma fórmula.

## 4.3 Morte e respawn

Quando a vida chega a zero:

1. **A mochila inteira cai no local da morte**, com durabilidade preservada.
2. O astronauta renasce no **leito de abrigo** registrado ou, se não houver, no **ponto de pouso**.
3. Peças vestidas e o modo criativo **não são perdidos**.
4. O traje e os acessórios continuam equipados.

**O que está bom:** a morte não apaga horas de progressão; ela cria uma expedição de recuperação. Isso é generoso e adequado a um jogo de exploração.

**O que falta:**
- **Marcador da mochila:** o jogador não vê no mapa onde morreu. Sem isso, a recuperação vira busca às cegas.
- **Prazo:** a mochila fica para sempre? Se sim, o jogador pode acumular mochilas; se não, precisa saber quanto tempo tem.
- **Causa da morte:** a tela de respawn não diz "você morreu de radiação". A informação existe no ambiente, mas não é resumida.
- **Penalidade:** morrer não custa XP, comida ou tempo. Em um jogo de sobrevivência, a morte é quase indolor depois que o jogador tem um abrigo.

**Recomendação:** marcador de morte no mapa, resumo da causa e um custo leve (perda de 10% da comida ou 25 XP) para dar peso. A mochila de recuperação é uma boa mecânica; ela só precisa ser visível.

## 4.4 Ferramentas e durabilidade

O jogo tem 12 ferramentas e 9 armas, em três níveis de material (pedra, bronze/aço, cristal) mais a relíquia.

| Ferramenta | Nível | Velocidade | Durabilidade | Onde |
|---|---|---|---|---|
| Picareta de pedra (500) | 1 | 2,5 | 130 | Mochila |
| Pá de pedra (501) | 1 | 2,5 | 130 | Mochila |
| Machado de pedra (502) | 1 | 2,5 | 130 | Mochila |
| Picareta de bronze (505) | 2 | 3,8 | 280 | Montagem |
| Pá de bronze (506) | 2 | 3,8 | 280 | Montagem |
| Machado de bronze (507) | 2 | 3,8 | 280 | Montagem |
| Picareta de aço (510) | 2 | 5,0 | 500 | Forja |
| Pá de aço (511) | 2 | 5,0 | 500 | Forja |
| Machado de aço (512) | 2 | 5,0 | 500 | Forja |
| Picareta de cristal (520) | 3 | 9,0 | 1.500 | Superligas |
| Pá de cristal (521) | 3 | 9,0 | 1.500 | Superligas |
| Machado de cristal (522) | 3 | 9,0 | 1.500 | Superligas |

**Armas:**

| Arma | Dano | Alcance | Cadência | Durabilidade |
|---|---|---|---|---|
| Espada de pedra (503) | 5,0 | 3,4 m | 0,55 s | 120 |
| Espada de bronze (508) | 6,0 | 3,4 m | 0,55 s | 240 |
| Espada de aço (513) | 8,0 | 3,4 m | 0,55 s | 400 |
| Espada de cristal (523) | 13,0 | 3,4 m | 0,55 s | 1.200 |
| Lança de pedra (509) | 5,0 | 4,2 m | 0,85 s | 100 |
| Lança de aço (514) | 9,0 | 4,6 m | 0,75 s | 360 |
| Lâmina de Tubal-Caim (920) | 15,0 | 4,0 m | 0,55 s | 2.400 |
| Escudo compósito (524) | 4,0 | 3,4 m | 0,65 s | 480 |
| Disparador de energia (504) | 9,0 | 28 m | — | 600 |

**Durabilidade:** cada uso gasta 1 ponto, a menos que o perk Conservação economize (15% por nível). A ferramenta quebra com som e some.

**Reparo:** existe, e é melhor do que parece. Com a ferramenta na hotbar e a bancada aberta, o jogador gasta **1 material compatível** para recuperar **25% da durabilidade**:

| Ferramenta | Material | Bancada |
|---|---|---|
| Bronze (505–508) | 1 lingote de bronze | Montagem |
| Aço (510–514) | 1 lingote de ferro | Montagem |
| Cristal (520–523) | 1 cristal lapidável | Forja |
| Lâmina de Tubal-Caim (920) | 1 lingote de ferro | Forja |

**O que está bom:** a progressão de velocidade é sentida (2,5 → 3,8 → 5,0 → 9,0) e o cristal vale a pena. O crítico de queda (1,5×) e o empurrão da lança dão identidade ao combate. O reparo preserva a ferramenta e sua identidade, em vez de forçar a fabricação de outra.

**O que falta:**
- **Visibilidade do reparo:** o botão existe no painel de fabricação, mas o jogador não é ensinado a usá-lo. A dica "Selecione uma ferramenta na hotbar para reparar" só aparece dentro da estação.
- **Custo:** 25% por material é razoável, mas o custo não aparece no tooltip da ferramenta. O jogador descobre na hora.
- **Relíquia:** a Lâmina de Tubal-Caim (2.400 usos) é reparável com ferro, o que é banal para uma relíquia. Deveria exigir cristal ou um material único.
- **P5:** as ferramentas Mark I–VI prometidas não existem; os nomes ainda são "pedra, bronze, aço, cristal".
- **Modificadores:** não há encantamentos, módulos ou afinidades. A picareta de cristal é só uma picareta mais rápida.
- **Pá e machado:** têm pouco uso dedicado; a maioria dos blocos pode ser minerada com qualquer ferramenta, com penalidade de velocidade.

**Recomendação:** uma bancada de reparo dedicada (ou a própria Forja) que gaste material proporcional ao desgaste já existe; o que falta é **ensinar** e **mostrar o custo**. A Lâmina de Tubal-Caim deveria exigir cristal ou um material único. E a P5 deveria dar **efeitos**, não só números: picareta que revela veios, machado que derruba árvores inteiras, pá que cava 3×3.

## 4.5 Combate

### Corpo a corpo

- Ataque: botão esquerdo com arma; alcance de 3,4 m (lança até 4,6 m).
- Dano: tabela acima, ×1,5 se o golpe acontece no ar caindo (crítico).
- Empurrão: 5,8 m/s normal, 8,0 no crítico, 8,5 na lança.
- Cadência: 0,45 s para mãos/ferramentas, 0,55 s para espadas, 0,8 s para machados, 0,85 s para lança de pedra.

### Guarda, aparo e esquiva

- Botão direito com escudo ou espada levanta a guarda.
- **Aparo:** nos primeiros 0,35 s, o dano recebido cai para **10%**.
- **Bloqueio:** depois do aparo, o escudo reduz para **25%** e a espada para **50%**.
- **Esquiva:** com direção lateral/trás e ≥ 10 de estamina, o astronauta salta 6,2 m/s por 0,22 s.
- A guarda dura 1,25 s com escudo e 0,85 s com espada.

**O que está bom:** o aparo é uma mecânica de habilidade real, com janela curta e recompensa clara. A esquiva dá mobilidade sem transformar o jogo em ação pura. O teste `melee_jump_crit_shield_parry_and_dodge_work_against_enemies` cobre o fluxo.

**O que falta:**
- **Tutorial:** o jogo não ensina o aparo. O jogador descobre por acidente ou lê o LEIA-ME.
- **Feedback:** não há som distinto de aparo, câmera lenta ou partícula forte. O momento mais skill-based do jogo é quase invisível.
- **Inimigos:** os ataques têm cooldown de 1,1 s e alcance de 1,8 m; o jogador pode andar para trás e nunca ser atingido. A IA não pressiona.

### Disparador de energia

- Dano 9, alcance 28 m, consome 1 célula de energia por tiro.
- A célula é fabricada na Mochila (1 carvão + 1 lingote de cobre → 8).
- O disparador é feito na Bancada de Eletrônica.

**Diagnóstico:** o disparador é útil contra os robôs Égide e o Colosso, mas a munição é barata e o dano é alto. Ele trivializa encontros a céu aberto. Ao mesmo tempo, é a única arma à distância, então não há alternativa.

**Recomendação:** dar aos inimigos uma resistência a projéteis (robôs 50%, animais 0%) e criar um segundo disparador (laser de precisão, mais lento e mais forte). Isso dá escolha tática sem nerfar a arma.

### Armadura

Cada peça vestida nos quatro slots corporais reduz **12%** do dano recebido. Com as quatro peças, a redução é de **48%**. O traje Mark não entra nessa conta: ele protege contra perigos, não contra golpes.

**Diagnóstico:** a armadura é passiva e invisível. O jogador não sabe que está levando 48% menos dano; ele só percebe que "fica mais tank". Além disso, as peças antigas (300–303) competem com o traje Mark no peito, mas as pernas, botas e cabeça continuam úteis.

**Recomendação:** mostrar a redução de dano na ficha do traje e permitir que o Mark ocupe o peito sem perder os outros slots (o que já acontece). Um "conjunto" visual por Mark ajudaria a leitura.

## 4.6 Fauna, criação e vila

### Animais selvagens

- A biosfera gera animais por espécie, dieta e bioma.
- Animais aquáticos não podem ser domesticados em terra.
- Domesticar: segurar o alimento correto e apertar F.
- Criar: alimentar um animal domesticado adulto, com cooldown de 120 s, até o limite de **32** no rebanho.
- Produtos: leite, ovos, carne, fibras, conforme a linhagem; cooldown de **300 s**.
- Filhotes crescem e podem ser abatidos ou criados.

**O que está bom:** o sistema de linhagem genética dá variedade aos produtos e o limite de 32 evita fazendas infinitas. A interação é simples e legível.

**O que falta:**
- **Interface de rebanho:** não há lista de animais, nomes, saúde ou produtividade. O jogador gerencia um a um.
- **Genética visível:** a linhagem existe, mas o jogador não vê os traços antes de domesticar.
- **Predadores:** animais selvagens não atacam o rebanho. A criação não tem risco.
- **Vilas:** os habitantes trocam itens, mas não há missões, reputação ou consequência.

### Inimigos

| Inimigo | Vida | Dano | Velocidade | XP | Drop |
|---|---|---|---|---|---|
| Lobo ferino | 16 | 5,0 | 4,8 | 6 | Carne |
| Aranha das cavernas | 14 | 5,0 | 5,0 | 6 | Cobre |
| Espreitador de areia | 20 | 6,0 | 3,8 | 7 | Carvão |
| Rastejador de piche | 24 | 7,0 | 3,0 | 8 | Fibra |
| Wendigo | 28 | 9,0 | 3,6 | 10 | Carne |
| Espectro irradiado | 22 | 8,0 | 4,0 | 11 | Isótopo |
| Fera de lava | 30 | 10,0 | 2,8 | 12 | Carvão |
| Drone Sentinela Égide | 18 | 5,5 | 4,4 | 12 | Célula de energia |
| Cão Mecânico Égide | 22 | 7,0 | 5,2 | 14 | Lingote de cobre |
| Golem de metal | 40 | 11,0 | 2,2 | 14 | Ferro |
| Ogro subterrâneo | 46 | 13,0 | 2,4 | 16 | Ouro |
| Torreta Bastião Égide | 36 | 7,5 | 0,0 | 18 | Célula de energia |
| Autômato Executor Égide | 48 | 12,0 | 2,7 | 22 | Lingote de ferro |
| Colosso Égide da Ruína | 140 | 16,0 | 3,0 | 80 | Cristal (×3) |

**Regras de spawn:** máximo de 10 inimigos, um a cada 3 s, em escuridão; percebem a 30 m; desistem após 11–22 s de perseguição (varia por tipo); despawnam a 72 m, com 10 s de tolerância. Nada hostil é salvo.

**O que está bom:** a variedade de 14 tipos cobre biomas, cavernas e ruínas. Os robôs Égide têm identidade e drops úteis. O limite de perseguição evita que o jogador seja perseguido para sempre.

**O que falta:**
- **IA:** os inimigos andam em linha reta, não desviam de obstáculos nem usam terreno. A torreta é a única com comportamento distinto (estacionária).
- **Escalonamento:** um lobo e um Colosso usam a mesma IA, só mudam vida/dano/velocidade.
- **Noite:** a escuridão gera inimigos, mas não há "evento de noite" com onda, cerco ou tensão crescente.
- **Chefe:** o Colosso tem 140 HP e 16 de dano; é um saco de pancada, não um chefe com fases.

**Recomendação:** três arquétipos de IA (perseguidor, emboscador, atirador) já mudariam a sensação. O Colosso merece duas fases e um ataque telegrafado. A noite merece um evento raro ("ECOS DE FERRO: robôs Égide atraídos pelo seu sinal") para dar picos de tensão.

## 4.7 Doença, toxinas e outros sistemas ausentes

O jogo tem fome, oxigênio, bateria, radiação, temperatura, corrosão e ferimentos. Não tem:

- **Doença/infecção:** comer carne crua não faz mal; não há parasitas, venenos ou cura.
- **Sede:** água é usada para oxigênio, não para beber.
- **Sanidade:** a solidão e o isolamento não têm custo mecânico.
- **Peso real:** a carga é medida em kg, mas não afeta velocidade nem queda.
- **Sono:** descansar em um leito passa a noite, mas não há penalidade por não dormir.

**Diagnóstico:** o conjunto é suficiente para a beta, mas deixa buracos de fantasia. Um jogo sobre sobreviver sozinho no espaço deveria ter pelo menos uma consequência de comer carne crua e uma razão para dormir.

**Recomendação:** não adicionar todos. Escolher **um** sistema de pressão extra (doença por carne crua/água contaminada é o mais barato) e ligá-lo à Estação de Trajes (antitoxinas) e à cozinha (pratos seguros). Menos é mais.

## 4.8 Veredito do capítulo

A sobrevivência do Jaramelocraft é **funcional, mas assimétrica**. A fome é bem calibrada; o oxigênio é generoso demais; a bateria é boa; a radiação é interessante e mal comunicada; os perigos P4 são a melhor adição recente. O combate tem uma boa base (aparo, esquiva, crítico) que o jogo não ensina nem recompensa visualmente. A criação de animais é um sistema completo escondido atrás de uma tecla de contexto.

**As cinco correções de maior impacto:**
1. **HUD dos cinco perigos** com nível, proteção e lacuna (P1, S).
2. **Feedback de aparo** (som, partícula, breve slow-motion) e tutorial (P1, S).
3. **Marcador de morte e causa** no mapa/tela de respawn (P1, S).
4. **Reparo de ferramentas** e proteção da Lâmina de Tubal-Caim (P1, M).
5. **Uma pressão extra** (doença ou sede) ligada à cozinha e ao traje (P2, M).

O capítulo 5 trata do que o jogador faz entre uma descida e outra: a nave, a viagem e a campanha.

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

---

# CAPÍTULO 8 — 70 MELHORIAS PRIORIZADAS

## 8.1 Como ler esta lista

Cada proposta tem cinco campos: **prioridade**, **esforço**, **problema**, **solução** e **impacto**, mais os arquivos prováveis. As prioridades seguem a convenção deste documento:

| Código | Significado | Quando fazer |
|---|---|---|
| **P0** | Mentira ao jogador, risco de save ou bloqueio de progressão | Antes de qualquer outra coisa |
| **P1** | Primeira hora e progressão principal | Próxima sprint |
| **P2** | Profundidade e polimento | Depois que P0/P1 estiverem estáveis |
| **P3** | Longo prazo, visão de produto | Backlog |

Os esforços: **S** (até 1 dia), **M** (2–5 dias), **L** (1–2 semanas), **XL** (mais de 2 semanas).

**Regra de ouro:** nenhuma proposta pode alterar a geração de universos `0xA372..=0xA377`. O teste `universes_before_v8_are_frozen` é inegociável.

---

## A. Narrativa, progressão e honestidade (M01–M14)

### M01 — Amarrar a campanha à progressão industrial
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** os seis capítulos podem ser concluídos com equipamento de pedra. Nenhum exige elemento, bancada ou traje Mark.
- **Solução:** acrescentar Mark I no capítulo II, Química + Trajes no III, Mark III no IV, Mark IV no V, Fabricador Mestre no VI.
- **Impacto:** a parte mais original do jogo deixa de ser opcional; o jogador vê a progressão como parte da história.
- **Arquivos:** `src/campaign.rs`, `src/progression.rs`, teste novo em `src/campaign.rs`.

### M02 — Mover o Núcleo Estelar para o Fabricador Mestre
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** o capítulo VI cita uma “Forja de Precisão” inexistente; a receita real (570) é tier 2, na Bancada de Montagem.
- **Solução:** exigir `station::MASTER` na receita do Núcleo e corrigir o texto da diretriz. Manter a receita antiga legível para saves antigos via `#[serde(default)]` — nenhum save é alterado.
- **Impacto:** o Fabricador Mestre ganha o papel de ápice; o texto deixa de mentir.
- **Arquivos:** `src/crafting.rs` (receita), `src/campaign.rs` (diretriz), `src/fabrication.rs`.

### M03 — Reescrever a orientação da Vesper e de `PROGRESSAO.md`
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** `src/progression.rs` ainda ensina cadeias pré-impressora; o documento `docs/PROGRESSAO.md` descreve o sistema antigo.
- **Solução:** substituir os textos por “minere元素 → impressora Mk I–IV → bancadas químicas → traje Mark → Fabricador Mestre”.
- **Impacto:** o jogador para de seguir receitas que não existem. Corrige a maior fonte de confusão relatada.
- **Arquivos:** `src/progression.rs`, `docs/PROGRESSAO.md`, `src/vesper.rs`.

### M04 — Corrigir os quatro comentários defasados
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** `ship_grid.rs` diz 0,5 m (real 1 m); `game.rs:638` promete que a impressora cobre todas as bancadas; `streamer.rs:295` diz 10 chunks/320 m (padrão 6/192 m); capítulo VI cita forja inexistente.
- **Solução:** corrigir os textos e transformar cada número em constante/teste.
- **Impacto:** restaura a confiança no código e evita que novas decisões sejam tomadas sobre fatos errados.
- **Arquivos:** `src/voxel/ship_grid.rs`, `src/game.rs`, `src/voxel/streamer.rs`, `src/campaign.rs`.

### M05 — Dar destino aos 12 elementos sem receita exata
- **Prioridade:** P0 · **Esforço:** M
- **Problema:** 12 dos 41 elementos não têm receita exata na impressora; são extras de tabela periódica sem uso.
- **Solução:** agrupá-los em ligas P6 ou marcar explicitamente como “amostra de catálogo” no tooltip, com valor de venda/doação a aldeões.
- **Impacto:** elimina a sensação de catálogo incompleto sem inflar a cadeia.
- **Arquivos:** `src/fabrication.rs`, `src/items.rs`, `src/simulation/villagers.rs`.

### M06 — Dar receita aos recursos exclusivos 294–299
- **Prioridade:** P0 · **Esforço:** M
- **Problema:** os seis recursos exclusivos da v8 (quartzo prismático, silício púrpura, fluorita luminosa etc.) aparecem no mundo, mas não alimentam nenhuma receita própria.
- **Solução:** criar uma “Cadeia de Fronteira” no Fabricador Mestre: 6 materiais → 3 componentes únicos → módulo de salto.
- **Impacto:** a v8 deixa de ser só visual e passa a ter consequência industrial.
- **Arquivos:** `src/fabrication.rs`, `src/crafting.rs`, `src/universe/minerals.rs`.

### M07 — Teste de campanha com progressão
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** o teste atual aprovaria um jogador sem bancadas chegando ao epílogo.
- **Solução:** novo teste `campaign_requires_industrial_milestones` que falha antes de M01 e passa depois.
- **Impacto:** transforma a correção P0 em contrato automatizado.
- **Arquivos:** `src/campaign.rs`, `src/game/tests.rs`.

### M08 — Aviso persistente de erro de save
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** `session_save::last_error()` existe, mas o jogador só vê o erro em log/chat.
- **Solução:** ícone persistente no HUD com o texto do último erro e botão “tentar salvar agora”.
- **Impacto:** risco de perda de save deixa de ser invisível.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/session_save.rs`.

### M09 — Impedir que marcadores de objetivo mintam sobre o Núcleo
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** o objetivo 11 marca “Forjar o Núcleo Estelar” como disponível desde cedo, sem indicar a estação correta.
- **Solução:** o tooltip do objetivo deve dizer a estação e os materiais, atualizados pela receita real.
- **Impacto:** o objetivo vira instrução, não enigma.
- **Arquivos:** `src/progression.rs`, `src/rendering/hud_ui.rs`.

### M10 — Bloquear o “final” sem o Fabricador Mestre
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** o epílogo é disparado só por Núcleo + objetivo 11; como o Núcleo é tier 2, o final chega cedo.
- **Solução:** condicionar o epílogo a `progress.fab_core >= 4` e ao Núcleo fabricado no tier MASTER.
- **Impacto:** o arco narrativo ganha peso e o final deixa de ser anticlimático.
- **Arquivos:** `src/campaign.rs`, `src/progression.rs`.

### M11 — Corrigir a ficha do capítulo VI
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** texto promete “Forja de Precisão ou nave-mãe”; a impressora a bordo não cobre todas as receitas.
- **Solução:** escrever “Fabricador Mestre de Fronteira (bancada de superfície)”.
- **Impacto:** mais uma mentira removida com uma linha de texto.
- **Arquivos:** `src/campaign.rs`.

### M12 — Tornar Pt/Ir/Os/Rh rastreáveis
- **Prioridade:** P0 · **Esforço:** M
- **Problema:** Mark V e Fabricador Mestre dependem de vestígios de platinoides sem orientação de onde obter.
- **Solução:** o geoscan e o painel de sistema devem dizer “Escórias de Cobalto e Platina” como fonte, com probabilidade por classe.
- **Impacto:** o item mais caro do jogo deixa de ser um mistério.
- **Arquivos:** `src/universe/geochemistry.rs`, `src/rendering/planet_scanner.rs`, `src/items.rs`.

### M13 — Congelar explicitamente os fatos da v8
- **Prioridade:** P0 · **Esforço:** S
- **Problema:** adições futuras podem alterar inadvertidamente sementes v0–v7.
- **Solução:** reforçar `universes_before_v8_are_frozen` com hashes de planetas amostrados e exigir marcador `0xA379` para conteúdo novo.
- **Impacto:** protege anos de saves e a promessa de compatibilidade.
- **Arquivos:** `src/universe/star_system.rs`, `src/universe/formation.rs`.

### M14 — Auditar todos os textos de GUI com números
- **Prioridade:** P0 · **Esforço:** M
- **Problema:** além dos quatro comentários, textos de dicas podem citar distâncias e estações antigas.
- **Solução:** grep por dígitos em strings de UI e confrontar com constantes; corrigir o que divergir.
- **Impacto:** elimina a classe inteira de “mentiras pequenas” que corroem a confiança.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/rendering/window.rs`, `src/vesper.rs`.

---

## B. Primeira hora e progressão principal (M15–M28)

### M15 — Tutorial de primeiros 10 minutos
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** o jogador pousa e sabe apenas “minerar”; a primeira bancada é um salto de fé.
- **Solução:** sequência guiada de 6 passos com marcos: picareta → minério → fornalha → lingote → bancada → primeiro componente.
- **Impacto:** reduz abandono na primeira sessão, o momento mais caro de qualquer jogo.
- **Arquivos:** `src/vesper.rs`, `src/progression.rs`, `src/rendering/hud_ui.rs`.

### M16 — Tela de controles no primeiro boot
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** WASD, E, M, N, K, J, F, Ctrl e Shift não são apresentados; só a Vesper fala.
- **Solução:** um cartão de controles dispensável no primeiro pouso, reabrível pelo menu.
- **Impacto:** o jogador para de procurar teclas no LEIA-ME.
- **Arquivos:** `src/rendering/menu_ui.rs`, `src/rendering/hud_ui.rs`, `src/preferences.rs`.

### M17 — Marcar a primeira bancada no mapa
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** a bancada é craftada, mas o jogador não sabe onde colocá-la nem a encontra depois.
- **Solução:** waypoint persistente na primeira colocação e seta no HUD até a primeira fabricação bem-sucedida.
- **Impacto:** remove o ponto de maior atrito da primeira hora.
- **Arquivos:** `src/game/world_events.rs`, `src/rendering/minimap.rs`, `src/rendering/hud_ui.rs`.

### M18 — Ampliar a mochila ou separar recursos
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** 36 slots para 78 tipos de recurso; a mochila vira quebra-cabeça.
- **Solução:** aba “Recursos” com pilhas de 256 e 36 slots por aba, mantendo a hotbar de 9.
- **Impacto:** o jogador para de descartar material útil para abrir espaço.
- **Arquivos:** `src/inventory.rs`, `src/rendering/hud_ui.rs`.

### M19 — Enviar recursos para a nave à distância
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** a nave não tem baú; todo recurso ocupa a mochila até o jogador voltar.
- **Solução:** comando “Enviar para a nave” com custo de tempo/energia, alimentando um depósito virtual de 40 slots.
- **Impacto:** cria um loop de expedição: descer, coletar, enviar, voltar.
- **Arquivos:** `src/mothership_store.rs`, `src/inventory.rs`, `src/rendering/hud_ui.rs`.

### M20 — Bancadas funcionais a bordo
- **Prioridade:** P1 · **Esforço:** L
- **Problema:** três salas vazias e só uma impressora; a nave é um menu com corredor.
- **Solução:** módulos imprimíveis de sala (oficina, laboratório, enfermaria, estufa, depósito).
- **Impacto:** a nave ganha progressão própria; resolve o problema de bancadas só na superfície.
- **Arquivos:** `src/voxel/ship_grid.rs`, `src/fabrication.rs`, `src/game.rs`.

### M21 — Ficha de ameaça antes do pouso
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** o painel de sistema mostra classe e vida, mas não os cinco perigos nem o Mark recomendado.
- **Solução:** linha “CALOR 4 · FRIO 1 · PRESS 2 · RAD 0 · CORR 1 — recomenda-se Mark III” no painel N.
- **Impacto:** o jogador se prepara em vez de descobrir morrendo.
- **Arquivos:** `src/simulation/environment.rs`, `src/rendering/nav_ui.rs`.

### M22 — Custo de propelente da SSTO
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** descida e subida são gratuitas e infinitas; a tensão logística desaparece.
- **Solução:** um recurso de propelente fabricado com H e O₂, gasto por trânsito, com aviso quando baixo.
- **Impacto:** a expedição passa a ter preparação e retorno.
- **Arquivos:** `src/ssto.rs`, `src/travel.rs`, `src/fabrication.rs`.

### M23 — Eventos durante o salto interestelar
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** 13 anos passam sem nada acontecer; viajar é abrir um menu.
- **Solução:** cartão de rota (rápida/segura/desconhecida) com um evento por salto: avaria, sinal, desvio.
- **Impacto:** a viagem vira decisão e memória, não espera.
- **Arquivos:** `src/navigation.rs`, `src/travel.rs`, `src/vesper.rs`.

### M24 — Combustível ou desgaste do salto
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** o salto a 0,92 c não gasta nada; não há razão para escolher outra rota.
- **Solução:** cobrar um módulo de salto consumível ou desgaste do casco, reparável na Fab-Core.
- **Impacto:** cria economia entre sistemas e dá valor ao Fabricador Mestre.
- **Arquivos:** `src/navigation.rs`, `src/fabrication.rs`, `src/mothership_store.rs`.

### M25 — Ordem narrativa dos arquivos
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** `record(key)` usa hash; o jogador pode ler o registro 18 antes do 1.
- **Solução:** usar `record_by_order` na coleta, mantendo o hash só como chave de baú.
- **Impacto:** a história de 18 registros passa a ser contada na ordem escrita.
- **Arquivos:** `src/game/world_events.rs`, `src/universe/archives.rs`.

### M26 — Dar papel às vilas e clados
- **Prioridade:** P2 · **Esforço:** L
- **Problema:** habitantes trocam itens, mas não dão missão, informação ou consequência.
- **Solução:** cada clado passa a vender uma dica de rota, um material único e uma missão de coleta.
- **Impacto:** as cinco vilas viram destinos, não decoração.
- **Arquivos:** `src/simulation/villagers.rs`, `src/universe/wonders.rs`, `src/campaign.rs`.

### M27 — Um enigma em uma maravilha
- **Prioridade:** P2 · **Esforço:** L
- **Problema:** catedrais, templos e vilas são “entrar, pegar, sair”.
- **Solução:** uma catedral com cripta de três níveis, energia ligada por interruptor e recompensa.
- **Impacto:** prova que o jogo sabe fazer puzzle antes de adicionar a décima primeira estrutura.
- **Arquivos:** `src/universe/wonders.rs`, `src/simulation/signal.rs`, `src/game/world_events.rs`.

### M28 — Sequência final de 60–90 segundos
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** forjar o Núcleo não dispara cutscene, créditos nem mudança no universo.
- **Solução:** instalar o Núcleo na ponte, alinhar transponder, salto final à Terra, créditos, modo livre.
- **Impacto:** o jogador recebe uma memória no momento de maior investimento emocional.
- **Arquivos:** `src/campaign.rs`, `src/rendering/window.rs`, `src/audio/soundtrack.rs`.

---

## C. Sobrevivência, traje e combate (M29–M42)

### M29 — HUD dos cinco perigos
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** calor, frio, pressão, radiação e corrosão não aparecem em lugar nenhum durante o jogo.
- **Solução:** linha de telemetria com nível do planeta, proteção do traje e lacuna em vermelho.
- **Impacto:** resolve ~80% do problema de feedback sem mudar nenhuma fórmula.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/simulation/environment.rs`.

### M30 — Dose e temperatura no HUD
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** dose e temperatura só aparecem no painel do traje; em mundo radioativo o jogador precisa abrir inventário para saber se está morrendo.
- **Solução:** dois indicadores compactos com marcos em 100/300/600 mSv.
- **Impacto:** a radiação deixa de ser um cronômetro invisível.
- **Arquivos:** `src/rendering/hud_ui.rs`.

### M31 — Aumentar o consumo de oxigênio
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** 139 minutos parado (231 com capacete) tornam o O₂ irrelevante no início.
- **Solução:** subir a base de 0,012 para 0,03/s e reforçar cilindros/eletrólise.
- **Impacto:** o capacete e a eletrólise passam a ser escolhas reais.
- **Arquivos:** `src/simulation/environment.rs`, `src/game/survival.rs`.

### M32 — Explicar a drenagem de bateria
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** a bateria cai rápido no frio/calor, mas o jogador não vê o multiplicador.
- **Solução:** tooltip “−0,05/s (aquecimento ×2,5)” ao lado da barra.
- **Impacto:** o jogador entende por que precisa voltar à nave.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/simulation/environment.rs`.

### M33 — Bloqueadores de dose consumíveis
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** a única cura para radiação é abrigo ou voltar; a escolha é binária.
- **Solução:** item fabricado na Estação de Trajes que reduz 50% da dose atual.
- **Impacto:** radiação vira planejamento de expedição.
- **Arquivos:** `src/equipment.rs`, `src/crafting.rs`, `src/items.rs`.

### M34 — Comparação de trajes ao equipar
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** trocar de Mark exige abrir inventário e arrastar, sem comparação lado a lado.
- **Solução:** tooltip com delta de proteção e botão “equipar recomendado para este planeta”.
- **Impacto:** o sistema de Mark algum se torna legível.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/equipment.rs`.

### M35 — Feedback de aparo
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** o aparo (10% de dano na janela de 0,35 s) é o momento mais skill-based e é quase invisível.
- **Solução:** som distinto, partícula, breve slow-motion e texto “APARO”.
- **Impacto:** recompensa a habilidade e ensina o mecanismo por consequência.
- **Arquivos:** `src/game/combat.rs`, `src/audio/mod.rs`, `src/rendering/gpu_particles.rs`.

### M36 — Tutorial do aparo e da esquiva
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** o jogo não ensina botão direito nem esquiva lateral.
- **Solução:** duas dicas contextuais no primeiro combate, controladas por flag de tutorial.
- **Impacto:** o combate deixa de ser “clique até morrer”.
- **Arquivos:** `src/vesper.rs`, `src/game/combat.rs`.

### M37 — Resistência a projéteis nos robôs
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** o disparador (9 de dano, 28 m, munição barata) trivializa encontros a céu aberto.
- **Solução:** robôs Égide resistem 50% a projéteis; animais, 0%.
- **Impacto:** cria escolha tática sem nerfar a arma.
- **Arquivos:** `src/simulation/enemies.rs`, `src/game/combat.rs`.

### M38 — Três arquétipos de IA
- **Prioridade:** P2 · **Esforço:** L
- **Problema:** lobo e Colosso usam a mesma IA; só mudam números.
- **Solução:** perseguidor, emboscador e atirador, com recuo e uso de cobertura simples.
- **Impacto:** encontros passam a ter identidade.
- **Arquivos:** `src/simulation/enemies.rs`.

### M39 — Colosso com duas fases
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** 140 HP e 16 de dano, sem arena, fases ou telegrafia.
- **Solução:** fase 2 abaixo de 50% com ataque telegrafado e convocação de drone.
- **Impacto:** o único chefe do jogo deixa de ser saco de pancada.
- **Arquivos:** `src/simulation/enemies.rs`, `src/game/combat.rs`.

### M40 — Marcador e causa da morte
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** a mochila cai no local da morte, mas não há waypoint nem resumo da causa.
- **Solução:** marcador no mapa e linha “Morto por radiação / queda / lobo” na tela de respawn.
- **Impacto:** a recuperação deixa de ser busca às cegas e ensina o erro.
- **Arquivos:** `src/game.rs`, `src/rendering/minimap.rs`, `src/rendering/hud_ui.rs`.

### M41 — Uma pressão extra (doença)
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** comer carne crua não faz mal; não há sede, sanidade ou sono com custo.
- **Solução:** doença por carne crua/água contaminada, curada por pratos cozidos e antitoxinas.
- **Impacto:** dá consequência à culinária e à estação de trajes sem inflar sistemas.
- **Arquivos:** `src/simulation/nutrition.rs`, `src/cuisine.rs`, `src/equipment.rs`.

### M42 — Interface de rebanho
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** 32 animais gerenciados um a um, sem nomes, saúde ou produtividade.
- **Solução:** painel de rebanho com lista, linhagem, próximo produto e botão de alimentar.
- **Impacto:** a criação vira atividade, não microgerenciamento invisível.
- **Arquivos:** `src/simulation/livestock.rs`, `src/rendering/hud_ui.rs`.

---

## D. Nave, viagem e campanha (M43–M52)

### M43 — Bancadas na superfície também na nave
- **Prioridade:** P1 · **Esforço:** L
- **Problema:** as 11 bancadas existem apenas como blocos de superfície; a bordo só a impressora.
- **Solução:** módulos de sala imprimíveis que replicam química, trajes e eletrônica a bordo.
- **Impacto:** elimina a ida obrigatória à superfície para fabricar e dá valor às salas vazias.
- **Arquivos:** `src/fabrication.rs`, `src/voxel/ship_grid.rs`, `src/game.rs`.

### M44 — Depósito persistente na nave
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** não há baú próprio na nave; o inventário é o único armazenamento.
- **Solução:** 40 slots virtuais no save da nave, acessíveis a bordo.
- **Impacto:** cria o ciclo expedição → depósito → fabricação.
- **Arquivos:** `src/mothership_store.rs`, `src/inventory.rs`, `src/rendering/hud_ui.rs`.

### M45 — Energia e água a bordo
- **Prioridade:** P2 · **Esforço:** L
- **Problema:** a nave não consome nada; o jogador pode viver nela indefinidamente sem consequência.
- **Solução:** consumo passivo de células e água, com reciclagem parcial e estufa fechando o ciclo.
- **Impacto:** a nave vira organismo que o jogador mantém.
- **Arquivos:** `src/game.rs`, `src/mothership_store.rs`, `src/simulation/environment.rs`.

### M46 — Checklist de voo no mapa
- **Prioridade:** P1 · **Esforço:** S
- **Problema:** pousar em mundo hostil exige só traje; não há checagem de oxigênio, bateria ou propelente.
- **Solução:** painel com quatro itens antes da descida, atualizado em tempo real.
- **Impacto:** cria ritual de expedição sem simulação complexa.
- **Arquivos:** `src/rendering/planet_scanner.rs`, `src/ssto.rs`.

### M47 — Dano e destruição da SSTO
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** a SSTO não pode ser danificada por lava, tempestade ou colisão.
- **Solução:** casco com integridade reparável na Fab-Core; falha leva a recuperação na nave.
- **Impacto:** pousar em mundo extremo passa a ter risco real.
- **Arquivos:** `src/ssto.rs`, `src/mothership_store.rs`.

### M48 — Interior da SSTO
- **Prioridade:** P3 · **Esforço:** XL
- **Problema:** a SSTO é uma transição de 8 s; o jogador não anda dentro dela.
- **Solução:** cabine visitável com assento, painel e vista da descida.
- **Impacto:** o momento mais cinematográfico do jogo ganha presença.
- **Arquivos:** `src/ssto.rs`, `src/rendering/scene.rs`, `src/voxel/ship_grid.rs`.

### M49 — Nomes e marcos galácticos
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** a galáxia é uma grade de células; não há nomes, história ou marcos antes de chegar.
- **Solução:** cada célula vizinha recebe um nome, um sinal e uma pista de lore.
- **Impacto:** o mapa passa a convidar à exploração.
- **Arquivos:** `src/universe/galaxy.rs`, `src/rendering/nav_ui.rs`.

### M50 — Histórico de viagens e descobertas
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** não há registro de onde o jogador esteve, o que coletou ou quais ruínas abriu.
- **Solução:** aba “Diário de bordo” no dossiê com planetas visitados, arquivos e marcos.
- **Impacto:** a campanha passa a ter memória visível.
- **Arquivos:** `src/progression.rs`, `src/rendering/hud_ui.rs`.

### M51 — Colosso como guardião de maravilha
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** o Colosso aparece em cofres, mas não guarda nada que o jogador queira.
- **Solução:** ligar um Colosso a cada catedral/templo, guardando códice e relíquia.
- **Impacto:** chefe e narrativa se encontram.
- **Arquivos:** `src/universe/wonders.rs`, `src/game/world_events.rs`, `src/codices.rs`.

### M52 — Consequência para vilas e catedrais
- **Prioridade:** P3 · **Esforço:** XL
- **Problema:** destruir ou ajudar uma vila não muda nada; não há reputação.
- **Solução:** reputação por clado afetando comércio, diálogo e defesa.
- **Impacto:** o mundo responde ao jogador.
- **Arquivos:** `src/simulation/villagers.rs`, `src/universe/wonders.rs`, `src/progression.rs`.

---

## E. Interface, áudio e gráficos (M53–M62)

### M53 — Remapeamento de teclas
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** não existe; o jogador decora nove teclas sem apoio visual.
- **Solução:** tabela de atalhos editável, persistida em `Preferences`.
- **Impacto:** acessibilidade e conforto imediatos.
- **Arquivos:** `src/preferences.rs`, `src/rendering/window.rs`, `src/rendering/menu_ui.rs`.

### M54 — Escala de interface
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** em 4K os textos ficam minúsculos; não há zoom de UI.
- **Solução:** fator de escala 0,8–1,6 aplicado ao `egui::Context`.
- **Impacto:** o jogo deixa de depender da resolução da tela.
- **Arquivos:** `src/preferences.rs`, `src/rendering/hud_ui.rs`, `src/rendering/menu_ui.rs`.

### M55 — Modo de alto contraste para perigos
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** perigos usam vermelho/verde; não há modo daltônico.
- **Solução:** ícones e padrões por perigo, além da cor.
- **Impacto:** informação crítica deixa de depender de cor.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/preferences.rs`.

### M56 — Áudio espacial
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** passos e criaturas não têm posição nem atenuação por distância.
- **Solução:** pan e ganho por vetor relativo à câmera para efeitos de mundo.
- **Impacto:** a presença no mundo melhora mais do que qualquer.texture nova.
- **Arquivos:** `src/audio/mod.rs`, `src/audio/mix.rs`, `src/game.rs`.

### M57 — Mixagem separada
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** só existe volume master; música não pode ser baixada em relação aos efeitos.
- **Solução:** três sliders (música, efeitos, ambiente) persistidos.
- **Impacto:** o jogador controla a experiência.
- **Arquivos:** `src/audio/mod.rs`, `src/preferences.rs`, `src/rendering/menu_ui.rs`.

### M58 — Camadas de música reativa
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** a faixa é trocada inteira; não há camada por perigo ou descoberta.
- **Solução:** camada de tensão que entra com inimigos próximos e sai em segurança.
- **Impacto:** a narrativa sonora acompanha o estado do jogo.
- **Arquivos:** `src/audio/soundtrack.rs`, `src/audio/mix.rs`.

### M59 — Comparação de planetas no painel de sistema
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** não há filtro nem comparação entre dois mundos.
- **Solução:** marcar dois planetas e mostrar tabela lado a lado (clima, perigos, recursos).
- **Impacto:** escolher o próximo destino vira decisão informada.
- **Arquivos:** `src/rendering/nav_ui.rs`, `src/rendering/planet_scanner.rs`.

### M60 — Transições de LOD suavizadas
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** trocas de banda aparecem em relevo íngreme.
- **Solução:** crossfade entre malhas detalhadas e grossas por um anel de transição.
- **Impacto:** o horizonte deixa de “pular”.
- **Arquivos:** `src/voxel/lod.rs`, `src/rendering/scene.rs`.

### M61 — Benchmark pós-v8 em três máquinas
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** o último p99 (18,3 ms) é anterior à v8 e medido em uma máquina.
- **Solução:** executar `tools/bench-v8.ps1` em integrada, intermediária e high-end; publicar p50/p95/p99.
- **Impacto:** transforma desempenho de fé em dado.
- **Arquivos:** `tools/bench-v8.ps1`, `docs/graphics-streaming-status.md`.

### M62 — Controles de pausa e foco claros
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** o jogo roda em segundo plano e não há indicador claro de pausa fora do menu.
- **Solução:** pausar automaticamente ao perder foco e mostrar aviso “PAUSADO”.
- **Impacto:** evita morte enquanto o jogador troca de janela.
- **Arquivos:** `src/rendering/window.rs`, `src/core/clock.rs`.

---

## F. Engenharia e qualidade (M63–M70)

### M63 — Converter 16 testes ignorados
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** sondas exploratórias em ecologia, geologia, relevo, marinha e vegetação não afirmam nada.
- **Solução:** trocar por testes de intervalo com limites concretos, ou mover para ferramenta de amostragem.
- **Impacto:** a suíte passa a ter 389 testes todos com contrato.
- **Arquivos:** `src/universe/ecology.rs`, `geology.rs`, `ground_cover.rs`, `landscape.rs`, `marine.rs`, `vegetation.rs`.

### M64 — Teste de integração dos primeiros 10 minutos
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** não há teste do arco despertar → pouso → picareta → bancada.
- **Solução:** teste de ponta a ponta com semente fixa e asserções de marcos.
- **Impacto:** protege a primeira hora de regressões.
- **Arquivos:** `src/game/tests.rs`, `src/campaign.rs`.

### M65 — Dividir `window.rs`
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** 3.441 linhas concentrando eventos, tiques, painéis e integração de renderização.
- **Solução:** extrair `window/input.rs`, `window/panels.rs`, `window/loop.rs`, mantendo comportamento idêntico.
- **Impacto:** reduz risco de conflito e acelera correções de UI.
- **Arquivos:** `src/rendering/window.rs` (já tem `window/mining.rs`, `session.rs`, `terrain.rs`).

### M66 — Testes de interface
- **Prioridade:** P3 · **Esforço:** L
- **Problema:** janelas egui são verificadas só por leitura de código.
- **Solução:** testes de modelo de janela (estado, filtros, ações), sem pixel.
- **Impacto:** regressões de fabricação e inventário são detectadas antes do jogador.
- **Arquivos:** `src/rendering/hud_ui.rs`, `src/rendering/menu_ui.rs`.

### M67 — Comprimir e versionar `DeltaStore`
- **Prioridade:** P2 · **Esforço:** M
- **Problema:** edições acumuladas podem inflar o save; não há compressão.
- **Solução:** compactação periódica dos deltas com verificação de integridade.
- **Impacto:** saves menores e carregamento mais rápido em universos muito jogados.
- **Arquivos:** `src/voxel/storage.rs`, `src/core/save_file.rs`.

### M68 — Timeout e relatório de flush
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** o `flush` de saída espera a thread de escrita sem limite.
- **Solução:** timeout configurável com mensagem clara e mantenção do job na fila.
- **Impacto:** o fechamento nunca trava por disco lento.
- **Arquivos:** `src/session_save.rs`.

### M69 — Notas de versão dentro do pacote
- **Prioridade:** P2 · **Esforço:** S
- **Problema:** o ZIP só traz `LEIA-ME.txt`; não há changelog nem checksum.
- **Solução:** gerar `CHANGELOG.txt` e `SHA256SUMS.txt` no `package-beta.ps1`.
- **Impacto:** o jogador sabe o que mudou e pode verificar o download.
- **Arquivos:** `tools/package-beta.ps1`, `tools/verify-package.ps1`.

### M70 — Documentação única e viva
- **Prioridade:** P1 · **Esforço:** M
- **Problema:** 10 documentos em camadas (v2, v3, v8, PENDENCIAS, PROGRESSAO) se contradizem.
- **Solução:** manter este `AUDITORIA_JOGO.md` como índice, marcar os antigos como “histórico” e atualizar só `PROGRESSAO.md` e `LEIA-ME.txt`.
- **Impacto:** uma fonte de verdade para jogador, mantenedor e futura IA.
- **Arquivos:** `docs/PROGRESSAO.md`, `docs/PENDENCIAS.md`, `docs/BETA-0.01.txt`, `docs/AUDITORIA_JOGO.md`.

---

## 8.2 Resumo executivo das prioridades

| Prioridade | Itens | Esforço estimado |
|---|---|---|
| **P0** | M01–M14 (14) | ~7 dias de trabalho |
| **P1** | M15–M28, M29–M36, M40, M43–M46, M53–M54, M56, M61, M63–M64, M70 (~29) | ~3–5 semanas |
| **P2** | M31, M33–M34, M37–M39, M41–M42, M45, M47, M49–M51, M55, M57–M60, M62, M65, M67–M69 (~23) | ~6–8 semanas |
| **P3** | M48, M52, M66 (3) | Backlog |

**Se só houvesse tempo para uma semana:** M01 + M02 + M03 + M04 + M07 + M29 + M30 + M40. Oito correções pequenas que removem as mentiras, ligam a campanha à progressão e colocam a informação de sobrevivência onde o jogador decide.

O capítulo 9 transforma isso em roadmap com critérios de aceitação.

---

# CAPÍTULO 9 — ROADMAP E CRITÉRIOS DE ACEITE

## 9.1 Estado atual das fases

| Fase | Conteúdo | Estado nesta auditoria |
|---|---|---|
| **P1** | Economia de elementos (41 itens, ids 310–350) | **Feita** |
| **P2** | Impressora Fab-Core Mk I–IV | **Feita** |
| **P3** | Bancadas por tier, substituição de receitas, migração de saves | **Feita** |
| **P4** | Trajes Mark 0–V e cinco perigos por planeta | **Feita** |
| **P5** | Ferramentas Mark I–VI e drone auxiliar | Pendente |
| **P6** | Nave que cresce, módulos visíveis e ligação com a campanha | Pendente |
| **P7** | Final da campanha e modo livre premiado (proposta desta auditoria) | Proposta |

As fases P1–P4 estão implementadas e testadas. O problema não é que faltou conteúdo: é que **o conteúdo não foi religado à campanha nem à interface**. Por isso, a primeira entrega do roadmap não é P5 — é uma “P4.5” de correção de alinhamento.

## 9.2 P4.5 — Alinhamento (antes de P5)

**Duração estimada:** 1 sprint (5–7 dias). **Itens:** M01–M14, M29, M30, M40.

### Escopo

1. Campanha exige marcos industriais (M01, M07, M10).
2. Núcleo Estelar movido para o Fabricador Mestre e textos corrigidos (M02, M09, M11).
3. Orientação da Vesper e `PROGRESSAO.md` reescritas (M03).
4. Quatro comentários defasados corrigidos (M04).
5. Elementos órfãos e recursos 294–299 ganham destino (M05, M06).
6. HUD de perigos, dose e marcador de morte (M29, M30, M40).
7. Aviso persistente de erro de save (M08).

### Critérios de aceite

- [ ] `campaign_requires_industrial_milestones` passa e falha se algum requisito for removido.
- [ ] Nenhuma diretriz de campanha cita uma estação inexistente.
- [ ] `grep` por `0,5 m`, `10 chunks` e `Forja de Precisão` em código/doc retorna zero ocorrências não históricas.
- [ ] Todos os 41 elementos aparecem em algum tooltip com origem ou uso.
- [ ] Um jogador novo consegue ver os cinco perigos e a dose sem abrir o inventário.
- [ ] `cargo test` continua com 0 falhas e `universes_before_v8_are_frozen` intacto.
- [ ] Nenhum arquivo em `D:\aether_engine\saves\` foi modificado pelos testes.

### Riscos

| Risco | Mitigação |
|---|---|
| Mudar a receita do Núcleo quebre um save em andamento | Manter item 570 existente; só mudar a estação exigida e o texto, com fallback via `#[serde(default)]` |
| Novo requisito de campanha frustre quem já avançou | `current_stage` é derivado de progression acumulada; nada é rebaixado |
| HUD poluído | Uma linha de telemetria colapsável, desligável em Preferências |

## 9.3 P5 — Ferramentas Mark I–VI e drone

**Duração estimada:** 2–3 semanas. **Itens:** M37–M39, M41, M42, mais o conteúdo novo abaixo.

### O que entregar

| Ferramenta | Mark | Efeito novo (não só número) |
|---|---|---|
| Picareta | I–VI | Revela veios num raio crescente no geoscan |
| Pá | I–VI | Cava 3×3 a partir do Mark III |
| Machado | I–VI | Derruba a árvore inteira a partir do Mark IV |
| Espada | I–VI | Aparo com janela maior e custo de estamina menor |
| Lança | I–VI | Empurrão que interrompe ataque a partir do Mark III |
| Drone auxiliar | I–IV | Coleta automática de drops; Mk II ilumina; Mk III carrega; Mk IV analisa |

**Regra de ouro:** o drone é a parte que muda o loop. Ferramentas que só aumentam dano são uma tabela de números; o drone dá ao jogador um motivo para voltar ao lugar onde esteve.

### Critérios de aceite

- [ ] Seis níveis por ferramenta, com IDs novos e nomes próprios, sem remover 500–523.
- [ ] Cada Mark tem pelo menos um efeito verificável por teste.
- [ ] O drone obedece a um limite de distância e não coletar itens de baú ou de outro jogador.
- [ ] O drone não é salvo como entidade hostil; nada hostil entra no save (contrato atual).
- [ ] Ferramentas antigas continuam funcionando e reparáveis.
- [ ] `cargo test` sem falhas; nenhuma mudança em `star_system.rs` que afete v0–v7.

### Riscos

- **Inflação de catalogação:** 36 ferramentas novas agravam o problema de 36 slots. Mitigação: efeitos por Mark, não itens separados por Mark — usar durabilidade e atualização do mesmo item.
- **Drone trivializar a coleta:** limite de alcance e bateria; o jogador precisa recarregar na nave.

## 9.4 P6 — A nave viva

**Duração estimada:** 3–4 semanas. **Itens:** M19, M20, M43–M47, M45.

### O que entregar

| Módulo | Função | Bancada de origem |
|---|---|---|
| **Oficina** | Montagem + Forja a bordo | Fabricador Mestre |
| **Laboratório** | Química + Eletrônica a bordo | Fabricador Mestre |
| **Enfermaria** | Cura passiva e antitoxinas | Estação de Trajes |
| **Estufa** | Cultivo com luz artificial | Bancada de Montagem |
| **Depósito** | 40 slots virtuais na nave | Fabricador Mestre |

### Critérios de aceite

- [ ] Cada módulo é um bloco grande colocado numa das três salas vazias.
- [ ] A nave persiste os módulos no `MothershipSave` e sobrevive a saída/recarregamento.
- [ ] Um jogador consegue fabricar um traje Mark I sem pousar, **se tiver os materiais a bordo**.
- [ ] O depósito não pode ser acessado de outro planeta; exige estar na nave.
- [ ] Salas vazias continuam vazias em saves antigos; nenhum módulo é injetado retroativamente.
- [ ] Teste `mothership_ron_roundtrip_preserves_grid_and_nav` estendido para módulos.

### Riscos

- **Quebrar saves:** o `MothershipSave` já usa `#[serde(default)]`; novos campos devem seguir o padrão.
- **Casco ficar apertado:** salas de 3×3 m já comportam um módulo; não é preciso aumentar o casco de 37×9×61.
- **Perder o gargalo de superfície:** manter recursos exclusivos e elementos só mineráveis em planetas.

## 9.5 P7 — O final e o modo livre

**Duração estimada:** 1–2 semanas. **Itens:** M28, M49, M50, M51.

### O que entregar

1. Instalação do Núcleo Estelar na ponte (um bloco de objetivo).
2. Alinhamento do transponder com câmera cinematográfica de 60–90 s.
3. Salto final à órbita terrestre com a Estação Meridiano no horizonte.
4. Créditos com o registro 18 e o ano 6700.
5. Modo livre com marcador “Campanha concluída” e diário de viagem.

### Critérios de aceite

- [ ] A sequência é pulável com Esc e não bloqueia o save.
- [ ] O jogador pode continuar jogando depois dos créditos, com inventário e nave intactos.
- [ ] A música 20 (“O Chamado da Terra”) toca na sequência final.
- [ ] Nenhuma mudança de geração: a Terra é uma cena, não um novo planeta no gerador.
- [ ] Teste de campanha cobre o epílogo com os marcos industriais.

### Riscos

- **Expectativa de “ir à Terra” de verdade:** o texto deve ser claro de que é um retorno simbólico na beta; não prometer sistema jogável.
- **Custo de câmera:** reutilizar a câmera orbital existente, sem sistema de cutscene novo.

## 9.6 Ordem recomendada de execução

```
Semana 1   P4.5 (M01–M14) + HUD (M29, M30, M40)
Semana 2   M15–M19 (primeira hora e mochila) + benchmark (M61)
Semana 3   M20, M43, M44 (nave) + M53, M54, M56 (acessibilidade/áudio)
Semana 4   P5 (ferramentas Mark e drone)
Semana 5   P5 (fechamento e testes) + P6 início
Semana 6   P6 (módulos e depósito)
Semana 7   P7 (final) + revisão de documentação (M70)
Semana 8   Estabilização: 0 falhas, benchmarks publicados, pacote beta novo
```

**Se o projeto tiver só mais uma semana de vida:** fazer P4.5 e parar. É o menor conjunto que transforma o jogo que existe no jogo que promete ser.

## 9.7 O que NÃO fazer

Para proteger o que já funciona, esta auditoria recomenda **não**:

1. **Não** alterar `formation.rs`, `formation_v8.rs` ou as funções de semente das versões 0–7.
2. **Não** escrever em `D:\aether_engine\saves\`, nem em testes.
3. **Não** apagar builds ou diretórios de staging antigos em `dist\`.
4. **Não** adicionar um décimo primeiro tipo de ruína antes de aprofundar uma catedral.
5. **Não** adicionar mundo novo antes de medir o p99 pós-v8.
6. **Não** transformar a campanha em lista de fetch quests; ela é boa justamente por ser derivada da exploração.
7. **Não** converter o drone em combate automatizado; ele é coleta e suporte.
8. **Não** prometer “ir à Terra” como conteúdo jogável na beta.
9. **Não** remover o reparo de ferramentas nem a tolerância a pouso sem traje adequado — são decisões de design corretas.
10. **Não** confundir esta auditoria com código: ela é diagnóstico. Nenhuma linha de jogo foi alterada por ela.

## 9.8 Conclusão

O Jaramelocraft tem um conteúdo muito maior do que a fama de beta sugere: 60.544 linhas de Rust, 140 arquivos, 389 testes, 600 itens, 166 receitas, 60 classes de mundo, 233 biomas, 41 elementos, 20 faixas procedurais, seis capítulos de campanha e um sistema de saves que sobrevive à corrupção. A P4 entregou trajes Mark e cinco perigos. Falta pouco — e o que falta não é mais conteúdo, é **conexão**.

A campanha não usa a progressão. A nave não usa as bancadas. O HUD não mostra os perigos. A documentação não acompanha o código. Quatro comentários mentem sobre números básicos. São quatro costuras mal costuradas numa peça que, no mais, está muito bem feita.

Costure-as primeiro. Depois venham as ferramentas Mark, o drone e a nave viva. O jogo já tem alma; falta acender as ligações.

---

**Fim da parte narrativa.** A partir daqui, os apêndices listam o conteúdo real extraído diretamente do catálogo e do código-fonte, sem interpretação: inventário de módulos, fichas de itens, receitas, classes, biomas, bens, marcas, testes, glossário e documentação original.

---

# APÊNDICE A — INVENTÁRIO DE MÓDULOS

Contagem real sobre `src/`: **140 arquivos Rust, 60.544 linhas**. A tabela abaixo é gerada diretamente do código.

| Linhas | Arquivo |
|---|---|
| 3441 | `src/rendering/window.rs` |
| 3298 | `src/rendering/scene.rs` |
| 1915 | `src/universe/biome.rs` |
| 1774 | `src/universe/ecology.rs` |
| 1291 | `src/game.rs` |
| 1279 | `src/universe/minerals.rs` |
| 1241 | `src/rendering/hud_ui.rs` |
| 1216 | `src/universe/vegetation.rs` |
| 1201 | `src/universe/wonders.rs` |
| 1094 | `src/rendering/blocks_textures.rs` |
| 1086 | `src/universe/geochemistry.rs` |
| 1039 | `src/simulation/biosphere.rs` |
| 1018 | `src/universe/animal_model.rs` |
| 991 | `src/universe/planet.rs` |
| 892 | `src/crafting.rs` |
| 882 | `src/universe/ruins.rs` |
| 866 | `src/voxel/streamer.rs` |
| 842 | `src/rendering/menu_ui.rs` |
| 816 | `src/game/tests.rs` |
| 812 | `src/universe/planet_class.rs` |
| 758 | `src/simulation/enemies.rs` |
| 750 | `src/universe/caves.rs` |
| 735 | `src/universe/plant_genome.rs` |
| 729 | `src/stations.rs` |
| 720 | `src/universe/taxonomy.rs` |
| 699 | `src/audio/soundtrack.rs` |
| 679 | `src/travel.rs` |
| 643 | `src/voxel/block.rs` |
| 626 | `src/fabrication.rs` |
| 623 | `src/inventory.rs` |
| 604 | `src/mothership_store.rs` |
| 589 | `src/rendering/blocks_pixel.rs` |
| 545 | `src/rendering/planet_scanner.rs` |
| 529 | `src/rendering/gpu_particles.rs` |
| 511 | `src/universe/props.rs` |
| 510 | `src/game/movement.rs` |
| 509 | `src/rendering/ship_art.rs` |
| 497 | `src/universe/ground_cover.rs` |
| 489 | `src/rendering/item_icons.rs` |
| 486 | `src/voxel/cubesphere.rs` |
| 483 | `src/audio/mix.rs` |
| 482 | `src/navigation.rs` |
| 477 | `src/simulation/environment.rs` |
| 475 | `src/universe/formation_v8.rs` |
| 452 | `src/universe/species.rs` |
| 444 | `src/rendering/window/mining.rs` |
| 444 | `src/rendering/window/terrain.rs` |
| 443 | `src/universe/hydrology.rs` |
| 424 | `src/audio/mod.rs` |
| 420 | `src/universe/formations.rs` |
| 416 | `src/universe/geology.rs` |
| 402 | `src/rendering/window/session.rs` |
| 376 | `src/rendering/ground_cover.rs` |
| 370 | `src/vesper.rs` |
| 368 | `src/items.rs` |
| 363 | `src/tools.rs` |
| 361 | `src/universe/star_system.rs` |
| 359 | `src/game/world_events.rs` |
| 357 | `src/rendering/nav_ui.rs` |
| 347 | `src/progression.rs` |
| 341 | `src/simulation/livestock.rs` |
| 340 | `src/rendering/blocks_registry.rs` |
| 332 | `src/ssto.rs` |
| 329 | `src/universe/marine.rs` |
| 298 | `src/universe/formation.rs` |
| 295 | `src/rendering/blocks_surface.rs` |
| 292 | `src/rendering/shadow.rs` |
| 283 | `src/universe/landscape.rs` |
| 282 | `src/main.rs` |
| 279 | `src/simulation/villagers.rs` |
| 278 | `src/voxel/chunk.rs` |
| 266 | `src/cuisine.rs` |
| 265 | `src/rendering/minimap.rs` |
| 264 | `src/rendering/rock_blocks.rs` |
| 252 | `src/game/combat.rs` |
| 250 | `src/chat.rs` |
| 250 | `src/rendering/prop_field.rs` |
| 249 | `src/simulation/block_ticks.rs` |
| 245 | `src/voxel/interaction.rs` |
| 245 | `src/voxel/ship_grid.rs` |
| 237 | `src/voxel/storage.rs` |
| 236 | `src/universe/relief_v8.rs` |
| 234 | `src/game/survival.rs` |
| 232 | `src/rendering/sky_profile.rs` |
| 232 | `src/universe/food_plants.rs` |
| 224 | `src/voxel/light.rs` |
| 224 | `src/voxel/mesher.rs` |
| 209 | `src/audio/synth.rs` |
| 209 | `src/simulation/body.rs` |
| 202 | `src/universe/animal_genome.rs` |
| 198 | `src/game/farming.rs` |
| 193 | `src/equipment.rs` |
| 189 | `src/game/actions.rs` |
| 186 | `src/voxel/vertex.rs` |
| 185 | `src/simulation/fluids.rs` |
| 181 | `src/game/fauna.rs` |
| 174 | `src/campaign.rs` |
| 171 | `src/simulation/item_drops.rs` |
| 167 | `src/universe_library.rs` |
| 165 | `src/codices.rs` |
| 163 | `src/game/life.rs` |
| 163 | `src/rendering/crack_overlay.rs` |
| 162 | `src/simulation/signal.rs` |
| 154 | `src/rendering/mesh_arena.rs` |
| 154 | `src/rendering/sky.rs` |
| 151 | `src/rendering/water_depth.rs` |
| 142 | `src/core/save_file.rs` |
| 141 | `src/rendering/terrain_jobs.rs` |
| 134 | `src/voxel/lod.rs` |
| 124 | `src/rendering/journey.rs` |
| 122 | `src/rendering/clouds.rs` |
| 119 | `src/rendering/orbital.rs` |
| 112 | `src/preferences.rs` |
| 109 | `src/session_save.rs` |
| 107 | `src/universe/archives.rs` |
| 98 | `src/rendering/frontend_ship.rs` |
| 90 | `src/rendering/frame_probe.rs` |
| 85 | `src/rendering/frame_capture.rs` |
| 85 | `src/universe/galaxy.rs` |
| 81 | `src/core/clock.rs` |
| 79 | `src/simulation/particles.rs` |
| 74 | `src/voxel/workers.rs` |
| 70 | `src/universe/landmarks.rs` |
| 69 | `src/simulation/nutrition.rs` |
| 69 | `src/universe/liquid.rs` |
| 65 | `src/rendering/pipeline.rs` |
| 60 | `src/core/threads.rs` |
| 53 | `src/core/math.rs` |
| 52 | `src/simulation/climate.rs` |
| 46 | `src/simulation/chemistry.rs` |
| 45 | `src/simulation/physics.rs` |
| 41 | `src/core/player.rs` |
| 34 | `src/core/seed.rs` |
| 33 | `src/rendering/mod.rs` |
| 32 | `src/universe/mod.rs` |
| 16 | `src/rendering/atmosphere.rs` |
| 16 | `src/simulation/mod.rs` |
| 13 | `src/voxel/mod.rs` |
| 8 | `src/core/mod.rs` |
| 2 | `src/core/logger.rs` |

**Leitura:** os 13 módulos com mais de 1.000 linhas concentram renderização, geração de mundo e simulação. Nenhum passa de 3.500.

---

# APÊNDICE B — FICHAS DE ITENS DO CATÁLOGO

**600 entradas** extraídas do catálogo real. Nomes e categorias são os do código; `Produzido por` e `Consumido por` contam receitas cujos ingredientes usam o mesmo nome (famílias genéricas não são expandidas).

#### ITEM 1 — Basalto
- Categoria: Rochas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 2 — Chapa de titanio
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 3 — Aco
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 1

#### ITEM 5 — Ermos Temperados
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 6 — Minerio de carvao
- Categoria: Minerios
- Receitas: produzido em 0 · consumido em 0

#### ITEM 7 — Minerio de cobre
- Categoria: Minerios
- Receitas: produzido em 0 · consumido em 0

#### ITEM 8 — Minerio de estanho
- Categoria: Minerios
- Receitas: produzido em 0 · consumido em 0

#### ITEM 9 — Minerio de ouro
- Categoria: Minerios
- Receitas: produzido em 0 · consumido em 0

#### ITEM 10 — Tundra Congelada
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 11 — Veio de cristal
- Categoria: Minerios
- Receitas: produzido em 0 · consumido em 0

#### ITEM 12 — Deserto Árido
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 13 — Fornalha
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 14 — Bau
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 15 — Semente nativa
- Categoria: Agricultura
- Receitas: produzido em 0 · consumido em 0

#### ITEM 16 — Interruptor
- Categoria: Automacao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 17 — Fio de cobre
- Categoria: Automacao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 18 — Pântano Tóxico
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 19 — Lampada de sinal
- Categoria: Automacao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 20 — Minerio de ferro
- Categoria: Minerios
- Receitas: produzido em 1 · consumido em 0

#### ITEM 21 — Piche criogenico
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 22 — Regolito ferrico
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 23 — Gelo criogenico
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 24 — Rocha vulcanica
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 25 — Basalto estufado
- Categoria: Substratos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 26 — Sedimento
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 27 — Casca irradiada
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 28 — Micelio compacto
- Categoria: Substratos
- Receitas: produzido em 1 · consumido em 0

#### ITEM 29 — Funil
- Categoria: Automacao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 30 — Lagos de Metano-Etano
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 31 — Dunas de Tolinas
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 32 — Florestas de Polímeros Orgânicos
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 33 — Planícies de Asfalto e Betume
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 34 — Cânions Vitrificados
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 35 — Pântanos de Acetileno
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 36 — Planaltos de Grafite
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 37 — Vales de Nafta Líquida
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 38 — Geysers de Amônia
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 39 — Neblinas Fotoquímicas
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 40 — Desertos de Poeira Magnética
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 41 — Planícies de Escória Fundida
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 42 — Montanhas de Magnetita
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 43 — Vales de Aço Meteorítico
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 44 — Lagos de Ligas Fundidas
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 45 — Planaltos de Pirita
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 46 — Desfiladeiros de Níquel
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 47 — Escórias de Cobalto e Platina
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 48 — Tubos de Lava Metálica
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 49 — Zonas de Sinterização Térmica
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 50 — Plataformas Geladas Fissuradas
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 51 — Fontes Hidrotermais Abissais
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 52 — Salmouras Hiperínas
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 53 — Cúpulas de Clatratos
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 54 — Gelo Antigo Azul
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 55 — Margens de Criovulcões
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 56 — Vales de Enxofre Submarino
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 57 — Zonas de Maré Extrema
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 58 — Lagos Subglaciais Luminescentes
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 59 — Gelo Seco Polar
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 60 — Mares de Lava Ativa
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 61 — Planaltos de Tufa Volcânica
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 62 — Picos de Enxofre Cristalino
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 63 — Desertos de Obsidiana
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 64 — Cárstico Ígneo Poroso
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 65 — Basalto Colunar
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 66 — Tempestades Piroclásticas
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 67 — Sublimação de Metais
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 68 — Caldeiras Supervulcânicas
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 69 — Escória Freatomagmática
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 70 — Glaciares de Nitrogênio
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 71 — Planícies de Monóxido de Carbono
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 72 — Dunas de Metano Cristalino
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 73 — Cânions de Gelo de Amônia
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 74 — Campos de Neve de CO₂
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 75 — Clatratos Instáveis
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 76 — Gelo Dopado de Orgânicos
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 77 — Labirintos de Glicóis
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 78 — Encostas de Cianogênio
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 79 — Planícies de Neônio
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 80 — Oásis do Terminador
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 81 — Desertos de Vidro Diurnos
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 82 — Glaciares Eternos Noturnos
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 83 — Cânions de Transição Térmica
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 84 — Condensação Cíclica
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 85 — Rios de Degelo Efêmeros
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 86 — Cordilheiras de Sombra
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 87 — Ciclones Térmicos Globais
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 88 — Mares de Basalto Vitrificado
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 89 — Nevoeiro Ácido Perpétuo
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 90 — Quartzo Ultra-Refinado
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 91 — Salinas Poligonais
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 92 — Desfiladeiros de Arenito
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 93 — Planaltos de Boratos
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 94 — Dunas de Diatomita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 95 — Pavimentos de Cascalho
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 96 — Argila de Contração
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 97 — Sulfato de Magnésio
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 98 — Cânions Calcificados
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 99 — Mares de Cascalho Vulcânico
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 100 — Planícies de CO₂ Supercrítico
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 101 — Cânions de Ácido Sulfúrico
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 102 — Nuvens Flutuantes
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 103 — Chuva de Ácido Fluorídrico
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 104 — Névoa de Enxofre Coloidal
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 105 — Vapor Superaquecido
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 106 — Ar de Alta Viscosidade
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 107 — Descargas Elétricas Globais
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 108 — Aerossóis Pesados
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 109 — Nuvens de Sais Alcalinos
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 110 — Regolito Magnético Ionizado
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 111 — Vales de Corindo
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 112 — Vidro Radiogênico
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 113 — Minérios Radioativos
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 114 — Aço Carbonizado
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 115 — Lagos Ionizados
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 116 — Fissuras de Raios-X
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 117 — Areias de Zircônio
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 118 — Crateras de Fusão Natural
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 119 — Degradação Molecular
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 120 — Cristais Piezoelétricos
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 121 — Pradarias de Silicatos
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 122 — Tapetes de Ferrobactérias
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 123 — Esporos Luminescentes
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 124 — Corais Siliciosos
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 125 — Fibras de Carbono
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 126 — Árvores Metálicas
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 127 — Micélio Geotérmico
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 128 — Tapetes Fototróficos
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 129 — Simbiose Mineral
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 130 — Tronco termal
- Categoria: Vegetacao
- Receitas: produzido em 0 · consumido em 1

#### ITEM 131 — Folhagem
- Categoria: Vegetacao
- Receitas: produzido em 0 · consumido em 0

#### ITEM 132 — Cipo fibroso
- Categoria: Vegetacao
- Receitas: produzido em 0 · consumido em 0

#### ITEM 133 — Musgo
- Categoria: Vegetacao
- Receitas: produzido em 0 · consumido em 0

#### ITEM 134 — Vidro
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 6

#### ITEM 135 — Tabuas
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 7

#### ITEM 136 — Cerca
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 137 — Escada de pedra
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 138 — Porta
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 139 — Bancada de trabalho
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 140 — Floresta de Samambaias Negras
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 141 — Bosque de Micelio Violeta
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 142 — Manguezal de Silica Azul
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 143 — Tundra de Cristais de Amonia
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 144 — Dunas de Vidro Solar
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 145 — Canions de Hematita
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 146 — Agulhas de Obsidiana
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 147 — Estepes de Enxofre Dourado
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 148 — Salinas de Carbonato
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 149 — Pradarias de Liquen Esmeralda
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 150 — Mesas de Cobre Oxidado
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 151 — Fiordes de Gelo Cobalto
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 152 — Pantanos de Turfa Carbonica
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 153 — Jardins de Quartzo Rosa
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 154 — Selva de Cipós Ferruginosos
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 155 — Escarpas de Calcita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 156 — Campos de Geiseres Criogenicos
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 157 — Deserto de Fuligem
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 158 — Savanas de Esporos Dourados
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 159 — Vales de Basalto Lunar
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 160 — Floresta Boreal de Silício
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 161 — Selva Equatorial
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 162 — Deserto de Areia Silicosa
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 163 — Planície Oceânica Temperada
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 164 — Abismo de Água Pesada
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 165 — Arco de Ilhas Vulcânicas
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 166 — Floresta Fúngica Luminescente
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 167 — Selva de Titãs de Carbono
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 168 — Floresta Silicificada
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 169 — Savana Ferromagnética
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 170 — Savana de Basalto Vítreo
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 171 — Planalto de Yardangs
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 172 — Planícies de Halita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 173 — Bacia de Metano Criogênico
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 174 — Lençóis de Nitrogênio Sólido
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 175 — Campos de Clatrato de Xenônio
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 176 — Plataformas de Gelo de Argônio
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 177 — Floresta Criogênica de Amônia
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 178 — Margens de Amônia e Água
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 179 — Turfa de Permafrost
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 180 — Cavernas de Nitrogênio Congelado
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 181 — Geleira de Água Pesada
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 182 — Gelo Subsuperficial Pressurizado
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 183 — Penhascos de Basalto Vesicular
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 184 — Cristas de Obsidiana Fundida
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 185 — Fendas de Magma Ativas
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 186 — Fumarolas de Enxofre
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 187 — Cânions de Agulhas de Pirita
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 188 — Crostas de Nitrato de Potássio
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 189 — Poças de Lama Ácida
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 190 — Bacia de Ácido Clorídrico
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 191 — Vales de Cálices de Fluorita
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 192 — Manguezal Corrosivo
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 193 — Plataforma de Nuvens Sulfúricas
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 194 — Planalto de Escória de Chumbo e Zinco
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 195 — Poeira Anortosítica Lunar
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 196 — Terras Altas de Brecha Craterada
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 197 — Bacia de Vidro Fundido
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 198 — Agulhas de Kamacita e Taenita
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 199 — Bacia de Quartzo Chocado
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 200 — Crateras de Níquel Nativo
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 201 — Mar de Poeira Hiperfina
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 202 — Campos de Aglutinados
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 203 — Dunas de Areia de Monazita
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 204 — Cristas de Minério de Torita
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 205 — Fungos Melânicos Radiotróficos
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 206 — Plataforma de Prismas de Quartzo
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 207 — Colunas de Ferro-Quartzo
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 208 — Floresta de Samambaias de Vidro
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 209 — Monólitos de Silício Púrpura
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 210 — Planície de Cristais de Fase
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 211 — Xisto de Folhas de Grafeno
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 212 — Selva de Nanotubos de Carbono
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 213 — Ermos de Pó de Diamante
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 214 — Agulhas de Tremonhas de Bismuto
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 215 — Matriz de Chumbo e Bismuto
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 216 — Campos de Detritos de Escória
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 217 — Poços de Piche de Asfalteno
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 218 — Colinas de Xisto de Querogênio
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 219 — Faixa do Crepúsculo Perpétuo
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 220 — Muralha de Gelo Glacial
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 221 — Obsidiana Calcinada pelo Sol
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 222 — Pântano de Esmectita Clorada
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 223 — Campos de Cristais de Fluorita
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 224 — Vale Halogenado
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 225 — Planícies de Nódulos de Manganês
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 226 — Leito de Argila Pelágica
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 227 — Agulhas de Fluorita
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 228 — Matriz de Fosforita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 229 — Cavernas-Lanterna Bioluminescentes
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 230 — Penhascos de Titanaugita
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 231 — Crosta de Chumbo e Zinco
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 232 — Inclusões de Cobre Nativo
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 233 — Pântano de Zeólita Porosa
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 234 — Afloramentos de Chabazita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 235 — Campos de Hidroesponjas
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 236 — Planícies de Lâminas de Obsidiana
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 237 — Dunas de Cinza e Pomes
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 238 — Ermos de Cactos de Estilhaço
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 239 — Agulhas Cársticas de Fosforita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 240 — Lodo Organofosforado
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 241 — Floresta Bioluminescente
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 242 — Mar de Pedra-Pomes Flutuante
- Categoria: mundos oceânicos e subglaciais
- Receitas: produzido em 0 · consumido em 0

#### ITEM 243 — Fendas Hidrotermais de Basalto
- Categoria: mundos de lava
- Receitas: produzido em 0 · consumido em 0

#### ITEM 244 — Praia Radioativa de Tório
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 245 — Penhascos do Embasamento Granítico
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 246 — Planície de Juncos de Tório
- Categoria: mundos de radiação extrema
- Receitas: produzido em 0 · consumido em 0

#### ITEM 247 — Planícies de Cristais de Kernita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 248 — Deserto de Sal de Borato
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 249 — Camadas de Caliche e Nitrato
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 250 — Cristas de Olivina Serpentinizada
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 251 — Penhascos de Peridotito
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 252 — Planícies de Musgo Magnesiano
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 253 — Yardangs de Loess Endurecido
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 254 — Planícies de Juncos Assobiantes
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 255 — Dunas de Sal de Kieserita
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 256 — Cristas de Xisto Azul
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 257 — Penhascos Metamórficos de Jadeíta
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 258 — Planícies de Alta Pressão
- Categoria: atmosferas densas/supercríticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 259 — Colinas de Pó de Buckyball
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 260 — Planícies de Lubrificante de Fulereno
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 261 — Plataforma de Gelo de Formaldeído
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 262 — Lodo de Hidrocarbonetos
- Categoria: mundos de hidrocarbonetos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 263 — Cavernas de Formaldeído Criogênico
- Categoria: mundos de gelo criogênico
- Receitas: produzido em 0 · consumido em 0

#### ITEM 264 — Cristas de Veios de Electrum
- Categoria: mundos metálicos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 265 — Placeres de Ouro e Quartzo
- Categoria: mundos hiper-áridos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 266 — Picos de Eclogito de Granada
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 267 — Vales Verdes de Onfacita
- Categoria: biosferas exóticas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 268 — Crosta de Dunito
- Categoria: mundos com acoplamento de maré
- Receitas: produzido em 0 · consumido em 0

#### ITEM 269 — Lanterna de Fósforo
- Categoria: Luz
- Receitas: produzido em 1 · consumido em 0

#### ITEM 278 — Granito
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 279 — Gnaisse
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 280 — Xisto
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 281 — Xisto azul
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 282 — Arenito
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 283 — Folhelho
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 284 — Calcário
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 285 — Mármore
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 286 — Halita
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 287 — Gipsita
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 288 — Riolito
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 289 — Andesito
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 290 — Anortosito
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 291 — Peridotito
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 292 — Enxofre
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 293 — Tolina
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 294 — Quartzo prismático
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 295 — Silício púrpura
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 296 — Fluorita luminosa
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 297 — Bismuto iridescente
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 298 — Vidro de impacto radioativo
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 299 — Nódulo de manganês
- Categoria: Rochas
- Receitas: produzido em 0 · consumido em 0

#### ITEM 300 — Capacete de suporte vital
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 301 — Traje termorregulado
- Categoria: Traje
- Receitas: produzido em 0 · consumido em 0

#### ITEM 302 — Exo-pernas de carga
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 303 — Botas magnéticas
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 304 — Jetpack de manobra
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 305 — Módulo Cryo-Thermal
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 306 — Escudo anti-radiação
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 307 — Scanner geofísico
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 308 — Gerador de fusão
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 310 — Hidrogênio (H)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 311 — Hélio (He)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 312 — Lítio (Li)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 313 — Boro (B)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 3

#### ITEM 314 — Carbono (C)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 3

#### ITEM 315 — Flúor (F)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 316 — Sódio (Na)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 317 — Magnésio (Mg)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 318 — Alumínio (Al)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 8

#### ITEM 319 — Silício (Si)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 5

#### ITEM 320 — Fósforo (P)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 321 — Enxofre (S)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 322 — Cloro (Cl)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 323 — Potássio (K)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 324 — Cálcio (Ca)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 325 — Titânio (Ti)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 5

#### ITEM 326 — Vanádio (V)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 327 — Cromo (Cr)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 328 — Manganês (Mn)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 329 — Ferro (Fe)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 8

#### ITEM 330 — Cobalto (Co)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 331 — Níquel (Ni)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 5

#### ITEM 332 — Cobre (Cu)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 7

#### ITEM 333 — Zinco (Zn)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 334 — Zircônio (Zr)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 335 — Nióbio (Nb)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 336 — Molibdênio (Mo)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 337 — Paládio (Pd)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 338 — Prata (Ag)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 339 — Estanho (Sn)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 340 — Neodímio (Nd)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 341 — Tungstênio (W)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 342 — Ósmio (Os)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 343 — Irídio (Ir)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 344 — Platina (Pt)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 345 — Ouro (Au)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 346 — Chumbo (Pb)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 347 — Bismuto (Bi)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 348 — Tório (Th)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 349 — Urânio (U)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 350 — Ródio (Rh)
- Categoria: Elementos
- Receitas: produzido em 0 · consumido em 1

#### ITEM 360 — Filamento polimérico
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 7

#### ITEM 361 — Carcaça de ferramenta
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 9

#### ITEM 362 — Bobina de fio de cobre
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 5

#### ITEM 363 — Célula de bateria simples
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 364 — Estrutura de bancada de campo
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 2

#### ITEM 365 — Carcaça de alumínio leve
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 1

#### ITEM 366 — Placa de circuito de baixa tensão
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 7

#### ITEM 367 — Bateria de íon-lítio
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 4

#### ITEM 368 — Válvulas e tubos selados
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 9

#### ITEM 369 — Módulo de bancada
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 2

#### ITEM 370 — Chassi estrutural de liga
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 7

#### ITEM 371 — Motor elétrico de torque médio
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 2

#### ITEM 372 — Sensor espectrográfico
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 4

#### ITEM 373 — Filamento de alta resistência térmica
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 4

#### ITEM 374 — Bobina supercondutora
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 3

#### ITEM 375 — Câmara de reação de alta temperatura
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 2

#### ITEM 376 — Núcleo de energia de alta densidade
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 5

#### ITEM 377 — Módulo pressurizado
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 3

#### ITEM 378 — Cabeçote de sinterização Mk II
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 379 — Cabeçote de precisão Mk III
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 380 — Cabeçote de deposição Mk IV
- Categoria: Componentes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 381 — Liga de alumínio-magnésio
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 3

#### ITEM 382 — Resina epóxi
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 4

#### ITEM 383 — Ácido sulfúrico
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 0

#### ITEM 384 — Aço inoxidável
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 8

#### ITEM 385 — Liga de titânio
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 8

#### ITEM 386 — Cerâmica refratária
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 3

#### ITEM 387 — Superliga de níquel-cromo-titânio
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 4

#### ITEM 388 — Compósito de fibra de carbono
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 3

#### ITEM 389 — Ímã permanente de neodímio
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 2

#### ITEM 390 — Vidro óptico especial
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 0

#### ITEM 391 — Liga supercondutora
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 2

#### ITEM 392 — Blindagem antirradiação
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 2

#### ITEM 393 — Combustível de alta energia
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 0

#### ITEM 394 — Circuito de alta precisão
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 1

#### ITEM 395 — Superliga de platinoides
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 1

#### ITEM 396 — Compósito exótico
- Categoria: Materiais
- Receitas: produzido em 1 · consumido em 1

#### ITEM 400 — Fibra vegetal
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 5

#### ITEM 401 — Resina polimérica
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 1

#### ITEM 402 — Esporos luminosos
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 1

#### ITEM 403 — Fragmento de cristal
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 2

#### ITEM 404 — Sucata metálica natural
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 0

#### ITEM 405 — Lasca de gelo
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 0

#### ITEM 406 — Escória mineral
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 0

#### ITEM 407 — Isótopo cristalizado
- Categoria: Coleta
- Receitas: produzido em 0 · consumido em 1

#### ITEM 410 — Macacão de Sobrevivência Leve (EVA-0)
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 411 — Traje de Explorador Climático (Mark I)
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 412 — Traje de Reconhecimento Avançado (Mark II)
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 413 — Traje Ambiental de Expedição (Mark III)
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 414 — Exotraje de Assalto e Radiação (Mark IV)
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 415 — Traje Guardião da Diáspora (Mark V)
- Categoria: Traje
- Receitas: produzido em 1 · consumido em 0

#### ITEM 500 — Picareta de pedra
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 501 — Pá de pedra
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 502 — Machado de pedra
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 503 — Espada de pedra
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 504 — Disparador de energia
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 505 — Picareta de bronze
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 506 — Pá de bronze
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 507 — Machado de bronze
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 508 — Espada de bronze
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 509 — Lança de pedra
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 510 — Picareta de aço
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 511 — Pá de aço
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 512 — Machado de aço
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 513 — Espada de aço
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 514 — Lança de aço
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 520 — Picareta de cristal
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 521 — Pá de cristal
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 522 — Machado de cristal
- Categoria: Ferramentas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 523 — Espada de cristal
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 524 — Escudo compósito
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 530 — Carvão
- Categoria: Recursos
- Receitas: produzido em 0 · consumido em 2

#### ITEM 531 — Cobre bruto
- Categoria: Recursos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 532 — Estanho bruto
- Categoria: Recursos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 533 — Ouro bruto
- Categoria: Recursos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 534 — Ferro bruto
- Categoria: Recursos
- Receitas: produzido em 0 · consumido em 0

#### ITEM 535 — Cristal lapidável
- Categoria: Recursos
- Receitas: produzido em 1 · consumido em 5

#### ITEM 540 — Lingote de aço
- Categoria: Lingotes
- Receitas: produzido em 0 · consumido em 3

#### ITEM 541 — Lingote de cobre
- Categoria: Lingotes
- Receitas: produzido em 0 · consumido em 6

#### ITEM 542 — Lingote de estanho
- Categoria: Lingotes
- Receitas: produzido em 0 · consumido em 2

#### ITEM 543 — Lingote de ouro
- Categoria: Lingotes
- Receitas: produzido em 0 · consumido em 2

#### ITEM 544 — Lingote de bronze
- Categoria: Lingotes
- Receitas: produzido em 1 · consumido em 6

#### ITEM 550 — Fruto nativo
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 551 — Cogumelo comestível
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 552 — Fruto assado
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 553 — Ração de bordo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 556 — Leite nativo
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 557 — Carne crua
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 558 — Carne assada
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 559 — Célula de energia
- Categoria: Armas
- Receitas: produzido em 1 · consumido em 0

#### ITEM 560 — Estimulante
- Categoria: Poções
- Receitas: produzido em 1 · consumido em 0

#### ITEM 561 — Foco
- Categoria: Poções
- Receitas: produzido em 1 · consumido em 0

#### ITEM 562 — Antitóxico
- Categoria: Poções
- Receitas: produzido em 1 · consumido em 0

#### ITEM 563 — Água destilada
- Categoria: Recursos
- Receitas: produzido em 0 · consumido em 11

#### ITEM 564 — Cilindro de O₂
- Categoria: Sobrevivência
- Receitas: produzido em 0 · consumido em 0

#### ITEM 565 — Célula de eletrólise
- Categoria: Sobrevivência
- Receitas: produzido em 1 · consumido em 0

#### ITEM 566 — Kit médico de campo
- Categoria: Sobrevivência
- Receitas: produzido em 2 · consumido em 0

#### ITEM 567 — Ovo assado
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 568 — Célula de radioisótopo
- Categoria: Sobrevivência
- Receitas: produzido em 1 · consumido em 0

#### ITEM 569 — Ovo nativo
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 570 — Núcleo Estelar
- Categoria: Objetivo
- Receitas: produzido em 1 · consumido em 0

#### ITEM 580 — Semente · Triticum · ancestral
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 581 — Semente · Sorghum · ancestral
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 582 — Semente · Rubus · ancestral
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 583 — Semente · Vaccinium · ancestral
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 584 — Semente · Malus · ancestral
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 585 — Semente · Prunus · ancestral
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 590 — Trigo
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 591 — Sorgo
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 592 — Amora
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 593 — Mirtilo
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 594 — Maçã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 595 — Ameixa
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 9

#### ITEM 596 — Pão
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 600 — Pão misto de trigo com sorgo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 601 — Torta de trigo com amora
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 602 — Torta de trigo com mirtilo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 603 — Torta de trigo com maçã
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 604 — Torta de trigo com ameixa
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 605 — Empadão de trigo com carne
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 606 — Panqueca de trigo com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 607 — Risoto de trigo com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 608 — Mingau de trigo com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 609 — Torta de sorgo com amora
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 610 — Torta de sorgo com mirtilo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 611 — Torta de sorgo com maçã
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 612 — Torta de sorgo com ameixa
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 613 — Empadão de sorgo com carne
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 614 — Panqueca de sorgo com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 615 — Risoto de sorgo com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 616 — Mingau de sorgo com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 617 — Compota de amora com mirtilo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 618 — Compota de amora com maçã
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 619 — Compota de amora com ameixa
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 620 — Carne glaceada de amora com carne
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 621 — Iogurte de amora com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 622 — Salteado de amora com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 623 — Suco de amora com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 624 — Compota de mirtilo com maçã
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 625 — Compota de mirtilo com ameixa
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 626 — Carne glaceada de mirtilo com carne
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 627 — Iogurte de mirtilo com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 628 — Salteado de mirtilo com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 629 — Suco de mirtilo com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 630 — Compota de maçã com ameixa
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 631 — Carne glaceada de maçã com carne
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 632 — Iogurte de maçã com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 633 — Salteado de maçã com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 634 — Suco de maçã com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 635 — Carne glaceada de ameixa com carne
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 636 — Iogurte de ameixa com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 637 — Salteado de ameixa com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 638 — Suco de ameixa com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 639 — Fricassê de carne com leite
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 640 — Guisado de carne com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 641 — Caldo de carne com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 642 — Creme de leite com cogumelo
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 643 — Suco de leite com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 644 — Sopa de cogumelo com água
- Categoria: Comida
- Receitas: produzido em 1 · consumido em 0

#### ITEM 700 — Semente · Triticum · precoce
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 701 — Semente · Sorghum · precoce
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 702 — Semente · Rubus · precoce
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 703 — Semente · Vaccinium · precoce
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 704 — Semente · Malus · precoce
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 705 — Semente · Prunus · precoce
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 706 — Semente · Triticum · alpina
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 707 — Semente · Sorghum · alpina
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 708 — Semente · Rubus · alpina
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 709 — Semente · Vaccinium · alpina
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 710 — Semente · Malus · alpina
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 711 — Semente · Prunus · alpina
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 712 — Semente · Triticum · estival
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 713 — Semente · Sorghum · estival
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 714 — Semente · Rubus · estival
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 715 — Semente · Vaccinium · estival
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 716 — Semente · Malus · estival
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 717 — Semente · Prunus · estival
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 718 — Semente · Triticum · de várzea
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 719 — Semente · Sorghum · de várzea
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 720 — Semente · Rubus · de várzea
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 721 — Semente · Vaccinium · de várzea
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 722 — Semente · Malus · de várzea
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 723 — Semente · Prunus · de várzea
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 724 — Semente · Triticum · anã
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 725 — Semente · Sorghum · anã
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 726 — Semente · Rubus · anã
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 727 — Semente · Vaccinium · anã
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 728 — Semente · Malus · anã
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 729 — Semente · Prunus · anã
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 730 — Semente · Triticum · rubra
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 731 — Semente · Sorghum · rubra
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 732 — Semente · Rubus · rubra
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 733 — Semente · Vaccinium · rubra
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 734 — Semente · Malus · rubra
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 735 — Semente · Prunus · rubra
- Categoria: Cultivo
- Receitas: produzido em 0 · consumido em 0

#### ITEM 750 — Trigo · precoce
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 751 — Sorgo · precoce
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 752 — Amora · precoce
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 753 — Mirtilo · precoce
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 754 — Maçã · precoce
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 755 — Ameixa · precoce
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 756 — Trigo · alpina
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 757 — Sorgo · alpina
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 758 — Amora · alpina
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 759 — Mirtilo · alpina
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 760 — Maçã · alpina
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 761 — Ameixa · alpina
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 762 — Trigo · estival
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 763 — Sorgo · estival
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 764 — Amora · estival
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 765 — Mirtilo · estival
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 766 — Maçã · estival
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 767 — Ameixa · estival
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 768 — Trigo · de várzea
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 769 — Sorgo · de várzea
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 770 — Amora · de várzea
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 771 — Mirtilo · de várzea
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 772 — Maçã · de várzea
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 773 — Ameixa · de várzea
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 774 — Trigo · anã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 775 — Sorgo · anã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 776 — Amora · anã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 777 — Mirtilo · anã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 778 — Maçã · anã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 779 — Ameixa · anã
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 780 — Trigo · rubra
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 781 — Sorgo · rubra
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 782 — Amora · rubra
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 783 — Mirtilo · rubra
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 784 — Maçã · rubra
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 785 — Ameixa · rubra
- Categoria: Comida
- Receitas: produzido em 0 · consumido em 0

#### ITEM 800 — Forja de precisão
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 801 — Leito de abrigo
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 802 — Biolâmpada de esporos
- Categoria: Luz
- Receitas: produzido em 1 · consumido em 0

#### ITEM 803 — Tecido Miogênico Quimera
- Categoria: Biomassa
- Receitas: produzido em 0 · consumido em 0

#### ITEM 804 — Matriz Óssea Calcificada
- Categoria: Biomassa
- Receitas: produzido em 0 · consumido em 0

#### ITEM 805 — Vitral Litúrgico
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 806 — Bronze Litúrgico
- Categoria: Construcao
- Receitas: produzido em 1 · consumido em 0

#### ITEM 807 — Estante de Códices
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 808 — Âmbar de Seiva Colossal
- Categoria: Luz
- Receitas: produzido em 0 · consumido em 0

#### ITEM 809 — Bancada Química
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 810 — Estação de Trajes e Exoesqueleto
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 811 — Bancada de Eletrônica e Robótica
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 812 — Refinaria Química e de Destilação
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 813 — Fabricador de Superligas e Compósitos
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 814 — Laboratório de Energia e Isótopos
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 815 — Engenharia de Salvamento e Salto
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 816 — Fabricador Mestre de Fronteira
- Categoria: Estacoes
- Receitas: produzido em 1 · consumido em 0

#### ITEM 900 — Códice I · Crônica Antediluviana de Ararat
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 901 — Códice II · Livro de Enoque e os Vigias do Céu
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 902 — Códice III · Eucológio da Catedral Ortodoxa do Exílio
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 903 — Códice IV · Suma das Catedrais Góticas da Diáspora
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 904 — Códice V · Confissão e Sermonário Reformado das Fronteiras
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 905 — Códice VI · Dossiê Arqueológico: Os Templos a Baal-Hadad
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 906 — Códice VII · Tratado dos Cinco Clados Antropogênicos
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 907 — Códice VIII · Relatório Quimera: Árvores Colossais e Mundos de Carne
- Categoria: Livros
- Receitas: produzido em 0 · consumido em 0

#### ITEM 920 — Lâmina de Tubal-Caim
- Categoria: Relíquias
- Receitas: produzido em 0 · consumido em 0

#### ITEM 921 — Tábua de Gofer Antediluviana
- Categoria: Relíquias
- Receitas: produzido em 0 · consumido em 0

#### ITEM 922 — Astrolábio de Enoque
- Categoria: Relíquias
- Receitas: produzido em 0 · consumido em 0

#### ITEM 923 — Ânfora Selada do Maná
- Categoria: Relíquias
- Receitas: produzido em 0 · consumido em 0


---

# APÊNDICE C — RECEITAS REAIS

**166 receitas**. A estação é o código de `Recipe::tier` resolvido pelo nome usado no catálogo.

#### RECEITA 135 — Tabuas
- Estação: Mochila · Quantidade: 4
- Ingredientes: 1× Tronco termal

#### RECEITA 136 — Cerca
- Estação: Mochila · Quantidade: 4
- Ingredientes: 3× Tabuas

#### RECEITA 138 — Porta
- Estação: Mochila · Quantidade: 1
- Ingredientes: 4× Tabuas

#### RECEITA 134 — Vidro
- Estação: Mochila · Quantidade: 2
- Ingredientes: 2× sedimento + 1× carbono

#### RECEITA 137 — Escada de pedra
- Estação: Mochila · Quantidade: 4
- Ingredientes: 3× rocha

#### RECEITA 503 — Espada de pedra
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× rocha

#### RECEITA 565 — Célula de eletrólise
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× Lingote de cobre + 1× Lingote de aço

#### RECEITA 559 — Célula de energia
- Estação: Mochila · Quantidade: 8
- Ingredientes: 1× Carvão + 1× Lingote de cobre

#### RECEITA 16 — Interruptor
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× rocha

#### RECEITA 17 — Fio de cobre
- Estação: Mochila · Quantidade: 8
- Ingredientes: 1× Lingote de cobre

#### RECEITA 19 — Lampada de sinal
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Lingote de cobre + 1× rocha

#### RECEITA 29 — Funil
- Estação: Mochila · Quantidade: 1
- Ingredientes: 3× Lingote de aço

#### RECEITA 560 — Estimulante
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× orgânico + 1× Carvão

#### RECEITA 561 — Foco
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× orgânico + 1× Lingote de ouro

#### RECEITA 562 — Antitóxico
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× orgânico + 1× Lingote de estanho

#### RECEITA 570 — Núcleo Estelar
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 8× Lingote de ouro + 8× Cristal lapidável + 16× Lingote de bronze

#### RECEITA 500 — Picareta de pedra
- Estação: Mochila · Quantidade: 1
- Ingredientes: 3× rocha

#### RECEITA 501 — Pá de pedra
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× rocha

#### RECEITA 502 — Machado de pedra
- Estação: Mochila · Quantidade: 1
- Ingredientes: 3× rocha

#### RECEITA 13 — Fornalha
- Estação: Mochila · Quantidade: 1
- Ingredientes: 8× rocha

#### RECEITA 14 — Bau
- Estação: Mochila · Quantidade: 1
- Ingredientes: 6× rocha

#### RECEITA 544 — Lingote de bronze
- Estação: Mochila · Quantidade: 4
- Ingredientes: 3× Lingote de cobre + 1× Lingote de estanho

#### RECEITA 553 — Ração de bordo
- Estação: Mochila · Quantidade: 2
- Ingredientes: 2× orgânico

#### RECEITA 269 — Lanterna de Fósforo
- Estação: Mochila · Quantidade: 4
- Ingredientes: 1× rocha + 1× orgânico

#### RECEITA 26 — Sedimento
- Estação: Mochila · Quantidade: 2
- Ingredientes: 3× sedimento

#### RECEITA 1 — Basalto
- Estação: Mochila · Quantidade: 2
- Ingredientes: 3× rocha

#### RECEITA 23 — Gelo criogenico
- Estação: Mochila · Quantidade: 2
- Ingredientes: 3× gelo

#### RECEITA 28 — Micelio compacto
- Estação: Mochila · Quantidade: 2
- Ingredientes: 3× orgânico

#### RECEITA 21 — Piche criogenico
- Estação: Mochila · Quantidade: 2
- Ingredientes: 3× carbono

#### RECEITA 27 — Casca irradiada
- Estação: Mochila · Quantidade: 2
- Ingredientes: 3× radioativo

#### RECEITA 22 — Regolito ferrico
- Estação: Mochila · Quantidade: 2
- Ingredientes: 2× metal + 1× sedimento

#### RECEITA 24 — Rocha vulcanica
- Estação: Mochila · Quantidade: 2
- Ingredientes: 2× rocha (fusão ≥ 1200 K) + 1× carbono

#### RECEITA 20 — Minerio de ferro
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 4× metal (dureza ≥ 3.0)

#### RECEITA 3 — Aco
- Estação: Bancada de Montagem · Quantidade: 2
- Ingredientes: 2× metal (dureza ≥ 5.0) + 1× carbono

#### RECEITA 2 — Chapa de titanio
- Estação: Bancada de Montagem · Quantidade: 2
- Ingredientes: 3× metal (dureza ≥ 6.0) (fusão ≥ 1400 K) + 1× rocha

#### RECEITA 805 — Vitral Litúrgico
- Estação: Mochila · Quantidade: 2
- Ingredientes: 2× Vidro + 1× Fragmento de cristal

#### RECEITA 806 — Bronze Litúrgico
- Estação: Bancada de Montagem · Quantidade: 2
- Ingredientes: 2× Lingote de bronze + 1× rocha

#### RECEITA 807 — Estante de Códices
- Estação: Mochila · Quantidade: 1
- Ingredientes: 4× Tabuas + 2× Fibra vegetal

#### RECEITA 509 — Lança de pedra
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× rocha + 2× Tabuas

#### RECEITA 801 — Leito de abrigo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 3× Tabuas + 3× Fibra vegetal

#### RECEITA 802 — Biolâmpada de esporos
- Estação: Mochila · Quantidade: 2
- Ingredientes: 2× Esporos luminosos + 1× Vidro

#### RECEITA 566 — Kit médico de campo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 2× Fibra vegetal + 1× Água destilada

#### RECEITA 566 — Kit médico de campo
- Estação: Mochila · Quantidade: 2
- Ingredientes: 1× Resina polimérica + 1× Fibra vegetal

#### RECEITA 568 — Célula de radioisótopo
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 2× Isótopo cristalizado + 1× Lingote de cobre

#### RECEITA 535 — Cristal lapidável
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 4× Fragmento de cristal

#### RECEITA 360 — Filamento polimérico
- Estação: Impressora 3D Fab-Core Mk I (nave-mãe) · Quantidade: 4
- Ingredientes: 2× Carbono (C) + 1× orgânico

#### RECEITA 361 — Carcaça de ferramenta
- Estação: Impressora 3D Fab-Core Mk I (nave-mãe) · Quantidade: 1
- Ingredientes: 1× Filamento polimérico + 2× Ferro (Fe)

#### RECEITA 362 — Bobina de fio de cobre
- Estação: Impressora 3D Fab-Core Mk I (nave-mãe) · Quantidade: 2
- Ingredientes: 2× Cobre (Cu)

#### RECEITA 363 — Célula de bateria simples
- Estação: Impressora 3D Fab-Core Mk I (nave-mãe) · Quantidade: 1
- Ingredientes: 1× Ferro (Fe) + 1× Cobre (Cu) + 1× Enxofre (S)

#### RECEITA 364 — Estrutura de bancada de campo
- Estação: Impressora 3D Fab-Core Mk I (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Filamento polimérico + 3× Ferro (Fe)

#### RECEITA 378 — Cabeçote de sinterização Mk II
- Estação: Impressora 3D Fab-Core Mk I (nave-mãe) · Quantidade: 1
- Ingredientes: 4× Ferro (Fe) + 2× Cobre (Cu) + 2× Silício (Si) + 1× Bobina de fio de cobre

#### RECEITA 365 — Carcaça de alumínio leve
- Estação: Impressora 3D Fab-Core Mk II (nave-mãe) · Quantidade: 1
- Ingredientes: 3× Alumínio (Al)

#### RECEITA 366 — Placa de circuito de baixa tensão
- Estação: Impressora 3D Fab-Core Mk II (nave-mãe) · Quantidade: 1
- Ingredientes: 1× Cobre (Cu) + 1× Silício (Si) + 1× Estanho (Sn)

#### RECEITA 367 — Bateria de íon-lítio
- Estação: Impressora 3D Fab-Core Mk II (nave-mãe) · Quantidade: 1
- Ingredientes: 1× Lítio (Li) + 1× Níquel (Ni) + 1× Cobre (Cu)

#### RECEITA 368 — Válvulas e tubos selados
- Estação: Impressora 3D Fab-Core Mk II (nave-mãe) · Quantidade: 2
- Ingredientes: 1× Filamento polimérico + 1× Alumínio (Al)

#### RECEITA 369 — Módulo de bancada
- Estação: Impressora 3D Fab-Core Mk II (nave-mãe) · Quantidade: 1
- Ingredientes: 1× Placa de circuito de baixa tensão + 1× Válvulas e tubos selados + 2× Alumínio (Al)

#### RECEITA 379 — Cabeçote de precisão Mk III
- Estação: Impressora 3D Fab-Core Mk II (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Titânio (Ti) + 2× Alumínio (Al) + 2× Placa de circuito de baixa tensão + 2× Bobina de fio de cobre

#### RECEITA 370 — Chassi estrutural de liga
- Estação: Impressora 3D Fab-Core Mk III (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Ferro (Fe) + 2× Alumínio (Al) + 1× Titânio (Ti)

#### RECEITA 371 — Motor elétrico de torque médio
- Estação: Impressora 3D Fab-Core Mk III (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Bobina de fio de cobre + 2× Ferro (Fe) + 1× Níquel (Ni)

#### RECEITA 372 — Sensor espectrográfico
- Estação: Impressora 3D Fab-Core Mk III (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Silício (Si) + 1× Cobre (Cu) + 1× Vidro

#### RECEITA 373 — Filamento de alta resistência térmica
- Estação: Impressora 3D Fab-Core Mk III (nave-mãe) · Quantidade: 2
- Ingredientes: 2× Filamento polimérico + 1× Flúor (F)

#### RECEITA 380 — Cabeçote de deposição Mk IV
- Estação: Impressora 3D Fab-Core Mk III (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Tungstênio (W) + 2× Níquel (Ni) + 2× Placa de circuito de baixa tensão + 1× Sensor espectrográfico

#### RECEITA 374 — Bobina supercondutora
- Estação: Impressora 3D Fab-Core Mk IV (nave-mãe) · Quantidade: 1
- Ingredientes: 1× Neodímio (Nd) + 1× Nióbio (Nb) + 2× Cobre (Cu)

#### RECEITA 375 — Câmara de reação de alta temperatura
- Estação: Impressora 3D Fab-Core Mk IV (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Tungstênio (W) + 1× Molibdênio (Mo)

#### RECEITA 376 — Núcleo de energia de alta densidade
- Estação: Impressora 3D Fab-Core Mk IV (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Bateria de íon-lítio + 1× radioativo

#### RECEITA 377 — Módulo pressurizado
- Estação: Impressora 3D Fab-Core Mk IV (nave-mãe) · Quantidade: 1
- Ingredientes: 2× Chassi estrutural de liga + 2× Válvulas e tubos selados + 1× Filamento de alta resistência térmica

#### RECEITA 139 — Bancada de trabalho
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Estrutura de bancada de campo + 2× rocha

#### RECEITA 809 — Bancada Química
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 1× Módulo de bancada + 2× Válvulas e tubos selados + 2× Vidro

#### RECEITA 810 — Estação de Trajes e Exoesqueleto
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 1× Módulo de bancada + 4× Filamento polimérico + 1× Carcaça de ferramenta

#### RECEITA 800 — Forja de precisão
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 2× Estrutura de bancada de campo + 4× Lingote de aço + 1× Carcaça de alumínio leve + 2× Bobina de fio de cobre

#### RECEITA 811 — Bancada de Eletrônica e Robótica
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 3× Placa de circuito de baixa tensão + 1× Motor elétrico de torque médio + 1× Chassi estrutural de liga

#### RECEITA 812 — Refinaria Química e de Destilação
- Estação: Bancada de Eletrônica e Robótica · Quantidade: 1
- Ingredientes: 1× Módulo pressurizado + 4× Válvulas e tubos selados + 2× Filamento de alta resistência térmica + 2× Aço inoxidável

#### RECEITA 813 — Fabricador de Superligas e Compósitos
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 1× Câmara de reação de alta temperatura + 2× Chassi estrutural de liga + 1× Sensor espectrográfico + 2× Cerâmica refratária

#### RECEITA 814 — Laboratório de Energia e Isótopos
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 1
- Ingredientes: 1× Núcleo de energia de alta densidade + 1× Módulo pressurizado + 1× Bobina supercondutora + 2× Superliga de níquel-cromo-titânio

#### RECEITA 815 — Engenharia de Salvamento e Salto
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 1
- Ingredientes: 2× Bobina supercondutora + 2× Sensor espectrográfico + 4× Aco

#### RECEITA 816 — Fabricador Mestre de Fronteira
- Estação: Engenharia de Salvamento e Salto · Quantidade: 1
- Ingredientes: 2× Núcleo de energia de alta densidade + 2× Câmara de reação de alta temperatura + 2× Liga supercondutora + 2× Circuito de alta precisão + 2× Irídio (Ir) + 2× Ósmio (Os)

#### RECEITA 381 — Liga de alumínio-magnésio
- Estação: Bancada Química · Quantidade: 2
- Ingredientes: 2× Alumínio (Al) + 1× Magnésio (Mg)

#### RECEITA 382 — Resina epóxi
- Estação: Bancada Química · Quantidade: 2
- Ingredientes: 2× Carbono (C) + 1× Hidrogênio (H) + 1× Filamento polimérico

#### RECEITA 383 — Ácido sulfúrico
- Estação: Bancada Química · Quantidade: 2
- Ingredientes: 1× Enxofre (S) + 1× Água destilada

#### RECEITA 384 — Aço inoxidável
- Estação: Forja de Ligas · Quantidade: 2
- Ingredientes: 3× Ferro (Fe) + 1× Cromo (Cr) + 1× Níquel (Ni)

#### RECEITA 385 — Liga de titânio
- Estação: Forja de Ligas · Quantidade: 2
- Ingredientes: 3× Titânio (Ti) + 1× Alumínio (Al) + 1× Vanádio (V)

#### RECEITA 386 — Cerâmica refratária
- Estação: Forja de Ligas · Quantidade: 2
- Ingredientes: 1× Zircônio (Zr) + 2× Silício (Si) + 1× Alumínio (Al)

#### RECEITA 387 — Superliga de níquel-cromo-titânio
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 2
- Ingredientes: 2× Níquel (Ni) + 1× Cromo (Cr) + 1× Titânio (Ti) + 1× Cobalto (Co)

#### RECEITA 388 — Compósito de fibra de carbono
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 2
- Ingredientes: 3× Carbono (C) + 1× Resina epóxi

#### RECEITA 389 — Ímã permanente de neodímio
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 2
- Ingredientes: 1× Neodímio (Nd) + 2× Ferro (Fe) + 1× Boro (B)

#### RECEITA 390 — Vidro óptico especial
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 2
- Ingredientes: 2× Silício (Si) + 1× Boro (B) + 1× Vidro

#### RECEITA 391 — Liga supercondutora
- Estação: Laboratório de Energia e Isótopos · Quantidade: 1
- Ingredientes: 2× Nióbio (Nb) + 1× Titânio (Ti)

#### RECEITA 392 — Blindagem antirradiação
- Estação: Laboratório de Energia e Isótopos · Quantidade: 2
- Ingredientes: 3× Chumbo (Pb) + 1× Boro (B)

#### RECEITA 393 — Combustível de alta energia
- Estação: Laboratório de Energia e Isótopos · Quantidade: 1
- Ingredientes: 2× radioativo + 1× Hidrogênio (H)

#### RECEITA 394 — Circuito de alta precisão
- Estação: Engenharia de Salvamento e Salto · Quantidade: 2
- Ingredientes: 2× Placa de circuito de baixa tensão + 1× Ouro (Au) + 1× Paládio (Pd)

#### RECEITA 395 — Superliga de platinoides
- Estação: Fabricador Mestre de Fronteira · Quantidade: 1
- Ingredientes: 1× Platina (Pt) + 1× Irídio (Ir) + 1× Ósmio (Os) + 1× Ródio (Rh)

#### RECEITA 396 — Compósito exótico
- Estação: Fabricador Mestre de Fronteira · Quantidade: 1
- Ingredientes: 1× Superliga de níquel-cromo-titânio + 1× Compósito de fibra de carbono + 1× Ímã permanente de neodímio

#### RECEITA 505 — Picareta de bronze
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 2× Lingote de bronze

#### RECEITA 506 — Pá de bronze
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 1× Lingote de bronze

#### RECEITA 507 — Machado de bronze
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 2× Lingote de bronze

#### RECEITA 508 — Espada de bronze
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 2× Lingote de bronze

#### RECEITA 510 — Picareta de aço
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 2× Aço inoxidável

#### RECEITA 511 — Pá de aço
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 1× Aço inoxidável

#### RECEITA 512 — Machado de aço
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 2× Aço inoxidável

#### RECEITA 513 — Espada de aço
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 1× Carcaça de ferramenta + 2× Aço inoxidável

#### RECEITA 514 — Lança de aço
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 1× Aço inoxidável + 2× Tabuas

#### RECEITA 524 — Escudo compósito
- Estação: Forja de Ligas · Quantidade: 1
- Ingredientes: 2× Aço inoxidável + 2× Tabuas

#### RECEITA 520 — Picareta de cristal
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 1
- Ingredientes: 1× Chassi estrutural de liga + 2× Liga de titânio + 2× Cristal lapidável

#### RECEITA 521 — Pá de cristal
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 1
- Ingredientes: 1× Chassi estrutural de liga + 1× Liga de titânio + 1× Cristal lapidável

#### RECEITA 522 — Machado de cristal
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 1
- Ingredientes: 1× Chassi estrutural de liga + 2× Liga de titânio + 3× Cristal lapidável

#### RECEITA 523 — Espada de cristal
- Estação: Fabricador de Superligas e Compósitos · Quantidade: 1
- Ingredientes: 1× Chassi estrutural de liga + 1× Liga de titânio + 2× Cristal lapidável

#### RECEITA 504 — Disparador de energia
- Estação: Bancada de Eletrônica e Robótica · Quantidade: 1
- Ingredientes: 2× Placa de circuito de baixa tensão + 1× Bateria de íon-lítio + 2× Bobina de fio de cobre + 1× Liga de titânio

#### RECEITA 300 — Capacete de suporte vital
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 2× Liga de alumínio-magnésio + 1× Resina epóxi + 1× Vidro + 1× Válvulas e tubos selados

#### RECEITA 410 — Macacão de Sobrevivência Leve (EVA-0)
- Estação: Bancada de Montagem · Quantidade: 1
- Ingredientes: 3× Filamento polimérico + 4× Fibra vegetal

#### RECEITA 411 — Traje de Explorador Climático (Mark I)
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 3× Liga de alumínio-magnésio + 2× Resina epóxi + 1× Válvulas e tubos selados

#### RECEITA 412 — Traje de Reconhecimento Avançado (Mark II)
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 3× Liga de titânio + 2× Cerâmica refratária + 2× Válvulas e tubos selados + 1× Bateria de íon-lítio

#### RECEITA 413 — Traje Ambiental de Expedição (Mark III)
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 2× Superliga de níquel-cromo-titânio + 2× Compósito de fibra de carbono + 1× Módulo pressurizado + 2× Filamento de alta resistência térmica

#### RECEITA 414 — Exotraje de Assalto e Radiação (Mark IV)
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 3× Blindagem antirradiação + 1× Liga supercondutora + 1× Núcleo de energia de alta densidade + 2× Compósito de fibra de carbono

#### RECEITA 415 — Traje Guardião da Diáspora (Mark V)
- Estação: Fabricador Mestre de Fronteira · Quantidade: 1
- Ingredientes: 2× Superliga de platinoides + 2× Compósito exótico + 1× Núcleo de energia de alta densidade

#### RECEITA 302 — Exo-pernas de carga
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 2× Liga de titânio + 2× Motor elétrico de torque médio

#### RECEITA 303 — Botas magnéticas
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 2× Aço inoxidável + 1× Ímã permanente de neodímio

#### RECEITA 304 — Jetpack de manobra
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 2× Liga de titânio + 2× Bateria de íon-lítio + 2× Válvulas e tubos selados

#### RECEITA 305 — Módulo Cryo-Thermal
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 2× Cerâmica refratária + 2× Válvulas e tubos selados + 2× Filamento de alta resistência térmica

#### RECEITA 306 — Escudo anti-radiação
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 3× Blindagem antirradiação + 1× Resina epóxi

#### RECEITA 307 — Scanner geofísico
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 1× Sensor espectrográfico + 1× Placa de circuito de baixa tensão + 1× Liga de alumínio-magnésio

#### RECEITA 308 — Gerador de fusão
- Estação: Estação de Trajes e Exoesqueleto · Quantidade: 1
- Ingredientes: 1× Núcleo de energia de alta densidade + 1× Bobina supercondutora + 2× Superliga de níquel-cromo-titânio

#### RECEITA 600 — Pão misto de trigo com sorgo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Sorgo

#### RECEITA 601 — Torta de trigo com amora
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Amora

#### RECEITA 602 — Torta de trigo com mirtilo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Mirtilo

#### RECEITA 603 — Torta de trigo com maçã
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Maçã

#### RECEITA 604 — Torta de trigo com ameixa
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Ameixa

#### RECEITA 605 — Empadão de trigo com carne
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Carne assada

#### RECEITA 606 — Panqueca de trigo com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Leite nativo

#### RECEITA 607 — Risoto de trigo com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Cogumelo comestível

#### RECEITA 608 — Mingau de trigo com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Trigo + 1× Água destilada

#### RECEITA 609 — Torta de sorgo com amora
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Amora

#### RECEITA 610 — Torta de sorgo com mirtilo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Mirtilo

#### RECEITA 611 — Torta de sorgo com maçã
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Maçã

#### RECEITA 612 — Torta de sorgo com ameixa
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Ameixa

#### RECEITA 613 — Empadão de sorgo com carne
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Carne assada

#### RECEITA 614 — Panqueca de sorgo com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Leite nativo

#### RECEITA 615 — Risoto de sorgo com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Cogumelo comestível

#### RECEITA 616 — Mingau de sorgo com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Sorgo + 1× Água destilada

#### RECEITA 617 — Compota de amora com mirtilo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Mirtilo

#### RECEITA 618 — Compota de amora com maçã
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Maçã

#### RECEITA 619 — Compota de amora com ameixa
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Ameixa

#### RECEITA 620 — Carne glaceada de amora com carne
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Carne assada

#### RECEITA 621 — Iogurte de amora com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Leite nativo

#### RECEITA 622 — Salteado de amora com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Cogumelo comestível

#### RECEITA 623 — Suco de amora com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Amora + 1× Água destilada

#### RECEITA 624 — Compota de mirtilo com maçã
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Mirtilo + 1× Maçã

#### RECEITA 625 — Compota de mirtilo com ameixa
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Mirtilo + 1× Ameixa

#### RECEITA 626 — Carne glaceada de mirtilo com carne
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Mirtilo + 1× Carne assada

#### RECEITA 627 — Iogurte de mirtilo com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Mirtilo + 1× Leite nativo

#### RECEITA 628 — Salteado de mirtilo com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Mirtilo + 1× Cogumelo comestível

#### RECEITA 629 — Suco de mirtilo com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Mirtilo + 1× Água destilada

#### RECEITA 630 — Compota de maçã com ameixa
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Maçã + 1× Ameixa

#### RECEITA 631 — Carne glaceada de maçã com carne
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Maçã + 1× Carne assada

#### RECEITA 632 — Iogurte de maçã com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Maçã + 1× Leite nativo

#### RECEITA 633 — Salteado de maçã com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Maçã + 1× Cogumelo comestível

#### RECEITA 634 — Suco de maçã com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Maçã + 1× Água destilada

#### RECEITA 635 — Carne glaceada de ameixa com carne
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Ameixa + 1× Carne assada

#### RECEITA 636 — Iogurte de ameixa com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Ameixa + 1× Leite nativo

#### RECEITA 637 — Salteado de ameixa com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Ameixa + 1× Cogumelo comestível

#### RECEITA 638 — Suco de ameixa com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Ameixa + 1× Água destilada

#### RECEITA 639 — Fricassê de carne com leite
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Carne assada + 1× Leite nativo

#### RECEITA 640 — Guisado de carne com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Carne assada + 1× Cogumelo comestível

#### RECEITA 641 — Caldo de carne com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Carne assada + 1× Água destilada

#### RECEITA 642 — Creme de leite com cogumelo
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Leite nativo + 1× Cogumelo comestível

#### RECEITA 643 — Suco de leite com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Leite nativo + 1× Água destilada

#### RECEITA 644 — Sopa de cogumelo com água
- Estação: Mochila · Quantidade: 1
- Ingredientes: 1× Cogumelo comestível + 1× Água destilada


---

# APÊNDICE D — CLASSES DE MUNDO

**60 classes**, com faixa de temperatura, faixa de pressão e campo final conforme extraído de `src/universe/planet_class.rs`.

| ID | Classe | Temperatura | Pressão | Valor |
|---|---|---|---|---|
| 1 | Terrestre | -15..35 C | 0.80..1.20 atm | 4 |
| 2 | Aquaplaneta | 5..28 C | 1.00..2.50 atm | 4 |
| 3 | Floresta Super-Habitável | 18..32 C | 1.10..1.50 atm | 4 |
| 4 | Savana Árida | 25..55 C | 0.60..0.90 atm | 4 |
| 5 | Núcleo Criogênico | -210..-150 C | 5.00..12.00 atm | 4 |
| 6 | Lua de Tundra de Amônia | -120..-70 C | 0.30..0.70 atm | 4 |
| 7 | Ermo de Nitrogênio | -230..-180 C | 0.01..0.05 atm | 3 |
| 8 | Lua Oceânica Subglacial | -90..-30 C | 0.00..0.00 atm | 3 |
| 9 | Mundo de Magma | 600..1300 C | 0.10..0.40 atm | 4 |
| 10 | Mundo de Fumarolas | 120..350 C | 1.50..3.00 atm | 4 |
| 11 | Bacia Ácida | 30..90 C | 2.00..4.50 atm | 3 |
| 12 | Mundo Venusiano Corrosivo | 400..480 C | 80.00..95.00 atm | 3 |
| 13 | Lua Anortosítica | -160..120 C | 0.00..0.00 atm | 3 |
| 14 | Asteroide Ferro-Níquel | -180..40 C | 0.00..0.00 atm | 3 |
| 15 | Planetoide de Poeira | -80..60 C | 0.02..0.08 atm | 3 |
| 16 | Mundo de Crateras Radioativas | -40..80 C | 0.10..0.50 atm | 3 |
| 17 | Planeta de Quartzo Prismático | 10..45 C | 1.00..1.40 atm | 3 |
| 18 | Mundo de Silício Púrpura | 0..30 C | 0.90..1.20 atm | 3 |
| 19 | Titã de Grafite | 50..150 C | 3.00..6.00 atm | 3 |
| 20 | Asteroide de Bismuto | -100..20 C | 0.00..0.00 atm | 3 |
| 21 | Análogo de Titã | -180..-140 C | 1.40..1.60 atm | 3 |
| 22 | Mundo de Crepúsculo Eterno | -50..80 C | 0.90..1.30 atm | 3 |
| 23 | Pântano de Cloro | 20..40 C | 2.20..3.10 atm | 3 |
| 24 | Abissal de Manganês | 2..15 C | 200.00..260.00 atm | 3 |
| 25 | Planeta de Fluorita | 15..35 C | 1.10..1.80 atm | 3 |
| 26 | Crosta de Metais Pesados | 100..300 C | 0.50..1.00 atm | 3 |
| 27 | Mundo de Zeólita | 18..25 C | 1.00..1.00 atm | 3 |
| 28 | Ermos de Obsidiana | 40..110 C | 0.40..0.80 atm | 3 |
| 29 | Carste de Fósforo | 10..28 C | 1.20..1.50 atm | 3 |
| 30 | Oceano de Pedra-Pomes | 20..35 C | 1.00..1.30 atm | 3 |
| 31 | Planetoide de Tório | -30..70 C | 0.05..0.05 atm | 3 |
| 32 | Salinas de Bórax | 35..65 C | 0.30..0.70 atm | 3 |
| 33 | Mundo de Serpentina | 15..40 C | 1.10..1.40 atm | 3 |
| 34 | Mundo de Yardangs | 10..50 C | 0.10..0.30 atm | 3 |
| 35 | Deserto de Kieserita | 40..75 C | 0.80..1.10 atm | 3 |
| 36 | Mundo de Xisto Azul | 5..20 C | 1.50..2.00 atm | 3 |
| 37 | Mundo de Fulereno | 30..60 C | 1.00..1.50 atm | 3 |
| 38 | Anã de Formaldeído | -170..-130 C | 0.01..0.01 atm | 3 |
| 39 | Mundo de Electrum | 20..40 C | 1.00..1.00 atm | 3 |
| 40 | Soerguimento do Manto | 50..120 C | 2.50..4.00 atm | 3 |
| 41 | Gigante Gasoso · órbita apenas | -230..1800 C | 100.00..1000.00 atm | 3 |
| 42 | Sub-Netuno · sem superfície acessível | -220..1200 C | 100.00..500.00 atm | 3 |
| 43 | Rochoso Abrasado | -100..1000 C | 0.00..0.00 atm | 3 |
| 44 | Selva Primitiva | 20..36 C | 1.10..1.50 atm | 4 |
| 45 | Deserto Hiperárido | 40..72 C | 0.40..1.00 atm | 4 |
| 46 | Floresta Temperada | 0..22 C | 0.90..1.30 atm | 4 |
| 47 | Tundra e Permafrost | -45..6 C | 0.70..1.10 atm | 4 |
| 48 | Savana Tropical | 24..46 C | 0.70..1.10 atm | 4 |
| 49 | Pantanal e Manguezais | 16..34 C | 1.00..1.40 atm | 4 |
| 50 | Alpino de Orogênese | -28..12 C | 0.50..0.90 atm | 4 |
| 51 | Onírico Bioluminescente | 12..28 C | 1.00..1.30 atm | 4 |
| 52 | Colônia Arrasada | -8..48 C | 0.70..1.30 atm | 4 |
| 53 | Ecumenópole em Ruínas | 8..52 C | 0.80..1.40 atm | 4 |
| 54 | Recifes Emersos | 18..34 C | 1.00..1.80 atm | 4 |
| 55 | Agulhas Cristalinas | 2..42 C | 0.30..1.00 atm | 4 |
| 56 | Colmeia Fungoide | 12..32 C | 0.90..1.40 atm | 4 |
| 57 | Tempestade Permanente | -4..44 C | 1.20..2.40 atm | 4 |
| 58 | Necrópole Mineral | 8..44 C | 0.40..1.00 atm | 4 |
| 59 | Vazio Abissal | -125..-35 C | 0.00..0.40 atm | 4 |
| 60 | Monólitos de Basalto | 0..62 C | 0.50..1.20 atm | 4 |

---

# APÊNDICE E — CATÁLOGO DE BIOMAS

**233 biomas** com id, nome, família climática e dois campos numéricos extraídos de `src/universe/biome.rs`.

| ID | Bioma | Família | A | B |
|---|---|---|---|---|
| 30 | Lagos de Metano-Etano | HydrocarbonWorld | 0 | 0.92 |
| 31 | Dunas de Tolinas | HydrocarbonWorld | 0 | 0.86 |
| 32 | Florestas de Polímeros Orgânicos | HydrocarbonWorld | 0 | 0.78 |
| 33 | Planícies de Asfalto e Betume | HydrocarbonWorld | 1 | 0.72 |
| 34 | Cânions Vitrificados | HydrocarbonWorld | 0 | 0.84 |
| 35 | Pântanos de Acetileno | HydrocarbonWorld | 0 | 0.88 |
| 36 | Planaltos de Grafite | HydrocarbonWorld | 0 | 0.66 |
| 37 | Vales de Nafta Líquida | HydrocarbonWorld | 0 | 0.80 |
| 38 | Geysers de Amônia | HydrocarbonWorld | 0 | 0.76 |
| 39 | Neblinas Fotoquímicas | HydrocarbonWorld | 0 | 0.94 |
| 40 | Desertos de Poeira Magnética | MetallicWorld | 1 | 0.14 |
| 41 | Planícies de Escória Fundida | MetallicWorld | 1 | 0.22 |
| 42 | Montanhas de Magnetita | MetallicWorld | 1 | 0.10 |
| 43 | Vales de Aço Meteorítico | MetallicWorld | 1 | 0.18 |
| 44 | Lagos de Ligas Fundidas | MetallicWorld | 1 | 0.20 |
| 45 | Planaltos de Pirita | MetallicWorld | 1 | 0.15 |
| 46 | Desfiladeiros de Níquel | MetallicWorld | 1 | 0.25 |
| 47 | Escórias de Cobalto e Platina | MetallicWorld | 1 | 0.30 |
| 48 | Tubos de Lava Metálica | MetallicWorld | 1 | 0.28 |
| 49 | Zonas de Sinterização Térmica | MetallicWorld | 1 | 0.12 |
| 50 | Plataformas Geladas Fissuradas | OceanIceWorld | 0 | 0.78 |
| 51 | Fontes Hidrotermais Abissais | OceanIceWorld | 0 | 0.66 |
| 52 | Salmouras Hiperínas | OceanIceWorld | 0 | 0.84 |
| 53 | Cúpulas de Clatratos | OceanIceWorld | 0 | 0.74 |
| 54 | Gelo Antigo Azul | OceanIceWorld | 0 | 0.70 |
| 55 | Margens de Criovulcões | OceanIceWorld | 0 | 0.80 |
| 56 | Vales de Enxofre Submarino | OceanIceWorld | 0 | 0.60 |
| 57 | Zonas de Maré Extrema | OceanIceWorld | 0 | 0.68 |
| 58 | Lagos Subglaciais Luminescentes | OceanIceWorld | 0 | 0.88 |
| 59 | Gelo Seco Polar | OceanIceWorld | 0 | 0.62 |
| 60 | Mares de Lava Ativa | VolcanicWorld | 1 | 0.50 |
| 61 | Planaltos de Tufa Volcânica | VolcanicWorld | 1 | 0.45 |
| 62 | Picos de Enxofre Cristalino | VolcanicWorld | 1 | 0.60 |
| 63 | Desertos de Obsidiana | VolcanicWorld | 1 | 0.40 |
| 64 | Cárstico Ígneo Poroso | VolcanicWorld | 1 | 0.52 |
| 65 | Basalto Colunar | VolcanicWorld | 1 | 0.58 |
| 66 | Tempestades Piroclásticas | VolcanicWorld | 1 | 0.68 |
| 67 | Sublimação de Metais | VolcanicWorld | 1 | 0.36 |
| 68 | Caldeiras Supervulcânicas | VolcanicWorld | 1 | 0.64 |
| 69 | Escória Freatomagmática | VolcanicWorld | 1 | 0.70 |
| 70 | Glaciares de Nitrogênio | CryoVolatileWorld | 0 | 0.26 |
| 71 | Planícies de Monóxido de Carbono | CryoVolatileWorld | 0 | 0.34 |
| 72 | Dunas de Metano Cristalino | CryoVolatileWorld | 0 | 0.22 |
| 73 | Cânions de Gelo de Amônia | CryoVolatileWorld | 0 | 0.38 |
| 74 | Campos de Neve de CO₂ | CryoVolatileWorld | 0 | 0.18 |
| 75 | Clatratos Instáveis | CryoVolatileWorld | 0 | 0.30 |
| 76 | Gelo Dopado de Orgânicos | CryoVolatileWorld | 0 | 0.26 |
| 77 | Labirintos de Glicóis | CryoVolatileWorld | 0 | 0.44 |
| 78 | Encostas de Cianogênio | CryoVolatileWorld | 0 | 0.36 |
| 79 | Planícies de Neônio | CryoVolatileWorld | 0 | 0.14 |
| 10 | Tundra Congelada | CryoVolatileWorld | 0 | 0.10 |
| 12 | Deserto Árido | HyperAridWorld | 1 | 0.10 |
| 5 | Ermos Temperados | ExoticBiosphere | 0 | 0.40 |
| 18 | Pântano Tóxico | HydrocarbonWorld | 1 | 0.90 |
| 80 | Oásis do Terminador | TidalLockedWorld | 1 | 0.35 |
| 81 | Desertos de Vidro Diurnos | TidalLockedWorld | 1 | 0.06 |
| 82 | Glaciares Eternos Noturnos | TidalLockedWorld | 0 | 0.50 |
| 83 | Cânions de Transição Térmica | TidalLockedWorld | 0 | 0.44 |
| 84 | Condensação Cíclica | TidalLockedWorld | 1 | 0.42 |
| 85 | Rios de Degelo Efêmeros | TidalLockedWorld | 0 | 0.56 |
| 86 | Cordilheiras de Sombra | TidalLockedWorld | 0 | 0.38 |
| 87 | Ciclones Térmicos Globais | TidalLockedWorld | 1 | 0.52 |
| 88 | Mares de Basalto Vitrificado | TidalLockedWorld | 1 | 0.08 |
| 89 | Nevoeiro Ácido Perpétuo | TidalLockedWorld | 1 | 0.58 |
| 90 | Quartzo Ultra-Refinado | HyperAridWorld | 1 | 0.06 |
| 91 | Salinas Poligonais | HyperAridWorld | 1 | 0.04 |
| 92 | Desfiladeiros de Arenito | HyperAridWorld | 1 | 0.10 |
| 93 | Planaltos de Boratos | HyperAridWorld | 1 | 0.16 |
| 94 | Dunas de Diatomita | HyperAridWorld | 1 | 0.20 |
| 95 | Pavimentos de Cascalho | HyperAridWorld | 1 | 0.14 |
| 96 | Argila de Contração | HyperAridWorld | 1 | 0.24 |
| 97 | Sulfato de Magnésio | HyperAridWorld | 1 | 0.12 |
| 98 | Cânions Calcificados | HyperAridWorld | 1 | 0.12 |
| 99 | Mares de Cascalho Vulcânico | HyperAridWorld | 1 | 0.16 |
| 100 | Planícies de CO₂ Supercrítico | DenseAtmosphereWorld | 1 | 0.82 |
| 101 | Cânions de Ácido Sulfúrico | DenseAtmosphereWorld | 1 | 0.88 |
| 102 | Nuvens Flutuantes | DenseAtmosphereWorld | 1 | 0.76 |
| 103 | Chuva de Ácido Fluorídrico | DenseAtmosphereWorld | 1 | 0.92 |
| 104 | Névoa de Enxofre Coloidal | DenseAtmosphereWorld | 1 | 0.86 |
| 105 | Vapor Superaquecido | DenseAtmosphereWorld | 1 | 0.94 |
| 106 | Ar de Alta Viscosidade | DenseAtmosphereWorld | 1 | 0.80 |
| 107 | Descargas Elétricas Globais | DenseAtmosphereWorld | 1 | 0.70 |
| 108 | Aerossóis Pesados | DenseAtmosphereWorld | 1 | 0.96 |
| 109 | Nuvens de Sais Alcalinos | DenseAtmosphereWorld | 1 | 0.78 |
| 110 | Regolito Magnético Ionizado | RadiationWorld | 0 | 0.10 |
| 111 | Vales de Corindo | RadiationWorld | 0 | 0.18 |
| 112 | Vidro Radiogênico | RadiationWorld | 0 | 0.08 |
| 113 | Minérios Radioativos | RadiationWorld | 0 | 0.22 |
| 114 | Aço Carbonizado | RadiationWorld | 0 | 0.12 |
| 115 | Lagos Ionizados | RadiationWorld | 0 | 0.26 |
| 116 | Fissuras de Raios-X | RadiationWorld | 0 | 0.06 |
| 117 | Areias de Zircônio | RadiationWorld | 0 | 0.18 |
| 118 | Crateras de Fusão Natural | RadiationWorld | 0 | 0.10 |
| 119 | Degradação Molecular | RadiationWorld | 0 | 0.14 |
| 120 | Cristais Piezoelétricos | ExoticBiosphere | 0 | 0.50 |
| 121 | Pradarias de Silicatos | ExoticBiosphere | 0 | 0.56 |
| 122 | Tapetes de Ferrobactérias | ExoticBiosphere | 1 | 0.58 |
| 123 | Esporos Luminescentes | ExoticBiosphere | 0 | 0.62 |
| 124 | Corais Siliciosos | ExoticBiosphere | 0 | 0.46 |
| 125 | Fibras de Carbono | ExoticBiosphere | 1 | 0.48 |
| 126 | Árvores Metálicas | ExoticBiosphere | 0 | 0.54 |
| 127 | Micélio Geotérmico | ExoticBiosphere | 0 | 0.54 |
| 128 | Tapetes Fototróficos | ExoticBiosphere | 1 | 0.62 |
| 129 | Simbiose Mineral | ExoticBiosphere | 0 | 0.42 |
| 140 | Floresta de Samambaias Negras | ExoticBiosphere | 0 | 0.73 |
| 141 | Bosque de Micelio Violeta | ExoticBiosphere | 0 | 0.69 |
| 142 | Manguezal de Silica Azul | ExoticBiosphere | 1 | 0.79 |
| 143 | Tundra de Cristais de Amonia | CryoVolatileWorld | 0 | 0.46 |
| 144 | Dunas de Vidro Solar | HyperAridWorld | 1 | 0.17 |
| 145 | Canions de Hematita | MetallicWorld | 1 | 0.23 |
| 146 | Agulhas de Obsidiana | VolcanicWorld | 1 | 0.37 |
| 147 | Estepes de Enxofre Dourado | DenseAtmosphereWorld | 1 | 0.67 |
| 148 | Salinas de Carbonato | HyperAridWorld | 1 | 0.13 |
| 149 | Pradarias de Liquen Esmeralda | ExoticBiosphere | 0 | 0.47 |
| 150 | Mesas de Cobre Oxidado | MetallicWorld | 1 | 0.33 |
| 151 | Fiordes de Gelo Cobalto | OceanIceWorld | 0 | 0.67 |
| 152 | Pantanos de Turfa Carbonica | HydrocarbonWorld | 0 | 0.83 |
| 153 | Jardins de Quartzo Rosa | RadiationWorld | 0 | 0.37 |
| 154 | Selva de Cipós Ferruginosos | ExoticBiosphere | 1 | 0.83 |
| 155 | Escarpas de Calcita | HyperAridWorld | 1 | 0.43 |
| 156 | Campos de Geiseres Criogenicos | CryoVolatileWorld | 0 | 0.77 |
| 157 | Deserto de Fuligem | TidalLockedWorld | 1 | 0.31 |
| 158 | Savanas de Esporos Dourados | ExoticBiosphere | 1 | 0.53 |
| 159 | Vales de Basalto Lunar | TidalLockedWorld | 0 | 0.31 |
| 160 | Floresta Boreal de Silício | ExoticBiosphere | 0 | 0.50 |
| 161 | Selva Equatorial | ExoticBiosphere | 1 | 0.50 |
| 162 | Deserto de Areia Silicosa | HyperAridWorld | 1 | 0.50 |
| 163 | Planície Oceânica Temperada | OceanIceWorld | 0 | 0.50 |
| 164 | Abismo de Água Pesada | OceanIceWorld | 0 | 0.50 |
| 165 | Arco de Ilhas Vulcânicas | VolcanicWorld | 1 | 0.50 |
| 166 | Floresta Fúngica Luminescente | ExoticBiosphere | 0 | 0.50 |
| 167 | Selva de Titãs de Carbono | ExoticBiosphere | 1 | 0.50 |
| 168 | Floresta Silicificada | ExoticBiosphere | 0 | 0.50 |
| 169 | Savana Ferromagnética | MetallicWorld | 1 | 0.50 |
| 170 | Savana de Basalto Vítreo | VolcanicWorld | 1 | 0.50 |
| 171 | Planalto de Yardangs | HyperAridWorld | 1 | 0.50 |
| 172 | Planícies de Halita | HyperAridWorld | 1 | 0.50 |
| 173 | Bacia de Metano Criogênico | CryoVolatileWorld | 0 | 0.50 |
| 174 | Lençóis de Nitrogênio Sólido | CryoVolatileWorld | 0 | 0.50 |
| 175 | Campos de Clatrato de Xenônio | CryoVolatileWorld | 0 | 0.50 |
| 176 | Plataformas de Gelo de Argônio | CryoVolatileWorld | 0 | 0.50 |
| 177 | Floresta Criogênica de Amônia | CryoVolatileWorld | 0 | 0.50 |
| 178 | Margens de Amônia e Água | OceanIceWorld | 0 | 0.50 |
| 179 | Turfa de Permafrost | CryoVolatileWorld | 0 | 0.50 |
| 180 | Cavernas de Nitrogênio Congelado | CryoVolatileWorld | 0 | 0.50 |
| 181 | Geleira de Água Pesada | OceanIceWorld | 0 | 0.50 |
| 182 | Gelo Subsuperficial Pressurizado | OceanIceWorld | 0 | 0.50 |
| 183 | Penhascos de Basalto Vesicular | VolcanicWorld | 1 | 0.50 |
| 184 | Cristas de Obsidiana Fundida | VolcanicWorld | 1 | 0.50 |
| 185 | Fendas de Magma Ativas | VolcanicWorld | 1 | 0.50 |
| 186 | Fumarolas de Enxofre | VolcanicWorld | 1 | 0.50 |
| 187 | Cânions de Agulhas de Pirita | MetallicWorld | 1 | 0.50 |
| 188 | Crostas de Nitrato de Potássio | HyperAridWorld | 1 | 0.50 |
| 189 | Poças de Lama Ácida | DenseAtmosphereWorld | 1 | 0.50 |
| 190 | Bacia de Ácido Clorídrico | DenseAtmosphereWorld | 1 | 0.50 |
| 191 | Vales de Cálices de Fluorita | RadiationWorld | 1 | 0.50 |
| 192 | Manguezal Corrosivo | HydrocarbonWorld | 1 | 0.50 |
| 193 | Plataforma de Nuvens Sulfúricas | DenseAtmosphereWorld | 1 | 0.50 |
| 194 | Planalto de Escória de Chumbo e Zinco | MetallicWorld | 1 | 0.50 |
| 195 | Poeira Anortosítica Lunar | HyperAridWorld | 0 | 0.50 |
| 196 | Terras Altas de Brecha Craterada | TidalLockedWorld | 0 | 0.50 |
| 197 | Bacia de Vidro Fundido | TidalLockedWorld | 1 | 0.50 |
| 198 | Agulhas de Kamacita e Taenita | MetallicWorld | 0 | 0.50 |
| 199 | Bacia de Quartzo Chocado | HyperAridWorld | 0 | 0.50 |
| 200 | Crateras de Níquel Nativo | MetallicWorld | 0 | 0.50 |
| 201 | Mar de Poeira Hiperfina | HyperAridWorld | 1 | 0.50 |
| 202 | Campos de Aglutinados | HyperAridWorld | 0 | 0.50 |
| 203 | Dunas de Areia de Monazita | RadiationWorld | 0 | 0.50 |
| 204 | Cristas de Minério de Torita | RadiationWorld | 0 | 0.50 |
| 205 | Fungos Melânicos Radiotróficos | RadiationWorld | 0 | 0.50 |
| 206 | Plataforma de Prismas de Quartzo | RadiationWorld | 0 | 0.50 |
| 207 | Colunas de Ferro-Quartzo | MetallicWorld | 1 | 0.50 |
| 208 | Floresta de Samambaias de Vidro | ExoticBiosphere | 0 | 0.50 |
| 209 | Monólitos de Silício Púrpura | RadiationWorld | 0 | 0.50 |
| 210 | Planície de Cristais de Fase | RadiationWorld | 0 | 0.50 |
| 211 | Xisto de Folhas de Grafeno | HydrocarbonWorld | 0 | 0.50 |
| 212 | Selva de Nanotubos de Carbono | ExoticBiosphere | 1 | 0.50 |
| 213 | Ermos de Pó de Diamante | HyperAridWorld | 1 | 0.50 |
| 214 | Agulhas de Tremonhas de Bismuto | MetallicWorld | 0 | 0.50 |
| 215 | Matriz de Chumbo e Bismuto | MetallicWorld | 0 | 0.50 |
| 216 | Campos de Detritos de Escória | TidalLockedWorld | 0 | 0.50 |
| 217 | Poços de Piche de Asfalteno | HydrocarbonWorld | 0 | 0.50 |
| 218 | Colinas de Xisto de Querogênio | HydrocarbonWorld | 0 | 0.50 |
| 219 | Faixa do Crepúsculo Perpétuo | TidalLockedWorld | 0 | 0.50 |
| 220 | Muralha de Gelo Glacial | OceanIceWorld | 0 | 0.50 |
| 221 | Obsidiana Calcinada pelo Sol | TidalLockedWorld | 1 | 0.50 |
| 222 | Pântano de Esmectita Clorada | HydrocarbonWorld | 0 | 0.50 |
| 223 | Campos de Cristais de Fluorita | RadiationWorld | 0 | 0.50 |
| 224 | Vale Halogenado | DenseAtmosphereWorld | 1 | 0.50 |
| 225 | Planícies de Nódulos de Manganês | OceanIceWorld | 0 | 0.50 |
| 226 | Leito de Argila Pelágica | OceanIceWorld | 0 | 0.50 |
| 227 | Agulhas de Fluorita | RadiationWorld | 0 | 0.50 |
| 228 | Matriz de Fosforita | HyperAridWorld | 0 | 0.50 |
| 229 | Cavernas-Lanterna Bioluminescentes | ExoticBiosphere | 0 | 0.50 |
| 230 | Penhascos de Titanaugita | VolcanicWorld | 1 | 0.50 |
| 231 | Crosta de Chumbo e Zinco | MetallicWorld | 1 | 0.50 |
| 232 | Inclusões de Cobre Nativo | MetallicWorld | 1 | 0.50 |
| 233 | Pântano de Zeólita Porosa | ExoticBiosphere | 0 | 0.50 |
| 234 | Afloramentos de Chabazita | HyperAridWorld | 0 | 0.50 |
| 235 | Campos de Hidroesponjas | ExoticBiosphere | 1 | 0.50 |
| 236 | Planícies de Lâminas de Obsidiana | VolcanicWorld | 1 | 0.50 |
| 237 | Dunas de Cinza e Pomes | TidalLockedWorld | 1 | 0.50 |
| 238 | Ermos de Cactos de Estilhaço | HyperAridWorld | 1 | 0.50 |
| 239 | Agulhas Cársticas de Fosforita | HyperAridWorld | 0 | 0.50 |
| 240 | Lodo Organofosforado | HydrocarbonWorld | 0 | 0.50 |
| 241 | Floresta Bioluminescente | ExoticBiosphere | 1 | 0.50 |
| 242 | Mar de Pedra-Pomes Flutuante | OceanIceWorld | 0 | 0.50 |
| 243 | Fendas Hidrotermais de Basalto | VolcanicWorld | 1 | 0.50 |
| 244 | Praia Radioativa de Tório | RadiationWorld | 0 | 0.50 |
| 245 | Penhascos do Embasamento Granítico | HyperAridWorld | 0 | 0.50 |
| 246 | Planície de Juncos de Tório | RadiationWorld | 1 | 0.50 |
| 247 | Planícies de Cristais de Kernita | HyperAridWorld | 1 | 0.50 |
| 248 | Deserto de Sal de Borato | HyperAridWorld | 1 | 0.50 |
| 249 | Camadas de Caliche e Nitrato | HyperAridWorld | 1 | 0.50 |
| 250 | Cristas de Olivina Serpentinizada | TidalLockedWorld | 0 | 0.50 |
| 251 | Penhascos de Peridotito | TidalLockedWorld | 0 | 0.50 |
| 252 | Planícies de Musgo Magnesiano | ExoticBiosphere | 1 | 0.50 |
| 253 | Yardangs de Loess Endurecido | HyperAridWorld | 0 | 0.50 |
| 254 | Planícies de Juncos Assobiantes | ExoticBiosphere | 0 | 0.50 |
| 255 | Dunas de Sal de Kieserita | HyperAridWorld | 1 | 0.50 |
| 256 | Cristas de Xisto Azul | TidalLockedWorld | 0 | 0.50 |
| 257 | Penhascos Metamórficos de Jadeíta | TidalLockedWorld | 0 | 0.50 |
| 258 | Planícies de Alta Pressão | DenseAtmosphereWorld | 0 | 0.50 |
| 259 | Colinas de Pó de Buckyball | HydrocarbonWorld | 0 | 0.50 |
| 260 | Planícies de Lubrificante de Fulereno | HydrocarbonWorld | 1 | 0.50 |
| 261 | Plataforma de Gelo de Formaldeído | CryoVolatileWorld | 0 | 0.50 |
| 262 | Lodo de Hidrocarbonetos | HydrocarbonWorld | 0 | 0.50 |
| 263 | Cavernas de Formaldeído Criogênico | CryoVolatileWorld | 0 | 0.50 |
| 264 | Cristas de Veios de Electrum | MetallicWorld | 1 | 0.50 |
| 265 | Placeres de Ouro e Quartzo | HyperAridWorld | 0 | 0.50 |
| 266 | Picos de Eclogito de Granada | TidalLockedWorld | 1 | 0.50 |
| 267 | Vales Verdes de Onfacita | ExoticBiosphere | 0 | 0.50 |
| 268 | Crosta de Dunito | TidalLockedWorld | 1 | 0.50 |

---

# APÊNDICE F — BENS E MARCAS DE TRAJE

## F.1 Bens não-posicionáveis

**54 bens** (ids 500+), extraídos de `src/tools.rs` e `src/codices.rs`.

| ID | Bem | Categoria |
|---|---|---|
| 505 | Picareta de bronze | Ferramentas |
| 506 | Pá de bronze | Ferramentas |
| 507 | Machado de bronze | Ferramentas |
| 508 | Espada de bronze | Armas |
| 509 | Lança de pedra | Armas |
| 514 | Lança de aço | Armas |
| 524 | Escudo compósito | Armas |
| 920 | Lâmina de Tubal-Caim | Relíquias |
| 921 | Tábua de Gofer Antediluviana | Relíquias |
| 922 | Astrolábio de Enoque | Relíquias |
| 923 | Ânfora Selada do Maná | Relíquias |
| 521 | Pá de cristal | Ferramentas |
| 522 | Machado de cristal | Ferramentas |
| 563 | Água destilada | Recursos |
| 564 | Cilindro de O₂ | Sobrevivência |
| 565 | Célula de eletrólise | Sobrevivência |
| 566 | Kit médico de campo | Sobrevivência |
| 568 | Célula de radioisótopo | Sobrevivência |
| 569 | Ovo nativo | Comida |
| 567 | Ovo assado | Comida |
| 503 | Espada de pedra | Armas |
| 513 | Espada de aço | Armas |
| 523 | Espada de cristal | Armas |
| 504 | Disparador de energia | Armas |
| 559 | Célula de energia | Armas |
| 557 | Carne crua | Comida |
| 558 | Carne assada | Comida |
| 500 | Picareta de pedra | Ferramentas |
| 501 | Pá de pedra | Ferramentas |
| 502 | Machado de pedra | Ferramentas |
| 510 | Picareta de aço | Ferramentas |
| 511 | Pá de aço | Ferramentas |
| 512 | Machado de aço | Ferramentas |
| 520 | Picareta de cristal | Ferramentas |
| 530 | Carvão | Recursos |
| 531 | Cobre bruto | Recursos |
| 532 | Estanho bruto | Recursos |
| 533 | Ouro bruto | Recursos |
| 534 | Ferro bruto | Recursos |
| 535 | Cristal lapidável | Recursos |
| 540 | Lingote de aço | Lingotes |
| 541 | Lingote de cobre | Lingotes |
| 542 | Lingote de estanho | Lingotes |
| 543 | Lingote de ouro | Lingotes |
| 544 | Lingote de bronze | Lingotes |
| 550 | Fruto nativo | Comida |
| 551 | Cogumelo comestível | Comida |
| 552 | Fruto assado | Comida |
| 553 | Ração de bordo | Comida |
| 556 | Leite nativo | Comida |
| 560 | Estimulante | Poções |
| 561 | Foco | Poções |
| 562 | Antitóxico | Poções |
| 570 | Núcleo Estelar | Objetivo |

## F.2 Marcas de traje

#### MARK 410 — Macacão de Sobrevivência Leve (EVA-0)
- Espinhos, quedas curtas e variações leves de temperatura

#### MARK 411 — Traje de Explorador Climático (Mark I)
- Calor e frio moderados, chuva, poeira e toxicidade leve

#### MARK 412 — Traje de Reconhecimento Avançado (Mark II)
- Atmosferas tóxicas e corrosivas moderadas, extremos térmicos maiores

#### MARK 413 — Traje Ambiental de Expedição (Mark III)
- Calor intenso, frio criogênico, alta pressão e radiação moderada

#### MARK 414 — Exotraje de Assalto e Radiação (Mark IV)
- Radiação alta, corrosão severa, gravidade extrema

#### MARK 415 — Traje Guardião da Diáspora (Mark V)
- O ápice da proteção: qualquer mundo no caminho até a Terra


---

# APÊNDICE G — SUÍTE DE TESTES

**380 testes**, dos quais 371 passam e 9 são ignorados (marcados `IGN`). Tempo medido: 94,11 s.

### `src/audio/mix.rs`
- each_world_type_sounds_like_itself
- situation_overrides_biome_and_combat_overrides_all
- airless_worlds_have_no_wind_and_weather_adds_a_layer
- v8_climates_have_their_own_sound_layer
- birds_sing_by_day_and_crickets_at_night
- every_named_file_exists_on_disk

### `src/audio/soundtrack.rs`
- all_twenty_relaxing_tracks_are_distinct_audible_stereo_and_bounded

### `src/audio/synth.rs`
- every_generator_is_audible_bounded_and_deterministic
- one_shots_end_and_ambience_does_not

### `src/campaign.rs`
- campaign_advances_through_all_six_chapters_to_earth_epilogue
- recommended_star_system_is_deterministic

### `src/chat.rs`
- give_accepts_ids_names_and_counts
- commands_change_the_game_and_close_the_window
- tab_completes_and_arrows_walk_the_history

### `src/codices.rs`
- all_eight_codices_have_multiple_readable_pages_and_unique_ids

### `src/core/clock.rs`
- ticks_are_independent_of_frame_rate
- a_frame_hitch_is_capped
- blend_snaps_on_teleport

### `src/core/math.rs`
- camera_relative_retains_small_offsets_at_large_distances

### `src/core/player.rs`
- player_dimensions_match_spec

### `src/core/save_file.rs`
- snapshots_rotate_recover_and_never_backup_corruption

### `src/core/seed.rs`
- stable_and_sensitive_to_coordinates

### `src/core/threads.rs`
- small_cpus_keep_two_cores_for_rendering

### `src/crafting.rs`
- benches_are_specialised_and_follow_the_progression_tiers
- every_bench_recipe_is_reachable_without_cycles
- repairs_preserve_tools_and_consume_only_the_matching_material
- availability_includes_output_weight_and_does_not_mutate_inventory
- bulk_fabrication_stops_cleanly_and_respects_batch_limit
- every_recipe_makes_a_real_item_and_every_item_has_a_family
- any_item_of_the_family_works_and_quantities_are_exact
- properties_and_station_tier_are_enforced
- nothing_is_lost_when_it_fails_and_alloys_are_never_consumed

### `src/cuisine.rs`
- at_least_forty_distinct_procedural_dishes
- dish_recipes_cook_from_their_two_ingredients

### `src/equipment.rs`
- each_slot_changes_only_its_own_effect
- mark_suits_protect_by_level_and_accessories_add_on_top

### `src/fabrication.rs`
- element_ids_are_unique_contiguous_and_named
- mining_yields_real_chemistry
- every_element_the_printer_needs_can_be_mined_somewhere
- every_printer_recipe_is_reachable_from_elements

### `src/game.rs`
- only_what_is_under_the_crosshair_and_in_reach_is_hit

### `src/game/tests.rs`
- slabs_neither_create_nor_lose_material
- voxel_wall_stops_the_player_and_creative_flight_bypasses_it
- fast_swimming_is_faster_and_vertical_controls_work
- exhausted_runner_recovers_before_another_sprint
- station_access_requires_nearby_open_station_on_same_planet
- printer_turns_mined_elements_into_components_by_mk_level
- astronaut_walks_on_procedural_surface
- boarding_thrust_and_disembark
- sprint_drains_stamina_and_crouch_slows_movement
- hunger_drains_starves_regenerates_and_food_refills_it
- electrolysis_turns_water_into_suit_oxygen_and_canisters
- jump_has_gravity_and_lands
- mining_underfoot_starts_a_fall
- mothership_boarding_walks_on_deck_and_moves_as_rigid_grid
- ssto_flight_switches_to_vacuum_and_persists_orbital_speed
- melee_jump_crit_shield_parry_and_dodge_work_against_enemies
- shelter_bed_sets_local_respawn_and_rests_through_night
- glass_and_biolum_lamp_greenhouse_grows_crops_in_dark_or_hostile_climate
- medkit_rtg_cell_and_thermal_spring_restore_astronaut_vitals
- approaching_a_dungeon_awakens_egide_garrison_once_and_chests_advance_campaign
- flesh_worlds_codices_relics_and_posthuman_villagers_work_end_to_end

### `src/inventory.rs`
- food_seeds_keep_their_lineage_when_planted
- splitting_and_single_moves_conserve_items_and_wear
- organizing_preserves_hotbar_totals_and_tool_durability
- quick_transfer_merges_before_using_empty_slots_and_handles_full_bag
- tools_do_not_stack_wear_out_and_break
- stack_limit_and_backpack_are_used_without_losing_blocks
- creative_is_infinite_and_does_not_inject_items_into_survival
- collected_blocks_fill_slots_and_are_consumed
- suit_pieces_equip_swap_and_only_legs_change_capacity
- maximum_weight_is_enforced

### `src/items.rs`
- tooltips_explain_food_effects_wear_and_seed_climate
- every_block_has_an_item_and_air_does_not

### `src/main.rs`
- seed_row_centre_chunk_holds_the_spawn_surface

### `src/mothership_store.rs`
- old_saves_load_and_new_saves_keep_creative_backpack_and_location
- mothership_ron_roundtrip_preserves_grid_and_nav
- carried_state_applies_hotbar_and_vitals
- load_returns_none_without_a_file

### `src/navigation.rs`
- origin_system_is_present_and_deterministic
- enter_orbit_rejects_unknown_planet
- jump_regenerates_system_and_clears_orbit
- panel_open_toggle_and_selection_wraps
- confirm_enters_and_exits_orbit
- galaxy_neighbors_is_deterministic_and_sorted

### `src/preferences.rs`
- preferences_roundtrip_and_old_files_get_defaults

### `src/progression.rs`
- expeditions_reward_distinct_planets_once_and_survive_reload
- guidance_advances_without_rewinding_when_materials_are_used
- levels_grant_points_and_perks_cap
- goals_pay_once_and_effects_expire
- wear_saving_scales_with_rank

### `src/rendering/atmosphere.rs`
- vacuum_is_transparent

### `src/rendering/blocks_pixel.rs`
- every_layer_decodes_opaque_at_the_array_size
- every_good_with_art_has_visible_pixels

### `src/rendering/blocks_registry.rs`
- asset_pack_loads_and_carries_legacy_materials
- catalog_ids_synthesize_unique_texture_layers
- layer_count_covers_every_known_index

### `src/rendering/blocks_surface.rs`
- ore_veins_are_polished_and_flagged_for_the_shader
- new_material_sky_and_cloud_shaders_compile_on_gpu
- maps_cover_the_array_and_normals_stay_normalized_in_mips

### `src/rendering/blocks_textures.rs`
- embedded_png_reaches_the_uploaded_layer
- litter_moss_is_not_a_purple_mosaic
- turf_fringe_has_scaled_depth_periodicity_and_shadowed_tips
- layers_cover_every_registry_material
- torus_noise_is_continuous_across_the_wrap
- synthesized_layers_tile_without_a_seam
- legacy_and_catalog_ids_have_distinct_layers
- layers_are_not_solid_color_noise
- noise_is_periodic_deterministic
- mip_chain_reaches_one_pixel_without_darkening_linear_average

### `src/rendering/crack_overlay.rs`
- cracks_only_grow_with_the_stage
- overlay_sits_on_the_mined_block_wherever_it_is_in_the_chunk

### `src/rendering/frontend_ship.rs`
- title_model_has_real_tanks_and_truss_geometry

### `src/rendering/gpu_particles.rs`
- wgsl_pipelines_compile_on_a_device

### `src/rendering/ground_cover.rs`
- ground_cover_art_is_original_deterministic_and_cut_out

### `src/rendering/item_icons.rs`
- produce_dishes_and_seeds_have_original_visible_icons
- every_item_gets_an_icon_shaped_like_a_shaded_cube

### `src/rendering/journey.rs`
- transit_phases_never_claim_arrival_before_terrain_is_ready

### `src/rendering/mesh_arena.rs`
- ranges_reuse_and_coalesce_after_chunk_replacement

### `src/rendering/pipeline.rs`
- relative_origin_preserves_fraction

### `src/rendering/planet_scanner.rs`
- map_projection_covers_sphere_and_wraps

### `src/rendering/rock_blocks.rs`
- rocks_have_layers_names_and_visible_grain

### `src/rendering/scene.rs`
- window_cells_are_not_drawn
- detailed_ssto_mesh_is_finite_and_stays_compact
- coarse_mesh_preserves_cell_extent_and_radial_normals
- far_ring_covers_all_quadrants_without_artificial_vertical_skirts
- globe_and_character_have_nonempty_geometry
- far_ring_holds_both_lod_bands_and_stays_finite
- far_ring_shows_distant_mineral_spires_on_v8_crystal_worlds

### `src/rendering/shadow.rs`
- light_frustum_contains_the_shadowed_square

### `src/rendering/ship_art.rs`
- hull_has_bow_side_and_floor_windows_with_mullions

### `src/rendering/sky_profile.rs`
- stellar_spectra_differ_and_only_atmospheres_redden_sunset
- v8_classes_get_their_family_sky
- families_are_deterministic_varied_and_night_is_dark

### `src/simulation/biosphere.rs`
- combat_scales_with_size_and_dead_animals_topple_then_leave
- heading_takes_short_arc_and_limits_turn_rate
- gait_tracks_ground_distance_not_idle_time_or_vertical_snapping
- social_species_have_groups_but_territorial_animals_stay_solitary
- lifeless_planets_have_no_animal_spawns
- five_temperaments_are_stable_and_follow_lineages
- population_sites_are_repeatable_bounded_and_have_unique_ids
- gliders_take_flight_and_predators_have_predator_behavior

### `src/simulation/block_ticks.rs`
- a_stack_of_sediment_collapses_when_its_support_is_mined
- rock_stays_in_the_air_and_untouched_sediment_never_moves
- blocks_do_not_fall_into_unloaded_terrain
- moss_spreads_only_onto_exposed_rock

### `src/simulation/body.rs`
- standing_on_a_floor_is_not_an_overlap
- thin_corner_contact_is_detected
- diagonal_into_wall_slides_along_it
- step_up_climbs_a_half_block
- ground_top_is_refined
- overlapping_bodies_push_apart

### `src/simulation/chemistry.rs`
- steel_corrosion_requires_oxygen

### `src/simulation/climate.rs`
- pressure_falls_with_altitude

### `src/simulation/enemies.rs`
- creatures_only_appear_in_darkness_and_respect_the_cap
- lifeless_planets_have_no_ambient_hostiles
- hostiles_only_spawn_in_their_own_world_cells
- pursuit_wears_out_then_the_creature_can_reacquire
- an_enemy_chases_and_bites_but_not_in_peaceful_mode
- the_biome_decides_the_creature
- aim_finds_the_nearest_target_along_the_ray
- every_creature_sound_exists_on_disk
- egide_robots_persist_in_daylight_and_turrets_hold_position

### `src/simulation/environment.rs`
- sun_daylight_and_clock_remain_consistent
- v8_family_climates_follow_their_worlds
- ion_storms_raise_the_dose_faster
- deterministic_weather_and_mass_cost
- living_temperate_worlds_rain_instead_of_dust
- planet_hazards_follow_temperature_pressure_and_class
- uncovered_hazards_hurt_progressively_and_a_matching_mark_stops_it
- shelter_preserves_resources_and_night_is_dark

### `src/simulation/fluids.rs`
- falling_and_spreading_conserve_volume
- incompatible_fluids_and_closed_boundaries_do_not_drain

### `src/simulation/item_drops.rs`
- drops_fall_rest_and_are_collected_nearby
- a_full_backpack_leaves_the_item_on_the_ground
- nearby_settled_drops_merge_and_the_world_cap_holds

### `src/simulation/livestock.rs`
- two_fed_adults_breed_once_and_then_rest
- food_lures_nearby_animals_toward_the_player
- diet_products_juvenile_growth_and_companion_guards_work

### `src/simulation/nutrition.rs`
- thirty_minute_walk_requires_food_but_idle_does_not_starve
- healing_costs_food_and_pauses_when_hurt

### `src/simulation/particles.rs`
- bounded_and_expires_or_collides

### `src/simulation/physics.rs`
- radial_acceleration

### `src/simulation/signal.rs`
- a_switch_powers_lamps_through_wire_and_turns_them_off
- wire_network_opens_doors_and_locks_funnels

### `src/simulation/villagers.rs`
- every_village_clade_speaks_and_trades_valid_items

### `src/ssto.rs`
- recall_route_stays_outside_planet
- scanner_descent_lands_even_if_the_pad_never_streams
- landing_below_keeps_the_map_marker

### `src/stations.rs`
- workstations_persist_their_tier_and_do_not_act_as_chests
- shift_routes_fuel_and_material_without_swapping
- furnace_status_explains_blockage_and_input_switch_resets_progress
- furnace_turns_lumps_into_ingots_and_spends_fuel
- furnace_never_burns_fuel_without_work_and_stops_without_fuel
- a_funnel_moves_output_from_a_furnace_above_into_a_chest_below
- furnace_slots_reject_the_wrong_items
- wood_can_reduce_tin_but_not_iron_and_furnaces_cool
- chest_bulk_moves_conserve_items_and_spare_the_hotbar
- chest_stores_merges_and_returns_tools_with_their_wear

### `src/tools.rs`
- bronze_and_crystal_sets_are_complete_and_spear_trades_speed_for_reach
- matching_tools_are_faster_and_better_tiers_faster_still
- rock_drops_bare_handed_but_ores_need_the_right_pick
- every_good_is_a_real_item

### `src/travel.rs`
- mothership_travels_to_a_moon_and_the_save_points_at_it
- off_axis_landing_renders_upright_and_one_click_return_docks_from_any_altitude
- selected_landing_site_and_explicit_docking_keep_mothership_in_orbit
- system_warp_preserves_creative_loadout_and_seed_identity
- ruin_markers_land_in_a_clearing_instead_of_the_walls
- ssto_profile_arcs_downrange_holds_for_terrain_and_redocks_overhead
- landing_from_orbit_descends_to_surface
- round_trip_keeps_items_hull_and_visits_correct_planet

### `src/universe/animal_genome.rs`
- catalogue_composes_five_choices_per_rank_and_preserves_anatomy

### `src/universe/animal_model.rs`
- every_generated_genus_has_five_distinct_finite_complete_models

### `src/universe/archives.rs`
- records_are_repeatable_and_varied

### `src/universe/biome.rs`
- twenty_new_biomes_are_reachable_and_do_not_reuse_flora_ids
- climate_matrix_has_all_four_legacy_biomes
- same_seed_and_coordinates_same_biome
- catalog_has_233_unique_ids_and_names
- surface_id_roundtrip_and_legacy_colors
- colors_stay_in_unit_range

### `src/universe/caves.rs`
- caves_respect_local_mountain_depth_and_produce_all_five_biomes

### `src/universe/ecology.rs`
- cells_have_stable_roles_and_all_three_roles_occur
- `IGN` probe_subbiome_turnover_on_a_long_walk
- communities_follow_water_slope_climate_and_cover
- every_sub_biome_belongs_to_its_macro_biome_palette
- regional_selector_is_deterministic_and_turns_over_slowly
- every_macro_biome_offers_forty_bounded_variants
- variant_cells_are_deterministic_and_cover_the_whole_table
- flora_macro_biomes_keep_a_bioluminescent_slot
- floors_stay_inside_their_shared_material_category
- a_closed_canopy_is_not_a_two_tone_mosaic
- forests_have_clearings_and_independent_understory
- micro_relief_field_has_no_block_scale_terraces
- flat_subbiomes_keep_broad_gently_undulating_landings
- `IGN` probe_emissive_site

### `src/universe/food_plants.rs`
- forty_two_cultivars_have_unique_stable_ids_and_phenotypes
- lineages_are_stable_and_respect_niches

### `src/universe/formation.rs`
- giant_planets_are_orbital_destinations_not_fake_rocky_worlds
- architectures_are_repeatable_ordered_and_have_diverse_families

### `src/universe/formations.rs`
- arches_pillars_and_mesas_have_distinct_solid_voxel_silhouettes
- thermal_pool_has_a_floor_fluid_and_open_air
- formations_are_found_on_the_same_site_from_either_neighbor

### `src/universe/galaxy.rs`
- same_cell_same_system
- legacy_universes_keep_the_exact_old_planet_identity_and_orbits

### `src/universe/geochemistry.rs`
- the_element_table_is_sorted_unique_and_physical
- every_host_affinity_resolves_to_a_known_element
- an_assay_is_a_normalised_ranked_composition
- each_host_keeps_its_own_chemistry
- reference_compositions_match_their_minerals
- water_leaches_salts_out_of_rock_and_into_the_evaporite
- a_scorching_world_loses_its_volatiles
- helium_three_needs_a_bare_irradiated_surface
- blackboxes_only_exist_in_shallow_war_torn_ground
- every_host_family_is_reachable_from_a_real_block
- salvaged_hull_keeps_its_alloy_on_any_world
- planet_geophysics_is_deterministic_and_bounded

### `src/universe/geology.rs`
- `IGN` probe_provinces_on_real_planets
- ice_is_not_filled_with_coal_and_provinces_are_continuous
- every_province_has_rock_and_a_family_for_ores

### `src/universe/ground_cover.rs`
- barren_worlds_do_not_grow_terrestrial_ground_cover
- `IGN` probe_emissive_tufts
- `IGN` probe_tufts_above_the_voxel_surface

### `src/universe/hydrology.rs`
- stream_geometry_agrees_across_neighboring_plan_tiles
- drainage_is_downhill_and_has_no_cycles_on_all_cube_faces
- unsupported_worlds_do_not_gain_water

### `src/universe/landmarks.rs`
- signature_impacts_are_deterministic_bounded_and_have_a_bowl_and_rim

### `src/universe/landscape.rs`
- composition_is_bounded_repeatable_and_spatially_coherent
- scenic_climate_and_canopy_footprints_stay_deterministic_and_smooth
- `IGN` probe_scenic_biome_sites

### `src/universe/marine.rs`
- `IGN` probe_reef_site
- `IGN` probe_reef_contents
- aquatic_species_are_marine_lineages
- seabed_relief_agrees_between_column_and_surface_radius
- relief_never_surfaces_the_floor_and_zones_differ

### `src/universe/minerals.rs`
- each_family_appears_on_its_worlds_and_is_written_into_chunks
- part_two_families_appear_on_their_worlds
- exclusive_resources_live_on_their_signature_worlds
- points_of_interest_hold_loot_and_foreign_meteorite_cores
- living_v7_and_flesh_worlds_get_no_minerals
- landings_are_moved_off_features
- features_are_deterministic

### `src/universe/planet.rs`
- modern_column_cache_matches_analytic_samples_and_common_ores_exist
- modern_liquid_seas_obey_their_phase_window
- exterior_has_one_radial_crossing_and_continuous_style_transitions
- inside_and_outside_and_deterministic
- surface_search_works_on_opposite_hemispheres
- positive_relief_is_elevation_and_seas_fill_only_low_ground
- sealed_caves_stay_dry_and_craters_are_continuous
- ores_get_rarer_with_depth_and_never_touch_the_surface
- surface_voxel_uses_biome_and_deep_voxel_uses_rock
- caves_preserve_crust_even_when_surface_is_below_reference_radius
- atmosphere_is_deterministic_and_ssto_drag_fades_with_altitude

### `src/universe/planet_class.rs`
- v6_worlds_curate_the_full_mega_biome_table
- v6_archetype_never_escapes_its_thermal_envelope
- v6_globe_spans_the_curated_palettes_and_stays_continental
- table_is_complete_valid_and_never_uses_flora_ids
- atmosphere_stays_inside_each_class_range
- only_allowed_biomes_appear_all_are_reachable_and_regions_are_continental

### `src/universe/plant_genome.rs`
- a_leaf_shift_stays_in_its_colour_neighbourhood
- lineage_constrains_the_body_and_seed_varies_it
- a_green_world_does_not_grow_blue_canopies
- an_exotic_biome_keeps_its_exotic_hue
- an_impossible_palette_converges_to_the_local_pigment

### `src/universe/props.rs`
- genome_is_deterministic_and_within_physical_ranges
- living_props_take_the_biome_pigment
- objects_are_stable_bounded_unique_and_on_dry_ground

### `src/universe/relief_v8.rs`
- each_profile_has_its_signature
- profiles_are_continuous

### `src/universe/ruins.rs`
- site_identities_are_repeatable_and_cover_all_seven_scenic_dungeons
- outposts_and_scenic_dungeons_stamp_chests_and_are_deterministic
- loot_is_stable_nonempty_and_made_of_real_items

### `src/universe/species.rs`
- species_are_stable_distinct_and_bounded

### `src/universe/star_system.rs`
- universes_before_v8_are_frozen
- v8_moons_follow_their_parents_and_never_shift_planet_indices
- v8_population_meets_the_design_targets
- v2_saves_keep_their_seed_and_do_not_receive_v3_drainage
- periapsis_and_apoapsis

### `src/universe/taxonomy.rs`
- every_lineage_descends_from_earth_and_anomalies_exist

### `src/universe/vegetation.rs`
- `IGN` probe_genome_trees_near_forest_site
- a_thin_trunk_survives_every_layer
- tiered_crowns_are_connected_floors
- flora_materials_have_distinct_embedded_layers

### `src/universe/wonders.rs`
- all_ten_extraordinary_wonders_occur_and_stamp_deterministically

### `src/universe_library.rs`
- library_isolates_universes_protects_active_and_trashes_only_selected_save
- unknown_paths_are_rejected

### `src/vesper.rs`
- warns_about_the_worst_hazard_the_suit_does_not_cover
- welcomes_then_announces_each_step_once
- oxygen_alert_interrupts_guidance_and_suggests_the_right_fix
- typewriter_reveals_text_and_respects_utf8
- warnings_respect_their_cooldown

### `src/voxel/block.rs`
- slabs_are_quarter_blocks
- building_shapes_face_rotate_and_doors_open
- packed_size
- material_properties_cover_rock_metal_and_biome_ids

### `src/voxel/chunk.rs`
- index_matches_x_major_row_major_order
- rle_roundtrip_and_reject_bad_length
- negative_chunk_coordinates_are_stable
- downsample_collapses_blocks_and_keeps_ore

### `src/voxel/cubesphere.rs`
- blocks_are_cubes_everywhere
- world_to_grid_round_trips_on_every_face
- every_surface_column_is_claimed_by_the_patch_that_holds_it
- cell_center_maps_back_to_the_same_cell
- columns_are_radial
- unowned_chunks_wrap_to_the_touching_patch
- offset_crosses_chunks_and_seams

### `src/voxel/interaction.rs`
- aim_passes_through_missing_fence_rails_and_above_slabs
- ray_reports_solid_and_adjacent_empty_cell
- ray_does_not_reach_a_loaded_block_through_unknown_chunks
- hull_raycast_hits_shell_from_cabin
- catalog_biomes_mine_at_class_rates

### `src/voxel/light.rs`
- open_columns_are_lit_and_a_roof_casts_darkness
- sealed_columns_get_no_sky
- lamp_light_fades_one_level_per_cell_and_stops_at_walls

### `src/voxel/lod.rs`
- visibility_closes_before_coarsest_ring
- bands_switch_with_altitude
- macro_cells_coarsen_with_altitude
- corner_budget_stays_bounded
- ring_starts_outside_the_streamed_neighborhood

### `src/voxel/mesher.rs`
- step_sides_see_the_air_above_the_lower_slab
- adjacent_blocks_merge_to_six_quads
- neighboring_chunk_hides_shared_face
- different_light_splits_quads_but_equal_light_merges
- materials_are_not_merged

### `src/voxel/ship_grid.rs`
- hull_has_shell_and_air_interior
- local_roundtrip_and_translation
- support_height_walks_columns
- cell_bounds_reject_outside_points

### `src/voxel/storage.rs`
- save_reload_and_apply_over_generated_terrain
- truncated_record_recovers_before_next_append

### `src/voxel/streamer.rs`
- queue_is_reprioritised_and_never_duplicates_running_jobs
- editing_uses_copy_on_write_for_inflight_mesh_snapshots
- local_ground_search_does_not_snap_to_a_ceiling_above_the_player
- edits_invalidate_neighbor_meshes_but_not_distant_chunks
- v8_steep_relief_streams_every_surface_chunk
- surface_shell_reaches_far_horizontally_but_skips_sky_and_deep_rock
- shrinking_stream_radius_evicts_existing_distant_chunks

### `src/voxel/vertex.rs`
- vertex_is_tightly_packed
- face_pushes_six_indices_and_meter_uvs
- quad_face_lod_order_is_stable

### `src/voxel/workers.rs`
- parallel_results_match_serial_order


---

# APÊNDICE H — TABELA DE ELEMENTOS E USO EXATO

**0 elementos** (ids 310–350). A coluna `Uso` conta aparições em receitas com elemento explícito; zero não significa que o elemento não exista, apenas que ele entra por família genérica ou está reservado.

| ID | Símbolo | Nome | Uso exato |
|---|---|---|---|

---

# APÊNDICE I — GLOSSÁRIO

Termos usados nesta auditoria, no código e na documentação do jogo.

| Termo | Definição |
|---|---|
| A378 | Marcador dos 16 bits altos da semente que identifica a geração v8. |
| Árvore Colossal | Uma das dez maravilhas; santuário e fonte de madeira. |
| Arquivo | Registro de caixa-preta recuperado em ruína; 18 no total. |
| Bancada | Estação de fabricação com escopo próprio; não é uma escada linear. |
| Baú | Bloco de armazenamento com slots, organização e transferência em massa. |
| Bioma | Classificação local de superfície; 233 entradas no catálogo. |
| Biosfera | Conjunto de animais, plantas e organismos gerados por planeta. |
| Cápsula | Câmara criogênica da Lázaro-09; cenário do despertar. |
| Célula galáctica | Região de 12 anos-luz no mapa interestelar. |
| Chunk | Bloco de 32³ voxels de 1 m; unidade de streaming e malha. |
| Clado | Linhagem pós-humana que habita uma vila (kobold, goblin etc.). |
| Classe de mundo | Arquétipo planetário com faixa de temperatura e pressão; 60 classes. |
| Códice | Livro da diáspora; oito ids de 900 a 907. |
| Comboio Alvorada | Os 1% da humanidade que sobreviveram e deixaram o rastro. |
| Corrosão | Um dos cinco perigos P4; reduzida por capacete e traje Mark. |
| Cubo-esfera | Malha de chunks que cobre um planeta sem costuras visíveis. |
| Dose | Radiação acumulada em mSv; começa a ferir em 300 mSv. |
| Drone | Auxiliar proposto para a P5; coleta e iluminação. |
| Elemento | Item químico fabricável ou minerável; 41 ids de 310 a 350. |
| Égide | Malha de robôs autônomos que nega órbita e infraestrutura. |
| Epílogo | Estado final da campanha após o Núcleo Estelar. |
| Estamina | Recurso de corrida, nado e esquiva. |
| Fab-Core | Impressora a bordo, com cabeçotes Mk I a Mk IV. |
| Fabricador Mestre | Estação tier 27 que unifica bancadas e ligas de platinoides. |
| Família | Agrupamento de crafting usado por receitas com curinga. |
| Fome | Recurso com ritmo de ~67 min parado, 33 andando, 17 correndo. |
| Fornalha | Estação que funde minérios em lingotes com combustível. |
| Geochemia | Composição química derivada do planeta, profundidade e posição. |
| Geoscan | Leitura da composição da rocha sob os pés. |
| Guerra no Céu | Evento de 5700 que apagou 99% da humanidade. |
| HULL_HALF_CELLS | Meia-extensão do casco: 18 × 4 × 30 células. |
| Ignorado | Teste marcado #[ignore]; são 16 sondas exploratórias. |
| Lázaro-09 | Nave-mãe onde o jogador desperta no ano 6700. |
| Lingote | Produto de fornalha usado em ferramentas e ligas. |
| LOD | Nível de detalhe; anéis grossos substituem malhas distantes. |
| Lorentz | Fator 0,392 aplicado ao tempo a bordo a 0,92 c. |
| Lua | Corpo pousável de gigantes e sub-Netunos; uma a três por planeta. |
| Mark | Nível de proteção do traje, de 0 a 5, válido para todos os perigos. |
| Mochila | 36 slots mais hotbar de 9; inventário do astronauta. |
| Núcleo Estelar | Item 570, objetivo final da campanha. |
| Objetivo | Marco de progressão com XP pago uma única vez. |
| Oxigênio | Recurso de traje; consumo base 0,012/s antes de massa e capacete. |
| P0–P3 | Escala de prioridade desta auditoria, de crítico a longo prazo. |
| P1–P7 | Fases de conteúdo do projeto; P1–P4 feitas, P5–P7 pendentes. |
| Perigo | Calor, frio, pressão, radiação ou corrosão, de 0 a 5. |
| Perk | Habilidade passiva comprada com pontos de nível. |
| Pouso remoto | Chamada da SSTO até 28 m do astronauta, com pad seco. |
| Progressão | Estado de nível, XP, marcos, arquivos e efeitos ativos. |
| RON | Formato de serialização dos saves e preferências. |
| Ruína | Abrigo, laboratório, destroço, bunker, cidade, cofre ou torre. |
| SSTO | Veículo de pouso assistido: 8 s de trânsito, 250 km de órbita. |
| Save | Snapshot atômico com .bak e .bak2 e recuperação .corrupt-*. |
| Seed | Semente de 64 bits; controla toda a geração determinística. |
| Sinal | Rede de fios, interruptores, lâmpadas e funis. |
| Sistema | Estrela, planetas e luas de uma célula galáctica. |
| Traje Mark | Proteção de nível N em todos os perigos; N de 0 a 5. |
| Vesper | Assistente textual que orienta, avisa e anuncia capítulos. |
| Voxel | Célula cúbica de 1 m usada pelo mundo e pelo casco. |
| WGSL | Linguagem de shaders compilada pelo wgpu. |
| Year 6700 | Ano de início da campanha, mil anos após a Guerra no Céu. |

---

# APÊNDICE J — DOCUMENTAÇÃO ORIGINAL

Os documentos abaixo são reproduções literais de `docs/`, preservadas como fonte primária. Quando divergirem da auditoria, prevalece o código.

## DOCUMENTO — `LORE.md`

~~~~text
# História do universo — Jaramelocraft

- **Ano 5700, a Guerra no Céu:** a cascata autônoma da **Malha Égide** e o fogo cruzado orbital queimaram os céus de centenas de colônias em semanas, dizimando **99% da humanidade**.
- **Ano 6700, Despertar na Lázaro-09:** após **1 milênio em criogenia** numa nave-mãe silenciosa à deriva, você desperta como o **único sobrevivente a bordo**, assistido apenas pela I.A. de suporte vital **Vesper**, cujos mapas estelares foram corrompidos pela radiação cósmica.
- **O Véu de Silêncio e o Rastro da Terra:** durante o colapso, o Conselho Solar apagou as efemérides da Terra dos computadores civis para impedir que os enxames robóticos seguissem as rotas de retorno. Para descobrir **onde foi parar o 1% sobrevivente da humanidade (o Comboio Alvorada)** e reencontrar a **Terra**, é preciso viajar de planeta em planeta recuperando caixas-pretas e chaves de pulsares.
- **Mundos deixados para trás e perigos mecânicos:** bunkers subterrâneos, laboratórios de biosfera, silos militares e cidades destruídas permanecem vigiados por drones, cães mecânicos, autômatos executores, torretas e colossos da antiga Rede Égide.
- **Não existem alienígenas:** toda planta, megafauna e linhagem humanoide descendem exclusivamente da Terra:
  - **Árvores Colossais (*Sequoia yggdrasilis*) e Leviatãs Marinhos:** árvores gigantes de bioengenharia (44 m) com cerne de âmbar luminoso para sequestro de carbono, e cetáceos/cefalópodes abissais reconstituídos dos bancos de embriões oceânicos.
  - **Protocolo Quimera (Planetas de Carne):** luas estéreis semeadas antes da guerra com tapetes celulares autorreplicantes de mioglobina e osteoblastos sintéticos; sem o satélite inibidor há mil anos, tornaram-se crostas inteiras de tecido muscular e arcos de osso calcificado.
  - **Cinco Clados Antropogênicos:** descendentes de colonos humanos geneticamente adaptados a ambientes extremos sem traje — *H. draconis* (Kobolds), *H. troglodytes* (Goblins), *H. nanus* (Gnomos), *H. volatilis* (Fadas/Silfos) e *H. therian* (Teriantropos) — vivendo em vilas pacíficas onde conversam e negociam.
  - **Catedrais em Ruínas, Templos a Baal e Relíquias Pré-Diluvianas:** catedrais Ortodoxas, Católicas Góticas e Protestantes Reformadas preservam códices legíveis e artefatos paleo-arqueológicos pré-diluvianos (Tábua de Gofer, Lâmina meteorítica de Tubal-Caim, Astrolábio de Enoque, Ânfora do Maná), enquanto zigurates da antiga seita tecnocrática de Baal-Hadad abrigam repetidores ativos da Malha Égide.
- **Nada viaja mais rápido que a luz:** a nave-mãe cruza entre estrelas a `0,92 c` enquanto o astronauta hiberna novamente e décadas se passam no calendário.
~~~~

## DOCUMENTO — `PENDENCIAS.md`

~~~~text
# Jaramelocraft — Levantamento completo de pendências (21/11/2026)

Base para a próxima versão da worldgen. Tudo aqui foi conferido no código
(`src/`) e nos documentos (`docs/`). Cada item diz onde está, por que importa
e o que falta.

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
- **Microformas fora do anel de LOD distante:** o micro-relevo não aparece
  no terreno longe (`WORLDGEN_V2.md`). Ao se aproximar, o relevo "salta".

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
~~~~

## DOCUMENTO — `PROGRESSAO.md`

~~~~text
# Progressão — elementos, impressora 3D da nave, bancadas e trajes

Base: o documento "Progressão minuciosa: do recoletor de elementos à
impressora 3D da nave (estilo Starbound + hard sci-fi)".

## Decisões (21/11/2026)
1. **Elementos são itens na mochila** (um item por elemento).
2. **Traje insuficiente** causa dano e drenagem progressivos. Não há
   bloqueio de pouso.
3. **As receitas atuais serão substituídas** pela árvore nova; os itens
   existentes nos saves serão migrados.
4. **Ordem:** P1 (elementos) e P2 (impressora) primeiro.

## Fases
| Fase | Conteúdo | Estado |
|---|---|---|
| P1 | Economia de elementos | **Feita** |
| P2 | Impressora 3D Fab-Core Mk I a IV | **Feita** |
| P3 | Bancadas por tier, substituição das receitas e migração de saves | **Feita** |
| P4 | Trajes Mark 0 a V e perigo ambiental por planeta | **Feita** |
| P5 | Ferramentas Mark I a VI e drone auxiliar | Pendente |
| P6 | A nave cresce (módulos visíveis) e ligação com a campanha | Pendente |

## P1 — Economia de elementos (`src/fabrication.rs`)
- **41 elementos como itens**, ids 310–350: H, He, Li, B, C, F, Na, Mg, Al,
  Si, P, S, Cl, K, Ca, Ti, V, Cr, Mn, Fe, Co, Ni, Cu, Zn, Zr, Nb, Mo, Pd, Ag,
  Sn, Nd, W, Os, Ir, Pt, Au, Pb, Bi, Th, U e Rh. Têm nome, símbolo, número
  atômico, família de crafting e ícone colorido pela família.
- **Minerar um bloco natural** solta de 2 a 3 unidades de elementos, além do
  próprio bloco.
  - O sorteio usa a composição real de `universe::geochemistry::assay`, que
    depende do planeta (temperatura, hidrosfera, metalicidade), da
    profundidade e da posição.
  - O peso de cada elemento é `fração^0,55`, para os traços raros aparecerem
    de vez em quando.
  - Minérios somam o próprio metal: cobre, estanho, ouro, carvão e ferro.
  - Os recursos exclusivos da v8 também entram (quartzo → Si, fluorita →
    Ca/F, bismuto → Bi, vidro radioativo → U/Th, nódulos → Mn/Ni/Co/Cu).
  - Superfícies de bioma usam a rocha hospedeira da sua família.
- **Contra repetição infinita:** blocos colocados ou recolocados pelo jogador
  (que têm registro de edição) não rendem elementos.
- **Scanner geofísico:** mostra do que é feita a rocha sob os pés, por
  exemplo "Contém: Si 31% · Al 9% · Fe 6%".

## P2 — Impressora 3D Fab-Core (`fabrication::PRINTER_RECIPES`)
- **Onde imprimir:** só a bordo da nave-mãe. O nível de crafting a bordo é
  `10 + Mk − 1`, que também cobre todas as receitas antigas até a P3.
- **Componentes** (ids 360–377):

| Mk | Componentes |
|---|---|
| I | Filamento polimérico, carcaça de ferramenta, bobina de cobre, bateria simples, estrutura de bancada |
| II | Carcaça de alumínio, placa de circuito, bateria de íon-lítio, válvulas seladas, módulo de bancada |
| III | Chassi de liga, motor elétrico, sensor espectrográfico, filamento térmico |
| IV | Bobina supercondutora, câmara de reação, núcleo de energia, módulo pressurizado |

- **Cabeçotes** Mk II, III e IV (ids 378–380): são impressos no Mk anterior e
  instalados sozinhos ao serem impressos. O nível fica salvo em
  `Progress.fab_core`, e saves antigos começam em Mk I.
- **Testes:**
  - toda receita é alcançável a partir de elementos;
  - todo elemento pedido pode ser minerado em algum bloco real;
  - o nível Mk bloqueia as receitas do nível seguinte;
  - na superfície nada é impresso.

## P3 — Bancadas especializadas (`fabrication::BENCH_RECIPES`)
- **Estações por especialidade:** `Recipe::tier` é um código de estação
  (`fabrication::station`), e `satisfies(atual, exigida)` decide o acesso.
  - Mochila: sempre disponível.
  - Forja de Ligas: também cobre a Bancada de Montagem.
  - Fabricador Mestre: cobre todas as bancadas.
  - Impressora: cobre só a impressão, do Mk instalado para baixo.
  - **A nave-mãe não libera mais as receitas de bancada.**
- **Bancadas:**

  | Tier | Bancada | Bloco | Feita em |
  |---|---|---|---|
  | 0 | Bancada de Montagem | 139 (antiga bancada) | Mochila (estrutura impressa + 2 rochas) |
  | 0 | Fornalha (Smelter) | 13 | Mochila |
  | 1 | Bancada Química | 809 | Montagem |
  | 1 | Estação de Trajes e Exoesqueleto | 810 | Montagem |
  | 2 | Forja de Ligas | 800 (antiga forja) | Montagem |
  | 2 | Eletrônica e Robótica | 811 | Forja |
  | 3 | Refinaria Química | 812 | Eletrônica |
  | 3 | Fabricador de Superligas | 813 | Forja |
  | 4 | Laboratório de Energia e Isótopos | 814 | Superligas |
  | 4 | Engenharia de Salvamento e Salto | 815 | Superligas |
  | 5 | Fabricador Mestre de Fronteira | 816 | Salvamento |

- **16 materiais complexos** (ids 381–396): liga Al-Mg, epóxi, ácido
  sulfúrico, inox, liga de titânio, cerâmica refratária, superliga, fibra de
  carbono, ímã de neodímio, vidro óptico, liga supercondutora, blindagem
  antirradiação, combustível de alta energia, circuito de precisão, superliga
  de platinoides e compósito exótico.
- **Receitas substituídas:**
  - ferramentas de bronze (Montagem), de aço (Forja) e de cristal (Superligas);
  - disparador (Eletrônica); lança e escudo (Forja);
  - as 9 peças do traje (Estação de Trajes, com materiais de vários tiers);
  - as próprias bancadas.
  
  As receitas antigas foram apagadas, e um teste garante que nenhuma voltou.
- **Saves:** não foi preciso migrar nada. Os ids de ferramentas, traje e
  blocos não mudaram, e as bancadas salvas mantêm os códigos 2 e 3, que
  continuam sendo Montagem e Forja.
- **Teste de alcançabilidade:** simula o jogo do zero, partindo de elementos
  e materiais básicos. Confirma que toda receita nova é alcançável e que o
  Fabricador Mestre pode ser construído, sem dependência circular.

## P4 — Trajes Mark 0 a V e perigo ambiental (`equipment.rs`, `environment.rs`)
- **6 trajes** (itens 410–415), vestidos no slot do peito:

  | Mark | Traje | Feito em |
  |---|---|---|
  | 0 | Macacão de Sobrevivência Leve (EVA-0) | Montagem |
  | I | Traje de Explorador Climático | Estação de Trajes (Al-Mg, epóxi) |
  | II | Traje de Reconhecimento Avançado | Estação de Trajes (titânio, refratária) |
  | III | Traje Ambiental de Expedição | Estação de Trajes (superliga, carbono) |
  | IV | Exotraje de Assalto e Radiação | Estação de Trajes (blindagem, supercondutor) |
  | V | Traje Guardião da Diáspora | Fabricador Mestre (platinoides, exótico) |

- **5 perigos por planeta**, nível 0–5 (`planet_hazards`): calor e frio pela
  temperatura real da superfície, pressão (vácuo = 2, atmosfera densa até 5),
  radiação e corrosão pela classe do planeta (mundo sem ar ≥ 2 de radiação;
  mundo de carne +1 de corrosão).
- **Proteção:** Mark N protege até o nível N em todos os perigos. Acessórios
  somam: capacete +1 pressão/corrosão, refrigeração +2 calor, escudo
  antirradiação +2 radiação (máximo 5). O antigo traje térmico (301) vale
  Mark I e não é mais fabricado.
- **Traje insuficiente nunca bloqueia o pouso:** cada nível descoberto fere
  `e·(0,06+0,03e)` de vida/s (progressivo), radiação descoberta soma dose
  (0,06·e mSv/s), e calor/frio/pressão descobertos drenam 0,02 de bateria/s
  cada. Só vale a pé, exposto; dentro da nave nada acontece.
- **Vesper avisa** qual perigo o traje não cobre e qual Mark resolve.
- **Testes:** proteção por Mark e acessórios, perigos coerentes em 300
  sistemas (vácuo, calor ≥ 900 K), sistema inicial com mundo seguro, dano
  progressivo que some com o Mark certo, aviso da Vesper.

## Pendências já conhecidas
- **Bancadas só na superfície:** o documento prevê bancadas também a bordo,
  mas o interior da nave-mãe ainda não aceita estações (isso é a P6).
- **Recursos exclusivos da v8** (294–299) ainda não têm receitas próprias.
- **Ferramentas** ainda usam os nomes e efeitos antigos (Mark I–VI é a P5).
- **Saves antigos:** quem já estava num mundo hostil sem traje adequado passa
  a sofrer o dano progressivo ao sair da nave.
- **Gases** (O, N), água e fluidos ainda não são coletáveis como elementos.
  O "sifão" do documento é o tier 1.
- **Inventário:** com 41 tipos de elemento, ele enche rápido. Vale avaliar
  na P3 uma mochila de amostras com mais slots, ou empilhar mais que 64.
~~~~

## DOCUMENTO — `WORLDGEN_V2.md`

~~~~text
# Geração V2 — formação, ecologia e geologia

## Uso e compatibilidade

A nova geração aplica-se a **universos novos**, criados na biblioteca do jogo.
`mothership.ron` grava `generation_version: 2`. A ausência do campo seleciona a
versão legada, incluindo os sistemas visitados por salto. Não apagamos saves nem
reaplicamos geração sobre construções. Os arquivos existentes continuam válidos.
Universos legados continuam com as 40 classes e suas regras originais.

## Sistema planetário

- Massa, luminosidade aproximada, idade e metalicidade da estrela alimentam o modelo.
- Arquiteturas compactas e extensas, espaçamento geométrico com variação e órbitas
  não cruzadas; isso **não** é uma demonstração de estabilidade gravitacional.
- Fluxo recebido define temperatura de equilíbrio; aquecimento atmosférico
  simplificado diferencia mundos rochosos, gelados, secos e venusianos.
- Linha de gelo de referência e metalicidade influenciam gigantes/sub-Netunos.
  A possibilidade de gigantes internos representa migração, não a simula.
- Gravidade vem de raio e densidade média, não de um sorteio independente.
- Gigantes e sub-Netunos são destinos orbitais sem chão voxel e sem pouso SSTO.
  O globo orbital usa bandas atmosféricas em vez de biomas de solo.
- A temperatura final é codificada com a classe na seed, para todos os workers
  reconstruírem o mesmo contexto sem registro global. Esse formato deve permanecer
  estável dentro da versão de geração.
- Líquidos têm janelas aproximadas de temperatura/pressão. As janelas de misturas
  não substituem diagramas de fase; a temperatura global não representa cada latitude.

### Escolhas deliberadas de diversão

O primeiro mundo do sistema inicial é terrestre, com 288 K. Isso é uma seleção
de ponto inicial, não uma afirmação de que todas as estrelas têm uma Terra.
Os demais sistemas não recebem essa garantia. Metalicidade aumenta a chance de
gigantes, mas não torna toda rocha um minério metálico. As probabilidades são
parâmetros de jogo inspirados na literatura, não frequências universais medidas.

## Ecologia

- Máscaras de floresta (~260 m), clareiras (~55 m), umidade (~180 m), arbustos
  (~28 m) e grama (~19 m) são campos contínuos 3D na esfera.
- Distribuição de espécies em manchas, variação por indivíduo e pontos de árvores
  deslocados para evitar fileiras. Encostas íngremes e formações locais rejeitam raízes.
- Troncos com galhos e copas secundárias; preservação dos quatro planos de flora.
- Cobertura do chão varia com floresta/umidade. Arbustos favorecem bordas; fungos
  favorecem áreas úmidas e arborizadas; grama tem máscara independente.
- Grama baixa usa pequenos tufos em malha de props construída no worker. Ela não
  é um novo bloco de textura cruzada nem uma simulação de sucessão ecológica.
- Flora não aparece onde as condições de habitat rejeitam temperatura/pressão.

## Geologia e recursos

Províncias basálticas, sedimentares, cristalinas, máficas e glaciais controlam a
rocha encaixante. O gerador combina campos de veios e lentes com profundidade:

- ferro/cobre comuns, sem obrigar outro sistema para todos os materiais básicos;
- carbono concentrado em bacias de mundos apropriados, não carvão em gelo puro;
- estanho/cristais associados a embasamento cristalino;
- ouro mais profundo associado ao campo térmico em províncias vulcânicas;
- gelo até ~65 m em crostas glaciais, com rocha/minérios abaixo.

O scanner mostra a província e a cobertura potencial do destino. São pistas,
não garantias de minério exatamente sob o marcador. Não implementamos tectônica
de placas, química mineral quantitativa nem evolução geológica em tempo real.

## Pequenas formações

Afloramentos estratificados e fontes termais são geometrias voxel determinísticas.
Cada chunk avalia os mesmos pontos de origem globais, sem escrever nos vizinhos.
Fontes exigem terreno seco, baixa inclinação, calor geotérmico e atmosfera adequada.
Elas têm bacia irregular, fundo e bordas minerais, salmoura aquecida, vapor leve e
dano térmico. Não há promessa de metais preciosos em cada fonte.

Essas microformas são aplicadas aos chunks; o anel de terreno distante ainda usa
o relevo macro. Não há rios conectados, fontes com recarga hidráulica ou simulação
completa do transporte de calor. Tapetes bacterianos e geoquímica hidrotermal
detalhada ainda não foram implementados.

## Desempenho e validação

O streaming V2 calcula relevo, bioma e província uma vez por coluna radial de
32 blocos, reutilizando esses dados na coluna. Geometria de props e descoberta
de fontes ficam no worker. Partículas de vapor têm emissão e quantidade limitadas.

Capturas reais: `target/worldgen-v2-forest-day.png` e
`target/worldgen-v2-spring-day.png`. Os cenários procuram lugares naturalmente
gerados, pousam, ajustam o horário para dia local e retornam à nave-mãe.
`AETHER_SMOKE_SCENARIO=offsite`, `AETHER_WORLDGEN_SCENE=forest|spring|rock`.

Última medição da seed 4242, captura em 1280×720, incluindo descida/retorno:

| Cenário | p50 | p95 | p99 | Máximo | mesh-main máximo |
| --- | --- | --- | --- | --- | --- |
| Floresta | 16,80 ms | 18,98 ms | 22,70 ms | 46,46 ms | 9,44 ms |
| Fonte termal | 16,73 ms | 17,59 ms | 20,21 ms | 68,64 ms | 8,03 ms |

Uma execução anterior da floresta teve p99 58,04 ms, máximo 226,35 ms e
mesh-main máximo 716,54 ms. A variabilidade permanece: estes testes não provam
que os engasgos anteriores foram resolvidos nem são comparação A/B com o mundo V1.

## Limites do escopo

Não há formação N-body, população astronômica calibrada, luas orbitais novas,
coleta atmosférica, evolução de biosferas nem arquitetura galáctica realista.
As classes especulativas do catálogo antigo não são sorteadas equiprovavelmente
no modelo novo. Não copiados código ou assets dos jogos usados como referência.

## Referências conceituais

- NASA, famílias planetárias: https://science.nasa.gov/exoplanets/planet-types/
- ESA, evolução dos rochosos: https://www.esa.int/Science_Exploration/Space_Science/How_Venus_and_Mars_can_teach_us_about_Earth
- Ocorrência e linha de gelo: https://iopscience.iop.org/article/10.3847/1538-4357/ab0300
- USGS, depósitos hidrotermais: https://www.usgs.gov/publications/porphyry-and-epithermal-mineral-deposits
- Minecraft, árvores: https://minecraft.wiki/w/Tree_definition
- Hytale, geração 2026: https://hytale.com/news/2026/1/2026-01-05-the-future-of-world-generation
- Vintage Story, árvores: https://wiki.vintagestory.at/Modding:Trees
~~~~

## DOCUMENTO — `WORLDGEN_V3.md`

~~~~text
# V3 — primeira etapa da próxima rodada de geração

## Escopo concluído

- Drenagem local na cubesphere: fontes em regiões suficientemente úmidas,
  caminhos por nós compartilhados estritamente descendentes, trechos que se
  encontram e pequenas lagoas em mínimos locais.
- Leitos escavados e margens sedimentares, compartilhados por geração voxel,
  consultas analíticas, colisões, líquidos, vegetação e anel macro local.
- Raízes expostas, algumas árvores mortas e troncos caídos nas novas florestas.
- Rejeição de resultados de mesh que ficaram obsoletos após uma edição.
- Instrumentação `[MESH SPIKE]` para distinguir custo de upload do restante do
  trabalho principal; a instrumentação não implica que as travadas foram resolvidas.
- O globo e o scanner de biomas usam relevo macro, evitando calcular milhares
  de planos de drenagem subpixel e expulsar o cache da região do jogador.

## Compatibilidade

Somente universos novos usam `generation_version: 3`, com marcador de seed A373.
Ao abrir saves V2, os planetas mantêm o marcador A372 e não recebem rios nem as
novas variações de árvores. Os saves sem versão continuam no modelo legado.
Nenhum arquivo de mundo existente é apagado, convertido ou regenerado à força.

## Algoritmo e limites

O sistema é uma aproximação procedural de cabeceiras, não hidrologia continental.
Cada fonte percorre no máximo 24 arestas e 900 m. Os caminhos seguem a maior
descida entre vizinhos de uma grade de 32 m em coordenadas de face da esfera.
Não se usa um heightmap XZ substituindo o planeta. Descida estrita impede ciclos.

Os trechos que alcançam o mesmo nó compartilham geometria e cota de água. Mínimos
locais podem receber lagoas rasas. O limite de percurso ainda pode terminar um
riacho sem conexão até o mar: não há garantia de rede continente–oceano, balanço
de vazão, infiltração, erosão evolutiva ou escoamento dinâmico das águas geradas.
Corredeiras seguem o perfil voxel; cachoeiras com representação específica e
efeitos próprios não foram adicionadas.

Planos locais usam tiles mundiais de 512 m apenas como índice de cache. As fontes
e os caminhos são determinados por coordenadas globais/face, não pelo tile ou
pela ordem de geração. O cache compartilhado tem limite de 48 planos; construção
ocorre fora do mutex. Nós/cotas não dependem do tempo nem de aleatoriedade de frame.
Um teste verifica a mesma geometria em tiles vizinhos.

## Validação

- Testes de descida/ciclos nas seis faces e próximo de uma costura.
- Igualdade de trecho de drenagem nos tiles vizinhos.
- Testes de preservação de planetas V2 e rejeição de água em mundos incompatíveis.
- Capturas reais: `target/worldgen-v3-river.png`, `target/worldgen-v3-forest.png`.
- Cenário: `AETHER_SMOKE_SCENARIO=offsite`, `AETHER_WORLDGEN_SCENE=river|forest`.
  Procura um local gerado, pousa, captura em horário diurno local e retorna.

Medição inicial na seed 4242, 1280×720, incluindo pouso/retorno:

| Cenário | p50 | p95 | p99 | Máximo | mesh-main máximo |
| --- | --- | --- | --- | --- | --- |
| Riacho/lagoa | 16,69 ms | 17,29 ms | 17,80 ms | 40,74 ms | 9,38 ms |
| Floresta | 16,70 ms | 17,24 ms | 17,55 ms | 38,49 ms | 9,19 ms |

Essas medições não são comparação A/B com a V2 e não cobrem todas as seeds ou
pressões de memória. A imagem inicial da água mostrou margens voxel abruptas;
a apresentação visual da drenagem ainda necessita refinamento.

Validação final: **199 testes passaram**, Clippy sem avisos e build release
atualizada. Repetição do cenário de água após o filtro de umidade: p50 16,70 ms,
p95 17,23 ms, p99 17,64 ms, máximo 39,34 ms, mesh-main máximo 8,75 ms.
Captura correspondente: `target/worldgen-v3-river-final.png`.

## Ainda pendente da lista maior

Rios continentais, grandes lagos com saídas garantidas, erosão e transporte de
sedimentos, falhas/intrusões geológicas detalhadas, tapetes bacterianos, novas
luas orbitais, anéis/cinturões exploráveis, coleta atmosférica e uma bateria
longa de progressão em sobrevivência. Esta etapa não completa esses sistemas.
~~~~

## DOCUMENTO — `WORLDGEN_V8.md`

~~~~text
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
~~~~

## DOCUMENTO — `environment-status.md`

~~~~text
# Ambiente integrado — primeira etapa

`simulation/environment.rs` avança no tick ativo do jogo; pausa congela o
relógio. Cada planeta usa sua seed, período de rotação próprio e longitude
do observador. O céu usa uma cor global variável com dia e clima (não um
shader de scattering). Meteorologia discreta por região/época: claro,
poeira, precipitação corrosiva e nevasca, selecionados por temperatura.

No modo a pé, massa aumenta consumo de oxigênio; frio aumenta consumo de
bateria. Falta de oxigênio, frio sem energia e chuva corrosiva causam dano.
SSTO e nave-mãe suspendem o consumo externo como aproximação de abrigo.
Título mostra O2, bateria, clima, temperatura e dose acumulada.

Limitações: coeficientes são ajustes de gameplay, não fisiologia calibrada.
Ainda não há detecção de abrigo em bases, recarga, persistência destes
recursos, latitude/inclinação axial, transição climática suave, exposição
real a gás/ácido, dano por dose ou integração com sombras do terreno.
O céu orbital também necessita tratamento próprio de vácuo.

Outras frentes pendentes: PBR completo, fauna/flora sistêmicas, fluidos,
partículas compute, áudio espacial, estruturas e propagação de iluminação.
~~~~

## DOCUMENTO — `fluids-particles-status.md`

~~~~text
# Líquidos e Partículas — estado atual

## Líquidos

`simulation::fluids::FluidWorld` é o resolvedor de volume finito (1..=8 por
célula, divididos 50/50 entre lados que não descem, gravidade radial, sem
mistura entre tipos incompatíveis, BTreeMap determinístico).

- Visíveis como cubos opacos no passe de atores (`rendering::scene::characters`),
  com cor por tipo (salmoura mineral, metano líquido, ácido, nitrogênio).
- Persistidos por planta em `<save-dir>/fluids-<planet-seed>.ron`: salva no tick de
  ~300 ms do título e ao fechar a janela; carregados no boot (se não existe,
  um pequeno volume de salmoura é gerado a 2 m acima do spawn — demonstrativo).
- Tecla **L** despeja um squeeze de teste no caminho do jogador (se não sólido).
- Limitações: cubos opacos, sem translucência; sem evaporação/congelamento;
  container `eight` é finito por construção (nem as `n` instâncias vazam para
  fora da célula aberta); sem interação química com bloco de porta/trubo;
  sem persistência quando o jogador voa alto (o sim continua mesmo além do
  raio de 200 m visto no vídeo).

## Partículas

`rendering::gpu_particles::GpuParticles` (4 096 partículas):
- Buffer `STORAGE` na GPU atualizado por compute shader a cada quadro
  (`particles.wgsl::simulate`).
- Sprite de faísca (`assets/seed_world/particles/spark_albedo.png`) como
  `texture_2d` no fragment; alphafade por vida útil.
- Partículas minerando emitem 12 faíscas na célula quebrada, projetadas na
  base da câmera — não seguem o `INSTANCE_COUNT` fixo (4096); partículas
  mortas têm alpha 0.
- Roda nas coordenadas da câmera (right/up relativos à visão) — não segue a
  gravidade radial; uso meramente técnico de explosões de mineração / debug.
- Limites: sem colisão contra chunks (robô não colide), sem emissão por SSTO
  ou vidros, sem vetores de velocidade consistentes com a base radial do
  planeta (parcialmente compensado pela vida curta).

## Não implementado neste ciclo
- Fluidos interagindo com portas/tubos e bombeamento.
- Partículas de reentrada/pedais de SNRTE/B-genesis.
- Efeito de ignição (partículas inflamáveis) ou estados de corpo a corpo.
- Simulação real de colisão partícula↔voxel.
~~~~

## DOCUMENTO — `graphics-streaming-status.md`

~~~~text
# Correções de gráficos e streaming

## Causa observada da parede

Capturas reais com seed `12345` reproduziram a tela cercada por faces cinza.
`dock_mothership` subtraía a meia-largura ao posicionar uma grade cujas células
já vão de `-half_sizes` a `+half_sizes`. Isso colocava o jogador e a câmera
dentro do casco fechado. `hull_center` também somava meias-extensões incorretas.
O casco agora fica atrás do spawn, fora das câmeras, mantendo alcance de embarque.
Não foi necessário aumentar novamente o far plane.

## Outras correções

- Origem dos voxels coarse multiplicada pelo stride; normais no referencial radial.
- Consulta a chunks vizinhos no LOD; fallback procedural nas bordas próximas ausentes.
- Cobertura macro em quatro quadrantes; removidos rebaixamentos artificiais de
  cavernas e saias verticais de até 240 m. Superfícies carregadas têm prioridade.
- Transições suaves de relevo, ruído com faixa correta e um cruzamento radial externo.
- Buffers GPU por chunk e invalidação de vizinhos ao receber, remover ou editar.
- Fila de geração de 32 trabalhos e incorporação de até oito resultados por quadro.
- Terreno distante texturizado; mipmaps em luz linear, filtragem trilinear e anisotropia.
- Uniforms e reconstrução de raios das nuvens corrigidos; iluminação ambiente hemisférica.
- Busca de chão abaixo dos pés; removido congelamento de queda por chunk ausente.
- Crosta de dez metros relativa à superfície real, impedindo cavernas de romper
  acidentalmente toda a superfície em regiões abaixo do raio médio.

## Segunda rodada

- **Streaming em casca de superfície:** o cubo 11×11×11 virou uma faixa ao longo
  do relevo: 3×3×3 ao redor do jogador (cavernas e escavação) mais todo chunk a
  até 60 m da superfície local, num alcance horizontal de 2× o raio do menu
  (padrão 10 chunks = 320 m, antes 160 m). O número de chunks é parecido
  (~1 200–1 600), mas eles não são mais gastos com céu vazio ou rocha maciça.
- **Nuvens volumétricas:** camada a 700 m acima do raio médio, com 320 m de
  espessura, em ray‑march com fBm de 5 oitavas e sombra em direção ao sol
  (Beer–Lambert). A cobertura segue o clima e a pressão atmosférica.
- **Variação por bloco:** o shader reconstrói a célula global do voxel e aplica
  tonalidade de ±7% e rotação/espelhamento da textura (`textureSampleGrad`, sem
  costuras de mipmap), sem quebrar o greedy meshing.
- **Terreno distante:** normais suaves por vértice, sem facetas low‑poly, e o
  material amostrado na superfície real (antes, 5 m acima do raio médio, o que
  pintava biomas errados).
- **Câmera em 3ª pessoa:** colisão com voxels, aproximando‑se do jogador quando
  há terreno no caminho.
- **Morte/respawn:** com HP 0 o astronauta volta ao ponto de pouso com sinais
  vitais cheios. Saves gravados com HP 0 carregam com HP 100.
- **Diagnóstico:** `AETHER_DEBUG_HIDE=far,terrain,hull,actors,particles` oculta
  camadas de renderização. Com ele confirmei que os "triângulos escuros" nos cantos da
  3ª pessoa são degraus reais de 1 bloco (faces laterais com AO), não um erro de malha.

## Validação e limites

Testes unitários cobrem escala/extensão coarse, normais radiais, cobertura macro,
ausência de saias, transições de relevo, invalidação de malhas, redução do raio,
chão sob um teto, mipmaps e spawn externo ao casco.

Capturas em primeira e terceira pessoa foram inspecionadas usando seed `12345`,
primeiro com diretório limpo e depois com uma cópia dos saves existentes.
Os saves originais não foram alterados pelos testes gráficos.

Na execução final com geração limpa, dez segundos de caminhada em primeira
pessoa terminaram com 1 331 chunks carregados, HP 100 e altitude de 1 m, sem
retorno involuntário à superfície ou queda na caverna que ocorria antes da
correção da crosta. Captura local: `target/graphics-verified.png`.
Validações finais: 92 testes aprovados, Clippy com `-D warnings` e build release.

Ainda não há equivalência visual com Minecraft: as malhas de atores/casco são
simples, a colisão do personagem é incompleta, as transições de LOD podem aparecer,
e as nuvens são um efeito procedural, não uma simulação volumétrica planetária completa.
Não foram medidos FPS ou tempos percentis de frame em diferentes GPUs.

O relevo procedural mudou. Saves não foram migrados nem apagados; deltas antigos
podem ficar deslocados em relação ao relevo novo. Para comparar geração limpa:

```powershell
cargo build --release
.\target\release\aether_engine.exe 12345 --play --save-dir .\saves-graphics-comparison
```
~~~~

## DOCUMENTO — `items-travel-streaming.md`

~~~~text
# Itens, modo criativo, viagens e streaming sem travamentos

## Streaming

Nada pesado roda mais na thread de desenho:

| Etapa | Onde roda |
| --- | --- |
| Planejar quais chunks carregar (amostras do relevo) | thread `chunk-planner`; só o pedido mais recente é processado |
| Gerar voxels + aplicar edições salvas (disco) | workers `voxel-generator-*` |
| Greedy meshing, AO, terreno distante | workers `terrain-mesh-*` (snapshots `Arc` copy-on-write; editar um bloco não corrompe uma malha em andamento) |
| Upload para a GPU | arena persistente (128 MB de vértices + 32 MB de índices), sem criar/destruir buffers; no máximo 2 uploads e 2 ms por quadro |
| Salvar o jogo | thread `session-save`; autosave a cada 30 s em vez de a cada 300 ms |

Os workers rodam com prioridade abaixo do normal, e a quantidade deles depende do
número de núcleos (`core::threads::worker_split`): dois núcleos ficam sempre livres
para o desenho e o driver de vídeo. Chunks fora do campo de visão não são desenhados.

### Medição (i5-4590, 4 núcleos sem SMT, RX 580; seed 12345; 45 s de caminhada)

| Versão | p50 | p95 | p99 | máx | quadros > 50 ms |
| --- | --- | --- | --- | --- | --- |
| Antes da prioridade/tamanho dos workers | 16,6 ms | 22,1 ms | 112,7 ms | 895,7 ms | 48 de 2 194 |
| Final | 16,7 ms | 17,9 ms | 18,3 ms | 92,8 ms | 1 de 2 515 |

Reprodução: `AETHER_FRAME_LOG=frames.csv AETHER_BENCHMARK_SECONDS=45 aether_engine 12345 --play --save-dir <pasta nova>`.

Observação: durante os testes o disco C: estava **sem espaço livre** (0 bytes),
o que pode causar pausas do sistema/driver fora do controle do jogo.

## Itens e inventário

- Todo bloco registrado (124 biomas, substratos, rochas, minério, metais, flora) é um item com nome e categoria (`items.rs`). Ar não é item.
- 36 slots, pilhas de 64. Com o inventário cheio, o bloco minerado cai no chão e é recolhido ao se aproximar (o bloco não se perde). Os itens no chão são salvos por planeta em `items-<seed>.ron`.
- **Criativo (F6):** catálogo com busca, blocos infinitos, mineração instantânea, voo (G), sem dano, oxigênio ou peso. O inventário de sobrevivência fica guardado e volta intacto ao sair do criativo.

## Viagens

Ciclo jogável pelo painel **N**: escolher um planeta ou sistema → a nave-mãe chega em órbita de 250 km →
**DESCER** (SSTO assistida de 8 s; o terreno do destino começa a carregar no
primeiro quadro) → explorar → **SUBIR E REACOPLAR**. Também funciona com F dentro da
nave-mãe em órbita. Casco (incluindo buracos e construções), inventário, modo
criativo e vitais são preservados; cada planeta mantém suas próprias edições.
O save guarda seed mestre, planeta ativo, posições e órbita; saves antigos continuam carregando.

Limites: a subida e a descida são interpolações assistidas, não simulação orbital;
o salto entre sistemas é instantâneo.

## 20 biomas novos (ids 140–159)

Floresta de Samambaias Negras, Bosque de Micélio Violeta, Manguezal de Sílica Azul,
Tundra de Cristais de Amônia, Dunas de Vidro Solar, Cânions de Hematita, Agulhas de
Obsidiana, Estepes de Enxofre Dourado, Salinas de Carbonato, Pradarias de Líquen
Esmeralda, Mesas de Cobre Oxidado, Fiordes de Gelo Cobalto, Pântanos de Turfa
Carbônica, Jardins de Quartzo Rosa, Selva de Cipós Ferruginosos, Escarpas de
Calcita, Campos de Gêiseres Criogênicos, Deserto de Fuligem, Savanas de Esporos
Dourados, Vales de Basalto Lunar. Cada um tem cor, textura própria, item e posição no
clima; um teste garante que todos aparecem na geração. Os ids 130–133 (flora) não foram reutilizados.

## Diagnóstico

`AETHER_SMOKE_SCENARIO=travel|creative` executa o ciclo completo dentro do jogo;
`AETHER_CAPTURE_PATH=x.png` salva um quadro do próprio jogo.
~~~~

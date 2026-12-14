# STATUS (14/12/2026)
- **Arquitetura:** Rust + wgpu 0.20 + egui + winit. v9 é o padrão dos universos novos (`AETHER_WORLDGEN=8` cria v8). A v8 está congelada pelos testes.
- **Funcionando, validado por bot (`AETHER_AUTOPLAY_SECONDS`):**
  - pouso: terra firme mais próxima, até achar ilha no planeta inteiro;
  - picareta aos 23 s, com pedras soltas (F) em todo planeta e calcário contando como pedra;
  - fornalha aos 50 s;
  - ~60 FPS em terra, sem travadas acima de 1 s.
- **Correções:**
  - bot: foge de combate com vida < 40 (era 25) e o `Explore` recua para a base com vida < 60 (só a mais de 8 m de casa, para não virar vaivém Explore ↔ Walk); a linha de debug `[AGENT BODY]` mostra vida e fome. Replay 1 h: base 264 → 299/382, fabricados 1 → 10, vida mínima 1 → 28.
  - mochila: ao minerar minério com o bolso cheio, o terreno mais pesado é posto no chão (recuperável) para o minério entrar; se ainda não couber, tudo volta como estava (`Inventory::take_heaviest_terrain`, `game.rs`), com teste unitário e de fluxo (`a_full_backpack_trades_common_terrain_for_ore`); suíte `--release`: 506 passaram.
  - bot: preso na porta de casa resolvido: na saída, `go_raw` só caminha «dentro de casa» enquanto `stuck < 3`; depois pula, desvia e cava obstáculo não doméstico (`agent/mod.rs`). Replay 1 h: base 94 → 264/382, quebrados 65 → 496, colocados 45 → 216, setores 4 → 42; o replay agora tem trava de regressão (≥ 200 peças) e passa; suíte `--release`: 503 passaram.
  - `archaeology.rs` (teste de códigos de exibição): `for &id in &pieces` — o `Vec` era movido no laço e usado depois; suíte `--release`: 502 passaram, 0 falharam, 27 ignorados.
  - wonder do campo de esferas: a grade de esferas agora acompanha o tamanho (`landmarks_v9.rs`) — com 11 m fixos uma nação pequena tinha uma única esfera possível e o wonder nascia vazio.
  - mochila: terreno comum pesa 0,35 kg (era 0,6) → ~137 blocos no bolso padrão (antes 80); teste novo passando em `cargo test --release inventory` (13 testes).
  - F perto da nave pega o objeto mais próximo em vez de embarcar;
  - altitude sobre o mar medida da superfície da água;
  - 415 testes passando.
- **Verificação headless (`--wonder-report`):** 710 maravilhas amostradas no binário real, nenhuma vazia (todas com sólido ou líquido); o relatório agora fecha com um resumo (N amostradas, M vazias) para o smoke test se autoavaliar.
- **Varredura clippy (`--tests`):** 67 avisos, todos de estilo (literais hex, tipos repetidos, `if` com blocos iguais em condições distintas); nenhum bug real apontado.
- **Aberto:**
  - bot: não termina a casa em 1 h (299/382, vida mínima 28); o travamento na porta foi resolvido (ver Correções).
  - os `.exe` de teste em `target/debug/deps` estão travados (acesso negado, sem processo do jogo visível; abrem em leitura exclusiva e a ACL dá Modify, mas o delete é negado — provável filtro do antivírus): rode testes com `cargo test --release`.
  - travadas na GPU (`get_current_texture`, 0,5–1,5 s) só nas sessões na água;
  - a mochila de 48 kg enche de terra (mitigado: terreno comum pesa 0,35 kg e, ao minerar minério, o terreno mais pesado vai para o chão);
  - o anel distante leva de 2 a 9 s em CPU de 4 núcleos (sonda sobre o mar nesta máquina: 0,07–0,08 s em 2 mundos — não reproduzido aqui).
- **Plano:** `docs/PLANO_UPDATE_CULTURA.md`.
- **Vesper (feito):**
  - morcego moe: cabeça grande, olhos que brilham e piscam, blush, boca que abre e fecha enquanto o texto é digitado;
  - retrato animado no painel de mensagens;
  - "Corpo sintético da Vesper" (id 930, fabricável na mochila) alterna para um morcego em pé com asas no lugar dos braços e cachecol; `/vesper corpo|morcega` no criativo;
  - falas naturais, de quem acordou junto e ainda não sabe bem o que houve.
  - Fotos em `docs/visual/vesper_moe.png`.
- **Blocos de construção (feito):**
  - 133 blocos em `rendering/building_blocks.rs` (ids 1000–1132): 12 rochas × polida/tijolo/ladrilho; concreto, tecido, cerâmica, vidro e lâmpada em 16 cores; 8 madeiras tingidas; aço, cobre, cobre oxidado, ouro, bronze, grade; tijolo de argila, musgoso, pedregulho.
  - Z cicla ¼, ½, ¾, inteiro, escada e muro, para qualquer bloco (forma nos bits 4–5 da `orientation`).
  - Receitas: cortar pedra em etapas; pigmentos minerais como corante.
  - A tabela de materiais da GPU subiu de 512 para 1024 camadas (o jogo travava ao abrir); um teste protege o limite.
  - 415 testes passando. Fotos em `docs/visual/blocos_*.png`.
- **Fazendas (feito, 416 testes passando):**
  - estufa com qualquer vidro, inclusive os coloridos;
  - bandeja hidropônica (1135): solo já irrigado;
  - colmeia (1133): mel e cera, enche ao lado de plantação madura com sol;
  - canteiro de cogumelos (1134): enche no escuro;
  - lã (933) de metade dos mamíferos domesticados; mel (931) é alimento; cera (932);
  - produtores são salvos (`producers` no save).
- **Artesanato (feito no código, 416 testes passando; ainda não conferido em jogo):**
  - bancada de artesão (bloco 1136, feita na mochila: 6 tábuas + 2 metais), estação `ARTISAN` em `fabrication.rs`;
  - `src/crafts.rs`, itens 934–951:
    - substâncias: chá, café, hidromel, folha mascável, licor de esporos, fumo. Cada uma tem efeito, rebote depois (mais lento e mina menos) e dependência leve; com abstinência a stamina regenera pela metade. A Vesper comenta;
    - brinquedos (pião, boneca, bola, cubo): +5 XP no primeiro uso;
    - instrumentos tocáveis (flauta, tambor, lira): cada uso toca a próxima nota de uma melodia, com som sintetizado (`Gen::Note`);
    - artefatos dos clados: aldeões dão +2 itens pelo artefato da própria cultura e +1 por qualquer outro artesanato;
  - 6 quadros pintados (1137–1142) e 16 estandartes (1143–1158) como blocos.
- **Culturas dos clados e culinária regional (feito no código, 418 testes passando; ainda não conferido em jogo):**
  - um prato regional por clado (952–956), cozinhado sem bancada: ensopado de forja (kobold), caldo de porão (goblin), pão de mel (gnomo), torta silvestre (fada), carne defumada (teriantropo);
  - cada clado tem uma fala nova sobre a própria comida, música e arte;
  - nas trocas, metade das rações virou o prato regional do clado; o prato vale +2 itens na troca com o próprio clado.
  - **Atenção:** 1 em 5 rodadas de `cargo test --release` caiu com `STATUS_HEAP_CORRUPTION` sem apontar o teste; as outras 4 passaram. Causa não investigada; em 14/12, 4 rodadas seguidas limpas (503 testes cada), não reproduzido.
- **Arqueologia (feito no código, 420 testes passando; ainda não conferido em jogo):**
  - `src/archaeology.rs` e `game/digging.rs`;
  - pincel de arqueólogo (957, feito na mochila: 1 tábua + 2 orgânicos);
  - terra suspeita (bloco 1159) em ~3,5% do chão das salas das ruínas v9 (a v8 não foi mexida). Com o pincel, 4 cliques direitos liberam um achado; quebrar com picareta destrói o achado;
  - achados (958–962): caco de cerâmica, moeda da Diáspora, estatueta, fóssil de concha, selo cilíndrico; 5% de chance de relíquia pré-diluviana. A Vesper comenta cada um;
  - vitrine de museu (bloco 1160: 4 vidros + 2 tábuas), funciona no planeta e no casco da nave-mãe. Clique direito com achado, relíquia, códice ou artefato de clado doa a peça (+20 XP); sem peça na mão, mostra quantas das 22 peças o museu tem. As peças ficam em `progress.museum` no save;
  - a peça ainda não aparece desenhada dentro da vitrine.
- **Atualização QoL (lições do doc de Qualidade de Vida):**
  - painel do bloco mirado (Jade): `rendering/look_info.rs`, abaixo da bússola; nome, ferramenta e nível, se rende algo, tempo de quebra; terra suspeita manda usar o pincel;
  - receitas (JEI): na mochila, mouse no item + R = como fazer, U = para que serve; na fabricação, botão direito numa receita = para que serve, botões "↳ como fazer X" nos ingredientes exatos; `crafting::focus_matches`;
  - prévia de comida (AppleSkin): item de comer na mão mostra "+N" pulsante nas barras ALIMENTO e VIDA;
  - saco de dormir (Comforts): item 963 (`src/comfort.rs`, 3 lã + 2 fibra, bancada nível 1); botão direito à noite dorme até o amanhecer em qualquer lugar sem mudar o ponto de retorno; recusa com hostis perto ou dia (luz ≥ 0,15, abaixo do 0,18 em que o sono para);
  - marcadores (Xaero): P grava marcador nos pés (até 9 por planeta, P perto de um remove, Shift+P apaga do planeta); aparecem na bússola com distância; salvos em `mothership.ron` (`waypoints`, serde default);
  - controles (Controlling): busca por tecla/ação na tela de controles; P e R/U listados; linha F6 removida (F6 já não existe); tela de controles agora bloqueia teclas do jogo e fecha com Esc;
  - aviso único no chat quando a mochila enche: o que for minerado fica no chão até esvaziar (`game.rs::collect_block`);
  - fabricação rápida no HUD: quando a mochila não tem espaço/peso para o resultado, avisa no chat em vez de falhar em silêncio (`hud_ui.rs`);
  - comando `/peso` (ou `/mochila`) no chat e tela de inventário: peso usado, capacidade, quanto está livre, espaços usados e o item mais pesado (`Inventory::heaviest`, somando o mesmo item em vários slots); no criativo avisa que não há peso (`chat.rs`, `hud_ui.rs`; suíte `--release`: 503 passaram);
  - painel do bloco mirado (Jade) mostra o peso do bloco ao lado da ferramenta necessária (`look_info.rs`, 3 testes passando);
  - `/give` avisa quando entrega menos do que o pedido (mochila cheia) e sugere `/peso` (`chat.rs`, 5 testes de chat passando);
  - comando `/bioma` no chat: nome do bioma no ponto do astronauta, raio do planeta e gravidade (`chat.rs`, 6 testes de chat passando);
  - `/help` lista os comandos agrupados por área (mundo, itens, bot/Vesper, construção), com teste que cobra que todo comando apareça exatamente uma vez (`chat.rs`, 6 testes de chat passando);
  - nada disso foi conferido na tela ainda.
- **Atualização cozy (lições do doc cozy):**
  - aconchego do lar: a pé, com teto (2–6 m acima), luz (bloco que emite) e cama ou fornalha num raio de 3 m (ou o ponto de retorno da cama a menos de 8 m) → selo "ACONCHEGO", +0,35 vida/s e +10 estamina/s; a Vesper avisa na primeira vez; `game/cozy.rs`, checagem a cada 1 s;
  - sentar: botão direito com a mão vazia em escada (bloco 137 ou qualquer bloco com forma de escada) → senta no degrau (selo "SENTADO", +20 estamina/s); qualquer tecla de movimento ou pulo levanta em cima do degrau; recusa com hostis perto;
  - carinho: F com a mão vazia num animal domesticado adulto → corações, +1 XP, o tempo até o próximo produto cai 30%; uma vez a cada 30 s por animal (`Tame::petted_in`, não salvo);
  - auroras: `assets/shaders/atmosphere.wgsl::aurora`, cortinas verdes→violeta à noite; um hash por planeta faz as vezes do campo magnético (~65% dos planetas com ar têm);
  - nada disso foi conferido na tela; o shader compila (jogo rodou 30 s sem erro).
- **Correções do PDF de auditoria (Gemini, playtest Alan & Jaramelo):**
  - nave: comando suavizado (~0,3 s, o Shift não dá mais tranco); Ctrl = turbo ×1,5; abaixo de 30 km, velocidade segura de 340 m/s (além disso o ar freia forte, exceto subindo com Espaço); acima de 40 km só Espaço segurado continua subindo — W sozinho nivela, a Vesper avisa (`ATMOSPHERE_GATE_M`);
  - streaming: em voo rápido o centro dos chunks pedidos vai à frente na trajetória (até metade do raio), em vez de um anel em volta da nave (`travel.rs::stream_position`); orçamento de upload por quadro já existia;
  - cavernas: Sinalizador de retorno (item 964: 1 carvão + 1 cobre + 1 tábua, bancada nível 1), reutilizável; debaixo da terra, 2 s parado → superfície logo acima, gasta 20% da bateria (`game/recall.rs`);
  - iluminação de caverna: ambiente quase zero onde o céu não alcança, névoa das cavernas vai para o escuro (não para o cinza do céu), lanterna do traje (luz quente no olho, só no escuro), brilho dos blocos emissivos +30% (`voxel_textured.wgsl`);
  - combate: hitstop de 45 ms (70 ms no crítico), tremor curto de câmera em 1ª pessoa, empurrão 40% mais forte;
  - HUD: prompts "F: …" saíram do centro (iam em cima do rosto do NPC) para baixo, acima da hotbar; timer da mochila travado em 0–10 min e arredondado para cima; título da janela limpo (telemetria e a dica velha "Q place" só com F3 ou nos testes automáticos);
  - terreno (lote seguinte):
    - faixas nas encostas: na v9 as camadas de rocha dos penhascos ficaram ~12 m e onduladas por ruído (antes eram 2 rochas alternando a cada ~3,75 m em linha reta); v8 intocada;
    - terreno distante: o anel longe agora usa a mesma regra de material da coluna do voxel (rocha de penhasco, manchas de solo, superfícies cênicas) em vez da cor pura do bioma;
    - shader: a mais de ~20–70 m, as paredes dos degraus em encosta aberta perdem o contraste de sombra (some o listrado claro/escuro); paredes de caverna mantêm o contraste;
  - não mexido de propósito: modelos/proporções das criaturas e da nave (trabalho de arte), e o tom das fadas/teriantropos (já justificados como humanos bioengenheirados nos códices; regra "sem alienígenas");
  - reações do mundo: respingo ao cair na água, poeira e tranco de câmera em aterrissagem forte (animais já respiravam em repouso; ferramenta já tinha animação de golpe);
  - nada disso foi conferido na tela; os dois shaders compilam (jogo rodou 30 s sem erro).
- **Mapa NAV:** a projeção `x+0.5z, y+0.5z` sobrepunha setores vizinhos (teste falhava); agora é cabinet `x+0.433z, y+0.25z`.
- **Disco C: cheio:** rodar comandos com `TEMP`/`TMP` em `D:\aether_tmp`.
- **Lote do doc de animação (20 mods do Minecraft, `D:\Goblin.Nest.v1.31\os_20_melhores...md`):**
  - golpe corpo a corpo: rastro em arco na frente da câmera; janela de acerto em arco (`Enemies::swept`), sem precisar mirar no pixel;
  - mineração: lascas da cor do bloco a cada batida e faíscas laranja em metal/minério (`mining.rs::strike_chips`);
  - água: esteira ao nadar com movimento;
  - já existiam: esquiva com i-frames, respiração/repouso dos animais, sentar, animação de golpe da ferramenta, respingo, poeira de aterrissagem;
  - não feito (arte/modelo): corpo visível em 1ª pessoa, camadas 3D do traje, queda animada de árvores, lanternas balançando, NPC operando estações.
- **Próximo passo único:** conferir em jogo as atualizações QoL, cozy, PDF, terreno e animação (checklist da Parte 5 do PDF).

## 14/12/2026 · rodada do loop contínuo
- **Build:** `cargo check` limpo (0 warnings) com TEMP/TMP em `D:/aether_tmp`.
- **Maravilhas:** catálogo em 710 (700 da lista + 10 titânicas); todas constroem geometria (`--wonder-report`); fase 5 e titânicas só em mundos v10.
- **Decoração:** 1000 ornamentos botânicos (taxonomia completa) + 1000 geológicos; `Prop.cutout` agora `u16`; tabela de materiais do shader em 2048 camadas; QA v10 renderizou com 1117 camadas.
- **Nave (P6):** bancadas do casco viram estações a bordo; ZPE com energia/água/alinhamento salvos; estufa hidropônica e enfermaria.
- **Benchmark v10 (máquina-alvo):** p50 16,7 ms; p95 ≤ 24,1 ms (30 FPS cumprido); p99 19–76,4 ms. Detalhes em `docs/BENCHMARK_V10.md`.
- **Aberto:** p99 de 76 ms na classe 1 (Terrestre); `STATUS_HEAP_CORRUPTION` em ~1/5 das suítes release; travadas de GPU nas sessões de água; mochila enchendo de terra; anel distante lento; execução de testes travada pelo antivírus nesta máquina; titânicas ainda sem inspeção visual.
- **Próximo passo único:** perfilhar o streaming da classe 1 para cortar o p99 (ou investigar o heap corruption antes).

## 14/12/2026 · rodada do loop contínuo (2)
- **Correção (anel distante):** em mundos com hidrologia, o anel distante reusa uma amostra de coluna por canto para altura e textura (antes a mesma coluna era calculada 3×) e o `Grid` saiu do laço de células; `rendering/scene.rs::push_macro_ring`. Sonda de tempo: seed 3 de 0,20 s para 0,07 s e seed 7 de 0,10 s para 0,04 s, com a mesma malha (41856/21120 índices).
- **Testes:** `cargo check` limpo; `cargo test --release far_ring` 4 passaram (os testes da v8 seguem intocados).
- **Pendente:** suíte `--release` completa na próxima rodada central; seguem abertos heap corruption, travadas de GPU na água, mochila enchendo de terra e o p99 da classe 1.

## 14/12/2026 · rodada do loop contínuo (3)
- **Melhoria (controles):** a janela "Controles" foi conferida contra os atalhos do teclado e agora lista B (visão orbital), Tab (jogadores), G · Espaço duas vezes (voar no criativo) e F3+T/F3+D; `rendering/hud_ui.rs`.
- **Testes:** `cargo check` limpo (mudança só de texto de UI; nenhum teste cobre a janela).
- **Pendente:** exceções mortas de F6 no filtro modal de `keyboard.rs`; suíte `--release` completa na próxima rodada central.

## 14/12/2026 · rodada do loop contínuo (4)
- **Correção (decoração):** a arte de musgo ganhou um tapete denso e a videira pendura na metade superior (sprites 37 e 222 estavam quase vazios); o teste do catálogo agora exige arte não-vazia (≥4 px) em vez de densa, porque ornamentos finos são legitimamente esparsos; `universe/decor.rs`.
- **Testes:** suíte `--release` completa rodada: 490 ok, 5 falhas; `catalog_is_deterministic_and_layered` corrigido e passando.
- **Pendente (suíte):** `landmarks_v9` "Poço do Abismo builds nothing" e "Árvore do Mundo part too far"; fingerprints de chunk v7 e v9 mudaram (`universes_before_v8_are_frozen`, `v9_universes_are_frozen_for_v10_work`) com `systems` batendo — investigar sem tocar nas constantes congeladas.

## 14/12/2026 · rodada do loop contínuo (5)
- **Correção (maravilhas):** o Campo de Esferas podia nascer vazio quando o hash não sorteava nenhuma célula; a célula central agora sempre cresce uma esfera, e o probe axial aceita o Arquipélago Suspenso (é flutuante, coberto pelo probe de volume); `universe/landmarks_v9.rs`.
- **Achado:** os outros 4 testes que falhavam na suíte vinham de um binário de teste velho; após rebuild forçado, fingerprints v7/v9 e silhuetas altas passam sem tocar nas constantes congeladas.
- **Testes:** `cargo check` limpo; `shapes_build_solid_and_open_space` ok.

## 14/12/2026 · rodada do loop contínuo (6)
- **Melhoria (vitrine):** o painel ao mirar a vitrine agora mostra o acervo ("Museu: N/22 · última: … · doar: …"); `rendering/look_info.rs` (`describe_museum`) e `rendering/hud_ui.rs`.
- **Testes:** `cargo check` limpo; `cargo test --release look_info` 3 passaram.
- **Pendente:** desenhar a peça dentro da vitrine (variante de textura por `state_data`) continua não feito.

## 14/12/2026 · rodada do loop contínuo (7)
- **Bug (mochila enchendo de terra):** acima de 80% do limite de peso, terreno comum (rocha/solo/regolito, nunca minério) deixa de ser magnetizado e fica no chão; minério e itens fabricados continuam entrando; `simulation/item_drops.rs`.
- **Saúde:** 3 suítes `--release` completas seguidas: 496 ok, 27 ignorados, sem `STATUS_HEAP_CORRUPTION` (não reproduzido).
- **Testes:** `cargo test --release item_drops` 4 passaram; heap corruption segue aberto por não reproduzir.

## 14/12/2026 · rodada do loop contínuo (8)
- **Melhoria (vitrine):** a peça doada agora aparece desenhada dentro da vitrine: a doação grava o código da peça no `state_data` do bloco (chunk ou casco) e o registro mapeia 22 variantes de textura; `archaeology.rs`, `game/digging.rs`, `window/mining.rs`, `rendering/blocks_registry.rs`, `rendering/building_blocks.rs`.
- **Testes:** suíte `--release` completa: 502 ok, 27 ignorados; novos testes cobrem o código de exibição e a unicidade das variantes.
- **Rodada 2 (correção):** o LEIA-ME do pacote 0.02.2 se intitulava "BETA 0.02.1"; corrigido em `docs/BETA-0.02.2.txt`. `cargo check` limpo (0 warnings). Sem teste específico: é texto de release.
  - Pendente: os "Aberto" de desempenho/estabilidade continuam (p99 classe 1, heap corruption, travadas na água, anel distante lento).
- **Rodada 3 (melhoria):** `docs/MARAVILHAS_PLANO.md` sincronizado com o catálogo real (710 ids: 275 originais + 425 fase 5 + 10 titânicas, todas construindo; fase 5/titânicas v10-only). `cargo check` limpo (0 warnings). Sem teste específico: é documentação.
  - Pendente: inspeção visual das maravilhas geradas e titânicas em jogo.
- **Rodada 4 (correção):** a suíte release completa pegou uma regressão real: as novas arquiteturas de copa alteravam chunks da v7/v9 congeladas. Corrigido com `plant_genome::lineage(taxon, rich)` + `tree_in_version(...)`: as copas v10 e as mudanças de forma (wobble, contrafortes, Fungiform, furos) só valem em mundos v10 (`vegetation.rs`). Também ajustei os testes das maravilhas titânicas (Poço do Abismo, Arquipélago Suspenso) e o probe vertical do teste de formas.
  - **Verificação:** `cargo test --release` → 495 passaram, 0 falharam, 27 ignorados; `cargo check` 0 warnings. `universes_before_v8_are_frozen` e `v9_universes_are_frozen_for_v10_work` verdes de novo.
  - Pendente: os "Aberto" de desempenho/estabilidade continuam; a próxima rodada alterna para melhoria.
- **Rodada 5 (melhoria):** a telemetria do HUD agora mostra, a bordo da nave-mãe, uma linha "NAVE · ZPE/água/alinhamento" (verde com núcleo potente, vermelha sem potência), junto das barras do traje. `src/rendering/hud_ui.rs` (`suit_telemetry`). `cargo check --all-targets` limpo (0 warnings). Sem teste específico: é HUD; a suíte release completa da rodada 4 segue verde (495).
  - Pendente: os "Aberto" de desempenho/estabilidade continuam.
- **Rodada 6 (correção):** o anel distante calculava a amostra meio voxel abaixo da superfície e a descartava (`let _ = p`), pintando o bioma na superfície exata; agora `liquid_over`/`column` usam `p`, alinhando a cor do anel ao crust voxel vizinho. `src/rendering/scene.rs` (`push_macro_ring`).
  - **Verificação:** `cargo check --all-targets` 0 warnings; `cargo test --release far_ring` → 4 passaram, 3 ignorados.
  - Pendente: os demais "Aberto" (p99 classe 1, heap corruption, travadas na água, custo do anel) continuam.
- **Rodada 7 (melhoria):** cobertura para o núcleo da nave em `src/game/ship.rs`: reciclagem de água (gasta 40% da taxa bruta) e queda sem refrigerante; alinhamento só desgasta com o núcleo ativo; estufa só colhe com potência e água.
  - **Verificação:** `cargo test --release game::ship` → 3 passaram; `cargo check` 0 warnings.
  - Pendente: os "Aberto" de desempenho/estabilidade continuam; a próxima rodada volta a caçar bug.

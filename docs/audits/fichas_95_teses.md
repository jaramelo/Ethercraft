# Fichas das 95 teses

Como ler: **validado** tem teste automático, medição ou captura. **Já existia, auditado** quer dizer que o jogo cumpria a tese e nada foi refeito. Caminhos sem pasta inicial ficam em `src/`. Nenhuma ficha substitui um teste com pessoas: isso não foi feito.

| Estado | Teses |
|---|---|
| validado | 63 |
| validado (já existia, auditado) | 21 |
| implementado | 10 |
| não aplicável | 1 |

## T01 · O jogo precisa ser avaliado pelo tempo de gameplay de qualidade, não pela quantidade de sistemas

- **Sistema:** Sessão
- **Sintoma:** Quebras de fluxo escondidas pela quantidade de sistemas
- **Evidência:** Auditoria da sessão: água sem saída, painéis tapados, receitas impossíveis
- **Causa confirmada:** cada sistema testado sozinho, a sessão inteira não
- **Risco:** Baixo
- **Solução:** Corrigir primeiro o que trava o jogador; teste de uma expedição inteira
- **Arquivos:** game/expedition_run.rs
- **Testes:** a_whole_expedition_from_the_ship_and_back
- **Estado:** validado
- **Dívida técnica:** Falta jogo com pessoa de fora, cronometrado

## T02 · Os sistemas não podem parecer ilhas desconectadas

- **Sistema:** Integração
- **Sintoma:** Minério, receita e viagem não conversavam
- **Evidência:** Refinaria com 0 receitas; 8 das 16 cores sem caminho
- **Causa confirmada:** catálogo cresceu sem conferir o grafo
- **Risco:** Baixo
- **Solução:** Meta fixada liga receita, detector, mapa e expedição
- **Arquivos:** game/goal.rs, production.rs, expedition.rs
- **Testes:** every_recipe_reaches_the_ground; the_detector_follows_the_goal
- **Estado:** validado
- **Dívida técnica:** Missões geradas continuam simples

## T03 · A primeira sessão deve ensinar o jogo através de ações, não de uma parede de texto

- **Sistema:** Início
- **Sintoma:** Nada ensinava pela ação
- **Evidência:** Leitura do começo do jogo
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo: não grava nada
- **Solução:** Campo de treino no menu, 9 lições feitas com as teclas
- **Arquivos:** game/training.rs
- **Testes:** the_course_can_be_finished_with_the_keys_it_names; visto na tela
- **Estado:** validado
- **Dívida técnica:** Mineração e fabricação ficam para os objetivos do jogo

## T04 · Toda ação importante precisa de feedback em três camadas

- **Sistema:** Retorno das ações
- **Sintoma:** Ações recusadas sem motivo
- **Evidência:** Saída da nave, marcador cheio e passo curto falhavam calados
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Cada recusa diz o porquê; som e texto
- **Arquivos:** game/flight.rs, waypoints.rs, movement.rs
- **Testes:** a_short_step_tells_why…; leaving_in_flight_is_refused_with_the_reason
- **Estado:** validado
- **Dívida técnica:** Três camadas não foram medidas ação por ação

## T05 · O jogo precisa de uma hierarquia clara de objetivos

- **Sistema:** Objetivos
- **Sintoma:** Não havia um alvo escolhido pelo jogador
- **Evidência:** HUD só mostrava o objetivo do capítulo
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo: campo novo com valor padrão
- **Solução:** Uma meta fixada, com passos do chão ao item; /meta
- **Arquivos:** game/goal.rs, rendering/crafting_ui.rs
- **Testes:** 4 testes de goal.rs
- **Estado:** validado
- **Dívida técnica:** Uma meta por vez, de propósito

## T06 · O jogador precisa sentir domínio gradual, não luta constante contra o motor

- **Sistema:** Física
- **Sintoma:** Lutar contra o motor em água, degrau e nave
- **Evidência:** Pista de teste: 12 de 12 piscinas prendiam o nadador
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio: física compartilhada
- **Solução:** Pistas de teste permanentes e correções
- **Arquivos:** game/playground.rs, game/movement.rs
- **Testes:** 13 testes de playground.rs
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T07 · O jogo deve distinguir perigo real de ruído visual

- **Sistema:** Perigo
- **Sintoma:** Gigante atacava sem aviso
- **Evidência:** Leitura de biosphere.rs e teste
- **Causa confirmada:** contato causava dano direto
- **Risco:** Médio
- **Solução:** Estágios: presença, aviso, investida, retirada
- **Arquivos:** simulation/leviathan.rs, game/deep.rs
- **Testes:** a_charge_is_always_announced_well_before
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T08 · A dificuldade deve produzir decisões, não apenas penalidades

- **Sistema:** Sobrevivência
- **Sintoma:** Custo da caminhada desconhecido
- **Evidência:** HUD só dava o valor atual
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Rota mostra oxigênio, bateria e risco antes de ir
- **Arquivos:** game/route.rs
- **Testes:** what_the_way_costs_is_what_the_suit_spends
- **Estado:** validado
- **Dívida técnica:** Não prevê combate

## T09 · Cada planeta precisa oferecer uma experiência de exploração identificável

- **Sistema:** Planetas
- **Sintoma:** Diferença entre mundos não aparecia antes do pouso
- **Evidência:** Tabela medida em 700 sistemas
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Nenhum no terreno
- **Solução:** Ficha de expedição e tabela de classes
- **Arquivos:** expedition.rs, docs/audits/classes_e_recursos.md
- **Testes:** worlds_differ_in_what_they_offer
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T10 · A exploração precisa produzir memória e consequência

- **Sistema:** Memória
- **Sintoma:** O jogo já guardava, o mapa não mostrava
- **Evidência:** Progress.memory e crônica existem
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Mapa lembra o chão visto; falas da Vesper podem ser relidas
- **Arquivos:** game/explored.rs, vesper.rs
- **Testes:** only_the_land_that_was_seen_is_known…; what_she_said_can_be_read_again
- **Estado:** validado
- **Dívida técnica:** 6000 quadrados de 512 m por universo

## T11 · O terror subaquático deve ser uma experiência construída, não um susto aleatório

- **Sistema:** Megafauna
- **Sintoma:** Susto sem construção
- **Evidência:** Mesma da 7
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Temperamento por animal e sequência anunciada
- **Arquivos:** simulation/leviathan.rs
- **Testes:** a_giant_warns_the_swimmer_then_bites_and_leaves_the_still_alone
- **Estado:** validado
- **Dívida técnica:** Sensação não avaliada por pessoas

## T12 · Uma criatura colossal precisa ter escala percebida por referências ambientais

- **Sistema:** Megafauna
- **Sintoma:** Tamanho difícil de ler
- **Evidência:** Leitura dos modelos
- **Causa:** provável
- **Risco:** Baixo
- **Solução:** Silhueta e comprimento estimado no catálogo
- **Arquivos:** game/deep.rs, hud_ui.rs
- **Testes:** another_machine_tells_the_same_story
- **Estado:** implementado
- **Dívida técnica:** Sem objetos novos de referência no fundo do mar

## T13 · O encontro com o Kraken precisa ter respostas de gameplay distintas

- **Sistema:** Megafauna
- **Sintoma:** Só restava lutar ou morrer
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Ficar parado, afastar-se ou ferir encerram o encontro
- **Arquivos:** simulation/leviathan.rs
- **Testes:** stillness_distance_and_a_blow_each_end_it
- **Estado:** validado
- **Dívida técnica:** "Kraken" não é uma espécie com nome próprio no jogo

## T14 · Combate contra megafauna deve respeitar anatomia e meio ambiente

- **Sistema:** Combate
- **Sintoma:** Dano igual em qualquer parte do gigante marinho
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Cabeça dura, e um ponto fraco por espécie (barriga, flancos ou cauda) que a observação revela
- **Arquivos:** simulation/leviathan.rs, game/actions.rs
- **Testes:** the_same_blow_counts_by_where_it_lands; a_giant_is_softer_where_its_kind_is
- **Estado:** validado
- **Dívida técnica:** Quatro regiões, sem partes que se soltam

## T15 · A água deve ter profundidade funcional e não apenas estética

- **Sistema:** Água
- **Sintoma:** Profundidade sem função?
- **Evidência:** Pressão, líquidos com física própria e luz já existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** docs/LIQUIDOS_EXOTICOS.md
- **Testes:** testes de game/brine.rs
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T16 · Criaturas aquáticas devem afetar o ambiente ao redor

- **Sistema:** Ecologia
- **Sintoma:** Gigante não mexia na vida em volta?
- **Evidência:** Leitura: o peixe pequeno a menos de 30 m de um gigante irritado já foge
- **Causa:** parcial
- **Risco:** Médio: custo e rede
- **Solução:** Mantido: o cardume avisa antes do gigante
- **Arquivos:** simulation/biosphere.rs
- **Testes:** a_giant_warns_the_swimmer…
- **Estado:** implementado
- **Dívida técnica:** Sem marcas que fiquem no lugar

## T17 · O som subaquático deve orientar e assustar sem virar radar perfeito

- **Sistema:** Som
- **Sintoma:** Direção sem virar radar
- **Evidência:** audio::spatialize e mistura submersa existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Aviso do gigante usa o som com direção; mistura mantida
- **Arquivos:** game/deep.rs, audio/mix.rs
- **Testes:** testes de áudio existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Sonar com eco

## T18 · O jogador deve poder estudar, não apenas matar, a megafauna

- **Sistema:** Estudo
- **Sintoma:** Aprender sobre gigantes não servia
- **Evidência:** Catálogo só tinha nome
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Observar os hábitos completa a ficha, sem matar
- **Arquivos:** game/deep.rs, progression.rs
- **Testes:** every_temper_exists_and_belongs_to_the_animal
- **Estado:** validado
- **Dívida técnica:** Reprodução não entra na ficha

## T19 · Sair da água deve ser uma ação confiável e reconhecível

- **Sistema:** Nado
- **Sintoma:** Nadador não saía da água
- **Evidência:** 12 de 12 casos presos
- **Causa confirmada:** corpo abaixo da borda e pulo que não alcançava
- **Risco:** Médio
- **Solução:** O corpo é puxado para a margem ao alcance
- **Arquivos:** game/movement.rs
- **Testes:** 4 testes de saída da água
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T20 · O controle de nado deve manter continuidade com o controle terrestre

- **Sistema:** Nado
- **Sintoma:** Medo de controles trocados
- **Evidência:** Mesmas teclas em terra e água; Espaço sobe, Shift desce
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido e ensinado no treino
- **Arquivos:** game/training.rs
- **Testes:** percurso do treino
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T21 · Todas as transições de movimento precisam de estados explícitos

- **Sistema:** Estados
- **Sintoma:** Estado espalhado em campos
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Estado do corpo e da nave deduzido em um lugar
- **Arquivos:** game/flight.rs, decisão 002
- **Testes:** pistas de teste
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T22 · Escadas, degraus e blocos fracionados precisam formar uma superfície navegável

- **Sistema:** Degraus
- **Sintoma:** Escada e laje podiam prender
- **Evidência:** Pista de teste
- **Causa:** não confirmada: funcionavam
- **Risco:** —
- **Solução:** Teste permanente
- **Arquivos:** game/playground.rs
- **Testes:** stairs_and_slabs_are_walked_and_walls_are_not
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T23 · O movimento precisa informar velocidade e esforço

- **Sistema:** Esforço
- **Sintoma:** Passo curto sem motivo
- **Evidência:** Peso, fome e líquido mexiam na velocidade sem dizer
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** HUD diz o motivo
- **Arquivos:** game/movement.rs
- **Testes:** a_short_step_tells_why_and_a_full_one_says_nothing
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T24 · Interações contextuais precisam ser consistentes

- **Sistema:** Interação
- **Sintoma:** Tecla F com vários usos
- **Evidência:** Leitura dos prompts
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Mensagem contextual em cada recusa
- **Arquivos:** game/flight.rs, keymap.rs
- **Testes:** testes de keymap
- **Estado:** implementado
- **Dívida técnica:** Um único ponto de decisão para todas as interações

## T25 · A câmera deve ajudar a ler o espaço sem tirar controle do jogador

- **Sistema:** Câmera
- **Sintoma:** Vista virava sozinha
- **Evidência:** Teste: salto de 125° ao cruzar |z|=0,95; giro ao carregar
- **Causa confirmada:** zero do giro trocava de referência; "primeiro olhar" refeito a cada carga
- **Risco:** Médio
- **Solução:** O olhar é levado com o corpo; só o pouso vira para o marco; eixo invertido e tremor nas opções
- **Arquivos:** game.rs (carry_yaw), game/horizon.rs, preferences.rs
- **Testes:** going_straight_never_turns_the_view_nor_the_needle
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T26 · A interação com veículos deve respeitar a posição física do personagem

- **Sistema:** Nave
- **Sintoma:** Saída da nave dentro de parede
- **Evidência:** Pista de teste
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Procura vão livre ou recusa com motivo; nave pousada fica como foi deixada
- **Arquivos:** game/flight.rs, rendering/scene.rs
- **Testes:** leaving_the_ship_finds_the_gap_or_says_why_not; a_parked_ship_keeps_its_way…
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T27 · O jogo precisa de presets de controle para reduzir a dispersão

- **Sistema:** Controles
- **Sintoma:** Conflitos de tecla
- **Evidência:** Troca de teclas com aviso e padrão já existe
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido; eixo invertido e conjunto de teclas para canhoto
- **Arquivos:** rendering/keymap.rs
- **Testes:** testes de keymap
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Controle de videogame usa um conjunto só

## T28 · A HUD precisa priorizar o estado atual, não despejar todos os dados disponíveis

- **Sistema:** HUD
- **Sintoma:** Painéis por cima de painéis
- **Evidência:** Capturas
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** NAV sem HUD por cima; objetivo em uma linha
- **Arquivos:** rendering/hud_ui.rs
- **Testes:** capturas
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T29 · A HUD deve ter uma linguagem visual própria do JarameloCraft

- **Sistema:** Estilo
- **Sintoma:** Treze painéis com verdes, vermelhos e âmbares próprios
- **Evidência:** grep das constantes; parte ignorava a opção para daltônicos
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Cores comuns e página de estilo
- **Arquivos:** rendering/mod.rs, docs/ESTILO_HUD.md
- **Testes:** suíte e capturas
- **Estado:** validado
- **Dívida técnica:** Componentes ainda são funções por painel

## T30 · A bússola deve ser um instrumento confiável e contextual

- **Sistema:** Bússola
- **Sintoma:** Lados trocados, salto perto dos polos, agulha torta sem aviso
- **Evidência:** Teste em 16 direções; salto de 180°
- **Causa confirmada:** cena é desenhada espelhada; norte trocava de fórmula
- **Risco:** Médio
- **Solução:** Um só norte e leste; aviso de campo magnético
- **Arquivos:** core/compass.rs, hud_ui.rs
- **Testes:** 4 testes de compass.rs; the_strip_turns_with_the_view; visto girando
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T31 · O mapa planetário deve representar posição, orientação e descoberta

- **Sistema:** Mapa
- **Sintoma:** Seta do jogador espelhada
- **Evidência:** Mesma da 30
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Mesmos eixos em todos os mapas; zoom local
- **Arquivos:** planet_scanner.rs, minimap.rs
- **Testes:** names_and_coordinates_follow_the_same_axes
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T32 · Mapas precisam distinguir dado conhecido de dado inferido

- **Sistema:** Mapa
- **Sintoma:** Estimativa parecia fato
- **Evidência:** Captura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Chão visto nítido; o resto pálido, com "estimativa orbital"
- **Arquivos:** game/explored.rs, planet_scanner.rs
- **Testes:** walking_surveys_and_orbit_does_not
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T33 · A navegação precisa permitir marcadores pessoais e compartilhados

- **Sistema:** Marcadores
- **Sintoma:** Décimo marcador apagava o primeiro
- **Evidência:** Leitura
- **Causa confirmada:** lista truncada em 9
- **Risco:** Médio: save
- **Solução:** Nome, tipo, lista maior e envio aos amigos
- **Arquivos:** game/waypoints.rs, marks_ui.rs
- **Testes:** 3 testes de waypoints.rs
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T34 · A navegação espacial deve responder perguntas simples com poucos passos

- **Sistema:** Mapa estelar
- **Sintoma:** Resposta exigia muitos passos
- **Evidência:** Leitura
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Ficha responde perigo, rende e falta
- **Arquivos:** expedition.rs, nav_ui.rs
- **Testes:** the_worst_uncovered_danger_comes_first…
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T35 · Os corpos celestes próximos devem ser visíveis uns dos outros quando a geometria permitir

- **Sistema:** Céu
- **Sintoma:** Corpos vizinhos visíveis?
- **Evidência:** Luas, anéis, sóis e cometa já desenhados
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** rendering/sky_v10.rs
- **Testes:** the_star_rises_in_the_east_and_sets_in_the_west
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Planetas vizinhos só como ponto de luz

## T36 · O HUD deve comunicar coordenadas sem exigir leitura constante

- **Sistema:** Coordenadas
- **Sintoma:** Leitura cansativa
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Latitude e longitude nos mapas, direção na faixa
- **Arquivos:** core/compass.rs
- **Testes:** names_and_coordinates_follow_the_same_axes
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T37 · O mapa deve ajudar a planejar rotas, não só mostrar pontos

- **Sistema:** Rotas
- **Sintoma:** Só havia o ponto
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Dois caminhos com custo e risco
- **Arquivos:** game/route.rs
- **Testes:** 3 testes de route.rs
- **Estado:** validado
- **Dívida técnica:** Não contorna cavernas nem construções

## T38 · Os instrumentos devem funcionar como equipamentos e como interface

- **Sistema:** Instrumentos
- **Sintoma:** Aparelho e tela discordavam
- **Evidência:** Textos com seta partiam do corpo mesmo pilotando
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Partem de onde o jogador está
- **Arquivos:** game/ore_detector.rs, game.rs
- **Testes:** testes do detector
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T39 · A interface de descoberta deve transformar escaneamento em conhecimento útil

- **Sistema:** Catálogo
- **Sintoma:** Escanear só enchia a contagem
- **Evidência:** Linha com nome e tamanho
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Ficha com retrato, lugar, risco, material e dica; busca; comparação
- **Arquivos:** rendering/catalog_ui.rs, rendering/portrait.rs
- **Testes:** every_card_is_whole_and_found_by_what_it_says; every_kind_has_a_picture_of_its_own; visto na tela
- **Estado:** validado
- **Dívida técnica:** As 8 árvores gigantes ficam sem retrato: são feitas de blocos do mundo

## T40 · A HUD deve ser testada em movimento e sob pressão

- **Sistema:** HUD em ação
- **Sintoma:** Boa parada, ruim em voo
- **Evidência:** Capturas em voo e no nado
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Painel de voo próprio; menos clarão e tremor
- **Arquivos:** flight_ui.rs, preferences.rs
- **Testes:** numbers_and_headings_read_plainly
- **Estado:** implementado
- **Dívida técnica:** Falta jogar sob pressão com uma pessoa

## T41 · A SSTO precisa ser tratada como um veículo central de gameplay

- **Sistema:** SSTO
- **Sintoma:** Nave sem instrumentos
- **Evidência:** Captura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Velocidade, subida, chão, rumo e combustível num painel
- **Arquivos:** rendering/flight_ui.rs
- **Testes:** right_on_the_panel_is_where_d_goes
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T42 · A nave deve ter uma máquina de estados explícita

- **Sistema:** SSTO
- **Sintoma:** Estado implícito
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Um estado por vez, deduzido; casco com desgaste de batida forte, falha (sem turbo, menos empuxo, mas sobe) e conserto com aço ou na nave-mãe
- **Arquivos:** game/flight.rs, game/hull.rs, decisão 002
- **Testes:** pistas da nave; only_hard_hits_count_and_a_failing_ship_still_climbs; steel_mends_it…
- **Estado:** validado
- **Dívida técnica:** Falha única: os motores não falham em separado

## T43 · A pilotagem precisa ensinar inércia, aceleração e frenagem

- **Sistema:** Pilotagem
- **Sintoma:** Inércia sem leitura
- **Evidência:** Captura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Vetor de movimento e aviso de velocidade de descida
- **Arquivos:** rendering/flight_ui.rs
- **Testes:** numbers_and_headings_read_plainly
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T44 · Pouso e decolagem precisam de margens de segurança claras

- **Sistema:** Pouso
- **Sintoma:** Margem desconhecida
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Painel diz se o pouso é seguro
- **Arquivos:** rendering/flight_ui.rs, game/flight.rs
- **Testes:** the_ship_rests_on_a_built_platform…
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T45 · A nave deve expor seu estado sem obrigar o jogador a abrir menus

- **Sistema:** SSTO
- **Sintoma:** Estado só no menu
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Mesma da 41
- **Arquivos:** rendering/flight_ui.rs
- **Testes:** capturas
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T46 · A nave-mãe deve funcionar como base, mapa e centro de expedições

- **Sistema:** Nave-mãe
- **Sintoma:** Funções espalhadas?
- **Evidência:** Painel NAV, núcleo, estufa, museu e biosfera existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Preparação de expedição no NAV
- **Arquivos:** expedition.rs, nav_ui.rs
- **Testes:** a_whole_expedition_from_the_ship_and_back
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Sem enfermaria

## T47 · A SSTO e a nave-mãe precisam de uma relação funcional explícita

- **Sistema:** Nave-mãe e SSTO
- **Sintoma:** Relação pouco clara
- **Evidência:** Chamada, travessia e acoplagem existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** ssto.rs, travel.rs
- **Testes:** a_whole_expedition_from_the_ship_and_back
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T48 · A viagem da SSTO não deve carregar chunks planetários sem necessidade

- **Sistema:** Carregamento
- **Sintoma:** Em órbita a fila de chão continuava
- **Evidência:** Medição da fila
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Entrar em órbita cancela a fila
- **Arquivos:** voxel/streamer.rs
- **Testes:** testes do streamer
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T49 · A nave deve aproveitar o movimento do jogador para antecipar streaming

- **Sistema:** Carregamento
- **Sintoma:** Chão distante faltava em voo rápido
- **Evidência:** Medido no Windows: 117 peças a 150 m
- **Causa confirmada:** peças velhas ocupavam a memória e o detalhe vinha antes do básico
- **Risco:** Médio
- **Solução:** Peças à frente primeiro, sobra de memória reaproveitada
- **Arquivos:** voxel/horizon.rs, rendering/horizon_view.rs
- **Testes:** medição: 117 para 0 a 150 m, 1 a 1200 m
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T50 · O voo orbital e o voo atmosférico devem ser modos diferentes, mas contínuos

- **Sistema:** Voo
- **Sintoma:** Chão sumia acima de 120 m
- **Evidência:** Captura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Chão de verdade até 3 km
- **Arquivos:** game.rs (SKY_M), decisão 006
- **Testes:** capturas antes e depois
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T51 · A navegação espacial deve ter escala legível

- **Sistema:** Espaço
- **Sintoma:** Escala difícil
- **Evidência:** Leitura
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Distâncias com unidade; mapa com zoom local
- **Arquivos:** nav_map.rs
- **Testes:** numbers_and_headings_read_plainly
- **Estado:** implementado
- **Dívida técnica:** nenhuma conhecida

## T52 · A transição entre órbita e superfície deve preservar continuidade perceptiva

- **Sistema:** Descida
- **Sintoma:** Salto entre globo e chão
- **Evidência:** Captura a 1200 m
- **Causa confirmada:** cor de um bloco por célula grande
- **Risco:** Baixo
- **Solução:** Cor do chão distante é a média do entorno; tiras nas divisas corrigidas
- **Arquivos:** voxel/horizon.rs, voxel_textured.wgsl
- **Testes:** no_strip_of_land_is_forgotten_at_the_seams
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T53 · O veículo precisa possuir um modo de recuperação de falhas

- **Sistema:** Recuperação
- **Sintoma:** Nave presa
- **Evidência:** Chamada da SSTO e sinalizador de retorno existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Saída segura cobre o resto
- **Arquivos:** ssto.rs, comfort.rs, game/flight.rs
- **Testes:** a_wall_stops_the_ship_and_lets_it_leave
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Chamada não custa nada

## T54 · A Lázaro-09 precisa reagir às viagens e à passagem do tempo

- **Sistema:** Tempo
- **Sintoma:** Passagem do tempo
- **Evidência:** Memória relativística e relatório de retorno existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** docs/MEMORIA_RELATIVISTICA.md
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T55 · A nave deve tornar a preparação de expedição uma atividade útil e rápida

- **Sistema:** Preparação
- **Sintoma:** Partir às cegas
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Ficha: pior perigo sem proteção, o que levar
- **Arquivos:** expedition.rs
- **Testes:** 3 testes de expedition.rs
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T56 · O mapa de sistema precisa mostrar relações entre estrela, planetas e luas

- **Sistema:** Mapa de sistema
- **Sintoma:** Relação entre corpos
- **Evidência:** Órbitas e luas já desenhadas
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** rendering/nav_map.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T57 · Corpos celestes devem ter identidade visual mesmo quando não estão carregados como mundo

- **Sistema:** Corpos distantes
- **Sintoma:** Identidade
- **Evidência:** Globo por classe já existe
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** rendering/scene.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T58 · A classe planetária precisa afetar decisões de jogo

- **Sistema:** Classes
- **Sintoma:** Classe mudava pouco a decisão
- **Evidência:** Tabela medida
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Nenhum no terreno
- **Solução:** Perigos de 0 a 5 e traje comparados na ficha
- **Arquivos:** expedition.rs
- **Testes:** worlds_differ_in_what_they_offer
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T59 · Cada tipo de planeta deve possuir recursos com uso real na progressão

- **Sistema:** Recursos
- **Sintoma:** Elementos sem uso
- **Evidência:** Auditoria do grafo
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Refinaria e pigmentos
- **Arquivos:** fabrication.rs, decisão 005
- **Testes:** every_recipe_reaches_the_ground
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T60 · Os marcos planetários precisam justificar a viagem

- **Sistema:** Marcos
- **Sintoma:** Valor da viagem
- **Evidência:** Maravilhas, ruínas e arcas já têm recompensa
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Marco desconhecido sem nome até a visita; lista das maravilhas que faltam em lugares como este
- **Arquivos:** planet_scanner.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T61 · A exploração precisa evitar a repetição de recompensas sem perder a coerência procedural

- **Sistema:** Variedade
- **Sintoma:** Repetição
- **Evidência:** Medido em 700 sistemas
- **Causa:** não confirmada
- **Risco:** Mudar geração pede v22
- **Solução:** Mantido
- **Arquivos:** docs/audits/classes_e_recursos.md
- **Testes:** class_table
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T62 · A distância espacial deve influenciar o planejamento sem tornar o jogo tedioso

- **Sistema:** Viagem
- **Sintoma:** Distância sem peso
- **Evidência:** Cruzeiro relativístico e combustível existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** travel.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T63 · A geração de planetas precisa preservar compatibilidade visual e de gameplay

- **Sistema:** Geração
- **Sintoma:** Mudança silenciosa de mundos
- **Evidência:** Terrenos congelados por versão
- **Causa:** não confirmada
- **Risco:** Alto se mudar
- **Solução:** Nenhuma mudança: terreno continua v21
- **Arquivos:** universe/frozen_terrain.rs
- **Testes:** testes de terreno congelado
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T64 · Planetas precisam ter uma ficha de expedição que seja útil, não enciclopédica

- **Sistema:** Ficha
- **Sintoma:** Enciclopédia
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Responde primeiro ao que decide
- **Arquivos:** expedition.rs
- **Testes:** the_worst_uncovered_danger_comes_first…
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T65 · A superfície deve ter pontos de interesse que conversem com sensores e mapa

- **Sistema:** Pontos de interesse
- **Sintoma:** Sensor e mapa separados
- **Evidência:** Leitura
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Mesma direção e mesmo nome nos dois
- **Arquivos:** game.rs, game/waypoints.rs
- **Testes:** testes de marcadores
- **Estado:** implementado
- **Dívida técnica:** Assinatura própria por tipo de lugar

## T66 · O detector de minério precisa ser uma ferramenta de exploração, não um botão que revela tudo

- **Sistema:** Detector
- **Sintoma:** Entregava o bloco exato
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Longe dá a região com margem; 11 minérios e a meta
- **Arquivos:** game/ore_detector.rs, decisão 007
- **Testes:** a_far_echo_is_a_region_and_a_close_one_the_block
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T67 · Mineração precisa ter etapas e decisões reconhecíveis

- **Sistema:** Mineração
- **Sintoma:** Etapas
- **Evidência:** Busca, ferramenta, sondagem e refino existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Detector e meta ligam as etapas
- **Arquivos:** game/goal.rs
- **Testes:** the_goal_walks_the_player_from_the_ground_to_the_item
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T68 · Recursos precisam de proveniência e propriedades materiais

- **Sistema:** Materiais
- **Sintoma:** Proveniência
- **Evidência:** Geoquímica e laboratório portátil existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** geochemistry.rs, fieldlab.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Item na mochila não lembra de onde veio

## T69 · A árvore de crafting precisa ser um grafo de processos, não uma lista de receitas

- **Sistema:** Fabricação
- **Sintoma:** Lista sem caminho
- **Evidência:** Auditoria do grafo
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Cadeia completa do chão ao item
- **Arquivos:** production.rs, crafting_ui.rs
- **Testes:** the_chain_uses_what_is_at_hand_and_says_what_is_missing
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T70 · Máquinas precisam formar linhas de produção legíveis

- **Sistema:** Máquinas
- **Sintoma:** Linha ilegível; Refinaria vazia
- **Evidência:** 0 receitas na Refinaria
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Toda bancada faz algo; cadeia mostra a máquina
- **Arquivos:** production.rs, fabrication.rs
- **Testes:** every_bench_makes_something_and_no_element_is_a_slog
- **Estado:** validado
- **Dívida técnica:** Sem esteiras entre máquinas

## T71 · A progressão precisa evitar o bloqueio por recurso de um único planeta

- **Sistema:** Progressão
- **Sintoma:** Recurso de um planeta só
- **Evidência:** Auditoria
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Concentração por refino em mundos comuns
- **Arquivos:** fabrication.rs
- **Testes:** every_recipe_reaches_the_ground
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T72 · A pesquisa deve converter observação em desbloqueios

- **Sistema:** Pesquisa
- **Sintoma:** Observar não rendia
- **Evidência:** Laboratório portátil já dá efeitos; catálogo não dizia o uso
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Ficha do ser diz o que ele rende
- **Arquivos:** catalog_ui.rs, fieldlab.rs
- **Testes:** every_card…
- **Estado:** implementado
- **Dívida técnica:** Receitas não dependem de pesquisa

## T73 · O jogador deve poder diagnosticar por que não consegue fabricar algo

- **Sistema:** Diagnóstico
- **Sintoma:** "Não dá" sem motivo
- **Evidência:** Captura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Lista o que falta, a bancada e a cadeia
- **Arquivos:** crafting_ui.rs, production.rs
- **Testes:** the_chain_uses_what_is_at_hand…
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T74 · A economia de recursos precisa respeitar a duração do jogo

- **Sistema:** Economia
- **Sintoma:** Coleta demais
- **Evidência:** Conta pelo grafo
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Limite de trabalho por elemento conferido em teste
- **Arquivos:** production.rs
- **Testes:** every_bench_makes_something_and_no_element_is_a_slog
- **Estado:** validado
- **Dívida técnica:** Ritmo não medido com pessoas

## T75 · O pipeline de textura precisa ser entendido antes de ser refeito

- **Sistema:** Texturas
- **Sintoma:** Entender antes de refazer
- **Evidência:** Leitura da cadeia inteira
- **Causa:** não confirmada
- **Risco:** Alto se refeita
- **Solução:** Mantida
- **Arquivos:** rendering/blocks_textures.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T76 · Use bases artísticas controladas com variação procedural, não ruído sem direção

- **Sistema:** Texturas
- **Sintoma:** Ruído sem direção
- **Evidência:** Bases controladas com variação já existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** rendering/blocks_pixel.rs
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T77 · A textura precisa ser legível em todas as escalas de câmera

- **Sistema:** Texturas
- **Sintoma:** Chão distante pontilhado
- **Evidência:** Captura a 1200 m
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Mesma da 52; vidro visto de longe deixou de ser preto
- **Arquivos:** voxel_textured.wgsl
- **Testes:** capturas
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T78 · O material precisa responder ao ambiente

- **Sistema:** Materiais
- **Sintoma:** Resposta ao ambiente
- **Evidência:** Molhado, neve e corrosão existem
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Mantido
- **Arquivos:** voxel_textured.wgsl
- **Testes:** testes existentes
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** nenhuma conhecida

## T79 · A iluminação precisa sustentar leitura e atmosfera ao mesmo tempo

- **Sistema:** Luz
- **Sintoma:** Clarões
- **Evidência:** Leitura
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** Opção que reduz clarão, inclinação e brilho
- **Arquivos:** preferences.rs
- **Testes:** testes de preferências
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T80 · O som deve conectar UI, ambiente e física

- **Sistema:** Som
- **Sintoma:** Ligação com a física
- **Evidência:** Som por material, lugar e distância existia; parede não contava
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Som de bicho, tiro e trovão chega mais baixo e surdo atrás de parede
- **Arquivos:** game/muffle.rs, audio/mod.rs
- **Testes:** a_wall_dulls_what_is_behind_it_and_a_gap_does_not
- **Estado:** validado
- **Dívida técnica:** Tons gerados (gigante, diapasão) não são abafados

## T81 · A interface visual precisa ser responsiva e não esconder o jogo

- **Sistema:** Telas
- **Sintoma:** Fechamento e foco
- **Evidência:** Esc não saía das páginas do menu; listas do dossiê com 64 px
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Esc volta; setas e Tab percorrem o menu; listas abertas; janelas cabem em 1280×720, e o menu em 960×540
- **Arquivos:** keyboard.rs, menu_ui.rs, hud_ui.rs
- **Testes:** capturas
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T82 · Vesper deve participar da leitura do mundo sem substituir o jogador

- **Sistema:** Vesper
- **Sintoma:** Fala perdida
- **Evidência:** Leitura
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** O dossiê guarda 60 falas
- **Arquivos:** vesper.rs
- **Testes:** what_she_said_can_be_read_again
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T83 · A arquitetura precisa refletir os limites entre mundo, simulação e apresentação

- **Sistema:** Arquitetura
- **Sintoma:** Regra dentro da tela
- **Evidência:** run() e frame() grandes
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Alto se refeita
- **Solução:** Partes novas separadas: regra em game/, tela em rendering/
- **Arquivos:** ver mapa do sistema
- **Testes:** suíte
- **Estado:** implementado
- **Dívida técnica:** Dividir run() e frame()

## T84 · O carregamento de chunks deve respeitar o estado de gameplay

- **Sistema:** Carregamento
- **Sintoma:** Mesma prioridade em qualquer situação
- **Evidência:** Medição
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Órbita, voo rápido e pé têm prioridades próprias
- **Arquivos:** voxel/streamer.rs, voxel/horizon.rs
- **Testes:** medição no Windows
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T85 · O determinismo deve ser testado em diferentes ordens de execução

- **Sistema:** Determinismo
- **Sintoma:** Ordem de chegada
- **Evidência:** Teste novo
- **Causa:** não confirmada
- **Risco:** —
- **Solução:** Teste permanente
- **Arquivos:** universe/frozen_terrain.rs
- **Testes:** the_order_of_arrival_does_not_change_the_land
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T86 · Saves precisam persistir mudanças, não duplicar o mundo inteiro

- **Sistema:** Saves
- **Sintoma:** Duplicar mundo ou perder dados
- **Evidência:** Gravação em arquivo temporário, 2 cópias e só as diferenças
- **Causa:** não confirmada
- **Risco:** Alto se refeito
- **Solução:** Mantido; mochila perdida agora é salva
- **Arquivos:** core/save_file.rs, mothership_store.rs
- **Testes:** testes de save
- **Estado:** validado (já existia, auditado)
- **Dívida técnica:** Cópia antiga não traz de volta os blocos da mesma hora

## T87 · Multiplayer precisa compartilhar mundo sem confundir propriedade de perfil

- **Sistema:** Multiplayer
- **Sintoma:** Propriedade
- **Evidência:** Perfil é de cada jogador; mundo é de quem hospeda
- **Causa:** não confirmada
- **Risco:** Médio
- **Solução:** Marcador de amigo é cópia; nave pousada do amigo não gira
- **Arquivos:** net/party.rs, net/mod.rs
- **Testes:** a_friends_mark_is_a_copy_and_never_replaces_mine
- **Estado:** validado
- **Dívida técnica:** Não testado em duas redes reais

## T88 · As ferramentas de depuração precisam revelar o que o jogo está fazendo

- **Sistema:** Depuração
- **Sintoma:** Relato sem dados
- **Evidência:** F3 existe
- **Causa:** parcial
- **Risco:** Baixo
- **Solução:** F3+S grava um relatório do lugar
- **Arquivos:** game/snapshot.rs
- **Testes:** the_report_names_the_place
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T89 · Toda melhoria deve ter orçamento de desempenho

- **Sistema:** Desempenho
- **Sintoma:** Melhoria sem custo medido
- **Evidência:** Medições no Windows
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Médio
- **Solução:** Mesmo trajeto nas duas versões
- **Arquivos:** gameplay_baseline.md
- **Testes:** a pé: praticamente igual nas 3 classes
- **Estado:** validado
- **Dívida técnica:** Máquina mínima não testada

## T90 · A qualidade precisa ser validada em uma sessão completa, não só por testes unitários

- **Sistema:** Sessão
- **Sintoma:** Só testes pequenos
- **Evidência:** Não havia
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Baixo
- **Solução:** Expedição inteira em teste e 10 minutos automáticos no Windows
- **Arquivos:** game/expedition_run.rs
- **Testes:** a_whole_expedition_from_the_ship_and_back
- **Estado:** implementado
- **Dívida técnica:** Sessão longa com uma pessoa

## T91 · A compatibilidade deve ser uma parte do processo, não um teste final

- **Sistema:** Compatibilidade
- **Sintoma:** Quebra no fim
- **Evidência:** Campos novos têm valor padrão
- **Causa:** não confirmada
- **Risco:** Alto
- **Solução:** Saves antigos abrem; rede mudou para /22
- **Arquivos:** progression.rs, net/proto.rs
- **Testes:** names_and_types_survive_the_save_and_old_saves_open_without_them
- **Estado:** validado
- **Dívida técnica:** Os dois amigos precisam da mesma versão

## T92 · O projeto precisa de um registro de decisões técnicas

- **Sistema:** Decisões
- **Sintoma:** Sem registro
- **Evidência:** Não havia
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Nenhum
- **Solução:** docs/decisoes/
- **Arquivos:** docs/decisoes/
- **Testes:** —
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T93 · O jogo precisa de critérios objetivos de conclusão para cada melhoria

- **Sistema:** Conclusão
- **Sintoma:** "Pronto" sem critério
- **Evidência:** Não havia
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Nenhum
- **Solução:** Esta ficha: pronto só com teste ou captura
- **Arquivos:** este arquivo
- **Testes:** —
- **Estado:** validado
- **Dívida técnica:** nenhuma conhecida

## T94 · As referências de outros jogos e mods devem ser usadas por função, não como ordem de cópia

- **Sistema:** Referências
- **Sintoma:** Copiar em vez de entender
- **Evidência:** Exoverse: não achei página nem código confirmados
- **Causa confirmada:** o próprio sintoma, visto no código
- **Risco:** Direitos autorais
- **Solução:** Nada foi copiado
- **Arquivos:** —
- **Testes:** —
- **Estado:** não aplicável
- **Dívida técnica:** Falta o link da referência

## T95 · O resultado final deve ser uma experiência coesa, não uma coleção de features

- **Sistema:** Coesão
- **Sintoma:** Coleção de partes
- **Evidência:** Resumo das demais
- **Causa:** parcial
- **Risco:** —
- **Solução:** Meta, mapa, detector, ficha e treino usam os mesmos nomes e direções
- **Arquivos:** ver mapa do sistema
- **Testes:** suíte
- **Estado:** implementado
- **Dívida técnica:** Só uma pessoa jogando pode confirmar

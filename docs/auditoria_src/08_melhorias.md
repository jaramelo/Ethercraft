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

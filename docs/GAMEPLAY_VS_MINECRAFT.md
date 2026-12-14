# O que falta para o Jaramelocraft jogar no nível do Minecraft

**Data:** 28/11/2026.
**Método:** leitura do código (sistemas que existem de fato), sessões de captura do jogo rodando e comparação pilar a pilar com o Minecraft Java.
**Escala:** ✅ no nível · 🟡 existe mas raso ou com atrito · ❌ não existe.

## 1. Resumo
O Jaramelocraft já tem **mais sistemas** que o Minecraft em várias frentes: planetas inteiros, viagem espacial, traje com O₂, energia e radiação, química, culinária, fabricação em estações, sinais elétricos, domesticação, aldeões, códices, maravilhas.

O que o separa do Minecraft **não é falta de sistemas, é o laço central**: o Minecraft é jogável porque os 30 primeiros segundos de qualquer ação são instantâneos, legíveis e recompensadores. Os pontos fracos daqui:
1. **Ritmo do laço quebrar → coletar → construir.** O modo criativo quebrava um bloco a cada 2 quadros (cerca de 30 por segundo), sem intervalo; não há construção em massa.
2. **Clareza.** Há muitas barras e painéis, e o jogo não diz bem *o que fazer agora*. A Vesper ajuda, mas o objetivo ainda é texto.
3. **Criativo raso.** Tinha blocos infinitos, voo, catálogo com busca e `/gamemode`. Faltavam abas de categoria, espectador, clima e hora travados, teletransporte, ferramentas de construção (preencher, copiar, desfazer) e escolha de modo ao criar o universo.
4. **Bugs que quebram a primeira impressão** (achados ao jogar, seção 6): noite preta, inventário saindo da tela, mochila inicial quase cheia e um travamento intermitente do terreno.

## 2. Pilar a pilar

| Pilar | Minecraft | Jaramelocraft | Estado |
|---|---|---|---|
| Quebrar e colocar blocos | instantâneo, som, partícula, ritmo fixo | raycast, tempo por ferramenta, som e partículas por superfície, lajes | ✅ (o criativo ganhou o ritmo agora) |
| Escolher bloco (botão do meio) | sim | sim, inclusive no criativo | ✅ |
| Itens no chão e coleta | sim | `item_drops` | ✅ |
| Inventário, hotbar e empilhar | sim | abas, dividir pilha, organizar, depósito | ✅ |
| Fabricação | grade 3×3 aberta | estações por especialidade, receitas listadas | 🟡 mais "menu" que descoberta; ok para o tema |
| Fornalha, baú, cama, porta | sim | sim, mais forja | ✅ |
| Fome, vida, queda | sim | alimento, O₂, energia, radiação, dano de queda | ✅ (mais profundo) |
| Ciclo dia e noite | sim | por planeta, com período variável | ✅ |
| Clima | chuva, neve, trovão | 11 climas por família | ✅ |
| Luz de blocos (tocha) | sim | campo de luz por chunk, lâmpadas | ✅ |
| Água e lava que fluem | sim | fluidos de volume finito, inundação de buracos | 🟡 limitado a buracos perto do mar e salmoura |
| Inimigos noturnos | zumbi, esqueleto, creeper | 10 tipos por bioma, células hostis | 🟡 pouco aviso visual e sonoro |
| Combate corpo a corpo | cooldown, crítico, recuo | golpe, guarda, aparar, disparo, piscar, recuo, crítico no ar, faíscas | ✅ |
| Animais e criação | sim | fauna procedural, domesticação, companheiros | ✅ |
| Agricultura | sim | `farming.rs` | ✅ |
| Aldeões e comércio | sim | clados da Diáspora, códices | 🟡 comércio raso |
| Mecanismos (redstone) | profundo | fio, interruptor, lâmpada, funil, porta | 🟡 sem lógica (portas AND/OR), repetidor ou pistão |
| Estruturas para explorar | vilas, templos, fortalezas | ruínas, cidades Égide, maravilhas v9 | ✅ |
| Progressão e meta | ferro → diamante → Nether → End | níveis, traje Mark N, planetas, campanha | 🟡 meta longa existe; falta "próximo passo" sempre visível |
| Encantamentos e poções | sim | perks e culinária | 🟡 tema diferente; ok |
| Mapa | itens de mapa | minimapa, bússola e mapa (M) | ✅ |
| Conquistas | sim | 20 objetivos com XP no dossiê, catálogo de maravilhas | ✅ |
| Multijogador | sim | não | ❌ (fora do escopo: só você joga) |
| **Modo criativo** | completo | básico | 🟡 → ver seção 3 |
| Espectador | sim | não | ❌ → feito agora |
| Comandos | dezenas | 7 | 🟡 → ampliado agora |
| Escolher modo e seed ao criar | sim | seed aleatória, sem modo | ❌ → feito agora |

## 3. Modo criativo: o que o Minecraft tem, e o que entra aqui

| Recurso do Minecraft | Antes | Agora |
|---|---|---|
| Blocos infinitos, sem dano, sem fome | ✅ | ✅ |
| Voo com duplo espaço | ✅ | ✅, mais `/velocidade 1..10` |
| Quebra instantânea com intervalo de ~0,15 s | ❌ (sem intervalo) | ✅ |
| Alcance maior | ❌ | ✅ (9 m no criativo) |
| Catálogo por abas e busca | só busca | ✅ abas de categoria e busca |
| Botão do meio copia o bloco | ✅ | ✅ |
| Hotbars salvas | ❌ | ✅ `/hotbar salvar N` e `/hotbar carregar N` |
| Espectador (atravessa paredes) | ❌ | ✅ `/gamemode espectador` |
| `/time`, `/weather`, regras de hora | só `/time` | ✅ `/clima`, `/regra ciclo_dia`, `/regra clima_fixo` |
| `/tp` | ❌ | ✅ `/tp nave`, `/tp maravilha`, `/tp cima`, `/tp <dx> <dy> <dz>` |
| `/setblock`, `/fill`, `/clone` | ❌ | ✅ e mais (seção 4) |
| `/kill` (inimigos) | ❌ | ✅ `/limpar_inimigos` |
| Escolher modo ao criar o mundo | ❌ | ✅ Sobrevivência ou Criativo, e seed opcional |

## 4. O "e mais": construtor de planetas
Ferramentas do tipo WorldEdit embutidas no criativo, por comando e pelo painel **Construtor** do inventário. Todas seguem a curvatura do planeta: as coordenadas são as da face do cubo-esfera, então "plano" acompanha o chão.
- **Seleção:** `/pos1`, `/pos2` (o bloco na mira) e `/sel` (mostra o tamanho).
- **Preencher, trocar, paredes e oco:** `/preencher <bloco>`, `/trocar <de> > <para>`, `/paredes <bloco>`, `/oco <bloco>`, `/esvaziar`.
- **Formas na mira:** `/esfera <raio> <bloco>`, `/cilindro <raio> <altura> <bloco>`.
- **Área de transferência:** `/copiar`, `/colar`, `/girar` (90°).
- **Histórico:** `/desfazer` e `/refazer`, até 20 passos.
- **Limite:** 200 mil blocos por operação, e só em chunks carregados (nunca escreve em terreno que não existe).
- **Painel no inventário:** os mesmos botões, usando o bloco da mão.

## 5. Polimento feito nesta rodada
1. ✅ Intervalo de quebra (~0,2 s) e alcance de 9 m no criativo.
2. ✅ Escolha de modo e seed no "Novo universo".
3. ✅ O voo do criativo agora colide como no Minecraft (descer no chão pousa); só o espectador atravessa blocos.
4. ✅ Tecla L (salmoura de depuração) só funciona no criativo.
5. ✅ **Noite legível:** um piso de luar azulado no lugar do preto total.
6. ✅ **Inventário dentro da tela:** a janela tem largura e posição fixas e rola, e a mochila mostra as 9 colunas (antes a primeira aba e a primeira coluna ficavam fora da tela, também na sobrevivência).
7. ✅ **Mochila inicial leve:** 4 chapas de titânio e 4 de aço em vez de 12 e 12. Um jogo novo começa com 17,6 de 48 kg.
8. ✅ Catálogo criativo com 8 abas (eram cerca de 35 categorias soltas).
9. ✅ **Travamento do terreno (mundo que não aparecia):** em máquinas de 4 núcleos há um único trabalhador de malha, e o anel distante (2,5 km de terreno, planos de rios, busca de minerais) dividia esse trabalhador com os chunks. Quando o anel demorava, nenhum chunk virava malha. O cache de rios tinha 48 blocos de 512 m, menos do que o anel precisa, então o anel e a geração de chunks apagavam os planos um do outro e os refaziam sem parar.
   - **Correção:** o anel tem agora o seu próprio thread (`terrain-far`), o cache de rios subiu para 256 blocos e um vigia refaz o pedido se o anel ficar 20 s sem responder.
   - **Resultado:** 8 de 8 execuções boas, com 95–100% dos chunks carregados já com malha (antes, 40–60%). Nenhum anel passou de 2 s e o vigia nunca disparou.
   - **Diagnóstico:** `AETHER_MESH_TRACE=1` mostra a fila de malhas; há também um teste de estresse do anel em 40 mundos v8 (`probe_far_ring_never_hangs`, ignorado por padrão).

## 6. Avaliação da sessão de jogo
**Como joguei:** o jogo rodou de verdade, com capturas de tela e comandos digitados por roteiro (`AETHER_CHAT`): criativo, clima, esfera de vidro, cilindro de tábuas, desfazer e refazer, hotbar e teletransporte; mais telas de inventário, fabricação, noite, tempestade e o horizonte das maravilhas. Não deu para jogar com mouse e teclado ao vivo, então a sensação de controle (peso do pulo, ritmo de mineração na mão) não foi avaliada.

**O que já está bom de verdade:**
- **Mundo:** os planetas têm escala e variedade que o Minecraft não tem. Terraços, cavernas, vegetação por estrela, fontes termais e maravilhas que agora aparecem no horizonte.
- **Sistemas:** sobrevivência mais funda (O₂, energia, radiação, comida), combate com aparar e crítico, domesticação, sinais elétricos, objetivos com XP, uma Vesper que diz o próximo passo.
- **Criativo:** agora tem o pacote do Minecraft e mais, com o construtor (preencher, esfera, cilindro, copiar, colar, desfazer) que segue a curvatura do planeta.

**O que mais prejudica como jogo (veredito):**
1. **Estabilidade:** o mundo que às vezes não aparecia foi corrigido (item 9 da seção 5). Ainda vale rodar uma sessão longa de verdade, com voos e pousos, para confirmar.
2. ✅ **Os primeiros 10 minutos (feito):** a interface se revela aos poucos. No começo aparecem só as barras, a hotbar, a Vesper e uma linha curta de **OBJETIVO** no canto superior esquerdo; a bússola chega com a primeira picareta, e o minimapa e a telemetria com a fornalha. A telemetria aparece antes se o mundo tem perigo para o traje. Quem prefere tudo desde o início marca "Interface completa desde o início" nas configurações.
3. ✅ **Fabricação (feito):** o topo da aba Fabricação mostra "PRONTO PARA FABRICAR": até 4 ferramentas, armas, peças de traje, comidas ou estações que dá para fazer agora, com o item do objetivo marcado com ★. A linha de objetivo avisa quando os materiais já estão prontos.
4. **Legibilidade do perigo:** inimigos à noite têm som, mas pouco aviso visual de longe. Um contorno ou olhos brilhantes ajudariam.
5. ✅ **Ritmo (feito):** quando os passos guiados acabam, a linha de objetivo passa a mostrar a próxima meta não cumprida ("Meta: Domesticar um animal · +25 XP").

**Nota honesta:** como mundo e como sistema, já passa do Minecraft em profundidade. Como jogo (clareza, ritmo, estabilidade), ainda está abaixo; diria 6 de 10 hoje. Os itens 1, 2 e 5 levam a 8 sem conteúdo novo.

## 7. Sessão jogada por bot (29/11/2026)
**Como:** um bot de QA (`AETHER_AUTOPLAY_SECONDS`) jogou sobrevivência com as regras reais (sem criativo, sem teletransporte), num mundo v9, por cerca de 15 minutos somando várias sessões. Ele segue o objetivo, nada, cava, come e luta. Os registros saem em `[PLAY]`, com uma foto a cada 2 minutos.

**Bugs achados e corrigidos:**
- **Nadar sobre oceano fundo apagava o mundo.** A altitude a pé era medida até o fundo do mar; acima de 120 m o jogo achava que estava "em órbita" e descarregava todos os chunks e o anel distante. Agora mede-se da superfície da água.
- **A primeira picareta era impossível em mundos de rocha sedimentar.** Calcário, arenito, folhelho, mármore, halita e gipsita não contavam como "rocha" para fabricar. Agora contam (o limite de dureza das receitas avançadas continua).

**Problemas que continuam:**
- **Pouso no mar:** o pouso de teste caiu a 300 m da costa, e o bot gastou cerca de 2 minutos nadando até a terra. Um jogador novo passaria pelo mesmo; o pouso deveria preferir terra firme.
- **Travadas de 4 a 6 s na tela** de vez em quando, nos primeiros minutos, enquanto o terreno carrega (2 em 4 minutos na última sessão). Melhorou muito depois da correção da altitude, mas não sumiu.
- **O primeiro objetivo é lento:** cavar a superfície dá sedimento e amostras de elementos antes de chegar à rocha, e a mochila de 48 kg enche de terra. Sugestão: aceitar sedimento, ou dar a picareta inicial no kit.
- **O anel distante ainda leva de 2 a 17 s** quando disputa CPU com a geração em máquinas de 4 núcleos. Não trava mais o mundo, mas o horizonte demora a aparecer.

**Veredito:** o jogo roda estável a 50–60 FPS depois de carregar, e os sistemas funcionam (nado, coleta, ímã de itens, objetivos, HUD progressivo). O que mais atrapalha a experiência é o começo: pousar longe da terra, travadas no carregamento e a demora para conseguir a primeira rocha. Esses três pontos são a próxima prioridade.


# Jaramelocraft — Plano da Beta 0.02

Este plano saiu da entrevista de 70 perguntas feita em 28/11/2026. As respostas estão no fim do documento.

## Diretrizes gerais
- **Metade polimento, metade conteúdo novo.** Sem prazo. Por enquanto, só o autor joga.
- **Tom:** equilíbrio entre risco e exploração. As referências são Starbound, Subnautica, Minecraft técnico e No Man's Sky.
- **Sessões longas (2 h ou mais).** O conteúdo precisa sustentar progressão de longo prazo.
- **Pode quebrar saves.** Mesmo assim, quando isso for possível sem esforço demais, um universo novo é melhor que corromper um antigo.
- **Nada é intocável.** Tudo pode ser melhorado.
- **Máquina-alvo:** i5-4590 com RX 580. A meta é 60 FPS, com predefinições baixo/médio/alto.
- **Os três maiores incômodos hoje:** inventário e menus, não saber o que fazer, repetição.

## Fases (ordem recomendada)
Cada fase termina com tudo compilando, todos os testes passando e uma sessão jogada.

### Fase 1 — Base técnica e interface
1. Dividir o `window.rs` em módulos (eventos, painéis, sessão, render), sem mudar nada visível.
2. **Inventário com abas** numa janela só: Mochila, Fabricação, Traje e Amostras.
3. **Aba de Amostras:** elementos e materiais ficam fora da mochila, com pilhas de 256.
4. Botão **Enviar para a nave**, usável à distância, com custo de bateria. Ele alimenta o **depósito grande** da nave-mãe.
5. **Escala de interface** no menu (75% a 200%).
6. **Bússola** no topo da tela com nave, mochila perdida, objetivo e marcadores.
7. Tela de **controles** no primeiro boot e no menu. O remapeamento de teclas fica para depois (prioridade baixa).
8. **Predefinições gráficas** baixo/médio/alto e benchmark no i5-4590 com RX 580.

**Estado da Fase 1 (28/11/2026):** itens 1–7 implementados, com 381 testes passando. Falta só o benchmark do item 8.
- O `window.rs` caiu de 3.436 para 1.155 linhas. O código foi para os módulos `viewport_setup`, `viewport_frame`, `diagnostics` (cenários de QA) e `keyboard`.
- **Estojo de amostras:** 81 espaços, só para elementos, componentes impressos e materiais complexos, em pilhas de 256. Novos pesos por unidade: elemento 0,05 kg, material 0,1 kg, componente 0,25 kg.
- **Depósito da nave:** guarda até 50.000 unidades e é salvo junto com a nave-mãe.
  - Enviar de um planeta custa 0,6% de bateria por kg, com mínimo de 1%.
  - O envio nunca deixa a bateria abaixo de 15%.
  - Retirar itens só funciona a bordo.
- **Predefinições gráficas:**
  - Baixo: 2 chunks, sem sombras, nuvens ou grama.
  - Médio: 3 chunks, com tudo ligado (é o padrão antigo).
  - Alto: 5 chunks, com tudo ligado.
  - Mexer em qualquer opção muda para Personalizado.

### Fase 2 — Primeira hora e a Vesper morcega
1. A **Vesper vira mascote morcega**, fofa e sarcástica:
   - visual no HUD;
   - mais falas, com personalidade;
   - bipes de voz robótica sintetizados.
2. **Tutorial guiado** nos primeiros 10 minutos, com checklist de objetivos.
3. **Waypoint** do objetivo atual, desativável no menu.
4. Painel **passo a passo** para a impressora e a primeira bancada. A meta é chegar à primeira bancada em uns 20 minutos.
5. **Kit inicial:** picareta simples, comida e um pouco de O₂ extra.
6. O primeiro pouso é sempre num mundo seguro.
7. **Dicas de carregamento** novas, com o humor da Vesper.
8. A mochila perdida não some mais: vira um baú/túmulo permanente no local da morte.

### Fase 3 — Progressão e economia (P5 incluída)
1. **Ferramentas Mark I–VI e drone** (fase P5).
2. **Receitas para os 12 elementos sem uso:** ligas, consumíveis e componentes.
3. **Cadeia própria para os 6 recursos exclusivos da v8**, até um item especial.
4. Geoscan e mapa mostram onde achar platina, irídio, ósmio e ródio.
5. **Consumíveis:** iodo, antídoto e kit médico, feitos na Bancada Química.
6. **Doença leve:** comer cru ou beber água suja dá penalidades temporárias.
7. **Lojas por vila:** cada clado compra e vende coisas diferentes.

### Fase 4 — Nave-mãe viva e viagem
1. **Todas as bancadas** podem ser instaladas a bordo.
2. **Energia e água** na nave: reator, painéis, reciclagem e módulos que fazem a nave crescer.
3. **SSTO:** combustível barato, avarias com reparo e nunca destruída.
4. **Salto interestelar:** desgaste da nave e eventos narrativos durante a viagem.
5. **Diário de viagens** com registro automático, marcadores e notas no mapa.
6. **Vilas:** missões, defesa contra ataques Égide e recrutamento de aldeões para a nave.
7. **Final jogável:** pousar na Terra e explorar um mapa final (o Núcleo Estelar continua exigindo o Fabricador Mestre).

### Fase 5 — Combate e fauna
1. **Feedback de combate:** tremor de câmera, micro-pausa no acerto (hit-stop) e impactos mais fortes.
2. **Muitos tipos de robô Égide:** atiradores, investida, tanques, voadores e esquadrões.
3. **Colosso** com 2 a 3 fases e padrões de ataque aprendíveis.
4. **Fauna:** presas fogem, neutros revidam se provocados, predadores caçam à noite e mundos hostis têm espécies perigosas.

### Fase 6 — Mundo e clima (quebra a compatibilidade)
1. **Relevo de quilômetros** (montanhas e cânions) em todos os mundos. Muda a worldgen, então pede universo novo.
2. **Clima:**
   - todo tipo conhecido e teoricamente possível;
   - ventania que empurra;
   - neblina densa;
   - tempestade de areia com dano;
   - raios que caem perto do jogador.
3. **Estações do ano** visíveis.
4. **Líquidos:** vários tipos além da água, com correnteza, ondas, reflexos e vida aquática.
5. **Cavernas** mais perigosas (gás, desabamento), mais bonitas (cristais, lagos, bioluminescência) e com minérios raros.

### Fase 7 — Áudio
1. **Música reativa:** camadas que entram com perigo, vida baixa e descoberta.
2. **Silêncio planejado** entre as faixas.
3. **Voz própria por espécie**, sintetizada a partir do genoma do animal.
4. **Áudio espacial do ambiente local:** rio, cachoeira, fogo e lava.
5. **Refazer os sons que incomodam:** passos, cliques da interface e camadas de ambiente.

### Fechamento
- Versão **Beta 0.02**, em ZIP como hoje, com `NOTAS-DA-VERSAO.txt`.

## Respostas da entrevista
| # | Resposta | # | Resposta |
|---|---|---|---|
| 1 | 50/50 | 36 | Doença leve |
| 2 | Só eu | 37 | Tremor, micro-pausa no acerto, sons mais fortes |
| 3 | Sem prazo | 38 | Muitos tipos de robô |
| 4 | 2 h ou mais | 39 | Colosso com 2–3 fases |
| 5 | Equilíbrio | 40 | Presas fogem, revidam, predadores noturnos, espécies perigosas |
| 6 | Inventário, não saber o que fazer, repetição | 41 | Todas as bancadas a bordo |
| 7 | Tudo pode ser mexido | 42 | Energia e água na nave |
| 8 | Pode quebrar saves | 43 | Combustível barato |
| 9 | Beta 0.02 com notas | 44 | SSTO danificada, nunca destruída |
| 10 | Starbound, Subnautica, Minecraft técnico, No Man's Sky | 45 | Eventos só narrativos |
| 11 | Controles no boot e no menu | 46 | Desgaste |
| 12 | Tutorial guiado | 47 | Concorda com o Núcleo no Fabricador Mestre |
| 13 | Mais falas; mascote morcega fofa e sarcástica | 48 | Final jogável |
| 14 | Bipes e voz robótica | 49 | Diário com notas |
| 15 | Primeiro pouso seguro | 50 | Missões, defesa, recrutamento |
| 16 | Waypoint desativável | 51 | Estações do ano |
| 17 | Passo a passo na tela | 52 | Todo clima possível, vento, neblina, areia, raios |
| 18 | Primeira bancada em ~20 min | 53 | Relevo em todos os mundos |
| 19 | Dicas com humor da Vesper | 54 | Vários líquidos, correnteza, ondas, reflexos, vida aquática |
| 20 | Kit básico | 55 | Cavernas perigosas, bonitas e úteis |
| 21 | Aba de amostras | 56 | Áudio espacial do ambiente local |
| 22 | Pilha de 256 | 57 | Música reativa |
| 23 | Envio à distância com custo de energia | 58 | Pausas entre as faixas |
| 24 | Criar receitas | 59 | Voz por espécie |
| 25 | Cadeia própria para os exóticos | 60 | Passos, interface e ambiente incomodam |
| 26 | Geoscan e mapa mostram | 61 | Teclas: prioridade baixa |
| 27 | Ainda não chegou ao Mark V | 62 | Sem gamepad |
| 28 | Lojas por vila | 63 | Escala de interface |
| 29 | Depósito na nave | 64 | Sem modo daltônico |
| 30 | P5 agora | 65 | Bússola |
| 31 | Ainda não viu a telemetria | 66 | Inventário com abas |
| 32 | Oxigênio está bom | 67 | i5-4590 com RX 580 |
| 33 | Sem níveis de dificuldade | 68 | 60 FPS com predefinições |
| 34 | Mochila sem prazo | 69 | Dividir o `window.rs` primeiro |
| 35 | Consumíveis sim | 70 | ZIP como hoje |

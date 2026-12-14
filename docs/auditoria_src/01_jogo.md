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

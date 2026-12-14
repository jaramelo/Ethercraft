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

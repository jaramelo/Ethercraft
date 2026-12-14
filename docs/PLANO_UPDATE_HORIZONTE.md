# PLANO DO UPDATE "HORIZONTE" · Beta 0.02

> Documento de desenvolvimento do Jaramelocraft.
> Base: entrevista de **70 perguntas** respondida em **11/12/2026** no OpenCode.
> Este plano refina e, onde houver conflito, substitui `PLANO_BETA_0.02.md`.
> Nada aqui foi implementado ainda: é especificação para execução.

---

## 0. Ficha do update

| Campo | Decisão |
|---|---|
| Nome | **Horizonte** |
| Versão | **Beta 0.02** |
| Público | Amigos do autor |
| Máquina-alvo | i5-4590 + RX 580 |
| Meta de desempenho | **30 FPS estáveis** |
| Prazo | Sem prazo |
| Entrega | **Um update só**, em ZIP com notas |
| Worldgen | **v9 é o padrão** dos universos novos |
| Saves | Podem quebrar; universos novos são a experiência-alvo |
| Idioma | Só português (PT-BR) |
| Critério de pronto | **Jogável e divertido** |
| Maior risco | Qualidade e diversão |

**Regra que continua valendo:** nada neste update apaga ou escreve em
`D:\aether_engine\saves\`. "Saves podem quebrar" significa que o update não
se compromete com a compatibilidade de conteúdo antigo, **não** que arquivos
serão removidos. Saves antigos continuam no disco e carregam com a
`generation_version` gravada, como já acontece entre v2 e v9.

---

## 1. Resumo das decisões da entrevista

- **Escopo:** as seis frentes entram no mesmo update: Cultura e Fundação,
  Progressão P5, Nave viva P6, Mundo e clima, Combate e fauna e Polimento.
- **Obrigatório mesmo se faltar tempo:** Polimento, Nave viva (P6) e
  Combate e fauna.
- **Primeira frente a começar:** Mundo e clima.
- **Pode esperar:** final jogável na Terra e música reativa.
- **Corte se atrasar:** Cultura é a primeira a sair.
- **Profundidade:** Cultura completa, Arqueologia completa, fazendas
  completas, ferramentas Mark I–VI completas, drone com as quatro funções,
  P6 completo.
- **Mundo:** relevo atual mantido, tectônica de placas com vulcões, rios com
  lagos e deltas, todos os fenômenos de clima pedidos, líquidos completos,
  cavernas em todas as frentes, as 10 classes novas da v9.
- **Nave:** todas as bancadas, energia ZPE, reciclagem parcial de água,
  módulos nas salas existentes, casco indestrutível, tripulação recrutável,
  depósito de 50.000, estufa e hidroponia, interface reaproveitada.
- **Combate:** hit-stop, sons mais fortes e partículas de impacto; 6
  arquétipos Égide; Colosso de 4 fases; fauna com 4 comportamentos; mais de
  20 criaturas; combos, aparo mais generoso e ataque carregado; várias armas
  novas; IA básica de cobertura; sem chefe novo.
- **Interface:** abas no inventário, remapeamento, gamepad, alto contraste e
  comparação de trajes.
- **Áudio:** refazer passos, cliques, ambiente, criaturas e voz do drone.
- **Técnica:** sem multiplayer, sem teste de snapshot, teste de caminhada de
  2 km, benchmark em 3 máquinas, predefinições revistas para 30 FPS, Clippy
  `-D warnings` não é gate, ZIP com notas.
- **Documentos a atualizar no fim:** `PROGRESSAO.md`, `PENDENCIAS.md`,
  `WORLDGEN_V9.md`, `MARAVILHAS_PLANO.md`, `LEIA-ME`/`BETA-0.01.txt` e
  `AGENTS.md`.

O registro completo das 70 respostas está no Apêndice A.

---

## 2. Regras de execução do update

1. **Um update só.** Nada é publicado pela metade; cada frente termina
   compilando e testada antes de a próxima começar.
2. **v9 é o padrão.** Universos novos nascem v9 (marcador `0xA379`).
3. **v8 continua congelada.** `v8_universes_are_frozen_for_v9_work` e
   `universes_before_v8_are_frozen` nunca podem ser "atualizados para passar".
4. **Conteúdo v9 atrás de `formation::v9(seed)`.** Sem o portão, a mudança
   altera universos v8 e o teste falha.
5. **Nunca tocar em `saves/`.** Nem em testes, nem em scripts de QA.
6. **Arte própria.** Nada de copiar texturas, nomes ou estruturas do
   Minecraft: só a função dos blocos.
7. **Sem alienígenas.** Toda vida descende da Terra ou da bioengenharia da
   Diáspora.
8. **Orçamento de 30 FPS.** Toda feature nova precisa caber no frame da
   máquina-alvo com as predefinições baixo/médio.
9. **Pronto = jogável e divertido.** O documento é longo, mas a medida final
   é a sessão jogada de 2 h ou mais.

---

## 3. Mapa do escopo

| Frente | Prioridade | Obrigatória | Ordem |
|---|---|---|---|
| A · Mundo e clima | Alta | Não (mas começa primeiro) | 1 |
| B · Nave viva (P6) | Alta | **Sim** | 2 |
| C · Progressão P5 | Média | Não | 3 |
| D · Cultura e Fundação | Média | Não (corta primeiro) | 4 |
| E · Combate e fauna | Alta | **Sim** | 5 |
| F · Polimento e correções | Alta | **Sim** | 6 (contínua) |

A ordem diz *quando começa*, não *quando termina*: polimento e testes
acontecem em todas as fases.

---

# FRENTE A · MUNDO E CLIMA

**Objetivo:** o mundo v9 deixa de ser um cenário bonito e vira um sistema
com água, clima, cavernas e biomas que mudam o que o jogador faz.

**Decisões da entrevista:** relevo atual, placas + vulcões, rios + lagos +
deltas, todos os fenômenos de clima, líquidos completos, cavernas
completas, 10 classes novas, gameplay real, saves descartáveis.

## A.1 Relevo e tectônica

- Mantém a amplitude atual (limite fixo da `planet.rs`), para não exigir
  reengenharia do planner de chunks.
- A novidade é a **distribuição**, não a altura:
  - placas com bordas convergentes geram cordilheiras e fossas alongadas;
  - bordas divergentes geram vales de rifte;
  - vulcões alinhados às bordas e pontos quentes;
  - cones de escória, mesas basálticas e derrames de lava reaproveitam
    `formations.rs` e `relief_v8.rs` dentro da v9.
- Determinismo: tudo deriva da seed do planeta e da célula de placa.
- A v8 continua com o relevo atual; o código novo só roda em `v9(seed)`.

**Arquivos prováveis:** `src/universe/geology.rs`, `src/universe/relief_v8.rs`,
`src/universe/formations.rs`, `src/universe/planet.rs`.

**Aceite:**
- [ ] Um mesmo seed v9 gera o mesmo planeta em duas execuções.
- [ ] A borda de placa é detectável no relevo (crista ou rifte contínuo).
- [ ] Nenhum teste da v8 muda de valor.

## A.2 Hidrologia

- **Rios continentais** com caminho garantido até o mar.
- **Vazão acumulada:** afluentes engrossam o rio; a largura segue a vazão.
- **Lagos com saída:** todo lago grande drena por um rio.
- **Cachoeiras** nos degraus de relevo, com leito de espuma.
- **Deltas e estuários** na foz, com pântano de planície.
- **Rios subterrâneos** ligados à hidrologia da superfície e às cavernas.
- **Gelo:** a água congela em mundos frios e evapora em mundos quentes.

**Arquivos prováveis:** `src/universe/hydrology.rs`,
`src/simulation/fluids.rs`, `src/simulation/environment.rs`.

**Aceite:**
- [ ] Nenhum rio termina "no nada" numa amostragem de 1.000 planetas.
- [ ] A vazão de um trecho nunca é menor que a da nascente.
- [ ] Lagos com saída não sobem além da borda.
- [ ] A v8 não recebe nenhum rio novo.

## A.3 Clima e estações

Entram todos os fenômenos pedidos:

| Fenômeno | Efeito |
|---|---|
| **Vento que empurra** | Força lateral no jogador, na SSTO e nas partículas; direção por região e altitude. |
| **Neblina densa** | Visibilidade curta; LOD e sombra ajustados; sons abafados. |
| **Tempestade com dano** | Areia, ácido ou detritos ferem sem traje; aviso da Vesper. |
| **Raios no jogador** | Descarga telegrafada perto do jogador; dano e flash; risco maior em campo aberto. |
| **Estações do ano** | Ciclo no calendário do universo que desloca temperatura, chuva e cor do céu. |

- Todo o clima continua determinístico por seed e tempo.
- Os cinco perigos do traje passam a responder ao clima (calor, frio,
  pressão, radiação, corrosão).
- Mundos de v8 mantêm o clima discreto atual.

**Arquivos prováveis:** `src/simulation/environment.rs`,
`src/simulation/climate.rs`, `src/rendering/sky_profile.rs`,
`src/rendering/clouds.rs`, `src/audio/mix.rs`.

**Aceite:**
- [ ] Vento desloca o jogador parado ao ar livre em dia de vendaval.
- [ ] Raio nunca atinge dentro de abrigo.
- [ ] A estação do ano muda a temperatura média do planeta.
- [ ] Clima é igual em duas execuções com o mesmo tempo.

## A.4 Líquidos

- **Vários tipos:** água, salmoura, ácido, metano, nitrogênio, lava.
- **Correnteza:** fluido com direção e velocidade.
- **Ondas:** mar com movimento visual e sombra própria.
- **Reflexos:** superfície refletindo céu e marcos próximos.
- **Vida aquática:** peixes, plantas e recifes nos mares vivos.
- **Interações novas:** portas controlam líquidos, bombas movem volume.
- Evaporação e congelamento ligados ao clima.
- O `FluidWorld` conserva volume (1..=8 por célula) como hoje.

**Arquivos prováveis:** `src/simulation/fluids.rs`,
`src/rendering/scene.rs`, `src/rendering/water_depth.rs`,
`src/universe/marine.rs`.

**Aceite:**
- [ ] Volume conservado em 1.000 ticks de simulação.
- [ ] Líquidos incompatíveis não se misturam.
- [ ] Peixe só nasce em líquido compatível com a espécie.
- [ ] O congelamento remove volume no mesmo passo em que cria gelo.

## A.5 Cavernas

Entram todas as frentes pedidas:

- grandes salões abertos ("cheese");
- túneis longos e conectados ("spaghetti");
- aquíferos e lagos subterrâneos com nível próprio;
- perigos de gás e desabamento;
- cristais, geodos e bioluminescência.

- As cavernas valem para todos os mundos v9, não só o cênico.
- Iluminação real nas câmaras fundas.
- Fauna própria de caverna (morcegos, peixes cegos) aproveitando as
  criaturas novas da Frente E.

**Arquivos prováveis:** `src/universe/caves.rs`,
`src/voxel/light.rs`, `src/simulation/block_ticks.rs`.

**Aceite:**
- [ ] Os três tipos de túnel aparecem numa amostragem de 200 planetas.
- [ ] Aquífero não vaza para o exterior do planeta.
- [ ] Gás acumulado afeta o jogador sem máscara.
- [ ] Luz de cristal ilumina só o que deve.

## A.6 As 10 classes novas de bioma (v9)

Monção, Sargaço, Líquen, Pradaria, Neblina, Torres Cársticas, Tepuis,
Cárstico Oco, Recife e Musgo-Esponja.

- Cada uma com paleta, flora, cobertura, sons e fenômenos próprios.
- Entram no catálogo sem reutilizar ids de flora existentes.
- Distribuição por família de planeta, como as classes da v8.
- Todas atrás de `formation::v9(seed)`.

**Arquivos prováveis:** `src/universe/biome.rs`,
`src/universe/ecology.rs`, `src/universe/vegetation.rs`,
`src/universe/ground_cover.rs`.

**Aceite:**
- [ ] As 10 são alcançáveis numa amostragem de sistemas.
- [ ] Nenhuma reutiliza id de flora de outra.
- [ ] O catálogo continua com ids únicos.
- [ ] A v8 mantém exatamente os biomas atuais.

---

# FRENTE B · NAVE VIVA (P6)

**Objetivo:** a nave deixa de ser um menu com corredor e vira uma base
completa.

**Decisões:** todas as bancadas, energia ZPE, reciclagem parcial de água,
módulos nas salas existentes, casco indestrutível, tripulação de aldeões,
depósito 50.000, estufa + hidroponia, mesma interface, falhas têm
consequência.

## B.1 Módulos nas salas existentes

O casco atual (37 × 9 × 61 células de 1 m) já tem três salas vazias. Cada
sala recebe **um módulo grande**, impresso na Fab-Core:

| Módulo | Função | Sala |
|---|---|---|
| **Oficina** | Montagem, Forja, Superligas e Salvamento | 1 |
| **Laboratório** | Química, Eletrônica, Refinaria e Isótopos | 2 |
| **Estufa/depósito** | Hidroponia, estufa e 50.000 unidades de depósito | 3 |
| **Estação de Trajes** | Trajes e enfermaria | integrada ao corredor |

- Todas as bancadas (Montagem, Forja, Química, Trajes, Eletrônica,
  Refinaria, Superligas, Isótopos, Salvamento e Fabricador Mestre) ficam
  disponíveis a bordo depois dos módulos.
- A interface é a mesma da superfície: o código de estação já existe em
  `fabrication::satisfies`.
- O Fabricador Mestre a bordo é o ápice: exige módulos completos.

**Arquivos prováveis:** `src/voxel/ship_grid.rs`,
`src/mothership_store.rs`, `src/fabrication.rs`,
`src/rendering/hud_ui.rs`.

**Aceite:**
- [ ] Um jogador fabrica um traje Mark I sem pousar, se tiver materiais.
- [ ] Os módulos persistem no save da nave.
- [ ] Saves antigos carregam sem módulos e sem erro.
- [ ] Nenhum módulo é injetado retroativamente.

## B.2 Energia: Extração de Energia do Ponto Zero (ZPE)

- Um **núcleo ZPE** é o gerador da nave.
- Produz energia contínua, mas não infinita de graça:
  - precisa de **refrigeração com água**;
  - tem **alinhamento** que se degrada com o uso;
  - se a água acabar, ele desliga.
- Sem energia:
  - a impressora para;
  - as luzes da nave caem;
  - a estufa perde temperatura;
  - os módulos de bancada não funcionam.
- O jogador recarrega o sistema com água e mantém o núcleo alinhado.
- É ficção científica declarada: não simula física de vácuo quântico.

**Arquivos prováveis:** `src/game.rs`,
`src/mothership_store.rs`, `src/simulation/environment.rs`,
`src/rendering/hud_ui.rs`.

**Aceite:**
- [ ] Com água zero, o núcleo desliga em no máximo 60 s.
- [ ] A impressora recusa fabricar sem energia.
- [ ] Reabastecer água religa o núcleo.
- [ ] O estado do núcleo é salvo.

## B.3 Água e reciclagem parcial

- A nave recicla parte da água usada (por exemplo, 60%).
- O restante precisa ser reposto em planetas com hidrosfera.
- Tanque com capacidade e medidor na interface da nave.
- Água serve para: refrigeração ZPE, hidroponia, tripulação e enfermaria.

**Aceite:**
- [ ] Consumo e reciclagem são conservativos dentro da margem definida.
- [ ] Sem água, hidroponia e ZPE param.
- [ ] O tanque é salvo e recarregado corretamente.

## B.4 Tripulação

- Aldeões dos clados podem ser recrutados nas vilas e levados à nave.
- Cada tripulante ocupa um posto:
  - **engenheiro:** melhora o alinhamento do ZPE;
  - **agricultor:** cuida da estufa;
  - **cozinheiro:** alimenta a tripulação;
  - **arquivista:** organiza o museu e o dossiê.
- Tripulantes precisam de cama, comida e água; sem isso, vão embora.
- Não há combate de tripulação; o casco é indestrutível.

**Aceite:**
- [ ] Recrutar e desembarcar um aldeão funciona.
- [ ] Sem comida, o tripulante parte depois de um aviso.
- [ ] A tripulação persiste no save.

## B.5 Estufa e hidroponia

- Bandejas hidropônicas com cultivos variados.
- Cogumelos em troncos.
- A estufa mantém clima mesmo em mundo hostil.
- Colheita alimenta culinária, fazendas e tripulação.
- Não é possível criar animais a bordo neste update.

**Aceite:**
- [ ] Cultivo cresce com luz artificial.
- [ ] Colheita devolve item e semente.
- [ ] Sem energia, o crescimento para.

## B.6 Casco, dano e depósito

- O casco **não pode ser danificado** neste update: sem furos por impacto,
  tempestade ou salto.
- O depósito da nave continua com **50.000 unidades**.
- O envio à distância do plano 0.02 continua valendo (custo em bateria).
- Construção de hull com blocos continua funcionando.

**Aceite:**
- [ ] Lava e tempestade não alteram o casco.
- [ ] O depósito recusa além de 50.000.
- [ ] Retirar itens só funciona a bordo.

---

# FRENTE C · PROGRESSÃO P5

**Objetivo:** fechar a progressão de ferramentas com identidade própria e um
drone auxiliar.

**Decisões:** Mark I–VI completo, todos os efeitos propostos, drone Mk I–IV
com coleta, luz, carga e análise.

## C.1 Ferramentas Mark I–VI

- Seis níveis por tipo: picareta, pá, machado, espada e lança.
- Os ids antigos 500–523 continuam carregando (migração preservada).
- Cada Mark tem nome próprio e visual próprio.
- Efeitos por Mark (todos entram):

| Ferramenta | Mark I | Mark III | Mark VI |
|---|---|---|---|
| **Picareta** | Revela veios no geoscan | Raio de revelação maior | Revela veio e camada |
| **Pá** | Cava 1 bloco | **Cava 3×3** | 3×3 com profundidade |
| **Machado** | Derruba mais rápido | Derruba galhos | **Derruba a árvore inteira** |
| **Espada** | Aparo básico | Janela de aparo maior | Custo de estamina menor |
| **Lança** | Empurrão | **Interrompe ataque** | Alcance e dano maiores |

- Nada de transformar a P5 em "só números": cada Mark tem um efeito
  verificável por teste.

**Aceite:**
- [ ] Cada Mark tem pelo menos um efeito testado.
- [ ] Ferramentas antigas continuam funcionando e reparáveis.
- [ ] A árvore derrubada pelo machado VI solta todos os itens.
- [ ] A pá 3×3 não duplica material.

## C.2 Drone auxiliar Mk I–IV

| Mk | Função desbloqueada |
|---|---|
| I | **Coleta** de drops num raio curto |
| II | **Iluminação** móvel |
| III | **Carga** extra no inventário |
| IV | **Análise** de minérios e perigos próximos |

- Acompanha o jogador, com distância máxima e bateria recarregável na nave.
- Não coleta de baú nem de outro jogador.
- Não é entidade hostil: nada hostil é salvo, e o drone não entra nessa regra.
- Interface: indicador no HUD e tecla para recolher.
- O drone não é combate automatizado.

**Aceite:**
- [ ] Drone Mk I coleta só drops do chão.
- [ ] Mk II ilumina caverna de verdade.
- [ ] Mk III respeita o limite de peso.
- [ ] Mk IV lê o minério sob o alvo.
- [ ] Recolher e soltar o drone preserva o estado.

---

# FRENTE D · CULTURA E FUNDAÇÃO

**Objetivo:** dar ao jogador coisas para criar, colecionar e exibir, e aos
cinco clados uma cultura própria.

**Decisões:** Cultura completa, museu médio de 12 vitrines, conjunto amplo
de blocos, arqueologia completa, fazendas completas.

## D.1 Bancada de Artesão

- Novo bloco de estação: **Bancada de Artesão**.
- Receitas culturais num só lugar, separadas por aba:
  - bens de consumo;
  - brinquedos;
  - artefatos;
  - substâncias;
  - música e arte;
  - culinária regional.
- Tier próprio em `fabrication::station`, acessível depois da Química.
- A estação a bordo entra pelo módulo de Oficina/Laboratório.

**Aceite:**
- [ ] A bancada é fabricada e colocada.
- [ ] Cada aba mostra só suas receitas.
- [ ] Receitas entram no teste de alcançabilidade sem ciclo.

## D.2 Bens, coleções e substâncias

- **Bens de consumo:** chá, licor, doces, perfumes; efeito positivo com
  custo (ressaca, fadiga, dependência leve).
- **Brinquedos:** pião, pipa, bonecos dos clados; colocáveis.
- **Artefatos:** achados da arqueologia e da cultura, exibíveis.
- **Substâncias:** reagentes culturais usados em culinária e arte.
- **Coleções:** cada conjunto aparece no dossiê (K) com progresso.
- Nada de efeito permanente escondido: todo efeito é mostrado no tooltip.

**Aceite:**
- [ ] Todo bem tem efeito descrito e preço.
- [ ] A dependência leve expira e tem cura.
- [ ] Coleções contam certo e persistem no save.

## D.3 Blocos de construção

Conjunto amplo, com arte própria e a mesma *função* dos blocos de
construção do Minecraft, nunca a mesma arte:

- variantes de pedra: laje, escada, muro, tijolo;
- madeiras por espécie;
- metais;
- concreto;
- tijolos;
- vidros;
- luzes;
- tecidos em cores.

- Todos são blocos reais, colocáveis e mineráveis.
- Texturas em pixel art 64×64, como as atuais.
- Receitas baratas, sem inflar a progressão industrial.

**Aceite:**
- [ ] Todo bloco tem item, receita e textura.
- [ ] Nenhum reutiliza id de bloco existente.
- [ ] Lajes e escadas conservam material (teste existente).

## D.4 Culturas dos cinco clados

Para Kobold, Goblin, Gnomo, Fada e Teriantropo:

- **artesanato assinatura:** um bem único por clado;
- **culinária regional:** dois pratos por clado;
- **música:** um tema curto por clado;
- **arte:** um quadro ou escultura por clado;
- **paleta:** cor e material próprios;
- **coleção:** conjunto de museu por clado.

- As vilas passam a vender e comprar itens culturais (lojas por clado).
- Reputação ainda não entra; o comércio é por item.

**Aceite:**
- [ ] Os 5 clados têm os 5 itens culturais.
- [ ] Cada vila vende só o que é seu.
- [ ] Nenhum texto usa nome de povo real.

## D.5 Culinária regional

- Receitas por clado e por bioma, usando os cultivos das fazendas.
- Pratos com efeito próprio (fome + bônus curto).
- A mesa da nave aceita pratos e dá buff à tripulação.

**Aceite:**
- [ ] Ao menos 40 pratos distintos continuam sendo gerados.
- [ ] Cada prato regional usa ingrediente local.
- [ ] Comer cru continua dando doença.

## D.6 Música e arte

- Instrumentos fabricáveis e exibíveis.
- Quadros e esculturas por clado.
- A música é a das 20 faixas: este update **não** faz música reativa.
- O dossiê lista as peças obtidas.

**Aceite:**
- [ ] Instrumentos tocam o tema do clado.
- [ ] Quadros são colocáveis e mostram a arte.
- [ ] Nada de música reativa entra por engano.

## D.7 Fazendas completas

- **Cultivos variados:** novas espécies comestíveis e industriais.
- **Criação de animais:** cercados, cochos, reprodução e produtos.
- **Estufa e hidroponia:** cultivo em qualquer clima.
- **Apicultura:** colmeias, mel, cera e polinização.
- **Fungos:** cogumelos em troncos e estufa.

- Tudo reaproveita `simulation/livestock.rs` e `universe/food_plants.rs`.
- A estufa da nave (B.5) e a de superfície compartilham a lógica.

**Aceite:**
- [ ] Cada cultivo tem semente, crescimento e colheita.
- [ ] Abelhas polinizam só cultivos compatíveis.
- [ ] Cercado impede animal de sair.
- [ ] Fungos crescem no tronco certo.

## D.8 Arqueologia completa

- **Pincel:** ferramenta com durabilidade que revela camadas de blocos
  suspeitos nas ruínas.
- **Blocos suspeitos:** três raridades; escavar devolve artefatos.
- **Museu na nave:** 12 vitrines, uma por categoria, com ficha do achado.
- **Missões:** pedidos de museu e de vilas para encontrar peças.
- **Coleção:** progresso no dossiê.

**Aceite:**
- [ ] O pincel revela por camadas, não de uma vez.
- [ ] Escavar sem pincel quebra o bloco sem loot.
- [ ] As 12 vitrines aceitam só sua categoria.
- [ ] Missões de museu pagam uma vez.

---

# FRENTE E · COMBATE E FAUNA

**Objetivo:** o combate tem peso e a fauna tem comportamento.

**Decisões:** hit-stop, sons mais fortes, partículas de impacto; 6
arquétipos Égide; Colosso de 4 fases; 4 comportamentos de fauna; mais de 20
criaturas; combo, aparo mais generoso e ataque carregado; várias armas
novas; balanceamento sem opções de dificuldade; IA básica de cobertura; sem
chefe novo.

## E.1 Feedback de combate

- **Hit-stop:** 40–80 ms de micro-pausa no acerto.
- **Sons mais fortes:** golpe, aparo, quebra e morte com camadas.
- **Partículas de impacto:** faíscas por material, sangue por criatura.
- Não entram: tremor de câmera e números de dano.

**Aceite:**
- [ ] O hit-stop não afeta a lógica de dano.
- [ ] Partícula sai no ponto exato do golpe.
- [ ] Volumes novos respeitam o slider de efeitos.

## E.2 Robôs Égide

Seis arquétipos, todos usando `simulation/enemies.rs`:

| Arquétipo | Comportamento |
|---|---|
| **Atirador** | Mantém distância, dispara e recua. |
| **Investida** | Acelera em linha reta e para ao errar. |
| **Tanque** | Lento, muito HP, golpe pesado. |
| **Voador** | Flutua, persegue e ataca de cima. |
| **Esquadrão** | Grupos com papéis coordenados. |
| **Torreta** | Estacionária, já existe. |

- IA básica de terreno: não atravessa parede e usa cobertura simples.
- Os arquétipos aparecem em ruínas, cidades e cofres.

**Aceite:**
- [ ] Cada arquétipo tem teste de comportamento.
- [ ] Nenhum atravessa bloco construído pelo jogador.
- [ ] Esquadrão não empilha no mesmo ponto.

## E.3 Colosso de 4 fases

- Fases com padrões distintos e telegrafados.
- Cada fase muda o ataque principal.
- Vida e dano recalculados para o combate novo.
- Sem chefe novo neste update.

**Aceite:**
- [ ] A fase muda no limiar certo.
- [ ] Todo ataque tem telegrafia visível.
- [ ] A luta termina e solta o loot.

## E.4 Fauna e criaturas

- **Mais de 20 criaturas novas**, espalhadas por biomas, cavernas e oceanos.
- Comportamentos:
  - presas fogem;
  - neutros revidam se provocados;
  - predadores caçam à noite;
  - mundos hostis têm espécies perigosas.
- A fauna existente ganha os mesmos comportamentos.
- Nada hostil é salvo; animais persistidos continuam como hoje.

**Aceite:**
- [ ] Os 4 comportamentos aparecem em teste de simulação.
- [ ] Presa foge antes do alcance do ataque.
- [ ] Predador só caça de noite.
- [ ] Criatura nova pertence ao bioma certo.

## E.5 Corpo a corpo e armas

- **Combo:** sequência de golpes com o timing certo.
- **Aparo mais generoso:** janela um pouco maior, mantendo a recompensa.
- **Ataque carregado:** segurar o botão.
- **Várias armas novas**, cada uma com um papel (rápida, pesada, alcance).
- Balanceamento sem tela de dificuldade: uma curva só, ajustada.

**Aceite:**
- [ ] Combo conta e reseta corretamente.
- [ ] Ataque carregado tem custo.
- [ ] Nenhuma arma nova supera todas as outras.
- [ ] A curva inicial não mata o jogador no primeiro inimigo.

---

# FRENTE F · POLIMENTO E CORREÇÕES

**Objetivo:** o update se sente acabado.

## F.1 Interface

- **Abas no inventário:** Mochila, Fabricação, Traje e Amostras.
- **Remapeamento de teclas** com persistência.
- **Suporte a gamepad.**
- **Alto contraste** (modo daltônico) para os cinco perigos.
- **Comparação de trajes** lado a lado.

**Aceite:**
- [ ] Todo atalho pode ser remapeado e volta ao padrão.
- [ ] Gamepad navega menus e joga.
- [ ] Perigos continuam legíveis sem cor.
- [ ] Comparar dois trajes mostra os cinco perigos.

## F.2 Áudio

Refazer:

- passos (material e peso);
- cliques da interface;
- ambiente (camadas por bioma e clima);
- criaturas (vozes por espécie);
- voz do drone (bipes e alertas).

**Aceite:**
- [ ] Passo em pedra, areia, metal e água soa diferente.
- [ ] O drone tem som próprio por função.
- [ ] Ambientes não estouram com os efeitos.

## F.3 Vesper

- Mais falas e humor, com a personalidade sarcástica já estabelecida.
- Falas novas para: primeiro minério, primeira bancada, morte, tempestade,
  descoberta de maravilha, museu, fazenda e drone.
- Sem voz sintetizada nova neste update; o texto continua.

**Aceite:**
- [ ] Cada fala nova tem gatilho e cooldown.
- [ ] Nada repete a cada frame.
- [ ] Texto respeita UTF-8.

## F.4 Correções obrigatórias

- **Painel NAV sumindo (N):** corrigir a causa e manter o mapa gráfico novo
  (`nav_map.rs`) com planetas do sistema e estrelas conectadas na aba
  Galáxia.
- Bugs conhecidos da auditoria: comentários defasados (0,5 m, 10 chunks,
  "Forja de Precisão") e textos de progressão antigos.
- Instalar a instrumentação: log ao abrir/fechar o NAV até o bug fechar.

**Aceite:**
- [ ] Abrir e fechar N dez vezes seguidas sempre mostra o painel.
- [ ] O log registra abertura e fechamento.
- [ ] Nenhuma constante numérica diverge da documentação.

## F.5 Desempenho e predefinições

- Revisar baixo/médio/alto para **30 FPS** no i5-4590 + RX 580.
- Benchmark em **três máquinas**: integrada, a máquina-alvo e uma alta.
- Publicar p50/p95/p99 e o pior frame.
- Se o p99 passar de 33 ms na máquina-alvo, otimizar antes de empilhar
  conteúdo.

**Aceite:**
- [ ] Três relatórios de benchmark no documento.
- [ ] Predefinições reproduzíveis.
- [ ] Nenhuma regressão no pior frame.

---

# 10. COMPATIBILIDADE E SAVES

## 10.1 Política

- **Saves podem quebrar.** O update não promete compatibilidade de conteúdo.
- **Nenhum arquivo é apagado.** `saves/` continua intocado; universos
  antigos carregam com a `generation_version` gravada.
- **Experiência-alvo:** universo novo em v9.
- **Migração só quando é barata.** Deltas de terreno não são remapeados se o
  relevo mudar: o save antigo mantém sua versão.
- **v8 fica congelada** para sempre:
  - `universes_before_v8_are_frozen`;
  - `v8_universes_are_frozen_for_v9_work`.

## 10.2 O que o jogador vê

- Aviso no menu: "Este update pode mudar mundos antigos; comece um universo
  novo para a experiência completa."
- Saves antigos listados normalmente.
- Nada de exclusão automática.

## 10.3 O que o desenvolvedor não pode fazer

- Rodar QA com `--save-dir` apontando para `saves/`.
- Apagar diretórios de universo.
- Atualizar valores de teste de congelamento para "consertar" falhas.

---

# 11. DESEMPENHO E PREDEFINIÇÕES

## 11.1 Meta

- **30 FPS estáveis** no i5-4590 + RX 580, predefinição **Média**.
- "Estável" = p99 de frame até ~33 ms e nenhum congelamento acima de 100 ms
  numa sessão de 45 s.

## 11.2 Predefinições

Revisar as atuais com medição, mantendo os três nomes:

| Predefinição | Alvo | Conteúdo |
|---|---|---|
| **Baixo** | 30 FPS em integrada | Menos chunks, sem sombras/nuvens/grama. |
| **Média** | 30 FPS na máquina-alvo | Tudo ligado, raio padrão. |
| **Alto** | Qualidade | Mais chunks e distância. |

- Mexer em qualquer opção muda para "Personalizado".
- As novas features de clima e líquidos entram no orçamento da predefinição
  Média.

## 11.3 Orçamento por área

| Área | Orçamento |
|---|---|
| Geração/malha de chunks | ≤ 8 ms por frame no pior caso |
| Upload de malha | ≤ 2 ms |
| Clima e líquidos | ≤ 2 ms |
| Partículas | ≤ 1 ms |
| Interface (todas as janelas) | ≤ 2 ms |
| Áudio | thread própria, sem pico no frame |

## 11.4 Benchmark

- Três máquinas: uma integrada, a i5-4590 + RX 580 e uma alta.
- Relatórios com p50, p95, p99, pior frame e número de chunks.
- Resultado publicado em `docs/` e citado em `PENDENCIAS.md`.

## 11.5 Interruptores de diagnóstico

- Manter `AETHER_DEBUG_HIDE` para esconder camadas.
- Novo interruptor para clima e líquidos, útil para isolar regressões.

---

# 12. TESTES E QA

## 12.1 Obrigatórios

| Teste | Por quê |
|---|---|
| **Caminhada de 2 km** | Mede frames, chunks e estabilidade. |
| **Benchmark em 3 máquinas** | Prova os 30 FPS. |
| **Snapshot por versão** | **Não entra** (decisão da entrevista). |
| **Clippy `-D warnings`** | **Não é gate** (decisão). |

## 12.2 Por frente

- **Mundo:** determinismo, rio sem fim no nada, conservação de líquidos,
  aquífero contido, 10 biomas alcançáveis.
- **Nave:** roundtrip do save, módulo persiste, ZPE desliga sem água.
- **P5:** efeito por Mark, drone por função, material conservado.
- **Cultura:** alcançabilidade de receitas, museu por categoria, missão paga
  uma vez, cultivo devolve semente.
- **Combate:** arquétipo por arquétipo, 4 fases do Colosso, 4 comportamentos
  de fauna, combo.
- **Polimento:** remapeamento persiste, gamepad, contraste, comparação.

## 12.3 Proteções que nunca podem cair

- `universes_before_v8_are_frozen`
- `v8_universes_are_frozen_for_v9_work`
- `v9_inherits_every_v8_feature_under_its_own_marker`
- roundtrip de save da nave
- `snapshots_rotate_recover_and_never_backup_corruption`

## 12.4 Sessão jogada

- Toda frente termina com uma sessão de pelo menos 30 min.
- O update inteiro termina com uma sessão de 2 h ou mais.
- Anotar: bugs, confusão, repetição e diversão.

---

# 13. ORDEM DE EXECUÇÃO E MARCOS

Sem datas. Cada marco termina compilando, com testes verdes e uma sessão
jogada.

| Marco | Conteúdo | Esforço relativo |
|---|---|---|
| **M0 · Base** | Instrumentar o NAV, congelar v8/v9, atualizar docs de estado | S |
| **M1 · Mundo e clima** | Relevo tectônico, hidrologia, clima, líquidos, cavernas, 10 biomas | XL |
| **M2 · Nave viva** | Módulos, ZPE, água, tripulação, estufa, depósito | L |
| **M3 · P5** | Ferramentas Mark I–VI e drone Mk I–IV | L |
| **M4 · Cultura** | Artesão, blocos, bens, clados, culinária, música, museu, fazendas, arqueologia | XL |
| **M5 · Combate e fauna** | Feedback, arquétipos, Colosso, criaturas, armas | L |
| **M6 · Horizonte** | Interface, áudio, Vesper, benchmark, docs, ZIP | L |

**Regra de sequência:** o M1 começa primeiro, mas o M6 acontece em paralelo
desde o início (polimento contínuo).

**Dependências:**
- M4 (fazendas) usa o cultivo da estufa de M2.
- M5 (criaturas de caverna) usa as cavernas de M1.
- M6 (benchmark) precisa de M1–M5 minimamente estáveis.

---

# 14. CRITÉRIOS DE CORTE E RISCOS

## 14.1 Corte

1. **Cultura é a primeira a sair** (decisão da entrevista).
2. As três obrigatórias ficam: Polimento, Nave viva e Combate e fauna.
3. Sem prazo, não há mais cortes: o que faltar continua no backlog.

## 14.2 Riscos

| Risco | Peso | Mitigação |
|---|---|---|
| **Qualidade e diversão** (maior risco declarado) | Alto | Sessões curtas por marco; cortar conteúdo sem alma antes de empilhar mais. |
| Escopo grande demais | Alto | Ordem por marcos; Cultura cortável. |
| Performance com clima e líquidos | Alto | Interruptores; benchmark em três máquinas. |
| Bugs de save | Médio | Rotação atômica já existe; roundtrip por frente. |
| Conteúdo demais, pouco jogo | Médio | Critério "jogável e divertido". |
| Testes longos demais | Baixo | 2 km, não 20 km. |
| Documentação divergir | Baixo | Atualização final obrigatória. |

---

# 15. DEFINITION OF DONE

O update Horizonte está pronto quando **todas** as caixas abaixo estão certas:

- [ ] As seis frentes foram jogadas, não só compiladas.
- [ ] As três obrigatórias estão completas: Polimento, P6, Combate e fauna.
- [ ] Cultura entrou, ou foi cortada formalmente.
- [ ] v9 continua padrão e v8 continua congelada.
- [ ] Nenhum save em `saves/` foi alterado pelos testes.
- [ ] O benchmark de três máquinas está publicado.
- [ ] A caminhada de 2 km está registrada.
- [ ] O painel NAV abre e fecha 10 vezes seguidas sem sumir.
- [ ] Uma sessão de 2 h foi jogada e considerada divertida.
- [ ] Os seis documentos de estado foram atualizados.
- [ ] O ZIP com `NOTAS-DA-VERSAO.txt` foi gerado e validado.

---

# 16. FORA DE ESCOPO

Decidido na entrevista:

- **Final jogável na Terra.** O epílogo continua em texto.
- **Música reativa.** As 20 faixas atuais ficam.
- **Multiplayer.** Continua solo.
- **Teste de snapshot por versão.**
- **Clippy `-D warnings` como gate.**

Backlog consolidado que este plano não cobre (vem das pendências antigas):

- anéis planetários e cinturões de asteroides;
- época orbital, inclinação e simulação de N corpos;
- coleta atmosférica em gigantes gasosos;
- um décimo primeiro tipo de maravilha clássica;
- nova geração (v10) além da v9;
- novas classes de planeta além das 60;
- chefe novo;
- dano no casco da nave-mãe.

---

# 17. DOCUMENTAÇÃO A ATUALIZAR

Obrigatórios no fim do update (decisão da entrevista):

| Documento | O que atualizar |
|---|---|
| `docs/PROGRESSAO.md` | P5/P6 concluídas, pendências reais. |
| `docs/PENDENCIAS.md` | Nova fotografia do que falta. |
| `docs/WORLDGEN_V9.md` | v9 como padrão e escopo entregue. |
| `docs/MARAVILHAS_PLANO.md` | Contagem e fases das maravilhas. |
| `docs/BETA-0.01.txt` / LEIA-ME | Texto do jogador para o Horizonte. |
| `AGENTS.md` | Arquivos novos e responsabilidades. |

Também:

- `docs/PLANO_UPDATE_HORIZONTE.md` (este documento) recebe o estado final.
- `NOTAS-DA-VERSAO.txt` entra no ZIP.
- `docs/AUDITORIA_JOGO.md` não é reescrita; ela é histórica.

---

# APÊNDICE A · AS 70 RESPOSTAS

## Rodada 1 · Direção e escopo

| # | Pergunta | Resposta |
|---|---|---|
| 1 | Tema do update | Cultura e Fundação, Progressão P5, Nave viva P6, Mundo e clima, Combate e fauna, Polimento |
| 2 | Identidade | Beta 0.02 |
| 3 | Pode quebrar saves | Pode quebrar saves |
| 4 | v9 padrão | v9 padrão |
| 5 | Entrega | Um update só |
| 6 | Prazo | Sem prazo |
| 7 | Público | Amigos |
| 8 | Máquina-alvo | i5-4590 + RX 580 |
| 9 | Desempenho | 30 FPS estável |
| 10 | Pronto | Jogável e divertido |

## Rodada 2 · Prioridade e profundidade

| # | Pergunta | Resposta |
|---|---|---|
| 11 | Obrigatórias | Polimento, Nave viva P6, Combate e fauna |
| 12 | Primeira frente | Mundo e clima |
| 13 | Pode esperar | Final na Terra, Música reativa |
| 14 | Cultura | Completa |
| 15 | Arqueologia | Completa |
| 16 | Fazendas | Cultivos, animais, estufa/hidroponia, apicultura, fungos |
| 17 | P5 ferramentas | Mark I–VI completo |
| 18 | Drone | Coleta, ilumina, carrega, analisa |
| 19 | P6 nave | Tudo |
| 20 | Final na Terra | Não |

## Rodada 3 · Mundo e clima

| # | Pergunta | Resposta |
|---|---|---|
| 21 | Relevo | Manter o atual |
| 22 | Tectônica | Placas + vulcões |
| 23 | Rios | Rios + lagos + deltas |
| 24 | Hidrologia | Lagos com saída, cachoeiras, deltas/estuários, rios subterrâneos |
| 25 | Clima | Vento, neblina, tempestade com dano, raios, estações |
| 26 | Líquidos | Vários tipos, correnteza, ondas, reflexos, vida aquática |
| 27 | Cavernas | Grandes salões, túneis, aquíferos, gás/desabamento, cristais |
| 28 | Biomas | As 10 da v9 |
| 29 | Saves de mundos | Descartar saves |
| 30 | Clima no gameplay | Gameplay de verdade |

## Rodada 4 · Nave viva (P6)

| # | Pergunta | Resposta |
|---|---|---|
| 31 | Bancadas a bordo | Todas |
| 32 | Energia | Extração de Energia do Ponto Zero (ZPE) |
| 33 | Água | Reciclagem parcial |
| 34 | Módulos | Nas salas existentes |
| 35 | Dano na nave | Não |
| 36 | Tripulação | Recrutar aldeões |
| 37 | Depósito | Manter 50.000 |
| 38 | Estufa | Estufa + hidroponia |
| 39 | Interface | Sim, a mesma |
| 40 | Falta de energia/água | Sim, com consequência |

## Rodada 5 · Combate e fauna

| # | Pergunta | Resposta |
|---|---|---|
| 41 | Feedback | Hit-stop, sons mais fortes, partículas de impacto |
| 42 | Robôs Égide | Atirador, investida, tanque, voador, torreta, esquadrão |
| 43 | Colosso | 4 fases |
| 44 | Fauna | Presas fogem, neutros revidam, predadores à noite, espécies perigosas |
| 45 | Criaturas novas | Mais de 20 |
| 46 | Corpo a corpo | Combo, aparo mais generoso, ataque carregado |
| 47 | Armas | Sim, várias |
| 48 | Dificuldade | Balancear sem opções |
| 49 | IA | Básica (terreno e cobertura) |
| 50 | Chefe | Nenhum |

## Rodada 6 · Cultura, arte, interface e áudio

| # | Pergunta | Resposta |
|---|---|---|
| 51 | Cultura primeiro | Artesão, blocos, bens/coleções, clados, culinária, música e arte |
| 52 | Museu | Médio (12 vitrines) |
| 53 | Blocos de construção | Conjunto amplo |
| 54 | Efeitos por Mark | Todos os propostos |
| 55 | Drone | Mk I–IV |
| 56 | Vesper | Mais falas e humor |
| 57 | Interface | Abas, remapeamento, gamepad, alto contraste, comparação |
| 58 | Áudio | Passos, cliques, ambiente, criaturas, voz do drone |
| 59 | Nome | Horizonte |
| 60 | Idioma | Só português |

## Rodada 7 · Técnica, testes e lançamento

| # | Pergunta | Resposta |
|---|---|---|
| 61 | Multiplayer | Não |
| 62 | Snapshot por versão | Não |
| 63 | Teste de integração | Sim, 2 km |
| 64 | Benchmark | Três máquinas |
| 65 | Predefinições | Revisar para 30 FPS |
| 66 | Clippy `-D warnings` | Não |
| 67 | Entrega | ZIP com notas |
| 68 | Docs finais | PROGRESSAO, PENDENCIAS, WORLDGEN_V9, MARAVILHAS_PLANO, LEIA-ME/BETA, AGENTS |
| 69 | Maior risco | Qualidade e diversão |
| 70 | Corte primeiro | Cultura |

---

*Fim do plano. Este documento é a especificação do update Horizonte; a execução
começa pela Frente A (Mundo e clima) e cada marco só avança com a sessão jogada.*


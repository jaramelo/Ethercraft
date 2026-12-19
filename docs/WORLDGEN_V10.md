# Worldgen v10 — plano

> Especificação desenhada a partir de **100 perguntas** respondidas em
> **11/12/2026**. A v10 vem **depois do Horizonte** e é um **mega update**.
> **Estado (19/12/2026):** padrão dos universos novos. Os itens marcados
> `[x]` estão implementados; os `[ ]` seguem pendentes. Cada planeta v10
> sorteia a própria densidade de estruturas (`formation::structure_density`).
>
> **Régua de pronto:** jogável e divertida.
> **Alvo:** i5-4590 + RX 580, **30 FPS estáveis**.
> **Estética:** visual primeiro; a simulação serve ao que se vê.

---

## 0. Ficha

| Campo | Decisão |
|---|---|
| Versão | v10, marcador **`0xA37A`** |
| Padrão | Vira o padrão dos universos novos **quando pronta** |
| Saves | **Podem quebrar**; universos novos são a experiência-alvo |
| v9 | **Congelada para sempre** |
| Classes de planeta | **Mantém 60** (variedade vem de bioma, clima, relevo, vida, maravilha e ruínas) |
| Relevo | **Amplitude atual mantida**; muda a forma, não a altura máxima |
| Órbitas | Inclinação/época só no visual; **sem N corpos** |
| Máquina | i5-4590 + RX 580 |
| Performance | Manter 30 FPS **e** enriquecer |
| Entrega | Mega update único, dentro do ciclo do Horizonte |
| Documento | Este é o `WORLDGEN_V10.md` exigido na entrevista |

**Regra permanente:** nenhum save em `saves/` é apagado ou reescrito.
"Mundo quebrado" significa conteúdo incompatível, nunca exclusão de arquivo.
A v8 e a v9 permanecem protegidas pelos testes de congelamento.

---

## 1. Princípios

1. **Mais mundo, não mais números.** As 60 classes ficam; o que muda é o
   que existe dentro delas.
2. **Visual primeiro.** Se o jogador não vê a diferença, a regra é custo sem
   retorno.
3. **Determinismo sempre.** Mesma seed, mesmo planeta, mesmo clima.
4. **A v9 nunca muda.** Todo conteúdo novo atrás de `formation::v10(seed)`.
5. **30 FPS é orçamento, não meta futura.**
6. **Cada feature tem interruptor de diagnóstico.**

---

## 2. Arquitetura e determinismo

- **Refatorar antes:** dividir os módulos grandes antes de começar.
- Novos módulos por tema:
  - `universe/relief_v10.rs` · formas de relevo;
  - `universe/tectonics.rs` · falhas, dobras e vulcões;
  - `universe/hydrology_v10.rs` · bacias, meandros e lagos;
  - `universe/climate_v10.rs` · zonas, ventos e estações;
  - `universe/atmosphere_v10.rs` · céu e composição;
  - `universe/ecology_v10.rs` · sucessão, ecótonos e reprodução;
  - `universe/structures_v10.rs` · peças encaixáveis e cidades;
  - `universe/space_v10.rs` · luas, anéis, cinturões e cometas;
  - `universe/atlas.rs` · atlas, toponímia e estratos;
  - `universe/anomalies.rs` · mundos-anomalia.
- **Marcador:** `0xA37A`; `formation::v10(seed)` é o portão único.
- **Herança:** a v10 herda v8/v9; `v8(seed)` continua significando
  "v8 ou posterior".
- **Congelamento da v9 é obrigatório:** fingerprint de sistemas, terreno,
  ecologia e vegetação, como já existe para a v8. Nunca atualizar os valores
  para um teste passar.
- **Ferramentas de debug obrigatórias:**
  - dump completo de planeta (texto/JSON);
  - mapa de calor por parâmetro (bioma, temperatura, placas);
  - perfil de tempo por etapa da geração;
  - abrir um planeta só pela seed.

**Aceite:**
- [x] `v9_universes_are_frozen_for_v10_work` existe e passa.
- [x] Um seed v10 gera o mesmo planeta em duas execuções.
- [x] Nenhum teste da v8/v9 muda de valor.

---

## 3. Escala, classes e corpos

- **60 classes mantidas.** "Mundos de cristal", "colmeia", "ovo/anômalo" e
  "errante" entram como **sabores, biomas ou anomalias** dentro das classes,
  não como ids novos.
- **Tamanhos variados:** planetas-anões, mundos pequenos e luas gigantes
  maiores que planetas.
- **Planetas menores** são o novo tom: mundos mais íntimos, horizonte perto.
- **Gigantes gasosos** ganham camadas, faixas, tempestades e luas variadas.
- **Gigantes gasosos habitáveis** em camadas altas, raros.
- **Planetas errantes** raros, de céu negro, com fontes internas de calor.
- **Habitabilidade rara e recompensadora:** a maioria é hostil.
- **Mundo-lenda:** um por região, raríssimo, catalogado no dossiê.
- **Extremos físicos:** temperatura, pressão, radiação, gravidade e marés
  extremas.
  - "Marés extremas" é característica do mundo (travamento, aquecimento),
    não simulação do nível do mar.

**Aceite:**
- [x] As 60 classes continuam alcançáveis.
- [x] Pelo menos um mundo-lenda aparece numa amostragem grande.
- [x] Errante não recebe luz de estrela.
- [x] Tamanhos novos não quebram o planner de chunks.

---

## 4. Relevo e geologia

**Amplitude atual, formas novas, tectônica mantida.**

### 4.1 Formas

Entram todas:

- **fiordes e fjords**, vales invadidos pelo mar;
- **mesetas e tepuis**, platôs com paredes;
- **campos de dunas**, incluindo estrela e barchan;
- **hoodoos e chaminés**, torres esculpidas;
- **cânions em degraus**;
- **arcos e pontes de rocha**.

### 4.2 Vulcanismo

- Cones e estratovulcões.
- Caldeiras.
- Campos de lava e tubos.
- Gêiseres e fumarolas ligados ao calor e à água.
- Cadeias alinhadas por hotspot.
- **Erupção rara** é evento: lava, cinza e tremor.

### 4.3 Impacto, erosão e depósitos

- **Crateras com densidade realista:** muitas pequenas, poucas gigantes.
- **Quatro erosões:** hídrica, eólica, glacial e costeira.
- **Depósitos:** dunas, sal e evaporitos, aluvião, turfa/carvão e cinzas
  vulcânicas.
- **Estratificação visível com cor por camada.**
  - Cada estrato tem nome e idade.
  - O dossiê cataloga o que foi visto.

### 4.4 Navegação

- Relevo escalável: o jogador sobe paredes com equipamento de escalada.
- Encostas suaves continuam caminháveis.

**Aceite:**
- [x] As seis formas aparecem em amostragem de 200 planetas.
- [x] Uma erupção altera voxels e é salva.
- [x] Estrato tem nome e idade únicos por planeta.
- [x] Escalada não atravessa parede.

---

## 5. Hidrologia

**Oceanos variados por mundo; sem marés e sem correntes.**

- Oceanos com proporção própria por planeta (mares, continentes e abismos).
- **Gelo:** calotas polares, lagos congelados, geleiras e neve acumulada.
- **Rios refinados:** meandros, margens com praias, cânions fluviais,
  bacias hidrográficas completas e planícies de transbordamento.
- **Lagos:** tectônico, vulcânico, glacial, salino e artificial (barragens).
- **Aquíferos navegáveis** em cavernas, ligados à superfície.
- **Quantidade de água depende da classe**, podendo faltar totalmente.
- **Vida aquática:** recifes, cardumes, predadores, plantas e
  bioluminescência.
- **Sem efeito de maré/corrente no gameplay** (decisão explícita).

**Aceite:**
- [x] Nenhum rio termina no nada; bacias fecham.
- [x] Lago salino não tem saída e concentra sal.
- [x] Calota congela só em clima frio.
- [x] Peixe só aparece onde o bioma permite.

---

## 6. Clima e céu

**Zonas por latitude com inclinação axial, ventos globais e tudo que é visual.**

### 6.1 Bases

- **Latitudes:** equador quente, polos frios.
- **Inclinação axial:** eixo define estações.
- **Estações dependem do planeta:** quatro, duas ou nenhuma.
- **Ventos globais e monções:** cinturões de alísios, oestes e monção.
- **Sombra de chuva:** encostas a barlavento chovem mais.
- **Precipitação por temperatura:** chuva, neve, granizo, ácido.

### 6.2 Eventos extremos

Todos entram: furacões, tornados, tempestades de areia, elétricas, de gelo e
chuvas ácidas.

### 6.3 Céu

- Auroras em mundos com magnetosfera.
- Sóis múltiplos em sistemas binários/triplos.
- Eclipses com **calendário previsto** no dossiê.
- Arco-íris e fenômenos ópticos vários.
- Luas gigantes no céu.
- Nebulosas e Via Láctea à noite.
- **Cor do céu por composição atmosférica** (metano, sulfeto, poeira, O₂).
- Nuvens: mantém as volumétricas atuais, refinadas.

**Aceite:**
- [x] Estação muda temperatura média em planeta inclinado.
- [x] Sombra de chuva cria encosta seca ao lado de úmida.
- [x] Calendário de eclipse acerta o evento no jogo.
- [x] Céu de metano difere do de oxigênio.

---

## 7. Vida e ecologia

**Sem biomas novos; com bioma definido por cinco fatores.**

- **Definição de bioma:** clima, solo/geologia, altitude, água e radiação.
- **Nenhum id de bioma novo.** Aprofunda os existentes e os subterrâneos.
- **Ecótonos com gradiente:** espécies se misturam nas bordas.
- **Flora com competição e sucessão espacial:** clareiras, dossel, dominância.
  - Sucessão é **estática** (variação no espaço), sem mudar com o tempo.
- **Reprodução selvagem** entra; **migração não**.
- **Cadeia alimentar não é simulada.**
- **Espécies por planeta dependem do bioma.**
- **Interações com o jogador:** coletar, caçar, fotografar/catalogar,
  polinizar e domesticar.
- **Ecologia afeta o gameplay:** recursos e perigo.
- Micro-biomas de 50–200 m, poucos, quebram a monotonia.
- Biomas subterrâneos próprios (cristal, bioluminescente, magma, cripto).

**Aceite:**
- [x] Bioma é reproduzível a partir dos cinco fatores.
- [x] Ecótono contém espécies dos dois lados.
- [x] Reprodução respeita o limite populacional.
- [x] Nenhuma cadeia alimentar oculta altera números sem aviso.

---

## 8. Maravilhas, ruínas e estruturas

- **Completar as 700 maravilhas** (fases que faltam do plano).
- **Ruínas com sistema de peças encaixáveis (jigsaw).**
- **Cidades antigas grandes e exploráveis**, com quarteirões, torres e subsolo.
- **Uma estrutura única por sistema.**
- **Densidade de POI baixa e valiosa.**
- **Naves caídas gigantes exploráveis.**
- **Ruínas antigas dentro de cavernas.**
- **Monumentos dos clados espalhados pelo mundo.**
- **Maravilhas visíveis no LOD distante**, no horizonte.
- **Descoberta por bússola + dossiê.**

**Aceite:**
- [x] Catálogo completo valida arquétipo, paleta e família.
- [x] Cada maravilha constrói algo dentro do raio.
- [x] Jigsaw não gera peça flutuante.
- [x] Estrutura única aparece uma vez por sistema.

---

## 9. Espaço: luas, anéis e sistemas

- **Luas sem limite fixo**, com **biosfera própria** possível.
- **Anéis planetários com sombra** no planeta.
- **Cinturões de asteroides entre planetas.**
- **6 a 10 planetas por sistema (média 8).**
- **Sistemas binários e triplos.**
- **Inclinação e época orbital só visuais.**
- **Sem N corpos.**
- **Cometas e objetos interestelares com cauda.**
- **Mapa galáctico 3D navegável.**

**Aceite:**
- [x] Lua com vida tem bioma e fauna coerentes.
- [x] Anel projeta sombra visível.
- [x] Sistema binário mantém órbitas estáveis no teste.
- [x] Mapa 3D lembra zoom e rotação.

---

## 10. Ferramentas do mundo (propostas aprovadas)

- **Atlas planetário completo** no scanner orbital: mapa global navegável
  com camadas de bioma, rio, relevo e maravilha antes de pousar.
- **Estratos com nome e idade**, catalogados no dossiê.
- **Calendário astronômico:** eclipse, lua gigante, chuva de meteoros e
  aurora sazonal previstos.
- **Toponímia gerada e única:** rios, montes e mares com nomes próprios,
  guardados no atlas.
- **Zonas de perigo extremo:** várias por planeta, com recompensa rara.
- **Mundos-anomalia catalogados:** ovo, colmeia, carne e errante, com lore.

**Aceite:**
- [x] Atlas mostra as quatro camadas e persiste no dossiê.
- [x] Nome de acidente é único dentro do universo.
- [x] Calendário anuncia evento com antecedência.
- [x] Zona extrema tem loot próprio e não é armadilha invisível.

---

## 11. Performance e streaming

- **Manter 30 FPS e enriquecer.**
- Otimizações obrigatórias:
  - cache de colunas;
  - mapa grosso de altura para o planner;
  - amostragem adaptativa;
  - **LOD com 5–6 bandas**;
  - trabalho assíncrono.
- **Streaming durante o pouso:** carregar chunks **só perto do destino**.
- **Paralelismo:** geração e malha nos workers.
- Presets baixo/médio/alto revistos com medição.
- Benchmark em três máquinas (integrada, alvo e alta).
- Interruptor de diagnóstico para cada sistema novo.

**Aceite:**
- [ ] p99 ≤ 33 ms na máquina-alvo, predefinição Média.
- [ ] Nenhum congelamento > 100 ms em 45 s.
- [ ] Trocar de região não trava com o cache quente.
- [ ] Três relatórios de benchmark publicados.

---

## 12. Compatibilidade

- **Saves podem quebrar.**
- **Nada é apagado.** Saves antigos carregam na versão gravada.
- **v9 congelada para sempre.**
- **v10 vira padrão quando pronta.**
- Aviso no menu: comece um universo novo para a experiência completa.

---

## 13. Testes e QA

| Frente | Teste obrigatório |
|---|---|
| Determinismo | Mesmo seed, mesmo planeta e clima |
| Congelamento | v9 inalterada |
| Relevo | Seis formas alcançáveis |
| Hidrologia | Bacia fechada, rio com foz |
| Clima | Estação muda temperatura; eclipse no calendário |
| Vida | Ecótono, reprodução, interações |
| Estruturas | Jigsaw, 700 maravilhas, única por sistema |
| Espaço | Lua viva, anel com sombra, binário estável |
| Ferramentas | Atlas, toponímia, zonas extremas |
| Performance | 2 km de caminhada + 3 máquinas |

- Clippy não é gate (herdado da decisão do Horizonte).
- Sessão jogada ao fim de cada etapa.

---

## 14. Ordem de execução

| Etapa | Conteúdo | Esforço |
|---|---|---|
| **E0 · Fundação** | Refatorar, `0xA37A`, congelar v9, ferramentas de debug | M |
| **E1 · Escala e espaço** | Classes mantidas, tamanhos, gigantes, errantes, luas, anéis, cinturões, binários, cometas | L |
| **E2 · Relevo e geologia** | Formas, vulcões, crateras, erosão, depósitos, estratos | XL |
| **E3 · Hidrologia** | Oceanos variados, gelo, rios, lagos, aquíferos | L |
| **E4 · Clima e céu** | Latitudes, ventos, eventos, céu, atmosfera | L |
| **E5 · Vida** | Fatores de bioma, ecótonos, sucessão, reprodução, interações | L |
| **E6 · Estruturas** | Jigsaw, cidades, 700 maravilhas, naves, subterrâneo | XL |
| **E7 · Ferramentas do mundo** | Atlas, toponímia, calendário, zonas extremas, anomalias | L |
| **E8 · Performance** | Cache, planner, LOD 5–6, assíncrono, presets, benchmark | L |
| **E9 · Fechamento** | Documentação, sessão de 2 h, pacote | M |

- Cada etapa termina compilando, com testes verdes e uma sessão jogada.
- Dependências: E5 usa E3/E4; E7 usa E2/E6; E8 fecha depois de E1–E7.

---

## 15. Riscos e mitigação

| Risco | Peso | Mitigação |
|---|---|---|
| Escopo mega | Alto | Etapas independentes; cortar dentro de cada etapa |
| Performance com clima, vida e LOD | Alto | Orçamento de 30 FPS desde a E1 |
| Quebrar a v9 | Alto | Congelamento obrigatório na E0 |
| Conteúdo demais, jogo raso | Alto | Régua "jogável e divertida" |
| Refatoração atrasar | Médio | Só dividir o que será tocado |
| Determinismo quebrar | Médio | Teste de seed em toda etapa |

---

## 16. Fora de escopo

- Relevo de amplitude maior.
- Realismo geológico como objetivo declarado (a forma visual manda).
- Simulação de N corpos.
- Marés e correntes com gameplay.
- Cadeia alimentar simulada.
- Migração animal.
- Novas classes de planeta além das 60.
- Biomas com ids novos.
- Multiplayer.

---

## 17. Registro das 100 respostas

**Rodada 1 · Direção (1–10):** depois do Horizonte · padrão quando pronta ·
pode quebrar saves · v9 congelada para sempre · objetivos: variedade, vida,
clima/céu, performance · visual primeiro · i5-4590/RX 580 · 30 FPS · mega
update · jogável e divertida.

**Rodada 2 · Variedade (11–20):** manter 60 classes · identidade por
bioma/flora, relevo, maravilha, fauna, clima/céu e ruínas · faltam
ovo/anômalo, gigante habitável, colmeia, cristal e errante · todos os
extremos · habitável raro e recompensador · vários tamanhos · errantes
raros · gigantes com camadas · lenda uma por região · planetas menores.

**Rodada 3 · Relevo (21–30):** amplitude atual · todas as seis formas ·
todo o vulcanismo · crateras realistas · as quatro erosões · estratos com
cor · todos os depósitos · tectônica mantida · todas as cavernas ·
escalada.

**Rodada 4 · Água (31–40):** oceanos variados · sem marés · sem correntes ·
calotas, lagos congelados, geleiras e neve · meandros, margens, cânions,
bacias e transbordamento · lagos tectônico, vulcânico, glacial, salino e
artificial · aquíferos navegáveis · água conforme a classe · recifes,
cardumes, predadores, plantas e bioluminescência · sem efeito no gameplay.

**Rodada 5 · Clima (41–50):** latitude com inclinação axial · estações
conforme o planeta · ventos globais e monções · todos os eventos extremos ·
precipitação por temperatura · sombra de chuva · auroras, sóis múltiplos,
eclipses, arco-íris, luas gigantes e nebulosas · nuvens volumétricas
atuais · fenômenos ópticos vários · céu por composição.

**Rodada 6 · Vida (51–60):** nenhum bioma novo · bioma por clima, solo,
altitude, água e radiação · sem cadeia alimentar · só reprodução ·
flora com competição e sucessão · biomas subterrâneos · ecótonos ·
espécies conforme o bioma · coletar, caçar, catalogar, polinizar e
domesticar · ecologia afeta recursos e perigo.

**Rodada 7 · Estruturas (61–70):** completar as 700 · jigsaw · cidades
grandes · uma única por sistema · POI baixo e valioso · naves caídas
gigantes · ruínas em cavernas · monumentos dos clados · LOD no horizonte ·
bússola e dossiê.

**Rodada 8 · Espaço (71–80):** luas sem limite · luas com biosfera · anéis
com sombra · cinturões entre planetas · 6–10 planetas (média 8) · binários e
triplos · inclinação só visual · sem N corpos · cometas com cauda · mapa 3D
navegável.

**Rodada 9 · Técnica (81–90):** manter 30 FPS e enriquecer · todas as
otimizações · LOD 5–6 · congelar v9 obrigatório · refatorar antes · dump,
mapa de calor, perfil e teste de seed · marcador `0xA37A` · `WORLDGEN_V10`
completo · chunks só perto do destino · paralelismo em geração e malha.

**Rodada 10 · Propostas (91–100):** atlas completo · estratos no dossiê ·
calendário astronômico · toponímia única · zonas extremas várias ·
micro-biomas poucos · sucessão estática · erupção rara · anomalias com
dossiê · essencial: espaço e maravilhas.

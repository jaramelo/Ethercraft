# PLANO DO UPDATE BETA 0.02.3 — Polimento + Worldgen V10 restante

> Documento de desenvolvimento do Jaramelocraft.
> Base: entrevista de **40 perguntas** respondida em **13/12/2026**.
> Este plano sucede o fechamento da Beta 0.02.2 (build limpa, 0 warnings).
> Nada aqui foi implementado ainda: é especificação para execução.

---

## 0. Ficha do update

| Campo | Decisão |
|---|---|
| Nome de trabalho | **Beta 0.02.3** |
| Tema | **Polimento e correções + Worldgen V10 restante** |
| Ordem | **Polimento primeiro**, Mundo V10 em seguida |
| Obrigatório se faltar tempo | **Polimento e Mundo V10** |
| Entrega | **Um update só**, ZIP com notas |
| Prazo | Sem prazo |
| Público | Amigos do autor |
| Máquina-alvo | i5-4590 + RX 580 |
| Meta de desempenho | **30 FPS estáveis** |
| Saves | **Podem quebrar**; universos novos são a experiência-alvo |
| Worldgen padrão | **V10 quando pronta** |
| Critério de pronto | **Jogável e divertido** |
| Maior risco declarado | **Jogo feio** (qualidade visual) |

**Regra permanente:** nada neste update apaga ou escreve em
`D:\aether_engine\saves\`. "Saves podem quebrar" significa que o update não
se compromete com a compatibilidade de conteúdo antigo; saves antigos
continuam no disco e carregam com a `generation_version` gravada.

---

## 1. Resumo das decisões

- **Frentes do update:** Polimento/Correções e o restante da Worldgen V10.
- **Fora deste update:** P5 (ferramentas Mark/drone), P6 (nave viva),
  Cultura completa e Combate novo.
- **Polimento obrigatório:** texturas pixel32, bot manual `/bot`, detector
  de minério, interface com abas + comparação de trajes, áudio refeito
  (passos, cliques, ambiente, criaturas, voz do drone/bot), Vesper com mais
  falas, assinatura com certificado confiável, suíte completa verde.
- **V10 obrigatória:** performance (LOD 5–6 bandas + cache de colunas),
  rios/bacias fechados, atlas/toponímia polidos, congelamento da V9 com
  fingerprint, estruturas validadas em jogo, biomas subterrâneos,
  eventos extremos/erupções balanceados, maravilhas completadas até 700 ids
  por ferramentas.
- **Corte se atrasar (nesta ordem):** maravilhas novas, áudio novo,
  playtest de estruturas.
- **Não entra:** teste de caminhada longa de 2 km, gate de Clippy
  `-D warnings`, preset Ultra, integração do bot ao autoplay.

O registro completo das 40 respostas está no Apêndice A.

---

## 2. Regras de execução

1. **Polimento primeiro.** A Frente A estabiliza o que já existe antes de a
   Frente B fechar a V10.
2. **Um update só.** Nada é publicado pela metade; cada marco termina
   compilando, com testes verdes e uma sessão jogada.
3. **V10 é o padrão quando pronta.** Universos novos nascem v10
   (marcador `0xA37A`).
4. **V9 congelada.** O fingerprint da V9 é gravado **antes** de qualquer
   mudança de catálogo/mundo e nunca é atualizado para "fazer passar".
5. **Conteúdo V10 atrás de `formation::v10(seed)`.** Sem o portão, a mudança
   altera V8/V9.
6. **Nunca tocar em `saves/`.** Nem em testes, nem em scripts de QA.
7. **Arte própria.** Nada de copiar texturas/nomes do Minecraft.
8. **Régua visual explícita.** O maior risco é "jogo feio": toda mudança
   visual termina com captura revisada, não só com teste verde.
9. **Pronto = jogável e divertido.**

---

## 3. Mapa do escopo

| Frente | Prioridade | Obrigatória | Ordem |
|---|---|---|---|
| A · Polimento e correções | Alta | **Sim** | 1 |
| B · Worldgen V10 restante | Alta | **Sim** | 2 |

A ordem diz *quando começa*: a Frente B só avança sobre uma base polida e
assinável.

---

# FRENTE A · POLIMENTO E CORREÇÕES

**Objetivo:** fechar a Beta 0.02.x como um build confiável e bonito:
texturas consistentes, ferramentas novas validadas jogando, interface
legível, áudio refeito e executável assinado.

## A.1 Texturas pixel32 — validação visual

O passe final `rendering/pixel32.rs` reduz toda camada de bloco para pixel
art 32×32 (o texture array continua 64×64 com mips). Este update não muda o
algoritmo; ele **valida o resultado**:

- capturas em primeira e terceira pessoa em pelo menos 6 biomas/climas
  (temperado, deserto, gelo, vulcânico, oceânico, radioativo);
- conferir: costuras entre blocos, mosaico roxo em musgo, pontas de relva
  sombreadas, legibilidade de minérios (veio polido/bandeira no shader);
- qualquer regressão visível volta para `blocks_pixel.rs`/`pixel32.rs`,
  nunca é aceita como "só visual".

**Arquivos prováveis:** `src/rendering/blocks_pixel.rs`,
`src/rendering/pixel32.rs`, `src/rendering/blocks_textures.rs`,
`docs/visual/`.

**Aceite:**
- [ ] Capturas revisadas uma a uma, sem costura de grade visível.
- [ ] Minérios reconhecíveis a 10 m sem abrir inventário.
- [ ] `production_layers_are_deterministic` e demais testes de textura verdes.

## A.2 Bot manual `/bot` — acabamento

Decisão: **manter o bot manual no chat**, sem integrar ao autoplay de QA.

- `/bot on` liga, `/bot off` desliga, `/bot` alterna, `/bot status` mostra
  tempo, objetivo, contadores e setores visitados/refeitos.
- **Correção necessária:** ao desligar, zerar `game.input` para o astronauta
  não continuar andando com o último comando do bot.
- O bot continua só no modo a pé, sem transferência; nunca é salvo.
- `/help` continua listando `/bot`.

**Arquivos prováveis:** `src/game/bot.rs`, `src/chat.rs`,
`src/agent/mod.rs`.

**Aceite:**
- [ ] Ligar/desligar repetido nunca deixa movimento travado.
- [ ] Desligar imprime as estatísticas finais.
- [ ] Save carregado nunca nasce com bot ligado.

## A.3 Detector de minério — playtest das primeiras 2 horas

- Ferramenta manual: botão direito varre, agachado+direito troca o minério
  (Ferro, Cobre, Estanho, Carvão), custo de bateria, cooldown de 5 s.
- Playtest dirigido: do pouso à picareta de aço apenas com o HUD do detector
  (seta, distância, profundidade), sem geoscan.
- Ajustes permitidos: custo, raio (48 m + scanner), duração do ping (45 s).

**Aceite:**
- [ ] O jogador acha o primeiro veio de ferro sem dica externa.
- [ ] A seta nunca aponta para bloco descarregado.
- [ ] Sem bateria, o aviso da Vesper aparece uma vez por varredura.

## A.4 Interface

Entram dois itens:

- **Abas no inventário:** Mochila, Fabricação, Traje e Amostras numa janela
  só (o estojo de amostras já existe e continua com pilhas de 256).
- **Comparação de trajes:** ao equipar, mostrar proteção atual × nova nos
  cinco perigos e o Mark recomendado para o planeta.

Não entram: remapeamento, gamepad, alto contraste (ficam para depois).

**Aceite:**
- [ ] Alternar abas não perde arraste nem seleção da hotbar.
- [ ] Comparar dois trajes mostra os 5 perigos dos dois lados.
- [ ] Em 4K e janela pequena, nenhuma aba corta texto essencial.

## A.5 Áudio refeito

Cinco frentes (primeiro corte disponível se atrasar):

| Som | Alvo |
|---|---|
| **Passos** | Material e peso distintos (pedra, areia, metal, água). |
| **Cliques de UI** | Resposta suave, sem estalo em volume alto. |
| **Ambiente** | Camadas por bioma e clima sem estourar com efeitos. |
| **Criaturas** | Voz por espécie onde couber, respeitando pan/atenuação. |
| **Drone/bot** | Bipes e alertas próprios do bot e de máquinas. |

**Aceite:**
- [ ] Passo em quatro superfícies soa diferente no mesmo volume.
- [ ] Nenhum clipe estoura quando vários tocam juntos.
- [ ] Sliders música/efeitos/ambiente continuam separados.

## A.6 Vesper com mais falas

- Situações novas: primeiro minério com detector, primeira bancada, morte,
  tempestade/extremo, descoberta de maravilha, zona extrema, primeiro
  artefato de museu (se existir), erro de bateria do detector.
- Mantém cooldowns e máquina de estados atual; nada de spam.
- Sem voz sintetizada nova.

**Aceite:**
- [ ] Cada fala nova tem gatilho único e cooldown.
- [ ] Nenhuma fala se repete em loop no mesmo frame.
- [ ] Texto continua respeitando UTF-8.

## A.7 Assinatura digital do executável

Decisão: **comprar certificado OV/EV confiável** e assinar o release.

Passos obrigatórios no fechamento:

```powershell
signtool sign /fd SHA256 /a /tr http://timestamp.digicert.com /td SHA256 `
  D:\aether_engine\target\release\Jaramelocraft.exe
signtool verify /pa D:\aether_engine\target\release\Jaramelocraft.exe
```

- Assinar **depois** do build final e **antes** do `package-beta.ps1`.
- O `SHA256.txt` do pacote deve ser calculado sobre o exe já assinado.
- Se o Bitdefender ainda marcar, submeter **este hash exato** como falso
  positivo (`Gen:Variant.Barys.5135`) pelo formulário oficial.
- Certificado autoassinado não conta como solução.

**Aceite:**
- [ ] `Get-AuthenticodeSignature` retorna `Valid`.
- [ ] O ZIP contém o exe assinado, e o hash confere.
- [ ] SmartScreen não mostra editor desconhecido para o exe assinado.

## A.8 Suíte verde, benchmark da máquina-alvo e pacote

- **Suíte completa verde é obrigatória.** Pré-requisito operacional: excluir
  as pastas de build do antivírus local durante o desenvolvimento
  (`target`, targets alternativos), senão o executável de teste é travado
  (error 32) — isso é configuração da máquina de desenvolvimento, nunca
  entregue ao jogador.
- **Benchmark só na máquina-alvo** (i5-4590 + RX 580): caminhada fixa de
  45 s, seed fixa, publicar p50/p95/p99, pior frame e chunks carregados em
  `docs/PENDENCIAS.md`. Meta: 30 FPS estáveis na predefinição média.
- **Predefinições atuais são mantidas** (baixo/médio/alto), sem Ultra.
- **Clippy `-D warnings` não é gate**, mas a higiene atual (0 warnings) deve
  ser mantida.
- **Pacote:** `Jaramelocraft-Beta-0.02.3-<data>.zip` com `NOTAS-DA-VERSAO.txt`,
  verificado (conteúdo + hash + saves vazia).

**Aceite:**
- [ ] `cargo test` inteiro verde, sem falhas, na máquina de desenvolvimento.
- [ ] Relatório de benchmark da máquina-alvo publicado.
- [ ] ZIP regenerado a partir do exe assinado e verificado.

---

# FRENTE B · WORLDGEN V10 RESTANTE

**Objetivo:** fechar a camada V10 que falta: mundos fechados por dentro
(rios), governáveis por fora (atlas), rápidas de gerar (LOD/cache),
congeladas em compatibilidade (V9) e completas em conteúdo descoberto
(maravilhas/estruturas).

## B.1 Congelamento da V9 (fingerprint) — primeiro passo da frente

- Gravar fingerprint determinística da V9: sistemas amostrados (classes,
  órbitas, luas), terreno, ecologia e vegetação de chunks fixos.
- Teste novo no padrão de `v8_universes_are_frozen_for_v9_work`.
- **Ordem obrigatória:** gravar a fingerprint **antes** de expandir
  maravilhas e antes de tocar em qualquer caminho compartilhado V9/V10.
- Valores gravados nunca são "atualizados para passar".

**Arquivos prováveis:** `src/universe/star_system.rs`,
`src/universe/formation.rs`.

**Aceite:**
- [ ] Teste de congelamento da V9 existe e passa.
- [ ] `universes_before_v8_are_frozen` continua verde.
- [ ] Nenhum sistema V9 muda de classe/órbita/lua.

## B.2 Performance: LOD 5–6 bandas + cache de colunas

- **LOD:** aumentar de 4 para 5–6 bandas em `src/voxel/lod.rs`, mantendo o
  anel macro fora da vizinhança carregada e o fechamento antes da banda mais
  grossa. Transições devem sumir em relevo íngreme (captura obrigatória —
  risco "jogo feio").
- **Cache de colunas:** reaproveitar/estender o cache moderno de
  `planet.rs` para o planner (`surface_radius` repetido por candidato):
  mapa grosso de altura por tile quente, sem recalcular macro/hidrologia/
  bioma por candidato.
- **Plano B de medição:** reusar o benchmark ignorado
  `chunk_cost_v9_vs_v10` para custo por chunk antes/depois.
- Paralelismo continua só em geração e malha (workers), como hoje.

**Aceite:**
- [ ] p99 ≤ 33 ms na máquina-alvo (benchmark de A.8) com V10.
- [ ] Nenhum congelamento > 100 ms na caminhada de benchmark.
- [ ] Horizonte sem saltos visíveis de banda em captura.
- [ ] Custo/chunk da V10 não aumenta vs. baseline medido.

## B.3 Rios e bacias — fechar tudo

- Todo riacho termina em **mar, lago de bacia fechada ou delta**; nunca no
  meio do terreno seco.
- Lagos com saída drenam; lagos salinos sem saída concentram sal (halite
  perto da água, gipsita fora) via `hydrology_v10::evaporite`.
- Meandros (`hydrology_v10::meander`, já ligado à largura do segmento)
  valem só na V10; bacias da V8/V9 intactas.
- Cachoeiras nos degraus e planícies de transbordamento entram como forma
  de leito, sem simulação nova de vazão além da atual.

**Aceite:**
- [ ] Amostragem de planetas V10: 100% dos riachos com fim válido.
- [ ] Nenhum lago salino tem rio de saída.
- [ ] Geometria do riacho idêntica vista de tiles vizinhos (teste existente).

## B.4 Atlas, toponímia e calendário — polimento

O Atlas planetário já está no dossiê (K) para V10. Este update **pola**, não
reescreve:

- nomes de acidentes (rios, montes, mares) únicos por universo, persistidos
  no `Progress.gazetteer`;
- estrato sob os pés (`atlas::stratum_at`) visível no dossiê e coerente com
  a cor da falésia no mundo;
- calendário astronômico (eclipse, lua gigante, chuva de meteoros, aurora)
  com próximo evento em até 30 dias;
- anomalia catalogada (ovo/colmeia/carne/errante) com lore no dossiê.

**Aceite:**
- [ ] Nome nunca se repete dentro do mesmo universo.
- [ ] Estrato do dossiê bate com o bloco da falésia.
- [ ] Eclipse anunciado no calendário escurece o céu no dia certo.

## B.5 Estruturas V10 — playtest completo

Tipos a encontrar **em jogo**, um por um: ruína jigsaw, cidade antiga grande,
nave caída explorável, ruína subterrânea, monumento de clado e a Grande
Estrutura única do sistema.

- Peças encaixáveis sem sobreposição nem vão flutuante.
- Baús com loot determinístico; cofre da Grande Estrutura com relíquia.
- Silhuetas no LOD distante para torres/cidade/nave/monumento/única.
- Zonas extremas com baú de relíquia carimbado no centro
  (`structures_v10::stamp` + `anomalies::Zone::loot_state`).

**Aceite:**
- [ ] Os 6 tipos visitados em sessão registrada (print/log).
- [ ] Nenhuma peça flutuante ou atravessando parede em captura.
- [ ] Estrutura única aparece exatamente uma vez por sistema.

> Se atrasar: este playtest é o **primeiro corte estrutural** (fica só o
> teste unitário). Ver §6.

## B.6 Biomas subterrâneos

- Variantes por ambiente de caverna usando o catálogo existente (sem ids
  novos de bioma): cristal/geodo, bioluminescente, magma, cripto, gelo.
- Aquíferos navegáveis (`hydrology_v10::aquifer`, já ligado ao
  `voxel_in_column`) só em região úmida, entre 22–75 m de profundidade.
- Fauna de caverna apenas se reaproveitar espécies existentes.

**Aceite:**
- [ ] Cada ambiente aparece em amostragem de planetas V10.
- [ ] Aquífero nunca vaza para a superfície.
- [ ] Caverna selada continua seca por fora (teste existente).

## B.7 Eventos extremos e erupções — balanceamento jogando

- Eventos já calculados por `climate_v10::extreme` e aplicados ao ambiente
  (chuva ácida, tempestade elétrica, nevasca, poeira) + empurrão de vento
  no jogador a pé.
- Erupções gravam lava no mundo (`game/eruptions.rs`,
  `tectonics::flow_cells`) como edição do jogador.
- Playtest dirigido: frequência por classe, dano com/sem traje adequado,
  aviso da Vesper em zona extrema, abrigo anula empurrão.

**Aceite:**
- [ ] Nenhum evento com dano dentro da nave-mãe ou sob teto.
- [ ] Erupção persiste após sair e voltar ao planeta.
- [ ] Frequência observada fica dentro da faixa do modelo (~1/12 dias).

## B.8 Maravilhas até 700 ids — geração por ferramentas

Decisão: **gerar as que faltam com as ferramentas existentes até fechar
700 ids**, sem tocar na V8/V9.

- Reusar `tools/gen_wonders.py` e os scripts de fase
  (`tools/wonders_phase*.py`): arquétipo + paleta + famílias + texto curto.
- Novos ids entram no catálogo `assets/wonders/maravilhas.ron` com números
  únicos 1–700, blocos/líquidos existentes e famílias conhecidas.
- **Trava de compatibilidade:** ids novos só podem ser sorteados em mundos
  **V10** (`formation::v10`); a seleção da V9 continua enxergando só os ids
  do fingerprint de B.1. Sem isso, expandir o catálogo muda mundos V9.
- Formas altas continuam entrando no LOD distante; fenômenos de céu que não
  são estrutura viram texto de códice/cartão, não bloco.

**Aceite:**
- [ ] Catálogo valida 1–700 únicos, paletas e famílias.
- [ ] Cada maravilha constrói algo dentro do raio (teste por forma).
- [ ] Nenhuma maravilha nova aparece em mundo V9 (fingerprint verde).
- [ ] Dossiê conta `n/700` sem duplicar progresso de ids antigos.

> Se atrasar: maravilhas novas são o **primeiro corte geral**. Ver §6.

## B.9 Debug de planeta

- Manter `--dump-planet` atual (texto/JSON, mapas de bioma/temperatura/
  relevo, tempo por etapa, estações/topo/fatores/sucessão/lago/estruturas/
  zonas/vulcão). Sem expansão neste update.

---

# 10. COMPATIBILIDADE E SAVES

- **Saves podem quebrar.** O update não promete compatibilidade de conteúdo.
- **Nenhum arquivo é apagado.** `saves/` fica intocado; saves antigos
  carregam com a `generation_version` gravada.
- **Experiência-alvo:** universo novo em V10.
- **V9 congelada para sempre** pelo fingerprint de B.1; V8 idem.
- Aviso no menu: comece um universo novo para a experiência completa.

---

# 11. DESEMPENHO

- **Meta:** 30 FPS estáveis na predefinição média, no i5-4590 + RX 580.
- **Benchmark único** (máquina-alvo): caminhada fixa de 45 s, seed fixa,
  p50/p95/p99, pior frame e chunks; publicado em `docs/PENDENCIAS.md`.
- Sem teste de caminhada de 2 km neste update (decisão).
- Predefinições gráficas **mantidas** (baixo/médio/alto atuais).
- Orçamento: geração/malha ≤ 8 ms/frame no pior caso; uploads ≤ 2 ms;
  interface ≤ 2 ms; áudio em thread própria.

---

# 12. TESTES E QA

| Frente | Verificação obrigatória |
|---|---|
| Texturas pixel32 | Capturas em 6 biomas + testes de textura verdes |
| Bot manual | Toggle sem movimento travado; nunca salvo |
| Detector | Playtest das primeiras 2 h até a picareta de aço |
| Interface | Abas sem perder arraste; comparação de trajes |
| Áudio | 5 superfícies de passo distintas; sem estouro |
| Assinatura | `Valid` no `Get-AuthenticodeSignature`; hash do ZIP confere |
| Congelamento V9 | Fingerprint verde antes/depois do catálogo |
| Performance | Benchmark da máquina-alvo publicado |
| Rios | 100% dos riachos com fim válido em amostragem |
| Estruturas | 6 tipos visitados em jogo |
| Maravilhas | Catálogo 1–700 válido; nada novo na V9 |

## Proteções que nunca podem cair

- `universes_before_v8_are_frozen`
- `v8_universes_are_frozen_for_v9_work`
- fingerprint novo da V9 (B.1)
- roundtrip de save da nave
- rotação atômica de saves (`.bak`/`.bak2`)

## Sessão jogada

- Primeiras 2 horas completas (pouso → detector → bancadas → traje).
- Sessão de estruturas/eventos na V10.

---

# 13. ORDEM DE EXECUÇÃO E MARCOS

Sem datas. Cada marco termina compilando, com testes verdes e sessão jogada.

| Marco | Conteúdo | Esforço |
|---|---|---|
| **M0 · Base limpa** | Exclusões locais de antivírus p/ dev; fingerprint da V9 | S |
| **M1 · Polimento visual** | Pixel32 validado por capturas; presets mantidos | M |
| **M2 · Ferramentas do jogador** | Detector playtest, bot manual corrigido, interface (abas + comparação) | M |
| **M3 · Som, voz e assinatura** | Áudio refeito, falas da Vesper, compra do certificado e assinatura | M |
| **M4 · Mundo fechado** | Rios/bacias, atlas/toponímia, biomas subterrâneos, extremos/erupções | L |
| **M5 · Performance V10** | LOD 5–6 bandas, cache de colunas/planner, benchmark alvo | L |
| **M6 · Conteúdo descoberto** | Maravilhas até 700 (só V10), estruturas validadas | L |
| **M7 · Fechamento** | Suíte verde, docs, ZIP assinado + NOTAS-DA-VERSAO, sessão de 2 h | M |

**Dependências:**
- B.1 (fingerprint) precede B.8 (catálogo) epaths compartilhados.
- M3 (assinatura) só fecha sobre o exe final de M7.
- M5 depende de M4 estabilizado para medir sem ruído.

---

# 14. RISCOS E CORTES

## 14.1 Risco principal: jogo feio

| Sintoma | Mitigação |
|---|---|
| Costuras/grade nas texturas pixel32 | Capturas obrigatórias em 6 biomas antes de fechar |
| Saltos de banda no LOD 5–6 | Captura no horizonte em relevo íngreme |
| Clima extremo ilegível | Playtest com ajustes de névoa/cor |
| Mundo certo nos números, feio na tela | Régua visual: nenhuma frente fecha sem print revisado |

## 14.2 Outros riscos

| Risco | Peso | Mitigação |
|---|---|---|
| Performance com LOD/cache novos | Alto | Benchmark da máquina-alvo em M5 |
| Quebrar V9 ao expandir catálogo | Alto | Fingerprint em M0 + portão `v10(seed)` |
| Escopo (polimento + V10) | Médio | Marcos sequenciais; cortes abaixo |
| Falso positivo do antivírus | Médio | Assinatura OV/EV + envio do hash exato |
| Suíte travada por antivírus local | Baixo | Exclusões de build só na máquina de dev |

## 14.3 Ordem de corte se atrasar

1. **Maravilhas novas** (fica o catálogo jogável atual, sem ids novos).
2. **Áudio novo** (mantém o atual; só o essencial de passos/cliques).
3. **Playtest completo de estruturas** (fica o teste unitário).

Nunca corta: fingerprint da V9, suíte verde, assinatura, benchmark da
máquina-alvo, ZIP final.

---

# 15. DEFINITION OF DONE

- [ ] Pixel32 validado por capturas em 6 biomas, sem costura visível.
- [ ] `/bot` liga/desliga sem movimento travado e nunca é salvo.
- [ ] Detector usado do pouso à picareta de aço no playtest de 2 h.
- [ ] Inventário em abas e comparação de trajes funcionando.
- [ ] Áudio refeito (ou corte formal registrado) sem estouro de volume.
- [ ] Exe **assinado e válido**; `SHA256.txt` do ZIP confere.
- [ ] `cargo test` completo verde na máquina de desenvolvimento.
- [ ] Benchmark da máquina-alvo publicado (p50/p95/p99/pior/chunks).
- [ ] Fingerprint da V9 verde antes e depois do catálogo de maravilhas.
- [ ] Em amostragem V10, 100% dos riachos terminam em mar/lago/delta.
- [ ] Atlas/toponímia/calendário coerentes com o mundo (nomes únicos).
- [ ] Estruturas V10 visitadas em jogo (ou corte formal registrado).
- [ ] Maravilhas em 700 ids válidos só na V10 (ou corte formal registrado).
- [ ] Sessão das primeiras 2 horas jogada e considerada divertida.
- [ ] Seis documentos atualizados (§17).
- [ ] `dist\Jaramelocraft-Beta-0.02.3-<data>.zip` gerado e verificado.

---

# 16. FORA DE ESCOPO

Decidido na entrevista:

- **P5** (ferramentas Mark I–VI + drone) e **P6** (nave viva).
- **Cultura completa** (artesão, fazendas completas, arqueologia/museu).
- **Combate novo** (arquétipos Égide novos, Colosso multifase, +20 criaturas).
- **Final jogável na Terra.**
- **Música reativa.**
- **Multiplayer.**
- Teste de caminhada de 2 km; gate de Clippy `-D warnings`; preset Ultra.
- Integração do bot ao autoplay (bot continua manual no chat).

---

# 17. DOCUMENTAÇÃO A ATUALIZAR

| Documento | O que atualizar |
|---|---|
| `docs/PENDENCIAS.md` | Fotografia final do que resta + benchmark |
| `docs/WORLDGEN_V10.md` | Estado real, fingerprint e escopo entregue |
| `docs/MARAVILHAS_PLANO.md` | Contagem final e fases |
| `docs/BETA-0.02.3.txt` / LEIA-ME | Notas para o jogador |
| `AGENTS.md` | Arquivos novos e responsabilidades |
| `docs/PROGRESSAO.md` | Estado das fases (P5/P6 seguem pendentes) |

Também: este plano recebe o estado final; `NOTAS-DA-VERSAO.txt` entra no ZIP.

---

# APÊNDICE A · RESPOSTAS DA ENTREVISTA (40)

## Rodada 1 · Direção

| # | Pergunta | Resposta |
|---|---|---|
| 1 | Tema | Polimento e correções + Worldgen V10 restante |
| 2 | Versão | Beta 0.02.3 |
| 3 | V10 inteira? | Sim, inteira |
| 4 | Obrigatórias | Polimento, Mundo V10 |
| 5 | Primeira frente | Polimento |
| 6 | Saves | Pode quebrar |
| 7 | Padrão V10 | Sim, quando pronta |
| 8 | Entrega | Um update só |
| 9 | Desempenho | 30 FPS no i5-4590/RX 580 |
| 10 | Pronto | Jogável e divertido |

## Rodada 2 · Polimento

| # | Pergunta | Resposta |
|---|---|---|
| 11 | Correções obrigatórias | Texturas pixel32, Bot /bot, Detector de minério |
| 12 | Benchmark | Só machine-alvo |
| 13 | Caminhada longa | Não |
| 14 | Suíte | Sim, tudo verde |
| 15 | Interface | Comparação de trajes, Abas no inventário |
| 16 | Áudio | Passos, cliques, ambiente, criaturas, voz do drone/bot |
| 17 | Vesper | Sim, mais situações |
| 18 | Assinatura | Sim, certificado confiável |
| 19 | Presets | Manter atuais |
| 20 | Pacote | ZIP + NOTAS-DA-VERSAO |

## Rodada 3 · V10 restante

| # | Pergunta | Resposta |
|---|---|---|
| 21 | Restos obrigatórios | Performance (LOD/cache), Atlas/toponímia |
| 22 | 700 maravilhas | Gerar novas por ferramentas |
| 23 | Performance V10 | LOD 5–6 bandas + cache |
| 24 | Congelar V9 | Sim, obrigatório |
| 25 | Rios/bacias | Fechar tudo |
| 26 | Estruturas | Sim, playtest completo |
| 27 | Biomas subterrâneos | Sim, vários |
| 28 | Extremos/erupções | Sim, playtest + ajuste |
| 29 | Debug dump | Manter |
| 30 | Pode esperar | P5/P6, Combate novo, Cultura completa |

## Rodada 4 · Técnica e riscos

| # | Pergunta | Resposta |
|---|---|---|
| 31 | Docs finais | PENDENCIAS, WORLDGEN_V10, MARAVILHAS_PLANO, LEIA-ME/BETA, AGENTS, PROGRESSAO |
| 32 | Corta primeiro | Maravilhas novas, Áudio novo, Estruturas playtest |
| 33 | Maior risco | Jogo feio |
| 34 | Bot final | Manter manual /bot |
| 35 | Certificado | Comprar OV/EV |
| 36 | Playtests extras | Primeiras 2 horas |
| 37 | Maravilhas novas | Até completar 700 ids |
| 38 | Nome do ZIP | Beta 0.02.3 |
| 39 | Clippy gate | Não |
| 40 | Prazo | Sem prazo |

---

*Fim do plano. Execução começa pela Frente A (polimento) e cada marco só
avança com testes verdes + sessão jogada + capturas revisadas.*

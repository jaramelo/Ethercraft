# Plano de gameplay v1 — sandbox, baseado no playtest do bot (2026-12-12)

Escopo aprovado:
- Jogo sandbox: sem marcos, metas de sessão ou contagem regressiva.
- Saem as frentes 3, 4 e 23. A frente 2 vira só dicas da Vesper.
- A frente 7 vira uma ferramenta de achar minério.

Validação: playtest do bot de 1 h (`agent_plays_one_hour`), sementes 12345, 2026 e mais 3.
Regra da casa: agrupar fases, um build por fase, uma linha no `PENDENCIAS.md`.

## Métricas de aceite (bot, média de 5 sementes)
| Métrica | Hoje | Meta |
|---|---|---|
| Tempo até a 1ª madeira | ~31 min | ≤ 6 min |
| Tempo até a bancada | não sai em 60 min | ≤ 25 min |
| Minutos com a mochila ≥ 95% | ~45 de 60 | ≤ 15 |
| Vida abaixo de 70 sem regenerar | até 34 min | ≤ 3 min |
| Casa pronta em 60 min | 32–81% | ≥ 80% |
| Comida coletada ou plantada em 60 min | 0 | ≥ 5 |

---

## Fase 1 — Destravar o início (maior impacto, menor custo)

**1. Bancada sem impressora (frente 6)**
- Causa achada: a bancada exige "Estrutura de bancada" (`fabrication.rs:337`), e essa estrutura só sai da impressora, com filamento e Fe (`fabrication.rs:163`).
- Ajuste: nova receita de mochila, bancada = 4 tábuas + 2 pedras, na tier da mochila. A receita impressa continua como alternativa.
- Arquivos: `src/fabrication.rs`, `src/crafting.rs`.

**2. Baú de pedra comum (frente 16)**
- Hoje: 6 de Family::Rock (`crafting.rs:529`); o regolito, que é Metal, não conta.
- Ajuste: aceitar qualquer bloco de terreno (Rock, Sediment ou Metal) e baixar para 4.
- Ajuste extra: ao entrar em casa, "guardar tudo" automático no baú, com tecla e opção nas configurações.
- Arquivos: `src/crafting.rs`, `src/game/world_edit.rs`, `src/stations.rs`.

**3. Regeneração legível (frente 10)**
- Ajuste: baixar o limite de 80 para 60 (`simulation/nutrition.rs:33`).
- Ajuste: ícone de "regenerando" no HUD e uma fala da Vesper na primeira vez que a vida fica abaixo de 70.
- Arquivos: `nutrition.rs`, `rendering/hud_ui.rs`, `vesper.rs`.
- Teste: atualizar `hunger_drains_starves_regenerates_and_food_refills_it`.

**4. Elementos sem peso de bloco (frente 14)**
- Ajuste: o estojo de amostras passa a ter limite por quantidade (256 por elemento) e fica fora do cálculo de kg em `block_weight`.
- Arquivos: `src/inventory.rs`.
- Teste: atualizar `samples_go_to_their_case_stack_to_256...`.

**5. Peso da pedra (frente 15)**
- Ajuste: pedra comum, sedimento e regolito passam de 0,8–1,8 kg para ~0,6 kg; minério e metal continuam pesados.
- Arquivos: `inventory.rs::block_weight`.

**6. Ímã respeita descarte (frente 17)**
- Ajuste: um item largado pelo jogador ganha `owner_drop` e ignora o ímã por 30 s.
- Arquivos: `simulation/item_drops.rs`, `game/actions.rs`.

**Aceite da fase 1:** bancada ≤ 25 min e mochila cheia ≤ 15 min, com todos os testes passando.

---

## Fase 2 — Recursos e mundo próximo

**7. Madeira perto do pouso (frente 5)**
- Ajuste: `Game::dry_ground` passa a pontuar candidatos pela distância até a vegetação lenhosa e exige árvore a menos de 80 m.
- Fallback: um bosque pequeno garantido, de 3 a 6 árvores, no raio do pouso.
- Biomas sem árvore ganham uma madeira alternativa (junco ou fungo lenhoso) que conta como Organic e rende tábuas.
- Arquivos: `game.rs`, `universe/vegetation.rs`, `universe/food_plants.rs`, `crafting.rs`.
- Não mexer nas impressões digitais do v9.

**8. Pouso plano (frente 1, parte de terreno)**
- Ajuste: `dry_ground` também mede o desnível de uma área de 9×9 e prefere ≤ 2 m.
- Arquivos: `game.rs`.

**9. Ferramenta de achar minério (frente 7)**
- Hoje: o scanner geofísico do traje só sonda para baixo, 64–96 m (`game.rs:803`), e não aponta direção.
- Novo item, "Detector de minério": fabricado na mochila (cobre ou bronze + vidro + pedra) e usado na mão.
  - Clique direito: varredura em raio de 48 m.
  - Mostra uma seta no HUD para o veio mais próximo do minério escolhido, com distância e profundidade.
  - Usa a bateria e tem recarga de 5 s.
  - Rodinha ou tecla troca o minério alvo (ferro, cobre, estanho, carvão).
- Melhorias: o raio sobe com a progressão do scanner existente (`progression.rs:274`).
- Arquivos: `tools.rs` (item), `game/actions.rs` (uso), `rendering/hud_ui.rs` (seta), `game.rs` (busca em chunks carregados mais o gerador).
- O bot passa a usá-lo em `agent/senses.rs` no lugar da busca cega.

**10. Comida renovável (frente 11)**
- Ajuste: garantir 2 ou mais espécies comestíveis colhíveis no bioma do pouso, usando a mesma pontuação do passo 7.
- Ajuste: cultivo da semente do kit em 10–15 min, com a Vesper explicando ao segurar a semente, como dica e não como meta.
- O bot ganha "colher plantas" e "plantar" para que a métrica conte.
- Arquivos: `universe/food_plants.rs`, `game/farming.rs`, `agent/mod.rs`.

**11. Fundição com ritmo (frente 8)**
- Ajuste: fila de lote na fornalha.
- Ajuste: carvão vegetal, de madeira na fornalha, chega a ≥ 1750 K e libera ferro sem carvão mineral.
- Arquivos: `stations.rs`, `crafting.rs`.

**Aceite da fase 2:** primeira madeira ≤ 6 min, comida coletada ≥ 5 e ferro fundido ≤ 30 min.

---

## Fase 3 — Construção e sobrevivência

**12. Preparar terreno (frente 18)**
- Ajuste: pá de pedra que cava terra e sedimento 2× mais rápido.
- Ajuste: "aplainar" em área 3×3, com o botão segurado.
- Ajuste: ao colocar piso sobre um vão, oferece preencher a fundação até o chão.
- Arquivos: `tools.rs`, `game/digging.rs`, `game/world_edit.rs`.

**13. Variedade de pedra cedo (frente 20)**
- Ajuste: pedra polida, tijolo e lajota feitos na bancada a partir de pedra comum, em variantes de cor por rocha.
- Arquivos: `crafting.rs`, `voxel/block.rs`, atlas de texturas (`tools/generate_asset_pack.py`).

**14. Conforto da base (frente 19)**
- Base existente: `game/cozy.rs` já cura em abrigo com teto, luz e cama.
- Ajuste: pontuação de conforto que soma janela, telhado, luz, móveis e variedade de blocos.
- Bônus: regeneração mais rápida e sono que avança a noite. Exibida no HUD ao entrar em casa.
- Arquivos: `game/cozy.rs`, `rendering/hud_ui.rs`.

**15. Dano com causa visível (frente 13)**
- Ajuste: seta de direção do dano e ícone do tipo (queda, calor, criatura).
- Ajuste: tremor leve de câmera e aviso na borda de quedas acima de 4 m.
- Arquivos: `game/combat.rs`, `game/movement.rs`, `rendering/hud_ui.rs`.

**16. Comida com efeito (frente 12)**
- Ajuste: pratos cozidos em `cuisine.rs` dão bônus temporário (stamina, +10 kg de capacidade, menos fome).
- Arquivos: `cuisine.rs`, `game/survival.rs`.

---

## Fase 4 — Mundo e estrutura de longo prazo

**17. Noite com sentido (frente 21)**
- Ajuste: criaturas noturnas (`simulation/enemies.rs`), plantas bioluminescentes que só se colhem à noite e céu mais rico.
- Verificar antes no jogo real se a noite já traz perigo.

**18. Pontos de interesse (frente 22)**
- Ajuste: ruínas, cápsulas de carga e fontes termais a cada ~200 m, aproveitando `universe/ruins*.rs` e `landmarks*.rs`.
- Loot que adianta a progressão: tábuas, lingotes, sementes.

**19. Tela de receitas e próximo item (frente 9)**
- Ajuste: na tela de fabricação, mostrar "falta: X" para cada receita, usando `agent/planner.rs`.
- É informação, não meta.

**20. Dicas do kit (frente 2, reduzida)**
- Ajuste: ao segurar um item do kit pela 1ª vez, a Vesper dá uma frase de uso. Sem objetivos nem checklist.

**21. O bot como medidor fixo (frente 24)**
- Ajuste: `agent_plays_one_hour` em 5 sementes, gerando um CSV com as métricas da tabela acima.
- Ajuste: script `tools/bot-playtest.ps1` que roda e compara com a build anterior; uma regressão acima de 20% é sinalizada no `PENDENCIAS.md`.

---

## Ordem e builds
1. Fase 1: um build e o playtest nas 5 sementes.
2. Fase 2: um build e o playtest.
3. Fase 3: um build e o playtest.
4. Fase 4: um build e o playtest; depois disso, a Beta 0.03.

## Riscos
- Mudar o pouso (passos 7 e 8) pode alterar o worldgen. Mexer só na escolha do ponto, nunca na geração, e manter os testes de impressão digital v9.
- A nova receita da bancada não pode quebrar os testes de tier em `crafting.rs:741/776`.
- Mudar o peso de pedra e elementos afeta saves: a mochila só fica mais leve, então não há risco de save inválido.

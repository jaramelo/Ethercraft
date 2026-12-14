# Playtest do bot — 1 hora de jogo (2026-12-12)

## Rodada 2 (bot corrigido) — vale esta

Correções no bot antes desta rodada:
- Sai pela porta em vez de ficar preso dentro da casa.
- Contorna a casa por fora em vez de entrar de novo pela porta.
- Aceita terreno mais irregular com o tempo.
- Come antes quando está ferido, para regenerar.

| | Semente 12345 | Semente 2026 |
|---|---|---|
| Base marcada | 0 min | 1,5 min (terreno íngreme; limpeza levou ~30 min) |
| Blocos quebrados / colocados | 578 / 265 | 509 / 129 |
| Casa | **309/382 (81%)** | 108/337 (32%) |
| Fabricou | 10 (baú, vidro ×4, fornalha, tábuas, porta ×2) | 0 |
| Fundiu na fornalha | 28 | 0 |
| Combate (golpes) | 0 | 14 |
| Vida mínima / mortes | 80 / 0 | 66 / 0 |
| Itens diferentes | 36 | 30 |

### Marcos alcançados (12345)
- min 0: base marcada.
- min 2–30: casa de pedra sobe num ritmo constante, ~25 peças a cada 3 min.
- min 31: achou "Tronco termal" (madeira). Fabricou baú, vidro, fornalha, tábuas e 2 portas.
- min 32–34: colocou a fornalha e as portas.
- min 38–60: procurou ferro bruto e fundiu 28 itens. Travou na bancada até o fim.

### O que mudou nas conclusões
- **A vida regenera, mas só se o jogador comer cedo** (fome ≥ 80). Comendo quando ferido, ela voltou de 80 para 100 em 4 min.
  - A regra ainda é invisível para o jogador; vale um aviso na interface.
- **Madeira existe, mas longe.** Só apareceu aos 31 min (12345) e por volta dos 33 min (2026).
  - Toda a fase de madeira (tábuas, porta, bancada) começa tarde.
  - O jogador passa meia hora só com pedra.
- **Fornalha e fundição são alcançáveis na 1ª hora.** A bancada, que precisa de ferro, não foi feita em 60 min.
- **Terreno íngreme custa caro:** ~30 min limpando o terreno antes de construir (2026).
- **A mochila continua quase sempre cheia** (50/50 kg), na maior parte da hora nas duas sementes.
- **Comida:** 6–7 refeições por hora. O kit (5 frutos + 3 rações) acaba em ~1 h. Nada de comida nova foi coletado.

### Alcançável em 1 hora?
- Pousar, construir a casa de pedra, achar madeira e fazer porta, vidro e fornalha: **sim**.
- Fundir ferro: **sim**, devagar.
- Bancada e picareta de aço: **não** em 60 min.

### Falhas do bot que ainda distorcem
- Fica preso na bancada (12345, min 34–60) e em "material: stone" (2026, min 48–60).
- Não colhe plantas nem caça (picked 0), então a comida nunca é renovada.

---

## Rodada 1 (bot com travamentos) — histórico

Simulação sem tela: física, fome, dia/noite e regras de mineração/colocação reais.
Planeta inicial de jogo novo, kit inicial normal. Sem criaturas (não nascem sem a janela).
Relatórios brutos: `target/bot_playtest_12345.log`, `target/bot_playtest_2026.log`.
Rodar de novo: `AETHER_BOT_SEED=<n> cargo test --release agent_plays_one_hour -- --ignored --nocapture`.

## Números

| | Semente 12345 | Semente 2026 |
|---|---|---|
| Terreno para a base | achou em 0 s | **nunca achou** (60 min) |
| Blocos quebrados | 151 | 374 |
| Blocos colocados | 71 | 9 (pilares para sair de buracos) |
| Casa | 120/382 peças (31%) | 0/337 |
| Fabricou / fundiu | 0 / 0 | 0 / 0 |
| Refeições | 8 | 7 |
| Fome mínima | 45 | 45 |
| Vida mínima | 99 | **42** (nunca recuperou) |
| Mortes | 0 | 0 |
| Itens diferentes vistos | 18 | 24 |
| Noite | 24 de 60 min | 26 de 60 min |
| Mochila | cheia aos 6 min | cheia aos 4 min |

## Ritmo (semente 12345)
- 0–10 min: ritmo bom. Limpa o terreno, minera e ergue o piso e parte das paredes.
- 10–60 min: parado. Fica em "material: stone" sem quebrar nada. É defeito do bot.

## Conclusões sobre o JOGO (separadas das falhas do bot)

### Prováveis problemas de design
1. **Vida quase não regenera.** Só regenera com fome ≥ 80 (`simulation/nutrition.rs`).
   - Quem come quando está com fome fica entre 45 e 80 e nunca cura.
   - Na semente 2026, a vida ficou em 42 por 34 minutos seguidos.
2. **A comida do kit dura cerca de 1 hora.**
   - A fome cai uns 3 pontos por minuto andando; 8 refeições cobriram a hora.
   - O bot não achou nenhuma fonte de comida no caminho.
   - Depois da primeira hora, sobreviver depende de plantar ou caçar, e nada no início leva a isso.
3. **A mochila de 48 kg enche em 4–6 minutos de mineração.**
   - Pedra pesa de 1,2 a 1,8 kg; 30 blocos já lotam.
   - Os elementos de mineração (Si, Al, Fe) somam 5 kg ou mais a cada 100 unidades.
   - Sem baú, gerenciar a mochila vira a atividade principal.
4. **Não há madeira perto do pouso nas duas sementes.**
   - Toda a progressão de madeira fica bloqueada: tábuas, bancada, cerca, porta.
   - O caminho só de pedra funciona, mas a casa fica cinza e sem portas nem janelas.
5. **Terreno acidentado no pouso (2026).** Em 42 setores explorados, nenhum lugar de 7×7 plano e seco.
   - Pode ser o critério do bot rígido demais; vale checar à mão.
6. **Dano sem causa clara (2026: de 100 para 61 e depois para 42).** Muito provavelmente queda ao cavar ou subir. Nenhum aviso apareceu no log.

### Alcançável?
- **Primeiros 10 minutos:** sim. Pousar, minerar e começar uma casa de pedra funciona e anda rápido.
- **Fabricar, fornalha e ferro:** não verificado. O bot travou antes de chegar lá.
- **Picareta de aço e etapas seguintes:** não verificado.

### Diversão (pelos sinais disponíveis)
- Bom: o começo tem progresso visível e rápido.
- Ruim: depois de 5 minutos, o tempo vai para mochila cheia, fome e procurar terreno.
- Ruim: o dia/noite (~26 min por ciclo) aparece, mas a noite não muda nada sem criaturas.

## Falhas do BOT (não do jogo)
- Trava em "material: stone" depois de terminar o piso e as paredes baixas.
- Critério de terreno rígido demais: não constrói em encosta.
- Sem baú e sem madeira, não chega a fabricar nada.
- Come só abaixo de 45, então nunca cura. Um jogador comeria antes.

## Testar à mão primeiro
1. Regeneração de vida com a fome entre 50 e 80.
2. Distância até a primeira árvore a partir do pouso.
3. Quanto tempo leva para lotar a mochila minerando.

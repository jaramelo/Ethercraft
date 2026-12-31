# 002 · Estados deduzidos

**Problema.** O modo do jogador e a fase da nave estavam espalhados em vários campos. Uma máquina de estados nova, guardada à parte, poderia discordar deles.

**Decisão.** `Game::stance()` e `Game::ship_state()` calculam o estado a partir dos campos que já existem. Nada novo vai para o save. O F3 mostra os dois.

**Custo.** Não há histórico de transições. Quem precisar saber "acabou de pousar" usa `touch_down`.

**Provas.** Testes em `game::flight` e `game::playground`.

# 002 · Estados deduzidos

**Problema.** O modo do jogador e a fase da nave estavam espalhados em vários campos. Uma máquina de estados nova, guardada à parte, poderia discordar deles.

**Decisão.** `Game::stance()` e `Game::ship_state()` calculam o estado a partir dos campos que já existem. Nada novo vai para o save. O F3 mostra os dois.

**Custo.** Não há histórico de transições. Quem precisar saber "acabou de pousar" usa `touch_down`.

**Provas.** Testes em `game::flight` e `game::playground`.

**Casco (01/01/2027).** O desgaste (`Progress::ship_strain`) é o único número guardado; a condição (em ordem, pede manutenção, em falha) é deduzida dele. Só batidas acima de 16 m/s contam, e o painel avisa desde 9 m/s. Em falha a nave perde o turbo e 40% do empuxo para a frente, nunca a subida: ninguém fica preso num planeta. O conserto usa aço em solo e é de graça na nave-mãe. Saves antigos carregam com a nave em ordem.

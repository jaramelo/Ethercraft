# Dona-da-mata

Um parasita que toma uma floresta a partir de uma raiz só. Cedo, dá para matá-lo e salvar as árvores. Tarde, elas só estão de pé por causa dele.

- Só universos **v20 ou mais novos**, em mundos vivos com floresta. O gerador não sabe de nada disso: o terreno da v20 é o mesmo. A mudança é gravada como edição, como a da chuva que petrifica. Um universo v20 criado antes desta versão também ganha o parasita.
- `/tp parasita` leva à raiz mais próxima. `/anos N` deixa ver o avanço.

## O que acontece

`universe/strangler.rs` diz onde fica cada região e o estado das árvores de um lugar em cada ano. A borda começa a 30 a 55 m da raiz, anda de 0,9 a 2 m por ano e para entre 140 e 200 m.

| Tempo no lugar | Árvores |
|---|---|
| 1 a 7 anos | metade das folhas vira folha de dona-da-mata (bloco 1182) |
| 20 anos | todas as folhas são dela, os troncos ficam ocos (bloco 1183) e a planta baixa rareia na sombra |

No centro, sobre um monte de troncos ocos, brilha a **Raiz-mãe** (bloco 1184). Quem a tira decide o destino da mata:

| Depois do corte | Onde ela estava há menos de 20 anos | Onde estava há mais de 20 |
|---|---|---|
| até 1 ano | nada muda | as folhas caem |
| 1 ano | a árvore volta a ser como era | troncos ocos de pé |
| 14 anos | | os troncos caem |
| 30 anos | | cresce a mata que havia ali |

- **Deixar viva também tem valor:** colmeias entre as flores dela rendem 1,5 vez.
- **Matar tarde tem custo:** os animais que comem plantas naquela região perdem até 45% da população, na proporção da mata que vivia dela, e se recompõem com o tempo.
- **O que as pessoas fazem fica:** só árvores selvagens são tomadas. Troncos colocados, mudas plantadas e árvores que rebrotaram resistem. A mata nova não cresce por dentro de uma construção.
- Um tronco oco rende uma tábua.

Aparece na página Expedição, no atlas, na crônica e nas notícias da volta.

## Saves, rede e custo

- `Memory::grips` guarda cada raiz e o ano em que foi cortada; `Memory::taken`, até que ano cada pedaço de 32 m foi atualizado (até 4096). Saves antigos abrem sem os campos.
- Rede: protocolo `/18`, pelos três blocos novos. Em grupo, quem escreve a mudança é o líder.
- Uma coluna de terreno muda a cada 0,25 s, no máximo. Depois do corte, o jogo gera de novo a mata original fora da linha principal, para não travar o quadro.

## Limites

- De longe, o horizonte ainda mostra a mata original até o terreno carregar.
- Os bichos não mudam de comportamento perto dela.

# Chuva que petrifica

Em alguns lugares dos mundos vivos a chuva traz calcário. O que fica no tempo vira pedra, um pouco mais a cada ano do mundo, com o jogador por perto ou não.

- Só universos **v19 ou mais novos**, em mundos com vida e chuva de água (entre 3 °C e 57 °C). Universos v18 e anteriores não mudam.
- O gerador não sabe de nada disso: o terreno da v19 é o mesmo. A pedra é gravada como edição, como fazem os terremotos e as erupções.
- `/tp pedra` leva à mata de pedra mais próxima. `/anos N` deixa ver o avanço.

## O que acontece

`universe/petrify.rs` diz onde fica cada região, até onde a pedra chega em cada ano e há quantos anos um ponto está nela. A borda começa a 45 a 90 m do centro, anda de 0,8 a 2 m por ano e para entre 150 e 220 m.

| Tempo na chuva | O que muda |
|---|---|
| 1 a 6 anos | folhas viram folhas petrificadas (bloco 1180) ou caem; cipós somem |
| até 3 anos | capins, flores e samambaias morrem |
| 3 anos | o chão vira travertino |
| 12 anos | troncos viram madeira petrificada (bloco 1179) |
| cerca de 9 anos por degrau | a crosta sobe um quarto de bloco, até dois blocos |

- **Telhado protege.** Só pega pedra o que tem céu aberto em cima. Copa de árvore não conta como telhado.
- **O que foi construído fica como está.** Um bloco cheio exposto ganha uma camada fina por cima, que não engrossa. Quem limpa o telhado só vê a camada voltar uns 15 anos depois. Baús, portas, escadas e plantações não são cobertos.
- **A exceção são troncos e folhas crus:** deixados ali, viram pedra também. É um jeito de fazer madeira petrificada.
- **Crosta no traje:** dois minutos de chuva em campo aberto tiram até 35% do passo. Sai em 45 s debaixo de um teto, ou em 4 s dentro da água.
- Quatro folhas petrificadas viram um bloco de travertino, que pode ser polido.

Aparece na página Expedição, no atlas, na crônica e nas notícias da volta. As gotas caem brancas.

## Saves, rede e custo

- `Memory::crusts` guarda até que ano cada pedaço de 32 m já foi coberto, para nada ser cobrado duas vezes (até 4096 pedaços; uma região inteira usa uns 220). Saves antigos abrem sem o campo.
- Rede: protocolo `/16`, pelos dois blocos novos. Em grupo, quem escreve a pedra é o líder; os outros recebem as edições.
- No máximo uma coluna de terreno (32 × 32 m) muda a cada 0,25 s, da mais perto para a mais longe.

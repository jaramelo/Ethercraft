# Marés do ar

A estrela e, nas luas, o gigante gasoso puxam o ar como puxariam um mar. Regra em `src/universe/airtide.rs`; no jogo, `src/game/airtide.rs`. Vale para mundos v10 ou mais novos que tenham ar. Tudo sai do lugar e da hora: nada é gravado, o terreno não muda e a rede continua `/20`.

## A maré

- A pressão sobe debaixo do gigante e do lado oposto, e desce no meio: duas marés por dia.
- O vento acorda nas viradas e corre na direção do gigante (ou do lado oposto, quando ele já se pôs). No pico e no fundo da maré o ar para.
- Com gigante e estrela alinhados, vem ventania. Com os dois em ângulo reto, passam dias sem vento forte.
- Um planeta sem gigante só tem brisas. Só gigantes têm luas neste jogo, e não se pousa neles: por isso o vento forte existe apenas nas luas.
- Num mundo preso à estrela, ela não se move no céu e não levanta maré. Mundo sem ar não tem vento.

## Quem sente

| Quem | O que muda |
|---|---|
| Animais | O vento leva o seu cheiro. Quem está para onde ele sopra nota você de até quase o dobro da distância; contra o vento, você chega bem mais perto |
| Manadas | Juntam-se mais no vento forte |
| Aves em V | Viajam com o vento forte, e passam o dobro de vezes |
| Aves pequenas | Voam baixo quando a pressão cai depressa |
| Borboletas e libélulas | Somem no vento forte |
| Peixes | Mordem antes quando a pressão cai depressa |
| Montanhas de basalto | Cantam mais alto |
| Bússola biológica | Sente mais longe o que está contra o vento |

Debaixo da terra e debaixo d'água o vento não chega, nem o cheiro.

## Como prever

- Página Expedição, "Maré do ar": pressão, para onde sopra e quando vem o próximo pico.
- A estação ambiental mostra a mesma previsão para o lugar onde está.
- Sementes no ar, folhas soltas e a chuva inclinada mostram o vento.
- Criativo: `/ceu vento` adianta o relógio até pouco antes do próximo vento forte.

## Limites

- A relva balança como antes, sem seguir o vento da maré.
- O vento não empurra o astronauta nem a nave.
- Em grupo, o cheiro que os animais comuns sentem é o de quem cuida deles; os outros jogadores são percebidos como antes.

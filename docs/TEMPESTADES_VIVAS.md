# Tempestades vivas

Algumas chuvas de mundos vivos trazem algo nas nuvens e mudam o que cresce no
chão. Regras em `src/universe/livestorm.rs`; no jogo, `src/game/livestorm.rs`.
Tudo sai da semente e do relógio: nada novo vai para o save nem para a rede, e o
terreno não muda. Vale para mundos v10 ou mais novos; as grandes tempestades
de décadas, para v14 ou mais novos.

## Chuva luminosa

Microrganismos brilham nas gotas e no horizonte durante a noite. Até um dia
depois, parte das plantas baixas fica acesa. Colher uma planta acesa dá também
um Esporo luminoso, usado em lâmpadas.

## Chuva de sementes

O vento traz sementes de um lugar real do planeta, a centenas de km contra o
vento, com temperatura parecida. A Vesper diz de onde. Até 4 sementes de
lavoura daquele lugar caem perto de quem estiver ao ar livre (ou fibra, se nada
de comer cresce lá). As plantas de lá brotam em manchas entre as daqui e somem
em 4 dias locais. A primeira colheita de cada espécie de fora rende 15 XP.

## Grandes tempestades

Trechos de 600 a 1.400 m são semeados a cada 70 a 200 anos. As plantas de fora
tomam até 70% do campo em 3 anos, ficam uns 30 e somem aos 60. Cada vez elas vêm
de outro lugar. A Vesper conta na volta de uma viagem, e a sonda de testemunhos
lê o pólen e prevê a próxima.

## Onde aparece

- A estação ambiental avisa: "Nas nuvens: chuva de sementes em 6 min".
- Criativo: `/clima brilho`, `/clima sementes` e `/clima auto`.

São raras: 8% dos períodos de chuva comum (de 2 min) e 16% dos de tempestade
extrema, metade de cada tipo.

## Limites

- As plantas novas trocam de espécie, mas rendem o mesmo que as do lugar.
- Animais não mudam de dieta por causa delas, e árvores em blocos não mudam.
- O que `/clima` força some ao voltar para `auto`.

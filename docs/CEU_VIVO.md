# O céu que governa a vida

O que o calendário do Dossiê anuncia agora acontece, no céu e no chão. Regras
puras em `src/universe/heavens.rs`; no jogo, `src/game/heavens.rs`. Tudo sai da
semente e do dia, então a previsão está sempre certa. A geração dos mundos não
muda, os saves não ganham campos e o protocolo de rede continua `/10`. Vale para
mundos v10 ou mais novos.

## Eclipses

- Antes a sombra vinha numa fração fixa do dia do planeta, que era noite em
  muitos lugares, e só mudava a imagem. Agora cada lugar vê o eclipse ao seu
  meio-dia, por 0,08 dia de cada lado.
- Só gigantes gasosos têm luas, e neles não se pousa. Por isso ninguém podia ver
  um eclipse. Agora quem está numa lua vê o gigante cobrir o Sol. Cerca de 70%
  dos sistemas iniciais têm uma lua onde se pousa (1392 de 2000 sementes).
- A luz cai a 8%: a temperatura desce, o que caça à noite sai, a lavoura a céu
  aberto para, e as estrelas aparecem. Não dá para dormir na sombra.
- A sombra dos anéis segue a mesma regra, todo dia, nas latitudes que ela cruza.
- Mundos errantes, sem estrela, não têm eclipse nem o anunciam.

## Chuva de meteoros

Uma vez por ano do planeta, um dia inteiro. São até 90 quedas por região de 1 km
por dia, sempre nos mesmos lugares e horas para a mesma semente. A pedra queima
3 s no ar e abre uma cratera se cair a menos de 220 m, com minério de fora no
fundo. Assusta animais a 160 m, fere a menos de 9 m e não cava onde alguém
construiu.

## Floradas

Dependem das estações: na primavera de cada hemisfério, duas vezes por ano ou,
em mundos sem estações, nos dias de lua gigante. Parte da relva e das
samambaias mostra flores ou tapetes de pétalas, sem trocar de lugar nem de
identidade. Cada planta colhida rende o dobro e as colmeias trabalham com as
flores silvestres.

## Lua ou gigante perto

No ponto mais próximo, os peixes mordem antes e vêm aos pares.

## Comandos (criativo, sem amigos no mundo)

`/ceu eclipse`, `/ceu meteoros`, `/ceu lua`, `/ceu florada`: o relógio anda até o
próximo evento visto dali.

## Limites

- O mar não sobe nem desce com a maré.
- O planeta inicial não tem lua: para ver um eclipse é preciso pousar numa.
- A sombra dos anéis não muda com as estações.

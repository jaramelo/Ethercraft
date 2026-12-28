# Montanhas magnéticas (worldgen v20)

Em alguns lugares o chão guarda tanta magnetita que o campo dela entorta a bússola. Não há placa nem aviso no mapa: a bússola errada é a pista.

- Só universos novos (v20, marcador A384), em mundos rochosos. Fora das montanhas o terreno é o da v19, que fica congelada em `frozen_terrain.rs`. `AETHER_WORLDGEN=19` cria um universo v19.
- `/tp ima` leva à mais próxima. `/clima ima` força uma tempestade por dois minutos. `/anos N` deixa ver o crescimento.

## O lugar

`universe/lodestone.rs` ergue uma agulha maior no centro e umas 40 em volta, até 210 m dela, todas inclinadas para ela. São de Magnetita (bloco 1181) com veios de minério de ferro. Duas magnetitas dão uma pepita de ferro na mochila.

## O campo

- Alcança 520 m. Só as letras da bússola se desviam, na barra do alto e no mapa pequeno. A nave e os marcadores continuam certos, porque vêm do rádio do traje.
- **Achar a fonte:** o traje lê a bússola sozinho a cada 110 m. A terceira leitura cruza com as outras e marca a montanha no mapa. Quem chega a 40 m dela não precisa das três.
- O detector de minério perde até 80% do alcance ali dentro.
- As aves que voam em bando giram em volta da montanha quando ela está a menos de 220 m do jogador. Bandos em V seguem seu caminho.

## Tempestades magnéticas

O tempo é dividido em turnos de 120 s, e uns 14% deles são tempestade. Limalha sobe do chão, a bússola balança, até seis pepitas de ferro por turno saltam perto do jogador e o traje recarrega a até 14 m de uma agulha. Em caverna nada disso acontece.

## As décadas

- Uma agulha cresce cerca de 1 m a cada 12 anos, até 8 m. Se foi minerada, o que cresce repõe primeiro o que falta, a partir do toco. Blocos do jogador no caminho ficam como estão.
- O campo se inverte a cada 55 a 130 anos: a bússola que apontava para a montanha passa a apontar para longe dela.
- As duas mudanças aparecem nas notícias da volta, e a inversão também no atlas.

## Saves, rede e custo

- `Memory::surveys` guarda as leituras, se a fonte foi achada e quanto cada agulha já cresceu (até 128 montanhas). Saves antigos abrem sem o campo.
- Rede: protocolo `/17`, porque uma versão antiga geraria a v20 de outro jeito. Em grupo, quem faz as agulhas crescerem é o líder.
- A conta roda duas vezes por segundo e muda no máximo uma agulha por vez.
- O agente que fabrica itens usa magnetita se já a tiver, e continua procurando minério de ferro comum.

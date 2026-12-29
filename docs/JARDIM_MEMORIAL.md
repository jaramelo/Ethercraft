# Jardim memorial e museu das expedições

As duas salas de popa da Lázaro-09 guardam o que as viagens trouxeram. À esquerda do corredor ficam doze canteiros. À direita, seis expositores.

## Mudas

O **Estojo de mudas** (item 985; 2 tábuas, 2 fibras e 1 vidro) colhe com o botão direito uma muda do capim, junco, samambaia ou flor silvestre ao alcance. Ele leva seis. A muda guarda a espécie, o mundo, o lugar, o bioma, a temperatura e o ano.

Não dá muda: uma espécie que já está no estojo ou viva na nave, um cultivo fugido de laboratório ou uma planta dos seus próprios bosques.

## Canteiros

- **F** junto de um canteiro vazio planta a primeira muda do estojo. O F só faz isso perto de canteiros e expositores; no resto da nave continua sendo desembarcar.
- As plantas crescem com o tempo de bordo, como a biosfera: 30 minutos de jogo valem um ano, e as viagens somam os anos hibernados. Uma espécie leva de 1 ano mais 2 por metro de altura.
- Sem energia na nave elas murcham e morrem em 6 anos. A luz as recupera em 2. Da que morreu fica a placa.
- Cada adulta devolve 0,6% da água que o núcleo gasta.
- **F** em uma adulta tira uma muda enraizada. Agachado, F esvazia o canteiro.

## Bosques

Com o estojo na mão, **agachado + botão direito** planta uma muda enraizada em terra firme. Ela exige mundo vivo, céu aberto, chão com vegetação e temperatura a menos de 18 °C da de origem.

O bosque vai de 6 a 60 m em 12 anos. A espécie toma as plantas baixas em volta, e a terra dele conta como cuidada por uma estação de restauração: recupera clareiras e resiste a pragas e cultivos fugidos. A até 1,5 km de onde foi colhida, a planta voltou para casa e vale mais experiência. O retorno de uma viagem conta quanto os bosques cresceram.

## Expositores

Cada um é preenchido pelos registros que o save já guarda. F passa para a peça seguinte.

| Expositor | De onde vem |
| --- | --- |
| Testemunhos do solo | sonda de testemunhos; mostra as rochas reais de cada coluna |
| Achados arqueológicos | peças postas nas vitrines do museu |
| Vida extinta | genomas lidos |
| Raças criadas | raças fixadas no rebanho |
| Cultivos de laboratório | cultivos fugidos estudados |
| Diário das viagens | viagens entre estrelas |

## Dados

- `ShipSystems::garden` (mudas e canteiros) e `Memory::groves` (bosques), ambos com valor padrão: saves antigos abrem com o jardim vazio.
- As regras ficam em `src/memorial.rs`, o jogo em `src/game/memorial.rs`, o desenho em `ship_art.rs` e o painel em `rendering/memorial_ui.rs`.
- O terreno e o protocolo de rede não mudam. Identidade, lugar e colheita de cada planta em volta de um bosque também não: só a espécie mostrada.

Criativo: `/jardim`, em solo, enche os canteiros com as espécies em volta.

## Limites

- Os bosques e o jardim são de cada jogador: um amigo não vê os seus.
- Só entram plantas baixas com espécie própria; árvores e fungos, não.
- Não há colisão nos canteiros nem nos expositores, como no resto do mobiliário da nave.

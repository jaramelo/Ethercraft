# Memória relativística do universo

Nada viaja mais rápido que a luz: nem a Lázaro-09, nem as notícias. Regras em
`src/relativity.rs`; no jogo, `src/game/relativity.rs`; painéis em
`src/rendering/relativity_ui.rs`. A geração dos mundos não muda e saves antigos
abrem com tudo vazio.

## Velocidade de cruzeiro (NAV, Galáxia)

| Cruzeiro | Velocidade | 12 anos-luz: lá fora | A bordo | Energia da nave |
|---|---|---|---|---|
| Padrão | 0,92 c | 13,0 anos | 5,1 anos | nada, como sempre foi |
| Lento | 0,60 c | 20,0 anos | 16,0 anos | nada |
| Limite | 0,99 c | 12,1 anos | 1,7 ano | 60% |

Os anos lá fora mudam matas, animais, instalações e estações de restauração.
Os anos a bordo envelhecem a cúpula de vida da nave. Sem energia para o Limite,
o botão fica desligado.

## Ida e volta à mesma estrela

Da nave-mãe, com a SSTO acoplada: 10, 25, 50, 100 ou 200 anos lá fora. Gasta 25%
de energia, mais a do cruzeiro. A nave volta para o mesmo planeta e o pouso mostra
o que os anos fizeram. Não conta como salto na campanha, e com amigos no mundo
não é possível, como em `/anos`.

## Transmissões com atraso

Instalações sob seu comando, estações ambientais e estações de restauração
transmitem sozinhas. Uma mensagem sai na data em que a coisa aconteceu e só é
ouvida quando `data + distância em anos-luz` já passou onde a nave está. Quem
sai a 0,92 c para uma estrela a 12 anos-luz chega sabendo só do primeiro ano
depois da partida; o resto vai chegando com os anos. Chegam:

- instalação que ficou sem energia ou terminou de se reconstruir;
- cada fase de uma estação de restauração;
- incêndios, pragas e vendavais perto de uma estação ambiental;
- a volta de uma espécie extinta pela caça, se houver uma estação ambiental no planeta.

Tremores sentidos pelos sismógrafos não são enviados: seriam centenas por década.

## Ouvir outra estrela

OUVIR (10% de energia, da nave-mãe) aponta a antena para um sistema vizinho e
grava o ruído da estrela e o aviso das instalações antigas que ainda tinham
energia quando a luz saiu, em até 4 km do local de pouso de costume de cada
planeta. O aviso descreve a instalação de verdade, que fica marcada no mapa
daquele mundo. Vesper calcula, para a velocidade escolhida, se o núcleo ainda
estará aceso na chegada e por quantos anos.

## Dossiê (K)

- **Memória relativística:** anos lá fora e hibernando, tempo em órbita e em
  solo por mundo, há quanto tempo cada um foi visto, em que ano ele aparece
  visto daqui, e as viagens feitas.
- **Arquivo de vozes:** as mensagens com data de envio e de escuta e a leitura
  de Vesper. Em órbita do mundo certo, "Pousar perto deste sinal".

## Limites

- 200 viagens, 512 mundos e 300 vozes guardados; os mais antigos saem primeiro.
- O tempo por mundo começa a contar nesta versão. Equipamentos de saves antigos
  ganham endereço se estiverem a até uma célula de onde a nave está, do último
  setor ou da origem.
- As vozes são texto: ainda não têm som próprio.

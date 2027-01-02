# Modo Demiurgo

É o modo criativo com um menu a mais, aberto pela tecla **U**: viajar para
qualquer estrela, gerar mundos e criar espécies. Cada aba e cada parâmetro tem
um ícone; o do modo (olho no triângulo) aparece na tela enquanto ele está ligado.

**Como ligar:** Novo universo → Demiurgo, ou `/gamemode demiurgo` num mundo que
já existe. `/gamemode sobrevivencia` ou `criativo` desliga. O que foi criado
continua no mundo.

## Viajar
Lista as estrelas a até 2 setores do centro escolhido. Dá para digitar o setor,
voltar à origem ou sortear um lugar distante, e filtrar só sistemas com vida.
Cada planeta tem **Ir para a órbita** e **Pousar**. O salto não gasta energia e
não avança o calendário. As viagens normais (N) continuam como eram.

## Gerar mundo
Tipo (as classes sólidas do gerador), temperatura, pressão, raio, gravidade,
duração do dia, variação do relevo e até 6 árvores com altura e cor da folha.
O planeta nasce no sistema atual, na órbita em que a estrela dá a temperatura
pedida. O globo e os textos ao lado vêm do planeta que será criado. Depois de
criado ele não muda.

**Gerar mundo e ir para lá** cria o planeta, leva você até ele, pousa e deixa você a pé.

- Os limites de temperatura e pressão dependem do tipo.
- O tipo decide se há vida nativa e mares; não são opções separadas.
- Até 64 planetas e 64 espécies por universo.
- Só em universos v14 ou mais novos. Os antigos abrem o menu apenas para viajar.

## Criar espécie
Corpo de uma linhagem que o jogo já desenha, nome, alimentação, tamanho,
velocidade, cores, desenho da pele, brilho, hábito noturno, território, faixa de
temperatura e abundância. Em **Minhas criações** a espécie é solta ou retirada
do planeta atual, mudada, ou visitada (`/tp especie [nome]` faz o mesmo).

**Gerar espécie neste mundo** faz nascer de 1 a 12 delas à sua frente (a pé) e a
solta no planeta. As do mar levam você até a mais próxima.

- Ela ocupa só lugares que a natureza deixou vazios: nenhum animal nativo some.
- Pode viver em mundos sem vida nativa, se aguentar o clima.
- Não entra nas contas da cadeia alimentar da região (o guia mostra as nativas).

## Por dentro
- `universe/demiurge.rs`: os dados e o registro usado pela geração.
- `game/demiurge.rs`: as ações. `rendering/demiurge_ui.rs`: o menu.
- O gerador **não mudou**: um planeta criado é um seed v21 (ou da versão do
  universo) procurado para os parâmetros. Não há v22, e os testes de terreno
  congelado são os mesmos.
- Os planetas criados vão para o fim da lista do sistema, então o índice salvo
  dos outros não muda.
- No save entram os campos `works` e `demiurge`. Saves antigos abrem sem eles.

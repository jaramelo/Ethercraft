# O que adaptar do Minecraft (22/12/2026)

## Como foi pesquisado
- **Fonte:** cópia offline oficial da wiki (Kiwix, novembro de 2026), soma SHA-256 conferida.
- **Extraído:** texto de 17.680 artigos, 10,2 milhões de palavras, pesquisável.
- **Lido:** seções de cerca de 40 artigos, os que decidem os lotes abaixo. O resto não foi lido.
- **Números:** da edição Java, salvo indicação. 20 ticks = 1 segundo.
- **Nosso lado:** conferido no código, com arquivo citado.
- **Licença:** texto da wiki é CC BY-NC-SA. Adaptamos regras; nunca texto, arte ou nomes.
- **Fora do plano:** máquinas complexas (pistão, repetidor, comparador, fabricador). Decisão do usuário.

## 1. Noite justa (saves atuais)
**Hoje:** inimigo nasce de noite ou no subsolo, a 22–39 m, sem olhar luz (`enemies.rs:686`).
Percebe a 30 m, e agachar não muda nada.

| Regra do Minecraft | Adaptação |
|---|---|
| Nasce só com luz de bloco 0 e luz do céu até 7 | Lâmpada impede o nascimento; usar `voxel/light.rs` |
| Luz cai 1 por bloco, somando os três eixos; tocha tem 14 | Conferir se o nosso alcance é parecido |
| Nunca nasce sobre vidro, folha, gelo ou laje baixa | Mesma lista: dá controle a quem constrói |
| Nasce a 24 blocos ou mais, dentro de 128 | Já temos 22–39 m; manter |
| Agachado, o inimigo percebe a 80% da distância | Usar 50%: 30 m é pouco para 80% fazer diferença |
| Sensor ouve a 8 blocos; agachado não gera som | Correr, cavar e atirar chamam atenção; agachar não |
| Warden: +35 por ruído, +10 por projétil, +100 por golpe; ataca em 80 | Um caçador cego, só em cavernas fundas |
| Longe de 32 blocos por 30 s, some 2,5% por segundo | Já somem a 72 m; manter |
| Tempestade conta como noite para nascer | Copiar: tempestade fica perigosa |

## 2. Vida no rio (saves atuais)
| Regra do Minecraft | Adaptação |
|---|---|
| Espera de 5–30 s; aviso de 1–4 s; puxar em meio segundo | Copiar; janela de 1 s, mais amigável |
| Chuva corta 20% da espera; sem céu aberto ela dobra | Copiar |
| 85% peixe, 10% lixo, 5% tesouro | Copiar; peixe vem da fauna da região |
| Tesouro exige água parada de 5×5 por 2 de fundo | Copiar: valoriza lagos e rios largos |
| Barco: 8 blocos/s na água, 40 no gelo; não sobe corrente em degrau | 8 m/s mais a correnteza de `currents.rs`; gelo a 20 m/s |
| Composteira: 30% folha e semente, 65% fruto, 85% pão, 100% bolo; 7 camadas | Copiar por grupo; rende 1 adubo |
| Adubo avança 2–5 estágios (temos 4) | Avança 1 estágio |
| Plantação cresce até 2× mais rápido em fileiras alternadas | Somar bônus em `farming.rs` |
| Abelha poliniza até 10 plantas por viagem | A colmeia que já existe acelera plantas próximas |

## 3. Subsolo que recompensa (só universos novos, v12)
**Hoje:** só profundidade mínima; ferro e cobre sem camada ideal (`geology.rs::ore`).

| Regra do Minecraft | Adaptação |
|---|---|
| Pico por minério: cobre 43, ferro 14, ouro −18, diamante −59 | Cobre 20 m, estanho 45 m, ouro 80 m, cristal 130 m |
| Diamante exposto ao ar é descartado em 50%, 70% ou 100% | Cristal e ouro: 50% na parede de caverna |
| Veio gigante: rede ramificada, até 2.000 minérios | Um veio por região, com rocha de enchimento própria |
| Só 30% do veio é alterado; 10–30% disso é minério | Copiar: veio denso demais quebra a economia |
| Fonte sulfurosa na superfície indica a caverna | Fonte, planta ou pedra denuncia caverna ou veio |
| Gêiser: 1–5 s ativo, 15–60 s parado, altura 5× a água | Os gêiseres de `minerals.rs` passam a arremessar |
| Caverna de gelo: chão quebradiço sobre água, pingentes caem | Bioma novo de caverna em mundos frios |

As profundidades sugeridas são proposta nossa e precisam de teste de quantidade por área.

## 4. Vila viva (saves atuais)
**Hoje:** a troca devolve presente sorteado; a vila tem nível (`villagers.rs`).

| Regra do Minecraft | Adaptação |
|---|---|
| 5 níveis de profissão: 0, 10, 70, 150 e 250 de experiência | Três níveis; profissão combina com o clado |
| 2 ofertas novas por nível, fixas após a primeira troca | Copiar: ofertas visíveis antes de pagar |
| 12–16 usos por oferta; repõe 2 vezes ao dia | Copiar pelo relógio do planeta |
| Preço sobe com procura e cai com reputação | Copiar com teto de ±50% |
| Reputação: troca +4 (máx. 25), agressão −25, morte −25 com peso 5 | Copiar; esquece aos poucos |
| Vendem mapas de estruturas | Vender marcador para ruína ou maravilha |
| Invasão: aviso de 30 s; 3, 5 ou 7 ondas pela dificuldade | Só quando o jogador aceita; 2, 3 ou 4 ondas |
| Vitória: 30% de desconto por tempo limitado | Copiar |

## 5. Provações (saves atuais, ruínas existentes)
| Regra do Minecraft | Adaptação |
|---|---|
| Ativa a 14 blocos com linha de visão | Copiar |
| 6 inimigos no total, 2–3 por vez, 1 a cada 1–2 s | Copiar |
| Recarrega em 30 min | Copiar: dá motivo para voltar |
| Metade das vitórias dá chave; cofre abre 1 vez por jogador | Sempre dá chave no primeiro êxito |
| Cofre mostra o que pode sair | Copiar: melhora a expectativa |
| Versão difícil é opcional e rende mais | Item que o jogador escolhe usar |

## 6. Conteúdo solto, barato e bom
- **Acampamento abandonado:** 10 barracas × 49 cenas = muita variedade com poucas peças; leva a outro lugar.
- **Mapa dentro do baú:** cada achado aponta para o próximo; no Minecraft nunca repete destino.
- **Mercador viajante:** visita rara, fica 40 min e vende itens de outros planetas.
- **Farejador:** animal que desenterra semente antiga a cada 8 min; bom papel para fauna domesticada.
- **Fogueira sinalizadora:** fumaça de 24 blocos marca a base de longe.
- **Cobre que envelhece:** `chemistry.rs` já tem corrosão, mas só o relatório de terminal usa.
- **Frio que desacelera:** 7 s até metade da velocidade; roupa certa anula.

## 7. O que não copiar
- **Geração de relevo, clima e aquíferos:** o nosso modelo físico já é mais rico.
- **Fome com saturação:** o jogador já cuida de O₂, energia, temperatura e radiação.
- **Encantamento:** ferramentas Mark I–VI e perícias ocupam esse lugar.
- **Fogo que se espalha:** risco alto de destruir a base; valor baixo.
- **Inimigo por falta de sono (fantasma após 1 h sem dormir):** pune sem ensinar.

## 8. Ordem recomendada
1. Noite justa · 2. Vida no rio · 3. Vila viva · 4. Provações · 5. Subsolo (v12).

O subsolo fica por último: muda a geração e exige universo novo.
A taxonomia dá nome e variedade a peixes, iscas, veios, profissões e arenas.

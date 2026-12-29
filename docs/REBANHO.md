# Herança dos animais

- Genes: `src/lineage.rs`; rebanho em jogo: `src/simulation/livestock.rs` e `src/game/herd.rs`; painel: `src/rendering/herd_ui.rs`. O terreno não muda.
- Oito genes em pares: porte, passo, produção, vigor, bravura, matiz, tom e brilho. A cria recebe uma cópia de cada pai, com pequenas mutações e, em 2% das vezes, um salto maior.
- Os animais soltos têm genes tirados do seu id, sem nada gravado. O animal domesticado mantém o corpo que tinha na natureza.
- Efeitos no limite: porte ±35%, passo ±30%, espera por produto de 0,5 a 1,8 vez, duas unidades por coleta com produção acima de 0,6, mordida do guardião até 1,7 vez; os mansos atendem à comida de mais longe.
- Brilho é recessivo: só aparece com duas cópias e pode pular gerações.
- Consanguinidade: parte dos genes cujas duas cópias vêm do mesmo ancestral. Ela tira vigor, alonga o descanso entre crias e atrasa o crescimento.
- Raça: gene acima de 0,5 a partir da 4ª geração. Raças possíveis: Gigante, Miniatura, Ligeira, Farta, Rústica, Sentinela e Mansa.
- Longe do jogador, uma geração passa a cada 4 anos. Dois ou mais animais da mesma espécie são sucedidos por descendentes, em mesmo número e nos mesmos lugares, com 12% de pais vindos da natureza e seleção natural: a raça volta aos poucos ao tipo selvagem. Um animal sozinho espera como antes.
- Saves antigos abrem: animais sem genes gravados recebem os do seu id. Rede: protocolo `/7`.

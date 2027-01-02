# Aether-Voxel: Hard Frontier

> **Geração atual:** universos novos usam a worldgen **v23**
> ([WORLDGEN_V10.md](docs/WORLDGEN_V10.md), [COLONIAS_V15.md](docs/COLONIAS_V15.md), [BASALTO_V16.md](docs/BASALTO_V16.md), [CREPUSCULO_V17.md](docs/CREPUSCULO_V17.md), [JARDINS_V18.md](docs/JARDINS_V18.md), [COLINAS_V19.md](docs/COLINAS_V19.md), [MONTANHAS_MAGNETICAS_V20.md](docs/MONTANHAS_MAGNETICAS_V20.md), [ARCAS_V21.md](docs/ARCAS_V21.md), [BIOSFERA.md](docs/BIOSFERA.md), [FISICA_E_COLOSSOS.md](docs/FISICA_E_COLOSSOS.md)). Saves antigos preservam a
> versão com que nasceram (v9 e anteriores ficam congeladas);
> `AETHER_WORLDGEN=9` cria um universo v9.
> Algumas descrições históricas abaixo ainda se referem ao protótipo antigo.

Protótipo jogável em Rust: planeta determinístico, astronauta na superfície e nave pilotável. Requer Windows e GPU compatível com `wgpu`.

```powershell
git clone https://github.com/jaramelo/Ethercraft
cd Ethercraft
cargo build --release
.\target\release\Jaramelocraft.exe 12345 --play --save-dir .\saves
```

## Controles

| Tecla | Ação |
| --- | --- |
| **WASD** | Caminhar (aceleração/freio instantâneos, estilo Minecraft) / propulsores direcionais da nave |
| **Mouse** (1ª pessoa com **V**) | Yaw/Pitch da câmera; cursor travado automaticamente ao entrar em 1ª pessoa, liberado com **Esc** |
| **Setas ← →** | Virar; **↑ ↓** controlam inclinação da nave |
| **Espaço** | Pular (com estamina) / subir com a nave |
| **Shift** | Agachar (reduz a hitbox; devagar), descer com a nave e afundar no nado |
| **Ctrl** ou **W duas vezes** | Correr, com estamina |
| **L** | Despejar uma lata de teste de fluido (salmoura mineral) no caminho |
| **R** (segurar) | Minerar o bloco apontado (dentro do raio de alcance; desativado dentro do casco) |
| **Q** | Colocar o bloco selecionado no vazio adjacente |
| **1..9** | Selecionar slot da hotbar (peso afeta velocidade) |
| **F** | Embarcar na nave / desembarcar aterrissado e parado / subir para o deck da **nave-mãe** (casco voxel, ~26 m do centro do casco) e descer de volta à superfície |
| **V** | Alternar câmera em 1ª pessoa (olhos 1,70 m; 0,90 agachado) / 3ª pessoa |
| **B** | Alternar vista orbital / de superfície |
| **N** | Abrir/fechar painel NAV da nave-mãe (no ar) |
| **Esc** | Suspender/retomar a simulação (menu de pausa CRT; no boot, nada); fecha inventário/painel abertos |
| **Mouse esq./dir./meio** | Minerar / colocar bloco / (criativo) copiar o bloco apontado para a hotbar |
| **Roda do mouse** | Trocar o slot da hotbar |
| **E** | Inventário de 36 slots (9 de hotbar + 27 de mochila), pilhas de 64; clique numa pilha e no destino para mover/juntar |
| **M** | Mapa do planeta: nítido onde você já passou, pálido onde é estimativa; aproxima até LOCAL |
| **K** | Dossiê: memória, falas da Vesper, catálogo de seres com busca e comparação |
| **/meta** nome | Fixa um item como meta: a HUD mostra o próximo passo e o detector segue o que falta |
| **F3** / **F3+S** | Dados de depuração / grava `diagnostico-….txt` na pasta do save |
| **/gamemode** | (chat, T) Alternar Criativo/Sobrevivência (criativo: catálogo pesquisável com todos os blocos, blocos infinitos, mineração instantânea, sem dano/peso) |
| **G** | (criativo) ligar/desligar voo livre — Espaço sobe, Shift desce/acelera |
| **N** | Painel de viagem em qualquer modo: planetas do sistema, sistemas vizinhos, **DESCER** (SSTO assistida, 8 s) e **SUBIR E REACOPLAR** |

O **Campo de treino**, no menu inicial, ensina andar, correr, pular, nadar, sair da água, minerar e construir. Nada dele é gravado.

| Menu | Conteúdo |
| --- | --- |
| **Boot (Main Menu)** | SISTEMAS: telemetria (HP/ST/ALT/modo/fase) + INICIALIZAR SISTEMA; CARGA LOAD: aplica `mothership.ron` ao mundo (setor salvo, casco, inventário, HP/ST); CALIBRAÇÃO: FOV vertical 55°–75° e yaw rate 0,9–3,6 rad/s com efeito imediato; BOOT: ABORTAR OPERAÇÃO decide o fim do processo normal |
| **Pause (Esc)** | Mesmos painéis + RETORNAR AO FLUXO ATIVO / ABANDONAR PARA O MENU INICIAL |

Imagens e sons ficam no Git LFS: baixe com `git clone`, não pelo ZIP do GitHub. Se faltarem, o `RUN.bat` tenta baixar sozinho, e a compilação para com um aviso em vez de abrir uma janela vazia. Se o jogo fechar por erro no Windows, uma caixa mostra o motivo, também gravado em `aether_crash.log`.

O boot direto do `RUN.bat` vai para o jogo sem menu; `aether_engine --play --menu` inicia no terminal CRT ("INICIALIZAR SISTEMA" retoma a simulação). Quando nenhuma seed é informada na linha de comando, o universo nasce com uma **seed aleatória** (exibida no console ao iniciar, ex: `UNIVERSE SEED: 1794002782695168632`); informe esse número novamente para recriar o mesmo universo.

O título da janela mostra o modo atual, a **fase de voo SSTO** (`Atmospheric`/`Vacuum`) e a altitude acima da superfície.

O astronauta caminha na superfície esférica usando amostras do campo procedural; a estamina cai ao correr/pular e o peso do inventário reduz a velocidade e aumenta o consumo. Os chunks voxel são gerados em background ao redor do herói e o relevo é classificado por um **catálogo de 104 biomas especulativos** em 10 classes estruturais (hidrocarbonetos, mundos metálicos, oceânicos/subglaciais, de lava, gelo criogênico, acoplamento de maré, hiper-áridos, atmosferas densas, radiação extrema e biosferas exóticas): temperatura/umidade resolvem o centro climático mais próximo do catálogo e cada bioma pinta a casca de 2 m de superfície com cor e propriedades próprias da sua classe (densidade, dureza Mohs, ponto de fusão, carga estrutural e resistência à corrosão em `Voxel::properties()`); o tempo de mineração por classe vem de `hardness_seconds`; o fundo é basalto e minério de ferro aparece em profundidade. Os quatro biomas originais (Tundra Congelada, Deserto Árido, Ermos Temperados, Pântano Tóxico) continuam nos ids 5/10/12/18, então saves antigos renderizam idênticos. A nave tem aceleração, gravidade radial e contato com o solo; acima de 3 km a malha orbital de baixa resolução é mostrada na escala orbital. O arquivo de deltas registra apenas edições de voxels; a posição do jogador/nave **não** é salva.

**Escala do avatar (traje pesado)** — `core::player`: 1,85 m em pé (squash vertical por `CROUCH_SQUASH` = 1,10/1,85 ≈ 0,595), olhos a 1,70 m (0,90 agachado), hitbox 0,6 m de largura (0,3 m de raio) e 1,10 m de altura agachado — igual ao padrão de um traje pesado de Hard Sci-Fi. O modelo 3D do astronauta é reescalado para esses tamanhos, e o encaixe de pés/corpo usa `PLAYER_TORSO_HEIGHT_M`/`PLAYER_CROUCH_TORSO_HEIGHT_M` (1,00/0,60 m). A tecla **V** alterna entre 3ª pessoa e **1ª pessoa** (câmera na altura dos olhos, mesma regra de agachar).

## Escalas (o problema do tamanho do voxel)

Um planeta de ~6.9×10⁶ m não caberia em voxels de 0,5 m (~10¹⁸ células). O motor usa uma **escada de escalas**, trocada por altitude de visão:

| Banda | Tamanho de célula | Representação |
| --- | --- | --- |
| Interação | 1,0 m (voxel 32³) | chunks streamados + greedy meshing: 3×3×3 ao redor do jogador + casca de ±60 m em torno da superfície, com alcance horizontal de 2× o raio do menu (padrão 320 m) |
| Colunas macro | 8 / 32 / 128 m | cobertura esférica nos quatro quadrantes, em bandas quadradas 0–128, 128–512 e 512–2 560 m; omitida onde os chunks carregados cobrem os cantos da célula. Emendas fechadas por saias de até 32 m, sem depressões artificiais de cavernas |
| Interação grossa | 2 m (stride 2) | chunks a >96 m da câmera usam `ChunkData::downsampled(2)`, com posição e normal transformadas para o mesmo referencial do terreno próximo |
| Analítica | — | globo orbital low-poly; a transição entre superfície e órbita ainda precisa de refinamento visual |

O anel macro é reconstruído ao mover a âncora ou mudar os chunks disponíveis. As malhas GPU são mantidas por chunk: apenas mudanças de voxel, vizinhos, LOD ou origem invalidam o cache. Os workers têm uma fila curta de 32 trabalhos e os resultados são incorporados em lotes de até oito. Isso não representa garantia de FPS: ainda é necessário medir em diferentes GPUs e biomas.

**Compatibilidade:** a correção do relevo altera a geometria procedural mesmo com seeds antigas. Os saves existentes não são apagados nem migrados; para comparar uma geração limpa, use outro `--save-dir`. Edições antigas podem ficar deslocadas em relação ao novo relevo.

Sem `--play`, o executável roda o diagnóstico headless (materiais do chunk de diagnóstico, bioma no spawn, etc.). `--obj .\chunk.obj` exporta a malha. No modo `--play`, um save não é criado: apenas carregar e minerar/colocar com `R`/`Q` gera deltas.

## Nave-mãe (grade voxel móvel) e SSTO

Um casco de titânio oco (~23,5×3,5×13,5 m em células de 0,5 m, gerado por `ShipGrid::docked_hull`) fica ancorado a ~13 m do spawn — todo o casco fora do ponto de nascimento, com embarque por **F** até 26 m do centro. Perto dele o astronauta é teleportado para o deck interno (a concha de fundo) e a física passa a rodar em **coordenadas locais do casco**: o frame rígido `(east, up, north)` define o referencial, e mover a grade (empuxo vertical de 24 m/s² com `Space`/`Shift`; `WASD` move a tripulação no deck, não o casco; atrito SSTO; travamento suave no terreno a +2,2 m) carrega o tripulante como passageiro — ninguém é arremessado para trás, porque o deslocamento rígido acontece via `advance` da âncora, não na posição do ator. Caminhar para dentro de uma célula de casco é revertido (`blocks_volume`); **R** minera e **Q** coloca blocos no casco localmente (raycast no frame da grade); perfurar o casco abre buracos que derrubam o tripulante em queda local.

O mesmo veículo pequeno é agora **SSTO**: abaixo do teto de serviço (200 km) o voo troca o damping fixo por arrasto aerodinâmico `exp(-AERO_DRAG·ρ(h)·|v|·dt)` com `ρ(h)` vindo da atmosfera determinística por planeta (`Planet::atmosphere`, ~6% de mundos quase isentos de ar); acima de 200 km a fase `Vacuum` é inercial — a velocidade orbital persiste sem propelente, completando a troca de referencial atmosfera↔vácuo. Quando a SSTO atinge órbita estável (fase `Vacuum`), aparece o botão HUD **"ACOPLAR À NAVE MÃE"** (CTR bottom-center): acionar translada a grade inteira do casco para a órbita da nave e coloca o tripulante no convés interno — o ponto de embarque orbital. A GUI exibe a fase no título.

**Navegação interestelar real:** dentro da Nave Mãe, **N** abre o painel NAV. Na aba **SISTEMA**, clicar em qualquer planeta do sistema atual coloca a Nave Mãe em órbita estável daquele planeta e **troca o mundo ativo** para ele (tripulação, inventário, HP/ST são preservados); clicar novamente sai da órbita. Na aba **GALÁXIA**, clicar em um sistema vizinho salta para aquele setor estelar (gerado sob demanda pela seed mestre) e coloca a Nave Mãe em órbita do planeta 0 do destino. Assim é possível viajar de planeta em planeta, cada qual com seu próprio relevo, biomas, atmosfera e vegetação procedural.

## Líquidos e partículas (estágio inicial)
Os líquidos já são **visíveis e persistentes**: um poço de salmoura mineral spawna perto do spawn; o **L** adiciona mais unidades, e o mundo é salvo em `<save-dir>/fluids-<planet-seed>.ron` (`ron` + `serde`), carregado e gravado automaticamente no boot/save. Partículas de "faísca de mineração" são emitidas hoje a partir de cada bloco quebrado: 12 sprites texturizados por remoção, atualizados por **compute shader** em `particles.wgsl` e desenhados como quads no mesmo passe 3D. Detalhes, limites e o que ainda falta estão em `docs/fluids-particles-status.md`.

## Geração de mundo, biomas e pipeline gráfico (multi-camada)

O relevo combina cumes, mesas, dunas, bacias e planícies por transições suaves. O seletor converte corretamente o ruído de [-1,1] para [0,1]; o campo externo é avaliado na esfera de referência para ter uma única interseção por direção radial. Chunks e terreno distante consultam esse mesmo campo. Abaixo da casca de bioma de 2 m há substrato por classe entre 2–7 m, depois minério/basalto.

A renderização do terreno usa uma **pipeline dupla**:

- `voxel_render.wgsl` (cor por vértice) — globo orbital, naves e atores;
- `voxel_textured.wgsl` (PBR industrial com `texture_2d_array`) — o terreno em si: `VoxelVertex` de 40 bytes (posição/normal/uv-m/`texture_index`/`ao_light`), AO por canto (3 células do plano da face: laterais + diagonal, com regra de saturação), difusa fria com sombra mínima 0.2 e amostragem discreta por camada (sem *texture bleeding* de atlas).

Texturas **camadas procedurais 64×64** por material (~118 camadas, ~1,8 MB): titânio riscado, aço oxidado, basalto, regolito, minério, gelo/silica, lodo, mais uma camada por id de catálogo (30..=129, seed `0x5150+id`, padrões por `TextureStyle` de classe). Um `DynamicBlockRegistry` lê `assets/blocks/biomes_blocks.ron` (serde+ron): ids com override usam o RON (Roughness/Metalness/Emissão/texture_index); ids fora do pack são **sintetizados da classe do bioma** — catálogo inteiro coberto sem editar código.

O terreno distante usa as mesmas texturas e iluminação do terreno próximo. Cada camada tem uma pirâmide completa de mipmaps com média em luz linear, filtragem trilinear e anisotropia 8× para reduzir cintilação em superfícies inclinadas.

Os chunks alterados são malhados em paralelo com **rayon**, com greedy meshing na resolução próxima, UVs por metro e AO por canto. Cada chunk mantém buffers próprios; vizinhos ausentes usam o campo procedural no mesher próximo para evitar faces de corte subterrâneas. A iluminação ainda é difusa com AO/sombras locais, não PBR completo nem sombras dinâmicas equivalentes às de um jogo finalizado.

**Modo Demiurgo (U):** viajar para qualquer estrela e criar planetas e espécies; ver [DEMIURGO.md](docs/DEMIURGO.md). **Com amigos:** por convite, rede local ou Radmin VPN; ver [MULTIPLAYER_RADMIN.md](docs/MULTIPLAYER_RADMIN.md).

**Nuvens e atmosfera:** o céu usa espalhamento único de Rayleigh/Mie em atmosfera esférica, com extinção Beer–Lambert e função de fase Henyey–Greenstein. As nuvens são uma camada volumétrica (700 m de base, 320 m de espessura) ray‑marchada com fBm, sombra em direção ao sol e vento; a cobertura depende do clima e da pressão, e a camada esmaece com a distância. Detalhes em `docs/graphics-streaming-status.md`.

**Vegetação:** biomas de biosfera exótica e atmosfera densa geram florestas de árvores voxel (tronco, copa escura e cipós) distribuídas por sites determinísticos no espaço mundial, com musgo criptobiótico rasteiro ao redor dos troncos. Cada classe estrutural determina o estilo da textura (fibra, veios, placas) e a paleta de cores.

## Navegação estelar (painel da Nave Mãe)

A Nave Mãe carrega um `MothershipNavigationController`: o setor estelar atual fica num grid de galáxia determinístico (`Galaxy`/`GalaxyCell`) e os sistemas **nunca são gerados proativamente** — a ocupação celular é 1 em 8 e cada `StarSystem` é materializado somente quando o jogador o escolhe no painel. Dentro do casco (`F` embarca), pressione **N** para abrir/fechar o painel — o painel é desenhado como **overlay egui** sobre o 3D (sistema e galáxia em abas): clique em um planeta para entrar/sair de órbita, clique num sistema vizinho para **saltar** (o destino é gerado sob demanda, o mundo é re-semeado no planeta 0 do destino com tripulação/inventário preservados), ou use **↑/↓** para navegar e o console dump permanece como log. O título da janela mostra `NAV` com a aba e seleção.

## Mineração e construção a bordo do casco + persistência da nave-mãe

Dentro da Nave Mãe (`F` embarca), **R** minera o casco por raycast local e **Q** coloca o bloco quente selecionado no casco — ambos em coordenadas da grade via `hull_raycast` (frame rígido do casco, células `[i64;3]`). Tijolos soltos do casco vão para a hotbar; furar o fundo derruba o tripulante em queda local (regra já existente) e agora R funciona também no interior. Toda edição do casco e todo salto de sistema é salvo em `<save-dir>/mothership.ron` (RON via serde): célula completa da grade (incluindo células AIR — remoções são rastreáveis), setor estelar do painel NAV e órbita. Ao iniciar com o mesmo `--save-dir`, o motor re-semeia o mundo no setor salvo, re-encaixa a nave-mãe no spawn daquele sistema, repinta o casco do RON e restaura a tripulação (HP/ST) e a hotbar (as 9 pilhas + slot selecionado). Arquivos salvos antes desta versão (sem os campos novos) retomam com o inventário de fábrica — carregamento retrocompatível via `#[serde(default)]`.

## Arquitetura e limites

- Sistema estelar e raio/gravidade derivados de seed `u64`; órbitas elípticas simplificadas. Posições globais `f64`, vértices `f32` na GPU.
- Voxels 32³ de 0,5 m; terreno esférico com ruído e cavernas; greedy meshing com consulta a vizinhos e streaming limitado de chunks ao redor do jogador. Deltas append-only com versão/checksum e recuperação de escrita parcial.
- Astronauta, nave e casco da nave-mãe são malhas procedurais simples (sem esqueleto/animação). Câmera em terceira pessoa. O casco ainda se move por translação pura (sem rotação de frame, sem piloto automático de altitude).
- A física do casco interno empurra de volta ao caminhar contra uma célula de casco (`blocks_volume`), mas não há colisão de teto, step-up suave nem túneis internos; o deck interno é sustentado pela concha de fundo e um buraco perfurado derruba o tripulante até o plano da quilha (fallback, não colisão real). Mineração dentro do casco está desativada (raycast planetário, não local); a persistência do casco/âncora e do tripulante não é salva pelo delta store.
- O arrasto SSTO é um modelo pontual (arrasto linear em velocidade escalado por densidade exponencial; terminal ~200 m/s a 1 g com `AERO_DRAG = 1.4e-4`). Não há empuxo de motor em estágio, aquecimento de reentrada, controle de atitude ou órbita gravitacional fechada.
- **Não é uma transição espacial contínua nem uma simulação hard sci-fi completa.** Orbitais e superfície são representações de escalas distintas; física da nave é cinemática aproximada, sem Rapier/colisões de casco. O highlight de mineração usa um raycast fixo de 6 m; minerar de fora de alcance não funciona. O contato radial dos pés considera voxels editados e permite cair em buracos, mas não há colisão de corpo com paredes ou tetos; o pouso da nave ainda usa o campo exterior. A busca do chão é limitada a 80 m. Falta persistir a posição, PBR, Rayleigh/Mie, atmosfera volumétrica, oxigênio/pressão por bloco, drop físico de itens. O inventário não aplica peso real de equipamentos ainda; a dureza por classe já modula o tempo de mineração, mas ferramentas e durabilidade ainda não existem.
- A geração inicial mostra poucos chunks enquanto o worker assíncrono preenche a vizinhança; o anel macro-voxel agora cobre 48 m a 2 560 m em três bandas com bocas de caverna, e chunks distantes dentro do stream são remeshados a stride 2 (LOD contínuo por distância). Ainda faltam: nível intermediário volumétrico com paredes de caverna 3D (o anel continua sendo apenas superfície deformada), blending geométrico real entre bandas (a costura é disfarçada por saias e paleta, não por morphing), streaming com prioridade/cancelamento e orçamento rígido de GPU.
- Quedas e quedas em buracos: o astronauta cai fisicamente até a superfície sólida. Quando os chunks abaixo não estão carregados, o motor recai para o SDF analítico do planeta — nunca teleporta de volta ao ponto de spawn ou aonde caiu. A última posição segura no chão é lembrada e usada como referência durante a queda, evitando reposicionamento involuntário.
- Horizonte infinito / "parede de neblina": o `z_far` da câmera era 400 m, cortando tudo além da vizinhança imediata em um planeta de raio ~2 000 000 m. Agora é 50 000 m na superfície e 50 000 m em órbita, cobrindo o anel macro-voxel (480 m) e o início do horizonte. Cada chunk produzido tem uma `debug_assert!` verificando que seu centro no mundo não é (0,0,0) a menos que ele realmente seja o chunk da origem, evitando que chunks se empilhem no mesmo ponto e pareçam uma parede infinita.

Verificação: `cargo test --release`, `cargo clippy --all-targets -- -D warnings` e `cargo build --release`. O formato de mundo precisa de migrações antes de alterar algoritmos ou estruturas persistidas.

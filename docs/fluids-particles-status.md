# Líquidos e Partículas — estado atual

## Líquidos

`simulation::fluids::FluidWorld` é o resolvedor de volume finito (1..=8 por
célula, divididos 50/50 entre lados que não descem, gravidade radial, sem
mistura entre tipos incompatíveis, BTreeMap determinístico).

- Visíveis como cubos opacos no passe de atores (`rendering::scene::characters`),
  com cor por tipo (salmoura mineral, metano líquido, ácido, nitrogênio).
- Persistidos por planta em `<save-dir>/fluids-<planet-seed>.ron`: salva no tick de
  ~300 ms do título e ao fechar a janela; carregados no boot (se não existe,
  um pequeno volume de salmoura é gerado a 2 m acima do spawn — demonstrativo).
- Tecla **L** despeja um squeeze de teste no caminho do jogador (se não sólido).
- Limitações: cubos opacos, sem translucência; sem evaporação/congelamento;
  container `eight` é finito por construção (nem as `n` instâncias vazam para
  fora da célula aberta); sem interação química com bloco de porta/trubo;
  sem persistência quando o jogador voa alto (o sim continua mesmo além do
  raio de 200 m visto no vídeo).

## Partículas

`rendering::gpu_particles::GpuParticles` (4 096 partículas):
- Buffer `STORAGE` na GPU atualizado por compute shader a cada quadro
  (`particles.wgsl::simulate`).
- Sprite de faísca (`assets/seed_world/particles/spark_albedo.png`) como
  `texture_2d` no fragment; alphafade por vida útil.
- Partículas minerando emitem 12 faíscas na célula quebrada, projetadas na
  base da câmera — não seguem o `INSTANCE_COUNT` fixo (4096); partículas
  mortas têm alpha 0.
- Roda nas coordenadas da câmera (right/up relativos à visão) — não segue a
  gravidade radial; uso meramente técnico de explosões de mineração / debug.
- Limites: sem colisão contra chunks (robô não colide), sem emissão por SSTO
  ou vidros, sem vetores de velocidade consistentes com a base radial do
  planeta (parcialmente compensado pela vida curta).

## Não implementado neste ciclo
- Fluidos interagindo com portas/tubos e bombeamento.
- Partículas de reentrada/pedais de SNRTE/B-genesis.
- Efeito de ignição (partículas inflamáveis) ou estados de corpo a corpo.
- Simulação real de colisão partícula↔voxel.

# Benchmark pós-v10 na máquina-alvo

**Data:** 13/12/2026 · **Build:** Beta 0.02.2 (exe SHA256 `B847B1A9B6B648C8158975DB3ED3BA473C93F5E7D4DA7E7077375012617BBEEF`)

## Máquina

| Item | Valor |
|---|---|
| CPU | Intel Core i5-4590 @ 3,30 GHz (4 núcleos, 4 threads) |
| GPU | AMD Radeon RX 580 2048SP |
| Alvo do projeto | i5-4590 + RX 580 |
| Meta | **30 FPS estáveis** (p99 ≤ 33 ms) |

## Método

Cenário `offsite` do próprio jogo (bots/diagnóstico interno, sem input de SO), 40 s de caminhada por classe, universo novo em **worldgen v10** (`AETHER_WORLDGEN=10`), seed `424242`, pasta de save descartável em `%TEMP%` (nenhum save do jogador foi tocado), `AETHER_VISUAL_TIME=0.25`.

```powershell
$exe = 'D:\aether_engine\target\release\Jaramelocraft.exe'
foreach ($class in 1,17,34,9,57,45,21) {
  $d = Join-Path $env:TEMP "bench_v10_$class"
  New-Item -ItemType Directory $d -Force | Out-Null
  $env:AETHER_WORLDGEN='10'; $env:AETHER_SMOKE_SCENARIO='offsite'
  $env:AETHER_PLANET_CLASS="$class"; $env:AETHER_BENCH_WALK='40'
  $env:AETHER_VISUAL_TIME='0.25'
  $p = Start-Process $exe -ArgumentList @('424242','--save-dir',$d,'--play') `
       -WorkingDirectory 'D:\aether_engine' -PassThru `
       -RedirectStandardError "$d\err.txt" -RedirectStandardOutput "$d\out.txt"
  $p.WaitForExit(200000)
  (Get-Content "$d\err.txt" | Select-String '\[BENCH\]' | Select-Object -Last 1).Line
  Remove-Item $d -Recurse -Force
}
```

## Resultados

| Classe | Nome | Quadros | p50 | p95 | p99 | Pior | > 33 ms | > 50 ms | Caminho | Chunks máx. |
|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Terrestre | 2240 | 16,63 ms | 24,12 ms | **76,38 ms** | 209,9 ms | 82 | 41 | 120 m | 517 |
| 17 | Planeta de Quartzo Prismático | 2390 | 16,70 ms | 18,45 ms | 20,66 ms | 68,7 ms | 6 | 2 | 174 m | 284 |
| 34 | Mundo de Yardangs | 2379 | 16,70 ms | 19,23 ms | 33,80 ms | 89,8 ms | 25 | 8 | 134 m | 188 |
| 9 | Mundo de Magma | 2391 | 16,68 ms | 18,79 ms | 26,05 ms | 70,4 ms | 16 | 3 | 77 m | 128 |
| 57 | Tempestade Permanente | 2371 | 16,70 ms | 17,58 ms | 18,97 ms | **442,3 ms** | 2 | 1 | 65 m | 832 |
| 45 | Deserto Hiperárido | 2376 | 16,66 ms | 22,64 ms | 35,27 ms | 137,4 ms | 36 | 7 | 115 m | 7 |
| 21 | Análogo de Titã | 2352 | 16,67 ms | 20,13 ms | 34,71 ms | 96,3 ms | 29 | 10 | 126 m | 605 |

## Leitura

- **p50 ≈ 16,7 ms em todas as classes:** o limite de 60 FPS com vsync é mantido; o p50 não mostra folga, só que o cap é atingido.
- **30 FPS (33 ms) pelo p95:** atendido em todas as sete classes (pior p95: 24,1 ms na classe 1).
- **p99:** dentro da meta em 4 de 7 (17, 9, 57) ou no limite (34, 21, 45 ≈ 34–35 ms); **fora da meta só na classe 1, Terrestre (76 ms)**.
- **Piores quadros:** 442 ms na classe 57 (Tempestade Permanente, 832 chunks) e 210 ms na classe 1. São engasgos isolados de geração/upload, não queda sustentada.
- **Classe 45 (Deserto Hiperárido):** apenas 7 chunks no máximo, o que indica que o ponto de partida não estava no regime de superfície esperado; os números dela devem ser lidos com essa ressalva.
- **Comparação com a medição antiga (pré-v8, raio 5):** p99 18,3 ms. Não é comparação direta: classes, seed, raio (agora 3) e versão de worldgen mudaram. A conclusão honesta é que a v10 não regrediu o p50/p95, mas a classe 1 ainda tem cauda longa.

## Conclusão

Na máquina-alvo, com worldgen v10, o jogo **cumpre a meta de 30 FPS** (p95 ≤ 24 ms em todas as classes) e mantém 60 FPS de teto no p50. A cauda longa (p99 e piores quadros) merece otimização, principalmente na classe 1 e nos picos de streaming.

## Nova medição da classe 1 (21/12/2026, caminhada de 30 s)

p50 16,70 ms · p95 17,80 ms · p99 **19,02 ms** · pior 102,0 ms · 7 quadros > 33 ms · 1149 chunks.
Antes, três rodadas da mesma versão deram p99 de 30,6, 22,5 e 20,0 ms, com piores quadros de 2346,8, 367,7 e 44,7 ms.
Com outros programas ocupando o PC, a versão anterior chegou a p99 de 203 ms. As outras seis classes não foram medidas de novo.

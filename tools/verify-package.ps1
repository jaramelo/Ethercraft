param([Parameter(Mandatory=$true)][string]$Zip)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$qa = Join-Path $root ('target\package-qa-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
Expand-Archive -Path $Zip -DestinationPath $qa
$game = Get-ChildItem $qa -Directory | Select-Object -First 1
foreach ($file in 'Jaramelocraft.exe','JOGAR.bat','LEIA-ME.txt','CREDITOS.txt','SHA256.txt','assets','licenses','saves') {
    if (!(Test-Path (Join-Path $game.FullName $file))) { throw "Pacote incompleto: $file" }
}
if ((Get-ChildItem "$($game.FullName)\saves" -File -Recurse).Count -ne 0) { throw 'O pacote contem saves preexistentes.' }
$hash = (Get-FileHash "$($game.FullName)\Jaramelocraft.exe" -Algorithm SHA256).Hash
if (!(Get-Content "$($game.FullName)\SHA256.txt").StartsWith($hash)) { throw 'Hash do executavel incorreto.' }
# Exercise the actual desktop entry point: no seed/CLI arguments and a working
# directory different from the source tree. The game's own rebase resolves it.
$env:AETHER_BENCHMARK_SECONDS = '10'
$env:AETHER_SMOKE_SCENARIO = 'package'
$env:AETHER_CAPTURE_AFTER = '0'
$env:AETHER_CAPTURE_PATH = Join-Path $qa 'desktop-menu.png'
$env:AETHER_FRAME_LOG = Join-Path $qa 'desktop-frames.csv'
$p = Start-Process "$($game.FullName)\Jaramelocraft.exe" -WorkingDirectory $qa -PassThru -Wait `
    -RedirectStandardOutput (Join-Path $qa 'stdout.log') -RedirectStandardError (Join-Path $qa 'stderr.log')
if ($p.ExitCode -ne 0) { throw "Jogo saiu com codigo $($p.ExitCode). Veja $qa\stderr.log" }
if (!(Test-Path "$qa\desktop-menu.png")) { throw 'O jogo nao produziu a captura do menu.' }
Write-Output "PACOTE VERIFICADO: $Zip"
Write-Output "QA: $qa"

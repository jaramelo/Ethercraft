# Worldgen v8 walk benchmark: lands on one world per class and runs forward,
# reporting frame-time percentiles, distance and resident chunks.
# Usage: powershell -ExecutionPolicy Bypass -File tools\bench-v8.ps1 [-Seconds 40] [-Classes 1,17,34]
param(
  [int]$Seconds = 40,
  [int[]]$Classes = @(1, 17, 34, 9, 57, 45, 21)
)
$exe = Join-Path $PSScriptRoot "..\target\release\Jaramelocraft.exe"
if (!(Test-Path $exe)) { throw "Compile a versao release antes (cargo build --release)." }
foreach ($class in $Classes) {
  # Throwaway save per run: never touches the player's saves.
  $d = Join-Path $env:TEMP "aether_bench_$(Get-Random)"
  New-Item -ItemType Directory $d | Out-Null
  Get-ChildItem Env: | Where-Object Name -like "AETHER_*" | ForEach-Object { Remove-Item "Env:$($_.Name)" }
  $env:AETHER_SMOKE_SCENARIO = "offsite"
  $env:AETHER_PLANET_CLASS = "$class"
  $env:AETHER_BENCH_WALK = "$Seconds"
  $env:AETHER_VISUAL_TIME = "0.25"
  $p = Start-Process -FilePath $exe -ArgumentList "424242", "--save-dir", $d, "--play" `
    -WorkingDirectory (Split-Path $exe -Parent | Split-Path -Parent | Split-Path -Parent) `
    -RedirectStandardError "$d\err.txt" -RedirectStandardOutput "$d\out.txt" -PassThru
  if (-not $p.WaitForExit(($Seconds + 150) * 1000)) { $p.Kill(); "class $class TIMEOUT" }
  $line = Get-Content "$d\err.txt" | Select-String "\[BENCH\]|panicked" | Select-Object -Last 1
  if ($line) { $line.Line } else { "class ${class}: no result (see $d\err.txt)" }
  Remove-Item $d -Recurse -Force -ErrorAction SilentlyContinue
}
Get-ChildItem Env: | Where-Object Name -like "AETHER_*" | ForEach-Object { Remove-Item "Env:$($_.Name)" }

@echo off
setlocal
cd /d "%~dp0"

REM ============================================
REM  Aether-Voxel :: one-click launcher
REM  Double-click to build (first run) and play.
REM ============================================

REM Optional first argument reproduces a seed. Without it, use a fresh seed.
set "SEED=%~1"

where cargo >nul 2>&1
if errorlevel 1 (
  echo [AETHER] Rust/cargo nao encontrado no PATH.
  echo          Instale com rustup ^(https://rustup.rs^) e tente de novo.
  pause
  exit /b 1
)

echo [AETHER] Compilando em modo release (garante que voce esta rodando o codigo mais recente)...
cargo build --release
if errorlevel 1 (
  echo.
  echo [AETHER] Falha na compilacao. Veja os erros acima.
  pause
  exit /b 1
)

echo [AETHER] Iniciando jogo. E inventario, F6 criativo, N viagens.
start "Jaramelocraft Beta 0.01" "target\release\Jaramelocraft.exe" %SEED% --play --menu --save-dir "%~dp0saves"
endlocal

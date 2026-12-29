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

REM Images and sounds live in Git LFS. Without them the game opens and closes.
findstr /m /c:"version https://git-lfs" "assets\jaramelocraft-icon.png" >nul 2>&1
if not errorlevel 1 (
  echo [AETHER] Faltam as imagens e os sons do jogo. Baixando com o Git LFS...
  git lfs install --local
  git lfs pull
)
findstr /m /c:"version https://git-lfs" "assets\jaramelocraft-icon.png" >nul 2>&1
if not errorlevel 1 (
  echo [AETHER] Nao consegui baixar as imagens e os sons.
  echo          O ZIP do GitHub nao traz esses arquivos. Instale o Git ^(https://git-scm.com^) e use:
  echo          git clone https://github.com/jaramelo/Ethercraft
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

echo [AETHER] Iniciando jogo. E inventario, T chat, N viagens.
start "Jaramelocraft Beta 0.02.3" "target\release\Jaramelocraft.exe" %SEED% --play --menu --save-dir "%~dp0saves"
endlocal

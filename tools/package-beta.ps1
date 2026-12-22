param([switch]$AllowMissingIcon, [string]$Version = '0.02.3', [string]$SignThumbprint)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root 'target\release\Jaramelocraft.exe'
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'A compilacao falhou; pacote nao gerado.' }
} finally { Pop-Location }
# Assinatura opcional: exige um certificado de assinatura de codigo instalado.
if ($SignThumbprint) {
    $signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' | Sort-Object FullName | Select-Object -Last 1
    if (!$signtool) { throw 'signtool.exe nao encontrado (Windows SDK).' }
    & $signtool.FullName sign /fd SHA256 /sha1 $SignThumbprint /tr http://timestamp.digicert.com /td SHA256 $exe
    if ($LASTEXITCODE -ne 0) { throw 'A assinatura falhou; pacote nao gerado.' }
    if ((Get-AuthenticodeSignature $exe).Status -ne 'Valid') { throw 'Assinatura invalida; pacote nao gerado.' }
}
if (!(Test-Path "$root\assets\jaramelocraft.ico") -and !$AllowMissingIcon) {
    throw 'Icone pendente. Execute prepare-icon.ps1 e recompile antes do ZIP final.'
}
# Each packaging run gets a new staging directory: never delete a prior build,
# a developer save or player data while creating a release.
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$stage = Join-Path $root "dist\staging-$stamp\Jaramelocraft-Beta-$Version"
New-Item -ItemType Directory -Path $stage -Force | Out-Null
Copy-Item $exe "$stage\Jaramelocraft.exe"
Copy-Item "$root\assets" "$stage\assets" -Recurse
New-Item -ItemType Directory -Path "$stage\licenses","$stage\saves" | Out-Null
Copy-Item "$root\docs\BETA-$Version.txt" "$stage\LEIA-ME.txt"
if (!(Test-Path "$root\assets\jaramelocraft.ico")) {
    'Esta previa ainda usa o icone padrao do Windows: a imagem enviada no chat nao estava disponivel como arquivo local. Nao representa o pacote final com o icone solicitado.' |
        Set-Content "$stage\PENDENCIA-ICONE.txt" -Encoding UTF8
}
@'
@echo off
cd /d "%~dp0"
start "Jaramelocraft" "Jaramelocraft.exe"
'@ | Set-Content "$stage\JOGAR.bat" -Encoding Ascii
Copy-Item "$root\docs\CREDITOS.txt" "$stage\CREDITOS.txt"
Push-Location $root
try {
    $metadata = cargo metadata --format-version 1 --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Nao foi possivel coletar licencas.' }
    $notice = @('Dependências de compilação e execução; algumas são exclusivas de outras plataformas.','')
    foreach ($pkg in $metadata.packages) {
        $notice += "$($pkg.name) $($pkg.version) | $($pkg.license) | $($pkg.repository)"
        if ($pkg.source) {
            $dir = Split-Path $pkg.manifest_path -Parent
            $licenses = Get-ChildItem $dir -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE)' }
            if ($licenses) {
                $dest = "$stage\licenses\$($pkg.name)-$($pkg.version)"
                New-Item -ItemType Directory -Path $dest -Force | Out-Null
                $licenses | Copy-Item -Destination $dest
            }
        }
    }
    $notice | Set-Content "$stage\licenses\DEPENDENCIAS.txt" -Encoding UTF8
} finally { Pop-Location }
$hash = (Get-FileHash "$stage\Jaramelocraft.exe" -Algorithm SHA256).Hash
"$hash  Jaramelocraft.exe" | Set-Content "$stage\SHA256.txt" -Encoding Ascii
$suffix = if (Test-Path "$root\assets\jaramelocraft.ico") { '' } else { '-previa-sem-icone' }
$zip = Join-Path $root "dist\Jaramelocraft-Beta-$Version$suffix-$stamp.zip"
# Registry license files can carry Unix-epoch timestamps. ZIP only supports
# years 1980..2107; normalise copies in staging, never the source files.
Get-ChildItem $stage -Recurse -Force | ForEach-Object {
    if ($_.LastWriteTime.Year -lt 1980 -or $_.LastWriteTime.Year -gt 2107) {
        $_.LastWriteTime = Get-Date
    }
}
Compress-Archive -Path $stage -DestinationPath $zip -CompressionLevel Optimal
Write-Output "ZIP: $zip"
Write-Output "PASTA: $stage"

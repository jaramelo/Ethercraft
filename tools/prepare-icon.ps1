param([string]$Source = "$PSScriptRoot\..\assets\jaramelocraft-icon.png")
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (!(Test-Path $Source)) { throw "Salve a imagem fornecida em $Source antes de gerar o icone." }
$image = [System.Drawing.Image]::FromFile((Resolve-Path $Source))
try {
    $canvas = New-Object System.Drawing.Bitmap(256,256)
    $g = [System.Drawing.Graphics]::FromImage($canvas)
    try {
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $factor = [Math]::Min(248.0/$image.Width,248.0/$image.Height)
        $w = [int]($image.Width*$factor); $h = [int]($image.Height*$factor)
        $g.DrawImage($image, [int]((256-$w)/2), [int]((256-$h)/2), $w, $h)
    } finally { $g.Dispose() }
    $png = New-Object System.IO.MemoryStream
    $canvas.Save($png,[System.Drawing.Imaging.ImageFormat]::Png)
    $bytes = $png.ToArray()
    $out = Join-Path $PSScriptRoot '..\assets\jaramelocraft.ico'
    $stream = [IO.File]::Create($out)
    $writer = New-Object IO.BinaryWriter($stream)
    try {
        $writer.Write([uint16]0); $writer.Write([uint16]1); $writer.Write([uint16]1)
        $writer.Write([byte]0); $writer.Write([byte]0); $writer.Write([byte]0); $writer.Write([byte]0)
        $writer.Write([uint16]1); $writer.Write([uint16]32)
        $writer.Write([uint32]$bytes.Length); $writer.Write([uint32]22); $writer.Write($bytes)
    } finally { $writer.Dispose(); $canvas.Dispose(); $png.Dispose() }
    Write-Output "Icone gerado: $out"
} finally { $image.Dispose() }

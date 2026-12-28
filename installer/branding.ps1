# WiX sizes for a 370 x 270 dialog. Use the same multi-size icon as the executable.
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$icon = [Drawing.Icon]::new((Join-Path $PSScriptRoot 'garage.ico'), 128, 128)
$logo = $icon.ToBitmap()
$ink = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#141518'))
$accent = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#FF6F00'))
$violet = [Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml('#9C27B0'))
try {
    foreach ($height in 312,58) {
        $width = if ($height -eq 312) { 157 } else { 58 }
        $bitmap = [Drawing.Bitmap]::new($width, $height, [Drawing.Imaging.PixelFormat]::Format24bppRgb)
        $canvas = [Drawing.Graphics]::FromImage($bitmap)
        try {
            $canvas.Clear($ink.Color)
            $canvas.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            if ($height -eq 312) {
                $name = 'dialog.bmp'
                $canvas.FillRectangle($violet, 0, 307, 157, 5)
                $canvas.FillRectangle($accent, 0, 307, 102, 5)
                $canvas.DrawImage($logo, 39, 114, 80, 80)
            } else {
                $name = 'banner.bmp'
                $canvas.DrawImage($logo, 10, 10, 38, 38)
            }
            $bitmap.Save((Join-Path $Destination $name), [Drawing.Imaging.ImageFormat]::Bmp)
        } finally {
            $canvas.Dispose()
            $bitmap.Dispose()
        }
    }
} finally {
    $logo.Dispose()
    $icon.Dispose()
    $ink.Dispose()
    $accent.Dispose()
    $violet.Dispose()
}

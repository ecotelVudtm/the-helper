$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.Drawing

$outDir = Join-Path $PSScriptRoot "..\..\assets\icons"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

function New-DropletPng {
    param(
        [string]$Path,
        [int]$Width,
        [int]$Height
    )

    $bmp = New-Object System.Drawing.Bitmap($Width, $Height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.Clear([System.Drawing.Color]::Transparent)

    $d = [Math]::Min($Width, $Height) * 0.78
    $cx = $Width / 2.0
    $cy = $Height / 2.0
    $x0 = [float]($cx - $d / 2.0)
    $y0 = [float]($cy - $d / 2.0)

    $rect = New-Object System.Drawing.RectangleF($x0, $y0, [float]$d, [float]$d)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush(
        $rect,
        [System.Drawing.Color]::FromArgb(245, 135, 232, 255),
        [System.Drawing.Color]::FromArgb(255, 18, 128, 224),
        125.0
    )
    $g.FillEllipse($brush, $rect)

    # Specular glossy water highlight
    $specBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(145, 255, 255, 255))
    $g.FillEllipse($specBrush, [float]($cx - $d * 0.28), [float]($cy - $d * 0.30), [float]($d * 0.24), [float]($d * 0.13))

    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(225, 240, 252, 255), [float]([Math]::Max(1.4, $d * 0.03)))
    $g.DrawEllipse($pen, $rect)

    # ONLY 2 BIG cute oval eyes
    $eyeRx = [float]($d * 0.098)
    $eyeRy = [float]($d * 0.128)
    $eyeY = [float]$cy
    $eyeDx = [float]($d * 0.185)
    $eyeBrush = [System.Drawing.Brushes]::White
    $g.FillEllipse($eyeBrush, [float]($cx - $eyeDx - $eyeRx), [float]($eyeY - $eyeRy), [float]($eyeRx * 2), [float]($eyeRy * 2))
    $g.FillEllipse($eyeBrush, [float]($cx + $eyeDx - $eyeRx), [float]($eyeY - $eyeRy), [float]($eyeRx * 2), [float]($eyeRy * 2))

    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $pen.Dispose()
    $specBrush.Dispose()
    $brush.Dispose()
    $g.Dispose()
    $bmp.Dispose()
}

New-DropletPng -Path (Join-Path $outDir "Square44x44Logo.png") -Width 44 -Height 44
New-DropletPng -Path (Join-Path $outDir "Square150x150Logo.png") -Width 150 -Height 150
New-DropletPng -Path (Join-Path $outDir "StoreLogo.png") -Width 50 -Height 50
New-DropletPng -Path (Join-Path $outDir "Wide310x150Logo.png") -Width 310 -Height 150

Write-Output "Generated round water-orb MSIX PNG assets in $outDir"

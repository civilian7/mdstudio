# MDStudio MSIX 패키지의 스토어 그림(`apps/md-studio/packaging/Assets/*.png`)을 앱 아이콘에서 만든다.
#
# 원본: `apps/md-studio/assets/icon/mdstudio.ico` — PNG 항목 16·20·24·32·48·64·128·256 (가장 큰 것이 256px, 벡터 원본은 저장소에 없다).
#   크기마다 「그 크기 이상인 가장 작은 항목」을 골라 줄인다(작은 크기는 ICO 에 손으로 맞춘 항목이 있으면 그것을 그대로 쓴다).
#   256px 보다 큰 그림이 필요한 것은 늘려 그린다 — 지금은 `Square310x310Logo.scale-200`(아이콘 310px) 하나. 디자이너 원본(SVG·1024px)이
#   생기면 `-Source <png>` 로 주면 그 그림 하나에서 모두 줄여 만든다.
#
# 만드는 것(투명 바탕, 아이콘은 가운데):
#   Square44x44Logo   .scale-100(44)·.scale-200(88)                    아이콘 = 변의 75%
#   Square44x44Logo   .targetsize-16·24·32·48·256 + _altform-unplated   아이콘 = 가득(작업 표시줄·시작 목록·Alt+Tab)
#   Square71x71Logo   .scale-100(71)·.scale-200(142)                   아이콘 = 변의 60%
#   Square150x150Logo .scale-100(150)·.scale-200(300)                  아이콘 = 변의 50%
#   Wide310x150Logo   .scale-100(310x150)·.scale-200(620x300)          아이콘 = 높이의 50%
#   Square310x310Logo .scale-100(310)·.scale-200(620)                  아이콘 = 변의 50%
#   StoreLogo         .scale-100(50)·.scale-200(100)                   아이콘 = 변의 75%
#   이름의 `.scale-N`·`.targetsize-N` 한정자는 `mdstudio-msix.ps1` 이 makepri 로 resources.pri 를 만들어 풀린다.
#
# 쓰기(저장소 뿌리에서):
#   powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-store-assets.ps1
#   powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-store-assets.ps1 -Source D:\art\mdstudio-1024.png
#
# 이 파일은 UTF-8 BOM·CRLF 로 저장한다(Windows PowerShell 5.1 은 BOM 없는 UTF-8 한글을 잘못 읽는다).

param(
    # 큰 원본 PNG(정사각형, 투명 바탕). 없으면 앱 아이콘(.ico)의 항목들을 쓴다.
    [string]$Source = "",
    # 결과 폴더. 기본: apps\md-studio\packaging\Assets
    [string]$Out = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if (-not $Out) { $Out = Join-Path $root "apps\md-studio\packaging\Assets" }
$ico = Join-Path $root "apps\md-studio\assets\icon\mdstudio.ico"

Add-Type -AssemblyName System.Drawing

# --- 원본 읽기: (크기 → Bitmap) -------------------------------------------------------------
$sources = @{}
if ($Source) {
    $bmp = New-Object System.Drawing.Bitmap($Source)
    if ($bmp.Width -ne $bmp.Height) { throw "원본이 정사각형이 아니다: $Source ($($bmp.Width)x$($bmp.Height))" }
    $sources[$bmp.Width] = $bmp
} else {
    # ICO: 머리 6바이트(예약·종류·개수) + 항목 16바이트씩(너비·높이·…·크기 4·자리 4). 항목이 PNG 인 것만 쓴다.
    $bytes = [System.IO.File]::ReadAllBytes($ico)
    $count = [System.BitConverter]::ToUInt16($bytes, 4)
    for ($i = 0; $i -lt $count; $i++) {
        $at = 6 + $i * 16
        $size = [System.BitConverter]::ToInt32($bytes, $at + 8)
        $off = [System.BitConverter]::ToInt32($bytes, $at + 12)
        if ($bytes[$off] -ne 0x89 -or $bytes[$off + 1] -ne 0x50) { continue }
        $ms = New-Object System.IO.MemoryStream(, [byte[]]$bytes[$off..($off + $size - 1)])
        $bmp = New-Object System.Drawing.Bitmap($ms)
        $sources[$bmp.Width] = $bmp
    }
    if ($sources.Count -eq 0) { throw "아이콘에 PNG 항목이 없다: $ico" }
}
$sizes = @($sources.Keys | Sort-Object)
$largest = $sizes[-1]
Write-Host ("원본 크기: {0} (가장 큰 것 {1}px)" -f ($sizes -join ", "), $largest)

$upscaled = New-Object System.Collections.Generic.List[string]

# 너비 w·높이 h 의 투명 그림 가운데에 한 변 icon px 의 아이콘을 그려 저장한다.
function Save-Asset([string]$name, [int]$w, [int]$h, [int]$icon) {
    $pick = $null
    foreach ($s in $sizes) { if ($s -ge $icon) { $pick = $s; break } }
    if ($null -eq $pick) {
        $pick = $largest
        $upscaled.Add(("{0} (아이콘 {1}px <- 원본 {2}px)" -f $name, $icon, $largest))
    }
    $src = $sources[$pick]
    $bmp = New-Object System.Drawing.Bitmap($w, $h, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
        $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $x = [int][Math]::Floor(($w - $icon) / 2)
        $y = [int][Math]::Floor(($h - $icon) / 2)
        if ($pick -eq $icon) {
            $g.DrawImageUnscaled($src, $x, $y)
        } else {
            # 가장자리 번짐을 막는다(바깥 픽셀을 거울로 채워 보간)
            $attr = New-Object System.Drawing.Imaging.ImageAttributes
            $attr.SetWrapMode([System.Drawing.Drawing2D.WrapMode]::TileFlipXY)
            $dest = New-Object System.Drawing.Rectangle($x, $y, $icon, $icon)
            $g.DrawImage($src, $dest, 0, 0, $src.Width, $src.Height, [System.Drawing.GraphicsUnit]::Pixel, $attr)
            $attr.Dispose()
        }
    } finally { $g.Dispose() }
    $path = Join-Path $Out $name
    $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
# 전에 만든 것을 지운다(목록이 바뀌어도 낡은 그림이 남지 않게). 이 폴더에는 이 스크립트가 만든 PNG 만 둔다.
Get-ChildItem -LiteralPath $Out -Filter *.png | Remove-Item -Force

foreach ($scale in 100, 200) {
    $k = $scale / 100
    Save-Asset "Square44x44Logo.scale-$scale.png" (44 * $k) (44 * $k) ([int][Math]::Round(44 * $k * 0.75))
    Save-Asset "Square71x71Logo.scale-$scale.png" (71 * $k) (71 * $k) ([int][Math]::Round(71 * $k * 0.6))
    Save-Asset "Square150x150Logo.scale-$scale.png" (150 * $k) (150 * $k) (75 * $k)
    Save-Asset "Wide310x150Logo.scale-$scale.png" (310 * $k) (150 * $k) (75 * $k)
    Save-Asset "Square310x310Logo.scale-$scale.png" (310 * $k) (310 * $k) (155 * $k)
    Save-Asset "StoreLogo.scale-$scale.png" (50 * $k) (50 * $k) ([int][Math]::Round(50 * $k * 0.75))
}
foreach ($t in 16, 24, 32, 48, 256) {
    Save-Asset "Square44x44Logo.targetsize-$t.png" $t $t $t
    Save-Asset "Square44x44Logo.targetsize-${t}_altform-unplated.png" $t $t $t
}

foreach ($b in $sources.Values) { $b.Dispose() }

$made = @(Get-ChildItem -LiteralPath $Out -Filter *.png)
Write-Host ("만든 그림 {0}개 -> {1}" -f $made.Count, $Out)
if ($upscaled.Count -gt 0) {
    Write-Warning "원본보다 크게 늘려 그린 그림(흐릴 수 있다 - 큰 원본이 필요하다):"
    foreach ($u in $upscaled) { Write-Warning "  $u" }
}

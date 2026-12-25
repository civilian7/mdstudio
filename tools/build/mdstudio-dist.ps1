# MDStudio 릴리스를 빌드하고, 실행에 필요한 것을 한 폴더 `<target-dir>\dist\MDStudio\` 에 모은다(2026-11-20).
#
# 왜: 자료(resources)는 저장소에 있고 MCP 다리는 cargo 이름이라, `release\MDStudio.exe` 를 그대로 띄우면 글꼴·문구·설명서·강조 정의와
#     다리가 빠진다(릴리스는 exe 옆 한 곳만 본다, docs/94 12.7).
#     이 폴더가 그대로 실행되는 배포 모양이다. MSIX 스크립트(tools\package\mdstudio-msix.ps1)도 이 폴더를 가져다 쓴다.
#     zip 판과 MSIX 판이 이 폴더 하나(exe 하나)를 같이 쓴다(2026-11-22): 앱 안 업데이트·데스크톱 통합은 실행 때 패키지 신원이 있으면
#     꺼지고 없으면 켜진다(apps\md-studio\src\package.rs, docs/94 4.1절).
#
# 모으는 것(exe 기준):
#   MDStudio.exe, MDStudio.MCP.exe                                    ← MCP 다리 mdstudio-mcp.exe 이름 바꿈
#   (DLL 없음 — 문법·그림·내보내기 엔진은 exe 에 정적 링크, docs/94 12.13)
#   resources\{legal,packs,plugins,plugin-samples,tutorials,history,licenses,help,i18n,fonts,highlight}
#   data\{templates,snippets}
#   LICENSES\   고지·라이선스 전문·MPL-2.0 파생 파일의 소스(zip 판과 MSIX 가 이 목록 하나를 쓴다)
#
# 쓰기(저장소 뿌리에서):
#   powershell -ExecutionPolicy Bypass -File tools\build\mdstudio-dist.ps1               # 빌드 + 모으기
#   powershell -ExecutionPolicy Bypass -File tools\build\mdstudio-dist.ps1 -SkipBuild    # 이미 빌드된 release 산출물로 모으기만
#   powershell -ExecutionPolicy Bypass -File tools\build\mdstudio-dist.ps1 -Thin         # 빠른 빌드(thin LTO, 측정·확인용)
#   powershell -ExecutionPolicy Bypass -File tools\build\mdstudio-dist.ps1 -SkipBuild -Zip   # + package\MDStudio-<판>-win-x64.zip
#       (zip 이름은 업데이트가 찾는 이름이다 — crates\net\update current_platform. 확인: MDSTUDIO_RELEASE_ZIP=<zip> cargo test -p md-studio release_zip -- --ignored)
#
# 이 파일은 UTF-8 BOM·CRLF 로 저장한다(Windows PowerShell 5.1 은 BOM 없는 UTF-8 한글을 잘못 읽는다).

param(
    # 빌드를 건너뛰고 <target-dir>\release 의 산출물을 쓴다.
    [switch]$SkipBuild,
    # thin LTO 로 빌드한다(앱만 고친 뒤 다시 링크 약 7분 — fat 은 약 16분). 배포·크기 측정에는 쓰지 않는다.
    [switch]$Thin,
    # 모을 폴더. 기본: <target-dir>\dist\MDStudio
    [string]$Dist = "",
    # 모은 폴더로 배포 zip 을 만든다(<target-dir>\package\MDStudio-<판>-win-x64.zip).
    [switch]$Zip,
    # cargo target 폴더. 기본: .cargo\config.toml 의 target-dir, 없으면 저장소의 target
    [string]$Target = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
Set-Location $root

if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $env:PATH = "$env:PATH;$env:USERPROFILE\.cargo\bin"
}

if (-not $Target) {
    $Target = Join-Path $root "target"
    # 이 PC 전용 설정(.cargo\config.local.toml)이 있으면 그 값이 먼저다
    $config = @(".cargo\config.local.toml", ".cargo\config.toml") | ForEach-Object { Join-Path $root $_ } | Where-Object { (Test-Path $_) -and (Select-String -Path $_ -Pattern '^\s*target-dir\s*=' -Quiet) } | Select-Object -First 1
    if ($config) {
        $m = Select-String -Path $config -Pattern '^\s*target-dir\s*=\s*"([^"]+)"' | Select-Object -First 1
        if ($m) { $Target = $m.Matches[0].Groups[1].Value -replace '/', '\' }
    }
}
$release = Join-Path $Target "release"
if (-not $Dist) { $Dist = Join-Path $Target "dist\MDStudio" }
$app = Join-Path $root "apps\md-studio"
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$utf8Bom = New-Object System.Text.UTF8Encoding($true)
$version = $null
$inPackage = $false
foreach ($line in Get-Content -Encoding UTF8 (Join-Path $app "Cargo.toml")) {
    if ($line -match '^\s*\[(.+)\]\s*$') { $inPackage = ($Matches[1] -eq 'package') }
    elseif ($inPackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $version = $Matches[1]; break }
}
if (-not $version) { throw "apps/md-studio/Cargo.toml 에서 [package] version 을 찾지 못했다" }

# 앱을 끄지 않는다(2026-11-22: 다른 자리에서 쓰는 MDStudio 까지 꺼져 저장 안 한 글을 잃을 수 있었다).
# 이 스크립트가 덮어쓸 실행 파일·DLL 을 누가 쓰고 있을 때만 멈춘다. 실행 중인 것은 쓰기로 열리지 않는다.
function Assert-NotInUse([string[]]$Paths) {
    $busy = @(foreach ($path in $Paths) {
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { continue }
        try { [IO.File]::Open($path, 'Open', 'ReadWrite', [IO.FileShare]'ReadWrite, Delete').Dispose() }
        catch { $path }
    })
    if ($busy.Count -gt 0) {
        throw ("쓰는 중이라 멈춘다(프로세스는 끄지 않았다). 그 프로그램을 닫고 다시:`n  " + ($busy -join "`n  "))
    }
}
function Get-DistBinaries {
    if (Test-Path -LiteralPath $Dist) {
        Get-ChildItem -LiteralPath $Dist -File | Where-Object { $_.Extension -in '.exe', '.dll' } | ForEach-Object { $_.FullName }
    }
}
Assert-NotInUse @(Get-DistBinaries)

# --- 빌드 -------------------------------------------------------------------------------------
if (-not $SkipBuild) {
    Assert-NotInUse @('MDStudio.exe', 'mdstudio-mcp.exe' |
        ForEach-Object { Join-Path $release $_ })
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $cargoArgs = @('build', '--release', '-p', 'md-studio', '-p', 'lumi-mcp-bridge')
    if ($Thin) { $cargoArgs += @('--config', 'profile.release.lto="thin"') }
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build 실패 ($LASTEXITCODE)" }
    Write-Host ("빌드 {0:n0}초" -f $sw.Elapsed.TotalSeconds)
}

# --- 복사 계획: (원본, 모을 폴더 기준 상대 경로) ---------------------------------------------------
$plan = New-Object System.Collections.Generic.List[object]
function Add-Plan([string]$src, [string]$dest) {
    $plan.Add([pscustomobject]@{ Src = $src; Dest = $dest })
}
Add-Plan (Join-Path $release "MDStudio.exe") "MDStudio.exe"
# MCP 다리: 공용 크레이트 `crates/net/mcp-bridge` 의 MDStudio 판 바이너리 mdstudio-mcp(아이콘·파일 설명만 MDStudio). 이름은
# `<앱>.<모듈>` 규칙. 앱은 exe 옆 `MDStudio.MCP.exe` 한 이름만 찾는다(src/package.rs bridge_path, 디버그 빌드만 cargo 이름도)
Add-Plan (Join-Path $release "mdstudio-mcp.exe") "MDStudio.MCP.exe"
# 자료: 릴리스 빌드는 exe 옆 `resources\<이름>` 만 본다(경로 규칙 한 곳: src/resources.rs, 내장 대체본 없음)
foreach ($name in 'legal', 'packs', 'plugins', 'plugin-samples', 'tutorials', 'history', 'licenses', 'help', 'i18n') {
    Add-Plan (Join-Path $app "resources\$name") "resources\$name"
}
# 원본이 앱 resources 밖에 있는 자료(src/resources.rs Kind::source 와 같은 곳)
foreach ($font in 'D2Coding-Regular.ttf', 'D2Coding-Bold.ttf') {
    Add-Plan (Join-Path $root "apps\md-studio\assets\fonts\$font") "resources\fonts\$font"
}
Add-Plan (Join-Path $root "crates\core\highlight\defs") "resources\highlight"
# 새 문서 템플릿·조각은 `resources` 가 아니라 `data` 아래에서 찾는다(src/templates_ui.rs·src/manage/template_manager.rs shipped_dir)
foreach ($name in 'templates', 'snippets') {
    Add-Plan (Join-Path $app "resources\$name") "data\$name"
}

# 고지·라이선스. MPL-2.0 파생 파일 둘(lumi-everything)은 실행 파일을 받는 사람이 소스를 얻을 수 있게 소스 그대로 넣는다
# (MPL 3.2(a), docs/44 — SQLStudio package.ps1 과 같은 방식).
$licenseFiles = [ordered]@{
    'apps\md-studio\resources\licenses\content-notices.txt'           = 'content-notices.txt'
    'apps\md-studio\resources\licenses\crates.tsv'                    = 'third-party-crates.tsv'
    'crates\ui\theme\NOTICE'                                          = 'NOTICE-jetbrains-islands-theme.txt'
    'crates\core\everything\NOTICE'                                   = 'NOTICE-lumi-everything.txt'
    'crates\core\everything\src\ipc.rs'                               = 'MPL-2.0-source\lumi-everything\ipc.rs'
    'crates\core\everything\src\win.rs'                               = 'MPL-2.0-source\lumi-everything\win.rs'
    'apps\md-studio\assets\fonts\D2Coding-OFL.txt'                   = 'D2Coding-OFL.txt'
    'forks\gpui\gpui-pre\LICENSE-APACHE'                              = 'LICENSE-APACHE-2.0.txt'
    'forks\gpui-component\crates\assets\LICENSE-LUCIDE'               = 'LICENSE-LUCIDE.txt'
    'apps\md-studio\modules\preview\data\LICENSE-markdown-it-emoji'   = 'LICENSE-markdown-it-emoji.txt'
}
foreach ($k in $licenseFiles.Keys) { Add-Plan (Join-Path $root $k) ("LICENSES\" + $licenseFiles[$k]) }


$missing = @($plan | Where-Object { -not (Test-Path -LiteralPath $_.Src) })
if ($missing.Count -gt 0) {
    $list = ($missing | ForEach-Object { $_.Src }) -join "`n  "
    throw "원본이 없다(실행 파일이면 -SkipBuild 없이 다시):`n  $list"
}
# C 런타임 DLL 을 가져오면 안 된다: 앱은 DLL 검색을 System32 로 좁히는데(docs/93) VC++ 재배포 패키지가 없는 PC 에는 그 DLL 이
# System32 에 없어 시작하지 못한다. `.cargo\config.toml` 의 `+crt-static` 이 빠졌거나 덮였는지(RUSTFLAGS 환경 변수) 여기서 막는다.
# 가져오기 표의 DLL 이름은 파일에 ASCII 로 들어 있어 글자 찾기로 본다. 검사는 release 의 cargo 이름(원본)으로 한다.
$binaries = @('MDStudio.exe', 'mdstudio-mcp.exe')
foreach ($bin in $binaries) {
    $text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes((Join-Path $release $bin)))
    foreach ($dll in 'vcruntime140', 'msvcp140', 'api-ms-win-crt-') {
        if ($text.IndexOf($dll, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
            throw "$bin 가 C 런타임 DLL($dll…)을 가져온다 - +crt-static 으로 다시 빌드한다(.cargo\config.toml, RUSTFLAGS 환경 변수 확인)"
        }
    }
}

# --- 모으기 -------------------------------------------------------------------------------------
# 떠 있는 MDStudio 가 이 폴더의 exe·DLL 을 잡고 있으면 지우기가 실패한다 — 그 경우 안내하고 멈춘다
# 빌드하는 동안 띄웠을 수 있어 지우기 전에 다시 본다(지우다 멈추면 반쪽 폴더가 남는다)
Assert-NotInUse @(Get-DistBinaries)
if (Test-Path -LiteralPath $Dist) {
    try { Remove-Item -LiteralPath $Dist -Recurse -Force }
    catch { throw "$Dist 를 지우지 못했다(이 폴더의 MDStudio 가 떠 있으면 닫고 다시): $_" }
}
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
foreach ($p in $plan) {
    $dest = Join-Path $Dist $p.Dest
    New-Item -ItemType Directory -Force -Path (Split-Path $dest -Parent) | Out-Null
    if (Test-Path -LiteralPath $p.Src -PathType Container) {
        Copy-Item -LiteralPath $p.Src -Destination $dest -Recurse -Force
    } else {
        Copy-Item -LiteralPath $p.Src -Destination $dest -Force
    }
}

# 텍스트 파일은 UTF-8(BOM) + CRLF: 메모장에서 한글이 바로 보이게.
function Write-TextFile([string]$path, [string]$text) {
    $crlf = ($text -replace "`r`n", "`n") -replace "`n", "`r`n"
    [System.IO.File]::WriteAllText($path, $crlf, $utf8Bom)
}

# LICENSES\THIRD-PARTY-LICENSES.txt: 크레이트별 오픈소스 라이선스 전문(앱 「오픈소스 라이선스」 문서와 같은 자료).
# crates.tsv(이름·판·SPDX·저장소), crate-texts.tsv(크레이트 → 파일=글 번호), license-texts.txt(글 번호마다 한 번만 담은 전문, 0x1e 로 나눔).
# ★ 이 자료가 낡았으면(docs/94 B3) 여기도 낡는다 — 배포 전 `python tools/licenses/crate-list.py --app md-studio` 로 다시 만든다.
$licDir = Join-Path $app "resources\licenses"
$texts = @{}
foreach ($rec in [System.IO.File]::ReadAllText((Join-Path $licDir "license-texts.txt"), $utf8NoBom).Split([char]0x1e)) {
    $nl = $rec.IndexOf("`n")
    if ($nl -lt 1) { continue }
    $texts[[int]$rec.Substring(0, $nl).Trim()] = $rec.Substring($nl + 1).TrimEnd("`n").TrimEnd("`r")
}
$files = @{}
foreach ($line in [System.IO.File]::ReadAllLines((Join-Path $licDir "crate-texts.tsv"), $utf8NoBom)) {
    $f = $line -split "`t"
    if ($f.Count -lt 4 -or -not $f[3]) { continue }
    $files["$($f[0]) $($f[1])"] = @($f[3] -split ';' | Where-Object { $_ } | ForEach-Object { $q = $_ -split '='; [pscustomobject]@{ File = $q[0]; Id = [int]$q[1] } })
}
$byText = New-Object 'System.Collections.Generic.SortedDictionary[int,object]'
$noText = New-Object System.Collections.Generic.List[string]
$tl = New-Object System.Text.StringBuilder
[void]$tl.AppendLine("MDStudio $version - third-party licenses (full texts)")
[void]$tl.AppendLine('==================================================')
[void]$tl.AppendLine('Part 1 lists every Rust crate linked into the executables with its SPDX license expression.')
[void]$tl.AppendLine('Part 2 holds the license texts shipped inside those crates; identical texts appear once, followed by the crates that use them.')
[void]$tl.AppendLine('앞부분은 실행 파일에 링크된 Rust 크레이트와 SPDX 라이선스 식, 뒷부분은 크레이트에 든 라이선스 전문(같은 글은 한 번만, 쓰는 크레이트 나열)이다.')
[void]$tl.AppendLine('Other components (fonts, theme, icons, bundled content, MPL-2.0 source files): the other files in this folder.')
[void]$tl.AppendLine('')
[void]$tl.AppendLine('Part 1. Crates')
[void]$tl.AppendLine('--------------')
$crateRows = @([System.IO.File]::ReadAllLines((Join-Path $licDir "crates.tsv"), $utf8NoBom) | Where-Object { $_ })
foreach ($row in $crateRows) {
    $f = $row -split "`t"
    $key = "$($f[0]) $($f[1])"
    [void]$tl.AppendLine("$key  [$($f[2])]  $($f[3])")
    if ($files.ContainsKey($key)) {
        foreach ($t in $files[$key]) {
            if (-not $byText.ContainsKey($t.Id)) { $byText[$t.Id] = New-Object System.Collections.Generic.List[string] }
            # standard:<SPDX> = 패키지에 라이선스 파일이 없어 표준 문구로 채운 글(tools/licenses/crate-list.py, docs/48)
            $label = $t.File
            if ($t.File -like 'standard:*') { $label = "standard $($t.File.Substring(9)) text; no license file in the package" }
            $byText[$t.Id].Add("$key ($label)")
        }
    } else { $noText.Add($key) }
}
[void]$tl.AppendLine('')
[void]$tl.AppendLine('Part 2. License texts')
[void]$tl.AppendLine('---------------------')
foreach ($id in @($byText.Keys)) {
    [void]$tl.AppendLine('')
    [void]$tl.AppendLine("##### Text $id - used by: $($byText[$id] -join ', ')")
    [void]$tl.AppendLine('')
    if ($texts.ContainsKey([int]$id)) { [void]$tl.AppendLine($texts[[int]$id]) }
}
[void]$tl.AppendLine('')
[void]$tl.AppendLine("##### Crates without a license file in their package ($($noText.Count)); see the SPDX expression and repository in Part 1:")
[void]$tl.AppendLine('')
[void]$tl.AppendLine(($noText -join "`n"))
Write-TextFile (Join-Path $Dist "LICENSES\THIRD-PARTY-LICENSES.txt") $tl.ToString()

# --- zip ----------------------------------------------------------------------------------------
if ($Zip) {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $packageDir = Join-Path $Target "package"
    New-Item -ItemType Directory -Force -Path $packageDir | Out-Null
    $zipPath = Join-Path $packageDir "MDStudio-$version-win-x64.zip"
    $zipNew = "$zipPath.new"
    if (Test-Path -LiteralPath $zipNew) { Remove-Item -LiteralPath $zipNew -Force }
    $base = (Get-Item -LiteralPath $Dist).FullName.TrimEnd('\')
    # 경로 구분은 '/' 로 직접 적는다(Windows PowerShell 5.1 의 CreateFromDirectory 는 '\' 로 적는다). 이름은 UTF-8
    $archive = [IO.Compression.ZipFile]::Open($zipNew, [IO.Compression.ZipArchiveMode]::Create, [Text.Encoding]::UTF8)
    try {
        foreach ($f in Get-ChildItem -LiteralPath $base -Recurse -File | Sort-Object FullName) {
            $name = $f.FullName.Substring($base.Length + 1).Replace('\', '/')
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $f.FullName, $name, [IO.Compression.CompressionLevel]::Optimal)
        }
    } finally { $archive.Dispose() }
    Move-Item -LiteralPath $zipNew -Destination $zipPath -Force
    Write-Host ("zip: {0}  {1:n1} MB" -f $zipPath, ((Get-Item -LiteralPath $zipPath).Length / 1MB))
}

Write-Host ""
Write-Host "모은 폴더: $Dist"
foreach ($f in Get-ChildItem -LiteralPath $Dist -File | Sort-Object Name) {
    Write-Host ("  {0,-26} {1,8:n1} MB" -f $f.Name, ($f.Length / 1MB))
}
$res = (Get-ChildItem -LiteralPath (Join-Path $Dist "resources") -Recurse -File | Measure-Object Length -Sum).Sum
Write-Host ("  {0,-26} {1,8:n1} MB" -f "resources\", ($res / 1MB))

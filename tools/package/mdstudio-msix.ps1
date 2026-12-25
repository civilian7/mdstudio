# MDStudio MSIX 패키지(Microsoft Store 제출용)를 만든다. 설명서: apps/md-studio/packaging/README.md, 배경: docs/94 B1.
#
# 하는 일:
#   1. `tools\build\mdstudio-dist.ps1` 로 빌드하고(`cargo build --release -p md-studio -p lumi-mcp-bridge` — zip 판과 같은 exe,
#      업데이트·데스크톱 통합은 실행 때 패키지 신원으로 꺼진다) 실행 모양을 `<target-dir>\dist\MDStudio\` 에 모은다.
#   2. 스테이징 폴더 `<target-dir>\package\mdstudio-msix\` 를 지우고 새로 모은다(dist 폴더 전체 + 아래 패키지 몫):
#        MDStudio.exe, MDStudio.MCP.exe(MCP 다리 — release\mdstudio-mcp.exe 이름 바꿈) (DLL 없음, docs/94 12.13)
#        resources\{legal,packs,plugins,plugin-samples,tutorials,help,i18n,licenses,history,fonts,highlight}, data\{templates,snippets}
#                                   앱이 실행 파일 옆에서 찾는 자료(아래 「자료」)
#        Assets\                    스토어 그림(apps/md-studio/packaging/Assets — mdstudio-store-assets.ps1 이 만든다)
#        LICENSES\                  고지·라이선스 전문, MPL-2.0 파생 파일의 소스(LICENSES\MPL-2.0-source\lumi-everything\)
#        AppxManifest.xml           템플릿(apps/md-studio/packaging/AppxManifest.xml)의 자리 표시를 채운 것
#        resources.pri              makepri 가 만든 자원 색인(그림 이름의 .scale-N·.targetsize-N 한정자를 푼다)
#   3. pdb 는 패키지에 넣지 않고 `<target-dir>\package\symbols\MDStudio-<버전>-symbols.zip` 으로 압축해 따로 둔다(크래시 덤프 분석용 보관).
#   4. Windows SDK 의 makeappx.exe 가 있으면 `<Out>\MDStudio-<버전>-x64.msix` 를 만든다. 없으면 스테이징까지만 하고 안내한다.
#   5. `-Sign <pfx>` 를 주면 signtool 로 서명한다 — **스토어 제출에는 필요 없다**(스토어가 다시 서명한다). 옆으로 설치해 시험할 때만.
#
# 자료(앱 코드에서 실행 파일 옆 경로를 찾는 곳을 훑어 정했다):
#   넣는다 — 릴리스 빌드는 실행 파일 옆 `resources\<이름>` 만 본다(경로 규칙 한 곳: src/resources.rs, 내장 대체본 없음 — 없으면
#   로그 + 「다시 설치하세요」 알림 한 번, 그 기능은 빈다):
#     resources\plugins          기본 플러그인(src/ext/scripts_ui.rs builtin_folder)
#     resources\packs            기본 자료 묶음(src/ext/data_pack.rs bundled_root)
#     resources\plugin-samples   플러그인 예제 문서(src/ext/plugin_samples.rs source_root)
#     resources\tutorials        설명서 「따라하기」 연습 파일(src/ext/tutorials.rs source_dir, docs/100)
#     resources\legal            이용약관 HTML(src/manage/licenses.rs terms_path)
#     resources\history          버전 히스토리(licenses.rs history_text)
#     resources\licenses         오픈소스 라이선스 목록·전문 1.7MB(licenses.rs load)
#     resources\help             사용 설명서 ko·en 0.8MB(src/ext/help.rs pages_for)
#     resources\i18n             화면 문구 ftl(src/main.rs app_catalogs — 새 언어는 resources\i18n\<언어>\ 를 더한다)
#     resources\fonts            D2Coding Regular·Bold 8.5MB(src/font_install.rs — 원본 apps\sql-studio\assets\fonts)
#     resources\highlight        코드 강조 정의 JSON 125종(lumi_highlight::set_defs_dir — 원본 crates\core\highlight\defs)
#     data\templates, data\snippets  새 문서 템플릿·조각 — **`resources` 가 아니라 `data`** 아래에서 찾는다
#                                (src/templates_ui.rs·src/manage/template_manager.rs shipped_dir). 원본은 resources\{templates,snippets}
#   넣지 않는다 — 실행 파일에 내장돼 있다(include_str!, 작다): resources\keymaps, plugins-ref
#   넣지 않는다 — 저장소에 원본이 없다: resources\share\targets.json(내보내기 「붙여넣을 자리」 배포본 목록 — 없으면 사용자 것만 쓴다,
#     src/export/dialog.rs share_files)
#
# 쓰기(저장소 뿌리에서):
#   powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1
#   powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1 -SkipBuild              # 이미 빌드된 release 산출물로
#   powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1 -SkipBuild -Out D:\out  # .msix 를 둘 폴더
#   powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1 -SkipBuild -Sign D:\keys\test.pfx
#       (pfx 비밀번호는 환경 변수 MDSTUDIO_PFX_PASSWORD — 명령줄·출력에 남기지 않는다. 인증서 주체가 identity.json 의 publisher 와 같아야 한다)
#
# 이 스크립트는 패키지를 **설치하지 않는다**(Add-AppxPackage·인증서 설치 없음).
# 이 파일은 UTF-8 BOM·CRLF 로 저장한다(Windows PowerShell 5.1 은 BOM 없는 UTF-8 한글을 잘못 읽는다).

param(
    # 빌드를 건너뛰고 <target-dir>\release 의 산출물을 쓴다.
    [switch]$SkipBuild,
    # .msix 를 둘 폴더. 기본: <target-dir>\package
    [string]$Out = "",
    # 서명할 인증서(.pfx). 스토어 제출에는 필요 없다.
    [string]$Sign = "",
    # 서명 타임스탬프 서버(선택). 예: http://timestamp.digicert.com
    [string]$TimestampUrl = "",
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
$packageRoot = Join-Path $Target "package"
$stage = Join-Path $packageRoot "mdstudio-msix"
if (-not $Out) { $Out = $packageRoot }

$app = Join-Path $root "apps\md-studio"
$packaging = Join-Path $app "packaging"
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$utf8Bom = New-Object System.Text.UTF8Encoding($true)

# --- 버전: apps/md-studio/Cargo.toml [package] version → MSIX 4자리(x.y.z.0) -------------------
function Get-AppVersion {
    $inPackage = $false
    foreach ($line in Get-Content -Encoding UTF8 (Join-Path $app "Cargo.toml")) {
        if ($line -match '^\s*\[(.+)\]\s*$') { $inPackage = ($Matches[1] -eq 'package'); continue }
        if ($inPackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') { return $Matches[1] }
    }
    throw "apps/md-studio/Cargo.toml 에서 [package] version 을 찾지 못했다"
}
$version = Get-AppVersion
if ($version -notmatch '^(\d+)\.(\d+)\.(\d+)') { throw "버전 꼴을 모르겠다: $version" }
$parts = @([int]$Matches[1], [int]$Matches[2], [int]$Matches[3])
foreach ($p in $parts) { if ($p -gt 65535) { throw "MSIX 버전의 각 자리는 65535 이하여야 한다: $version" } }
# 넷째 자리는 스토어 몫이라 0 으로 둔다. 시험판 꼬리표(-beta.1 등)는 MSIX 버전에 담을 수 없어 버린다.
$msixVersion = "{0}.{1}.{2}.0" -f $parts[0], $parts[1], $parts[2]

$warnings = New-Object System.Collections.Generic.List[string]
if ($parts[0] -eq 0) {
    $warnings.Add("버전 $msixVersion 의 첫 자리가 0 이다 - 스토어 제출 검사가 받지 않을 수 있다(확인 필요, packaging/README.md).")
}

# --- 패키지 신원(Partner Center 값) -------------------------------------------------------------
$identityPath = Join-Path $packaging "identity.json"
$sample = $false
if (-not (Test-Path -LiteralPath $identityPath)) {
    $identityPath = Join-Path $packaging "identity.sample.json"
    $sample = $true
    $warnings.Add("identity.json 이 없어 시험용 값(identity.sample.json)을 썼다 - 이 패키지는 스토어에 올릴 수 없다. " +
        "identity.sample.json 을 identity.json 으로 복사해 Partner Center 의 값으로 바꾼 뒤 다시 만든다.")
}
$identity = [System.IO.File]::ReadAllText($identityPath, $utf8NoBom) | ConvertFrom-Json
foreach ($key in 'identityName', 'publisher', 'publisherDisplayName') {
    if (-not $identity.$key) { throw "$identityPath 에 $key 값이 없다" }
}
if ($identity.identityName -notmatch '^[A-Za-z0-9.\-]{3,50}$') { throw "identityName 꼴이 맞지 않다(영문·숫자·점·하이픈 3~50자): $($identity.identityName)" }
if ($identity.publisher -notmatch '^(CN|L|O|OU|E|C|S|STREET|T|G|I|SN|DC|SERIALNUMBER|Description|PostalCode|POBox|Phone|X21Address|dnQualifier|(OID\.(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*))+))=') {
    throw "publisher 는 인증서 주체 꼴이어야 한다(예: CN=xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx): $($identity.publisher)"
}

$suffix = ""
if ($sample) { $suffix = "-SAMPLE" }
$msix = Join-Path $Out ("MDStudio-{0}-x64{1}.msix" -f $msixVersion, $suffix)

# --- Windows SDK 도구 찾기(가장 새 판) ------------------------------------------------------------
function Find-SdkTool([string]$name) {
    $kits = Join-Path ${env:ProgramFiles(x86)} "Windows Kits\10\bin"
    if (-not (Test-Path -LiteralPath $kits)) { return $null }
    $found = @(Get-ChildItem -LiteralPath $kits -Directory |
        Where-Object { $_.Name -match '^\d+\.\d+\.\d+\.\d+$' -and (Test-Path -LiteralPath (Join-Path $_.FullName "x64\$name")) } |
        Sort-Object { [version]$_.Name } -Descending)
    if ($found.Count -eq 0) { return $null }
    return (Join-Path $found[0].FullName "x64\$name")
}
$makeappx = Find-SdkTool "makeappx.exe"
$makepri = Find-SdkTool "makepri.exe"
$signtool = Find-SdkTool "signtool.exe"

Write-Host "MDStudio $version -> MSIX $msixVersion"
Write-Host "  target    $Target"
Write-Host "  스테이징  $stage"
Write-Host "  신원      $($identity.identityName) / $($identity.publisher)"
if ($makeappx) { Write-Host "  makeappx  $makeappx" } else { Write-Host "  makeappx  (없음 - 스테이징까지만 한다)" }

# --- 빌드 + 실행 모양 모으기 --------------------------------------------------------------------------
# 실행 파일(다리는 이름 바꿈)·resources·data·LICENSES(고지·MPL 소스) 는 tools\build\mdstudio-dist.ps1 이 `<target-dir>\dist\MDStudio\` 에 모은다
# (C 런타임 가져오기 검사 포함). 패키지는 그 폴더를 그대로 담고 스토어 그림·고지·매니페스트만 더한다 — 목록을 두 곳에 두지 않는다.
$distScript = Join-Path $root "tools\build\mdstudio-dist.ps1"
$dist = Join-Path $Target "dist\MDStudio"
$distArgs = @{ Target = $Target; Dist = $dist }
if ($SkipBuild) { $distArgs.SkipBuild = $true }
& $distScript @distArgs

# --- 복사 계획: (원본, 스테이징 기준 상대 경로) -----------------------------------------------------
$plan = New-Object System.Collections.Generic.List[object]
function Add-Plan([string]$src, [string]$dest) {
    $plan.Add([pscustomobject]@{ Src = $src; Dest = $dest })
}
foreach ($item in Get-ChildItem -LiteralPath $dist) { Add-Plan $item.FullName $item.Name }
$missing = @($plan | Where-Object { -not (Test-Path -LiteralPath $_.Src) })
if ($missing.Count -gt 0) {
    $list = ($missing | ForEach-Object { $_.Src }) -join "`n  "
    throw "원본이 없다:`n  $list"
}
$assetsSrc = Join-Path $packaging "Assets"
$assets = @(Get-ChildItem -LiteralPath $assetsSrc -Filter *.png -ErrorAction SilentlyContinue)
if ($assets.Count -eq 0) { throw "스토어 그림이 없다: $assetsSrc (tools\package\mdstudio-store-assets.ps1 로 만든다)" }

# --- 스테이징 -----------------------------------------------------------------------------------
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
foreach ($p in $plan) {
    $dest = Join-Path $stage $p.Dest
    New-Item -ItemType Directory -Force -Path (Split-Path $dest -Parent) | Out-Null
    if (Test-Path -LiteralPath $p.Src -PathType Container) {
        Copy-Item -LiteralPath $p.Src -Destination $dest -Recurse -Force
    } else {
        Copy-Item -LiteralPath $p.Src -Destination $dest -Force
    }
}
$assetsDest = Join-Path $stage "Assets"
New-Item -ItemType Directory -Force -Path $assetsDest | Out-Null
foreach ($a in $assets) { Copy-Item -LiteralPath $a.FullName -Destination (Join-Path $assetsDest $a.Name) -Force }


# --- AppxManifest.xml: 자리 표시 채우기 -----------------------------------------------------------
function Escape-Xml([string]$s) { return [System.Security.SecurityElement]::Escape($s) }
$manifest = [System.IO.File]::ReadAllText((Join-Path $packaging "AppxManifest.xml"), $utf8NoBom)
$manifest = $manifest.Replace('{{IDENTITY_NAME}}', (Escape-Xml $identity.identityName))
$manifest = $manifest.Replace('{{PUBLISHER_DISPLAY_NAME}}', (Escape-Xml $identity.publisherDisplayName))
$manifest = $manifest.Replace('{{PUBLISHER}}', (Escape-Xml $identity.publisher))
$manifest = $manifest.Replace('{{VERSION}}', $msixVersion)
# 템플릿 머리 주석(자리 표시 설명)은 패키지에 넣지 않는다 — 남은 자리 표시 검사에 걸리지 않게 첫 주석을 뺀다
$manifest = [regex]::Replace($manifest, '(?s)^(<\?xml[^>]*\?>\s*)<!--.*?-->\s*', '$1', 1)
if ($manifest -match '\{\{[A-Z_]+\}\}') { throw "매니페스트에 채우지 못한 자리 표시가 있다: $($Matches[0])" }
$xml = New-Object System.Xml.XmlDocument
$xml.LoadXml($manifest)   # 꼴이 깨졌으면 여기서 멈춘다
$manifestPath = Join-Path $stage "AppxManifest.xml"
[System.IO.File]::WriteAllText($manifestPath, $manifest, $utf8NoBom)

# 매니페스트가 가리키는 실행 파일·그림이 스테이징에 있는지(그림은 한정자 붙은 이름도 받는다)
$ns = New-Object System.Xml.XmlNamespaceManager($xml.NameTable)
$ns.AddNamespace('f', 'http://schemas.microsoft.com/appx/manifest/foundation/windows10')
foreach ($n in $xml.SelectNodes('//f:Application', $ns)) {
    $exe = $n.GetAttribute('Executable')
    if (-not (Test-Path -LiteralPath (Join-Path $stage $exe))) { throw "매니페스트의 실행 파일이 스테이징에 없다: $exe" }
}
$logoRefs = New-Object System.Collections.Generic.List[string]
foreach ($n in $xml.SelectNodes('//@*')) { if ($n.Value -like 'Assets\*.png') { $logoRefs.Add($n.Value) } }
foreach ($n in $xml.SelectNodes('//f:Logo', $ns)) { $logoRefs.Add($n.InnerText) }
foreach ($ref in ($logoRefs | Sort-Object -Unique)) {
    $base = [System.IO.Path]::GetFileNameWithoutExtension($ref)
    $hit = @($assets | Where-Object { $_.Name -eq "$base.png" -or $_.Name -like "$base.scale-*.png" })
    if ($hit.Count -eq 0) { throw "매니페스트의 그림이 없다: $ref" }
}

# --- resources.pri ------------------------------------------------------------------------------
# 그림 이름의 한정자(.scale-200, .targetsize-32_altform-unplated)는 자원 색인이 있어야 풀린다.
if ($makepri) {
    # 설정은 직접 쓴다(`makepri createconfig` 기본값은 언어·배율마다 pri 를 따로 쪼갠다). 색인은 `Assets` 만 든 임시 폴더에서 만든다 —
    # 스테이징 전체를 색인하면 자료 파일 400여 개가 다 들어가고 `resources\packs\en` 같은 폴더 이름을 언어 한정자로 읽는다.
    # (`startIndexAt` 을 `Assets` 로 좁히면 자원 이름에서 `Assets/` 가 빠져 매니페스트의 `Assets\…png` 와 어긋난다.)
    $priConfig = Join-Path $packageRoot "mdstudio-priconfig.xml"
    $priXml = @'
<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<resources targetOsVersion="10.0.0" majorVersion="1">
  <index root="\" startIndexAt="\">
    <default>
      <qualifier name="Language" value="ko-KR"/>
      <qualifier name="Contrast" value="standard"/>
      <qualifier name="Scale" value="100"/>
      <qualifier name="HomeRegion" value="001"/>
      <qualifier name="TargetSize" value="256"/>
      <qualifier name="LayoutDirection" value="LTR"/>
      <qualifier name="Theme" value="dark"/>
      <qualifier name="AlternateForm" value=""/>
      <qualifier name="DXFeatureLevel" value="DX9"/>
      <qualifier name="Configuration" value=""/>
      <qualifier name="DeviceFamily" value="Universal"/>
      <qualifier name="Custom" value=""/>
    </default>
    <indexer-config type="folder" foldernameAsQualifier="false" filenameAsQualifier="true" qualifierDelimiter="."/>
  </index>
</resources>
'@
    [System.IO.File]::WriteAllText($priConfig, $priXml, $utf8NoBom)
    $priRoot = Join-Path $packageRoot "mdstudio-pri"
    if (Test-Path -LiteralPath $priRoot) { Remove-Item -LiteralPath $priRoot -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $priRoot | Out-Null
    Copy-Item -LiteralPath $assetsDest -Destination (Join-Path $priRoot "Assets") -Recurse -Force
    $priOut = & $makepri new /pr $priRoot /cf $priConfig /mn $manifestPath /of (Join-Path $stage "resources.pri") /o
    if ($LASTEXITCODE -ne 0) { $priOut | ForEach-Object { Write-Host $_ }; throw "makepri new 실패 ($LASTEXITCODE)" }
    Remove-Item -LiteralPath $priRoot -Recurse -Force
    Remove-Item -LiteralPath $priConfig -Force
} else {
    # 색인을 못 만들면 한정자 없는 이름으로도 둔다(배율 100% 그림 하나만 쓰인다)
    foreach ($a in @($assets | Where-Object { $_.Name -like '*.scale-100.png' })) {
        Copy-Item -LiteralPath $a.FullName -Destination (Join-Path $assetsDest ($a.Name -replace '\.scale-100\.png$', '.png')) -Force
    }
    $warnings.Add("makepri.exe 가 없어 resources.pri 를 만들지 못했다 - 배율 100% 그림만 쓰인다.")
}

# --- 심볼 보관 ----------------------------------------------------------------------------------
# pdb 는 크다(MDStudio.pdb 약 250MB) — 패키지에 넣지 않고 판마다 zip 하나로 압축해 둔다(`symbols\MDStudio-<버전>-symbols.zip`,
# 2026-11-20 — 예전에는 원본 복사). zip 이 모든 pdb 보다 새것이면 다시 만들지 않는다. 쓰다 만 zip 이 남지 않게 임시 이름으로 쓰고 바꾼다.
$symbolsDir = Join-Path $packageRoot "symbols"
New-Item -ItemType Directory -Force -Path $symbolsDir | Out-Null
$symbols = Join-Path $symbolsDir ("MDStudio-{0}-symbols.zip" -f $version)
$pdbs = New-Object System.Collections.Generic.List[object]
# 다리(MDStudio.MCP.exe)의 pdb 도 cargo 이름 mdstudio_mcp.pdb 그대로다
foreach ($pdb in 'MDStudio.pdb', 'mdstudio_mcp.pdb') {
    $src = Join-Path $release $pdb
    if (-not (Test-Path -LiteralPath $src)) { $warnings.Add("pdb 가 없다(심볼 보관 안 됨): $src"); continue }
    $pdbs.Add((Get-Item -LiteralPath $src))
}
$fresh = (Test-Path -LiteralPath $symbols) -and -not @($pdbs | Where-Object { $_.LastWriteTimeUtc -ge (Get-Item -LiteralPath $symbols).LastWriteTimeUtc }).Count
if ($pdbs.Count -gt 0 -and -not $fresh) {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $tmpZip = "$symbols.part"
    if (Test-Path -LiteralPath $tmpZip) { Remove-Item -LiteralPath $tmpZip -Force }
    $zip = [System.IO.Compression.ZipFile]::Open($tmpZip, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($p in $pdbs) {
            [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $p.FullName, $p.Name, [System.IO.Compression.CompressionLevel]::Optimal)
        }
    } finally { $zip.Dispose() }
    Move-Item -LiteralPath $tmpZip -Destination $symbols -Force
    $raw = ($pdbs | Measure-Object Length -Sum).Sum
    $packed = (Get-Item -LiteralPath $symbols).Length
    Write-Host ("심볼 압축 {0:n1} MiB -> {1:n1} MiB ({2:p0}), {3:n0}초" -f ($raw / 1MB), ($packed / 1MB), ($packed / $raw), $sw.Elapsed.TotalSeconds)
}

# --- 크기 보고 ----------------------------------------------------------------------------------
function Format-MiB([long]$n) { return ('{0:n1} MiB' -f ($n / 1MB)) }
$staged = @(Get-ChildItem -LiteralPath $stage -Recurse -File)
$total = ($staged | Measure-Object Length -Sum).Sum
Write-Host ""
Write-Host ("스테이징: {0}  {1}  ({2}개 파일)" -f $stage, (Format-MiB $total), $staged.Count)
foreach ($group in ($staged | Group-Object { ($_.FullName.Substring($stage.Length + 1) -split '\\')[0] } | Sort-Object Name)) {
    $sum = ($group.Group | Measure-Object Length -Sum).Sum
    Write-Host ("  {0,-24} {1,12}" -f $group.Name, (Format-MiB $sum))
}
Write-Host "심볼:     $symbols"

# --- .msix --------------------------------------------------------------------------------------
if ($makeappx) {
    New-Item -ItemType Directory -Force -Path $Out | Out-Null
    $packOut = & $makeappx pack /d $stage /p $msix /o
    if ($LASTEXITCODE -ne 0) {
        $packOut | ForEach-Object { Write-Host $_ }
        throw "makeappx pack 실패 ($LASTEXITCODE) - 위 출력의 매니페스트 오류를 고친다"
    }
    Write-Host ("msix:     {0}  {1}" -f $msix, (Format-MiB (Get-Item -LiteralPath $msix).Length))

    if ($Sign) {
        if (-not $signtool) { throw "signtool.exe 를 찾지 못했다(Windows SDK)" }
        if (-not (Test-Path -LiteralPath $Sign)) { throw "인증서 파일이 없다: $Sign" }
        $signArgs = @('sign', '/fd', 'SHA256', '/f', $Sign)
        if ($env:MDSTUDIO_PFX_PASSWORD) { $signArgs += @('/p', $env:MDSTUDIO_PFX_PASSWORD) }
        if ($TimestampUrl) { $signArgs += @('/tr', $TimestampUrl, '/td', 'SHA256') }
        $signArgs += $msix
        # 비밀번호가 든 명령줄은 출력하지 않는다
        & $signtool @signArgs | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "signtool 서명 실패 ($LASTEXITCODE) - 인증서 주체가 publisher($($identity.publisher))와 같은지 본다" }
        Write-Host "서명:     $Sign"
    } else {
        Write-Host "서명:     안 함(스토어 제출은 서명 없이 올린다 - 스토어가 서명한다)"
    }
} else {
    Write-Host ""
    Write-Host "makeappx.exe 를 찾지 못해 .msix 는 만들지 않았다. Windows SDK(앱 패키징 도구)를 설치한 뒤 다시 돌리거나 직접:"
    Write-Host "  makeappx pack /d `"$stage`" /p `"$msix`" /o"
}

foreach ($w in $warnings) { Write-Warning $w }

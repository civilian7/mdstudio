# MDStudio 릴리스를 GitHub(기본 civilian7/mdstudio)의 Releases 에 올린다. 앱의 자동 업데이트(도움말 > 업데이트 확인, 시작할 때 확인)가
# 이 릴리스를 읽는다(apps\md-studio\src\ext\update_ui.rs, crates\net\update).
#
# 차례:
#   1. 판 = apps\md-studio\Cargo.toml 의 version, 태그 = v<판>.
#   2. zip = <target-dir>\package\MDStudio-<판>-win-x64.zip (먼저 tools\build\mdstudio-dist.ps1 -Zip).
#   3. <target-dir>\package\release-<판>\ 에 zip 을 모으고 SHA256SUMS, SHA256SUMS.sig(Ed25519)를 만든다.
#      서명은 필수다 — 앱은 내장 공개 키로 검증된 릴리스만 내려받아 바꾼다. 개인 키 값은 화면에 내지 않는다.
#   4. `gh release create` 명령줄을 보여 준다. -Execute 를 붙였을 때만 실제로 올린다.
#   5. 올린 뒤 정리: 파일(자산)은 최신 -KeepAssets 개(기본 2) 릴리스에만 남기고, 그보다 오래된 릴리스는 자산만 지운다
#      (릴리스 글과 태그는 남는다). -Execute 없이는 지울 목록만 보여 준다.
#
# 쓰기(저장소 뿌리에서):
#   powershell -ExecutionPolicy Bypass -File tools\build\mdstudio-dist.ps1 -Zip
#   powershell -ExecutionPolicy Bypass -File tools\release\mdstudio-release.ps1 -Notes notes\1.0.0.md            # 준비 + 미리 보기
#   powershell -ExecutionPolicy Bypass -File tools\release\mdstudio-release.ps1 -Notes notes\1.0.0.md -Execute   # 실제로 올림
#   powershell -ExecutionPolicy Bypass -File tools\release\mdstudio-release.ps1 -PruneOnly [-Execute]            # 정리만
#
# 이 파일은 UTF-8 BOM·CRLF 로 저장한다(Windows PowerShell 5.1 은 BOM 없는 UTF-8 한글을 잘못 읽는다).

param(
    # 릴리스 노트(Markdown 파일). 앱은 그림·링크를 지운 글로 보인다.
    [string]$Notes = "",
    # Ed25519 개인 키 파일(release-sign keygen 이 만든 것, 저장소 밖).
    [string]$SigningKey = "",
    # 공개 저장소(owner/repo).
    [string]$Repo = "civilian7/mdstudio",
    # 자산을 남길 최신 릴리스 수.
    [int]$KeepAssets = 2,
    # 올리지 않고 정리(오래된 릴리스의 자산 지우기)만 한다.
    [switch]$PruneOnly,
    # gh 를 실제로 실행한다(없으면 무엇을 할지만 보인다).
    [switch]$Execute,
    # cargo target 폴더. 기본: .cargo\config.toml 의 target-dir, 없으면 저장소의 target
    [string]$Target = ""
)

$ErrorActionPreference = "Stop"
$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
Set-Location $root

if ($Repo -notmatch '^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$') { throw "저장소는 owner/repo 꼴이어야 한다: $Repo" }
if ($KeepAssets -lt 1) { throw "-KeepAssets 는 1 이상이어야 한다" }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $env:PATH = "$env:PATH;$env:USERPROFILE\.cargo\bin" }

# 오래된 릴리스의 자산 지우기: 게시일이 최신인 $KeepAssets 개만 자산을 남긴다(초안은 건드리지 않는다).
function Remove-OldAssets {
    if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "gh(GitHub CLI)를 찾을 수 없다" }
    $json = & gh api "repos/$Repo/releases?per_page=100"
    if ($LASTEXITCODE -ne 0) { throw "릴리스 목록을 읽지 못했다($LASTEXITCODE)" }
    # Windows PowerShell 5.1 은 JSON 배열을 한 덩어리로 내보낸다 - 풀어서 거른다. 게시일(ISO 8601)은 글자 순서가 시간 순서다
    $parsed = ConvertFrom-Json ($json -join "`n")
    $releases = @(@($parsed | ForEach-Object { $_ }) | Where-Object { $_ -and -not $_.draft } | Sort-Object published_at -Descending)
    $old = @($releases | Select-Object -Skip $KeepAssets | Where-Object { $_.assets.Count -gt 0 })
    Write-Host ""
    Write-Host ("자산을 남기는 릴리스(최신 {0}개): {1}" -f $KeepAssets, ((@($releases | Select-Object -First $KeepAssets) | ForEach-Object { $_.tag_name }) -join ', '))
    if ($old.Count -eq 0) { Write-Host "지울 자산이 없다."; return }
    foreach ($r in $old) {
        foreach ($a in $r.assets) {
            if ($Execute) {
                & gh release delete-asset $r.tag_name $a.name --repo $Repo --yes
                if ($LASTEXITCODE -ne 0) { throw "자산을 지우지 못했다: $($r.tag_name) $($a.name)" }
                Write-Host ("지움: {0}  {1}" -f $r.tag_name, $a.name)
            } else {
                Write-Host ("지울 것: {0}  {1}  {2:n1} MB" -f $r.tag_name, $a.name, ($a.size / 1MB))
            }
        }
    }
}

if ($PruneOnly) {
    Remove-OldAssets
    if (-not $Execute) { Write-Host ""; Write-Host "미리 보기: 아무것도 지우지 않았다. -Execute 를 붙이면 지운다." }
    return
}

if (-not $Notes) { throw "-Notes <릴리스 노트.md> 가 필요하다" }
if (-not (Test-Path -LiteralPath $Notes -PathType Leaf)) { throw "릴리스 노트 파일이 없다: $Notes" }
if (-not $SigningKey) { $SigningKey = Join-Path $env:USERPROFILE ".lumi-keys\mdstudio-release.key" }
if (-not (Test-Path -LiteralPath $SigningKey -PathType Leaf)) { throw "서명 키 파일이 없다(경로만 확인한다): $SigningKey" }

if (-not $Target) {
    $Target = Join-Path $root "target"
    # 이 PC 전용 설정(.cargo\config.local.toml)이 있으면 그 값이 먼저다
    $config = @(".cargo\config.local.toml", ".cargo\config.toml") | ForEach-Object { Join-Path $root $_ } | Where-Object { (Test-Path $_) -and (Select-String -Path $_ -Pattern '^\s*target-dir\s*=' -Quiet) } | Select-Object -First 1
    if ($config) {
        $m = Select-String -Path $config -Pattern '^\s*target-dir\s*=\s*"([^"]+)"' | Select-Object -First 1
        if ($m) { $Target = $m.Matches[0].Groups[1].Value -replace '/', '\' }
    }
}
$version = $null
$inPackage = $false
foreach ($line in Get-Content -Encoding UTF8 (Join-Path $root "apps\md-studio\Cargo.toml")) {
    if ($line -match '^\s*\[(.+)\]\s*$') { $inPackage = ($Matches[1] -eq 'package') }
    elseif ($inPackage -and $line -match '^\s*version\s*=\s*"([^"]+)"') { $version = $Matches[1]; break }
}
if (-not $version) { throw "apps/md-studio/Cargo.toml 에서 [package] version 을 찾지 못했다" }
$tag = "v$version"

$zip = Join-Path $Target "package\MDStudio-$version-win-x64.zip"
if (-not (Test-Path -LiteralPath $zip -PathType Leaf)) { throw "zip 이 없다: $zip (먼저 tools\build\mdstudio-dist.ps1 -Zip)" }

$out = Join-Path $Target "package\release-$version"
if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Path $out | Out-Null
Copy-Item -LiteralPath $zip -Destination $out
$asset = Join-Path $out (Split-Path -Leaf $zip)
$sums = Join-Path $out "SHA256SUMS"
$sig = Join-Path $out "SHA256SUMS.sig"

function Invoke-Sign([string[]]$ToolArgs) {
    & cargo run -q -p lumi-update --example release-sign -- @ToolArgs
    if ($LASTEXITCODE -ne 0) { throw "release-sign 실패($($ToolArgs[0]))" }
}
Invoke-Sign @('sums', $sums, $asset)
Invoke-Sign @('sign', $sums, $sig, $SigningKey)
$upload = @($asset, $sums, $sig)

$ghArgs = @('release', 'create', $tag, '--repo', $Repo, '--title', "MDStudio $version", '--notes-file', (Resolve-Path -LiteralPath $Notes).Path, '--latest') + $upload

Write-Host ""
Write-Host "자산 폴더: $out"
foreach ($a in $upload) { Write-Host ("  {0,-34} {1,14:n0} B" -f (Split-Path -Leaf $a), (Get-Item -LiteralPath $a).Length) }
Write-Host ""
Write-Host "게시 명령:"
Write-Host ("  gh " + (($ghArgs | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' '))

if (-not $Execute) {
    Remove-OldAssets
    Write-Host ""
    Write-Host "미리 보기: 아무것도 올리거나 지우지 않았다. 확인한 뒤 -Execute 를 붙여 다시 실행한다."
    return
}
if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "gh(GitHub CLI)를 찾을 수 없다" }
& gh @ghArgs
if ($LASTEXITCODE -ne 0) { throw "gh release create 실패($LASTEXITCODE)" }
Write-Host "게시함: https://github.com/$Repo/releases/tag/$tag"
Remove-OldAssets

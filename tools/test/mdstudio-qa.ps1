# MDStudio 시험 체계 한 명령 실행기(docs/92-mdstudio-test-plan.md).
#
# 하는 일:
#   1. 떠 있는 MDStudio.exe 를 끈다(시험 빌드는 무관하지만 같은 target 을 쓰는 실행 파일 링크를 막지 않게).
#   2. 모듈 크레이트 14개(`md-studio-*`) 시험 → 3. 앱 시험 `cargo test -p md-studio`(UI 시험·단위 시험·시나리오·덮임 검사).
#   4. 대응표(`apps/md-studio/tests/coverage.toml` → 시험이 쓴 cases.json)와 결과를 맞춰 보고서를 쓴다:
#      `<target-dir>\qa\mdstudio-<날짜시각>.md` — 영역별 케이스 수·통과·실패·미덮음·수동, 실패 목록(시험 이름 + 첫 오류 줄),
#      덮임 비율, 대응표에 걸리지 않은 시험 수. 원본 로그는 같은 이름의 폴더.
#   실패(시험 실패·빌드 실패)가 있으면 종료 코드 1.
#
# 실제 앱을 띄워 화면을 캡처하는 단계는 없다(시험 창이 앞 창이 되는 문제). 화면 모양은 docs/92 「수동 점검표」.
#
# 쓰기(저장소 뿌리에서):
#   powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1
#   powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1 -SkipModules          # 앱 시험만
#   powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1 -Scenario plug-       # 시나리오는 이름에 plug- 가 든 것만
#   powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1 -Filter ui_tests::home # 앱 시험 필터(덮임 검사는 따로 늘 돈다)
#
# 이 파일은 UTF-8 BOM·CRLF 로 저장한다(Windows PowerShell 5.1 은 BOM 없는 UTF-8 한글을 잘못 읽는다).

param(
    [switch]$SkipModules,
    [string]$Scenario = "",
    [string]$Filter = "",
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
        if ($m) { $Target = $m.Matches[0].Groups[1].Value }
    }
}

$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$qaRoot = Join-Path $Target "qa"
$runDir = Join-Path $qaRoot "mdstudio-$stamp"
New-Item -ItemType Directory -Force $runDir | Out-Null
$report = Join-Path $qaRoot "mdstudio-$stamp.md"
$utf8 = New-Object System.Text.UTF8Encoding $false

Write-Host "MDStudio QA — 결과 폴더 $runDir"
try { & taskkill /F /IM MDStudio.exe 2>$null | Out-Null } catch {}

# ───────────── cargo test 한 번 돌리고 결과를 읽는다 ─────────────
$results = @{}      # 시험 이름 → @{ status = ok|FAILED|ignored; msg = 첫 오류 줄 }
$runs = New-Object System.Collections.ArrayList   # @{ name; exit; log; passed; failed; ignored; seconds }

function Invoke-CargoTest([string]$name, [string]$cargoArgs, [string]$prefix) {
    $log = Join-Path $runDir "$name.log"
    $sw = [Diagnostics.Stopwatch]::StartNew()
    # cmd 를 거쳐 표준 오류까지 파일로(PowerShell 5.1 의 2>&1 은 오류 기록으로 감싼다)
    & cmd /c "cargo test $cargoArgs > `"$log`" 2>&1"
    $exit = $LASTEXITCODE
    $sw.Stop()
    $lines = [IO.File]::ReadAllLines($log, [Text.Encoding]::UTF8)
    $p = 0; $f = 0; $i = 0
    foreach ($l in $lines) {
        if ($l -match '^test (\S+) \.\.\. (ok|FAILED|ignored)') {
            $key = $prefix + $Matches[1]
            $script:results[$key] = @{ status = $Matches[2]; msg = "" }
            switch ($Matches[2]) { "ok" { $p++ } "FAILED" { $f++ } "ignored" { $i++ } }
        }
    }
    # 실패 이유: `---- 이름 stdout ----` 다음의 `panicked at` 줄 뒤 첫 줄
    for ($k = 0; $k -lt $lines.Length; $k++) {
        if ($lines[$k] -match '^---- (\S+) stdout ----') {
            $key = $prefix + $Matches[1]
            $msg = ""
            for ($j = $k + 1; $j -lt [Math]::Min($k + 40, $lines.Length); $j++) {
                if ($lines[$j] -match '^---- ') { break }
                if ($lines[$j] -match 'panicked at') {
                    if ($j + 1 -lt $lines.Length) { $msg = $lines[$j + 1].Trim() }
                    break
                }
            }
            if ($script:results.ContainsKey($key)) { $script:results[$key].msg = $msg }
        }
    }
    $built = ($lines | Where-Object { $_ -match '^test result:' }).Count -gt 0
    [void]$script:runs.Add(@{ name = $name; exit = $exit; log = $log; passed = $p; failed = $f; ignored = $i; seconds = [Math]::Round($sw.Elapsed.TotalSeconds, 1); built = $built })
    $state = if ($exit -eq 0) { "통과" } elseif (-not $built) { "빌드 실패" } else { "실패" }
    Write-Host ("  {0,-28} {1,-8} 통과 {2,4} · 실패 {3,3} · 무시 {4,3} · {5}초" -f $name, $state, $p, $f, $i, [Math]::Round($sw.Elapsed.TotalSeconds, 1))
}

$modules = @("ai", "commands", "document", "editing", "export", "files", "insert", "manage", "mcp", "nav", "preview", "render", "scripts", "structure")
if (-not $SkipModules) {
    Write-Host "모듈 크레이트 시험"
    foreach ($m in $modules) { Invoke-CargoTest "md-studio-$m" "-p md-studio-$m" "md-studio-$m::" }
    # MDStudio 에서 떼어 낸 공용 크레이트(docs/59 11절) — 대응표가 `lumi-code-highlight::…` 로 가리킨다
    Invoke-CargoTest "lumi-code-highlight" "-p lumi-code-highlight" "lumi-code-highlight::"
}

Write-Host "앱 시험(UI·단위·시나리오·덮임 검사)"
$env:MDSTUDIO_QA_DIR = $runDir
if ($Scenario) { $env:MDSTUDIO_SCENARIO = $Scenario } else { Remove-Item Env:MDSTUDIO_SCENARIO -ErrorAction SilentlyContinue }
if ($Filter) {
    Invoke-CargoTest "md-studio" "-p md-studio -- $Filter" ""
    # 필터를 줘도 덮임 검사(cases.json)와 시나리오(scenarios.json)는 돌린다
    if ($Filter -notmatch 'coverage') { Invoke-CargoTest "md-studio-coverage" "-p md-studio -- ui_tests::coverage" "" }
    if ($Filter -notmatch 'scenario') { Invoke-CargoTest "md-studio-scenarios" "-p md-studio -- ui_tests::scenario" "" }
} else {
    Invoke-CargoTest "md-studio" "-p md-studio" ""
}
Remove-Item Env:MDSTUDIO_QA_DIR -ErrorAction SilentlyContinue
Remove-Item Env:MDSTUDIO_SCENARIO -ErrorAction SilentlyContinue

# ───────────── 대응표와 맞추기 ─────────────
$casesFile = Join-Path $runDir "cases.json"
$scenFile = Join-Path $runDir "scenarios.json"
if (-not (Test-Path $casesFile)) {
    Write-Host "cases.json 이 없다 — 앱 시험이 빌드되지 않았거나 덮임 검사가 돌지 않았다. 로그: $runDir" -ForegroundColor Red
    exit 1
}
$table = [IO.File]::ReadAllText($casesFile, [Text.Encoding]::UTF8) | ConvertFrom-Json
$scen = @{}
if (Test-Path $scenFile) {
    foreach ($s in ([IO.File]::ReadAllText($scenFile, [Text.Encoding]::UTF8) | ConvertFrom-Json)) { $scen[$s.file] = $s }
}

$allNames = @($results.Keys)
$mapped = @{}
function Get-Matches([string]$ref) {
    if ($ref.EndsWith("::*")) {
        $prefix = $ref.Substring(0, $ref.Length - 1)
        return @($allNames | Where-Object { $_.StartsWith($prefix) })
    }
    if ($results.ContainsKey($ref)) { return @($ref) }
    return @()
}

$caseRows = New-Object System.Collections.ArrayList
foreach ($c in $table.cases) {
    $status = ""; $note = ""
    if ($c.kind -eq "manual") {
        $status = "수동"
    } elseif ((@($c.tests).Count -eq 0) -and (@($c.scenarios).Count -eq 0)) {
        $status = "미덮음"
    } else {
        $ok = 0; $bad = 0; $ign = 0; $missing = 0
        foreach ($t in @($c.tests)) {
            $hits = Get-Matches $t
            if ($hits.Count -eq 0) { $missing++ }
            foreach ($h in $hits) {
                $mapped[$h] = $true
                switch ($results[$h].status) { "ok" { $ok++ } "FAILED" { $bad++ } "ignored" { $ign++ } }
            }
        }
        foreach ($s in @($c.scenarios)) {
            if ($scen.ContainsKey($s)) { if ($scen[$s].ok) { $ok++ } else { $bad++ } } else { $missing++ }
        }
        if ($bad -gt 0) { $status = "실패" }
        elseif ($ok -gt 0) { $status = "통과"; if ($missing -gt 0) { $note = "일부 미실행 $missing" } }
        elseif ($ign -gt 0) { $status = "무시" }
        else { $status = "미실행" }
    }
    [void]$caseRows.Add([pscustomobject]@{ id = $c.id; area = $c.id.Split('-')[1]; what = $c.what; kind = $c.kind; status = $status; note = $note })
}

# ───────────── 보고서 ─────────────
$sb = New-Object System.Text.StringBuilder
function Add([string]$s) { [void]$script:sb.AppendLine($s) }

$total = $caseRows.Count
$cnt = @{}
foreach ($k in @("통과", "실패", "미덮음", "수동", "무시", "미실행")) { $cnt[$k] = @($caseRows | Where-Object { $_.status -eq $k }).Count }
$auto = $cnt["통과"] + $cnt["실패"] + $cnt["무시"] + $cnt["미실행"]
function Pct($n) { if ($total -eq 0) { return "0" } return [Math]::Round($n * 100.0 / $total, 1) }
$failedTests = @($results.Keys | Where-Object { $results[$_].status -eq "FAILED" } | Sort-Object)
$failedScen = @($scen.Values | Where-Object { -not $_.ok })
$buildFail = @($runs | Where-Object { $_.exit -ne 0 -and -not $_.built })
$testTotal = @($results.Keys).Count
$testOk = @($results.Keys | Where-Object { $results[$_].status -eq "ok" }).Count
$testIgn = @($results.Keys | Where-Object { $results[$_].status -eq "ignored" }).Count

Add "# MDStudio QA 보고서 $stamp"
Add ""
Add "대응표: ``apps/md-studio/tests/coverage.toml`` · 설명: docs/92-mdstudio-test-plan.md · 로그: ``$runDir``"
Add ""
Add "## 요약"
Add ""
Add "| 항목 | 값 |"
Add "|---|---|"
Add "| 케이스 | $total (영역 $(@($table.areas).Count)개) |"
Add "| 자동 덮임 | $auto ($(Pct $auto)%) — 통과 $($cnt['통과']) · 실패 $($cnt['실패']) · 무시 $($cnt['무시']) · 미실행 $($cnt['미실행']) |"
Add "| 수동 점검 | $($cnt['수동']) ($(Pct $cnt['수동'])%) |"
Add "| 미덮음 | $($cnt['미덮음']) ($(Pct $cnt['미덮음'])%) |"
Add "| 시험 | $testTotal — 통과 $testOk · 실패 $($failedTests.Count) · 무시 $testIgn |"
Add "| 시나리오 | $($scen.Count) — 실패 $($failedScen.Count) |"
$cmdTotal = @($table.commands).Count
$cmdExempt = @($table.commands | Where-Object { $_.exempt }).Count
Add "| 명령 | $cmdTotal — 케이스에 걸림 $($cmdTotal - $cmdExempt) · 예외 $cmdExempt |"
Add "| 대응표에 걸리지 않은 시험 | $(@($allNames | Where-Object { -not $mapped.ContainsKey($_) }).Count) |"
Add ""
Add "## 실행"
Add ""
Add "| 묶음 | 결과 | 통과 | 실패 | 무시 | 초 |"
Add "|---|---|--:|--:|--:|--:|"
foreach ($r in $runs) {
    $st = if ($r.exit -eq 0) { "통과" } elseif (-not $r.built) { "**빌드 실패**" } else { "**실패**" }
    Add "| $($r.name) | $st | $($r.passed) | $($r.failed) | $($r.ignored) | $($r.seconds) |"
}
Add ""
Add "## 영역별"
Add ""
Add "| 영역 | 이름 | 케이스 | 통과 | 실패 | 무시·미실행 | 미덮음 | 수동 |"
Add "|---|---|--:|--:|--:|--:|--:|--:|"
foreach ($a in $table.areas) {
    $rows = @($caseRows | Where-Object { $_.area -eq $a.id })
    $n = { param($s) @($rows | Where-Object { $_.status -eq $s }).Count }
    Add "| $($a.id) | $($a.name) | $($rows.Count) | $(& $n '통과') | $(& $n '실패') | $((& $n '무시') + (& $n '미실행')) | $(& $n '미덮음') | $(& $n '수동') |"
}
Add ""
Add "## 실패"
Add ""
if ($buildFail.Count -gt 0) {
    foreach ($r in $buildFail) { Add "- **빌드 실패** $($r.name) — 로그 ``$($r.log)``" }
}
if ($failedTests.Count -eq 0 -and $failedScen.Count -eq 0 -and $buildFail.Count -eq 0) { Add "- 없음" }
foreach ($t in $failedTests) {
    Add "- ``$t`` — $($results[$t].msg)"
}
foreach ($s in $failedScen) { Add "- 시나리오 ``$($s.file)`` ($($s.cases -join ', ')) — $($s.error)" }
$failedCases = @($caseRows | Where-Object { $_.status -eq "실패" })
if ($failedCases.Count -gt 0) {
    Add ""
    Add "실패한 케이스: $(($failedCases | ForEach-Object { $_.id }) -join ', ')"
}
Add ""
Add "## 미덮음(자동 시험을 붙일 차례)"
Add ""
$none = @($caseRows | Where-Object { $_.status -eq "미덮음" })
if ($none.Count -eq 0) { Add "- 없음" }
foreach ($c in $none) { Add "- **$($c.id)** $($c.what)" }
$notRun = @($caseRows | Where-Object { $_.status -eq "무시" -or $_.status -eq "미실행" -or $_.note })
if ($notRun.Count -gt 0) {
    Add ""
    Add "## 무시·미실행"
    Add ""
    foreach ($c in $notRun) { Add "- **$($c.id)** $($c.status) $($c.note) — $($c.what)" }
}
Add ""
Add "## 수동 점검표(사람이 눈으로)"
Add ""
foreach ($c in @($caseRows | Where-Object { $_.status -eq "수동" })) { Add "- [ ] **$($c.id)** $($c.what)" }
Add ""
Add "## 대응표에 걸리지 않은 시험"
Add ""
$unmapped = @($allNames | Where-Object { -not $mapped.ContainsKey($_) } | Sort-Object)
Add "$($unmapped.Count)개 — 덮는 케이스를 찾아 ``coverage.toml`` 의 tests 에 적으면 줄어든다(검사·덤프용 시험은 그대로 둬도 된다)."
Add ""
foreach ($u in ($unmapped | Select-Object -First 60)) { Add "- ``$u``" }
if ($unmapped.Count -gt 60) { Add "- … 그 밖 $($unmapped.Count - 60)개" }

[IO.File]::WriteAllText($report, $sb.ToString(), $utf8)

Write-Host ""
Write-Host ("케이스 {0} — 자동 {1}({2}%) · 통과 {3} · 실패 {4} · 미덮음 {5} · 수동 {6}" -f $total, $auto, (Pct $auto), $cnt["통과"], $cnt["실패"], $cnt["미덮음"], $cnt["수동"])
Write-Host ("시험 {0} — 실패 {1} · 시나리오 {2} — 실패 {3}" -f $testTotal, $failedTests.Count, $scen.Count, $failedScen.Count)
Write-Host "보고서: $report"

# 오픈소스 라이선스 목록이 지금 의존성과 같은가(docs/94 B3 — 의존성이 바뀌면 `python tools\licenses\crate-list.py --app md-studio` 로 다시 쓴다).
# python 이 없거나 크레이트가 캐시에 없어(`cargo fetch --locked`) 검사를 못 하면 경고만 낸다.
$licenseStale = $false
if (Get-Command python -ErrorAction SilentlyContinue) {
    $licOut = & python (Join-Path $root "tools\licenses\crate-list.py") --app md-studio --check 2>&1 | Out-String
    if ($LASTEXITCODE -eq 0) {
        Write-Host "라이선스 목록: 최신"
    } elseif ($licOut -match "CalledProcessError|Traceback") {
        Write-Host "라이선스 목록: 검사하지 못함(cargo metadata --offline 실패 — cargo fetch --locked 뒤 다시)" -ForegroundColor Yellow
    } else {
        $licenseStale = $true
        Write-Host "라이선스 목록: 낡음 — python tools\licenses\crate-list.py --app md-studio 로 다시 쓰고 커밋" -ForegroundColor Red
    }
} else {
    Write-Host "라이선스 목록: python 이 없어 검사하지 못함" -ForegroundColor Yellow
}
if ($licenseStale) { exit 1 }
if ($failedTests.Count -gt 0 -or $failedScen.Count -gt 0 -or $buildFail.Count -gt 0 -or @($runs | Where-Object { $_.exit -ne 0 }).Count -gt 0) { exit 1 }
exit 0

# 박스 표 맞추기 정답표를 다시 만든다(Delphi 13 / Studio 37.0 + COMPONENT 소스 필요).
# 원본 TextEditor.BoxTable.SCAlignBoxTable 을 Win64 로 컴파일해 cases.txt -> expected.txt 를 쓴다.
# 결과 파일은 커밋하므로 Rust 시험(boxtable.rs delphi_oracle)은 Delphi 없이 돈다.
$ErrorActionPreference = 'Stop'
$bds = 'C:\Program Files (x86)\Embarcadero\Studio\37.0'
$src = 'E:\SmartWorks\Component\TextEditor\src'
$here = $PSScriptRoot
$out = Join-Path $env:TEMP 'md-studio-boxtable-oracle'
New-Item -ItemType Directory -Force $out | Out-Null
& (Join-Path $bds 'bin\dcc64.exe') -B -Q '-NSSystem;Winapi' "-U$src" "-E$out" "-NU$out" (Join-Path $here 'boxtable_oracle.dpr')
if ($LASTEXITCODE -ne 0) { throw 'dcc64 실패' }
& (Join-Path $out 'boxtable_oracle.exe') (Join-Path $here 'cases.txt') (Join-Path $here 'expected.txt')
if ($LASTEXITCODE -ne 0) { throw 'oracle 실패' }

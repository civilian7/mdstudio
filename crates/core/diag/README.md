# lumi-diag

lumiStudio 진단 계층. UI 툴킷(GPUI)에 의존하지 않는다. 설계는 `docs/16-i18n-dpi-diagnostics.md` 3~4절.

## 하는 일

- **로깅**: `tracing` + 일자별 회전 파일(`<앱>.<날짜>.log`), 비동기 기록. 디버그 빌드는 stderr에도 출력한다.
- **log 연결**: GPUI와 gpui-component가 쓰는 `log` 크레이트 출력을 같은 파일로 보낸다(`tracing-log`).
- **필터**: `RUST_LOG`가 있으면 그것, 없으면 `Options::level`(기본 `info`).
- **패닉 훅**: 패닉 때 `<log_dir>/crashes/crash-<날짜시각>-<pid>.txt`에 시각, 스레드, 메시지, 위치, 앱 버전, OS, 백트레이스(`force_capture`)를 쓰고 `error`로 로그를 남긴 뒤 앱이 준 콜백(오류 대화상자 등)과 이전 훅을 호출한다.
- **마스킹**: `scrub()` / `scrub_with(글, 아는 비밀 값들)`(2026-10-21). 경로의 사용자 이름, URL 사용자 정보, `password=`·`token:`·`api_key` 등의 값, `Bearer …`, API 키 모양(`sk-…`·`AIza…`·`ghp_…`·32자 이상 덩어리)을 가린다. 크래시 보고서와 SQLStudio "진단 정보 복사"가 쓴다. 주민번호·전화번호 등 PII 는 아직(SC `SCPIIScrubber` 명세).
- **최근 문제 줄**: `recent_problems(로그 폴더, 앱 이름, 최대)` — 최신 `<앱>.<날짜>.log`부터 파일마다 끝 256KB 에서 WARN/ERROR 줄을 가려서 돌려준다.

## 사용

```rust
let _diag = lumi_diag::init(
    lumi_diag::Options::new("sql-studio")
        .app_version(env!("CARGO_PKG_VERSION"))
        .on_panic(|r| eprintln!("패닉: {} ({:?})", r.message, r.path)),
)?;
// _diag 는 main 이 끝날 때까지 들고 있는다(버리면 로그를 비운다).
```

`init`은 프로세스에서 한 번만 부른다. 두 번째 호출은 `Error::AlreadyInstalled`다.

## 파일 위치(기본, `Options::log_dir`로 바꿀 수 있다)

| OS | 로그 폴더 |
|---|---|
| Windows | `%LOCALAPPDATA%\<앱>\data\logs` |
| macOS | `~/Library/Application Support/<앱>/logs` |
| Linux | `~/.local/share/<앱>/logs` |

보고서는 그 아래 `crashes/`.

## 보관

로그 파일은 30일(`retention_days`)치만 둔다. 오래된 파일은 회전 때 지워진다. 크래시 보고서는 지우지 않는다(업로드·동의 정책과 함께 나중에 정한다).

## 아직 하지 않은 것

- **미니덤프**: `crash-handler` + `minidumper`(프로세스 밖 작성), 접근 위반·스택 오버플로·abort 대응. **다음 단계.**
- 최근 로그 N줄 메모리 링 버퍼를 보고서에 넣기, 현재 화면 ID.
- 이전 세션 오류 알림, 동의 후 업로드, PII 마스킹 본구현, 행(워치독) 감지.
- 릴리스 프로필 `debug = "line-tables-only"`와 심볼 보관(앱 쪽 설정).

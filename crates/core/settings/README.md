# settings (`lumi-settings`)

앱 설정을 `config.toml`에 저장한다. 폴더 결정, 실패하지 않는 적재, 실행 중 원자적 저장(0.5초 디바운스), 백업,
손상 파일 격리, 스키마 마이그레이션을 한다. 앱은 자기 설정 타입과 기본값만 정한다. UI 툴킷을 모른다.

## 출처와 관리

| 항목 | 값 |
|---|---|
| 원본 | craft `craft-settings` (+ 의존 `craft-atomic`은 `crates/core/atomic`으로 함께 가져왔다) |
| 원본 위치 | `E:\Works\PROJECTS.ArtCraft\craft-libs\crates\settings` |
| 기준 | craft-libs 0.1.0, 커밋 `e9546e191dd62f2bc1d61eca45dbdc2f1b3c1d8e` (2026-10-12) |
| 라이선스 | MIT OR Apache-2.0 (원본과 같다). 원본 고지: "Copyright (c) 2026 ArtCraft Team and the craft-libs contributors" |
| 가져온 날 | 2026-10-14 (SQLStudio M0, 프로젝트 원칙 "새로 만들지 않는다") |
| 관리 | **lumiStudio가 소유한다. 원본을 따라가지 않는다.** 원본의 수정이 필요하면 직접 비교해 옮긴다 |

가져오면서 바꾼 것:
- 크레이트 이름 `craft_settings` → `lumi_settings`, `craft_atomic` → `lumi_atomic` (소스·시험·문서 주석)
- 쓰기 가능 검사용 임시 파일 이름 `.craft-settings-probe-*` → `.lumi-settings-probe-*`
- 그 밖의 코드는 그대로다. 문서 주석의 예(`photocraft`)와 영어 설명도 그대로 두었다.
- 2026-10-15: 표 배열(`Vec<구조체>`)을 한 줄 인라인 배열 대신 `[[이름]]` 절로 쓴다(`document.rs` `expand_inline_tables`, SQLStudio 데이터 소스 목록).

## 사용

자세한 동작(폴더 규칙, 적재·저장 표, 동시성 계약)은 원본 README와 같다. 요점:

```rust
#[derive(Serialize, Deserialize, Default, Clone, PartialEq)]
#[serde(default)]                       // 모든 구조체에. deny_unknown_fields 는 쓰지 않는다
struct Prefs { appearance: Appearance }

impl lumi_settings::Settings for Prefs {
    const APP_ID: &'static str = "SQLStudio";   // 폴더 이름: %APPDATA%\SQLStudio, ~/.config/SQLStudio …
    const SCHEMA_VERSION: u32 = 1;
}

let (mut store, report) = SettingsStore::<Prefs>::open(Location::Auto); // 실패하지 않는다. 문제는 report 로
store.update(|p| p.appearance.theme = "dark".into());
store.tick(Instant::now());   // 주기적으로(디바운스 저장)
store.flush()?;               // 종료할 때
```

- 폴더 우선순위: `Location::Dir` → 환경 변수 `<APP_ID 대문자>_CONFIG_DIR`(SQLStudio는 `SQLSTUDIO_CONFIG_DIR`, **빈 값이면 메모리 전용**)
  → 실행 파일 옆 `portable` 표식 → 플랫폼 설정 폴더.
- 최상위 필드 하나가 `[절]` 하나다. 절 하나가 틀리면 그 절만 기본값으로 돌아간다.
- lumiStudio에서는 `lumi-shell`이 GPUI 타이머로 `tick`을 부르고 종료 때 `flush`한다(`lumi_shell::prefs`).

## 시험

```bash
cargo test -p lumi-settings -p lumi-atomic     # 시험은 임시 폴더만 쓴다
```

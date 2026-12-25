# atomic (`lumi-atomic`)

충돌에 안전한 원자적 파일 쓰기·교체. 같은 폴더에 임시 파일을 쓰고 `sync_all` 한 뒤 이름 바꾸기로 교체한다.
쓰기나 교체가 실패해도 대상 파일은 원래 바이트를 유지한다. `lumi-settings`가 쓴다.

## 출처와 관리

| 항목 | 값 |
|---|---|
| 원본 | craft `craft-atomic` |
| 원본 위치 | `E:\Works\PROJECTS.ArtCraft\craft-libs\crates\atomic` |
| 기준 | craft-libs 0.1.0, 커밋 `e9546e191dd62f2bc1d61eca45dbdc2f1b3c1d8e` (2026-10-12) |
| 라이선스 | MIT OR Apache-2.0 (원본과 같다). 원본 고지: "Copyright (c) 2026 ArtCraft Team and the craft-libs contributors" |
| 가져온 날 | 2026-10-14 (`lumi-settings`와 함께) |
| 관리 | **lumiStudio가 소유한다. 원본을 따라가지 않는다** |

가져오면서 바꾼 것:
- 크레이트 이름 `craft_atomic` → `lumi_atomic`
- 임시 파일 접미사 `.craft_tmp` → `.lumi_tmp`, 시험용 환경 변수 `CRAFT_ATOMIC_*` → `LUMI_ATOMIC_*`, 시험 임시 폴더 이름
- 그 밖의 코드는 그대로다(원본 문서 주석은 영어).

비정상 종료(강제 종료, 정전)로 남은 `*.lumi_tmp` 임시 파일은 이 크레이트가 지우지 않는다. 앱이 정리한다.

# 100. MDStudio 「따라하기」 설명서 설계 (2026-11-20, 0단계·1묶음 구현 — 11절, [해 보기] 링크 — 11.1절, 2묶음 07·08·09 — 11.2절, 45 Claude 로 조작하기 — 11.3절)

사용자가 실제로 하는 일의 흐름(새 문서 → 편집 → 저장 → 내보내기 …)을 기준으로, 처음부터 끝까지 손으로 따라 하면 결과물이 나오는
「따라하기」 묶음을 설명서에 더한다. 지금 설명서(docs/96)는 기능별 「방법」 쪽이 중심이고 튜토리얼은 `02-first-document` 한 편뿐이다.

## 1. 목표와 원칙

- **독자**: 처음 쓰는 일반 사용자(문서 작성자). 마크다운을 몰라도 된다.
- **한 편 = 한 가지 일을 끝까지**: 「기능 소개」가 아니라 「주간 보고를 써서 PDF 로 보낸다」 같은 **완결된 일**. 끝나면 손에 결과 파일이 남는다.
- **5~10분, 7단계 안팎**: 단계마다 「이렇게 보입니다」(확인 지점). 선택지·예외는 쓰지 않고 방법 쪽으로 링크한다(docs/96 3절 튜토리얼 뼈대).
- **연습 파일로 시작**: 빈 화면에서 시작하지 않아도 되게, 편마다 시작 파일을 앱이 준다(4절). 사용자 문서는 건드리지 않는다.
- **거짓 단계 금지**: 모든 단계가 **자동 시나리오 시험으로 매일 실제로 돈다**(5절). 앱이 바뀌어 단계가 틀리면 시험이 먼저 깨진다.
- **이어지는 이야기**: 모든 편이 같은 예제(「주간 보고」, docs/96 7절)를 키워 간다. 앞 편을 안 했어도 각 편의 시작 파일로 바로 시작할 수 있다.

## 2. 「실제 사용 패턴」을 어디서 가져오나

사용 통계(원격 수집)는 없고 넣지 않는다(docs/95 처리방침, 원격 측정 없음). 그래서 패턴은 아래에서 고르고, 출시 뒤 지원 문의·리뷰로 고친다.

| 근거 | 무엇을 알려 주나 |
|---|---|
| 기능 흐름(메뉴·명령 구조, `menu_layout.rs`) | 문서 한 편의 일생: 만들기/열기 → 쓰기 → 꾸미기 → 확인 → 저장 → 내보내기·보내기 |
| 원본 Delphi 판 사용자 요청·`PORTING.md` | 한글(HWP/HWPX)·Word 와 오가는 일이 많다 |
| 채팅 시나리오(docs/89)·시나리오 시험(`tests/scenarios`) | 이미 사람이 하는 순서로 적어 둔 흐름 |
| 지원 FAQ(`60-troubleshooting`) | 사람들이 막히는 곳 → 「막히면」 상자 |

## 3. 목록 (1.0 범위 6편 + 이후 3편)

F1 목차에 새 부 **「따라하기」**(번호 04~09)를 「시작하기」 바로 뒤에 둔다. 기존 `02-first-document` 는 첫 편으로 옮긴다.

| 번호·파일 | 제목(할 일) | 결과물 | 다루는 기능(방법 쪽 링크) | 시작 파일 | 범위 |
|---|---|---|---|---|---|
| 04-tut-first | 새 문서를 만들어 저장하기 | `주간 보고.md` | 새 문서·제목·목록·저장(02 내용) | 없음(빈 문서) | 1.0 |
| 05-tut-report | 보고서 꾸미기: 표·그림·링크 | 표·그림이 든 보고서 | 13 서식·15 표·16 그림 | `주간 보고.md` + `img\chart.png` | 1.0 |
| 06-tut-export | PDF·Word·한글로 내보내 보내기 | `.pdf`·`.docx`·`.hwpx` | 30 내보내기, 20 미리보기 확인 | 05 결과 | 1.0 |
| 07-tut-import | 받은 한글·Word 문서를 가져와 고치기 | 마크다운으로 저장한 `.md` | 11 가져오기, 17 찾기·바꾸기 | `받은 보고.hwpx`·`.docx` | 1.0 — **외부 형식은 가져오기만**(2026-11-20 사용자 결정: 한글·Word 로 다시 내보내는 단계는 없다) |
| 08-tut-template | 매주 쓰는 보고를 템플릿으로 | 내 템플릿 + 새 주차 문서 | 18 템플릿·스니펫 | 05 결과 | 1.0 |
| 09-tut-recover | 실수했을 때 되살리기 | 지운 내용 복원 | 실행 취소, 12 복구 사본·세션 복원 | `주간 보고.md` | 1.0 |
| (이후) tut-folder | 폴더로 문서 여러 개 관리 | 작업 폴더 + 일괄 바꾸기 | 23 탐색기, 17 파일에서 찾기 | 문서 5개 폴더 | 1.1 |
| (이후) tut-diagram | 다이어그램·수식이 든 기술 문서 | mermaid·수식 문서 → PDF | 16 다이어그램·수식, 30 | 예제 | 1.1 |
| (이후) tut-ai | AI 로 문장 다듬기 | 다듬은 문단 | 40 AI(제공자 키 필요) | 예제 | 1.1 — 키가 필요해 시험이 어렵다 |

> 번호 04~09 는 파일 이름 차례(= 목차 차례)상 「시작하기」(01~03) 바로 뒤, 「문서 쓰기」(10~) 앞의 빈 자리다. 기존 쪽 이름·웹 주소는 바꾸지 않는다. `02-first-document` 는 04 로 옮기고 02 자리에는 「따라하기」 안내(목록·순서)를 둔다(결정 2).

## 4. 앱 쪽 지원

### 4.1 연습 파일 (필수)

- 원본: `apps/md-studio/resources/tutorials/<편>/…`(배포 `resources\tutorials`, `src/resources.rs` 의 새 `Kind` — 없으면 재설치 안내, 내장 대체본 없음).
- 페이지 머리의 버튼 **[연습 파일 열기]** 가 시작 파일을 **사용자 문서 폴더 아래 새 폴더**(`문서\MDStudio 따라하기\<편>\`, 이미 있으면 덮어쓸지 묻는다 — `plugin_samples` 의 [다시 받기] 와 같은 규칙)로 복사하고 첫 문서를 연다. 원본은 읽기 전용 설치 폴더라 그 자리에서 열지 않는다.
- 설명서 본문은 버튼을 그릴 수 없으므로 링크로 건다: `[연습 파일 열기](mdstudio-tutorial:05-tut-report)`. F1 창의 링크 처리(`help_window.rs` `on_link_click`)가 이 스킴만 앱에 넘기고, 앱은 **등록된 편 이름만** 받는다(임의 경로·명령 금지 — docs/93 원칙). 웹판(`build_guide.py`)은 이 링크를 「앱에서 F1 로 열면 연습 파일을 받을 수 있습니다」 글로 바꾼다.

### 4.2 진입점

- F1 목차: 「따라하기」 부(위 3절).
- 홈 탭 **배우기**(`home-group-learn`, 지금 「MCP 연결」 하나): 「따라하기」 카드 한 줄 — 누르면 F1 을 따라하기 첫 편으로 연다. 카드는 편 수만큼 늘리지 않는다(홈을 어지럽히지 않게).
- 각 편 끝 「다음 따라하기」 링크로 줄줄이 잇는다.

### 4.3 [해 보기] 링크와 넣지 않는 것 (1.0)

- ~~**명령 실행 링크**는 넣지 않는다~~ → **바뀜(2026-11-20 사용자 승인): 단계 줄 끝에 [해 보기] 링크를 둔다.** 메뉴 경로는 쪽 글에
  그대로 굵게 남아 있어 메뉴 위치를 익히는 일은 그대로이고, 링크는 실행한 메뉴 경로를 알림으로 다시 보여 준다. 보안 쪽 조건(11.1절):
  링크는 편 이름 + 단계 번호만 담고(명령 ID 없음) 앱이 쪽의 메뉴 경로에서 명령을 푼다, 실행할 수 있는 명령은 MCP 허용 목록 + 파일 쓰는
  따라하기 명령 셋뿐, 쓰는 명령은 연습 폴더 안에서만·대화상자를 거쳐. 「전체 자동 실행」 버튼은 두지 않는다. 텍스트 입력 단계에는 없다.
- **단계 진행 자동 감지·체크 표시**(코치 마크·오버레이): 화면마다 걸어야 해서 품이 크고 앱이 바뀔 때마다 깨진다. 「이렇게 보입니다」 글과 스크린샷(웹)으로 대신한다. 1.0 이후 반응을 보고 다시 판단.

## 5. 검증: 편마다 자동 시나리오 (핵심)

설명서의 단계는 앱이 바뀌면 조용히 틀려진다. 그래서 **편 하나 = 시나리오 시험 하나**로 묶는다.

- `apps/md-studio/tests/scenarios/tut-NN-<이름>.toml`: 편의 단계를 같은 순서로 적는다. 기존 시나리오 실행기(`ui_tests/scenario.rs`)가 이미 `command`·`type`·`select`·`answer_save`·`wait_file`·`assert_contains`·`assert_visible` 등을 지원한다 — 대부분 새 기능 없이 쓸 수 있다.
- 쪽과 시나리오의 짝 검사(새 시험): 쪽 본문의 굵은 메뉴 경로(`**서식 > 제목 > 제목 1**`)와 단축키를 차례대로 뽑아, 짝 시나리오의 `command` 차례와 맞는지 본다(메뉴 경로 → 명령 id 는 `--dump-ui` 인벤토리로 푼다, docs/96 6절). 순서가 어긋나거나 시나리오에 없는 메뉴가 쪽에 있으면 실패.
- 결과물 확인: 시나리오 끝에 `wait_file` 로 결과 파일(`.md`·`.pdf`·`.docx`·`.hwpx`)이 생겼는지, `assert_contains` 로 내용이 맞는지.
- 연습 파일: 시나리오가 `copy_fixture` 대신 [연습 파일 열기]와 같은 경로(앱 함수)로 시작한다 — 사용자가 받는 파일과 시험이 쓰는 파일이 같다.
- `tests/coverage.toml` 에 HELP-TUT 영역 케이스를 더한다(덮임 검사).
- 근거 파일(`resources/help/facts/NN-tut-*.toml`)은 docs/96 6절 규칙 그대로.

## 6. 쪽 템플릿 (따라하기)

```markdown
# 보고서 꾸미기: 표·그림·링크

지난 편에서 만든 주간 보고에 표와 그림을 넣어 한 장짜리 보고서로 만듭니다. 약 7분 걸립니다.

[연습 파일 열기](mdstudio-tutorial:05-tut-report)

## 만들 결과
- 3행 × 3열 실적 표, 차트 그림 한 장, 참고 링크 한 줄이 든 보고서

## 1단계: 표 넣기
1. 「이번 주 실적」 줄 아래 빈 줄을 클릭합니다.
2. **삽입 > 표**를 클릭하고 3 × 3 칸을 선택합니다.

**이렇게 보입니다:** 소스 편집기에 `| … |` 줄이 생기고, 미리보기에 칸이 나뉜 표가 나옵니다.

> **막히면:** 표가 한 줄로 보이면 표 위아래에 빈 줄이 있는지 확인합니다. → [표](15-tables.md)

…

## 다 했습니다
- 저장(Ctrl+S)하면 연습 폴더의 `주간 보고.md` 가 바뀝니다.
- 다음 따라하기: [PDF·Word·한글로 내보내 보내기](06-tut-export.md)
```

- docs/96 3절 규칙(합니다체, 메뉴 경로 굵게, 단축키 괄호, 「…」는 화면 문구 인용)을 그대로 따른다.
- 새 상자는 **「막히면」** 하나만 더한다(그 단계에서 흔히 어긋나는 것 하나 + 방법 쪽 링크). docs/96 의 참고·팁·주의 셋과 같은 인용 블록 꼴.
- 웹판 그림: 편마다 결과 그림 1장 + 어려운 단계 1장까지(docs/96 7절 캡처 규칙).

## 7. 영어판

ko 와 같은 묶음에서 쓴다(ko/en 구조 일치 시험). 연습 파일도 `tutorials/<편>/en/` 을 둔다 — 파일 이름·본문이 영어인 시작 파일(설명서 언어에 맞춰 고른다).

## 8. 단계와 분량

| 단계 | 내용 | 난이도 |
|---|---|---|
| 0. 기반 | 「따라하기」 부, `resources\tutorials` 와 `Kind`, `mdstudio-tutorial:` 링크·[연습 파일 열기], 홈 배우기 카드, 쪽↔시나리오 짝 검사, 웹 변환 | 높음 |
| 1. 첫 세 편 | 04(기존 02 이동)·05·06 + 시나리오 3개 + 연습 파일 | 중간(06 은 내보내기 결과 확인이 까다로움) |
| 2. 다음 세 편 | 07(가져오기 — 한글·Word 견본 파일 필요)·08·09 + 시나리오 | 높음(07: 가져오기 결과가 안정적인 견본 고르기) |
| 3. 영어판·그림 | en 6편, 웹 그림, `support.html` 링크 | 중간 |

분량: 편마다 ko 2~4KB, 시나리오 1개, 연습 파일 1~3개(합 200KB 이하).

## 9. 결정 (2026-11-20 사용자 승인 — 모두 권장안)

1. **1.0 범위**: 6편(04~09).
2. **번호 자리**: 01~03 뒤 04~09. `02-first-document` 는 `04-tut-first` 로 옮기고 02 자리에는 안내 쪽 `02-tutorials`(목록·순서·연습 파일).
3. **연습 폴더 위치**: `문서\MDStudio 따라하기\<편>\`(영어 화면은 `MDStudio Tutorials\<편>\` — 폴더 이름은 문구 `tutorial-folder`).
4. 상자 이름: **「막히면」**(영어 「If you get stuck」).

## 10. 확인하지 못한 것

- F1 창 `TextView` 의 링크 처리가 사용자 스킴(`mdstudio-tutorial:`)을 앱에 그대로 넘기는지(지금은 `page_of_link` → 아니면 http(s) 만 바깥으로, `help_window.rs`) — 0단계에서 확인.
- 한글·Word 견본(07편)을 가져온 결과가 판마다 같은지 — 시나리오로 고정할 만큼 안정적인지 0단계에서 확인.
- 시나리오 실행기에 표 삽입 격자 고르기·대화상자 안 선택 같은 단계가 있는지 — 없으면 해당 명령의 기본 동작으로 시나리오를 쓰고, 쪽 글은 사람이 하는 대로 둔다(짝 검사는 메뉴 경로만 본다).

## 11. 구현 (2026-11-20, 0단계 + 1묶음 04·05·06)

- **목차**: `ext::help::group_of` 가 04~09 를 「따라하기」 부(`help-group-tutorials`)로 묶는다(십 단위 규칙의 예외 하나). F1 목차는 8부.
- **연습 파일**: 원본 `apps/md-studio/resources/tutorials/<편>/{ko,en}/`(05: `주간 보고.md` + `img/chart.png` — 직접 그린 막대 그림 962바이트, 06: 05 결과에 표 칸을 채운 문서 + `주간 보고.assets/`).
  `resources::Kind::Tutorials`(배포 `resources\tutorials`, `tools/build/mdstudio-dist.ps1` 자료 목록에 더함). 앱 쪽은 `src/ext/tutorials.rs`:
  등록된 편 `TUTORIALS = [05-tut-report, 06-tut-export]`(04 는 빈 문서에서 시작해 연습 파일 없음), 사본이 있으면 [예] 다시 받기·[아니요] 그대로 열기·[취소].
  문서 폴더는 `dirs::document_dir()`, 격리 실행은 **`MDSTUDIO_DOCUMENTS_DIR`**, 시험은 하네스 작업 폴더(실제 문서 폴더를 쓰지 않는다).
- **링크**: 공용 셸 `help_window::register_link_scheme(scheme, handler)` + `route_app_link`(API 추가만 — 기존 API 그대로). F1 창은 쪽 링크 → 앱 스킴 → `http(s)` 차례로 본다.
  앱은 `mdstudio-tutorial:` 뒤 글이 등록된 편 이름과 **정확히 같을 때만** 연다(경로·`..`·대소문자 다른 이름 거절 — 시험 `ext::tutorials::tests`). OS 로 넘기는 것이 없어 `safe_open` 관문은 거치지 않는다.
  웹(`E:\works\PROJECTS\mdstudio\build_guide.py` `tutorial_links`)은 링크만 있는 줄을 「참고」 상자 안내 글로, 문장 속 링크는 글자만 남긴다.
- **홈 탭**: 배우기에 「따라하기」 카드 하나(`home-learn-tutorials`) — F1 을 `02-tutorials` 로 연다.
- **짝 검사**: `ui_tests::tutorials::tutorial_pages_follow_their_scenarios` — 쪽의 굵은 메뉴 경로를 인벤토리로 명령 ID 로 바꾼 차례 = 짝 시나리오 `command` 차례, 연습 파일 링크 = 시나리오 `tutorial` 단계(ko·en).
  시나리오 동작 `tutorial`(설명서 링크와 같은 길)을 더했다(docs/92 2.4). 사람처럼 누르게 시험 선택자를 더했다: 표 격자 칸 `md-tpick-<행>-<열>`, 그림 넣기 창 `md-img-open`·`md-img-loaded`·`md-imgf-ok`, 링크 창 `md-link-ok`, 내보내기 창 `md-export-ok`.
- **대응표**: 영역 `TUT`, 케이스 `MD-TUT-001`(기반)~`004`(편마다 시나리오 `tut-04-first`·`tut-05-report`·`tut-06-export`).
- **06 편 범위 변경**: 아래한글(.hwpx) 내보내기는 숨긴 기능(`export::HANCOM_EXPORT = false`)이라 06 은 **PDF·Word** 만 다룬다(제목 「PDF·Word 로 내보내기」). 되살리면 단계와 시나리오를 더한다.
- **05 표 단계**: 표 칸 사이 이동(Tab) 명령이 없어 첫 칸 `항목` 만 입력한다(나머지 칸 채우기는 시나리오로 확인할 수 없어 쓰지 않았다). 06 연습 파일은 표 칸을 채운 문서로 시작한다.
- **웹**: `guide/img/02-first-document-result.png` → `04-tut-first-result.png`, `02-table-grid.png` → `05-tut-report-table-grid.png`. 이 PC 에 Pandoc 이 없어 `guide/*.html` 은 다시 만들지 못했다(다음 `build_guide.py` 실행 때 반영).

### 11.1 [해 보기] 링크 (2026-11-20, 4.3절 결정 변경)

- **꼴**: 메뉴 경로가 있는 단계 줄 끝에 `[해 보기](mdstudio-tutorial:05-tut-report/1)`(영어 `[Try it](…)`). 스킴은 연습 파일 링크와 같고
  `<편>/<k>` — k 는 **그 쪽에서 그 메뉴 경로의 차례**(1부터, 쪽 전체에서 셈). 텍스트 입력·마우스 선택 단계에는 메뉴 경로가 없으므로 링크도 없다.
  04 편 5개, 05·06 편 4개씩(ko·en 같음).
- **풀기**(`ext::tutorials::resolve_try`): 이름이 따라하기 쪽(`0[4-9]-tut-*`, 소문자·숫자·`-` 만)이고 번호가 `1`~`999`(앞 0·부호 없음)일 때만,
  **지금 언어의 그 쪽 본문**에서 k번째 굵은 메뉴 경로(`menu_paths` — 설명서 메뉴 경로 시험 `path_refs` 와 같은 규칙, 시험이 모든 쪽에서 맞대 본다)를
  읽고 지금 메뉴(명령 표 + 메뉴 이름, `manual_inventory::build` — `--dump-ui` 와 같은 길)로 명령 ID 를 푼다. 링크 글에는 명령 ID 가 없다 — 근거는 쪽의 메뉴 경로 하나.
- **실행할 수 있는 명령**(`try_allowed`): MCP `run_command` 허용 목록(`mcp_command_allowed` — 앱 밖에 영향 없는 편집·서식·보기·새 문서)
  + 파일을 쓰는 따라하기 명령 `TRY_WRITERS = [file.save, file.export, insert.image]`. 그 밖(설정·플러그인·OS 로 넘기기 …)은 쪽에 적혀 있어도 거절.
  MCP 서버(바깥 통로)는 거치지 않는다 — 앱 안에서 같은 목록만 재사용. 명령이 지금 흐림(`is_enabled` 거짓)이면 실행하지 않고 「앞 단계를 먼저」 알림(MCP 와 같은 검사).
- **쓰는 명령**: 지금 문서가 연습 폴더(`<문서>\MDStudio 따라하기\` 안, 실제 경로로 풀어 비교) 안일 때만. 밖이면 실행하지 않고 경고 알림
  (「지금 문서가 연습 폴더(…) 밖에 있어 「파일 > 저장」 메뉴를 실행하지 않았습니다」). 안이면 대화상자를 거친다:
  - `file.save`(경로 있는 문서): 대화상자 없이 쓰는 명령이라 [확인]/[취소]로 한 번 묻는다(MCP `save_document` 의 확인과 같은 자리).
  - `file.save`(경로 없는 새 문서 — 04 편): 저장 창이 그 편의 연습 폴더(`MDStudio 따라하기\04-tut-first\`, 없으면 만듦)에서 열린다
    (`take_save_dir` 한 번 쓰는 힌트 → `area` 저장 창 시작 폴더). 어디에 둘지는 사용자가 저장 창에서 정한다.
  - `file.export`·`insert.image`: 제 창(내보내기 창·그림 넣기 창)에서 사용자가 [확인]해야 쓴다.
- **보여 주기**: 주 창을 앞으로 가져와(`activate_window`) 메뉴에서 고른 것과 같이 실행하고(`window.dispatch_action`), 실행한 메뉴 경로를
  쪽에 적힌 그대로 알림(「「서식 > 표...」 메뉴를 실행했습니다.」, `tutorial-try-done`)으로 보인다.
  **메뉴 막대를 펼쳐 항목을 강조하는 방식은 하지 않았다**: 포크 `AppMenuBar::open_menu(ix)` 로 윗 메뉴는 열 수 있으나 ① 항목 강조는
  `PopupMenu` 가 그릴 때 늦게 만들어져 포크에 새 API(열면서 항목 고르기)가 필요하고, 하위 메뉴(`보기 > 보기 형태 > …` — 10개 중 3개)는
  하위 팝업까지 코드로 열어야 한다 ② 강조를 보이려면 열어 둔 채 시간을 두고 닫은 뒤 실행해야 해서, 그 사이 사용자 입력·탭 바뀜과 겹치면
  다른 문서에 실행될 수 있다(팝업이 초점을 가져갔다 돌려주는 순서도 걸린다) ③ 창이 좁으면 메뉴가 `»` 넘침 메뉴로 숨고, macOS 는 시스템 메뉴
  막대라 같은 길이 없다. 알림은 이 위험 없이 경로를 보여 준다.
- **넣지 않은 것**: 「전체 자동 실행」 버튼, 단계 진행 감지.
- **시험**: `ui_tests::tutorials::try_links_follow_the_menu_paths_of_each_page`(줄마다 [해 보기] = 그 줄 메뉴 경로의 차례, 메뉴 경로 없는 줄·따라하기
  아닌 쪽엔 없음, 링크 글자 「해 보기」/「Try it」, 앱의 풀기 = 짝 검사의 명령, 범위 밖 번호 거절, 앱 경로 뽑기 = `path_refs` — ko·en),
  `try_link_runs_the_menu_command_of_that_step`(F1 링크와 같은 길 `route_app_link`: 05/1 → 표 삽입 창·알림, 05/4 → 묻고 저장, 04/2 → 새 탭,
  04/5 → 저장 창 시작 폴더 = 연습 폴더), `try_link_refuses_unknown_steps_and_writes_outside_the_practice_folder`(번호 0·범위 밖·`01`·`1/2`·
  따라하기 아닌 쪽·없는 편·경로 꼴 거절, 연습 폴더 밖 저장·내보내기·그림 넣기는 알림만, 표 삽입은 어디서나), `ext::tutorials::tests::try_links_resolve_only_steps_of_tutorial_pages`.
  짝 검사의 연습 파일 링크 세기는 `/` 가 든 [해 보기]를 뺀다(링크 글자는 굵게가 아니라 메뉴 경로로 세지 않는다). 대응표 `MD-TUT-005`.
- **웹**: `build_guide.py` 는 [해 보기] 링크를 지운다(웹에서는 실행할 앱이 없다).

### 11.2 2묶음 07·08·09 (2026-11-20)

| 편 | 단계(메뉴 경로) | 결과물 | 짝 시나리오 |
|---|---|---|---|
| 07-tut-import 받은 한글·Word 문서를 가져와 고치기 | 준비 + 5단계(열기·바꾸기·바꾸기·저장·열기 — [해 보기] 5개) | 고친 `받은 보고.md`, Word 에서 가져온 `받은 보고 (2).md` | `tut-07-import`(MD-TUT-006) |
| 08-tut-template 매주 쓰는 보고를 템플릿으로 | 준비 + 5단계(템플릿 창·저장·템플릿 창·저장 — 4개) | 내 템플릿 「우리 팀 주간 보고」, 오늘 날짜가 든 `우리 팀 주간 보고.md` | `tut-08-template`(MD-TUT-007) |
| 09-tut-recover 실수했을 때 되살리기 | 준비 + 4단계(실행 취소·다시 실행·실행 취소·저장·실행 취소·저장 — 6개) | 지웠다 되살린 `주간 보고.md` | `tut-09-recover`(MD-TUT-008) |

- **07 연습 파일**: 직접 쓴 짧은 주간 업무 보고(ko·en)를 MDStudio 내보내기 엔진으로 `.docx`·`.hwpx` 로 만들었다(합 약 27KB). `.hwpx` 는 그대로 가져오면
  제목이 굵은 글자 문단(`**주간 업무 보고**`)으로만 나와서, 제목 문단 4개의 `styleIDRef` 만 한글 기본 스타일 「개요 1」「개요 2」로 바꿨다(한글에서 개요 스타일로
  제목을 쓴 문서처럼 — 가져오기는 스타일 이름 「개요 N」을 제목 수준으로 읽는다). 글머리 기호는 `•` 글자 문단 그대로 두어 2단계(`• ` → `- ` 모두 바꾸기)의 재료로 썼다.
  메타데이터는 제목·만든 시각뿐(개인 정보 없음).
- **가져오기 안정성**: 같은 바이트를 두 번 가져와 결과가 같은지 확인했고(.hwpx·.docx, ko·en 모두 같음 — 그림이 없어 결과는 입력 바이트만의 함수),
  시험 `ext::tutorials::tests::import_practice_files_convert_the_same_way_every_time` 으로 고정했다. 그래서 두 형식 모두 남겼다(docx 만으로 줄이지 않음).
- **07 [연습 파일 열기]**: 열 `.md` 가 없어 복사만 하고 폴더를 알림(`tutorial-copied`)으로 알린다. 열기 창 시작 폴더는 바꾸지 못한다(포크 `prompt_for_paths` 에 시작 폴더 인자가 없다) — 쪽 글이 폴더를 적는다.
- **07 바꾸기 단계**: 편집기 찾기 줄([모두 바꾸기])을 사람처럼 누르려고 포크 `component/src/input/search.rs` 에 시험 선택자 `search-replace-one`·`search-replace-all` 만 더했다(forks/CHANGES.md).
  첫 실행에서 바꿀 텍스트 칸에 앞 단계의 `- ` 가 남아 「- 애플리케이션」이 되는 것을 확인 → 3단계에 「Ctrl+A 를 누르고 입력」을 넣었다.
- **08 토큰**: 시나리오가 값을 확인할 수 있는 `{{날짜}}` 만 쓴다. 실행기에 확인 글 자리표시 `<today>`(지역 날짜 `%Y-%m-%d` — 토큰과 같은 형식)를 더했다(docs/92 2.4).
  템플릿 창 도구 줄 칩(`mdman-tpl-*` — id 와 같은 선택자)·[만들기](`mdman-tpl-create`)·이름 창 [확인](`md-name-ok`)에 시험 선택자를 더했다.
- **09 범위**: 복구 사본·세션 복원은 앱을 비정상 종료하고 다시 띄워야 확인되는데 시나리오 실행기에 그 동작이 없어(시간 대기 동작도 없음) 뺐다 — 쪽 끝에서 12-recovery 로 링크만 한다.
  대신 「저장한 뒤에도 실행 취소로 되살린다」를 시나리오로 확인해 넣었다. 실행 취소·다시 실행의 단축키는 포크 입력란 키맵이라 메뉴 표에 없어(설명서 단축키 시험이 볼 수 없다)
  `**편집 > 실행 취소**(Ctrl+Z)` 꼴 대신 「Ctrl+Z 를 눌러도 됩니다」 문장으로 적었다.
- **[해 보기] 허용 넓힘**(`ext::tutorials`): ① 창만 여는 명령 `TRY_DIALOGS = [file.open, file.new_from_template]` — 명령 자체는 쓰지 않고, 쓰는 일(가져온 `.md`·내 템플릿 파일)은
  사용자가 그 창에서 고르고 확인해야 일어난다. 대상이 지금 문서가 아니므로 「연습 폴더 안 문서」 대신 **그 편의 연습 파일을 받았을 때만**(`<연습 폴더>\<편>` 이 있을 때) 연다. 아니면 알림(`tutorial-try-no_practice`).
  ② `file.save` 는 내 템플릿 폴더 안 문서도 [확인]을 묻고 저장한다(`tutorial-try-save_template` — 08 의 템플릿 저장). 둘 다 MCP 허용 목록에는 넣지 않았다(시험이 막는다).
  시험 `ui_tests::tutorials::try_link_opens_windows_after_the_practice_files_and_saves_my_template`.
- **잇기**: 06 끝 「다음 따라하기」 → 07 → 08 → 09, 09 끝은 목록(02-tutorials)으로. 안내 쪽 표에 세 편을 더했다.
- **배포**: `tools/build/mdstudio-dist.ps1`·`mdstudio-msix.ps1` 는 `resources\tutorials` 를 폴더째 옮겨 그대로 둔다.

### 11.3 45-tut-claude 「Claude 로 MDStudio 조작하기」 (2026-11-20)

사용자 요청 「claude에서 우리 앱을 어떻게 조작할 수 있는지, 설정하는 방법과 샘플」. Claude Desktop·Claude Code 를 MCP 로 붙이는 설정과, 바로
따라 할 수 있는 예제 요청(프롬프트)과 결과.

- **번호·자리**: 「따라하기」 부(04~09)가 찼고 쪽 이름은 두 자리 번호 규칙(`\d\d-`, `build_guide.py`·`page_names_are_numbered_in_order_and_grouped`)이라
  `0A` 같은 자리는 없다. 기존 쪽 이름은 바꾸지 않으므로 **「AI와 확장」 부의 빈 번호 45**(`41-mcp` 옆)에 둔다 — 웹 주소 `45-tut-claude.html`,
  F1 목차에서는 「AI와 확장」 부(44-terminal 다음). 바깥 앱(Claude)이 있어야 해서 「주간 보고」 이야기 줄(04→09)에 끼우지 않는다.
  들어오는 길: `02-tutorials` 의 새 절 「AI 앱과 함께」, `41-mcp` 도입 문단·관련 페이지, 홈 배우기 카드(→ 02-tutorials). F1 문맥(설정 > MCP 의 F1 = `HelpMcp` → 41-mcp)은 그대로.
- **따라하기 규칙 넓힘**: `ext::tutorials::is_tutorial_page` = `NN-tut-*.md`(두 자리 아무 번호). 짝 시나리오(`tut-45-*`)·[해 보기]·연습 파일 링크가 다른 편과 같은 시험을 받는다.
  `TUTORIALS` 에 `45-tut-claude`. [해 보기] 창만 여는 명령 `TRY_DIALOGS` 에 **`app.settings`**(설정 창)를 더했다 — 창을 열 뿐이고 바꾸는 일은 사용자가 그 창에서 한다,
  그 편의 연습 파일을 받았을 때만(기존 규칙). 서버를 켜고 끄는 `tools.mcp_toggle` 은 넣지 않았다(쪽에도 굵은 메뉴 경로로 쓰지 않는다 — 「MCP 서버 켜기」 체크로 안내).
- **연습 파일**: `resources/tutorials/45-tut-claude/{ko,en}/` — `주간 보고.md`(요약·표·문제 `##다음 주 계획`(MD018)·할 일 목록·지울 「참고 메모」 절이 든 예제)와
  `양식/견적서.md`(사용자 정의 토큰 `{{고객}}`·`{{품목}}`·`{{수량}}`·`{{금액}}` + `{{날짜}}`; 영어 `forms/Quote.md`). 양식은 하위 폴더라 [연습 파일 열기]는 `주간 보고.md` 를 연다.
- **쪽 구성**: 할 수 있는 것 → 준비 → 1 MCP 서버 켜기(**도구 > 설정** → 「MCP」 → 「MCP 서버 켜기」·「쓰기 도구 허용」) → 2 연결(설정 창 「AI 앱 연결」의 **[복사]** —
  기본(스토어) 빌드에 있는 것만. Claude Desktop 은 `claude_desktop_config.json` 에 붙여넣고 완전히 다시 시작, Claude Code 는 복사한 `claude mcp add --scope user mdstudio -- …`
  실행 뒤 `claude mcp list`. zip 판에만 있는 [등록]은 쓰지 않는다) → 3 연결 확인(예제 표 1줄) → 4 예제 요청(표 7줄) → 5 견적서 내 템플릿(08 과 같은 템플릿 창 흐름) + 요청(표 1줄)
  → 안전하게 쓰기(확인 창·Ctrl+Z 한 번·사용자 정보 공유·토큰) → 다 했습니다. [해 보기] 4개(설정·열기·템플릿 창·저장).

| 예제 요청(ko) | Claude 가 보통 쓰는 도구 | 확인 창 | 시험이 확인한 결과 |
|---|---|---|---|
| 열린 문서 목록 | `list_documents` | 없음 | 주간 보고.md(active) |
| 요약·목차 | `read_document` → `get_outline` | 없음 | 문서 그대로 |
| 선택 문단 다듬기 | `get_selection` → `edit_document` | 있음 | 선택 문단 = get_selection, 바뀜 |
| 표 정렬 | `read_document` → `table`(format) | 있음 | 표 네 줄의 화면 폭이 같다 |
| 문제 고치기 | `get_problems` → `auto_fix` | 있음 | MD018 fixable → `## 다음 주 계획` |
| 열 블록 선택 | `read_document` → `select`(block) | 없음 | 세 줄 `- `, 편집기 캐럿 셋 |
| 절 끝까지 지우기 | `read_document` → `delete_range` | 있음 | 절 사라짐, Ctrl+Z 한 번에 되돌림 |
| PDF 내보내기 | `get_context` → `export`(pdf) | 있음 | 연습 폴더에 `%PDF` 파일 |
| 견적서 템플릿 | `list_library` → `new_from_template`(values) | 있음 | tokens = 고객·금액·수량·품목, 새 탭에 값·오늘 날짜, `{{` 없음 |

- **검증**: ① 짝 시나리오 `tut-45-claude`(MD-TUT-009) — 설정 창 MCP 범주 클릭 → 「MCP 서버 켜기」(서버 켜짐 = `tools.mcp_toggle` 체크)·「쓰기 도구 허용」 →
  [복사] 둘(클립보드: `"mcpServers"`·`"mdstudio"`·`--keyring-only` / `claude mcp add --scope user mdstudio --`·`--verify-server`) → Enter([확인]) → 5단계 전부. 시작 설정 `mcp.port = 0`
  (떠 있는 다른 MDStudio 의 7710 과 안 부딪치게), 토큰은 시험용 키 저장소 서비스(`MDStudio-uitest`). 체크 상자 둘에 시험 선택자 `mdset-mcp-on`·`mdset-mcp-write` 를 더했다.
  ② `ui_tests::tutorial_claude` — **실제 MCP 클라이언트처럼**: 앱 도구 처리기(`mcp_ui::install`, 켜진 서버와 같은 문서 사본·확인 창·앱 도구 통로)를 `DocServer` 로
  127.0.0.1 임의 포트에 열고(시험 토큰), reqwest 로 Streamable HTTP JSON-RPC(initialize → initialized → tools/list → tools/call, `Mcp-Session-Id`)를 보낸다 —
  Claude Desktop·Claude Code 가 다리(`MDStudio.MCP`, stdio ↔ 같은 HTTP)로 보내는 것과 같은 요청(다리 왕복 자체는 `crates/net/mcp-bridge/tests/bridge.rs`).
  확인 창은 기다리는 동안 시험이 [확인]. ko·en 연습 파일로 각각 돈다. 메시지 탭 기록(`scripts_ui::log`)도 본다.
  ③ 짝 검사 `check_page`: 쪽의 예제 표(둘째 칸 머리 「Claude 가 보통 쓰는 도구」/「Tools Claude usually uses」) 줄마다 백틱 도구 이름 차례 = 시험이 부른 차례,
  셋째 칸이 「확인 창」/「Confirmation」으로 시작 ⇔ 그 예제에서 확인 창이 떴다(ko·en). 표 요청 문장은 앱 문구가 아니라서 「」 대신 백틱(입력할 글자).
- **바깥 앱 단계의 근거**: modelcontextprotocol.io `docs/develop/connect-local-servers`(설정 파일 이름·Windows 위치 `%APPDATA%\Claude`·`mcpServers` 꼴·완전히 끄고 다시 시작),
  code.claude.com `docs/en/mcp`(`claude mcp add [options] <name> -- <command> [args...]`, `--scope user`, `claude mcp list`). Claude Desktop 의 메뉴 이름(Settings > Developer >
  Edit Config)은 출처에 있으나 앱이 확인할 수 없어 쪽에는 파일 이름·폴더만 썼다.
- **확인하지 못한 것**: 실제 Claude Desktop·Claude Code 로 붙여 본 것(설정 파일 붙여넣기·`claude mcp list` 출력·Claude 의 도구 선택·Claude 쪽 허락 창), PowerShell 에서
  복사한 명령의 `--` 처리(npm 판 `claude.ps1` 이 `--` 를 먹는지 — 공식 문서에 Windows 안내 없음), 스토어(MSIX) 판의 실행 별칭 경로로 Claude Desktop 이 다리를 띄우는지
  (docs/94 — 패키지 설치 시험 몫).

### 11.4 45-tut-agents 「AI 에이전트(Claude·Codex·Gemini CLI)로 MDStudio 조작하기」 (2026-11-20)

사용자 지시 「주요 3대 에이전트(claude, codex, gemini cli)의 지원을 넣자」. 11.3 의 편을 네 에이전트(Claude Desktop·Claude Code·Codex CLI·Gemini CLI)로 넓혔다.

- **이름 바꿈**: 방금 공개한 편이라 `45-tut-claude` → **`45-tut-agents`**(쪽 ko·en, 근거 `facts/45-tut-agents.toml`, 연습 파일 `resources/tutorials/45-tut-agents/`,
  짝 시나리오 `tut-45-agents.toml`(id `SC-TUT-45` 그대로), 시험 `ui_tests::tutorial_agents`, `TUTORIALS`, 링크(02-tutorials·41-mcp), coverage MD-TUT-009).
  웹 설명서는 `build_guide.py` 가 `guide/*.html` 을 모두 지우고 다시 쓰므로 옛 `45-tut-claude.html` 은 남지 않는다. 옛 연습 폴더(`MDStudio 따라하기\45-tut-claude`)를 받은 사용자의 폴더는 그대로 남는다(앱은 지우지 않는다).
- **앱**: 설정 > MCP 「AI 앱 연결」에 **Gemini CLI 줄**([복사] = `~/.gemini/settings.json` 조각, 선택자 `mdsys-mcp-copy-1`)을 더했다 — 줄 차례 Claude Desktop · Claude Code · Codex · Gemini CLI.
  Gemini 는 어느 빌드에도 [등록]이 없다([등록]·옛 등록 갱신은 패키지 밖 실행만 — 기존 규칙). Claude Code·Codex 명령의 경로는 역슬래시가 있으면 큰따옴표로
  (패키지 판 실행 별칭 `%LOCALAPPDATA%\Microsoft\WindowsApps\MDStudio.MCP.exe` 는 공백이 없어 예전에는 따옴표 없이 나가 Git Bash 에서 깨졌다).
  토큰 새로 만들기 확인 글(`mdsys-mcp-regen_confirm`)이 「Codex 는 토큰을 직접 넣는다」던 옛 설명을 고쳤다(모두 키 저장소).
- **공식 문서 대조**(조각 형식, 모두 기존 형식과 같아 형식 변경 없음): Claude Desktop modelcontextprotocol.io `connect-local-servers`, Claude Code code.claude.com `docs/en/mcp`,
  Codex learn.chatgpt.com `docs/extend/mcp?surface=cli`·`docs/config-file/config-reference.md`·developers.openai.com `codex/app/windows`(`%USERPROFILE%\.codex`),
  Gemini CLI geminicli.com `docs/tools/mcp-server/`·`docs/cli/trusted-folders/`·`docs/cli/headless/`. 근거 머리(`facts/45-tut-agents.toml`)와 `md_studio_mcp::connect` 머리에 URL.
  Gemini `trust`·Codex 승인 모드는 넣지 않는다(바깥 앱의 확인을 끄지 않는다 — 시험 `windows_alias_path_and_no_confirmation_bypass`).
- **쪽 구성**: 2단계를 에이전트별 절(`### Claude Desktop` / `### Claude Code` / `### Codex CLI` / `### Gemini CLI`)로. Codex = `config.toml` 끝에 붙임(같은 표가 있으면 지우고) → `codex mcp list`,
  Gemini = `settings.json` 의 `mcpServers` → `/mcp`, `trust` 를 넣지 않았다는 한 줄, 막히면에 폴더 신뢰(기능을 켰을 때만). 예제 표는 그대로 공통, 둘째 칸 머리
  「에이전트가 보통 쓰는 도구」/「Tools the agent usually uses」(짝 검사 `page_examples` 머리도 같이). 각 에이전트의 허락 화면은 Gemini 의 확인만 공식 문서로 확인돼
  그 한 줄만 쓰고, Claude·Codex 쪽 허락 화면은 쓰지 않았다.
- **검증**: 시나리오 `tut-45-agents` 가 [복사] 넷의 클립보드를 본다(Codex `[mcp_servers.mdstudio]`·`command = `·args 끝, Gemini `"mcpServers"`·`"mdstudio"`·`"--verify-server"`).
  `ui_tests::a6::mcp_connect_rows_render_masked` 가 [복사] 넷·Gemini [등록] 없음. 예제 실호출 시험(ko·en)은 그대로.
- **앱 안 AI 채팅 CLI 제공자**(`crates/core/ai/src/cli`): 공식 문서와 대조해 바꿀 것이 없었다 — Claude `-p`·`--output-format stream-json`+`--verbose`·`--include-partial-messages`·
  `--mcp-config`·`--strict-mcp-config`·`--allowedTools`·`--tools ""`·`--system-prompt-file`(code.claude.com `docs/en/cli-reference`), Codex `exec`·`-`(표준 입력)·
  `--skip-git-repo-check`·`--color never`·`-o`·`-c`(learn.chatgpt.com `docs/cli/reference`), `mcp_servers.<id>.env_vars`·`default_tools_approval_mode = "approve"`(config-reference — 주석의
  [추정]을 출처로 바꿈), Gemini `-p`·`--output-format stream-json` 사건 종류(headless). Gemini 종료 코드 41(인증)은 문서 목록(0·1·42·53)에 없으나 실행으로 본 값이고 0 이 아니면 모두 오류로 다룬다.
- **확인하지 못한 것**: 실제 Codex·Gemini CLI 로 붙여 본 것(실행 금지 — 공식 문서와 시험만), PowerShell 에서 npm 판 `claude.ps1`·`codex.ps1` 이 `--` 를 넘기는지(공식 문서에 없음),
  Gemini CLI 문서 머리의 안내 — 무료·Google One 사용자는 2026-06-18 부터 Antigravity CLI 로 바뀌었다 — 의 Antigravity CLI 설정 형식(이 편은 다루지 않는다).

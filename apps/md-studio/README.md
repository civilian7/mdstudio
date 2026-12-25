# MDStudio

## 소개

MDStudio 는 Windows 용 **Markdown 편집기**다. 왼쪽 소스 편집기에서 쓰고 오른쪽 미리보기에서 바로 본다. 미리보기는
웹뷰가 아니라 앱이 직접 그린다(GPUI 포크 + 네이티브 `TextView`). 문서는 사용자 PC 에만 있고, 개발·게시하는 쪽은
문서나 개인정보를 모으지 않는다(계정·통계·광고 식별자 없음 — `docs/95-mdstudio-privacy-draft.md`).
Delphi 로 만든 LumiMD 를 Rust 로 옮긴 것이며(ADR 0004), lumiStudio 의 세 번째 앱(SQLStudio·GenogramStudio·MDStudio)이다.

**배포**: Microsoft Store(MSIX) 첫 출시 준비 중, 1.0.0, 한국어 화면. 지원 하한 Windows 10 1809(64비트). 스토어 밖 zip 판도
같은 exe·같은 dist 폴더로 만든다(업데이트·데스크톱 통합은 실행 때 패키지 신원으로 고른다, docs/94 4.1절). **웹 소개 페이지**(소개·처리방침·약관)는 사이트 저장소에서 관리한다
(`E:\works\projects\fullbit.co.kr`, 주소 `https://fullbit.co.kr/products/mdstudio`, 사용 설명서는 그 아래 `/guide`).

### 할 수 있는 것

| 영역 | 내용 |
|---|---|
| 쓰기 | 소스 편집기(구문 색·접기·여러 커서·북마크·자동 완성·자동 수정 F7), 서식·표(표 편집 창·박스 표 맞추기)·그림·링크·기호·수식 삽입, 템플릿·스니펫 |
| 보기 | 편집기만 / 분할 / 미리보기만(F9), 목차·문제 도구 창, 큰 문서는 화면 둘레만 해석해 빠르게 연다, 수식·mermaid·graphviz 그림, 각주·콜아웃·약어·이모지·할 일 |
| 파일 | 여러 탭·세션 복원, 인코딩 판별(BOM·줄 끝 보존), 저장하지 않은 글 복구 사본(암호화), 바깥 변경 감시, TextBundle·TextPack(문서 + 그림 묶음), 탐색기·찾기·파일에서 바꾸기 |
| 내보내기 | PDF(글꼴 포함)·HTML(파일 하나)·Word(.docx, Pandoc 없이)·블로그용 인라인 HTML·순수 HTML·TextPack, 설정에서 켜면 Pandoc 경유 형식(odt·epub 등) |
| AI | 채팅·고른 글 편집. 제공자(Anthropic·OpenAI 호환·로컬 서버·설치된 CLI)와 키는 사용자가 설정하고, 키는 Windows 자격 증명 관리자에만 둔다 |
| 확장 | 자바스크립트 파일 하나로 만드는 플러그인(기본 플러그인 포함, 범위·권한을 앱이 막는다), MCP 서버(기본 꺼짐, `127.0.0.1` 전용·토큰)로 Claude Desktop 같은 AI 앱이 열린 문서를 읽고 고침 |
| 터미널 | 아래 도구 창의 내장 터미널(PowerShell·cmd·bash), 시작 폴더는 문서 폴더 |

### 특징

- **안정성 우선**: 어설픈 기능은 넣지 않는다. 깨진 입력(깊은 중첩·거대한 한 줄·악성 그림 문법)은 파싱 전 선형 검사로 원문 보기로 돌려 멈추지 않게 한다(`docs/93`).
- **보안**: OS 로 파일·링크를 넘기는 길은 `safe_open.rs` 관문 하나, 플러그인·MCP 는 허용 목록과 작업 폴더 범위, Pandoc 은 `--sandbox`, 실행 파일은 DLL 검색을 System32 로 좁히고 C 런타임을 정적으로 넣는다.
- **시험**: 시험 1,443개·시나리오 54개, 명령과 시험의 대응표(`tests/coverage.toml`, `docs/92`), 실제 .md 24만 개로 견고성 측정(`modules/export/tests/corpus.rs`).
- **같은 뼈대**: 셸·포크 에디터·테마·i18n·설정을 SQLStudio 와 나눠 쓴다(`lumi-shell`).

### 처음 읽는 사람을 위한 길

| 알고 싶은 것 | 문서 |
|---|---|
| 인계·구조 | `docs/83-mdstudio-handoff.md`, 이 파일 아래 구조·이식 현황 |
| 사용법 | 앱 안 설명서(F1, `resources/help/ko/`) |
| 시험 | `docs/92-mdstudio-test-plan.md`, 전체 회귀 `powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1` |
| 보안 점검·출시 전 점검 | `docs/93-mdstudio-security-review.md`, `docs/94-mdstudio-release-review.md` |
| 패키징(MSIX) | `apps/md-studio/packaging/README.md`, `tools/package/mdstudio-msix.ps1` |
| 개인정보 처리방침 | `docs/95-mdstudio-privacy-draft.md` |

빌드·실행: `cargo run -p md-studio [파일.md …]`, 릴리스 `cargo build --release -p md-studio -p lumi-mcp-bridge`(배포 모양은 `tools\build\mdstudio-dist.ps1` — 다리를 `MDStudio.MCP.exe` 로 이름 바꿔 exe 옆에 둔다).
명령줄 옵션: `--clean`(지난 세션을 되살리지 않음), `--mcp`, `--size 1024x768`(창 크기, 논리 픽셀), `--pos X,Y`(창 위치, 음수 가능), `--monitor N`(창을 둘 모니터, 1부터 —
`--pos` 가 없으면 그 모니터 가운데). 세 창 옵션은 **이번 실행에만** 적용하고 설정에 적지 않는다(스크린샷·시험용). 앞머리는 `--`·`-`·`/` 모두 받는다.

---

> **이 문서를 쓴 뒤 바뀐 것(2026-11-12~13, 상세는 `docs/82-progress-log.md`)** — 아래 본문은 쓴 때의 기록이라 고치지 않았다. 지금 앱과 다른 곳:
> - **메뉴 막대**: 파일·편집·검색·서식·보기·도구·창·도움말 여덟(삽입은 서식에, 이동은 검색에 합쳤고 AI 메뉴는 없다). 본문의 「삽입 >」·「이동 >」·「편집 > 표 ▸/줄 ▸/선택 ▸」·「도구 > 단축키 설정...」 경로는 옛 것이다.
> - **없앤 기능**: 클립아트, 목차 삽입·AI 목차, 수식 편집 창(`insert.math`·`math_ui`·`math_slots`), Mermaid 전용 편집 창과 종류별 삽입 메뉴(「다이어그램」 한 항목), 선택하여 붙여넣기 류·클립보드로 새 문서·CSV 를 표로 붙이기, 창 > 새 창에서 미리보기(읽기 전용 미러), 창 > 탭 그룹 ▸ 하위 메뉴(나누기 둘만), 대소문자 바꾸기 메뉴(명령 팔레트에만), 한영 자동 전환(→ 단축키 「한영 변환」 Ctrl+Alt+H), 기본 플러그인 Slack 보내기·GitHub 안건, **Git 기능 전부**(2026-11-13 사용자 결정: 아래 도구 창 「변경 내역」·「Git 변경」, 문서 영역 기록 비교, 탐색기 Git 표시·Git 문맥 항목, 거터 변경 줄 표시·「이 변경 되돌리기」, 블레임, 설정 「Git 경로」, MCP `get_history`·`get_blame`·`get_version` — 아래 본문의 Git·기록·블레임 이야기는 옛 것이다. 터미널에서 git 을 쓰는 것은 그대로).
> - **숨긴 기능(코드는 있음)**: 업데이트 확인·설치, 아래한글 .hwp 내보내기, 앱 안 Pandoc 내려받기, MCP 연결 조각 Gemini CLI·VS Code·Cursor, 문서 주소 복사(`lumimd://`).
> - **이름**: 「떠 있는 문맥 도구」 → 「미니 도구 모음」. 대화상자 버튼은 확인/취소/예/아니요.

Markdown 편집기. Delphi 원본 `E:\Works\PROJECTS\LumiMarkdownEditor`(LumiMD)를 Rust 로 옮긴다(ADR 0004).
별도 설계서 없이 **델파이 코드가 명세**다. SQLStudio 와 자원을 공유한다(`lumi-shell`, 포크 에디터, 테마, i18n, 설정).

실행: `cargo run -p md-studio [파일.md …]`

## 구조

| 위치 | 무엇 | 원본 |
|---|---|---|
| `modules/document` | 문서 상태(열기·저장·더티·인코딩 판별·BOM/줄 끝 보존·탭 펴기). 툴킷 독립, 시험 11개 | `LumiMD.Document.pas` |
| `src/tab.rs` | 문서 탭 = 문서 + 소스 편집기 + 미리보기 | `LumiMD.DocTab.pas` |
| `src/area.rs` | 탭 줄, 열기·저장·닫기·종료 확인, 최근 파일 | `LumiMD.MainForm.pas`(탭 관리) |
| `src/preview.rs` | 네이티브 미리보기(포크 `TextView`), 링크·그림 규칙 | `LumiMD.LivePreview.pas` 대체 |
| `src/prefs.rs` | 설정(`[document]` `[view]` `[files]`) | `LumiMD.Settings.pas` |

원본은 미리보기가 웹뷰(markdown-it + mermaid/KaTeX)지만 여기는 **웹뷰 금지** 방침이라 네이티브 `TextView` 다.
mermaid·KaTeX·graphviz 는 그대로는 안 되므로 별도 렌더러가 필요하다(이식 목록 참조).

## 이식 현황 (원본 유닛 기준)

완료(2026-11-03):
- 문서 코어·탭 영역·편집기+미리보기 분할·열기/저장/다른 이름으로/닫기·종료 확인·최근 파일 기록 (`Document`, `DocTab`, `MainForm` 탭 부분)
- 서식 명령 18개와 메뉴·도구 모음·원본 단축키 (`modules/document/src/format.rs`, `src/format_cmds.rs`; 원본 `SCMarkdownSource.ApplyFormat`)
  - 위쪽 도구 모음은 **기본 숨김**(2026-11-06 사용자 결정, `src/bands.rs`): 보기 > 도구 창 > 주 도구 모음으로 켜면 `[새 문서][열기][저장] | [실행 취소][다시 실행] ···· [보기 형태][AI]` 그대로(설정 `[layout] toolbar` 값이 이미 있으면 그 값). 보기 형태 세그먼트는 **문서 탭 줄 오른쪽 끝**(지금 그룹, `DocTabBar::trailing`), 새 문서·열기·저장은 **활동 바 빠른 동작**. 명령 찾기는 세 앱 공통 **Ctrl+K**(별칭 Ctrl+Shift+P)
- 마크다운 훑기: 제목·울타리·앞맺음·인용·밑줄식 제목 (`modules/document/src/scan.rs`; 원본 `MarkdownScan`) → 목차 도구 창 (`src/outline.rs`)
- 찾기/바꾸기/다음·이전 찾기, 표준 편집 메뉴 (`src/edit_cmds.rs`)
- 메뉴·문맥 메뉴·도구 모음 항목은 지금 문맥에서 쓸 수 없으면 흐려진다(2026-11-07, `src/menu_ctx.rs`): 문서 없음·미리보기만(편집기 명령)·읽기 전용(글을 고치는 명령)·고른 글 없음(잘라내기·고른 글 AI)·캐럿이 표/링크 밖(표 명령·링크 따라가기)·실행 취소 기록·북마크·탭 수·나뉨·git 저장소 밖(문서 기록). 시험 `ui_tests/menu_enabled.rs`
- 탐색기 도구 창: 폴더 열기·지연 펼치기·두 번 눌러 열기 (`src/explorer.rs`, 공용 `lumi-filetree`)

- 내보내기·가져오기·인쇄(묶음 D, `modules/export` = `md-studio-export`, `src/export.rs`·`src/export/`; 발표(SlideShow·Slides)는 2026-11-06 제거):
  - 파일 > 내보내기... 창(`ExportForm`): PDF·HTML·아래한글(.hwp·.hwpx)·Word(.docx, 늘)·Pandoc(설치돼 있을 때만)·인라인 스타일 HTML·순수 HTML 을 한 목록에서, 붙여넣기 갈래는 결과를 네이티브 `TextView`(HTML)로 먼저 보여 준 뒤 복사/HTML 저장. 갈래별 명령은 명령 팔레트로(파일 > 다른 형식으로 내보내기 ▸ 는 2026-11-06 뺌)
  - HTML 파일(`ExportController` + `exportHtml.ts` file 갈래): markdown-rs(미리보기와 같은 파서·GFM·앞맺음·수식) + 원본 `FILE_CSS`, GFM 태그 거르기, 문서 폴더 그림은 `data:` 로 담아 파일 하나
  - 인라인 스타일 HTML(`exportHtml.ts` naver 갈래): 제목 = 큰 `<p>`(네이버 눈금 크기), 런마다 서식 전부 적기, 코드 4500자 덩이, 그림 자리 표시자, 목록 펴기 — 원본 규칙을 mdast 에서 곧장. 클립보드는 CF_HTML + 글자 판(`ClipboardHtml`, Windows Win32), 편집 > 서식 있는 HTML로 복사
  - HTML → 마크다운 붙여넣기(`HtmlToMarkdown`·`Plugin.Html2Md`·`HtmlScan`): `htmd`(turndown 계열) + 원본 규칙(취소선 `~~`, style 굵게·기울임, 빈 span 표시 없음, 체크 상자), **붙여넣기 명령(편집 > 서식 있는 텍스트를 마크다운으로 붙여넣기, Ctrl+Alt+V)과 「서식 있는 HTML로 복사」는 제거(2026-11-12 사용자 결정 — 「선택하여 붙여넣기 ▸」를 없애고 코드 블록으로 붙여넣기 하나만 편집 메뉴에 바로 둔다)**. 같은 날 파일 > 클립보드로 새 문서도 제거. 변환기는 웹 문서 열기(`article`)와 스크립트 `lumimd.markdown.import` 가 쓴다
  - PDF: 웹뷰 인쇄 대신 직접 배치 + `krilla`(글꼴 부분 집합·ToUnicode, 링크 주석, 쪽 번호, 로컬 그림, 표·인용·목록·코드). 평가: printpdf 는 HTML 배치 엔진을 끌고 오고, Typst 는 컴파일러 전체(수십 MB), pdf-writer 직접은 CID·부분 집합을 손으로 — krilla 가 가장 현실적
  - 인쇄(`mdcPrint`): PDF 를 임시 폴더에 지어 기본 PDF 뷰어로 연다(뷰어의 인쇄 사용). 직접 인쇄 대화상자는 없음
  - HWPX(`HwpExport`·`HwpDoc`): 원본 엔진 sc_rhwp.dll(rhwp, MIT)을 링크하지 않고 그 엔진이 지은 빈 문서 틀(`modules/export/src/hwpx_template/`)에 글자·문단 모양과 본문을 직접 짓는다(zip + OWPML). 원본보다 나은 점: 문장 가운데 굵게·기울임·링크 색이 산다. rhwp 를 그대로 의존으로 쓰는 안은 의존 약 200개·`[patch]` 필요로 제외. 확인: rhwp 가 다시 읽어 쪽·글·렌더가 맞음(`examples/check_hwpx.py`). **한글 프로그램으로 열어 본 확인은 못 함**
  - Word(.docx, 2026-11-06 사용자 지적 「내보내기에 .docx 가 없다」, `modules/export/src/docx.rs`): Pandoc 없이 zip + WordprocessingML 을 직접 짓는다(docx-rs 등은 잠금에 없고 쓰는 요소가 적어 직접이 가볍다). 제목 1~6 = 내장 스타일 `Heading1…`(이름 `heading N`, 한국어 Word 「제목 N」)·`outlineLvl`, 맑은 고딕 11pt(eastAsia·ko-KR)·A4 여백 20mm, 굵게·기울임·취소선·인라인 코드(Consolas/D2Coding + 음영)·하이퍼링크 관계, 글머리표·번호 목록(`numbering.xml`, 목록마다 시작 번호)·할 일 ☐/☑, 인용(왼쪽 선·들여쓰기), 코드 블록, 표(머리글 행 굵게·반복·테두리·열 정렬), 가로줄, 문서 폴더 안 PNG·JPEG·GIF·BMP 그림(`word/media/`, 원 비율로 본문·칸 폭 안), 수식은 RaTeX PNG 그림(설정이 TeX 면 원문), 진짜 Word 각주(`footnotes.xml`). 명령 `file.export_docx`(팔레트), MCP `export` 의 `docx` 도 이 길. 시험: 부품·XML 정형성·스키마 차례·`docx_to_markdown` 왕복. **Word·LibreOffice 로 열어 본 확인은 못 함**
  - Pandoc(`Pandoc`): `gfm+tex_math_dollars`·`--resource-path`·`.part` 뒤 바꿔 끼우기·2분 한도, 설치돼 있을 때만(이 PC 에는 없어 실제 실행 시험은 건너뜀)
  - URL에서 열기(`WebArticle`): `lumi-rest`(NetGuard: 그 호스트·등록 도메인만, 사설 IP 차단) + `dom_smoothie`(Readability 이식)로 본문 → 마크다운 새 탭, 마크다운·글 파일은 그대로
  - 시험: `cargo test -p md-studio-export` 35개(원본 규칙 대조, PDF·HWPX 실제 생성). 하지 않은 것: `Kordoc`(외부 Node 도구 kordoc 호출 — 평가만: Pandoc 처럼 설치 시 선택 경로로 붙일 수 있으나 이번엔 안 함), .hwp(바이너리), HWPX 그림·수식 개체, 수식 렌더(묶음 B 몫, 지금은 TeX 원문), 발표 창 실제 화면 확인

- 삽입 메뉴(묶음 B, 순수 규칙 `modules/insert` = `md-studio-insert`, 화면 `src/insert.rs`·`src/insert/`):
  - 표(`TableEdit`·`TableText`·`TableForm` 일부·`EditActions` 표 명령·`SCMarkdownSource.InsertTable`·`PastedBlockAtCaret`): 삽입 > 표 삽입...(10×10 격자 고르기), 편집 > 표 ▸ 표 편집...(칸 입력란 격자, 초점 칸 기준 행·열 넣기/지우기, 열 정렬, HTML 표로)·표 맞추기·표 압축(한글 두 칸·`\|`·역슬래시 규칙)·탭 구분 텍스트로 복사·CSV를 표로 붙여넣기(구분자 짐작)·HTML 표로 바꾸기(확인)(2026-11-06 메뉴 정리: 편집 > 표 ▸ 에는 표 편집·표 맞추기·HTML 표로만, 압축·TSV 복사·CSV 붙여넣기는 편집기 문맥 메뉴, 행·열 넣기·박스 표 맞추기는 표 편집 창·단축키·명령 팔레트). Ctrl+V 에 탭 표 글(코드 블록 밖)이면 파이프 표로. 원본 사례 뭉치 `tabletext.json`·`tablerw.json` 그대로 통과
  - 박스 표 맞추기(COMPONENT `TextEditor.BoxTable` `SCAlignBoxTable`·`SCExpandTabs` 전부: 묶음·벽 판정·차선·이어짐 자리·나란한 칸·둘러싼 틀·뚜껑 닫기): 고른 줄 또는 캐럿의 코드 블록, 탭 먼저 펴기
  - 그림(`ImagePaste`·`InsertImageFile`·`ImageForm` 일부): 삽입 > 그림 삽입...(Ctrl+Shift+G, 파일 → 대체 텍스트 → `<문서>.assets/<문서>_0001.확장자` 복사, 캐럿이 그림 위면 대체·주소·제목 고치기), 그림 붙여넣기 = Ctrl+V(글 없이 그림만 있을 때, 메뉴 항목은 2026-11-06 뺌 — 명령 팔레트). 덮어쓰지 않는 새 파일 만들기·가장 큰 번호 다음·저장 안 한 문서 거절
  - 클립아트(`Clipart`·`ClipartForm`): **제거(2026-11-12 사용자 결정 — 기능이 아니라 그림 자료를 대기가 어렵다)**. 명령·창·배포 SVG 130개·MCP `insert_clipart`·`list_library` 의 clipart 를 모두 지웠다
  - 링크(`LinkScan`·`LinkResolve` 일부·`LinkForm`): 삽입 > 링크 편집...(캐럿의 `[글](주소 "제목")` 칸 셋, 없으면 새 링크), 도구 > 깨진 링크·그림 찾기(2026-11-06 삽입에서 옮김, 문서 폴더 기준 로컬 대상만, 목록 → 그 줄로). 문서 링크 뽑기는 원본 `linkscan.json` 21건 통과(앱에서는 아직 안 씀 — 그래프·Ctrl+클릭 몫)
  - 기호(`InsertSymbol` + COMPONENT `SCSymbols`·`SCSymbolDialog`): 원본 `Symbols.json`(673자, 13갈래) 실행 파일에 포함, 최근 쓴 것(`[insert] recent_symbols`, 40개)·전체·갈래, 담기 칸, Ctrl+.
  - 수식(`InsertMath`·`CaretContext.MdFindInlineMath`·`MathContextAtCaret`): Ctrl+Alt+M, 캐럿이 `$…$`·`$$…$$` 위면 고치기, LaTeX 글 직접 입력(원본 MathLive 편집기·KaTeX 그림은 웹뷰라 없음)
  - 시험: `cargo test -p md-studio-insert` 단위 24 + 원본 사례 뭉치 3벌. 화면 시험은 없음
  - 하지 않은 것: 미리보기 수식·mermaid·graphviz 렌더(`MathImage`·`HtmlMath`·`LiveSvg`·`LiveScan` — 평가: 순수 Rust 로 할 수 있는 길은 LaTeX → Typst(`mitex`) → `typst` 컴파일러 → SVG/PNG(resvg)인데 의존이 크고(수십 MB 추정, 측정 안 함) mermaid 는 네이티브 구현이 마땅치 않아 보류), HTML 표 편집(`TableHtml`: 병합·폭), 실시간 표 편집 툴바(`LiveTable`), 그림 자르기(`CropImage`), 웹 그림 내려받기(`WebImages`), 끌어 놓기 그림, 임베드·유튜브(`Embed`·`Plugin.Youtube`), 주소로 열기 창의 기록(`UrlForm`), 링크 색인(`LinkIndex`)

- 편집·탐색 명령(묶음 A, `modules/editing` = `md-studio-editing` 툴킷 독립·시험 34개, `src/editing/`):
  - 이동 메뉴: 줄로 이동 Ctrl+G(`GotoLine`: 지금 줄을 채워 열고 숫자가 아니면 조용히 닫음), 마지막 편집 자리로 Ctrl+Shift+Q(`GoToLastEdit`, 편집기별 마지막 Change 자리, 세션만), 다음/이전 제목 Alt+PageDown/PageUp(`GoToHeading`: 캐럿 줄 자신은 이전이 아님, 돌지 않음)
  - 북마크(`Bookmark*`): 설정/해제 Ctrl+F2(비어 있는 가장 작은 번호 1~9, 다 차면 알림), 다음/이전 F2/Shift+F2, Ctrl+1~9 이동·Ctrl+Shift+1~9 지정(편집기 문맥 메뉴 북마크 ▸ 지정/이동 ▸, 메뉴 막대에서는 2026-11-06 뺌), 모두 지우기, 거터 북마크 칸 누르기. 세션 사이 저장은 안 함
  - 편집기 영역별 문맥 메뉴(2026-11-06, `src/editor_region_menu.rs`): 본체는 위 편집기 메뉴 그대로, 거터 줄 번호·북마크 칸 = 이 줄 북마크·다음/이전·모두 지우기 | 이 줄로 이동·선택·복사 | 줄 번호, 접기 칸 = 이 구역 접기/펼치기 | 모두 접기/펼치기·제목 수준까지 ▸ | 접기 여백, 변경 표시 칸 = 이 줄 북마크 | 문서 기록 | 변경 줄·블레임 표시, 미니맵 = 여기로 이동 | 맨 위·맨 아래 | 미니맵, 세로 스크롤바 = 여기로 스크롤 | 맨 위·맨 아래 | 한 쪽 위·아래, 가로 스크롤바 = 여기로 스크롤 | 맨 왼쪽·맨 오른쪽. 판정은 포크 `EditorState::region_at`, 거기서 오른쪽 클릭은 캐럿·선택을 옮기지 않음(`set_region_context_menus`). 나눈 편집기·새 창 편집기도 같음(새 창 본체는 편집기 자체 메뉴). 시험 `ui_tests/region_menu.rs`
  - 미니맵 닫기 단추(2026-11-07, 포크 `minimap_close.rs` + `cmd_gaps::setup_editor`): 미니맵 띠 오른쪽 위 × (평소 흐리게, 띠 위에 마우스가 오면 또렷하게, 툴팁 「미니맵 닫기」), 누르면 `view.minimap`과 같은 길로 끔(`[display] minimap = false`). 나눈 칸·새 창 편집기도 같음, 오른쪽 누르기는 미니맵 영역 메뉴 그대로. 시험 `ui_tests/minimap_close.rs`
  - 편집 > 코드에서 붙여넣기 Ctrl+Shift+V(`PasteAsCode` + `CodeLang` 언어 어림 이식, 본문에 백틱 줄이 있으면 더 긴 울타리 — 원본 보강), 자동 완성 Ctrl+Space(`SourceCompletion` 일부: ``` 뒤 울타리 언어·특수 이름, `[[#` 문서 안 제목)
  - 도구 메뉴: 목차 삽입(`Toc`)은 **제거(2026-11-12 사용자 결정 — 넣은 목차는 제목을 고치면 낡고, 편집 중 탐색은 목차 도구 창이 한다. 앵커 슬러그 규칙만 남아 제목 번호가 쓴다)**, 제목 번호(`Numbering` 서식 8종·걷어내기·점 없는 번호 판정·앵커 링크 따라 고치기), 자동 교정 F7(`AutoFix`: 원본은 markdownlint 결과를 받았으나 린터가 없어 고칠 수 있는 8규칙 MD009/010/011/012/018/019/023/040 을 직접 찾음, 울타리 안은 건드리지 않음 — 원본과 다름), 박스 트리 맞추기(`BoxTree`, ```boxtree 블록, `[editing] box_tree_style = line|ascii`), 문서 정보(`DocStats`, HTML 표 대신 대화상자)
  - 보기 > 접기 ▸ 접기/펼치기 Ctrl+Alt+←/→·모두·제목 1~6까지(`ApplyFold`·`SCMdScanFoldRanges` 이식): 구간은 원본 규칙으로 고르고 실제 접기는 편집기의 구문 트리 접기 후보(같은 시작 줄)를 토글 — 끝 줄이 원본과 조금 다를 수 있고 표는 시작 줄이 달라 안 접힐 수 있음
  - 상태 표시줄 왼쪽: 줄:열 · 글자 · 단어 · 읽는 시간(`SCMdScanStats`, 본문 기준). 셸 상태 표시줄은 기본 숨김(보기 > 상태 표시줄)
  - 못 한 것(박스 표 맞추기 `AlignBoxTable`은 묶음 B 가 옮김): 괘선 그리기 모드(`ToggleBoxDrawMode`), 기호 넣기(`InsertSymbol`, 삽입 묶음), 편집기 분할(`mdcSplitEditor*`, tab.rs 렌더 변경 필요), 표·그림·문제·링크 목차 종류(`Outline`·`OutlinePanes`·`OutlineController`), `QuickPick`·`PickScore`, `CodeFormat`(JSON/XML 정리), `CaretContext`·`ContentFence`·`BibleRef`·`FrontMatter`·`BlockMap`·`BlockRef`·`ScopeText`·`EditorLayout`, 자동 완성의 블록 아이디·기호·문법 조각 목록(→ 위 항목 대부분은 아래 묶음 G 가 옮김). 화면 동작은 메뉴 노출·로직 시험까지만 확인(Ctrl 조합 실제 입력 확인 안 함)

- 파일·세션·이력(묶음 C, 순수 규칙 `modules/files` = `md-studio-files` 시험 27개 + `modules/document/src/stamp.rs`, 화면 `src/explorer.rs`·`src/area/files.rs`·`src/tab_files.rs`·`src/tab_menu.rs`·`src/find_panel.rs`·`src/history_panel.rs`·`src/git_gutter.rs`·`src/templates_ui.rs`·`src/compose_cmd.rs`·`src/single_app.rs`·`src/welcome.rs`·`src/name_dialog.rs`):
  - 탐색기 완성(`ExplorerTree`·`ExplorerFrame`·`ExplorerFolderPopup`·`ShellUtils` 일부): 문맥 메뉴(새 파일/폴더 — 고른 폴더에, 열기 Enter, 이름 바꾸기 F2 — 대소문자만 바꾸기 허용, 휴지통 Delete — `trash`·확인, 경로 복사, 파일 탐색기에서 보기, 새로 고침, 숨김 파일, 폴더 닫기), 거르기 칸, ↑↓ 고르기, 끌어 놓아 옮기기(자기 아래로 금지), 이름 바꾸기·옮기기 뒤 열린 탭·최근 파일 경로 따라감, 지우면 수정 안 한 탭 닫기, 펼친 폴더만 `notify` 감시(300 ms), 펼침 상태 저장 `[workspace] expanded`. 뿌리는 바꾸지 않음
  - 바깥 변경(`FileWatch`): 1.5초마다 배경에서 표식(시각·크기)을 읽어 견주고 다시 확인, 사라진 파일은 표식만·알림, 고친 것 없으면 조용히 다시 읽기, 있으면 `[workspace] external_change = ask|reload|ignore`, 배경 탭은 깃발 → 고를 때 묻기, 대화상자 떠 있으면 건너뜀, 「그대로 두기」도 표식을 옮김
  - 탭(`DocTab`·`SavableTab`·`DocWindow` 일부): 세션 복원(탭·캐럿·고정·고른 탭·탐색기 폴더·펼침, 데이터 폴더 `session.json`, 늘 켬 — 설정 칸 없음, `--clean` 만 건너뜀(2026-11-06), 예전 설정의 `[workspace] restore_session` 은 읽고 무시), 자동 저장(`[workspace] autosave_secs`, 0 = 끔, 바깥에서 바뀐 파일은 덮지 않음), 탭 문맥 메뉴(닫기·다른/오른쪽/저장한/모두 닫기·탭 고정·경로 복사·탐색기에서 보기 — 고정 탭은 여러 탭 닫기에서 빠짐), 모두 저장(키 없음 — Ctrl+Alt+S 는 설정), 파일 > 최근 파일 ▸ 10칸·비우기(없는 파일은 빼고 알림)
  - 아래 도크 찾기(`BottomDock`·`FindInFilesFrame`·`FindFileFrame`·`FindInDocFrame`·`FindResultList` 일부): [내용 | 파일 이름 | 이 문서], 대소문자·낱말·정규식, 포함 마스크, `lumi-filesearch`(탐색기 폴더, 없으면 문서 폴더), 결과 누르면 그 줄로 가서 일치 고르기, Ctrl+Shift+F·Ctrl+Alt+F(고른 글로 채움). 결과 목록의 바꾸기·접기·정렬은 없음
  - 기록(`History`·`HistoryController`·`HistoryPanel`·`HistoryCompare`): git 파일 이력 200개(`lumi-git`, 「커밋하지 않은 변경」 줄), 고른 판(왼쪽) ↔ 지금 글(오른쪽) 원문 두 칸 나란히 줄 비교(`similar`, 파일 열 때와 같은 LF·탭 펴기), 구간 되돌리기·판으로 되돌리기(편집기 글만 바꿈 → 실행 취소 가능). 「더 보기」·스테이징·커밋 없음, 날짜는 UTC 기준. 2026-11-06: 미리보기 비교·두 칸에서 바로 고치기·통합 줄 비교 제거, 목록이 없으면 분할 없이 빈 상태 하나, 메뉴 막대 `파일 > 문서 기록` 뺌(보기 > 도구 창 > 기록)
  - 거터 변경 줄(`GitLines`·`GitLinesController`·`GitGutter`): HEAD 와 견준 더한(+)·고친(·)·지운 자리(−)를 거터 단추 칸 아이콘으로(원본의 색 막대 층이 포크에 없음), 누르면 기록 창. 지금 탭만, HEAD 10초마다 다시 읽음
  - 작업 영역(`Workspace`·`WorkspaceForm`): **제거됨(2026-11-06, 사용자 결정)** — 세션 복원만 남김. 예전 설정 폴더의 `workspaces.json` 은 지우지 않고 읽지도 않음
  - 서식(`Templates`·`TemplateForm`): 파일 > 서식으로 새 문서(Ctrl+Shift+N, 원본 키)·편집 > 조각 끼우기 — 배포본(원본 `data/templates`·`snippets` 194개 사본 `resources/`) + 사용자 폴더 겹쳐 읽기, `<!-- lumi: -->` 블록, `{{커서}}` 등 토큰은 `md_studio_files::tokens::expand`. 관리 창(`TemplateManagerForm`)·숨기기는 없음(내 서식 폴더 열기만)
  - 고른 글을 새 문서로(`NoteCompose`): 첫 제목·첫 줄로 이름 뽑기, 같은 이름이면 다시 묻기, `[[이름]]` 링크로 바꾸기
  - 묶음 문서(`TextBundle`): `.textbundle` 폴더·`.textpack` zip 열기(안전한 항목 이름·크기 한도, 데이터 폴더 작업 사본, 7일 지난 사본 치우기)·저장하면 다시 묶기·info.json 남의 키 보존, 탭·세션·최근 목록은 묶음 경로. 바깥 변경 감시는 작업 사본만 봄
  - 단일 실행(`SingleInstance`): 데이터 폴더 잠금 + 루프백 토큰으로 둘째 실행의 파일을 첫째에 넘김(`[workspace] single_instance`, 디버그 빌드는 기본 끔 — `MDSTUDIO_SINGLE_INSTANCE`), 넘기지 못하면 묻지 않고 따로 뜸
  - 안내판(`WelcomeBoard`): 문서가 없을 때 명령·단축키 안내, 끌어다 놓기로 열기(폴더는 탐색기에)
  - 시험: `cargo test -p md-studio-files`(27)·`-p md-studio-document`(stamp 1 추가). 화면은 실행해 탐색기 문맥 메뉴·세션 복원·기록 목록 캡처로 확인(그 밖 대화상자·찾기 결과·묶음 저장은 화면 확인 안 함)
  - 못 한 것: 편집 그룹 나누기(`GroupTree`·`GroupSplitBar` — 탭 영역을 그룹 여럿으로 바꿔야 함 → 묶음 J 가 함), `ShareTargets`, `DialogSize`(대화상자 크기 기억), `Uri`(lumimd: 주소), `Paths` 대부분, 서식 관리 창, 원본 이력의 「더 보기」(→ 묶음 J 가 함), 설정 화면에 묶음 C 칸

- 설정·도움말·AI·MCP·스크립트·업데이트(묶음 E, 순수 규칙 `modules/ai`·`modules/scripts`·`modules/mcp`, 화면 `src/ext.rs` 아래 `settings_ui`·`help`·`keymap_file`·`ai_ui`·`scripts_ui`·`mcp_ui`·`update_ui`):
  - 설정 대화상자(`Settings.Ui` 일부): 도구 > 설정...(`app.settings`, 셸 `set_settings_opener`) 쪽 여섯 — 일반(사용자 정보 이름·소속·이메일 — 서식 토큰·MCP `get_user_info` 용, UI·편집기 글꼴 크기), 문서(BOM·줄 끝·탭 폭 + 묶음 C 의 자동 저장·바깥 변경 — 세션 복원 칸은 2026-11-06 없앰, 늘 켬), 보기(미리보기·자동 줄 바꿈), AI(제공자·주소·모델·최대 토큰, API 키는 OS 키 저장소 `MDStudio`/`ai:*`, [키 저장]), MCP, 업데이트. 바로 저장·틀린 칸은 오류. 설정 키 `[user]`·`[ai]`·`[mcp]`·`[scripts]`·`[update]`(`src/ext_prefs.rs`). 원본 창의 나머지 칸(색·구문 강조·린트·프록시·인쇄·Git 경로 …)은 없음
  - 단축키(`Shortcuts`): 셸 재정의 엔진으로 설정 폴더 `keymap.toml` 을 시작할 때 읽어 검사·적용, 단축키 파일 열기·다시 읽기(2026-11-06부터 명령 팔레트만). **단축키 설정 창(목록·녹화)은 없음**(SQLStudio 창은 앱 안 코드라 공용화가 먼저)
  - 사용 설명서(`HelpForm`·`ManualInventory`): 도움말 > 사용 설명서(F1) — 목차 + 포크 `TextView`, 쪽 사이 링크, MDStudio 기능으로 새로 쓴 한국어 9쪽(`resources/help/ko`), 영어 쪽 없음. 정보 대화상자는 셸 `lumi_shell::about` 그대로(`AboutForm`·`Product`·`Account`·`AccountPopup` 의 제품 등록·계정은 옮기지 않음)
  - 상용구(`Phrases`·`PhraseForm`)·사용자 정보 넣기 ▸: **제거됨(2026-11-06 사용자 결정)**. 설정의 사용자 정보(`[user]`)는 서식 토큰 `{{작성자}}`·`{{소속}}`·`{{이메일}}`과 MCP `get_user_info`가 쓰므로 남김. 예전 `phrases.toml` 은 읽지 않고 지우지도 않는다
  - AI(`AiChat`·`AiServer` 의 앱 안 호출 부분): `lumi-ai` 제공자(Anthropic·OpenAI 호환), AI 메뉴 — 고른 글 요약·영어/한국어 번역·문체 다듬기·쉽게 쓰기·제목 추천·구조 정리 → 스트리밍 미리 보기 → [넣기]만 적용(그 사이 문서가 바뀌면 거절, Ctrl+Z 한 번), 오른쪽 도크 AI 채팅(대화 이어 가기, '지금 문서 보내기'를 켰을 때만 문서·고른 글을 자료 꼬리표로 보냄, 답 [넣기]·[복사]·중지·새 대화). 프롬프트·답 다듬기는 `md-studio-ai`(시험 8). 확인: 가짜 OpenAI 서버로 채팅·편집 미리 보기·넣기 화면 확인. **실제 Anthropic/OpenAI/Ollama 호출은 안 함**(키 없음).
    - 묶음 H: **대화 저장·목록**(원본 `SCAIChatHistory`: 채팅 [저장]·[대화 목록] → 열기·삭제, 대화 하나 = `<설정 폴더>/ai-chats/<id>.json`(판 1·원자적 쓰기), 질문·답·붙인 자료 **이름만**(문서 본문 저장 안 함), 저장한 대화는 답이 끝날 때마다 이어 저장, 200개 유지, `md_studio_ai::history` 시험 1), **작업별 모델**(설정 > AI 「편집 작업 모델」·「채팅 모델」, 비면 기본 모델). 안 한 것: 제공자 여러 개 동시 등록(SQLStudio 프리셋 방식 — 설정 창의 제공자 전환 시 칸 다시 채우기가 필요해 미룸), **에이전트 모드**(평가: `lumi_mcp::agent`는 DB 데이터 소스 범위·읽기 도구 9개에 묶여 있어 그대로 못 씀 — `md-studio-mcp` 에 세션 토큰·읽기 도구 범위를 따로 짓고 `lumi_ai::cli` 주입을 붙여야 함, 미구현), AI 로 구조 개선·목차 생성·링크 제안 전용 명령(구조 정리는 1차의 AI 메뉴, 목차·번호는 비AI 명령), `AiServer` 로컬 서버 전용 설정 화면(지금은 OpenAI 호환 주소 칸으로 Ollama 등 연결)
    - 묶음 M(2026-11-03): **제공자 여러 개 등록·프리셋**(`md_studio_ai::preset`, 화면 `src/ai_providers.rs`): Anthropic·OpenAI·Gemini·Meta Muse·Ollama/OpenAI 호환·Claude Code CLI·Codex CLI 7개, 프리셋마다 주소·모델·effort(`[ai.endpoints.<프리셋>]`)와 키(키 저장소 `ai:<프리셋>`, 예전 `ai:anthropic`·`ai:openai_compatible` 그대로), 기본 하나 + 작업별 (프리셋, 모델)(`[ai.tasks.edit]`·`[ai.tasks.chat]`), 예전 `provider`·`model`·`edit_model`·`chat_model` 칸은 그대로 읽고 기본을 바꿀 때 옮긴다(시험 7). 설정 > AI 쪽 = 등록 목록(키 등록됨/없음/키 없이 사용/설치됨/설치 안 됨, 기본 배지) → 고른 프리셋의 주소·모델·effort·[키 저장]·[기본으로 쓰기]·[연결 시험](짧은 요청 하나, 문서 글 안 보냄)·작업별 모델·공통 한도(최대 토큰·에이전트 글자 한도·CLI 시간 제한), 키처럼 보이는 글을 모델·주소 칸에 넣으면 저장 안 함. 채팅 머리 빠른 전환 드롭다운(키 없는 HTTP·설치 안 된 CLI 는 흐림, 작업 지정이 있으면 `•`·툴팁). CLI 는 `lumi_ai::cli`(감지·`claude -p`/`codex exec`, 처음 보낼 때 전송 고지 — 처음 초점 [취소], Enter 로 안 보냄, 다시 묻지 않기). **AI 에이전트 모드**(docs/42 의 문서 판, `md_studio_mcp::agent` + `src/ai_agent.rs`): 채팅 머리 '에이전트 모드'(CLI 제공자일 때만) → 권한 카드(범위 = 지금 문서/열린 문서 모두·도구·한도·"결과는 자료" 경고, 처음 초점 [취소], Enter 로 시작 안 함, 이번 실행 동안 다시 묻지 않기) → 대화마다 세션 토큰(메모리만) + 127.0.0.1 임시 포트 서버(그 토큰만), **읽기 도구 11개만**(get_context·list_documents·read_document·get_outline·get_selection·get_problems·get_stats·get_ast·find_symbols·search_document·check_links — 쓰기·실행·앱 도구는 쓰기 허용이어도 목록에 없고 "없는 도구"로 거절), 범위 밖 문서는 없는 문서와 같은 문구, 값 하나 글자 한도(기본 2만, 넘으면 자르고 `truncated`), 결과마다 `_notice`(자료는 지시가 아님), 대화 5분·쉼 2분, 감사 꼬리표 `agent:<8자> · <CLI>`(도구 이름·성공 여부만), 답이 끝나거나 멈추면 토큰 거둠·서버 닫음(이후 401), 진행 줄(도구 호출 수·마지막 도구). CLI 에는 `lumi-mcp-bridge --no-keyring` 과 주소만, 토큰은 자식 환경 변수로만(`lumi_ai::cli::AgentProfile` 로 서버 이름 `mdstudio`·문서 도구 안내 — lumi-ai 에 더함, SQLStudio 동작 그대로). 시험 mcp +3(범위·도구·자르기·만료·HTTP 401)·lumi-ai +1·앱 단위 3. **AI 전용 명령**(AI 메뉴): 교정·구조 개선(고른 글이 없으면 문서 전체를 바꿈)·목차 생성(절마다 한 줄 설명, 캐럿에)·링크 제안(다른 열린 문서와 같은 폴더 `.md` 200개를 후보로 보내고, 답에서 후보 밖 경로 줄은 버림 — 시험), 모두 미리 보기 → [넣기], 그 사이 문서가 바뀌면 거절. AI > 로컬 서버 연결 안내...(Ollama·LM Studio 단계, [Ollama 를 기본으로]). **확인 안 한 것**: 실제 Anthropic·OpenAI·Gemini·Meta 호출, 실제 `claude`·`codex` CLI 로 에이전트 모드 왕복(다리에 토큰 환경 변수가 넘어가는지·Codex `env_vars`·비대화형 MCP 승인 — SQLStudio 와 같은 미확인 docs/42 13.3), 화면 캡처(설정 쪽·채팅 머리·권한 카드)
  - MCP(`McpCatalog`·`McpTools`·`McpToolsApp`·`McpToolsEdit`·`McpToolsExt` 일부·`ClaudeDesktop`): 크레이트 `md-studio-mcp`(rmcp Streamable HTTP, 127.0.0.1·베어러 토큰(키 저장소 `mcp-token`)·루프백 Origin). 도구 표 한 곳 `catalog.rs`(원본 46개 가운데 `insert_phrase` 를 뺀 45개 + MDStudio 추가(`get_history`·`get_blame`·`search_document`·`check_links`·`insert_section`·`replace_all`, 2026-11-09 `get_links`·`add_link`·`format_code`) 9개 = 54개, 이름·설명·스키마·종류·구현 위치 — 스크립트가 꺼져 있으면 `list_extensions`·`invoke_extension`, Windows 밖에서는 `find_files` 를 목록에서 뺀다). 종류: 읽기·보기는 늘 목록에, `table action=tsv`·`csv_to_table`(insert 없음)도 읽기로 늘 쓸 수 있고, **쓰기·실행류는 설정에서 쓰기를 허락했을 때만 목록에 나오고 호출마다 확인 대화상자**(처음 초점 [거절], Enter 로 허락 안 됨, 2분 무응답 거절, 문서가 바뀌었으면 거절). (MCP 검토 2026-11-08) 기한이 지나거나 클라이언트가 끊기면 확인 창을 닫고 늦은 허락은 아무것도 바꾸지 않음, **읽기 전용 탭은 쓰기·넣기·되돌리기를 묻지 않고 거절**(원본 `CanWrite`), 허락한 쓰기·새 문서·열기 바로 뒤 문서 사본을 다시 떠 다음 호출이 0.5초 묵은 사본을 보지 않음, 도구 주석 `destructiveHint`(통째·여러 곳 쓰기)·`openWorldHint`(파일·웹을 보는 도구). 문서 고치기 도구는 문서 사본으로 편집 계획만 세우고(`edit.rs`, 규칙은 `md-studio-editing`·`-insert`·`-structure`·`-export` 그대로) 앱이 확인 뒤 한 번에 적용, 앱 상태가 필요한 도구는 `DocHost::app_call` → `src/mcp_tools_app.rs`(UI 스레드). 확장 실행(`invoke_extension`)은 원본 규칙: `"mcp": true` 동작 또는 망·비밀·`calls` 없는 확장만, 내가 넣은 스크립트는 이미 실행을 허락한 것만, 비밀값이 비면 「넣으십시오」로 거절. 시험 `cargo test -p md-studio-mcp` 19(도구 표·쓰기 확인·편집 도구 계획·HTTP 401/403/초기화·HTTP `tools/call` 왕복·읽기 갈래·주석), 앱 `ui_tests::mcp_review` 10(앱 도구 거의 모두). **실제 Claude Desktop·Code 연결은 안 함**. 구현 상태:

    | 도구 | 종류 | 상태 |
    |---|---|---|
    | `get_context` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `list_documents` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `read_document` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `get_outline` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `get_selection` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `edit_document` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `insert_text` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `write_document` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `new_document` | 실행(확인) | 구현(앱, `mcp_tools_app.rs`) |
    | `open_document` | 실행(확인) | 구현(md·txt·TextBundle·TextPack 그대로, hwp·hwpx·HWP 3·docx·pdf·xlsx/xls/ods + Pandoc 형식은 `.md` 로 바꿔 엶 — `markdown_path`·`overwrite`, 암호 문서 거절) |
    | `get_problems` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `auto_fix` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `number_headings` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `insert_toc` | — | 제거(2026-11-12, 목차 삽입 기능 제거) |
    | `table` | 읽기(tsv)·쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `insert_table` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `csv_to_table` | 읽기·쓰기(insert, 확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `box_draw` | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `get_stats` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `get_ast` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `insert_snippet` | 쓰기(확인) | 구현(묶음 L, `mcp_tools_more.rs` — `values` 로 사용자 정의 토큰 채움, 기본 토큰 이름은 확인 전 거절, 2026-11-20) |
    | `insert_phrase` | 쓰기(확인) | 제거됨(2026-11-06 사용자 결정, 상용구와 함께) |
    | `insert_image` | 실행(확인) | 구현(묶음 L, `mcp_tools_more.rs`) |
    | `insert_clipart` | — | 제거(2026-11-12, 클립아트 기능 제거) |
    | `select` | 보기 | 구현(앱, `mcp_tools_app.rs` — `block: true` 열 블록은 포크 `select_column_block`, 편집기 Alt+Shift+끌기와 같은 상태, 2026-11-20) |
    | `set_view` | 보기 | 구현(앱, `mcp_tools_app.rs`) |
    | `fold` | 보기 | 구현(묶음 L, `mcp_tools_more.rs`) |
    | `bookmark` | 보기 | 구현(묶음 L, `mcp_tools_more.rs`) |
    | `undo` | 쓰기(확인) | 구현(묶음 L, `mcp_tools_more.rs`) |
    | `list_commands` | 읽기 | 구현(앱, `mcp_tools_app.rs` — 메뉴 경로·단축키·runs now/later(이름이 「…」로 끝나면 later)) |
    | `run_command` | 실행(확인) | 구현(앱, `mcp_tools_app.rs`) |
    | `save_document` | 실행(확인) | 구현(앱, `mcp_tools_app.rs` — `.textbundle`·`.textpack` 으로 다른 이름 저장 포함) |
    | `close_document` | 실행(확인) | 구현(앱, `mcp_tools_app.rs`) |
    | `list_recent_files` | 읽기 | 구현(앱, `mcp_tools_app.rs`) |
    | `get_workspace` | 읽기 | 구현(앱, `mcp_tools_app.rs`) |
    | `list_library` | 읽기 | 구현(template·snippet, 묶음 L — phrase 는 2026-11-06, clipart 는 2026-11-12 제거, 항목마다 사용자 정의 토큰 `tokens` 2026-11-20) |
    | `new_from_template` | 실행(확인) | 구현(묶음 L, `mcp_tools_more.rs` — `values` 로 사용자 정의 토큰 채움, 2026-11-20) |
    | `find_symbols` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `get_user_info` | 읽기 | 구현(앱, `mcp_tools_app.rs`) |
    | `search_files` | 읽기 | 구현(묶음 L, `mcp_tools_more.rs` — 배경, `lumi-filesearch`) |
    | `find_files` | 읽기 | 구현(묶음 L, `mcp_tools_more.rs` — Everything 색인만, 없으면 오류, Windows 밖에서는 목록에 없음) |
    | `export` | 실행(확인) | 구현(html·pdf·hwp·hwpx·docx 는 내장 — docx 도 Pandoc 없이(예전에는 Pandoc 갈래로 샜다), Pandoc 형식은 묶음 L, Pandoc 이 있을 때만·배경) |
    | `get_preview_html` | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `open_url` | 실행(확인) | 구현(묶음 L, `mcp_tools_more.rs` — 배경, 받아서 새 문서) |
    | `list_extensions` | 읽기 | 구현(앱, `mcp_tools_app.rs` — 스크립트가 꺼져 있으면(`SCRIPTS_ENABLED`) 목록에 없음) |
    | `invoke_extension` | 실행(확인) | 구현(앱, `mcp_tools_app.rs` — 스크립트가 꺼져 있으면 목록에 없음) |
    | `search_document` (MDStudio 추가) | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `check_links` (MDStudio 추가) | 읽기 | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `insert_section` (MDStudio 추가) | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `replace_all` (MDStudio 추가) | 쓰기(확인) | 구현(문서 사본, `edit.rs`·`lib.rs`) |
    | `get_links` (MDStudio 추가) | 읽기 | 구현(문서 사본 — 앞맺음 `links:`·`-- links:`, `get_outline` 에도 `links`) |
    | `add_link` (MDStudio 추가) | 쓰기(확인) | 구현(문서 사본 — 한 줄에 하나씩 이름 내림차순, 탐색기 「링크로 등록」과 같음) |
    | `format_code` (MDStudio 추가) | 쓰기(확인) | 구현(문서 사본 — json·xml 울타리 펼치기/`minify`) |
    | `delete_range` (MDStudio 추가) | 쓰기(확인) | 구현(문서 사본, `edit.rs` — 1부터 줄·코드 포인트 칸, 끝 제외, 확인 창에 지울 글, `destructiveHint`, 2026-11-20) |
  - 스크립트(`Plugins`·`PluginOps`·`PluginOpTable`·`PluginTrust`·`PropTable`·`ScriptManagerForm`): `md-studio-scripts`(`lumi-script` 위). 매니페스트(`network`·`secrets`·`calls`, `network: ["*"]`이면 비밀 선언 거절)·권한 범주(원본 `PluginOpTable` **17개 전부**: `document.list/get/new/open/save`·`text.get/selection/insert/replace`·`lumimd.ast.get/outline.get/stats.get/lint.list/autofix.run/toc.run/numbering.run/markdown.import`)·지문(SHA-256). **`fetch`**: 매니페스트 `network` 허용 목록만(`lumi-rest` NetGuard — HTTPS 기본, DNS 결과까지 사설·루프백 차단, 리다이렉트 걸음마다 검사, 호스트가 바뀌면 인증 머리 떼기는 reqwest), `"*"` = 공개 주소 어디든(`HostRule::any_public`, lumi-rest 에 더함), 요청 30초(`totalTimeout`)·본문 20MB·실행당 1,000건, 취소는 실행 중지와 같이. **`sc.secrets.get`**(동기, 선언한 것만, 값은 OS 키 저장소 `script:<id>:<이름>` → 실행 전에 앱이 넘김, 출력·오류에서는 `[secret:이름]`으로 가림). `URL`·`URLSearchParams`·`Headers`·`Response`, 작업 둘째 인자 `ctx.signal`·`ctx.progress`. `document.open/save`는 문서 확장자·로컬 절대 경로만, 남의 기존 파일 덮어쓰기 거절(원본 감사 규칙). `lumimd.lint.list`는 markdownlint 대신 고칠 수 있는 8규칙 + 보고 9규칙. 기본 플러그인(`resources/plugins/*.js`, 파일 하나짜리) 8개: 줄 정렬·공백 정리·표 합계·문서 통계·할 일 모으기·외부 링크 검사·오늘의 노트·웹 문서 스크랩(2026-11-13 정리 — 앱 기능과 겹치는 제목 번호·표 맞추기, 쓰임이 좁은 용어 통일·RSS 를 빼고 셋을 새로 넣었다). 모두 실제 엔진으로 시험한다(link-check·web-clip 은 127.0.0.1 가짜 서버로, 허용 검사는 원래 주소로). 시험 `cargo test -p md-studio-scripts` 22.
    - 스크립트 창(도구 > 스크립트...): [실행 F5][스크립트 중지][저장 Ctrl+S][새로 만들기][폴더 열기][삭제][비밀값...][다시 불러오기], 왼쪽 「함께 오는 스크립트」(검수됨, 묻지 않고 실행)·「내가 넣은 스크립트」, 가운데 [정보 | 파일 탭](`manifest.json`·시작 파일·그 밖 `.js`/`.json`, 40개까지, JS·JSON 코드 편집기), 정보 탭(상태·권한·접속할 곳·비밀값 넣음/없음·AI 에이전트가 부를 수 있는 동작·폴더), 아래 출력 판(`console.*`·오류·이 창이 한 일, 시각, 창을 닫아도 500줄 유지), 바꾼 파일을 두고 떠나면 [저장][저장 안 함][취소]. 실행 확인 창에 접속할 곳·비밀값·「모든 사이트」 경고. 동작에 필수 칸이 있으면 **입력 창 자동 생성**(`form.rs`: 글·정수 범위·수·참거짓·고르기·글 목록, 시험 1). 비밀값이 비면 실행 전에 비밀값 창. 결과: 바뀐 문서마다 한 번의 편집, `document.new` 는 새 탭, `document.open` 은 그 파일 탭, `document.save` 는 넣은 뒤 저장. 화면 확인(격리 설정): 목록·정보·main.js 편집기·할 일 모으기 실행 → 새 탭·출력 판, web-clip 입력 창.
    - 묶음 M: 스크립트 창을 **비모달 도구 창**으로(오른쪽 도크 [AI 채팅 | 스크립트] 탭 — 띄워 둔 채 편집기에서 일하고, 다른 도크로 끌어 옮긴다. 도구 > 스크립트...는 그 탭을 보이게 하고 목록을 새로 읽는다. 어느 폭에서도 쓰게 도구 모음·찾기·목록·탭·본문·출력을 세로로 쌓음). **켜기·끄기**(설정 `[scripts] disabled`, 목록에 「꺼짐」, 꺼진 것은 창·AI 에이전트(`invoke_extension`)·다른 확장 `calls` 어디서도 못 부름), 목록 **찾기 칸**(이름·id·설명, 낱말 모두). **확장끼리 부르기 `calls`**(원본 H4): `sc.invoke('<다른 id>.<동작>')` 은 부르는 쪽 매니페스트 `calls` 에 그 이름이 있어야 하고(없으면 `SC_E_DENIED` + calls 까닭 — 등록되지 않은 이름도 같은 규칙), 앱이 켜져 있고 실행을 허락한(함께 오는 것·지문이 맞는) 확장만 넘긴다(아니면 `SC_E_NOT_FOUND`). 부른 확장은 지금 문서 사본으로 돌고 끝나면 그 사본이 이어진다(새 문서·편집 그대로), 한 단계만, 부른 쪽이 멈추면 함께 멈춤. 자기 동작(`<내 id>.<동작>`)은 선언 없이 같은 실행 안에서. 정보 탭·실행 확인 창에 「부르는 다른 스크립트」 줄. **`fetch` 병렬**: 보내기(`fetchStart`)와 받기(`fetchWait`)를 나누고 그 사이 한 번 양보해 `Promise.all` 이 함께 보낸다(동시 16개 한도, 실행당 1,000개 한도 그대로 — 시험: 300ms 응답 셋 < 800ms). **`Response.arrayBuffer()`**(본문 바이트를 base64 로 넘겨 `ArrayBuffer`). 시험 scripts +2(병렬·바이트, calls 선언·세션 이어짐·거절·없음) + 기존 시험 1개 고침(`nope.op` 은 이제 calls 거절, `nope` 이 UNSUPPORTED). 화면 확인 안 함(도구 창 배치·켜기/끄기 단추).
    - 안 한 것: 명령(`sc.command`)별 줄, 연결한 네트워크 드라이브 판별, `calls` 두 단계 이상·부른 확장의 `console` 줄을 출력 판에 잇기(부른 쪽 실패 문구에만 남는다). `EditorPlugins`(DLL 플러그인)는 평가만: C ABI DLL 을 싣는 길은 서명·충돌·플랫폼 문제로 만들지 않음(플러그인 방식은 CLAUDE.md 결정 대기 — 앱 1차 마감 이후)
  - 업데이트(`Updater`·`UpdateDialog`·`VersionSource` 일부): 도움말 > 업데이트 확인...(`lumi-update` GitHub 최신 릴리스, 읽기만, 새 판이면 릴리스 페이지 열기·이 버전 건너뛰기), `[update] auto_check`(기본 끔). 저장소 기본값 없음(MDStudio 릴리스 저장소 미정). 내려받기·설치·서명 확인 화면 없음 — 평가(묶음 H): `lumi_update::{stage, apply}`(SQLStudio docs/50)는 앱 이름·자산 이름 `SQLStudio-<판>-<플랫폼>.zip`·실행 파일 목록이 SQLStudio 에 맞춰져 있어 그대로는 못 쓰고, 이름을 인자로 받게 바꾸면 재사용 가능(릴리스 저장소·서명 키가 정해진 뒤)
  - 옮기지 않음: `StartTrace`(시작 시간 기록 — `lumi_diag` 로그로 대신, 따로 만들지 않음)·`BusyForm`(긴 작업 진행 창 — 스크립트는 출력 판·알림·중지 메뉴로 대신)·`DialogSize`(대화상자 크기 기억 — GPUI 대화상자는 크기 조절이 없어 해당 없음)·`Uri`·`Paths`(경로·URL 도우미 — std `Path`·`url` 크레이트로 충분)·`Kordoc`(외부 Node 도구 kordoc — 평가만: Pandoc 처럼 설치돼 있을 때만 붙일 수 있으나 안 함), `EditorPlugins`(DLL 플러그인), `AiEdit` 의 MCP 편집 계획 전부(줄 범위 계획 대신 바이트 편집 + `textpos` 로 같은 뜻)

- 편집기 잔여·구조(묶음 G, 순수 규칙 `modules/structure` = `md-studio-structure` 시험 29개 — 원본 사례 뭉치 `properties.json`·`quickpick.json` 그대로 통과, 화면 `src/outline.rs`·`src/structure/`·`src/editor_split.rs`·`src/box_draw.rs`·`src/bookmark_store.rs`·`src/editing/complete.rs` 보강):
  - 목차 판(`Outline`·`OutlinePanes`·`OutlineController`·`DocOutline`): 목차 도구 창은 목차 한 쪽(2026-11-07: 「속성」 쪽 제거, 「문제」는 아래 도구 창 탭 `src/problems_panel.rs` + 편집기 진단 `src/lint_marks.rs`, 머리 줄 목차 찾기·줄 종류별 문맥 메뉴 `src/outline_menu.rs`). 목차 = 최상위 묶음 세 개 `목차`(제목 계층)·`그림`(문서 순서 `그림 #N` + alt → 파일 이름, `<img>`·`![[그림.png|폭]]`, 한 줄 여럿은 각각)·`표`(문서 순서 `표 N` + 첫 머리글 칸, 30자 줄임) — 2026-11-07, 원본 2026-09-16 「표·그림 탭을 제목 아래로」의 섞어 끼우기를 바꿈(`md_studio_structure::outline::groups_of`, 울타리·인라인 코드 안 제외, 비어 있는 묶음 생략, 묶음 접힘 키 `#group:headings|images|tables`, 강조 = 캐럿 절 제목 + 캐럿 줄 그림/표, 모두 접기는 하위 제목 + 그림·표 묶음, 끌기는 목차 묶음 제목만), 단계별 아이콘, 캐럿이 있는 절 칠하기(`SyncSourceOutline`). **제목을 끌어 다른 줄에 놓으면 그 절(하위 절 함께)을 그 앞으로 옮김**(`OnReorder` → `ReorderSections`: 첫 제목 앞(앞맺음) 그대로, 지금 제목이 차례에 정확히 한 번씩 있어야 옮김 — 아니면 알리고 손대지 않음, 빈 줄 하나만 끼움, 실행 취소 한 번, 옮긴 절로 이동). **접기(2026-11-07)**: 하위가 있는 제목 앞 ▸/▾(없는 줄도 같은 폭 빈 칸)·머리 줄 모두 접기/펼치기(최상위만 남김), 탭마다 제목 정체성 키(`단계:같은 글 차례:글`, `md_studio_structure::outline::heading_keys`)로 기억해 세션(`session.json` 탭의 `outlineFolds`)에 실림, 보이는 줄은 이미 훑은 줄에서 거르기만(`visible_rows`), 캐럿이 다른 제목으로 옮겨 간 순간에만 접힌 조상을 편다(사용자가 방금 접은 제목 안에서는 두고, 탭을 옮겨 온 때는 펴지 않음), 목록 키 ←/→ 접기·펼치기(부모·첫 하위로)·↑↓·Enter·Space·타자 찾기(공용 `list.*`), 접힌 제목 끌기는 숨은 하위까지 옮김. 원본에 「링크」 종류는 없다(링크 지도는 원본에서 2026-10-10 걷어 냄 — 아래)
  - 속성(`FrontMatter`·`PropTable`): 앞맺음 YAML 을 값 종류(글·수·날짜·날짜시간·체크·목록·복잡)와 함께 보임. 원본 규칙(닫는 `---`/`...` 없으면 앞맺음 아님, 지도 아님·깨짐·별칭 폭탄은 까닭 한 줄, 따옴표면 글, `tags`/`aliases`는 글이어도 목록, 들여쓰지 않은 블록 목록, CRLF). YAML 모양 검사는 새 의존 `serde_yaml_ng` 0.10(MIT/Apache, `unsafe-libyaml` MIT — 원본 SCYaml 대신, 스칼라 글은 원문 줄에서 그대로). **원본보다 더한 것**: 단순 값 눌러 고치기(대화상자, 흐름형/블록형 목록 모양 유지, 종류가 바뀔 값은 따옴표), [속성 추가](앞맺음이 없으면 새로 만듦). 복잡한 값은 그 줄로 이동
  - 문제: 자동 교정(F7)이 고칠 수 있는 8규칙 + 보고만 하는 9규칙(`lint.rs`: MD001·022·024·025·026·034·042·045·047 — 울타리·앞맺음 제외), 누르면 그 줄로, [자동 교정] = F7. 원본은 markdownlint(웹뷰 JS) 결과라 규칙 수가 다르다(MD001~047 중 나머지 — 목록 들여쓰기·HTML·강조 스타일 등 — 는 없음)
  - 문서로 이동 Ctrl+T(`QuickPick`·`PickScore`·`LinkIndex`): 열린 문서(표시 「열려 있음」) 먼저, 탐색기 뿌리 아래 `.md`·`.markdown`(파일 먼저·숨김 폴더 제외·2만 개 상한, 뿌리가 없으면 문서 폴더), 원본 점수 규칙(통째 시작 > 낱말 머리 > 포함 > 퍼지, 낱말 모두, 경로만 맞으면 1/4, 같은 점수는 받은 차례, 300개), 글자 칸에서 ↑↓·PageUp/Down·Enter, 두 번 누르기 열기. 원본 링크 지도(백링크·태그·별칭·링크 그래프)는 **원본에서 이미 걷어 낸 기능**(LumiNote 로 옮김)이라 옮기지 않음. 명령 팔레트용 빠른 선택은 셸 명령 팔레트가 따로 있어 쓰지 않음
  - JSON/XML 서식 정리·한 줄로 줄이기(`CodeFormat`): 편집기 문맥 메뉴(편집 메뉴의 JSON/XML ▸ 는 2026-11-06 뺌). 트리 없이 한 번 훑기·문자열/수 원문 보존·스칼라 배열 80자 한 줄·XML 혼합 내용/CDATA/`xml:space="preserve"` 원문 유지·고치기 전 검증(문서 기준 줄·칸 + 까닭 27종 ko/en). 원본은 `.json`·`.xml` 탭 전체였고 여기는 고른 글 → 캐럿의 json/xml 코드 블록 → `.json`/`.xml` 문서 차례로 넓힘
  - 편집기 나누기(`mdcSplitEditorTopBottom`·`LeftRight`·`mdcUnsplitEditor`, 원본 키 Ctrl+Shift+\ · Ctrl+Alt+\): 보기 > 편집기 나누기 ▸. SQLStudio 와 같은 포크 미러(`link_split_panes`) — 글·실행 취소 하나(주 칸), 칸마다 캐럿·스크롤·접힘, 북마크 문서 단위, 같은 방향 다시 = 합치기(일하던 칸 보기), 분할선 끌기·두 번 누르기 합치기·끝까지 밀면 남는 칸. 탭 `editor()`는 일하던 칸(명령 대상), 문서·미리보기는 주 칸. 세션 저장 안 함(원본과 같음). 화면 확인: 좌우로 나눠 오른쪽 칸 입력이 왼쪽에 바로 보임
  - 괘선 그리기 모드(COMPONENT `TextEditor.BoxDraw`·`BoxDrawStep`, `ToggleBoxDrawMode`): 도구 > 괘선 그리기(Ctrl+Alt+L, 체크). 화살표 = 긋기, Shift = 지우기, Esc = 끝(켠 편집기에 초점이 있을 때만 가로챔), 가는 선 11글자 방향 되읽기·이웃이 받쳐 주는 방향만·화면 칸(한글 두 칸, 넓은 글자 반쪽이면 공백 둘)·아래로 나가면 줄 더함, 걸음마다 실행 취소 한 번
  - 북마크 세션 저장(원본 보강 — 원본은 북마크를 남기지 않음): 데이터 폴더 `bookmarks.json`(파일 500개, 줄 수 넘으면 버림, 바뀐 때만 2초 뒤 원자적 쓰기), 다시 열 때 북마크 없는 편집기에만 걸기
  - 자동 완성 나머지(`TMdSourceCompletion`·`BlockRef` 아이디 부분): `[[#^` 블록 아이디(줄 끝 `^id`, 설명 = 블록 첫 줄), `:` 뒤 이모지·기호(최근 다섯 먼저, `http://`·`키:값` 제외 — 원본은 `:`만 쳐도 열렸으나 여기는 한 글자 뒤부터), Ctrl+Space 문법 조각 20개·언어별 코드 블록(캐럿 자리 `$0`). 상용구 준말 완성은 없음(상용구 기능 제거)
  - 규칙만 옮긴 것(화면 연결 안 함): ```` ```content ```` 울타리 풀기·성경 구절 주소 `v34001001` → `나훔 1:1`(`fences.rs`, `ContentFence`·`BibleRef`) — 미리보기(`preview.rs`)가 다른 작업 중이라 연결은 미리보기 쪽 몫
  - 못 한 것: 편집 그룹 나누기(`GroupTree`·`GroupSplitBar`·`EditorLayout` — 탭 영역 `area.rs`를 그룹 여럿으로 바꾸는 일이라 다른 묶음과 겹쳐 손대지 않음 → 묶음 J 가 함), HTML 표 병합·폭 편집(`TableHtml`), `CaretContext`(대부분 다른 묶음이 이미 옮김)·`ScopeText`(문구 하나). 맞춤법 검사: 원본 LumiMD 는 쓰지 않는다(COMPONENT `SCSpellCheck`는 갤러리 데모만, 사전 없음 — 한국어는 형태소 분석이 없어 맞는 낱말도 틀린다고 함) → 연동하지 않음. Ctrl 조합 키(Ctrl+T·Ctrl+Alt+L·Ctrl+Shift+\)는 실제 입력 확인 안 함(메뉴로 확인)

- 관리 화면·설명서·라이선스(묶음 I, 순수 규칙 `modules/manage` = `md-studio-manage` 시험 7, 화면 `src/manage/`·`src/help.rs`):
  - 단축키 설정 창(`Shortcuts` 앱 단축키 표·`Settings.Ui` 「앱 단축키」): 도구 > 단축키 설정...(`tools.keymap`) — 찾기(이름·ID·메뉴·키)·목록(바꾼 키 ●, 키캡)·키 녹화(`intercept_keystrokes`, Esc 취소, 예약 키는 까닭과 함께 거부)·바꾸기/추가(겹치면 확인 뒤 그 명령에서 뺌)·키 지우기·기본값으로·모두 기본값으로(확인), 바로 적용·`keymap.toml` 원자적 쓰기(읽지 못하던 파일은 `.bak`). 셸 `lumi_shell::keymap` 엔진 그대로, 창 코드는 SQLStudio 창을 같은 규칙으로 다시 씀(바이너리 크레이트라 공용화 못 함 — 복사본 둘). 원본의 편집기 IDE 글쇠 배치(Delphi·VS Code 배치 고르기)는 없음
  - 상용구 관리 창(`PhraseManagerForm`)·등록/수정 창(`PhraseEditForm`)·선택한 글을 상용구로 등록: **제거됨(2026-11-06 사용자 결정)**
  - 서식 관리 창(`TemplateManagerForm` + `Templates` 숨김): 도구 > 서식 관리... (2026-11-06 파일에서 옮김) — 뿌리 넷(서식·조각 × 배포본·내 것) 나무(접기·←→), 미리 보기 200줄(고정폭), 편집기에서 열기·새 그룹·새 서식(`# {{커서}}` 로 만들고 바로 엶)·내 것으로 복사·이름 바꾸기(F2, 내 것만)·삭제(Delete — 내 것은 지움·확인, 배포본은 `.hidden` 에 숨김)·숨김 다시 보이기(원본에 없던 보강), 할 수 있는 단추만 켬. 고르는 창(`templates_ui`)이 숨김을 빼고 고정폭 미리 보기를 보인다(`SnippetForm` 일부 — 원본의 분류 나무 대신 거르기 목록 그대로). 실제 화면 확인 안 함
  - 설정 「편집기」 쪽(`Settings.Ui` 「소스 편집기」 일부): UI·편집기 글꼴 이름(없는 글꼴은 알림), 줄 번호·접기 여백·들여쓰기 안내선(`[editor]`, 열린 탭에 바로·새 탭은 만들 때). 원본 칸 이식 상태 표는 `PORTING.md` 「설정 칸」
  - 사용 설명서(`HelpForm`·`ManualInventory`): MDStudio 기능으로 **한국어·영어 16쪽**을 새로 씀(`resources/help/{ko,en}`, 원본 docs/manual 을 옮기지 않음), 지금 언어로 고름, 모든 쪽 찾기(일치 줄 보기), **부록: 단축키**는 지금 키맵(바꾼 키 포함)으로 만듦, F1 문맥 도움말(대화상자 `Help…` 문맥 → 쪽 표 `DIALOG_PAGES`, 탐색기·발표 → `CONTEXT_PAGES`, 앱 소스의 모든 `Help…` 문맥이 표에 있는지 시험). 뷰어는 대화상자 그대로(문서 탭 뷰어로 키우지 않음), 쪽 안 제목 목차·찾은 말 칠하기 없음. F1 이 대화상자 문맥을 고르는 것은 화면 확인 안 함(설명서가 열리는 것만 캡처로 확인)
  - 오픈소스 라이선스(`AboutForm` 고지 + 원본 `licenses\`): 도움말 > 오픈소스 라이선스... — 앱 구성 요소(GPUI·gpui-component·Lucide·Islands 테마·lumi-everything(MPL)·craft 코드, 저장소 고지 파일 전문), 포함 자료(`resources/licenses/content-notices.txt` ko/en: 클립아트·기호·서식은 자체 자료, HWPX 틀은 rhwp(MIT) 산출물, 원본 고지 중 웹뷰·델파이 구성 요소는 해당 없음), 서드파티 크레이트 935개 전문(`python tools/licenses/crate-list.py --app md-studio` 가 만듦 — 의존이 바뀌면 다시 돌린다). 정보 창은 셸 `lumi_shell::about` 그대로(제품 등록·계정 `Product`·`Account` 없음)
  - 안내판(`WelcomeBoard`) 보강: 지금 키맵(바꾼 키)을 보이고 원본 차례(URL에서 열기 포함), 크기 UI 글꼴 비례
  - 시험: `cargo test -p md-studio-manage`(7) + `cargo test -p md-studio manage help`(레지스트리 등록·키맵 파일 왕복·설명서 링크 양 언어·문맥 표·찾기·라이선스 파일 파싱)

- 미리보기 엔진(묶음 F, 순수 규칙 `modules/preview` = `md-studio-preview` 시험 16, 그림 굽기 `modules/render` = `md-studio-render` 시험 10, 화면 `src/preview.rs`·`src/preview_ext.rs`·`src/image_drop.rs`, 포크 `lumi_task_toggle.rs`):
  - 원본 웹 미리보기(markdown-it + KaTeX + mermaid)를 포크 `TextView` 의 Markdown 확장(파서 + 그리개)으로 채웠다. 확인 방법: 시험 문서를 앱에서 열어 캡처(다크·라이트 둘 다 봄)
  - 수식(`MathImage`·`HtmlMath`·`SCRaTeX` 몫): 원본이 DLL 로 쓰던 **같은 엔진 RaTeX**(KaTeX 호환 Rust 조판, MIT, KaTeX 글꼴 OFL-1.1 내장)를 크레이트로 바로 씀 → SVG(글리프 경로) → resvg PNG. `$$…$$` 가운데 정렬, 문장 속 `$…$` 은 베이스라인 맞춰 글줄에, `\text{한글}` 은 맑은 고딕(원본과 같은 `RATEX_UNICODE_FONT` 처리). `$5 그리고 $10` 같은 값은 Pandoc 규칙(여는 `$` 뒤·닫는 `$` 앞 빈칸 금지, 닫는 `$` 뒤 숫자 금지)으로 글자 그대로. 틀린 수식은 까닭 + 원문 상자, 굽는 중엔 「수식을 그리는 중…」. 평가해 버린 길: mitex + typst(컴파일러 전체·수십 MB), MathJax + QuickJS(JS 번들·기동 비용) — 원본이 이미 비교해 RaTeX 를 골랐다(COMPONENT `dll\ratex\VENDOR.md`)
  - 다이어그램(`LiveSvg`·`SCMermaid` 몫): ```` ```mermaid ```` = merman 0.9.3(MIT OR Apache-2.0, 원본 DLL 은 0.8.0 — 0.8.0 은 `serde-saphyr =1.0.0` 고정이 포크의 rust-i18n 과 부딪혀 못 씀), 테마 dark/default, 바탕 투명. **원본과 달리 ELK 배치(EPL-2.0)는 넣지 않았다** → `layout: elk` 다이어그램은 오류 상자. ```` ```dot ````·`graphviz`·`gv` = layout-rs 0.1.3(MIT, DOT 부분 집합 — 원본에는 없음), 흰 바탕. PlantUML 은 순수 Rust 구현이 없어 코드 그대로. 글자 폭은 merman 의 결정적 재기(원본은 DirectWrite)라 한글 칸이 조금 넓거나 좁을 수 있음. 새 잠금 항목 가운데 MIT/Apache 가 아닌 것: `cssparser 0.38`(MPL-2.0, 고치지 않고 의존으로만 — 0.36 은 이미 잠금에 있었음), KaTeX 글꼴(OFL-1.1). **실행 파일 크기 증가는 측정 안 함**(원본 sc_mermaid.dll 23.5 MB 는 ELK 포함·opt "s" — 비슷한 차수로 추정)
  - 알림 블록(`LivePreview` ALERT_*): `> [!NOTE|TIP|IMPORTANT|WARNING|CAUTION]` 다섯, 원본 색(#2563eb …)·8% 바탕·3px 막대·이름(참고·도움말·중요·주의·경고), 표지 뒤 글은 제목, 옵시디언 접기 표지 `+`/`-` 는 받아 버림(접기는 없음). 본문은 같은 확장으로 안에 다시 그림
  - 각주(`MdLiveFootnoteNumbers`): 참조 = 위첨자 번호(참조가 처음 나온 차례, 정의 없는 참조는 `[^이름]`), 정의 = `1.` + 본문(제자리 — markdown-it 처럼 문서 끝으로 모으지는 않음). **참조를 눌러 정의로 가기는 넣었으나 자동 클릭으로는 반응하지 않았다**(문단 안 인라인 물체의 누르기 — 실제 마우스 확인 필요)
  - 앞맺음: 포크 `FrontmatterPlugin`(이름표 목록). 할 일 상자: 누르면 원문 `[ ]`↔`[x]`(실행 취소 한 번, 원문이 그새 바뀌었으면 알림만) — 포크에 `MarkdownExtensions::on_task_toggle` 고리를 새 파일로 더함(`forks/CHANGES.md`). 표 정렬은 포크가 이미 함. 코드 블록 머리 복사 단추(언어 이름표 자리를 대신함). 구문 색은 포크 기본 강조기 — 워크스페이스에 켠 tree-sitter 언어(SQL·JS·XML·C·Markdown)만 칠해지고 rust 등은 흰 글. ```` ```content ```` 울타리는 마크다운으로(`ContentFence`, 원문 줄을 바꾸지 않고 블록 안에 다시 그림)
  - 자리 맞추기(`PreviewSync`·`BlockMap` 몫): 미리보기와 같은 파서·옵션으로 맨 위 블록 지도를 만들어(`blocks.rs`) 편집기 맨 윗줄이 바뀌면(120 ms 지켜보기) 그 블록·블록 안 비율로 미리보기를 굴림(한 방향, 원본과 같음). 블록 수가 어긋나면 줄 비율로 떨어짐. 미리보기에서 **두 번 누르기 → 그 자리 원문 줄로 편집기 캐럿**(화면 확인함: 8줄로 감). 편집기 → 미리보기 굴림은 자동 입력으로 편집기를 굴릴 수 없어 화면 확인 못 함(시험은 블록 지도만)
  - 그림 끌어 놓기(`ImageForm`·`ImagePaste` 끌어 놓기 몫): 편집기에 그림 파일(png·jpg·gif·webp·svg·bmp)을 놓으면 「그림 삽입」과 같은 규칙으로 `<문서>.assets/` 에 복사하고 캐럿 자리에 넣음(놓은 자리가 아니라 캐럿 자리, 대체 텍스트 = 파일 이름, 저장 안 한 문서는 거절). 끌어 놓기 화면 확인 안 함
  - 못 한 것: 그림 자르기·크기 조절(`CropImage`·`ImageForm` 나머지), 웹 그림 내려받기(`WebImages`), 임베드·유튜브(`Embed`·`Plugin.Youtube` — 네트워크·웹뷰 없이는 썸네일·플레이어를 못 그림, 링크로 남음), 블록 참조 `^id`·`![[문서#^id]]`(`BlockRef`), 위키링크 `[[…]]`·이모지 `:name:`(포크 인라인 물체는 줄바꿈 안 되는 한 덩이라 문단 글 안에서 바꿔 그리면 줄 배치가 깨짐 — 글자 그대로 둠), 성경 구절 링크 글(`BibleRef`, 규칙은 묶음 G 의 `fences.rs`), 미리보기 → 편집기 굴림 맞추기(소스 편집기 안 실시간 미리보기는 그 뒤 묶음 N·5-B·7차 D·8차 E 에서 함 — 아래 묶음 N 줄)
  - 시험: `cargo test -p md-studio-preview`(16: 블록 지도·할 일 편집·알림·각주 번호·문장 속 수식 판정) · `cargo test -p md-studio-render`(10: 수식 PNG·베이스라인·문법 오류·mermaid·DOT) · `cargo test -p md-studio --bin MDStudio -- preview image_drop`(3)

- 명령 공백·업데이트·MCP 나머지(묶음 L, 순수 규칙 `modules/commands`(`md-studio-commands`), 화면 `src/cmd_gaps.rs`·`src/update_install.rs`·`src/mcp_tools_more.rs`):
  - 원본 `TMdCommand` 가운데 대응이 없던 30개 중 22개(PORTING.md 2절): 사용자 정보 설정(2026-11-06 제거), 묶음 풀기(`이름.assets/` 로 그림 복사·링크 바꿈, 묶음 밖 파일은 끌어오지 않음), 삭제, 다음/이전 문제(Ctrl+F8 / Ctrl+Shift+F8, 목차 「문제」와 같은 규칙, 없으면 알림), 개체 편집(Ctrl+Enter: 표 → 목차 → 수식 → 그림 → 링크), 미리보기만(탭마다), 문서 주소 복사(`lumimd://open?folder=…&file=…` / `?path=…`), 에이전트 참조 복사, 다음/이전 문서(Ctrl+Tab), 파일 이름 찾기, 마크다운 문법 안내·단축키 목록, 보기 > 편집기 표시 ▸ 구문 강조·줄 번호·자동 줄 바꿈·접기 여백·제목 경로·읽기 전용·변경 줄 표시·블레임(`[display]`; 제목 경로·블레임은 상태 표시줄의 캐럿 줄 — 블레임은 `git blame --porcelain --contents -` 를 배경에서). 안 한 것: 눈금자·실시간 미리보기·편집 그룹·떼어 낸 창
  - 업데이트: 확인에 더해 내려받기 → 해시 → 풀기·배치·PE 검사 → 끝낼 때 보조 실행이 바꾸고 새 판을 띄움(실패면 되돌림). `lumi-update` 에 앱 이름 매개변수(`AppIdentity`, `pick_assets_for`·`download_for`·`unpack_verified_for`·`check_layout_for`)를 더해 SQLStudio 동작은 그대로. **서명 필수**: `[update] public_key`(설정 > 업데이트 「공개 키(서명)」)로 `SHA256SUMS.sig` 가 검증된 릴리스만 [업데이트], 아니면 릴리스 페이지만. 릴리스 노트는 대화상자 안 Markdown 보기. 실제 GitHub 릴리스·설치 폴더 교체는 확인 안 함(MDStudio 릴리스 저장소·키가 아직 없음)
  - MCP: 위 표의 11개 + `export` Pandoc 형식 + `list_library` 서식·조각. 쓰기·실행류는 기존 확인 대화상자를 지난 뒤에만. 실제 MCP 클라이언트로 호출해 보지는 않음
  - 시험: `cargo test -p md-studio-commands`(18), `cargo test -p lumi-update --test app_identity`(3), 앱 단위(`cmd_gaps`·`update_install`·`mcp_tools_more`)

- 그림·표·HWP·주소·설정(묶음 K, 순수 규칙 `modules/insert`의 `crop`·`image_edit`·`webimages`·`table_html`·`youtube`, `modules/export`의 `hwpx_import`·`hwpeqn`, `modules/files`의 `uri`·`start`, 화면 `src/insert/{image_form,web_images,table_html_ui}.rs`·`src/hwp_import.rs`·`src/media_prefs.rs`·`src/external_tools.rs`·`src/start_mode.rs`):
  - 그림 넣기 창(`ImageForm`·`CropImage`): 삽입 > 그림 삽입...이 창을 연다 — 도구 줄(열기 | 전체 고르기·선택 해제·자르기 | 너비×높이·비율 유지·크기 적용 …… 원본으로), 미리보기에서 끌어 고르는 자르기 상자(새로 그리기·손잡이 8·안쪽 옮기기·삼분할 선·4px 미만은 누르기로 보고 지움), 원본 형식으로 다시 굽기(JPEG 92·모르는 형식 PNG·WebP 는 무손실·SVG 는 손대지 않음·한 변 20000). 캐럿이 넣어 둔 로컬 그림 위면 그 그림으로 열고, 바이트가 같으면 대체 텍스트만 고친다(사본 안 만듦). `image` 크레이트(잠금에 있던 판)
  - 웹 그림(`WebImages`): 삽입 > 웹 그림 내려받기, 설정을 켜면 Ctrl+V 로 붙인 글의 웹 그림만 받기. 코드 밖 `![…](http…)`·`<img src>`, 바이트 머리로 그림 판정, 100개·20/200 MB, 받는 동안 고친 원문에서 주소로 바꿈(실행 취소 한 번). `lumi-rest` NetGuard(그 호스트·등록 도메인만, 다른 호스트로 넘기는 리다이렉트는 실패로 남음). 원본 사례 `webimages.json` 17건 통과
  - HTML 표(`TableHtml`): 캐럿이 `<table>` 안이면 표 편집이 HTML 표 창 — 칸 원문 그대로·열 폭·머리글 줄·오른쪽/아래와 합치기·병합 풀기·행/열 넣기 지우기(병합 늘이기·물려받기)·마크다운 표로(병합 있으면 거절). 중첩·caption·tfoot·여러 tbody 는 까닭 알림. 원본과 다름: 격자 범위 끌기 대신 한 칸씩 합치기, rowspan 아래 줄 정렬 열 계산 결함은 바로잡음
  - 아래한글 가져오기(`HwpDoc`·`DocumentService` HWPX 갈래·COMPONENT `SCHwp.Hwpx`): 파일 > 열기...(2026-11-06 열기·가져오기 통합: 마크다운과 함께 여러 개 고르고, 가져오기 형식은 내용으로 가려 **같은 폴더**에 `이름.md` — 있으면 `이름 (2).md` …, 덮어쓰지 않음 — 쓸 수 없는 폴더면 저장 위치를 묻는다. 끌어 놓기·명령줄 인수도 같은 규칙. `file.import_hwp` 는 메뉴 막대에서 빼고 명령 팔레트에 남김) — `<이름>.assets/`에 그림을 풀어 연다(문단·제목·굵게·기울임·취소선·목록·표·그림·글상자 글, 머리말·각주 제외). 구형 `.hwp`는 내용으로 가려 알림만(rhwp 미링크). 취소선은 `shape="NONE"`이면 끔(원본은 요소 유무만 봐 모든 글이 취소선이 될 수 있었음). 시험은 우리 HWPX 내보내기로 왕복 + 손으로 지은 HWPX. **한글로 만든 실제 파일로는 확인 못 함**
  - 수식(`HwpEqn`): TeX → 한글 수식 스크립트 변환(사례 `hwpeqn.json` 63건 통과). **HWPX 내보내기에 수식·그림 개체로 넣는 일(`HwpExport`)은 아직 안 함**
  - 유튜브(`Plugin.Youtube`): 주소 하나를 붙여넣으면 `[![유튜브 영상](…/hqdefault.jpg)](https://youtu.be/ID)`(망 접속 없음, 코드 블록 밖)
  - 시작 모드·주소(`ShellUtils`·`Uri`): `--clean`(세션 복원 안 함), `--uri lumimd://open?…`(다른 인자 모두 무시, 받는 쪽 엄격 검증 — 장치·네트워크·점 조각·스트림·문서 확장자 등, 2단계 폴더 이름은 탐색기 뿌리로, 줄 이동). 사례 `uri.json` 56건 통과(만들기 사례는 묶음 L 의 `build_open_uri`로). OS 스킴 등록은 설치 프로그램 몫, `--mcp`·`--restart-after`는 알아보기만
  - 설정 「파일·그림」 쪽: 그림 이름 접두어·대체 텍스트·웹 그림 받기 `[image]`, 기본 문서 폴더(저장 창)·최근 파일 개수 1~8 `[library]`, 설정 폴더·설치형/포터블 표시, 로그 수준·보관 일수 `[diag]`(다음 실행부터). 설정 > 외부 도구(`Plugins` 일부): Pandoc 찾은 자리·판·경로 지정 `[tools] pandoc_path`·설치 안내 열기, kordoc 은 지원 안 함 표시 — 2026-11-07 도구 메뉴의 별도 대화상자에서 설정 대화상자 「외부 도구」 쪽으로 옮김(파일 연결도 「파일 연결」 쪽, 명령 `tools.external`·`tools.file_assoc`은 그 쪽을 연다)
  - 못 한 것·평가: 임베드 `![[…]]`(`Embed`, 미리보기 쪽), 실시간 표 툴바(`LiveTable`), HWPX 그림·수식 개체, Pandoc·kordoc 자동 내려받기(고정 판·SHA-256 표가 없어 안 함), 암호 문서(`PasswordForm` — kordoc 전용이라 해당 없음), PlantUML(순수 Rust 구현 없음·원격 서버 금지), 프록시(켜면 DNS 사설 주소 검사가 빠져 `lumi-rest` 변경 필요), 사용자 폴더 옮기기, 주소 열기 기록(`UrlForm`), 미리보기 본문 폭·속성 표시
  - 시험: `cargo test -p md-studio-insert`(단위 35 + 사례 4벌) · `-p md-studio-export`(hwpx_import 4, hwpeqn 6 + 사례 63) · `-p md-studio-files --test uri_specs` · `-p md-studio --bin MDStudio media_prefs`. **화면 확인은 못 함**(빌드 폴더의 실행 파일을 다른 작업자가 띄우고 있었음 — 그림 창 끌기·HTML 표 창·설정 쪽 모두 실제 화면 미확인)

- 창·편집 그룹·링크·찾기·기록(묶음 J, 순수 규칙 `modules/nav` = `md-studio-nav` 단위 13 + 원본 사례 3벌, 화면 `src/area/groups.rs`·`src/nav_links.rs`·`src/find_panel.rs`·`src/find_replace.rs`·`src/context_bar.rs`·`src/history_panel.rs`):
  - 편집 그룹(`GroupTree`·`GroupSplitBar`·`EditorLayout`·`MainForm` 그룹 부분): 창(W) 메뉴·탭 문맥 메뉴 — 오른쪽으로 분할·아래로 분할(지금 탭을 새 그룹으로, 탭 둘 이상·그룹 16개까지)·다른 그룹으로 이동(돌기)·그룹 병합(보던 문서가 앞)·다음 그룹으로. 탭을 다른(또는 제) 그룹 본문에 끌어 놓으면 가장자리 1/4 띠 = 그쪽으로 나누어 옮기기, 가운데 = 그 그룹으로(놓을 자리 반투명 표시), 탭 줄 안 끌기 = 그룹 안 차례. 분할선 끌기(0.1~0.9·양쪽 최소). 지금 그룹은 탭 줄 위 주색 줄, 그룹을 누르면 그 그룹이 입력을 받음. 빈 그룹은 걷힘. 평평한 탭 목록은 그대로(스크립트·MCP·세션), 배치는 세션 `editorLayout`(판 2 JSON, 판 1 읽기 — 원본 사례 grouptree 47·editorlayout 17건 통과). 화면 확인: 세션 배치로 두 그룹 복원·저장 왕복(캡처). **탭 끌기·분할선 끌기·메뉴 누르기는 실제 마우스로 확인 안 함**
  - 링크 따라가기(`LinkScan` Ctrl+클릭·`LinkResolve`): Ctrl 을 누른 채 링크 위 = 링크 전체 밑줄, 누르면 따라감(포크 편집기 정의 공급자 + `show_document`), 떠 있는 문맥 도구·명령 팔레트(이동 메뉴 항목은 2026-11-06 뺌). 위키 `[[이름#제목|별칭]]`·`.md` 상대 링크 → 문서 옆 → 탐색기 뿌리 상대 → 뿌리 아래 이름 뒤지기(너비 우선·숨김 폴더 제외·2만 개, 바깥 스레드) — 뿌리 있는 이름·뿌리 밖은 거절, 열린 뒤 `#제목`(글·슬러그)·`#^블록` 줄로. `#앵커`·`[[#절]]` 은 지금 문서 안, `http(s)`·`mailto` 는 브라우저(그 밖 스킴은 열지 않음), 그림 등 로컬 파일은 문서 폴더·뿌리 아래일 때만 OS 앱. 못 찾은 위키링크는 「만들까요?」 → 문서 옆에 `# 이름` 으로 만들고 엶(원본은 알리기만). Ctrl+클릭 실제 입력은 확인 안 함(자동 입력 한계), 미리보기 안 문서 링크 누르기는 연결 안 함
  - 찾기(`SearchQuery`·`FindInFilesFrame`·`FindResultList`): 검색어 연산자 `path:`·`file:`·`line:(a b)`(옵시디언 뜻, 원본 사례 searchquery 13건) + `-낱말`·`-"구절"`·`-path:`·`-file:`(제외, MDStudio 보강 — `-` 뒤가 글자·따옴표·괄호일 때만, `-1` 은 낱말). 엔진에는 연산자 뗀 나머지, 경로·줄 조건은 결과에서 거름(줄 조건은 결과 미리 보기 글 — 200자 넘게 잘린 줄은 잘린 부분을 못 봄). 결과: 파일 머리 ▸ 접기·모두 접기/펴기·정렬(찾은 차례·경로·일치 수). **결과 바꾸기**(원본 목록은 읽기 전용 — 보강): 바꾸기 단추 → 바꿀 글 → 미리 보기(줄마다 −/+, 줄·파일 체크 끄기) → 바꾸기 = 파일을 탭으로 열어 편집기 편집 한 번(탭마다 Ctrl+Z 한 번, 저장하지 않음, 적용 때 탭의 지금 글로 다시 맞춤), 정규식이면 `$1`, 300파일 상한. 실제 화면 확인 안 함
  - 떠 있는 문맥 툴바(`ContextBars`): 고른 글(한 줄) 위 굵게·기울임·취소선·코드·링크, 캐럿이 표 안 = 표 머리 위 표 편집·맞추기·압축·탭 구분 복사, 수식 = 수식 편집, 그림·링크 = 링크 편집·따라가기. 선택이 0.3초 멈춘 뒤 띄움(끄는 동안 깜빡이지 않게), 위에 자리 없으면 아래, 판정은 (편집기·선택·글 길이)가 바뀐 때만. 보기 > 떠 있는 문맥 도구(`[nav] context_bar`, 기본 켬). 화면 확인: 표 캐럿 → 표 툴바(캡처). 원본과 다름: 표 행/열 넣기·지우기 단추 대신 표 편집 창, 읽기 전용 문서에서 감추기 없음
  - 기록 「더 보기」(`HistoryController`): 목록 끝 단추로 다음 200개(그 사이 생긴 커밋으로 밀린 판은 거름)
  - 다른 묶음이 맡은 것: 개체 편집 Ctrl+Enter·읽기 전용·블레임 표시(묶음 L `cmd_gaps.rs`). 설정 「Git 경로」 칸은 없음
  - 못 한 것: 탭 떼어 내기(`DocWindow`, 주 창으로 이동) — 탭의 편집기가 만든 창에 묶인 구독·초점을 다른 창으로 옮길 길이 없어 새 창에 탭을 다시 짓는 설계가 필요(평가만). `ScopeText` 문구는 키만 둠
  - 시험: `cargo test -p md-studio-nav`(단위 13 + 사례 3) · `cargo test -p md-studio --bin MDStudio -- nav_links`(1) · `-p md-studio-files`(세션)

- 미리보기 잔여·편집기 설정·HWPX 개체·창(묶음 N, 순수 규칙 `modules/preview`의 `embed`·`livetable`·`links`, `modules/export/src/hwpx.rs`, 화면 `src/preview_more.rs`·`src/look_prefs.rs`·`src/doc_window.rs`·`src/manage/editor_prefs.rs`, 포크 `text/lumi_wiki_links.rs`·`input/editor/lumi_editor_look.rs`):
  - 끌어오기(`Embed`): 줄을 통째로 차지한 `![[문서]]`·`![[문서#제목]]`·`![[문서#^블록]]` 을 미리보기 안에 펼친다(머리 줄 누르면 그 문서로). 원본 규칙(절 오리기·깊이 4·64개·20만 자·돌기 끊기·맨 바깥 폴더 기준)에 더해 **문서 폴더 안 `.md`·`.markdown` 만**. 못 끌어오면 까닭 한 줄. 대상 파일만 바뀐 것은 이 문서가 다시 파싱될 때(타자·설정) 보인다
  - 미리보기 안 링크 누르기(`LinkScan` 미리보기 쪽): `[..](다른.md)`·위키링크 `[[…]]`·그림 링크·`#앵커` 를 편집기 Ctrl+클릭과 같은 길로(그 미리보기의 문서 폴더 기준, 못 찾은 위키링크는 만들기 제안). 위키링크는 포크 `MarkdownExtensions::wiki_links` 가 글자 그대로 둔 채 링크 표시만 단다(인라인 개체가 아니라 줄바꿈 그대로). 별칭은 따로 보이지 않고 `[[대상|별칭]]` 글 그대로
  - 표 아래 도구(`LiveTable` 몫): 정렬 ▾(열마다 오름/내림 — 원문 표 행을 다시 씀, 수·통화·`%`는 수로, 빈 칸은 뒤, Ctrl+Z 한 번)·복사(탭 구분)·편집...(캐럿을 그 표로 옮기고 표 편집 창). 미리보기가 원문보다 늦으면 하지 않고 알림. 원본의 소스 편집기 안 표 위젯(칸 폭 맞춰 그리기)은 아님
  - **실시간 미리보기 모드 부활(2026-11-08)**(`LivePreview`·`ToggleLivePreview`·`LiveTable`): 2026-11-06 제거를 되돌려 HEAD 의 `live_preview.rs`·`live_blocks.rs`·`live_window.rs`·`live_boxes.rs`·`modules/preview/src/{livemark,liveblock}.rs`·`segment::scan_segment` 를 되살렸다. **편집기만 보기일 때만** 그린다(나란히·미리보기만은 걷고 설정은 그대로, 돌아오면 다시 — `live_window::on_for`), 기록 비교가 열린 탭은 쉰다. 켜고 끄기: 원본처럼 **상태 표시줄 「실시간 미리보기」 칸**(눈/눈 감은 아이콘, 꺼지면 흐림, 편집기만 보기가 아니면 누를 수 없음 — `live_preview::status_chip`)·보기 > 편집기 표시 > 실시간 미리보기(L, `menu_layout.rs` 자리)·설정 > 미리보기·완성. 원본에 단축키 없음(같게). 설정 키 `[editor] live_preview` 하나(같은 날 원본처럼 고침: 하위 `[display] live_preview_hide/_reveal/_blocks` 는 없앴다 — 옛 파일에 꺼짐으로 남아 표기가 보이고 표가 원문이던 원인, `ui_tests/live_parity.rs`). 새로: 표 위젯 도구 단추(원본 `PaintTableZone` — 마우스가 표 위일 때 오른쪽 끝에 [표 맞추기][TSV 복사][이미지로 복사][표 편집], 읽기 전용이면 복사 둘). 블레임 줄 끝 글은 `blame_inline.rs` 그대로. 시험: UI 22(`ui_tests/{view5b,live_window,live_view6,live_widgets}.rs`)·preview `live_scan_matches_whole_scan`·측정 `perf_live_preview_big_document`(무시).
  - ~~실시간 미리보기 모드(`LivePreview`·`ToggleLivePreview`)~~ — **제거됨(2026-11-06 사용자 결정)**: 미리보기 렌더러와 모양이 달라 의미가 적어 편집기 안 꾸밈·표기 감추기·소스 안 위젯(제목 배율·목록 기호·할 일 상자 클릭·표·수식·그림·인용·알림·수평선·코드 블록)을 모두 지웠다(`live_preview.rs`·`live_blocks.rs`·`live_window.rs`·`live_boxes.rs`, `modules/preview` `livemark`·`liveblock`). 보기 형태(편집기·나란히·미리보기만)와 미리보기 창은 그대로. 블레임 줄 끝 글은 `src/blame_inline.rs` 로 옮겼다. 예전 기록은 docs/75-md-live-preview-segment.md
  - 미리보기 → 편집기 굴림 맞추기(`PreviewSync` 반대 방향): 마우스가 미리보기 위에 있을 때 맨 위 블록이 바뀌면 편집기를 그 원문 줄로(줄 × 줄 높이 어림이라 긴 줄이 감긴 문서는 조금 어긋남). 우리가 미리보기를 굴린 뒤 0.4초는 무시해 핑퐁 없음. 설정으로 끔
  - 각주 참조 누르기: 묶음 F 코드 점검(바꾼 것 없음, 화면 확인 안 함)
  - 코드 블록 구문 색: `Cargo.toml` 에서 MDStudio 만 rust·python·bash·typescript(tsx 포함)·css·html·yaml·toml·go·java 를 켬(워크스페이스 공통 SQL·JS·XML·C·Markdown 에 더해). 크기 [측정, 정적 라이브러리 `.a`(의존 opt-level 2) 크기 합 = 실행 파일 증가 상한]: typescript 3.05MB·bash 1.46·rust 1.21·python 0.54·java 0.50·go 0.27·yaml 0.25·css 0.15·html 0.06·toml 0.05 = **약 7.2MB**. 릴리스 실행 파일 실측은 안 함. C++·C# 은 표가 커서 뺐다. ★워크스페이스를 한꺼번에 빌드하면 cargo 기능 합치기로 SQLStudio 에도 들어간다(앱별 `-p` 빌드는 아님). 화면 확인: ```` ```rust ```` 블록에 색
  - `LiveSvg`: PlantUML 은 그대로 안 함(순수 Rust 구현 없음·원격 서버 금지, 묶음 K 평가)
  - HWPX 그림·수식 개체(`HwpExport`·`HwpEqn`): 문서 폴더 안 PNG·JPEG·GIF·BMP 는 `BinData/imageN.*`(같은 파일은 한 번) + `hp:pic`(글자처럼, 96dpi 1px = 75 HWPUNIT, 본문 폭·쪽 높이 2/3 에 맞춰 줄임), 수식은 `hwpeqn::tex_to_hwp` → `hp:equation`(`Equation Version 60`·`HYhwpEQ`·글자 색). XML 꼴은 원본 엔진 sc_rhwp.dll 로 그림·수식을 넣어 저장한 참조 문서와 맞춤. 확인: 원본 엔진이 우리 파일을 열어 1쪽·그림 1·수식 2(스크립트 그대로)로 다시 저장하고 PDF 로 그림·분수·근호를 그림(손 확인, `examples/hwpx_sample.rs` + 스크래치 파이썬). 우리 HWPX 가져오기로 그림 왕복 시험. 수식 크기는 글자 수·분수 겹으로 어림(원본 엔진은 조판해 잼). 옮기지 못한 수식·표 칸 안 그림·수식·WebP/SVG 는 예전처럼 글(알림에 수식 수 추가). **한글 프로그램으로 연 확인 없음**
  - 설정 「미리보기·완성」 쪽(`src/look_prefs.rs`): 소스 편집기 — 줄 간격(1~3, 편집기 요소 `line_height`)·오른쪽 안내선(칸 수, 포크 `set_margin_guide`)·커서 줄 강조(포크 `set_active_line_highlight`)·마크다운 린트(편집기 진단·「문제」 탭)·실시간 미리보기·찾은 텍스트 색(테마/노랑/주황/초록/파랑, 포크 `set_search_match_color`)·박스 트리 선 모양, 미리보기 — 본문 폭·속성 표시·표 도구·끌어오기·미리보기 → 편집기 맞추기, 자동 완성 — 저절로 열기·코드 언어·문법 조각·이모지/기호·링크 대상. 하지 않은 칸: 확대 상한(셸 공용 `lumi-shell` 몫), 구문·제목 색 고르기(테마 토큰 그대로 — 테마 편집기가 없음)
  - 눈금자(`ToggleRuler`): 평가만 — 편집기 위 칸 눈금 띠는 거터 폭·가로 스크롤 자리가 필요한데 포크가 공개하지 않아 안 함. 줄 길이 용도는 오른쪽 안내선으로
  - 새 창에서 미리보기(`DocWindow` 다시 평가): 창 > 새 창에서 미리보기(탭 문맥 메뉴에도) = 같은 문서의 **읽기 전용 미러**(그 탭 편집기를 지켜보는 새 미리보기, 주 창에서 고치면 따라감, 탭이 닫히면 마지막 글 + 알림 줄). 편집기째 옮기기는 안 함 — 실행 취소 기록이 포크 내부라 새 창 편집기로 넘길 수 없다. 화면 확인 안 함(새 창이 앞 창이 되어 시험 입력이 섞일 수 있어 띄우지 않음)
  - 시험: `cargo test -p md-studio-preview`(26, 새 embed 5·livetable 2·livemark 2·links 1) · `-p md-studio-export --lib hwpx`(11, 새 4) · `-p md-studio --bin MDStudio -- look_prefs editor_prefs preview::`(4). 포크 단위 시험(`lumi_wiki_links`·`lumi_editor_look`)은 포크 작업 공간에서 돌림(결과는 보고). 화면 확인(PrintWindow): 위키링크 링크 표시·누르면 `다른.md#둘째` 로 열림, 끌어오기 절, 표 정렬 ▾ → 원문 정렬, rust 색

- **(2026-11-13 제거)** 아래 편집기 매크로는 기능째 지웠다(사용자 결정: 효용이 크지 않다). 코드 `src/macros/`·공용 크레이트 `lumi-editor-macro` 없음 — 당시 기록으로만 남긴다.
- 편집기 매크로(2026-11-05, SQLStudio 「편집기 매크로」 이식, 화면 `src/macros/`, 모델은 공용 크레이트 `crates/core/editor-macro` = `lumi-editor-macro` — SQLStudio 도 같은 코드)
  - 도구 > 매크로(R) ▸: 녹화 시작/중지 Ctrl+Shift+R · 마지막 매크로 재생 Ctrl+Shift+M · 여러 번 재생(비우면 파일 끝까지) · 마지막 매크로 저장 · 매크로 관리 · 매크로 단축키 1~9(기본 Ctrl+Alt+1~9, 칸 20개는 단축키 설정; 메뉴 항목은 2026-11-06 뺌). 재생은 Ctrl+Z 한 번, 읽기 전용 탭은 거절
  - 기록: 친 글(IME 확정만)·포크 편집기 액션·허용 목록 명령(`src/macros/mod.rs` `ALLOWED_COMMANDS`: 표준 편집·다음/이전 찾기·`editor.*` 줄/대소문자/주석/캐럿·**서식 `format.*` 18개**). 대화상자·저장·닫기·파일·삽입·실행 취소는 기록하지 않음, 녹화 대상 편집기에 초점이 있을 때의 키만. 녹화 중 칩은 편집기 도구 모음 끝
  - 보관: 데이터 폴더 `macros.toml`(`lang = "md" | "all"`, SQLStudio 파일과 형식 같음 — SQL 매크로 파일은 `lang` 이 달라 깨진 파일로 봄)
  - 시험: `cargo test -p lumi-editor-macro`(4) · `-p md-studio --bin MDStudio -- macros`(단위 2·UI 3). 화면 확인 안 함

## 시험

- 전체: `cargo test -p md-studio --bin MDStudio` (앱 UI 시험만: `… --bin MDStudio ui_tests`). 순수 규칙은 모듈 크레이트마다(`-p md-studio-document` 등).
- **앱 UI 시험**(`src/ui_tests.rs` + `src/ui_tests/*.rs`, 방식은 SQLStudio `ui_tests` 와 같다): 실제 앱(`crate::launch`)을 GPUI 시험 문맥의
  머리 없는 창에 띄우고 명령(`lumi_shell::dispatch`)·키 입력(`simulate_keystrokes`)을 흉내 낸다. 실제 키보드·마우스·다른 창은 쓰지 않는다.
  - 격리: 설정은 시험마다 임시 폴더(`SettingsStore::open_at`), 데이터 폴더(세션·북마크·잠금)는 시험(스레드)마다 임시 폴더(`crate::data_dir`
    — 앱은 `MDSTUDIO_DATA_DIR`도 따른다), 키 저장소 서비스 `MDStudio-uitest`, 단일 실행 끔. 사람의 `%APPDATA%`·`%LOCALAPPDATA%\MDStudio` 는 건드리지 않는다.
  - 안정화: 움직임 끔(`set_reduce_motion`), 문구 카탈로그는 프로세스에서 한 번, 기다림은 `wait_until`(시험 시계를 돌리며 조건까지).
  - 범위: `catalogs`(모든 명령·메뉴 경로 ko 문구, ko↔en 키 같음) · `menus`(메뉴 막대·모든 팝업이 패닉 없이 만들어짐, 같은 단계 접근 키 겹침·누락,
    영어 접근 키는 이름 안 글자, 빈 묶음 구분선, 문서 없을 때 흐림) · `keymap`(3키 이하·예약 키, 레지스트리 충돌 + 의도된 겹침 목록, 실제 초점
    자리(편집기·탐색기)의 같은 깊이 숨은 충돌과 대표 키 승자, 편집기에서 키 → 명령) · `flows`(서식 18개, 새 문서 → 저장(경로 대화상자) → BOM·줄 끝
    → 닫기 확인 [저장] → 다시 열기, BOM·LF 유지, 찾기·다음 찾기·줄로 이동, 목차 따라감, 다음 제목, 새 문서·닫기·모두 닫기, 탐색기 열기, 표 CSV
    붙여넣기·맞추기·TSV 복사, 그림 붙여넣기 → `.assets`, HTML·PDF 내보내기 파일, 편집 그룹 나누기·병합,
    편집기 나누기 미러, 세션 저장·복원, 설정 값 저장·설정 대화상자, F1 사용 설명서·정보) · `reentry`(탭 영역·탭·편집기를 갱신하는 도중에 모든
    명령의 판정 함수·메뉴·팝업을 만들어도 패닉 없음) · `dialogs`(대화상자 여는 모든 자리의 F1 문맥·도움말 쪽, 단추 역할 자리, 대화상자 25개를
    실제로 열어 초점이 대화상자 안·Esc 로 닫힘) · `strings`(카탈로그를 거치지 않은 한글·영어 화면 글, 허용 목록은 이유와 함께).
  - 접근 키 표 찍기(고를 때): `cargo test -p md-studio --bin MDStudio dump_access_key_table -- --ignored --nocapture`.
- 알려진 한계: 실제 마우스 끌기·IME·OS 대화상자·새 창이 앞 창이 되는 동작은 시험하지 않는다(흉내만). 찾기 칸이 처음 초점인 대화상자(오픈소스
  라이선스·서식으로 새 문서)는 Esc 가 칸에 먹혀 닫히지 않는다(포크 입력란 `clean_on_escape` — 시험의 `ESC_FIRST_CLEARS_SEARCH` 목록, 공용
  동작이라 고치지 않음). 판정 사본(`area::DocsState`)의 「고른 글 있음」은 탭 영역이 다시 그릴 때 갱신된다(선택만 바뀌면 메뉴가 늦을 수 있음).

남은 것(원본 유닛 → 계획): 탭 떼어 내기(`DocWindow` — 묶음 N 은 읽기 전용 미러만), 눈금자, 실시간 미리보기의 표기 감추기·표/수식 덧그리기,
Git 커밋·스테이징(`Git*` 나머지). (MCP `open_document` 변환 열기는 2026-11-08 MCP 검토에서 들어왔다.) (AI 제공자 여러 개·에이전트 모드는 묶음 M 에서 들어왔다 — 위 AI 줄의 묶음 M.)

공용으로 옮긴 것: `lumi_shell::choice`(고르기 대화상자), `lumi-filetree`(파일 트리 모델). 아직 복사본이 남은 것: 미리보기 링크·그림 규칙(`preview.rs` ↔ SQLStudio `file_lang::markdown`).

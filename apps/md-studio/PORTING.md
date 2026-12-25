# MDStudio 이식 감사표

> **이 문서를 쓴 뒤 바뀐 것(2026-11-12~13, 상세는 `docs/82-progress-log.md`)** — 아래 본문은 쓴 때의 기록이라 고치지 않았다. 지금 앱과 다른 곳:
> - **메뉴 막대**: 파일·편집·검색·서식·보기·도구·창·도움말 여덟(삽입은 서식에, 이동은 검색에 합쳤고 AI 메뉴는 없다). 본문의 「삽입 >」·「이동 >」·「편집 > 표 ▸/줄 ▸/선택 ▸」·「도구 > 단축키 설정...」 경로는 옛 것이다.
> - **없앤 기능**: 클립아트, 목차 삽입·AI 목차, 수식 편집 창(`insert.math`·`math_ui`·`math_slots`), Mermaid 전용 편집 창과 종류별 삽입 메뉴(「다이어그램」 한 항목), 선택하여 붙여넣기 류·클립보드로 새 문서·CSV 를 표로 붙이기, 창 > 새 창에서 미리보기(읽기 전용 미러), 창 > 탭 그룹 ▸ 하위 메뉴(나누기 둘만), 대소문자 바꾸기 메뉴(명령 팔레트에만), 한영 자동 전환(→ 단축키 「한영 변환」 Ctrl+Alt+H), 기본 플러그인 Slack 보내기·GitHub 안건.
> - **숨긴 기능(코드는 있음)**: 업데이트 확인·설치, Git 가져오기·풀·푸시, 아래한글 .hwp 내보내기, 앱 안 Pandoc 내려받기, MCP 연결 조각 Gemini CLI·VS Code·Cursor, 문서 주소 복사(`lumimd://`).
> - **이름**: 보기 > 도구 창의 「Git」 → 「변경 내역」, 「Git 변경 창」 → 「Git 변경」, 「떠 있는 문맥 도구」 → 「미니 도구 모음」. 대화상자 버튼은 확인/취소/예/아니요.

원본 `E:\Works\PROJECTS\LumiMarkdownEditor\src`(LumiMD)의 유닛과 명령을 MDStudio 코드와 견준 표다.

**기준**
- 2026-11-03, 커밋 `406f714d` 무렵의 작업 트리에서 처음 감사했다. 2026-11-04 9차 G(아래 절)에서 8줄을 완료로 고쳤다. **2026-11-04 8차 F 에서 「부분」·「미구현」 줄을 원본 Delphi 코드
  (`E:\Works\PROJECTS\LumiMarkdownEditor\src`)와 다시 대조**해 고쳤다(커밋 `96baae46` 무렵, 8차 E 작업자 커밋 `9e17cefd` 포함).
- 예전 「(미커밋)」 표기는 모두 커밋된 코드라 지웠다.
- 상태는 md-studio 코드를 grep 하고 열어 확인한 것만 적었다. README 주장만으로 정한 것은 없다.
- 「부분」의 빠진 것은 대응 코드를 찾지 못한 것이다. 화면을 실행해 확인한 것이 아니다.
- 1절 집계는 표의 상태 칸을 스크립트로 세어 맞춘다(13차: 표 147줄 = 완료 136 · 부분 0 · 미구현 0 · 해당 없음 11 — 12차의 134/2/0/11 에서 Kordoc·PasswordForm 부분 → 완료, 세는 스크립트는 13차 절. 12차 감사: 11차의 134/0/0/13 에서 BusyForm 해당 없음 → 완료, PasswordForm 해당 없음 → 부분, Kordoc 완료 → 부분).
- 경로는 `apps/md-studio/` 기준이다.

## 1. 유닛(147개: `LumiMD.*.pas` 146 + `SCResStrings.LumiMD`)

| 상태 | 개수 |
|---|---|
| 완료 | 136 (9차 G: AiChat·Commands·DocWindow·LiveScan·MainForm·MathImage·Settings·SourceConfig 가 완료로, 9차 H: LivePreview, 10차: Kordoc·LiveSvg·Plugins·Product·Settings.Ui, 11차: HwpDoc, 12차 감사: BusyForm — Kordoc 은 부분으로, 13차: Kordoc·PasswordForm — HWP 3.0 들여오기·암호, 2026-11-08: LivePreview 는 11-06 제거 뒤 부활해 완료 그대로) |
| 부분 | 0 (13차: 12차 감사의 Kordoc·PasswordForm 2줄을 HWP 3.0 구현으로 완료 — 13차 절) |
| 미구현 | 0 |
| 해당 없음 | 11 (11차: Account·AccountPopup — 원본에서도 쓰이지 않던 코드, 근거는 그 줄. 12차 감사: BusyForm·PasswordForm 이 빠짐) |

| 유닛 | 상태 | 위치 | 비고 |
|---|---|---|---|
| AboutForm | 완료 | 셸 `app.about`, src/manage/licenses.rs | 정보 창은 셸 공용, 오픈소스 고지는 별도 창 |
| Account | 해당 없음 | — | 계정 서버 로그인(`SCAccount`·`SCAccount.Login`, 원본 셸 「로그인」 단추). **(11차) 원본에서도 쓰이지 않던 코드 — 원본 줄 근거**: ① 로그인 단추를 세우는 줄이 주석이다 — `LumiMD.MainForm.pas` 3917줄 `// AShell.Caption.Help.Login(TSCAccountLoginDialog);`(3913줄 「캡션바의 도움말(「?」)·로그인 단추는 감춰 둔다(사용자 지시 2026-10-12)」). ② 그래서 `Login` 이 nil 이다 — `COMPONENT\controls\src\SCMainForm.pas` 260~263줄 「빌더의 `Caption.Login` 으로 켰을 때만 `Assigned`」. ③ `TMdAccount` 는 그때만 만든다 — `LumiMD.MainForm.pas` 3042~3049줄(`if not Assigned(LLogin) then Exit;` 뒤에 `TMdAccount.Create`). ④ 단추를 되살려도 붙을 서버가 없다 — `LumiMD.Product.pas` 139줄 `MD_ACCOUNT_URL = ''`(「비어 있으면 소켓을 열지 않는다」), 144줄 `MD_ACCOUNT_DEMO = True`(「아무 아이디/비밀번호 넣어도 바이패스」 임시 데모), 130줄 `MD_PUBLIC_KEY_B64 = ''`(토큰 검증 키 없음). 서버가 생기면 그때 이식(원본은 로그인하면 빈 사용자 이름·이메일을 계정 값으로 채움) |
| AccountPopup | 해당 없음 | — | 계정 아바타 팝업 카드. **(11차)** `LumiMD.AccountPopup` 을 쓰는 곳은 `LumiMD.Account` 하나뿐이다(`uses` 52줄, `MdCreateAccountPopup` 89줄 — 원본 src 전체 grep). Account 가 원본에서 만들어지지 않으므로(Account 줄 ①~③) 이 카드도 뜬 적이 없다 |
| AiChat | 완료 | src/ai_chat.rs, src/ai_ui.rs, src/ai_agent.rs, src/ai_providers.rs, modules/ai/src/{history,preset,prompt}.rs, modules/mcp/src/agent.rs, 공용 `lumi_shell::ai_chat` | SQLStudio AI 채팅 패널과 같은 구성(머리·카드·작성부·슬래시·입력 기록·Ctrl+F2), 제공자 7개, 에이전트 모드(CLI·HTTP, 읽기 도구 11개). (8차 F 실검증) HTTP 제공자 도구 왕복을 실제 Ollama(qwen3-coder:30b)로 확인 — 아래 「실검증」 절. **(9차 G) 대화 기록 SQLite**(원본 `SCAIChatHistory.SQLite`·`ChatGetHistoryScope`): 설정 폴더 `ai-chat-history.db`(`ai_conversations`·`ai_messages`), 범위 = 활성 문서 경로(저장 안 한 문서는 빈 범위), 답이 끝날 때마다 저장(원본 기본과 같이 켬 — `[ai.chat_history] save`), 보존 30일·빈 대화 지우기(`retention_days`, 원본 `DEFAULT_RETENTION_DAYS`), 제목 첫 질문 50자, 대화 목록(지금 문서 / 모든 문서)·열기·삭제, 설정 > AI 「대화 기록」(저장 끔·보존 기간·[대화 기록 지우기]), 예전 JSON 대화는 한 번 옮김. 실제 CLI 대화 왕복은 사용자 계정 비용·정책 때문에 부르지 않았다(감지만 — 기능 갭이 아니라 검증 범위) |
| AiEdit | 완료 | modules/ai/src/textpos.rs | (6차 B 재분류) 원본 `MdAiPlanReplace`·`MdAiPlanEdits` 의 거절 규칙(빈 찾을 글·없음·여럿·범위 밖·겹침·편집 없음)을 그대로 두고 **줄 범위 대신 바이트 범위**로 낸다. 원본이 줄 갈아 끼우기를 쓴 까닭(AI 편집 하나 = 되돌리기 한 걸음)은 편집기 `apply_edits` 한 번으로 같게 지켜진다 |
| AiServer | 완료 | src/mcp_ui.rs, modules/mcp | (MCP 검토 2026-11-08) `CanWrite`: 읽기 전용 탭은 쓰기·넣기·되돌리기 거절(묻지 않음, 확인 뒤에도 다시 봄). 확인 창은 기한·끊김이면 닫고 늦은 허락은 무효. 쓰기·앱 도구 뒤 문서 사본 즉시 갱신 |
| AutoFix | 완료 | modules/editing/src/autofix.rs, modules/structure/src/lint.rs, src/editing/tools.rs | (5차) 원본 린터(`TextEditor.SCMarkdownLint`, rumdl)의 **기본 켬 11규칙**(`SC_MDLINT_DEFAULT_RULES`: 고치는 8 + MD042·MD045·MD057)을 모두 낸다 — MD057(없는 로컬 파일, 문서 폴더가 있을 때만) 추가(`lint::report_with_files`). 자동 교정은 린트 문제 전부를 받아 답이 문서 밖인 것을 「직접 고쳐야 함」으로 센다(원본 `Unfixable`). 원본의 설정 파일(`.rumdl.toml`·`.markdownlint.json`)로 규칙 더 켜기는 없음 — rumdl 을 링크하지 않음(의존 트리가 크고 85규칙 중 기본은 11개뿐) |
| BibleRef | 해당 없음 | modules/structure/src/fences.rs | **이식 안 함(사용자 결정, 2026-11-04)** — 성경 구절 링크 표기. 앞서 옮긴 순수 규칙만 남아 있고 미리보기에 연결하지 않는다 |
| BlockMap | 완료 | modules/preview/src/blocks.rs | 미리보기 블록 지도 + (6차 B) **기록 비교 띠**: 두 판의 맨 위 블록 짝(`MdBlockDiff` — 글자 그대로 견주기, 맞닿은 지우기·더하기는 앞에서부터 바뀜), 한쪽에 없는 블록의 자리(`AnchorY`), 1px 남기기, 짝 블록 스크롤 맞춤(`MdBlockCounterpart`), 베지어 띠(더함 초록·지움 빨강·바뀜 강조색). (7차 C) **띠 누르기**(`MdBandHit` → `blockdiff::band_hit`·`band_targets`: 누른 점이 곡선 가장자리 사이인 띠의 블록 짝을 두 쪽 맨 위로) — **2026-11-06 기록 창 미리보기 비교째 제거**(`blockdiff`·띠 삭제, 사용자 승인) |
| BlockRef | 완료 | modules/nav/src/blockref.rs, modules/nav/src/resolve.rs, modules/preview/src/embed.rs, modules/structure/src/complete_extra.rs | (5차) `MdListBlocks`·`MdFindBlock`·`MdCutBlock` 이식: 홀로 선 `^아이디`는 위 블록(코드 울타리면 울타리째), 목록 항목·제목은 그 줄, 문단은 위로 빈 줄·제목·코드 직전까지, 대소문자 무시, 앞맺음·울타리 안 제외. `[[문서#^아이디]]`·`[..](문서.md#^아이디)` 따라가기는 블록 **첫 줄**로(예전: 아이디가 붙은 끝 줄, `x^id` 도 잘못 맞음), `![[문서#^아이디]]` 끌어오기도 같은 범위, 못 찾으면 블록/제목을 갈라 알림. 사례 blockref.json 29건(웹뷰 주소 풀이 2건 제외). 다른 문서 블록 **완성**은 원본도 걷어냄(이 문서 `[[#^` 만) |
| BottomDock | 완료 | src/find_panel.rs | |
| BoxTree | 완료 | modules/editing/src/boxtree.rs | |
| BusyForm | 완료 | src/area.rs | (12차 감사) 원본 「문서를 여는 중…」(`MainForm` `BeginDocumentLoad`·`BusyTick`, `BUSY_SHOW_TICKS` 3 × 110ms ≈ 0.33초가 지나도 안 끝났을 때만 표시, 1035·1693·5821~5855줄): 파일 읽기·해독을 배경 스레드에서 하고 0.33초 안에 끝나면 예전처럼 곧바로(동기) 탭, 넘으면 탭 영역 맨 위 한 줄 띠(도는 표식 + 「문서를 여는 중… 이름」, 떠 있는 창이 아닌 안쪽 띠·둥근 모서리 없음 — 원본처럼 로고·판번호 없음)를 띄우고 다 읽은 뒤 탭을 연다. 그 사이 들어온 열기는 차례대로 뒤에. 다른 점: 원본이 잰 것은 편집기 싣기 + 미리보기(웹뷰) 첫 그림, 여기서 재는 것은 **읽기·해독뿐**(편집기 만들기는 UI 스레드에서 동기라 그동안은 그릴 수 없다). 원본 20초 포기 안전망은 없음(읽기 스레드는 늘 끝난다 — 네트워크 드라이브가 멈추면 띠가 남는다). 시험 `ui_tests::k11::slow_open_shows_opening_strip_then_tab` |
| CaptionBadge | 완료 | 셸 `version_chip` | |
| CaretContext | 완료 | modules/insert/src/math.rs, links.rs, table.rs | 인라인 수식·수식 울타리·링크/그림 표기 + (6차 B) 표 칸 차례 `MdPipeCellIndex`(`table::pipe_cell_index`·`TableAt::cell_at`): 표 편집 창이 캐럿 칸에서 열리고, 표 메뉴·문맥 도구 「행 아래에 넣기」·「열 오른쪽에 넣기」가 캐럿 칸 기준(창 없이, 실행 취소 한 번) |
| ClaudeDesktop | 완료 | src/mcp_ui.rs | 파일 직접 쓰기 대신 설정 복사 |
| Clipart | 제거(2026-11-12 사용자 결정) | — | 그림 자료를 대기가 어렵다 |
| ClipartForm | 제거(2026-11-12 사용자 결정) | — | |
| ClipboardHtml | 완료 | modules/export/src/cf_html.rs | |
| CodeFormat | 완료 | modules/structure/src/codeformat.rs | |
| CodeLang | 완료 | modules/editing/src/codelang.rs, modules/editing/src/complete.rs | (12차 감사) 언어 짐작은 그대로. 울타리 이름 완성 목록은 원본이 `data/Highlighters/Markdown.json` 의 「```이름」 규칙에서 읽었다(94개, 「손으로 적은 목록을 두지 않는다」). MDStudio 는 손으로 적은 `FENCE_LANGUAGES` 26개. **(13차)** 문법이 없던 9개 중 비용이 작은 diff·lua·zig 는 포크 문법을 켰다(실행 파일 +19 KB·+48 KB·+0.67 MB [측정, 시험 프로브 exe], 새 잠금 항목 3). 나머지 6개는 켜지 않고 완성 목록에 **「강조 없음(글만)」** 으로 보인다(`complete::FENCE_PLAIN` — `text` 포함 7개, `Detail::PlainLanguage`): cpp +3.3 MB·csharp +5.2 MB·kotlin +5.6 MB·php +1.0 MB·ruby +2.0 MB(포크에 문법 있음, 합 +17 MB 라 켜지 않음), powershell 은 포크에 문법이 없다. 앱 시험 `editing::complete::tests::fence_language_details_match_the_compiled_grammars` 가 포크 `Language::from_str` 과 이 표가 맞는지 본다 — 권하면서 칠하지 않는 이름은 이제 그렇다고 알린다 |
| Commands | 완료 | 셸 ActionRegistry | 명령 144개 모두 대응(2절). (9차 G) MoveToNewWindow·MoveToMainWindow = `window.move_to_new_window`·`window.move_to_main_window` |
| ContentFence | 완료 | modules/structure/src/fences.rs, src/preview.rs | (5차) 미리보기에 보내기 전 ```` ```content ```` 울타리를 연다(`preview::prepared`, 원본 `FViewer.Markdown := MdUnwrapContentFences(…)`). 줄 수가 같아 블록 지도·줄 동기화는 원문 줄 그대로 |
| ContextBars | 완료 | src/context_bar.rs, modules/nav/src/context.rs | (묶음 J) 선택 서식 5·표 4·수식·그림/링크 단추, 선택이 0.3초 멈춘 뒤, 기준 위(없으면 아래), 보기 > 떠 있는 문맥 도구 `[nav] context_bar`. 읽기 전용 문서에서 감추기 없음, 표 행/열 넣기 단추 대신 표 편집 창 |
| CropImage | 완료 | modules/insert/src/crop.rs, src/insert/image_form.rs | 끌어 새로 그리기·손잡이 8·안쪽 옮기기·삼분할 선(묶음 K) |
| DialogSize | 해당 없음 | 셸 `dialog_kit::DialogWidth` | |
| DocOutline | 완료 | src/outline.rs | |
| DocStats | 완료 | modules/editing/src/stats.rs | |
| DocTab | 완료 | src/tab.rs, src/cmd_gaps.rs, src/blame_inline.rs, src/live_preview.rs, src/live_blocks.rs | (2026-11-06 제거 → **2026-11-08 부활**) 실시간 미리보기(아래 LivePreview 줄). 읽기 전용(코드가 고치는 길도 거절, 6차 B). 예전 「남은 것: 줄 높이·소스 안 덧그림」은 7차 D(포크 `blocks.rs` 덧그림)와 **8차 E**(포크 `row_heights.rs` 줄마다 화소 높이·캐럿 줄 큰 제목, 커밋 `e7221a8e`·`9e17cefd`)로 됐다 |
| DocWindow | 완료 | src/doc_window.rs, 포크 input/base/mirror.rs | 창 > 새 창에서 미리보기 `window.mirror_preview`(읽기 전용 미러) + **(9차 G) 편집기째 새 창으로** `window.move_to_new_window`(창 메뉴·탭 문맥 메뉴): 포크 편집기 상태는 만든 창에 묶여 엔터티를 옮길 수 없으므로(8차 F 근거) 새 창에 **고칠 수 있는 둘째 칸**을 만들어 편집기 나누기와 같은 포크 미러로 묶었다 — 포크 `mirror.rs` 가 상대 칸 작업을 그 칸의 창 안에서 연다(`set_split_peer_window`, 새 시험 `panes_in_two_windows_mirror_edits_and_share_history`). 글·실행 취소 하나(새 창 Ctrl+Z = 탭 기록), 새 창 Ctrl+S = 그 탭 저장, 편집기 + 미리보기, [주 창으로]·`window.move_to_main_window` = 새 창의 캐럿·스크롤·접힘을 탭이 받고 탭을 고른 뒤 창을 닫음(원본 MoveToMainWindow), 창을 그냥 닫아도 미러만 풀림. **원본과 다른 점**: 원본은 탭이 주 창에서 빠졌다 — 여기는 탭이 주 창에도 남고 두 창에서 함께 고친다(같은 문서 두 칸). 새 창에 가 있는 동안 그 탭의 편집기 나누기는 거절(미러 짝은 하나) |
| Document | 완료 | modules/document | |
| DocumentService | 완료 | src/area.rs, src/export/web.rs, src/hwp_import.rs, src/insert/web_images.rs, modules/export/src/{doc_import,pdf_import,pandoc}.rs | HWPX·웹 그림(묶음 K), `.hwp`·`.docx`·`.xlsx`·`.xls`·`.ods`(6차 B), `.pdf`(7차 C·8차 F). **(8차 F) Pandoc 들여오기**: 원본 `LumiMD.Pandoc` `IMPORTS` 22갈래(ODT·EPUB·RTF·LaTeX·RST·Org·AsciiDoc·ipynb·HTML·Textile·위키 셋·OPML·DocBook·man·Muse·Typst·FB2) → `gfm+tex_math_dollars`, `--wrap=none`·`--extract-media <이름>.assets`(원본과 같은 인수), 앱 변환기가 아는 갈래(`.docx` 등)는 앱 변환기 먼저, Pandoc 이 없으면 갈래를 내놓지 않고 그 파일이면 설치 안내. 실제 Pandoc 3.11 로 HTML 들여오기 확인(실검증 절) |
| EditActions | 완료 | src/insert.rs, src/cmd_gaps.rs, modules/commands/src/object.rs | 「개체 편집」 `edit.edit_object`(Ctrl+Enter): 표 → **HTML 표**(6차 B, 칸 속 그림·링크보다 먼저) → 수식 → 그림 → 링크, 아무것도 아니면 새 링크 창(원본 차례에서 목차는 2026-11-12 목차 삽입과 함께 뺌) |
| EditorLayout | 완료 | modules/nav/src/layout.rs, src/area/groups.rs | (묶음 J) 판 2 JSON(판 1 읽기), 세션 `editorLayout` 키, 사례 editorlayout.json 17건 |
| EditorPlugins | 해당 없음 | — | DLL 플러그인 로더 |
| Embed | 완료 | modules/preview/src/embed.rs, src/preview_more.rs | (묶음 N) 줄 전체 `![[문서]]`·`#제목`(같은·높은 단계 앞까지)·`#^블록`, 깊이 4·64개·20만 자·돌기 끊기, 품은 글도 맨 바깥 폴더 기준(원본 규칙). MDStudio 는 **문서 폴더 안 `.md`·`.markdown` 만**(뿌리 이름 뒤지기 안 함). 펼치기는 배경 파서, 파일은 쓴 시각·크기로 기억 — 대상 파일만 바뀌면 이 문서가 다시 파싱될 때 보인다. 못 찾은 위키링크 흐리기 없음 |
| ExplorerFolderPopup | 완료 | src/folder_popup.rs, src/explorer.rs | (6차 B) 탐색기 문맥 「뿌리 폴더 바꾸기...」 `explorer.pick_root`: OS 대화상자 대신 앱 안 폴더 목록(원본처럼 형제 폴더를 둘러보게 — 뿌리의 **부모**에서 그 뿌리가 골라진 채 연다), 위 경로 조각·드라이브, 숨김 폴더 뺌, ↑↓·→/두 번 누르기 = 들어가기·←/Backspace = 위로·Enter = 고른 폴더로 뿌리 바꾸기. 원본의 셸 트리(펼치기 나무) 대신 한 단계 목록 |
| ExplorerFrame | 완료 | src/explorer.rs | |
| ExplorerTree | 완료 | src/explorer.rs | |
| ExportController | 완료 | src/export.rs | |
| ExportForm | 완료 | src/export/dialog.rs | |
| FileWatch | 완료 | src/area/files.rs | |
| FindFileFrame | 완료 | src/find_panel.rs | |
| FindInDocFrame | 완료 | src/find_panel.rs, modules/nav/src/replace.rs, modules/files/src/find.rs | (12차 감사) 원본 세 갈래(`DocTab.pas` 123~130 `TMdSearchMode`: 그대로·와일드카드·정규식, 체크 둘이 서로 배타 — `FindInDocFrame.pas` `ModeChanged`)를 찾기 도크 「이 문서」에: 정규식 단추가 이 문서 안에서도 켜지고(예전엔 꺼져 있었다), 와일드카드 단추(`md-find-wildcard`)는 이 문서 안에만. 줄마다 한 항목·한 줄 일치 수(원본 `MdCollectFindLines`)는 예전대로. **하나 바꾸기**(`md-find-replace-one`, 원본 `FReplaceOne`) 추가 — 예전엔 없었다. 모두 바꾸기는 미리 보기 → 적용(원본은 곧바로, 줄 체크를 끌 수 있는 MDStudio 보강). 원본 화살표 사이 셈 `3/17`·이전/다음 단추는 없음(결과 줄 누르기 = 그 줄·열로) |
| FindInFilesFrame | 완료 | src/find_panel.rs, src/find_replace.rs | (묶음 J) `path:`·`file:`·`line:`·`-제외`, 바꾸기(미리 보기 → 탭에 편집 한 번). 줄 조건은 결과 미리 보기 글로 거름(긴 줄은 잘린 부분을 못 봄). (2026-11-04) SQLStudio 파일 찾기와 같은 옵션·한도·취소: 제외·숨김·.gitignore·여러 줄 정규식·범위 ▾(탐색기 폴더/지금 문서 폴더/폴더 고르기)·중지·상한 도달·최근 찾은 글(↑↓·▾, 데이터 폴더 `find_files.json`)·Everything 이름 색인(설정 문서 쪽 `[find] everything`)·키 Ctrl+Shift+F(모든 OS) |
| FindResultList | 완료 | src/find_panel.rs | (묶음 J) 파일 머리 접기·모두 접기/펴기·정렬(찾은 차례·경로·일치 수). 원본의 키보드 목록 이동·UIA 는 없음 |
| FrontMatter | 완료 | modules/structure/src/frontmatter.rs | |
| GitGutter | 완료 | src/git_gutter.rs, src/cmd_gaps.rs, modules/commands/src/blame.rs | (5차) 블레임: 원본 `SetBlame`·`BlameAt`처럼 **문서 전체 한 번** 블레임(`--contents -`, 그때 글 기억) + 그 뒤 편집은 Myers 줄 대응(`MdLineMap`)으로 옛 블레임을 찾고, 대응 없는 줄은 「커밋하지 않은 줄」(10초 지나 글이 바뀌었으면 다시 블레임). 표시는 상태 표시줄 캐럿 줄 「작성자, 언제 · 제목」(`MdBlameText`). ~~줄 끝에 글 그리기는 불가~~ → (7차 D) **보기 > 편집기 표시 > 블레임: 줄 끝에 표시**(`view.git_blame_inline`, `[display] blame_inline`, 기본 끔): 캐럿 줄 끝에 흐리게(포크 새 `line_end_text.rs`, `src/live_blocks.rs`) |
| GitLines | 완료 | src/git_gutter.rs, modules/commands/src/blame.rs | (5차) 블레임 해석·줄 대응(`parse_porcelain_all`·`BlameMap`·`line_map`). (7차 D) **변경 구간 툴팁**(`MdLineChangeHint`): 표식 위에 머물면 구간 설명 + HEAD 판 옛 줄 8줄까지(`git_gutter::change_hints`, 시험 있음). 앞선 「툴팁 고리가 포크에 없음」은 틀린 판단이었다 — 포크 거터 단추에 툴팁 인자가 이미 있었다(`set_gutter_action_handler` 둘째 인자) |
| GitLinesController | 완료 | src/git_gutter.rs, src/cmd_gaps.rs, src/history_panel.rs | (5차) 블레임 누르기(`BlameClicked`) = 이동 > 이 줄의 커밋과 비교(블레임) `go.blame_commit`: 캐럿 줄 커밋과 기록 창에서 비교(그 커밋의 옛 경로로), 커밋 전 줄은 HEAD 와(`CompareHead`). 최근 200개 밖의 판은 알림. 원본의 줄 끝 글 누르기 대신 명령(줄 끝 글 칸 없음) |
| GroupSplitBar | 완료 | src/area/groups.rs | (묶음 J) 분할선 끌기(0.1~0.9, 양쪽 최소 120px) |
| GroupTree | 완료 | modules/nav/src/tree.rs, src/area/groups.rs | (묶음 J) 나무·자리·끌어 놓을 자리(가장자리 1/4), 사례 grouptree.json 47건 |
| HelpForm | 완료 | src/help.rs | |
| History | 완료 | modules/files/src/history.rs | |
| HistoryCompare | 완료 | src/history_panel.rs | (6차 B) 이전/다음 버전 단추, 「이 판으로 되돌리기」 먼저 묻기(원본 문구)·되돌린 뒤 알림, 읽기 전용 문서·UTF-8 로 못 읽은 판 거절, 비교 뒤 문서가 바뀌면 구간 적용 거절 + 새로 고침(`SMdHistoryApplyStale`), **미리보기 비교**(두 판 TextView 나란히 + 가운데 차이 띠 + 짝 블록 스크롤 맞춤, 0.4초 서로 끌어당기지 않기). 원문 비교는 한 칸 통합 줄 비교·구간마다 되돌리기, (7차 C) **두 칸 나란히 비교**(원본 `TSCDiffViewer`: 머리 줄 「나란히」 단추, 왼쪽 옛 판·오른쪽 지금 글, 한 구간의 지운 줄·넣은 줄을 차례로 같은 높이·남는 쪽은 빈 칸 — `history::side_by_side`, 구간 되돌리기 그대로). ~~두 칸이 따로 고칠 수 있는 편집기는 아님~~ → (8차 F) 연필 단추 = 고칠 수 있는 편집기 두 개·구간 →/←·[문서에 적용](`src/history_panel/edit.rs`), (9차 G) 두 칸 스크롤 맞춤(`history::map_line`)·칸 안 구간 줄 색칠 — **2026-11-06 정리**(사용자 승인): 미리보기 비교·두 칸에서 바로 고치기(`edit.rs`)·통합 줄 비교를 빼고 원문 두 칸 나란히 하나만(모드 단추 없음), 목록이 없으면(저장 안 함·저장소 밖·git 없음·기록 없음·읽기 실패) 분할 없이 빈 상태 하나, `파일 > 문서 기록`은 메뉴 막대에서 뺌(명령·거터 누르기 그대로) |
| HistoryController | 완료 | src/history_panel.rs | (묶음 J) 「더 보기」 200개씩(겹친 판 거름) |
| HistoryPanel | 완료 | src/history_panel.rs | 목록·「더 보기」·안내 한 줄, (6차 B) ↑↓·Home·End 로 훑으면 비교만 바뀌고 초점은 목록에(원본 Ruling H4). 열 머리(날짜·작성자·제목·커밋) 대신 한 줄 배치 |
| HtmlMath | 해당 없음 | — | 웹뷰 KaTeX 규칙 |
| HtmlScan | 완료 | modules/export/src/html2md.rs | htmd |
| HtmlToMarkdown | 완료 | modules/export/src/html2md.rs | 붙여넣기 명령(`edit.paste_html`)은 2026-11-12 제거(클립보드로 새 문서도 같은 날 제거) — 웹 문서 열기·스크립트가 쓴다 |
| HwpDoc | 완료 | modules/export/src/hwp5.rs, hwpx.rs, hwpx_import.rs, doc_import.rs | .hwpx·.hwp(HWP 5) 글·개요 제목·표·그림·수식(6차 B·7차 C). (8차 F 실검증) 실제 `.hwp` 2개(문맥성경 출애굽기 22만 자·그림 1, 미션바이블 오타모음)와 `.docx` 를 읽음. **(10차 대조)** 들여오기는 원본과 같다 — 원본 `SCHwp.Hwpx` 도 도형(글상자·말풍선) 안 글만 읽고(`ShapeText`, SCHwp.Hwpx.pas 724~729줄) 그림은 `binaryItemIDRef` 로 박아 넣은 것만 푼다(`ImageLink` 396~431줄) — 글맵시·글상자 모양·연결 그림을 버리는 것은 원본과 같다. **(11차) `.hwp`(HWP 5.0 바이너리) 내보내기**(`modules/export/src/hwp5.rs`, 원본 `FORMATS = hwp, hwpx` 의 `hfHwp` 갈래·내보내기 창 「아래한글(.hwp)」 — `LumiMD.ShareTargets.pas` 427줄): rhwp 를 링크하지 않고 이미 쓰던 `cfb`·`flate2` 로 직접 쓴다(새 의존 0). 틀 = rhwp(MIT) 저장소의 한글이 저장한 빈 문서 `saved/blank2010.hwp`(`hwp_template/blank.hwp`, `.hwpx` 틀과 같은 출처, 포함 자료 고지)의 FileHeader·DocInfo·구역/단 정의를 그대로 쓰고 글자·문단 모양·칸 테두리·그림 목록만 덧붙인다. 본문 범위는 `.hwpx` 와 같다(원본 엔진이 두 형식을 같은 길로 냄): 제목(스타일 「개요 N」)·문단(런마다 굵게·기울임·밑줄·취소선·색·음영)·목록·인용·코드·가로줄·각주·표(칸 정렬·제목 줄)·수식 개체·그림 개체(문서 폴더 안 PNG·JPEG·GIF·BMP). 레코드 모양은 한글이 저장한 견본(rhwp `samples/` 의 `table-001.hwp`·`eq-01.hwp`·`pic-crop-01.hwp`)과 rhwp `hwp_save_guide.md`·`hwp_spec_errata.md` 에서 떴다. 원본과 다른 점: 원본 엔진은 글자 모양을 문단 통째로만 칠했다(원본 머리말 「v1 이 하지 않는 것」) — 여기는 런마다(`.hwpx` 와 같다). 줄 배치는 조판기가 없어 글만 있는 문단은 비우고 글자처럼 놓인 그림·수식 문단만 어림(11차 절). 함께 고침: 들여오기의 표 칸 주소를 한글이 쓰는 자리(8바이트째)에서 먼저 읽는다(예전엔 6바이트째 = 셀 확장 속성을 열 번호로 읽을 수 있었다). **한글 프로그램으로 연 확인 없음** — 이 PC 에 한글이 없다(11차 절) |
| HwpEqn | 완료 | modules/export/src/hwpeqn.rs, hwpx.rs | 변환 규칙(사례 63건) + HWPX 수식 개체 연결(묶음 N) |
| HwpExport | 완료 | modules/export/src/hwpx.rs | (묶음 N) 그림 `hp:pic`+`BinData`(PNG·JPEG·GIF·BMP, 문서 폴더 안)·수식 `hp:equation`(원본 엔진이 짓는 꼴). 원본 엔진 sc_rhwp.dll 이 다시 읽어 그림 1·수식 2 를 되살리고 PDF 로 그림(손 확인). 수식 크기는 어림(원본은 조판해 잼), 표 칸 안 그림·수식은 글(원본과 같음), WebP·SVG 그림은 글. **한글 프로그램으로 연 확인 없음** |
| ImageForm | 완료 | src/insert/image_form.rs, modules/insert/src/image_edit.rs | 미리 보기·자르기·크기·원본 형식 다시 굽기·원본으로(묶음 K). WebP 는 무손실로 굽는다 |
| ImagePaste | 완료 | src/insert/image_ui.rs | |
| Kordoc | 완료 | modules/export/src/{doc_import,hwp3_import,hwp3_johab,pdf_import,pdf_geom,pdf_fix,pdf_clip,pdf_cluster,pdf_columns,pdf_regions}.rs, src/hwp_import.rs | Node 없이 순수 Rust 로 kordoc 입력 갈래(.hwpx·.hwp·.docx·.xlsx/.xls/.ods·.pdf). **(8차 F)** PDF 괘선 표 격자·병합 칸·세·네 단·각주·그림. **(9차 H)** 칸 클립 표·괘선 없는 표·짧은 괘선 사슬·적층/중첩 표·쪽 사이 표 잇기·기하 두 단 골·옆 색인 탭·차트 격자, pdf-extract 우회. **(10차)** 쪽 아래 두 단 영역(kordoc `splitTrailingColumnRegion`·`noteLines`, `pdf_regions`)·같은 x 여러 토막 옆 탭·작은 표 셋(`detectCompactStatisticalTables`·`detectAlignedTwoColumnTables`·`detectSparseTwoColumnTables`)·**암호 PDF 열기 암호 묻기**(원본 `MdKordocImport` `APassword`·`ALocked`, 10차 절). **안 옮긴 것·근거(원본도 안 함)**: OCR·수식 OCR — 원본은 kordoc 을 `[원본, -o, 출력, --silent]`(+`--no-images`·`--password-stdin`)로만 불러 `--ocr` 을 쓰지 않았고 그림 파일을 들여오기 갈래에서 뺐다(LumiMD.Kordoc.pas 136줄 「그 모델은 이 exe 에서 돌지 않는다」). kordoc 내부 규칙 중 `clip-cells` 괘선 틈 이웃(`findRuledGaps` — 셀 간격 표, 시험한 실제 PDF 7개에 없음)·쪽 넘김 칸(`continues` — 마크다운 칸은 두 쪽에 못 걸쳐 쪽 사이 표 잇기가 대신)은 옮기지 않았다. (12차 감사의 남은 것 HWP 3.0 → **13차 구현**) 원본은 `.hwp` 를 모두 kordoc 에 넘겼고(`Kordoc.pas` `IMPORTS` 'hwp') kordoc 은 HWP 3.0(OLE 아님, `HWP Document File V3.00`)도 읽는다. kordoc 4.21.31 `src/hwp3/*`(parser·records·reader·johab·table·drawing·crypto)를 명세로 `hwp3_import`·`hwp3_johab` 에 옮겼다: 글·한글 97 기본 개요 번호·표(셀 기하 격자·병합)·글자처럼 취급한 표 자리·수식·각주/미주·머리말/꼬리말·포함 그림·그리기 개체 글상자·하이퍼텍스트 단추 글, 숨은 설명 제외, 레이아웃 표 해체. **실물 대조**(13차 절): 이 PC 의 실제 HWP 3.0 문서 271개(1995~2001 교회 교육 자료)를 kordoc CLI 와 함께 돌려 마크다운 글(표시·공백 뺀 글자)이 **271개 모두 같다**(남는 차이는 칸 안 그림 참조의 표기뿐), 그림 378개는 37개 문서 모두 바이트까지 같다. 다른 점(꼴만): 병합 표는 이 크레이트 HWP 5 갈래와 같은 파이프 표(kordoc 은 HTML 표), 수식 LaTeX 는 우리 `hwpeqn_rev`. 열기 암호는 PDF·HWP 5·HWP 3.0·HWPX 를 푼다(PasswordForm 줄). **(17차) 이식 기준 판 4.21.31 → 4.24.52**(upstream `chrisryugj/kordoc` 태그 사이 745커밋): 들여오기에 드는 변경 — 낱말 안·빈칸 선 `_` 그대로(4.22.7)·소프트 하이픈 → `-`(4.24.13)·목록 항목 머리 표지 막기(4.24.26)·한컴 번호 글리프·글자 겹치기(4.22.6, HWPX `hp:compose`·HWP 5 `tcps`)·HWPX 묶음/고정폭 빈칸·표 캡션 자리(4.24.5, HWPX·HWP 5)·HWP 3.0 중첩 표 열 남김(4.24.43)·PDF 줄·글 규칙 9개·두 단 판정 3개·괘선 없는 표 2개. 대조: HWP 3.0 271개 kordoc 4.24.52 와 글자 같음 257 → 257(남는 14개는 대조 정규화의 그림 이름·`<…>` 표기), 소프트 하이픈 154 → 40(kordoc 과 같은 수). 안 옮긴 것(HWP 5 인라인 강조 등)과 근거는 17차 절 |
| LinkForm | 완료 | src/insert/link_ui.rs | |
| LinkIndex | 완료 | modules/structure/src/pick.rs | |
| LinkResolve | 완료 | modules/nav/src/resolve.rs, src/nav_links.rs | (묶음 J) 문서 옆 → 뿌리 상대 → 이름 뒤지기(바깥 스레드), 뿌리 밖·절대 경로 거절, `#제목`·`#^블록`, 못 찾은 위키링크는 만들기 제안(MDStudio 보강) |
| LinkScan | 완료 | modules/insert/src/links.rs, src/nav_links.rs, modules/preview/src/links.rs | (묶음 J) Ctrl+클릭·이동 > 링크 따라가기. (묶음 N) 미리보기 안 `[..](다른.md)`·위키링크 `[[…]]`(포크 `wiki_links` 링크 표시, 글자 그대로)·그림 링크도 같은 길(`follow_in`, 그 미리보기 문서 폴더 기준) |
| LivePreview | 완료(2026-11-08 부활) | src/live_preview.rs, src/live_blocks.rs, src/live_window.rs, src/live_boxes.rs, src/editing/status.rs, modules/preview/src/{livemark,liveblock,segment}.rs, 포크 input/editor/{conceal,conceal_reveal,blocks,row_heights,inline_box_click}.rs | **부활(2026-11-08)**: 2026-11-06 제거를 되돌렸다(HEAD 코드 복원). 달라진 점: ① **편집기만 보기일 때만** 그린다 — 나란히·미리보기만에서는 걷고 설정은 그대로, 편집기만으로 돌아오면 다시(메뉴·명령도 흐림) ② 원본 상태 표시줄 칸(`FLivePreviewPanel`: 「실시간 미리보기」, eye/eye-off, 꺼지면 흐림) ③ 표 위젯 도구 단추(원본 `PaintTableZone`·`PaintBlockButtons`: 표 맞추기·TSV 복사·이미지로 복사·표 편집, 읽기 전용은 복사 둘) ④ 기록 비교가 열린 탭은 쉰다(블록·보이는 줄 알림을 비교가 쓴다) ⑤ 블레임 줄 끝 글은 `blame_inline.rs`. 예전 기록: **제거됨(2026-11-06 사용자 결정)**: 편집기 안 실시간 미리보기(표기 감추기·꾸밈·제목 배율·목록 기호·할 일 상자 클릭·인용·알림·수평선·코드 블록·표·수식·그림 위젯)는 미리보기 렌더러(포크 TextView)와 모양이 달라 의미가 적어 통째로 지웠다(`live_preview.rs`·`live_blocks.rs`·`live_window.rs`·`live_boxes.rs`·`livemark`·`liveblock`, 명령 `view.live_preview*`·설정 `[editor] live_preview`·`[display] live_preview_*` — 예전 설정 키는 읽을 때 무시). 미리보기 창의 수식·알림·코드 복사(`preview_ext.rs`)와 보기 형태는 그대로. 포크 층(`conceal`·`blocks`·`row_heights`·`inline_box_click` 등)은 공용이라 남겼다. 아래는 지우기 전 기록: 흐리게·꾸밈(묶음 N), 표기 감추기(5-B), 소스 안 위젯(7차 D), 줄마다 높이·캐럿 줄 큰 제목·표 칸 바로 고치기(8차 E). **문장 속 `$…$` 수식 그림**(8차 E ④: 포크 `conceal.rs` 줄 안 덧그림 칸 `InlineBox`, 캐럿 줄은 원문). (9차 H) 배율 줄 소프트 줄 바꿈(포크 표시 지도가 `너비 ÷ 배율`로 끊음)·미니맵·스크롤바 진단/북마크 눈금·IME 후보 높이도 화소 누적 높이 |
| LiveScan | 완료 | modules/preview/src, modules/preview/src/{liveblock,segment}.rs, src/live_blocks.rs | (2026-11-06 제거 → 2026-11-08 부활) 소스 위젯 자리 스캔 `liveblock`·구간 결과 `segment::scan_segment`. 기록: 미리보기 스캔 + 소스 위젯 자리 스캔(7차 D). 문장 속 `$…$`는 8차 E `live_inline_math`(목록·인용·표 칸 안 것도). **(9차 G) 목록·인용 안의 표·블록 수식**도 위젯으로(`scan` 이 컨테이너 안으로 들어감, `LiveBlock::indent` = 첫 줄 컨테이너 표식 길이, 표는 표식(`> `·들여쓰기)을 뗀 줄로 읽고 칸 바로 고치기도 표식을 떼고 다시 붙여 씀 — `container_prefix`). 인용 안 제목·그림은 예전처럼 맨 위만 |
| LiveSvg | 완료 | modules/preview/src/livesvg.rs, src/preview.rs `path_source` | **(10차 대조)** 원본 `LumiMD.LiveSvg` 는 PlantUML 이 아니라 **실시간 미리보기 `.svg` 그림의 순수 함수 넷**이다(예전 줄은 다이어그램과 헷갈렸다 — mermaid·DOT 그림은 묶음 F `modules/render` 그대로, PlantUML 은 원본에 없다). `MdSvgIntrinsicSize`(px·pt·pc·in·cm·mm, viewBox, 300×150)·`MdSvgStripExternalRefs`(`href` 가 `#`·`data:image/png|jpeg|webp` 가 아니면 비움)·`MdSvgHasText`·`MdSvgRasterSize` 를 옮기고 원본 대조기 `test\specs\livesvg.json` 36건을 그대로 돌린다(`modules/preview/tests/specs/livesvg.json`). 미리보기·실시간 미리보기·슬라이드의 `.svg` 는 8MB 이하·루트 `<svg>` 가 있을 때만, 바깥 참조를 비운 글로 GPUI(usvg)에 넘긴다(usvg 도 `<image href>` 를 디스크에서 읽는다). 원본은 ThorVG 가 글자를 못 그려 `<text>` 가 든 SVG 를 자리표시로 돌렸지만 GPUI 의 usvg 는 시스템 글꼴로 그리므로 그대로 그린다(판정 함수만 둠) |
| LiveTable | 완료 | modules/preview/src/livetable.rs, src/preview_more.rs | (묶음 N) 원본의 소스 편집기 안 표 위젯 대신 **미리보기 표 아래 도구**(포크 `table_actions`): 열 정렬(원문 다시 씀, 수·빈 칸 규칙, Ctrl+Z 한 번)·탭 글 복사·표 편집 창. (5차) **열 폭 맞추기·칸 접기**: 원본 규칙(`MdLiveTableFitWidths` — 넓은 열부터 같은 상한으로 깎기, 좁은 열·머리글 폭은 바닥, 모자라면 오른쪽 자름 / `MdLiveTableWrap` 칸 접기)은 포크 표 그리기(`render_table`)가 같은 규칙으로 이미 한다. 설정 > 미리보기·완성에 「넓은 표는 가로로 굴리기」(`[preview] table_scroll`)·「표 칸 글 접기」(`table_wrap`, 끄면 한 줄 + 늘 가로 굴림)를 더해 포크 `TextViewStyle` 표 배치로 넘김. (7차 D) **소스 편집기 안 표 위젯**: 캐럿이 밖이면 원문 줄 위에 칸 격자(머리글 = 머리 줄 + 구분 줄 높이, 열 정렬, 열 폭 = 칸 글 길이 비율 3~40칸)를 덮어 그리고, 캐럿·선택이 닿으면 원문(포크 `blocks.rs`). ~~원본처럼 위젯 안에서 칸을 바로 고치지는 않는다~~ → (8차 E) 칸 누르기 = 그 칸 입력란, Enter·초점 떠남 = 원문 표 줄의 그 칸만 다시 쓰기(커밋 `9e17cefd`) |
| MainForm | 완료 | src/main.rs, src/area.rs, src/area/groups.rs, src/doc_window.rs | 편집 그룹(묶음 J). 떼어 낸 창은 (9차 G) 편집기째 새 창으로(고칠 수 있는 미러 칸) — DocWindow 줄 |
| ManualInventory | 완료 | src/manual_inventory.rs, src/ui_tests/manual.rs | (6차 B) `MDStudio --dump-ui <폴더>` → `ui.json`(메뉴·명령·단축키·설정 칸(설정 파일 키·기본값)·대화상자(F1 문맥 → 쪽))·`manual-coverage.md`(대조표), 창 없이, 언어 한국어 고정(원본 규칙). 메뉴 명령마다 설명서(ko·en 16쪽)에 이름/명령 ID 가 나오는지 표시 — 시험이 대조율 바닥(ko 38%·en 30%, 측정 100/261·79/261)을 지킨다. 설정 칸 대조는 키 이름 기준이라 거의 0(설명서는 칸 이름으로 적음 — 설정 창 칸 이름은 그리는 코드 안에 있어 창 없이 못 읽는다, 원본은 스키마가 따로 있었다) |
| MathForm | 완료 | src/insert/math_ui.rs, modules/insert/src/{math,math_slots}.rs, modules/render/src/math.rs | 틀 단추·기호·실시간 그림(5차), 보면서 조립(빈 칸 □·캐럿 칸 강조·Tab, 7차 D), **그림 눌러 칸 고르기**(8차 E: 칸마다 맞힘 색으로 조판한 RaTeX 표시 목록에서 누른 점의 칸, 커밋 `9e17cefd`). 다른 점: 원본 MathLive(웹)처럼 그림 위에 직접 치지 않고, 고른 칸은 원문 칸 캐럿으로 고친다 — 웹뷰 금지 규칙 안에서의 대응 |
| MathImage | 완료 | modules/render/src/{math,raster}.rs, modules/export/src/{math_bake,html,pdf}.rs | 미리보기·수식 창·소스 위젯 그림. HWPX 는 그림 대신 한글 수식 개체(묶음 N). **(9차 G) 내보내기 수식 굽기**(원본 `MdBakeHtmlMath`·`MdRenderMathPng`): HTML 은 RaTeX **인라인 SVG**(글리프가 경로라 글꼴 없이 같은 모양, 문장 속은 베이스라인 맞춤, `aria-label`·`<title>` 에 원문), PDF·인쇄는 RaTeX 를 **벡터 경로**로(`md_studio_render::math_vector` — usvg 경로를 krilla 경로로, 문장 속은 줄을 넓혀 베이스라인에, 블록은 가운데·폭 넘으면 줄임). 설정 「파일·그림 › 내보내기 수식」 그림(기본)/원문 TeX(`[export] math`), 조판 못 한 수식은 원문으로 두고 알림 꼬리말(원본처럼 오류 그림을 내지 않음) |
| McpCatalog | 완료 | modules/mcp/src/catalog.rs | |
| McpTools | 완료 | modules/mcp/src/lib.rs | |
| McpToolsApp | 완료 | src/mcp_tools_app.rs, src/mcp_tools_more.rs | (MCP 검토 2026-11-08) `open_document` 변환 열기(`markdown_path`·`overwrite`, 원본 `OpenDocument`)·TextBundle/TextPack 열기·저장, `list_commands` 메뉴 경로·단축키·runs, `export` docx 내장, 시험 `ui_tests::mcp_review` |
| McpToolsEdit | 완료 | modules/mcp/src/edit.rs | |
| McpToolsExt | 완료 | src/mcp_tools_app.rs | |
| NoteCompose | 완료 | modules/files/src/compose.rs | |
| NumberForm | 완료 | src/editing/tools.rs | |
| Numbering | 완료 | modules/editing/src/numbering.rs | |
| Outline | 완료 | modules/structure/src/outline.rs | |
| OutlineController | 완료 | src/outline.rs | |
| OutlinePanel | 완료 | src/outline.rs | |
| OutlinePanes | 완료 | src/outline.rs | |
| Pandoc | 완료 | modules/export/src/pandoc.rs | |
| PasswordForm | 완료 | src/hwp_import.rs, modules/export/src/{doc_crypt,doc_import,hwp3_import,pdf_import}.rs | (12차 감사) 원본은 kordoc 이 「암호」라고 알린 문서에 암호를 물어 kordoc 에 넘겼다(`DocumentService.pas` 1312~1318줄, `Kordoc.pas` 61~68·345줄 `IsLockedHwpx`, 498~505줄). 원본이 쓰던 kordoc(이 PC `E:\Works\TOOLS\node_conv` 4.21.31, MIT)의 암호 갈래를 **알고리즘대로** 옮겨 **PDF(10차)·HWP 5·HWPX** 를 묻고 푼다: HWP 5 = SHA-1 열쇠 + AES-128 CFB-1(EncryptVersion 4만, 틀린 암호는 DocInfo 레코드 판정), HWPX = SHA-256 시작 열쇠 + PBKDF2(HMAC-SHA1/256) + AES-256-CBC + 앞 1KiB SHA-256 검사(모르는 방식은 그 이름을 알림), 배포용 문서는 거절. 크레이트는 잠금에 있던 RustCrypto(aes 0.8·cbc 0.1·pbkdf2 0.12·sha1 0.10·sha2 0.10) — 새 잠금 항목 0. **원본 엔진 대조**: 우리가 잠근 `.hwp`·`.hwpx`(시험 `doc_crypt::write_kordoc_oracle_fixtures`)를 kordoc CLI 가 암호 없이 「ENCRYPTED」, 틀린 암호 「비밀번호가 일치하지 않거나…」, 맞는 암호로 본문(`# 암호 시험`·`잠긴 한글 본문입니다.`)을 읽었다. 틀리면 「맞지 않습니다」와 다시 묻기, 취소 = 열지 않음, 암호는 메모리에서만. 암호 DOCX·엑셀(OLE `EncryptedPackage`)은 원본 kordoc 에도 갈래가 없어 「이 형식의 암호 문서」로 거절(예전엔 「모르는 갈래」로 Pandoc 에 넘어갔다). **(13차) HWP 3.0 암호**: kordoc `src/hwp3/crypto.ts` 대로 — 비밀번호 UTF-16LE 를 7바이트 링 버퍼에 `ROL1(slot ^ byte)` 로 쌓아 DES 키 8바이트, 정보 블록 뒤 전체 DES-ECB(`des` 0.9 — 잠금에 있던 판, 새 잠금 항목 0), 푼 raw deflate 의 앞 256바이트 = 암호 확인 블록, **압축 무결성이 곧 인증**(틀리면 「맞지 않습니다」·다시 묻기), 압축 안 된 암호 본문은 kordoc 처럼 거절. 원본 엔진 대조: 우리가 잠근 HWP 3.0(시험 `hwp3_import::tests::write_kordoc_hwp3_fixtures`)을 kordoc CLI 가 암호 없이 `ENCRYPTED`, 틀린 암호 「비밀번호가 일치하지 않거나…」, 맞는 암호로 평문과 같은 마크다운. **검증 범위의 한계(기능 갭 아님)**: 한글(한컴)이 실제로 저장한 암호 문서로는 확인하지 못했다 — 실물 HWP 3.0 271개 중 암호 문서는 0개(이 PC 에 한글·암호 견본 없음, 확인은 kordoc 대조뿐) |
| Paths | 완료 | src/ext_prefs.rs, src/media_prefs.rs, modules/files/src/user_folder.rs | 판정은 공용 `lumi_settings::paths`(포터블 표지), 설정 창에 폴더·판정 표시(묶음 K). (5차) 사용자 폴더 **바꾸기·옮기기**(`MdSetInstallKind`·`SetPortable`·`CopyTreeKeepingTarget`): [폴더 열기]·[포터블로/설치형으로 바꾸기](갈 곳을 단추에), 확인 뒤 표시 파일 먼저 → 새 자리로 베끼기(있는 파일은 두고, 옛 자리는 지우지 않음), 다음 시작부터. Program Files·ProgramData 아래 설치본은 포터블 불가, `MDSTUDIO_CONFIG_DIR` 로 정한 경우 바꾸지 않음. 원본의 「설치형 표시 파일」은 없음(기본이 설치형) |
| PhraseEditForm | 제거됨(2026-11-06 사용자 결정) | — | 상용구 기능 전체를 뺐다 |
| PhraseForm | 제거됨(2026-11-06 사용자 결정) | — | 상용구 넣기·사용자 정보 넣기 메뉴와 함께 |
| PhraseManagerForm | 제거됨(2026-11-06 사용자 결정) | — | |
| Phrases | 제거됨(2026-11-06 사용자 결정) | — | 토큰 채우기(`MdExpandTokens`)만 서식용으로 `modules/files/src/tokens.rs` 에 남김 |
| PickScore | 완료 | modules/structure/src/pick.rs | |
| Plugin.Html2Md | 완료 | modules/export/src/html2md.rs | 기본 기능으로 |
| Plugin.Youtube | 완료 | modules/insert/src/youtube.rs, src/insert.rs | 주소 하나 붙여넣기 → 썸네일 링크, 망 접속 없음(묶음 K). 미리보기 썸네일은 원격 그림 막음 규칙대로 안 보임 |
| PluginOpTable | 완료 | modules/scripts/src/lib.rs | |
| PluginOps | 완료 | modules/scripts/src/ops.rs | |
| PluginTrust | 해당 없음 | — | 원본은 DLL 신뢰. 스크립트 지문 신뢰가 비슷한 일 |
| Plugins | 완료 | src/external_tools.rs, modules/export/src/pandoc.rs, crates/net/update/src/{resume,plugin}.rs | 설정 > 외부 도구(Pandoc 찾기·경로·설치 안내), Pandoc 내려받기·SHA-256·제거(5차), 실제 GitHub 확인(8차 F). **(10차)** 원본 `TSCHttpClient.DownloadResumable` → `lumi_update::resume`(`.part`+`.part.meta` — 주소·ETag·Last-Modified·전체 크기, `Range`+`If-Range`, 206 덧붙임·200 처음부터·416 끝남 확인, 끊김·[중지] 때 남김, 앞부분 해시 이어 세기)와 `MdPluginLatest`·`MdCompareVersions` → `lumi_update::plugin`(releases/latest, 받을 파일·`github.com/<저장소>/releases/download/` 자리·자산 `digest` 필수, 숫자 판 비교). 화면: [중지]·이어 받기 안내·[새 판 확인](누를 때만 묻는다 — 원본은 설정 창을 열 때마다 물었다)·[새 판 내려받기](확인 뒤, digest 와 다르면 풀지 않음). 받기·허용 호스트·크기 한도는 `lumi-rest` NetGuard(프록시·SSRF 검사) 그대로. 실검증: 실제 GitHub API 가 `3.13`·digest 를 줌(받지는 않음). 원본의 kordoc 플러그인·편집기 DLL 플러그인 폴더 옮기기(`MdMigrateToolsFolder`·`MdEditorPluginDir`)는 해당 없음(kordoc 내장, DLL 플러그인 없음) |
| PreviewSync | 완료 | src/preview.rs | 미리보기 스캔 |
| Product | 완료 | src/file_assoc.rs, modules/files/src/assoc.rs, crates/core/file-assoc, 셸 `app.about` | (8차 F) `MdFileAssocSpec`·`MdFileAssocSpecFor`·`MdUrlProtocolSpec`: 설정 > 파일 연결(현재 사용자 레지스트리, 「연결 프로그램」 후보). (9차 G) 공용 크레이트 `lumi-file-assoc`. **(10차)** 원본 `TfrmMain.CheckFileAssociation`(설정 `fileAssocPrompt`, 기본 켬): 주 창이 뜬 뒤 `.md·.txt·.json·.xml` 가운데 연결 안 된 것이 있으면 [연결] [아니요](처음 초점 = 아니요, 원본 `DefaultButton := tdbNo`)·「다시 표시하지 않음」(어느 단추든 지킴), URL 프로토콜은 묻지 않음(원본과 같다), MCP 다리·`lumimd:` 주소·다시 시작 실행은 묻지 않음(원본과 같다), 디버그 빌드는 `MDSTUDIO_ASSOC_PROMPT=1` 일 때만. 설정 > 파일 연결에 「시작할 때 파일 연결 여부 묻기」 체크(`[files] assoc_prompt_off`). **해당 없음·근거(원본 코드)**: 라이선스 — 원본 `MD_PUBLIC_KEY_B64 = ''`·`MD_CHECKIN_URL = ''`(공개 키가 없어 어떤 키도 통과하지 않고 체험만 돈다)이고 `MdAboutInfo` 는 「라이선스 입력(등록 영역)은 두지 않는다(사용자 지시 2026-10-29 — 유상 계획이 없다)」. 계정 — `MD_ACCOUNT_URL = ''`(소켓을 열지 않음)·`MD_ACCOUNT_DEMO = True`(아무 아이디로 통과하는 데모) — Account 줄 |
| PropTable | 완료 | src/preview_ext.rs | 미리보기 스캔 |
| QuickPick | 완료 | src/structure/quick_open.rs | |
| SavableTab | 완료 | src/tab_menu.rs | |
| ScopeText | 완료 | resources/i18n/*/nav.ftl, src/mcp_tools_app.rs | 원본처럼 쓰는 곳은 MCP `get_workspace` 하나 — 연 폴더가 없으면 `note` 에 「탐색기에서 폴더를 열면 쓸 수 있습니다」(6차 B) |
| ScriptManagerForm | 완료 | src/scripts_ui.rs | (묶음 M) 비모달 도구 창, 켜기·끄기, 찾기 칸, calls 줄. 명령(sc.command)별 줄 없음 |
| SearchQuery | 완료 | modules/nav/src/query.rs | (묶음 J) 사례 searchquery.json 13건 + `-낱말`·`-path:`·`-file:`(옵시디언, MDStudio 보강) |
| Settings.Ui | 완료 | src/settings_ui.rs, src/manage/editor_prefs.rs, src/system_prefs.rs, src/mcp_connect.rs, src/file_assoc.rs, src/source_colors.rs | 칸별은 3절. (8차 F) 파일 연결·IDE 글쇠 배치(이름 기억)까지. (9차 G) 「구문 색」 쪽·AI 「대화 기록」·「내보내기 수식」. **(10차)** 「시작할 때 파일 연결 여부 묻기」(Product 줄). **해당 없음·근거(원본 코드)**: 「크래시 보고 서버 전송에 동의」 — 원본 스위치는 `TSCCrashConsent` 만 바꾸고, 보내는 쪽 `TSCCrashUpload` 는 `Configure(주소)` 를 받아야 주소가 생기는데 LumiMD 소스 어디에도 `Configure` 부름이 없다(주소가 비면 `Flush` 가 0을 돌려준다, COMPONENT crash/src/SCCrashUpload.pas 483~564줄) — 원본에서도 아무것도 보내지 않았다. lumiStudio 는 진단을 로컬만 둔다(docs/16) |
| Settings | 완료 | src/prefs.rs, src/ext_prefs.rs, src/source_colors.rs | 설정 저장(`lumi_settings`, 판·모르는 키 보존). 칸별 대응은 3절. (9차 G) 구문·제목 색 `[source_colors]`(SourceConfig 줄)·내보내기 수식 `[export] math`·대화 기록 `[ai.chat_history]` |
| ShareTargets | 완료 | modules/export/src/share.rs | |
| ShellHost | 해당 없음 | — | 델파이 셸 인터페이스 |
| ShellUtils | 완료 | modules/files/src/start.rs, modules/files/src/single.rs, src/start_mode.rs, src/mcp_ui.rs | `--clean`·`--uri`, (6차 B) `--mcp` = 설정이 꺼져 있어도 이번 실행 동안 MCP 서버를 켜고(설정 그대로)·시작 업데이트 확인을 건너뛰며, 이미 떠 있는 첫째에게는 표지 줄(`?mcp`)로 넘겨 그쪽이 켠다(원본 `MD_COPYDATA_OPEN_MCP`). `--restart-after=<pid>` = 앞 프로세스가 끝나기를 30초까지 기다린 뒤 잠금을 잡고, 지난 문서를 되살린다(세션 복원은 2026-11-06부터 설정 없이 늘 켬) |
| Shortcuts | 완료 | src/keymap_file.rs, src/manage/keymap_ui.rs | |
| SidebarController | 해당 없음 | — | 델파이 셸 배선 |
| SingleInstance | 완료 | src/single_app.rs | |
| SlideShow | 제거됨(2026-11-06 사용자 결정) | — | |
| Slides | 제거됨(2026-11-06 사용자 결정) | — | |
| SnippetForm | 완료 | src/templates_ui.rs | 분류 나무 대신 거르기 목록 + 미리 보기 |
| SourceCompletion | 완료 | src/editing/complete.rs | 상용구 준말 갈래는 상용구와 함께 제거(2026-11-06) |
| SourceConfig | 완료 | src/manage/editor_prefs.rs, src/look_prefs.rs, src/manage/{editor_keys,keymap_presets}.rs, src/source_colors.rs, modules/preview/src/srccolor.rs | 줄 간격·오른쪽 안내선·커서 줄·찾은 글 색·린트·실시간 미리보기·표기 감추기 칸, 글쇠 배치(7차 C), (8차 F) 배치 이름 기억 `[editor] keymap_preset`. **(9차 G) 구문·제목 사용자 색**(원본 `MdApplySourceSyntaxColors`·`MdApplySourceHeadings`): 제목 1~6 색 + 코드 블록·인라인 코드(바탕)·링크·인용·취소선·굵게·기울임(원본 `MD_SYNTAX` 일곱) — `lumi-theme` 토큰 위에 덮어쓰기(빈 칸 = 테마 색, 포크 편집기 꾸밈이 구문 강조 색을 이김), 자리는 미리보기와 같은 파서(`srccolor::color_spans`, 코드 안 `#` 제외). 설정 「구문 색」 쪽: 색 견본·`#rrggbb`·[기본값]·[모두 기본값으로]·미리 보기 편집기, 대비 4.5:1 미만 경고(`lumi_theme::contrast_ratio`). 원본처럼 「구문 강조」를 끄면 함께 꺼짐, 실시간 미리보기 제목 꾸밈도 사용자 제목 색. 원본의 코드 블록 안 언어별 색(`MD_CODE_ELEMENTS`)은 포크 코드 블록 강조(테마)를 그대로 쓴다 |
| SourceFind | 완료 | src/edit_cmds.rs, src/find_panel.rs, modules/nav/src/replace.rs | (12차 감사) 편집 메뉴 찾기·바꾸기·F3(`edit_cmds.rs` → 포크 검색 패널)는 글자 그대로만이다. 원본 `MdApplySearchOptions`(118줄)의 세 갈래·`MdSourceReplace`(233줄) 하나/모두 바꾸기는 찾기 도크 「이 문서」(FindInDocFrame 줄)가 맡는다. **와일드카드 뜻은 원본 엔진** `TextEditor.Search.Wildcard` `WildCardToRegExpr`(공용 `E:\SmartWorks\Component\TextEditor`)를 따랐다: `*` → `.*`, `?` → `.?`(**0개 또는 1개** — 「정확히 한 글자」가 아니다), 대소문자 옵션 그대로. 다른 점(고침): 원본은 `. \ \| ( ) ^ $` 만 풀어 `+ [ ] { }` 가 정규식 뜻으로 샜고(`[x` 는 정규식 오류) `#` 은 숫자 한 글자였다 — 화면 계약 「`*` 와 `?` 만 뜻이 있다」(`TMdSearchMode` 주석)대로 나머지는 모두 글자 그대로(`replace::wildcard_to_regex`, `regex::escape`). 하나 바꾸기 = 고른 글 머리부터 다음 일치, 끝이면 처음으로 돌기(원본 「고른 것이 있으면 그 머리로 캐럿을 되돌린다」·한 바퀴), 편집 한 번. 와일드카드 바꿀 글의 `$` 는 풀지 않는다. 시험: `replace::tests` 2·`find::tests` 1·`ui_tests::k11` 2 |
| StartTrace | 해당 없음 | — | 기동 시간 측정 |
| TableEdit | 완료 | modules/insert/src/table.rs | |
| TableForm | 완료 | src/insert/table_ui.rs | |
| TableHtml | 완료 | modules/insert/src/table_html.rs, src/insert/table_html_ui.rs | 병합·열 폭·못 여는 표 거절(묶음 K). 범위 끌기 대신 오른쪽/아래와 합치기 |
| TableText | 완료 | modules/insert/src/tabletext.rs | |
| TemplateForm | 완료 | src/templates_ui.rs | |
| TemplateManagerForm | 완료 | src/manage/template_manager.rs | |
| Templates | 완료 | modules/files/src/templates.rs, modules/manage/src/templates.rs | |
| TextBundle | 완료 | modules/files/src/bundle.rs, modules/commands/src/unbundle.rs | 「묶음 풀기」 `file.unpack_bundle`(묶음 L) |
| Toc | 앵커 슬러그만(목차 짓기·넣기는 2026-11-12 제거, 사용자 결정) | modules/editing/src/toc.rs | 제목 번호의 앵커 링크 따라 고치기가 쓴다 |
| UpdateDialog | 완료 | src/update_ui.rs | 릴리스 노트 = 대화상자 안 Markdown 보기(묶음 L). 실제 GitHub 릴리스로는 확인 안 함 |
| Updater | 완료 | src/update_ui.rs, src/update_install.rs | 확인 + 내려받기·검증·적용(묶음 L, `lumi-update` 앱 이름 매개변수화, **서명 필수** — `[update] public_key` 없으면 릴리스 페이지만). 실제 릴리스·설치 폴더 교체는 확인 안 함 |
| Uri | 완료 | modules/commands/src/uri.rs, modules/files/src/{uri,assoc}.rs, src/start_mode.rs, src/file_assoc.rs | 만들기·`file.copy_doc_uri`(묶음 L), 받는 쪽 엄격 검증·`--uri`(묶음 K, 사례 56건), **(8차 F) URL 프로토콜 등록** `lumimd:`(설정 > 파일 연결, `URL:LumiMD`·`"exe" --uri "%1"`, 원본 `MdUrlProtocolSpec` 그대로) |
| UrlForm | 완료 | src/export/web.rs, modules/files/src/recent.rs, modules/export/src/article.rs | (5차) 전에 연 주소 기록 8개(`[files] recent_urls`, 다듬지 않고 글자 그대로, 친 글로 거름, 누르면 칸에)·[기록 지우기](먼저 묻고, 창을 취소해도 지운 채)·클립보드 주소 한 줄이 처음 값(`ClipboardUrl`)·깃허브/깃랩 페이지 주소 → 원문 주소(`MdRawUrl`)·받기 **전에** 기록(오타 주소도 다시 고를 수 있게), MCP `open_url` 도 같은 길. (15차) 「그림도 내려받기」 칸(`[files] url_include_images`, 처음 값 = 지난번, [열기]를 눌렀을 때만 기억): 웹 그림이 있으면 저장 위치를 묻고 저장한 뒤 삽입 > 웹 그림 내려받기와 같은 길로 문서 옆에 받음(그림이 없으면 묻지 않음, 저장 취소면 그림 없이) |
| VersionSource | 완료 | src/history_panel.rs | lumi-git 직접 |
| WebArticle | 완료 | modules/export/src/article.rs | |
| WebImages | 완료 | modules/insert/src/webimages.rs, src/insert/web_images.rs | 삽입 > 웹 그림 내려받기·붙여넣기 때 받기(묶음 K, 사례 17건) |
| WelcomeBoard | 완료 | src/welcome.rs | |
| Workspace | 제거됨 | — | 2026-11-06 사용자 결정: 이름 붙인 작업 영역을 뺐다(세션 복원만, 늘 켬). `workspaces.json` 은 읽지 않음 |
| WorkspaceForm | 제거됨 | — | 위와 같음 |
| SCResStrings.LumiMD | 해당 없음 | resources/i18n | 문구는 ftl 로 |

## 2. 명령(`LumiMD.Shortcuts` `TMdCommand` 144개)

**144개 모두 대응이 있다**(9차 G: MoveToNewWindow·MoveToMainWindow). 예전 「4개」·「2개」는 ToggleRuler(5-B)·ToggleLivePreview(묶음 N)·창 옮기기(9차 G) 구현 전 숫자였다.

| TMdCommand | MDStudio 명령 ID |
|---|---|
| mdcNewDocument | file.new |
| mdcNewFromTemplate | file.new_from_template |
| mdcInsertSnippet | edit.insert_snippet_file |
| mdcInsertImage | insert.image |
| mdcInsertClipart | — (제거, 2026-11-12) |
| mdcInsertMath | insert.math |
| mdcInsertSymbol | insert.symbol |
| mdcInsertPhrase | — 제거됨(2026-11-06 사용자 결정) |
| mdcAddPhrase | — 제거됨(2026-11-06 사용자 결정) |
| mdcManagePhrases | — 제거됨(2026-11-06 사용자 결정) |
| mdcExtractToNote | edit.extract_note |
| mdcScripts | tools.scripts |
| mdcInsertUserName / Org / Email / Signature | — 제거됨(2026-11-06 사용자 결정) |
| mdcUserInfoSettings | — 제거됨(2026-11-06 사용자 결정), 설정 「일반」 쪽은 도구 > 설정 |
| mdcManageTemplates | file.manage_templates |
| mdcOpenDocument | file.open |
| mdcOpenUrl | file.open_url |
| mdcCloseDocument | file.close |
| mdcCloseOtherDocuments | tabs.close_others |
| mdcCloseAllDocuments | tabs.close_all |
| mdcSave / SaveAs / SaveAll | file.save / file.save_as / file.save_all |
| mdcUnpackBundle | file.unpack_bundle(묶음 L) |
| mdcPrint | (제거 — 2026-11-09 사용자 결정: 「PDF로 열어 인쇄」는 없앴다. PDF 로 내보낸 뒤 뷰어에서 인쇄) |
| mdcExportPdf / Html / Hwp / Pandoc | file.export_pdf / export_html / export_hwpx / export_pandoc |
| mdcShareCopy | file.export |
| mdcSettings | app.settings |
| mdcExit | app.quit |
| mdcUndo / Redo / Cut / Copy / Paste | edit.undo / redo / cut / copy / paste |
| mdcPasteAsCode | edit.paste_as_code |
| mdcAlignBoxTable | table.align_box |
| mdcAlignBoxTree | tools.box_tree |
| mdcBoxDrawMode | tools.box_draw |
| mdcAutoFix | tools.autofix |
| mdcNumberHeadings | tools.number_headings |
| mdcHeadingPrev / Next | go.heading_prev / go.heading_next |
| mdcDelete | edit.delete(묶음 L, 키는 편집기 Delete) |
| mdcSelectAll | edit.select_all |
| mdcFind / FindNext / FindPrev / Replace | edit.find / find_next / find_previous / replace |
| mdcGotoLine | go.line |
| mdcGoToLastEdit | go.last_edit |
| mdcProblemNext / Prev | go.problem_next / go.problem_prev(묶음 L, Ctrl+F8 / Ctrl+Shift+F8) |
| mdcBookmarkToggle / Next / Prev / Clear | go.bookmark_toggle / next / prev / clear |
| mdcFormatBold … mdcFormatHorizontalRule (18개) | format.bold·italic·strike·paragraph·h1~h6·bullet·ordered·task·link·code·code_block·quote·rule |
| mdcTableInsert / Edit / Format / Compact / CopyTsv | insert.table / table.edit / table.fit / table.compact / table.copy_tsv |
| mdcCsvToTable | — (제거, 2026-11-12) |
| mdcPrettyPrint / MinifyCode | edit.code_format / edit.code_minify |
| mdcInsertToc | — (제거, 2026-11-12) |
| mdcEditObject | edit.edit_object(묶음 L, Ctrl+Enter — 표·수식·그림·링크 순, HTML 표 갈래 없음) |
| mdcViewSource / ViewSplit | view.preview (켜기·끄기) |
| mdcViewPreview | view.preview_only(묶음 L, 탭마다) |
| mdcSlideShow | (제거됨 2026-11-06) |
| mdcToggleSidebar / Outline / AiChat / FindPanel | view.toggle_explorer / toggle_outline / toggle_ai_chat / toggle_find |
| mdcCopyDocUri | file.copy_doc_uri(묶음 L) |
| mdcSendToAgent | edit.send_to_agent(묶음 L) |
| mdcDocumentHistory | file.history(메뉴 막대에는 없음 — 보기 > 도구 창 > 기록, 2026-11-06) |
| mdcSaveWorkspace / SwitchWorkspace / ManageWorkspaces | 제거됨(2026-11-06) |
| mdcCommandPalette | app.command_palette |
| mdcGotoDocument | go.document |
| mdcToggleStatusBar | view.statusbar |
| mdcToggleSyntaxHl / LineNumbers / Ruler / HeadingPath / LivePreview / WordWrap / ReadOnly / GitChanges / GitBlame / Folding | view.syntax_highlight / line_numbers / — / heading_path / view.live_preview(묶음 N, 흐리게+꾸밈) / word_wrap / read_only / git_changes / git_blame / folding(묶음 L, 보기 > 편집기 표시 ▸). Ruler = `view.ruler`(5-B, `ruler.rs`), LivePreview = `view.live_preview` 하나(2026-11-08 원본처럼 — 하위 `view.live_preview_hide`·`_blocks`·`_reveal_token` 없앰). 제목 경로·블레임은 상태 표시줄(캐럿 줄) | (2026-11-06 제거 → 2026-11-08 부활, 편집기만 보기에서만) 
| mdcExplorerReload | explorer.refresh |
| mdcFindInFiles | edit.find_in_files |
| mdcFindFile | go.find_file(묶음 L, 찾기 도크 「파일 이름」 쪽, Ctrl+Shift+O 는 폴더 열기가 써서 키 없음) |
| mdcFoldCurrent / Unfold / FoldAll / UnfoldAll | view.fold_current / unfold_current / fold_all / unfold_all |
| mdcZoomIn / Out / Reset | view.zoom_in / zoom_out / zoom_reset |
| mdcDocumentStats | tools.doc_info |
| mdcNextDocument / PrevDocument | go.next_document / go.prev_document(묶음 L, Ctrl+Tab / Ctrl+Shift+Tab) |
| mdcSplitRight / SplitDown / MoveToOtherGroup / JoinGroups | window.split_right / split_down / move_to_other_group / join_groups(묶음 J, 창 메뉴·탭 문맥 메뉴. 더해 window.focus_next_group) |
| mdcMoveToNewWindow / MoveToMainWindow | window.move_to_new_window / window.move_to_main_window(9차 G, 고칠 수 있는 미러 칸 — 탭은 주 창에도 남음). 읽기 전용 미러 window.mirror_preview(묶음 N)도 그대로 |
| mdcSplitEditorTopBottom / LeftRight / Unsplit | view.split_down / view.split_right / view.unsplit |
| mdcHelpContents | help.manual |
| mdcHelpGuide / HelpShortcuts | help.markdown_guide / help.shortcuts(묶음 L) |
| mdcCheckUpdate | help.check_update |
| mdcAbout | app.about |

**대응 없던 30개 → 묶음 L(`src/cmd_gaps.rs`, 순수 규칙 `modules/commands`)**: 22개 구현(UserInfoSettings — 2026-11-06 제거, UnpackBundle, Delete, ProblemNext, ProblemPrev, EditObject, ViewPreview, CopyDocUri, SendToAgent, ToggleSyntaxHl, ToggleLineNumbers, ToggleHeadingPath, ToggleWordWrap, ToggleReadOnly, ToggleGitChanges, ToggleGitBlame, FindFile, ToggleFolding, NextDocument, PrevDocument, HelpGuide, HelpShortcuts). 남은 8개 중 4개(편집 그룹)는 묶음 J 가 구현, 4개 남음:

- ToggleRuler — 5-B `view.ruler`(보기 > 편집기 표시 > 눈금자 U, `[display] ruler` 기본 끔, `src/ruler.rs`): 원본 `TextEditor.pas` 룰러 칠하기 규칙(칸마다 짧은 눈금 2px·10칸마다 긴 눈금 4px + 번호·캐럿 세로선·선택 띠·바닥 선, 높이 18 → 아주 작은 글씨 × 1.8), 좌우 나란히(원문 + 미리보기)에서만 숨김(원본 `MdApplySourceOptions`). 재료는 포크 새 `EditorState::text_geometry`(거터 폭·칸 폭·가로 스크롤·캐럿/선택 x). (6차 B) 눈금자 누르기 = 캐럿을 지금 줄의 그 칸으로, 누른 채 끄는 동안 편집기 전체에 세로 안내선 + 「N칸」 표시(원본 `ShowRulerLegerLine`·`roShowGuideLine`), 놓으면 사라짐.
- ToggleLivePreview — 묶음 N `view.live_preview`(표기 흐리게·꾸밈) + 5-B 표기 감추기(아래 4절). (2026-11-06 제거 → **2026-11-08 부활**: 편집기만 보기에서만, 상태 표시줄 칸.)
  **2026-11-08 원본 맞춤**(사용자 보고 「표가 제대로 표현 안 됨, 마크다운 태그가 보임」): 원인은 하위 설정 `[display] live_preview_hide`·
  `live_preview_blocks`(예전 기본 끔)·`live_preview_reveal = "line"` 이 사용자 설정 파일에 꺼짐으로 남아 있던 것 — 원본에는 없는 스위치라
  없앴다. 이제 `view.live_preview` 하나가 원본처럼 표기 감추기(닿은 표기만 원문 — 원본 `crHost`·`MdLiveReveal`) + 표·수식·그림·제목
  위젯을 함께 켠다. 표 위젯은 원본 `DrawTable` 치수(위아래 8px, 행 = 줄 높이 + 12px, 칸 좌우 8px, 표 폭 = 열 폭 합, 머리글 정렬 없으면
  가운데)와 보일 칸 글(`livemark::visible_text` = 원본 `MdLiveTableCellText`)로 고쳤다. 감출 표기에 이스케이프 `\`·자동 링크 `<>`·위키
  링크 `[[…]]`·형광 `==`(노랑 바탕)·각주 `[^이름]`/`[^이름]:` → 위첨자 번호(원본 `mlkEscape`·`mlkAutoLink`·`mlkWikiLink`·`mlkHighlight`·
  `mlkFootnote`·`mlkFootnoteDef`)를 더했다. 시험 `ui_tests/live_parity.rs`.
- (SplitRight·SplitDown·MoveToOtherGroup·JoinGroups 는 묶음 J 가 구현 — `src/area/groups.rs`, 창 메뉴 `window.*`.)
- MoveToNewWindow·MoveToMainWindow — (9차 G) `window.move_to_new_window`·`window.move_to_main_window`(1절 DocWindow 줄).

## 3. 설정 칸(원본 `LumiMD.Settings.Ui` → 도구 > 설정...)

원본 설정 창의 섹션과 칸을 resourcestring(`SMdSettingsUi…`)에서 모두 뽑아 견줬다.

| 원본 섹션 | 칸 | MDStudio | 비고 |
|---|---|---|---|
| 사용자 | 이름·소속·이메일 | 완료 — 일반 쪽 `[user]` | |
| 사용자 | 사용자 폴더(설치형/단독형 바꾸기·옮기기·폴더 열기) | 완료 — 파일·그림 쪽 | (5차) [폴더 열기]·[포터블로/설치형으로 바꾸기], 다음 시작부터(1절 Paths) |
| 앱 | 언어 | 완료 — 셸 언어 단추 | 설정 창 칸은 없음 |
| 앱 | 문서를 미리보기로 열기 | 완료 — 일반 쪽 「시작」 `[view] start_in_preview` | (15차) 켜면 연 파일 탭이 미리보기만(보기 > 미리보기만으로 되돌림). 원본은 지난번 보기 모드가 먼저였다 — 여기는 보기 모드가 탭마다라 기본값 칸으로만 |
| 앱 | 기본 문서 폴더 | 완료 — 파일·그림 쪽 `[library] docs_folder` | 저장 창에만(열기 창은 OS 기본) |
| 앱 | 최근 파일 개수 | 완료 — `[library] recent_max`(1~8) | |
| 앱 | 확대 상한·확대 비율 기억 | 완료 — 일반 쪽 | (6차 A) 셸 `[appearance] zoom_max_percent`(최대·150·200·300%, 기본 글꼴 크기 대비)·`remember_zoom`(끄면 확대 전 크기를 `zoom_home`에 두고 다음 시작에 되돌림). 기본값은 예전과 같고 설정 파일에 새 키를 쓰지 않음(SQLStudio 동작 불변, 셸 시험). 원본의 최솟값 50% 고정 대신 셸 글꼴 하한 10px |
| 앱 | 창 위치와 크기 기억 | 완료 — 일반 쪽 「시작」 셸 `[window] remember` | (15차) 끄면 다음 시작부터 가운데 기본 크기, 바뀐 자리도 적지 않음, 저장 값은 남김(다시 켜면 그 자리). 셸 추가 API — 기본 참은 파일에 안 씀(SQLStudio 그대로) |
| 앱 | 미리보기 미리 준비 | 해당 없음 | 웹뷰 예열 |
| 파일 연결 | .md·.txt·.json·.xml, 묻기, lumimd:// | 완료 — 설정 > 파일 연결 | (8차 F) 현재 사용자 레지스트리, 기본 앱은 Windows 설정. (10차) 「시작할 때 파일 연결 여부 묻기」 체크·시작 묻기(Product 줄). (2026-11-14) `.lumiplugin` 줄 — 두 번 클릭하면 문서가 아니라 플러그인 설치 확인 상자(시작 묻기 대상 아님, docs/71 11.9절) |
| 네트워크 | 프록시 모드·주소·우회·계정·암호 | 완료 — 네트워크·Git 쪽 | (6차 A) `[network] proxy`(시스템 따르기 기본·사용 안 함·직접 지정)·`address`·`bypass`·`user`, 암호는 OS 키 저장소 `proxy-password`만. `lumi-rest` 프록시(`proxy.rs`): **켜도 SSRF 검사가 남는다** — 프록시로 보낼 요청은 보내기 전에 이 PC 에서 이름을 풀어 모든 주소를 허용 목록 규칙으로 검사, 못 풀면 보내지 않음(`Refusal::ProxyLookup`), 리다이렉트는 직접 따라가며 걸음마다 검사, 리졸버는 프록시 서버 이름에만 사설 주소 허락. 웹 열기·웹 그림·스크립트 fetch·업데이트·Pandoc 받기가 따른다. 남는 틈·없는 것: 이 PC 와 프록시의 DNS 답 차이(분할 DNS·리바인딩)는 클라이언트가 못 막음, PAC/WPAD·Windows 통합 인증(원본: 계정 비우면 로그인 계정) 없음 → 계정 프록시는 Basic, AI 연결(`lumi-ai`)은 OS 프록시만 따르고 「직접 지정」은 안 걸림 |
| 업데이트 | 시작할 때 확인 | 완료 — 업데이트 쪽 | 저장소 칸 추가 |
| Git | Git 경로 | 완료 — 네트워크·Git 쪽 | (6차 A) `[git] path`(비면 PATH), 칸 아래 쓰는 git 경로·판. 변경 줄·블레임·문서 기록이 모두 `system_prefs::find_git` |
| Git | 변경 내용 표시 | 완료 | 보기 > 편집기 표시 > 변경 줄 표시(`[display] git_changes`, 묶음 L) |
| Git | 블레임 표시 | 완료 | 보기 > 편집기 표시 > 블레임(`[display] git_blame`, 묶음 L): 상태 표시줄에 캐럿 줄만. (5차) 전체 블레임 + 줄 대응·누르면 커밋 비교(`go.blame_commit`). (7차 D) 줄 끝 글 `view.git_blame_inline`(기본 끔) |
| 진단 | 로그·수준·크래시 증거·전송 동의·기록 폴더 | 완료 — 파일·그림 쪽 진단 | (15차) 「진단 로그 남기기」 `[diag] log`(기본 켬, 끄면 다음 시작부터 수준 `off` — 줄을 쓰지 않음, 패닉 보고·미니덤프는 따로). (6차 A) SQLStudio 와 같은 `lumi_diag::minidump`(프로세스 밖 감시, **로컬만**)·`[crash] minidumps`(묻기 기본·남기기·남기지 않기)·`keep`·`notify`, 다음 시작 알림·동의 대화상자([계속 남기기]·[남기지 않고 삭제]·[크래시 폴더 열기]), [기록 폴더 열기]·[크래시 폴더 열기]. **서버 전송 동의는 해당 없음** — 원본도 업로드 주소를 정하지 않아 보내지 않았다(Settings.Ui 줄, 10차 대조), lumiStudio 진단은 로컬만(docs/16). 실제 비정상 종료로 덤프가 남는 것은 화면으로 확인 안 함(UI 시험은 가짜 덤프) |
| 앱 단축키 | 명령별 단축키 | 완료 — 도구 > 단축키 설정... | 별도 창 |
| 편집기 단축키 | IDE 글쇠 배치 | 완료 — 도구 > 편집기 단축키 배치... | 7차 C(원본 배치 넷) + 8차 F 배치 이름 기억 `[editor] keymap_preset` |
| 소스 편집기 | 글꼴 | 완료 — 편집기 쪽(+ UI 글꼴) | |
| 소스 편집기 | 글꼴 크기 | 완료 — 일반 쪽 | |
| 소스 편집기 | 탭 폭 | 완료 — 문서 쪽 | |
| 소스 편집기 | 줄 간격·오른쪽 안내선 | 완료 — 미리보기·완성 쪽 `[editor] line_spacing`·`margin_column` | (묶음 N) 줄 간격은 편집기 요소 `line_height`, 안내선은 포크 `lumi_editor_look.rs` |
| 소스 편집기 | 자동 줄 바꿈 | 완료 — 보기 쪽 | 새 탭부터 |
| 소스 편집기 | 줄 번호 | 완료 — 편집기 쪽 | 열린 탭에 바로 |
| 소스 편집기 | 커서 줄 강조 | 완료 — `[editor] active_line` | (묶음 N) 포크 `set_active_line_highlight` |
| 소스 편집기 | 미니맵·눈금자·미니 도구 모음 | 완료 | 미니맵 = 보기 > 편집기 표시 > 미니맵(`[display] minimap`, 묶음 L, 포크 `minimap.rs`). 눈금자 = 보기 > 편집기 표시 > 눈금자(`[display] ruler`, 5-B). 미니 도구 모음 = 떠 있는 문맥 도구(묶음 J `[nav] context_bar`) — (6차 A) 설정 편집기 쪽 「미니 도구 모음 표시」 칸(보기 메뉴와 같은 값) |
| 소스 편집기 | 접기 여백 | 완료 — 편집기 쪽 | |
| 소스 편집기 | 마크다운 린트 | 완료 — `[editor] lint` | (묶음 N) 2026-11-07부터 편집기 진단(물결 밑줄·거터 표식·스크롤바 눈금·마우스 카드, `src/lint_marks.rs`)과 아래 「문제」 탭(`src/problems_panel.rs`)으로 보임. 끄면 둘 다 지움. 글이 바뀌면 쉼 뒤 배경에서 다시 검사 |
| 소스 편집기 | 찾은 텍스트 강조 색 | 완료 — `[editor] search_color` | (묶음 N) 테마 기본·노랑·주황·초록·파랑(반투명), 포크 `set_search_match_color` |
| 소스 편집기 | 현재 일치 색(`findCurrentColor`) | 완료 — 미리보기·완성 쪽 `[editor] search_current_color` | (15차) 같은 다섯 색, 다른 일치보다 짙게(불투명도 0.62). 테마 기본 = 선택색(예전 그대로). 포크 `set_search_current_color`(우리 파일 `lumi_editor_look.rs` + `element.rs` 한 줄) |
| 목차 창 | 목차 쪽·문제 쪽 보이기(`outlineTabHeading/Problem`) | 뺌(2026-11-07) — 목차 창은 목차 한 쪽, 문제는 아래 「문제」 탭, 「속성」 쪽은 제거. 옛 키는 읽어 무시 | (15차) 끈 쪽은 탭째 빠지고 보던 쪽이면 보이는 첫 쪽으로. 「속성」 쪽(원본에 없음)은 늘 보임. 원본은 이 칸을 설정 창에 내지 않았다 |
| 소스 편집기 | 박스 트리 선 모양 | 완료 — 미리보기·완성 쪽 고르기 | (묶음 N) 괘선·ASCII |
| 소스 편집기 | 편집기 나누기 | 완료 — 편집기 쪽 | (6차 A) `[editor_split] handles` = 사용 안 함·위아래(기본, 원본과 같음)·좌우·둘 다 + 손잡이: 나뉘지 않은 편집기 오른쪽 위(위아래)·오른쪽 아래(좌우) 모서리 막대를 끌어 놓은 자리에서 나눔(끄는 동안 자리 선, 실제 마우스 UI 시험). 원본은 스크롤바 끝에 붙었으나 포크 스크롤바에 손잡이 칸이 없어 편집기 모서리에 겹쳐 그림. 나누기 자체(포크 미러·명령)는 묶음 G |
| 소스 편집기 | 구문 강조·제목 색·구문 색 | 완료 — 구문 색 쪽 | 구문 강조 켜기·끄기(`[display] syntax_highlight`, 묶음 L). (9차 G) 제목 1~6·구성 일곱 사용자 색 `[source_colors]`(테마 토큰 위 덮어쓰기, 미리 보기·[기본값]·대비 경고 — 1절 SourceConfig 줄) |
| 자동 완성 | 문법·코드 언어·조각·이모지·링크 대상·자동 표시 | 완료 — `[complete]` | (묶음 N) 저절로 열기·코드 언어·문법 조각·이모지/기호·링크 대상(제목·블록) |
| 미리보기 | 본문 폭·문서 위 속성 표시 | 완료 — `[preview] max_width`·`show_properties` | (묶음 N) 같은 쪽에 표 도구·끌어오기·미리보기 → 편집기 굴림 맞추기 칸 |
| 파일 | 지난 문서 다시 열기·바깥 변경·BOM·줄바꿈 | 완료 — 문서 쪽 | |
| 파일 | 그림 이름 접두어·대체 텍스트·웹 그림 다운로드 | 완료 — `[image]` | 접두어는 문서 이름으로 못 지을 때만(원본과 같다) |
| 인쇄 | 제목과 쪽 번호·여백 | **제거(2026-11-09)** — 인쇄 기능과 `[print]` 설정을 함께 없앴다 | — |
| AI 연결(MCP) | 켜기·포트 | 완료 — MCP 쪽 | 쓰기 허용 칸 추가 |
| AI 연결(MCP) | 연결할 앱 명령·토큰 보기/새로 만들기·Claude 등록 | 완료 — MCP 쪽 「연결」 | (6차 A) 토큰 보기/숨기기(누를 때만 키 저장소를 읽음, 대화상자를 다시 열면 가림)·새로 만들기(먼저 묻고, 켜진 서버는 새 토큰으로 다시 엶)·[Claude Desktop 에 등록](설정 파일 `mcpServers.mdstudio` 합치기, 다른 설정 보존, 원래 파일 `.bak`, 다리 없으면 거절, 먼저 묻기)·연결할 앱 조각 복사: Claude Code(다리, 토큰 없음)·Gemini CLI·Codex·VS Code·Cursor(HTTP + Bearer). 조각 모양은 `md_studio_mcp::connect`(단위 시험). **각 앱으로 실제 등록해 본 것은 아님**(Gemini·Codex 명령 꼴은 문서 기준) |
| AI 채팅 | 공급자·API 키·모델 | 완료 — AI 쪽 | 주소·최대 토큰 추가, (묶음 M) 프리셋 8개(Gemini CLI 포함) 등록·기본·작업별 모델·연결 시험·로컬 서버 안내 |
| AI 채팅 | 확인 없이 실행할 작업 | 해당 없음 | AI 는 [넣기]로만 바꾼다 |
| 플러그인 | Pandoc·Kordoc 내려받기·업데이트·제거 | 완료 | 설정 > 외부 도구(Pandoc 경로·판·설치 안내). (5차) Pandoc 내려받기(SHA-256 확인)·제거, (8차 F) 실제 GitHub 로 확인. (10차) 이어받기·[새 판 확인]·[새 판 내려받기](Plugins 줄). kordoc 은 내장이라 받을 것 없음. (15차) 「Pandoc 사용」 칸 `[tools] use_pandoc` — 끄면 PATH 에 있어도 없는 것으로(내보내기 갈래 흐림·들여오기·MCP), 원본과 기본값이 다름(아래 15차 '의도적 차이') |
| 플러그인 | 편집기 DLL 플러그인 | 해당 없음 | |

## 4. 5-B: 눈금자·실시간 미리보기 표기 감추기 (2026-11-04)

**눈금자** — 위 2절 ToggleRuler. 포크에 새 파일 `base/text_geometry.rs`(읽기만, 상태 구조체 수정 없음).

**표기 감추기** — 조사 결과와 판단:
- 포크 표시 지도에는 글자 숨김 층이 따로 없지만, **인라인 토큰**(문서 주석으로 붙는 원자 개체)이 쓰는 두 장치가 이미 있었다:
  ① 랩 층 `set_inline_metrics(범위 → 폭)`(줄 바꿈이 바뀐 폭을 셈한다, 편집을 따라간다), ② 줄 배치 `InputLine::inline`(원문 바이트 자리를 지키는
  조각 배치: x↔바이트 변환·누르기·선택·찾기 칠하기가 모두 이것을 거친다). 감춘 범위를 **폭 0·글 없는 조각**으로 넣으면 원문 자리 짝이 그대로
  남는다. 토큰 자체는 문서 기록·실행 취소에 들어가고 캐럿이 원자로 건너뛰어 감추기에 쓸 수 없다 → 같은 장치를 쓰는 **표시 전용** 층을 새 파일
  `editor/conceal.rs`로 만들었다(display_map 칸 하나·편집 따라가기 한 줄, element.rs 고리 세 곳).
- 깨질 수 있는 것과 막은 방법:
  - 캐럿 이동·IME·입력: 선택(여러 캐럿 각각·열 블록 각 행·여러 줄 선택 전체·IME 조합 범위)이 닿은 줄은 **레이아웃 때 그 프레임에** 감추기에서
    뺀다 → 캐럿이 감춘 글자 안에 놓인 채 그려지거나 입력되는 일이 없다(앱 디바운스와 무관).
  - 실행 취소·기록·저장·복사: 감추기는 문서가 아니다(값·기록·변경 사건 그대로). 편집은 범위를 랩 층과 같은 규칙으로 옮긴다(닿으면 버림).
  - 다른 기능: 감춘 범위가 있는 줄만 조각 배치로, 나머지 줄은 예전과 같은 경로. 조각 배치에도 강조 줄·배경 조각·공백 표시를 그대로 건다.
    범위가 없으면 고리는 읽기 한 번뿐이다(sql-studio 등 다른 사용처 동작 불변, gpui-base 전체 시험 통과).
  - 시험: 포크 창 시험 7(캐럿 줄 밖만 폭 0, 같은 프레임 드러냄, 여러 캐럿·여러 줄 선택, 편집·실행 취소, 캐럿 줄 한글 조합, 감춘 줄 누르기 → 원문 자리, 줄 바꿈) + 단위 3, 앱 UI 시험 2.
- 남은 한계(원본과 다름):
  - 위아래 화살표로 감춘 줄에 들어가면 목표 x 는 감춘 배치에서 잡고, 들어간 뒤 줄이 드러나 캐럿이 옆으로 밀려 보인다(옵시디언과 같은 동작).
  - 마우스로 끌어 고르는 중에 지나는 줄이 드러나며 글이 움직인다.
  - 줄 머리 표기(`## `) 앞을 누르면 표기 뒤에 캐럿이 놓인다.
  - ~~원본처럼 제목 줄 높이를 키우거나 표·수식을 소스 안에 그리지는 않는다~~ → 7차 D(아래 절)에서 포크 편집기 블록으로 했다(줄 높이는 한 줄 단위).
  - 인라인 토큰이 보이는 편집기에서는 감추지 않는다(조각 배치를 토큰이 쓴다 — MDStudio 는 토큰을 쓰지 않음).
  - (6차 B) 설정 > 미리보기·완성에 「캐럿 줄 밖 표기 감추기」 칸(실시간 미리보기를 켰을 때만, 메뉴와 같은 `[display] live_preview_hide`). 3개 OS 실제 IME·화면 확인은 안 함.
    → 2026-11-08 없앰(원본에 없는 하위 스위치 — 위 ToggleLivePreview 줄).

## AI 채팅·찾기를 SQLStudio 와 같게(2026-11-04)

- **AI 채팅**: `src/ai_chat.rs`(새 파일, 예전 `ai_ui.rs` 의 채팅 패널을 옮겨 다시 만듦). SQLStudio `src/ai/panel.rs`와 같은 구역·카드·작성부·슬래시.
  SQL 전용(스키마·지식 팩·SQL 실행·결과 셀)은 문서 작업으로 바꿨다: 작업 단추·슬래시가 고른 글(없으면 작업 규칙대로 문서 전체)을 보내고 답을
  카드로 받는다 → [바꾸기 미리 보기]가 기존 미리 보기 창(`ai_ui::open_ready_preview`, [넣기]·그 사이 바뀌면 거절)을 연다. 메뉴의 같은 작업은
  예전처럼 바로 미리 보기 창. 자유 대화 자료는 칩에서 고른 것만(기본 보내지 않음), 열린 문서 모두는 문서마다 꼬리표·12만 자 상한
  (`prompt::chat_message_docs`). 시스템 글은 `lumi_ai::guard_system`(자료는 지시가 아님).
- **공용으로 올린 것**(SQLStudio 동작 불변, 같은 시험 옮김): `lumi_shell::ai_chat` — 입력란 높이 계산·저장 형식(`composer`), 슬래시 열림·거르기
  (`slash`), 도구 줄 모양(`toolbar_look`), 따라 내려가기(`follow_after`), 높이 손잡이 모양(`split_line_appearance`, SQLStudio 레퍼런스 스플리터도
  이것), `lumi_filesearch::shown` — 일치 줄 미리 보기·상대 폴더·최근 찾은 글·미리 채우기·`RecentCursor`.
- **찾기**: `src/find_panel.rs`를 SQLStudio 찾기 패널 모양으로(머리 줄 아이콘 단추·둘째 줄 범위/포함/제외/숨김/.gitignore·바닥 상태 줄·빈 상태·
  결과 문맥 메뉴 열기/경로 복사/파일 탐색기에서 보기). MDStudio 고유(연산자·정렬·접기·바꾸기·이 문서)는 그대로.
- 다른 점·남은 것: ~~막을 경로는 MDStudio 에 그 의존이 없어 넘기지 않는다~~ → (6차 A) 목록을 `lumi_filesearch::sensitive`로 옮겨
  SQLStudio·MDStudio 찾기와 스크립트 파일 권한(`lumi_script_db::Guard`)이 같은 한 곳을 쓴다. ~~Everything 설정 키는 `[find] everything`~~ →
  (6차 A) SQLStudio 와 같은 `[files] everything`, 옛 `[find] everything` 은 읽기만 하고 바꾸면 새 자리에 쓰고 지운다.
  채팅 대화 기록 자동 저장(`save_history`)·사용자 AI 함수·카드 '보낸 컨텍스트' 펼치기·한영 교정은 없음. 실제 화면·실모델 호출 확인 안 함.

## 6차 A: 남은 설정 칸·크래시 진단·프록시·편집기 나누기 손잡이 (2026-11-04)

- 설정 「네트워크·Git」 쪽(`src/system_prefs.rs`, 문구 `system.ftl`): 프록시·Git 경로. 진단 칸(미니덤프)은 「파일·그림 › 진단」, 확대 칸은 「일반」,
  미니 도구 모음·나누기 손잡이는 「편집기」, MCP 연결 칸은 「MCP」 아래(`src/mcp_connect.rs`). 칸별 내용은 3절.
- 공용 변경(SQLStudio 동작 불변): `lumi-rest` 프록시(정하지 않으면 예전처럼 no_proxy, 시험 4+3), `lumi-shell` 확대 상한·기억(기본값 그대로·새 키
  안 씀, 시험 1), `lumi-filesearch::sensitive`(막을 경로 목록 이동 — `lumi_script_db::Guard`·SQLStudio 찾기가 같은 목록).
- 시험: 앱 UI 6(`ui_tests/a6.rs`: 손잡이 실제 끌기·네트워크 쪽·프록시 적용·Everything 키 이주·크래시 동의·확대 상한·MCP 칸 가림), 단위(설정 키·git 경로·
  Claude Desktop 합치기·앱 조각).
- 못 한 것(까닭): 크래시 보고 서버 전송(업로드 없음 결정), 프록시 PAC/WPAD·NTLM(reqwest·hyper-util 미지원, 직접 만들지 않음), 「직접 지정」 프록시의
  AI 연결 적용(`lumi-ai`는 별도 클라이언트 — OS 프록시는 따름), 나누기 손잡이를 스크롤바 끝에 붙이기(포크 스크롤바에 칸 없음), 실제 화면·실제 Claude/
  Gemini/Codex 등록·실제 프록시 서버 확인.

## 6차 B: 기록 비교·개체 편집·시작 스위치·설명서 대조·Kordoc 재평가(2026-11-04)

1절 표의 AiEdit·BlockMap·CaretContext·DocTab·DocumentService·EditActions·ExplorerFolderPopup·HistoryCompare·HistoryPanel·HwpDoc·
Kordoc·ManualInventory·ScopeText·ShellUtils·SourceConfig 줄이 이번 것이다. 시험은 `src/ui_tests/b6.rs`(UI 9)·`src/ui_tests/manual.rs`·
`modules/preview/src/blockdiff.rs`·`modules/export/src/doc_import.rs`(손으로 지은 HWP 5·DOCX·XLSX)·`modules/insert/src/table.rs`·`modules/commands/src/object.rs`.

- **찾은 결함**: 기록 창 되돌리기가 편집기 값이 아니라 문서 모델(편집 사건 뒤에 따라옴)을 읽어, 방금 친 글자를 낡은 글로 통째 덮을 수 있었다 → 편집기 값을 읽는다.
- **이번에 안 한 것과 까닭**
  - ~~MathForm 보면서 조립하는 편집기~~ → 7차 D 네이티브 조립(빈 칸 □·캐럿 칸 강조·Tab). MathImage(HWPX 수식 그림)는 그대로.
  - ~~LiveScan·LivePreview 의 표/수식 덧그리기·줄 높이~~ → 7차 D 포크 편집기 블록.
  - ~~글쇠 배치(SourceConfig 줄), PDF 들여오기(Kordoc 줄), HWP 그림·수식(HwpDoc 줄), 원문 두 칸 나란히 비교(HistoryCompare 줄)~~ → 7차 C.
  - ~~미리보기 비교 띠 누르기(원본 `MdBandHit`)~~ → 7차 C.
- 실제 화면(띠 모양·팝업 크기)·실제 한글/워드/엑셀 파일로 들여오기는 확인하지 않았다(손으로 지은 최소 파일로만 시험).

## 7차 D: 소스 편집기 안 덧그림·줄 높이·줄 끝 글·변경 구간 툴팁·수식 보면서 조립 (2026-11-04)

앞선 판단(「포크 편집기에 줄 높이·덧그림 층이 없어 불가」)을 소스로 다시 봤다. SQLStudio 코드 렌즈(포크 `code_lens.rs`, docs/37)가 이미
"표시 행은 모두 같은 높이"를 두고 **세로 좌표에만 시각 행(= 표시 행 + 끼운 줄)** 을 더하는 층을 갖고 있어, 그 표를 일반화하면 됐다.

- **포크 새 파일 `editor/blocks.rs`**(+ `blocks_tests.rs`): `EditorBlock { lines, rows_below, cover, id }`.
  - 줄 아래 빈 칸 = 렌즈 줄과 같은 한 줄 높이 시각 행(`RowGaps`: 렌즈 줄과 블록 빈 칸을 한 표로, 같은 닻은 더함, 문서 끝 닻 허용).
    캐럿 이동·접기·열 블록·여러 캐럿·찾기·실행 취소·IME 는 표시 행으로 움직여 빈 칸을 모른다(건너뛴다). 스크롤바 눈금·미니맵·고정 스크롤·
    캐럿 드러내기는 이미 시각 행 API 를 써서 그대로 맞는다.
  - 덧그림 = 앱 그리기(`BlockRenderer`)가 덮는 줄 + 빈 칸 전체를 불투명 바탕으로 덮는다. 선택(여러 캐럿·열 블록 행·여러 줄 선택·IME 조합 —
    표기 감추기와 같은 `selection_lines`)이 닿으면 **같은 프레임**에 원문이 보이고 그리기는 빈 칸에만(`revealed`). 캐럿이 가려진 글 위에 놓이지 않는다.
  - 덧그림 누르기 = 그 줄 처음(빈 칸은 마지막 덮는 줄 끝)에 캐럿, 휠은 편집기로, 위에서는 호버 카드 막음.
  - 편집은 첫·마지막 줄을 북마크 규칙으로 옮긴다 — 줄 안 타자에 빈 칸이 사라지지 않아 화면이 튀지 않는다. 덮는 줄이 접혀 숨으면 블록도 숨는다.
  - **블록이 없으면 세로 좌표는 예전 렌즈 경로 그대로**(SQLStudio 코드 렌즈·열 블록·편집기 분할 불변 — gpui-base 1,469 통과, `cargo check -p sql-studio` 통과).
- **포크 새 파일 `editor/line_end_text.rs`**: 줄(소프트 줄 바꿈이면 마지막 행) 끝 공백 3칸 뒤에 흐린 글. 배치·가로 스크롤 길이에 들지 않는다.
- **앱 `src/live_blocks.rs`**(자리 스캔은 툴킷 독립 `modules/preview/src/liveblock.rs`):
  - 보기 > 편집기 표시 > **실시간 미리보기: 표·수식·그림·제목**(`view.live_preview_blocks`, `[display] live_preview_blocks`, 기본 끔, 실시간 미리보기가 켜져 있을 때만,
    설정 > 미리보기·완성 칸 — **2026-11-08 없앰: 실시간 미리보기를 켜면 늘**): 제목 1~3단계 큰 글씨(1·2단계는 빈 칸 한 줄 = 줄 높이 두 배), 표 칸 격자, `$$` 수식 RaTeX 그림(빈 칸 = 그림 높이 — 캐럿이 안이면
    원문 아래에 그림이 남아 **보면서 고치기**), 홀로 선 그림 줄은 덮지 않고 아래 빈 칸 여섯 줄(문서 폴더 안 로컬 파일만 — 미리보기 규칙).
  - 보기 > 편집기 표시 > **블레임: 줄 끝에 표시**(`view.git_blame_inline`, `[display] blame_inline`, 기본 끔): 캐럿 줄 하나(GitLens 꼴), 상태 표시줄과 같은 글.
- **변경 구간 툴팁**(`git_gutter.rs` `change_hints`): 거터 표식 위에 머물면 「고친 줄 n개 — HEAD 판 m줄:」 + 옛 줄(8줄까지, 줄마다 80자).
- **수식 창 보면서 조립**(`math_slots.rs` + `math_ui.rs`): 빈 칸 □·캐럿 칸 강조 그림, Tab / Shift+Tab 빈 칸 이동(빈 칸이 없으면 평소 Tab).
- 시험: 포크 단위 4·창 5(빈 칸만큼 내려감·위아래 이동 건너뜀·끄면 예전 자리 / 선택이 닿으면 같은 프레임 드러남 / 덧그림 누르기 / 편집·실행 취소·렌즈와 같은 닻 /
  범위 밖 숨김), `md-studio-preview` 2, `md-studio-insert` 2, 앱 단위 4(`change_hints`·열 폭·모든 틀 조립 글 조판)·UI 4(`ui_tests/d7.rs`).
- **못 한 것과 근거**
  - **줄 높이는 한 줄 단위**: 포크 표시 행은 모두 `line_height` 하나라는 전제(`element.rs` 보이는 범위 = `viewport / line_height`, `layout_cursors`·마우스 맞힘·
    PageUp/Down·`state.rs` 캐럿 드러내기 `line_height * 시각 행`)를 그대로 둔 채 끼운 줄만 더한 것이다. 반 줄·글꼴 크기만큼의 높이는 이 전제를 화소 누적 표로
    바꿔야 해서(위 호출처 전부) 하지 않았다. 그래서 제목은 「원문 한 줄 + 빈 칸 한 줄」에 큰 글씨를 덮어 그린다(캐럿 줄에서는 원문 크기).
  - 큰 제목 글씨는 **캐럿이 없을 때만**: 캐럿 줄의 글자 배치는 편집기 글꼴 하나로 모양 잡는다(`layout_lines` → `shape_line(font_size)`), 줄마다 글꼴 크기를 바꾸면
    캐럿 x·선택·IME 자리가 원문과 어긋난다.
  - 표 위젯 안에서 칸을 바로 고치기(원본 `LiveTable` 편집 위젯): 덧그림은 입력 처리기를 갖지 않는다(입력은 원문 편집기 하나) — 누르면 원문 줄로.
  - 문장 속 `$…$` 수식 덧그리기: 줄 안 폭이 바뀌어야 해서(표기 감추기 폭 0 은 있지만 그림 폭만큼 넓히는 인라인 칸은 없음) 하지 않았다.
  - 수식 그림을 눌러 칸 고르기(MathLive): RaTeX 는 그림 좌표 ↔ LaTeX 자리 대응을 내주지 않는다(`ratex-svg` 출력은 글리프 경로뿐).
  - 3개 OS 실제 화면·IME 확인은 하지 않았다(창 없는 시험만).

## 8차 E: 줄마다 다른 높이·캐럿 줄 큰 제목·표 칸 바로 고치기·문장 속 수식·수식 그림 눌러 칸 고르기 (2026-11-04)

7차 D 가 남긴 「포크 줄 배치 한계」를 실제로 풀었다. 위험이 커서 ① → ② → ③ … 단계로 나눴고, 단계마다 **기본 꺼짐 / 기존 경로 불변**
(소수 높이·칸이 하나도 없으면 포크는 예전 갈래를 탄다) + 포크 시험 + 앱 UI 시험을 붙였다.

- **① 화소 누적 높이 표**(포크 새 파일 `editor/row_heights.rs` + `row_heights_tests.rs`).
  - 7차 D 까지 세로 좌표는 정수 시각 행(표시 행 + 렌즈 줄 + 블록 빈 칸 줄) × 줄 높이였다. 그 위에 표시 행별 **소수 높이**(그 행 자체가 더 높은 양 +
    그 행 아래 빈 칸, 줄 높이 단위 실수)를 앞 합으로 더한다: `y(행) = 줄 높이 × (시각 행(행) + 앞 행들 소수 높이 합)`, 위치 → 행은 표시 행 위 이분 탐색.
  - 바꾼 호출처(element.rs·state.rs·layout.rs·movement.rs·blocks.rs): 보이는 범위·내용(스크롤) 높이·줄 위쪽 y 표·캐럿 y·캐럿 드러내기(배율로 더 높은 양까지)·
    PageUp/Down(한 화면 높이만큼의 행 수, `page_rows`)·덧그림 자리·`set_blocks` 스크롤 보정. 마우스 맞힘·선택·찾기 칠하기·IME 자리는 줄 위쪽 y 표와
    줄 배치(`LineLayout`)를 거치므로 표를 바꾸자 함께 맞았다. 접기·열 블록·여러 캐럿은 표시 행으로 움직여 그대로.
  - 앱 API: `EditorBlock::with_text_scale(배율)`·`with_extra_below(줄 수, 소수)`. 미니맵·스크롤바 진단 눈금은 정수 시각 행 근사로 둔다.
- **② 캐럿 줄 큰 제목**: 포크 `LineLayout::row_scale` — 블록이 배율을 건 줄은 `글자 크기 × 배율`로 모양 잡고(표기 감추기 줄도) 그 줄 행 높이 = 줄 높이 × 배율
  (`position_for_index`·`wrapped_line_at`·`size`·`paint`). 캐럿 x·캐럿 높이·선택 모서리·줄 번호·현재 줄 바탕이 큰 글씨와 맞는다. 앱은 한 줄짜리 짧은 제목
  (48칸 이하)에 1.6/1.35/1.15배를 건다 — **캐럿이 그 줄에 있어도 원문이 같은 큰 글씨**(덧그림과 크기가 같아 드러날 때 줄이 움직이지 않는다).
  - 한계: 소프트 줄 바꿈 끊는 자리는 표시 지도가 기본 글자 크기로 정한다(배율 줄이 넘치면 오른쪽으로 삐져나감) → 긴 제목·setext 제목은 7차 D 방식
    (빈 칸 한 줄 + 덮어 그린 큰 글씨). IME 후보 창 높이는 기본 줄 높이.
- **③ 표 위젯 안 칸 바로 고치기**(`src/live_blocks.rs`, 규칙은 `modules/insert/src/table.rs` `cell_range`·`rewrite_cell`·`cell_text`).
  - 덧그림 안 칸이 마우스를 먼저 받아(포크 블록 바깥 처리기보다 안쪽) 그 칸 자리에 한 줄 입력란을 그리고 초점을 준다(글 전체 선택). 덧그림 요소는
    편집기 요소 안에서 prepaint 되어 키 전달 경로가 편집기 아래로 이어진다 — 한 줄 입력란이 Enter 를 위로 넘겨 원문 편집기가 줄을 나누던 것을 칸 둘레
    `on_action(Enter)`로 멈췄다(UI 시험에서 찾음).
  - Enter·초점 떠남 = 원문 표 줄의 그 칸만 다시 쓴다(다른 칸·테두리·구분 줄 그대로, `apply_edits` 한 번 = 실행 취소 한 번), Esc = 버림. 고치는 사이 그 줄이
    밀렸으면 같은 글 줄을 위아래 64줄에서 찾고, 바뀌었으면 쓰지 않는다. 읽기 전용 문서는 예전처럼 원문 줄로 캐럿.
- **④ 문장 속 `$…$` 수식**: 포크 `conceal.rs` 에 **줄 안 덧그림 칸**(`InlineBox` — 표기 감추기와 같은 조각 배치·랩 층 폭 경로에 폭만 더함). 원문 범위가
  그림 폭만큼 비고 앱이 그 칸에 RaTeX 그림(행 높이 0.95에 맞춰 줄임)을 그린다. 선택이 닿은 줄은 같은 프레임에 원문, 편집을 따라감, 칸은 마우스를 받지 않아
  누르면 그 줄로. 자리는 `liveblock::live_inline_math`(미리보기와 같은 파서 — 코드 안 `$` 는 아님, 목록·인용·표 칸 안 것도). 그림이 구워지기 전엔 원문.
- **⑤ 수식 그림 눌러 칸 고르기**(`src/insert/math_ui.rs`, `modules/insert/src/math_slots.rs` `hit_map`·`pick_slot`, `modules/render` `math_boxes`).
  - RaTeX 그림(`ratex-svg`)은 글리프 경로뿐이라 그림 좌표 ↔ LaTeX 자리 대응이 없다(7차 D 판단은 맞음). 그러나 그 전 단계 **표시 목록**
    (`ratex_layout::to_display_list`)은 그리기마다 위치·색을 갖는다. 그래서 이름 칸이 아닌 묶음마다 서로 다른 색(`\color`, 조판 모양은 바꾸지 않음)을 입힌
    「맞힘 글」을 같은 옵션으로 조판해 그리기 자리(글자 상자는 글꼴 비율 어림: 너비 0.6em, 위 0.75em·아래 0.25em, 선·경로는 실제 상자)를 얻고, 누른 점에 닿은
    (없으면 10px 안 가장 가까운) 그리기의 색 → 칸 → 그 칸 내용 끝(빈 칸이면 두 괄호 사이)에 캐럿. 색은 가장 안쪽 묶음 것이 이긴다.
  - 남은 것: 그림 위에서 바로 치기(그림 안 캐럿·글자 단위 자리 — MathLive 수준은 글자마다 상자와 LaTeX 바이트 대응이 필요한데 표시 목록 항목에는 원문 자리가
    없다. 묶음 단위 색은 되지만 글자 단위로 늘리면 `\color` 가 수천 개 묶음을 만들어 조판 모양이 달라질 수 있다), 글자 상자 어림(아주 기울거나 큰 글자는 빗나감).
- 시험: 포크 단위 1·창 4(`row_heights_tests.rs` 3: 반 줄·1.5배 높이·위치 → 행·끄면 예전 / 배율 2 줄 캐럿 x·높이·누르기·아래 이동 / 200줄 PageDown·끝 드러내기,
  `inline_box_tests.rs` 1), gpui-base 전체 1,474 통과. `md-studio-insert` 단위 2(`hit_map`·`rewrite_cell`), `md-studio-render` 1(`math_boxes`), `md-studio-preview` 1
  (`live_inline_math`), 앱 UI 4(`src/ui_tests/e8.rs`: 캐럿 줄 큰 제목·표 칸 바로 고치기·문장 속 수식·수식 그림 눌러 칸 고르기), 7차 D 시험(`d7.rs`)은 새 높이 규칙으로
  갱신. 회귀: `cargo check -p sql-studio` 통과, 포크 코드 렌즈·열 블록·편집기 분할(미러)·표기 감추기 시험 불변(gpui-base 전체에 들어 있음).
- 3개 OS 실제 화면·IME 확인은 하지 않았다(창 없는 시험만).

## 7차 C: PDF 들여오기·.hwp 그림·수식·편집기 글쇠 배치·띠 누르기·나란히 비교 (2026-11-04)

이전 판단(「불가·보류」)을 다시 팠다. 1절 표의 BlockMap·DocumentService·HistoryCompare·HwpDoc·Kordoc·SourceConfig 줄이 이번 것이다.

- **PDF 들여오기**(Kordoc 줄, `modules/export/src/pdf_import.rs`).
  - 크레이트 평가: `pdf-extract` 0.12.1(MIT)을 골랐다 — 글자마다 글자 공간 → 쪽 공간 행렬·폭·크기를 넘겨 주는 `OutputDev` 가 있어 kordoc 의 좌표 규칙을
    그대로 걸 수 있고, ToUnicode·CID(Identity-H)·Type1/CFF 내장 부호화를 푼다. `lopdf` 만으로는 글 순서만(위치 없음), `pdf_oxide` 는 의존이 크다.
    새 잠금 항목 9(pdf-extract·lopdf 0.42·adobe-cmap-parser·cff-parser·type1-encoding-parser·postscript·pom·ecb·euclid 0.20 — 모두 MIT/Apache).
  - **찾은 결함**: pdf-extract 가 CID 글꼴 `/W` 의 범위 꼴(`첫 끝 폭`)을 잘못 읽어(끝·폭 자리에 첫 번호, 범위 비움) 폭이 `/DW`(흔히 0)로 떨어지고 모든 글자가
    한 점에 겹친다(krilla·한컴 등이 쓰는 꼴). 크레이트를 고치지 않고 읽기 전에 문서의 `/W` 를 배열 꼴로 고쳐 쓴다(`normalize_cid_widths`).
  - 옮긴 kordoc 규칙(원본 TypeScript `src/pdf/text-line.ts`·`line-wrap.ts`·`block-detect.ts`·`text-clean.ts`): 가짜 볼드·0pt 숨은 글, 3pt 줄 묶기, 탭(2em/30pt)·
    공백 힌트·0.17em·마커 뒤 공백·아시아-라틴 자동 간격·균등배분, 첨자 줄 흡수, 글자 수 기준 크기 중앙값의 1.5/1.3/1.15 배 제목, `bodyLineJoins`(찬 줄 0.25em·
    넓은 줄 12em·줄 간격 2em/이웃 1.05배/3.5em) + `wrapJoiner`(조사·어미·받침·`WrapLexicon` 문서 어휘 증거), 쪽 넘김 잇기, 쪽 번호·되풀이 머리/꼬리, 점 리더.
  - 어림으로 대신한 것: 표 격자(원본 `table-grid`·`clip-cells`·`cluster-detector` 4천 줄 넘음, 선 경로 해석 필요) → 탭 칸 수가 같은 줄이 둘 이상이면 표.
    다단(`columns`·`xy-cut`) → 쪽 폭 30~70% 사이 골을 찾는 두 단 나눔. 각주·OCR·수식 모델·이미지 뽑기는 없다.
  - 실제 PDF 손 확인: 한국유방암학회 진료권고안(목차 표·제목·본문 문단 이음 바름, 쪽 머리 지움), 두 단 논문(본문 단은 나뉨, 첫 쪽 초록 영역은 섞임), 앱 사용설명서.
- **.hwp 그림·수식**(HwpDoc 줄): rhwp 를 링크하지 않고 이미 쓰는 `cfb` 로 됐다(크기·빌드 시간 측정 불필요). 수식은 새 `modules/export/src/hwpeqn_rev.rs`.
- **편집기 글쇠 배치**(SourceConfig 줄).
  - **포크 수정은 필요 없었다**: GPUI `Unbind`(같은 키·문맥·액션 이름 바인딩 끄기)와 이름으로 짓는 액션으로, 포크가 `Input` 문맥에 묶은 키를 앱 쪽에서 덮어쓴다.
    포크 기본 키를 명령에 같은 값으로 적고(UI 시험 `editor_keys_match_fork_bindings` 가 살아 있는 키맵과 견줌) 바꾸면 엔진이 옛 키를 끈다.
  - 셸 `lumi_shell::keymap` 보강(SQLStudio 도 같이 씀): 두 벌 조합의 둘째 타는 글자·편집·클립보드 키여도 됨(`chord_reserved` — `Ctrl+K, 1`), 프리셋 미리 보기·파일
    검사가 그 명령이 이미 가진 키(예약 키 Home 등)를 지우지 않음, 이미 가진 키는 다른 명령에서 빼지 않음(의도한 문맥 겹침 유지).
  - 원본 배치 → `resources/keymaps/*.toml`(변환 규칙과 옮기지 못한 항목·까닭은 파일 끝 주석: 숫자판 글쇠·보이는 쪽 맨 위/아래·접기 사이 이동).
    예약 키(Ctrl+Y·Ctrl+Shift+Z 등)를 요구하는 항목은 미리 보기에 거부 까닭과 함께 보인다(원본은 로그에만 적었다).
- **띠 누르기·두 칸 나란히 비교**(BlockMap·HistoryCompare 줄, `src/history_panel.rs`).
- 시험: `md-studio-export` pdf_import 7(자체 PDF 내보내기로 지은 한글 PDF 왕복 포함)·doc_import HWP 그림·수식 1·hwpeqn_rev 3, `md-studio-preview` blockdiff 1,
  `md-studio-files` history 1, 셸 preset 1, 앱 단위 3(`manage/editor_keys.rs`)·UI 6(`src/ui_tests/c7.rs`: 포크 키 일치·키로 줄 옮기기/주석/짝 괄호·포크 키 덮어쓰기·
  배치 미리 보기/적용/되돌리기·나란히 비교·띠 누르기).
- **못 한 것과 근거**
  - ~~PDF 표 격자·다단 정밀 판단·각주·그림~~ → 8차 F(괘선 격자·세·네 단·각주·그림). 클립 칸·괘선 없는 칸 무리는 아직.
  - ~~두 칸 나란히 비교의 칸에서 바로 고치기~~ → 8차 F.
  - ~~글쇠 배치를 이름으로 기억하지 않는다~~ → 8차 F `[editor] keymap_preset`(키는 여전히 `keymap.toml` 차이).
  - 실제 화면·3개 OS 키 확인은 하지 않았다(창 없는 시험만).

## 8차 F: PDF 표 격자·각주·그림·다단, 두 칸 바로 고치기, 배치 이름, 파일 연결·URL 프로토콜, Pandoc 들여오기, 감사 재점검 (2026-11-04)

- **PDF 들여오기**(Kordoc 줄, 커밋 `ecbc8fab`, 새 `modules/export/src/pdf_geom.rs`): kordoc 소스맵(`E:\Works\TOOLS\node_conv\node_modules\kordoc\dist\chunk-537TR4CZ.js.map`
  `sourcesContent`)에서 `line-extract.ts`·`table-grid.ts`·`page-regions.ts` 를 꺼내 규칙을 옮겼다.
  - 괘선: pdf-extract `OutputDev::stroke/fill` 경로(이 크레이트는 `S`·`f` 만 넘긴다 — `B`·`f*` 는 넘기지 않는 크레이트 한계), 15pt·2pt·얇은 채움 1.5pt.
  - 격자: 5pt 연결 무리·8pt 좌표 뭉침·행 6pt·열 15pt, 경계선 75% 규칙의 병합 칸(마크다운은 병합을 못 적어 왼쪽 위 칸에 글).
  - 각주: `noteLines`(아래 띠 0.9배·`NOTE_START`) + 본문 작은 위첨자 번호 짝 → `[^N]`, 짝이 없으면 떼지 않는다.
  - 그림: 내용 흐름을 직접 훑어(`cm`·`q`/`Q`·폼 3단계) JPEG·JP2 그대로, Flate/무압축 8비트 회색·RGB·CMYK → PNG(`png` 0.18, 잠금에 있던 판). 24pt·16px 미만·쪽 85%·세 쪽 넘는 같은 그림 뺌.
  - 다단: 골 찾기를 각 단 안에서 한 번 더(세·네 단). 쪽마다 `catch_unwind` — pdf-extract 가 Lab 색 공간에서 `expect` 로 panic 하면 예전엔 문서 전체가 실패했다.
  - 못 한 것: 짧은 괘선 사슬 잇기·클립 칸·괘선 없는 칸 무리·적층/중첩 표 나누기(Kordoc 줄).
- **기록 비교 두 칸 바로 고치기**(HistoryCompare 줄 보강, 커밋 `9a9853ed`, `src/history_panel/edit.rs`): 나란히 보기 머리 줄 연필 → 고칠 수 있는 편집기 두 개(왼쪽 고른 판 사본·오른쪽 지금 글),
  고칠 때마다 두 칸 사이 구간 목록, 구간마다 →(되돌리기)·←, 구간 머리 누르기 = 두 칸 캐럿 이동, [문서에 적용] = 오른쪽 글로 문서(실행 취소 한 번), 칸을 연 뒤 문서가 바뀌면 거절.
  못 한 것: 두 편집기 스크롤 맞춤·칸 안 줄 색칠(포크 편집기에 줄 바탕 칠하기 API 를 쓰지 않음 — 구간 목록으로 대신).
- **편집기 단축키 배치 이름 기억**(SourceConfig 줄, 커밋 `9a9853ed`).
- **파일 연결·URL 프로토콜**(Product·Uri 줄, 커밋 `96baae46`). SQLStudio `open_with/assoc.rs` 와 규칙이 같지만 앱 모듈끼리라 `modules/files/src/assoc.rs` 에 따로 두었다 — 공용 크레이트로 올릴 후보.
- **Pandoc 들여오기**(DocumentService 줄, 커밋 `96baae46`).
- **감사 재점검**: 「부분」 18·「미구현」 3 줄을 원본 유닛(`LumiMD.AiChat`·`Product`·`Account`·`SourceConfig`·`MathImage`·`Pandoc`·`DocumentService` 등)과 다시 대조했다.
  완료로 바꾼 것 4(DocTab·DocumentService·MathForm·Uri), 미구현 → 부분 1(Product), 나머지는 남은 것과 근거를 그 줄에 적었다. 새로 찾은 갭 둘:
  AiChat 대화 기록 SQLite 저장(원본 `SCAIChatHistory.SQLite`), MathImage 의 HTML·PDF 내보내기 수식 그림 굽기(원본 `MdBakeHtmlMath`).
- 시험: `md-studio-export` pdf 단위 5(격자 둘·얇은 채움·표 렌더·각주)·pandoc 들여오기 1, `md-studio-files` assoc 3, 앱 UI 3(`c7.rs`: 배치 이름·두 칸 고치기·파일 연결 메모리 레지스트리) + 단위 1, 실검증 `#[ignore]` 4(아래).

## 실검증 (2026-11-04, 8차 F — 이 PC 에서 자동으로 돌린 것만, 화면 캡처 없음)

| 항목 | 방법(명령) | 결과 |
|---|---|---|
| HTTP 제공자 에이전트 모드 도구 왕복 | `LUMI_AI_OLLAMA=1 cargo test -p md-studio --bin MDStudio http_agent_ollama -- --ignored --nocapture` (Ollama `http://127.0.0.1:11434/v1`, qwen3-coder:30b, 온도 0) | 통과 — 도구 2회(`list_documents✓`·`read_document✓`), 답 「신제품 출시일은 11월 20일로 정해졌다.」, 범위 밖 문서 글은 답에 없음, 90.2초(모델 올리기 포함), 입력 5,440·출력 56토큰 |
| Pandoc 내려받기 흐름 | `LUMI_NET_TESTS=1 cargo test -p md-studio --bin MDStudio pandoc_real_download -- --ignored --nocapture` (앱 `install_pandoc` 그대로, 시험용 임시 데이터 폴더 — 끝나면 폴더째 지움) | 통과 — 실제 GitHub 41,761,100 바이트 1.5~2.7초, SHA-256 일치, 풀기·PE 확인, `pandoc --version` = `pandoc 3.11`, 받은 zip 지움. 이어서 그 Pandoc 으로 HTML(제목·긴 문장·표) 들여오기: `# 제목`·표·줄 안 접음 |
| 실제 문서 들여오기 | `LUMI_DOC_FILES=… LUMI_DOC_OUT=… cargo test --release -p md-studio-export --lib doc_probe -- --ignored --nocapture` | 아래 표 |
| claude·codex CLI 감지 | `cargo test -p md-studio --bin MDStudio cli_detection_on_this_pc -- --ignored --nocapture` (`--version`·도움말만, 대화 호출 없음 — 사용자 계정 비용·정책) | Claude Code `2.1.318`(`~\.local\bin\claude.exe`, stream-json·MCP 지원)·Codex `0.165.0`(`%LOCALAPPDATA%\Programs\OpenAI\Codex\bin\codex.exe`, exec·MCP 지원) 모두 「준비됨」 |

실제 문서 들여오기(릴리스 빌드):

| 파일 | 갈래 | 결과 | 시간 | 검토 |
|---|---|---|---|---|
| KBCS-2023 한국유방암진료권고안(PDF) | Pdf | 31만 자 · 제목 99 · 표 227 · 그림 10(JPEG) | 2.33초 | 목차 표·AJCC 병기 표(4열)·TNM 표가 표로, 그림 JPEG 머리 정상. 표가 쪽 사이·괘선 사이에서 둘로 끊기는 곳 있음(적층 표 나누기 없음) |
| JBC-2010 국내임상의 진료행태(PDF) | Pdf | 2.6만 자 · 제목 14 · 표 4 | 2.13초 | 두 단 본문 |
| LumiVoice 사용설명서(PDF) | Pdf | 3.1만 자 · 제목 53 · 표 39 · 그림 2 | 1.41초 | |
| MFI Darwin Genogram Story(PDF) | Pdf | 3.4만 자 · 제목 2 · 그림 19(PNG) | 0.46초 | 영문 본문 문단·그림 자리 바름 |
| LMO-2026 가계도 프로그램 비교(PDF) | Pdf | 3.2만 자 · 제목 9 · 표 15 · 그림 4 | 0.10초 | |
| NSGC-2008 Bennett(PDF) | Pdf | 4.2만 자 · 표 13 | 0.12초 | |
| NSGC-2022 Bennett(PDF) | Pdf | 105자 · 그림 1 | 0.08초 | 예전엔 문서 전체 실패(pdf-extract Lab 색 공간 panic) → 쪽마다 막아 읽히는 쪽만. 대부분 쪽이 그 panic 으로 빠진다(크레이트 결함, 고치려면 vendor 패치) |
| 문맥성경 출애굽기(.hwp) | Hwp | 22.5만 자 · 그림 1 | 0.03초 | 본문·절 번호·들여쓰기 칸이 공백으로 남음(원본 배치 그대로) |
| 미션바이블 오타모음(.hwp) | Hwp | 1.7만 자 | 0.003초 | |
| 원어해설연구 제5권(.docx) | Docx | 46.8만 자 · 표 1 | 0.04초 | 서론 문단 바름 |
| 쉬운성경 신약 각주(.xlsx) | Xlsx | 68.2만 자 · 시트 27 = 표 27 | 0.04초 | 시트마다 `## 이름` + 표, 앞 빈 행·병합 머리 행이 빈 칸으로 남음 |

사람이 확인할 것: 위 결과의 실제 화면(미리보기·표 모양), 파일 연결 실제 레지스트리 등록(시험은 메모리 레지스트리)과 탐색기 두 번 누르기·`lumimd://` 주소 열기, 두 칸 고치기 화면, 3개 OS.

## 9차 G: 대화 기록·내보내기 수식 굽기·구문 색·편집기째 새 창·기록 비교·위젯 스캔·파일 연결 공용화 (2026-11-04)

8차 F 재점검에서 남은 「부분」 줄을 원본(`E:\Works\PROJECTS\LumiMarkdownEditor` + `E:\SmartWorks\Component`)대로 채웠다. 완료 119 → 127, 부분 15 → 7(그 뒤 9차 H 가 LivePreview 를 완료로 고쳐 128 / 6 — 10차에 표를 다시 세어 맞춤).

- **AI 대화 기록 SQLite**(AiChat 줄, 원본 `SCAIChatHistory`·`SCAIChatHistory.SQLite`): `md_studio_ai::history::ChatStore`(rusqlite — 잠금에 있던 판, 새 크레이트 없음) — 표 `ai_conversations`(scope·title·model·created·updated)·`ai_messages`(role·content·attached), 범위 = 활성 문서 경로, 목록 최근 갱신 순 20개(원본 `ALimit`), 보존 30일·빈 대화 지우기(파일마다 프로세스에서 처음 열 때, 원본 `Initialize`), 제목 50자. 원본 MDStudio 판은 대화 기록 단추를 감췄다(`ShowHistoryButton := False`) — 저장소가 쌓기만 했다. 여기는 [보낼 내용 ▾] > 대화 목록과 `/list` 로 열고 지운다. 설정 `[ai.chat_history] save`(기본 켬 = 원본)·`retention_days`(기본 30) + [대화 기록 지우기](파괴 확인). 저장하는 것은 질문·답·붙인 자료 이름뿐(문서 본문·키 없음). 8차까지의 JSON 대화 폴더(`ai-chats`)는 처음 한 번 빈 범위로 옮긴다(파일은 두다).
- **내보내기 수식 굽기**(MathImage 줄, 원본 `MdBakeHtmlMath`·`MdRenderMathPng`): 새 `md_studio_export::math_bake`(HTML: `<code class="language-math …">` → RaTeX 인라인 SVG, `MathMode::{Image, Tex}`), `md_studio_render::math_vector`(RaTeX SVG → usvg 경로 → 절대 좌표 경로 목록, 새 공개 타입 `PathCmd`·`VectorPath`·`MathVector`), `pdf.rs` 가 경로를 krilla 로(문장 속 수식 = 줄 안 한 덩어리 `MathSlot`, 줄 높이를 베이스라인 위·아래로 넓힘, 블록 = 가운데·줄임). PDF·인쇄·HTML 파일·순수 HTML 붙여넣기·MCP 내보내기 도구가 같은 설정(`[export] math`). 원본은 PNG(288DPI)였다 — PDF 는 벡터라 확대해도 흐리지 않고, PNG 를 쓰지 않아 파일이 작다. 조판 실패는 원문 + 알림 꼬리말.
- **구문·제목 색 사용자 칸**(SourceConfig·Settings·Settings.Ui 줄): `src/source_colors.rs` + `modules/preview/src/srccolor.rs`. 테마 편집기 없이 **lumi-theme 토큰 위 덮어쓰기**(빈 칸 = 테마). 설정 「구문 색」 쪽(견본·`#rrggbb`·[기본값]·[모두 기본값으로]·미리 보기 편집기·대비 4.5:1 경고). 색은 바탕 칸(코드 블록·인라인 코드)은 55% 불투명으로 깔아 글자를 덮지 않는다.
- **편집기째 새 창으로**(DocWindow·MainForm·Commands 줄): 소스 판단 — 포크 `EditorState` 는 엔터티를 다른 창으로 옮길 수 없지만, 편집기 나누기의 미러(`mirror.rs`)는 상대 칸에 **부르는 쪽 창**을 넘겨 일하고 있었다. 상대 칸이 다른 창이면 그 창 안에서 부르도록(`on_peer`: `AnyWindowHandle::update` 로 상대 창을 열고 그 안에서 상대 칸 갱신, GPUI 는 다른 창 갱신을 막지 않는다) 고치면 두 창 미러가 된다 — 포크 수정은 우리 새 파일 `mirror.rs` 안(`peer_window`·`set_split_peer_window`·`on_peer`, 머리 표시·forks/CHANGES.md). 앱 `DocEditor` 창(편집기 + 미리보기, [주 창으로], Ctrl+S).
- **기록 비교 두 칸**(HistoryCompare 줄 보강): 스크롤 맞춤(`history::map_line` — 구간 밖은 줄 수 차이만큼, 구간 안은 상대 구간 같은 차례 줄; 맞추려고 옮긴 칸의 알림은 160ms 무시해 되먹임 없음, 두 칸 자동 줄 바꿈·접기 끔)·칸 안 구간 줄 바탕(왼쪽 빨강·오른쪽 초록, 포크 `RangeDecorationStyle::FillFullWidth`).
- **위젯 자리 스캔**(LiveScan 줄): 목록·인용 안 표·블록 수식.
- **파일 연결 공용 크레이트**(Product 줄): 새 `crates/core/file-assoc`(`lumi-file-assoc`: `Group`·`Registry`·`Status`·`register`/`unregister`/`status`·`register_protocol(scheme, label)`/`unregister_protocol`/`protocol_status`·`RegExe`·`parse_query`·`MemoryRegistry`). MDStudio `modules/files/src/assoc.rs` 는 표·`lumimd` 감싸기만, SQLStudio `open_with/assoc.rs` 는 표 + 다시 내보내기만(동작 불변, 표 시험 3개 그대로 — 쿼리 해석·실제 레지스트리 왕복 시험은 크레이트로 옮김).
- 시험: `md-studio-ai` history 3, `md-studio-render` math_vector 1, `md-studio-export` math_bake 1·pdf 수식 1, `md-studio-preview` liveblock 1·srccolor 1, `md-studio-files` map_line 1·assoc 1, `lumi-file-assoc` 4, 포크 gpui-base 두 창 미러 1, 앱 단위 2(`source_colors`·`edit::line_bytes`)·UI 4(`ui_tests/g9.rs`: 대화 기록 범위·끄기, 구문 색 쪽, 편집기째 새 창 왕복).
- 사람이 확인할 것: 새 창 편집(한글 IME·두 창 동시 입력 화면), 구문 색 쪽 화면·대비 경고 문구, 내보낸 HTML 을 브라우저에서·PDF 를 뷰어에서 수식 모양, 기록 비교 두 칸 스크롤 맞춤 손맛.

## 9차 H: PDF 들여오기 kordoc 잔여·pdf-extract 우회, 배율 줄 소프트 줄 바꿈·미니맵·눈금·IME 높이 (2026-11-04)

- **pdf-extract 결함 우회**(Kordoc 줄, 커밋 `7a39e10e`, 새 `modules/export/src/pdf_fix.rs` — vendor 하지 않고 읽기 전에 문서를 고친다):
  - NSGC-2022 PDF 의 panic 원인 = 색 공간 배열 `[/Lab 12 0 R]`·`[/Separation /All [/Lab R] …]` 의 둘째 값이 **간접 참조**인데
    크레이트(`make_colorspace`)가 `as_dict().expect("second arg must be a dict")`(규격은 참조 허용). 그 자리 참조를 같은 사전으로 풀고,
    자원 색 공간 가운데 크레이트가 panic 할 것(Indexed·모르는 대체 공간)은 같은 성분 수 장치 색 공간으로 — 쪽마다 panic 이 사라졌다.
  - 크레이트 `process_stream` 은 `S`·`f` 만 넘기고 `s`·`f*`·`B`·`B*`·`b`·`b*` 는 무시(경로도 안 비움), 클립 `W n` 도 무시, 폼 XObject
    `/Matrix` 도 곱하지 않는다(소스 `pdf-extract-0.12.1/src/lib.rs` 1838·1849·1860줄 확인). 내용 흐름을 같은 뜻의 연산으로 바꾼다:
    `f*`→`f`, `s`→`h S`, `B`류→`f` + 경로 다시 + `S`, `W n`→표지 색 채움(수집기가 칸 클립으로 받음), 폼은 내용 앞 `q … cm`.
    인라인 그림이 든 흐름은 lopdf 가 다시 쓰지 못해 그대로(폼 행렬은 바이트 잇기라 된다).
- **kordoc 이식**(소스맵 `chunk-537TR4CZ.js.map` `sourcesContent`): `clip-cells`(`pdf_clip.rs` — 중복·쪽 영역 걸러 내기, 층, 표 겉 클립,
  이웃 무리, 경계 뭉치기, 병합 칸, 클립 격자 안 괘선 격자 버림), `cluster-detector`(`pdf_cluster.rs` — 머리 행·의심 틈 열, 영역·여러 줄 칸,
  칸 배정·후처리, 두 단 본문·산문 표·`isChartTable`·문단 품은 후보 강등, `sideTabGlyphs`), `chainShortSegments`·`splitStackedGroup`·
  `splitNestedBoxes`·`mergeAdjacentGrids`(`pdf_geom.rs`), `mergeCrossPageTables` 핵심(쪽 끝·첫머리 16% 띠, 열 수·좌우 끝·열 경계, 되풀이 머리 행),
  `detectColumnGutter`·`detectPersistentColumnGutter`(`pdf_columns.rs`, 낱말 조각을 구절로 묶어서).
  - 안 옮긴 것과 근거: clip-cells 의 괘선 틈 이웃(`findRuledGaps` — 셀 간격 표, 이 PC 의 PDF 에 없음)·쪽 넘김 칸 이어짐(`continues` —
    마크다운이 칸 하나를 두 쪽에 걸쳐 못 적음, 표 이음이 대신)·1칸 틀(1×1 표는 마크다운에서 쓸모없음), cluster-detector 의 두 줄·두 열 작은 표
    3종(코퍼스 문턱 규칙, 시험 PDF 없음)·머리행 서체(pdf-extract 가 글꼴 이름을 주지 않음).
- **함께 고친 8차 F 결함**(커밋 `a009ff59`): 쪽 맨 위·아래 두 줄 안의 표·그림 덩어리 표지 줄이 숫자를 같게 보는 쪽 머리 키로 모두 같아져
  「되풀이 머리·꼬리」로 지워졌다 — LumiVoice 설명서 3.1만 → 3.6만 자·표 39 → 55.
- **포크 편집기**(LivePreview 줄, 커밋 `d408530e`, forks/CHANGES.md): 배율 줄 소프트 줄 바꿈(`text_wrapper` `line_scales` — `너비 ÷ 배율`로 끊음),
  미니맵·스크롤바 진단/북마크 눈금·IME 후보 높이가 화소 누적 높이(`row_heights.rs` `tick_center_units` 등)를 따른다.
- 시험: md-studio-export 91(새 15: pdf_fix 4·pdf_clip 3·pdf_cluster 5·pdf_columns 1·pdf_import 3 — 칸 클립 표·쪽 사이 표 잇기·표지 줄),
  포크 gpui-base 전체 1,476(새 2: `row_heights_wrap_tests.rs`), `cargo check -p sql-studio` 통과.
- **남은 것**: KBCS 쪽의 장 표시 글 조각(「조 기 유방 암」 — 옆 색인 탭 규칙에 안 걸리는 꼴)이 괘선 없는 표 후보 칸에 섞이는 곳(줄 125 —
  8차 F 에선 같은 글이 흐름에 흩어졌다), JBC 첫 쪽 초록 상자의 두 단 줄이 탭 표로 남는 곳(kordoc `xy-cut`·`local-regions` 미이식).

실제 문서 재실행(9차 H, 릴리스 빌드, `doc_probe` — 8차 F 코드와 같은 명령으로 다시 돌린 값과 비교):

| 파일 | 8차 F(글자 · 제목 · 표) | 9차 H(글자 · 제목 · 표) | 검토 |
|---|---|---|---|
| KBCS-2023(PDF) | 312,571 · 99 · 227 | 318,955 · 92 · 212 | 옆 색인 탭 글이 빠지고 표가 덜 쪼개짐. 위 「남은 것」 |
| JBC-2010(PDF) | 26,462 · 14 · 4 | 26,950 · 14 · 9 | `B`·짧은 괘선으로 Table 2·3 이 괘선 표로, 첫 쪽 아래 두 단이 갈림 |
| LumiVoice 설명서(PDF) | 31,372 · 53 · 39 | 36,225 · 50 · 55 | 지워지던 쪽 위·아래 표·문단 되살아남 |
| MFI Darwin(PDF) | 33,500 · 2 · 2 | 33,727 · 2 · 3 | |
| LMO-2026(PDF) | 32,394 · 9 · 15 | 33,361 · 12 · 12 | |
| NSGC-2008(PDF) | 42,117 · 3 · 13 | 42,182 · 3 · 11 | |
| NSGC-2022(PDF) | 105 · 0 · 0 | 49,318 · 12 · 41 | Lab panic 해소로 문서 전체가 읽힘, 쪽 옆 세로 저작권 글은 빠짐 |
| 출애굽기·오타모음(.hwp)·원어해설(.docx)·쉬운성경(.xlsx) | 같음 | 같음 | PDF 밖 갈래는 손대지 않음 |

## 10차: 남은 「부분」 줄을 원본 코드와 다시 대조 — Plugins·Product·Kordoc·LiveSvg·Settings.Ui 완료, HwpDoc 근거 (2026-11-04)

원본(`E:\Works\PROJECTS\LumiMarkdownEditor\src` + `E:\SmartWorks\Component`)을 줄마다 다시 읽어 구현하거나 원본 코드를 근거로 닫았다. 1절 표를 다시 세어
집계를 맞췄다(9차 G 절의 「127 / 7」은 9차 H 가 LivePreview 를 완료로 고치기 전 숫자였다 — 표는 128 / 6 이었다). 10차 뒤: 완료 133 · 부분 1 · 미구현 2 · 해당 없음 11.

- **Plugins**(커밋 `71772ffc`): 원본 `TSCHttpClient.DownloadResumable`(COMPONENT net/src/SCHttp.Client.pas 2624줄~)을 `lumi_update::resume` 으로 —
  `<dest>.part` + `<dest>.part.meta`(JSON `url`·`etag`·`lastModified`·`totalSize`, 원본과 같은 이름), `Range: bytes=<크기>-` + `If-Range`(강한 ETag,
  없으면 Last-Modified — **원본과 다른 점**: 검증자가 없으면 이어 받지 않고 처음부터. 바뀐 파일의 뒷부분을 이어 붙이지 않게), 206 은 `Content-Range`
  시작을 맞춰 덧붙이고, 200 은 앞부분을 비워 처음부터(원본은 재귀 한 번), 416 은 앞부분이 meta 의 전체 크기일 때만 끝, 끊김·중지 때 `.part`·`.meta` 를
  남긴다(원본 「다음 호출에서 이어받기 위해 남겨둔다」). 해시는 앞부분을 다시 읽어 이어 센다 — **받은 것을 믿는 근거는 기대 SHA-256 비교뿐**.
  `lumi-rest` 에 `download_with_head`(본문 전에 머리를 받아 meta 를 먼저 쓴다)를 더했다(기존 `download` 는 그 위). 원본 `MdPluginLatest` 를
  `lumi_update::plugin`(태그 앞붙이·자산 이름 틀·`github.com/<저장소>/releases/download/` 자리·`digest` 필수·`MdCompareVersions`)으로. 앱: [중지]·
  「받다 만 파일 N MB」 안내·[새 판 확인]·[새 판 내려받기].
- **Product**(커밋 `71772ffc`): 원본 `CheckFileAssociation`(MainForm.pas 11084줄~) 그대로의 시작 묻기 + 설정 칸. 라이선스·계정은 원본 상수가 비어 있어
  해당 없음(Product 줄).
- **Kordoc**: ① 쪽 아래 두 단 영역(`pdf_regions`, kordoc `local-regions.ts` `splitTrailingColumnRegion` + `page-regions.ts` `noteLines`) — 쪽 골을 못
  찾으면 아래에 다섯 줄 넘게 남는 마지막 큰 틈(22pt, 줄 간격 1.8배)에서 자르고 좌우 짝 줄 넷 이상·균형 0.55·가로지르는 조각 없음인 세로 골로 위 →
  왼 단 → 오른 단 → 각주 띠 차례, 괘선 없는 표 찾기도 세 영역 따로. JBC 첫 쪽 초록 상자(두 칸 「표」)와 소속 줄(두 칸 「표」)이 문단으로 돌아왔다.
  ② 옆 색인 탭(`side_tab_glyphs`): 같은 x 에 장 이름이 여러 토막으로 찍히면(KBCS 41쪽 「유방암 … 조기유방암 … 유방암」) 예전엔 토막 사이 틈 때문에
  기둥째 버려 표 칸에 섞였다 — 토막으로 자르고 같은 x 한 글자가 6개 넘고 토막이 둘 넘으면 모두 탭(같은 기둥 다른 토막은 경쟁 글로 세지 않음).
  ③ 작은 표 셋(`pdf_cluster` 8항, 낱말 → 구절 `phrase_cells`). ④ 암호 PDF: `pdf_to_markdown_with_password`·`doc_import::to_markdown_with_password`
  (lopdf 0.42 는 읽을 때 `LoadOptions::with_password` 로 풀어야 한다 — 읽은 뒤 `decrypt` 는 객체가 비어 있다), 앱은 암호 PDF 면 가린 입력란으로 묻고
  틀리면 「맞지 않습니다」와 함께 다시 묻는다(원본 `ALocked` → 다시 묻기, 암호는 저장·기록하지 않음). `.hwp`·`.docx` 암호 문서는 예전처럼 「가져올 수 없음」.
- **LiveSvg**: 원본 유닛을 그대로(LiveSvg 줄) — 대조기 36건 통과, 세 미리보기 길에 연결.
- **Settings.Ui**: 원본의 「서버 전송 동의」가 원본에서도 아무것도 보내지 않음을 확인(Settings.Ui 줄), 「시작할 때 파일 연결 여부 묻기」 칸.
- **HwpDoc**: 들여오기는 원본과 같음을 확인, `.hwp` 내보내기만 남김(의존 결정 — HwpDoc 줄).

실제 PDF 재실행(릴리스, `doc_probe` — 9차 H 코드(`LUMI_PDF_NO_REGIONS=1`·커밋 전 트리)와 10차 코드를 같은 명령으로):

| 파일 | 9차 H(글자 · 제목 · 표) | 10차(글자 · 제목 · 표) | 검토 |
|---|---|---|---|
| KBCS-2023(PDF) | 318,955 · 92 · 212 | 313,093 · 101 · 198 | 홀로 선 탭 글자 줄 1,147 → 148, 탭 글자 같은 칸(「유방암」·「암」·「조」…) 597 → 480. 41쪽 「1.1. 관상피내암의 정의」가 4칸 표에서 제목 + 문단으로 |
| JBC-2010(PDF) | 26,950 · 14 · 9 | 26,852 · 14 · 7 | 빠진 표 둘 = 첫 쪽 소속 줄·초록 상자의 가짜 두 칸 표. 초록이 왼 단 → 오른 단 차례로 |
| NSGC-2008(PDF) | 42,182 · 3 · 11 | 42,067 · 3 · 8 | 빠진 표 셋 = 두 단 본문이 섞인 가짜 두 칸 표(「has evolved … \| spectrum between …」), 소제목·문단 차례가 바로잡힘 |
| LumiVoice 설명서·MFI Darwin·LMO-2026·NSGC-2022(PDF) | 같음 | 같음 | 36,225·50·55 / 33,727·2·3 / 33,361·12·12 / 49,318·12·41 그대로 |

글자 수가 준 것은 표 칸 구분(`|`·`---`)과 탭 글자가 빠진 것이다. 작은 표 셋은 이 7개 PDF 에서 새로 찾은 표가 없다(숫자 그대로 — 오탐 없음, 단위 시험으로만 동작 확인).

- 시험: `lumi-update` resume 4(끊김 → Range·If-Range 이어받기, 바뀐 파일·Range 무시 → 처음부터, 416, 취소 뒤 남김·허용 밖 호스트·약한 ETag)·plugin 2(가짜
  API — UA·인증 머리 없음, 속도 제한·자산 없음)+단위 3, `md-studio-export` 단위 +4(옆 탭 여러 토막·작은 표 셋·두 단 영역·암호 PDF), `md-studio-preview`
  livesvg 2(대조기 36건), 앱 단위 4(가짜 서버 이어받기·해시 불일치, 새 판 확인, SVG 고치기·캐시) + UI 3(`ui_tests/j10.rs`: 시작 묻기 [연결]·다시 표시하지
  않음, [아니요]·체크 상자, 암호 PDF 틀린 암호 → 다시 묻기 → 맞는 암호), 실검증 `#[ignore]` 1(`pandoc_real_latest`: 실제 GitHub API → 3.13·digest, 받지 않음).
- 사람이 확인할 것: 외부 도구 창의 [중지]·[새 판 확인] 화면, 실제 Pandoc 3.13 받기(40MB 남짓 — 시험은 받지 않음), 시작 묻기 화면(디버그 빌드는
  `MDSTUDIO_ASSOC_PROMPT=1`), 암호 PDF 묻기 화면·실제 암호 PDF, `.svg` 미리보기 모양.

## 11차: 마지막 「부분」(HwpDoc `.hwp` 내보내기) 구현, Account·AccountPopup 해당 없음 (2026-11-04)

10차 보고의 「rhwp 를 들이면 잠금 44개 증가·`cc 1.4.6` 이 우리 고정 `cc 1.2.67` 과 충돌」 때문에 rhwp 를 들이지 않고, 들여오기에 쓰던 `cfb`
(OLE 복합 문서)·`flate2`(raw deflate)로 HWP 5.0 을 직접 쓴다(새 의존 0, 잠금 변화 없음). 11차 뒤 1절: 완료 134 · 부분 0 · 미구현 0 · 해당 없음 13.

- **범위 = 원본 내보내기 범위**: 원본 `LumiMD.HwpExport` 는 `.hwp`·`.hwpx` 를 같은 훑개(HTML)·같은 엔진 호출로 내고 `SaveTo` 에서 확장자로만 갈랐다
  (`LumiMD.HwpExport.pas` 1298~1306줄 `hfHwp`/`hfHwpx`). 그래서 `.hwp` 도 우리 `.hwpx`(HwpExport 줄)와 같은 범위다: 제목·문단·목록·인용·코드·가로줄·
  각주·표·수식 개체·그림 개체. 원본처럼 내보내기 창에 「아래한글(.hwp)」 을 「아래한글(.hwpx)」 앞에 따로 둔다(`ShareTargets.pas` 420~429줄 — 메뉴의
  「아래한글로 내보내기」는 원본처럼 `.hwpx`). MCP `export` 도구에 `hwp` 형식.
- **틀**: rhwp(MIT) 저장소 `saved/blank2010.hwp`(rhwp 엔진이 「새 문서」에 내장해 쓰는 틀, 한글에서 저장된 빈 문서, rev `4782e6224`, sha256 `43f47275…`).
  FileHeader(5.1.0.1, 압축)·DocInfo(글꼴 14·글자 모양 7·문단 모양 20·스타일 22)·첫 문단의 구역 정의(`secd`: A4·여백)·단 정의(`cold`)를 그대로 쓰고,
  `HWPTAG_ID_MAPPINGS` 개수를 고쳐 글자 모양·문단 모양·칸 테두리·`HWPTAG_BIN_DATA` 를 덧붙인다. 요약 정보는 틀의 것(작성자·날짜가 든)을 버리고
  원본 엔진 패치 0003(`summary_info.rs`)과 같은 꼴로 제목만 넣어 새로 짓는다. 미리 보기 글(`PrvText`)은 본문 앞 1024자, 미리 보기 그림은 틀의 빈 쪽.
- **레코드 모양 근거**(한글이 저장한 견본을 `olefile` 로 떠서 맞춤): 표 = `table-001.hwp`(CTRL_HEADER 46바이트, TABLE 의 줄마다 칸 수, 셀 LIST_HEADER
  47바이트 — 열·행 주소는 8바이트째, 6~7바이트는 안 여백·제목 칸 비트 = rhwp `hwp_spec_errata` 10), 칸 테두리 = 같은 파일의 실선 테두리 40바이트,
  수식 = `eq-01.hwp`(CTRL_HEADER `eqed` + EQEDIT: 스크립트·크기·색·기준선·빈 칸·`Equation Version 60`), 그림 = `pic-crop-01.hwp`(SHAPE_COMPONENT
  196바이트 `$pic` 두 번 + 행렬 셋, SHAPE_COMPONENT_PICTURE 82바이트) + 원본 엔진이 붙이는 원본 크기 9바이트(rhwp `serialize_picture_data`).
  그림의 대체 글·수식의 TeX 원문은 개체 설명문(스펙 표 69, `.hwpx` 의 `shapeComment` 와 같은 자리)에 담는다.
  표는 한글 기본(글자처럼)에서 「글자처럼」만 끈 값이다 — `.hwpx` 의 `treatAsChar="0"` 과 같고, 쪽을 넘는 표가 나뉜다(켜 두면 긴 표가 쪽 밖으로 넘쳤다).
- **줄 배치(`PARA_LINE_SEG`)**: 조판기가 없다. 글만 있는 문단·표 문단은 비운다 — 한글 2024 도 지연 조판된 다줄 문단을 줄 배치 없이 저장한다(rhwp
  `hangul_version_oracle.md` 「NO_LS」), 한글은 열 때 조판한다. 글자처럼 놓인 그림·수식이 든 문단만 어림 줄 배치(글자 폭 어림, 한글은 글자 단위·라틴은
  낱말 단위 나눔)를 「구현 편의」 비트(31)를 켜서 쓴다. **까닭(측정)**: 줄 배치를 모두 비우면 rhwp 가 글자처럼 놓인 그림을 그리지 않고 수식 줄이
  겹쳤다. 높이 있는 줄 배치를 비트 31 없이 쓰면 rhwp 가 세로 위치 0 을 새 쪽 신호로 읽어 쪽을 나눴고, 줄 하나로 쓰면 긴 문단이 한 줄에 눌렸다.
- **검증**: ① 우리 들여오기 왕복(단위 시험 `hwp5::tests` 4 — 제목·굵게·목록·표 칸 정렬·인용·코드, 수식 두 개·그림 한 장 풀기·없는 그림은 글,
  빈 문서·표로 끝나는 문서, DocInfo 개수 = 실제 레코드 수, 본문이 가리키는 모양 번호가 모두 있음, 틀의 작성자 이름이 빠짐). ② 원본 엔진 sc_rhwp.dll
  (`E:\Works\PROJECTS\LumiMarkdownEditor\bin\sc_rhwp.dll`, rhwp 0.8.6)이 우리 `.hwp` 를 열고(`rhwp_doc_open`) PDF 로 그림(`rhwp_doc_export_pdf`) —
  시험 문서(제목·목록·표·수식 둘·그림)는 1쪽으로 우리 `.hwpx` 를 같은 DLL 로 그린 것과 같은 모양(그림·수식·표·취소선·링크 색·음영), 78KB 마크다운
  (README + 수식 든 긴 문단 6)은 22쪽으로 `.hwpx` 와 같은 쪽 수. ③ 이 PC 의 이음오피스(IeumOffice 0.12.7, rhwp 기반, `ieumoffice hwp read`)가 309자·
  20줄로 글·목록·표를 읽음. 시험 중 찾아 고친 것: 표 칸 주소를 들여오기가 6바이트째부터 읽어 한글이 지은 표(셀 확장 속성 1)를 어긋나게 읽을 수
  있던 것(`doc_import.rs` — 34바이트 이상이면 8바이트째 먼저, rhwp `samples/table-001.hwp` 의 병합 머리 줄 「구 분 | 5월 | | | 6월 …」 이 제자리).
- 시험 실행: `cargo test -p md-studio-export`(라이브러리 100 통과·4 무시 — 새 `hwp5` 4 + 손 확인용 `hwp5_probe` 무시 1), `cargo test -p md-studio --bin MDStudio`
  145 통과·6 무시, `cargo test -p md-studio-mcp` 16 통과, `cargo check -p sql-studio` 통과.
- **못 한 것·사람이 확인할 것**: **한글(한컴오피스)로 여는 확인은 하지 못했다 — 이 PC 에 한글이 없다**(레지스트리 `.hwp` 연결 = 이음오피스뿐,
  `Program Files` 에 Hnc/Hancom 없음). 한글 2018/2020/2022/2024 에서 열림·표·그림·수식 모양·저장 후 다시 열기는 사람이 확인할 항목이다. sc_rhwp 로 그린
  PDF 에서 굵게·블록 수식 가운데 맞춤이 안 보이는 것은 `.hwpx` 도 같다(그 엔진의 글꼴·정렬 처리 — 우리 모양 레코드에는 굵게 비트·가운데 정렬이 있다).
  미리 보기 그림(`PrvImage`)은 틀의 빈 쪽 그대로라 탐색기 썸네일은 빈 쪽이다.
- **Account·AccountPopup → 해당 없음**: 원본 코드 줄 근거(Account 줄 ①~④, AccountPopup 줄). 로그인 단추를 세우는 줄이 원본에서 주석이고
  (`LumiMD.MainForm.pas` 3917줄), 그 단추가 없으면 계정 객체를 만들지 않으며(3042~3049줄), 붙을 서버 주소도 비어 있다(`LumiMD.Product.pas` 139줄).

## 12차: 독립 감사가 찾은 불일치 처리 (2026-11-04)

독립 감사가 이 표에서 찾은 다섯 가지를 원본 코드를 열어 다시 대조하고 처리했다. 12차 뒤 1절: 완료 134 · 부분 2 · 미구현 0 · 해당 없음 11(표 상태 칸을 스크립트로 셈).

- **문서 안 찾기 세 갈래**(FindInDocFrame·SourceFind 줄): 원본은 그대로·와일드카드·정규식(`DocTab.pas` 123~130, `FindInDocFrame.pas` 90·221·395·651,
  `SourceFind.pas` 118·233)인데 MDStudio 「이 문서」는 그대로만이었다(정규식 단추가 꺼져 있었다). 와일드카드의 뜻은 공용 `TextEditor.Search.Wildcard`
  (`*` → `.*`, `?` → `.?`)를 그대로 따르고, 원본이 새게 둔 정규식 글자(`+ [ ] { }`·`#`)는 글자 그대로로 고쳤다(정규식 오류가 나지 않는다).
  하나 바꾸기가 없던 것도 더했다(모두 바꾸기는 미리 보기 → 적용 그대로).
- **BusyForm**(예전 「해당 없음 — 델파이 작업 표시 창」은 근거가 빈약했다): 원본은 문서 열기가 0.33초를 넘으면 「문서를 여는 중…」을 띄웠다.
  MDStudio 는 읽기를 배경 스레드로 옮기고 같은 문턱 뒤에만 탭 영역 위 띠를 띄운다(문턱 안이면 예전처럼 동기 — 부르는 쪽 코드 그대로).
- **PasswordForm**(예전 「kordoc 이 없어 받을 곳이 없음」은 10차에 PDF 를 구현하며 낡았고 `src/hwp_import.rs` 9~10줄 주석도 낡았다): 원본 kordoc 의 HWP 5·HWPX
  암호 알고리즘을 옮겨 PDF 와 같은 암호 묻기 흐름에 붙였다. kordoc CLI 로 대조(PasswordForm 줄). 남은 HWP 3.0 때문에 「부분」(Kordoc 줄도 같은 까닭으로 부분).
- **시험 없는 곳**: `mcp_tools_app.rs`(쓰기 확인 창·`app.quit` 막기), `tab_menu.rs`, `insert/table_html_ui.rs`, `preview_more.rs` — `ui_tests::k11`(6)·
  `insert::table_html_ui::tests`(2). **시험이 찾은 결함**: MCP 앱 도구 확인 창의 처음 초점 [거절]이 실제로는 걸리지 않았다 — `Button::track_focus` 를 단추가
  제 초점 핸들로 덮어 초점이 아무 데도 없었고, 그래서 Esc(= 거절)·F1 이 닿지 않았다(창이 그대로 남음 — 단추를 눌러야 했다). 같은 꼴 다섯 곳(`mcp_tools_app`·
  `mcp_ui`·`scripts_ui`·`ai_agent`·`ai_providers`)을 포크 `Button::with_focus_handle` 로 고쳤다. 시험은 대화상자 문맥에 `HelpMcp` 가 있는지·Esc 가 거절인지 본다.
- **2절 「19개」 → 18개**: `LumiMD.Shortcuts` 의 `mdcFormatBold`…`mdcFormatHorizontalRule` 은 18개다(굵게·기울임·취소선·문단·H1~H6·글머리·번호·할 일·링크·
  코드·코드 블록·인용·가로줄).

### data/Highlighters 대응

원본 `data/Highlighters`(배포본 `bin\data\Highlighters`)는 공용 `TextEditor` 컴포넌트의 JSON 강조 정의 **43개**다: Assembler x86·Bash·Batch·C·C#·C++·CMake·CSS·
Delphi Form Module·Diff·Dockerfile·EBNF·Fortran·Go·Haskell·HTML with Scripts·HTTP·INI·Java·JavaScript·JSON·JSON5·Kotlin·Lua·Makefile·**Markdown**(86KB)·Nginx·
Object Pascal·Objective-C·Perl·PHP·PowerShell·Python·R·Ruby·Rust·SQL - Standard·Swift·TOML·TypeScript·Visual Basic·XML·YAML. 원본은 이것으로
① 소스 편집기를 칠하고(`Markdown.json` 이 울타리 안을 해당 정의로 칠한다 — 「```이름」 열기 규칙 **94개**, 별칭 포함: asm·bash·bat·c·c++·cs·css·delphi·dfm·diff·
docker·ebnf·fortran·go·haskell·html·http·ini·java·js·json·json5·kotlin·lua·make·nginx·objc·pascal·perl·php·powershell·py·r·ruby·rust·sh·sql·svg·swift·toml·ts·vb·xml·yaml·
zsh 등) ② 울타리 이름 완성 목록을 그 규칙에서 읽었다(`CodeLang.pas` 138줄 `MdCodeFenceLanguages`). 미리보기 강조는 웹 번들의 highlight.js 였다.

MDStudio 는 이 JSON 을 읽지 않는다. 소스 편집기·미리보기 코드 블록 모두 포크 gpui-component 의 **tree-sitter** 강조(마크다운 문법 + 울타리 언어 주입
`languages/markdown/injections.scm`)를 쓰고, 이 빌드(`cargo tree -p md-studio -e features`)에 켜진 문법은 **16개**다: bash·c·css·go·html·java·javascript·json·
markdown(+inline)·python·rust·sql·toml·typescript·xml·yaml(별칭 sh·yml·jsonc·c++ 등은 포크 `Language::from_str`) — **13차에 diff·lua·zig 를 더해 19개**. 원본에만 있고 여기서 칠하지 않는 것:
Assembler·Batch·C#·C++·CMake·Delphi(Object Pascal·DFM)·Dockerfile·EBNF·Fortran·Haskell·HTTP·INI·JSON5·Kotlin·Makefile·Nginx·Objective-C·Perl·PHP·
PowerShell·R·Ruby·Swift·Visual Basic(포크에 문법이 있으나 꺼 둔 것: cpp·csharp·cmake·kotlin·make·php·ruby·swift — 크기는 13차 절).
울타리 이름 완성은 손 목록 26개이고, 칠하지 않는 6개는 목록에 「강조 없음(글만)」으로 알린다(CodeLang 줄). 강조 색은 원본 정의 색이 아니라 MDStudio 테마의 구문 색(`[source_colors]`, SourceConfig 줄)이다.

## 13차: HWP 3.0 들여오기·암호, 문법 없는 코드 블록 언어 (2026-11-04)

12차 감사가 남긴 「부분」 2줄(Kordoc·PasswordForm — 둘 다 HWP 3.0)을 완료로 고쳤다. 13차 뒤 1절: 완료 136 · 부분 0 · 미구현 0 · 해당 없음 11(표 147줄).

- **HWP 3.0 들여오기**(Kordoc 줄, 새 `modules/export/src/hwp3_import.rs`·`hwp3_johab.rs`): 명세는 원본이 쓰던 kordoc 4.21.31(MIT, 이 PC
  `E:\Works\TOOLS\node_conv\node_modules\kordoc`, 소스맵 `dist/chunk-ANMKPXSO.js.map` 의 `src/hwp3/{parser,records,reader,johab,table,drawing,crypto}.ts` — 그 출처 rhwp, MIT).
  `doc_import::sniff` 가 `HWP Document File V3.00` 을 `DocKind::Hwp3` 로 가리고, 앱(`src/hwp_import.rs`)은 같은 들여오기·암호 묻기 흐름을 탄다.
  - 조합형 글자: kordoc 은 rhwp 가 만든 기호·한자 5,893쌍 표(`johab-symbols.ts`, 약 90 KB)를 찾는다. 표를 들이지 않고 표준 조합형 → KS X 1001 좌표 식 +
    `encoding_rs` EUC-KR 로 같은 값을 낸다 — kordoc 표 5,893쌍을 모두 대조해 같음(식 5,825쌍 + 낱자모 68쌍, 0xA4 행은 채움 문자 0xA4D4 만).
  - 표 격자: kordoc `hwp3CellGrid`(왼쪽·위쪽 변만 경계, 셀 끝 = 이웃의 시작) 그대로. 어느 셀도 시작하지 않는 열·행과 오른쪽 끝 빈 열은 뺀다(kordoc 기본과 같음 — 실물 대조에서 찾음).
  - 그림: 추가 정보 블록 #1 의 이름으로 짝짓고, 본문이 부르지 않는 포함 그림은 끝에, 쓸 수 없는 형식(PCX·EPS·AI)은 `[이미지 이름]`(kordoc 과 같은 꼴 — 실물 대조에서 찾음).
    글 속 `<…>` 는 `\<` 로 거른다(kordoc `escapeLiteralTags` 뜻 — 실물 대조에서 찾음, 예전 꼴이면 HTML 태그로 사라진다).
- **실물 대조**(이 PC 에서 자동으로 돌린 것, 화면 확인 없음): `E:\Works\PROJECTS\BIBLE\data\library\attachments\edu-02{4,5}` 의 `.hwp` 283개 중 HWP 3.0 **271개**(OLE 2·그 밖 10,
  암호 문서 0)를 우리 것(`cargo test --release -p md-studio-export real_hwp3_corpus -- --ignored`, `LUMI_HWP3_LIST`·`LUMI_HWP3_OUT`·`LUMI_HWP3_ASSETS`)과 kordoc CLI
  (`node kordoc/dist/cli.js <파일> -d <폴더> --silent`)로 함께 돌렸다.
  - 오류·패닉 0, 271개 0.64초(릴리스, 그림 풀기 포함). kordoc 271개 82초(파일마다 Node 기동).
  - 글: 마크다운 표시·HTML 태그·공백·거르기 글자를 뺀 글자열이 **271개 모두 같다**(남는 차이 3개는 표 칸 안 그림 참조 표기 — kordoc `<img src=…>`, 우리 `![](…)`).
    글자 수 합 751,389 / 751,482(그 차이가 그림 참조 표기).
  - 그림: 37개 문서 378개, 문서마다 그림 바이트 묶음이 kordoc 과 **모두 같다**(SHA-1, kordoc `manifest.json` 제외).
  - 꼴만 다른 것: 병합 표 — kordoc HTML 표 / 우리 파이프 표(병합 칸 빈 칸, 이 크레이트 HWP 5 갈래와 같음), 수식 LaTeX — 우리 `hwpeqn_rev`(합성 고정물 `a over b`: kordoc `\frac{a} b`, 우리 `\frac{a}{b}`).
- **HWP 3.0 암호**(PasswordForm 줄): kordoc `crypto.ts` 대로(DES 키 유도·DES-ECB·256바이트 확인 블록·압축 무결성 = 인증). DES 는 `des` 0.9(잠금에 있던 판, 새 잠금 항목 0).
  합성 고정물(`write_kordoc_hwp3_fixtures`: 평문·압축·잠금)을 kordoc CLI 로 풀어 평문·압축은 우리와 같은 마크다운, 잠금은 암호 없이 `ENCRYPTED`·틀린 암호 「비밀번호가
  일치하지 않거나…」·맞는 암호(`--password 4321`)로 평문과 같은 마크다운. **확인 못 한 것**: 한글이 실제로 저장한 HWP 3.0 암호 문서(실물 271개 중 0개).
- **문법 없는 코드 블록 언어 9개**(CodeLang 줄): 포크 `gpui-component` 에 cpp·csharp·diff·kotlin·lua·php·ruby·zig 문법 기능이 있고 powershell 은 없다. 문법만 링크한
  시험 프로브 exe(릴리스, 기준 130,560 B)로 잰 증가분: diff +18,944 B · lua +49,152 B · zig +690,176 B · php +1,055,744 B · ruby +2,096,640 B · cpp +3,418,112 B ·
  csharp +5,318,656 B · kotlin +5,765,632 B [측정]. 작은 셋(diff·lua·zig, 합 +758,272 B ≈ 0.72 MiB)만 `apps/md-studio/Cargo.toml` 의 `gpui-kit` 기능으로 켰다(새 잠금 항목 3:
  tree-sitter-diff 0.1.0·tree-sitter-lua 0.4.1·tree-sitter-zig 1.1.2, 모두 MIT, 이 PC 크레이트 저장소에 있던 판). 나머지 6개는 완성 목록에 「강조 없음(글만)」. MDStudio 실행 파일 자체의
  전후 크기는 재지 않았다(릴리스 빌드 안 함 — 위 프로브 값이 근사).
- **집계 스크립트**(1절 표 상태 칸):

  ```python
  import re, collections
  sec = open("apps/md-studio/PORTING.md", encoding="utf-8").read().split("## 1. 유닛")[1].split("\n## ")[0]
  print(collections.Counter(m.group(2) for l in sec.splitlines()
        if (m := re.match(r"\| ([^|]+?) \| (완료|부분|미구현|해당 없음) \|", l))))
  ```

  13차 결과: 147줄 — 완료 136 · 해당 없음 11(부분·미구현 0).

## 14차: 원본에서 출발한 독립 감사 (2026-11-04)

이 표의 「완료」 판정을 쓰지 않고 원본(`LumiMD.Shortcuts.pas` 명령·단축키 표, `MainForm` 메뉴·팝업, `LumiMD.Settings.pas` 설정 키,
`.dfm`·코드로 짓는 폼, 명령줄 스위치)에서 목록을 다시 뽑아 레지스트리·설정 직렬화 결과와 견줬다. 명령 144개는 모두 대응이 있으나
아래가 원본과 달랐다 — 고친 것은 시험 `src/ui_tests/delphi_parity.rs`(원본 명령 표·기본 키 표를 그대로 담는다)가 지킨다.

- **기본 단축키 10개를 원본 키로**: 서식으로 새 문서 Ctrl+Shift+N(예전 Ctrl+Alt+N)·파일 이름 찾기 Ctrl+Shift+O(폴더 열기는 키 없음)·URL 에서 열기 Ctrl+Alt+U·
  모두 닫기 Ctrl+Shift+W·내보내기 Ctrl+E·AI 채팅 Ctrl+Alt+I·박스 표 맞추기 Ctrl+Shift+B·표 삽입 Ctrl+Alt+T·표 편집 Ctrl+Shift+T·
  다시 실행 Ctrl+Shift+Z(편집기 문맥, 포크는 Ctrl+Y 만). 남긴 것: 조각 끼우기 Ctrl+Shift+A·설정 Ctrl+, 는 셸 공용 키(명령 팔레트 별칭·Ctrl+Alt+S)와 겹쳐 그대로.
- **문맥 메뉴**(`src/editor_menu.rs`): 소스 편집기(원본 `BuildEditorPopup` 차례 — 삽입 ▸·북마크 ▸ 포함, 포크 기본 메뉴 대신), 미리보기(`BuildViewerPopup`),
  탭 메뉴 끝 문서 주소 복사·에이전트에 참조 보내기(`AddGroupTabMenu`). 접근 키 겹침 때문에 몇 명령의 접근 키를 바꿨다(UI 시험 menus).
- **창 메뉴 열린 문서 목록**(`window.doc_0..9`, 원본 `UpdateWindowMenu`): 탭 차례 처음 열 개, 지금 문서 체크, 고친 문서 `*`.
- **자동 완성 「코드 조각」 갈래**(원본 `completeSnippets`): Ctrl+Space 보통 자리 목록에 코드 조각(서식 `snippets`, 부를 이름 = 검색어 첫 영문 낱말).
  상용구(준말) 갈래는 상용구와 함께 제거(2026-11-06 사용자 결정). 설정 `[complete] snippets`(기본 켬).
- **파일마다 캐럿 자리 기억**(원본 `RememberCaret`·`TryCaretPlace`, `md.caretPlaces`): 저장할 때 줄·칸을 `[files] caret_places`(최대 200)에 적고 다시 열면 그 자리로
  (`md_studio_files::carets`).

못 고친 것(보고만): 툴바 밴드 12개 켜기/끄기(원본 보기 > 도구 모음 ▸ — 셸 도구 모음은 묶음 단위 토글이 없다), 설정 칸 `startInPreview`·`urlIncludeImages`(URL 창 그림 포함)·
`outlineTabHeading/Problem`·`updateNotesVersion`(업데이트 뒤 새 판 안내)·`rememberWindowPos`·`diagLog`(끄기)·`findCurrentColor`·`usePandoc`, 기본값 차이
`sourceWordWrap`(원본 끔 → 켬)·`completeAutoInvoke`(끔 → 켬)·`updateCheck`(켬 → 끔, 공용 결정)·`proxyBypass`(`<local>` → 빈 값).

## 15차: 14차 감사가 남긴 갭 처리 (2026-11-04)

14차 「못 고친 것」을 원본 사용처를 다시 읽고 처리했다. 시험은 `src/ui_tests/p15.rs`(22개)·`src/bands.rs`(1개)·셸 3개.

**설정 9개 — 모두 키·설정 칸·동작·시험**

| 원본 키(사용처) | 설정 키 | 칸 | 동작 |
|---|---|---|---|
| `startInPreview`(MainForm 9539) | `[view] start_in_preview`(끔) | 일반 › 시작 | 연 파일 탭을 미리보기만으로(`cmd_gaps::set_preview_only`) |
| `urlIncludeImages`(DocumentService 2037·2058) | `[files] url_include_images`(끔) | URL 에서 열기 창 | [열기] 때만 기억, 그림이 있으면 저장 → 웹 그림 받기(`export::web::save_then_download_images`) |
| `outlineTabHeading`·`outlineTabProblem`(MainForm 4097) | `[view] outline_heading_tab`·`outline_problem_tab`(켬) | 보기 › 목차 창 | 끈 쪽 탭을 뺀다(`outline::shown_pages`) |
| `updateNotesVersion`(MainForm 11442~11576) | `[update] notes_version` | (내부) | 적용 준비가 끝나면 판·내역 파일(`<설정>/update/release-notes-<판>.md`)을 남기고, 그 판 이상으로 뜨면 읽기 전용 탭으로 한 번 연다. 적용을 거두면 지운다. 원본은 다시 뜬 뒤 GitHub 에서 내역을 받았다 — 여기는 내려받을 때 받은 본문을 쓴다(네트워크 한 번 덜) |
| `rememberWindowPos`(MainForm 5382) | 셸 `[window] remember`(켬) | 일반 › 시작 | 끄면 저장 위치·최대화를 쓰지도 적지도 않음, 저장 값은 남김 |
| `diagLog`(dpr 408) | `[diag] log`(켬) | 파일·그림 › 진단 | 끄면 다음 시작부터 로그 수준 `off`(`media_prefs::diag_level`). 원본은 로그 폴더 자체를 세우지 않았다 — `lumi_diag` 는 폴더·패닉 보고를 함께 세우므로 줄만 끈다 |
| `findCurrentColor`(SourceFind 77) | `[editor] search_current_color` | 미리보기·완성 › 현재 일치 색 | 포크 `set_search_current_color`(`forks/CHANGES.md`) |
| `usePandoc`(Pandoc 303, DocumentService 2381) | `[tools] use_pandoc`(켬) | 설정 > 외부 도구 「Pandoc 사용」 | 끄면 `export::pandoc()` 가 `None` — 내보내기 갈래·HWP 들여오기·MCP 모두 |

**도구 모음 밴드 12개**(원본 `MD_BANDS`·명령 표 `Band:` 칸): `src/bands.rs`. 셸에 SQLStudio 동작을 바꾸지 않는 추가 API —
`ToolbarPrefs.groups`(`[toolbar.groups]`, 비면 안 씀)·`toolbar_custom::{set_group_defaults, group_shown, set_group_shown, toggle_group}`
(앱이 부르지 않으면 모든 묶음이 보인다)·`ActionRegistry::{set_toolbar, set_icon, set_keys}`, 주 도구 모음 그리기가 끈 묶음을 통째로 뺀다.
기존 `toolbar_custom`(단추 하나씩 숨기기·올리기)은 그대로 재사용하고 그 위에 묶음 단위 보임만 더했다. 보기 > 도구 모음(U) ▸ 12개 체크
(`view.band_<이름>`), 처음 보임은 원본대로 일곱(파일·편집·서식·제목·목록·삽입·보기). 밴드 안 명령 78개에 원본 차례로 자리를 주고
아이콘 없는 명령에 Lucide 아이콘을 붙였다(있던 아이콘은 그대로). 원본과 다른 점: 원본은 네 줄로 쌓았고 여기는 한 줄 + `»` 넘침 메뉴,
보기 밴드 맨 앞에 미리보기(F9) 단추를 둔다(이 앱 도구 모음에 늘 있던 단추). 「사용자 지정」 메뉴의 체크는 단추 하나 기준이라 끈 밴드의 단추도 체크로 보인다.

**원본 키 둘**: 조각 끼우기 Ctrl+Shift+A·설정 Ctrl+, — `bands::apply` 가 `set_keys` 로 MDStudio 기본만 바꾼다(명령 팔레트는 Ctrl+Shift+P 하나,
설정은 Ctrl+Alt+S 도 남김). `keymap.toml` 사용자 재정의는 그 위에 얹힌다. 셸·SQLStudio 키는 그대로(`cargo check -p sql-studio`, lumi-shell 시험).
`delphi_parity.rs` 의 `KEY_EXCEPTIONS` 가 비었고 실제 키 입력 시험에 둘을 더했다.

**시험 수(같은 스크립트로 다시 셈 — 14차 `cov.py`·`forms.py` 규칙 그대로, `scratchpad/p15/cov15.py`)**

| | 14차 | 15차 |
|---|---|---|
| 원본 명령 144개 중 실행 시험 | 85 | 121 |
| 언급만(ID 글자는 있으나 실행 호출 글자 아님) | 22 | 19 |
| 시험 없음 | 37 | 4 |
| 보정 셈(목록을 돌며 `run_command(cx, &h, id)` 로 실행하는 시험도 실행으로) | — | 138 실행 · 언급 2 · 없음 4 |
| 폼 29개 열림 시험 | 24 | 28(ImageForm·SnippetForm·QuickPick·UpdateDialog 더함; 남은 ExplorerFolderPopup 은 특례 '언급') |

남은 명령(실행 시험 없음·사유): `file.export_hwpx`(OS 저장 창 — 시험 플랫폼이 답하지 않음), `file.export_pandoc`(Pandoc 실행 파일 +
저장 창), `app.quit`(시험 프로세스를 끝냄 — MCP 쪽 막기 시험만 있음), `workspace.open_0`(저장한 작업 영역이 있어야 생기는 동적 칸),
`window.move_to_main_window`(편집기째 새 창이 떠 있어야 켜짐). `md-studio --bin MDStudio` 시험 186 통과(무시 6).

**의도적 차이(기본값 6개 — 사용자 결정, 바꾸지 않음)**

| 원본 키 | 원본 → 여기 | 근거 |
|---|---|---|
| `sourceWordWrap` | 끔 → 켬 | 마크다운은 긴 문단 줄이 기본이라 가로 스크롤보다 줄 바꿈이 맞고, lumiStudio 편집기 공통 기본(SQLStudio `[editor] soft_wrap` 켬)과 같게 |
| `completeAutoInvoke` | 끔 → 켬 | 자동 완성 갈래(코드 언어·이모지·링크 대상)를 찾기 쉽게 — SQLStudio 완성도 저절로 연다. 끄는 칸 `[complete] auto_popup` 그대로 |
| `printFontSize` | 9 → 11 | PDF 경로(`md_studio_export::pdf`) 본문 기본이 10.5pt 라 9 는 원본보다 작게 나온다(`media_prefs.rs` `PrintPrefs` 주석) — 지금 모양을 기본으로 |
| `printMarginMm` | 13 → 20 | 같은 까닭(같은 주석), 쪽 머리·번호 자리 |
| `updateCheck` | 켬 → 끔 | 공용 결정: 외부 요청은 사용자가 켠 뒤에만(docs/41, SQLStudio `[update] auto_check` 끔) |
| `proxyBypass` | `<local>` → 빈 값 | `lumi-rest` 는 루프백을 설정과 상관없이 늘 직접 보내고(`proxy.rs` `upstream_route`), 앱이 받는 주소는 NetGuard 가 사설 주소를 막는 공개 호스트라 점 없는 이름 우회가 기본으로 쓰일 곳이 없다. 칸 자리 표시가 `<local>;*.company.com;10.*` 를 보인다 |

더해 15차에서 새로 생긴 차이: `usePandoc` 원본 끔 → 켬 — 원본은 설정에서 Pandoc 을 받아 켜는 흐름이었고, 이 앱은 그동안 PATH·받아 둔 Pandoc 을 늘 써 왔다.
기본을 끔으로 바꾸면 쓰던 사람의 Pandoc 내보내기가 말없이 사라지므로 켬을 유지하고 끄는 칸만 더했다. 현재 일치 색 기본은 원본의 연두 대신 테마 선택색(예전 모양).

## 16차: 실행 시험이 없던 명령 6개 (2026-11-04)

15차가 남긴 「실행 시험 없음」 6개를 모두 실제로 실행한다. 시험은 `src/ui_tests/q16.rs`(6개). 바깥 창·바깥 프로그램·실제 종료는 앱 전역
주입으로 바꿔 끼우고(SQLStudio `FolderOpener`·`ToolLauncher` 방식 — 제품은 걸지 않으므로 동작 그대로), 저장 창은 GPUI 시험 플랫폼이
답한다(`simulate_new_path_selection` — 15차에 적은 「시험 플랫폼이 답하지 않음」은 틀렸다. 저장 창은 시험 플랫폼이 줄에 쌓아 두고 답할 수 있다).

| 명령 | 주입 지점 | 시험이 확인하는 것 |
|---|---|---|
| `file.export_hwpx` | 없음(저장 창 = 시험 플랫폼) | 기본 폴더 = 문서 폴더, 생긴 `.hwpx` 를 zip 으로 열어 첫 항목 `mimetype` 무압축·`application/hwp+zip`, `version.xml`·`Contents/{header,section0,content.hpf}`·`META-INF/container.xml`, 본문 글 4개, 다시 들여온 마크다운, 남은 임시 파일 없음 |
| `file.export_pandoc` | `export::PandocExe`(실행 파일 자리, `pandoc_in(cx)` — 메뉴 켜짐 조건과 내보내기가 같이 본다) | 이 PC 에 Pandoc 이 없어 가짜 실행 파일(Windows `.cmd`: 인수를 적고 입력을 `--output` 자리로 복사)로 실행. 인수 `--from gfm+tex_math_dollars --to docx --output <이름>.part --standalone --resource-path <문서 폴더>`, 결과 = 문서 원문, `.part` 바꿔 끼운 뒤 없음, 「Pandoc 사용」 끄면 명령 꺼짐 |
| `app.quit` | `area::QuitHook`(가드가 허락했을 때 셸 `quit_now` → `App::quit` 대신 부름) | 수정한 문서가 있으면 끝내지 않고 저장 확인(세션 안 씀), Enter = 저장 후 그 탭 닫힘(끝내기는 다시 — 원본과 같음), 다시 끝내기 = 바로 끝냄 + 세션 파일 남김 |
| `workspace.open_0`(2026-11-06 작업 영역 제거로 명령·시험 모두 뺌) | 시험 전용 `workspace_ui::write_for_test`(메뉴 [저장...] 과 같은 `write` — 캐시·메뉴 갱신) | 메뉴 칸 이름 = 작업 영역 이름, 전환 뒤 지금 탭 닫힘·작업 영역 탭(사라진 파일 건너뜀)·고른 탭·체크·`workspaces.json` `active` |
| `window.move_to_main_window` | 없음(편집기째 새 창 = 시험 창) | 새 창 없을 때 꺼짐 → 새 창 뒤 켜짐 → **새 창을 앞 창으로 두고** 실행 → 창 수 원래대로·`DocWindows` 비움·미러 풀림·다시 꺼짐 |

**찾은 결함(고침)**: `window.move_to_main_window` 를 편집기 창이 앞 창일 때 부르면(그 창의 메뉴·키) 아무 일도 없었다. 처리기가 지금
디스패치 중인 그 창을 바로 `update` 해서 이중 빌림으로 조용히 실패(`let _`) — `cx.defer` 로 미뤘다(`doc_window.rs`). 9차 G 시험은 창 머리
단추(`back_to_main` 직접)만 눌러 못 잡았다. 미루기 전에는 이 시험이 실패했다.

**한계**: 가짜 Pandoc 은 Windows `.cmd`(유닉스는 `sh` 대본, 이 PC 에서 못 돌림)라 진짜 Pandoc 의 출력 모양은 보지 않는다(`md_studio_export::pandoc`
인수 규칙과 바꿔 끼우기만). `.cmd` 의 `echo` 는 OEM 코드 페이지로 적어 시험 출력 이름은 영문으로 둔다. 인쇄는 실제 OS 뷰어·프린터를 띄우지
않는다. 실제 프로세스 종료(`App::quit`)는 시험 플랫폼에서 원래 아무 일도 하지 않아 주입으로만 확인한다. 주 창 닫기 단추 경로(`on_window_should_close`)는
같은 가드를 쓰지만 따로 시험하지 않았다.

**수**: 15차 보정 셈 「실행 138 · 언급 2 · 없음 4」의 남은 6개가 모두 실행 시험을 얻어 원본 명령 144개 모두 실행 시험이 있다(144 · 0 · 0 — 같은 셈 스크립트를 다시 돌리지는 않았고 6개 ID 로 셈).
`md-studio --bin MDStudio` 시험 192 통과(무시 6, 새 6). `cargo check -p sql-studio` 통과(이 작업 시점).

## 17차: kordoc 업스트림 반영 4.21.31 → 4.24.52 (2026-11-07)

사용자 지시 「업스트림 반영해」. 이식 기준 판을 원본이 쓰던 kordoc 4.21.31(이 PC `E:\Works\TOOLS\node_conv`)에서 upstream 최신 **4.24.52**
(GitHub `chrisryugj/kordoc` 태그 `v4.24.52`, npm 같은 판, MIT)로 올렸다. kordoc 을 설치·호출하지 않는 결정(내장 유지)은 그대로 — 소스를 명세로 다시 썼다(코드 복사 아님).

**조사**: 저장소 밖 임시 폴더에 전체 clone(`--filter=blob:none`) — `v4.21.31..v4.24.52` 745커밋, `src` 195파일 +21,387/−2,674줄,
`CHANGELOG.md` 77판·글머리 485개. 키워드 근사 분류: OCR 144 · 조판/미리보기 렌더 127 · 생성·편집·린트·HWP→HWPX 94 · PDF 56 · CLI/MCP/SDK/보안 24 ·
그림(형식·QR·빈 그림) 4 · HWP/HWPX/DOCX/XLSX 들여오기 16 · 기타 20. **`src/hwp3`·HWP 5 암호·`pw-crypto` 는 바뀌지 않았다**(HWPX `crypto.ts` 는 배포용 안내
문구를 함수로 옮긴 것뿐 — 우리는 이미 배포용 HWPX 를 따로 거절한다).

**오라클 대조**(임시 폴더에 `npm install kordoc@4.24.52 --ignore-scripts`, 4.21.31 은 기존 설치; 둘 다 라이브러리 `parse(…, {images:false, ocr:false})`):
| 묶음 | 문서 | kordoc 4.21.31 ↔ 4.24.52 출력이 다른 문서 | 그 까닭 |
|---|---|---|---|
| HWP 3.0(13차 말뭉치 `edu-024/025` 의 HWP 3.0 머리 281개 중 kordoc·우리가 읽은 271) | 271 | 25 | 모두 `_` 막기(4.22.7)·소프트 하이픈(4.24.13) — 둘을 맞추면 25개 모두 같다 |
| HWP 5(이 PC `.hwp` OLE 62) | 62 | 34 | 33개는 표지·공백만(4.24.28 HWP 5 인라인 강조 `**`·`<u>`, 공백 보존), 1개는 `<u>` 가 `<…>` 글 안에 들어간 것 |
| DOCX(80, 무작위·폴더당 8) | 80 | 1 | `_` 막기 |
| PDF(150, 무작위·폴더당 8) | 150 | 38 | 18개는 표기·공백만(대부분 `_` 막기), 20개 글 차이(쪽 단·표·첨자 판정 — 대부분 우리가 옮기지 않은 pdf.js 경로 모듈) |
| HWPX(이 PC 8 — 시험 고정물뿐)·XLSX(4) | 12 | 0 | — |

**반영한 것**(파일: `modules/export/src/{doc_import,hwpx_import,hwp3_import,pdf_import,pdf_columns,pdf_cluster}.rs`):
| kordoc 판 | 규칙 | 우리 쪽 | 분류 |
|---|---|---|---|
| 4.22.7 | `escapeGfm` 밑줄: 낱말 안(`snake_case`)·양옆이 빈칸인 빈칸 선(`성명: ____`)은 그대로, 낱말 끝 강조 꼴·밑줄뿐인 줄은 막음 | `doc_import::escape_underscores` — HWP 3.0·HWP 5·DOCX·HWPX·PDF 공통. 조각(DOCX run·HWPX `hp:t` 조각)은 이웃을 몰라 끝에 닿은 밑줄을 막는다(`escape_fragment`) | ② |
| 4.24.13 | 소프트 하이픈 U+00AD → `-`(글자 사이만 남김) | `doc_import::soft_hyphens`(공통 거르기·PDF) | ① |
| 4.24.26 | 목록 항목 글 머리의 `1. `·`- `·`>` 막기(중첩 목록 방지) | `escape_item_head` — DOCX·HWPX 목록 항목 | ① |
| 4.22.6 | 한컴 번호 글리프(U+F0288~F029B·F02B0~F02CC, 십·일의 자리 조각 짝 → 원 숫자)·글자 겹치기 글(둘러싼 한두 자리 숫자 → 원 숫자) | `map_pua_numbers`·`compose_text`; HWPX `hp:compose`, HWP 5 조종 23 + `tcps` 조종 머리(예전엔 통째로 빠짐) | ① |
| (4.21.31 부터) | HWPX `hp:nbSpace`·`fwSpace`·`hwSpace` = 빈칸(예전엔 빠져 「추진배경」) — kordoc `section-walker` 와 같게 | `hwpx_import::text_of` | ① |
| 4.24.5 | 표 캡션: 위 캡션은 표 앞, 아래(`side="BOTTOM"`·HWP 5 캡션 속성 3)는 표 뒤 | HWPX: 캡션 글 자체가 빠지던 것을 함께 고침. HWP 5: 표 레코드 앞 문단 리스트 머리를 캡션으로(예전엔 칸 주소로 읽었다) | ①② |
| 4.24.43 | 오른쪽 끝 빈 열이라도 중첩 표를 품은 칸의 열은 남김(`holdsTable`) | `hwp3_import` 표 짓기 | ① |
| 4.24.34 | 줄 머리 조사·어미 더함(`까지와·까지의·에서와·으로의·로의`, `졌다·졌으며·졌고·졌던·는데`) | `pdf_import` `PARTICLE`·`ENDING` | ② |
| 4.24.35·36 | 수 가운데 꺾임 붙이기: 천 단위 `1,2⏎96억`, 괄호 안 소수·날짜 `(23.⏎7개월)`·`(4.1⏎6.~5.16.)`(이때 `6.` 은 새 항목 아님), 연도 `20⏎25년` | `split_number_joins`·`starts_new_item` | ① |
| 4.24.15 | 견줄 쌍이 없는 두 줄 묶음은 쪽 흐름의 본문 줄 간격(넓은 줄 표본 4개+ 중앙값)으로 꺾임 판정 | `WrapLexicon::add_pitch/body_pitch` | ① |
| 4.24.31 | 문장이 끝난 줄 뒤 `7.3.4 명명법` 꼴 다단계 번호 줄은 새 조항 | `body_line_joins` | ① |
| 4.24.10 | 한자·라틴 자동 간격 문턱 0.3 → 0.35em, 한글이 든 줄은 자동 간격으로 보지 않음(`中 H형강`) | `merge_line` | ① |
| 4.24.35 | 첨자 조각 줄 = 글자 10자 이하·**덩어리**(0.3em 안 무리) 8개 이하(예전 아이템 8개) | `merge_superscript_lines` | ① |
| 4.24.32 | 두 단 판정: 같은 줄 격자 두 단(시험지·속기록 — 양 단 들여쓰기 자리가 맞고 폭이 같음)은 좌우 동시 줄이 많아도 단 / 되풀이 골 두 띠가 10pt 넘게 떨어져도 사이를 지나는 글이 없으면 같은 골 | `pdf_columns::same_indent_columns`·`persistent_column_gutter` | ① |
| 4.22.8 | 거터를 가로지르는 전폭 글줄이 적은 쪽 단 줄 수만큼이면 한 단 | `detect_column_gutter` | ① |
| 4.24.31 | 괘선 없는 표 머리 행: 맞는 행 중 열 틈(1.5em) 있는 줄이 하나는 있어야 함 | `pdf_cluster::detect_header` | ① |
| 4.24.5 | 낱말마다 찍힌 고정폭 글줄(틈 넷 이상이 모두 같은 빈칸 폭)은 표 행이 아님 | `pdf_cluster::is_word_line` | ① |

시험(새 12): `doc_import` `upstream_4_24_escape_rules`·`upstream_4_22_compose_and_number_glyphs`·`hwp5_compose_control_text`·`hwp5_table_caption_side`,
`hwpx_import` `upstream_4_24_spaces_compose_and_escapes`·`table_captions_keep_their_side`, `hwp3_import` `trailing_column_with_nested_table_is_kept`,
`pdf_import` `upstream_4_24_wrap_rules`·`upstream_4_24_body_pitch_and_clause_numbers`·`upstream_4_24_cjk_autospace`, `pdf_columns`
`upstream_same_indent_columns_and_wide_cross_rows`, `pdf_cluster` `upstream_word_lines_are_not_table_rows` — 각 규칙의 옛 판정이 다르게 나오는 입력을
함께 단정한다. 말뭉치 대조 도구: `doc_probe` 가 `LUMI_DOC_LIST=<목록 파일>`(한 줄에 하나)도 받는다.

**반영 전후 오라클 대조**(우리 릴리스 빌드 = 반영 전 HEAD / 반영 후; 「같음」= 마크다운 표시·HTML 태그·그림 참조·공백·`\`·`-`·`_` 를 뺀 글자열이 같음,
「유사도」= 그 글자열의 3-gram F1, 글자 수 가중):
| 묶음 | 문서 | 4.24.52 와 같음 전 → 후 | 4.24.52 유사도 전 → 후 | 우리 출력이 바뀐 문서 |
|---|---|---|---|---|
| HWP 3.0 | 271 | 257 → 257 | 0.99963 → 0.99963 | 32 |
| HWP 5 | 60 | 6 → 6 | 0.96534 → 0.96534 | 1 |
| HWPX | 8 | 2 → 2 | 0.86145 → 0.86145 | 0 |
| DOCX | 80 | 74 → 74 | 0.99995 → 0.99995 | 1 |
| XLSX | 4 | 4 → 4 | 1.00000 → 1.00000 | 0 |
| PDF | 85 | 22 → 22 | 0.90728 → 0.90742 | 26(올라감 13·내려감 1(−0.0002)·글 같음 12) |

이 정규화는 바꾼 규칙(밑줄·하이픈)을 일부러 지우므로 「같음」 수는 그대로다. 규칙 자체가 맞는지는 표기 수로 본다(HWP 3.0 271개 합):
| | `\_` | 막지 않은 `_` | 소프트 하이픈 |
|---|---|---|---|
| kordoc 4.21.31 | 9,356 | 1,131 | 154 |
| kordoc 4.24.52 | 4,667 | 5,820 | 40 |
| 우리 반영 전 | 10,109 | 0 | 154 |
| 우리 반영 후 | 4,882 | 5,227 | 40 |

HWP 3.0 의 257/271 은 13차 「271 모두 같음」과 정규화가 달라서다(이번 대조는 그림을 풀지 않아 kordoc 의 `[이미지 이름]`·`<…>` 글 처리 차가 남는다 —
반영 전후 같은 14개). HWP 5·HWPX 의 낮은 일치는 이 크레이트 HWP 5·HWPX 갈래가 kordoc 이식이 아니라서다(HWP 5 는 6차 B 자체 구현, HWPX 는 SC
`SCHwp.Hwpx` 명세 — 각주·머리말·문단 번호·쪽 나눔 표현이 다르다). 이 말뭉치에는 글자 겹치기·묶음 빈칸·표 캡션이 든 문서가 없어 그 셋은 합성 시험으로만 확인했다.
PDF 는 내려간 1개(0.9753 → 0.9751)가 밑줄 표기 차이고, 올라간 것은 첨자 조각 줄·낱말 줄(가짜 표 하나가 문단으로 돌아옴) 몫이다.

**안 옮긴 것과 근거**:
| 묶음 | 근거 |
|---|---|
| HWP 5 인라인 강조(4.24.28 `**`·`*`·`~~`·`<u>`, 4.24.29 첨자 경계, 4.24.30 필드 문단) — kordoc 쪽 HWP 5 출력 차이의 대부분 | 우리 HWP 5 갈래는 kordoc 이식이 아니고 강조를 내지 않는 설계(글·제목·표·그림·수식). 들이려면 DocInfo `CHAR_SHAPE`·`PARA_CHAR_SHAPE` 위치 대응과 kordoc 의 문단 가드(개체·줄바꿈·필드·글상자·칸 전체 강조) 여섯 가지를 함께 옮겨야 해 반나절~하루 [추정] — **남은 일 1순위** |
| HWP 5 각주·미주 번호(4.24.51)·번호 모양 코드표(4.24.51) | 우리 HWP 5 는 각주·문단 자동 번호를 내지 않는다(해당 없음) |
| HWPX 들여 쓴 XML 의 run 사이 공백(4.24.6) | 우리 HWPX 는 `hp:t` 안 글만 읽는다(해당 없음) |
| HWPML(4.24.7) | 그 형식을 읽지 않는다 |
| DOCX 쪽 번호(4.24.47)·XLSX 원본 주소(4.24.46)·각주 표·메모(#149·#180) | 블록 메타데이터·IR 필드 — 마크다운 글이 같다 |
| 한컴 사설 영역 기호 표 전체(`SUPPLEMENTARY_MAP`·`BMP_SYMBOL_MAP`, 예: U+F00DA → `[예]`) | 4.21.31 에도 있던 것으로 이번 차이가 아니다. 우리 HWP 5·HWPX 는 원래 이 표가 없고(번호 글리프만 이번에 넣음) HWP 3.0 은 조합형 표에서 사설 영역을 거의 내지 않는다 — 남은 일 2순위 |
| PDF 나머지(약 50개 Fixed: 클립 칸·그림 클립(4.24.52)·쪽 넘김 표 잇기·셀 이어짐·중첩/열린 표·머리 띠 걷기·2-up·세로 글·책등·분수 막대·`sortLineByX` 덧찍기·자간 공백(`trackedSpaces`·`exactGap`)·숫자 덧찍기 원좌표·날짜 공백·특허 문단 번호 등) | 대부분 kordoc 의 pdf.js 아이템(`fx`·`fw`·`seq`·연산자 목록·클립 경로) 모델에 기댄 모듈이고 우리 `pdf-extract` 경로에는 그 모듈 자체가 없거나(옮긴 적 없음) 입력 모양이 다르다. 대조 PDF 의 kordoc 차이 20개도 이 경로 몫. 옮기려면 모듈별로 입력 모델을 맞춰야 해 이번에는 줄·단·괘선 없는 표처럼 글만 보는 규칙으로 한정 — 남은 일 3순위(쪽 머리 상자 걷기 `headBox`, 두 단 `orderByGutter` 세로 가운데 밴드(4.24.50)·짧은 단(4.24.51), 세로 색인 탭 넉 자(4.24.6)부터) |
| OCR·수식 OCR·QR·그림 형식/빈 그림/그림 자리·HWP→HWPX·견본 생성·린트·패치·렌더·조판·MCP·CLI·SDK | 범위 밖(원본이 kordoc 을 `--ocr` 없이 들여오기에만 썼다 — Kordoc 줄) |

**한계**: 대조 말뭉치는 이 PC 에서 찾은 파일(HWPX 는 시험 고정물 8개뿐)이라 HWPX·HWP 5 새 규칙(겹치기·빈칸·캡션)은 실물 확인이 없다. 이번 PDF 말뭉치
150개 중 우리 갈래가 못 읽은 11개(4개 `invalid file trailer`, 7개 `NoText` — kordoc 은 글을 읽음)는 이번 차이와 무관한 기존 한계로 남긴다.
kordoc 4.24.52 오라클은 선택 의존을 빼고 설치하고 `@napi-rs/canvas` 0.1.100 만 4.21.31 설치본과 같게 더했다(그림 디코딩 경로 차이를 없애려고).

시험: `cargo test -p md-studio-export` 130 통과(무시 9, 새 12), `cargo test -p md-studio --bin MDStudio` 345 통과(무시 26),
`cargo check -p sql-studio -p egov-studio` 통과. 새 외부 크레이트 0.

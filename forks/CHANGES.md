# forks 변경 기록

| 날짜 | 대상 | 내용 |
|---|---|---|
| 2026-10-14 | 전체 | 최초 가져오기. gpui-pre 0.3.9 (24 크레이트), gpui-component rev `595266c` |
| 2026-10-14 | `gpui/*/Cargo.toml` | `gpui-pre-*` 상호 의존을 crates.io에서 `path = "../<크레이트>"`로 변경 (`tools/fork/repath_gpui.py`) |
| 2026-10-14 | `gpui-component/Cargo.toml` | 멤버에서 story-web, webview, base/examples/wasm, examples/* 제거. `gpui`, `gpui_platform`, `gpui_web`, `gpui_macros`, `reqwest_client`, `sum-tree`, `reqwest`를 `../gpui/` 경로로 변경. `gpui-webview` 항목 삭제 |
| 2026-10-14 | `gpui-component/` | `crates/story-web`, `crates/webview`, `crates/base/examples/wasm` 삭제. examples, website, docs, script, skills는 가져오지 않음 |
| 2026-10-14 | 정책 | 업스트림 반영 경로 추가: `UPSTREAM.toml`(원본 기준), `tools/fork/import-upstream.sh`, `tools/fork/sync_upstream.py`. 원본 재현 시험: forks/와 차이는 우리 Cargo.toml 수정 15건뿐 |
| 2026-10-14 | `gpui-component/crates/story/js/*/gpui-kit.d.ts` | 빌드 산출물이 섞여 들어온 것을 삭제, `.gitignore`에 추가 |
| 2026-10-14 | 정책 | 포크는 업스트림 바이트를 그대로 보존한다: `.gitattributes`의 `forks/** -text`, 원본 clone은 `core.autocrlf=false`, 스크립트는 원본 줄 끝(LF/CRLF)을 유지 |
| 2026-10-14 | `gpui-component/crates/component/locales/ko.yml` | **새 파일**: 한국어(ko) 번역 116개 키(ui.yml과 키 1:1). rust-i18n이 파일을 병합하므로 원본 `ui.yml`은 고치지 않음. 언어 전환은 `gpui_component::set_locale("ko")` (docs/16 1절, `crates/core/i18n/README.md`) |
| 2026-10-15 | `gpui-component/crates/base/src/input/base/{state,element}.rs` | 줄 번호 간격 표시: `set_line_number_interval(Some(5))`면 1, 5, 10 …과 현재 줄만 숫자, 나머지는 `·`. 현재 줄 번호 색 `set_active_line_number_color`. 필드 2개·메서드 2개 추가, 줄 번호 만드는 곳 몇 줄 수정 (SQLStudio M2) |
| 2026-10-15 | `gpui/gpui-pre/src/style.rs` | `combine_highlights`: 겹친 스타일을 `HashSet` 순서(정해지지 않음)가 아니라 넣은 순서(`BTreeSet`)로 합친다. 앱 글자 꾸밈(`TextDecoration`)이 구문 색에 지는 줄이 생기던 결함(SQLStudio 프리티 주석에서 발견) |
| 2026-10-15 | `gpui/gpui-pre-windows/src/window.rs` | `start_window_resize` 구현(원본은 Windows에서 빈 기본 구현): `ReleaseCapture` + `WM_NCLBUTTONDOWN(HT*)`로 OS 크기 조절을 시작한다. 셸의 오른쪽 아래 크기 조절 그립이 쓴다 |
| 2026-10-15 | `gpui-component/crates/component/src/menu/{lumi_menu.rs(새 파일), mod.rs, popup_menu.rs, app_menu_bar.rs}` | 메뉴 모양: 접근 키(`&File`, `종료(&X)` → 밑줄, 열린 메뉴에서 글자로 실행, 메뉴 막대는 Alt를 누르거나 열렸을 때만 밑줄), 단축키를 키마다 둥근 상자(키캡)로, 아이콘 열 늘 두기, 행 높이 26 → 28px, 앱이 거는 액션 → 아이콘 공급자(`MenuIconProvider`), 흐린 항목의 키캡도 흐리게. `AppMenuBar::open_menu`·`menu_index_for_mnemonic` 추가(Alt+글자) |
| 2026-10-15 | `gpui/gpui-pre-windows/src/events.rs` | `WM_NCLBUTTONDOWN`의 테두리 히트(HTLEFT..HTBOTTOMRIGHT)는 앱에 보내지 않고 OS 기본 처리(크기 조절)로 넘긴다(`start_window_resize`가 보낸 메시지가 앱의 마우스 처리에 먹히던 문제) |
| 2026-10-15 | `gpui-component/crates/base/src/input/editor/lsp/overlay.rs` | `insert_completion`: 완성 항목이 스니펫(`InsertTextFormat::SNIPPET`)이면 `$0`을 지우고 그 자리에 캐럿을 둔다(다른 자리표시·이스케이프는 없음). SQLStudio M4 함수 완성 `count(‸)` |
| 2026-10-15 | `gpui-component/crates/base/src/input/{editor/display_map/region.rs(새 파일), editor/display_map/{mod,fold_map,display_map}.rs, base/state.rs, mod.rs}` | 영역 지시어 접기(Delphi `{$REGION 이름}` … `{$ENDREGION}`): 언어 무관 줄 스캔(`scan_regions`, `parse_region_directive`), 편집기 옵션 `EditorState::region_folding(bool)`(기본 꺼짐)·`set_region_folding`, `fold_all_regions`/`unfold_all_regions`. `FoldMap`은 영역 후보를 구문 후보와 **따로** 둔다(배경 파싱이 구문 후보를 통째로 바꿔도 접힌 영역이 남음, 같은 시작 줄이면 영역이 이김). `DisplayMap::adjust_folds_for_edit`/`on_text_changed`에서 지시어 줄(`{$`)을 건드린 편집만 다시 스캔하고 나머지는 줄 수만큼 민다. 시험 4개(SQLStudio 영역 접기) |
| 2026-10-15 | `gpui-component/crates/base/src/input/{editor/bookmarks.rs(새 파일), mod.rs, editor/display_map/display_map.rs, base/element.rs, base/state.rs(시험만)}` | 줄 북마크: `LineBookmark`(줄 + 번호 0~9), `DisplayMap`이 갖고 `adjust_folds_for_edit`에서 같은 편집 정보로 따라간다(`adjust_bookmarks_for_edit`: 아래 줄 밀기, 통째로 지운 줄 삭제, 줄 합침, 바꾼 글 안 같은 내용 줄로 옮기기). 옵션 `EditorState::bookmark_gutter(bool)`(기본 꺼짐): 가장 왼쪽(줄 번호 앞) 18px 칸에 표식, 줄 번호는 그만큼 오른쪽으로 밀어 그림(번호 상자/리본), 스크롤바 오른쪽 끝 눈금. API `set_bookmarks`·`toggle_bookmark`·`set_bookmark_number`·`remove_bookmark`·`clear_bookmarks`·`bookmarks_revision`·`set_bookmark_style`·`go_to_line`(`unfold_at` + 캐럿), `next_bookmark_line`. 시험 9개(SQLStudio 북마크) |
| 2026-10-21 | `gpui-component/crates/component/src/{lumi_text.rs(새 파일), lib.rs, root.rs, tooltip.rs, kbd.rs, menu/{lumi_menu,menu_item}.rs, list/list_item.rs, dialog/title.rs, sizing.rs, tab/tab.rs, status_bar.rs, form/field.rs, input/popovers/{completion_menu,code_action_menu,hover_popover,mod}.rs}` | 글꼴 정책(UI 13 / 작은 글씨 12, docs/24 '글꼴 정책'): 역할 메서드 `TextRoleExt::text_ui()`(= 0.875 rem)·`text_small()`(= UI × 12/13 rem)과 상수 `UI_TEXT_REMS`·`SMALL_TEXT_REMS`. **Root 스타일에 `.text_ui()`**(대화상자·알림·툴팁 층의 크기 없는 글자가 1 rem 14.9px로 커지던 근본 원인). `text_xs`(11.1px) → `text_small()`: 툴팁 단축키, `Kbd`, 메뉴 키캡, `Size::XSmall`(입력·목록·버튼·탭), 상태 표시줄, 폼 설명. `text_base`(14.9px) → `text_ui()`: 대화상자 제목, `ListItem`, `MenuItem`, `Size::Large`. 편집기 완성 목록 = 테마 고정폭 글꼴·`mono_font_size`, 코드 동작·마우스 설명·편집기 팝오버 = UI 글꼴 + `text_small()`(코드 블록 `px(11.)` 포함). 재발 방지 시험 `crates/ui/theme/tests/font_policy.rs` |

## 2026-10-22: 대화상자 왼쪽 위치·메뉴 막대 글자
- `component/src/dialog/dialog.rs`: `Dialog::left(px)` 추가(기본은 가운데, 창 안으로 제한). 명령 팔레트를 캡션바 검색 입력란 아래에 맞추는 데 쓴다.
- `component/src/menu/app_menu_bar.rs`: 메뉴 막대 단추 글자를 `text_ui()`·보통 굵기로 고정.

## 2026-10-22: 완성 항목 명령(SQLStudio SELECT 도우미)
- `gpui-component/crates/base/src/input/editor/lsp/completions.rs`: `CompletionProvider::execute_command(&lsp_types::Command, window, cx)` 추가(기본은 아무것도 안 함). 명령이 있는 완성 항목을 고르면 글을 넣은 뒤 부른다. 편집기를 갱신하는 중이라 공급자는 미뤄서 처리해야 한다.
- `gpui-component/crates/base/src/input/editor/lsp/overlay.rs`: `insert_completion`이 항목의 `command`를 공급자에게 넘긴다. 명령 항목이 빈 범위를 빈 글로 바꾸면 글을 건드리지 않는다(실행 취소 기록 없음).

## 2026-10-22: 메뉴 단축키 키캡 축소
- `component/src/lumi_text.rs`: `text_tiny()`(UI×10/13 → 10px) 추가. `menu/lumi_menu.rs`: 키캡을 10px·좁은 여백(최소 너비 14, 좌우 3, 위아래 0, 모서리 3, 간격 2)으로.

## 2026-10-22: 대화상자 키 문맥(SQLStudio 대화상자 F1)
- `component/src/dialog/dialog.rs`: `Dialog::key_context(name)` 추가(`DialogProps::key_context`). 대화상자 판(`dialog-N` v_flex)에 그 키 문맥을 단다. 키를 묶지 않고, 앱이 `Window::context_stack`에서 어느 대화상자에 초점이 있는지 읽는 데 쓴다. 파일 머리에 수정 표시(앞서 `Dialog::left`도 이 파일).

## 2026-10-22: 진단을 VS Code 처럼(SQLStudio 문제 보기, docs/24 '문제 보기')
- **진단이 편집을 따라간다**: `base/src/input/editor/diagnostic_marks.rs`(새 파일) `adjust_diagnostics_for_edit` — 편집 앞 진단은 그대로, 뒤는 밀고, 안에 넣으면 늘리고, 범위를 통째로 지우거나 바꾸면 버린다. `base/src/input/base/state.rs`: 원본은 글이 바뀔 때마다 `diagnostics.reset`으로 **모두 지웠다**(일괄 편집·한 편집·IME 조합 세 곳) → 편집마다 위 함수를 부르도록 바꾸고(마스크가 글을 통째로 바꾼 경우만 지움), 글이 바뀌면 진단 카드를 닫는다. Esc 는 진단 카드가 떠 있으면 그것만 닫는다.
- **거터·스크롤바 표식**: `editor/diagnostics.rs`에 필드 `marks`(기본 꺼짐), `EditorState::diagnostic_marks(bool)`/`set_diagnostic_marks`. `base/src/input/base/element.rs`: 켜져 있으면 북마크 칸(줄 번호 앞)에 줄마다 가장 심한 진단 모양(오류 원 ×, 경고 삼각형 !, 정보 원 i, 북마크가 있는 줄은 북마크가 이김), 스크롤바에 심각도 색 눈금(북마크 눈금 왼쪽). `EditorState::reveal_diagnostic(offset)`(접힌 곳 펴기 + 캐럿 + 카드, F8 용). 공개: `adjust_diagnostics_for_edit`, `severity_rank`(`input/mod.rs`).
- **진단 카드(VS Code 호버 카드)**: `base/src/input/editor/lsp/diagnostic_card.rs`(새 파일) `DiagnosticCardOptions`(출처·규칙 줄 `describe`, "문제 보기" 링크 `view_problem`, `quick_fix_label`, `merge_hover`) + `Lsp::diagnostic_card` 필드(`lsp/mod.rs`). `component/src/input/popovers/diagnostic_card.rs`(새 파일)가 카드를 그리고, `diagnostic_popover.rs`는 메시지만 든 색 상자 대신 이것을 쓴다: 만들 때 코드 동작 공급자들에게 진단 범위를 물어 빠른 수정 링크로 보인다(누르면 `perform_code_action`). `overlay.rs`: `DiagnosticPopover::new`에 `window`, `merge_hover`면 같은 때 마우스 설명 팝오버를 따로 띄우지 않고 카드 아래에 붙인다. `highlighter/diagnostic_styles.rs`: 카드가 바탕·테두리 색을 안 써서 `dead_code` 허용. 공개 `DiagnosticCardOptions`·`DiagnosticCardHandler`·`DiagnosticDescribe`(`component/src/input/mod.rs`).
- 주의(공급자 작성자): 포크 `perform_code_action`은 편집기 갱신 안에서 공급자를 부른다. 공급자가 같은 편집기를 바로 `update`하면 이중 빌림으로 죽는다 → `window.defer`로 미룬다.
- 시험: `diagnostic_marks.rs` 2개(편집 따라가기 여러 경우·한글, 줄마다 가장 심한 것). gpui-base 전체 1,352개 통과.

## 2026-10-22: 문제 보기 2차(SQLStudio, docs/24 '문제 보기' 2차)
- **진단 칸을 북마크 칸과 따로**: `editor/diagnostic_marks.rs` `DIAGNOSTIC_GUTTER_WIDTH`(14px)·`diagnostic_gutter_width`. `base/element.rs`: 표식을 켠 편집기는 거터에 진단 칸(북마크 칸 오른쪽, 줄 번호 앞)을 더하고 줄 번호를 그만큼 민다. 표식은 그 칸에 그려 북마크가 있는 줄에도 보인다(전에는 북마크 칸을 같이 써서 북마크가 이겼다). 북마크 칸이 꺼져 있어도 줄 번호가 있으면 그린다.
- **스크롤바 눈금을 화면 줄 위치로, 누르면 그 문제로**: `diagnostic_marks.rs` `TickGeometry`(화면 줄 = 접기·줄 바꿈 뒤 줄, 스크롤바 막대와 같은 비례: 글이 보이는 높이보다 짧으면 줄이 실제 그려진 자리), `tick_hit`·`worst_offset_on_line`. `base/element.rs` `EditorScrollbar::paint`: 진단·북마크 눈금 모두 이 자리로(전에는 `화면 줄 / 전체 줄` 비율이라 짧은 문서에서 줄과 어긋났다). 진단 눈금 누르기(스크롤바보다 나중에 걸어 먼저 받음, 막대 위는 끌기로 둠) = 그 줄의 가장 심한 진단으로 `reveal_diagnostic` + 초점(에디터 모드만, `into_any().downcast`).
- **F8 진단 카드 고정**: `base/state.rs` 필드 `diagnostic_card_pinned`(그리고 `diagnostic_popover`를 `pub(crate)`로), 마우스 이동(같은 자리 진단 바꾸기·닫기)과 굴리기(닫기)는 고정 카드가 떠 있으면 건너뛰고, 편집기 누르기는 고정 카드를 닫는다. 마우스로 띄운 카드는 고정이 풀린다. `diagnostic_marks.rs`: `reveal_diagnostic`이 카드를 고정, `is_diagnostic_card_pinned`·`diagnostic_card_pinned_open`·`unpin_diagnostic_card`. Esc·편집·초점 잃기는 원래대로 닫는다.

## 2026-10-22: 문제 보기 3차 — 눈금 마우스 모양·눌러 간 문제 알리기(SQLStudio, docs/24 '문제 보기 3차')
- `base/src/input/editor/diagnostic_marks.rs`: 눈금 자리 계산과 그리기를 나눔(`ScrollbarTick`·`scrollbar_ticks`·`paint_scrollbar_ticks`), `on_thumb`·`clickable_tick`(누르기 자리 가운데가 막대 위면 누르기·손가락 대상 아님).
- `base/src/input/base/element.rs`: `EditorScrollbar` 진단 눈금 자리를 **prepaint** 에서 잡아(`diagnostic_scrollbar_ticks`, `PrepaintState`에 `DiagnosticTicks`) 누를 수 있는 눈금마다 hitbox 를 걸고 paint 에서 `CursorStyle::PointingHand`. 눈금 누르기로 진단을 보인 뒤(편집기 갱신이 끝나고) `DiagnosticCardOptions::on_tick_reveal` 처리기를 부른다. 공개 `EditorState::diagnostic_tick_targets()`(누를 수 있는 눈금 가운데·줄, 시험용).
- `base/src/input/editor/lsp/diagnostic_card.rs`: `DiagnosticCardOptions::on_tick_reveal` 필드.
- **고정 진단 카드 자리**(같은 날 이어서): `base/src/input/editor/card_placement.rs`(새 파일, `input::card_placement` `#[doc(hidden)] pub`) — 위·아래·옆(둘레 줄 글 끝 오른쪽, 편집기 안, 최소 너비 280px로 좁혀 다시 잼) 가운데 둘레 줄 글 사각형과 겹치는 넓이가 가장 작은 자리(같으면 위 → 아래 → 옆). 계산만 base 에 두어 시험한다(component lib 시험은 빠진 예제 파일 때문에 빌드되지 않음). `component/src/input/popovers/hover_popover.rs`: `Popover::avoid_text`(카드 요소 만들기를 `build`로 나눔, `nearby_line_bounds`), 켜져 있으면 그 자리, 아무 데도 안 들어가면 원래 규칙. `diagnostic_popover.rs`: 고정 카드(`is_diagnostic_card_pinned`)일 때만 켠다(마우스 카드는 옆에 두면 마우스가 카드로 가는 길에 닫히므로 그대로).

## 2026-10-22: JS 편집 기본값(SQLStudio DB 스크립트, docs/27 9절)
- `component/src/input/language_config.rs`: 기본 편집 설정 목록에 `"javascript"` 추가 — 기본 괄호 규칙(`()`, `[]`, `{}`, 따옴표 자동 닫기) + 템플릿 문자열 백틱 자동 닫기(문자열·주석 안 제외). 파일 머리에 수정 표시. 구문 색·접기는 포크에 원래 있던 `tree-sitter-javascript` 기능(0.23.1)을 워크스페이스 `gpui-kit` 기능으로 켠 것뿐이다(포크 코드 수정 없음, `cc 1.2.67` 고정과 충돌 없음).

## 2026-10-23: 열 블록(사각형) 선택(SQLStudio 편집기, docs/24 '열 블록 선택')
- `base/src/input/base/column_select.rs`(새 파일, `input::column_select`): 액션 `ColumnSelectUp/Down/Left/Right/Home/End/PageUp/PageDown`(`input` 이름공간, 공개 재노출), 키 `alt-shift-{up,down,left,right,home,end,pageup,pagedown}`(Windows·Linux), `cmd-alt-shift-…`(macOS), `Input` 문맥에서 원본 묶음 **뒤에** 묶어 Windows `shift-alt-left/right`(SelectLeft/Right)·Linux `shift-alt-up/down`(AddCursor)·`alt-shift-left/right`(낱말 고르기)를 이긴다. 블록이 아닌 여러 캐럿이면 그 예전 동작으로 넘긴다. 블록 상태 `ColumnBlock`(anchor/head 표시 줄·**표시 칸**, 만든 선택 범위·문서 판; 선택이나 글이 바뀌면 낡은 것으로 봄), 칸 계산(`unicode-width` 2칸 글자·탭 위치·자소 묶음), 블록 Backspace/Delete(줄마다 고른 부분만, 폭 0 블록은 닿는 줄만 한 글자), 복사 메타데이터 `{"lumi_column_block":true}`, 캐럿 하나에 블록 붙여넣기(줄마다 같은 칸, 공백 채움·줄 더함), 여러 캐럿 IME(`ImeMirror`: 조합은 첫 캐럿, 확정 글을 나머지에 같은 실행 취소 단위로, 취소면 캐럿 돌려줌). 공개 `EditorState`(InputBaseState) `has_column_block`·`column_block_cells`.
- `base/src/input/base/state.rs`: `init` 끝에서 `column_select::bind_keys`, 필드 `column_block`·`ime_mirror`, `build_columnar_selection`이 바이트 열 대신 표시 칸으로 `set_column_block`을 부름(`columnar_row_column`이 칸 열을 돌려줌; 원본은 줄 안 바이트 열이라 한글 줄에서 어긋났다), `add_cursor_vertical`을 `pub(super)`로, `backspace`/`delete` 첫 줄에 블록 지우기, `copy`/`cut`이 `selection_clipboard_item`, `insert_clipboard`에 블록 붙여넣기, `replace_and_mark_text_in_range`(조합 시작에 `begin_ime_mirror`, 취소에 `cancel_ime_mirror`), `replace_text_in_range` 여러 줄 경로(확정 때 트랜잭션 닫기 전에 `finish_ime_mirror`), `unmark_text`(조합 글 복제), 여러 줄 액션 등록 8개, 시험 모듈에 `column_select_tests.rs`(새 파일) 붙임.
- `base/src/input/mod.rs`: 모듈 등록·액션 재노출. `base/Cargo.toml`: `unicode-width = "0.2"`(잠금 파일에 이미 있던 0.2.2, component 크레이트가 쓰던 것).
- 시험: 새 15개(단위 3 + 머리 없는 창 12, 키맵·마우스 사건 경유). gpui-base 전체 1,373 통과. 원본 열 선택 시험 4개 그대로 통과.
- 같은 날 보강: 블록이 아닌 여러 캐럿의 Alt+Shift+←/→ 대체 동작을 Linux 에서는 원본처럼 낱말 고르기로. 원본 시험 `test_multi_cursor_keyboard_dispatch`의 Linux 분기(Alt+Shift+↓ 키 → `AddCursorBelow` 액션 직접 보내기)만 고침(이 PC는 Windows 라 Linux 분기는 돌려 보지 못함).

## 2026-10-24: 거터 줄 단추(SQLStudio `GROUP BY` 차트 단추, docs/24 '결과 차트 후속 2')
- `base/src/input/editor/gutter_actions.rs`(새 파일, `input::gutter_actions`): 앱이 줄마다 아이콘 단추를 두는 일반 API. `GutterAction`(줄·아이콘 자산 경로·앱 표지 `tag`), `GutterActionHandler`(누르기)·`GutterActionTooltip`(앱 테마 툴팁 뷰), `EditorState::set_gutter_actions`·`gutter_actions`·`set_gutter_action_handler`(처리기 `Some`이면 단추 칸이 생기고 `None`이면 칸·단추를 지움 — 단추가 생기고 사라질 때 글이 옆으로 움직이지 않게)·`gutter_actions_enabled`·`set_gutter_action_color`(기본 편집기 흐린 글자 색)·`trigger_gutter_action`(누른 것처럼, 처리기는 미뤄서 부름). 단추는 편집을 따라간다(`adjust_gutter_actions_for_edit` = 단추마다 북마크 규칙 `adjust_bookmarks_for_edit`). 요소는 접기 아이콘처럼 prepaint 에서 만든다(`layout_gutter_actions`: 16px 칸 × 줄 높이 div, 12px `paint_svg` 아이콘, 손가락 커서, 호버 바탕, 왼쪽 누르기 = 전파 멈춤 + 처리기, 툴팁, `debug_selector` `lumi-gutter-action-<줄>`). 시험 1(편집 따라가기).
- `base/src/input/base/element.rs`: 거터 너비에 단추 칸(`GUTTER_ACTION_WIDTH` 16px, 진단 칸 오른쪽·줄 번호 앞)을 더하고 줄 번호를 그만큼 민다, prepaint 에서 보이는 줄의 단추 요소를 만들어 `PrepaintState::gutter_actions`에 두고 접기 아이콘 뒤에 paint.
- `base/src/input/editor/display_map/display_map.rs`: 필드 `gutter_actions`, `adjust_folds_for_edit`에서 북마크와 함께 따라가기. `base/src/input/mod.rs`: 모듈 등록, `GutterAction`·`GutterActionHandler`·`GutterActionTooltip`·`adjust_gutter_actions_for_edit` 공개.
- 코드 렌즈(줄 위 글 단추)가 아니라 거터 단추로 한 이유: 표시 지도에 블록(가상) 줄 층이 없어 렌즈는 1.5~3주로 평가(docs/28 9.10 #8). gpui-base 전체 1,374 통과.

## 2026-10-25: 단추 초점 핸들(SQLStudio 파괴 확인 대화상자, docs/32 '구현 상태(P1 안전)')
- `component/src/button/button.rs`: `Button::with_focus_handle(&FocusHandle)`(필드 `provided_focus`). 주면 id 키 상태 대신 그 핸들로 초점을 단다(`render`의 초점 핸들 한 곳). 앱이 대화상자를 연 뒤 [취소]에 기본 초점을 두고, `Confirm`(Enter) 처리기에서 "초점이 파괴 단추인가"를 묻는 데 쓴다(`lumi_shell::confirm`). 포크 `Dialog` 문맥의 Enter=Confirm 바인딩은 그대로다(키 바인딩이 초점 단추의 Enter 누르기보다 먼저 이긴다). 파일 머리에 수정 표시.

## 2026-10-25: 줄 명령·선택 글 바꾸기·F3·자동 줄 바꿈(SQLStudio 편집기 기본 명령, docs/33 묶음 C)
- `base/src/input/base/line_ops.rs`(새 파일, `input::line_ops`): 키 묶음 없이 공개 메서드만(키는 앱 레지스트리가 건다). `duplicate_lines`(모든 선택이 비어 있지 않고 열 블록이 아니면 선택 글을 바로 뒤에 복제·복사본 고름, 아니면 캐럿이 닿는 줄을 아래로 복제·캐럿은 복사본 같은 열), `delete_lines`(닿는 줄 삭제, 마지막 줄은 앞 줄바꿈을 함께), `move_lines(up)`(닿는 줄 묶음을 위·아래 줄과 바꿈, 한 묶음이라도 끝이면 아무 일 없음), `transform_selections(f)`(선택마다 `f(글)`, 모든 캐럿이 비었으면 캐럿 아래 낱말 — 열 블록의 짧은 줄 빈 캐럿은 건드리지 않음), `apply_edits`(바깥에서 만든 `(범위, 글)` 편집을 실행 취소 한 번으로, 선택은 편집을 따라 옮김), `find_from_cursor(forward)`(F3/Shift+F3: 캐럿에서 다음·이전 일치를 고름, 찾을 말이 없으면 한 줄 선택을 찾을 말로, 패널 없이도 일치 칠하기), `soft_wrap_enabled`·`apply_soft_wrap`(창 없이 줄 바꿈 바꾸기 — 앱 설정을 그릴 때 건다; `set_soft_wrap`과 같은 몸통). 모든 명령은 여러 캐럿·열 블록에서 동작하고 실행 취소 한 번(`EditIntent::Atomic` + `replace_text_in_ranges`). 줄만 옮겨진 열 블록은 첫·끝 줄 선택이 간 자리의 표시 줄로 블록을 다시 잡는다(블록 칸은 표시 줄이라 접기·줄 바꿈이 있어도 맞다). 줄은 버퍼 줄(`\n`)이다. 시험 4(복제·삭제·이동·오프셋 옮기기, 한글 바이트).
- `base/src/input/mod.rs`: 모듈 등록(머리 표시 한 줄). gpui-base 전체 1,378 통과.
## 2026-10-25: 경고 대화상자 키 문맥·대화상자 바깥 층 키 문맥(SQLStudio F1, docs/32 '구현 상태(마무리)')
- `component/src/dialog/alert_dialog.rs`: `AlertDialog::key_context(name)`(= 안쪽 `Dialog::key_context`). 파괴 확인(`lumi_shell::confirm::open_destructive`)·정보 경고 대화상자에도 F1 문맥을 단다. 파일 머리에 수정 표시.
- `component/src/dialog/dialog.rs`: 같은 키 문맥을 판 바깥 층(`div#dialog`)에도 단다. 대화상자 자체의 초점 핸들은 판 바깥 host 에 있어, 처음 초점이 대화상자 자체인 대화상자(목록·정보형)에서 Tab 없이 바로 F1 이 그 문맥을 잡는다. 키를 묶지 않으므로 동작은 같다.

## 2026-10-25: 드롭다운·문맥 메뉴는 스크롤바 없이(SQLStudio, 사용자 지적)
- `component/src/menu/popup_menu.rs`: 기본 최대 높이를 '창 절반·450px 상한'에서 '창 높이 − 80px(최소 120px)'로 키우고 세로 스크롤바 그리기를 없앴다. 항목이 넘치는 아주 작은 창에서만 휠로 굴린다(막대 없음).

## 2026-10-25: 메뉴 막대 드롭다운 우선순위(사용자 지적: 열린 메뉴 아래로 스플리터가 보임)
- `component/src/menu/app_menu_bar.rs`: 드롭다운 `deferred`에 `with_priority(POPUP_PRIORITY)`를 달았다. 우선순위 0이어서 셸 크기 조절 손잡이(`deferred`, 우선순위 1)가 메뉴 위에 그려졌다. 다른 팝업은 이미 `POPUP_PRIORITY`(100)다.

## 2026-10-25: 대화상자 단추 한국식 순서·본문 포커스 링 여백(SQLStudio, docs/32 '구현 상태(단추 순서·크기·포커스 링)')
- `component/src/dialog/alert_dialog.rs`: 기본 꼬리(`button_props`로 만드는 단추)의 순서를 [OK] [Cancel]로(한국어 Windows 관례, 긍정 → 부정). 단추·동작은 그대로.
- `component/src/dialog/dialog.rs`: 본문(`children`) 스크롤 내용에 위·아래 `FOCUS_RING_WIDTH`(3px) 여백과 시험 선택자 `dialog-body-{층}`. 본문을 감싼 `overflow_hidden`이 맨 아래 단추 줄·맨 위 입력란의 바깥 포커스 링(3px)을 잘랐다. 좌우는 원래 패딩 안이라 그대로.
- `component/src/styled.rs`: `FOCUS_RING_WIDTH`를 `pub(crate)`로(위 여백에 쓴다). 파일 머리에 수정 표시.
- `gpui/gpui-pre/src/window.rs`: 시험용(`test-support`) `Window::rendered_quads()` — 마지막 화면의 사각형(그린 자리·자르기 영역). 앱 UI 시험이 포커스 링 사각형이 자르기 영역 안에 다 들어가는지 직접 본다. 파일 머리에 수정 표시.

## 2026-10-25: 여러 캐럿 명령(SQLStudio 편집 > 선택, docs/24 '멀티캐럿')
- `base/src/input/base/multi_caret.rs`(새 파일, `input::multi_caret`): 키 묶음 없이 공개 메서드만(키는 앱 레지스트리). `select_next_occurrence`(Alt+J: 가장 새 선택이 비었으면 빈 캐럿마다 낱말, 아니면 그 글의 다음 일치를 `add_selection`으로 더함 — 끝에서 처음으로 돌고 이미 고른 곳은 건너뜀, `NextOccurrence`), `unselect_occurrence`(가장 새 선택 빼기, 하나면 선택만 풀기), `select_all_occurrences(limit)`(`AllOccurrences{selected,total}`, 기본 상한 `SELECT_ALL_OCCURRENCES_LIMIT` 5,000), `add_carets_to_line_ends`(선택이 닿는 줄마다 줄 끝 캐럿), `add_caret_vertical`(원래 `add_cursor_vertical` 공개 감싸기), `caret_ranges`·`caret_count`·`newest_caret_range`, `is_word_char`·`word_range_at`. 낱말 = `is_alphanumeric`·`_`·`$`(SQL·JS 완성과 같은 규칙, 원본 `select_word`는 한글을 글자 하나로 끊는다), 찾기는 대소문자 구분(IntelliJ), 고른 글이 온전한 낱말이면 낱말 단위. "가장 새" = 캐럿 id 가 가장 큰 것. 시험: 단위 3 + `multi_caret_tests.rs`(새 파일, `state.rs` 시험 모듈에 `#[path]` 두 줄) 머리 없는 창 7(입력·실행 취소·Esc·열 블록 Esc·상한·줄 끝 캐럿 편집·붙여넣기 줄마다·IME 확정 복제·Backspace/Delete).
- `base/src/input/base/state.rs`: `escape`의 여러 캐럿 접기를 `collapse_to_primary_caret`으로(열 블록은 예전처럼 첫 줄, 그 밖은 가장 새 캐럿 — IntelliJ 주 캐럿). 머리 표시 한 줄. `base/src/input/mod.rs`: 모듈 등록·공개(머리 표시 없이 주석 줄). gpui-base 전체 1,388 통과.

## 2026-10-25: 상태 표시줄 캐럿 요약(SQLStudio 상태 표시줄 `줄:열`·한영 자동 교정, docs/24 '상태 표시줄 캐럿 자리·한영 자동 교정')
- `base/src/input/base/caret_status.rs`(새 파일, `input::caret_status`): `InputBaseState::caret_summary()` → `CaretSummary`(활성 캐럿 버퍼 줄·글자 열·화면 칸(`column_select::visual_width`, 줄 머리 16 KB 넘으면 없음)·캐럿 수·고른 글자 수(`byte_to_char_idx`)·열 블록 줄×칸), `is_composing()`(IME 조합 중). 공개 재노출 `CaretSummary`·`CELL_SCAN_LIMIT`. 키·동작 변경 없음. 2026-10-30: `selected_lines`(고른 범위가 걸친 줄 수, 다음 줄 맨 앞에서 끝나면 그 줄 제외) 추가 — 상태 표시줄 `3줄 · 48자 선택`.
- `base/src/input/mod.rs`: 모듈 선언·재노출 두 줄. `base/src/input/base/column_select_tests.rs`: 시험 1개.

## 2026-10-25: 도킹 P1·P2(SQLStudio 도구 창 도킹, docs/34 '구현 상태')
- **P1 그룹별 탭 묶기 거부**: `base/src/dock/panel.rs` `Panel::accepts_tab_drop()`(기본 `true`)·`PanelView::accepts_tab_drop()`(기본 `true`, `Entity<T>`는 위임). `base/src/dock/tab_group.rs`: 그룹의 패널이 하나라도 `false`면 내용 칸 가운데('탭 묶기') 판정에서 미리 보기를 그리지 않고(`on_panel_drag_move`) 그 자리 놓기·탭 줄 칸 놓기도 무시한다(`on_drop`). 가장자리(분할)는 그대로. `TabGroupContext::accepts_tab_drop()`(스킨이 탭 줄 놓기를 걸지 정한다). 문서 영역이 도구 패널을 탭으로 받지 않게 한다(Q1·Q6).
- **P2 닫힌 도크 크기를 스킨이**: `base/src/dock/dock_area.rs` `DockAreaRenderer::closed_dock_extent(placement) -> Option<Pixels>`(기본 `None` = 원래: 닫힌 아래 도크 29px 띠, 옆 도크 0). SQLStudio 스킨은 `Some(0)`(닫힌 아래 도크도 자리를 남기지 않음 — 도킹 전 모양, 다시 열기는 명령·메뉴).
- 시험: `base/src/dock/lumi_tests.rs`(새 파일, 4개: 거부 그룹 가운데 미리 보기·놓기 없음, 가장자리 분할, 닫힌 아래 도크 0·기본 띠). `mod.rs`에 시험 모듈 한 줄. 세 파일 머리에 수정 표시. gpui-base dock 시험 156개 통과, 스파이크 `demos/014` 6개 통과.

## 2026-10-26: 구역 지시어 주석 꼴(SQLStudio 구역 지정, docs/24 '구역 지정·해제')
- `base/src/input/editor/display_map/region.rs`(lumiStudio 새 파일): `RegionMarkers`(`Delphi` 기본 = 예전 `{$REGION}`만 · `Sql` = `{$…}` + `-- region 이름`/`-- endregion` · `Js` = `// #region 이름`/`// #endregion`만), `parse_comment_region`·`parse_region_line`, 짝 목록 `region_pairs`(가운데 줄 없는 쌍 포함)·`scan_regions_with`. 주석 꼴은 줄 단위 어휘 상태로 문자열(`'` `"` 백틱)·블록 주석 안의 줄을 뺀다(끝까지 닫히지 않으면 없는 것으로). 편집 감지 `lines_touch_directive`(주석 꼴은 줄마다 판정). 시험 4개 추가.
- `display_map.rs`: 필드 `region_markers`, `set_region_markers`·`region_markers()`, 다시 찾기·편집 감지가 꼴을 따름. `mod.rs`(두 곳)·`component/src/input/mod.rs`: 새 이름 공개.
- `base/src/input/base/state.rs`: `EditorState::region_markers(RegionMarkers)`(빌더)·`set_region_markers`·`region_marker_style`. 시험 `test_comment_region_markers`(증분 갱신·실행 취소·꼴 바꾸기).

## 2026-10-26: 메뉴 항목 열어 두기(SQLStudio 도구 모음 사용자 지정, docs/24 '도구 모음 사용자 지정')
- `component/src/menu/popup_menu.rs`: `PopupMenuItem::ElementItem`에 필드 `keep_open`(기본 `false`)과 빌더 `PopupMenuItem::keep_open(bool)`. `confirm`(누르기·Enter)이 이 항목이면 처리기를 부른 뒤 메뉴를 닫지 않고 다시 그린다(체크 항목을 잇달아 바꾸는 메뉴). 다른 항목·`Item`은 그대로. 파일 머리 수정 표시.

## 2026-10-26: 초점 잃은 편집기 선택 계속 보이기(SQLStudio, docs/24 '편집기 선택 유지')
- `base/src/input/base/inactive_selection.rs`(새 파일, `input::inactive_selection`): `InputBaseState::set_inactive_selection(Option<Hsla>)`·`inactive_selection()`. 색을 정하면 입력란·선택 팝업(`set_selection_focus`) 모두 초점이 없을 때와 창이 비활성일 때도 선택(여러 캐럿·열 블록 모두)을 그 색으로 칠한다. `None`(기본)이면 예전 그대로(초점 없으면 안 칠함). 엔진은 원래 blur 에 선택을 지우지 않는다(`on_blur` 주석) — 바뀐 것은 그리기뿐. 시험 5(머리 없는 창, `Window::rendered_paths`로 칠한 색 확인: 초점 이동·재초점, 색 미설정 회귀, Alt+J 여러 캐럿, Alt+Shift 열 블록, 비활성 창).
- `base/src/input/base/element.rs`: `layout_selections`가 비활성 색이 있으면 초점 없이도 경로를 만들고, `paint`가 선택을 `selection_paint_color`(초점·창 활성이면 선택색, 아니면 비활성 색)로 칠한다. 찾기 일치·호버 강조는 예전처럼 창 활성일 때만. 머리 표시 한 줄.
- `base/src/input/base/state.rs`: 필드 `inactive_selection` 한 칸(+초기값). `base/src/input/mod.rs`: 모듈 등록. 머리 표시.
- `gpui/gpui-pre/src/window.rs`: 시험용(`test-support`) `Window::rendered_paths()` — 마지막 화면의 경로(색·자리). 머리 표시.

## 2026-10-27: 코드 렌즈 줄 위 호버·진단 카드 억제
- `base/src/input/editor/code_lens.rs`: 렌즈 줄에 `on_mouse_move`(`lens_hovered`: 호버·진단 카드 닫기, F8 고정 카드는 둠). `base/src/input/base/state.rs`: `lens_rects`(마지막 그리기의 렌즈 줄 화면 사각형)와 `on_mouse_move`의 렌즈 위 조기 반환, `lens_hovered`. `base/src/input/base/element.rs`: 렌즈 사각형 계산·보관. 시험 `hover_cards_are_suppressed_over_a_lens_row`(gpui-base 코드 렌즈 13).

## 2026-10-26: 코드 렌즈(SQLStudio 문장 렌즈, docs/37)
- `base/src/input/editor/code_lens.rs`(새 파일, `input::code_lens`): `CodeLens`(닻 줄·항목·우선순위)·`CodeLensItem`(이름·툴팁·켜짐·경고·앱 `id`/`data`)·`CodeLensHandler`·`CodeLensTooltip`·`CodeLensStyle`·`CodeLensProvider`(글이 바뀌면 `CODE_LENS_DEBOUNCE` 250ms 뒤 다시 받음, 받는 사이 글이 바뀌면 버림), `normalize_code_lenses`(같은 줄 합치기)·`adjust_code_lenses_for_edit`(북마크와 같은 따라가기). `EditorState::set_code_lenses`(첫 보이는 줄 위 렌즈 수가 바뀌면 스크롤 보정, 맨 위면 보정 안 함)·`set_code_lens_handler`·`set_code_lens_style`·`set_code_lens_provider`·`refresh_code_lenses`·`trigger_code_lens`·시험용 `visible_code_lens_rows`·`visible_line_tops`. 렌즈 줄 = 닻 줄 위 한 줄(높이 `line_height`), 줄 전체 `block_mouse_except_scroll`(누르기는 편집기에 안 감 — 캐럿·선택·초점 그대로, 휠은 편집기), 항목 누르기는 `window.defer`. 시각 행 변환 `visual_row_for_display_row`·`resolve_visual_row`·`visual_row_for_buffer_line`·`has_visible_code_lens`·`code_lens_row_count`(닻 행은 투영 판으로 기억). 시험 단위 2 + `code_lens_tests.rs`(새 파일) 머리 없는 창 10.
- `display_map.rs`: 렌즈 모음 칸·편집 따라가기, 투영 판 `projection_rev`(랩·접기·글이 바뀌면 오름; `set_font`는 글꼴이 같으면 올리지 않음 — prepaint 가 매 프레임 부른다).
- `base/layout.rs`: `LastLayout.line_tops`·`lens_rows`, `line_top(vi)`·`build_line_tops`. 렌즈가 없으면 예전 누적과 같은 값.
- `base/element.rs`: 보이는 범위·스크롤 높이는 시각 행(렌즈 줄 포함), 캐럿·범위 모서리·접기 아이콘·인라인 토큰·거터 단추·현재 줄·글 바탕·글·줄 번호·진단/북마크 칸은 줄 위쪽 y 표(+ 예전 유령 줄 밀기), 스크롤바 진단/북마크 눈금은 시각 행, 선택·찾기·장식 다각형은 렌즈 줄로 끊긴 덩어리마다 따로, 렌즈 줄 요소 prepaint·paint(글 뒤, 거터 바탕 앞).
- `base/state.rs`: 오프셋 → 위치·마우스 맞힘·IME 자리는 줄 위쪽 y 표, 스크롤해 보이기는 시각 행(줄 첫 행이면 렌즈 줄까지). `editor/indent.rs` 안내선, `base/mode.rs` 자동 높이, `editor/mod.rs` 글 바뀜 → 렌즈 다시 받기, `editor/display_map/text_wrapper.rs` 시험용 `LastLayout` 칸, `input/mod.rs` 모듈·공개. 모두 머리 표시.
- 앱 렌즈(L2)용으로 같은 새 파일에 `EditorState::fold_state_at_line`(접기 후보면 접힘 여부)·`toggle_fold_at_line`(거터 접기 화살표와 같은 동작) 추가.
- 측정(디버그, 5만 줄·렌즈 1,000개, 600×400 창 한 번 그리기): 렌즈 없음 0.37~0.41 ms, 렌즈 있음 0.25~0.35 ms, 편집 뒤 첫 그리기(닻 행 다시 구함) 0.46 ms. gpui-base 전체 1,415 통과.

## 2026-10-27: 범위 장식 가로 전체 채우기(SQLStudio 현재 문장 배경, docs/24 '현재 문장 배경')
- `base/src/input/editor/decorations.rs`: `RangeDecorationStyle::FillFullWidth` 새 변형(기존 `Fill`·`Frame` 불변). `base/src/input/base/element.rs`: `layout_full_width_range`(범위가 걸친 화면 행을 텍스트 영역 왼쪽 끝~보이는 영역 오른쪽 끝(content mask)까지 칠함, 가로 스크롤·소프트 랩·접기와 함께 움직이고 코드 렌즈 줄로 끊긴 덩어리는 따로 닫아 렌즈 줄을 칠하지 않음)와 시험 1개.

## 2026-10-27: 메뉴 키캡 대체 경로(SQLStudio 메뉴 검토)
- `component/src/menu/popup_menu.rs` `render_key_binding`: 초점 경로·무문맥 키에서 못 찾으면 키맵에서 그 액션의 마지막 바인딩 첫 타를 보여 준다(`cx.key_bindings().bindings_for_action`). 키 문맥 안에서만 걸린 단축키(콘솔 Ctrl+Enter·F5 등)가 초점이 탐색기 등에 있을 때 메뉴에서 빠지던 문제.

- 2026-10-27 거터 칸 너비 줄임: 북마크 18→14, 진단 14→12, 접기 아이콘 칸 18→15, 줄 번호 오른쪽 여백 6→5(합 약 10px, `base/element.rs`·`editor/bookmarks.rs`·`editor/diagnostic_marks.rs`).

## 2026-10-27: 연동 편집(별칭 이름 바꾸기 따라가기, docs/24 '별칭 연동 편집')
- 새 파일 `crates/base/src/input/base/linked_edit.rs`: `LinkedEdit`(primary·mirrors·accept)·`LinkProvider`(앱이 첫 글자에서 묶음을 찾아 준다)·`set_link_provider`. 한 캐럿 편집이 묶음의 primary 안이면 mirrors 에 같은 편집을 한 묶음(여러 캐럿 입력과 같은 실행 취소 단위)으로 넣고, `accept`가 false 면 primary 만 바꾼다(멈춤). 공급자가 없으면 예전 그대로.
- `base/state.rs`: 필드 `linked`·`link_provider`, `replace_text_in_range`(한 캐럿 다중 줄 경로) 훅, `replace_text_in_ranges`가 묶음 범위를 옮김(조용한 편집·되돌리기 재생은 버림), `set_value`가 버림, `typing_intent` 가시성 `pub(super)`. `input/mod.rs`·`component/src/input/mod.rs`에 공개.

## 2026-10-27: 토스트 관찰자(SQLStudio 알림 기록, docs/24 '알림 목록')
- `component/src/notification.rs`: `NotificationInfo`(종류·제목·메시지)·`set_push_observer(cx, f)`. `NotificationList::push`가 앱 토스트(`InApp`·`InAppAndSystem`)를 쌓기 전에 관찰자를 부른다(글 없는 알림은 안 부름). 관찰자를 안 걸면 예전 그대로. 파일 머리 표시.

## 2026-10-28: 스크립트(JS) 안 SQL 구문 색(SQLStudio, docs/27 24.9)
- `component/src/highlighter/languages/javascript/injections.scm`: SQL 을 받는 메서드(`select` `selectOne` `selectValue` `execute` `run` `query` `cursor` `each` `exportQuery`)의 첫 인자(템플릿·따옴표 문자열)를 `sql`로 주입(`; lumi:sql-methods-begin/end` 구간 — 앱 `jsref.toml` `[complete.strings]`와 같은 목록, `lumi-jsassist/tests/sql_injection.rs`가 견줌). 업스트림 `sql` 태그 규칙은 조각마다 따로 파싱하던 것을 조각 묶음 하나로 고침. (2026-10-28 추가) 템플릿·따옴표 문자열 바로 앞 `/* sql */` 블록 주석(공백·`sql` 대소문자 자유, 그 밖 글이 있으면 아님)이면 어디서든 SQL 로 주입(`const q = /* sql */ `…``·인자·배열 항목) — 규칙 두 개(템플릿·따옴표), 시험 `tests/lumi_js_sql.rs` `sql_marker_comment`.
- `component/src/highlighter/highlighter.rs`: 주입 속성 둘 — `injection.placeholder "<노드 종류>"`(그 종류로 잡힌 범위는 첫 바이트만 넣음: JS `${…}` → `$`, 문장이 끊기지 않고 안의 JS 는 JS 색), `injection.host-style "<이름>"`(층 범위 아래에 그 하이라이트 이름을 깔아 주입 문법이 칠하지 않는 글이 호스트 색(JS 문자열)을 벗음, 자리 표시 `$`는 제외). `InjectionLayer.host_style`·`placeholders`.
- `base/src/input/base/syntax_styles.rs`(새 파일) + `input/mod.rs` 모듈 한 줄: `EditorState::syntax_styles(range)` — 편집기가 그리는 그대로의 구문 색(장식·진단 없음). 앱 UI 시험용.
- 시험 `component/tests/lumi_js_sql.rs`(새 파일, 통합 시험 — 라이브러리 단위 시험은 가져오지 않은 `examples/fixtures/test.md` 때문에 원래 컴파일되지 않음): 6개 + 측정 1(ignored).

## 2026-10-28: 진단 카드 닫기 유예(SQLStudio, 마우스를 밑줄에서 카드로 옮기는 사이 사라지던 문제)
- `base/src/input/base/state.rs`: 마우스가 진단 범위를 벗어나면 카드를 바로 지우지 않고 `schedule_diagnostic_close`(400ms 유예 타이머)로 닫는다. 진단 위로 돌아오면 취소. 필드 `diagnostic_close_task`·`diagnostic_card_hovered`.
- `base/src/input/editor/diagnostic_marks.rs`: `schedule_diagnostic_close`·`set_diagnostic_card_hovered`(카드 위에 들어오면 유지, 떠나면 다시 예약)·`DIAGNOSTIC_CLOSE_GRACE`.
- `base/src/input/editor/lsp/overlay.rs`: `clear_diagnostic_popover`가 카드 호버·예약 닫기도 지운다.
- `component/src/input/popovers/diagnostic_card.rs`: 카드 루트에 `on_hover`로 `set_diagnostic_card_hovered` 연결. F8 고정 카드·렌즈 줄 억제 동작은 그대로.

## 2026-10-28: 툴팁 있는 팝업 메뉴 항목(SQLStudio 상태 표시줄 인코딩 메뉴, docs/24 '인코딩으로 다시 열기')
- `component/src/menu/lumi_menu_tip.rs`(새 파일): `PopupMenuItem::with_tooltip(이름, 설명)` — `ElementItem`으로 만들고 글자 칸(요소 ID `lumi-menu-item-<이름>`, 같은 시험 선택자)에 `tooltip`(포크 `Tooltip::element`, 안 글 칸 선택자 `MENU_TIP_SELECTOR` = `lumi-menu-tip`)을 건다. 체크·흐림·아이콘·누르기는 기존 빌더 그대로. 원본 `Item`·`Submenu`는 그대로(툴팁 없음).
- `component/src/menu/mod.rs`: `pub mod lumi_menu_tip;` 한 줄, 파일 머리 표시.

## 2026-10-29: 거터 북마크 칸 누르기 = 북마크 켜기/끄기(SQLStudio, docs/24 '거터 북마크 칸 누르기', 델파이 TextEditor `DoOnLeftMarginClick` 명세)
- `base/src/input/editor/bookmark_click.rs`(새 파일): `BookmarkGutterClick{line, modifiers, click_count}`·`BookmarkClickHandler`, `EditorState::on_bookmark_gutter_click`(빌더)·`set_bookmark_click_handler`·`bookmark_gutter_point(line)`(칸 가운데 창 좌표, 시험용). 왼쪽 단추·Alt 없음·북마크 거터 켜짐·줄 번호 있음·칸 x(가장 왼쪽 14px, 가로 스크롤 무관)·줄 y(`line_top`, 줄 바꿈 포함, 렌즈 줄 제외)면 캐럿을 그 줄 처음으로(Shift 면 넓힘), 초점, 처리기를 `window.defer`로 부름(없으면 직접 `toggle_bookmark`), 전파 멈춤·끌기 시작 안 함.
- `base/src/input/editor/bookmarks.rs`: `Bookmarks.click` 필드·`toggle_line`, `toggle_bookmark`이 그것을 씀(글 밖 줄은 `false`).
- `base/src/input/base/state.rs`: `on_mouse_down`에 고리 세 줄, 시험 모듈 `bookmark_click_tests` 등록. `base/src/input/base/bookmark_click_tests.rs`(새 파일) 시험 3.
- `base/src/input/base/element.rs`: 북마크 칸 hitbox(`PrepaintState::bookmark_column_hitbox`) 위 마우스 모양 화살표.
- `base/src/input/mod.rs`: 모듈 등록, `BookmarkGutterClick`·`BookmarkClickHandler` 공개.

## 2026-10-29: 단축키 키캡 — 키마다 상자(SQLStudio, docs/24 '단축키 키캡', SC `TSCD2DCanvas.DrawKbdCap` 명세)
- `component/src/lumi_keycap.rs`(새 파일): `keycaps(&Keystroke, cx)`(줄 선택자 `kbd:<한 타>`, 상자 선택자 `keycap:<이름>`)·`keycap_parts`(수식 키 차례 = `Kbd::format`)·치수 rem 비례(UI 13px 일 때 높이 16·좌우 5·간격 3, 한 글자 키는 정사각, 반지름 3px, 글자 `text_tiny`)·색 전역 `KeycapColors`/`set_keycap_colors`(앱 테마가 건다, 없으면 포크 테마 muted·border·foreground).
- `component/src/lib.rs`: `pub mod lumi_keycap;` 한 줄, 머리 표시.
- `component/src/kbd.rs`: `Kbd` 그리기를 한 상자 글(`Ctrl+Shift+F`)에서 `lumi_keycap::keycaps`로(`appearance(false)` 글 표기는 그대로, `outline`은 받기만), `keystroke()` 공개.
- `component/src/menu/lumi_menu.rs`: `keycaps`는 `lumi_keycap::keycaps`를 부른다(그리기 코드 옮김).
- `component/src/tooltip.rs`: 단축키를 글자(`appearance(false)`, 보조 글자색) 대신 키캡으로.

## 2026-10-29: 테두리 한 변만 있는 1 기기 px 상자가 그려지지 않던 셰이더 결함(SQLStudio "툴바 하단 테두리가 안 보임")
- `gpui-pre-windows/src/shaders.hlsl`, `gpui-pre-apple/src/shaders.metal`, `gpui-pre-wgpu/src/shaders.wgsl` `quad_fragment`: 가까운 변 두께를 고를 때 화소 중심이 상자 정가운데(`center_to_point == 0`, 즉 1 기기 px 두께 상자)면 원래 아래/오른쪽 변을 골랐다. 높이 1px + 위 테두리(`border_t_1`)·폭 1px + 왼쪽 테두리 상자는 그 변이 0 이라 **화소를 하나도 칠하지 않았다**(배율 1.0, 원점이 정수일 때). 가운데면 두 변 중 두꺼운 쪽(`max`)을 고른다. 각 파일에 `lumiStudio:` 주석. 시험(앱 `ui_tests/hairlines.rs` `frame_edges_paint_one_visible_line`)은 이 규칙을 CPU 로 흉내 낸다 — 셰이더를 바꾸면 시험의 `border_side`도 바꾼다.

## 2026-10-30: 편집기 나누기 — 같은 문서를 두 상태로, 편집 미러링(SQLStudio, docs/49 A1)
- `base/src/input/base/mirror.rs`(새 파일): `EditorState::link_split_panes(primary, secondary)`(둘째 칸이 글·캐럿·스크롤·접힘을 받음)·`unlink_split_pane`·`split_role`(`SplitRole::Primary/Secondary`)·`split_pane_view`/`restore_split_pane_view`(`SplitPaneView`: 캐럿·스크롤·접힌 줄, 합칠 때 일하던 칸 보기를 주 칸에). 편집을 받은 칸은 기록 없이·`Change` 없이 적용하고 자기 캐럿(`map_offset`)·열 블록(열 유지, 줄 다시 찾기)·맨 위 줄(스크롤 앵커)을 지킨다. 둘째 칸에서 친 글은 주 칸 기록에 **둘째 칸 캐럿으로** 남고(주 칸이 `Change`), 둘째 칸 Ctrl+Z/Y 는 주 칸 기록을 되감아 그 편집을 받아 오며 캐럿은 되감은 자리로(주 칸 캐럿은 제자리). 둘째 칸의 IME 조합·여러 캐럿 입력은 주 칸에서 기록 묶음 하나(조합마다 새 묶음). 미러 뒤 길이가 다르면 둘째 칸을 주 칸 글로 다시 채움(로그).
- `base/src/input/base/state.rs`: 고리 — `replace_text_in_ranges` 끝·`replace_and_mark_text_in_range` 끝에 `split_after_edit` 한 줄씩, `replay_history` 머리에 `split_forward_replay` 세 줄, 필드 `split_link`·초기값, 선택 기록 `selections_before.clone()`(고리가 다시 씀), 시험 모듈 `mirror_tests` 등록. 머리 표시.
- `base/src/input/base/mirror_tests.rs`(새 파일) 시험 11 + 측정 1(ignored): 양방향 전파·캐럿/선택 밀림, 기록 하나(둘째 칸·주 칸 어느 쪽 Ctrl+Z 든)·섞인 기록, 여러 캐럿·열 블록, 접힘·북마크 칸마다, IME(둘째 칸 조합 = 음절 단위 실행 취소, 주 칸 조합 미리 보기), 위쪽 줄 삽입·삭제 때 스크롤 앵커, `set_value`·무작위 120 편집 뒤 같은 글·모두 되돌리기, 어긋남 복구·풀기, 보기 옮기기.
- `base/src/input/mod.rs`: 모듈 등록, `SplitRole`·`SplitPaneView` 공개.

## 2026-10-30: 들여쓰기 안내선이 감긴 행·공백만 있는 줄에서 끊기던 결함(SQLStudio 템플릿 미리 보기 보고)
- `base/src/input/editor/indent_guides.rs`(새 파일): 안내선 선분 계산 `guide_segments`(`GuideLine`). 선분이 그 줄의 **모든 감긴 행**을 덮고(예전은 첫 행 높이만 — 소프트 줄 바꿈한 줄의 이어지는 행에서 끊겼다), 공백·탭·`\r`만 있는 줄은 빈 줄처럼 앞 줄 안내선을 이어 받고(예전은 제 들여쓰기로 셈해 깊은 안내선이 끊겼다), 앞 줄과 같은 x 면 렌즈 줄 틈까지 잇고, 같은 x 의 이어지는 선분은 하나로 합친다. 단위 시험 4 + 머리 없는 창 시험 3(`indent_guides_tests.rs`, 새 파일: 실제 그린 경로로 감긴 행·공백 줄·블록 마지막 감긴 줄·끄기).
- `base/src/input/editor/indent.rs`: `layout_indent_guides`가 위 함수를 쓴다(선분 없으면 경로 없음), `indent_guides_enabled()` 읽기 추가. 머리 표시.

## 2026-10-30: 열린 창을 다른 자리·모니터로 옮기는 API(SQLStudio 창 위치 복구 — 모니터를 빼면 창이 사라지던 문제)
- 원본 GPUI 에는 열린 창을 옮기는 공개 함수가 없다(`Window::resize`는 크기만).
- `gpui-pre/src/platform.rs`: `PlatformWindow::set_window_bounds(&self, WindowBounds, Option<DisplayId>)` 추가 — **기본 구현은 아무것도 안 함**(macOS·Linux·웹·시험 백엔드는 그대로). 머리 표시.
- `gpui-pre/src/window/lumi_place.rs`(새 파일) + `window.rs` `mod lumi_place;` 한 줄: 공개 `Window::set_window_bounds(bounds, display)`(위 메서드를 부름). 머리 표시.
- `gpui-pre-windows/src/window/lumi_place.rs`(새 파일) + `window.rs`의 `mod lumi_place;`·`impl PlatformWindow` 위임 세 줄: Windows 구현. 저장·복원과 같은 `WINDOWPLACEMENT.rcNormalPosition`(작업 영역 좌표)을 대상 모니터 배율로 기기 픽셀로 바꿔 `SetWindowPlacement`(`SW_SHOWNOACTIVATE`)를 두 번 건다(배율이 다른 모니터로 가면 첫 번째에서 `WM_DPICHANGED` 제안 RECT 가 크기를 바꾸므로 두 번째로 바로잡음), 최대화면 이어 `SW_SHOWMAXIMIZED`. 최소화 창은 표시를 건드리지 않고 복원 경계·`WPF_RESTORETOMAXIMIZED`만, 전체 화면 창은 무시. 비동기(`executor.spawn`, `resize`와 같은 방식). 머리 표시.
- **시험**: 이 PC 에서는 컴파일과 셸 쪽 순수 함수 단위 시험만. 실제 모니터 해제·배율이 다른 모니터로 옮기기·최소화 창은 **미시험**(사용자 화면을 건드리는 시험을 하지 않음). macOS·Linux 는 구현 없음(no-op).

## 2026-10-31: 마우스 설명·진단 카드·완성 목록이 뜨면 편집기 스크롤바가 왼쪽으로 밀리던 결함(SQLStudio 보고)
- 원인(측정): `component/src/input/input.rs`의 입력 틀은 `h_flex().gap(gap_x)`이고 떠 있는 겹(`overlays.floating`: 마우스 설명·진단 카드·완성 목록·코드 동작·터치 손잡이)을 그 줄의 **흐름 안 자식**으로 붙였다. 카드는 창 좌표로 스스로 그리지만 빈 `div` 레이아웃 하나를 줄에 내므로 편집기와 카드 사이에 gap 하나가 생겨 편집기 폭이 `gap_x`(기본 6px)만큼 줄었다 → 편집기 영역 1904 → 1898px, 세로 스크롤바(편집기 오른쪽 끝에 붙음)가 6px 왼쪽으로. 카드가 사라지면 원위치.
- 고침: 떠 있는 겹을 크기 0 절대 위치 상자(`absolute().top_0().left_0().size_0()`)에 담아 흐름에서 뺀다(겹이 없으면 상자도 없음). 머리 표시.
- 시험 `component/tests/lumi_overlay_layout.rs`(새 파일, 3): 마우스 설명·진단 카드·완성 목록을 띄운 전/후 `input_bounds()`와 실제 그린 세로 스크롤바 사각형(`Window::rendered_quads`, 스크롤바 늘 보이기)이 같은지. 고치기 전 3개 모두 실패(폭 6px 차이) 확인.
- 이 결함 추측으로 넣었던 `base/src/scrollbar.rs` 반 픽셀 무시(28e2e7b)와 `component/src/theme/mod.rs` 호버 모드 막대 들어오기 Fade(fbc51c6, 파일 줄 끝 전체가 CRLF 로 바뀌어 있었음)는 원인이 아니어서 원본으로 되돌렸다. 끝줄 아래 여유(7c8edc9, "굴릴 것이 없는데 막대가 보임")는 별개 문제라 남긴다.

## 2026-10-31: 아래로 굴린 편집기에서 밑줄 위 마우스가 진단 카드·마우스 설명을 띄우지 않던 결함(SQLStudio 보고: `/*SQL_ID: … */` 머리 주석 문장)
- 원인(측정): `base/src/input/base/state.rs` `on_mouse_move`가 "마우스가 편집기 안인가"를 `last_bounds.contains`로 판정했다. `last_bounds`는 `layout_cursor`가 원점에 스크롤 오프셋을 더한 글 좌표 상자(크기는 보이는 칸)라 아래로 `d` 굴리면 위로 `d` 밀려, 보이는 편집기 아래쪽 `d` 픽셀이 "밖"이 되어 `clear_hover_state` 후 돌아갔다. 진단 찾기(`DiagnosticSet::for_offset`)·마우스 → 글 자리 계산은 맞았다(누르면 캐럿은 밑줄 안). 머리 주석과는 무관 — 주석 달린 MyBatis 문장이 많은 긴 스크립트라 굴린 상태가 흔했을 뿐.
- 고침: 판정을 화면에 보이는 칸 `input_bounds`로(그린 적이 없으면 여전히 밖). 머리 표시.
- 시험 `component/tests/lumi_hover_scrolled.rs`(새 파일, 2): 머리 주석 문장 60개를 세로로 굴린 세 자리(-200·-1000·-2000px)와 가로로 굴린 긴 줄에서 보이는 밑줄마다 마우스 → 카드. 고치기 전 세로 시험 실패 확인.

## 2026-10-31: 편집기 미니맵(문서 전체 축소 개요, VS Code 식, 옵트인 — SQLStudio)
- `base/src/input/editor/minimap.rs`(새 파일): `EditorState::set_minimap(bool)`·`minimap()`·`minimap_stats()`(공개 `MinimapStats`, 시험용), 요소 `EditorMinimap`. 기본 끔, 코드 편집기에서만. 켜면 편집기 오른쪽에 미니맵 칸(편집기 글꼴 공백 폭 × 12) + 스크롤바 칸(16px)을 비운다. 줄마다 공백 아닌 구간을 구문 색 막대로(행 2px·칸 1px, 글꼴 비례), 보이는 행만 그리고 줄 막대는 (문서 판·강조 테마·글자색·탭·칸 수) 키로 줄 단위 캐시. 미니맵이 칸보다 길면 편집기 스크롤에 비례해 굴린다. 현재 줄·선택 줄 띠, 진단 줄 심각도 표식(오른쪽 가장자리), 반투명 슬라이더. 누르기 = 그 행을 가운데로 + 슬라이더 잡기(캐럿 그대로, `prevent_default`·`stop_propagation`), 끌기 = 스크롤(`update_scroll_offset`), 휠은 편집기 루트가 그대로 받음.
- `base/src/input/base/state.rs`: `minimap` 필드·초기값, 루트 `pr`에 `minimap_reserved_width()` 더함, 텍스트 요소와 스크롤바 사이에 `EditorMinimap` 자식(켜져 있을 때만), `apply_highlighter_fold_candidates`(백그라운드 구문 분석 끝)에서 미니맵 막대 캐시 비우기. 머리 표시.
- `base/src/input/base/element.rs`: `EditorScrollbarSnapshot::new`가 오른쪽 여백에 미니맵 칸을 더해 **세로 스크롤바가 켜고 끄든 같은 자리(편집기 오른쪽 끝)**, `EditorScrollbarSnapshot::scroll_offset()`(이 프레임 글을 놓은 스크롤 자리 — 미니맵이 스크롤바보다 먼저 prepaint). 머리 표시.
- `base/src/input/mod.rs`: `mod minimap` + `pub use minimap::MinimapStats`. 머리 표시.
- 시험: 단위 5(`minimap.rs`: 비례 굴림·슬라이더 ↔ 스크롤 역변환·누르기 가운데·막대·글꼴 비례), 통합 `component/tests/lumi_minimap.rs`(새 파일, 5): 기본 끔·켜면 글 영역만 줄고 그린 세로 스크롤바 사각형 불변·막대 quad 수, 실제 마우스 누르기 = 가운데·끌기 = 스크롤·캐럿 그대로, 미니맵 위 휠 = 편집기 스크롤, 마우스 설명 카드가 떠도 미니맵·스크롤바·글 영역 불변, [측정] 5만 줄.

## 2026-11-02: XML·DTD 구문 색(SQLStudio 파일 형식별 편집기 — `.xml` 이 SQL 색으로 칠해지던 문제)
- 새 의존(사용자 승인, 이 하나만): crates.io `tree-sitter-xml` 0.7.0(MIT, tree-sitter-grammars/tree-sitter-xml, XML + DTD 문법, 의존 `tree-sitter-language` 0.1·build `cc` — 잠금 새 항목 1개, cc 1.2.67 그대로).
- `component/Cargo.toml`: 기능 `tree-sitter-xml = ["tree-sitter", "dep:tree-sitter-xml"]`, `tree-sitter-languages` 목록에 추가, 선택 의존 `tree-sitter-xml = "0.7.0"`. 머리 주석 한 줄. `kit/Cargo.toml`: 기능 전달 한 줄.
- `component/src/highlighter/languages.rs`: `Language::Xml`(`"xml"`)·`Language::Dtd`(`"dtd"`) 변형(기능 뒤), 이름·`from_name`·`config`. XML 은 아래 새 쿼리, DTD 는 크레이트 `DTD_HIGHLIGHT_QUERY` 그대로. 머리 표시.
- `component/src/highlighter/languages/xml/highlights.scm`(새 파일): 크레이트 `queries/xml/highlights.scm`(MIT)을 이 포크 강조 이름(`HIGHLIGHT_NAMES`)에 맞춤 — `markup.raw`(CDATA 내용) → `text.literal`, CDATA 시작·끝 → `punctuation.special`, `markup.link` → `link_uri`, `*.builtin` → 앞 이름, `@markup`(글 내용)·`@error` 캡처는 뺌(글자색 그대로).
- 시험 `component/tests/lumi_xml_lang.rs`(새 파일, 4): XML 선언·태그(여는·닫는)·속성 이름·값·주석·CDATA·엔티티 색, 글 내용은 칠하지 않음, 깨진 XML 도 앞부분은 색, DTD 키워드, 빈 글. (포크 작업 공간에서 `cargo test -p gpui-component --features tree-sitter-xml --test lumi_xml_lang` — 포크 `Cargo.lock` 바뀐 것은 되돌림.)

## 2026-11-02: XML 안 SQL 색(MyBatis 매퍼 문장 본문, SQLStudio 파일 형식별 편집기)
- `component/src/highlighter/languages/xml/injections.scm`(새 파일): 루트가 `<mapper>`(접두어 없음)인 문서에서 그 바로 아래 `<select>`·`<insert>`·`<update>`·`<delete>`·`<sql>`과 그 안 바로 아래 `<selectKey>`의 `content` 를 SQL 주입(`injection.host-style "embedded"`). 문장 하나 = SQL 트리 하나(비결합, 기존 `MAX_NON_COMBINED_INJECTION_PARSES` 512 안).
- `component/src/highlighter/languages.rs`: XML 의 주입 쿼리로 위 파일(`include_str!`), `injection_languages` 에 `Xml => sql`(기능 `tree-sitter-sql` 일 때). 머리 표시 갱신.
- `component/src/highlighter/highlighter.rs`(머리 표시 갱신): 주입 속성 셋을 더함 — ① `injection.descendants "CharData CData"`: 잡은 노드 대신 그 아래(깊이 무관) 그 종류 노드들의 범위(`<if>`·`<where>`·`<foreach>` 안 글도 같은 문장, 태그는 빠짐). 다른 매치의 뿌리 노드인 하위 나무는 건너뜀(`<insert>` 안 `<selectKey>`) — 이를 위해 매치를 먼저 모은 뒤 처리(`CollectedMatch`). ② `injection.placeholder` 가 종류 여러 개(공백 구분)를 받음(`EntityRef CharRef` → `&` 한 바이트, JS `template_substitution` 그대로). 한 바이트 자리표(`$`·`&`, `is_placeholder_byte`)는 바탕 스타일을 깔지 않고 **주입 문법도 칠하지 않음**(`&lt;` 전체가 XML 상수 색 유지). ③ `injection.brace-placeholders "#$"`: 범위 안 `#{…}`·`${…}`를 `{` 뒤 앞 이름(`[A-Za-z0-9_.]` 줄)만 남김(`#{id, jdbcType=VARCHAR}` → `id`, 이름 없으면 빠짐) → SQL 이 값 자리로 읽어 문장이 끊기지 않음. `{` 없는 조각은 덩어리 검사로 건너뛰고, 점 위치는 앞으로만 셈(처음 구현의 조각마다 처음부터 세기가 매퍼 입력 한 번 128 → 22 ms 로 줄어든 원인).
- 시험 `component/tests/lumi_xml_sql.rs`(새 파일, 5 + 무시 1): 문장 키워드·`<if>` 안·CDATA 안·`<selectKey>`, 태그·속성·주석·`resultMap`·`&lt;` 는 XML 색, `#{…}`/`${…}` 뒤 문장 이어짐·감싸개는 SQL 아님, 루트가 mapper 가 아니거나 중첩 mapper·접두어 요소는 SQL 아님, 한글 주석·편집 뒤 = 새로 읽기. 무시 시험 `real_mappers_and_timing`(`D:\temp\dao`, 없으면 SKIP). `lumi_xml_lang.rs` 매퍼 CDATA 기대값을 SQL 키워드로(매퍼 밖 CDATA 는 그대로 `text`). (`--features tree-sitter-xml,tree-sitter-sql,tree-sitter-javascript`, 포크 `Cargo.lock` 되돌림.)

## 2026-11-02: Pro*C `EXEC SQL` 안 SQL 색(SQLStudio Pro*C 글 문서)
- C 문법은 원래 있던 `tree-sitter-c` 기능을 앱이 켠다(`Cargo.toml` gpui-kit 기능, 잠금 새 항목 `tree-sitter-c` 0.24.2 하나, cc 1.2.67 그대로).
- `EXEC SQL … ;`는 C 문법이 읽지 못해 쿼리로 잡을 수 없으므로 **글을 훑어** 구간을 찾는다: 새 파일 `component/src/highlighter/lumi_exec_sql.rs`
  (C 주석·문자열·문자 리터럴·전처리기 줄 건너뜀, `EXEC SQL` 뒤 SQL 글·주석 밖 `;`까지, `EXECUTE BEGIN|DECLARE … END-EXEC`, `DECLARE c CURSOR FOR` 는 그 질의부터,
  호스트 변수 `:a`·`:rec.f`·`:a:ind`·`INDICATOR :ind`·`[i]`는 이름만 읽게 쪼갬).
- 새 주입 속성 `injection.exec-sql`(`highlighter.rs` `compute_injection_layers`): 잡은 노드 글 안의 문장마다 SQL 층 하나(비결합, 기존 상한 512·20ms 그대로,
  `injection.host-style "embedded"`). 새 파일 `languages/c/injections.scm` = `(translation_unit) @injection.content` + 이 속성.
  `languages.rs`는 `tree-sitter-c`+`tree-sitter-sql`일 때 C 에 이 주입·주입 언어 `sql`을 단다(`EXEC` 가 없는 C 파일은 훑기만 하고 층 없음). `highlighter/mod.rs`에 모듈 등록.
- 시험 `component/tests/lumi_proc_sql.rs`(새 파일, 4 + 무시 1): 문장 키워드·문자열·커서 SELECT·PL/SQL 안 UPDATE 는 SQL 색, C 키워드·타입·함수와 주석·문자열·`#define` 안
  `EXEC SQL`은 C 그대로, 그냥 C 는 SQL 층 없음, 편집 뒤 = 새로 읽기. 무시 시험 `real_proc_files_and_timing`(`D:\temp\*.pc`, 없으면 SKIP: 3개 각 35~41ms, DML 6개 모두 keyword 색).
  (`--features tree-sitter-c,tree-sitter-sql[,tree-sitter-xml,tree-sitter-javascript]`, 포크 `Cargo.lock` 되돌림.)

## 2026-11-02: Markdown 색·미리 보기(SQLStudio `.md` 글 문서)
- Markdown 문법은 원래 있던 `tree-sitter-markdown` 기능을 앱이 켠다(`Cargo.toml` gpui-kit 기능, 잠금 새 항목 `tree-sitter-md` 0.5.3 하나 — MIT, 로컬 캐시에서
  오프라인으로 잠금, cc 1.2.67 그대로). 포크 코드 수정 없음(`languages/markdown*` 쿼리 그대로).
- `component/src/text/compat.rs`: 컴포넌트 `TextView::image_source(resolver)` — base `TextView::image_source`를 그대로 전달하는 빌더 한 개(미리 보기가 그림 주소를
  로컬 파일·빈 자원으로 바꿔 네트워크로 읽지 않게). 머리 표시.

## 2026-11-03: Markdown 코드 블록 언어별 색(SQLStudio `.md` 편집기, docs/24 'Markdown 코드 블록 언어별 색')
- 동적 주입(`(info_string (language) @injection.language)`)은 원래 동작했다. 빠진 것은 이름 맞추기 — 새 파일 `component/src/highlighter/lumi_fence_lang.rs`
  `fence_language`(대소문자 무시, `{.sql}`·`sql,ignore`·`sql title=…` 꼴은 첫 낱말, `SQL`·`pgsql`·`tsql`·`plsql`·`mysql`·`sqlite`… → `sql`, `js`·`jsx`·`mjs` → `javascript`,
  `jsonc`·`jsonl` → `json`, `sh`·`shell` → `bash`, `yml` → `yaml` 등. 근사 없음: `ts`·`html` 은 그대로). `highlighter/mod.rs` 모듈 등록.
- `component/src/highlighter/highlighter.rs`(머리 표시): 캡처한 `@injection.language`만 `fence_language`를 거침. 층마다 `edited` 표시 — `edit_injection_layers`가 편집이
  닿거나 붙은 층만 표시하고, `compute_injection_layers`는 범위가 같고 표시 없는 비결합 층의 (옮겨진) 트리를 다시 파싱하지 않고 그대로 씀(코드 블록 200개 문서에서
  입력 한 번 +11~13 ms → 차이 없음, 디버그 측정).
- `languages/markdown/injections.scm`(머리 표시): 코드 블록 층에 `injection.host-style "embedded"`(문법이 안 칠한 낱말 = 편집기 글자색).
- 시험 `component/tests/lumi_md_fence.rs`(새 파일, 6 + 무시 측정 1). 기존 `lumi_js_sql`·`lumi_xml_sql`·`lumi_proc_sql`·`lumi_xml_lang`·`integration` 그대로 통과.
  (`--features tree-sitter-sql,tree-sitter-markdown,tree-sitter-javascript[,tree-sitter-xml,tree-sitter-c]`.)
## 2026-11-03: 할 일 상자 누르기(MDStudio 미리보기 체크 상자 토글, 묶음 F)
- `base/src/text/lumi_task_toggle.rs`(새 파일): `TaskToggleFn`(항목 원문 시작 바이트, 누르기 전 체크 여부)·`MarkdownExtensions::on_task_toggle`·`clickable`(처리기가 있고 원문 자리를 알면 상자를 `id`·손가락 커서·누르기로 감쌈, 누름은 글 선택으로 넘기지 않음). 처리기는 그리기 전용이라 다시 파싱하지 않는다.
- `base/src/text/markdown_ext.rs`(머리 표시): `MarkdownExtensions` 에 `pub(crate) task_toggle` 칸 하나.
- `base/src/text/node.rs`(머리 표시): `render_list_item_row` 에 `toggle: (&MarkdownExtensions, Option<usize>)` 인자, 할 일 상자를 `lumi_task_toggle::clickable` 로 감쌈, `ListItem` 의 `span` 을 읽어 두 호출처에 넘김.
- `base/src/text/mod.rs`(머리 표시): 모듈 등록·`TaskToggleFn` 공개.

## 2026-11-03: 고정 스크롤(sticky scroll, SQLStudio — docs/24 '짝 괄호·블록 주석·선택 확장' 끝)
- `base/src/input/editor/sticky_scroll.rs`(새 파일): `StickyRange { line, end_line }`·`StickyProvider = Arc<dyn Fn(&str) -> Vec<StickyRange> + Send + Sync>`·`StickyStats`(시험용)·`STICKY_MAX_LINES`(3). `EditorState::set_sticky_provider`·`set_sticky_scroll`(기본 끔, 코드 편집기 여러 줄만)·`sticky_ranges`·`sticky_stats`. 문서 판이 바뀌면 64 KiB 이하는 그 프레임, 넘으면 120 ms 뒤 백그라운드에서 다시 계산. 줄 고르기 `pick_sticky`(띠 줄 n 아래 줄을 감싸며 앞 줄 범위 안의 가장 바깥 범위, 편집기 높이 1/4 상한), 범위 끝 줄이 닿으면 위로 밀어냄. 그리기: 불투명 띠(거터 + 머리 줄 번호, 글 영역 + 구문 색 머리 줄, 가로 스크롤 따라감·글 영역으로 자름, 아래 1px 선), 줄마다 `BlockMouseExceptScroll` 맞힘 자리·손가락 커서, 누르면 머리 줄 첫 글자로 캐럿·초점. 캐럿 드러내기 여백 `sticky_margin_for`.
- `base/src/input/base/element.rs`(머리 표시): prepaint 앞 `refresh_sticky`, `layout_cursors` 위쪽 여백에 띠 줄 수, 렌즈 다음 `layout_sticky`(맞힘 자리를 렌즈·접기·거터 단추보다 나중에), paint 끝(거터 표식 뒤) `paint_sticky`, 띠 사각형을 `lens_rects`에 더해 호버·진단 카드 막기.
- `base/src/input/base/state.rs`(머리 표시): `sticky` 칸, `scroll_to_with_padding` 위로 굴리기 여백에 띠 줄 수.
- `base/src/input/mod.rs`·`component/src/input/mod.rs`(머리 표시): 모듈 등록·공개.
- 시험: 단위 2(`sticky_scroll.rs`), 통합 `component/tests/lumi_sticky_scroll.rs`(새 파일, 5): 기본 끔·중첩 3줄·거터 덮음, 실제 마우스 누르기 = 머리 줄로(띠 밑 글에 캐럿 안 놓임), 캐럿 드러내기 여백, 밀어내기, 편집 따라 다시 계산.

## 2026-11-03: 편집기 매크로 녹화·재생 고리(SQLStudio 편집 > 매크로, docs/24 '편집기 매크로')
- `base/src/input/base/macro_hooks.rs`(새 파일): `TextInputObserver = Rc<dyn Fn(&str)>`·`set_text_input_observer`(사용자가 친 글 — 키 글자·확정 조합 글 — 을 플랫폼이 준 그대로 알림, 조용한 바꾸기·기록 되감기·조합 중 글 제외)·`has_text_input_observer`·`begin_undo_group`/`end_undo_group`(여러 편집을 실행 취소 한 번으로, 편집이 여는 묶음과 겹침)·`type_text`(재생: 친 것과 같은 길).
- `base/src/input/base/state.rs`(머리 표시): `text_input_observer` 칸, `replace_text_in_range` 입구(편집 가능 검사 뒤)와 `unmark_text`(조합 글이 남은 채 끝날 때)에서 `notify_text_input`.
- `base/src/input/mod.rs`·`component/src/input/mod.rs`(머리 표시): 모듈 등록·`TextInputObserver` 공개. 관찰자가 없으면 예전 그대로.

## 2026-11-03: 위키링크 표시·편집기 모양(MDStudio 묶음 N)
- `base/src/text/lumi_wiki_links.rs`(새 파일): `MarkdownExtensions::wiki_links()`(파서 설정 — 다시 파싱 판정 `has_same_parser_configuration` 에 들어감)·`wiki_spans`·`WIKI_SCHEME`(`lumi-wiki:`). 켜면 글 노드(`Node::Text`) 안 `[[대상|별칭]]` 범위에 **링크 표시만** 단다(글자·원문 자리 짝·줄 배치 그대로, 인라인 개체 아님). 누르면 보통 링크처럼 `on_link_click` 이 `lumi-wiki:대상` 을 받는다. 단위 시험 1.
- `base/src/text/format/markdown.rs`(머리 표시): `Node::Text` 갈래에서 켜져 있고 `[[` 가 있으면 `InlineNode::marks(wiki_marks)`.
- `base/src/text/markdown_ext.rs`(머리 표시): `pub(crate) wiki_links` 칸 하나 + 파서 설정 비교에 한 줄.
- `base/src/text/mod.rs`(머리 표시): 모듈 등록·`WIKI_SCHEME`·`wiki_spans` 공개.
- `base/src/input/editor/lumi_editor_look.rs`(새 파일): `EditorState::set_margin_guide(Option<usize>)`(오른쪽 안내선 = 공백 한 칸 폭 × N, 세로 1px)·`set_active_line_highlight(bool)`(현재 줄 배경 끄기)·`set_search_match_color(Option<Hsla>)`(찾기 일치 색)·`clear_lumi_look`. 상태 구조체를 건드리지 않으려고 엔터티 ID 열쇠 전역 표에 둔다. 단위 시험 1.
- `base/src/input/base/element.rs`(머리 표시): paint 에서 현재 줄 색 거르기·들여쓰기 안내선 뒤 오른쪽 안내선·찾기 일치 색 바꾸기(세 곳).
- `base/src/input/mod.rs`(머리 표시): 모듈 등록.

## 2026-11-04: 글 영역 기하 읽기·표기 감추기(MDStudio 5-B: 눈금자·실시간 미리보기 표기 감추기)
- `base/src/input/base/text_geometry.rs`(새 파일): `EditorState::text_geometry() -> Option<TextGeometry>`(마지막 그린 프레임의 보이는 칸·거터 폭·거터 오른쪽 x·글 0칸 x(가로 스크롤 반영)·`scroll_x`·글자 칸 폭(공백 한 칸)·줄 높이·캐럿 x·선택 양끝 x). 캐럿·선택 x 는 보이는 줄이면 배치에서 그대로(줄 바꿈 대응), 아니면 표시 칸 × 칸 폭. 앱 눈금자가 편집기 **뒤에** 그려 같은 프레임 값을 읽는다. 상태 구조체 수정 없음.
- `base/src/input/editor/conceal.rs`(새 파일): `set_concealed_ranges(Vec<Range>)`·`concealed_ranges`·`effective_concealed_ranges` — **표시만** 하는 폭 0 바이트 범위(기록·변경 사건·값 그대로). 레이아웃 때 지금 선택(여러 캐럿·열 블록 행·여러 줄 선택·IME 조합)이 닿은 줄의 범위를 빼고(같은 프레임에 드러남), 남은 것을 폭 0 인라인 측정값으로 랩 층에 넘긴다(`set_inline_metrics` — 토큰과 같은 길, 줄 바꿈이 맞음). 감춘 범위가 있는 줄만 인라인 토큰과 같은 조각 배치(`InputLine::inline`: 글 조각은 강조 줄·배경 조각·글자 경계 맞춤 그대로, 감춘 곳은 빈 조각), 나머지 줄은 예전 그대로. 편집을 따라감(랩 층 `adjust_inline_metrics` 와 같은 규칙: 닿으면 버림·뒤는 밈). 한 줄 입력·가림 입력·인라인 토큰이 보일 때는 하지 않는다. 범위를 안 주면 예전과 같다.
- `base/src/input/editor/display_map/display_map.rs`(머리 표시): `concealed` 칸 하나, `on_text_changed` 에서 따라가기 한 줄.
- `base/src/input/base/element.rs`(머리 표시): `measure_tokens` 머리에서 감출 범위 맞추기(쉴 때는 읽기만), 토큰이 사라질 때 빈 측정값 뒤 다시 맞추기, `layout_lines` 줄 고리에서 감춘 줄은 `conceal::layout_line`, `split_runs_by_bg_segments` 를 `pub(super)`.
- `base/src/input/base/state.rs`(머리 표시): 시험 모듈 연결(`conceal_tests.rs`).
- `base/src/input/mod.rs`·`component/src/input/mod.rs`(머리 표시): 모듈 등록·`TextGeometry` 공개.
- 시험: 단위 3(`conceal.rs`), 창 7(`base/conceal_tests.rs`: 캐럿 줄 밖만 폭 0·캐럿 옮기면 같은 프레임에 드러남, 여러 캐럿·여러 줄 선택, 편집 따라가기·실행 취소·기록 없음, 캐럿 줄 IME 조합, 감춘 줄 마우스 누르기 → 원문 자리, 줄 바꿈, 글 영역 기하). gpui-base 전체 1,460 통과.

## 2026-11-04: 편집기 블록(덧그림·줄 아래 빈 칸)·줄 끝 글(MDStudio 실시간 미리보기 표·수식·그림·제목, 블레임)
- `base/src/input/editor/blocks.rs`(새 파일): `EditorBlock`(덮는 줄 `lines`·아래 빈 칸 `rows_below`·`cover`·`id`), `BlockRenderer`·`BlockContext`, `EditorState::set_blocks`·`blocks`·`set_block_renderer`·`visible_blocks`(시험). **빈 칸은 코드 렌즈 줄과 같은 방식** — 편집기 한 줄 높이 시각 행을 마지막 덮는 줄 아래(다음 줄 위)에 끼운다(`RowGaps`: 렌즈 줄과 블록 빈 칸을 한 표로, 같은 닻은 더함, 문서 끝 닻 허용). 표시 행 API·캐럿 이동·접기·열 블록·여러 캐럿·찾기·실행 취소는 블록을 모른다. **덧그림**: 선택(여러 캐럿·열 블록 각 행·여러 줄 선택·IME 조합 — `conceal.rs` `selection_lines`)이 덮는 줄에 닿지 않으면 덮는 줄 + 빈 칸 전체를 불투명 바탕으로 덮어 그리고, 닿으면 같은 프레임에 원문이 보이고 그리기는 빈 칸에만. 덧그림 누르기 = 그 줄 처음에 캐럿(빈 칸은 마지막 줄 끝), 휠은 편집기로, 위에서는 호버 카드 막음. 편집은 첫·마지막 줄을 북마크 규칙으로 옮긴다(줄 안 편집에 빈 칸이 사라지지 않음). 덮는 줄이 숨으면 블록도 숨는다. **블록이 없으면 세로 좌표는 예전 렌즈 경로 그대로**. 줄 높이는 한 줄 단위로만 커진다.
- `base/src/input/editor/line_end_text.rs`(새 파일): `LineEndText`(줄·글·색), `EditorState::set_line_end_texts`·`line_end_texts`. 줄(소프트 줄 바꿈이면 마지막 행) 마지막 글자 뒤 공백 3칸 자리에 편집기 글꼴 0.92배로 그린다, 배치·가로 스크롤 길이에 들어가지 않음, 왼쪽 정렬만, 편집을 따라감, 블록 덧그림 아래에 그린다.
- `base/src/input/editor/code_lens.rs`(우리 파일, 머리 표시): 렌즈 판(`rev`), 블록이 있으면 `code_lens_row_count`·`visual_row_for_display_row`·`resolve_visual_row`가 `RowGaps`를 쓴다(없으면 예전 그대로).
- `base/src/input/base/layout.rs`(머리 표시): `build_line_tops`가 줄 위 끼운 줄 수(`gap_rows`)만큼 내린다(렌즈만이면 예전과 같은 값).
- `base/src/input/base/element.rs`(머리 표시): `build_line_tops` 호출, prepaint 에서 블록 요소(`prepaint_blocks`)·줄 끝 글 모양 잡기, paint 에서 줄 끝 글(글 뒤)·블록(렌즈 뒤, 거터 바탕 앞), 블록 사각형을 `lens_rects`에 더함.
- `base/src/input/base/state.rs`(머리 표시): `painted_blocks` 칸(시험). `editor/display_map/display_map.rs`(머리 표시): `blocks`·`line_end_texts` 칸, `adjust_folds_for_edit`에서 따라가기 두 줄. `editor/conceal.rs`: `selection_lines` 를 `pub(crate)`. `mod.rs`(머리 표시): 모듈 등록·공개.
- 뒤이어 `EditorState::has_block_renderer` 추가(앱이 처리기를 한 번만 건다).
- 시험: 단위 4(`blocks.rs` 행 표·렌즈 표와 같음·편집 따라가기, `line_end_text.rs`), 창 5(`blocks_tests.rs`: 빈 칸만큼 내려감·위아래 이동은 건너뜀·끄면 예전 자리, 선택이 닿으면 같은 프레임 드러남·여러 줄 선택, 덧그림 누르기 → 그 줄, 편집·실행 취소·렌즈와 같은 닻·문서 끝, 범위 밖 블록 숨김). gpui-base 전체 1,469 통과.

## 2026-11-04: 줄마다 다른 높이 — 화소 누적 높이 표(MDStudio 8차 E ①②)
- `base/src/input/editor/row_heights.rs`(새 파일): 소수 높이 표 `FracRows`(표시 행별 "더 높은 양"·"아래 빈 칸", 줄 높이 단위 실수, 앞 합 이분 탐색) + `DisplayMap::y_for_display_row`·`y_for_buffer_line`·`y_units_for_display_row`·`row_height_units`·`extra_row_units`·`display_row_at_y`(위치 → 행, 표시 행 위 이분 탐색)·`row_scale_for_buffer_line`·`has_fractional_rows`, `InputBaseState::page_rows`(PageUp/Down 한 화면 높이만큼). 세로 위치 = `줄 높이 × (시각 행 + 앞 행들 소수 높이 합)` — 정수 시각 행(렌즈·블록 빈 칸 줄)은 그대로라 미니맵·눈금은 예전 값. **소수 높이가 하나도 없으면 모든 함수가 예전 값과 같고 element.rs 는 예전 갈래를 탄다**(SQLStudio 코드 렌즈·열 블록·분할 불변).
- `base/src/input/editor/blocks.rs`(우리 파일): `EditorBlock` 에 `text_scale_milli`·`extra_below_milli`(`with_text_scale`·`with_extra_below`·`text_scale()`·`extra_below()`), 소수 표 기억 `fracs`, 덧그림 자리(`cover_top`·`cover_bottom`·빈 칸 높이)·누르기 행 계산·`set_blocks` 스크롤 보정이 소수 높이를 셈.
- `base/src/input/editor/display_map/text_wrapper.rs`(머리 표시): `LineLayout::row_scale`·`row_height` — 그 줄 행 높이 = 줄 높이 × 배율(`size`·`paint`·`paint_background`·`position_for_index`·`wrapped_line_at`). 배율 1 이면 예전과 같다.
- `base/src/input/base/element.rs`(머리 표시): `layout_lines` 가 블록이 건 배율로 그 줄을 `글자 크기 × 배율` 로 모양 잡음(표기 감추기 줄도) → 캐럿 x·선택·IME·마우스 맞힘이 큰 글씨와 맞음(캐럿이 그 줄에 있어도), 캐럿 높이·선택 모서리·줄 번호·현재 줄 바탕이 줄 행 높이, 보이는 범위·내용 높이·줄 위쪽 y 표·캐럿 y 가 화소 누적 표(`fractional` 갈래).
- `base/src/input/base/layout.rs`(머리 표시): `build_line_tops_from`(표시 지도 y 로 줄 위쪽 y 표)·`row_height_of`, `build_line_tops` 누적이 줄 행 높이.
- `base/src/input/base/state.rs`(머리 표시): 캐럿 드러내기 y 가 화소 누적, 아래로 굴릴 때 배율로 더 높은 양까지. `base/src/input/base/movement.rs`(머리 표시): PageUp/Down 이 `page_rows`. `mod.rs`(머리 표시): 모듈 등록.
- 한계: 소프트 줄 바꿈 끊는 자리는 기본 글자 크기로 정한다(배율 줄이 넘치면 오른쪽으로 삐져나감 — 앱은 짧은 제목에만 건다), 미니맵·스크롤바 진단 눈금은 한 줄 단위 근사, IME 후보 창 위치 높이는 기본 줄 높이.
- 시험: 단위 1·창 3(`row_heights_tests.rs`: 반 줄·1.5배 높이만큼 내려감·위치 → 행·끄면 예전 자리 / 배율 2 줄의 캐럿 x 가 큰 글씨 끝·캐럿 높이·가운데 누르기·다음 줄 누르기·아래 이동 / 200줄 PageDown 행 수·끝 캐럿 드러내기·마지막 줄 보임). gpui-base 전체 1,473 통과.

## 2026-11-04: 줄 안 덧그림 칸(MDStudio 8차 E ④ 문장 속 수식)
- `base/src/input/editor/conceal.rs`(우리 파일, 머리 표시): `InlineBox { range, width_milli, id }`·`InlineBoxRenderer`, `EditorState::set_inline_boxes`·`inline_boxes`·`effective_inline_boxes`·`set_inline_box_renderer`·`has_inline_box_renderer`. 표기 감추기와 **같은 길**에 폭만 더한 것: 선택이 닿지 않은 줄의 범위를 그 폭의 빈 조각으로 배치하고(`layout_line`) 랩 층에도 그 폭을 넘긴다(`set_inline_metrics` — 줄 바꿈이 맞음), 선택이 닿은 줄은 같은 프레임에 원문, 편집을 따라감(닿으면 버림·뒤는 밈), 칸과 겹치는 감추기 범위는 뺀다. `prepaint_inline_boxes`가 보이는 칸마다 앱 그리기를 칸 자리(글 x·줄 위쪽 y, 크기 = 폭 × 그 줄 행 높이)에 prepaint — 마우스는 받지 않아 누르기는 그 줄로(캐럿이 범위 가장자리 → 원문). 칸이 없으면 예전과 같다.
- `base/src/input/base/element.rs`(머리 표시): prepaint 에서 `prepaint_inline_boxes`, paint 에서 줄 끝 글 뒤·블록 앞에 그림, `PrepaintState.inline_boxes`. `mod.rs`(머리 표시): `InlineBox`·`InlineBoxRenderer` 공개.
- 시험: 창 1(`editor/inline_box_tests.rs`: 칸 폭만큼 비고 그리기가 자리·크기를 받음, 칸 뒤 누르기 = 범위 끝, 캐럿 줄 원문 = 칸 없을 때 x, 앞 편집은 칸을 밀고 닿는 편집은 버림). gpui-base 전체 1,474 통과.

## 2026-11-04: 배율 줄 소프트 줄 바꿈·미니맵·눈금·IME 높이가 화소 누적 높이를 따름(MDStudio 9차 H)
- `editor/display_map/text_wrapper.rs`(머리 표시): `line_scales`(버퍼 줄별 글자 배율) — 그 줄은 `너비 ÷ 배율`로 끊는다(글자 폭이 배율에 비례해 기본 크기로 잰 끊기가 큰 글씨 화면 폭과 같다). `set_line_scales`(배율이 달라진 줄만 다시 끊음)·`replace_line_scales`(편집 뒤 표만). `wrap_map.rs`(머리 표시) 넘기기, `display_map.rs`(머리 표시) `sync_line_scales` + 편집 때 옮겨진 블록 자리로 표 바꿈, `blocks.rs`(머리 표시) `set_blocks` 가 `sync_line_scales`.
- `editor/row_heights.rs`(우리 파일): `line_scales_from_blocks`·`tick_center_units`(눈금 가운데 세로 위치, 소수 높이가 없으면 예전 `시각 행 + 0.5`). 8차 E 한계 줄(배율 줄 넘침) 지움.
- `editor/minimap.rs`(머리 표시): `total_units`·`row_y_units`·`unit_window` — 줄마다 다른 높이면 행 자리·높이·진단 표식을 세로 위치 표로(아니면 예전 경로 그대로).
- `editor/diagnostic_marks.rs`(머리 표시): `TickGeometry::y_units`, `scrollbar_ticks` 가 세로 위치(f32)를 받음. `base/element.rs`(머리 표시): 진단·북마크 눈금이 `tick_center_units`.
- `base/state.rs`(머리 표시): IME `bounds_for_range` 높이 = 조합 시작 줄 행 높이(글자 배율 줄은 더 높다).
- 시험: 창 2(`editor/row_heights_wrap_tests.rs`: 2배 줄 꺾임 수·행 폭 ≤ 칸·편집으로 밀려도 그대로·배율 지우면 예전, 눈금 가운데·IME 높이). gpui-base 전체 1,476 통과.

## 2026-11-04: 미러 칸을 다른 창에(MDStudio 9차 G 편집기째 새 창으로)
- `base/src/input/base/mirror.rs`(우리 파일, 머리 표시): `SplitLink.peer_window`·`EditorState::set_split_peer_window(Option<AnyWindowHandle>)`·`on_peer`(상대 칸 작업 — 미러 편집·둘째 칸 되돌리기 넘김·어긋남 복구 — 을 상대 칸이 다른 창이면 `AnyWindowHandle::update` 로 그 창 안에서, 같은 창이면 예전처럼 부르는 쪽 창으로). 창을 정하지 않으면 예전과 같다. 다른 파일 수정 없음.
- 시험: `mirror_tests.rs`(우리 파일) 창 둘 1(`panes_in_two_windows_mirror_edits_and_share_history`: 두 창 양방향 미러, 둘째 창 되돌리기 = 주 칸 기록). mirror 시험 13 통과.

## 2026-11-04: 배치 부품 최종 위치를 장치 픽셀 격자에 맞춤(대화상자 상단 흔들림)
- `base/src/positioner.rs`(머리 표시): `prepaint` 가 오프셋을 논리 픽셀 정수로 반올림(`offset.round()`)하던 것을, **최종 위치(`position.bounds.origin`)를 장치 픽셀 격자에 맞춘 값**에서 요소 자체 위치를 뺀 오프셋으로 바꿈. 예전에는 최종 위치의 소수 부분이 요소 자체 위치(내용 높이에 따라 소수)를 따라가 배율 1.25·1.5 에서 대화상자 상단이 내용(데이터 소스 대화상자의 드라이버)마다 장치 픽셀 1개씩 위아래로 흔들렸다. 모든 Positioner 사용처(대화상자·팝업·메뉴·툴팁)가 같은 격자에 놓인다.
- 시험: 앱 UI `dialog_top_stays_put_when_the_driver_changes`(배율 1·1.25·1.5·2 × 창 높이 560·700·1000, 고치기 전 배율 1.25 에서 0.8px 차이로 실패 확인). 포크 `Positioner` 단위 시험과 MDStudio 시험은 디스크 부족으로 못 돌림.

## 2026-11-04: 찾기 「지금 일치」 색(MDStudio 15차 `findCurrentColor`)
- `base/src/input/editor/lumi_editor_look.rs`(우리 파일): `Look.search_current_color`, `EditorState::set_search_current_color(Option<Hsla>)`(기본 `None`).
- `base/src/input/base/element.rs`: 찾기에서 고른 일치 하나를 그 색으로 칠한다(없으면 예전처럼 선택색). 다른 앱은 동작 그대로.

## 2026-11-05: 지연 닫기 초점 되돌리기를 초점이 옮겨졌으면 하지 않음(docs/72 15절)
- `component/src/root.rs`(머리 표시): `defer_close_dialog`가 닫기 애니메이션(250ms) 뒤 이전 초점으로 되돌리던 것을, **닫을 때의 초점과 지금 초점이 다르면(그사이 다른 곳이 초점을 가져갔으면) 하지 않음**으로 바꿈. 초점이 그대로이거나 없으면 예전처럼 되돌린다. 예전에는 파괴 확인을 닫은 뒤 아래 대화상자가 250ms 안에 다음 단계로 넘어가 새 칸에 초점을 두면(FTS 위저드: 작은 테이블은 만들기가 바로 끝나 끝 화면 검색어 칸) 되돌리기가 그 초점을 그려지지 않는 옛 칸으로 빼앗아 Enter 가 대화상자에 닿지 않았다.
- 시험: 앱 UI `fts_schema_doc::fts_wizard_done_enter_after_settle`(고치기 전 실패 확인), 기존 `fts_wizard_creates_index_and_opens_examples`(확인 취소 뒤 이름 칸으로 되돌림)·대화상자 규칙 시험 통과.

## 2026-11-05: 대화상자 제목 줄 끌기 이동
- `component/src/dialog/drag.rs`(새 파일): 제목(`DialogTitle`)을 누르고 끌면 그 대화상자의 위치만 바뀐다. 상태는 층(`layer_ix`)별 앱 전역(`RenderOnce` 라 위치를 거기 둘 수 없다), 같은 층에 다른 대화상자가 열리면(초점 핸들이 다르면) 기본 위치로(위치 기억 없음). 위치는 창 안(가로 전체·세로는 제목 줄 한 줄이 보이는 곳까지)으로 제한.
- `component/src/dialog/dialog.rs`(머리 표시): 기본 위치 점(`Positioner::corner`)에 끈 만큼을 더한다. 창 전체를 덮는 바깥 층과 대화상자 면(면이 가려서 바깥 층이 못 받는 구간)이 마우스 이동·떼기를 받는다. 크기·키 문맥·입장 애니메이션·모달 차단은 그대로. `motion` 토큰을 복사해 `cx` 빌림 충돌을 피함.
- `component/src/dialog/title.rs`(머리 표시): 제목을 감싸는 `div`가 왼쪽 마우스 누르기로 끌기를 시작하고 전파를 멈춘다(제목 글자 선택·바깥 누르기 처리로 번지지 않음). 제목 안 단추·입력은 자기 누르기를 먼저 처리하고, 닫기 ×는 제목 줄 밖(절대 위치)이다.
- 시험: 앱 UI `dialog_drag`(실제 마우스 사건: 끌기 이동·본문 단추 위 끌기는 안 움직임·창 밖 한계·Esc 닫기·다시 열면 기본 위치. 고치기 전 이동 단정 실패 확인). 포크 라이브러리 단위 시험은 워크스페이스 멤버가 아니라 돌리지 않는다.

## 2026-11-05: 작은 단추(칩 모양) 글자 세로 보정
- `component/src/button/button.rs`(머리 표시 없음, 한 곳): `Size::XSmall`·`Size::Small` 단추의 `label` 글자 줄에 `relative().top(-1px)`. 이 UI 글꼴은 글자 그림이 줄 상자 안에서 1px 아래로 앉아(22px 단추에서 한글 그림 중심이 단추 중심보다 1px, 숫자는 1.5px 아래 — 실제 화면 캡처로 잼) 칩 글자가 아래로 치우쳐 보였다. 칩(`lumi_shell::chrome::chip`)은 앱 쪽에서 `layout::text_lift`로 같은 보정.

## 2026-11-06: 감춘 표기 드러내기 그룹(MDStudio 실시간 미리보기 2단계, 원본 `MdLiveReveal`)
- `base/src/input/editor/conceal_reveal.rs`(새 파일): `ConcealReveal { Lines(기본), Groups }`·`set_conceal_reveal`·`set_concealed_ranges_grouped(Vec<(범위, 그룹)>)`·`concealed_groups`. `Groups` 모드는 캐럿·선택·IME 조합이 범위의 **그룹**(양 끝 포함)에 닿을 때만 드러낸다(같은 줄의 다른 표기는 감춘 채). 줄 처음에서 끝난 선택은 그 줄 그룹에 닿지 않는다. 읽기 전용 편집기는 아무것도 드러내지 않는다(덮은 블록 포함). 그룹은 편집을 따라 밀리거나 늘어난다. 맞닿은 범위는 그룹이 다를 수 있어 따로 두고 랩에 넘길 때만 합친다. 부르지 않으면 예전과 같다(SQLStudio 등).
- `base/src/input/editor/conceal.rs`(머리 표시): `InlineBox.reveal: Option<Range>`(+`with_reveal`, 편집을 따라감), `Concealed.groups`·`reveal` 칸, `ranges`·`boxes` 를 `pub(crate)`, `sync_conceal_metrics` 가 그룹 모드면 `grouped_effective` 결과를 쓰고 줄 모드는 `line_effective`(예전 코드를 함수로 옮김), `set_concealed_ranges` 는 그룹을 비운다.
- `base/src/input/editor/blocks.rs`(머리 표시): 덮은 블록 드러내기 판정이 `block_reveal_lines`(그룹 모드 읽기 전용이면 없음).
- `base/src/input/mod.rs`(머리 표시): 모듈 연결·`ConcealReveal` 공개.
- 시험: `editor/conceal_reveal_tests.rs`(새 파일, 머리 없는 창 3: 닿은 그룹만·읽기 전용·덧그림 칸 그룹) + 단위 3(정규화·편집 따라가기·닿음 규칙).

## 2026-11-06: 누를 수 있는 줄 안 칸(MDStudio 실시간 미리보기 3단계, 할 일 상자 토글)
- `base/src/input/editor/inline_box_click.rs`(새 파일, bookmark_click.rs 와 같은 방식): `InlineBoxClick`·`InlineBoxClickHandler`·`set_inline_box_click_handler`·`clickable_inline_box_at`·`clickable_inline_box_bounds`. `with_click` 칸을 왼쪽 단추로 누르면(Alt 제외) 캐럿을 옮기지 않고 처리기를 편집기 갱신 뒤(`window.defer`)에 부른다. 처리기가 없거나 보통 칸이면 예전처럼 그 줄로 캐럿.
- `base/src/input/editor/conceal.rs`(머리 표시): `InlineBox.clickable`(+`with_click`), `Concealed.box_click`·`box_rects`(지난 프레임에 그린 누를 수 있는 칸의 창 자리 — `prepaint_inline_boxes` 가 기억), 누를 수 있는 칸 위 손가락 마우스.
- `base/src/input/base/state.rs`(머리 표시): `on_mouse_down` 에서 거터 북마크 칸 다음에 `handle_inline_box_press`(세 줄).
- `base/src/input/mod.rs`(머리 표시): 모듈 연결·`InlineBoxClick`·`InlineBoxClickHandler` 공개.
- 시험: `editor/inline_box_click_tests.rs`(새 파일, 실제 마우스 사건 1: 처리기 없음/있음·캐럿 그대로·Alt·보통 칸). gpui-base 전체 1,486 통과.

## 2026-11-06: 맞닿은 줄 안 칸 둘 다 두기(MDStudio 실시간 미리보기 4단계, 인용 `> ` 뒤 목록 표지)
- `base/src/input/editor/conceal.rs`(머리 표시): `set_inline_boxes` 가 범위를 합치는 `normalize_rope` 대신 칸마다 검사(`conceal_reveal::range_ok`)하고 겹치는 칸만 앞 것을 둔다. 예전에는 맞닿은 두 칸(`> ` + `-`)이 합쳐진 범위와 달라 둘 다 버려졌다. 인용 막대·알림 바탕·수평선은 포크 수정 없이 앱이 칸·`FillFullWidth`·블록으로 그린다.
- `base/src/input/editor/conceal_reveal.rs`: `range_ok` 를 `pub(crate)`.
- 시험: `conceal_reveal_tests.rs` 1(맞닿은 칸 둘 다·나란히·겹친 칸 버림). gpui-base 전체 1,487 통과.

## 2026-11-06: 액티브 라인 드러내기(MDStudio 실시간 미리보기 `[display] live_preview_reveal = "line"`)
- `base/src/input/editor/conceal_reveal.rs`(우리 파일, 머리 표시): `ConcealReveal::ActiveLines` — 선택·캐럿·IME 가 닿은 **줄**의 감춘 범위·줄 안 칸은 모두 원문(줄 모드와 같음), 그룹이 여러 줄인 범위(코드 블록 울타리)는 그룹에 닿으면 원문(블록 안 캐럿이면 두 울타리 다 — 원본 `CaretInFenceBlock`), 읽기 전용은 드러내지 않음(그룹 모드와 같음, 덮은 블록 포함). `groups_mode()` 는 `Lines` 가 아니면 참. 다른 모드 동작 그대로.
- 시험: `conceal_reveal_tests.rs` 1(`active_lines_reveal_the_caret_line_and_fenced_blocks`). gpui-base 전체 1,488 통과.

## 2026-11-06: 덮개 드러내기 줄(MDStudio 실시간 미리보기 코드 블록 상자)
- `base/src/input/editor/blocks.rs`(우리 파일, 머리 표시): `EditorBlock.reveal_lines: Option<Range<usize>>`(+`with_reveal_lines`) — 덮는 줄(`lines`)에 더해 이 줄들에 선택·캐럿이 닿아도 덮개를 드러낸다(코드 블록 여는 줄 덮개가 블록 안 캐럿에 드러나게, 원본 `CaretInFenceBlock`). 편집을 따라 첫·끝 줄을 북마크 규칙으로 옮긴다(끝 줄이 지워지면 `None`). 정하지 않으면 예전과 같다.
- 시험: `blocks_tests.rs` 1(`reveal_lines_open_the_cover_from_a_wider_range`). gpui-base 전체 1,489 통과. 줄 뒤 덧그리기 층(둥근 모서리·위아래 틈·안쪽 여백)은 만들지 않았다.
- `component/src/highlighter/input_adapter.rs`: 마크다운 접기 후보를 제목 구역·울타리 코드 블록·표·앞맺음 노드로 제한(`fold_kinds_for`) — 목록 항목·문단·인용마다 접기 단추가 붙던 문제. 다른 언어는 예전 규칙(3줄 이상 모든 노드).
- `base/src/input/base/{gutter_style,state,element}.rs`: `set_min_line_number_digits(Option<usize>)` — 줄 번호 자릿수 최소값 고정(기본 `None` = 예전 규칙). 줄 번호 칸 너비를 `+` 대신 `0`으로 재고(비례 글꼴에서 `+`가 숫자보다 훨씬 넓다) 번호를 번호 칸 오른쪽 끝에 맞춰 그린다. MDStudio 는 5로 고정해 문서를 읽거나 바꿔도 거터 너비가 변하지 않는다.

## 2026-11-06: 대화상자 캡션바·닫기 단추(실제 창처럼)
- `component/src/dialog/caption.rs`(새 파일): `DialogCaption`(높이 `TITLE_BAR_HEIGHT`, 바탕 테마 `title_bar`, 아래 선 `title_bar_border` 한 변, 제목 = `text_ui` 굵게·왼쪽·말줄임, 좌우 여백 UI×8/13 rem, 창 비활성이면 바탕을 `background` 쪽으로 0.7 섞고 글자 `muted_foreground` — 셸 메인 제목 표시줄과 같은 규칙, 줄 전체가 끌기 시작 영역) + `CaptionClose`(Windows 캡션 단추: `CAPTION_CLOSE_WIDTH` 46 × 캡션 높이, `WindowClose` 아이콘, 올림 `danger`/`danger_foreground`, 눌림 `danger_active`, 오른쪽 위 모서리 = 표면 반지름 − 1, `occlude`라 그 위 누르기는 끌기가 아님, `gpui_base::DialogClose` 로 `Cancel`, 접근성 이름 `Dialog.close`, 초점이면 `focus_style`).
- `component/src/dialog/dialog.rs`(머리 표시): 표면 = [캡션] + 캡션 아래 칸(`min_h_0`, 위·아래 패딩·틈·본문 스크롤·꼬리) + 닫기 단추(마지막 자식·절대 위치 — Tab 순서는 예전처럼 맨 끝). 표면 패딩·틈은 0(사용자 스타일 패딩은 `paddings`로, 틈은 캡션 아래 칸으로). `title` 은 본문이 아니라 캡션에. 캡션은 제목이나 닫기 단추가 있거나 경고 대화상자면 그리고, 둘 다 없는 일반 대화상자(명령 팔레트)는 예전처럼 없음. 예전 본문 오른쪽 위에 떠 있던 ghost × 제거.
- `component/src/dialog/alert_dialog.rs`(머리 표시): `title` → 캡션, 본문 머리에는 아이콘·설명만. 경고 대화상자 기본 × 없음은 그대로(`close_button(false)`).
- `component/src/dialog/mod.rs`(머리 표시): 모듈 연결, `CAPTION_CLOSE_WIDTH` 공개.
- `component/locales/ui.yml`(주석 표시)·`ko.yml`: `Dialog.close`(Close / 닫기).
- 시험: `component/tests/lumi_dialog_caption.rs`(새 파일, 그린 사각형으로: 캡션 자리·높이·바탕·1px 선·제목·× 자리·올림 danger·×로 닫힘·빈 곳 끌기·× 위 끌기 안 됨·제목/× 없는 대화상자 캡션 없음·경고 대화상자 캡션·작은 창·비활성 창 흐림) 7 통과.

- (2026-11-06 메모) MDStudio 실시간 미리보기 제거로 **MDStudio 미사용**(SQLStudio 도 안 씀, 코드는 그대로 둠): `input/editor/{conceal,conceal_reveal,inline_box_click,blocks,row_heights}.rs`(감추기·드러내기·줄 안 칸·편집기 블록·글자 배율·줄마다 높이)와 `input/base/viewport_watch.rs` `set_visible_range_listener`(보이는 줄 알림). `RangeDecorationStyle::FillFullWidth`(SQLStudio 콘솔)·`line_end_text.rs`(MDStudio 블레임 줄 끝 글)는 계속 쓴다.

## 2026-11-06: 목록 「모두 재기」 시간 예산(MDStudio 미리보기 창 첫 그리기 멈춤)
- `gpui/gpui-pre/src/elements/lumi_list_measure.rs`(새 파일) + `list.rs`(머리 표시, 9줄: 모듈 연결·`StateInner::measure_budget` 칸·`layout_all_items` 앞 분기·폭이 바뀔 때 예산이 있으면 예전 높이를 힌트로 남김): `ListState::set_measure_budget(Option<Duration>)`·`has_unmeasured_items()`. 예산이 있으면 `measure_all` 목록의 「모두 재기」를 한 프레임에 예산만큼(적어도 하나)만 하고 나머지는 다음 프레임에 이어 잰다(`request_animation_frame`). 안 잰 항목은 예전 높이 힌트, 없으면 잰 항목의 평균 높이로 셈해 스크롤 막대가 처음부터 전체를 어림한다. **기본 `None` = 예전과 같음**(쓰는 곳만 켠다).
- `gpui-component/crates/base/src/text/lumi_measure_budget.rs`(새 파일) + `text/mod.rs`(머리 표시, 모듈 한 줄): `TextViewState::set_measure_budget`·`has_unmeasured_blocks`. MDStudio 미리보기 창이 8 ms 로 켠다 — 블록 2,154개 문서(합성 200 KiB)를 나란히·미리보기만으로 바꾸거나 다시 파싱할 때 한 프레임 0.8~2.5 초 멈추던 것이 20~30 ms(릴리스 측정). 시험 2(같은 파일: 예산 없음 = 한 번에, 예산 0 = 프레임마다 나눠 재며 전체 높이 어림·끝나면 정확·폭이 바뀌면 힌트 유지). gpui-pre lib 시험은 이 포크에서 빌드되지 않아(글꼴 자산·`util_macros` 없음) 시험을 gpui-base 에 뒀다.

## 2026-11-06: 편집기 화면 영역 판정·영역 문맥 메뉴 고리(MDStudio 거터·미니맵·스크롤바 메뉴)
- `base/src/input/base/region_hit.rs`(새 파일): `EditorState::region_at(창 좌표) -> EditorRegion`(`Gutter { line, part: GutterPart::{Bookmark, Diagnostic, Action, LineNumber, Fold, Margin} }`·`Text`·`Minimap`·`Scrollbar(EditorScrollbarAxis::{Vertical, Horizontal})`·`Outside`) — 마지막으로 그린 배치(`last_bounds`·`last_layout`·`input_bounds`·스크롤바 스냅숏·미니맵 띠)만 읽는다. 거터 칸 차례는 `layout_line_numbers`와 같다(북마크 → 진단 → 단추 → 줄 번호 → 접기 → 여백), 스크롤바는 내용이 넘치는 방향만. 함께 `scroll_here`(미니맵 = 그 행 가운데로, 스크롤바 = 막대 가운데를 그 자리로)·`scroll_jump(ScrollJump::{Top, Bottom, PageUp, PageDown, Left, Right})`(캐럿·선택 그대로), 시험용 `region_point`. 옵트인 `set_region_context_menus(bool)`(기본 꺼짐): 켜면 거터·미니맵·스크롤바 오른쪽 누르기가 캐럿·선택을 옮기지 않고 편집기 자체 메뉴도 띄우지 않는다(앱이 그 영역 메뉴를 맡는다). 글 영역은 늘 예전 그대로.
- `base/src/input/base/state.rs`(머리 표시): 칸 `region_context_menus`(기본 false)·오른쪽 누르기 분기 한 곳(`app_owns_context_click`이면 돌아감)·시험 모듈 연결.
- `base/src/input/base/element.rs`(머리 표시): `EditorScrollbarSnapshot::bar_geometry`, `FOLD_ICON_HITBOX_WIDTH`·`line_number_margin` `pub(super)`, 편집기 스크롤바에 `.pass_secondary_clicks(state.region_context_menus)`.
- `base/src/input/editor/minimap.rs`(머리 표시): `minimap_geometry` `pub(crate)`.
- `base/src/scrollbar.rs`(머리 표시): `Scrollbar::pass_secondary_clicks(bool)`(기본 꺼짐) — 켜면 왼쪽이 아닌 단추 누르기를 막대가 받지 않고 바깥(문맥 메뉴)으로 넘긴다. 예전에는 오른쪽 누르기도 막대가 삼키고 끌기·뛰기를 시작했다.
- `base/src/input/mod.rs`(머리 표시): 모듈 연결·`EditorRegion`·`GutterPart`·`ScrollJump`·`EditorScrollbarAxis` 공개.
- 기본값이 모두 꺼짐이라 SQLStudio·eGovStudio 동작은 그대로다.
- 시험: `base/src/input/base/region_hit_tests.rs`(새 파일) 6 — 거터 칸·본문·바깥, 접기 칸, 세로/가로 스크롤바와 스크롤만 하는 이동, 미니맵 띠, 오른쪽 누르기 캐럿 유지(켬/끔), 스크롤바 오른쪽 누르기 넘기기(끄면 실패함을 확인).

## 2026-11-08: 메뉴 이름 ↔ 단축키 간격
- `component/src/menu/popup_menu.rs`: 항목 이름과 단축키 키캡 사이 최소 간격 `gap_3` → `gap_8`(가장 긴 항목이 메뉴 폭을 정하므로 그 항목 기준 간격이 넓어진다).

## 2026-11-08: 좁은 거터 오른쪽 끝 ↔ 본문 사이 빈 칸
- `base/src/input/base/element.rs`(머리 표시): 좁은 거터(MDStudio 만 씀)의 `COMPACT_LINE_NUMBER_RIGHT_MARGIN` 2 → 8px, 그중 끝 6px(`COMPACT_TEXT_GAP`, `gutter_text_gap()`)는 거터 바탕이 아니라 편집기 바탕으로 칠한다(거터 바탕이 글자에 붙어 보였다). 변경 막대는 거터 바탕 끝(빈 칸 앞)에. 넓은 거터 그대로. 시험 `gutter_bars_tests` 2개 기대값 갱신.

## 2026-11-06: 줄 바꿈 큰 덩어리 표 길·거터 색 막대 겹침 모드·좁은 거터 접기 칸(MDStudio 나란히 보기 멈춤·거터 폭)
- `base/src/input/editor/display_map/text_wrapper.rs`(머리 표시): 글자 폭 표로 끊는 조건을 `use_width_table(글 길이, 다시 감는 덩어리 길이)` = 글 > 256 KiB **또는 덩어리 > 32 KiB** 로 넓혔다. 폭·글꼴이 바뀌어 글 전체를 다시 감을 때(`update_all`)·큰 붙여 넣기가 표 길을 쓴다 — 나란히 보기로 바꿀 때 250 KiB 글 2,554 → 34 ms(릴리스 실측). 한 줄 고치기 같은 작은 편집은 예전처럼 줄마다 잰다. 위험: 32~256 KiB 문서의 끊는 자리가 한두 글자(맞물림 몫) 다를 수 있다. 시험 2(조건, 한글·영문·탭·전각·결합 글자 섞인 줄이 빈틈·겹침 없이 폭 안·자소 경계로 끊김).
- `base/src/input/editor/gutter_bars.rs`(새 파일): `EditorState::set_gutter_action_bars(Option<GutterBarStyle>)`·`gutter_action_bars_enabled()` — 걸면 거터 줄 단추를 칸 없이 **거터 오른쪽 끝 3px 색 막대**(`GutterBar { color, shape: Line | Above }`, 단추마다 앱이 고름)로 그리고 누르기·툴팁은 막대 왼쪽 8px(`GUTTER_BAR_HIT_WIDTH`, 번호·접기 칸 위에 겹침)에서 받는다. 막대는 접기 아이콘보다 먼저 그려 겹친 자리는 접기 단추가 받는다. **기본 `None` = 예전 칸 단추(16px)** — SQLStudio GROUP BY 차트 단추 그대로.
- `base/src/input/editor/gutter_actions.rs`(머리 표시): `GutterActions.bars` 칸, 막대 모드면 `gutter_action_width` = 0.
- `base/src/input/base/element.rs`(머리 표시): 좁은 거터(`set_compact_gutter(true)`, MDStudio 만 씀)의 접기 칸 15 → 12px·아이콘 14 → 11px(`fold_hitbox_width`, 넓은 거터 그대로), 막대 prepaint(접기 아이콘 앞)·paint(접기 아이콘 앞), 접기 아이콘 `debug_selector("lumi-fold-icon-{줄}")`(시험).
- `base/src/input/base/region_hit.rs`: 접기 칸 판정이 `fold_hitbox_width(compact)`를 쓴다(두 줄).
- `base/src/input/mod.rs`(머리 표시): 모듈 연결·`GutterBar`·`GutterBarShape`·`GutterBarStyle`·`GUTTER_BAR_WIDTH`·`GUTTER_BAR_HIT_WIDTH` 공개. `base/src/input/base/state.rs`(머리 표시): 시험 모듈 연결.
- 시험: `base/src/input/editor/gutter_bars_tests.rs`(새 파일) 4 — 막대 모드 거터 너비 불변(칸 단추는 +16), 오른쪽 끝 3px 막대·위 경계 6×4 표식(그린 사각형), 막대 둘레 누르기 → 처리기, 접기 칸 12/15px·아이콘이 칸 안.

## 2026-11-07: 미니맵 닫기 단추(MDStudio, 옵트인)

- `base/src/input/editor/minimap_close.rs`(새 파일): `EditorState::set_minimap_close_handler(Option<MinimapCloseHandler>, Option<MinimapCloseTooltip>)`·`minimap_close_enabled()`·`trigger_minimap_close()`(시험·키보드). 처리기가 있을 때만 미니맵 띠 오른쪽 위에 `icons/x.svg` 단추(상자 rem × 1.35 ≈ 20px, 아이콘 rem × 0.8 ≈ 12px, 띠 가장자리 여백 상자의 15%, 띠가 좁으면 안 그림). 평소 아이콘만 흐리게(불투명도 0.35, 판 없음), 띠 위에 마우스가 있으면 편집기 바탕 판 + 또렷하게(0.9), 단추 위 호버 = 바탕에 글자색 12% 섞은 일반 호버 바탕, 커서 화살표, 툴팁은 앱이 만든 뷰. 왼쪽 누르기 = `stop_propagation`·`prevent_default` 뒤 다음 틈(`window.defer`)에 처리기. 기본 없음 — SQLStudio 등 처리기를 걸지 않은 앱은 예전 그대로.
- `base/src/input/editor/minimap.rs`(머리 표시): `Minimap.close`, `MinimapStats.close_button`(새 칸, 창 좌표), prepaint 에서 단추 요소를 만들고 paint 에서 띠·미니맵 처리기 다음에 그림(단추 처리기가 먼저), 미니맵 누르기 처리기는 단추 자리 누르기를 건너뜀(이동·슬라이더 잡기 없음), 띠 호버가 바뀌면 다시 그림. 오른쪽 누르기는 단추가 받지 않아 영역 판정(`region_at` = `EditorRegion::Minimap`)·영역 메뉴 그대로.
- `base/src/input/mod.rs`(머리 표시): `MinimapCloseHandler`·`MinimapCloseTooltip` 공개. `base/src/input/base/state.rs`(머리 표시): 시험 모듈 연결.
- 시험: 단위 1(`minimap_close.rs` 자리·좁은 띠), `editor/minimap_close_tests.rs`(새 파일) 5 — 처리기 없으면 단추 없음, 띠 오른쪽 위 자리·`debug_bounds` 일치·미니맵 끄면 없음, 실제 마우스 누르기 = 처리기 한 번·스크롤·캐럿 그대로·끌어도 이동 없음, 단추 밖 누르기는 예전처럼 이동, 오른쪽 누르기 = 미니맵 영역·처리기 안 부름, `trigger` 조건.

## 2026-11-07: 실행 취소·다시 실행 기록 유무(MDStudio 메뉴 흐림)

- `base/src/input/base/undo_state.rs`(새 파일): `InputBaseState::can_undo()`·`can_redo()` — 되돌릴 기록(열린 비어 있지 않은 트랜잭션 포함)·다시 할 기록이 있는가. 읽기만 한다. 나눈 칸은 주 칸의 기록을 쓰므로(`mirror.rs`) 앱은 주 칸에 묻는다.
- `base/src/input/base/undo_manager.rs`(머리 표시): `has_undo`·`has_redo`(`pub(super)`). `base/src/input/mod.rs`: 모듈 연결.

## 2026-11-07: 열 블록 선택 모드(MDStudio 보기 > 편집기 표시·편집 > 선택, 옵트인)

- `base/src/input/base/column_select.rs`(머리 표시): `InputBaseState::set_column_mode(bool)`·`column_mode()`·`column_mode_drag(modifiers)` — 켜면 **수정 키 없는 왼쪽 끌기**도 Alt+Shift+끌기와 같은 열 블록을 만든다(같은 `column_select_start`·`build_columnar_selection` 길). 누르기만·두 번/세 번 누르기·Shift+누르기·Alt+누르기·Ctrl/Cmd+누르기·키보드(한글 IME 포함)는 그대로. Esc 는 예전처럼 블록(여러 캐럿)만 끝내고 모드는 앱이 쥔다. 기본 꺼짐이라 SQLStudio·eGovStudio 동작은 그대로다.
- `base/src/input/base/state.rs`(머리 표시): 칸 `column_mode`(기본 false)·`on_mouse_down` 여러 줄 분기의 Alt+Shift 조건 앞에 `self.column_mode_drag(&event.modifiers) ||` 한 줄.
- 시험: `base/src/input/base/column_select_tests.rs` 2 — 모드 끔 = 한 덩어리 선택, 켬 = 실제 마우스 끌기로 3줄 블록·줄마다 입력·누르기만은 캐럿, 다시 끔 = 보통 선택; Shift+누르기·Alt+누르기 유지·Esc 뒤 모드 유지·Alt+Shift+↓ 그대로.

## 2026-11-07: 명령 팔레트 줄 배치 열쇠·묶음 머리 작은 글씨(셸 명령 찾기 보강)

- `component/src/command/item.rs`(머리 표시): `CommandItem::layout_key(key)` — 사용자 내용(`child`) 줄도 같은 열쇠면 `same_layout`이 참이라 호스트가 다시 그릴 때마다 모든 줄을 다시 재지 않는다(열쇠가 없으면 예전처럼 늘 다시 잰다). 칸 `layout_key` 하나.
- `component/src/command/state.rs`(머리 표시): 묶음 머리 글 `text_xs`(11.1px) → `text_small`(12px, 글꼴 정책).

- (2026-11-07) gpui-component: `Scrollbar::from_handle(Rc<dyn ScrollbarHandle>)`(scrollbar.rs), `TextView::scrollbar_handle` (base text_view.rs + component text/compat.rs) — 큰 문서 구간 보기에서 세로 막대를 목록 높이 대신 문서 줄 번호 손잡이로 그린다(MDStudio `preview_bar.rs`). 기본은 예전과 같다(손잡이를 주지 않으면 목록 막대).

## 2026-11-07: 경고 대화상자 메시지 상자 모양(셸 `lumi_shell::msgbox`)

- `component/src/dialog/alert_dialog.rs`(머리 표시): `AlertDialog::message_layout(gap, min_text_h)` — 켜면 설명을 보통 글자색으로(기본은 흐린 보조색), 아이콘–글 틈을 `gap`으로, 글 칸을 최소 `min_text_h`(아이콘 높이) 안에서 세로 가운데로 둔다. 칸 `message_layout` 하나. 부르지 않으면 예전 그대로(셸 `confirm::open_destructive`만 쓴다).

## 2026-11-07: 코드 블록 대체 강조기(MDStudio 미리보기, 델파이 강조 정의 125종)

- `component/src/highlighter/lumi_code_fallback.rs`(새 파일): `set_code_block_fallback(Option<Arc<CodeBlockFallbackFn>>)`·`has_code_block_fallback()`·`code_block_fallback_styles(lang, code, &HighlightTheme)` — 앱이 `(언어, 코드) -> (바이트 범위, 하이라이트 이름)` 함수를 프로세스에 건다. 이름은 tree-sitter 캡처와 같은 이름(`keyword`·`string`·`comment` …)이라 같은 `HighlightTheme` 색으로 칠한다.
- `component/src/highlighter/mod.rs`(머리 표시): 모듈 등록·`pub use`(tree-sitter 기능과 무관하게 둔다).
- `component/src/text/mod.rs`(머리 표시): `component_code_block_highlighter` 가 `LanguageRegistry` 에 문법이 **없는** 언어만 대체 강조기에 묻는다(들어 있는 문법이 먼저). 대체 강조기를 걸지 않은 앱(SQLStudio·eGovStudio)은 예전과 같다.
- 쓰는 곳: MDStudio `src/code_colors.rs` → `lumi-highlight`(docs/59). 시험은 앱 쪽(`code_colors::tests`)에서 공개 함수로.
- 같은 파일에 `fence_has_grammar(info) -> bool`(편집기 펜스): 마크다운 주입과 같은 별칭 표(`lumi_fence_lang::fence_language`)·`LanguageRegistry` 로 "이 울타리는 tree-sitter 층을 받는가"를 앱에 알려 준다(tree-sitter 기능이 꺼져 있으면 `false`). MDStudio `src/fence_colors.rs` 가 `false` 인 울타리만 편집기 글자 꾸밈으로 칠한다 — 편집기 강조 층은 바꾸지 않았다.

- `component/src/input/search.rs`: 찾기 패널 배치 변경 — 바꾸기 토글을 맨 왼쪽으로, 바꾸기 모드의 입력·[바꾸기][모두 바꾸기]를 아랫줄 대신 찾기 입력 옆 같은 줄에 (2026-11-08)

## 2026-11-08: 미리보기 확장 문법 고리·단일 물결·형광펜 글자색(MDStudio 미리보기 P0, docs/80)

- `base/src/text/lumi_mdast_transform.rs`(새 파일): `MarkdownExtensions::mdast_transform(f)` — 파싱 직후(어느 플러그인보다 먼저) 앱이 mdast 나무 전체를 다시 쓴다(`MdastTransformFn = Fn(&mut Node, &str)`). 개수는 파서 설정이라 `has_same_parser_configuration` 에 든다. MDStudio 가 형광펜 `==`·밑줄 `++`(→ `<mark>`/`<u>` 짝 HTML 노드 — 기존 형제 꼬리표 짝짓기로 그린다)·첨자·태그·블록 참조(→ 이름 붙은 `MdxJsxTextElement`, 앱 인라인 플러그인)·옵시디언 주석·속성 `{…}` 을 여기서 바꾼다.
- `base/src/text/lumi_mark_contrast.rs`(새 파일): 형광펜 바탕 밝기로 글자색을 고른다(어두운 테마에서 노란 바탕 위 밝은 글자가 되던 것 — 원본 LumiMD `.md-view mark` 와 같은 뜻).
- `base/src/text/markdown_ext.rs`(머리 표시): 칸 `mdast_transforms`, `has_same_parser_configuration` 한 줄, `parse_options` 에 `gfm_strikethrough_single_tilde = false`(markdown-rs `gfm()` 기본이 켬이라 `H~2~O` 가 취소선으로 그려지던 결함 — GFM·markdown-it 은 `~~` 만 취소선).
- `base/src/text/format/markdown.rs`(머리 표시): `parse` 에서 `flatten_unclaimed_math` 뒤 `apply_mdast_transforms` 한 줄.
- `base/src/text/node.rs`(머리 표시): `mark_highlight` 의 형광펜 분기에 글자색 한 줄.
- `base/src/text/mod.rs`(머리 표시): 모듈 둘 연결·`MdastTransformFn` 공개.
- 시험: `lumi_mdast_transform::tests` 3(단일 물결은 글자로 남음 — 고치기 전 실패 확인, 다시 쓰기 결과가 그려짐, 개수가 파서 설정), `lumi_mark_contrast::tests` 1.

## 2026-11-08: 괘선 표 코드 블록 줄 높이 1(MDStudio 미리보기 P1, docs/80)

- `base/src/text/lumi_box_text.rs`(새 파일): `is_box_text(lang, code)` — 원본 LumiMD `boxtable.ts` 규칙(언어 `boxtable`·`boxtree`, 언어 없이 첫 줄이 괘선·`+ - |`·공백뿐이고 `┌ ╔ ─ ═` 를 품음). `boxtable-image` 는 아님.
- `base/src/text/node.rs`(머리 표시): `CodeBlock::render` 에서 위가 참이면 `line_height(relative(1.0))` 한 줄(코드 블록 기본 1.6 에서는 괘선 세로줄이 줄마다 끊긴다).
- `base/src/text/mod.rs`(머리 표시): 모듈 연결.
- 시험: `lumi_box_text::tests` 1.

## 2026-11-08: Markdown 미리보기 제목·링크 글자색 덮어쓰기(MDStudio 미리보기 P1, docs/80)

- `component/src/text/lumi_text_colors.rs`(새 파일): `LumiTextColors { headings: [Option<Hsla>; 6], link }` — 풀어 낸 Base 스타일에 `with_link`·`with_heading`(기존 제목 규칙 위에 글자색만)으로 얹는다. 컴포넌트 `TextViewStyle` 은 구조체 모양이 호환 시험(`tests/integration/theme_compat.rs`)에 묶여 칸을 더하지 않았다.
- `component/src/text/compat.rs`(머리 표시): `TextView` 칸 `lumi_colors`·빌더 `lumi_text_colors(..)`, `request_layout` 에서 풀어 낸 스타일에 얹기(스타일을 주지 않았으면 기본 스타일을 풀어 얹음). 덮어쓸 것이 없으면 예전과 같다.
- `component/src/text/mod.rs`(머리 표시): 모듈 연결·`LumiTextColors` 공개.
- 쓰는 곳: MDStudio 미리보기가 소스 편집기 사용자 색(설정 「구문 색」 제목 1~6·링크)을 원본 LumiMD(`ApplyViewerSyntaxColors`)처럼 함께 쓴다.
- 시험: `lumi_text_colors::tests` 1(컴포넌트 라이브러리 단위 시험은 원래 컴파일되지 않는다 — `examples/fixtures/test.md` 없음. 돌린 것은 `--test integration theme_compat` 2 통과).

## 2026-11-08: Markdown 표를 원본 LumiMD 미리보기처럼 — `TableLook`(MDStudio 미리보기 표, docs/80 9절)

- `base/src/text/lumi_table_look.rs`(새 파일, `node.rs` 의 `#[path]` 자식 모듈 — 열 폭 캐시를 같이 쓴다): `TableLook { content_width, head_nowrap, word_floor, drop_empty_head }`(기본값 = 예전 규칙 그대로, `ORIGINAL` = 넷 다). 원본 sc-mdview `.md-view table`(브라우저 auto 표) 규칙: 표 폭 = 내용 폭(칸을 가득 채우지 않음), 머리글 한 줄(`th { white-space: nowrap }` — 그 열은 머리글 폭 아래로 줄지 않음), 열 바닥 폭 = 칸 안 가장 긴 낱말(min-content, 예전 160~480px 규칙 대신 — 그래도 넓으면 가로 굴림), 머리글 칸이 모두 비면 머리글 행 빼기(`dropEmptyTableHeads`, 그림·플러그인 칸은 빈 칸 아님, 머리글만 있는 표는 그대로). `Floors`·`WordScan`(모양 잡은 조각의 `x_for_index` 로 공백 사이 폭, 조각을 넘는 낱말도 이어 잼)·`column_floor`·`head_is_empty`·`floors_of`(플러그인 칸은 통째 한 낱말로 다시 잼).
- `base/src/text/node.rs`(머리 표시): 모듈 연결·`TableLook` 공개, `TableColumnWidths` 칸 `floors`, `measure_table_text_columns` 가 같은 모양 잡기에서 머리글·낱말 폭도 모아 캐시에 둠(반환에 `floors` 더함, 추가 모양 잡기 없음), `render_table` 에서 선택이 있으면 열 바닥 폭 바꾸기(한 줄 칸 + 가로 굴림일 때는 예전대로 내용 폭)·내용 폭이면 테두리 상자 `max_w(열 합)`, `render_table_rows` 에서 빈 머리글 행 건너뛰기(칸 차례 번호는 그대로 넘김)·머리글 칸 `whitespace_nowrap`. 선택이 없으면(`TableLook::default()`) 예전과 같다.
- `base/src/text/style.rs`(머리 표시): `TextViewStyle` 칸 `table_look`·`with_table_look`·`table_look()`·`PartialEq`.
- `base/src/text/mod.rs`(머리 표시): `TableLook` 공개.
- `component/src/text/compat.rs`(머리 표시): 칸 `lumi_table`·빌더 `lumi_table_look(..)`, 글자색과 함께 `lumi_apply` 로 풀어 낸 스타일에 얹음(컴포넌트 `TextViewStyle` 구조체는 그대로 — 호환 시험). `component/src/text/mod.rs`(머리 표시): `TableLook` 다시 공개.
- `base/src/text/text_view.rs`(머리 표시): 시험 `table_actions_render_below_the_table` → `table_actions_float_over_the_table_top_right`. 같은 날 다른 작업(커밋 안 됨)이 `node.rs` `render_table` 의 사용자 단추를 표 **아래 줄**에서 **표 오른쪽 위에 겹쳐 뜨게**(`ActionsOnHover` 전역이면 마우스가 표 위에 있을 때만 보임 — 원본 `.md-block-actions` 와 같음) 바꿔 옛 시험이 실패하던 것을 새 동작(위 20px 안·오른쪽 끝)으로 맞췄다.
- 시험: `lumi_table_look::tests` 7(규칙 2 + 머리 없는 창 5: 작은 표 내용 폭/예전 가득 채움, 좁은 칸에서 머리글 한 줄·예전 접힘, 빈 머리글 행 빼기).

## 2026-11-08: 떠 있는 단추 — 내용 폭 표 단추 자리·화면 위치의 버퍼 줄(MDStudio 떠 있는 단추 점검)

- `base/src/text/node.rs`(머리 표시): `render_table` 끝 — `TableLook.content_width` 이고 사용자 단추가 있으면 단추를 담는 묶음(=`ActionsOnHover` 마우스 판정 묶음)을 `max_w(표 내용 폭, 최소 120px)` 로. 예전에는 칸 전체 폭이라 좁은 표의 단추가 미리보기 오른쪽 끝에 떴다(표에서 멀다). 단추 줄보다 좁은 표는 단추가 들어갈 만큼만 넓어진다. 선택이 없으면(`content_width` 거짓) 예전과 같다.
- `base/src/input/base/region_hit.rs`(머리 표시): `text_line_at(position)` — 글 영역·거터 안 화면 위치의 버퍼 줄(덮개 블록이 덮은 줄 포함, 렌즈 줄·블록 빈 칸·스크롤바·미니맵·밖이면 `None`). 앱이 마우스가 어느 코드 블록 위인지 가릴 때 쓴다(실시간 미리보기 [복사]).
- 시험: 앱 `md-studio` `ui_tests::floating_buttons` 4(실제 마우스 걸음 — 미리보기 표 단추 자리는 고치기 전 실패 확인).

## 2026-11-08: 고를 수 있는 툴팁 `tooltip_when`(MDStudio·SQLStudio 탐색기·목차 잘린 이름 툴팁)

- `gpui/gpui-pre/src/elements/div.rs`(머리 표시): `Interactivity::tooltip_when` / `StatefulInteractiveElement::tooltip_when` — 빌더가 보일 때(지연 뒤) `Option<AnyView>` 를 돌려주고, `None` 이면 툴팁을 띄우지 않는다. 내부 `TooltipBuilder.build` 를 `Option` 으로 바꾸고 기존 `tooltip`·`hoverable_tooltip` 은 `Some` 으로 감쌌다(동작 같음). 원래 안쪽 `show_tooltip` 은 이미 `None` 을 처리했다.

## 2026-11-09: 큰 표 행 가상화(MDStudio 미리보기, docs/80 9.4)

- `base/src/text/lumi_table_window.rs`(새 파일, 머리 표시): 행 200개 이상인 표는 보이는 행 앞뒤 한 화면만 만들고 위·아래는 같은 높이의 빈 칸으로 대신한다. 본 적 있는 행은 실제 높이, 없으면 평균(없으면 34px). 높이는 `Div::on_children_prepainted` 로 배우고, 만든 범위 밖이 보이면 `Window::refresh` 로 다시 그린다. 폭이 바뀌면 배운 높이를 버린다.
- `base/src/text/node.rs`(머리 표시): `render_table_rows` 에 `only_rows: Option<(usize, usize)>` — 범위 밖 행은 만들지 않고 셀 번호(`TextLeafKey::table_cell`)만 올려 건너뛴다(범위 `None` = 예전 그대로). `render_table` 이 큰 표일 때 상태·빈 칸·처리기를 붙인다. 빈 머리글 행을 빼는 표도 자식 수와 범위가 어긋나지 않게 0번 행을 만든 범위에서 뺀다.
- 시험 7(단위 5 + 화면 2: 3,000행 표가 한 프레임에 150행 미만을 만든다·20,000px 아래로 굴리면 그 둘레를 따라잡는다·끝까지 굴려 마지막 행을 만든다(5프레임에 수렴)·작은 표는 모두 만든다) + 측정(무시) 2. gpui-base 전체 1,530 통과.
- [측정, 디버그 빌드] 스크롤 한 프레임 약 2~2.5ms(1,000행·1만 행 같음), 1만 행 첫 그리기 16ms. 남은 비용은 **파싱**: markdown-rs 1.0.0 `to_mdast` 가 표 행 수에 제곱으로 느리다(2,500행 0.31s · 5,000행 1.12s · 1만 행 5.07s, 의존성 특성이라 고치지 않음). 열 폭 재기(`measure_table_columns`)는 표당 한 번 캐시된다.

## 2026-11-09: 링크 위 머무르기 — 올라간 링크 주소 전역(MDStudio 미리보기, docs/80 격차 15번)

- `base/src/text/lumi_link_hover.rs`(새 파일, 머리 표시): 전역 `HoveredLink(Option<SharedString>)` + `hovered_link(cx)`. 같은 값이면 다시 쓰지 않아 관찰자를 깨우지 않는다. `base/src/text/mod.rs`·`component/src/text/mod.rs` 에서 내보냄.
- `base/src/text/inline.rs`(머리 표시): 마우스 이동 처리가 링크 안팎이 **바뀔 때만** 전역을 갱신한다(기존에도 이때만 다시 그렸다 — 그리기 비용 변화 없음). 링크 밖으로 나가 `hitbox` 가 호버가 아니게 되면 지운다. 글 조각 안의 링크만 다룬다(그림에 건 링크·`inline_flow` 의 서식 섞인 흐름은 대상 밖).
- 읽기는 앱 몫: 전역을 읽는 글이 마우스를 따라 다시 그려지지 않게 `cx.observe_global` 로 받는다(MDStudio `Preview`).

## 2026-11-10: 큰 목록 항목·큰 코드 블록 줄 묶음 가상화(MDStudio 미리보기 성능, docs/83)

- `base/src/text/lumi_list_window.rs`(새 파일, 머리 표시): 항목 100개 이상인 목록(중첩 목록도 따로)은 보이는 항목 앞뒤 한 화면만 만들고 위·아래는 같은 높이의 빈 칸으로 대신한다. 상태·계산은 표의 `RowWindow` 를 그대로 쓴다.
- `base/src/text/lumi_code_window.rs`(새 파일, 머리 표시): 400줄 이상인 코드 블록은 40줄 묶음마다 `Inline` 하나(자기 `InlineState`)로 나누고 보이는 묶음 둘레만 만든다. 구문 색·찾은 글 바탕·드러내기는 묶음 범위로 잘라 옮기고, 드러낼 자리의 묶음은 창 밖이어도 만든다. 블록의 선택은 묶음들의 선택을 모은다(`selection`·`clear_selection`). 글자가 흐려지며 나타나는 중(스트리밍)에는 예전처럼 통째로 그린다.
- `base/src/text/node.rs`(머리 표시): `BlockNode::List` 그리기가 범위만 만든다(작은 목록은 예전 그대로). `CodeBlock` 에 `lumi_chunks` 필드, `selected_source_range`·`selected_text`·`has_selection`·`clear_selection` 이 묶음 선택을 모으고, `render` 가 큰 블록을 묶음으로 그린다.
- `base/src/text/lumi_table_window.rs`(머리 표시): `RowWindow::set_default_height` — 못 본 행의 어림 높이를 쓰는 쪽이 정한다(묶음 하나 = 40줄).
- 시험 5(목록 화면 2 · 코드 단위 2 + 화면 1) + 측정 시험 1(무시). 전체 `cargo test -p gpui-base --lib` 1535 통과.
- [측정, MDStudio 릴리스 빌드] 목록 3,000항목 문서: 보기 전환·타자 뒤 UI 멈춤 460~580ms → 최대 56ms. 6,000줄 울타리: 270~370ms → 26ms 이하.
- 한계: 만들지 않은 항목·묶음(화면 밖)은 그 프레임에 배치·선택이 없다(화면 밖 블록과 같다). 묶음 경계를 넘는 선택·복사, 굴린 상태의 모양은 화면에서 확인하지 않았다(문서 맨 위 모양만 캡처로 확인).

## 2026-11-10: 화면 점검에서 찾은 것 — 괘선 줄 높이·할 일 아래 글머리 기호(MDStudio, docs/83 8절)

- `base/src/input/editor/blocks.rs`·`row_heights.rs`·`base/element.rs`(머리 표시): **좁은 줄** `set_tight_lines(Vec<(줄 범위, 배율)>)`·`tight_lines()`·`DisplayMap::tight_for_buffer_line`. 그 버퍼 줄의 **행 높이만** `줄 높이 × 배율`(0.5~1)로 줄인다 — 글자 크기·줄 바꿈은 그대로(블록 글자 배율 `text_scale` 과 달리 모양 잡기에 곱하지 않는다). 소수 높이 표(`FracRows`)에 음수 `taller` 로 들어가 세로 좌표·맞힘·캐럿이 함께 맞는다. 블록이 글자 배율을 건 줄은 블록이 이긴다. 편집을 따라 옮기지 않는다(부르는 쪽이 글이 바뀔 때 다시 건다). 시험 1(`tight_lines_shrink_only_the_row_height`).
- `base/src/text/lumi_box_text.rs`·`node.rs`(머리 표시): 괘선 코드 블록 줄 높이를 1 이 아니라 **글꼴의 타고난 줄 높이**(위 + 아래, 1~1.5 로 자름)로. 줄 높이 1 에서는 다음 줄의 가지(`├`)가 윗줄 글자와 겹쳤다(화면 확인).
- `base/src/text/node.rs`(머리 표시): 할 일 항목 아래 중첩 목록에 `todo: false` — 예전에는 `todo` 가 내려가 할 일이 아닌 아래 항목까지 글머리 기호가 사라졌다(화면 확인).
- `base/src/text/format/markdown.rs`(머리 표시): 줄 안 HTML 태그 넓히기 — `<kbd>`·`<code>`·`<samp>`·`<tt>` 는 코드 조각 모양(`TextMark::code`), `<ins>` 는 밑줄(`inline_html_mark`).
- 전체 `cargo test -p gpui-base --lib` 1537 통과.

## 2026-11-11: 알림 창을 겹쳐 쌓지 않는다(사용자 결정)

- `base/src/toast.rs`(머리 표시): `ToastStack::always_expanded(bool)` — 참이면 마우스를 올리지 않아도 펼친 배치(카드 사이 `expanded_gap`)로 그린다. 예전에는 알림이 여럿이면 뒤 카드가 앞 카드 아래로 14px 만 보이게 겹쳤다(Sonner 식). 자동으로 사라지는 시간을 멈추는 조건(마우스·초점)은 그대로.
- `component/src/notification.rs`(머리 표시): `NotificationList` 가 늘 `always_expanded(true)` 로 그린다 — 모든 앱의 알림이 운영체제 알림처럼 하나씩 떨어져 놓인다.
- `gpui/gpui-pre/src/app.rs`: `App::on_action_capture_by_type`(2026-11-11) — 전역 액션의 캡처 단계 리스너를 형 번호로 건다. `lumi-shell` 이 꺼진 명령(`enabled_when` 이 거짓)을 단축키로 실행하지 못하게 막는 데 쓴다(`ShellConfig::guard_disabled_actions`). 새 메서드 하나, 기존 동작 변화 없음.
- `gpui-component/crates/component/src/notification.rs`: 알림을 늘 펼쳐 놓는 것을 **앱이 고르게**(`notification::set_toasts_expanded`, 2026-11-11 고침) — 처음에는 모든 앱에서 늘 펼쳤는데, SQLStudio 에서 펼친 알림 여럿이 오른쪽 도구 창 머리의 단추를 가려 누를 수 없었다(시험 `templates_panel` 2개가 잡았다). 기본은 업스트림대로 겹쳐 쌓기, MDStudio 만 켠다.
- `gpui-component/crates/component/src/highlighter/languages/rust/highlights.scm`: 보통 주석(`@comment`) 규칙을 문서 주석이 아닌 것(`!doc`)에만 걸고 문서 주석(`@comment.doc`) 규칙을 앞으로 옮김(2026-11-11) — 강조기(`match_styles`)는 겹치는 캡처 중 먼저 온 것을 쓰므로, 뒤에 있던 문서 주석 규칙은 한 번도 적용되지 않았다(`//!`·`///` 가 보통 주석 색). 테마 쪽 짝: `lumi-theme` 이 `comment_doc` 키로도 색을 넣는다(포크 `SyntaxColors::comment_doc` 에 rename 이 없다).
- `gpui-component/crates/base/src/input/editor/diagnostic_marks.rs`·`diagnostics.rs`: `adjust_diagnostics_for_edit` 빠른 길(2026-11-11) — 글자마다 진단 전체에 위치 ↔ 바이트 변환을 하던 것을, 편집 뒤 진단은 셈으로 옮기게(`DiagnosticSet::text`·`replace_entries` 추가, 예전 길은 `adjust_diagnostics_slow`). 진단 수만 개 문서에서 키 처리 80 ms → 수 ms. 시험 `fast_path_matches_the_slow_path`.
- `gpui-component/crates/base/src/input/editor/diagnostic_marks.rs`·`diagnostics.rs`·`minimap.rs`, `base/element.rs`: 스크롤바 진단 눈금을 화소 줄마다 하나로 합침(`scrollbar_ticks` 가 심각도 순위를 받는다), `worst_by_line` 결과를 `DiagnosticSet::worst` 에 넣어 둠(2026-11-12) — 진단 수천 개 문서에서 프레임마다 눈금·hitbox 수천 개를 만들던 비용 제거. 시험 `scrollbar_ticks_merge_per_pixel_row`.

## 2026-11-12: 같은 뜻의 토큰은 언어마다 같은 구문 색(MDStudio 코드 탭, 사용자 지적 「언어별로 주석의 색이 모두 다르다」)

- `gpui-component/crates/component/src/highlighter/lumi_highlight_extra.rs`(새 파일): 언어별 강조 쿼리 **앞에** 붙이는 규칙(강조기는 같은 노드의 캡처 중 먼저 온 것을 쓴다). 문서 주석 `/** … */`·`///` → `@comment.doc`(JS·TS·TSX·C·C++·Java·Kotlin·Zig — 예전에는 Rust 만 문서 주석 색), Python 독스트링(모듈·클래스·함수 본문 첫 문자열) → `@comment.doc`(예전 문자열 색), SQL(tree-sitter-sequel) 숫자 리터럴 → `@number`(원래 쿼리가 Lua 패턴 `%d` 로 골라 Rust 정규식에서는 맞지 않아 SQLStudio 에서도 숫자가 문자열 색이었다), TOML 키 → `@property`(JSON·YAML 키와 같은 색, 예전 `@type`), Java·C·C++ 기본형(`void`·`int` …) → `@keyword`(예전 `@type`).
- `gpui-component/crates/component/src/highlighter/languages.rs`·`mod.rs`(머리 표시): `Language::config` 가 `lumi_highlight_extra::prefix(이름)` 을 쿼리 앞에 붙인다(빈 글이면 그대로), 모듈 등록.
- `gpui-component/crates/component/src/highlighter/languages/rust/highlights.scm`: 정수·실수 리터럴 `@constant.builtin` → `@number`(Rust 숫자만 상수 색이었다).
- 접기는 포크를 고치지 않았다 — 문법 없는 언어의 접기는 앱이 편집기마다 `set_highlighter_factory` 로 「색 없이 접기 후보만 주는 강조기」를 단다(MDStudio `code_folds.rs`).
- `gpui-component/crates/base/src/input/base/element.rs`·`editor/diagnostics.rs`·`editor/minimap.rs`: 스크롤바 진단 눈금 자리를 `DiagnosticSet::ticks` 에 기억(배치·색이 같으면 다시 계산하지 않는다 — 진단 5천 개에 프레임당 2.3 ms), 미니맵 진단 표식은 같은 화소 줄에 한 번만(2026-11-12).
- `gpui-component/crates/component/src/highlighter/input_adapter.rs`: `extract_fold_ranges_in_range` 가 편집 자리에 걸친 자식만 본다(트리 커서 `goto_first_child_for_byte`, 편집 끝을 넘으면 멈춤) — 자식 수십만 개인 큰 문서에서 글자마다 4 ms 들던 것(2026-11-12).
- `gpui-component/crates/component/src/highlighter/highlighter.rs`·`input_adapter.rs`: `apply_background_tree` 가 갈아 끼운 옛 트리·주입 층을 돌려주고, 부르는 쪽이 배경 실행기에서 버린다(2026-11-12) — 41 MB 문서에서 버리는 데만 화면 스레드 0.5초.
- **큰 문서의 창 방식 구문 해석(2026-11-12)**: `gpui-component/crates/component/src/highlighter/lumi_big_doc.rs`(새 파일 — `set_big_doc_support`·`BigDocSupport`·`BIG_DOC_MIN_BYTES`, 창·편집 셈 도우미), `input_adapter.rs`(`Big` 상태·일꾼·`big_update`·`schedule_big_folds`, `finish_update` 에 `whole`), `highlighter/mod.rs`(모듈 등록), `gpui-component/crates/base/src/input/editor/highlighting.rs`(`InputHighlighter::visible` 추가 — 기본 구현 있음), `base/src/input/base/element.rs`(그릴 때 보이는 범위를 강조기에 알림). 지원을 등록한 언어의 2 MB 이상 문서는 화면 둘레 구간만 해석한다. 등록하지 않으면 예전 그대로.

## 2026-11-12: 코드 탭 구문 강조 전수 점검 — JSX 태그·TSX 쿼리·Python 모듈 독스트링(MDStudio, docs/82)

- `gpui-component/crates/component/src/highlighter/lumi_highlight_extra.rs`(새 파일 고침, 다른 포크 파일은 그대로): ① JS·TSX 앞 규칙에 JSX 소문자 태그 → `@tag`(HTML 태그와 같은 색)·JSX 속성 → `@attribute`(업스트림 `tree-sitter-javascript` `queries/highlights-jsx.scm` 과 같은 규칙 — 포크 JS 쿼리에 JSX 규칙이 없어 태그가 보통 글이었다) ② TSX: 업스트림 TSX 쿼리(`tree_sitter_typescript::HIGHLIGHTS_QUERY`)는 TS 전용 덧붙임이라 문자열·주석·숫자가 칠해지지 않았다 — 포크의 `languages/typescript/highlights.scm` 전체를 앞에 붙인다(`include_str!`, TSX 문법 = TS 문법 + JSX 노드) ③ Python 모듈 독스트링 앞에 주석 한두 줄(`#!`·인코딩)이 있어도 `@comment.doc`. 문서 주석 정규식은 `c_like_doc!` 매크로로 한 곳에(`concat!` 용).
- 앱 쪽: MDStudio `Cargo.toml` 이 `tree-sitter-tsx` 기능을 켠다(전에는 `.tsx` 가 `DocKind::Code("tsx")` 인데 문법이 없어 색이 전혀 없었다). SQLStudio 는 tsx 기능을 켜지 않으므로 ②는 쓰이지 않는다(①은 SQLStudio JS 스크립트 편집기에도 적용 — JSX 를 쓰지 않으면 차이 없음).
- `gpui-component/crates/base/src/input/editor/search.rs`·`base/state.rs`: 찾기를 켠 채 편집할 때 편집 둘레만 다시 찾는다(`SearchMatcher::apply_edit`·`update_at`·`rev`, `search_after_edit` — 2026-11-12). 예전에는 글자마다 글 전체를 펴서 다시 찾았다(41 MB 에서 화면 스레드 254 ms). 시험 `apply_edit_matches_a_full_rescan`.
- `gpui-component/crates/base/src/input/editor/blocks.rs`(+`blocks_tests.rs`): `EditorBlock::pinned`·`with_pinned` — 붙박은 덮개는 선택(캐럿·여러 줄 선택·IME)이 덮는 줄에 닿아도 드러내지 않는다(`revealed` 계산에서 `pinned` 면 거짓, 2026-11-12). MDStudio 실시간 미리보기의 다이어그램·블록 수식이 「코드 편집」 상태가 아니면 늘 그림만 보이게(드러낼 때·캐럿을 블록 밖에 두는 것은 앱 몫). 시험 `pinned_cover_stays_shut_when_the_selection_touches_it`.
- `gpui-component/crates/component/src/menu/app_menu_bar.rs`: 메뉴 막대 글자를 `text_ui`(13px) → `text_small`(12px) — 탐색기·탭·목록(12px)과 맞춤(2026-11-13, 실측으로 메뉴만 한 단계 커 보였다). 드롭다운 항목은 그대로.
- `gpui-component/crates/component/src/menu/menu_item.rs`: 팝업 메뉴 항목 글자를 `text_ui`(13px) → `text_small`(12px) — 메뉴 막대(12px)와 맞춤, 팝업만 커 보였다(2026-11-14). 문맥 메뉴·SQLStudio·eGovStudio 메뉴에도 같이 적용된다
- `gpui-component/crates/component/src/**`: 글자 크기 정책(UI 13 / 작은 글씨 12) 밖의 `text_xs`(11px)→`text_small`, `text_base`(15px)→`text_ui` 일괄 치환(attachment·avatar·toggle·color_picker·diff·empty·input/group·inspector·message·plot/tooltip·searchable_list·separator·sidebar/group·tag·calendar·date_picker·toolbar), 툴팁 본문 `text_sm`→`text_small`(단축키 키캡·메뉴 12px 와 맞춤)(2026-11-14)
- `gpui-component/crates/component/src/{notification,alert,dialog/description}.rs`: 알림(제목·본문)·경고·대화상자 설명 글자 `text_sm`(13px) → `text_small`(12px)(2026-11-14). `lumi_shell` 제목 표시줄 명령 찾기 상자(`workbench.rs`)도 12px
- `gpui-component/crates/component/src/{input/popovers/code_action_menu,input/popovers/hover_popover,input/popovers/mod,plot/tooltip}.rs`: UI 글꼴 13px 통일(2026-11-14 사용자 결정) — 코드 동작 메뉴 항목·마우스 설명·편집기 팝오버 바탕·차트 툴팁 글자 `text_small`(12px) → `text_ui`(13px). 코드 블록·진단 카드 보조 줄은 12px 그대로

## 2026-11-14: 경고 대화상자 설명 글 읽기 — 파괴 확인 내용 맞춤 폭(셸 TaskDialog, docs/91)

- `gpui-component/crates/component/src/dialog/alert_dialog.rs`(머리 표시): `AlertDialog::description(..)`이 넘긴 값이 글(`String`·`SharedString`·`&'static str`)이면 그 글을 `description_text` 칸에 기억하고 `description_text()`로 읽게 했다(인자 꼴에 `'static` 경계 추가 — 요소 형은 모두 `'static`). 셸 `confirm::open_destructive`가 이 글을 재서 표준 메시지 상자와 같은 규칙(최소 340 ~ 최대 560)으로 폭을 정한다. 요소를 넘기면 `None`(예전 폭 그대로). 그 밖 동작은 같다.

## 2026-11-15: 링크·SVG 기본 동작 좁히기(MDStudio 보안 점검 H4, docs/93)

- `gpui-component/crates/base/src/text/text_view.rs`(머리 표시): 링크 처리기(`on_link_click`)가 없는 `TextView` 의 기본 열기(`handle_link_click` → `cx.open_url`)를 `http`·`https`·`mailto` 주소만으로 좁혔다(`is_default_openable_url`). 원본은 아무 스킴·경로(`file:`·`ms-*:`·`search-ms:`·UNC·상대 경로)나 OS(ShellExecute)로 넘겨 AI 챗 답·내보내기 미리보기·플러그인 정보·업데이트 노트의 링크로 프로그램을 띄울 수 있었다. 처리기를 단 보기는 그대로. 시험 `lumi_link_tests::default_link_open_only_web_and_mail`.
  - 재점검 보강(같은 날): 판정은 앞뒤 공백을 뗀 값으로 하면서 `open_url` 에는 원문을 넘기던 것을, 판정한 값(`default_openable_url` 이 돌려준 trim 값)을 넘기게 했다. 제어 문자·`"` 가 든 주소는 열지 않는다. 시험 `lumi_link_tests::default_link_open_passes_the_judged_value`.
- `gpui/gpui-pre/src/svg_renderer.rs`(머리 표시): `SvgRenderer` 의 usvg 옵션에 `image_href_resolver` 를 두어 `<image href>` 는 `data:` 만 풀고 파일 이름 href 는 풀지 않는다(원본 usvg 기본은 절대·UNC 경로를 디스크에서 읽었다 — 문서의 `data:image/svg+xml` 그림이 로컬 파일을 읽거나 SMB 에 접속할 수 있었다). 중첩 SVG 는 usvg 가 원래 파일 href 를 막는다. gpui-pre 라이브러리 시험은 원래 빌드되지 않아(글꼴 자산·`util_macros` 없음) 시험은 MDStudio `safe_open::tests::svg_image_href_reads_data_urls_but_not_files` 에 두었다.

## 2026-11-15: markdown 파싱 전 깊이 검사(MDStudio 보안 점검 M1, docs/93)

- `gpui-component/crates/base/src/text/lumi_safe_parse.rs`(포크가 만든 파일): `to_mdast` 앞에 선형 깊이 검사 `markdown_too_deep` — 블록 인용 `>`·목록 표시·각주 정의 개수 + 들여쓰기(줄마다), 문단 안 `[`·`*`·`_`·`~~` 겹침(종류마다 min(열린 수, 뒤에 올 닫는 수))을 어림해 64(울타리 코드를 무시한 셈은 600)를 넘으면 파싱하지 않고 글 전체를 코드 블록 하나(원문 보기)로 돌려준다. markdown-rs 1.0.0 은 `>` 1만 개에서 스택이 넘쳐 프로세스가 죽고(`catch_unwind` 로 못 잡음), 들여쓴 목록 2천 단계는 60초+ 걸렸다. 규칙은 MDStudio `apps/md-studio/modules/preview/src/depth.rs` 의 사본(포크가 앱 크레이트에 기대지 않게) — 같음은 MDStudio 시험 `preview_ext::depth_tests::depth_guard_matches_fork` 가 본다(포크 크레이트는 워크스페이스 밖이라 따로 시험되지 않는다).
- `gpui-component/crates/base/src/text/mod.rs`(머리 표시): `markdown_too_deep` 를 `pub use` 로 내보낸다(한 줄).

## 2026-11-15: markdown 깊이 검사 우회 막기(MDStudio 보안 재점검, docs/93 3단계)

- `gpui-component/crates/base/src/text/lumi_safe_parse.rs`(머리 표시): 앱 `depth.rs` 와 같게 고쳤다. ① 각주 정의 `[^이름]:` 를 만나면 1로 세고 멈추던 것을, 정의 뒤에 이어지는 표시(`> `·`- `·`1. `·또 `[^b]:`)도 이어 센다(`"[^a]: " + "> "×2만`·`"[^a]: "`×3만 이 통과해 스택 넘침 = 프로세스 종료였다). ② 줄 끝을 `\n` 만이 아니라 `\r\n`·`\r` 로도 나눈다(CR 만 쓴 들여쓴 목록 2천 단계가 한 줄로 읽혀 통과 → 3분+ 멈춤). 판정 일치 시험은 MDStudio `preview_ext::depth_tests::depth_guard_matches_fork`(새 입력 12개).
- `gpui-component/crates/base/src/text/lumi_safe_parse.rs`(머리 표시, 재점검 2): 닫히지 않은 괄호 제목 비용 검사 `paren_title_cost` 를 앱 `depth.rs` 에서 그대로 옮겨 `markdown_too_deep` 에 더했다(`[a](b (`×1만 70KB 파싱 5초 → 원문 보기). 일치 시험은 같은 `depth_guard_matches_fork`.
- `gpui-component/crates/base/src/text/text_view.rs`: 판정은 `default_openable_url` 이 하므로 `is_default_openable_url` 은 시험 전용(`#[cfg(test)]`)으로 — 쓰이지 않는 함수 경고.

## 2026-11-15: DLL 검색 순서·파싱 비용 검사 추가(MDStudio 보안 6단계, docs/93)

- `gpui/gpui-pre-windows/src/util.rs`(머리 표시): `with_dll_library` 의 `LoadLibraryA(이름)` 를 `LoadLibraryExA(이름, None, LOAD_LIBRARY_SEARCH_SYSTEM32)` 로 — 현재 폴더·PATH 의 같은 이름 DLL 을 먹지 않는다. 쓰는 곳은 드라이버 판 조회(`gpu_specs`)의 `nvapi64.dll`·`amd_ags_x64.dll` 뿐(MDStudio 는 부르지 않음).
- `gpui/gpui-pre-windows/src/directx_renderer.rs`(머리 표시): AMD AGS 를 System32 에서 못 찾으면(보통 앱이 함께 싣는 DLL) `dxgi::get_driver_version` 으로 넘어간다(1줄).
- `gpui-component/crates/base/src/text/lumi_safe_parse.rs`(머리 표시, 재점검 3): 앱 `depth.rs` 와 같은 규칙으로 `html_open_cost`(닫히지 않은 HTML 주석·처리 명령·CDATA·선언 훑기 비용, 상한 800만 바이트)와 한 문단 강조·링크 구분 기호 줄기 수 상한(1만)을 `markdown_too_deep` 에 더했다. 일치 시험은 MDStudio `depth_guard_matches_fork`.
- `gpui-component/crates/base/src/text/lumi_safe_parse.rs`(머리 표시, 재점검 4, 2026-11-15): 앱 `depth.rs` 에서 기계적으로 옮겼다. 괄호 제목 비용 검사를 선형으로(`Seek` — 검사 자체가 `](` 8만 번에 2.6초였다), 한 문단 셈을 상태 기계 `Paragraphs` 로(확실히 끊기는 줄에서만 되돌림, 0열 울타리만 건너뜀, 표 행에서 끊지 않음, BOM 뗌), 대괄호·강조 표시 상한(`MAX_PARA_BRACKETS`·`MAX_PARA_MARKS`) 추가. 일치 시험은 MDStudio `depth_guard_matches_fork`(docs/93 7단계).

## 2026-11-17: 편집기 찾기 대소문자 무시를 ASCII 밖 글자에도(MDStudio 찾기 결함)

- `gpui-component/crates/base/src/input/editor/search.rs`(머리 표시): Aho-Corasick 은 ASCII 대소문자만 접어서 `é`·`Σ`·`П` 를 대소문자 무시로 찾지 못했다. 컴파일한 검색어를 `SearchQuery` 로 감싸 대소문자 무시 + ASCII 밖 글자가 든 검색어만 `regex::bytes`(`(?i)`, 이스케이프)로 찾고, 나머지는 예전 그대로 Aho-Corasick. `SearchMatcher::query` 필드는 `pub(crate)` 로(밖에서 쓰는 곳 없음). 편집 둘레 다시 찾기의 여백은 글자 수 × 4바이트. 시험 `case_insensitive_covers_non_ascii_letters`.

## 2026-11-18: 한 줄이 아주 긴 글의 입력·스크롤 막힘(MDStudio 큰 파일 속도)

- `gpui-component/crates/base/src/input/base/element.rs`(머리 표시): `layout_lines` — 한 줄이 시각 행 256개를 넘게 나뉘면(`LAZY_ROWS`) 화면 위·아래 64행(`LAZY_MARGIN`) 안쪽 행만 글자 모양을 잡고 나머지는 길이만 가진 빈 행(`InputLine::blank`)으로 둔다. 한 글자만 쳐도 그 뒤 줄바꿈이 모두 밀려 화면 밖 20만 행을 다시 잡던 것이 원인(20 MB 한 줄 글자당 1.4초). 줄 행은 `InputLine` 으로 바로 만든다(`inline_lines`).
- `gpui-component/crates/base/src/input/editor/display_map/inline_line.rs`: `Content::Text` 를 상자(`Box<ShapedLine>`)로, `Content::Blank` 추가 — 행마다 1 KB 넘는 `ShapedLine` 을 프레임마다 복사하던 비용 제거.

## 2026-11-18: 큰 문서 메모리 — 줄 트리 항목 축소(MDStudio)

- `gpui-component/crates/base/src/input/editor/display_map/text_wrapper.rs`(머리 표시): `LineItem` 을 줄마다 쌓이는 항목답게 작게 — `len`·`indent` 를 `u32`, 시각 행 범위는 여러 행으로 나뉜 줄만 `Box<[Range]>` 로(한 행 줄은 `None` = 0..len). 48 → 24 바이트(100 MB·360만 줄에서 약 85 MB). `LineItem::wrapped_lines()` 는 `WrappedRows` 보기(`len`·`get`·`last`·`iter`)를 돌려준다. 쓰는 곳: `base/element.rs`, `base/state.rs`, `editor/conceal.rs`.

## 2026-11-18: 아주 긴 한 줄의 거터·줄 나눔(MDStudio)

- `gpui-component/crates/base/src/input/base/element.rs`(머리 표시): 줄 번호 거터 `line_numbers` 를 `Vec<(ShapedLine, usize)>` — 줄 번호 모양 하나와 시각 행 수. 이어지는 행마다 빈 `ShapedLine` 을 넣던 것(20만 행 한 줄에서 프레임마다 190ms)을 없앴다.
- `gpui-component/crates/base/src/input/editor/display_map/text_wrapper.rs`(머리 표시): 1MB(`APPROX_WRAP_BYTES`) 넘는 한 줄은 `approx_wrap_boundaries` 로 글자 수 어림 끊기(앞 2048 글자 평균 폭, ASCII 면 곱셈만) — 편집마다 줄 전체를 다시 훑던 비용 제거.

## 2026-11-18: 줄 트리 없는 평면 모드(MDStudio 큰 문서)

- `gpui-component/crates/base/src/input/editor/display_map/text_wrapper.rs`(머리 표시): 줄 바꿈·인라인 요소·줄 배율이 모두 없으면(`wrap_width == None` …) `TextWrapper` 가 줄 트리(`lines`)를 비우고 질의를 원문에서 바로 계산한다(`flat`, 가장 긴 줄은 `flat_longest` 를 편집마다 이어서 갱신, 가장 긴 줄이 고쳐질 때만 한 번 훑음). `line()`/`iter_lines()` 는 `Cow` 를 돌려준다(평면은 줄마다 만든 값, 트리는 빌린 값). 트리가 필요해지면(줄 바꿈 켜기 등) 글 전체로 다시 만든다. 시험 `flat_mode_answers_like_the_tree`(트리 길과 같은 답: 열기·편집 7가지·켜고 끄기). 100 MB·360만 줄 문서의 실사용 메모리 632 → 363MB, 열 때 줄 나눔 계산 없음.
- `display_map.rs`·`wrap_map.rs`: `line()` 반환형 `Option<Cow<LineItem>>`.

## 2026-11-18: 평면 모드 독립 점검 뒤 고침(MDStudio 큰 문서)

- `gpui-component/crates/base/src/input/editor/display_map/text_wrapper.rs`(머리 표시):
  - 평면 모드 조건을 `wrap_width == None` 하나로(전에는 인라인 요소 폭·줄 배율도 비어야 했다). 둘은 끊을 자리를 정할 때만 쓰여 폭이 없으면 답이 같다 — 실시간 미리보기를 켠 32~64 MB 문서가 감춘 표기·제목 배율 때문에 줄 트리를 통째로 다시 만들던 것을 없앴다(50 MB: 실사용 362 → 234 MB). `set_inline_metrics` 는 폭이 없으면 다시 끊지 않는다.
  - `update_flat`: 가장 긴 줄이 고쳐져도 새 줄이 옛 길이 이상이면 다시 훑지 않는다(가장 긴 줄에서 글자를 칠 때마다 글 전체를 훑던 것), 같은 길이면 앞 줄을 고른다(줄 트리와 같은 행 번호), 한 번에 4096줄 넘게 바뀌면 통째로 한 번 훑는다(`FLAT_RESCAN_ROWS`).
  - `approx_wrap_boundaries`: 넓은 글자(U+1100 부터)를 두 칸으로 센다(`approx_units`) — 영문으로 시작해 한글이 이어지는 1 MB 넘는 줄에서 행이 폭의 두 배가 되어 오른쪽이 잘리던 것.
  - 시험: `flat_mode_matches_the_tree_under_random_edits`(무작위 편집 3,600번, 줄 바꿈 켜고 끄기·인라인 요소·줄 배율 포함), `approx_wrap_counts_wide_chars_as_two`.

## 2026-11-19: HTML 표 `rowspan`/`colspan` 열 맞춤(MDStudio 미리보기 docs/98 #32)

- `gpui-component/crates/base/src/text/format/lumi_table_span.rs`(새 파일): 행 묶음(`thead`/`tbody`/`tfoot`, 묶음 없는 `tr`)마다 브라우저 표 모델처럼 칸의 열 위치를 잡고, 병합으로 덮인 자리에 빈 칸을 넣어 행마다 칸 수를 맞춘다(병합 칸 뒤 칸·위에서 내려온 칸 아래 행 칸이 왼쪽 열로 밀려 값이 틀린 열에 놓이던 것). 병합 자체는 그리지 않는다 — 표는 행마다 독립된 flex 줄이고 행 가상화·칸 번호 기반 선택/복사가 이 구조에 기댄다. 값 규칙: 숫자 앞부분만 읽음, 0·음수·글자는 `colspan` 1, `colspan` ≤ 1000 이고 구조 열 수(colspan 을 1 로 본 열 수) 이내, `rowspan` 0 = 묶음 끝까지, ≤ 65534, 묶음을 넘지 않음, 행마다 빈 칸은 `max(구조 열 수, 1000)` 열까지. 병합이 없는 표는 칸을 그대로 옮긴다. 시험 7개.
- `gpui-component/crates/base/src/text/format/html.rs`(머리 표시): 칸마다 `colspan`·`rowspan` 속성을 함께 모으고 표를 위 모듈로 배치. 빈 `<td></td>` 를 건너뛰지 않는다(뒤 칸이 왼쪽 열로 밀렸다). `<tfoot>` 의 행을 읽는다(전에는 통째로 버려졌다). 마크다운(GFM) 표는 이 경로를 지나지 않는다.

## 2026-11-19: 표 칸이 오른쪽 공간이 남는데도 접히던 것(MDStudio 미리보기 docs/98)

- `gpui-component/crates/base/src/text/node.rs`(머리 표시): `measure_table_text_columns` 가 칸 글의 줄마다 앞뒤 공백을 잘라 내고(`trim`) 쟀는데, 칸은 그 공백을 그대로 그린다(`<br>` 앞뒤 공백 `a <br> b`, `&nbsp;`, 지운 HTML 주석 앞 공백). 내용 폭 표는 열 최대 폭 = 잰 폭이라 공백 한 칸만큼 모자라 마지막 낱말이 다음 줄로 접혔다(오른쪽은 비어 있음). 줄을 자르지 않고 그대로 잰다(공백뿐인 줄은 예전처럼 건너뜀). 시험 `table_columns_cache_preserves_plain_widths_and_clones` 의 기대 폭을 공백 포함으로 고침.
- `gpui-component/crates/base/src/text/lumi_table_look.rs`: 시험 `cells_do_not_wrap_when_the_table_has_room`(1200px 창, MDStudio 칸 여백·굵은 머리글로 꾸밈 칸 7가지 — 행 높이가 한 줄/두 줄 기준을 넘지 않는지). 고치기 전 실패 확인.

## 2026-11-19: HTML 블록 안 `<sub>`/`<sup>` 를 인라인 플러그인에(MDStudio 미리보기 docs/98 #27)

- `gpui-component/crates/base/src/text/format/lumi_html_script.rs`(새 파일): `<sub>`/`<sup>` 요소의 글(안쪽 태그는 글만, 공백 묶음 한 칸)을 이름 `sub`/`sup` 인 `MdxJsxTextElement`(자식 = 글 하나, 위치 없음)로 만들어 `MarkdownExtensions::parse_inline` 에 묻고, 맡는 플러그인이 있으면 그 개체 노드(`InlineNode::custom`)를 돌려준다. 없거나 글이 비면 `None`. 시험 3개(HTML 문단·표 칸·`<b>` 안, 중첩, 플러그인 없음·빈 첨자).
- `gpui-component/crates/base/src/text/format/html.rs`(머리 표시): 인라인 분기에 `sub`/`sup`(위 모듈 → 없으면 예전처럼 글자), 플러그인을 묻도록 `parse_paragraph`·`parse_table_row`·`parse_table_cell` 과 안쪽 `merge_children_with_mark` 에 `&MarkdownExtensions` 인자(호출부는 `cx.markdown_extensions`), `merge_children_with_mark` 가 플러그인 개체 노드를 글로 녹이지 않고 바깥 꾸밈만 얹어 그대로 둔다(`<b>CO<sub>2</sub></b>`). 플러그인을 걸지 않은 앱은 동작이 같다.
- `gpui-component/crates/base/src/text/node.rs`(머리 표시): 원문 자리(span)가 없는 HTML 표 칸은 칸 래퍼에 `("lumi-cell", 칸 번호)` id, HTML 블록(`BlockNode::Root`) 자식은 `("lumi-html-child", 자리)` id 래퍼를 단다. 전에는 이들 문단의 인라인 흐름 id 가 모두 `"p"` 라 플러그인 개체(첨자)가 든 칸·문단이 둘 이상이면 같은 프레임 상태를 나눠 써서 릴리스에서 `inline_flow.rs` `items[item_ix]` 범위 넘침, 시험에서 `inline element painted once per frame` 로 죽었다(앱 UI 시험 `html_sub_sup_and_dl_render_in_the_preview` 로 재현·확인). 마크다운 표·문단(원문 자리 있음)은 그대로.

## 2026-11-19: 소프트 줄 바꿈 이어지는 행 — 들여쓰기 글자·띠 장식(MDStudio 실시간 미리보기 인용 막대가 접힌 행에서 끊기던 것)

- `gpui-component/crates/base/src/input/editor/continuation_rows.rs`(새 파일): `InputBaseState::set_wrap_indent_chars(chars)` — `WrappingIndent::Same` 일 때 공백 말고도 줄 앞 들여쓰기로 셀 글자(빈 글 = 공백만, 기본·예전과 같음, 바뀌면 줄 바꿈이 켜져 있을 때만 다시 끊음). `continuation_strip_bounds()` — 지난 프레임에 그린 띠(창 좌표, 시험·앱 확인용). `strip_rects` — 띠 기하. 시험 `continuation_rows_tests.rs`(새 파일, 2개: 기본 불변·들여쓰기·띠 위치/높이, 덧그림 칸 줄).
- `gpui-component/crates/base/src/input/editor/display_map/text_wrapper.rs`(머리 표시): `indent_chars` 필드·`set_indent_chars`, 줄 앞 들여쓰기 계산을 `indent_prefix`(공백 + 모음 글자, `MAX_INDENT` 글자까지) 하나로 — 정확한 길(`measured_wrap_boundaries`)·글자 폭 표 길(`table_wrap_boundaries`)이 같은 규칙(두 함수에 `extra_indent` 인자). 인라인 요소(감춘 표기·덧그림 칸)가 든 줄은 gpui 줄 나눔기가 앞 공백만 보므로 `element_line_indent` 로 앞부분 폭(요소 폭 + 글자 폭)을 공백 칸으로 올려 `IndentAdjustment::ExtraColumns` 로 비우고, 들여쓰기 글자 수를 앞부분 전체로 바꾼다(앞부분 끝에 걸친 요소는 그 앞에서 자름). 모음이 비면 세 길 모두 예전과 같다. 평면 모드(줄 바꿈 꺼짐)는 영향 없음. 시험 2개(`indent_chars_extend_the_continuation_indent` — 두 길 같은 답·기본 불변·None 무시, `element_line_indent_counts_element_widths`), 기존 시험 호출에 빈 모음 인자.
- `wrap_map.rs`·`display_map.rs`(머리 표시): `set_indent_chars` 넘기기(바뀌었을 때만 접기 투영 다시 만듦).
- `gpui-component/crates/base/src/input/editor/decorations.rs`(머리 표시): `RangeDecorationStyle::ContinuationStrip { dx, width }` — 범위 시작이 든 버퍼 줄의 이어지는 행(둘째 행부터)에 세로 띠를 행 높이 전체로. x = 첫 행에서 범위 시작 글자의 x + `dx`. 이어지는 행 들여쓰기(`wrap_indent`) 안에 다 들어갈 때만 칠한다(글자를 덮지 않게). 첫 행은 칠하지 않는다(앱 표지 자리).
- `gpui-component/crates/base/src/input/base/element.rs`(머리 표시): `layout_range_decorations` 에 위 스타일 칠하기(채우기 경로, 다른 바탕 채우기와 같은 층).
- `gpui-component/crates/base/src/input/mod.rs`(머리 표시): `continuation_rows` 모듈.

## 2026-11-19 (2): 줄별 이어지는 행 들여쓰기·줄 앞 탭·블록 전체 높이·배율 줄 북마크 칸(MDStudio 접힌 행 장식 점검 docs/99 결함)

- **바꿈(위 절의 대체)**: `set_wrap_indent_chars(chars)`(글자 모음)를 없애고 `InputBaseState::set_wrap_hang_indents(ranges: Vec<Range<usize>>)`(`continuation_rows.rs`)로 바꿨다 — 각 범위 = 줄 처음..그 줄 이어지는 행이 시작할 바이트(줄별 매달린 들여쓰기). 글자 모음으로는 `1.`·`- [ ]` 같은 목록 표지를 가를 수 없어서다. 들여쓰기 = 줄 앞 공백·탭과 앱 범위 중 긴 쪽(`MAX_INDENT` 글자까지, 글자 경계로 자름). 줄 처음에서 시작하지 않거나 빈 범위는 버린다. 범위는 편집을 따라간다(닿은 범위는 버림 — 앱이 다시 정함, 인라인 요소 폭과 같은 규칙 `adjust_hang_indents`). 바뀐 줄만 다시 끊는다. 범위가 없으면(기본) 예전과 같다(+ 아래 탭 규칙). 평면 모드(줄 바꿈 꺼짐) 영향 없음.
  - `text_wrapper.rs`(머리 표시): `indent_chars` → `hang_indents` 필드·`set_hang_indents`·`adjust_hang_indents`·`hang_at`, `indent_prefix`/`measured_wrap_boundaries`/`table_wrap_boundaries`/`element_line_indent` 의 글자 모음 인자를 줄별 바이트 수 `hang` 으로. 세 끊기 길 같은 규칙.
  - `wrap_map.rs`(편집 따라가기 `adjust_hang_indents` 호출)·`display_map.rs`(머리 표시 갱신): `set_indent_chars` → `set_hang_indents`.
- **줄 앞 탭**(`text_wrapper.rs` `indent_prefix`): 공백과 함께 `'\t'` 도 이어지는 행 들여쓰기로 센다. 폭은 실제 탭 폭 — 정확한 길은 잰 폭, 표 길은 글자 폭 표, 인라인 요소 줄은 `element_line_indent` 가 탭 폭을 공백 칸으로 올려 `ExtraColumns`(예전엔 탭 줄의 이어지는 행이 0칸).
- **블록 전체 높이**(`blocks.rs`·`row_heights.rs` 머리 표시): `EditorBlock::with_total_height(lines)`/`total_height()`(필드 `total_milli`) — 덮는 줄 + 빈 칸 전체 높이. 빈 칸 = 전체 − 덮는 줄의 지금 표시 높이(소프트 줄 바꿈 행 × 글자 배율) − `rows_below`(0 아래 없음, `DisplayMap::block_extra_below` — `frac_rows`·블록 배치가 같은 값). 늘 덮은 블록(`pinned && cover` + 전체 높이)의 줄은 끊지 않는다(`line_scales_from_blocks` 가 배율 자리에 `NO_WRAP_SCALE` = 0, `TextWrapper::_update` 가 그 줄 폭 없음) — 원문이 보이지 않으니 접힌 행이 블록 높이만 키웠다. 붙박이를 풀면 다시 끊는다. 쓰지 않으면 예전과 같다.
- **배율 줄 북마크 칸**(`bookmark_click.rs`·`element.rs` 머리 표시): `bookmark_gutter_line_at` 과 마우스 올림 흐린 기호의 줄 판정 높이를 `line_height × 행 수` → `row_height(line_height) × 행 수`(줄 글자 배율 반영). 배율 줄 아래쪽(배율 1.6 이면 약 37%)이 반응하지 않던 것.
- 시험: `continuation_rows_tests.rs`(머리 표시 갱신, 새 API·목록 표지/할 일 칸·편집 따라가기·`- > 인용` 띠·줄 앞 탭 — 4개 추가/바꿈), `text_wrapper.rs`(`hang_indent_extends_the_continuation_indent`·`leading_tabs_indent_continuation_rows`·`element_line_indent_counts_element_widths` 갱신, 표 길 시험의 들여쓰기 폭에 탭), `blocks_tests.rs`(`total_height_absorbs_wrapped_cover_rows`), `bookmark_click_tests.rs`(머리 표시, `scaled_row_gutter_cell_covers_the_whole_row`).

## 2026-11-19 (3): 탭 하나 = 다음 탭 위치까지 폭(MDStudio docs/99 「탭 폭」 — 예전엔 글꼴 탭 글리프라 공백 한 칸 폭)

- 원인: 편집기가 줄을 모양 잡을 때 탭을 따로 다루지 않아 글꼴의 탭 글리프(공백 폭)가 쓰였다. 상태 표시줄 열·글 영역 기하·들여쓰기 안내선·열 블록은 `tab_size` 칸으로 셈해 화면과 어긋났다.
- `gpui-component/crates/base/src/input/editor/display_map/tab_stops.rs`(새 파일): `tab_advance(x, tab)`(줄 처음부터의 x 에서 다음 탭 위치까지, 위치 위면 한 탭 전체), `with_tabs(line, elements, tab, measure)`(탭을 인라인 요소 `(범위, 폭)` 로 만들어 기존 요소와 시작 순으로 합침 — 요소 안 탭은 요소 몫, 앞 글 폭은 바이트 범위로 잰다), `line_width`, `has_tabs`(64 KiB 넘는 줄은 예전처럼 글리프 — 아주 긴 줄의 화면 둘레 행만 모양 잡는 길을 지킨다). 탭 위치 간격 = 공백 폭 × `tab_size`, 위치는 **논리 줄 처음부터**(접힌 이어지는 행은 펼친 줄에서 받은 폭 그대로). 시험 4개.
- `text_wrapper.rs`(머리 표시): `tab_size` 필드·`set_tab_size`(바뀌면 줄 바꿈이 켜져 있고 글에 탭이 있을 때 모두 다시 끊음). 끊기 세 길: 인라인 요소 줄은 탭을 요소로 합쳐 gpui 줄 나눔기에(`element_line_indent` 도 탭 요소 폭을 씀), 요소 없는 탭 줄은 정확한 길을 바이트 범위로 재는 `measured_wrap_boundaries_by`(기존 `measured_wrap_boundaries` 는 그 얇은 겉), 큰 문서 표 길은 `table_wrap_boundaries_tabs`(누적 폭에서 탭 위치, 기존 `table_wrap_boundaries` 는 시험 전용 겉 — 탭 간격 0). 1 MiB 넘는 줄의 어림 끊기는 그대로. 탭 없는 줄은 예전과 같은 길. 시험 `tab_stops_wrap_the_same_in_measured_and_table_paths`.
- `wrap_map.rs`·`display_map.rs`(머리 표시): `set_tab_size` 넘기기(바뀌었을 때만 접기 투영 다시 만듦).
- `editor/conceal.rs`(머리 표시) `layout_line`: 탭 든 줄도 조각 배치 — 탭 = `with_tabs` 폭의 빈 조각(감춘 표기·덧그림 칸과 한 목록), 탭 간격은 그 줄 글자 크기(배율 줄 포함)의 공백 폭으로. 탭 조각은 그 자리 글의 바탕색(인라인 코드·형광)을 잇는다. 탭 없는·감춤 없는 줄은 예전처럼 `None`(평범한 길).
- `display_map/inline_line.rs`(머리 표시): `InlineFragment::background` — 글 없는 조각 바탕을 배경 그리기 때 조각 폭만큼 칠함(나머지 조각은 `None`).
- `base/element.rs`(머리 표시): prepaint 가 `mode.tab_size()` 를 `DisplayMap::set_tab_size` 로 넘김(설정이 바뀌면 다음 프레임에 다시 끊음), 토큰 줄 조각에 `background: None`, 줄 바꿈 꺼짐의 가장 긴 줄 폭에 탭 반영(`LongestLineKey::tab_size`)·보이는 줄이 더 넓으면 그 폭까지 가로 스크롤.
- 캐럿 이동·누르기(탭 가운데 기준)·선택·찾기 강조·`range_to_bounds`·공백 표시(탭 화살표는 탭 칸 시작)·이어지는 행 들여쓰기는 모두 조각 x 를 써서 같은 폭이다. 들여쓰기 안내선·상태 표시줄 열·고정 스크롤 띠는 원래 `tab_size` 칸이라 이제 화면과 맞는다.
- 손대지 않음: 한 줄 입력란·토큰 줄(인라인 토큰)의 탭, `TextView`(미리 보기) 코드 블록 탭 — docs/99 「탭 폭」 참고.
- 시험: `base/tab_stops_tests.rs`(새 파일, `state.rs` 시험 모듈에 연결 — 머리 표시): 탭 위치 x(`\tX`·`\t\tX`·`a\tX`·한글 뒤·`abcd\tX`·`  \tX`·간격 8로 바꾸기), 캐럿 왼쪽/오른쪽·누르기·선택 폭, 감춘 표기·덧그림 칸과 섞임, 줄 바꿈(탭 들여쓴 줄 이어지는 행·탭 많은 줄이 폭을 넘지 않음). 수정 전 4개 모두 실패.

## 2026-11-19 (4): 미리 보기(TextView) 탭 = 다음 탭 위치까지 폭(MDStudio docs/99 「탭 폭」 후속 — 예전엔 글꼴 탭 글리프라 DirectWrite 에서 폭 0)

- 방식: 원문 탭은 그대로 두고 **모양 잡은 줄(`LineLayout`)의 글리프 x 만 민다**(탭을 공백으로 펼치지 않음). 그래서 줄 나눔(`compute_wrap_boundaries`)·누르기(`index_for_position`)·자리(`position_for_index`)·선택 칠하기·바탕·밑줄이 모두 같은 레이아웃을 쓴다. 규칙은 편집기(`display_map/tab_stops.rs`)와 같다 — 탭 위치 간격 = 그 탭 자리 글꼴의 공백 폭 × `tab_size`, 줄 처음부터, 위치 위에서 시작한 탭은 한 탭 전체.
- `gpui/gpui-pre/src/text_system/lumi_tab_stops.rs`(새 파일): `tab_stop_advance(x, tab)`, `apply_tab_stops(layout, text, tab_width)`(탭 글리프가 없거나 폭이 무엇이든 탭 뒤 글리프를 다음 위치로; 글리프가 글 순서가 아닌 줄(RTL)은 그대로). `#[doc(hidden)] pub` — gpui 자체 lib 시험이 이 포크에서 빌드되지 않아 시험은 gpui-base 에 둔다.
- `gpui/gpui-pre/src/style.rs`(머리 표시): `TextStyle::tab_size: Option<usize>`(기본 `None` = 예전 그대로). `styled.rs`(머리 표시): `Styled::tab_size(n)`.
- `gpui/gpui-pre/src/text_system/line_layout.rs`(머리 표시): `layout_line_tabs`·`layout_wrapped_line_tabs`(옛 `layout_wrapped_line` 은 유일한 호출처가 바뀌어 이름만 바꿈), 캐시 키 `CacheKey`·`CacheKeyRef` 에 `tab_size`. 탭 없는 줄은 `tab_size` 를 `None` 으로 바꿔 같은 캐시 칸을 쓴다(바이트 검사 한 번 말고 비용 없음). 탭 폭은 탭이 든 글꼴 줄(`FontRun`)의 공백 글리프 advance × 칸 수.
- `gpui/gpui-pre/src/text_system.rs`(머리 표시): `WindowTextSystem::shape_text_tabs`·`shape_line_tabs`·`layout_line_tabs`(옛 함수는 `None` 으로 부르는 겉). `elements/text.rs`(머리 표시): `StyledText` 가 `TextStyle::tab_size` 로 모양 잡음.
- `gpui-component/crates/base/src/text/text_view.rs`(머리 표시): 뿌리 div 에 `.tab_size(DEFAULT_TAB_SIZE)`(4, 쓰는 쪽 `.tab_size(n)` 이 `refine_style` 로 덮음). 복사(`Copy` 동작)가 앞뒤 공백을 덜 때 탭은 남김(`copied_text` — 예전 `trim()` 은 코드 줄 `\tX` 를 고르면 탭을 지웠다).
- `text/inline_flow.rs`(머리 표시): 인라인 코드·그림 섞인 문단(흐름)의 조각 재기·끊기 확인을 `shape_line_tabs`/`layout_line_tabs` 로 — 조각을 그리는 `Inline` 과 같은 규칙(조각 처음부터).
- `text/node.rs`(머리 표시) `measure_table_text_columns`: 칸 폭을 `layout_line_tabs` 로 재 그릴 때와 같게(안 그러면 탭 든 칸이 좁게 재져 접혔다).
- 시험 `text/lumi_tab_stops_tests.rs`(새 파일, `text/mod.rs` 에 연결 — 머리 표시) 8개: 탭 위치 x(`\tX`·`\t\tX`·`ab\tX`·`abcd\tX`·간격 8·둘째 줄·탭 없는 줄), 누르기·자리, `apply_tab_stops`(탭 글리프 없음·0·10·55px, RTL·탭 없는 줄 그대로), TextView 코드 블록·인라인 코드·문단 행 폭이 공백 넣은 줄과 같음 + 끌어 고르기 `\tX`, 표 칸이 접히지 않음(재기를 되돌리면 실패 확인), 복사 글 탭 유지.
- 손대지 않음: 줄 자르기(`text_overflow` 말줄임)의 `LineWrapper` 경로, 흐름(`InlineFlow`) 조각 사이 탭 위치(조각마다 처음부터 셈 — 인라인 코드 앞뒤 일반 글의 탭은 줄 처음 기준이 아니다).

## 2026-11-19 (5): 편집기 이모지 — VS16·ZWJ·키캡 자소를 이모지 글꼴로 따로 모양 잡은 조각(MDStudio docs/99 「편집기 이모지」)

- 원인(DirectWrite + 고정폭 편집기 글꼴 D2Coding): `❤️`·`⚠️` 는 D2Coding 에 흑백 글리프(`U+2764`·`U+26A0`)가 있어 대체 글꼴로 넘어가지 않고, 키캡 `1️⃣` 은 숫자만 D2Coding 이라 `U+20E3` 과 겹치고, ZWJ `👨‍👩‍👧` 은 이웃 한글의 문자 체계로 묶여 한 사람만 그려진다. 컬러 그리기 길(`paint_emoji`)은 막혀 있지 않다 — 대체 글꼴로 넘어간 `😀`·`👍🏽` 는 이미 컬러다(미리보기 docs/98 6.5 와 같은 원인).
- `gpui-component/crates/base/src/input/editor/display_map/emoji_runs.rs`(새 파일): `needs_emoji_font`(MDStudio 미리보기 `md-studio-preview` `emoji.rs` 와 같은 판정 — 앱 시험이 둘을 맞춰 봄), `has_presentation_marks`(VS16·ZWJ·키캡 UTF-8 바이트 빠른 검사, 64 KiB 넘는 줄은 아님), `emoji_ranges`, `emoji_font`(Windows 「Segoe UI Emoji」·macOS 「Apple Color Emoji」·그 밖 「Noto Color Emoji」, `EMOJI_FONT_FAMILY`), `with_emoji`(감춘 범위·덧그림 칸과 겹치면 그 요소 몫), `snap_out_of_emoji`. 시험 4개. `needs_emoji_font`·`EMOJI_FONT_FAMILY` 는 `gpui_base::input`·`gpui_component::input` 으로 공개.
- `display_map/text_wrapper.rs`(머리 표시): 그런 자소를 이모지 글꼴로 잰 폭의 인라인 요소로 끊는다(요소 줄 길 — 탭·감춘 범위와 합쳐짐). 표식 바이트가 없는 줄은 바이트 검사 한 번.
- `editor/conceal.rs`(머리 표시) `layout_line`: 그런 자소가 든 줄도 조각 배치 — 자소는 이모지 글꼴로 혼자 모양 잡은 글 조각(색·바탕은 그 자리 강조 그대로, 컬러 글리프는 글자색을 쓰지 않는다), 폭 = 그 모양 폭(줄 나눔과 같음), 탭 위치 계산에 그 폭이 들어간다.
- `display_map/inline_line.rs`(머리 표시): 글리프 덩어리 하나인 글 조각은 누르기를 가운데 기준으로(gpui 는 마지막 글리프 시작을 넘으면 늘 끝을 돌려줬다), 시험용 `fragments_for_test`.
- `base/state.rs`(머리 표시): 캐럿 왼쪽/오른쪽·Backspace/Delete(`previous_boundary`·`next_boundary`)가 이모지 자소 안에 서지 않는다(`snap_out_of_emoji` — 그 자소만, 한 줄 입력란은 그대로).
- `input/mod.rs`·`component/src/input/mod.rs`(머리 표시): 공개 내보내기.
- 손대지 않음: 토큰 줄(인라인 토큰)·한 줄 입력란의 이모지, 국기(Windows 이모지 글꼴에 국기 글리프가 없어 `KR` 글자 — 미리보기와 같음), 그 밖 여러 코드포인트 자소(`👍🏽`·국기)의 캐럿은 예전처럼 글자 단위.
- 시험 `base/emoji_runs_tests.rs`(새 파일, `state.rs` 시험 모듈에 연결) 4개: 이모지 글꼴만 다른 번호·폭을 주는 시험 글자 체계로 — 이모지 조각 글꼴·폭·`😀`/글자 표현 `❤`/표식 없는 줄은 예전 길, 캐럿·누르기·선택 폭·Backspace, 탭 위치·감춘 표기와 섞임, 줄 바꿈 폭. 이모지 처리를 끄면 4개 모두 실패.

## 2026-11-19: resvg 판 맞춤(실행 파일 크기)
- `gpui-component/crates/component/Cargo.toml`(주석 표시): Windows 전용 의존 `resvg` 0.45.1 → 0.46.0 — gpui-pre·`md-studio-render` 와 같은 판. 쓰는 곳은 `native_menu/windows.rs` `rasterize_svg` 하나(`usvg::Tree::from_data`·`tiny_skia::Pixmap`·`resvg::render`, 두 판 API 같음). MDStudio 실행 파일에서 resvg·usvg 0.45 와 그 아래 svgtypes 0.15·kurbo 0.11·zune-jpeg 0.4·gif 0.13·imagesize 0.13 한 벌이 빠진다(약 1MB, docs/94 「크기 최적화(2026-11-19)」).

## 2026-11-20: 실행 파일 밖(앱 모듈 DLL) tree-sitter 문법(MDStudio.Highlight.dll) — 2026-11-22 되돌림
- **되돌렸다(2026-11-22, 앱 정적 링크 결정, docs/94 12.13)**: 세 파일 모두 이 변경 전(`edc88505^`)과 같다. 아래는 당시 기록이다.
- `gpui-component/crates/component/src/highlighter/lumi_dynamic_grammar.rs`(새 파일): `set_grammar_resolver(Option<GrammarResolver>)` — 레지스트리가 모르는 언어 이름을 물을 때 부를 앱 함수(그 이름을 알면 `register` 하고 정식 이름을 돌려준다, 별칭 처리 포함). `dynamic_grammar_config(name, language, …)` — 바깥에서 받은 문법·쿼리로 `GrammarConfig` 를 만들되 정적 문법과 같은 앞 규칙(`lumi_highlight_extra::prefix`)을 붙인다. 시험 2개.
- `highlighter/registry.rs`(머리 표시): `LanguageRegistry::language` 가 등록된 이름·별칭에서 못 찾으면 잠금을 놓은 뒤 위 함수에 묻고 돌려받은 정식 이름으로 다시 찾는다(원래 몸통은 `registered_language` 로). 함수가 없으면 예전과 같다.
- `highlighter/mod.rs`(머리 표시): 모듈 등록·`GrammarResolver`·`dynamic_grammar_config`·`set_grammar_resolver` 공개.
- 쓰는 곳: MDStudio `apps/md-studio/src/highlight_dll.rs` — Markdown·JSON·JavaScript 밖 18종을 `MDStudio.Highlight.dll`(C ABI)에서 처음 필요할 때 싣는다(docs/94 12절).
- 시험: 포크 `cargo test -p gpui-component --lib` 은 이 변경 전부터 컴파일되지 않는다(`text/compat.rs` 가 가져오지 않은 `examples/fixtures/test.md` 를 `include_str!`) — 새 시험 2개는 돌리지 못했고, 같은 길은 MDStudio 시험(`highlight_dll::tests`·`code_colors::tests` 등)이 덮는다.

## 2026-11-20: 찾기 패널 바꾸기 버튼 시험 선택자(MDStudio 따라하기 07)
- `gpui-component/crates/component/src/input/search.rs`(머리 표시): [바꾸기]·[모두 바꾸기] 버튼에 `debug_selector`(`search-replace-one`·`search-replace-all`)만 더했다. 동작·모양은 같다. MDStudio 시나리오 `tut-07-import` 가 사람처럼 [모두 바꾸기]를 누른다.

## 2026-11-20: 코드로 여는 열 블록(MDStudio MCP `select` block=true)
- `gpui-component/crates/base/src/input/base/column_block_api.rs`(새 파일, `input::column_block_api`): `InputBaseState::select_column_block(anchor, anchor_past_end, head, head_past_end, cx)` — 두 바이트 자리(+ 줄 끝 너머 화면 칸 수)를 마우스 Alt+Shift+끌기와 같은 `build_columnar_selection` 에 넘긴다. 칸은 화면 칸(한글·전각 2칸, 탭은 다음 탭 위치), 짧은 줄은 줄 끝까지, 줄은 화면 행(접힌 줄은 건너뛰고 자동 줄 바꿈이면 한 줄이 여러 행). 블록 상태(`has_column_block`·복사·Backspace·입력)는 끌기로 만든 것과 같다. 한 줄 입력란은 그대로.
- `input/mod.rs`(머리 표시): 모듈 등록만. 키·동작 변경 없음.
- 시험: MDStudio `ui_tests::mcp_review::select_block_is_the_editor_column_block`(Alt+Shift+↓↓→→ 로 만든 블록과 caret_ranges 가 같음, 한글 2칸, 가상 열, 입력이 줄마다 들어감). 포크 안 시험은 더하지 않았다.

## 2026-11-23: 고정 스크롤 띠 줄 문맥 메뉴용 조회(SQLStudio — docs/55 갭 12 남은 것)
- `base/src/input/editor/sticky_scroll.rs`(이미 lumiStudio 새 파일): `EditorState::sticky_range_at(Point)`(지난 프레임 띠에서 그 점 아래 머리 줄의 범위), `line_span(line, end_line)`(범위 바이트 구간 — 블록 고르기), `sticky_go(line)`(머리 줄로 이동, 기존 `sticky_jump`의 공개 입구). 그리기·누르기 동작 변경 없음 — 메뉴는 앱의 편집기 문맥 메뉴가 띠 위 오른쪽 누르기일 때 채운다.
- 시험: 통합 `component/tests/lumi_sticky_scroll.rs` `range_under_the_band_and_its_span`.

## 2026-11-23: 그린 화면의 debug_selector 자리 읽기
- `gpui/gpui-pre/src/window.rs`: `Window::debug_bounds(selector)` 공개 메서드(마지막 그린 화면의 `debug_selector` 자리, 개발 빌드 + `test-support`에서만 기록 — 그 밖에는 `None`). SQLStudio `dev-ui` 화면 점검(`apps/sql-studio/src/dev_script.rs`)이 이름으로 요소를 누르는 데 쓴다.

## 2026-11-24: Markdown 코드 블록 — 미리 보기 별칭, 인용·목록 안 블록(docs/24 'Markdown 코드 블록 언어별 색')
- `component/src/text/mod.rs`(머리 표시): 미리 보기(`TextView`) 코드 블록도 info string 을 `fence_language`로 맞춘 뒤 문법·대체 강조기를 찾는다(`SQL`·`pgsql`·`{.sql}`
  → sql, `JS` → javascript — 예전엔 `Language::from_name` 별칭만). 대체 강조기는 맞춘 이름 → 쓴 그대로 차례. `component_code_block_highlighter`는 시험용으로
  `pub`(`#[doc(hidden)]`). `highlighter/mod.rs`: `lumi_fence_lang` 모듈 `pub(crate)`.
- `highlighter/highlighter.rs`(머리 표시): 새 속성 `injection.exclude-children` — 잡은 노드 범위에서 이름 있는 자식 범위를 뺀 조각들(tree-sitter 기본
  `include-children` 없음과 같은 뜻, 이 속성이 있는 패턴만). `languages/markdown/injections.scm`(머리 표시): 코드 블록 층에 이 속성 — 인용(`>`)·목록 안 코드 블록의
  줄 앞 `block_continuation`(`> `·들여쓰기)이 SQL 등 층에 들어가 둘째 줄부터 색이 깨지던 것(`> FROM` → 문법 오류).
- 시험 `component/tests/lumi_md_fence.rs` +2(`preview_code_blocks_use_the_same_aliases`·`quoted_and_listed_blocks_skip_the_line_prefixes`). `lumi_js_sql`·`lumi_xml_sql`·
  `lumi_xml_lang` 그대로 통과. `lumi_proc_sql::c_code_comments_strings_stay_c`는 이 변경 전에도 실패했다 — 2026-11-12 `lumi_highlight_extra`가 C 기본형(`int`)을 `keyword`로 바꾼 뒤 기대값(`type`)을
  고치지 않은 것이라 시험을 `keyword`로 고침. 포크 통합 시험 10개 파일 모두 통과.

## 2026-11-24: 연동 편집 + IME(SQLStudio 별칭·CTE·열 별칭 연동 편집, docs/24 '별칭 연동 편집')
- `base/src/input/base/linked_edit.rs`: `begin_linked_composition`(조합 시작 때 — 아직 옛 이름일 때 — 묶음을 provider 로 찾음)·`sync_linked_after_composition`
  (확정 뒤 짝 자리 중 다른 것을 primary 글로, `accept`가 막으면 그대로, 캐럿 유지). 예전에는 조합 글이 연동 편집을 거치지 않아 한글로 고친 이름이 다음 영문
  입력 때까지 참조에 가지 않았다.
- `base/src/input/base/state.rs`(머리 표시): `replace_and_mark_text_in_range` — 조합 시작 때 위 찾기, 조합 글 편집도 `remap_linked`(조합 편집은
  `replace_text_in_ranges`를 거치지 않는다). `replace_text_in_range` 조합 확정 자리에서 `sync_linked_after_composition`(같은 트랜잭션 = 실행 취소 한 번).
- 시험: 앱 `ui_tests/alias_link.rs::hangul_composition_commits_follow_into_references`. 포크 통합 시험 10개 파일·앱 전체·MDStudio 전체 통과.

## 2026-11-25: 모니터 장치 키(창 위치에 모니터 기억, docs/24 '창 위치 복구')
- 원본 `PlatformDisplay::uuid`는 Windows 에서 GDI 출력 이름(`\\.\DISPLAY1`)의 v5 해시라 같은 단자에 다른 모니터를 꽂아도 같고, `DisplayId`는 HMONITOR 라 연결이 바뀔 때마다 달라진다.
- `gpui-pre/src/platform.rs`: `PlatformDisplay::monitor_key(&self) -> Option<String>` 추가 — **기본 구현 `None`**(macOS·Linux·웹·시험 백엔드는 그대로). 머리 표시.
- `gpui-pre-windows/src/lumi_monitor_key.rs`(새 파일) + `gpui_windows.rs`의 `mod` 한 줄 + `display.rs`의 위임 메서드: 그 출력에 붙은 첫 활성 모니터의 장치 인터페이스 경로(`EnumDisplayDevicesW(szDevice, i, EDD_GET_DEVICE_INTERFACE_NAME)` → `DeviceID`, 예 `\\?\DISPLAY#DEL40F4#5&…&UID4352#{e6f07b5f-…}`). 머리 표시.
- 셸(`lumi_shell::window_place`)은 키를 `monitor:<경로>` → `uuid:<UUID>` 차례로 쓴다. 실제 모니터 교체·재부팅 뒤 같은 값인지는 **미확인**(이 PC 에서는 컴파일과 셸 순수 함수 시험만).

## 2026-11-25: 활성 들여쓰기 안내선(캐럿이 든 블록, Delphi·VS Code 식, docs/04 8.8절)
- `base/src/input/editor/indent_guides.rs`(우리 파일): `active_guide`(캐럿 줄의 머리·꼬리·몸통·빈 줄 규칙으로 열을 고르고 그 열 안내선이 이어지는 버퍼 줄 범위, 위아래 각 `ACTIVE_SCAN_CAP` 2,000줄까지), `line_indent`, `ActiveSpan`, `guide_segments_marked`(선분마다 활성 여부, 렌즈 줄 틈은 앞 줄 색, 같은 x·같은 여부끼리만 합침). `guide_segments` 는 시험용 감싸기로.
- `base/src/input/editor/indent.rs`: `layout_indent_guides` 가 (보통, 활성) 경로 둘을 돌려준다. 주 커서 머리 줄로 활성 구간을 구해 보이는 줄 첨자로 옮기는 `active_indent_guide_span`. 머리 표시.
- `base/src/input/base/element.rs`: prepaint 필드 `indent_guides_active_path`, 보통 안내선 다음에 활성 색으로 그림(`editor_indent_guide_active`, 없으면 `border` 에 글자색 35% 섞음). 머리 표시.
- `base/src/input/editor/highlighting.rs`: `InputEditorStyle::editor_indent_guide_active: Option<Hsla>`(기본 `None`). 머리 표시.
- `component/src/highlighter/registry.rs`·`wasm_stub.rs`: `HighlightThemeStyle::editor_indent_guide_active`("editor.indent_guide.active", 없어도 읽힘). `component/src/input/input.rs`: 편집기 스타일로 넘김. 세 파일 머리 표시.
- 시험: `indent_guides.rs` 단위 8개 추가(캡처의 JSON 몸통·머리·꼬리 줄, 최상위, 빈 줄·공백 줄, 탭, 훑기 상한, 활성 표시·렌즈 틈), 머리 없는 창 `active_guide_follows_the_caret_block`(실제 그린 경로의 활성 색 구간·열 비율·최상위 없음). 기존 창 시험의 덮음 판정은 보통·활성 색 모두로(캐럿이 첫 줄이라 첫 블록이 활성). gpui-base 전체 1,603 통과.


## 2026-11-28: 비교 보기 구문 색 — 문법 없는 언어(DiffStudio Pascal·.dfm)
- `component/src/highlighter/lumi_code_fallback.rs`: `code_fallback_names(lang, code)` 추가 — 문법이 들어 있지 않은 언어만 대체 강조기(`set_code_block_fallback`)의 `(범위, 강조 이름)`을 그대로 돌려준다(문법이 있으면 `None`).
- `component/src/diff/presentation.rs`: `syntax_spans` 가 조각마다 먼저 위 함수를 묻고, 없으면 원래대로 tree-sitter 강조기(`SyntaxHighlighter`)를 쓴다(강조기는 그때 만든다). 이름이 같아 같은 `HighlightTheme` 색으로 칠해진다. 앱은 `DiffFile::with_language("pascal")` 처럼 강조 정의 이름을 준다.


## 2026-12-09: Markdown 표 가로 스크롤바(넘친 표 오른쪽을 볼 방법·표시가 없던 것)
- `base/src/scrollable_mask.rs`(머리 표시): `horizontal_scroll_area` — 넘치면(지난 배치의 `max_offset().x > 0`) 굴리는 칸 아래에 스크롤바 폭만큼 자리를 두고(마지막 행 글을 가리지 않게) 가로 `Scrollbar` 를 그린다. 넘침이 바뀐 그림은 크기 0 `canvas` 가 prepaint 에서 `window.refresh()` 로 한 번 더 그린다. `ScrollableMask` 가로 마스크는 Shift+줄 단위 세로 휠을 가로로 받는다(Windows·X11 백엔드와 macOS 는 이미 가로 값으로 보내므로 그 밖의 백엔드용, 정밀 값은 그대로).
- 시험 2개 추가: 넘칠 때만 아래 자리(`…reserves_scrollbar_room_only_when_overflowing`), Shift+휠(`…scrolls_on_shift_wheel`). 전체 `cargo test -p gpui-base --lib` 1605 통과.


## 2026-12-09: 줄바꿈 금칙처리(닫는 부호는 줄 머리에, 여는 부호는 줄 끝에 오지 않게)
- `gpui/gpui-pre/src/text_system/lumi_kinsoku.rs`(새 파일): 줄 머리 금칙(`)` `」` `』` `】` `》` `。` `、` `，` `.` `,` `?` `!` `…` `%` `℃` 닫는 따옴표, 일본어 작은 가나·장음 …)·줄 끝 금칙(`(` `「` `『` `【` `《` 여는 따옴표, `₩` 같은 앞붙이 통화 기호) 목록과 `allows_break(prev, c)`. `text_system.rs` 에 모듈 한 줄.
- `line_wrapper.rs`(`wrap_line` — 편집기 소프트 랩·표 행 높이 재기)·`line_layout.rs`(`compute_wrap_boundaries` — 미리보기·일반 글): CJK 글자 앞을 줄바꿈 자리로 삼기 전에 `allows_break` 로 거른다. 금칙 때문에 자리가 없으면 예전처럼 글자 단위로 자른다(넘치지 않음). `wrap_line` 은 줄을 바꾼 글자로 `prev_c` 를 갱신하지 않고 돌아가 다음 글자의 판단이 한 글자 밀리던 것도 고침. 두 파일 머리 표시.
- 시험 `gpui-component/crates/base/src/text/lumi_kinsoku_tests.rs`(새 파일, 3 — 두 줄바꿈 길에서 3~12 글자 폭마다 금칙 위반 없음, 금칙 글자만 있어도 줄이 바뀜; gpui-pre lib 시험은 이 포크에서 빌드되지 않아 여기 둠) + `text/mod.rs` 모듈 한 줄. 전체 `cargo test -p gpui-base --lib` 1608 통과.


## 2026-12-09: 한글 어절 단위 줄바꿈(한글 워드프로세서 「한글 단위: 어절」, CSS `word-break: keep-all`)
- `gpui/gpui-pre/src/text_system/lumi_kinsoku.rs`: `is_hangul`, `allows_break` 가 띄어쓰기가 아닌 앞 글자와 한글이 맞닿은 자리(어절 안 — `씀(RFID.exe,`·`dproj가` 도 한 어절)를 줄바꿈 자리에서 뺀다. 미리보기·일반 글(`compute_wrap_boundaries`)·`LineWrapper::wrap_line`(표 행 높이 등)에 적용. 한 어절이 줄보다 길면 원래처럼 글자 단위로 자른다. 한자·가나는 예전대로 글자마다.
- `gpui-component/crates/base/src/input/editor/display_map/lumi_eojeol.rs`(새 파일, 시험 2): 편집기 소프트 줄바꿈은 UAX #14(`unicode_linebreak`)라 한글 음절 사이가 모두 기회 — `keeps_eojeol` 로 어절 안 기회를 뺀다. `text_wrapper.rs` 정확 끊기(`measured_wrap_boundaries_by`)·표 끊기(`table_wrap_boundaries_tabs`)에 적용(1 MB 넘는 한 줄의 어림 끊기는 원래도 글자 수라 그대로). `mod.rs`·`text_wrapper.rs` 머리 표시.
- 시험: `text/lumi_kinsoku_tests.rs` 금칙 시험 글을 한자로(한글은 이제 어절 단위), 어절 시험 2 추가(두 줄바꿈 길 모두 가장 긴 어절이 들어가는 폭이면 띄어쓰기 뒤에서만 바뀜, 긴 어절은 그래도 바뀜). 전체 `cargo test -p gpui-base --lib` 1612 통과.

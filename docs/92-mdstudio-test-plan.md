# 92. MDStudio 시험 체계 — 기능 목록·시험 대응표·시나리오·한 명령 실행

2026-11-14. 사용자 지시: 「MDStudio 의 비시각적 기능 시험, UI 를 제어하는 시험 시나리오를 만들고, 앱의 전체 영역을 덮는 시험 케이스를
검증할 수 있게 — 다음에 다시 써야 한다」.

## 1. 한 명령으로 돌리기

```powershell
# 저장소 뿌리에서(PowerShell 5.1 이상)
powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1
# 앱 시험만 빨리(모듈 크레이트 건너뜀) / 시나리오 하나만
powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1 -SkipModules
powershell -ExecutionPolicy Bypass -File tools\test\mdstudio-qa.ps1 -Scenario plug-
```

- 돌리는 것: 모듈 크레이트 14개 시험(`md-studio-*`) → 앱 시험 `cargo test -p md-studio`(UI 시험·단위 시험·**시나리오**·**덮임 검사** 포함).
- 결과: `D:/lumi-target/qa/mdstudio-<날짜시각>.md`(target-dir 아래, 저장소 밖) — 영역별 케이스 수·통과·실패·미덮음·수동,
  실패 목록(시험 이름 + 첫 오류 줄), 덮임 비율, 대응표에 걸리지 않은 시험 수. 실패가 있으면 종료 코드 1.
- 실제 앱을 띄워 화면을 캡처하는 단계는 **넣지 않는다**(시험 창이 앞 창이 되는 문제 — CLAUDE.md 작업 방식). 화면 모양은 아래
  「수동 점검표」로 사람이 본다.
- 떠 있는 `MDStudio.exe` 가 빌드를 막으면 스크립트가 먼저 끈다(`taskkill /F /IM MDStudio.exe`).

시험만 따로:

| 하려는 것 | 명령 |
|---|---|
| 시나리오 모두 | `cargo test -p md-studio ui_tests::scenario` |
| 시나리오 하나 | `MDSTUDIO_SCENARIO=edit-02 cargo test -p md-studio ui_tests::scenario::scenarios -- --nocapture` |
| 여러 시나리오를 되풀이(경합 재현) | `MDSTUDIO_SCENARIO=tut-45,win-03 MDSTUDIO_SCENARIO_REPEAT=20 cargo test -p md-studio ui_tests::scenario::scenarios -- --nocapture` — 실패하면 `[파일.toml:단계, …]` 목록이 첫 줄에 나온다 |
| 맥에서 시험(맥미니) | `powershell -ExecutionPolicy Bypass -File tools\test\mac-qa.ps1 [-Name 이름] [-Filter 필터]` — 작업 트리 스냅숏을 맥으로 보내 돌린다(docs/104) |
| 덮임 검사(명령·시험 이름·문서 표) | `cargo test -p md-studio ui_tests::coverage` |
| 이 문서 표 다시 쓰기 | `MDSTUDIO_UPDATE_TEST_PLAN=1 cargo test -p md-studio ui_tests::coverage::test_plan_doc_is_current` |

## 2. 구성

| 파일 | 하는 일 |
|---|---|
| `apps/md-studio/tests/coverage.toml` | **대응표 원본**: 영역 24개, 케이스(`MD-<영역>-NNN`)마다 확인하는 것·종류(단위/UI/눈)·덮는 시험·다루는 명령, 예외 명령 |
| `apps/md-studio/tests/scenarios/*.toml` | **UI 제어 시나리오**(자료): 머리 `cases` 로 케이스에 붙는다. 선택 머리 `os`(`"windows"`·`"macos"`·`"linux"` 또는 목록)면 그 OS 에서만 돈다(Windows 전용 기능 — 예: `sys-01` 파일 연결). 키는 `secondary-`(Windows Ctrl · 맥 ⌘)로 적는다 |
| `apps/md-studio/tests/fixtures/` | 시나리오가 쓰는 시험 문서(`fixtures/…`). 플러그인 예제 문서는 `samples/…` = `resources/plugin-samples/…` |
| `apps/md-studio/src/ui_tests/scenario.rs` | 시나리오 해석기(하네스 `start_with_paths`·`frame`·`settle`·`wait_until` 류를 감싼다) |
| `apps/md-studio/src/ui_tests/coverage.rs` | 덮임 검사 3종 + 이 문서 표 만들기 + QA 자료(`cases.json`) |
| `tools/test/mdstudio-qa.ps1` | 한 명령 실행기·보고서 |

### 2.1 덮임 검사(재발 방지)

- `every_command_is_covered` — 앱을 띄워 레지스트리의 **모든 명령 ID**(2026-11-14 기준 473개, 플러그인 칸 64개 포함)를 꺼내, 대응표 케이스의
  `commands`(끝 `*` = 접두어) 또는 `[exempt]`(이유 필수)에 걸렸는지 본다. **새 명령을 넣고 대응표를 안 고치면 실패.**
  케이스의 명령 패턴이 아무 명령에도 안 맞아도 실패(ID 를 바꾼 뒤 남은 줄).
- `coverage_table_is_consistent` — 케이스 ID 꼴·영역·종류, 적힌 시험 이름이 소스에 실제로 있는지(`fn 이름(`, `모듈::*` 는 그
  모듈 파일에 시험이 있는지), 시나리오의 `cases` 가 대응표에 있는지.
- `test_plan_doc_is_current` — 아래 3절 표가 대응표에서 만든 것과 같은지(대응표만 고치고 문서를 안 고치면 실패).
- 「미덮음」은 실패가 아니다: 케이스는 있지만 자동 시험이 아직 없다는 표시다(3절 끝 목록, QA 보고서에도 나온다).

### 2.2 새 기능을 넣을 때

1. 명령이면 `coverage.toml` 의 알맞은 케이스 `commands` 에 넣거나 새 케이스를 만든다(번호는 그 영역의 다음 번호).
2. 시험을 쓰면 그 이름을 케이스 `tests` 에 적는다. 사용자 흐름이면 시나리오 파일을 하나 더하고 머리 `cases` 에 케이스 ID.
3. 사람이 눈으로만 볼 수 있으면 `kind = "manual"`(수동 점검표로 간다).
4. `MDSTUDIO_UPDATE_TEST_PLAN=1 cargo test -p md-studio ui_tests::coverage` 로 이 문서 표를 다시 쓴다.
5. 설치 자료(글꼴·문구 ftl·설명서·라이선스·강조 정의 등)는 실행 파일 밖 `resources\` 에 있다(2026-11-20, docs/94 12.7). 경로는
   `src/resources.rs` 한 곳 — 시험(디버그 빌드)은 저장소 원본 폴더를 읽으므로 따로 준비할 것이 없다. 「없을 때」 동작은
   `resources::set_root_for_test`(이 스레드만 뿌리 바꾸기)나 각 읽기 함수에 빈 폴더를 넘겨 시험한다(MD-SYS-009). 새 자료 폴더를
   더하면 `resources::Kind` 와 `tools/package/mdstudio-msix.ps1` 복사 계획을 함께 고친다.

### 2.3 시나리오 형식

```toml
# 한 줄 설명
id = "SC-FILE-01"                       # 시나리오 ID(겹치면 안 됨)
title = "새 문서를 저장하고 닫았다가 다시 연다"
cases = ["MD-FILE-001", "MD-FILE-002"]   # 이 시나리오가 통과하면 덮이는 케이스
start = { home = false }                # 선택: home(홈 탭으로 시작), prefs(설정 조각), args(시작 인자 파일)

steps = [
  { set_text = "# 제목\n\n본문‸\n" },     # ‸ = 캐럿, «…» = 고른 범위
  { command = "file.save" },
  { answer_save = "새 문서.md" },          # 저장 창에 답(작업 폴더 안 이름)
  { wait_file = "새 문서.md" },
  { assert_file = { path = "새 문서.md", equals = "# 제목\r\n\r\n본문\r\n" } },
  { key = "ctrl-w", note = "단계마다 note 를 달 수 있다(실패 메시지에 나온다)" },
]
```

실패하면 `파일.toml:단계 번호 동작 = 값 (note): 기대 — 실제` 꼴로 모든 실패 시나리오를 한 번에 보인다. 시나리오마다 새 시험
문맥(설정·데이터 폴더 격리)에서 돌고, 일꾼 스레드 여러 개가 나눠 돈다(55개 ≈ 9초). 고정 시간 대기 동작은 없다 — 기다림은 모두
조건(`wait_*`)이다.

### 2.4 시나리오 동작

| 묶음 | 동작 | 값 |
|---|---|---|
| 문서·편집기 | `set_text` | 글(‸ 캐럿, «» 선택) |
| | `type` | 편집기에 초점을 주고 친다 |
| | `input` | 지금 초점(찾기 칸·대화상자 입력란)에 친다 |
| | `key` | 키(공백으로 여러 타, 예 `ctrl-a`) |
| | `command` | 명령 ID(메뉴·팔레트와 같은 길 `lumi_shell::dispatch`) |
| | `focus_editor` · `select` · `caret_at` · `select_tab` | 참 · 고를 글 · 캐럿 둘 글 앞 · 탭 번호(0부터) |
| 찾기 | `find_in_document` · `replace_one` | `"글"` 또는 `{ query, wildcard, regex }` · 바꿀 글 |
| 파일 | `write_file` · `copy_fixture` · `open` | `{ path, text }` · `fixtures/…`·`samples/…` · 이름 또는 목록 |
| | `answer_save` · `answer_open` | 저장 창 답 · 열기 창 답 |
| | `tutorial` | 「따라하기」 편 이름(`05-tut-report`) — 설명서 링크 `mdstudio-tutorial:` 와 같은 길로 연습 파일을 받아 연다(문서 폴더 = 작업 폴더, 사본은 `MDStudio 따라하기\<편>\`) |
| 기다림·창 | `settle` · `close_dialog` | 참 |
| | `click` · `right_click` · `hover` · `wait_visible` | debug_selector |
| | `right_click_text` | 편집기 글의 그 자리를 오른쪽 클릭(누른 자리 판정)하고 메뉴는 닫는다 |
| | `wait_text_contains` · `wait_file` · `wait_file_contains` · `wait_idle` | 글 · 파일 · `{ path, text }`(자동 저장 같은 늦은 쓰기) · (플러그인 실행 끝) |
| 설정 | `set_pref` · `settings_page` | 설정 조각 · `general`/`document`/`editor`/`keymap`/`look`/`colors`/`ai`/`mcp`/`network`/`terminal` |
| 플러그인 | `plugin` | 기본 플러그인 ID 또는 `{ id, args }` — 끝날 때까지 기다린다 |
| 확인 | `assert_text` · `assert_contains` · `assert_not_contains` · `assert_selection` · `assert_line` | 편집기 글·선택·캐럿 줄(1부터) |
| | `assert_tab_count` · `assert_title` · `assert_dirty` · `assert_home` · `assert_dialog` | |
| | `assert_visible` · `assert_hidden` | debug_selector(목록 가능) |
| | `assert_enabled` · `assert_disabled` · `assert_checked` · `assert_unchecked` | 명령 ID(목록 가능) |
| | `assert_pref` | `{ key = "view.soft_wrap", value = false }` |
| | `assert_file` | `{ path, contains, not_contains, equals, starts_with_bytes, exists }` |
| | `assert_clipboard` | 클립보드 글에 든 것 |
| | `assert_panel` | 도구 창 탭 ID(`outline`·`explorer`·`find`·`problems`·`terminal`·`plugins`·`ai_chat`·`plugin-findings`·`messages`) 또는 `{ id, shown }` |
| | `assert_toast` · `assert_findings` | 플러그인 알림 글 · 점검 결과 건수(수 또는 `{ min }`) |
| | `assert_action` · `assert_settings_page` · `assert_menu_item` | 마지막 키의 액션 · 설정 쪽 · `{ menu, item }` |

확인 글(`assert_contains`·`assert_not_contains`·`assert_file` 의 `contains`/`not_contains`·`wait_text_contains`·`wait_file_contains`)의 `<today>` 는
오늘 날짜(`2026-11-20` 꼴, 지역 시각 — 템플릿 토큰 `{{날짜}}` 와 같은 형식)로 바뀐다(`scenario.rs` `vars`, 따라하기 `tut-08-template`).

새 동작을 더하면 `scenario.rs` 의 `OPS` 와 `match`, 그리고 이 표를 함께 고친다.

## 3. 기능 목록과 시험 대응표

종류: **단위** = 비시각 단위 시험(모듈 크레이트·순수 규칙), **UI** = 머리 없는 시험 창에서 명령·키·마우스를 흉내 내는 UI 제어 시험,
**눈** = 사람이 눈으로(수동 점검표). 「덮는 시험」의 `ui_tests::` 접두어는 줄였다. 표는 `tests/coverage.toml` 에서 만든다.

<!-- BEGIN:coverage (tests/coverage.toml 에서 만든다 — 손으로 고치지 말 것) -->
영역 25개 · 케이스 224개 — 자동 208(93%) · 수동 16(7%) · 미덮음 0(0%) · 시나리오 64개

| 영역 | 이름 | 케이스 | 자동 | 수동 | 미덮음 |
|---|---|--:|--:|--:|--:|
| FILE | 문서 열기·저장·인코딩·복구·세션 | 22 | 22 | 0 | 0 |
| EDIT | 편집(키 명령·실행 취소·여러 커서·줄·접기·북마크·이동) | 19 | 19 | 0 | 0 |
| FIND | 찾기·바꾸기·파일에서 찾기 | 4 | 4 | 0 | 0 |
| FMT | 마크다운 서식(인라인·제목·목록·인용·블록) | 5 | 5 | 0 | 0 |
| INS | 삽입(표·링크·그림·기호·수식·다이어그램·스니펫·템플릿) | 10 | 9 | 1 | 0 |
| TBL | 표 편집(표 명령·그리드 편집 창·박스 표) | 5 | 5 | 0 | 0 |
| SPOT | 문맥 메뉴(누른 자리·여백·스크롤바·미니맵) | 10 | 9 | 1 | 0 |
| PREV | 미리 보기(보기 형태·분할·동기 스크롤·확장 문법) | 13 | 13 | 0 | 0 |
| LIVE | 실시간 미리 보기(편집기 안 위젯) | 6 | 6 | 0 | 0 |
| NAV | 홈 탭·도구 창·문서 사이 이동 | 7 | 7 | 0 | 0 |
| OUTL | 목차 도구 창 | 6 | 6 | 0 | 0 |
| EXPL | 탐색기 도구 창 | 5 | 4 | 1 | 0 |
| LINT | 문제·자동 수정·도구(한영 변환·박스 그리기) | 8 | 8 | 0 | 0 |
| EXP | 내보내기(HTML·PDF·HWPX·Word·Pandoc·TextBundle) | 9 | 8 | 1 | 0 |
| IMP | 가져오기(HWP·HWPX·Word·PDF·웹 문서) | 6 | 5 | 1 | 0 |
| SET | 설정 창 10쪽 | 9 | 8 | 1 | 0 |
| KEY | 단축키·키맵 프리셋·메뉴 접근 키 | 9 | 8 | 1 | 0 |
| PLUG | 플러그인(실행·결과 표시·매니저·설치·새 플러그인·예제) | 16 | 15 | 1 | 0 |
| AI | AI 채팅·에이전트 | 11 | 10 | 1 | 0 |
| MCP | MCP 서버 | 5 | 4 | 1 | 0 |
| TERM | 터미널 | 2 | 2 | 0 | 0 |
| HELP | 도움말·업데이트·프로그램 정보·문구 | 10 | 9 | 1 | 0 |
| TUT | 설명서 따라하기(연습 파일·짝 시나리오, docs/100) | 9 | 9 | 0 | 0 |
| WIN | 창·도크·탭 그룹·도구 모음·테마·언어 | 9 | 8 | 1 | 0 |
| SYS | 파일 연결·단일 실행·시작 인자·진단·성능 | 9 | 5 | 4 | 0 |

### FILE — 문서 열기·저장·인코딩·복구·세션

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-FILE-001 | 새 문서 만들기·닫기(고치지 않은 문서는 묻지 않음) | UI | `flows::new_and_close_documents`<br>`app_starts_with_one_new_document`<br>시나리오 `file-01-new-save-reopen` | `file.new` `file.close` |
| MD-FILE-002 | 저장(경로 없는 문서는 저장 창)·닫기·열기 왕복, 새 문서는 CRLF·BOM 없음 | UI | `flows::save_close_and_reopen_round_trip`<br>시나리오 `file-01-new-save-reopen` | `file.save` `file.open` |
| MD-FILE-003 | 연 파일의 BOM·줄 끝을 저장 때 그대로(keep 정책)·섞인 줄 끝은 알리고 많은 쪽으로 통일 | UI | `flows::open_keeps_bom_and_line_endings_on_save`<br>`save_watch::mixed_line_endings_are_announced_on_open`<br>`tab::tests::same_as_lf_matches_normalized_compare`<br>시나리오 `file-02-bom-and-line-endings` |  |
| MD-FILE-004 | 인코딩 판별·저장 계획·서식(UTF-8/16·CP949·BOM·줄 끝)·손상 문서는 원본 경로만 거절·열기 크기 상한 | 단위 | `md-studio-document::tests::*`<br>`md-studio-document::scan::tests::*`<br>`md-studio-document::plan::tests::*`<br>`md-studio-document::format::tests::*`<br>`md-studio-document::stamp::tests::*`<br>시나리오 `file-02-bom-and-line-endings` |  |
| MD-FILE-005 | 다른 이름으로 저장(경로·제목이 함께 바뀜)·손상 문서는 읽기 전용으로 열고 확인 뒤 다른 이름으로만 저장 | UI | `save_watch::big_save_as_switches_path_and_title_at_once`<br>`save_watch::big_save_as_failure_keeps_the_tab`<br>`save_watch::damaged_document_opens_read_only_and_saves_under_another_name`<br>`save_watch::damaged_document_refuses_save_as_over_the_original`<br>`save_watch::damaged_bundle_save_as_through_an_alias_does_not_overwrite_the_original`<br>`save_watch::same_file_through_an_alias_path_opens_one_tab`<br>`bundle_save::tests::alias_spellings_are_the_same_file_and_inside`<br>시나리오 `file-01-new-save-reopen` | `file.save_as` |
| MD-FILE-006 | 고친 문서 닫기 저장 확인(Enter = 저장, Esc = 탭 유지, 「저장 안 함」은 한 번에) | UI | `dialogs::save_prompt_escape_keeps_the_tab`<br>`dialogs::save_prompt_dont_save_closes_in_one_click_and_enter_still_saves`<br>시나리오 `file-01-new-save-reopen`<br>시나리오 `file-05-close-prompt-escape` |  |
| MD-FILE-007 | 모두 저장·문서 주소·참조 복사 | UI | `p15::file_commands_save_all_and_copy_references`<br>시나리오 `file-03-save-all-and-close` | `file.save_all` `file.copy_doc_uri` `edit.send_to_agent` |
| MD-FILE-008 | 최근 파일 목록(메뉴 10칸·비우기·없는 파일) | UI | `k11::tab_menu_close_many_pin_copy_and_recent`<br>`md-studio-files::recent::tests::*`<br>시나리오 `file-04-recent-files` | `file.recent_*` `file.clear_recent` |
| MD-FILE-009 | 세션 저장·복원(설정 없이 늘 켬, 캐럿 자리 복원, 열기가 늦어도 탭 상태 유지·복원 중에는 세션을 쓰지 않음) | UI | `flows::session_save_and_restore`<br>`k11::late_opens_during_session_restore_keep_tab_state`<br>`area::files::ordered_write_tests::stale_writes_are_skipped_per_file`<br>`open_import::session_restores_without_any_setting`<br>`open_import::old_restore_session_setting_is_read_and_ignored`<br>`delphi_parity::saved_caret_place_is_restored_on_reopen`<br>`md-studio-files::session::tests::*`<br>`md-studio-files::carets::tests::*` |  |
| MD-FILE-010 | 문서 정보 대화상자(글자·낱말 수) | UI | `md-studio-editing::stats::tests::*`<br>시나리오 `help-01-about-and-info` | `tools.doc_info` |
| MD-FILE-011 | 저장하지 않은 글 복구 사본 쓰기(모달 중에도·쓰기 성공 뒤에 기록)·다음 시작 때 되살리기 | UI | `review_fixes::unsaved_text_is_written_for_recovery_and_restored`<br>`review_fixes::recovery_copy_is_written_while_a_dialog_is_open`<br>`recovery::tests::written_is_recorded_only_after_a_successful_write`<br>`review_fixes::restored_copy_is_kept_until_rewritten_and_pid_reuse_is_restored`<br>`recovery::tests::adopted_copy_is_released_only_after_a_newer_write_succeeds`<br>`recovery::tests::own_copies_are_told_by_run_prefix_not_pid`<br>`recovery::tests::only_old_unreadable_copies_are_stale` |  |
| MD-FILE-012 | 큰 문서 배경 저장(실패 보고·다시 저장·저장 중 다른 이름 저장) | UI | `save_watch::big_save_runs_in_background_and_later_edits_stay_dirty`<br>`save_watch::background_save_failure_is_reported_and_stays_dirty`<br>`save_watch::resave_during_background_save_writes_the_latest_text`<br>`save_watch::save_during_background_save_as_goes_to_the_new_path`<br>`save_watch::small_document_still_saves_synchronously`<br>`big_doc::dirty_follows_editor_text_and_save_writes_it`<br>`review_fixes::dirty_flag_avoids_full_compares_while_typing`<br>`save_watch::rename_during_background_save_is_followed_after_the_write`<br>`save_watch::textpack_renamed_during_background_save_keeps_the_last_edit`<br>`save_watch::textbundle_folder_renamed_during_background_save_is_saved_at_the_new_path`<br>`save_watch::save_as_during_background_save_waits_its_turn`<br>`save_watch::sync_save_during_autosave_is_not_refused`<br>`save_watch::stuck_open_is_given_up_after_the_deadline`<br>`save_watch::bookmarks_are_flushed_by_the_quit_guard` |  |
| MD-FILE-013 | 바깥에서 바뀐 파일 감시(깨끗하면 다시 읽기, 고쳤으면 묻기)·저장할 때는 정책과 무관하게 묻기(덮어쓰기·다시 불러오기·취소) | UI | `save_watch::save_asks_even_when_policy_is_reload`<br>`save_watch::save_asks_even_when_policy_is_ignore`<br>`save_watch::close_prompt_save_asks_about_outside_change_then_closes`<br>`save_watch::textpack_changed_outside_is_reloaded_when_clean`<br>`save_watch::dirty_textpack_changed_outside_asks_before_overwrite`<br>`save_watch::ticker_notices_textpack_change_on_dirty_tab`<br>`save_watch::cancelled_save_conflict_is_not_reloaded_by_the_watcher`<br>`save_watch::cancelled_save_conflict_still_asks_on_the_next_save`<br>`save_watch::cancelled_save_conflict_is_asked_again_only_when_the_disk_changes_again` |  |
| MD-FILE-014 | 자동 저장(`[workspace] autosave_secs`) 주기 저장(크기와 무관하게 배경 저장·실패 알림은 탭마다 한 번) | UI | `save_watch::autosave_goes_through_background_save_for_small_documents`<br>`save_watch::autosave_failure_is_reported_once_per_tab`<br>시나리오 `file-06-autosave` |  |
| MD-FILE-015 | URL 에서 열기(그림 포함 설정·웹 기사 본문 추출) | UI | `p15::url_dialog_starts_from_include_images_setting`<br>`md-studio-export::article::tests::*` | `file.open_url` |
| MD-FILE-016 | 느린 열기 표식(「여는 중」)·취소하면 다음 문서로·크기 상한을 넘는 파일 거절·끌어 놓아 열기 | UI | `k11::slow_open_shows_opening_strip_then_tab`<br>`k11::slow_open_can_be_cancelled_and_the_queue_moves_on`<br>`k11::files_over_the_size_cap_are_refused_with_a_notice`<br>`external_drop::dropped_markdown_opens_with_and_without_open_documents`<br>`external_drop::files_dragged_from_the_explorer_panel_open_when_dropped_on_the_editor` |  |
| MD-FILE-017 | 문서 종류(마크다운·텍스트·코드 탭)와 마크다운 전용 명령 흐림 | UI | `doc_kinds::text_and_code_tabs_edit_but_markdown_commands_are_off`<br>`doc_kinds::tab_label_follows_the_document_title`<br>`doc_kind::tests::kinds_by_extension_and_name` |  |
| MD-FILE-018 | 파일 이름 규칙·사용자 폴더·묶음(TextBundle) 순수 규칙 | 단위 | `md-studio-files::names::tests::*`<br>`md-studio-files::user_folder::tests::*`<br>`md-studio-files::bundle::tests::*`<br>`md-studio-files::compose::tests::*`<br>`md-studio-files::tokens::tests::*` |  |
| MD-FILE-019 | 번들 풀기(일반 문서는 거절) | UI | `p15::unpack_bundle_refuses_a_plain_document`<br>`md-studio-commands::unbundle::tests::*` | `file.unpack_bundle` |
| MD-FILE-020 | 선택한 텍스트를 새 문서로 | UI | `menu_enabled::caret_context_rules`<br>`compose_cmd::tests::stem_drops_md_extension_and_link_keeps_newline` | `edit.extract_note` |
| MD-FILE-021 | 종료는 저장 확인(종료 가드)을 거친다 | UI | `q16::quit_goes_through_the_guard` | `app.quit` |
| MD-FILE-022 | UTF-8 이 아닌 문서(CP949·UTF-16)를 저장해 UTF-8 로 바뀌면 저장 성공 뒤 탭마다 한 번 알림(모달 없음·동기·배경·다른 이름·자동 저장, UTF-8·BOM 은 알리지 않음)·저장 뒤 상태 표시줄·문서 정보의 인코딩은 UTF-8 | UI | `md-studio-document::tests::utf8_notice_targets_only_non_utf8_encodings`<br>`md-studio-document::tests::utf8_notice_is_given_once_per_document_after_a_successful_save`<br>`save_encoding::cp949_document_is_announced_once_when_saved_as_utf8`<br>`save_encoding::utf8_documents_are_not_announced_on_save`<br>`save_encoding::background_save_of_a_converted_document_is_announced_once`<br>`save_encoding::autosave_announces_the_first_conversion_once`<br>`md-studio-document::tests::converted_from_clears_after_a_successful_save`<br>`save_encoding::status_bar_and_doc_info_show_utf8_after_the_save` |  |

### EDIT — 편집(키 명령·실행 취소·여러 커서·줄·접기·북마크·이동)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-EDIT-001 | 실행 취소·다시 실행(기록 따라 켜짐) | UI | `menu_enabled::undo_redo_follow_history`<br>시나리오 `edit-01-undo-redo-lines` | `edit.undo` `edit.redo` |
| MD-EDIT-002 | 잘라내기·복사·붙여넣기·삭제·모두 선택·코드 블록으로 붙여넣기 | UI | `p15::edit_clipboard_commands_run`<br>`c7::large_tabbed_paste_asks_first`<br>`md-studio-editing::paste::tests::*` | `edit.cut` `edit.copy` `edit.paste` `edit.delete` `edit.select_all` `edit.paste_as_code` |
| MD-EDIT-003 | 줄 명령(복제·지우기·옮기기·위에 새 줄·줄 끝까지 지우기) | UI | `c7::editor_key_commands_work_from_keys`<br>`md-studio-editing::lines::tests::*`<br>시나리오 `edit-01-undo-redo-lines` | `editor.line_duplicate` `editor.line_delete` `editor.line_move_up` `editor.line_move_down` `editor.line_insert_above` `editor.delete_to_line_end` |
| MD-EDIT-004 | 단어·줄·문서 단위 캐럿 이동과 선택(단어 선택 포함) | UI | `c7::editor_keys_match_fork_bindings`<br>`c7::fork_input_key_can_be_overridden`<br>`flows::double_click_selects_the_word`<br>`manage::editor_keys::tests::words_and_case`<br>시나리오 `edit-02-words-and-case` | `editor.word_left` `editor.word_right` `editor.select_word_left` `editor.select_word_right` `editor.delete_word_left` `editor.delete_word_right` `editor.line_start` `editor.line_end` `editor.doc_start` `editor.doc_end` `editor.select_doc_start` `editor.select_doc_end` `editor.select_word` |
| MD-EDIT-005 | 대소문자 바꾸기(대문자·소문자·뒤집기) | UI | `manage::editor_keys::tests::words_and_case`<br>시나리오 `edit-02-words-and-case` | `editor.upper_case` `editor.lower_case` `editor.toggle_case` |
| MD-EDIT-006 | 여러 커서(같은 단어 선택·줄마다 커서·위/아래 커서·열 블록) | UI | `discoverability::caret_commands_work_from_the_menu`<br>`discoverability::column_mode_plain_drag_selects_a_block`<br>시나리오 `edit-03-multi-cursor` | `editor.select_next_occurrence` `editor.unselect_occurrence` `editor.select_all_occurrences` `editor.add_carets_to_line_ends` `editor.add_cursor_above` `editor.add_cursor_below` `editor.column_select_up` `editor.column_select_down` |
| MD-EDIT-007 | 들여쓰기·내어쓰기·Tab 키가 줄 종류를 따른다, 줄 주석 | UI | `c7::indent_follows_the_line_kind`<br>`c7::tab_key_follows_the_line_kind`<br>`manage::editor_keys::tests::line_comments_toggle`<br>`md-studio-editing::indent::tests::*`<br>시나리오 `edit-05-indent-comment-readonly` | `editor.indent` `editor.outdent` `editor.line_comment` |
| MD-EDIT-008 | 북마크(설정·다음·이전·지우기·번호 북마크 1~9·여백 표시) | UI | `menu_enabled::bookmark_commands_follow_bookmarks`<br>`bookmark_gutter::gutter_click_toggles_bookmark_in_the_app_editor`<br>`bookmark_gutter::bookmark_mark_is_painted`<br>`editing::bookmarks::tests::smallest_free_number`<br>`md-studio-structure::bookmarks::tests::*`<br>시나리오 `edit-04-bookmarks-and-go` | `go.bookmark_*` |
| MD-EDIT-009 | 이동(줄로·제목 다음/이전·마지막 편집 위치·짝·문제 다음/이전) | UI | `flows::find_and_go_to_line`<br>`flows::heading_navigation_moves_caret`<br>`p15::go_commands_move_the_caret`<br>`manage::editor_keys::tests::matching_pairs`<br>`manage::editor_keys::tests::matching_pair_survives_long_multibyte_lines`<br>`md-studio-editing::nav::tests::*`<br>시나리오 `edit-04-bookmarks-and-go`<br>시나리오 `edit-07-pairs-and-last-edit` | `go.line` `go.heading_next` `go.heading_prev` `go.last_edit` `editor.matching_pair` `go.problem_next` `go.problem_prev` |
| MD-EDIT-010 | 읽기 전용(쓰기 명령 흐림·프로그램 편집 거절) | UI | `menu_enabled::read_only_dims_write_commands`<br>`b6::read_only_tab_refuses_programmatic_edits`<br>`flows::status_read_only_chip_toggles`<br>시나리오 `edit-05-indent-comment-readonly` | `view.read_only` |
| MD-EDIT-011 | 접기(제목 수준별·모두·현재 구역, 접을 수 있는 것은 절·펜스·표) | UI | `fold_kinds::only_sections_fences_and_tables_are_foldable`<br>`p15::view_toggles_flip_and_restore`<br>`md-studio-editing::fold::tests::*`<br>`lumi-code-highlight::folds::tests::delphi_folds_reach_fold_ranges`<br>시나리오 `edit-06-fold-and-scroll` | `view.fold_*` `view.unfold_*` |
| MD-EDIT-012 | 스크롤 명령(맨 위·맨 아래·쪽·왼쪽·오른쪽·여기로) | UI | `region_menu::scrollbar_right_click_scrolls_without_moving_the_caret`<br>`region_menu::horizontal_scrollbar_right_click_shows_horizontal_menu` | `editor.scroll_*` |
| MD-EDIT-013 | 열 블록 선택 모드 | UI | `discoverability::column_mode_plain_drag_selects_a_block`<br>시나리오 `edit-07-pairs-and-last-edit` | `editor.column_mode` |
| MD-EDIT-014 | 자동 완성(스니펫 이름·펜스 언어·이름 있는 항목) | UI | `delphi_parity::completion_offers_snippets_by_name`<br>`editing::complete::tests::fence_language_details_match_the_compiled_grammars`<br>`editing::complete::tests::named_items_word_and_keyword_rules`<br>`md-studio-editing::complete::tests::*`<br>`md-studio-structure::complete_extra::tests::*` | `edit.show_completions` |
| MD-EDIT-015 | 여는 기호로 고른 글 감싸기·마크다운 짝 기호 | UI | `flows::typing_an_opener_over_a_selection_wraps_it`<br>`manage::editor_keys::tests::markdown_pairs_html_tags_fences_math_comments` |  |
| MD-EDIT-016 | 편집 순수 규칙(블록·편집 묶음·번호·목차·자동 수정) | 단위 | `md-studio-editing::blocks::tests::*`<br>`md-studio-editing::edits::tests::*`<br>`md-studio-editing::numbering::tests::*`<br>`md-studio-editing::toc::tests::*`<br>`md-studio-editing::codelang::tests::*` |  |
| MD-EDIT-017 | 편집기 본문 펜스 코드 색·구문 강조(문법 없는 언어 포함, Markdown 밖 문법 18종은 정적 링크) | UI | `fence_colors::fence_colors_follow_edits_and_switches`<br>`fence_colors::fences_without_a_grammar_get_theme_colors`<br>`fence_colors::big_document_paints_only_near_the_viewport`<br>`doc_kinds::languages_without_a_grammar_are_painted_by_the_definitions`<br>`doc_kinds::delphi_xml_doc_comment_tags_are_painted`<br>`code_colors::tests::*`<br>`lumi-code-highlight::fences::tests::*`<br>`lumi-code-highlight::colors::tests::*`<br>`source_colors::tests::*` |  |
| MD-EDIT-018 | 개체 편집(캐럿 자리의 표·그림·HTML 표) | UI | `b6::edit_object_opens_html_table_before_images`<br>`md-studio-commands::object::tests::*`<br>`menu_ctx::tests::caret_objects` | `edit.edit_object` |
| MD-EDIT-019 | 편집기 원문 이모지(VS16·ZWJ·키캡)를 이모지 글꼴 한 덩어리로 — 폭·캐럿·누르기·줄 바꿈이 그리기와 같고 미리보기와 같은 판정 | UI | `editor_emoji::editor_emoji_rule_matches_the_preview`<br>`editor_emoji::editor_emoji_lay_out_with_the_emoji_font_width`<br>`editor_emoji::editor_emoji_soft_wrap_matches_painting` |  |

### FIND — 찾기·바꾸기·파일에서 찾기

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-FIND-001 | 편집기 찾기 패널(Ctrl+F)·다음/이전 찾기 | UI | `flows::find_and_go_to_line`<br>`p15::find_current_color_is_stronger_than_other_matches`<br>시나리오 `find-01-find-and-replace` | `edit.find` `edit.find_next` `edit.find_previous` `edit.replace` |
| MD-FIND-002 | 문서에서 찾기(일반·와일드카드·정규식)·하나씩 바꾸기(실행 취소 한 번) | UI | `k11::document_find_modes_plain_wildcard_and_regex`<br>`k11::document_replace_one_steps_and_wraps`<br>`md-studio-nav::replace::tests::*`<br>`md-studio-nav::query::tests::*`<br>`md-studio-nav::searchquery_cases`<br>시나리오 `find-01-find-and-replace` | `edit.find_in_document` |
| MD-FIND-003 | 파일에서 찾기 도구 창(내용·이름 찾기, 검색 기록 앞뒤)·찾은 내용 바꾸기(열린 탭은 편집기 편집, 닫힌 파일은 탭을 열지 않고 디스크에 바로 — 건너뛴 파일 수 알림) | UI | `chat_find::find_panel_searches_with_filesearch_and_remembers_queries`<br>`chat_find::find_key_is_ctrl_shift_f_like_sql_studio`<br>`find_panel::tests::memo_round_trip_and_broken_file`<br>`md-studio-files::find::tests::*`<br>`k11::replace_in_files_writes_closed_files_to_disk_and_edits_open_tabs`<br>`find_replace::tests::*`<br>`k11::replace_finds_the_open_tab_under_another_spelling_of_its_path`<br>`k11::replace_skips_tabs_edited_after_the_preview`<br>`find_replace::tests::disk_apply_changes_only_the_replaced_bytes`<br>`find_replace::tests::path_keys_match_other_spellings_of_the_same_file`<br>시나리오 `find-02-find-panel` | `edit.find_in_files` `view.toggle_find` `find.query_older` `find.query_newer` `go.find_file` |
| MD-FIND-004 | 미리보기만 보기에서 찾기는 미리보기 안에서 | UI | `editor_toolbar_custom::preview_only_find_opens_in_the_preview` |  |

### FMT — 마크다운 서식(인라인·제목·목록·인용·블록)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-FMT-001 | 인라인 서식(굵게·기울임·취소선·코드·링크) | UI | `flows::format_commands_apply_to_the_editor`<br>`flows::code_format_command_wraps_with_backticks`<br>시나리오 `fmt-01-inline` | `format.bold` `format.italic` `format.strike` `format.code` `format.link` |
| MD-FMT-002 | 제목 1~6·본문 전환 | UI | `flows::format_commands_apply_to_the_editor`<br>시나리오 `fmt-02-blocks` | `format.h*` `format.paragraph` |
| MD-FMT-003 | 목록(글머리·번호·할 일)·인용·가로줄·코드 블록 | UI | `flows::format_commands_apply_to_the_editor`<br>시나리오 `fmt-02-blocks` | `format.bullet` `format.ordered` `format.task` `format.quote` `format.rule` `format.code_block` |
| MD-FMT-004 | 제목 번호 매기기 | UI | `menu_enabled::commands_wait_for_something_to_do`<br>`md-studio-editing::numbering::tests::*`<br>`md-studio-commands::heading::tests::*` | `tools.number_headings` |
| MD-FMT-005 | JSON/XML 서식 정리·한 줄로 줄이기 | UI | `p15::table_and_code_commands_change_the_text`<br>`md-studio-structure::codeformat::tests::*`<br>`structure::code_format::tests::targets` | `edit.code_format` `edit.code_minify` |

### INS — 삽입(표·링크·그림·기호·수식·다이어그램·스니펫·템플릿)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-INS-001 | 표 삽입 대화상자(행·열 고르기 → 표) | UI | `md-studio-insert::table::tests::*`<br>`md-studio-insert::tabletext::tests::*`<br>`md-studio-insert::tabletext_cases`<br>시나리오 `ins-01-table-dialog` | `insert.table` |
| MD-INS-002 | 링크 삽입 대화상자·링크 규칙 | UI | `md-studio-insert::links::tests::*`<br>`md-studio-insert::linkscan_cases`<br>시나리오 `ins-02-dialogs` | `insert.link` |
| MD-INS-003 | 그림 삽입·붙여넣기(자산 폴더 저장)·끌어 놓기 한도 | UI | `p15::image_snippet_quickpick_and_update_forms_open`<br>`flows::paste_image_saves_asset_and_inserts_markdown`<br>`image_drop::tests::*`<br>`md-studio-insert::image::tests::*`<br>`md-studio-insert::crop::tests::*`<br>`md-studio-insert::image_edit::tests::*`<br>`md-studio-insert::width::tests::*`<br>시나리오 `ins-02-dialogs` | `insert.image` `insert.paste_image` |
| MD-INS-004 | 웹 그림 다운로드(개수·총량 한도)·깨진 링크·그림 찾기 | 단위 | `insert::web_images::tests::*`<br>`md-studio-insert::webimages::tests::*`<br>`md-studio-insert::webimages_cases` | `insert.download_images` `insert.check_links` |
| MD-INS-005 | 다이어그램 견본 하나가 그려진다 | UI | `doc_kinds::insert_menu_has_one_diagram_sample_that_renders`<br>시나리오 `ins-03-diagram-and-snippet` | `insert.diagram` |
| MD-INS-006 | 기호 삽입 대화상자·기호 표 | UI | `md-studio-insert::symbols::tests::*`<br>시나리오 `ins-02-dialogs` | `insert.symbol` |
| MD-INS-007 | 스니펫 창(템플릿 창의 스니펫 갈래) | UI | `template_window::snippet_command_opens_same_window_and_kind_switches`<br>시나리오 `ins-03-diagram-and-snippet` | `edit.insert_snippet_file` |
| MD-INS-008 | 템플릿으로 새 문서·템플릿 관리 한 창(고르기·새로·복제·이름 바꾸기·삭제)·토큰을 채운 뒤 표 다시 맞춤·사용자 정의 토큰 값 입력 창·반복·조건 블록(여러 줄 칸 탭/\| 나누기·500개 한도·배포 예제 견적서·회의 결과 요약·출장 신청서·체크리스트, 스니펫 할 일 목록·붙여 넣은 행으로 표 — 빈 값·채운 값 문제 0) | UI | `template_window::pick_and_create_opens_a_new_tab`<br>`template_window::custom_tokens_ask_for_values_before_inserting`<br>`template_window::repeat_blocks_ask_for_rows_in_a_multiline_field`<br>`md-studio-files::tokens::tests_blocks::*`<br>`md-studio-scripts::tests_templates::shipped_block_examples_fill_and_lint_clean`<br>`template_window::manage_in_the_same_window`<br>`template_window::manager_is_not_in_menus_and_old_command_opens_same_window`<br>`md-studio-manage::templates::tests::*`<br>`md-studio-files::templates::tests::*`<br>`templates_ui::realign_tests::meeting_minutes_table_lines_up_after_tokens`<br>`md-studio-insert::table::tests::realign_tables_fixes_filled_templates_only`<br>시나리오 `ins-04-template-window` | `file.new_from_template` `file.manage_templates` |
| MD-INS-009 | 내 템플릿 폴더 열기(OS 탐색기) | 눈 | 수동 점검 | `file.open_template_folder` |
| MD-INS-010 | 수식·각주·유튜브·박스 표 순수 규칙 | 단위 | `md-studio-insert::math::tests::*`<br>`md-studio-insert::youtube::tests::*`<br>`md-studio-insert::boxtable::tests::*`<br>`md-studio-insert::lines::tests::*` |  |

### TBL — 표 편집(표 명령·그리드 편집 창·박스 표)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-TBL-001 | 표 명령(맞추기·압축·행 아래·열 오른쪽·TSV 복사·HTML 표로)·표 문맥 툴바가 표 글을 덮지 않음 | UI | `flows::table_commands_paste_fit_and_copy`<br>`b6::table_row_and_column_insert_at_caret_cell`<br>`p15::table_and_code_commands_change_the_text`<br>`md-studio-insert::table_html::tests::*`<br>`context_bar_table::table_toolbar_never_covers_the_table_or_the_line_above`<br>`context_bar_table::table_spot_prefers_right_then_below_then_above`<br>시나리오 `tbl-01-table-commands` | `table.fit` `table.compact` `table.row_below` `table.col_right` `table.copy_tsv` `table.to_html` |
| MD-TBL-002 | 표 밖에서는 표 명령이 흐리다(켜짐 판정) | UI | `menu_enabled::caret_context_rules`<br>시나리오 `tbl-01-table-commands` |  |
| MD-TBL-003 | 표 편집 창 = 그리드(칸 편집·되돌리기·HTML 병합 칸·파이프와 줄바꿈 왕복) | UI | `table_grid::markdown_table_edits_in_the_grid_and_writes_back_once`<br>`table_grid::pipes_and_line_breaks_round_trip_and_cancel_keeps_text`<br>`table_grid::undo_inside_dialog_and_discard_prompt`<br>`table_grid::html_table_locks_covered_cells_and_merges_ranges`<br>`table_grid::broken_html_table_is_left_alone`<br>`md-studio-insert::tablerw_cases` | `table.edit` |
| MD-TBL-004 | 박스 표 맞추기·박스 트리 맞추기·선 그리기 | UI | `editor_toolbar_custom::align_box_table_replaces_off_grid_symbols`<br>`c7::box_draw_moves_along_existing_lines`<br>`md-studio-editing::boxtree::tests::*`<br>`md-studio-structure::boxdraw::tests::*`<br>`box_draw::tests::spans`<br>`box_lines::tests::*` | `table.align_box` `tools.box_tree` `tools.box_draw` |
| MD-TBL-005 | 표 칸에서 한글 조합 입력이 칸 편집을 시작한다 | UI | `table_grid::korean_ime_composition_starts_cell_edit` |  |

### SPOT — 문맥 메뉴(누른 자리·여백·스크롤바·미니맵)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-SPOT-001 | 본문 문맥 메뉴: 누른 자리(제목·목록·표·링크·그림·코드·문단·낱말) 묶음이 맨 위 | UI | `spot_menu::body_groups_follow_the_clicked_place`<br>`spot_menu::selection_group_keeps_the_selection`<br>`spot_menu::plain_text_tabs_get_no_markdown_groups`<br>`spot_menu::access_keys_do_not_clash_across_groups_shown_together`<br>`menu_enabled::body_popup_hides_inapplicable_items`<br>`menu_enabled::editor_popup_uses_clicked_caret`<br>`editor_region_menu::tests::regions_pick_their_menus`<br>`md-studio-commands::spot::tests::*`<br>시나리오 `spot-01-place-commands` |  |
| MD-SPOT-002 | 자리 명령이 그 자리를 고친다(제목 수준·목록 종류·할 일·인용·링크 풀기·코드 복사·낱말) | UI | `spot_menu::clicked_place_commands_edit_that_place`<br>`spot_menu::paragraph_quote_task_and_word_groups_edit_that_place`<br>시나리오 `spot-01-place-commands` | `spot.heading_*` `spot.list_*` `spot.task_*` `spot.quote` `spot.unquote` `spot.code_block` `spot.code_copy` `spot.link_copy_url` `spot.link_unwrap` `spot.find_word` `spot.select_word_all` `go.follow_link` |
| MD-SPOT-003 | 빈 줄 자리: 표·그림·링크·다이어그램 삽입 묶음 | UI | `spot_menu::blank_lines_offer_insert_items` | `spot.insert_*` |
| MD-SPOT-004 | 제목 자리: 절 선택·접기·복사·제목 번호 | UI | 시나리오 `spot-02-section-commands` | `spot.section_*` `spot.number_headings` |
| MD-SPOT-005 | 링크·그림·코드 자리: 링크 편집·주소 복사·그림 편집·경로 복사·코드 언어 바꾸기 | UI | 시나리오 `spot-03-link-image-code` | `spot.link_edit` `spot.image_edit` `spot.image_copy_path` `spot.code_language` |
| MD-SPOT-006 | 문제 자리: 본문·여백 메뉴의 「이 문제 교정」 | UI | `spot_menu::problem_lines_offer_a_fix_in_body_and_gutter` | `spot.fix_problem` `editor.gutter_fix_problem` |
| MD-SPOT-007 | 여백(거터) 메뉴: 이 줄 북마크·이동·선택·복사·복제·지우기, 누른 칸이 대상 | UI | `region_menu::gutter_right_click_shows_line_menu_and_keeps_caret`<br>`region_menu::split_pane_gutter_menu_targets_the_pressed_pane`<br>`region_menu::doc_window_gutter_menu_targets_its_pane`<br>`region_menu::region_menus_stay_enabled_when_read_only` | `editor.gutter_bookmark` `editor.gutter_goto` `editor.gutter_select` `editor.gutter_copy` `editor.gutter_duplicate_line` `editor.gutter_delete_line` |
| MD-SPOT-008 | 접기 여백·스크롤바·미니맵 오른쪽 클릭 메뉴 | UI | `region_menu::fold_column_right_click_folds_that_section`<br>`region_menu::minimap_right_click_shows_minimap_menu`<br>`region_menu::scrollbar_right_click_scrolls_without_moving_the_caret`<br>`region_menu::body_right_click_keeps_the_editor_menu` | `editor.gutter_fold` `editor.gutter_unfold` `editor.minimap_here` |
| MD-SPOT-010 | 그림 자리: 그림 파일 열기·파일 탐색기에서 보기(OS 프로그램을 띄운다) | 눈 | 수동 점검 | `spot.image_open` `spot.image_reveal` |
| MD-SPOT-009 | 문맥 메뉴가 원본 팝업과 같은 항목·하위 메뉴 없음 | UI | `delphi_parity::context_menus_follow_the_original_popups`<br>`discoverability::editor_popup_has_no_submenus_and_keeps_line_items` |  |

### PREV — 미리 보기(보기 형태·분할·동기 스크롤·확장 문법)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-PREV-001 | 보기 형태 세 가지(편집기만·분할·미리보기만)와 F9 차례 넘기기 | UI | `view_modes::three_view_modes_and_split_only_in_editor_mode`<br>`p15::start_in_preview_opens_files_preview_only`<br>시나리오 `prev-01-view-modes` | `view.mode_editor` `view.mode_split` `view.mode_preview` `view.preview` `view.preview_only` |
| MD-PREV-002 | 미리보기만이면 편집 명령 흐림·미리보기 메뉴(복사·찾기 단계) | UI | `menu_enabled::preview_only_dims_editor_commands`<br>`menu_enabled::preview_popup_dims_copy_and_find_steps_without_selection_or_matches`<br>`editor_toolbar_custom::preview_only_toolbar_offers_preview_features`<br>시나리오 `prev-01-view-modes` |  |
| MD-PREV-003 | 미리보기 창 구간·스크롤 동기·썸 끌기·큰 문서 측정 예산 | UI | `preview_window::preview_window_shows_only_the_segment_around_the_editor`<br>`preview_window::thumb_drag_follows_mouse_and_shows_content_live`<br>`preview_window::thumb_drag_is_stable_in_a_whole_document_too`<br>`preview_window::preview_only_keyboard_end_rebuilds_the_window_at_the_end`<br>`preview_window::dragging_preview_into_the_spacer_rebuilds_the_segment`<br>`preview_window::preview_measures_blocks_within_a_frame_budget`<br>`bookmark_gutter::preview_only_scrolls_with_the_keyboard`<br>`md-studio-preview::segment::tests::*`<br>`md-studio-preview::view_window::tests::*` |  |
| MD-PREV-004 | 표시 켜고 끄기(줄 번호·자동 줄 바꿈·미니맵·제목 경로·구문 강조·접기 여백·미니 도구 모음)·설정에 저장 | UI | `p15::view_toggles_flip_and_restore`<br>`flows::toggling_a_view_setting_is_saved`<br>`minimap_close::close_button_turns_the_minimap_off`<br>`doc_kinds::syntax_toggle_keeps_the_code_tab_language`<br>시나리오 `prev-02-display-toggles` | `view.line_numbers` `view.word_wrap` `view.minimap` `view.heading_path` `view.syntax_highlight` `view.folding` `view.context_bar` |
| MD-PREV-005 | 편집기 나누기(위아래·좌우·해제), 두 칸이 같은 글 | UI | `flows::editor_split_mirrors_text`<br>`a6::split_has_no_drag_handle_and_commands_split`<br>`p15::split_commands_run`<br>`minimap_close::split_second_pane_has_the_button_and_off_means_none`<br>시나리오 `prev-03-editor-split` | `view.split_down` `view.split_right` `view.unsplit` |
| MD-PREV-006 | 확장 문법(각주·콜아웃·약어·이모지·수식·할 일·임베드) 미리보기 | UI | `preview_syntax::extended_syntax_renders_in_the_preview`<br>`preview_syntax::emoji_and_abbreviations_render_in_the_preview`<br>`preview_syntax::emoji_sequences_render_whole_in_the_preview`<br>`md-studio-preview::syntax_ext::tests::*`<br>`md-studio-preview::footnote::tests::*`<br>`md-studio-preview::callout::tests::*`<br>`md-studio-preview::abbr::tests::*`<br>`md-studio-preview::emoji::tests::*`<br>`md-studio-preview::inline_math::tests::*`<br>`md-studio-preview::task::tests::*`<br>`md-studio-preview::embed::tests::*`<br>`md-studio-preview::blocks::tests::*`<br>`md-studio-preview::links::tests::*`<br>`md-studio-preview::golden_structure_matches_original` |  |
| MD-PREV-007 | 미리보기 표(원본 모양·이스케이프·줄바꿈·정렬·PNG 복사) | UI | `preview_tables::preview_table_looks_like_the_original`<br>`preview_tables::preview_table_cells_keep_escapes_breaks_and_inline_marks`<br>`preview_tables::preview_table_copies_as_png`<br>`k11::preview_table_sort_and_embed_problem_texts`<br>`preview_table::tests::*` |  |
| MD-PREV-008 | 미리보기 안전(그림은 문서 폴더 안만·링크는 http/앵커만·SVG 소독·파서 패닉 격리) | 단위 | `preview::tests::*`<br>`preview_window::parser_panic_text_does_not_kill_the_app`<br>`md-studio-preview::safe::tests::*`<br>`md-studio-preview::depth::tests::*`<br>`preview_ext::depth_tests::*`<br>`safe_open::tests::*`<br>`insert::image_ui::tests::*`<br>`dll_search::tests::*` |  |
| MD-PREV-009 | 미리보기 코드 블록 구문 색·글꼴 크기는 편집기 글꼴을 따르고, 탭은 편집기와 같은 탭 위치까지(원문 탭 그대로 복사) | UI | `preview_font::preview_body_size_follows_the_editor_font_size`<br>`md-studio-preview::srccolor::tests::*`<br>`view5b::preview_tabs_reach_the_next_tab_stop` |  |
| MD-PREV-010 | 수식·mermaid·graphviz 그림 굽기(렌더 모듈) | 단위 | `md-studio-render::tests::*`<br>`md-studio-render::dot::tests::*`<br>`md-studio-render::table::tests::*`<br>`md-studio-render::boxtext::tests::*`<br>`preview_ext::cache_tests::*` |  |
| MD-PREV-011 | 떠 있는 단추(표 도구·코드 복사)가 다가가는 동안 보인다 | UI | `floating_buttons::preview_code_copy_stays_while_reaching_it`<br>`floating_buttons::preview_table_tools_sit_on_the_table_and_stay_while_reaching_them`<br>`mouse_only::diagram_copy_button_puts_the_picture_on_the_clipboard` |  |
| MD-PREV-012 | 링크 위에 마우스를 올리면 주소가 보인다 | UI | `link_hover::hovering_a_link_shows_its_address_until_the_mouse_leaves` |  |
| MD-PREV-013 | 큰 마크다운은 화면 둘레만 구문 해석 | UI | `big_parse::big_markdown_is_parsed_around_the_view`<br>`big_parse::small_markdown_is_parsed_whole`<br>`big_doc::tests::*`<br>`big_doc::big_document_outline_waits_and_hidden_preview_catches_up` |  |

### LIVE — 실시간 미리 보기(편집기 안 위젯)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-LIVE-001 | 실시간 미리보기 켜고 끄기(편집기만 보기에서, 상태 표시줄 칩) | UI | `live_widgets::live_preview_only_in_editor_view_mode`<br>`live_widgets::status_bar_chip_toggles_live_preview`<br>`view5b::live_preview_ignores_stale_sub_settings`<br>시나리오 `live-01-toggle` | `view.live_preview` |
| MD-LIVE-002 | 표기 감추기(캐럿 줄 밖)·건드린 구문만 드러내기·원본과 같은 감출 표기 | UI | `view5b::live_preview_hide_conceals_markup_off_the_caret_line`<br>`view5b::live_preview_reveals_only_the_touched_construct`<br>`live_parity::live_preview_hides_every_inline_marker_like_the_original`<br>`md-studio-preview::livemark::tests::*` |  |
| MD-LIVE-003 | 위젯(글머리·할 일 상자·인용·알림·가로줄·제목 크기·각주 번호) | UI | `view5b::live_preview_draws_bullets_and_toggles_task_boxes`<br>`view5b::live_preview_draws_quotes_alerts_and_rules`<br>`live_widgets::caret_line_heading_is_big_in_the_source`<br>`live_widgets::long_and_setext_headings_scale_without_covering`<br>`live_parity::live_preview_numbers_footnotes`<br>`md-studio-preview::liveblock::tests::*` |  |
| MD-LIVE-004 | 표 위젯(칸 편집·도구 줄·줄바꿈·원본 모양) | UI | `live_widgets::table_widget_cell_edits_in_place`<br>`live_widgets::table_widget_toolbar_runs_table_commands`<br>`live_view6::table_cells_wrap_and_rows_grow`<br>`live_parity::live_preview_draws_tables_like_the_original`<br>`floating_buttons::live_table_toolbar_sits_on_the_table_and_stays_while_reaching_it`<br>`md-studio-preview::livetable::tests::*` |  |
| MD-LIVE-005 | 코드·수식·다이어그램·그림 위젯(깨진 다이어그램은 원문) | UI | `live_view6::code_block_box_with_language_tag_and_copy_button`<br>`live_view6::diagram_and_math_fences_draw_pictures_in_the_source`<br>`live_view6::broken_diagram_stays_plain_source_without_an_error`<br>`live_view6::images_keep_ratio_side_by_side_with_status`<br>`live_view6::double_click_edits_the_code_until_the_caret_leaves`<br>`live_view6::typing_a_fence_closed_keeps_the_code_and_no_room_means_edit`<br>`live_view6::arrows_and_single_clicks_skip_over_pictures`<br>`live_widgets::inline_math_is_drawn_in_a_gap_off_the_caret_line`<br>`live_widgets::math_blocks_reserve_rows_and_preview_below_the_source`<br>`live_widgets::widgets_cover_headings_and_tables_until_the_caret_enters`<br>`floating_buttons::live_code_copy_shows_over_the_whole_block_and_stays_while_reaching_it`<br>`md-studio-preview::livesvg::tests::*` |  |
| MD-LIVE-006 | 큰 문서는 보이는 줄 둘레만 꾸민다 | UI | `live_window::big_document_is_decorated_around_the_visible_lines`<br>`live_window::widgets_follow_the_visible_segment` |  |

### NAV — 홈 탭·도구 창·문서 사이 이동

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-NAV-001 | 홈 탭: 시작 때 열림·설정 끄기·모든 탭 닫으면 홈·하나만 | UI | `home::home_opens_at_start_instead_of_a_blank_document`<br>`home::home_setting_off_starts_with_a_blank_document`<br>`home::closing_every_tab_opens_home`<br>`home::view_home_never_opens_a_second_home`<br>`home::status_bar_hides_document_cells_without_a_document`<br>`home::bottom_dock_follows_whether_a_document_is_open`<br>시나리오 `nav-01-home-tab` | `view.home` |
| MD-NAV-002 | 홈 탭 카드·최근 파일(열기·없는 파일·고정·제거)·최근 폴더·팁·키보드 | UI | `home::recent_file_row_opens_the_document`<br>`home::missing_recent_file_is_listed_but_not_opened`<br>`home::recent_files_pin_and_remove`<br>`home::recent_file_context_menu_does_not_open`<br>`home::added_explorer_folder_shows_in_recent_folders`<br>`home::tip_cycles_and_closes`<br>`home::keyboard_moves_through_cards_and_enter_runs`<br>`home::model::tests::*`<br>시나리오 `nav-01-home-tab` |  |
| MD-NAV-003 | 목차 도구 창 켜고 끄기(F8) | UI | `flows::outline_follows_headings`<br>시나리오 `nav-02-tool-windows` | `view.toggle_outline` |
| MD-NAV-005 | 탐색기 도구 창 켜고 끄기·폴더 열기 | UI | `flows::explorer_opens_a_document`<br>시나리오 `nav-02-tool-windows` | `view.toggle_explorer` `file.open_folder` |
| MD-NAV-006 | 열린 문서 사이 이동(창 > 열린 문서 1~10·다음/이전 문서·문서로 이동) | UI | `delphi_parity::window_menu_lists_open_documents`<br>`p15::go_commands_move_the_caret`<br>시나리오 `nav-03-documents` | `window.doc_*` `go.next_document` `go.prev_document` `go.document` |
| MD-NAV-007 | 문서 링크(lumimd:// 주소·블록 참조·링크 해석·문서 링크로 등록) | UI | `doc_link::explorer_menu_registers_selected_documents_as_links`<br>`doc_link::unsaved_document_cannot_get_links`<br>`doc_link::tests::*`<br>`nav_links::tests::*`<br>`md-studio-commands::uri::tests::*`<br>`md-studio-files::uri_cases`<br>`md-studio-nav::resolve::tests::*`<br>`md-studio-nav::blockref::tests::*`<br>`md-studio-nav::blockref_cases` |  |
| MD-NAV-008 | 상태 표시줄 제목 경로 조각을 누르면 그 자리로 | UI | `flows::status_breadcrumb_parts_jump_to_their_place` |  |

### OUTL — 목차 도구 창

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-OUTL-001 | 목차가 제목·그림·표 묶음을 따라간다(탭 바꿈·닫힌 탭) | UI | `flows::outline_follows_headings`<br>`review_fixes::outline_follows_tab_switch_while_waiting`<br>`review_fixes::closed_tabs_leave_no_outline_entries`<br>`outline_fold::three_groups_number_in_document_order_and_fold`<br>`md-studio-structure::outline::tests::*`<br>`outline::tests::line_offsets`<br>시나리오 `outl-01-outline-panel` |  |
| MD-OUTL-002 | 목차 접기(꺾쇠·화살표 키·모두 접기/펴기·탭마다·세션 복원) | UI | `outline_fold::chevron_folds_and_each_tab_keeps_its_folds`<br>`outline_fold::arrow_keys_fold_and_walk_the_tree`<br>`outline_fold::toggle_all_and_caret_reveals_current_heading`<br>`outline_fold::toggle_all_covers_groups_session_and_items_do_not_drag`<br>`outline_fold::outline_folds_survive_session_restore`<br>시나리오 `outl-01-outline-panel` | `outline.fold` `outline.unfold` `outline.fold_all` `outline.unfold_all` `outline.fold_children` `outline.unfold_children` |
| MD-OUTL-003 | 목차 문맥 메뉴(이동·절 선택·올리기/내리기·절 복사·삭제·그림 열기/주소·표 편집) | UI | `outline_problems::outline_context_menu_by_row_kind`<br>`md-studio-structure::outline_ops::tests::*` | `outline.go` `outline.select_section` `outline.promote` `outline.demote` `outline.copy_section` `outline.delete_section` `outline.open_image` `outline.copy_image_url` `outline.edit_table` |
| MD-OUTL-004 | 목차 끌어 옮기기(접힌 절은 자식째)·검색 거르기 | UI | `outline_fold::dragging_a_folded_section_moves_hidden_children`<br>`outline_problems::outline_search_filters_and_restores_folds`<br>`review_fixes::outline_keys_and_rows_do_not_rebuild_per_row` |  |
| MD-OUTL-005 | 연결 문서 묶음(앞맺음 링크·끌어 옮기기·큰 문서) | UI | `outline_links::linked_documents_group_lists_front_matter_links_and_opens_them`<br>`outline_links::dashed_header_line_makes_linked_documents`<br>`outline_links::documents_without_links_have_no_linked_group`<br>`outline_links::dragging_linked_documents_moves_link_lines_and_undoes`<br>`outline_links::multi_link_lines_cannot_be_dragged`<br>`outline_links::reordered_links_follow_in_large_documents`<br>`md-studio-structure::frontmatter::tests::*`<br>`md-studio-structure::frontmatter::set_property_tests::*` |  |
| MD-OUTL-006 | 잘린 제목·파일 이름은 툴팁으로 전체 | UI | `trunc_tooltip::outline_truncated_heading_shows_full_text_tooltip`<br>`trunc_tooltip::explorer_long_name_is_not_truncated_and_the_list_scrolls_sideways` |  |

### EXPL — 탐색기 도구 창

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-EXPL-001 | 탐색기 맨 위 「내 컴퓨터」·경로 막대 위로·작업 영역 고정·차례·닫기 | UI | `explorer_vscode::explorer_top_level_is_this_pc`<br>`explorer_vscode::explorer_path_bar_goes_up`<br>`explorer_vscode::explorer_sections_pin_order_and_close`<br>`b6::folder_popup_replaces_the_root_with_a_sibling`<br>`folder_popup::tests::*` | `explorer.go_up` `explorer.pin_folder` `explorer.remove_root` `explorer.move_root_up` `explorer.move_root_down` `explorer.pick_root` |
| MD-EXPL-002 | 탐색기 파일 작업(새 파일·새 폴더·잘라내기·복사·붙여넣기·이름 바꾸기·휴지통) | UI | `explorer_vscode::explorer_new_file_and_folder_are_context_menu_only`<br>`explorer_vscode::active_document_is_revealed_and_files_copy_paste_by_command` | `explorer.new_file` `explorer.new_folder` `explorer.cut` `explorer.copy` `explorer.paste` `explorer.rename` `explorer.delete` |
| MD-EXPL-003 | 탐색기 보기(지금 문서 드러내기·거르기 입력·모두 접기/펴기·새로 고침·숨김 파일) | UI | `explorer_vscode::active_document_is_revealed_and_files_copy_paste_by_command`<br>`explorer_vscode::explorer_filter_accepts_typing`<br>시나리오 `expl-01-explorer` | `explorer.collapse_all` `explorer.expand_all` `explorer.refresh` `explorer.toggle_hidden` |
| MD-EXPL-004 | 탐색기에서 열기·경로 복사·상대 경로 복사 | UI | `flows::explorer_opens_a_document` | `explorer.open` `explorer.copy_path` `explorer.copy_relative_path` `explorer.link_document` |
| MD-EXPL-005 | OS 파일 탐색기에서 보기(탐색기·탭·그림) | 눈 | 수동 점검 | `explorer.reveal` `tabs.reveal` |

### LINT — 문제·자동 수정·도구(한영 변환·박스 그리기)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-LINT-001 | 문제 도구 창: 목록·거르기·검색·줄로 이동·상한 표시 | UI | `outline_problems::problems_tool_window_lists_filters_and_jumps`<br>`outline_problems::problems_search_filters_rows`<br>`outline_problems::problems_are_capped_and_the_panel_says_so`<br>`outline_problems::wrapped_long_line_problem_is_listed_once_and_selectable`<br>시나리오 `nav-02-tool-windows` | `view.toggle_problems` |
| MD-LINT-002 | 문제 자동 수정(문서 전체·한 줄·깨진 링크)과 빠른 수정 메뉴 | UI | `quick_fix::broken_link_quick_fix_unlinks_and_undoes_once`<br>`quick_fix::code_action_menu_lists_the_fixes`<br>`quick_fix::line_fix_changes_only_that_line_and_offers_f7`<br>`quick_fix::problems_panel_quick_fix_opens_the_menu`<br>`outline_problems::problems_panel_fixes_one_problem`<br>`quick_fix::bare_url_quick_fix_wraps_the_urls_on_that_line`<br>`quick_fix::f7_fixes_several_rules_at_once`<br>`quick_fix::structure_quick_fixes_change_one_problem`<br>`lint_fixes::tests::*`<br>`md-studio-editing::autofix::tests::*`<br>시나리오 `lint-01-autofix-hangul`<br>시나리오 `lint-03-autofix-rules` | `tools.autofix` |
| MD-LINT-003 | 린트 규칙·편집기 표시(물결선이 편집을 따라간다) | UI | `outline_problems::lint_reaches_the_editor_and_follows_edits`<br>`lint_marks::tests::*`<br>`md-studio-structure::lint::tests::*`<br>`md-studio-commands::problems::tests::*` |  |
| MD-LINT-004 | 한영 변환(캐럿 앞 낱말·고른 글) | UI | `doc_kinds::hangul_swap_converts_the_word_before_the_caret`<br>`hangul_fix::tests::*`<br>시나리오 `lint-01-autofix-hangul` | `tools.hangul_fix` |
| MD-LINT-005 | 외부 프로그램 메뉴(등록한 것이 없으면 설정 명령 하나·있으면 하위 메뉴)·명령 팔레트·단축키 칸 | UI | `programs::menu_palette_and_keymap_follow_the_list`<br>`programs::shortcut_runs_program_and_output_opens_as_new_document` | `tools.program_*` `tools.programs` `tools.programs_first` |
| MD-LINT-006 | 외부 프로그램 설정 창(추가·매크로 넣기·순서·삭제·검사·[저장]만 씀·지문) | UI | `programs::dialog_adds_orders_validates_and_saves`<br>`programs::tests::prefs_round_trip_and_tolerate_unknown_output`<br>`programs::tests::fingerprint_changes_with_program_args_or_folder`<br>시나리오 `lint-02-programs` |  |
| MD-LINT-007 | 외부 프로그램 매크로 펼치기·인자 배열(셸 없음)·셸 주입·옵션 주입 거절·실행 파일 검사·처음 실행 확인 | UI | `programs::macros::tests::*`<br>`programs::tests::plan_uses_document_folder_by_default`<br>`programs::shell_injection_and_missing_values_are_refused`<br>`programs::unconfirmed_program_asks_first_and_messages_get_output`<br>`programs::tests::plugins_and_mcp_cannot_run_programs`<br>`programs::unix_scripts_run_with_verbatim_arguments_and_need_the_execute_bit` |  |
| MD-LINT-008 | 외부 프로그램 출력 받기(메시지 창·새 문서, 시간 한도·취소·큰 출력 자르기·UTF-8/CP949) | UI | `programs::runner::tests::*`<br>`programs::unconfirmed_program_asks_first_and_messages_get_output` | `tools.program_stop` |

### EXP — 내보내기(HTML·PDF·HWPX·Word·Pandoc·TextBundle)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-EXP-001 | HTML 내보내기(대화상자 → 문서 옆 파일) | UI | `flows::export_html_and_pdf_write_files`<br>`md-studio-export::html_ext::tests::*`<br>`md-studio-export::tests::*`<br>시나리오 `exp-01-html` | `file.export_html` |
| MD-EXP-002 | PDF 내보내기 | UI | `flows::export_html_and_pdf_write_files`<br>`md-studio-export::pdf::tests::*`<br>`md-studio-export::math_bake::tests::*`<br>시나리오 `exp-02-pdf-docx-hwpx` | `file.export_pdf` |
| MD-EXP-003 | Word(.docx) 내보내기(Pandoc 없이) | UI | `q16::export_docx_is_listed_without_pandoc_and_writes_a_word_document`<br>`md-studio-export::docx::tests::*`<br>시나리오 `exp-02-pdf-docx-hwpx` | `file.export_docx` |
| MD-EXP-004 | 아래한글(.hwpx) 내보내기(패키지 구조·다시 들여오기) — 화면·MCP 에서는 숨김(한컴 한글 실물 확인 전), 시험만 켜서 짓는다 | UI | `q16::export_hwpx_writes_a_valid_package`<br>`md-studio-export::hwpx::tests::*`<br>`md-studio-export::hwpeqn::tests::*`<br>`md-studio-export::hwpeqn_rev::tests::*`<br>`md-studio-export::hwpeqn_specs` | `file.export_hwpx` |
| MD-EXP-005 | Pandoc 내보내기(인수·.part 바꿔 끼우기·「Pandoc 사용」 끄면 숨김·내려받기 이어받기) | UI | `q16::export_pandoc_runs_the_executable_with_expected_args`<br>`p15::use_pandoc_off_hides_pandoc`<br>`external_tools::tests::pandoc_download_resumes_and_checks_the_hash`<br>`md-studio-export::pandoc::tests::*` | `file.export_pandoc` |
| MD-EXP-006 | TextBundle·TextPack 저장·열기·내보내기·열린 묶음의 이름 바꾸기·옮기기 따라가기 | UI | `save_watch::renamed_textpack_is_followed_by_its_tab`<br>`save_watch::renamed_textbundle_folder_is_followed_by_its_tab`<br>`tab_files::tests::resolve_in_runs_off_thread_with_a_given_work_dir`<br>`textbundle::save_as_textbundle_and_back_to_markdown`<br>`textbundle::textbundle_folder_opens_from_its_text_file`<br>`textbundle::textpack_opens_saves_back_and_cleans_up`<br>`textbundle::textpack_with_content_at_root`<br>`textbundle::export_textpack_makes_a_copy`<br>`save_watch::big_textpack_saves_in_background_without_false_alarm`<br>`save_watch::big_save_as_textpack_and_back_in_background`<br>`save_watch::textpack_with_big_images_repacks_in_background`<br>`bundle_save::tests::*`<br>시나리오 `exp-03-textbundle` | `file.save_as_textbundle` |
| MD-EXP-007 | 내보내기 대화상자(이름 검사·확장자만 바꿈·덮어쓰기 확인·바로 쓰고 열기·왼쪽 목록 이름 안 잘림) | UI | `export_dialog::export_dialog_writes_directly_and_opens`<br>`export_dialog::export_dialog_asks_before_overwriting`<br>`export_dialog::export_dialog_rejects_bad_names`<br>`export_dialog::export_dialog_swaps_only_the_extension`<br>`export::target_path::tests::*`<br>`md-studio-export::targets::tests::*`<br>`export_dialog::export_list_titles_fit_in_ko_and_en` | `file.export` |
| MD-EXP-008 | 클립보드 HTML·공유 형식 | 단위 | `md-studio-export::cf_html::tests::*`<br>`md-studio-export::share::tests::*` |  |
| MD-EXP-009 | 내보낸 결과물의 실제 모양(PDF·Word·HWPX 를 한글·Word·PDF 뷰어로 열어 본다) | 눈 | 수동 점검 |  |

### IMP — 가져오기(HWP·HWPX·Word·PDF·웹 문서)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-IMP-001 | 열기가 가져오기 형식(HWP·HWPX·Word·PDF·엑셀)을 같은 폴더 .md 로 바꿔 연다(덮어쓰지 않음) | UI | `open_import::open_converts_importable_documents_next_to_the_source`<br>`open_import::import_target_never_overwrites`<br>`open_import::open_dialog_filters_cover_markdown_and_importable_documents`<br>시나리오 `imp-01-word-round-trip` | `file.import_hwp` |
| MD-IMP-002 | 암호 걸린 PDF·HWPX 는 암호를 묻는다 | UI | `j10::locked_pdf_import_asks_for_the_password`<br>`k11::locked_hwpx_import_asks_for_the_password`<br>`md-studio-export::doc_crypt::tests::*` |  |
| MD-IMP-003 | HWP(3·5)·HWPX 가져오기 변환 규칙 | 단위 | `md-studio-export::hwp3_import::tests::*`<br>`md-studio-export::hwp3_johab::tests::*`<br>`md-studio-export::hwp5::tests::*`<br>`md-studio-export::hwpx_import::tests::*`<br>`md-studio-export::doc_import::tests::*` |  |
| MD-IMP-004 | PDF 가져오기(단·표·영역·글자 묶음) | 단위 | `md-studio-export::pdf_import::tests::*`<br>`md-studio-export::pdf_cluster::tests::*`<br>`md-studio-export::pdf_columns::tests::*`<br>`md-studio-export::pdf_regions::tests::*`<br>`md-studio-export::pdf_geom::tests::*`<br>`md-studio-export::pdf_fix::tests::*`<br>`md-studio-export::pdf_clip::tests::*` |  |
| MD-IMP-005 | HTML → 마크다운·가져오기 한도(그림 수·총량) | 단위 | `md-studio-export::html2md::tests::*`<br>`md-studio-export::import_limits::tests::*` |  |
| MD-IMP-006 | 실제 한글·Word·PDF 문서 묶음(사람이 가진 파일) 가져오기 결과 확인 | 눈 | 수동 점검 |  |

### SET — 설정 창 10쪽

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-SET-001 | 설정 창 [확인] = 파일에 쓰기, [취소]·Esc = 열 때 값, 틀린 값이면 열린 채 | UI | `settings_txn::save_writes_the_changed_value`<br>`settings_txn::cancel_restores_values_and_leaves_the_file`<br>`settings_txn::invalid_value_keeps_the_dialog_open`<br>`ext::settings_ui::tests::validators`<br>시나리오 `set-01-general-save-cancel` | `app.settings` |
| MD-SET-002 | 일반 쪽(홈 탭·창 위치 기억·미리보기로 열기) | UI | `p15::remember_window_checkbox_drives_the_shell_setting`<br>`p15::start_in_preview_opens_files_preview_only`<br>`home::home_setting_off_starts_with_a_blank_document`<br>시나리오 `set-01-general-save-cancel` |  |
| MD-SET-003 | 설정 값 기본값·부분 TOML·옛 키 무시 | 단위 | `p15::new_setting_defaults_and_round_trip`<br>`prefs::tests::old_git_sections_are_ignored`<br>`look_prefs::tests::*`<br>`media_prefs::tests::*`<br>`system_prefs::tests::*`<br>`manage::editor_prefs::tests::*`<br>`cmd_gaps::tests::display_defaults_and_partial_toml`<br>`ext::ext_prefs::tests::*`<br>`a6::everything_key_migrates_to_files`<br>시나리오 `prev-02-display-toggles` |  |
| MD-SET-004 | 10쪽이 모두 열린다(일반·문서·편집기·단축키·모양·구문 색·AI·MCP·시스템·터미널)·공용 틀 | UI | `p15::settings_dialog_uses_the_shared_frame`<br>시나리오 `set-02-every-page` |  |
| MD-SET-005 | 편집기 글꼴·UI 글꼴 고르기(고정폭 거르기·키) | UI | `font_pick::editor_font_picker_filters_monospace_and_picks`<br>`font_pick::ui_font_picker_lists_all_and_keys_work`<br>`font_install::tests::*` |  |
| MD-SET-006 | 구문 색 쪽이 설정에 쓴다 | UI | `g9::source_colors_page_writes_prefs` |  |
| MD-SET-007 | 시스템 쪽: 네트워크·프록시·진단 로그·미니덤프 동의 | UI | `a6::network_page_and_proxy_applied`<br>`a6::crash_dump_asks_for_consent_once`<br>`p15::diag_log_off_means_level_off` |  |
| MD-SET-008 | 외부 도구 쪽([저장]·[취소] 따름) | UI | `c7::external_tools_page_follows_save_and_cancel` | `tools.external` |
| MD-SET-009 | 설정 창 각 쪽의 실제 모양(배치·잘림·색) | 눈 | 수동 점검 |  |

### KEY — 단축키·키맵 프리셋·메뉴 접근 키

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-KEY-001 | 기본 단축키가 편집기에서 명령에 닿는다·원본 단축키 | UI | `keymap::shortcuts_reach_commands_from_the_editor`<br>`delphi_parity::original_default_shortcuts_reach_the_same_commands`<br>`delphi_parity::restored_original_keys_dispatch_from_the_editor`<br>`p15::original_keys_for_snippet_and_settings`<br>시나리오 `key-01-shortcuts` |  |
| MD-KEY-002 | 단축키 겹침 없음·예약 키 피하기·3타 이하·실제 초점 자리 | UI | `keymap::shortcuts_do_not_conflict_in_registry`<br>`keymap::shortcuts_have_at_most_three_keys_and_avoid_reserved_keys`<br>`keymap::no_hidden_conflicts_at_real_focus_targets`<br>`review_fixes::disabled_commands_do_not_run_from_keys` |  |
| MD-KEY-003 | 단축키 설정 쪽(가상화 목록·찾기·키 지정·파일 쓰기)·단축키 파일 | UI | `keymap_page::keymap_page_opens_from_the_menu_and_virtualizes_the_list`<br>`keymap_page::keymap_page_search_filters_and_sorts`<br>`keymap_page::keymap_page_assigns_keys_and_writes_the_file`<br>`manage::keymap_ui::tests::*`<br>`ext::keymap_file::tests::*`<br>시나리오 `key-02-keymap-windows` | `tools.keymap` `tools.keymap_file` `tools.keymap_reload` |
| MD-KEY-004 | 편집기 단축키 배치(프리셋 미리 보기·적용·되돌리기·VS Code 프리셋) | UI | `c7::editor_keymap_presets_preview_apply_and_undo`<br>`data_packs::vscode_keymap_is_a_builtin_preset_without_rejections`<br>`ext::data_pack::tests::builtin_keymap_ids_follow_the_preset_files`<br>`manage::keymap_presets::tests::*`<br>시나리오 `key-02-keymap-windows` | `tools.keymap_presets` |
| MD-KEY-005 | 메뉴 접근 키(겹침 없음·영어는 이름 안 글자)·메뉴 모양·메뉴 지도 | UI | `menus::every_menu_and_popup_item_has_a_unique_access_key`<br>`menus::english_access_keys_are_letters_inside_the_name`<br>`menus::menu_bar_menus_are_short_and_shallow`<br>`menus::menu_map_matches_the_registry`<br>`menus::zip_menu_map_differs_only_by_the_store_update_item`<br>`menus::menu_review_layout_holds`<br>`menus::menu_bar_commands_have_icons`<br>`menus::menus_rebuild_without_documents`<br>`cmd_gaps::tests::catalog_keys_match_and_access_keys_are_unique`<br>`discoverability::edit_menu_has_no_table_lines_selection_submenus` |  |
| MD-KEY-006 | 명령 켜짐 판정(문서 없음·할 일 기다림·캐럿 문맥·탭 수)·재진입 안전 | UI | `menu_enabled::without_documents_document_commands_are_dim`<br>`menu_enabled::commands_wait_for_something_to_do`<br>`menu_enabled::caret_context_rules`<br>`menu_enabled::tabs_split_and_tab_count`<br>`menu_enabled::caret_moves_do_not_rebuild_menus`<br>`reentry::*` |  |
| MD-KEY-007 | 원본(Delphi) 명령마다 대응 명령이 있다 | UI | `delphi_parity::every_original_command_has_a_registry_command`<br>`p15::phrase_and_user_info_commands_are_gone` |  |
| MD-KEY-008 | 명령 팔레트 | UI | `p15::remaining_edit_and_app_commands_run` | `app.command_palette` |
| MD-KEY-009 | 한글 IME 실입력(조합 중 단축키·자동 완성·표 칸) — 3개 OS | 눈 | 수동 점검 |  |

### PLUG — 플러그인(실행·결과 표시·매니저·설치·새 플러그인·예제)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-PLUG-001 | 고치는 플러그인: 바로 반영·알림 「N곳을 고쳤습니다」·[되돌리기] | UI | `plugin_extras::fixing_plugin_shows_a_toast_and_undo_restores_the_document`<br>시나리오 `plug-01-fix-toast` |  |
| MD-PLUG-002 | 점검 플러그인: 「점검 결과」 탭(플러그인별 묶음·다시 실행 교체·줄로 이동) | UI | `plugin_extras::check_plugin_fills_the_findings_tab_and_rerun_replaces_its_group`<br>시나리오 `plug-02-check-findings` |  |
| MD-PLUG-003 | 보고서 플러그인: 제목 붙은 새 탭 | UI | `plugin_extras::report_plugin_opens_a_titled_new_tab`<br>시나리오 `plug-03-report-tab` |  |
| MD-PLUG-004 | 플러그인 칸 명령(팔레트·단축키)·실행 취소 한 번 | UI | `scripts_easy::script_slot_runs_from_palette_and_undo_reverts`<br>`md-studio-scripts::slots::tests::*`<br>시나리오 `plug-04-sort-lines-undo` | `script.run_*` `plugin.run` `tools.script_stop` |
| MD-PLUG-005 | 플러그인 매니저(목록 하나·복사·켜기/끄기·그룹 관리·처음 접힘·기본 편집은 사본) | UI | `scripts_easy::plugin_manager_lists_copies_toggles_and_runs`<br>`scripts_easy::plugin_manager_manages_groups`<br>`scripts_easy::plugin_manager_shows_one_list_and_edits_builtins_through_copies`<br>`plugin_extras::manager_orders_builtin_groups_and_starts_folded`<br>`ext::scripts_ui::tests::*`<br>`ext::plugin_manager::tests::*`<br>`ext::plugin_manager::icon_tests::*` | `tools.scripts` |
| MD-PLUG-006 | 플러그인 코드 탭(JS 완성·실행은 마지막 문서에)·정보 대화상자(머리 주석 다시 쓰기) | UI | `scripts_easy::plugin_file_opens_as_a_code_tab_and_runs_on_the_last_document`<br>`scripts_easy::plugin_info_dialog_rewrites_the_header_comment`<br>`ext::plugin_assist::tests::*`<br>`md-studio-scripts::header::tests::*` | `plugin.info` |
| MD-PLUG-007 | 「새 플러그인」 대화상자(이름·ID 중복·그룹·권한·이벤트·시작 틀) | UI | `plugin_new::fill_create_opens_code_tab_and_selects_in_manager`<br>`plugin_new::duplicate_id_blocks_and_korean_name_needs_an_id`<br>`plugin_new::group_dropdown_and_new_group`<br>`plugin_new::starter_permissions_events_and_network_reach_the_header`<br>`plugin_new::focus_rings_are_not_clipped`<br>`ext::plugin_new::tests::*`<br>`md-studio-scripts::newplugin::tests::*` | `script.new` |
| MD-PLUG-008 | AI 로 플러그인 만들기(검사 → 미리 보기 → 실행 허락 없이 저장) | UI | `scripts_easy::ai_script_draft_is_checked_previewed_and_saved_untrusted`<br>`md-studio-scripts::author::tests::*` | `script.ai_new` |
| MD-PLUG-009 | .lumiplugin 설치(확인 상자·신뢰 안 줌·끌어 놓기·시작 인자·둘째 실행)·내보내기 | UI | `plugin_extras::package_install_confirms_and_never_trusts`<br>`plugin_assoc::launch_argument_package_opens_install_confirm_not_a_tab`<br>`plugin_assoc::second_instance_package_opens_install_confirm`<br>`ext::plugin_package::tests::*`<br>`md-studio-scripts::package::tests::*` | `plugin.install` |
| MD-PLUG-010 | 플러그인 호스트(sc.storage·이벤트 고리 방지·작업 폴더 쓰기·앱 요청·권한) | UI | `plugin_extras::storage_survives_between_runs_and_failed_runs_do_not_write`<br>`plugin_extras::opened_and_closed_events_run_once_without_loops`<br>`plugin_extras::workspace_writes_are_applied_after_the_run`<br>`scripts_host::saved_event_runs_trusted_scripts_once`<br>`scripts_host::script_reads_the_app_and_its_requests_are_applied`<br>`scripts_host::script_without_permission_gets_no_app_description` |  |
| MD-PLUG-011 | 플러그인 엔진(JS 실행·기능 표 OPS·권한·저장소·작업 폴더·자료 묶음) | 단위 | `md-studio-scripts::tests::*`<br>`md-studio-scripts::hostapi::tests::*`<br>`md-studio-scripts::ops::tests::*`<br>`md-studio-scripts::ops::blocked_tests::*`<br>`md-studio-scripts::storage::tests::*`<br>`md-studio-scripts::workspace::tests::*`<br>`md-studio-scripts::pack::tests::*`<br>`md-studio-scripts::form::tests::*`<br>`md-studio-scripts::net::tests::*`<br>`md-studio-scripts::tests_m::*`<br>`md-studio-scripts::tests_recipes::*` |  |
| MD-PLUG-012 | 기본 플러그인 33개가 예제 문서에서 기대대로(고침·점검·보고서·상태) | 단위 | `md-studio-scripts::tests_plugins_a::*`<br>`md-studio-scripts::tests_plugins_b::*`<br>`md-studio-scripts::tests_samples::*`<br>`md-studio-scripts::tests_examples::*` |  |
| MD-PLUG-013 | 플러그인 예제 문서 받기([예제 문서] → 복사·README·다시 받기 확인) | UI | `plugin_extras::sample_documents_button_copies_opens_readme_and_asks_before_recopying` |  |
| MD-PLUG-014 | 자료 묶음(숨김 상태 — 기본 묶음 유효성·설치 경로) | UI | `data_packs::hidden_by_default_manager_has_no_pack_section_and_pack_files_are_refused`<br>`data_packs::bundled_pack_installs_into_lists_and_is_removed_by_pack`<br>`data_packs::manager_pack_section_joins_list_keys_and_search`<br>`data_packs::new_pack_form_lists_my_items_and_builds`<br>`data_packs::pack_file_installs_through_the_plugin_door_and_feeds_keymaps_and_corrections`<br>`data_packs::same_names_are_skipped_by_default_and_overwritten_on_choice`<br>`ext::data_pack::tests::bundled_packs_are_valid_and_match_between_languages` |  |
| MD-PLUG-015 | 네트워크를 쓰는 기본 플러그인(웹 스크랩·링크 검사)을 실제 웹에 돌려 본다 | 눈 | 수동 점검 |  |
| MD-PLUG-016 | 플러그인 템플릿·스니펫 API(template.list·template.new·snippet.insert·template.expand — 권한·기본 토큰 보호·사용자 정보 공유 설정·값 검사·{{커서}} 캐럿·설명서 예제 둘(회의록 새 문서·선택한 목록으로 체크리스트)·반복·조건 블록 blocks·목록 values) | UI | `plugin_templates::plugin_inserts_snippets_and_makes_documents_from_templates`<br>`plugin_templates::plugin_without_permission_cannot_use_templates`<br>`md-studio-scripts::tests_templates::*`<br>`md-studio-files::tokens::tests::parse_values_rules` |  |

### AI — AI 채팅·에이전트

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-AI-001 | AI 채팅 창(슬래시 카드·자료·즐겨찾기·보이는 카드만 그리기) | UI | `chat_find::chat_panel_slash_cards_and_material`<br>`chat_find::chat_favorites_keep_and_reuse_prompts`<br>`chat_find::chat_list_builds_only_visible_cards`<br>`ext::ai_chat::tests::*`<br>시나리오 `ai-01-chat-panel` | `view.toggle_ai_chat` `ai.new_chat` `ai.cancel` |
| MD-AI-002 | AI 설정 쪽(공용 제공자 목록·Gemini CLI 프리셋) | UI | `ai_settings::ai_page_uses_the_shared_provider_list`<br>`ai_settings::gemini_cli_preset_is_listed_and_usable`<br>`ext::ai_providers::tests::*`<br>`md-studio-ai::preset::tests::*` | `ai.settings` |
| MD-AI-003 | 채팅 시나리오(가짜 제공자): 읽기 도구·쓰기 도구·권한 거절·쓰기 거절·틀린 인자 | UI | `chat_scenarios::*` |  |
| MD-AI-004 | 에이전트 도구(문서 읽기·쓰기 확인·제안 모아 검토·취소) | UI | `agent_tools::*`<br>`mouse_only::agent_permission_card_starts_only_on_click`<br>`ext::ai_agent::tests::fingerprint_depends_on_cli_and_scope`<br>`ext::ai_agent::tests::http_tool_handler_reads_scoped_docs_only`<br>`ext::ai_agent::tests::session_token_goes_only_to_cli_parts`<br>`ext::ai_agent::tests::write_confirmation_wait_is_cancellable_and_has_a_deadline`<br>`ext::ai_review::tests::*`<br>`md-studio-commands::agent::tests::*` |  |
| MD-AI-005 | 대화 기록(문서별 저장·불러오기·끄기) | UI | `g9::chat_history_is_saved_per_document_and_loads_back`<br>`g9::chat_history_can_be_turned_off`<br>`md-studio-ai::history::tests::*` |  |
| MD-AI-006 | AI 편집 명령(요약·번역·다듬기·쉽게·제목·구조·교정·문서 구조·링크) — 고른 글 판정 | UI | `menu_enabled::caret_context_rules`<br>`md-studio-ai::prompt::tests::*`<br>`md-studio-ai::textpos::tests::*` | `ai.edit.*` |
| MD-AI-007 | 실제 AI 제공자(Claude·OpenAI·Gemini CLI·Ollama) 호출 | 눈 | 수동 점검 |  |
| MD-AI-008 | 부적절한 응답 신고(Store 11.16): 답 카드·AI 편집 미리보기에만 버튼, 지원 페이지를 바깥 주소 관문으로 열고 알림 — 응답은 보내지 않음 | UI | `ai_policy::report_button_is_on_answer_cards_and_opens_the_support_page` |  |
| MD-AI-009 | HTTP 제공자 첫 전송 고지(Store 10.5.2): (제공자, 호스트)마다 한 번, 로컬 서버 제외, [취소]는 보내지 않고 입력을 남김 · [전송 동의 초기화](CLI·HTTP) | UI | `ai_policy::http_provider_asks_once_before_sending`<br>`ai_policy::consent_reset_clears_cli_and_http_consent`<br>`md-studio-ai::preset::tests::http_consent_is_per_provider_and_host` |  |
| MD-AI-010 | 저장된 키·토큰 모두 삭제(Store 10.2.7): 확인 뒤 이 앱이 아는 항목(AI 키 `ai:<프리셋>`·MCP 연결 토큰·설치된 플러그인의 비밀값)만 지우고 키 상태 표시가 바로 바뀜, 모르는 이름은 남김 | UI | `ai_policy::delete_all_keys_removes_only_the_app_ai_keys` |  |
| MD-AI-011 | 설치된 AI CLI 자동 연결: 시작 때 배경에서 실행 파일만 찾음(주 스레드 기다리지 않음, 가짜 찾기), 없음/Claude/Codex/Gemini/여럿 → Claude Code → Codex → Gemini CLI 차례로 기본, 알림 한 번, 사용자 선택·키 있는 HTTP 제공자 보존, 자동 선택 뒤 CLI 가 사라지면 다음 것·빈 상태, 빈 상태 [AI 설정] 버튼·모델 칩 「AI 설정 필요」, [다시 찾기] 뒤 연결 | UI | `ai_autodetect::*`<br>`md-studio-ai::preset::tests::auto_pick_follows_installed_clis_until_the_user_chooses` |  |

### MCP — MCP 서버

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-MCP-001 | MCP 도구: 문서 열기·저장·내보내기·검색·그림·템플릿(사용자 정의 토큰 values·반복·조건 블록)·스냅숏·앱 도구·열 블록 고르기·범위 지우기 | UI | `mcp_review::open_document_plain_bundles_and_conversion`<br>`mcp_review::save_document_plain_and_bundles`<br>`mcp_review::export_every_built_in_format`<br>`mcp_review::builtin_export_answers_from_the_background`<br>`mcp_review::insert_undo_and_template_tools`<br>`mcp_review::snapshot_follows_new_document_and_sequential_edits`<br>`mcp_review::render_picture_tool`<br>`mcp_review::view_and_read_app_tools`<br>`mcp_review::list_commands_menu_shortcut_runs_and_hidden_tools`<br>`mcp_review::search_find_and_open_url`<br>`mcp_review::select_block_is_the_editor_column_block`<br>`mcp_review::delete_range_confirms_and_undoes_in_one_step`<br>`mcp_review::template_values_fill_custom_tokens_only`<br>`mcp_review::template_blocks_repeat_rows_from_list_values` |  |
| MD-MCP-002 | MCP 안전(허용 폴더·읽기 전용 탭 거절·확인 기한·종료 금지·run_command 허용 목록·사용자 정보 기본 끔·호출 기록) | UI | `mcp_review::file_tools_stay_inside_allowed_folders`<br>`mcp_review::read_only_tab_refuses_writes`<br>`mcp_review::expired_confirmation_closes_and_late_approve_changes_nothing`<br>`k11::mcp_app_tools_confirm_and_never_quit`<br>`mcp_review::run_command_allow_list_matches_the_registry`<br>`mcp_review::allow_list_has_no_protection_toggles_or_forwarders`<br>`mcp_review::agent_snippets_and_templates_withhold_user_info_when_sharing_is_off`<br>`mcp_review::mcp_calls_are_logged_in_the_messages_panel`<br>`mcp_review::textpack_outside_change_is_reported_as_disk_changed`<br>`ext::mcp_tools_more::tests::*` |  |
| MD-MCP-003 | MCP 서버 켜기·연결 설정(토큰 일부 표시·Codex 설정 병합·Claude Desktop 복사·옛 등록 자동 갱신) | UI | `a6::mcp_connect_rows_render_masked`<br>`a6::mcp_connect_rows_have_register_in_zip_build`<br>`mcp_connect::tests::*`<br>`editor_toolbar_custom::status_bar_shows_mcp_state_and_zoom_control`<br>`md-studio-mcp::connect::tests::*` | `tools.mcp_toggle` `tools.mcp_claude_desktop` |
| MD-MCP-004 | MCP 프로토콜·도구 목록·경로·문서 규칙(모듈) | 단위 | `md-studio-mcp::tests::*`<br>`md-studio-mcp::catalog::tests::*`<br>`md-studio-mcp::docs::tests::*`<br>`md-studio-mcp::paths::tests::*` |  |
| MD-MCP-005 | 실제 Claude Code·Codex·Claude Desktop 에 연결해 도구 호출 | 눈 | 수동 점검 |  |

### TERM — 터미널

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-TERM-001 | 터미널(문서 폴더에서 시작·에코·닫으면 셸 종료·다시 열면 폴더 따라감) | UI | `terminal_panel::terminal_opens_in_the_document_folder_and_echoes`<br>`terminal_panel::terminal_close_ends_the_shell_process`<br>`terminal_panel::reopening_the_terminal_follows_the_document_folder`<br>시나리오 `term-01-terminal-panel` | `view.terminal` `terminal.new` |
| MD-TERM-002 | 터미널 키(통과 목록 밖은 셸로)·설정 쪽·문서 환경 변수 기본 끔 | UI | `terminal_panel::terminal_keys_go_to_the_shell_except_the_pass_through_list`<br>`terminal_panel::terminal_settings_page_and_menu`<br>`terminal_panel::terminal_document_env_is_off_by_default`<br>`terminal::tests::*` |  |

### HELP — 도움말·업데이트·프로그램 정보·문구

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-HELP-001 | F1 도움말·프로그램 정보(버전 히스토리·이용약관·라이선스 링크) | UI | `flows::f1_opens_help_and_about_opens`<br>`manage::licenses::tests::*`<br>`app_version::tests::*`<br>`app_icon::tests::*`<br>시나리오 `help-01-about-and-info` | `app.about` `help.manual` `help.licenses` `help.terms` |
| MD-HELP-002 | 마크다운 문법 안내·단축키 목록(제스처 절) | UI | `p15::help_and_manager_commands_open_dialogs`<br>`discoverability::shortcuts_page_has_gestures_section` | `help.markdown_guide` `help.shortcuts` |
| MD-HELP-003 | 도움말 쪽(ko/en 구조 같음·링크 해석·대화상자 F1 문맥·플러그인 쪽 표) | 단위 | `ext::help::tests::*`<br>`dialogs::every_dialog_has_an_f1_context_with_a_help_page` |  |
| MD-HELP-009 | 도움말 목차 부 머리글(번호 십 단위)·머리글이 있어도 쪽 선택·웹용 그림 줄 거르기 | UI | `manual::help_toc_has_part_headings_and_pages_still_select`<br>`ext::help::tests::image_only_lines_are_dropped_outside_fences`<br>`ext::help::tests::page_names_are_numbered_in_order_and_grouped` |  |
| MD-HELP-004 | 설명서 대조(메뉴·설정 칸이 설명서에 나온다 — 대조율이 떨어지지 않는다) | UI | `manual::dump_ui_lists_menus_settings_and_dialogs`<br>`manual::manual_coverage_does_not_drop`<br>`manual_inventory::tests::*` |  |
| MD-HELP-010 | 설명서 본문 검증(금지 용어·메뉴 경로·단축키 표기·숨긴 기능 문구·화면 문구 인용 — 파서는 코드·링크 대상 제외) | 단위 | `manual_text::*`<br>`manual_md::*` |  |
| MD-HELP-005 | 업데이트 확인(건너뛴 판·새 판 안내 한 번·적용 모드 이름) | UI | `p15::update_notes_open_once_after_the_new_version_starts`<br>`p15::zip_build_has_check_update_only`<br>`p15::store_build_has_store_update_item_only`<br>`package::tests::desktop_integration_follows_package_and_test_override`<br>`ext::update_ui::tests::*`<br>`update_install::tests::*`<br>`external_tools::tests::latest_release_check_reads_the_fake_api` | `help.check_update` |
| MD-HELP-006 | 문구: 하드코딩 금지(한글·영어)·카탈로그 완비·두 언어 | 단위 | `strings::*`<br>`catalogs::registry_and_catalogs_are_complete`<br>`home::home_strings_exist_in_both_languages`<br>`find_panel::tests::every_find_text_has_both_languages`<br>`ext::ai_providers::tests::page_strings_exist` |  |
| MD-HELP-007 | 대화상자 규칙(초점 안에서 열림·Esc 닫힘·버튼 자리) | UI | `dialogs::dialogs_open_with_focus_inside_and_close_on_escape`<br>`dialogs::dialog_buttons_use_role_slots` |  |
| MD-HELP-008 | 홈페이지 열기(바깥 브라우저)·실제 업데이트 서버 | 눈 | 수동 점검 | `help.homepage` `help.privacy` `help.store_update` |

### TUT — 설명서 따라하기(연습 파일·짝 시나리오, docs/100)

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-TUT-001 | 따라하기 기반: F1 링크 mdstudio-tutorial: → 등록된 편만 연습 파일 복사·첫 문서 열기·다시 받기 확인, 홈 배우기 카드, 쪽 ↔ 시나리오 짝 검사, 자료 폴더 | UI | `tutorials::*`<br>`ext::tutorials::tests::*`<br>`resources::tests::*` |  |
| MD-TUT-002 | 04 새 문서를 만들어 저장하기(보기 형태·새 문서·제목 1·글머리 기호·저장) | UI | 시나리오 `tut-04-first` |  |
| MD-TUT-003 | 05 보고서 꾸미기(연습 파일·표 격자·그림 넣기 창·링크 삽입·저장) | UI | 시나리오 `tut-05-report` |  |
| MD-TUT-004 | 06 PDF·Word 로 내보내기(미리보기만·내보내기 창 PDF·DOCX — HWPX 는 숨김) | UI | 시나리오 `tut-06-export` |  |
| MD-TUT-005 | [해 보기] 링크 mdstudio-tutorial:<편>/<k>: 쪽의 k번째 메뉴 경로 ↔ 링크 짝(ko·en), 링크를 눌러 명령 실행·알림, 저장은 묻고 새 문서 저장 창은 연습 폴더, 창만 여는 명령(열기·템플릿 창)은 연습 파일을 받은 뒤에만, 내 템플릿 저장은 묻고, 거절(없는 편·범위 밖 번호·연습 폴더 밖 쓰기) | UI | `tutorials::try_links_follow_the_menu_paths_of_each_page`<br>`tutorials::try_link_runs_the_menu_command_of_that_step`<br>`tutorials::try_link_refuses_unknown_steps_and_writes_outside_the_practice_folder`<br>`tutorials::try_link_opens_windows_after_the_practice_files_and_saves_my_template`<br>`ext::tutorials::tests::try_links_resolve_only_steps_of_tutorial_pages` |  |
| MD-TUT-006 | 07 받은 한글·Word 문서를 가져와 고치기(연습 .hwpx·.docx — 가져오기만, 열기 → 같은 폴더 .md, 찾기 줄 모두 바꾸기 두 번, 저장, 같은 이름이면 (2)) — 가져온 결과가 실행마다 같음 | UI | `ext::tutorials::tests::import_practice_files_convert_the_same_way_every_time`<br>시나리오 `tut-07-import` |  |
| MD-TUT-007 | 08 매주 쓰는 보고를 템플릿으로(날짜 → {{날짜}} 토큰, 템플릿 창 새 템플릿·편집기에서 열어 편집·붙여넣기·저장, 찾기 칸·만들기 → 오늘 날짜, 저장 창) | UI | 시나리오 `tut-08-template` |  |
| MD-TUT-008 | 09 실수했을 때 되살리기(선택 지우기 → 실행 취소·다시 실행·실행 취소, 저장한 뒤 실행 취소·다시 저장) — 복구 사본·세션 복원은 앱 재시작이 필요해 12-recovery 로 링크만 | UI | 시나리오 `tut-09-recover` |  |
| MD-TUT-009 | 45 AI 에이전트(Claude·Codex·Gemini CLI)로 MDStudio 조작하기(「AI와 확장」 부, 2026-11-20 45-tut-claude 에서 이름 바꿈): 설정 > MCP 켜기·쓰기 허용·Claude Desktop/Claude Code/Codex/Gemini CLI 연결 [복사](클립보드 내용 넷)·견적서 내 템플릿(시나리오, 이름 「우리 견적서」·품목 표 행 반복), 쪽의 예제 요청 표 9줄(견적서는 품목 두 개를 반복 블록 목록 values 로)을 실제 MCP 클라이언트처럼 Streamable HTTP 로 보내 결과 확인(확인 창 허락·메시지 탭 기록), 쪽 표 ↔ 시험 도구 차례·확인 창 짝(ko·en) | UI | `tutorial_agents::*`<br>시나리오 `tut-45-agents` |  |

### WIN — 창·도크·탭 그룹·도구 모음·테마·언어

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-WIN-001 | 도크 켜고 끄기·패널 옮기기·최대화·배치 잠금·기본 배치(첫 실행: 좌우 폭 = 창 너비 비율, AI 채팅 열림, 고친 배치 유지) | UI | `home::bottom_dock_follows_whether_a_document_is_open`<br>`first_layout::*`<br>시나리오 `nav-02-tool-windows`<br>시나리오 `win-04-docks-and-bars` | `view.dock.*` `view.reset_layout` `view.lock_layout` |
| MD-WIN-002 | 탭 그룹(나누기·다른 그룹으로·합치기·다음 그룹) | UI | `flows::editor_groups_split_and_join`<br>`p15::split_commands_run`<br>`md-studio-nav::grouptree_cases`<br>`md-studio-nav::editorlayout_cases`<br>`md-studio-nav::tree::tests::*`<br>`md-studio-nav::context::tests::*`<br>시나리오 `win-01-tab-groups` | `window.split_right` `window.split_down` `window.move_to_other_group` `window.join_groups` `window.focus_next_group` |
| MD-WIN-003 | 활동 바·상태 표시줄·주 도구 모음(없음)·편집기 도구 모음 밴드·사용자 지정 | UI | `p15::toolbar_bands_toggle_from_the_view_menu`<br>`editor_toolbar_custom::customize_command_opens_the_buttons_dialog`<br>`editor_toolbar_custom::added_and_ordered_buttons_coexist_with_band_toggles`<br>`editor_toolbar_custom::right_click_opens_the_customize_window_without_a_menu`<br>`editor_toolbar_custom::narrow_window_gives_the_editor_toolbar_an_overflow_button`<br>`editor_toolbar_custom::activity_bar_puts_quick_actions_first`<br>`editor_toolbar_custom::activity_bar_candidates_exclude_editing_commands`<br>`main_toolbar::*`<br>`bands::tests::*`<br>`editor_toolbar_window::tests::*`<br>시나리오 `win-04-docks-and-bars` | `view.band_*` `view.activity_bar` `view.activity_bar_customize` `view.statusbar` `view.statusbar_customize` `view.toggle_toolbar` `toolbar.customize` `toolbar.reset` `editor_toolbar.customize` |
| MD-WIN-004 | 테마(라이트·다크·전환)·언어(한국어·English·전환 — 매니저 안내 글·기본 플러그인 이름·그룹도 따라옴) | UI | `mcp_review::list_commands_menu_shortcut_runs_and_hidden_tools`<br>`plugin_extras::plugin_manager_follows_the_ui_language`<br>시나리오 `win-03-theme-language-zoom` | `app.toggle_theme` `app.theme.*` `app.switch_language` `app.language.*` |
| MD-WIN-005 | 글꼴 확대·축소(편집기 글꼴만·상한) | UI | `a6::zoom_limit_caps_zoom_in`<br>`editor_toolbar_custom::zoom_changes_only_the_editor_font`<br>시나리오 `win-03-theme-language-zoom` | `view.zoom_in` `view.zoom_out` `view.zoom_reset` |
| MD-WIN-006 | 탭 메뉴(다른·오른쪽·저장한·모두 닫기·고정·경로 복사)·많은 탭 스크롤 | UI | `k11::tab_menu_close_many_pin_copy_and_recent`<br>`tab_scroll::many_tabs_scroll_with_the_wheel_and_buttons`<br>`md-studio-commands::tabs::tests::*`<br>시나리오 `file-03-save-all-and-close`<br>시나리오 `win-02-pin-and-close-right` | `tabs.close_others` `tabs.close_right` `tabs.close_saved` `tabs.close_all` `tabs.pin` `tabs.copy_path` |
| MD-WIN-007 | 편집기째 새 창으로·주 창으로 돌려놓기 | UI | `g9::editor_moves_to_a_new_window_and_back`<br>`q16::move_to_main_window_closes_the_editor_window` | `window.move_to_new_window` `window.move_to_main_window` |
| MD-WIN-008 | 여러 모니터·DPI 바뀜·창 위치 기억의 실제 동작 | 눈 | 수동 점검 |  |
| MD-WIN-009 | 첫 출시는 한국어만(Store 10.7): 제목 표시줄 언어 버튼 없음, 언어 명령은 메뉴·명령 팔레트·MCP 에 없음(셸 스위치 `language_switch` — lumi-shell 시험 `language_switch_tests::*`) | UI | `release_locale::language_switch_is_hidden_in_this_release` |  |

### SYS — 파일 연결·단일 실행·시작 인자·진단·성능

| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |
|---|---|---|---|---|
| MD-SYS-001 | 파일 연결 쪽(등록·제거·.lumiplugin 줄)·시작 때 묻기(아니요·다시 묻지 않음) — 패키지 밖(zip) 판만(스토어 판은 없음: store_build_has_no_file_association_ui, 판 판단 `package::desktop_integration`) | UI | `c7::file_assoc_page_registers_and_removes`<br>`c7::store_build_has_no_file_association_ui`<br>`c7::non_windows_has_no_file_association_ui`<br>`plugin_assoc::file_assoc_page_has_plugin_row`<br>`j10::startup_prompt_registers_pending_types_and_remembers_dont_ask`<br>`j10::startup_prompt_no_leaves_registry_and_dialog_checkbox_toggles`<br>`file_assoc::tests::*`<br>`md-studio-files::assoc::tests::*`<br>시나리오 `sys-01-file-assoc-page` | `tools.file_assoc` |
| MD-SYS-002 | 단일 실행·시작 인자(--mcp 표지 넘기기·다시 시작 대기)·시작 규칙 | 단위 | `start_mode::tests::*`<br>`md-studio-files::start::tests::*`<br>`md-studio-files::external::tests::*` |  |
| MD-SYS-003 | 성능(큰 문서 열기·타자·탭 바꿈·줄 바꿈 다시 계산 — 무시된 측정 시험) | UI | `perf::*`<br>`preview_tables::perf_tables_many_and_large`<br>`md-studio-preview::preview_window_costs`<br>`md-studio-preview::syntax_ext_costs` |  |
| MD-SYS-004 | 번들 글꼴 D2Coding 설치(시험·거부 때 설치 안 함) | 단위 | `font_install::tests::*` |  |
| MD-SYS-005 | 실제 탐색기 두 번 클릭·둘째 실행 창 앞으로·작업 표시줄 아이콘 | 눈 | 수동 점검 |  |
| MD-SYS-006 | Windows 10 실기·macOS·Linux 실행 | 눈 | 수동 점검 |  |
| MD-SYS-007 | 인쇄·OS 저장/열기 창의 실제 모양 | 눈 | 수동 점검 |  |
| MD-SYS-008 | 비정상 종료 미니덤프 감시·크래시 보고서 | 눈 | 수동 점검 |  |
| MD-SYS-009 | 설치 폴더 resources\ 자료(글꼴·문구·설명서·라이선스·강조 정의)를 한 곳 규칙으로 읽고, 없으면 죽지 않고 재설치 안내 | 단위 | `resources::tests::*`<br>`font_install::resource_tests::*`<br>`ext::help::tests::pages_come_from_resources_and_missing_folder_is_empty`<br>`manage::licenses::tests::missing_install_files_name_what_to_reinstall`<br>`catalog_tests::catalogs_come_from_resources_and_unreadable_ones_are_skipped` |  |

### 수동 점검표(사람이 눈으로)

- [ ] **MD-INS-009** 내 템플릿 폴더 열기(OS 탐색기)
- [ ] **MD-SPOT-010** 그림 자리: 그림 파일 열기·파일 탐색기에서 보기(OS 프로그램을 띄운다)
- [ ] **MD-EXPL-005** OS 파일 탐색기에서 보기(탐색기·탭·그림)
- [ ] **MD-EXP-009** 내보낸 결과물의 실제 모양(PDF·Word·HWPX 를 한글·Word·PDF 뷰어로 열어 본다)
- [ ] **MD-IMP-006** 실제 한글·Word·PDF 문서 묶음(사람이 가진 파일) 가져오기 결과 확인
- [ ] **MD-SET-009** 설정 창 각 쪽의 실제 모양(배치·잘림·색)
- [ ] **MD-KEY-009** 한글 IME 실입력(조합 중 단축키·자동 완성·표 칸) — 3개 OS
- [ ] **MD-PLUG-015** 네트워크를 쓰는 기본 플러그인(웹 스크랩·링크 검사)을 실제 웹에 돌려 본다
- [ ] **MD-AI-007** 실제 AI 제공자(Claude·OpenAI·Gemini CLI·Ollama) 호출
- [ ] **MD-MCP-005** 실제 Claude Code·Codex·Claude Desktop 에 연결해 도구 호출
- [ ] **MD-HELP-008** 홈페이지 열기(바깥 브라우저)·실제 업데이트 서버
- [ ] **MD-WIN-008** 여러 모니터·DPI 바뀜·창 위치 기억의 실제 동작
- [ ] **MD-SYS-005** 실제 탐색기 두 번 클릭·둘째 실행 창 앞으로·작업 표시줄 아이콘
- [ ] **MD-SYS-006** Windows 10 실기·macOS·Linux 실행
- [ ] **MD-SYS-007** 인쇄·OS 저장/열기 창의 실제 모양
- [ ] **MD-SYS-008** 비정상 종료 미니덤프 감시·크래시 보고서

### 미덮음(자동 시험을 붙일 차례)

- 없음

### 예외(케이스 없이 둔 명령)

- `list.*` — 공용 목록 키(lumi-shell list_keys) — 탐색기·목록 키 문맥에서만 쓰는 셸 명령, 셸 시험 몫
<!-- END:coverage -->

## 4. 남은 것·한계

- 덮임 검사는 「명령이 케이스에 걸렸는가」와 「적힌 시험이 있는가」까지 본다. 그 시험이 정말 그 명령을 실행하는지는 사람이 대응표를
  쓸 때 판단한다(명령 ID 를 글자 그대로 쓰는 시험은 소스에서 찾을 수 있지만, 키 입력·도우미로 실행하는 시험이 많아 강제하지 않는다).
- 무시된 시험(`#[ignore]` — 성능 측정·실제 망·덤프)은 보고서에서 「무시」로 센다. 그것만 붙은 케이스(MD-SYS-003)는 「미실행」.
- 한글 IME 실입력·실제 화면 모양·OS 대화상자·인쇄·외부 망·실제 AI/MCP 클라이언트는 수동 점검표 몫이다.
- 문법·그림·내보내기 엔진은 정적 링크다(2026-11-22, docs/94 12.13). 엔진 단위 시험은 `cargo test -p md-studio-render -p md-studio-export`.
  문법 18종의 링크·쿼리는 `code_colors::tests::every_static_grammar_is_linked_and_paints`, 엔진 패닉 가둠은
  `md-studio-export` `contained_tests`(그림은 `md-studio-render` 의 `guard`)가 본다. 앱·MCP·플러그인에서 내보내기 엔진을 새로 부르면
  `md_studio_export::contained` 로 감싼다.

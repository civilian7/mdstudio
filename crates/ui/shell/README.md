# lumi-shell

lumiStudio 앱(SQLStudio, GenogramStudio, MDStudio …)의 공통 셸. **앱 고유 코드가 없다.**

| 모듈 | 내용 |
|---|---|
| `registry` | **액션 레지스트리**: 명령 = 안정된 ID + GPUI 액션 + 문구 키 `action.<id>` + 기본 단축키 + 메뉴 위치 + 체크 상태. 메뉴·단축키·명령 팔레트가 모두 여기서 만들어진다 |
| `actions` | 셸 액션 타입과 표준 명령 등록(`register_standard`), 도구 창 전환 등록(`register_tool_window_toggle`) |
| `palette` | 명령 팔레트 순위(퍼지, `fuzzy-matcher` skim v2) |
| `workbench` | 주 창: 제목 표시줄(앱 메뉴) + 작업 영역(좌·가운데·우·아래 패널, 1px 구분선) + 상태 표시줄(앱 영역 `WorkbenchParts::status`) |
| `layout` | 도구 창 배치 모델(보임, 크기, 최소 크기 규칙). 툴킷 독립 |
| `prefs` | 셸 설정(창 위치·크기, 테마, 언어, 배치) ↔ `lumi-settings` |

## 사용 (앱 쪽)

```rust
let mut reg = ActionRegistry::new();
register_standard(&mut reg)?;                                    // app.command_palette, app.quit …
register_tool_window_toggle(&mut reg, "view.toggle_explorer", ToolSide::Left, Some("alt-1"), 100)?;
reg.register(ActionSpec::new("console.new", NewConsole).key("secondary-shift-n").menu("file", 100))?;

let (store, _report) = SettingsStore::<Prefs>::open(Location::Auto);  // Prefs 는 #[serde(flatten)] shell: ShellPrefs
gpui_kit::application().with_assets(gpui_kit::assets::AllAssets).run(move |cx| {
    gpui_kit::init(cx);
    lumi_shell::init(cx, ShellConfig { app_name: "SQLStudio".into(), version: "0.1.0".into() }, reg, Box::new(store))?;
    cx.on_action(|_: &NewConsole, cx| { /* 앱 처리기 */ });
    lumi_shell::open_main_window(cx, |window, cx| WorkbenchParts { center, left, right, bottom })?;
});
```

실제 예: `apps/sql-studio/src/main.rs`.

## 액션 레지스트리

- **ID**: 점으로 구분한 소문자 snake_case 마디 2개 이상(`app.command_palette`, `view.toggle_explorer`). 중복·형식 오류는 등록 때 거절한다.
- **문구**: `action.<id>` 키(Fluent 파일에서는 `action-app-command_palette`). 현재 언어 → 영어 → ID 순서로 고른다.
- **단축키**: GPUI 표기. `secondary-`는 macOS Cmd, 그 밖 Ctrl. 여러 개 가능. 나중에 등록한 것이 메뉴·팔레트 표시에 쓰인다. 등록 때 해석 검사.
- **메뉴**: `add_menu(경로, 순서)`로 메뉴를 만들고(`view/appearance`처럼 `/`로 하위 메뉴), 명령은 `.menu(경로, order)`.
  `order`의 백의 자리가 묶음이고 묶음이 바뀌면 구분선이 들어간다. 항목 없는 메뉴는 빠진다.
  등록된 명령의 자리 옮기기 `move_to_menu(ID, 경로, order)`(셸 표준 명령을 앱 메뉴로), 같은 명령을 다른 메뉴에도
  `also_in_menu(ID, 경로, order)`(중복 등록 없이 한 액션·한 단축키).
- **체크 표시**: `.checked(|cx| …)`. 테마·언어·도구 창 보임은 셸이 단다.
- **실행**: 처리기는 GPUI `cx.on_action`(전역)으로 단다. 그래서 초점 위치와 관계없이 메뉴·단축키·팔레트·ID 실행이 모두 같은 처리기로 간다.
- **열거·실행(MCP, UI 시험)**: `ActionRegistry::global(cx).ids()`, `get(id)`, `id_of(&action)`, `lumi_shell::dispatch(cx, id)`.

| 생성물 | 함수 | 적용 |
|---|---|---|
| 메뉴 | `build_menus(tr, checked)` → `Vec<Menu>` | `refresh_menus(cx)`: macOS는 `cx.set_menus`, Windows·Linux는 제목 표시줄 `AppMenuBar` |
| 단축키 | `key_bindings()` → `Vec<KeyBinding>` | `init`에서 `cx.bind_keys` |
| 팔레트 | `palette::rank(reg, tr, 질의)` | 포크 `Command`(내장 필터 끔) + 대화상자 |

## 화면 배치

패널(`surface.panel`)은 **맞붙고 사이에 1px 구분선(`semantic.border.panel`)만 있다.** 구분선 위 6px 끌기 영역으로 크기를 바꾼다
(그려지는 선은 1px, 끌기 영역은 `deferred`로 이웃 패널 위에 놓아 마우스를 먼저 받는다).

- 2026-10-15 사용자 결정: M0의 Islands 섬 배치(둥근 섬 + 섬 사이 틈, `metrics.radius.panel`·`metrics.spacing.island_gap`)는
  **작업 공간을 줄여서 버렸다.** 색은 Islands 토큰을 그대로 쓴다. 두 토큰은 테마 파일에 남아 있지만 셸은 읽지 않는다.
  창 바깥 테두리와 팝업·대화상자의 둥근 모서리는 그대로다.
- **포크의 `DockArea`는 쓰지 않았다**: 도구 창 보임·크기의 단일 출처가 셸 설정이어야 메뉴 체크·저장과 맞기 때문이다.
  도구 창에 탭이 여러 개 필요해지면 다시 검토한다.

## 테마·언어 전환, 글꼴 크기

`set_theme(cx, mode)`, `set_language(cx, "en")`. 재시작 없이 우리 카탈로그, gpui-component 내장 문구(`set_locale`), 메뉴가 함께 바뀌고 설정에 저장된다.

글꼴 크기는 `[appearance] ui_font_size`, `editor_font_size`(px, 기본은 테마 토큰 13/13, 범위 10~28)다.
`view.zoom_in`(Ctrl+=), `view.zoom_out`(Ctrl+-), `view.zoom_reset`(Ctrl+0)이 둘을 1px씩 함께 바꾼다(`zoom`, `apply_font_sizes`).
UI 크기는 창의 rem 크기라 `text_sm` 같은 상대 크기가 모두 비례한다. 테마를 바꾸면 테마가 크기를 토큰 값으로 되돌리므로 셸이 다시 건다.

## 팝업(문맥) 메뉴, 흐림 상태, 앱 설정

- `ActionSpec::popup(묶음, order)`: 문맥 메뉴 묶음(`explorer/source` 등)에 놓는다. 여러 묶음 가능. `fill_popup_menu(menu, 묶음, cx)`가 포크 `PopupMenu`를 채운다(제목·단축키·체크·흐림).
- `ActionSpec::enabled_when(|cx| …)`: 메뉴·팝업에서 흐리게 보일 조건. 상태가 바뀌면 앱이 `refresh_menus(cx)`를 부른다.
- `app_prefs::<T>(cx)`, `update_app_prefs::<T>(cx, |p| …)`: 셸 설정과 같은 `config.toml`의 앱 절(예: SQLStudio `[[data_sources]]`)을 읽고 쓴다(같은 디바운스 저장).
- `dispatch(cx, id)`는 이번 이벤트 처리가 끝난 뒤(`defer`) 보낸다. 단추 `on_click` 안에서 바로 보내면 창이 빌려져 있어 "window not found"가 났다.

## 설정 파일

앱 설정 타입에 `#[serde(flatten)] shell: ShellPrefs`를 넣으면 `config.toml` 최상위에 `[window]`, `[appearance]`, `[layout.left|right|bottom]` 절이 생긴다.
변경은 0.6초 뒤 저장, 종료할 때 `flush`. 창이 화면 밖이면(모니터 구성 변경) 가운데 기본 크기로 연다.

## 시험

```bash
cargo test -p lumi-shell      # 레지스트리(등록·조회·단축키·메뉴·문구 폴백), 팔레트 순위, 설정 왕복, 배치 규칙
cargo clippy -p lumi-shell --all-targets
```

## 나중

- 사용자 단축키 재정의(keymap 파일), 최근 사용 명령 우선, 한글 초성 검색
- 도구 창 여러 개(탭/스트라이프), 창 여러 개
- 설정 화면(지금은 `app.settings`가 config.toml을 연다)

## M2에서 더한 것 (2026-10-15)

| 기능 | 사용 |
|---|---|
| **도구 창 탭** | `ToolWindow::tabbed(vec![ToolTab::new("output", "tool.output", view).icon(..), …])`. 머리글이 탭 줄이 되고 고른 탭은 `[layout] tabs.bottom`에 저장. 탭 열기 명령은 `register_tool_tab(reg, "view.output", ToolSide::Bottom, "output", Some("alt-shift-8"), order)`(보이고 고른 탭이면 숨김, 체크 표시). 앱이 열 때는 `show_tool_tab(cx, side, tab)`(지연 실행이라 엔터티 갱신 중에도 안전) |
| **주 도구 모음** | 제목 표시줄 아래 32px. `ActionSpec::icon(..).toolbar(group, order)`. 묶음 사이 구분선, 툴팁 "제목 (단축키)", 흐림·체크는 `enabled_when`/`checked`, `WorkbenchParts::toolbar_widgets`로 앱 위젯(콤보 등)을 끼운다. `view.toggle_toolbar`, 설정 `[layout] toolbar`. 위 1px 구분선, 아래는 작업 영역 테두리 |
| **메뉴 모양** | 접근 키: 문구 `<키>-key = X`(Fluent). 이름에 그 글자가 있으면 밑줄(`&Edit`), 없으면 `편집(&E)`. Alt+글자로 메뉴 열기, 열린 메뉴에서 글자로 실행, 메뉴 막대 밑줄은 Alt를 누를 때·열렸을 때. 항목 아이콘 `ActionSpec::icon`(Lucide), 단축키는 키캡. 그리기는 포크 `menu/lumi_menu.rs`(forks/CHANGES.md) |
| **문서 탭 줄** | `DocTabBar`/`DocTab`: 크롬 탭 모양(활성 탭 위 둥근 모서리 + 아래 바깥 오목 곡선, 탭 줄은 한 단계 어둡게, 비활성 사이 짧은 구분선, hover 바탕, 닫기 ×는 hover·활성 때). **안쪽 둥근 모서리 금지 원칙의 예외는 이 탭뿐**. 넘치면 가로 스크롤. 끌어서 순서 바꾸기는 나중 |
| **검색 입력란** | `SearchInput::new(id, &state).on_search(..)`, 상태는 `search_input_state(placeholder, ..)`. 입력란 안 오른쪽에 지우기(×, 내용이 있을 때만, 초점 유지, Esc와 같음)와 검색(돋보기, Enter와 같음). 아이콘은 UI 글꼴 크기 |
| **앱 정보·크기 조절 그립** | `ShellConfig { license_holder, edition, build, notices, .. }`(`ShellConfig::new(name, version)`). 정보 대화상자(제품, 버전, 판, 빌드, 보유자, 오픈소스 고지)는 제목 표시줄 버전 칩·도움말 메뉴로 연다(상태 표시줄 "보유자 · v버전"/"미등록" 표시는 2026-10-30 제거, 언어·테마는 제목 표시줄 단추). 오른쪽 아래 그립(최대화 때 숨김)은 `window.start_window_resize`(포크 Windows 구현) |
| 글꼴 | 주 창 기본 글자 = `lumi_theme::ui_font_size`, 상태 표시줄 = `small_font_size` |

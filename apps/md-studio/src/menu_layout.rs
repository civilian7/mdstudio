//! 메뉴 자리 정리(모든 등록이 끝난 뒤 한 곳에서, SQLStudio `menu_layout.rs`와 같은 방식 — 명령 ID·단축키는 그대로).
//!
//! 셸 기본 자리를 그대로 두면 보기 > 도구 창 한 메뉴에 셸 항목(사용자 지정 셋·도크 열기/숨기기·배치)이 모두 모여 접근 키가
//! 겹치고(B·W·E·I·S), 셸 `설정...`이 파일 메뉴에서 `저장`과 S 로 겹쳤다(UI 시험 `menus`). 원본 LumiMD 처럼 설정은 도구 메뉴로.
//! 편집 메뉴는 항목이 26개를 넘어 영어 이름 안 글자로는 접근 키를 다 줄 수 없어 하위 메뉴로 묶었다.

use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, RegistryError};

/// 창 > 탭 그룹 ▸ (docs/79 M3, 원본 `MainForm.pas` 창 > 탭 그룹).

pub(crate) fn apply(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 「선택하여 붙여넣기 ▸」는 없앴다(2026-11-12 사용자): 코드 블록으로 붙여넣기 하나만 붙여넣기 바로 아래에 둔다.
    // 서식 있는 HTML 로 복사(내보내기 창의 「붙여넣기 형식」이 한다)·HTML 을 마크다운으로 붙여넣기는 명령째 지웠다
    reg.place("edit.paste_as_code", menus::EDIT, 125)?;
    // 조각 끼우기 = 삽입(편집 메뉴 영어 접근 키가 하나 모자랐다)
    reg.place("edit.insert_snippet_file", crate::insert::MENU, 990)?;
    // 설정...: 파일 → 도구(원본 「도구 > 설정」, README·도움말과 같게)
    reg.place("app.settings", crate::editing::TOOLS_MENU, 990)?;
    // 메뉴 점검(2026-11-05, docs/47 방식): 같은 순서 번호 겹침 해소, 찾기·삽입·서식 도구를 맞는 메뉴로, 단축키 설정 묶음은 설정 바로 앞으로
    for (id, path, order) in [
        ("file.open_url", menus::FILE, 211),
        // 편집 메뉴 묶음: [실행 취소·다시 실행] | [클립보드] | [줄] | [목록 단계·주석] | [열 블록] | [읽기 전용]
        ("edit.cut", menus::EDIT, 100),
        ("edit.copy", menus::EDIT, 110),
        ("edit.delete", menus::EDIT, 128),
        ("edit.paste", menus::EDIT, 120),
        ("edit.select_all", menus::EDIT, 130),
        // 검색 메뉴(2026-11-12 사용자: 찾기·바꾸기는 「검색」 최상단 메뉴로, 이동 메뉴와 병합) — 메뉴 경로는 예전 이동의 `go` 그대로,
        // 이름만 「검색」: [찾기·파일에서 찾기·바꾸기] | [다음·이전 찾기] | [줄·마지막 편집·짝] | [제목] | [북마크]
        // (차례는 2026-11-12 사용자 지정: 찾기 · 파일에서 찾기 · 바꾸기 다음에 구분선)
        ("edit.find", crate::editing::GO_MENU, 10),
        // 찾기 창(내용·파일 이름·이 문서 탭)은 메뉴 하나로: 「파일에서 찾기」. 문서에서 모두 찾기(Ctrl+Alt+F)는 같은 창의 탭이라 키·팔레트로만
        ("edit.find_in_files", crate::editing::GO_MENU, 20),
        ("edit.replace", crate::editing::GO_MENU, 30),
        ("edit.find_next", crate::editing::GO_MENU, 100),
        ("edit.find_previous", crate::editing::GO_MENU, 110),
        ("go.line", crate::editing::GO_MENU, 200),
        ("go.last_edit", crate::editing::GO_MENU, 210),
        ("go.heading_next", crate::editing::GO_MENU, 300),
        ("go.heading_prev", crate::editing::GO_MENU, 310),
        // 문서 정보는 도구가 아니라 파일(2026-11-12 사용자 의견): 닫기 묶음 아래 따로
        ("tools.doc_info", menus::FILE, 500),
        ("tools.number_headings", "format/heading", 900),
        // 보기: 떠 있는 문맥 도구는 편집기 표시로, 읽기 전용(편집 모드)은 편집 메뉴로
        ("view.context_bar", "view/display", 190),
        ("view.read_only", menus::EDIT, 900),
        // 서식 메뉴(2026-11-13 사용자: 삽입 메뉴를 합쳤다): [글자] 굵게·기울임·취소선·인라인 코드 | [문단] 제목 ▸·글머리·번호·
        // 할 일 목록·인용 | [넣기] 링크·그림·표·코드 블록·다이어그램·가로줄·기호 | 스니펫.
        // 링크는 링크 창(`insert.link`) 하나만 메뉴에 둔다 — 선택한 텍스트를 링크 문법으로 감싸는 `format.link`(Alt+L)는
        // 단축키·도구 모음·명령 팔레트에 남는다
        ("format.bullet", crate::format_cmds::MENU, 210),
        ("format.ordered", crate::format_cmds::MENU, 220),
        ("format.task", crate::format_cmds::MENU, 230),
        ("format.quote", crate::format_cmds::MENU, 240),
        ("insert.link", crate::insert::MENU, 300),
        ("insert.image", crate::insert::MENU, 310),
        ("insert.table", crate::insert::MENU, 320),
        ("format.code_block", crate::format_cmds::MENU, 330),
        ("insert.diagram", crate::insert::MENU, 340),
        ("format.rule", crate::format_cmds::MENU, 350),
        ("insert.symbol", crate::insert::MENU, 360),
        ("edit.insert_snippet_file", crate::insert::MENU, 400),
        // 웹 그림 다운로드는 삽입이 아니라 문서 점검·정리 도구(2026-11-07 메뉴 순서 점검)
        ("table.align_box", crate::editing::TOOLS_MENU, 205),
        ("insert.download_images", crate::editing::TOOLS_MENU, 230),
    ] {
        reg.move_to_menu(id, path, order)?;
    }
    // 같은 이름 "미리보기만" 이 보기 > 모드와 표시에 둘 있었다: 모드 쪽(view.mode_preview)만 남긴다
    reg.unplace("view.preview_only")?;
    // 링크는 링크 창(insert.link) 하나만 메뉴에(서식 메뉴 통합, 2026-11-13) — format.link 는 단축키·도구 모음·팔레트에 남는다
    reg.unplace("format.link")?;
    // 줄·선택 명령의 본문 문맥 메뉴 자리, 열 블록 선택 모드(발견성, manage/selection_cmds.rs)
    crate::manage::selection_cmds::place(reg)?;
    // 도구 모음 밴드 12개·보기 > 도구 모음 ▸·원본 키 둘(15차, src/bands.rs)
    crate::bands::apply(reg)?;
    trim_menu_bar(reg)?;
    review_2026_11_08(reg)
}

/// 메뉴 전체 검토 결과 반영(docs/79, 2026-11-08 권장안). 명령 ID·단축키·명령 팔레트는 그대로, 메뉴 막대 자리만.
fn review_2026_11_08(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 메뉴 막대 차례: 창은 도움말 바로 앞(D4) — 파일 · 편집 · 이동 · 삽입 · 서식 · 보기 · AI · 도구 · 창 · 도움말
    reg.set_menu_order(crate::editing::TOOLS_MENU, 700)?;
    reg.set_menu_order(crate::area::groups::WINDOW_MENU, 800)?;

    // 파일: 템플릿으로 새 문서(클립보드로 새 문서는 2026-11-12 제거), 폴더 열기(D3)를 열기 아래
    reg.place("file.new_from_template", menus::FILE, 102)?;
    reg.place("file.open_folder", menus::FILE, 205)?;

    // 편집 > 선택 ▸: 열 블록 위로·아래로 넓히기는 키(Alt+Shift+↑↓) 동작이라 메뉴에서 뺀다(L6, 열 블록 선택 모드는 남음)
    reg.unplace("editor.column_select_up")?;
    reg.unplace("editor.column_select_down")?;

    // 서식: 제목 번호는 제목 ▸ 안 맨 아래(L1)
    reg.place("tools.number_headings", "format/heading", 900)?;

    // 보기: 맨 위 보기 형태 ▸(D1, 라디오 셋 + F9 전환)
    reg.place("view.mode_editor", crate::view_mode::MENU, 10)?;
    reg.place("view.mode_split", crate::view_mode::MENU, 20)?;
    reg.place("view.mode_preview", crate::view_mode::MENU, 30)?;
    reg.place("view.preview", crate::view_mode::MENU, 100)?;
    // 보기 > 도구 모음 ▸ = 편집기 도구 모음 밴드 8개만(D5: 파일·편집·보기·문서는 쓰지 않는 주 도구 모음 밴드라 체크해도 화면이 안 바뀐다)
    for band in crate::bands::BANDS.iter().filter(|b| !b.editor) {
        reg.unplace(&crate::bands::band_command(band.name))?;
    }
    // 사용자 지정 셋(편집기 도구 모음·활동 바·상태 표시줄)은 설정 「도구 모음·단추」 쪽 하나로(M1): 「도구 모음·단추 사용자 지정...」
    reg.place(crate::bands::CUSTOMIZE_EDITOR_TOOLBAR, menus::VIEW, 260)?;
    reg.unplace("view.activity_bar_customize")?;
    reg.unplace("view.statusbar_customize")?;
    // 활동 바는 패널이 아니라 창 틀 — 상태 표시줄 옆으로(L8)
    reg.place("view.activity_bar", menus::VIEW, 250)?;
    reg.place("view.statusbar", menus::VIEW, 255)?;
    // 편집기 표시 ▸ 실시간 미리보기 묶음(원본 `AddCommandItem(LEditorDisplay, mdcToggleLivePreview)`, 2026-11-08 부활 — 켜고 끄기는
    // 상태 표시줄 칸에도 있다, 편집기만 보기에서만 켜진다). 원본처럼 스위치 하나 — 하위 항목은 2026-11-08 없앴다
    reg.place("view.live_preview", crate::live_preview::MENU, 125)?;

    // AI 메뉴는 없앴다(2026-11-11 사용자 결정): 항목이 모두 AI 채팅 창에 있다(도구 줄 단추·「기능」 목록·`/` 명령·[/] 단추).
    // 명령 ID·단축키·명령 팔레트는 그대로. AI 채팅 열기는 보기 > 도구 창 ▸ 에 남는다(`view.toggle_ai_chat` 의 주 자리)
    reg.remove_menu(crate::ext::ext_menus::AI)?;

    // 도구(2026-11-12 사용자 「권장대로」): [문제 자동 수정·웹 그림 다운로드](문서 점검·정리) | [박스 표·박스 트리·선 그리기] |
    // (템플릿 관리는 파일 > 템플릿으로 새 문서 창에 합쳤다, 2026-11-14 — 매크로는 기능째 뺐다, 2026-11-13) | [한영 변환·MCP 서버] | [설정]. 문서 정보는 파일 메뉴
    let tools = crate::editing::TOOLS_MENU;
    for (id, order) in [
        ("tools.autofix", 200),
        ("insert.download_images", 210),
        ("table.align_box", 300),
        ("tools.box_tree", 310),
        ("tools.box_draw", 320),
        ("tools.hangul_fix", 600),
        ("tools.mcp_toggle", 610),
    ] {
        reg.place(id, tools, order)?;
    }

    // 창: 「탭 그룹 ▸」 하위 메뉴는 없앴다(2026-11-13 사용자) — 나누기 둘만 창 메뉴 맨 위에 바로(등록 자리 그대로, src/area/groups.rs)

    // 도움말: [사용 설명서·문법 안내] | [홈페이지·업데이트 확인] | [라이선스·프로그램 정보](L11)
    reg.place("help.homepage", menus::HELP, 800)?;
    reg.place("help.privacy", menus::HELP, 805)?;
    // 패키지(스토어) 판: 업데이트는 스토어가 한다 — 항목은 스토어의 「다운로드 및 업데이트」 화면만 연다(패키지 밖 실행은 아래
    // check_update 를 쓴다, `package::updater_enabled`)
    if crate::package::updater_enabled() {
        // 패키지 밖(zip 판): 앱이 공개 저장소의 Releases 를 확인해 스스로 업데이트한다(`ext/update_ui.rs`)
        reg.place("help.check_update", menus::HELP, 810)?;
    } else {
        reg.place("help.store_update", menus::HELP, 810)?;
    }
    // 첫 출시는 한국어만(Store 정책 10.7 — 영어 화면에 남은 한국어가 있다): 언어 명령을 메뉴·팔레트에서 뺀다. 제목 표시줄 언어 버튼은
    // main.rs `config.language_switch = false` 가 끈다. 다시 열려면 이 줄들과 그 한 줄을 지운다(언어 코드·설정 읽기는 그대로다)
    for id in ["app.switch_language", "app.language.ko", "app.language.en"] {
        reg.unplace(id)?;
        reg.hide_in_palette(id)?;
    }
    // 문서 주소 복사(`lumimd://`)도 숨긴다: 받는 PC 에도 앱과 프로토콜 등록이 있어야 열린다
    reg.hide_in_palette("file.copy_doc_uri")?;
    reg.place("app.about", menus::HELP, 910)?;
    Ok(())
}

/// 메뉴 막대 정리(2026-11-06, 사용자 승인 표): 거의 쓰지 않거나 다른 길(단축키·문맥 메뉴·도구 모음·설정 창·제목 표시줄 단추)이
/// 있는 항목을 메뉴 막대에서만 뺀다. 명령·단축키·명령 팔레트·문맥 메뉴·도구 모음 밴드는 그대로다.
fn trim_menu_bar(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 하위 메뉴째: 북마크 번호 이동·지정(Ctrl+1~9·Ctrl+Shift+1~9), 패널 옮기기(도구 창 탭 문맥 메뉴),
    // 모양·언어(제목 표시줄 테마·언어 단추), 다른 형식으로 내보내기(파일 > 내보내기... 창이 같은 형식을 모두 고른다)
    for path in ["go/bookmark_goto", "go/bookmark_set", menus::VIEW_TOOL_WINDOWS_MOVE, menus::VIEW_APPEARANCE, menus::VIEW_LANGUAGE, crate::export::EXPORT_MENU] {
        reg.remove_menu(path)?;
    }
    for id in [
        // 편집: JSON/XML 은 편집기 문맥 메뉴, 에이전트 참조·새 문서로는 편집기·탭 문맥 메뉴
        "edit.send_to_agent",
        "edit.extract_note",
        "edit.code_format",
        "edit.code_minify",
        // 매크로 단축키 칸(Ctrl+Alt+1~9) — 매크로 관리 창이 칸을 보여 준다
        // 파일: 문서 가져오기는 파일 > 열기가 함께 받는다(2026-11-06, 명령 팔레트에는 남음)
        "file.import_hwp",
        "file.open_template_folder",
        "file.copy_doc_uri",
        "file.unpack_bundle",
        // 파일: TextBundle로 저장은 내보내기에 통합(2026-11-12 사용자 결정) — 파일 > 내보내기... 창의 「TextPack 파일」이 번들 사본을
        // 만들고, 문서 자체를 번들로 바꾸는 길은 다른 이름으로 저장(이름 끝 `.textbundle`·`.textpack`)과 명령 팔레트에 남는다
        "file.save_as_textbundle",
        // 이동: 문서로 이동은 탭 전환일 뿐이라 메뉴에는 과함(Ctrl+T·명령 팔레트로, 2026-11-07 사용자 결정)
        "go.document",
        // 이동: 다음/이전 문제는 문제 창이 맡는다(Ctrl+F8·명령 팔레트는 그대로, 2026-11-07 사용자 결정)
        // 도구: 깨진 링크·그림 찾기는 문제 창의 MD057 이 보여 준다(명령 팔레트는 그대로), 보기: 명령 팔레트는 캡션바에 늘 보인다,
        // 도움말: 단축키 목록은 단축키 설정으로 대체(2026-11-07 사용자 결정)
        "insert.check_links",
        "app.command_palette",
        "help.shortcuts",
        // 주 도구 모음은 쓰지 않는다(활동 바가 대신, 2026-11-07 사용자 결정)
        "view.toggle_toolbar",
        "toolbar.customize",
        "go.problem_next",
        "go.problem_prev",
        // 편집: 문서에서 모두 찾기는 찾기 창의 탭이라 메뉴에서 뺀다(2026-11-07 사용자 결정, Ctrl+Alt+F 키는 그대로)
        "edit.find_in_document",
        // 이동: 링크 따라가기(Ctrl+누르기)
        "go.follow_link",
        // 삽입: 그림 붙여넣기(Ctrl+V), 표 편집 ▸ 의 세부 명령(표 편집 창·문맥 메뉴·떠 있는 표 도구)
        "insert.paste_image",
        "table.row_below",
        "table.col_right",
        "table.compact",
        "table.copy_tsv",
        // 도구: 단축키 파일·다시 불러오기·배치(단축키 설정 창), Claude Desktop 설정 복사(설정 > MCP 「Claude Desktop 연결 설정」)
        "tools.keymap",
        "tools.keymap_file",
        "tools.keymap_reload",
        "tools.keymap_presets",
        "tools.mcp_claude_desktop",
        // 도구: 외부 도구는 설정 대화상자의 쪽(2026-11-07 사용자 요청) — 명령은 설정을 그 쪽으로 연다(파일 연결은 아래 따로)
        "tools.external",
        // 보기: 접기(목차 트리가 맡는다, 키·명령 팔레트는 그대로). 보기 형태는 2026-11-08 검토(docs/79 D1)로 보기 맨 위에 되살림
        "view.fold_current",
        "view.unfold_current",
        "view.fold_all",
        "view.unfold_all",
        "view.fold_level_1",
        "view.fold_level_2",
        "view.fold_level_3",
        "view.fold_level_4",
        "view.fold_level_5",
        "view.fold_level_6",
        // 보기: 탐색기 새로 고침·숨김 파일(탐색기 머리 줄 단추·문맥 메뉴)
        "explorer.refresh",
        "explorer.toggle_hidden",
        // 화면 배치: 패널 숨기기·최대화는 "지금 패널"이 불분명해 메뉴 막대에서 뺀다 — 패널 탭 문맥 메뉴·두 번 누르기·명령 팔레트에 남는다(2026-11-08)
        "view.reset_layout",
        "view.lock_layout",
        "view.dock.hide",
        "view.dock.zoom",
        // 도크 열기·닫기는 활동 바 아이콘이 한다, 문서 이동은 탭을 누르는 편이 빠르다(2026-11-08 사용자 결정) — 키·명령 팔레트는 그대로
        "view.dock.left",
        "view.dock.right",
        "view.dock.bottom",
        "go.next_document",
        "go.prev_document",
    ] {
        reg.unplace(id)?;
    }
    // 도구: 파일 연결도 설정 대화상자의 쪽(2026-11-07) — 명령은 패키지 밖 실행에만 있다(스토어 판은 MSIX 매니페스트 몫,
    // `package::desktop_integration`)
    if crate::file_assoc::available() {
        reg.unplace("tools.file_assoc")?;
    }
    // 죽은 명령은 명령 팔레트에서도 뺀다(2026-11-15, docs/94 4.1절 8): 주 도구 모음이 없는 앱이라(`set_toolbar_unavailable`) 「주 도구 모음」·
    // 「도구 모음 사용자 지정...」·「도구 모음 기본값으로 되돌리기」와 주 도구 모음 밴드(file·edit·view·doc) 켜기/끄기는 실행해도 화면이
    // 바뀌지 않는다. 명령 자체는 공용 셸·밴드 표가 등록한 그대로 둔다(SQLStudio 가 쓴다) — MCP 허용 목록에서도 뺐다(`ext/mcp_tools_app.rs`)
    for id in DEAD_TOOLBAR_COMMANDS {
        reg.hide_in_palette(id)?;
    }
    for band in crate::bands::BANDS.iter().filter(|b| !b.editor) {
        reg.hide_in_palette(&crate::bands::band_command(band.name))?;
    }
    // 메뉴 막대 항목에는 아이콘을 붙인다(2026-11-13 사용자: 하위 메뉴 머리·체크 항목이 아닌데 아이콘이 없는 것) — 모듈마다
    // 등록할 때 빠뜨린 것을 여기서 한 번에. 새 항목이 빠지면 UI 시험 `menus::menu_bar_commands_have_icons` 가 잡는다
    {
        use gpui_kit::assets::IconName as I;
        for (id, icon) in [
            ("edit.insert_snippet_file", I::FileInput),
            ("editor.line_comment", I::MessageSquareCode),
            ("editor.line_delete", I::Trash),
            ("editor.matching_pair", I::Braces),
            ("editor_toolbar.customize", I::SlidersHorizontal),
            ("file.clear_recent", I::Eraser),
            ("view.preview", I::Eye),
        ] {
            reg.set_icon(id, icon)?;
        }
    }
    // 문맥 메뉴에서 해당 없는 항목은 흐리게 두지 않고 숨긴다(사용자 원칙, 2026-11-13 재검토에서 남아 있던 것): 누른 자리 묶음
    // (`spot.*` 전부)과 거터·목차·탭·탐색기 메뉴의 「지금은 할 수 없는」 항목. 잘라내기·복사·붙여넣기 같은 기본 항목은 흐림 그대로
    {
        let mut ids: Vec<String> = reg.specs().iter().map(|s| s.id().to_string()).filter(|id| id.starts_with("spot.")).collect();
        ids.extend(
            [
                "editor.gutter_fold",
                "editor.gutter_unfold",
                "outline.fold",
                "outline.unfold",
                "outline.fold_children",
                "outline.unfold_children",
                "outline.promote",
                "outline.demote",
                "tabs.close_others",
                "tabs.close_right",
                "tabs.close_saved",
                "tabs.copy_path",
                "tabs.reveal",
                "explorer.move_root_up",
                "explorer.move_root_down",
                "explorer.go_up",
                "explorer.link_document",
            ]
            .map(str::to_string),
        );
        for id in ids {
            reg.hide_when_disabled_in_popups(&id)?;
        }
    }
    // 켜짐 조건을 실제 상태에 맞춘다(2026-11-13 사용자: 찾은 적이 없는데 「다음 찾기」가 켜져 있다 …) — 문서가 있다는 것만 보던
    // 명령에 「그 일을 할 거리가 있다」를 더한다. 메뉴 막대·도구 모음·명령 팔레트가 같은 판정을 쓴다
    {
        use crate::menu_ctx as mc;
        let rules: [(&str, fn(&gpui_kit::App) -> bool); 8] = [
            ("edit.find_next", mc::find_step),
            ("edit.find_previous", mc::find_step),
            ("go.last_edit", mc::last_edit),
            ("go.heading_next", mc::headings),
            ("go.heading_prev", mc::headings),
            ("tools.number_headings", mc::headings),
            ("file.save", mc::save),
            ("file.save_all", mc::save_all),
        ];
        for (id, rule) in rules {
            reg.and_enabled_when(id, rule)?;
        }
    }
    // 단축키 프리셋은 메뉴에도 명령 팔레트에도 두지 않는다(설정 대화상자 단축키 쪽에서 연다 — 2026-11-08 사용자 결정)
    reg.hide_in_palette("tools.keymap_presets")?;
    Ok(())
}

/// 주 도구 모음 명령(공용 셸 등록): 이 앱은 주 도구 모음을 쓰지 않으므로 메뉴 막대·명령 팔레트·MCP 어디에도 내지 않는다.
pub(crate) const DEAD_TOOLBAR_COMMANDS: [&str; 3] = ["view.toggle_toolbar", "toolbar.customize", "toolbar.reset"];

/// 언어 전환 명령(공용 셸 등록): 첫 출시는 한국어 전용이라 어디에도 내지 않는다(`ShellConfig::language_switch = false`, 메뉴·팔레트는 위에서 뺐다).
pub(crate) const DEAD_LANGUAGE_COMMANDS: [&str; 3] = ["app.switch_language", "app.language.ko", "app.language.en"];

/// 화면 어디에도 내지 않는 죽은 명령인가: 주 도구 모음 명령([`DEAD_TOOLBAR_COMMANDS`])·언어 전환 명령([`DEAD_LANGUAGE_COMMANDS`])과 주 도구 모음 밴드(file·edit·view·doc) 켜기/끄기.
/// 명령 팔레트·MCP 에 이어 단축키 설정 창 목록도 이것으로 거른다(2026-11-15 사용자 「단축키 설정창도 감춤」).
pub(crate) fn is_dead_command(id: &str) -> bool {
    DEAD_TOOLBAR_COMMANDS.contains(&id) || DEAD_LANGUAGE_COMMANDS.contains(&id) || crate::bands::BANDS.iter().filter(|b| !b.editor).any(|b| crate::bands::band_command(b.name) == id)
}

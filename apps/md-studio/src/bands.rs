//! 도구 모음 밴드 12개(원본 `LumiMD.Commands` `MD_BANDS` + 명령 표의 `Band:` 칸)와 원본 키 두 개(15차).
//!
//! - **밴드 = 셸 도구 모음 묶음**(`lumi_shell::toolbar_custom` 의 group). 명령 표의 밴드 칸대로 명령을 묶음에 놓고(`set_toolbar`),
//!   아이콘 없는 명령에는 아이콘을 붙인다(이미 있는 아이콘은 그대로). 원본 차례 = 메뉴 막대를 왼쪽부터 읽은 차례.
//! - **보기 > 도구 모음 ▸** 밴드마다 체크 항목(`view.band_<이름>`) — 묶음째 켜고 끈다(`toolbar_custom::toggle_group`, 설정
//!   `[toolbar.groups]` 에 기본과의 차이만). 처음에는 여섯만 편다: 찾기·삽입·표·도구·문서·북마크는 접어 둔다(삽입·표는 2026-11-07 사용자 결정으로 편집기 도구 모음에서 뺐다)(명령은 메뉴·키로 그대로 닿는다).
//! - **위쪽 주 도구 모음은 없다**(2026-11-07 사용자 결정: 왼쪽 활동 바를 보강해 대신한다, 2026-11-13 재확인: 다시 만들지 않는다 —
//!   `set_toolbar_unavailable`). `editor: false` 밴드(file·edit·view·doc)는 화면에 줄로 나오지 않지만 그 명령의 **아이콘**을 정한다
//!   (메뉴·활동 바·편집기 도구 모음 「더 추가」가 쓴다). 새 문서·열기·저장·다른 이름으로 저장·내보내기는 활동 바 빠른 동작
//!   ([`QUICK_ACTIONS`]), 보기 형태는 문서 탭 줄 오른쪽 끝, 편집 명령은 편집기 도구 모음(사용자 지정 = 별도 창 `editor_toolbar_window`).
//! - 원본 키: 조각 끼우기 Ctrl+Shift+A, 설정 Ctrl+, (셸 표준 Ctrl+Alt+S 도 남긴다). 명령 찾기는 세 앱 공통 셸 기본 Ctrl+K
//!   (별칭 Ctrl+Shift+P). `ActionRegistry::set_keys` 로 기본을 바꾸므로 사용자 재정의(`keymap.toml`)는 그 위에 그대로.

use gpui_kit::assets::IconName as I;
use gpui_kit::*;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use serde::Deserialize;

/// 메뉴 자리: 보기 > 편집기 도구 모음 ▸(편집기 밴드만 — 주 도구 모음 밴드는 `menu_layout`이 뺀다, docs/79 D5).
pub(crate) const MENU: &str = "view/toolbars";

/// 밴드 하나: 묶음 이름(설정 키·문구 키 — ASCII 고정, 원본 `BarName` 처럼), 처음 보임, 명령(ID, 아이콘).
pub(crate) struct Band {
    pub name: &'static str,
    pub default_visible: bool,
    /// true 면 편집기 도구 모음(편집기 위 줄, `editor_toolbar.rs`), false 면 위쪽 앱 공통 도구 모음.
    pub editor: bool,
    pub items: &'static [(&'static str, I)],
}

/// 원본 `MD_BANDS` 차례와 처음 보임, 각 밴드의 명령(원본 명령 표 `Band:` 칸 차례).
pub(crate) const BANDS: &[Band] = &[
    Band {
        name: "file",
        default_visible: true,
        editor: false,
        items: &[
            ("file.new", I::FilePlus),
            ("file.open", I::FolderOpen),
            ("file.save", I::Save),
        ],
    },
    Band {
        name: "edit",
        default_visible: true,
        editor: false,
        items: &[
            ("edit.undo", I::Undo2),
            ("edit.redo", I::Redo2),
        ],
    },
    Band {
        name: "find",
        default_visible: false,
        editor: true,
        items: &[
            ("edit.find", I::Search),
            ("edit.find_next", I::ArrowDown),
            ("edit.find_previous", I::ArrowUp),
            ("edit.replace", I::Replace),
            ("go.line", I::ArrowRightToLine),
            ("go.heading_next", I::ChevronDown),
            ("go.heading_prev", I::ChevronUp),
            ("edit.find_in_files", I::FileSearch),
        ],
    },
    Band {
        name: "format",
        default_visible: true,
        editor: true,
        items: &[
            ("format.bold", I::Bold),
            ("format.italic", I::Italic),
            ("format.strike", I::Strikethrough),
            ("format.code", I::Code),
        ],
    },
    Band {
        name: "heading",
        default_visible: true,
        editor: true,
        items: &[
            ("format.h1", I::Heading1),
            ("format.h2", I::Heading2),
            ("format.h3", I::Heading3),
        ],
    },
    Band { name: "list", default_visible: true, editor: true, items: &[("format.bullet", I::List), ("format.ordered", I::ListOrdered), ("format.task", I::ListTodo)] },
    Band {
        name: "insert",
        default_visible: false,
        editor: true,
        items: &[
            ("insert.image", I::Image),
            ("format.link", I::Link),
            ("insert.symbol", I::Omega),
            ("format.rule", I::Minus),
        ],
    },
    Band {
        name: "table",
        default_visible: false,
        editor: true,
        items: &[("insert.table", I::Table), ("table.edit", I::TableProperties), ("table.fit", I::UnfoldHorizontal), ("table.compact", I::Shrink)],
    },
    Band {
        name: "view",
        default_visible: true,
        editor: false,
        // 오른쪽 끝 묶음(`set_toolbar_end`): 보기 형태 세그먼트(편집기 | 나란히 | 미리보기) + AI 채팅
        items: &[("view.toggle_ai_chat", I::Sparkles)],
    },
    Band {
        name: "tools",
        default_visible: false,
        editor: true,
        items: &[
            ("tools.box_draw", I::SquareDashed),
            ("table.align_box", I::Grid3x3),
            ("tools.box_tree", I::Network),
            ("tools.autofix", I::WandSparkles),
            ("tools.number_headings", I::ListOrdered),
            ("file.export", I::Share2),
            ("tools.doc_info", I::ChartColumn),
        ],
    },
    Band {
        name: "doc",
        default_visible: false,
        editor: false,
        items: &[
            ("go.next_document", I::ChevronRight),
            ("go.prev_document", I::ChevronLeft),
            ("file.close", I::X),
            ("tabs.close_others", I::SquareX),
            ("tabs.close_all", I::CircleX),
        ],
    },
    Band {
        name: "bookmark",
        default_visible: false,
        editor: true,
        items: &[("go.bookmark_toggle", I::Bookmark), ("go.bookmark_next", I::ArrowDown), ("go.bookmark_prev", I::ArrowUp), ("go.bookmark_clear", I::Eraser)],
    },
];

/// 기본 도구 모음에서는 뺐지만 사용자가 다시 올릴 수 있는 명령의 아이콘(없을 때만 붙인다). 올리면 글자 단추가 아니라 아이콘 단추.
pub(crate) const TOOLBAR_ICONS: &[(&str, I)] = &[
    ("edit.copy", I::Copy),
    ("edit.select_all", I::SquareDashedMousePointer),
    ("view.zoom_reset", I::RotateCcw),
    ("view.toggle_explorer", I::PanelLeft),
    ("view.toggle_outline", I::PanelRight),
    ("view.zoom_in", I::ZoomIn),
    ("view.zoom_out", I::ZoomOut),
    ("app.settings", I::Settings),
];

/// 활동 바 빠른 동작 기본(위쪽 도구 모음을 기본으로 숨겨서 파일 묶음을 옮김). 실행 취소·다시 실행은 키·편집 메뉴로 충분해 넣지 않는다.
pub(crate) const QUICK_ACTIONS: &[(&str, u32)] = &[
    // 파일만. 편집·서식(실행 취소·굵게 …)은 편집기 도구 모음·메뉴·단축키로(2026-11-07 사용자 결정), 그림·표 넣기도 뺐다
    // (2026-11-11 사용자 결정 — 편집기 도구 모음·삽입 메뉴에 있다). 플러그인 매니저 단추는 `ext::register` 가 더한다.
    ("file.new", 100),
    ("file.open", 110),
    // 파일 묶음 끝에 다른 이름으로 저장·내보내기(2026-11-13 사용자) — 저장(120) 다음
    ("file.save_as", 130),
    ("file.export", 140),
    ("file.save", 120),
];

/// 밴드 켜기/끄기(밴드 차례).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_bands, no_json)]
pub struct ToggleBand {
    pub index: usize,
}

/// 명령 ID(`view.band_<이름>`).
pub(crate) fn band_command(name: &str) -> String {
    format!("view.band_{name}")
}

/// 편집기 도구 모음 사용자 지정(`editor_toolbar.customize`, 메뉴 이름 「보기 > 도구 모음·단추 사용자 지정...」 — docs/79 M1) = 독립 대화상자 「도구 모음·단추」의 편집기 도구 모음 탭(2026-11-12 설정 창에서 다시 꺼냄).
#[derive(Action, Clone, PartialEq, Eq, Deserialize)]
#[action(namespace = md_bands, no_json)]
pub struct CustomizeEditorToolbar;

/// 편집기 도구 모음 사용자 지정 명령 ID.
pub(crate) const CUSTOMIZE_EDITOR_TOOLBAR: &str = "editor_toolbar.customize";

/// 활동 바 `더 추가`로 올릴 수 있는 메뉴(앱 수준 명령만 — 파일·보기·창·도구·도움말). 편집·서식·삽입·이동·AI 메뉴의 명령은
/// 편집기 도구 모음이 집이다(2026-11-07 사용자 결정). 메뉴에 없는 명령은 ID 앞마디로 판정한다(`file.xxx` → 파일).
pub(crate) const ACTIVITY_MENUS: &[&str] = &["file", "view", "window", "tools", "help"];

/// 활동 바 후보 규칙(툴킷 독립 판정): 메뉴 경로 첫 마디(없으면 ID 앞마디)가 [`ACTIVITY_MENUS`]에 드는가.
pub(crate) fn activity_allowed(id: &str, menu_path: Option<&str>) -> bool {
    let root = match menu_path {
        Some(p) => p.split('/').next().unwrap_or(p),
        None => id.split('.').next().unwrap_or(id),
    };
    ACTIVITY_MENUS.contains(&root)
}

/// 편집기 도구 모음 기본 구성: 편집기 밴드의 단추(묶음 = 밴드, 순서 = 밴드 차례 × 1000 + 항목 × 10).
pub(crate) fn editor_toolbar_items() -> Vec<(&'static str, u32, &'static str)> {
    BANDS
        .iter()
        .enumerate()
        .filter(|(_, b)| b.editor)
        .flat_map(|(bi, b)| b.items.iter().enumerate().map(move |(ii, (id, _))| (b.name, (bi as u32 + 1) * 1000 + ii as u32 * 10, *id)))
        .collect()
}

/// 모든 등록이 끝난 뒤(메뉴 자리 정리 `menu_layout::apply` 끝): 밴드·메뉴·원본 키.
pub(crate) fn apply(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    // 밴드에 없는 명령은 도구 모음에서 뺀다(예전 기본 집합을 밴드로 갈아 끼움)
    let banded: std::collections::BTreeSet<&str> = BANDS.iter().flat_map(|b| b.items.iter().map(|(id, _)| *id)).collect();
    let stray: Vec<String> =
        reg.specs().iter().filter(|s| s.toolbar_placement().is_some() && !banded.contains(s.id().as_ref())).map(|s| s.id().to_string()).collect();
    for id in stray {
        reg.set_toolbar(&id, None)?;
    }
    for (bi, band) in BANDS.iter().enumerate() {
        let base = (bi as u32 + 1) * 1000;
        for (ii, (id, icon)) in band.items.iter().enumerate() {
            // 편집기 밴드는 위쪽 앱 도구 모음에 두지 않는다(편집기 위 줄에서 그린다)
            reg.set_toolbar(id, (!band.editor).then_some((band.name, base + ii as u32 * 10)))?;
            if reg.get(id).is_some_and(|s| s.icon_name().is_none()) {
                reg.set_icon(id, *icon)?;
            }
        }
    }
    for (id, icon) in TOOLBAR_ICONS {
        if reg.get(id).is_some_and(|s| s.icon_name().is_none()) {
            reg.set_icon(id, *icon)?;
        }
        // 메뉴 막대에 없는 것(인쇄 등)도 사용자 지정 후보로 남긴다
        reg.set_toolbar_candidate(id)?;
    }
    reg.set_toolbar_end("view", true);
    for (id, order) in QUICK_ACTIONS {
        reg.set_activity(id, Some((lumi_shell::activity_bar::QUICK, *order)))?;
    }
    reg.add_menu(MENU, 115)?;
    for (index, band) in BANDS.iter().enumerate() {
        reg.register(
            ActionSpec::new(band_command(band.name), ToggleBand { index })
                .menu(MENU, 100 + index as u32)
                .checked(move |cx| lumi_shell::toolbar_custom::group_shown(cx, BANDS[index].name)),
        )?;
    }
    // 맨 아래 묶음: 편집기 도구 모음 단추 하나하나 숨기기·추가·순서(밴드 켜기/끄기는 위 그대로)
    reg.register(ActionSpec::new(CUSTOMIZE_EDITOR_TOOLBAR, CustomizeEditorToolbar).menu(MENU, 900))?;
    // 원본 키(Shortcuts.pas:355·523): 셸 공용 키 위에 MDStudio 기본만 바꾼다
    reg.set_keys("edit.insert_snippet_file", &["secondary-shift-a"])?;
    reg.set_keys("app.settings", &["secondary-,", "ctrl-alt-s"])?;
    Ok(())
}

/// 처리기·밴드 기본 보임(셸이 선 뒤).
pub(crate) fn register_handlers(cx: &mut App) {
    let defaults: Vec<(&str, bool)> = BANDS.iter().map(|b| (b.name, b.default_visible)).collect();
    lumi_shell::toolbar_custom::set_group_defaults(cx, &defaults);
    // 위쪽 주 도구 모음은 쓰지 않는다(2026-11-07 사용자 결정: 왼쪽 활동 바를 보강해 대신한다). 설정값이 남아 있어도 보이지 않는다
    lumi_shell::set_toolbar_unavailable(cx);
    // 편집 명령의 집 = 편집기 도구 모음(사용자 지정 `[editor_toolbar]`), 활동 바는 앱 수준 명령만 더 올린다(2026-11-07 사용자 결정)
    let fixed: Vec<&str> = crate::editor_toolbar::VIEW_GROUP.to_vec();
    lumi_shell::toolbar_custom::set_editor_toolbar(cx, &editor_toolbar_items(), &fixed);
    lumi_shell::activity_bar::set_activity_candidate_filter(cx, |spec| {
        activity_allowed(spec.id(), spec.menu_placement().map(|m| m.path.as_str()))
    });
    // 편집기 도구 모음에 올릴 수 있는 명령 = 활동 바의 반대편(문서를 고치는 명령: 편집·검색·서식 메뉴). 파일·보기·창·도구·도움말
    // 명령은 후보에 나오지 않는다(2026-11-13 사용자: 「편집기 툴바에 등록 가능한 것만」) — 기본 단추는 그대로 남는다
    lumi_shell::toolbar_custom::set_editor_candidate_filter(cx, |spec| {
        !activity_allowed(spec.id(), spec.menu_placement().map(|m| m.path.as_str()))
    });
    cx.on_action(|_: &CustomizeEditorToolbar, cx| crate::editor_toolbar_window::open(cx));
    cx.on_action(|a: &ToggleBand, cx| {
        if let Some(b) = BANDS.get(a.index) {
            lumi_shell::toolbar_custom::toggle_group(cx, b.name);
            lumi_shell::refresh_menus(cx);
        }
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 원본 `MD_BANDS`: 12개, 처음 보이는 것 일곱(파일·편집·서식·제목·목록·삽입·보기), 같은 명령이 두 밴드에 들지 않는다.
    #[test]
    fn bands_match_the_original_table() {
        assert_eq!(BANDS.len(), 12);
        let names: Vec<&str> = BANDS.iter().map(|b| b.name).collect();
        assert_eq!(names, ["file", "edit", "find", "format", "heading", "list", "insert", "table", "view", "tools", "doc", "bookmark"]);
        let shown: Vec<&str> = BANDS.iter().filter(|b| b.default_visible).map(|b| b.name).collect();
        assert_eq!(shown, ["file", "edit", "format", "heading", "list", "view"]);
        let mut seen = std::collections::BTreeSet::new();
        for b in BANDS {
            for (id, _) in b.items {
                assert!(seen.insert(*id), "두 밴드에 든 명령 {id}");
            }
        }
        // 기본에서 뺀 명령은 어느 밴드에도 없다(아이콘만 남김)
        for (id, _) in TOOLBAR_ICONS {
            assert!(!seen.contains(id), "기본에서 뺀 명령 {id}");
        }
    }

    /// 활동 바 후보 규칙: 파일·보기·창·도구·도움말 메뉴(또는 메뉴 없는 명령의 ID 앞마디)만, 편집·서식·삽입·이동·AI 는 뺀다.
    #[test]
    fn activity_candidates_are_app_level_menus_only() {
        assert!(activity_allowed("file.export", Some("file/export")));
        assert!(activity_allowed("view.zoom_in", Some("view")));
        assert!(activity_allowed("help.manual", Some("help")));
        assert!(activity_allowed("file.whatever", None), "메뉴 없는 명령은 ID 앞마디");
        for (id, menu) in [("edit.undo", "edit"), ("format.bold", "format"), ("insert.table", "format"), ("go.line", "go"), ("ai.ask", "ai")] {
            assert!(!activity_allowed(id, Some(menu)), "{id}");
        }
    }

    /// 편집기 도구 모음 기본 구성 = 편집기 밴드의 단추 차례 그대로(묶음 = 밴드).
    #[test]
    fn editor_toolbar_items_follow_editor_bands() {
        let items = editor_toolbar_items();
        let want: Vec<&str> = BANDS.iter().filter(|b| b.editor).flat_map(|b| b.items.iter().map(|(id, _)| *id)).collect();
        assert_eq!(items.iter().map(|(_, _, id)| *id).collect::<Vec<_>>(), want);
        assert!(items.windows(2).all(|w| w[0].1 < w[1].1), "순서 번호가 차례대로 커진다");
        assert!(items.iter().all(|(g, ..)| BANDS.iter().any(|b| b.name == *g && b.editor)));
    }
}

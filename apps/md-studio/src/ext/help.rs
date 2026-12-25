//! 도움말: 도움말 > 사용 설명서(F1). 원본 `LumiMD.HelpForm`(목차 + 웹 뷰어)·`ManualInventory`(쪽 목록)를
//! 웹뷰 없이 옮겼다. 창 자체(찾기 칸·쪽 목록·`TextView`·직접 그리는 캡션바)는 **공용 `lumi_shell::help_window`** 이고
//! (2026-11-13 사용자: 여러 앱이 같이 쓰는 구조), 여기는 MDStudio 의 쪽·F1 문맥 표·단축키 부록만 갖는다.
//! **별도 창**으로 뜬다([`open`] — 주 창과 나란히 놓고 본다. Markdown 안내·단축키 쪽도 같은 창).
//! 쪽은 MDStudio 기능으로 새로 쓴 한국어·영어 쪽(설치 폴더 `resources\help\{ko,en}` — 실행 파일 밖, [`pages_for`])과
//! **지금 키맵으로 만드는 부록: 단축키**(사용자가 바꾼 키 포함) 한 쪽이다.
//!
//! - F1 은 문맥 도움말: 대화상자가 떠 있으면 그 대화상자의 F1 문맥(`Help…`)으로 쪽을 고르고([`DIALOG_PAGES`]),
//!   아니면 초점 자리 키 문맥(탐색기 …)으로 고른다([`CONTEXT_PAGES`]). 모르면 첫 쪽.
//! - 쪽 안 링크: `NN-이름.md` = 그 쪽으로, `http(s)` = 바깥 브라우저, 그 밖은 열지 않는다.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::help_window::{HelpBook, HelpPage};
pub(crate) use lumi_shell::help_window::page_for_stack;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

gpui_kit::actions!(md_help, [OpenManual, OpenHomepage, OpenPrivacy, CheckStoreUpdates]);

/// 홈페이지 주소(`fullbit.co.kr/products/<제품>` — 사이트 저장소 `E:\works\projects\fullbit.co.kr`, 2026-11-22 GitHub Pages 에서 옮김).
pub(crate) const HOMEPAGE_URL: &str = "https://fullbit.co.kr/products/mdstudio";
/// 개인정보 처리방침 주소(Microsoft Store 제출 때 입력하는 주소와 같아야 한다).
pub(crate) const PRIVACY_URL: &str = "https://fullbit.co.kr/products/mdstudio/privacy";
/// 지원·문의 페이지 주소(AI 응답 신고·문제 해결 안내가 여는 곳).
pub(crate) const SUPPORT_URL: &str = "https://fullbit.co.kr/products/mdstudio/support";

/// 후원 주소(GitHub Sponsors) — 상태 표시줄 「후원」 칸이 연다(`editing/status.rs`).
pub(crate) const SPONSOR_URL: &str = "https://github.com/sponsors/civilian7";

/// 쪽: (파일 이름, 글) — 설치 폴더 `resources\help\<언어>\*.md`(파일 이름 차례 = 번호 차례). 실행 파일에 넣지 않는다(0.8MB,
/// 2026-11-20 docs/94 12.7). 언어마다 처음 쓸 때 한 번 읽어 기억한다. 폴더가 없으면 빈 목록(창은 부록 쪽만 — 재설치 안내는 `resources`).
pub(crate) fn pages_for(lang: &str) -> &'static [(&'static str, &'static str)] {
    static KO: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    static EN: std::sync::OnceLock<Vec<(&'static str, &'static str)>> = std::sync::OnceLock::new();
    let (cell, lang) = if lang == "en" { (&EN, "en") } else { (&KO, "ko") };
    cell.get_or_init(|| read_pages(crate::resources::dir(crate::resources::Kind::Help).map(|d| d.join(lang)).as_deref()))
}

/// `dir\*.md` 를 파일 이름 차례로 읽는다. 없거나 읽지 못하면 [`crate::resources::report_missing`] 하고 뺀다.
pub(crate) fn read_pages(dir: Option<&std::path::Path>) -> Vec<(&'static str, &'static str)> {
    let mut files: Vec<std::path::PathBuf> = dir
        .and_then(|d| std::fs::read_dir(d).ok())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    files.sort();
    let pages: Vec<(&'static str, &'static str)> = files
        .iter()
        .filter_map(|p| match std::fs::read_to_string(p) {
            Ok(text) => Some((
                &*Box::leak(p.file_name().unwrap_or_default().to_string_lossy().into_owned().into_boxed_str()),
                &*Box::leak(text.into_boxed_str()),
            )),
            Err(e) => {
                log::warn!("설명서 {} 를 읽지 못했다: {e}", p.display());
                None
            }
        })
        .collect();
    if pages.is_empty() {
        crate::resources::report_missing("resources\\help");
    }
    pages
}
/// 부록(생성) 쪽 이름 — 쪽 목록 맨 끝.
pub(crate) const SHORTCUTS_PAGE: &str = "shortcuts";

/// 지금 언어의 쪽들(영어가 아니면 한국어).
pub(crate) fn pages() -> &'static [(&'static str, &'static str)] {
    pages_for(&lumi_i18n::global().locale())
}

/// 대화상자 F1 문맥 → 쪽.
pub(crate) const DIALOG_PAGES: &[(&str, &str)] = &[
    ("HelpAi", "40-ai.md"),
    ("HelpEditor", "14-editing.md"),
    ("HelpExport", "30-export.md"),
    ("HelpFiles", "10-documents.md"),
    ("HelpInsertImage", "16-insert.md"),
    ("HelpInsertLink", "16-insert.md"),
    ("HelpInsertSymbol", "16-insert.md"),
    ("HelpInsertTable", "16-insert.md"),
    ("HelpKeymap", "51-keymap.md"),
    ("HelpLicenses", "01-start.md"),
    ("HelpManual", "01-start.md"),
    ("HelpMcp", "41-mcp.md"),
    ("HelpOpenUrl", "10-documents.md"),
    ("HelpPrograms", "46-programs.md"),
    ("HelpScripts", "42-plugins.md"),
    ("HelpSettings", "50-settings.md"),
    ("HelpTemplates", "18-templates.md"),
    ("HelpTerminal", "44-terminal.md"),
    ("HelpUpdate", "50-settings.md"),
];

/// 초점 자리 키 문맥 → 쪽(대화상자 없을 때).
pub(crate) const CONTEXT_PAGES: &[(&str, &str)] = &[("MdExplorer", "23-explorer.md"), ("LumiTerminal", "44-terminal.md")];

/// 링크 → 쪽 번호. `./14-editing.md#앵커` 꼴도 받는다.
pub(crate) fn page_of_link(href: &str) -> Option<usize> {
    let h = href.trim().trim_start_matches("./");
    let name = h.split('#').next().unwrap_or(h);
    pages().iter().position(|(n, _)| *n == name).or_else(|| (name == SHORTCUTS_PAGE).then(|| pages().len()))
}

/// 부록: 단축키 — 지금 키맵(바꾼 키 포함)으로 메뉴별 표를 만든다.
pub(crate) fn shortcuts_page(cx: &App) -> String {
    use lumi_shell::keymap as km;
    let reg = ActionRegistry::global(cx);
    let tr = lumi_i18n::global();
    let ov = km::current_overrides(cx);
    let mut groups: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for s in reg.specs() {
        let keys = km::effective_keystrokes(s, &ov);
        if keys.is_empty() {
            continue;
        }
        let menu = match s.menu_placement() {
            Some(m) => reg.menu_title(m.path.split('/').next().unwrap_or(""), tr),
            None => t!("help.shortcuts.other"),
        };
        let keys = keys.iter().map(|k| format!("`{}`", km::display(k))).collect::<Vec<_>>().join(", ");
        let title = reg.title(s.id(), tr).replace('|', "\\|").replace("...", "").replace('…', "");
        match groups.iter_mut().find(|(m, _)| *m == menu) {
            Some((_, v)) => v.push((title, keys)),
            None => groups.push((menu, vec![(title, keys)])),
        }
    }
    let mut md = format!("# {}\n\n{}\n", t!("help.shortcuts.title"), t!("help.shortcuts.intro"));
    // 메뉴에 잘 드러나지 않는 마우스 동작·숨은 기능(열 블록·여러 캐럿 …), 키는 지금 키맵에서(manage/selection_cmds.rs)
    md.push_str(&crate::manage::selection_cmds::gesture_section(cx));
    for (menu, rows) in groups {
        md.push_str(&format!("\n## {}\n\n| {} | {} |\n|---|---|\n", menu.replace('&', ""), t!("help.shortcuts.command"), t!("help.shortcuts.keys")));
        for (title, keys) in rows {
            md.push_str(&format!("| {title} | {keys} |\n"));
        }
    }
    md
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("help.manual", OpenManual).icon(gpui_kit::assets::IconName::BookOpen).key("f1").menu(menus::HELP, 100))?;
    // 홈페이지(fullbit.co.kr): 도움말 메뉴와 프로그램 정보의 링크
    reg.register(ActionSpec::new("help.homepage", OpenHomepage).icon(gpui_kit::assets::IconName::Globe).menu(menus::HELP, 400))?;
    // 개인정보 처리방침(Store 10.5.1): 도움말 메뉴와 프로그램 정보의 링크
    reg.register(ActionSpec::new("help.privacy", OpenPrivacy).icon(gpui_kit::assets::IconName::Globe).menu(menus::HELP, 410))?;
    // 업데이트 확인(Microsoft Store): 스토어 판은 스토어가 업데이트하므로 앱이 따로 내려받지 않고 스토어의 「다운로드 및 업데이트」 화면만 연다.
    // 패키지 밖 실행(zip 판)은 자체 `help.check_update` 가 있어 이 항목이 없다(`package::updater_enabled`).
    if !crate::package::updater_enabled() {
        reg.register(ActionSpec::new("help.store_update", CheckStoreUpdates).icon(gpui_kit::assets::IconName::Download).menu(menus::HELP, 420))?;
    }
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    // 바깥 주소를 OS 로 넘기는 길은 `safe_open` 관문 하나(docs/93)
    cx.on_action(|_: &OpenHomepage, cx| {
        crate::safe_open::open_url(HOMEPAGE_URL, cx);
    });
    cx.on_action(|_: &OpenPrivacy, cx| {
        crate::safe_open::open_url(PRIVACY_URL, cx);
    });
    cx.on_action(|_: &CheckStoreUpdates, cx| crate::safe_open::open_store_updates(cx));
    // 설명서 본문의 [연습 파일 열기](mdstudio-tutorial:<편>) — F1 창은 이 스킴만 앱으로 넘기고, 받는 쪽은 등록된 편 이름만 본다(docs/100)
    lumi_shell::help_window::register_link_scheme(crate::ext::tutorials::SCHEME, crate::ext::tutorials::open_from_link, cx);
    cx.on_action(|_: &OpenManual, cx| {
        crate::with_window(cx, |window, cx| {
            let stack: Vec<Vec<String>> = window
                .context_stack()
                .iter()
                .map(|c| DIALOG_PAGES.iter().chain(CONTEXT_PAGES).filter(|(n, _)| c.contains(n)).map(|(n, _)| n.to_string()).collect())
                .collect();
            let page = if window.has_active_dialog(cx) { page_for_stack(&stack, DIALOG_PAGES) } else { page_for_stack(&stack, CONTEXT_PAGES) };
            open(page.and_then(page_of_link).unwrap_or(0), window, cx);
        })
    });
}

/// 「따라하기」 안내 쪽(홈 탭 배우기의 「따라하기」 카드가 여는 쪽, docs/100).
pub(crate) const TUTORIALS_PAGE: &str = "02-tutorials.md";

/// 쪽 파일 이름(`NN-이름.md`)의 번호 → 목차의 부 이름. 십 단위가 부이고, 04~09 는 「따라하기」 부다(docs/100 3절 —
/// 「시작하기」 01~03 바로 뒤). 번호가 없거나 모르는 부면 `None`.
pub(crate) fn group_of(name: &str) -> Option<String> {
    let num = name.get(..2).filter(|d| d.bytes().all(|b| b.is_ascii_digit()) && name.as_bytes().get(2) == Some(&b'-'))?.as_bytes();
    let (tens, ones) = (num[0] - b'0', num[1] - b'0');
    Some(match tens {
        0 if ones >= 4 => t!("help.group.tutorials"),
        0 => t!("help.group.start"),
        1 => t!("help.group.writing"),
        2 => t!("help.group.viewing"),
        3 => t!("help.group.export"),
        4 => t!("help.group.ai"),
        5 => t!("help.group.settings"),
        6 => t!("help.group.help"),
        _ => return None,
    })
}

/// 코드 울타리 밖에서 **그림만 있는 줄**(`![대체 텍스트](img/a.png)`, 여러 개가 공백으로 이어진 줄 포함)을 지운다.
/// 웹 설명서용 그림 줄이다 — F1 창은 그림을 그리지 못한다. 지운 자리 때문에 빈 줄이 겹치면 하나만 남긴다
/// (원래부터 있던 빈 줄은 건드리지 않는다). 문장 속 그림·울타리 안 글은 그대로 둔다.
pub(crate) fn strip_image_lines(text: &str) -> String {
    /// 줄 전체가 그림 하나 이상(공백으로만 나뉜)인가.
    fn image_only(line: &str) -> bool {
        let mut rest = line.trim();
        if rest.is_empty() {
            return false;
        }
        while !rest.is_empty() {
            let Some(r) = rest.strip_prefix("![") else { return false };
            let Some(mid) = r.find("](") else { return false };
            let after = &r[mid + 2..];
            let Some(close) = after.find(')') else { return false };
            rest = after[close + 1..].trim_start();
        }
        true
    }
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<(char, usize)> = None;
    // 지운 줄 뒤인가, 마지막으로 남긴 줄이 빈 줄인가(처음은 빈 줄로 친다 — 머리의 그림 줄 뒤 빈 줄도 지운다)
    let (mut just_removed, mut last_blank) = (false, true);
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        let lead = body.trim_start();
        let indent = body.len() - lead.len();
        let marker = lead.chars().next().filter(|c| (*c == '`' || *c == '~') && indent <= 3);
        let run = marker.map_or(0, |c| lead.chars().take_while(|x| *x == c).count());
        if let Some((c, n)) = fence {
            if marker == Some(c) && run >= n && lead[run..].trim().is_empty() {
                fence = None;
            }
        } else if run >= 3 {
            fence = marker.map(|c| (c, run));
        } else if image_only(body) {
            just_removed = true;
            continue;
        } else if body.trim().is_empty() && just_removed && last_blank {
            continue;
        }
        let blank = fence.is_none() && body.trim().is_empty();
        if !blank {
            just_removed = false;
        }
        last_blank = blank;
        out.push_str(line);
    }
    out
}

/// 지금 언어의 쪽들 + 부록(지금 키맵의 단축키)으로 책을 만든다. 쪽마다 번호의 십 단위로 목차 부를 붙이고,
/// 웹용 그림 줄은 뺀다.
fn book(cx: &App) -> HelpBook {
    let mut pages: Vec<HelpPage> = pages()
        .iter()
        .map(|(name, text)| {
            let page = HelpPage::new(*name, strip_image_lines(text));
            match group_of(name) {
                Some(g) => page.with_group(g),
                None => page,
            }
        })
        .collect();
    pages.push(HelpPage::new(SHORTCUTS_PAGE, shortcuts_page(cx)));
    HelpBook { title: t!("help.title").into(), key_context: "HelpManual", pages }
}

/// 사용 설명서를 **별도 창**으로 연다(2026-11-11 사용자 결정: 대화상자로 앱 안에 갇혀 있으면 문서를 보면서 따라 하기 나쁘다).
/// 주 창과 나란히 놓고 볼 수 있고, 주 창에서 일하는 동안에도 열려 있다. Esc = 닫기. 이미 열려 있으면 그 창을 앞으로.
pub(crate) fn open(page: usize, _window: &mut Window, cx: &mut App) {
    let book = book(cx);
    lumi_shell::help_window::open(book, page, cx);
}

/// 쪽 이름(`02-tutorials.md`)으로 연다(없으면 첫 쪽).
pub(crate) fn open_named(name: &str, window: &mut Window, cx: &mut App) {
    open(page_of_link(name).unwrap_or(0), window, cx);
}

/// 열려 있는 도움말 창이 보이는 쪽(UI 시험).
#[cfg(test)]
pub(crate) fn open_page_for_test(cx: &App) -> Option<usize> {
    lumi_shell::help_window::open_page(cx)
}

/// 열려 있는 도움말 창(UI 시험이 창 안 요소를 찾을 때).
#[cfg(test)]
pub(crate) fn window_for_test(cx: &App) -> Option<AnyWindowHandle> {
    lumi_shell::help_window::window_handle(cx)
}

/// 도움말 창을 닫는다(UI 시험).
#[cfg(test)]
pub(crate) fn close_for_test(cx: &mut App) {
    lumi_shell::help_window::close(cx);
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn links(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(i) = rest.find("](") {
            let after = &rest[i + 2..];
            let end = after.find(')').unwrap_or(after.len());
            out.push(after[..end].to_string());
            rest = &after[end..];
        }
        out
    }

    /// 설명서는 설치 폴더에서 읽는다(시험은 저장소 원본). 폴더가 없으면 빈 목록 + 재설치 보고 — 죽지 않는다.
    #[test]
    fn pages_come_from_resources_and_missing_folder_is_empty() {
        assert!(pages_for("ko").len() >= 30 && pages_for("ko")[0].0 == "01-start.md");
        assert!(read_pages(None).is_empty());
        let empty = tempfile::tempdir().unwrap();
        assert!(read_pages(Some(empty.path())).is_empty());
        assert!(crate::resources::missing().iter().any(|m| m == "resources\\help"));
    }

    #[test]
    fn pages_have_titles_and_links_resolve_in_both_languages() {
        assert_eq!(pages_for("ko").len(), pages_for("en").len());
        for (k, e) in pages_for("ko").iter().zip(pages_for("en")) {
            assert_eq!(k.0, e.0, "같은 파일 차례");
            for (name, text) in [k, e] {
                assert!(!lumi_shell::help_window::page_title(text).is_empty(), "{name}");
                for href in links(text) {
                    if href.ends_with(".md") || href.contains(".md#") {
                        let n = href.trim_start_matches("./").split('#').next().unwrap().to_string();
                        assert!(pages_for("ko").iter().any(|(p, _)| *p == n), "{name}: {href}");
                    }
                }
            }
        }
        assert_eq!(page_of_link("https://x"), None);
    }

    /// 앱이 여는 고정 주소는 모두 바깥 주소 관문(`safe_open::openable_url`)을 지난다.
    #[test]
    fn fixed_urls_pass_the_open_gate() {
        for url in [HOMEPAGE_URL, PRIVACY_URL, SUPPORT_URL, SPONSOR_URL] {
            assert_eq!(crate::safe_open::openable_url(url), Some(url));
        }
    }

    /// ko/en 쪽의 뼈대가 같다: 제목 단계별 개수·표 개수·코드 울타리 개수.
    #[test]
    fn ko_and_en_pages_have_the_same_structure() {
        fn shape(text: &str) -> [usize; 5] {
            let n = |f: &dyn Fn(&str) -> bool| text.lines().filter(|l| f(l)).count();
            [n(&|l| l.starts_with("# ")), n(&|l| l.starts_with("## ")), n(&|l| l.starts_with("### ")), n(&|l| l.starts_with("|---")), n(&|l| l.starts_with("```"))]
        }
        for (k, e) in pages_for("ko").iter().zip(pages_for("en")) {
            assert_eq!(shape(k.1), shape(e.1), "{}: ko/en 구조(제목 #/##/###·표·코드 블록)", k.0);
        }
    }

    /// 플러그인 쪽의 「기본 플러그인」 표 = 실제로 앱과 함께 설치되는 `resources/plugins/*.js`(파일 이름 집합이 같고,
    /// 이름·그룹은 머리 주석과 같다). 기본 플러그인을 더하거나 빼거나 이름·그룹을 바꾸면 이 시험이 도움말을 고치라고 알린다.
    #[test]
    fn scripts_page_lists_exactly_the_bundled_plugins() {
        let en_group = |g: &str| {
            include_str!("../../resources/plugins-ref/groups.txt")
                .lines()
                .filter_map(|l| l.split_once('|'))
                .find(|(k, _)| k.trim() == g)
                .map(|(_, en)| en.trim().to_string())
                .unwrap_or_else(|| panic!("groups.txt 에 영어 이름 없음: {g}"))
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/plugins");
        let mut bundled = std::collections::BTreeMap::new();
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x == "js") {
                let m = md_studio_scripts::load_manifest(&p).unwrap_or_else(|err| panic!("{}: {err}", p.display()));
                let en = (m.name_in("en").to_string(), en_group(&m.group));
                bundled.insert(p.file_name().unwrap().to_string_lossy().to_string(), ((m.name.clone(), m.group.clone()), en));
            }
        }
        assert!(bundled.len() >= 30, "기본 플러그인 {}", bundled.len());
        for (pages, section) in [(pages_for("ko"), "\n## 기본 플러그인\n"), (pages_for("en"), "\n## Built-in plugins\n")] {
            let text = pages.iter().find(|(n, _)| *n == "42-plugins.md").unwrap().1;
            let start = text.find(section).unwrap_or_else(|| panic!("{section}"));
            let rest = &text[start + section.len()..];
            let body = &rest[..rest.find("\n## ").unwrap_or(rest.len())];
            let mut listed = std::collections::BTreeMap::new();
            for line in body.lines().filter(|l| l.starts_with("| ") && l.contains(".js`")) {
                let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
                let file = cells[2].trim_matches('`').to_string();
                assert!(listed.insert(file.clone(), (cells[1].to_string(), cells[0].to_string())).is_none(), "{section}: {file} 두 번");
            }
            assert_eq!(listed.keys().collect::<Vec<_>>(), bundled.keys().collect::<Vec<_>>(), "{section}: 표의 파일 = resources/plugins");
            for (file, (name, group)) in &listed {
                // 영어 쪽은 영어 화면에 보이는 이름·그룹(`@name:en`, `groups.txt` 둘째 칸)
                let (ko, en) = &bundled[file];
                let (want_name, want_group) = if section.contains("Built-in") { en } else { ko };
                assert_eq!(name, want_name, "{section}: {file} 이름");
                assert_eq!(group, want_group, "{section}: {file} 그룹");
            }
            assert!(body.contains(&bundled.len().to_string()), "{section}: 개수 {}", bundled.len());
        }
    }

    /// 자료 묶음은 화면에서 숨겼다(`data_pack::ENABLED`): 깃발이 꺼져 있으면 플러그인 도움말에 「자료 묶음」 절·기본 묶음 표가 없어야 한다.
    /// (깃발을 켤 때는 절과 표를 다시 쓰고 기본 묶음 표 = `resources/packs` 시험을 되살린다.)
    #[test]
    fn scripts_page_has_no_data_pack_section_while_hidden() {
        assert!(!crate::ext::data_pack::ENABLED);
        for pages in [pages_for("ko"), pages_for("en")] {
            let text = pages.iter().find(|(n, _)| *n == "42-plugins.md").unwrap().1;
            for heading in ["
## 자료 묶음", "
## Data packs", "기본 자료 묶음", "Built-in data packs"] {
                assert!(!text.contains(heading), "{heading}");
            }
        }
    }

    /// 플러그인 쪽의 `sc` API 표 = 기능 이름 표 `OPS`(편집기 완성·`sc.d.ts` 와 같은 원천), 권한 범주 `PERMISSIONS`, 이벤트 `EVENTS`.
    #[test]
    fn scripts_page_covers_every_op_permission_and_event() {
        for pages in [pages_for("ko"), pages_for("en")] {
            let text = pages.iter().find(|(n, _)| *n == "43-plugin-dev.md").unwrap().1;
            // 표 첫 칸에 적힌 기능 이름
            let first_cells: std::collections::BTreeSet<String> = text
                .lines()
                .filter(|l| l.starts_with("| `"))
                .filter_map(|l| l.trim_start_matches("| `").split('`').next().map(str::to_string))
                .collect();
            for op in md_studio_scripts::OPS {
                assert!(first_cells.contains(op), "도움말 API 표에 없는 기능: {op}");
            }
            for p in md_studio_scripts::PERMISSIONS {
                assert!(text.contains(&format!("`{p}`")), "도움말에 없는 권한: {p}");
            }
            for e in md_studio_scripts::EVENTS {
                assert!(text.contains(&format!("`{e}`")), "도움말에 없는 이벤트: {e}");
            }
            let slots = md_studio_scripts::slots::MAX_SLOTS;
            assert!(text.contains(&format!("script.run_{}", slots - 1)), "명령 칸 수 {slots}");
        }
    }

    /// 쪽 파일 이름은 `NN-` 두 자리 번호(웹 `build_guide.py` 의 `\d\d-`)이고, 이름순 = 목차 순서이며 번호가 겹치지 않는다.
    /// 모든 쪽이 목차의 부(십 단위 번호)에 든다.
    #[test]
    fn page_names_are_numbered_in_order_and_grouped() {
        let names: Vec<&str> = pages_for("ko").iter().map(|(n, _)| *n).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted, "pages! 차례 = 파일 이름순");
        let nums: Vec<&str> = names.iter().map(|n| &n[..2]).collect();
        let mut dedup = nums.clone();
        dedup.dedup();
        assert_eq!(nums, dedup, "번호 겹침");
        for n in &names {
            assert!(n.as_bytes()[..2].iter().all(u8::is_ascii_digit) && n.as_bytes()[2] == b'-' && n.ends_with(".md"), "{n}");
            assert!(group_of(n).is_some(), "{n}: 부 없음");
        }
        assert_eq!(group_of(SHORTCUTS_PAGE), None);
        assert_eq!(group_of("7-x.md"), None);
        assert_eq!(group_of("70-x.md"), None);
        // 04~09 는 「따라하기」 부(시작하기 01~03 과 다르고, 그 안에서는 같다)
        assert_eq!(group_of("02-tutorials.md"), group_of("03-layout.md"));
        assert_ne!(group_of("03-layout.md"), group_of("04-tut-first.md"));
        assert_eq!(group_of("04-tut-first.md"), group_of("09-tut-recover.md"));
        assert_ne!(group_of("09-tut-recover.md"), group_of("10-documents.md"));
        // 실제 쪽 파일 = pages! 목록(빠뜨리거나 남은 파일이 없다)
        for lang in ["ko", "en"] {
            let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/help").join(lang);
            let mut files: Vec<String> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".md")).collect();
            files.sort();
            assert_eq!(files, names, "{lang}");
        }
    }

    #[test]
    fn image_only_lines_are_dropped_outside_fences() {
        // 그림 줄과 그 뒤의 겹치는 빈 줄이 빠진다
        assert_eq!(strip_image_lines("# 제목\n\n![창](img/a.png)\n\n본문\n"), "# 제목\n\n본문\n");
        // 연속한 그림 줄, 한 줄에 그림 여러 개, 앞뒤 공백
        assert_eq!(strip_image_lines("가\n\n![a](a.png)\n  ![b](b.png) ![c](c.png \"제목\")  \n\n나\n"), "가\n\n나\n");
        // 쪽 머리의 그림 줄
        assert_eq!(strip_image_lines("![a](a.png)\n\n# 제목\n"), "# 제목\n");
        // 제목 바로 밑 그림 줄: 문단 구분 빈 줄은 남는다
        assert_eq!(strip_image_lines("# 제목\n![a](a.png)\n\n본문"), "# 제목\n\n본문");
        // 문장 속 그림·링크는 그대로
        let inline = "이 단추 ![아이콘](i.png) 를 누릅니다.\n[링크](13-format.md)\n![a](a.png) 뒤에 글\n";
        assert_eq!(strip_image_lines(inline), inline);
        // 울타리 안은 그대로(``` 와 ~~~, 더 긴 울타리 안의 짧은 표시도)
        let fenced = "```md\n![a](a.png)\n\n```\n~~~~\n```\n![b](b.png)\n~~~~\n";
        assert_eq!(strip_image_lines(fenced), fenced);
        // 원래 있던 빈 줄은 건드리지 않는다, CRLF 도 받는다
        assert_eq!(strip_image_lines("가\n\n\n나\n"), "가\n\n\n나\n");
        assert_eq!(strip_image_lines("가\r\n\r\n![a](a.png)\r\n\r\n나\r\n"), "가\r\n\r\n나\r\n");
        // 설명서 쪽의 그림 줄(웹용 `img/…png`)은 F1 에서 모두 걸러지고 빈 줄이 겹치지 않는다
        for (name, text) in pages_for("ko").iter().chain(pages_for("en")) {
            let s = strip_image_lines(text);
            assert!(!s.contains("](img/"), "{name}: 걸러지지 않은 그림 줄");
            assert!(!s.contains("


"), "{name}: 겹친 빈 줄");
            if !text.contains("](img/") {
                assert_eq!(s, *text, "{name}");
            }
        }
    }

    #[test]
    fn context_tables_point_to_pages_and_cover_dialogs() {
        for (_, p) in DIALOG_PAGES.iter().chain(CONTEXT_PAGES) {
            assert!(pages_for("ko").iter().any(|(n, _)| n == p), "{p}");
        }
        let stack = |v: &[&[&str]]| v.iter().map(|s| s.iter().map(|x| x.to_string()).collect()).collect::<Vec<Vec<String>>>();
        assert_eq!(page_for_stack(&stack(&[&["Workbench"], &["HelpTemplates"], &["Input"]]), DIALOG_PAGES), Some("18-templates.md"));
        assert_eq!(page_for_stack(&stack(&[&["Workbench"], &["MdExplorer"]]), CONTEXT_PAGES), Some("23-explorer.md"));
        assert_eq!(page_for_stack(&stack(&[&["Workbench"]]), CONTEXT_PAGES), None);
        // 앱 소스의 모든 `"Help…"` 문맥이 표에 있다
        let mut dirs = vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let mut rest = text.as_str();
                while let Some(i) = rest.find("\"Help") {
                    let after = &rest[i + 1..];
                    let end = after.find('"').unwrap_or(0);
                    let name = &after[..end];
                    if name.len() > 4 && name.chars().all(|c| c.is_ascii_alphanumeric()) {
                        assert!(DIALOG_PAGES.iter().any(|(n, _)| *n == name), "{}: {name}", p.display());
                    }
                    rest = &after[end.max(1)..];
                }
            }
        }
    }
}

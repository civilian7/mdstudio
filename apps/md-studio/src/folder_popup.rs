//! 탐색기 뿌리 폴더 고르기(원본 `LumiMD.ExplorerFolderPopup`): OS 폴더 대화상자 대신 **폴더만 보이는 큰 목록**을 앱 안에서 연다.
//!
//! 원본이 OS 대화상자(`SCSelectDirectory`)를 쓰지 않은 까닭 그대로: 한 겹씩 확인을 누르는 흐름은 **형제 폴더를 둘러보는 일**에
//! 맞지 않는다. 여기는 지금 폴더의 하위 폴더 목록 + 위 경로 조각(누르면 그 폴더로)을 보이고, 사이드바 폭과 상관없이 제 크기로 연다.
//!
//! - 처음 자리: 고른 뿌리의 **부모**(형제가 보이게), 그 뿌리가 골라진 채. 뿌리가 없으면 문서 폴더·홈.
//! - 키: ↑↓ 고르기, → 또는 두 번 누르기 = 들어가기, ← / Backspace = 위로, **Enter = 고른 폴더를 뿌리로**(고른 것이 없으면 지금 폴더).
//! - Windows 에서 맨 위(드라이브 위)는 드라이브 목록.
//! - 숨김 폴더(`.`으로 시작·숨김 속성)는 빼고, 읽지 못하는 폴더는 빈 목록 + 까닭.
//! - 고르면 탐색기의 **고른 뿌리를 바꾼다**(고른 뿌리가 없으면 더한다) — 원본 「루트를 고른다」.

use std::path::{Path, PathBuf};

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{ActiveTheme as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth};

/// 목록 줄 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub name: String,
    pub path: PathBuf,
}

/// 폴더의 하위 폴더(이름 차례, 대소문자 무시). `None` 이면 드라이브 목록(Windows) 또는 `/`.
pub(crate) fn list_dirs(dir: Option<&Path>) -> Result<Vec<Entry>, String> {
    let Some(dir) = dir else { return Ok(roots()) };
    let mut out: Vec<Entry> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| !hidden(&e.path()))
        .map(|e| Entry { name: e.file_name().to_string_lossy().into_owned(), path: e.path() })
        .collect();
    out.sort_by_key(|e| e.name.to_lowercase());
    Ok(out)
}

fn hidden(p: &Path) -> bool {
    if p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        const HIDDEN: u32 = 0x2;
        const SYSTEM: u32 = 0x4;
        if std::fs::metadata(p).is_ok_and(|m| m.file_attributes() & (HIDDEN | SYSTEM) != 0) {
            return true;
        }
    }
    false
}

fn roots() -> Vec<Entry> {
    #[cfg(windows)]
    {
        (b'A'..=b'Z')
            .map(|c| format!("{}:\\", c as char))
            .filter(|d| Path::new(d).is_dir())
            .map(|d| Entry { name: d.clone(), path: PathBuf::from(d) })
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![Entry { name: "/".into(), path: PathBuf::from("/") }]
    }
}

/// 위 경로 조각: (보일 이름, 그 폴더). 맨 앞은 「드라이브」(`None`) 자리.
pub(crate) fn crumbs(dir: Option<&Path>) -> Vec<(String, Option<PathBuf>)> {
    let mut out = vec![(String::new(), None)];
    if let Some(dir) = dir {
        let mut chain: Vec<&Path> = dir.ancestors().collect();
        chain.reverse();
        for p in chain {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
            out.push((name, Some(p.to_path_buf())));
        }
    }
    out
}

pub(crate) struct FolderPopup {
    dir: Option<PathBuf>,
    entries: Vec<Entry>,
    selected: Option<usize>,
    error: Option<String>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    on_pick: std::rc::Rc<dyn Fn(PathBuf, &mut App)>,
}

impl FolderPopup {
    fn go(&mut self, dir: Option<PathBuf>, select: Option<&Path>, cx: &mut Context<Self>) {
        match list_dirs(dir.as_deref()) {
            Ok(e) => {
                self.entries = e;
                self.error = None;
            }
            Err(e) => {
                self.entries.clear();
                self.error = Some(t!("folderpick.read_failed", message = e));
            }
        }
        self.selected = select.and_then(|s| self.entries.iter().position(|e| e.path == s)).or((!self.entries.is_empty()).then_some(0));
        if let Some(i) = self.selected {
            self.scroll.scroll_to_item(i);
        }
        self.dir = dir;
        cx.notify();
    }

    fn up(&mut self, cx: &mut Context<Self>) {
        let from = self.dir.clone();
        let parent = from.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        self.go(parent, from.as_deref(), cx);
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        if let Some(e) = self.selected.and_then(|i| self.entries.get(i)).cloned() {
            self.go(Some(e.path), None, cx);
        }
    }

    /// 고를 폴더: 고른 줄, 없으면 지금 폴더.
    pub(crate) fn choice(&self) -> Option<PathBuf> {
        self.selected.and_then(|i| self.entries.get(i)).map(|e| e.path.clone()).or_else(|| self.dir.clone())
    }

    fn step(&mut self, d: isize, cx: &mut Context<Self>) {
        if self.entries.is_empty() {
            return;
        }
        let i = self.selected.map_or(0, |i| (i as isize + d).clamp(0, self.entries.len() as isize - 1) as usize);
        self.selected = Some(i);
        self.scroll.scroll_to_item(i);
        cx.notify();
    }
}

impl Render for FolderPopup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (fg, muted, sel, hover, border) = (theme.foreground, theme.muted_foreground, theme.list_active, theme.list_hover, theme.border);
        let row_h = lumi_theme::layout::row_h(cx);
        let crumbs = crumbs(self.dir.as_deref()).into_iter().enumerate().map(|(i, (name, path))| {
            let label = if i == 0 { t!("folderpick.drives") } else { name };
            div()
                .id(("md-fp-crumb", i))
                .px_1()
                .cursor_pointer()
                .text_color(muted)
                .hover(|s| s.text_color(fg))
                .child(if i == 0 { label } else { format!("› {label}") })
                .on_click(cx.listener(move |this, _, _, cx| this.go(path.clone(), None, cx)))
        });
        let rows = self.entries.iter().enumerate().map(|(i, e)| {
            let on = self.selected == Some(i);
            h_flex()
                .id(("md-fp-row", i))
                .h(row_h)
                .px_2()
                .w_full()
                .cursor_pointer()
                .when(on, |d| d.bg(sel))
                .when(!on, |d| d.hover(move |s| s.bg(hover)))
                .child(div().truncate().text_color(fg).child(e.name.clone()))
                .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                    this.selected = Some(i);
                    if ev.click_count() >= 2 {
                        this.enter(cx);
                    }
                    cx.notify();
                }))
        });
        v_flex()
            .gap_1()
            .child(h_flex().flex_wrap().gap_0p5().child(div().text_color(muted).child(t!("folderpick.where"))).children(crumbs))
            .child(
                div()
                    .id("md-fp-list")
                    .track_focus(&self.focus)
                    .key_context("MdFolderPopup")
                    .h(px(360.))
                    .border_1()
                    .border_color(border)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .vertical_scrollbar(&self.scroll)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        match ev.keystroke.key.as_str() {
                            "up" => this.step(-1, cx),
                            "down" => this.step(1, cx),
                            "right" => this.enter(cx),
                            "left" | "backspace" => this.up(cx),
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .children(rows)
                    .when_some(self.error.clone(), |d, e| d.child(div().p_2().text_color(muted).child(e)))
                    .when(self.entries.is_empty() && self.error.is_none(), |d| d.child(div().p_2().text_color(muted).child(t!("folderpick.empty")))),
            )
            .child(div().text_color(muted).text_size(lumi_theme::small_font_size(cx)).child(t!("folderpick.hint")))
    }
}

/// 연다. `current` = 지금 뿌리(그 부모에서, 그것이 골라진 채 연다). 고르면 `on_pick(폴더)`.
pub(crate) fn open(current: Option<PathBuf>, on_pick: impl Fn(PathBuf, &mut App) + 'static, window: &mut Window, cx: &mut App) -> Entity<FolderPopup> {
    let start = current.as_deref().filter(|p| p.is_dir()).map(Path::to_path_buf);
    let view = cx.new(|cx| {
        let mut v = FolderPopup {
            dir: None,
            entries: Vec::new(),
            selected: None,
            error: None,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            on_pick: std::rc::Rc::new(on_pick),
        };
        let parent = start.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        match (&start, parent) {
            (Some(s), Some(p)) => v.go(Some(p), Some(s), cx),
            (Some(s), None) => v.go(None, Some(s), cx),
            (None, _) => v.go(dirs_home(), None, cx),
        }
        v
    });
    let focus = view.read(cx).focus.clone();
    let weak = view.downgrade();
    let form = dialog_kit::form_dialog("HelpFiles", || t!("folderpick.title").into())
        .width(DialogWidth::M)
        .outside_closes(true)
        .initial_focus(focus)
        .on_submit(move |_, cx| {
            let Some(v) = weak.upgrade() else { return true };
            let (choice, pick) = {
                let v = v.read(cx);
                (v.choice(), v.on_pick.clone())
            };
            if let Some(p) = choice {
                pick(p, cx);
            }
            true
        });
    let submit = form.submitter();
    let shown = view.clone();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(shown.clone())
                .child(dialog_kit::button_row(cx).ok(submit.button("md-fp-ok", t!("common.ok"))).cancel(dialog_kit::cancel_button("md-fp-cancel"))),
        )
    });
    view
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).filter(|p| p.is_dir())
}

#[cfg(test)]
impl FolderPopup {
    pub(crate) fn test_dir(&self) -> Option<PathBuf> {
        self.dir.clone()
    }
    pub(crate) fn test_names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }
    pub(crate) fn test_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "right" => self.enter(cx),
            _ => self.up(cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn lists_only_visible_folders_sorted() {
        let t = tempfile::tempdir().unwrap();
        for d in ["b", "A", ".git", "c"] {
            std::fs::create_dir(t.path().join(d)).unwrap();
        }
        std::fs::write(t.path().join("file.md"), "x").unwrap();
        let names: Vec<String> = list_dirs(Some(t.path())).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, vec!["A", "b", "c"]);
        assert!(list_dirs(Some(&t.path().join("없음"))).is_err());
    }

    #[test]
    fn crumbs_walk_from_the_top() {
        let c = crumbs(Some(Path::new(if cfg!(windows) { "C:\\a\\b" } else { "/a/b" })));
        assert_eq!(c[0].1, None);
        assert_eq!(c.last().unwrap().0, "b");
        assert_eq!(crumbs(None).len(), 1);
    }
}

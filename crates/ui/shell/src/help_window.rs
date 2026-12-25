//! 공용 도움말 창: 앱이 쪽(Markdown)만 넘기면 **별도 창**으로 띄운다(2026-11-13 사용자: 여러 앱이 같이 쓰는 구조,
//! 캡션바는 시스템 것 대신 주 창과 같은 사용자 정의).
//!
//! - 왼쪽: 찾기 칸 + 쪽 목록(찾으면 일치한 쪽·줄 목록). 오른쪽: 포크 `TextView`(Markdown). 웹뷰 없음.
//! - 캡션바: 포크 `TitleBar`(주 창과 같은 높이·창 단추·끌기), 포커스가 없으면 주 창처럼 흐리게([`crate::workbench::caption_colors`]).
//! - 창은 하나만 둔다 — 다시 부르면 그 창을 앞으로 가져와 책과 쪽을 바꾼다. Esc = 닫기(찾기 칸에 글이 있으면 그 칸이 먼저 지운다).
//! - 쪽 안 링크: 쪽 이름(`NN-이름.md`, `./`·`#앵커` 허용) = 그 쪽으로, 앱이 건 스킴([`register_link_scheme`]) = 앱 처리기로,
//!   `http(s)` = 바깥 브라우저, 그 밖은 열지 않는다.
//!
//! 앱이 할 일: 쪽을 모아 [`HelpBook`]을 만들고 [`open`]을 부른다. F1 문맥 → 쪽 고르기는 앱 몫이다([`page_for_stack`]이 돕는다).

use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{
    ActiveTheme as _, TitleBar, h_flex,
    input::{InputEvent, InputState},
    text::{TextView, TextViewState},
    v_flex,
};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_theme::layout::IconSize;

/// 도움말 한 쪽.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelpPage {
    /// 링크가 가리키는 이름(`14-editing.md` …).
    pub name: String,
    /// 쪽 목록에 보이는 제목.
    pub title: String,
    /// Markdown 글.
    pub text: String,
    /// 목차의 부(部) 이름(선택). 있으면 목차에서 부가 바뀌는 첫 쪽 위에 부 머리글 한 줄이 나온다.
    /// 없으면(기본) 머리글 없이 평면 목록 — 부를 쓰지 않는 앱은 그대로다.
    pub group: Option<String>,
}

impl HelpPage {
    /// 제목을 글의 첫 `# ` 줄에서 뽑는다.
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        Self { name: name.into(), title: page_title(&text).to_string(), text, group: None }
    }

    /// 목차의 부 이름을 붙인다.
    pub fn with_group(mut self, group: impl Into<String>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// 목차에서 쪽 `i` 위에 놓을 부 머리글: 그 쪽에 부가 있고 앞 쪽과 부가 다를 때만.
pub fn group_heading(pages: &[HelpPage], i: usize) -> Option<&str> {
    let g = pages.get(i)?.group.as_deref()?;
    let prev = i.checked_sub(1).and_then(|j| pages[j].group.as_deref());
    (prev != Some(g)).then_some(g)
}

/// 도움말 책: 창 제목 + 쪽들.
#[derive(Clone, Debug)]
pub struct HelpBook {
    /// 캡션바·작업 표시줄에 보이는 제목(「사용 설명서」 …).
    pub title: SharedString,
    /// 창의 키 문맥(F1 문맥 도움말이 이 창을 알아보게).
    pub key_context: &'static str,
    pub pages: Vec<HelpPage>,
}

impl HelpBook {
    /// 링크 → 쪽 번호. `./14-editing.md#앵커` 꼴도 받는다.
    pub fn page_of_link(&self, href: &str) -> Option<usize> {
        let name = link_page_name(href);
        self.pages.iter().position(|p| p.name == name)
    }
}

/// 링크에서 쪽 이름만(`./`·`#앵커` 뗌).
pub fn link_page_name(href: &str) -> &str {
    let h = href.trim().trim_start_matches("./");
    h.split('#').next().unwrap_or(h)
}

/// 앱이 받는 링크 스킴(예: MDStudio 의 `mdstudio-tutorial:`)과 처리기. 앱이 [`register_link_scheme`] 으로 건다.
/// 도움말 창은 이 스킴의 링크만 그 처리기로 넘기고(스킴 뒤 글자만), 무엇을 받아들일지는 앱이 정한다.
type AppLinkHandler = std::rc::Rc<dyn Fn(&str, &mut App)>;

#[derive(Default)]
struct AppLinkSchemes(Vec<(&'static str, AppLinkHandler)>);
impl Global for AppLinkSchemes {}

/// 도움말 쪽 링크 중 `scheme`(끝 `:` 포함, 예: `"mdstudio-tutorial:"`)으로 시작하는 것을 `handler` 로 넘긴다.
/// 처리기는 스킴 뒤 글자(앞뒤 공백 뗌)만 받는다 — 경로·명령으로 해석하지 말고 앱이 아는 이름인지만 볼 것(docs/93).
/// 같은 스킴을 다시 걸면 바꾼다.
pub fn register_link_scheme(scheme: &'static str, handler: impl Fn(&str, &mut App) + 'static, cx: &mut App) {
    let list = &mut cx.default_global::<AppLinkSchemes>().0;
    list.retain(|(s, _)| !s.eq_ignore_ascii_case(scheme));
    list.push((scheme, std::rc::Rc::new(handler)));
}

/// 링크가 `scheme` 으로 시작하면(대소문자 무시) 스킴 뒤 글자. 비었거나 공백·제어 문자가 들면 `None`.
pub fn app_link_rest<'a>(href: &'a str, scheme: &str) -> Option<&'a str> {
    let h = href.trim();
    let head = h.get(..scheme.len())?;
    let rest = &h[scheme.len()..];
    (head.eq_ignore_ascii_case(scheme) && !rest.is_empty() && !rest.chars().any(|c| c.is_control() || c.is_whitespace())).then_some(rest)
}

/// 링크를 앱이 건 스킴의 처리기로 넘긴다(도움말 창의 링크 누르기와 같은 길 — 시험도 쓴다). 넘겼으면 `true`.
pub fn route_app_link(href: &str, cx: &mut App) -> bool {
    let Some(found) = cx.try_global::<AppLinkSchemes>().and_then(|s| s.0.iter().find_map(|(scheme, h)| app_link_rest(href, scheme).map(|rest| (rest.to_string(), h.clone())))) else {
        return false;
    };
    (found.1)(&found.0, cx);
    true
}

/// 바깥 브라우저로 열어도 되는 주소인가(`http(s)`, 공백·제어 문자 없음).
pub fn is_external_link(href: &str) -> bool {
    let h = href.trim();
    let lower = h.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://")) && !h.chars().any(|c| c.is_control() || c.is_whitespace())
}

/// 쪽 제목: 첫 `# ` 줄.
pub fn page_title(text: &str) -> &str {
    text.lines().find_map(|l| l.strip_prefix("# ")).map(str::trim).unwrap_or("")
}

/// 문맥 이름 더미(바깥 → 안)에서 가장 안쪽의 아는 이름의 쪽.
pub fn page_for_stack(stack: &[Vec<String>], table: &[(&str, &'static str)]) -> Option<&'static str> {
    stack.iter().rev().find_map(|names| table.iter().find(|(n, _)| names.iter().any(|x| x == n)).map(|(_, p)| *p))
}

/// 찾기: (쪽 번호, 일치한 줄들 최대 3) — 대소문자 무시, 낱말 모두 든 줄. 제목이 맞으면 줄 없이도 나온다.
pub fn search(pages: &[HelpPage], query: &str) -> Vec<(usize, Vec<String>)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (i, page) in pages.iter().enumerate() {
        let lines: Vec<String> = page
            .text
            .lines()
            .filter(|l| {
                let l = l.to_lowercase();
                words.iter().all(|w| l.contains(w))
            })
            .take(3)
            .map(|l| l.trim().trim_start_matches(['#', '-', '|', '>']).trim().chars().take(90).collect())
            .collect();
        let tl = page.title.to_lowercase();
        if !lines.is_empty() || words.iter().all(|w| tl.contains(w)) {
            out.push((i, lines));
        }
    }
    out
}

/// 도움말 창의 뷰.
pub struct HelpView {
    book: HelpBook,
    page: usize,
    doc: Entity<TextViewState>,
    query: Entity<InputState>,
    toc_scroll: ScrollHandle,
    _sub: Subscription,
}

impl HelpView {
    fn new(book: HelpBook, page: usize, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page = page.min(book.pages.len().saturating_sub(1));
        let text = book.pages.get(page).map(|p| p.text.clone()).unwrap_or_default();
        let doc = cx.new(|cx| TextViewState::markdown(&text, cx));
        let query = crate::search_input_state(t!("shell.help.search"), window, cx);
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        crate::relocalize::track_placeholder(&query, "shell.help.search", window, cx);
        let sub = cx.subscribe(&query, |_: &mut Self, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        Self { book, page, doc, query, toc_scroll: ScrollHandle::new(), _sub: sub }
    }

    /// 보이는 쪽 번호.
    pub fn page(&self) -> usize {
        self.page
    }

    fn show(&mut self, page: usize, cx: &mut Context<Self>) {
        if page < self.book.pages.len() && page != self.page {
            self.page = page;
            self.reload(cx);
        }
    }

    /// 책을 바꾼다(다시 열 때 — 지금 키맵으로 만든 쪽처럼 내용이 달라졌을 수 있다).
    fn set_book(&mut self, book: HelpBook, page: usize, cx: &mut Context<Self>) {
        self.page = page.min(book.pages.len().saturating_sub(1));
        self.book = book;
        self.reload(cx);
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let text = self.book.pages.get(self.page).map(|p| p.text.clone()).unwrap_or_default();
        self.doc.update(cx, |d, cx| d.set_text(&text, cx));
        cx.notify();
    }
}

/// 열려 있는 도움말 창(하나만).
#[derive(Default)]
struct HelpWindow(Option<(AnyWindowHandle, WeakEntity<HelpView>)>);
impl Global for HelpWindow {}

/// 도움말 창을 연다. 이미 열려 있으면 그 창을 앞으로 가져와 책과 쪽을 바꾼다.
pub fn open(book: HelpBook, page: usize, cx: &mut App) {
    if let Some((handle, view)) = cx.default_global::<HelpWindow>().0.clone()
        && let Some(view) = view.upgrade()
    {
        let title = book.title.clone();
        view.update(cx, |v, cx| v.set_book(book, page, cx));
        let _ = handle.update(cx, |_, window, _| {
            window.set_window_title(&title);
            window.activate_window();
        });
        return;
    }
    let bounds = Bounds::centered(None, size(px(1040.), px(780.)), cx);
    // 캡션바는 직접 그린다(포크 `TitleBar`) — 제목은 작업 표시줄·창 전환 목록에 쓰인다
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some(book.title.clone()), ..TitleBar::title_bar_options() }),
        window_min_size: Some(size(px(520.), px(360.))),
        focus: true,
        show: true,
        ..TitleBar::window_options()
    };
    match gpui_kit::open_window(options, cx, move |window, cx| cx.new(|cx| HelpView::new(book, page, window, cx))) {
        Ok((handle, view)) => cx.set_global(HelpWindow(Some((handle, view.downgrade())))),
        Err(e) => log::warn!("도움말 창을 열지 못했다: {e}"),
    }
}

/// 열려 있는 도움말 창이 보이는 쪽(없으면 `None`).
pub fn open_page(cx: &App) -> Option<usize> {
    cx.try_global::<HelpWindow>().and_then(|w| w.0.as_ref()).and_then(|(_, v)| v.upgrade()).map(|v| v.read(cx).page)
}

/// 열려 있는 도움말 창의 손잡이(없으면 `None`, 시험이 창 안 요소를 찾을 때).
pub fn window_handle(cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<HelpWindow>().and_then(|w| w.0.as_ref()).filter(|(_, v)| v.upgrade().is_some()).map(|(h, _)| *h)
}

/// 도움말 창을 닫는다(열려 있지 않으면 아무 일도 없다).
pub fn close(cx: &mut App) {
    if let Some((handle, _)) = cx.default_global::<HelpWindow>().0.take() {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

impl Render for HelpView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let small = lumi_theme::small_font_size(cx);
        let weak = cx.weak_entity();
        let q = self.query.read(cx).value().to_string();
        // `indent`: 부 머리글 아래 쪽은 한 단 들여 쓴다(머리글과 같은 줄에 서지 않게, 2026-11-20 사용자 지적)
        let item = |id: (&'static str, usize), i: usize, title: String, lines: Vec<String>, on: bool, indent: bool| {
            let w = weak.clone();
            v_flex()
                .id(id)
                .w_full()
                .px_2()
                .when(indent, |d| d.pl_5())
                .py_1()
                .rounded(theme.radius)
                .cursor_pointer()
                .when(on, |d| d.bg(theme.list_active))
                .hover(|d| d.bg(theme.list_hover))
                // 쪽(노드) 아이콘 — 부 머리글은 폴더 아이콘(2026-11-20 사용자 지시)
                .child(
                    h_flex()
                        .gap_1p5()
                        .min_w_0()
                        .child(crate::chrome::icon(Lucide::FileText, IconSize::Small, cx).flex_none().text_color(theme.muted_foreground))
                        .child(div().min_w_0().truncate().child(title)),
                )
                .children(lines.into_iter().map(|l| div().text_size(small).text_color(theme.muted_foreground).truncate().child(l)))
                .on_click(move |_, _, cx| {
                    let _ = w.update(cx, |v, cx| v.show(i, cx));
                })
        };
        let list: Vec<AnyElement> = if q.trim().is_empty() {
            let mut list = Vec::new();
            for (i, p) in self.book.pages.iter().enumerate() {
                // 부 머리글(쪽에 부가 있을 때만 — 기본은 평면 목록)
                if let Some(g) = group_heading(&self.book.pages, i) {
                    list.push(
                        h_flex()
                            .id(("help-group", i))
                            .debug_selector(move || format!("help-group-{i}"))
                            .gap_1p5()
                            .px_2()
                            .pt(if i == 0 { px(0.) } else { px(8.) })
                            .text_size(small)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(theme.muted_foreground)
                            .child(crate::chrome::icon(Lucide::FolderOpen, IconSize::Small, cx).flex_none())
                            .child(g.to_string())
                            .into_any_element(),
                    );
                }
                list.push(item(("help-page", i), i, p.title.clone(), Vec::new(), i == self.page, p.group.is_some()).debug_selector(move || format!("help-page-{i}")).into_any_element());
            }
            list
        } else {
            let hits = search(&self.book.pages, &q);
            if hits.is_empty() {
                vec![div().p_2().text_color(theme.muted_foreground).child(t!("shell.help.no_match")).into_any_element()]
            } else {
                hits.into_iter().map(|(i, lines)| item(("help-hit", i), i, self.book.pages[i].title.clone(), lines, i == self.page, false).into_any_element()).collect()
            }
        };
        let toc = v_flex()
            .w(lumi_theme::layout::search_w(cx))
            .flex_none()
            .h_full()
            .gap_1()
            .child(crate::SearchInput::new("help-search", &self.query))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(div().id("help-toc").size_full().overflow_y_scroll().track_scroll(&self.toc_scroll).child(v_flex().gap_1().children(list)))
                    .vertical_scrollbar(&self.toc_scroll),
            );
        let link = weak.clone();
        let body = TextView::new(&self.doc).scrollable(true).selectable(true).on_link_click(move |url, _, window, cx| {
            let url = url.to_string();
            let w = link.clone();
            window.defer(cx, move |_, cx| {
                let page = w.read_with(cx, |v, _| v.book.page_of_link(&url)).ok().flatten();
                if let Some(p) = page {
                    let _ = w.update(cx, |v, cx| v.show(p, cx));
                } else if route_app_link(&url, cx) {
                    // 앱이 건 스킴(연습 파일 열기 …) — 앱 처리기가 맡았다
                } else if is_external_link(&url) {
                    cx.open_url(url.trim());
                }
            });
        });
        // 캡션바: 주 창과 같은 `TitleBar`(창 단추·끌기·두 번 누르기), 포커스가 없으면 흐리게
        let caption = crate::workbench::window_caption(self.book.title.clone(), gpui_kit::assets::IconName::BookOpen, window, cx);
        let content = h_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .p_3()
            .gap_3()
            .items_start()
            .child(toc)
            .child(div().id("help-body").flex_1().min_w_0().h_full().px_3().border_l_1().border_color(theme.border).child(body));
        v_flex()
            .id("help-window")
            .key_context(self.book.key_context)
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_key_down(|ev: &KeyDownEvent, window, _| {
                if ev.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .child(caption)
            .child(content)
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn book() -> HelpBook {
        HelpBook {
            title: "설명서".into(),
            key_context: "HelpManual",
            pages: vec![HelpPage::new("01-start.md", "# 시작하기\n새 문서는 Ctrl+N\n"), HelpPage::new("13-format.md", "# 서식\n주간 보고 틀\n")],
        }
    }

    #[test]
    fn search_finds_lines_and_titles() {
        let b = book();
        assert_eq!(b.pages[0].title, "시작하기");
        assert!(search(&b.pages, "").is_empty());
        assert_eq!(search(&b.pages, "ctrl+n"), vec![(0, vec!["새 문서는 Ctrl+N".to_string()])]);
        assert_eq!(search(&b.pages, "서식").len(), 1);
        assert!(search(&b.pages, "없는말").is_empty());
    }

    #[test]
    fn links_resolve_to_pages_or_the_browser() {
        let b = book();
        assert_eq!(b.page_of_link("./13-format.md#표"), Some(1));
        assert_eq!(b.page_of_link("https://x"), None);
        assert!(is_external_link("https://example.com/a"));
        assert!(!is_external_link("file:///c:/x"));
        assert!(!is_external_link("https://a b"));
    }

    #[test]
    fn app_link_schemes_take_only_their_own_prefix() {
        assert_eq!(app_link_rest("mdstudio-tutorial:05-tut-report", "mdstudio-tutorial:"), Some("05-tut-report"));
        assert_eq!(app_link_rest("  MDStudio-Tutorial:x ", "mdstudio-tutorial:"), Some("x"));
        assert_eq!(app_link_rest("mdstudio-tutorial:", "mdstudio-tutorial:"), None, "빈 이름");
        assert_eq!(app_link_rest("mdstudio-tutorial:a b", "mdstudio-tutorial:"), None, "공백");
        assert_eq!(app_link_rest("mdstudio-tutorial:a\u{7}b", "mdstudio-tutorial:"), None, "제어 문자");
        assert_eq!(app_link_rest("https://x", "mdstudio-tutorial:"), None);
        assert_eq!(app_link_rest("md", "mdstudio-tutorial:"), None, "짧은 글");
    }

    #[test]
    fn group_headings_only_where_the_group_changes() {
        let b = book();
        assert_eq!(group_heading(&b.pages, 0), None, "부 없음 = 머리글 없음(기본)");
        let pages = vec![
            HelpPage::new("01-start.md", "# a").with_group("시작하기"),
            HelpPage::new("03-layout.md", "# b").with_group("시작하기"),
            HelpPage::new("10-documents.md", "# c").with_group("문서 쓰기"),
            HelpPage::new("shortcuts", "# d"),
        ];
        let heads: Vec<_> = (0..pages.len()).map(|i| group_heading(&pages, i)).collect();
        assert_eq!(heads, vec![Some("시작하기"), None, Some("문서 쓰기"), None]);
        assert_eq!(group_heading(&pages, 9), None);
    }

    #[test]
    fn the_innermost_known_context_picks_the_page() {
        let stack: Vec<Vec<String>> = vec![vec!["Workbench".into()], vec!["HelpTemplates".into()], vec!["Input".into()]];
        assert_eq!(page_for_stack(&stack, &[("HelpTemplates", "18-templates.md")]), Some("18-templates.md"));
        assert_eq!(page_for_stack(&stack, &[("Other", "x.md")]), None);
    }
}

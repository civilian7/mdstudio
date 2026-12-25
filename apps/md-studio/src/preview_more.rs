//! 미리보기 잔여(묶음 N):
//! - 끌어오기 `![[문서]]`·`![[문서#제목]]`(원본 `LumiMD.Embed`) — 문서 폴더 안 마크다운만, 깊이 4·돌기 끊기.
//!   펼치기는 미리보기 파서(배경 스레드)가 하고, 파일은 쓴 시각·크기가 같으면 기억에서 읽는다. 대상 파일을 바깥에서 고치면
//!   이 문서가 다시 파싱될 때(타자·설정 바꿈) 새 글이 보인다.
//! - 문서 위 속성(앞맺음) 표시 끄기(원본 「문서 위 속성 표시」) — 블록 차례가 어긋나지 않게 블록은 두고 빈 칸으로 그린다.
//! - 표 아래 도구(원본 `LiveTable` 몫을 미리보기 쪽으로): 열로 정렬(원문을 다시 씀, 실행 취소 한 번)·탭 글 복사·표 편집 창.
//! - 미리보기 안 링크 누르기(`[..](다른.md)`·위키링크 `[[…]]`·그림·`#앵커`)는 편집기 Ctrl+클릭과 같은 길(`nav_links::follow_in`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::text::{FrontmatterPlugin, MarkdownNode, MarkdownParseContext, MarkdownPlugin, TableData, markdown_ast as mdast};
use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{ActiveTheme as _, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_preview::embed::{self, Problem};

use crate::preview::Preview;
use crate::preview_ext::Ctx;
use lumi_theme::TextRoleExt as _;

/// 미리보기 설정 중 파서·그리개가 읽는 것(배경 파서 스레드도 읽으므로 원자 값).
static SHOW_PROPS: AtomicBool = AtomicBool::new(true);
static EMBEDS: AtomicBool = AtomicBool::new(true);

/// 설정을 원자 값에 옮긴다(시작·설정 바꿈).
pub(crate) fn load_flags(cx: &App) {
    let p = crate::look_prefs::preview(cx);
    SHOW_PROPS.store(p.show_properties, Ordering::Relaxed);
    EMBEDS.store(p.embeds, Ordering::Relaxed);
}

/// 설정을 바꾼 뒤 열린 미리보기를 모두 다시 그린다(파서 설정이 같아도 글을 다시 넣어 다시 파싱한다).
pub(crate) fn refresh_all(cx: &mut App) {
    load_flags(cx);
    let Some(area) = crate::area::AreaHandle::get(cx) else { return };
    let previews: Vec<Entity<Preview>> = area.read(cx).tabs().iter().map(|t| t.read(cx).preview_entity().clone()).collect();
    for p in previews {
        p.update(cx, |p, cx| p.reload(cx));
    }
}

// ── 문서 위 속성 ────────────────────────────────────────────────────────────

/// 포크 `FrontmatterPlugin` 을 감싸 설정이 끄면 빈 칸으로 그린다(이름이 같아 그 그리개 자리를 쓴다).
pub(crate) struct Props(FrontmatterPlugin);

impl Props {
    pub(crate) fn new() -> Self {
        Self(FrontmatterPlugin::new())
    }
}

impl MarkdownPlugin for Props {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        self.0.name()
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        self.0.parse(node, cx)
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if SHOW_PROPS.load(Ordering::Relaxed) { self.0.render(node, window, cx).into_any_element() } else { div().into_any_element() }
    }
}

// ── 끌어오기 ────────────────────────────────────────────────────────────────

/// 읽은 파일 기억: 경로 → (쓴 시각, 크기, 글). 넘치면 비운다.
static FILES: Mutex<Option<HashMap<PathBuf, (Option<SystemTime>, u64, Arc<String>)>>> = Mutex::new(None);
const FILES_MAX: usize = 256;

fn read_cached(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok().filter(|m| m.is_file())?;
    let stamp = (meta.modified().ok(), meta.len());
    {
        let guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((m, l, text)) = guard.as_ref().and_then(|g| g.get(path)) {
            if (*m, *l) == stamp {
                return Some(text.to_string());
            }
        }
    }
    let text = Arc::new(embed::read_file(path)?);
    let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if map.len() >= FILES_MAX {
        map.clear();
    }
    map.insert(path.to_path_buf(), (stamp.0, stamp.1, text.clone()));
    Some(text.to_string())
}

/// 못 끌어온 까닭 문구.
pub(crate) fn problem_text(p: &Problem) -> String {
    match p {
        Problem::NoFolder => t!("prv.embed.no_folder"),
        Problem::Outside(n) => t!("prv.embed.outside", name = n.clone()),
        Problem::NotFound(n) => t!("prv.embed.not_found", name = n.clone()),
        Problem::NoAnchor(n) => t!("prv.embed.no_anchor", name = n.clone()),
        Problem::Cycle(n) => t!("prv.embed.cycle", name = n.clone()),
        Problem::TooDeep(n) => t!("prv.embed.too_deep", name = n.clone()),
        Problem::TooMany => t!("prv.embed.too_many"),
    }
}

#[derive(Clone)]
struct EmbedData {
    target: String,
    body: Result<String, String>,
    start: usize,
}

pub(crate) struct Embed(pub(crate) Arc<Ctx>);

impl MarkdownPlugin for Embed {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-embed"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        if !EMBEDS.load(Ordering::Relaxed) {
            return None;
        }
        let mdast::Node::Paragraph(_) = node else { return None };
        let source = cx.node_source(node)?;
        let target = embed::embed_target(source)?.to_string();
        let dir = self.0.dir.read().unwrap_or_else(|e| e.into_inner()).clone();
        let body = match dir {
            None => Err(problem_text(&Problem::NoFolder)),
            Some(d) => embed::expand(&target, &d, None, &read_cached, &problem_text).map(|e| e.markdown).map_err(|p| problem_text(&p)),
        };
        let start = node.position().map(|p| p.start.offset + cx.offset()).unwrap_or(0);
        let text = body.clone().unwrap_or_default();
        Some(MarkdownNode::new("lumi-embed", EmbedData { target, body, start }).text(text).markdown(source.to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(data) = node.data::<EmbedData>() else { return div().into_any_element() };
        let theme = cx.theme();
        let (accent, border, muted) = (theme.primary, theme.border, theme.muted_foreground);
        let ctx = self.0.clone();
        let target = data.target.clone();
        let head = h_flex()
            .id(("lumi-embed-head", data.start))
            .gap_1()
            .text_ui()
            .text_color(muted)
            .cursor_pointer()
            .child(gpui_kit::component::Icon::new(Lucide::ExternalLink).small())
            .child(data.target.clone())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                let href = format!("{}{}", md_studio_preview::links::WIKI_SCHEME, target);
                ctx.with_preview(cx, move |p, window, cx| p.follow_link(&href, window, cx));
            });
        let body = match &data.body {
            Ok(md) => crate::preview_ext::nested(&self.0, ("lumi-embed-body", data.start), md.clone(), window, cx),
            Err(m) => div().text_ui().text_color(muted).child(m.clone()).into_any_element(),
        };
        v_flex()
            .w_full()
            .my_1()
            .pl_3()
            .pr_2()
            .py_1()
            .gap_1()
            .border_l(px(3.))
            .border_color(accent.opacity(0.6))
            .border_b_1()
            .border_color(border)
            .child(head)
            .child(body)
            .into_any_element()
    }
}

// ── 표 아래 도구 ────────────────────────────────────────────────────────────

/// 표 하나의 도구 줄(정렬 ▾·복사·편집).
pub(crate) fn table_tools(ctx: &Arc<Ctx>, table: &TableData, cx: &App) -> AnyElement {
    use gpui_kit::component::ActiveTheme as _;
    use lumi_theme::layout::IconSize;
    use lumi_shell::chrome;
    let Some(span) = table.span.clone() else { return div().into_any_element() };
    let start = span.start;
    let headers = table.headers.clone();
    let sort_ctx = ctx.clone();
    // 원본 블록 단추처럼 아이콘만(이름은 툴팁) — docs/80 9절
    let sort = chrome::icon_chip(("lumi-table-sort", start), Lucide::ArrowUpDown, IconSize::Medium, cx)
        .tooltip(t!("prv.table.sort_tip"))
        .dropdown_menu(move |mut m, _, _| {
            for (col, name) in headers.iter().enumerate() {
                let name = if name.trim().is_empty() { t!("prv.table.column", n = col + 1) } else { name.trim().to_string() };
                for desc in [false, true] {
                    let ctx = sort_ctx.clone();
                    let label = if desc { t!("prv.table.desc", name = name.clone()) } else { t!("prv.table.asc", name = name.clone()) };
                    m = m.item(PopupMenuItem::new(label).on_click(move |_, _, cx| {
                        ctx.with_preview(cx, move |p, window, cx| p.sort_table(start, col, desc, window, cx));
                    }));
                }
            }
            m
        });
    let tsv = crate::preview_table::tsv(table);
    let copy = chrome::icon_chip(("lumi-table-copy", start), Lucide::Copy, IconSize::Medium, cx).tooltip(t!("prv.table.copy_tip")).on_click(
        move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(tsv.clone()));
            window.push_notification(Notification::info(t!("prv.table.copied")), cx);
        },
    );
    let edit_ctx = ctx.clone();
    let edit = chrome::icon_chip(("lumi-table-edit", start), Lucide::Pen, IconSize::Medium, cx).tooltip(t!("prv.table.edit_tip")).on_click(move |_, _, cx| {
        edit_ctx.with_preview(cx, move |p, window, cx| p.edit_table(start, window, cx));
    });
    // 원본 「표를 이미지로 복사」(preview_table.rs)
    let image = crate::preview_table::copy_image_button(table, start, cx);
    // 표 우상단에 겹쳐 뜬다(포크가 그 자리에 놓는다): 글이 비치지 않게 면과 테두리를 준다
    h_flex()
        .debug_selector(|| "md-preview-table-tools".into())
        .gap_1()
        .p_0p5()
        .rounded(cx.theme().radius)
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background)
        .child(sort)
        .child(div().debug_selector(|| "md-preview-table-copy".into()).child(copy))
        .child(image)
        .child(edit)
        .into_any_element()
}

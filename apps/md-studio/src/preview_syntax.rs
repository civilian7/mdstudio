//! 미리보기 확장 문법 그리개(docs/80 P0). 문법 판정은 툴킷 독립 `md_studio_preview::syntax_ext` 가 하고, 여기는 그리기만 한다.
//!
//! - [`InlineExt`]: 아래·위첨자 `~x~`·`^x^`(작은 글자 + 기준선), 태그 `#태그`(누를 수 없는 칩 — 원본 `.md-tag`), 블록 참조 `^id`
//!   (지우지 않고 흐리게 — 원본 `.md-block-id`), (P1) 약어(점선 밑줄 + 머무르면 풀이 툴팁 — 원본 `abbr[title]`). 형광펜 `==`·밑줄 `++` 는
//!   포크가 `<mark>`/`<u>` 짝으로 그린다(플러그인 없음). 이모지는 글자 그대로이되, 본문 글꼴로는 깨지는 것(VS16 `❤️`·ZWJ `👨‍👩‍👧`·
//!   키캡 `1️⃣`)만 이모지 글꼴로 따로 모양을 잡아 그린다(docs/98 6.5).
//! - [`BoxBlock`]: `:::` 상자. note·tip·warning·caution 은 알림 블록과 같은 색·막대, details 는 머리를 눌러 접고 펴기(처음은
//!   접힘 — HTML `<details>` 와 같다), columns 는 자식 상자(또는 빈 줄로 나뉜 덩어리)를 나란한 열로, 모르는 이름은 테두리 상자(결정 D4).
//! - [`DefList`]: 정의 목록(용어 굵게 + 뜻풀이 들여쓰기 — 원본 `.md-deflist-dt/dd`). [`HtmlDefList`] 는 HTML `<dl>` 블록을 같은 모양으로
//!   (docs/98 #33). HTML `<sub>`/`<sup>` 는 [`InlineExt`] 가 마크다운 첨자와 같게 그린다(#27).
//!
//! 상자 안 글은 다른 블록처럼 중첩 TextView 로 그리고, 할 일 상자 누르기는 상자 본문의 원문 자리를 더해 넘긴다(`base`).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownNode, MarkdownParseContext, MarkdownPlugin, markdown_ast as mdast,
};
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_preview::callout::{self, CalloutKind};
use md_studio_preview::syntax_ext::{self, ABBR, BLOCK_ID, BOX_LANG, BoxKind, DefItem, EMOJI, SUB, SUP, TAG};

use crate::preview_ext::{Ctx, nested_at};
use lumi_theme::TextRoleExt as _;

// ── 인라인: 첨자·태그·블록 참조 ──────────────────────────────────────────────

pub(crate) struct InlineExt;

#[derive(Clone, PartialEq, Eq)]
enum InlineKind {
    Sub,
    Sup,
    Tag,
    BlockId,
    /// 약어(P1): 풀이.
    Abbr(String),
    /// 이모지 글꼴로 따로 그릴 이모지(docs/98 6.5).
    Emoji,
}

/// 플랫폼 컬러 이모지 글꼴. 없으면 GPUI 가 기본 글꼴로 풀어 예전처럼 그린다.
#[cfg(target_os = "windows")]
pub(crate) const EMOJI_FONT: &str = "Segoe UI Emoji";
#[cfg(target_os = "macos")]
pub(crate) const EMOJI_FONT: &str = "Apple Color Emoji";
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(crate) const EMOJI_FONT: &str = "Noto Color Emoji";

fn text_of(nodes: &[mdast::Node]) -> String {
    nodes
        .iter()
        .map(|n| match n {
            mdast::Node::Text(t) => t.value.clone(),
            mdast::Node::InlineCode(c) => c.value.clone(),
            other => other.children().map(|c| text_of(c)).unwrap_or_default(),
        })
        .collect()
}

impl MarkdownPlugin for InlineExt {
    fn name(&self) -> &str {
        "lumi-inline-ext"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::MdxJsxTextElement(e) = node else { return None };
        let kind = match e.name.as_deref()? {
            // `sub`/`sup` = HTML 블록(표 등) 안의 태그 — 포크 `html.rs`(lumi_html_script.rs)가 이 이름으로 묻는다(docs/98 #27)
            SUB | "sub" => InlineKind::Sub,
            SUP | "sup" => InlineKind::Sup,
            TAG => InlineKind::Tag,
            BLOCK_ID => InlineKind::BlockId,
            ABBR => InlineKind::Abbr(syntax_ext::abbr_title(e).unwrap_or_default().to_string()),
            EMOJI => InlineKind::Emoji,
            _ => return None,
        };
        let text = text_of(&e.children);
        let source = cx.node_source(node).unwrap_or(&text).to_string();
        Some(MarkdownNode::new("lumi-inline-ext", (kind, text.clone())).text(text).markdown(source))
    }
    fn render_inline(&self, node: &MarkdownNode, context: &InlineRenderContext, _: &mut Window, cx: &mut App) -> Option<InlineElement> {
        let (kind, text) = node.data::<(InlineKind, String)>()?.clone();
        let f = f32::from(context.font_size());
        let color = context.text_style().color;
        // 문서 내용 글자 크기: 미리보기 본문(context.font_size) 기준 원본 CSS 비율(첨자 0.75em·태그 0.88em·블록 참조 0.82em)
        let (doc_px, doc_lh) = match kind {
            InlineKind::Sub | InlineKind::Sup => (f * 0.75, px(f * 0.75 * 1.2)),
            InlineKind::Tag => (f * 0.88, context.line_height()),
            InlineKind::BlockId => (f * 0.82, context.line_height()),
            InlineKind::Abbr(_) | InlineKind::Emoji => (f, context.line_height()),
        };
        let doc_px = px(doc_px);
        match kind {
            InlineKind::Sub | InlineKind::Sup => {
                // 작은 글자를 올리거나 내린다(원본 `.md-subscript/.md-superscript`)
                let s = f * 0.75;
                let own = (s * 1.2 - s) / 2.0 + s * 0.8;
                // 위첨자: 아래에 올린 만큼 빈 칸을 둔다 — 기준선이 요소 높이를 넘으면 포크가 잘못된 값으로 보고 보통 글자로 그린다
                // (`inline_object.rs` `baseline <= height`, 화면에서 「9m2」로 보이던 원인 2026-11-10)
                let lift = if kind == InlineKind::Sup { f * 0.35 } else { 0.0 };
                let baseline = if kind == InlineKind::Sup { own + lift } else { (own - f * 0.2).max(0.0) };
                let el = div().pb(px(lift)).text_size(doc_px).line_height(doc_lh).text_color(color).child(text);
                Some(InlineElement::new(el).with_baseline(px(baseline)))
            }
            InlineKind::Tag => {
                // 누를 수 없는 칩(원본 `.md-tag`: 둥근 바탕·흐린 글자) — 링크처럼 보이지 않게
                let theme = cx.theme();
                // 바탕은 흐린 글자색을 엷게 — `theme.muted` 는 밝은 테마에서 본문 바탕과 거의 같아 칩이 안 보였다(화면 확인 2026-11-10)
                let el = div().px(px(6.)).rounded(theme.radius).bg(theme.muted_foreground.opacity(0.16)).text_color(theme.muted_foreground).text_size(doc_px).line_height(doc_lh).child(text);
                Some(InlineElement::new(el))
            }
            InlineKind::BlockId => {
                // 지우지 않고 흐리게(원본 `.md-block-id { opacity: .4 }`)
                let el = div().text_size(doc_px).line_height(doc_lh).text_color(color.opacity(0.4)).child(text);
                Some(InlineElement::new(el))
            }
            InlineKind::Abbr(title) => {
                // 원본 `abbr[title] { text-decoration: underline dotted }` + 머무르면 풀이(브라우저 title 툴팁)
                // 툴팁 상태가 그림마다 이어지게 원문 자리로 고정 열쇠(같은 문단에 같은 약어가 둘이어도 갈린다)
                let at = node.source_range().map_or(0, |r| r.start);
                let id = SharedString::from(format!("lumi-abbr-{at}-{text}"));
                let el = div()
                    .id(id)
                    .text_size(doc_px).line_height(doc_lh)
                    .text_color(color)
                    .border_b_1()
                    .border_dashed()
                    .border_color(color.opacity(0.6))
                    .child(text)
                    .tooltip(move |window, cx| gpui_kit::component::tooltip::Tooltip::new(title.clone()).build(window, cx));
                Some(InlineElement::new(el))
            }
            InlineKind::Emoji => {
                // 이 자소만 따로 모양을 잡는다: 같은 줄에서 글꼴만 바꾸면 VS16·키캡은 고쳐지나 ZWJ 연쇄는 앞뒤 한글의 문자 체계에
                // 묶여 여전히 조각난다(DirectWrite, docs/98 6.5). 높이는 본문 줄 높이 — 줄 가운데에 놓인다(기준선 없음)
                let el = div().font_family(EMOJI_FONT).text_size(doc_px).line_height(doc_lh).text_color(color).whitespace_nowrap().child(text);
                Some(InlineElement::new(el))
            }
        }
    }
}

// ── `:::` 상자 ────────────────────────────────────────────────────────────

pub(crate) struct BoxBlock {
    pub(crate) ctx: Arc<Ctx>,
    /// 이 TextView 글의 0 자리가 바깥 미리보기 글에서 어디인가(할 일 상자 누르기를 원문 자리로).
    pub(crate) base: usize,
}

#[derive(Clone)]
struct BoxData {
    name: String,
    title: String,
    body: String,
    /// 본문 첫 줄의 이 TextView 글 기준 자리.
    body_start: usize,
}

impl MarkdownPlugin for BoxBlock {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-box"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Code(code) = node else { return None };
        if code.lang.as_deref() != Some(BOX_LANG) {
            return None;
        }
        let (name, title) = syntax_ext::box_info(code.meta.as_deref());
        let start = node.position()?.start.offset;
        let body_start = cx.source().get(start..).and_then(|s| s.find('\n')).map_or(start, |i| start + i + 1) + cx.offset();
        let data = BoxData { name, title, body: code.value.clone(), body_start };
        Some(MarkdownNode::new("lumi-box", data).text(code.value.clone()).markdown(cx.node_source(node).unwrap_or_default().to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(d) = node.data::<BoxData>().cloned() else { return div().into_any_element() };
        let base = self.base + d.body_start;
        let (border, radius, muted, muted_fg) = { let t = cx.theme(); (t.border, t.radius, t.muted, t.muted_foreground) };
        let body = |window: &mut Window, cx: &mut App| nested_at(&self.ctx, ("lumi-box-body", base), d.body.clone(), base, window, cx);
        let callout_kind = match BoxKind::of(&d.name) {
            BoxKind::Note => Some(CalloutKind::Note),
            BoxKind::Tip => Some(CalloutKind::Tip),
            BoxKind::Warning => Some(CalloutKind::Warning),
            BoxKind::Caution => Some(CalloutKind::Caution),
            _ => None,
        };
        if let Some(kind) = callout_kind {
            // 알림 블록(`> [!NOTE]`)과 같은 색·막대·바탕
            let color: Hsla = rgb(kind.rgb()).into();
            let title = if d.title.is_empty() { t!(kind.label_key()) } else { d.title.clone() };
            return v_flex()
                .w_full()
                .my_1()
                .pl_3()
                .pr_2()
                .py_1()
                .border_l(px(callout::BAR_WIDTH))
                .border_color(color)
                .bg(color.opacity(callout::BG_TINT))
                .child(h_flex().text_color(color).font_weight(FontWeight::SEMIBOLD).child(title))
                .when(!d.body.trim().is_empty(), |el| el.child(body(window, cx)))
                .into_any_element();
        }
        match BoxKind::of(&d.name) {
            BoxKind::Details => {
                let key = details_key(&d);
                // `details-open`(HTML `<details open>`)은 처음부터 펼침 — 누른 상태(집합)와 XOR
                let open = self.ctx.box_open(key) != d.name.eq_ignore_ascii_case("details-open");
                let title = if d.title.is_empty() { t!("prv.box.details") } else { d.title.clone() };
                let ctx = self.ctx.clone();
                let head = h_flex()
                    .id(SharedString::from(format!("lumi-box-details-{base}")))
                    .gap_1()
                    .cursor_pointer()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(gpui_kit::component::Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight }).small())
                    .child(title)
                    // 누름은 글 선택으로 넘기지 않는다(각주 참조와 같은 꼴)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| ctx.toggle_box(key, cx));
                v_flex()
                    .w_full()
                    .my_1()
                    .px_2()
                    .py_1()
                    .gap_1()
                    .border_1()
                    .border_color(border)
                    .rounded(radius)
                    .child(head)
                    .when(open, |el| el.child(body(window, cx)))
                    .into_any_element()
            }
            BoxKind::Columns => {
                let cols = syntax_ext::split_columns(&d.body);
                let inner = if cols.is_empty() {
                    body(window, cx)
                } else {
                    h_flex()
                        .w_full()
                        .items_start()
                        .gap_4()
                        .children(cols.into_iter().map(|(rel, text)| {
                            let at = base + rel;
                            div().flex_1().min_w_0().child(nested_at(&self.ctx, ("lumi-box-col", at), text, at, window, cx))
                        }))
                        .into_any_element()
                };
                v_flex()
                    .w_full()
                    .my_1()
                    .when(!d.title.is_empty(), |el| el.child(div().text_small().font_weight(FontWeight::SEMIBOLD).text_color(muted_fg).child(d.title.clone())))
                    .child(inner)
                    .into_any_element()
            }
            _ => {
                // 모르는 이름: 테두리 상자 + 이름(또는 제목) 머리(원본 `.md-container`·`.md-container-head`)
                let head = if d.title.is_empty() { d.name.clone() } else { d.title.clone() };
                v_flex()
                    .w_full()
                    .my_1()
                    .px_3()
                    .py_2()
                    .gap_1()
                    .border_1()
                    .border_color(border)
                    .rounded(radius)
                    .bg(muted.opacity(0.4))
                    .child(div().text_small().font_weight(FontWeight::SEMIBOLD).text_color(muted_fg).child(head))
                    .when(!d.body.trim().is_empty(), |el| el.child(body(window, cx)))
                    .into_any_element()
            }
        }
    }
}

/// details 상자의 접힘 열쇠: 제목 + 본문 첫 줄(위에서 글을 고쳐도·본문 아래쪽을 고쳐도 그대로).
fn details_key(d: &BoxData) -> u64 {
    let mut h = DefaultHasher::new();
    d.title.hash(&mut h);
    d.body.lines().find(|l| !l.trim().is_empty()).unwrap_or("").hash(&mut h);
    h.finish()
}

// ── 정의 목록 ──────────────────────────────────────────────────────────────

pub(crate) struct DefList {
    pub(crate) ctx: Arc<Ctx>,
    pub(crate) base: usize,
}

impl MarkdownPlugin for DefList {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-deflist"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Paragraph(_) = node else { return None };
        let source = cx.node_source(node)?;
        // 표지 줄이 없으면 훑지 않는다(대부분의 문단)
        if !source.contains("\n:") && !source.contains("\n~") && !source.starts_with([':', '~']) {
            return None;
        }
        let item = syntax_ext::deflist(source)?;
        let start = node.position()?.start.offset + cx.offset();
        let text = item.term.iter().chain(item.defs.iter()).cloned().collect::<Vec<_>>().join("\n");
        Some(MarkdownNode::new("lumi-deflist", (item, start)).text(text).markdown(source.to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some((item, start)) = node.data::<(DefItem, usize)>().cloned() else { return div().into_any_element() };
        let at = self.base + start;
        def_item(&self.ctx, item, ("lumi-dl-term", "lumi-dl-def"), at, at, window, cx)
    }
}

/// 정의 목록 항목 하나(용어 굵게 + 뜻풀이 들여쓰기). 안쪽 TextView 열쇠는 용어 `key`, 뜻풀이 `key + 1 + i`.
fn def_item(ctx: &Arc<Ctx>, item: DefItem, names: (&'static str, &'static str), key: usize, at: usize, window: &mut Window, cx: &mut App) -> AnyElement {
    let mut col = v_flex().w_full().my_1();
    if let Some(term) = item.term {
        col = col.child(div().font_weight(FontWeight::SEMIBOLD).child(nested_at(ctx, (names.0, key), term, at, window, cx)));
    }
    for (i, def) in item.defs.into_iter().enumerate() {
        // 원본 `.md-deflist-dd { margin-left: 20px }`
        col = col.child(div().pl(px(20.)).child(nested_at(ctx, (names.1, key + i + 1), def, at, window, cx)));
    }
    col.into_any_element()
}

/// HTML `<dl>` 블록(docs/98 #33): 항목을 [`DefList`] 와 같은 모양으로. 용어·뜻풀이 글은 HTML 조각을 줄 안 마크다운으로 옮긴 것
/// (`md_studio_preview::html_tags`) — `<b>`·`<sub>` 같은 꾸밈이 산다. 목록이 아닌 HTML 이 섞이면 맡지 않는다(포크가 예전처럼 그린다).
pub(crate) struct HtmlDefList {
    pub(crate) ctx: Arc<Ctx>,
    pub(crate) base: usize,
}

impl MarkdownPlugin for HtmlDefList {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-html-dl"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Html(h) = node else { return None };
        let items = md_studio_preview::html_tags::html_deflist(&h.value)?;
        let start = node.position()?.start.offset + cx.offset();
        let text = items
            .iter()
            .flat_map(|i| i.term.iter().chain(i.defs.iter()))
            .map(|s| md_studio_preview::html_tags::visible_text(s))
            .collect::<Vec<_>>()
            .join("\n");
        Some(MarkdownNode::new("lumi-html-dl", (items, start)).text(text).markdown(cx.node_source(node).unwrap_or(&h.value).to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some((items, start)) = node.data::<(Vec<DefItem>, usize)>().cloned() else { return div().into_any_element() };
        let at = self.base + start;
        let mut key = at;
        let mut col = v_flex().w_full();
        for item in items {
            let next = key + 1 + item.defs.len();
            col = col.child(def_item(&self.ctx, item, ("lumi-hdl-term", "lumi-hdl-def"), key, at, window, cx));
            key = next;
        }
        col.into_any_element()
    }
}

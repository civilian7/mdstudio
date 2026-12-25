//! 미리보기 확장(묶음 F): 포크 TextView 가 그대로는 못 그리는 것을 Markdown 확장(파서 + 그리개)으로 채운다.
//!
//! 원본 대응:
//! - 블록·문장 속 수식 `$$…$$`·`$…$` → RaTeX 그림(`SCRaTeX`, `LumiMD.LivePreview` 의 수식 칸)
//! - ```mermaid → merman 그림(`SCMermaid`), ```dot/graphviz → layout-rs 그림(원본에 없음)
//! - 알림 블록 `> [!NOTE]` 다섯 종류(`LivePreview` ALERT_*)
//! - 각주 참조 → 위첨자 번호(누르면 정의로), 정의 → 번호 + 본문(`MdLiveFootnoteNumbers`)
//! - 앞맺음 → 이름표 목록(포크 `FrontmatterPlugin`, 끄기는 `preview_more::Props`)
//! - 끌어오기 `![[…]]`·위키링크 누르기(묶음 N, `preview_more.rs`)
//! - 할 일 상자 누르기 → 원문 `[ ]`↔`[x]`(포크 `on_task_toggle`)
//! - 코드 블록 복사 단추(`LivePreview` 블록 단추 '복사'), ```content 울타리는 마크다운으로(`ContentFence`)
//!
//! 그림은 배경 스레드에서 굽고(`md-studio-render`) 열쇠별로 캐시한다. 다 구우면 미리보기 배치를 다시 잰다.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext, MarkdownPlugin,
    TextView, TextViewState, markdown_ast as mdast,
};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme as _, IconName, Sizable as _, WindowExt as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use md_studio_preview::callout::{self, Callout};
use md_studio_preview::footnote::Footnotes;
use md_studio_render::{self as render, DiagramKind, Picture, RenderError};

use crate::preview::Preview;
use lumi_theme::TextRoleExt as _;

/// 캐시한 그림 하나.
#[derive(Clone)]
enum Slot {
    Pending,
    Ready { image: Arc<Image>, width: f32, height: f32, baseline: Option<f32> },
    /// 실패 까닭. 지금 화면은 원문 상자만 보이고 까닭은 보이지 않는다.
    Failed(#[allow(dead_code)] String),
}

/// 캐시가 이보다 커지면 **이번·바로 앞 그리기 차례에 쓰지 않은** 오래된 열쇠부터 버린다(원본 INLINE_MATH_CACHE_LIMIT 512 — 고칠 때마다

/// 원문이 달라져 옛 열쇠가 쌓인다).
const CACHE_LIMIT: usize = 512;
/// 넘쳤을 때 줄여 둘 크기(넣을 때마다 정렬하지 않게 한 번에 넉넉히 버린다).
const CACHE_KEEP: usize = CACHE_LIMIT * 3 / 4;
/// 굽기가 이어지는 동안 미리보기 배치를 다시 재는 간격(마지막 그림이 끝나면 곧바로 한 번 더 잰다).
const RELAYOUT_EVERY: Duration = Duration::from_millis(100);

/// 그림 캐시. 그리기 차례마다 쓴 열쇠에 차례 번호를 찍는다.
///
/// 예전에는 512개를 넘으면 **통째로 비웠다**: 서로 다른 그림이 512개를 넘는 문서는 그릴 때마다 캐시를 비우고 전부 다시 굽기를
/// 되풀이했다(끝나지 않는다, docs/94 속도 2). 지금은 이번 차례에 쓴 열쇠는 버리지 않는다 — 한 차례가 상한보다 많은 그림을 쓰면
/// 캐시가 그만큼 커진다(문서에 실제로 있는 그림 수가 상한이다). 버리는 것은 바로 앞 차례보다 오래된 열쇠뿐이고, 오래된 것부터다.
#[derive(Default)]
struct PictureCache {
    map: HashMap<u64, (Slot, u64)>,
    /// 지금 그리기 차례.
    pass: u64,
    /// 이번 차례를 닫는 일이 걸려 있다.
    pass_open: bool,
    /// 굽고 있는 그림 수.
    baking: usize,
    /// 마지막으로 배치를 다시 잰 때.
    relaid: Option<Instant>,
}

impl PictureCache {
    /// 열쇠의 그림(쓴 것으로 찍는다).
    fn get(&mut self, key: u64) -> Option<Slot> {
        let pass = self.pass;
        self.map.get_mut(&key).map(|(slot, used)| {
            *used = pass;
            slot.clone()
        })
    }

    /// 새 열쇠를 「굽는 중」으로 넣는다. 넘치면 바로 앞 차례보다 오래된 열쇠를 오래된 것부터 버린다.

    fn reserve(&mut self, key: u64) {
        if self.map.len() >= CACHE_LIMIT {
            // 이번 차례와 **바로 앞 차례**에 쓴 열쇠는 지킨다(재점검 4, 2026-11-15): 차례가 막 시작됐을 때는 아직 아무 열쇠에도
            // 이번 차례 번호가 찍히지 않았다 — 「이번 차례에 안 쓴 것」만 보면 곧 다시 쓸 살아 있는 그림을 버린다(그림이 384개를
            // 넘는 문서에서 위쪽 수식을 고칠 때마다 200여 개를 다시 구웠다)
            let keep_from = self.pass.saturating_sub(1);
            let mut old: Vec<(u64, u64)> = self.map.iter().filter(|(_, (_, used))| *used < keep_from).map(|(k, (_, used))| (*used, *k)).collect();
            old.sort_unstable();
            let drop = (self.map.len() + 1).saturating_sub(CACHE_KEEP).min(old.len());
            for (_, k) in &old[..drop] {
                self.map.remove(k);
            }
        }
        self.map.insert(key, (Slot::Pending, self.pass));
        self.baking += 1;
    }

    /// 다 구웠다. 지금 배치를 다시 잴 것인가를 돌려준다: 마지막 그림이거나, 지난번에 잰 지 [`RELAYOUT_EVERY`] 가 지났을 때만 —
    /// 그림 하나 끝날 때마다 모든 블록 높이를 다시 재지 않는다(그림 600개 = 다시 재기 600번이었다).
    fn finish(&mut self, key: u64, slot: Slot, now: Instant) -> bool {
        // 굽는 사이 버려졌더라도 결과는 넣어 둔다(다음 차례가 바로 쓴다 — 다시 굽지 않는다)
        let pass = self.pass;
        self.map.entry(key).and_modify(|e| e.0 = slot.clone()).or_insert((slot, pass));
        self.baking = self.baking.saturating_sub(1);
        let due = self.baking == 0 || self.relaid.is_none_or(|t| now.duration_since(t) >= RELAYOUT_EVERY);
        if due {
            self.relaid = Some(now);
        }
        due
    }

    /// 그리기 차례가 끝났다.
    fn end_pass(&mut self) {
        self.pass += 1;
        self.pass_open = false;
    }
}

/// 확장들이 함께 쓰는 상태(배경 파서도 쥐므로 Send + Sync).
pub(crate) struct Ctx {
    cache: Mutex<PictureCache>,
    /// 각주 번호(미리보기가 글을 바꿀 때 다시 셈).
    pub(crate) footnotes: RwLock<Footnotes>,
    /// 그림 기준 폴더.
    pub(crate) dir: RwLock<Option<PathBuf>>,
    preview: WeakEntity<Preview>,
    state: WeakEntity<TextViewState>,
    /// 펼친 `::: details` 상자(열쇠 — `preview_syntax::details_key`). 처음은 접힘.
    open_boxes: Mutex<HashSet<u64>>,
    /// 문서 전체의 약어 정의(docs/80 P1 — 원문에서 모은다, 정의 줄은 다듬은 글에서 이미 지워졌다).
    abbrs: RwLock<Arc<md_studio_preview::syntax_ext::Abbrs>>,
}

impl Ctx {
    pub(crate) fn new(preview: WeakEntity<Preview>, state: WeakEntity<TextViewState>, dir: Option<PathBuf>) -> Arc<Self> {
        Arc::new(Self {
            cache: Mutex::default(),
            footnotes: RwLock::default(),
            dir: RwLock::new(dir),
            preview,
            state,
            open_boxes: Mutex::default(),
            abbrs: RwLock::default(),
        })
    }

    /// 원문에서 약어 정의를 다시 모은다(`Preview::show` — 파싱 전에). 같으면 그대로 둔다.
    pub(crate) fn set_abbrs_from(&self, text: &str) {
        let next = md_studio_preview::abbr::defs(text);
        let mut cur = self.abbrs.write().unwrap_or_else(|e| e.into_inner());
        if **cur != next {
            *cur = Arc::new(next);
        }
    }

    pub(crate) fn abbrs(&self) -> Arc<md_studio_preview::syntax_ext::Abbrs> {
        self.abbrs.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// 열쇠의 그림. 없으면 굽기를 배경에 걸고 `Pending`.
    fn picture(self: &Arc<Self>, key: u64, job: impl FnOnce() -> Result<Picture, RenderError> + Send + 'static, cx: &mut App) -> Slot {
        let open_pass = {
            let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            let open_pass = !std::mem::replace(&mut cache.pass_open, true);
            if let Some(s) = cache.get(key) {
                drop(cache);
                self.close_pass_later(open_pass, cx);
                return s;
            }
            cache.reserve(key);
            open_pass
        };
        self.close_pass_later(open_pass, cx);
        let ctx = self.clone();
        let task = cx.background_spawn(async move { job() });
        cx.spawn(async move |cx| {
            let slot = match task.await {
                Ok(p) => Slot::Ready {
                    image: Arc::new(Image::from_bytes(ImageFormat::Png, p.png)),
                    width: p.width,
                    height: p.height,
                    baseline: p.baseline,
                },
                Err(RenderError::Unavailable(engine)) => Slot::Failed(t!("prv.diagram.unavailable", engine = engine)),
                Err(e) => Slot::Failed(e.to_string()),
            };
            let relayout = ctx.cache.lock().unwrap_or_else(|e| e.into_inner()).finish(key, slot, Instant::now());
            if relayout {
                let state = ctx.state.clone();
                let _ = cx.update(|cx| state.update(cx, |s, cx| s.invalidate_inline_layout(cx)));
            }
        })
        .detach();
        Slot::Pending
    }

    /// 이번 그리기 차례에서 처음 그림을 찾았다: 그리기가 끝난 뒤(이 갱신 주기의 끝) 차례를 닫는다. 한 번 그리는 동안 찾은 열쇠는
    /// 모두 같은 차례 번호를 받는다.
    fn close_pass_later(self: &Arc<Self>, first: bool, cx: &mut App) {
        if first {
            let ctx = self.clone();
            cx.defer(move |_| ctx.cache.lock().unwrap_or_else(|e| e.into_inner()).end_pass());
        }
    }

    /// `::: details` 상자가 펼쳐져 있나.
    pub(crate) fn box_open(&self, key: u64) -> bool {
        self.open_boxes.lock().unwrap_or_else(|e| e.into_inner()).contains(&key)
    }

    /// `::: details` 상자를 접거나 펴고 미리보기 높이를 다시 잰다.
    pub(crate) fn toggle_box(&self, key: u64, cx: &mut App) {
        {
            let mut open = self.open_boxes.lock().unwrap_or_else(|e| e.into_inner());
            if !open.remove(&key) {
                open.insert(key);
            }
        }
        let _ = self.state.update(cx, |s, cx| s.invalidate_inline_layout(cx));
    }

    pub(crate) fn with_preview(&self, cx: &mut App, f: impl FnOnce(&mut Preview, &mut Window, &mut Context<Preview>) + 'static) {
        let weak = self.preview.clone();
        crate::with_window(cx, move |window, cx| {
            let _ = weak.update(cx, |p, cx| f(p, window, cx));
        });
    }
}

fn rgb_of(color: Hsla) -> [u8; 3] {
    let c = Rgba::from(color);
    [(c.r * 255.0).round() as u8, (c.g * 255.0).round() as u8, (c.b * 255.0).round() as u8]
}

fn body_px(window: &Window) -> f32 {
    f32::from(window.text_style().font_size.to_pixels(window.rem_size()))
}

/// 그림 칸(블록). 넘치면 폭에 맞춰 줄인다(비율 유지).
fn picture_el(image: Arc<Image>, width: f32, height: f32) -> AnyElement {
    img(ImageSource::Image(image)).w(px(width)).h(px(height)).max_w_full().object_fit(ObjectFit::Contain).into_any_element()
}

/// 그리지 못한 블록: 오류 문구 없이 원문만 보인다(2026-11-13 사용자: 그리기 엔진이 처리하지 못하는 것은 막지 않되 보이지 않는다 —
/// 그림도 오류도 내지 않고 보통 코드 블록처럼 둔다).
fn source_box(source: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .w_full()
        .p_2()
        .border_1()
        .border_color(theme.border)
        .font_family(theme.mono_font_family.clone())
        .text_ui()
        .child(source)
        .into_any_element()
}

#[allow(dead_code)]
fn note_box(message: String, source: Option<String>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    v_flex()
        .w_full()
        .gap_1()
        .p_2()
        .border_1()
        .border_color(theme.border)
        .text_color(theme.muted_foreground)
        .child(div().text_ui().child(message))
        .when_some(source, |d, s| d.child(div().font_family(theme.mono_font_family.clone()).text_ui().child(s)))
        .into_any_element()
}

// ── 블록 수식 ──────────────────────────────────────────────────────────────

struct MathBlock(Arc<Ctx>);

#[derive(Clone)]
struct MathData {
    tex: String,
}

impl MarkdownPlugin for MathBlock {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-math-block"
    }
    fn parse(&self, node: &mdast::Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Math(m) = node else { return None };
        Some(MarkdownNode::new("lumi-math-block", MathData { tex: m.value.clone() }).text(m.value.clone()).markdown(format!("$$\n{}\n$$", m.value)))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(data) = node.data::<MathData>() else { return div().into_any_element() };
        let color = rgb_of(cx.theme().foreground);
        let font = body_px(window) * 1.1;
        let scale = window.scale_factor().max(1.0);
        let key = render::cache_key("math-block", &data.tex, &[u64::from_le_bytes([color[0], color[1], color[2], 0, 0, 0, 0, 0]), font.to_bits() as u64, scale.to_bits() as u64]);
        let tex = data.tex.clone();
        let slot = self.0.picture(key, move || render::math_png(&tex, &render::MathOptions { font_px: font, display: true, color, scale }), cx);
        let inner = match slot {
            Slot::Ready { image, width, height, .. } => picture_el(image, width, height),
            Slot::Pending => div().text_color(cx.theme().muted_foreground).child(t!("prv.math.rendering")).into_any_element(),
            Slot::Failed(_) => source_box(data.tex.clone(), cx),
        };
        h_flex().w_full().justify_center().py_1().overflow_x_hidden().child(inner).into_any_element()
    }
}

// ── 문장 속 수식 ───────────────────────────────────────────────────────────

struct MathInline(Arc<Ctx>);

impl MarkdownPlugin for MathInline {
    fn name(&self) -> &str {
        "lumi-math-inline"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::InlineMath(_) = node else { return None };
        let source = cx.node_source(node)?;
        let end = node.position()?.end.offset;
        let after = cx.source().get(end..).and_then(|s| s.chars().next());
        // 값 `$5 그리고 $10` 처럼 수식이 아닌 것은 원본 글로 둔다(포크 기본 동작)
        let body = md_studio_preview::inline_math::math_body(source, after)?;
        Some(MarkdownNode::new("lumi-math-inline", MathData { tex: body.to_string() }).text(source.to_string()).markdown(source.to_string()))
    }
    fn render_inline(&self, node: &MarkdownNode, context: &InlineRenderContext, window: &mut Window, cx: &mut App) -> Option<InlineElement> {
        let data = node.data::<MathData>()?;
        let color = rgb_of(context.text_style().color);
        let font = f32::from(context.font_size());
        let scale = window.scale_factor().max(1.0);
        let key = render::cache_key("math-inline", &data.tex, &[u64::from_le_bytes([color[0], color[1], color[2], 0, 0, 0, 0, 0]), font.to_bits() as u64, scale.to_bits() as u64]);
        let tex = data.tex.clone();
        match self.0.picture(key, move || render::math_png(&tex, &render::MathOptions { font_px: font, display: false, color, scale }), cx) {
            Slot::Ready { image, width, height, baseline } => {
                let el = img(ImageSource::Image(image)).w(px(width)).h(px(height));
                let mut inline = InlineElement::new(el);
                if let Some(b) = baseline {
                    inline = inline.with_baseline(px(b));
                }
                Some(inline)
            }
            // 굽는 중·실패면 원문 글자(atomic text) — 실패한 수식은 원문을 보는 편이 낫다
            Slot::Pending | Slot::Failed(_) => None,
        }
    }
}

// ── 다이어그램 ─────────────────────────────────────────────────────────────

struct Diagram(Arc<Ctx>);

#[derive(Clone)]
struct DiagramData {
    kind: DiagramKind,
    code: String,
}

impl MarkdownPlugin for Diagram {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-diagram"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Code(code) = node else { return None };
        let kind = render::diagram_kind(code.lang.as_deref()?)?;
        let md = cx.node_source(node).unwrap_or_default().to_string();
        Some(MarkdownNode::new("lumi-diagram", DiagramData { kind, code: code.value.clone() }).text(code.value.clone()).markdown(md))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(data) = node.data::<DiagramData>() else { return div().into_any_element() };
        let dark = cx.theme().is_dark();
        let scale = window.scale_factor().max(1.0);
        let tag = match data.kind {
            DiagramKind::Mermaid => "mermaid",
            DiagramKind::Graphviz => "dot",
        };
        let key = render::cache_key(tag, &data.code, &[dark as u64, scale.to_bits() as u64]);
        let (kind, code) = (data.kind, data.code.clone());
        let slot = self.0.picture(
            key,
            move || render::diagram_png(kind, &code, &render::DiagramOptions { dark, scale, ..Default::default() }),
            cx,
        );
        let inner = match slot {
            // 위에 머무르면 오른쪽 위에 「그림으로 복사」(원본 블록 단추). 이미 구운 그림을 그대로 클립보드에 담는다.
            Slot::Ready { image, width, height, .. } => {
                let id = key;
                let copy_image = image.clone();
                div()
                    .group("lumi-diagram")
                    .relative()
                    .child(picture_el(image, width, height))
                    .child(
                        div().absolute().top_1().right_1().invisible().group_hover("lumi-diagram", |s| s.visible()).debug_selector(|| "md-preview-diagram-copy".into()).child(
                            lumi_shell::chrome::icon_chip(("lumi-diagram-copy", id as usize), IconName::Copy, lumi_theme::layout::IconSize::Medium, cx)
                                .tooltip(t!("prv.diagram.copy"))
                                .on_click(move |_, window, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_image(&copy_image));
                                    window.push_notification(Notification::info(t!("prv.diagram.copied")), cx);
                                }),
                        ),
                    )
                    .into_any_element()
            }
            Slot::Pending => div().text_color(cx.theme().muted_foreground).child(t!("prv.diagram.rendering")).into_any_element(),
            // 그리지 못하면 코드를 그대로 보이고 까닭을 단다
            Slot::Failed(_) => source_box(data.code.clone(), cx),
        };
        h_flex().w_full().justify_center().py_1().child(inner).into_any_element()
    }
}

// ── ```boxtable-image 울타리 ──────────────────────────────────────────────
// 원본 `boxtable.ts` `boxtable-image`: 괘선 표 글을 그림으로 굽는다(고정폭 칸에 글자마다 좌표 — `md_studio_render::boxtext`).

struct BoxImage(Arc<Ctx>);

impl MarkdownPlugin for BoxImage {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-boxtable-image"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Code(code) = node else { return None };
        if !code.lang.as_deref()?.eq_ignore_ascii_case("boxtable-image") {
            return None;
        }
        Some(MarkdownNode::new("lumi-boxtable-image", code.value.clone()).text(code.value.clone()).markdown(cx.node_source(node).unwrap_or_default().to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(text) = node.data::<String>() else { return div().into_any_element() };
        let theme = cx.theme();
        let rgb = |c: Hsla| {
            let c = c.to_rgb();
            [(c.r * 255.).round() as u8, (c.g * 255.).round() as u8, (c.b * 255.).round() as u8]
        };
        let style = render::boxtext::BoxTextStyle {
            font_family: lumi_theme::mono_font_family(cx).to_string(),
            font_px: f32::from(lumi_theme::mono_font_size(cx)),
            fg: rgb(theme.foreground),
            bg: rgb(theme.background),
            scale: window.scale_factor().max(2.0),
        };
        let key = render::cache_key("boxtable-image", text, &[style.fg[0] as u64, style.bg[0] as u64, style.font_px.to_bits() as u64, style.scale.to_bits() as u64, {
            use std::hash::{Hash as _, Hasher as _};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            style.font_family.hash(&mut h);
            h.finish()
        }]);
        let source = text.clone();
        let slot = self.0.picture(key, move || render::boxtext::png(&source, &style), cx);
        let inner = match slot {
            Slot::Ready { image, width, height, .. } => picture_el(image, width, height),
            Slot::Pending => div().text_color(cx.theme().muted_foreground).child(t!("prv.diagram.rendering")).into_any_element(),
            // 못 그리면(너무 큼 등) 원문 글자를 그대로 보이고 까닭을 단다
            Slot::Failed(_) => source_box(text.clone(), cx),
        };
        h_flex().w_full().justify_center().py_1().child(inner).into_any_element()
    }
}

// ── ```content 울타리 ───────────────────────────────────────────────────
// 원본 `LumiMD.ContentFence`: 안의 글을 코드가 아니라 마크다운으로 그린다. 원본은 여는·닫는 줄을 빈 줄로 바꿨지만,
// 여기는 원문 자리(할 일 상자·두 번 누르기)를 지키려고 글을 바꾸지 않고 블록 안에 다시 그린다.

struct ContentFence(Arc<Ctx>);

impl MarkdownPlugin for ContentFence {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-content"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Code(code) = node else { return None };
        if !code.lang.as_deref()?.eq_ignore_ascii_case("content") {
            return None;
        }
        let start = node.position().map(|p| p.start.offset + cx.offset()).unwrap_or(0);
        Some(MarkdownNode::new("lumi-content", (code.value.clone(), start)).text(code.value.clone()).markdown(cx.node_source(node).unwrap_or_default().to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some((body, start)) = node.data::<(String, usize)>() else { return div().into_any_element() };
        nested(&self.0, ("lumi-content-body", *start), body.clone(), window, cx)
    }
}

// ── 알림 블록 ──────────────────────────────────────────────────────────────

struct Alert(Arc<Ctx>);

impl MarkdownPlugin for Alert {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-alert"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Blockquote(_) = node else { return None };
        let source = cx.node_source(node)?;
        let c = callout::parse(source)?;
        let start = node.position().map(|p| p.start.offset + cx.offset()).unwrap_or(0);
        Some(MarkdownNode::new("lumi-alert", (c.clone(), start)).text(c.body.clone()).markdown(source.to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some((c, start)) = node.data::<(Callout, usize)>() else { return div().into_any_element() };
        let color: Hsla = rgb(c.kind.rgb()).into();
        let title = c.title.clone().unwrap_or_else(|| t!(c.kind.label_key()));
        let icon = match c.kind {
            callout::CalloutKind::Note => IconName::Info,
            callout::CalloutKind::Tip => IconName::Star,
            callout::CalloutKind::Important => IconName::Bell,
            callout::CalloutKind::Warning | callout::CalloutKind::Caution => IconName::TriangleAlert,
        };
        let body = nested(&self.0, ("lumi-alert-body", *start), c.body.clone(), window, cx);
        v_flex()
            .w_full()
            .my_1()
            .pl_3()
            .pr_2()
            .py_1()
            .border_l(px(callout::BAR_WIDTH))
            .border_color(color)
            .bg(color.opacity(callout::BG_TINT))
            // (2026-11-19) 긴 제목은 줄바꿈(예전엔 flex 자식이 줄지 않아 오른쪽이 잘렸다 — docs/99 4번). 아이콘은 첫 행 높이 가운데
            .child(
                h_flex()
                    .items_start()
                    .gap_1()
                    .text_color(color)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(h_flex().flex_none().h(window.line_height()).child(gpui_kit::component::Icon::new(icon).small()))
                    .child(div().flex_1().min_w_0().debug_selector(|| "lumi-alert-title".to_string()).child(title)),
            )
            .debug_selector(|| "lumi-alert".to_string())
            .when(!c.body.trim().is_empty(), |d| d.child(body))
            .into_any_element()
    }
}

// ── 각주 ───────────────────────────────────────────────────────────────────

struct FootnoteRef(Arc<Ctx>);

impl MarkdownPlugin for FootnoteRef {
    fn name(&self) -> &str {
        "lumi-fnref"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::FootnoteReference(r) = node else { return None };
        let source = cx.node_source(node).unwrap_or_default().to_string();
        Some(MarkdownNode::new("lumi-fnref", r.identifier.clone()).text(source.clone()).markdown(source))
    }
    fn render_inline(&self, node: &MarkdownNode, context: &InlineRenderContext, _: &mut Window, cx: &mut App) -> Option<InlineElement> {
        let id = node.data::<String>()?.clone();
        let number = self.0.footnotes.read().unwrap_or_else(|e| e.into_inner()).number(&id);
        let ctx = self.0.clone();
        // 번호는 유니코드 위첨자(¹²) 대신 숫자를 작게 올려 그린다 — D2Coding 의 위첨자 글리프는 5px 안팎이라 읽히지 않았다.
        // 첨자 `^x^` 와 같은 식(`preview_syntax::InlineExt`): 올린 만큼 아래에 빈 칸을 둬 기준선이 요소 높이를 넘지 않게 한다.
        let f = f32::from(context.font_size());
        let (label, size, lift, baseline) = match number {
            Some(n) => {
                let s = f * 0.75;
                let lift = f * 0.35;
                (n.to_string(), px(s), lift, Some(px((s * 1.2 - s) / 2.0 + s * 0.8 + lift)))
            }
            None => (format!("[^{id}]"), px(f * 0.9), 0.0, None),
        };
        let el = div()
            .id(SharedString::from(format!("lumi-fnref-{id}")))
            .text_size(size)
            .line_height(px(size.as_f32() * 1.2))
            .pb(px(lift))
            .text_color(cx.theme().link)
            .cursor_pointer()
            .child(label)
            // 포크 시험(`inline_object_inherits_bold…`)과 같은 꼴: 누름은 글 선택으로 넘기지 않고 누르기에서 처리
            .px_0p5()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                let id = id.clone();
                ctx.with_preview(cx, move |p, window, cx| p.jump_to_footnote(&id, window, cx));
            });
        let el = InlineElement::new(el);
        Some(match baseline {
            Some(b) => el.with_baseline(b),
            None => el,
        })
    }
}

struct FootnoteDef(Arc<Ctx>);

impl MarkdownPlugin for FootnoteDef {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-fndef"
    }
    fn parse(&self, node: &mdast::Node, cx: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::FootnoteDefinition(d) = node else { return None };
        let (first, last) = (d.children.first()?.position()?, d.children.last()?.position()?);
        let body = cx.source().get(first.start.offset..last.end.offset)?.to_string();
        // 구간 보기의 숨김 칸 정의(구간 안 `[^이름]` 을 각주 참조로 읽히게만, `md_studio_preview::view_window`)는 그리지 않는다
        if body == md_studio_preview::view_window::HIDDEN_FOOTNOTE {
            return Some(MarkdownNode::new("lumi-fndef", Hidden).text(String::new()).markdown(String::new()));
        }
        let start = node.position().map(|p| p.start.offset + cx.offset()).unwrap_or(0);
        Some(MarkdownNode::new("lumi-fndef", (d.identifier.clone(), body.clone(), start)).text(body).markdown(cx.node_source(node).unwrap_or_default().to_string()))
    }
    fn render(&self, node: &MarkdownNode, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // 숨김 칸 정의(Hidden)·잘못된 자료는 빈 칸
        let Some((id, body, start)) = node.data::<(String, String, usize)>() else { return div().into_any_element() };
        let number = self.0.footnotes.read().unwrap_or_else(|e| e.into_inner()).number(id);
        let label = number.map(|n| format!("{n}.")).unwrap_or_else(|| format!("[^{id}]"));
        let body_el = nested(&self.0, ("lumi-fndef-body", *start), body.clone(), window, cx);
        h_flex()
            .w_full()
            .items_start()
            .gap_2()
            .text_ui()
            .text_color(cx.theme().muted_foreground)
            .child(div().flex_none().min_w(px(20.)).child(label))
            .child(div().flex_1().min_w_0().child(body_el))
            .into_any_element()
    }
}

// ── 구간 보기의 빈 칸 ──────────────────────────────────────────────────────

/// 그리지 않는 블록(숨김 칸 정의).
#[derive(Clone, Copy)]
struct Hidden;

/// 큰 문서 미리보기에서 구간 밖 먼 부분을 대신하는 빈 칸(```` ```lumi-spacer ```` 값 = 높이 px, `md_studio_preview::view_window`).
struct Spacer;

impl MarkdownPlugin for Spacer {
    fn is_block(&self) -> bool {
        true
    }
    fn name(&self) -> &str {
        "lumi-spacer"
    }
    fn parse(&self, node: &mdast::Node, _: &MarkdownParseContext<'_>) -> Option<MarkdownNode> {
        let mdast::Node::Code(code) = node else { return None };
        if code.lang.as_deref() != Some(md_studio_preview::view_window::SPACER_LANG) {
            return None;
        }
        let h = md_studio_preview::view_window::spacer_height(&code.value)?;
        Some(MarkdownNode::new("lumi-spacer", h).text(String::new()).markdown(String::new()))
    }
    fn render(&self, node: &MarkdownNode, _: &mut Window, _: &mut App) -> impl IntoElement {
        div().w_full().h(px(node.data::<f32>().copied().unwrap_or(0.0))).into_any_element()
    }
}

// ── 묶기 ───────────────────────────────────────────────────────────────────

/// 미리보기의 Markdown 확장 전부. 파서 설정이 같으면 다시 파싱하지 않도록 고정 판(`parser_revision`)을 단다.
pub(crate) fn extensions(ctx: &Arc<Ctx>) -> MarkdownExtensions {
    extensions_at(ctx, 0)
}

/// [`extensions`] 와 같되 이 TextView 글의 0 자리가 바깥 미리보기 글의 `base` 이다(`:::` 상자·정의 목록 본문 — 할 일 상자 누르기를
/// 바깥 글 자리로 넘긴다).
pub(crate) fn extensions_at(ctx: &Arc<Ctx>, base: usize) -> MarkdownExtensions {
    let toggle = ctx.clone();
    // 약어 정의가 바뀌면(정의 줄은 다듬은 글에서 공백이라 글이 같을 수 있다) 다시 파싱하도록 판에 섞는다
    let abbrs = ctx.abbrs();
    MarkdownExtensions::default()
        .frontmatter()
        .parser_revision(0x4D44_5052_4558 ^ abbrs.hash()) // "MDPREX" — 확장 문법(docs/80 P0·P1: 이모지·약어)
        // 묶음 N: 위키링크 `[[…]]` 링크 표시·속성 표시 끄기·끌어오기(preview_more.rs)
        .wiki_links()
        // 확장 문법(형광펜·첨자·밑줄·태그·블록 참조·주석·속성·이모지·약어): 파싱 직후 mdast 를 다시 쓴다(가둔 — panic 이면 그 글은 그대로)
        .mdast_transform(move |root, source| {
            md_studio_preview::safe::guard(|| md_studio_preview::syntax_ext::transform_with(root, source, &abbrs));
        })
        .plugin(Spacer)
        .plugin(crate::preview_syntax::InlineExt)
        .plugin(crate::preview_syntax::BoxBlock { ctx: ctx.clone(), base })
        .plugin(crate::preview_more::Props::new())
        .plugin(crate::preview_more::Embed(ctx.clone()))
        .plugin(crate::preview_syntax::DefList { ctx: ctx.clone(), base })
        .plugin(crate::preview_syntax::HtmlDefList { ctx: ctx.clone(), base })
        .plugin(MathBlock(ctx.clone()))
        .plugin(MathInline(ctx.clone()))
        .plugin(Diagram(ctx.clone()))
        .plugin(BoxImage(ctx.clone()))
        .plugin(ContentFence(ctx.clone()))
        .plugin(Alert(ctx.clone()))
        .plugin(FootnoteRef(ctx.clone()))
        .plugin(FootnoteDef(ctx.clone()))
        .on_task_toggle(move |start, checked, _, cx| {
            toggle.with_preview(cx, move |p, window, cx| p.toggle_task(base + start, checked, window, cx));
        })
}

/// 알림·각주 본문처럼 블록 안에 다시 그리는 Markdown(같은 확장·같은 그림·링크 규칙).
pub(crate) fn nested(ctx: &Arc<Ctx>, id: (&'static str, usize), text: String, window: &mut Window, cx: &mut App) -> AnyElement {
    nested_at(ctx, id, text, 0, window, cx)
}

/// [`nested`] 와 같되 글이 바깥 미리보기 글의 `base` 자리부터 그대로 옮긴 것이다(`:::` 상자 본문 — 할 일 상자를 누를 수 있다).
pub(crate) fn nested_at(ctx: &Arc<Ctx>, id: (&'static str, usize), text: String, base: usize, _: &mut Window, cx: &mut App) -> AnyElement {
    let dir = ctx.dir.read().unwrap_or_else(|e| e.into_inner()).clone();
    let link_ctx = ctx.clone();
    let view = TextView::markdown(ElementId::NamedInteger(id.0.into(), id.1 as u64), text)
        .markdown_extensions(extensions_at(ctx, base))
        .selectable(true)
        .image_source(move |uri| crate::preview::image_source(uri.as_ref(), dir.as_deref()))
        .on_link_click(move |url, _, _, cx| {
            let url = url.to_string();
            link_ctx.with_preview(cx, move |p, window, cx| p.follow_link(&url, window, cx));
        });
    // 바깥 문서와 같은 표 모양·색(안쪽 표가 칸을 가득 채우던 것, docs/98 6.3)
    crate::preview::apply_look(view, cx).into_any_element()
}

/// 코드 블록 머리의 '복사' 단추.
pub(crate) fn code_copy_button(code: SharedString, id: usize, cx: &App) -> AnyElement {
    let button = lumi_shell::chrome::icon_chip(("lumi-code-copy", id), IconName::Copy, lumi_theme::layout::IconSize::Medium, cx)
        .tooltip(t!("prv.code.copy"))
        .on_click(move |_, window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(code.to_string()));
            window.push_notification(Notification::info(t!("prv.code.copied")), cx);
        });
    div().debug_selector(|| "md-preview-code-copy".into()).child(button).into_any_element()
}

#[cfg(test)]
mod cache_tests {
    // `super::*` 는 쓰지 않는다(`gpui_kit::*` 의 `test` 속성이 딸려 온다)
    use std::time::{Duration, Instant};

    use super::{CACHE_LIMIT, PictureCache, Slot};

    /// 한 차례 그리기: 열쇠마다 캐시를 찾고 없으면 굽기를 건다. 건 열쇠들을 돌려준다.
    fn draw(cache: &mut PictureCache, keys: impl Iterator<Item = u64>) -> Vec<u64> {
        let mut baked = Vec::new();
        for k in keys {
            if cache.get(k).is_none() {
                cache.reserve(k);
                baked.push(k);
            }
        }
        cache.end_pass();
        baked
    }

    /// docs/94 속도 2: 서로 다른 수식 600개(상한 512 초과) 문서 — 굽기가 유한하다(예전에는 그릴 때마다 캐시를 통째로 비워
    /// 끝없이 다시 구웠다). 한 번씩만 굽고, 그 뒤 차례는 굽지 않는다.
    #[test]
    fn six_hundred_distinct_pictures_converge() {
        let mut cache = PictureCache::default();
        let t0 = Instant::now();
        let mut total = 0;
        for pass in 0..20 {
            let baked = draw(&mut cache, 0..600);
            total += baked.len();
            for k in baked {
                cache.finish(k, Slot::Failed(String::new()), t0);
            }
            if pass > 0 {
                assert_eq!(total, 600, "{pass}번째 차례에 다시 구웠다");
            }
        }
        assert_eq!(total, 600);
        assert_eq!(cache.map.len(), 600, "이번 차례에 쓴 그림은 버리지 않는다");
        assert_eq!(cache.baking, 0);
    }

    /// 굽기가 끝나기 전에 다음 차례가 그려져도(굽는 중 = `Pending`) 같은 그림을 두 번 걸지 않는다.
    #[test]
    fn pending_pictures_are_not_baked_twice() {
        let mut cache = PictureCache::default();
        assert_eq!(draw(&mut cache, 0..600).len(), 600);
        assert!(draw(&mut cache, 0..600).is_empty());
        assert!(matches!(cache.get(599), Some(Slot::Pending)));
    }

    /// 고칠 때마다 열쇠가 달라져도(옛 열쇠가 쌓인다) 캐시는 상한을 넘지 않고, 지금 쓰는 그림은 남는다.
    #[test]
    fn stale_keys_are_dropped_oldest_first() {
        let mut cache = PictureCache::default();
        let t0 = Instant::now();
        for pass in 0..5_000u64 {
            // 늘 쓰는 그림 열 개 + 차례마다 새 그림 하나(수식을 고치는 중)
            let baked = draw(&mut cache, (0..10).chain(std::iter::once(1_000 + pass)));
            assert!(baked.len() <= 1 || pass == 0, "늘 쓰는 그림을 다시 구웠다({pass}): {baked:?}");
            for k in baked {
                cache.finish(k, Slot::Failed(String::new()), t0);
            }
            assert!(cache.map.len() <= CACHE_LIMIT, "{}", cache.map.len());
        }
        assert!((0..10).all(|k| cache.map.contains_key(&k)));
        // 가장 최근 것은 남고 아주 옛것은 없다
        assert!(cache.map.contains_key(&(1_000 + 4_999)) && !cache.map.contains_key(&1_000));
    }

    /// 재점검 4(2026-11-15): 그림이 많은 문서(상한보다 많다)에서 새 그림이 **차례의 맨 앞**에 나타나도(위쪽 수식을 고쳤다) 살아
    /// 있는 그림을 버리지 않는다 — 예전에는 차례가 막 시작돼 아직 이번 차례 번호가 찍히지 않은 열쇠 200여 개를 버리고 다시 구웠다.
    #[test]
    fn a_new_picture_at_the_top_does_not_evict_live_ones() {
        let mut cache = PictureCache::default();
        let t0 = Instant::now();
        for k in draw(&mut cache, 0..600) {
            cache.finish(k, Slot::Failed(String::new()), t0);
        }
        for edit in 0..50u64 {
            // 고칠 때마다 맨 위 그림의 열쇠가 바뀐다
            let baked = draw(&mut cache, std::iter::once(10_000 + edit).chain(1..600));
            assert_eq!(baked, [10_000 + edit], "{edit}번째 고침에서 살아 있는 그림을 다시 구웠다");
            for k in baked {
                cache.finish(k, Slot::Failed(String::new()), t0);
            }
            // 옛 열쇠는 두 차례 뒤부터 버려진다 — 쌓이지 않는다
            assert!(cache.map.len() <= 600 + 3, "{}", cache.map.len());
        }
    }

    /// 다시 재기는 모은다: 굽기가 이어지는 동안은 [`RELAYOUT_EVERY`] 에 한 번, 마지막 그림은 늘.
    #[test]
    fn relayout_is_batched() {
        let mut cache = PictureCache::default();
        let t0 = Instant::now();
        let baked = draw(&mut cache, 0..600);
        let mut relayouts = 0;
        for (n, k) in baked.into_iter().enumerate() {
            // 그림 하나에 1ms 씩 걸려 끝난다
            if cache.finish(k, Slot::Failed(String::new()), t0 + Duration::from_millis(n as u64)) {
                relayouts += 1;
            }
        }
        assert!((2..=8).contains(&relayouts), "600장에 다시 재기 {relayouts}번");
        // 마지막 그림은 간격 안이라도 잰다
        let mut cache = PictureCache::default();
        draw(&mut cache, 0..2);
        assert!(cache.finish(0, Slot::Failed(String::new()), t0));
        assert!(cache.finish(1, Slot::Failed(String::new()), t0));
    }
}

#[cfg(test)]
mod depth_tests {
    /// docs/93 M1: 앱의 파싱 전 깊이 검사(`md_studio_preview::depth`)와 포크 TextView 의 사본(`lumi_safe_parse`)이 같은 판정을 한다.
    #[test]
    fn depth_guard_matches_fork() {
        let mut nested = String::new();
        for i in 0..80 {
            nested.push_str(&"  ".repeat(i));
            nested.push_str("- x\n");
        }
        let samples = [
            String::from("# 제목\n\n- a\n  - b\n\n> > 인용 **굵게** [링크](u)\n"),
            format!("{}a\n", ">".repeat(65)),
            format!("{}a\n", ">".repeat(64)),
            format!("{}a\n", ">".repeat(10_000)),
            nested,
            format!("{}b{}\n", "*a ".repeat(70), " c*".repeat(70)),
            format!("```\n{}b{}\n", "*a ".repeat(700), " c*".repeat(700)),
            "- **굵게(설명)**를 본다\n".repeat(500),
            "| `t` | ~52,300 |\n".repeat(500),
            // 재점검(2026-11-15): 각주 정의 뒤 표시·CR 단독 줄 끝·CRLF
            format!("[^a]: {}x\n", "> ".repeat(20_000)),
            format!("{}x\n", "[^a]: ".repeat(30_000)),
            format!("[^a]: {}x\n", "- ".repeat(10_000)),
            format!("[^a]: {}x\n", "> ".repeat(63)),
            format!("{}x\n", "[^a]:>".repeat(70)),
            format!("{}x\n", r"[^a\]b]: ".repeat(70)),
            format!("{}x\n", "> [^a]: ".repeat(40)),
            (0..2_000).map(|i| format!("{}- x\r", "  ".repeat(i))).collect(),
            (0..80).map(|i| format!("{}x\r", "> ".repeat(i))).collect(),
            (0..80).map(|i| format!("{}- x\r\n", "  ".repeat(i))).collect(),
            format!("{}{}", "*a\r".repeat(70), "b*\r".repeat(70)),
            "본문[^1].\r\n\r\n[^1]: 각주 **굵게**\r\n    > 인용\r\n".to_string(),
            // 재점검 2(2026-11-15): 닫히지 않은 괄호 제목(링크마다 문단 끝까지 훑는다)
            "[a](b (".repeat(10_000),
            "[a](b\r\n(".repeat(10_000),
            "[a](b (x)) ".repeat(4_000),
            "[a](b (\n\n".repeat(10_000),
            // 재점검 3(2026-11-15): 닫히지 않은 HTML 주석·처리 명령·CDATA·선언, 한 문단 안 강조·링크 줄기 수
            "x <!-- b ".repeat(10_000),
            "x <? b\n".repeat(5_000),
            "x <![CDATA[ b\r\n".repeat(5_000),
            format!("# h {}", "x <!X b ".repeat(5_000)),
            "x <!-- b --> ".repeat(10_000),
            "x <!-- b\n\n".repeat(10_000),
            "*a* ".repeat(6_000),
            "> *a* *b*\n".repeat(3_000),
            "[a](b)\n".repeat(6_000),
            "*a* *b*\n\n".repeat(6_000),
            "- *a* *b*\n".repeat(6_000),
            format!(">\n{}", "> *a* *b*\n>\n".repeat(6_000)),
        ];
        for s in &samples {
            assert_eq!(
                md_studio_preview::depth::too_deep(s),
                gpui_kit::base::text::markdown_too_deep(s),
                "{}",
                &s[..s.len().min(80)]
            );
        }
        assert!(md_studio_preview::depth::too_deep(&samples[1]) && !md_studio_preview::depth::too_deep(&samples[2]));
        // 새 입력이 실제로 양쪽을 다 지나는지(거절 10 · 통과 2— 둘이 같기만 하고 둘 다 틀리면 안 된다)
        let new = &samples[9..25];
        let judged: Vec<bool> = new.iter().map(|s| md_studio_preview::depth::too_deep(s)).collect();
        assert_eq!(judged, [true, true, true, false, true, true, true, true, true, true, true, false, true, true, false, false]);
        // 재점검 3: 거절 4·통과 2(닫힌 주석·빈 줄로 끊긴 주석) / 거절 3·통과 3(빈 줄·항목·빈 인용 줄로 나뉜 문단)
        let judged: Vec<bool> = samples[25..].iter().map(|s| md_studio_preview::depth::too_deep(s)).collect();
        assert_eq!(judged, [true, true, true, true, false, false, true, true, true, false, false, false]);
        // 재점검 4(2026-11-15): 선형이 된 괄호 제목 비용(공백 없는 `](` 250KB), 문단을 끊지 않는 줄·울타리가 아닌 울타리 줄·닫히지
        // 않은 앞맺음·BOM·표(행에서 끊지 않는다), 대괄호 상한 — (글, 거절인가)
        let body = "*a* *b*\n".repeat(3_000);
        let chat = |lines: usize| "[홍길동] [오후 3:12] 안녕하세요\n".repeat(lines);
        let recheck4: Vec<(String, bool)> = vec![
            ("](".repeat(125_000), true),
            ("](<".repeat(100_000), true),
            (format!("{}{}(", "](".repeat(50_000), " ".repeat(200_000)), true),
            ("#x *a* *b*\n".repeat(3_000), true),
            ("|*a* *b*\n".repeat(3_000), true),
            (format!("x\n{}", "2. *a* *b*\n".repeat(3_000)), true),
            (format!("x\n    ```\n{body}"), true),
            (format!("<div>\n```\n\n{body}"), true),
            (format!("<!--\n```\n-->\n{body}"), true),
            (format!("$$\n```\n$$\n{body}"), true),
            (format!("---\n```\n---\n{body}"), true),
            (format!("> ```\n{body}"), true),
            (format!("- x\n  ```\n{body}"), true),
            (format!("---\n{}", "- *a* *b*\n".repeat(3_000)), true),
            (format!("\u{feff}{}a\n", ">".repeat(10_000)), true),
            (format!("| a |\n> $$ x $$\n  # head\n| r1 | r2 |\n  |---|---|\n{}", "| *a* | *b* |\n".repeat(3_000)), true),
            (chat(11_000), true),
            (format!("{}\n[홍길동]: u\n", chat(2_600)), true),
            ("*a ".repeat(200_001), true),
            ((1..=6_000).map(|i| format!("{i}. *a* *b*\n")).collect(), false),
            ((1..=3_000).map(|i| format!("{i}. *a*\n   이어지는 줄 *b*\n")).collect(), false),
            (format!("```\n{}```\n", "a*b*c\n".repeat(6_000)), false),
            (format!("1. 단계\n   ```c\n{}   ```\n", "   *p = (*q) * a_b;\n".repeat(6_000)), false),
            (format!("| a | b |\n|---|---|\n{}", "| **a** | b |\n".repeat(4_000)), false),
            (chat(10_000), false),
            (format!("---\ntitle: t\n---\n{}", "- *a* *b*\n".repeat(6_000)), false),
        ];
        for (s, deep) in &recheck4 {
            let head: String = s.chars().take(40).collect();
            assert_eq!(md_studio_preview::depth::too_deep(s), *deep, "앱: {head:?}");
            assert_eq!(gpui_kit::base::text::markdown_too_deep(s), *deep, "포크: {head:?}");
        }
    }
}

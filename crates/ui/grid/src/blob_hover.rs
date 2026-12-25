//! BLOB 셀 마우스 올림 정보(`view`의 하위 모듈). 셀은 종류 아이콘만 그리고, 종류·크기는 여기서 보인다: 바이너리 셀에 마우스를
//! [`HOVER_DELAY`] 머물면 셀 근처 팝업에 `종류 · 크기` 한 줄(레지스트리 [`crate::blob::tooltip`]), 미리 보기를 내는 종류
//! ([`crate::blob::BlobKind::preview`], 지금은 인코딩된 이미지)면 그 위에 썸네일.
//!
//! - 디코드는 백그라운드(GPUI `Image::to_image_data`, 앱과 같은 디코더) → 최대 변 [`THUMB_BASE`]×2 장치 px 로 줄여
//!   원본 디코드 버퍼는 버린다. 최근 [`CACHE_MAX`]개 썸네일을 둔다(밀려나면 아틀라스에서도 지운다).
//! - 잘린 값(페이지 조회가 자른 불완전 이미지)·[`DECODE_MAX`] 넘는 값은 디코드하지 않고 글 + "두 번 눌러 전체 보기"만.
//!   디코드 중·실패면 글 한 줄만.
//! - 마우스가 셀을 벗어나거나 굴림·키 입력(커서 이동)·누르기·셀 편집·창 비활성이면 닫는다. 행 높이는 그대로.

use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use lumi_data::Value;
use lumi_theme::TextRoleExt as _;
use lumi_theme::layout;

use crate::blob::{self, BlobPreview, ImageKind};

use super::DataGrid;

/// 머무는 시간.
pub const HOVER_DELAY: Duration = Duration::from_millis(400);
/// 디코드할 최대 원본 크기.
pub const DECODE_MAX: usize = 8 * 1024 * 1024;
/// 썸네일 최대 변(UI 13px 기준 논리 px, 글꼴 크기에 비례).
const THUMB_BASE: f32 = 160.0;
/// 썸네일 캐시 수.
const CACHE_MAX: usize = 8;

/// 이미지 형식 → GPUI 형식(값 보기 대화상자와 그리드 미리 보기가 함께 쓴다).
pub fn blob_image_format(k: ImageKind) -> ImageFormat {
    match k {
        ImageKind::Png => ImageFormat::Png,
        ImageKind::Jpeg => ImageFormat::Jpeg,
        ImageKind::Gif => ImageFormat::Gif,
        ImageKind::Webp => ImageFormat::Webp,
        ImageKind::Bmp => ImageFormat::Bmp,
        ImageKind::Tiff => ImageFormat::Tiff,
        ImageKind::Ico => ImageFormat::Ico,
    }
}

/// 캐시 열쇠: 원천 행·열·길이·앞부분 해시(값이 바뀌면 다른 열쇠).
type Key = (usize, usize, usize, u64);

#[derive(Clone)]
enum Content {
    /// 썸네일을 만든다(원본 바이트).
    Image(ImageKind, Arc<Vec<u8>>),
    /// 글만(잘림·너무 큼).
    Note(SharedString),
}

#[derive(Clone)]
struct Target {
    cell: (usize, usize),
    /// 툴팁 한 줄(`종류 · 크기`).
    info: SharedString,
    /// 띄울 때의 커서(키로 움직이면 닫는다).
    cursor: crate::selection::CellPos,
    key: Key,
    pos: Point<Pixels>,
    scroll: (f32, f32),
    content: Content,
}

enum Thumb {
    Loading,
    Ready { image: Arc<RenderImage>, size: (f32, f32) },
    Failed,
}

/// 미리 보기 상태(그리드 하나에 하나).
#[derive(Default)]
pub(super) struct BlobHover {
    target: Option<Target>,
    shown: bool,
    epoch: u64,
    timer: Option<Task<()>>,
    /// 마지막으로 본 셀(화면 행, 열, 굴림 비트).
    checked: Option<(usize, usize, u32, u32)>,
    cache: Vec<(Key, Thumb)>,
    /// 마지막 그리기에서 그린 바이너리 아이콘(화면 행, 열, 자산 경로).
    pub(super) painted: std::rc::Rc<std::cell::RefCell<Vec<(usize, usize, &'static str)>>>,
}

/// 셀 안에 종류 아이콘을 그린다(열 정렬을 따른다, 좌우 `pad` 안, 세로 가운데). 크기는 `IconSize::Medium`(UI 13px 에서 14).
pub(super) fn paint_blob_icon(window: &mut Window, cx: &mut App, cell: Bounds<Pixels>, path: &'static str, color: Hsla, align: crate::data::Align, pad: f32) {
    let side = f32::from(layout::IconSize::Medium.px(cx)).min(f32::from(cell.size.height)).round();
    let (x0, w, y0, h) = (f32::from(cell.origin.x), f32::from(cell.size.width), f32::from(cell.origin.y), f32::from(cell.size.height));
    let avail = (w - pad * 2.0).max(0.0);
    if avail < side {
        return;
    }
    let x = match align {
        crate::data::Align::Left => x0 + pad,
        crate::data::Align::Right => x0 + pad + avail - side,
        crate::data::Align::Center => x0 + pad + (avail - side) / 2.0,
    };
    let y = y0 + ((h - side) / 2.0).round();
    let b = Bounds::new(point(px(x.round()), px(y)), size(px(side), px(side)));
    let _ = window.paint_svg(b, path.into(), None, TransformationMatrix::unit(), color, cx);
}

fn head_hash(b: &[u8]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    b[..b.len().min(blob::SNIFF_BYTES)].hash(&mut h);
    b[b.len().saturating_sub(64)..].hash(&mut h);
    h.finish()
}

/// 원본 크기를 최대 변 `max` 안으로(비율 유지, 키우지 않음).
fn fit(w: f32, h: f32, max: f32) -> (f32, f32) {
    let s = (max / w.max(h).max(1.0)).min(1.0);
    ((w * s).max(1.0), (h * s).max(1.0))
}

/// 백그라운드: 디코드 → 줄이기. (썸네일, 원본 크기)
fn make_thumb(kind: ImageKind, bytes: Arc<Vec<u8>>, svg: SvgRenderer, max_px: u32) -> Option<(Arc<RenderImage>, (f32, f32))> {
    let image = Image::from_bytes(blob_image_format(kind), bytes.as_ref().clone());
    let full = image.to_image_data(svg).ok()?;
    let size = full.size(0);
    let (w, h) = (size.width.0.max(0) as u32, size.height.0.max(0) as u32);
    if w == 0 || h == 0 {
        return None;
    }
    let raw = full.as_bytes(0)?.to_vec();
    let buf = image::RgbaImage::from_raw(w, h, raw)?;
    let (tw, th) = fit(w as f32, h as f32, max_px as f32);
    let small = if (tw as u32) < w { image::imageops::thumbnail(&buf, tw as u32, th as u32) } else { buf };
    Some((Arc::new(RenderImage::new([image::Frame::new(small)])), (w as f32, h as f32)))
}

impl DataGrid {
    /// 마우스 이동(끌기와 무관하게 늘): 미리 보기 대상 셀이 바뀌면 타이머를 다시 건다.
    pub(super) fn blob_hover_move(&mut self, pos: Point<Pixels>, inside: bool, window: &Window, cx: &mut Context<Self>) {
        let cell = (inside && self.drag.is_none() && self.editor.is_none() && window.is_window_active())
            .then(|| self.blob_cell_at(pos))
            .flatten();
        // 같은 셀 안 움직임은 값을 다시 보지 않는다(값 복사·판별은 셀이 바뀔 때만)
        let checked = cell.map(|c| (c.row, c.col, self.scroll_x.to_bits(), self.scroll_y.to_bits()));
        if checked.is_some() && checked == self.blob_hover.checked {
            return;
        }
        self.blob_hover.checked = checked;
        let target = cell.and_then(|c| self.blob_target(c, pos));
        match (&target, &self.blob_hover.target) {
            (Some(t), Some(old)) if t.cell == old.cell && t.key == old.key => return,
            (None, None) => return,
            _ => {}
        }
        self.blob_hover_close(cx);
        let Some(t) = target else { return };
        self.blob_hover.target = Some(t);
        let epoch = self.blob_hover.epoch;
        self.blob_hover.timer = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HOVER_DELAY).await;
            let _ = this.update(cx, |g, cx| g.blob_hover_fire(epoch, cx));
        }));
    }

    /// 미리 보기를 닫는다(굴림·키·누르기·편집 …).
    pub(super) fn blob_hover_close(&mut self, cx: &mut Context<Self>) {
        let h = &mut self.blob_hover;
        h.epoch += 1;
        h.timer = None;
        let was = h.shown;
        h.shown = false;
        h.target = None;
        h.checked = None;
        if was {
            cx.notify();
        }
    }

    /// 보이는 팝업(시험·자동화): `Some("image")` = 썸네일 + 글, `Some("note")` = 글 한 줄만(이미지가 아니거나 잘림·
    /// 디코드 중·실패), `None` = 팝업 없음(아직 머무는 중·바이너리 셀 아님).
    pub fn blob_preview_shown(&self) -> Option<&'static str> {
        if !self.blob_hover.shown {
            return None;
        }
        let t = self.blob_hover.target.as_ref()?;
        let ready = matches!(t.content, Content::Image(..))
            && self.blob_hover.cache.iter().any(|(k, th)| *k == t.key && matches!(th, Thumb::Ready { .. }));
        Some(if ready { "image" } else { "note" })
    }

    /// 마지막 그리기에서 그린 바이너리 아이콘(화면 행, 열, 자산 경로) — 시험·자동화.
    pub fn painted_blob_icons(&self) -> Vec<(usize, usize, &'static str)> {
        self.blob_hover.painted.borrow().clone()
    }

    /// 썸네일 캐시 수(시험: 최근 [`CACHE_MAX`]개만 둔다).
    pub fn blob_thumb_cache_len(&self) -> usize {
        self.blob_hover.cache.len()
    }

    /// 열린 팝업의 글(시험·자동화).
    pub fn blob_preview_text(&self) -> Option<SharedString> {
        self.blob_preview_shown()?;
        self.blob_hover.target.as_ref().map(|t| match &t.content {
            Content::Note(text) => text.clone(),
            Content::Image(..) => t.info.clone(),
        })
    }

    fn blob_cell_at(&self, pos: Point<Pixels>) -> Option<crate::selection::CellPos> {
        let l = &self.layout;
        let (x, y) = (f32::from(pos.x), f32::from(pos.y));
        let (vx, _, _) = l.vbar_track();
        let (_, hy, _) = l.hbar_track();
        if x < l.body_x() || x >= vx || y < l.body_y() || y >= hy.min(l.body_y() + l.body_h()) {
            return None;
        }
        if l.content_x(x, self.scroll_x) >= l.edges.total() || (y - l.body_y() + self.scroll_y) >= l.content_h(self.model.row_count()) {
            return None;
        }
        Some(self.cell_at(x, y))
    }

    fn blob_target(&self, cell: crate::selection::CellPos, pos: Point<Pixels>) -> Option<Target> {
        let src = self.model.source_row(cell.row)?;
        let Value::Bytes(bytes) = self.model.cell_value(cell.row, cell.col)? else { return None };
        let truncated = self.model.is_truncated(cell.row, cell.col);
        let key = (src, cell.col, bytes.len(), head_hash(&bytes));
        let info: SharedString = blob::tooltip(&bytes, truncated).into();
        let content = match blob::preview_of(&bytes) {
            Some(BlobPreview::EncodedImage(_)) if truncated || bytes.len() > DECODE_MAX => {
                let hint = blob::label("grid.blob.open_hint", "Double-click to view all");
                Content::Note(format!("{info} — {hint}").into())
            }
            Some(BlobPreview::EncodedImage(kind)) => Content::Image(kind, Arc::new(bytes)),
            None => Content::Note(info.clone()),
        };
        Some(Target { cell: (src, cell.col), info, cursor: self.model.cursor(), key, pos, scroll: (self.scroll_x, self.scroll_y), content })
    }

    fn blob_hover_fire(&mut self, epoch: u64, cx: &mut Context<Self>) {
        if self.blob_hover.epoch != epoch {
            return;
        }
        let Some(t) = self.blob_hover.target.clone() else { return };
        self.blob_hover.shown = true;
        if let Content::Image(kind, bytes) = t.content {
            let h = &mut self.blob_hover;
            if let Some(i) = h.cache.iter().position(|(k, _)| *k == t.key) {
                // 최근 것으로
                let e = h.cache.remove(i);
                h.cache.push(e);
            } else {
                self.blob_cache_put(t.key, Thumb::Loading, cx);
                let svg = cx.svg_renderer();
                let ui = lumi_theme::ui_font_size(cx).as_f32();
                let max_px = (layout::scale(ui, THUMB_BASE) * 2.0) as u32;
                let key = t.key;
                let job = cx.background_spawn(async move { make_thumb(kind, bytes, svg, max_px) });
                cx.spawn(async move |this, cx| {
                    let made = job.await;
                    let _ = this.update(cx, |g, cx| {
                        let thumb = match made {
                            Some((image, size)) => Thumb::Ready { image, size },
                            None => Thumb::Failed,
                        };
                        if let Some(slot) = g.blob_hover.cache.iter_mut().find(|(k, _)| *k == key) {
                            slot.1 = thumb;
                        } else if let Thumb::Ready { image, .. } = thumb {
                            cx.drop_image(image, None);
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        cx.notify();
    }

    fn blob_cache_put(&mut self, key: Key, thumb: Thumb, cx: &mut Context<Self>) {
        let cache = &mut self.blob_hover.cache;
        cache.retain(|(k, _)| *k != key);
        cache.push((key, thumb));
        while cache.len() > CACHE_MAX {
            if let (_, Thumb::Ready { image, .. }) = cache.remove(0) {
                cx.drop_image(image, None);
            }
        }
    }

    /// 팝업(그리드 render 에서). 마우스 자리 오른쪽 아래, 창 안으로.
    pub(super) fn render_blob_preview(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.blob_hover.shown {
            return None;
        }
        let t = self.blob_hover.target.clone()?;
        // 굴렸거나 편집을 시작했거나 창이 비활성이면 닫는다
        if t.scroll != (self.scroll_x, self.scroll_y)
            || t.cursor != self.model.cursor()
            || self.editor.is_some()
            || !window.is_window_active()
        {
            self.blob_hover.shown = false;
            self.blob_hover.target = None;
            self.blob_hover.checked = None;
            return None;
        }
        let ui = lumi_theme::ui_font_size(cx).as_f32();
        let max = layout::scale(ui, THUMB_BASE);
        let line = |text: SharedString| div().text_ui().max_w(px(max * 2.0)).child(text).into_any_element();
        let thumb = match &t.content {
            Content::Image(..) => match self.blob_hover.cache.iter().find(|(k, _)| *k == t.key).map(|(_, th)| th) {
                Some(Thumb::Ready { image, size }) => {
                    let (w, h) = fit(size.0, size.1, max);
                    Some(img(ImageSource::Render(image.clone())).w(px(w)).h(px(h)).object_fit(ObjectFit::Contain).into_any_element())
                }
                _ => None,
            },
            Content::Note(_) => None,
        };
        let text = match &t.content {
            Content::Note(text) => text.clone(),
            Content::Image(..) => t.info.clone(),
        };
        let body = div().flex().flex_col().gap(layout::gap_xs(cx)).children(thumb).child(line(text));
        let theme = cx.theme();
        let gap = layout::gap_md(cx);
        let popup = div()
            .debug_selector(|| "lumi-grid-blob-preview".into())
            .bg(theme.tokens.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.border)
            .shadow_md()
            .rounded(theme.radius)
            .p(layout::gap_sm(cx))
            .child(body);
        Some(
            deferred(anchored().position(t.pos + point(gap, gap)).snap_to_window_with_margin(layout::pad_x(cx)).child(popup))
                .with_priority(gpui_kit::base::POPUP_PRIORITY)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn fit_keeps_ratio_and_never_grows() {
        assert_eq!(fit(320.0, 160.0, 160.0), (160.0, 80.0));
        assert_eq!(fit(100.0, 400.0, 160.0), (40.0, 160.0));
        assert_eq!(fit(20.0, 10.0, 160.0), (20.0, 10.0));
    }
}

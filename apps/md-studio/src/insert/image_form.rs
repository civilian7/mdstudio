//! 그림 넣기 창(원본 `LumiMD.ImageForm` + `LumiMD.CropImage`): 파일을 고르고, **넣기 전에 눈으로 확인**하고,
//! 자르기·크기 바꾸기를 한 뒤 보여줄 텍스트와 함께 넣는다.
//!
//! 원본 규칙:
//! - 위에서부터 도구 줄(열기 | 전체 고르기·선택 해제·자르기 | 너비 × 높이·비율 유지·크기 적용 …… 원본으로) → 그림 → 보여줄 텍스트.
//!   파일 경로 칸·상태 줄·설명 라벨은 두지 않는다(실패만 알림).
//! - 창은 **바이트**를 돌려준다. 손대지 않았으면 원본 그대로, 손댔으면 원본 형식으로 다시 구운 것(확장자가 바뀔 수 있다).
//! - 자를 자리는 미리보기에서 **끌어 고른다**(셈은 `md_studio_insert::crop`). 손댄 뒤에는 선택을 지운다(옛 그림 좌표).
//! - 비율 유지: 너비가 주인, 높이가 따라온다. 크기 칸을 다시 적을 때는 따라오기를 잠시 끈다.
//! - SVG 에는 자르기·크기 바꾸기를 걸지 않는다. 읽히지 않는 그림으로는 [넣기]가 잠긴다.
//! - 사용자가 적은 대체 텍스트는 파일을 바꿔도 덮지 않는다(우리가 채운 값일 때만 새 이름으로).

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use md_studio_insert::crop::{self, Crop, Part, View};
use md_studio_insert::{image, image_edit};

/// 그림 넣기 창의 상태.
pub(super) struct ImageForm {
    path: Option<PathBuf>,
    /// 파일에서 읽은 맨 처음 바이트 — 「원본으로」가 되돌릴 자리.
    original: Arc<Vec<u8>>,
    /// 지금 바이트(손댔으면 다시 구운 것).
    data: Arc<Vec<u8>>,
    /// 확장자의 출처가 되는 이름(경로 없음).
    name: String,
    render: Option<Arc<RenderImage>>,
    crop: Crop,
    vector: bool,
    alt: Entity<InputState>,
    auto_alt: String,
    width_in: Entity<InputState>,
    height_in: Entity<InputState>,
    ratio: bool,
    /// 크기 칸을 우리가 적는 중(따라오기 끔).
    syncing: bool,
    canvas: Rc<Cell<Bounds<Pixels>>>,
    /// 판(그림을 읽을 때마다 올림 — 늦게 끝난 디코드를 버린다).
    generation: u64,
    _subs: Vec<Subscription>,
}

/// 결과(넣기를 눌렀을 때).
pub(super) struct Picked {
    pub alt: String,
    pub bytes: Vec<u8>,
    pub source_name: String,
}

fn gpui_format(bytes: &[u8], name: &str) -> ImageFormat {
    match md_studio_insert::webimages::image_extension("image/", bytes) {
        ".jpg" => ImageFormat::Jpeg,
        ".gif" => ImageFormat::Gif,
        ".webp" => ImageFormat::Webp,
        ".bmp" => ImageFormat::Bmp,
        ".ico" => ImageFormat::Ico,
        ".svg" => ImageFormat::Svg,
        ".png" => ImageFormat::Png,
        _ if image_edit::is_vector(name) => ImageFormat::Svg,
        _ if name.to_ascii_lowercase().ends_with(".tif") || name.to_ascii_lowercase().ends_with(".tiff") => ImageFormat::Tiff,
        _ => ImageFormat::Png,
    }
}

impl ImageForm {
    pub(super) fn new(path: Option<PathBuf>, alt: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let alt_in = cx.new(|cx| InputState::new(window, cx).placeholder(t!("ins.imgform.alt_placeholder")).default_value(alt));
        // 언어를 바꾸면 안내 글도 다시 건다(만들 때 한 번 넣은 글)
        lumi_shell::relocalize::track_placeholder(&alt_in, "ins.imgform.alt_placeholder", window, cx);
        let num = |window: &mut Window, cx: &mut Context<Self>| cx.new(|cx| InputState::new(window, cx));
        let width_in = num(window, cx);
        let height_in = num(window, cx);
        let sub = cx.subscribe_in(&width_in, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::Change) {
                this.width_changed(window, cx);
            }
        });
        let mut this = Self {
            path: None,
            original: Arc::default(),
            data: Arc::default(),
            name: String::new(),
            render: None,
            crop: Crop::default(),
            vector: false,
            alt: alt_in,
            auto_alt: String::new(),
            width_in,
            height_in,
            ratio: true,
            syncing: false,
            canvas: Rc::default(),
            generation: 0,
            _subs: vec![sub],
        };
        if let Some(p) = path {
            this.load(p, window, cx);
        }
        this
    }

    pub(super) fn alt_focus(&self, cx: &App) -> FocusHandle {
        self.alt.read(cx).focus_handle(cx)
    }

    /// 넣을 수 있으면 결과.
    pub(super) fn picked(&self, cx: &App) -> Option<Picked> {
        self.render.as_ref()?;
        Some(Picked { alt: self.alt.read(cx).value().trim().to_string(), bytes: self.data.as_ref().clone(), source_name: self.name.clone() })
    }

    fn live(&self) -> bool {
        self.render.is_some()
    }

    fn raster(&self) -> bool {
        self.live() && !self.vector
    }

    fn fail(&self, msg: String, window: &mut Window, cx: &mut App) {
        super::error(window, cx, msg);
    }

    /// 파일을 읽어 미리보기에 올린다.
    fn load(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        // 그림 한 장 상한(가져오기와 같은 `import_limits`) — 수 GB 파일을 메모리에 올리지 않게 읽기 전에 본다
        let max = md_studio_export::import_limits::MAX_IMAGE_BYTES;
        if let Ok(m) = std::fs::metadata(&path)
            && m.len() > max
        {
            let msg = t!("ins.image.too_large", size = (m.len() >> 20) as i64, image_mb = (max >> 20) as i64);
            self.fail(msg, window, cx);
            return;
        }
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                let msg = if path.exists() {
                    t!("ins.imgform.read_failed", message = e.to_string())
                } else {
                    t!("ins.imgform.missing", path = path.display().to_string())
                };
                self.fail(msg, window, cx);
                return;
            }
        };
        let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        self.vector = image_edit::is_vector(&name);
        self.original = Arc::new(bytes);
        self.data = self.original.clone();
        self.name = name;
        // 사용자가 적은 글은 덮지 않는다 — 우리가 채운 값 그대로일 때만
        let stem = path.file_stem().map(|s| image::sanitize_name_part(&s.to_string_lossy())).unwrap_or_default();
        let cur = self.alt.read(cx).value().trim().to_string();
        if cur.is_empty() || cur == self.auto_alt {
            self.auto_alt = stem.clone();
            self.alt.update(cx, |s, cx| s.set_value(stem, window, cx));
        }
        self.path = Some(path);
        self.decode(window, cx);
    }

    /// 지금 바이트를 그릴 그림으로 푼다(백그라운드).
    fn decode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.render = None;
        let bytes = self.data.as_ref().clone();
        let format = gpui_format(&bytes, &self.name);
        let svg = cx.svg_renderer();
        let task = cx.background_spawn(async move { Image::from_bytes(format, bytes).to_image_data(svg).ok() });
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let render = task.await;
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |f, cx| {
                    if f.generation != generation {
                        return;
                    }
                    match render.filter(|r| r.size(0).width.0 > 0 && r.size(0).height.0 > 0) {
                        Some(r) => {
                            let s = r.size(0);
                            f.crop = Crop::new(s.width.0 as u32, s.height.0 as u32);
                            f.render = Some(r);
                            f.sync_size(window, cx);
                        }
                        None => {
                            // 디코드 실패는 오류가 아니라 「크기 0」으로 온다 — 이름만 .png 인 파일을 넣지 않게
                            f.fail(t!("ins.imgform.not_image"), window, cx);
                        }
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    /// 크기 칸을 지금 그림 크기로(비율 따라오기는 잠시 끈다). 선택은 지운다.
    fn sync_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.crop.clear();
        let (w, h) = self.crop.image_size();
        self.syncing = true;
        self.width_in.update(cx, |s, cx| s.set_value(w.to_string(), window, cx));
        self.height_in.update(cx, |s, cx| s.set_value(h.to_string(), window, cx));
        self.syncing = false;
    }

    fn width_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.syncing || !self.ratio || !self.raster() {
            return;
        }
        let Ok(w) = self.width_in.read(cx).value().trim().parse::<u32>() else { return };
        if w == 0 {
            return;
        }
        let (iw, ih) = self.crop.image_size();
        let h = crop::ratio_height(w, iw, ih);
        self.syncing = true;
        self.height_in.update(cx, |s, cx| s.set_value(h.to_string(), window, cx));
        self.syncing = false;
    }

    fn open_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filters = vec![
            FileTypeFilter {
                name: t!("ins.image.filter").into(),
                extensions: ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg"].iter().map(|s| s.to_string()).collect(),
            },
            FileTypeFilter { name: t!("ins.image.filter_all").into(), extensions: Vec::new() },
        ];
        let rx = cx.prompt_for_paths_filtered(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None }, filters);
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = handle.update(cx, |_, window, cx| {
                let _ = this.update(cx, |f, cx| f.load(path, window, cx));
            });
        })
        .detach();
    }

    fn apply(&mut self, op: Op, window: &mut Window, cx: &mut Context<Self>) {
        if !self.raster() {
            return;
        }
        let result = match op {
            Op::Revert => {
                self.data = self.original.clone();
                self.name = self.path.as_ref().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.decode(window, cx);
                return;
            }
            Op::Crop => {
                if !self.crop.has_selection() {
                    return;
                }
                image_edit::crop(&self.data, &self.name, self.crop.selection())
            }
            Op::Resize => {
                let read = |e: &Entity<InputState>| e.read(cx).value().trim().parse::<u32>().ok();
                let (Some(w), Some(h)) = (read(&self.width_in), read(&self.height_in)) else {
                    self.fail(t!("ins.imgform.bad_size", max = image_edit::MAX_EDGE), window, cx);
                    return;
                };
                image_edit::resize(&self.data, &self.name, w, h)
            }
        };
        match result {
            Ok(Some(b)) => {
                self.data = Arc::new(b.bytes);
                self.name = b.source_name;
                self.decode(window, cx);
            }
            Ok(None) => {}
            Err(image_edit::EditError::BadSize) => self.fail(t!("ins.imgform.bad_size", max = image_edit::MAX_EDGE), window, cx),
            Err(e) => self.fail(t!("ins.imgform.edit_failed", message = e.to_string()), window, cx),
        }
        cx.notify();
    }

    /// 지금 그림이 놓인 화면 자리(창 좌표).
    fn view(&self) -> View {
        let b = self.canvas.get();
        let area = View { x: f32::from(b.origin.x), y: f32::from(b.origin.y), w: f32::from(b.size.width), h: f32::from(b.size.height) };
        let (w, h) = self.crop.image_size();
        crop::fit(area, w, h)
    }

    fn pt(p: Point<Pixels>) -> (f32, f32) {
        (f32::from(p.x), f32::from(p.y))
    }
}

#[derive(Clone, Copy)]
enum Op {
    Crop,
    Resize,
    Revert,
}

fn cursor_of(part: Option<Part>) -> CursorStyle {
    match part.map(Part::cursor).unwrap_or(crop::Cursor::Cross) {
        crop::Cursor::Default | crop::Cursor::Cross => CursorStyle::Crosshair,
        crop::Cursor::Move => CursorStyle::ClosedHand,
        crop::Cursor::EastWest => CursorStyle::ResizeLeftRight,
        crop::Cursor::NorthSouth => CursorStyle::ResizeUpDown,
        crop::Cursor::NwSe => CursorStyle::ResizeUpLeftDownRight,
        crop::Cursor::NeSw => CursorStyle::ResizeUpRightDownLeft,
    }
}

fn bounds_of(v: View) -> Bounds<Pixels> {
    Bounds::new(point(px(v.x), px(v.y)), size(px(v.w.max(0.0)), px(v.h.max(0.0))))
}

impl Render for ImageForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let raster = self.raster();
        let picked = raster && self.crop.has_selection();
        let tool = |id: &'static str, icon: Lucide, tip: String, enabled: bool, op: Option<Op>, cx: &mut Context<Self>| {
            lumi_shell::chrome::icon_chip(id, icon, lumi_theme::layout::IconSize::Medium, cx).tooltip(tip).disabled(!enabled).on_click(cx.listener(move |f, _, window, cx| match op {
                Some(op) => f.apply(op, window, cx),
                None => f.open_file(window, cx),
            }))
        };
        let select_all = lumi_shell::chrome::icon_chip("md-img-all", Lucide::SquareDashed, lumi_theme::layout::IconSize::Medium, cx).tooltip(t!("ins.imgform.select_all")).disabled(!raster).on_click(
            cx.listener(|f, _, _, cx| {
                f.crop.select_all();
                cx.notify();
            }),
        );
        let clear = lumi_shell::chrome::icon_chip("md-img-clear", Lucide::X, lumi_theme::layout::IconSize::Medium, cx).tooltip(t!("ins.imgform.clear")).disabled(!picked).on_click(cx.listener(
            |f, _, _, cx| {
                f.crop.clear();
                cx.notify();
            },
        ));
        let sep = || div().w(px(1.)).h(px(16.)).bg(theme.border);
        let bar = h_flex()
            .gap_1()
            .items_center()
            // 시험 선택자: 「따라하기」 시나리오가 사람처럼 [그림 파일 열기]를 누른다(docs/100)
            .child(tool("md-img-open", Lucide::FolderOpen, t!("ins.imgform.open"), true, None, cx).debug_selector(|| "md-img-open".into()))
            .child(sep())
            .child(select_all)
            .child(clear)
            .child(tool("md-img-crop", Lucide::Crop, t!("ins.imgform.crop"), picked, Some(Op::Crop), cx))
            .child(sep())
            .child(div().w(px(64.)).child(Input::new(&self.width_in).small().disabled(!raster)))
            .child(div().text_color(theme.muted_foreground).child("×"))
            .child(div().w(px(64.)).child(Input::new(&self.height_in).small().disabled(!raster)))
            .child(Checkbox::new("md-img-ratio").small().label(t!("ins.imgform.ratio")).checked(self.ratio).disabled(!raster).on_click(cx.listener(
                |f, c: &bool, _, cx| {
                    f.ratio = *c;
                    cx.notify();
                },
            )))
            .child(tool("md-img-resize", Lucide::Expand, t!("ins.imgform.resize"), raster, Some(Op::Resize), cx))
            .child(div().flex_1())
            .child(tool("md-img-revert", Lucide::Undo2, t!("ins.imgform.revert"), raster, Some(Op::Revert), cx));

        let render = self.render.clone();
        let crop_state = self.crop.clone();
        let canvas_cell = self.canvas.clone();
        let accent = theme.primary;
        let picture = canvas(
            move |b, _, _| canvas_cell.set(b),
            move |b, _, window, _| {
                let Some(r) = render else { return };
                let (w, h) = crop_state.image_size();
                let area = View { x: f32::from(b.origin.x), y: f32::from(b.origin.y), w: f32::from(b.size.width), h: f32::from(b.size.height) };
                let v = crop::fit(area, w, h);
                let vb = bounds_of(v);
                let _ = window.paint_image(vb, vb, Corners::default(), r, 0, false);
                if !crop_state.has_selection() {
                    return;
                }
                let s = crop_state.to_view(v, crop_state.selection());
                let shade = hsla(0., 0., 0., crop::SHADE_ALPHA);
                // 바깥을 네 조각으로 덮어 고른 자리를 드러낸다
                for piece in [
                    View { x: v.x, y: v.y, w: v.w, h: s.y - v.y },
                    View { x: v.x, y: s.y + s.h, w: v.w, h: v.y + v.h - (s.y + s.h) },
                    View { x: v.x, y: s.y, w: s.x - v.x, h: s.h },
                    View { x: s.x + s.w, y: s.y, w: v.x + v.w - (s.x + s.w), h: s.h },
                ] {
                    window.paint_quad(fill(bounds_of(piece), shade));
                }
                // 삼분할 선
                let guide = hsla(0., 0., 1., 0.35);
                for i in 1..3 {
                    let x = s.x + s.w * i as f32 / 3.0;
                    let y = s.y + s.h * i as f32 / 3.0;
                    window.paint_quad(fill(bounds_of(View { x, y: s.y, w: 1.0, h: s.h }), guide));
                    window.paint_quad(fill(bounds_of(View { x: s.x, y, w: s.w, h: 1.0 }), guide));
                }
                window.paint_quad(outline(bounds_of(s), accent, BorderStyle::Solid));
                // 손잡이: 흰 바탕에 강조색 테두리, 얹힌 것은 강조색으로 채움
                for part in crop::HANDLES {
                    if let Some(hb) = crop_state.handle_rect(v, part, crop::HANDLE_SIZE) {
                        let bg = if crop_state.hot() == Some(part) { accent } else { white() };
                        window.paint_quad(fill(bounds_of(hb), bg));
                        window.paint_quad(outline(bounds_of(hb), accent, BorderStyle::Solid));
                    }
                }
            },
        )
        .size_full();

        let hot = if self.crop.dragging() { None } else { self.crop.hot() };
        let preview = div()
            .id("md-img-preview")
            .flex_1()
            .min_h(px(260.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.muted)
            .when(raster, |d| d.cursor(cursor_of(hot)))
            // 그림을 다 읽었다(시험이 기다리는 표지)
            .when(self.live(), |d| d.debug_selector(|| "md-img-loaded".into()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|f, e: &MouseDownEvent, _, cx| {
                    if f.raster() && f.crop.mouse_down(f.view(), Self::pt(e.position)) {
                        cx.notify();
                    }
                }),
            )
            .on_mouse_move(cx.listener(|f, e: &MouseMoveEvent, _, cx| {
                if f.raster() && f.crop.mouse_move(f.view(), Self::pt(e.position)) {
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|f, e: &MouseUpEvent, _, cx| {
                    f.crop.mouse_up(f.view(), Self::pt(e.position));
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|f, e: &MouseUpEvent, _, cx| {
                    f.crop.mouse_up(f.view(), Self::pt(e.position));
                    cx.notify();
                }),
            )
            .child(picture);

        v_flex()
            .gap(dialog_kit::row_gap(cx))
            .h(px(520.))
            .child(bar)
            .child(preview)
            .child(dialog_kit::field_row(t!("ins.imgform.alt"), LabelWidth::Short, Input::new(&self.alt).small(), cx))
    }
}

/// 그림 넣기 창을 연다. `path`가 있으면 그 파일로 시작한다. `on_pick`은 [넣기]를 눌렀을 때.
pub(super) fn open(path: Option<PathBuf>, alt: String, on_pick: impl Fn(Picked, &mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ImageForm::new(path, alt, window, cx));
    let first = view.read(cx).alt_focus(cx);
    let weak = view.downgrade();
    let on_pick = Rc::new(on_pick);
    let form = dialog_kit::form_dialog("HelpInsertImage", || t!("ins.imgform.title").into())
        .width(DialogWidth::Xxl)
        .initial_focus(first)
        .on_submit(move |window, cx| {
            let Some(v) = weak.upgrade() else { return true };
            // 읽히지 않은 그림으로는 닫을 수 없다
            let Some(p) = v.read(cx).picked(cx) else { return false };
            on_pick(p, window, cx);
            true
        });
    let submit = form.submitter();
    form.open(window, cx, move |d, _, cx| {
        d.child(
            v_flex().gap(dialog_kit::row_gap(cx)).child(view.clone()).child(
                dialog_kit::button_row(cx)
                    .ok(submit.button("md-imgf-ok", t!("common.ok")).debug_selector(|| "md-imgf-ok".into()))
                    .cancel(dialog_kit::cancel_button("md-imgf-cancel")),
            ),
        )
    });
}


// lumiStudio: 새 파일 (2026-11-06) — 대화상자 캡션바(실제 창 제목 표시줄 모양) 시험
//! lumiStudio: the dialog caption bar must look and behave like a real window caption.
//!
//! Checked on what was actually painted (`Window::rendered_quads`): the bar spans the surface
//! inside its 1px border, is the main title bar's height and colour, has a one-edge bottom line,
//! and its close button sits at the right end, turns `danger` on hover, closes the dialog, and
//! does not start a drag. A dialog with neither title nor close button keeps no caption.
//!
//! (The crate's lib unit tests do not build — a text fixture is missing — so this lives here.)

#[cfg(feature = "gpui-fast")]
extern crate gpui_fast as gpui;

use gpui::{
    AppContext as _, Background, Bounds, Context, Hsla, InteractiveElement as _, IntoElement,
    Modifiers, MouseButton,
    ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext, Window,
    div, point, px, size,
};
use gpui_component::{
    ActiveTheme as _, Root, TITLE_BAR_HEIGHT, WindowExt as _,
    dialog::{CAPTION_CLOSE_WIDTH, DialogFooter},
};

struct Host;

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn window(cx: &mut TestAppContext, w: f32, h: f32) -> &mut VisualTestContext {
    cx.update(|cx| {
        gpui_component::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, vcx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Host);
        Root::new(view, window, cx)
    });
    vcx.simulate_resize(size(px(w), px(h)));
    draw(vcx);
    vcx
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Option<Bounds<Pixels>> {
    draw(cx);
    cx.debug_bounds(selector)
}

fn dialogs(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| window.has_active_dialog(cx) as usize)
}

/// Device-pixel bounds → logical, for comparing with `debug_bounds`.
fn quads_with_bg(cx: &mut VisualTestContext, color: Hsla) -> Vec<Bounds<Pixels>> {
    draw(cx);
    cx.update(|window, _| {
        let scale = window.scale_factor();
        window
            .rendered_quads()
            .into_iter()
            .filter(|q| q.background == Background::from(color))
            .map(|q| {
                Bounds::new(
                    point(px(q.bounds.origin.x.0 / scale), px(q.bounds.origin.y.0 / scale)),
                    size(px(q.bounds.size.width.0 / scale), px(q.bounds.size.height.0 / scale)),
                )
            })
            .collect()
    })
}

fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() < px(0.6)
}

fn open_titled(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.open_dialog(cx, |dialog, _, _| {
            dialog
                .title("캡션 시험")
                .child("본문")
                .footer(DialogFooter::new().child(div().h(px(28.)).w(px(88.)).debug_selector(|| "probe-footer".into())))
        })
    });
    draw(cx);
}

#[gpui::test]
fn caption_spans_the_top_with_title_bar_height_colour_and_one_line(cx: &mut TestAppContext) {
    let cx = window(cx, 1000., 800.);
    open_titled(cx);
    let surface = bounds(cx, "dialog-0").expect("대화상자");
    let caption = bounds(cx, "dialog-caption-0").expect("캡션바");
    // 표면 테두리(1px) 안쪽 가장자리까지 꽉 찬다
    assert!(near(caption.left(), surface.left() + px(1.)), "{caption:?} / {surface:?}");
    assert!(near(caption.top(), surface.top() + px(1.)), "{caption:?} / {surface:?}");
    assert!(near(caption.right(), surface.right() - px(1.)), "{caption:?} / {surface:?}");
    assert_eq!(caption.size.height, TITLE_BAR_HEIGHT, "메인 창 제목 표시줄과 같은 높이");

    // 실제로 그린 캡션 바탕 = 테마 title_bar(창이 비활성이면 섞은 색 — 시험 창의 활성 여부를 따른다)
    let (active, title_bar, border, bg) = cx.update(|window, cx| {
        let t = cx.theme();
        (window.is_window_active(), t.title_bar, t.title_bar_border, t.background)
    });
    let want_bg = if active { title_bar } else { title_bar.blend(bg.opacity(0.7)) };
    let painted = quads_with_bg(cx, want_bg);
    assert!(
        painted.iter().any(|b| near(b.top(), caption.top()) && near(b.size.height, caption.size.height) && near(b.size.width, caption.size.width)),
        "캡션 바탕 사각형이 없다: {painted:?} / {caption:?}"
    );
    // 아래 선: 아래 한 변만 1px, title_bar_border 색
    let line = cx.update(|window, _| {
        let scale = window.scale_factor();
        window.rendered_quads().into_iter().find(|q| {
            (q.bounds.size.height.0 / scale - TITLE_BAR_HEIGHT.as_f32()).abs() < 0.6
                && (q.border_widths.bottom.0 / scale - 1.).abs() < 0.01
                && q.border_widths.top.0 == 0.
                && q.border_widths.left.0 == 0.
                && q.border_widths.right.0 == 0.
                && q.border_color == border
        })
    });
    assert!(line.is_some(), "캡션 아래 1px 선(한 변)이 없다");

    // 제목은 캡션 안 왼쪽
    let title = bounds(cx, "dialog-caption-title-0").expect("제목");
    assert!(title.top() >= caption.top() && title.bottom() <= caption.bottom(), "{title:?} / {caption:?}");
    assert!(title.left() < caption.left() + px(16.), "왼쪽 정렬: {title:?}");

    // 닫기 단추는 오른쪽 끝, 캡션 높이 × 46
    let close = bounds(cx, "dialog-close-0").expect("닫기 단추");
    assert!(near(close.right(), caption.right()), "{close:?} / {caption:?}");
    assert!(near(close.top(), caption.top()), "{close:?} / {caption:?}");
    assert_eq!(close.size, size(CAPTION_CLOSE_WIDTH, TITLE_BAR_HEIGHT));
    // 제목 칸은 닫기 단추 밑으로 들어가지 않는다
    assert!(title.right() <= close.left() + px(0.5), "{title:?} / {close:?}");

    // 본문·꼬리는 캡션 아래
    let footer = bounds(cx, "probe-footer").expect("꼬리");
    assert!(footer.top() > caption.bottom(), "{footer:?}");
    assert!(footer.bottom() <= surface.bottom(), "{footer:?} / {surface:?}");
}

#[gpui::test]
fn close_button_turns_danger_on_hover_and_closes(cx: &mut TestAppContext) {
    let cx = window(cx, 1000., 800.);
    open_titled(cx);
    let close = bounds(cx, "dialog-close-0").expect("닫기 단추");
    let danger = cx.update(|_, cx| cx.theme().danger);
    assert!(
        !quads_with_bg(cx, danger).iter().any(|b| near(b.left(), close.left())),
        "평소에는 투명"
    );
    cx.simulate_mouse_move(close.center(), None, Modifiers::none());
    let hovered = quads_with_bg(cx, danger);
    assert!(
        hovered.iter().any(|b| near(b.left(), close.left()) && near(b.top(), close.top()) && near(b.size.width, close.size.width)),
        "마우스 올림 = danger 바탕: {hovered:?} / {close:?}"
    );
    cx.simulate_click(close.center(), Modifiers::none());
    draw(cx);
    assert_eq!(dialogs(cx), 0, "닫기 단추로 닫힌다");
}

fn drag(cx: &mut VisualTestContext, from: gpui::Point<Pixels>, by: gpui::Point<Pixels>) {
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let to = point(from.x + by.x, from.y + by.y);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    draw(cx);
}

#[gpui::test]
fn the_whole_caption_drags_but_the_close_button_does_not(cx: &mut TestAppContext) {
    let cx = window(cx, 1000., 800.);
    open_titled(cx);
    let s0 = bounds(cx, "dialog-0").unwrap();
    let close = bounds(cx, "dialog-close-0").unwrap();
    // 제목 글자가 없는 빈 곳(닫기 단추 바로 왼쪽)을 끈다
    let empty = point(close.left() - px(20.), close.center().y);
    drag(cx, empty, point(px(40.), px(25.)));
    let s1 = bounds(cx, "dialog-0").unwrap();
    assert!(near(s1.left(), s0.left() + px(40.)) && near(s1.top(), s0.top() + px(25.)), "{s0:?} → {s1:?}");

    // 닫기 단추 위에서 누르고 단추 밖에서 떼면: 움직이지 않고 닫히지도 않는다
    let close = bounds(cx, "dialog-close-0").unwrap();
    drag(cx, close.center(), point(px(-120.), px(60.)));
    let s2 = bounds(cx, "dialog-0").expect("닫히지 않았다");
    assert_eq!(s2.origin, s1.origin, "닫기 단추에서는 끌기가 시작되지 않는다");
}

#[gpui::test]
fn untitled_dialogs_keep_a_caption_only_with_a_close_button(cx: &mut TestAppContext) {
    let cx = window(cx, 1000., 800.);
    // 제목 없음 + 닫기 단추(기본) → 빈 캡션 + ×
    cx.update(|window, cx| window.open_dialog(cx, |d, _, _| d.child("본문")));
    draw(cx);
    assert!(bounds(cx, "dialog-caption-0").is_some(), "닫기 단추가 있으면 캡션을 그린다");
    assert!(bounds(cx, "dialog-close-0").is_some());
    cx.update(|window, cx| window.close_all_dialogs(cx));
    draw(cx);

    // 제목도 닫기 단추도 없음(명령 팔레트) → 캡션 없음
    cx.update(|window, cx| window.open_dialog(cx, |d, _, _| d.close_button(false).p_0().child("팔레트")));
    draw(cx);
    assert!(bounds(cx, "dialog-0").is_some());
    assert!(bounds(cx, "dialog-caption-0").is_none(), "제목·닫기 단추가 없으면 캡션 없음");
    assert!(bounds(cx, "dialog-close-0").is_none());
}

#[gpui::test]
fn alert_title_goes_to_the_caption_without_a_close_button(cx: &mut TestAppContext) {
    let cx = window(cx, 1000., 800.);
    cx.update(|window, cx| {
        window.open_alert_dialog(cx, |a, _, _| a.title("지울까요?").description("되돌릴 수 없습니다.").confirm())
    });
    draw(cx);
    let caption = bounds(cx, "dialog-caption-0").expect("경고 대화상자도 캡션");
    let title = bounds(cx, "dialog-caption-title-0").unwrap();
    assert!(title.top() >= caption.top() && title.bottom() <= caption.bottom());
    assert!(bounds(cx, "dialog-close-0").is_none(), "경고 대화상자는 기본으로 × 없음(close_button(false))");
}

#[gpui::test]
fn a_tall_dialog_keeps_its_caption_and_footer_inside_a_small_window(cx: &mut TestAppContext) {
    let cx = window(cx, 400., 300.);
    cx.update(|window, cx| {
        window.open_dialog(cx, |d, _, _| {
            d.w(px(800.))
                .title("큰 대화상자")
                .child(div().h(px(1000.)).child("긴 본문"))
                .footer(div().h(px(32.)).debug_selector(|| "probe-footer".into()))
        })
    });
    draw(cx);
    let surface = bounds(cx, "dialog-0").unwrap();
    let caption = bounds(cx, "dialog-caption-0").unwrap();
    let footer = bounds(cx, "probe-footer").unwrap();
    assert!(surface.bottom() <= px(300. - 16.) + px(0.5), "창 안: {surface:?}");
    assert_eq!(caption.size.height, TITLE_BAR_HEIGHT, "캡션은 줄지 않는다");
    assert!(near(caption.top(), surface.top() + px(1.)));
    assert!(footer.bottom() <= surface.bottom(), "꼬리가 잘리지 않는다: {footer:?} / {surface:?}");
}

#[gpui::test]
fn inactive_window_dims_the_caption(cx: &mut TestAppContext) {
    let cx = window(cx, 1000., 800.);
    open_titled(cx);
    cx.deactivate_window();
    draw(cx);
    let (active, title_bar, bg) = cx.update(|window, cx| {
        let t = cx.theme();
        (window.is_window_active(), t.title_bar, t.background)
    });
    assert!(!active, "시험 창을 비활성으로 만들었다");
    let caption = bounds(cx, "dialog-caption-0").unwrap();
    let dimmed = quads_with_bg(cx, title_bar.blend(bg.opacity(0.7)));
    assert!(
        dimmed.iter().any(|b| near(b.top(), caption.top()) && near(b.size.width, caption.size.width)),
        "비활성 창은 캡션 바탕을 흐린다: {dimmed:?}"
    );
}

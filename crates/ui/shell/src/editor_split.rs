//! 편집기 나누기 엔진(앱 공용 — SQLStudio 콘솔·스크립트, MDStudio 문서 탭): 같은 문서를 한 탭 안에서 위아래·좌우 두 칸으로 본다.
//! SQLStudio 에 있던 것을 옮겼다(2026-11-11 — MDStudio 가 같은 코드를 줄여 베껴 갖고 있었다). 명세는 docs/49.
//!
//! - 글·실행 취소는 하나: 포크 미러(`EditorState::link_split_panes`, `input/base/mirror.rs`)가 한쪽 편집을 다른 칸에 곧바로 옮기고
//!   실행 취소 기록은 **주 칸**(탭이 처음 만든 편집기) 하나다. 둘째 칸의 Ctrl+Z 는 주 칸 기록으로 넘어간다.
//! - 칸마다 따로: 캐럿·선택·여러 캐럿·열 블록·스크롤·접힘·찾기 패널.
//! - 문서 꾸밈은 두 칸 모두: 북마크는 어느 칸에서 바꿔도 다른 칸에(문서 단위). 앱이 고르면([`SplitHost::SHARE_ANNOTATIONS`])
//!   진단·코드 렌즈·거터 단추·언어 공급자도 주 칸 것을 둘째 칸에 옮겨 쓴다. 범위·글자 꾸밈은 [`MirrorRangeDecos`]·[`MirrorTextDecos`].
//! - 명령 대상: 캐럿·선택을 쓰는 명령은 **일하던 칸**(마지막으로 초점을 둔 칸 — [`EditorSplit::active`]), 문서 일은 주 칸.
//! - 칸은 둘까지. 새 칸은 위(위아래)·오른쪽(좌우)에 생기고 원래 칸이 보던 자리를 보인다. 분할선은 1px, 끌어 비율,
//!   **두 번 누르면 합치기**(일하던 칸 보기가 남음), 끝까지 밀면 남는 칸 보기가 남는다. 세션에 저장하지 않는다.
//! - 명령 등록·키·메뉴 자리·"나눠도 되는가"는 앱이 한다([`toggle`]·[`unsplit`]·[`render`] 를 부른다).

use gpui_kit::component::input::{EditorState, RangeDecoration, RangeDecorationCollection, TextDecoration, TextDecorationCollection};
use gpui_kit::component::{ActiveTheme as _, InteractiveElementExt as _, h_flex, v_flex};
use gpui_kit::*;
use lumi_theme::layout;

/// 칸이 이보다 작아지게 분할선을 밀면 그 칸을 거두고 합친다(원본 40px, 96 DPI 논리 px).
pub const COLLAPSE_PX: f32 = 40.;

/// 나누는 방향. 이름은 원본 그대로 "칸이 놓이는 방향"(선이 아니라).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitDir {
    /// 위아래(가로 분할선). 새 칸은 위.
    Down,
    /// 좌우(세로 분할선). 새 칸은 오른쪽.
    Right,
}

/// 두 칸 중 어느 쪽.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// 탭이 처음 만든 편집기(문서 기록을 쥔다).
    Primary,
    /// 나눌 때 만든 둘째 칸.
    Secondary,
}

/// 분할선 끌기 표지(그 탭의 분할만 받는다).
#[derive(Clone)]
pub struct DragEditorSplit(pub EntityId);

/// 끄는 동안 마우스 밑에 그릴 것(없음).
pub struct SplitDragGhost;

impl Render for SplitDragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// 탭이 쥐는 나누기 상태.
pub struct EditorSplit {
    secondary: Option<Entity<EditorState>>,
    dir: SplitDir,
    active: Pane,
    /// 앞 칸(위아래 = 위 = 둘째 칸, 좌우 = 왼쪽 = 주 칸)이 차지하는 비율.
    ratio: f32,
    /// 북마크 판(주 칸, 둘째 칸) — 마지막으로 맞춘 때.
    marks: (u64, u64),
    /// 칸 영역(창 좌표, 끄는 동안 비율 계산).
    bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    _subs: Vec<Subscription>,
}

impl Default for EditorSplit {
    fn default() -> Self {
        Self {
            secondary: None,
            dir: SplitDir::Down,
            active: Pane::Primary,
            ratio: 0.5,
            marks: (0, 0),
            bounds: Default::default(),
            _subs: Vec::new(),
        }
    }
}

/// 나누기를 쓰는 탭. 주 칸 편집기와 나누기 상태를 내주고, 둘째 칸을 만들고 꾸민다.
pub trait SplitHost: Sized + 'static {
    fn split_state(&self) -> &EditorSplit;
    fn split_state_mut(&mut self) -> &mut EditorSplit;
    /// 주 칸(문서) 편집기.
    fn primary_editor(&self) -> &Entity<EditorState>;
    /// 주 칸의 진단·코드 렌즈·거터 단추·언어 공급자(완성·마우스 설명·정의·빠른 수정)를 둘째 칸에 옮겨 쓰는가.
    /// 거짓이면 북마크만 맞춘다(둘째 칸이 제 것을 스스로 갖추는 편집기 — MDStudio).
    const SHARE_ANNOTATIONS: bool = true;
    /// 나눠도 되는가(안 되면 까닭을 알리고 거짓). 이미 나뉜 것을 합치거나 방향을 바꿀 때는 묻지 않는다.
    fn can_split(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> bool {
        true
    }
    /// 주 칸과 같은 선택지(언어·줄 번호·구역 접기 등)로 새 편집기를 만든다(글은 나누기가 넣는다).
    fn build_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<EditorState>;
    /// 둘째 칸에 탭만의 처리기·꾸밈을 단다(렌즈·거터 단추 처리기, 연동 편집, 북마크 칸 누르기, 꾸밈 모음).
    fn attach_secondary(&mut self, pane: &Entity<EditorState>, window: &mut Window, cx: &mut Context<Self>);
    /// 둘째 칸을 거두기 직전(꾸밈 모음 풀기).
    fn detach_secondary(&mut self, cx: &mut Context<Self>);
    /// 일하던 칸이 바뀌었다(머리 줄 정보·문장 상자를 그 칸에 맞춘다).
    fn active_pane_changed(&mut self, cx: &mut Context<Self>);
    /// 둘째 칸이 바뀌었다(캐럿 이동 등 — 문장 상자를 일하던 칸 캐럿에 맞출 때).
    fn secondary_notified(&mut self, _cx: &mut Context<Self>) {}
}

impl EditorSplit {
    pub fn is_split(&self) -> bool {
        self.secondary.is_some()
    }

    /// 나뉜 방향(나뉘지 않았으면 `None`).
    pub fn dir(&self) -> Option<SplitDir> {
        self.secondary.as_ref().map(|_| self.dir)
    }

    pub fn active_pane(&self) -> Pane {
        if self.secondary.is_some() { self.active } else { Pane::Primary }
    }

    pub fn secondary(&self) -> Option<&Entity<EditorState>> {
        self.secondary.as_ref()
    }

    /// 앞 칸 비율(시험).
    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// 나뉜 동안만 살아 있을 구독(합치면 버린다).
    pub fn keep(&mut self, sub: Subscription) {
        self._subs.push(sub);
    }

    /// 일하던 칸(캐럿·선택을 쓰는 명령의 대상).
    pub fn active<'a>(&'a self, primary: &'a Entity<EditorState>) -> &'a Entity<EditorState> {
        match (&self.secondary, self.active) {
            (Some(s), Pane::Secondary) => s,
            _ => primary,
        }
    }

    /// 두 칸(주 칸 먼저). 꾸밈·설정을 두 칸 모두에 걸 때.
    pub fn editors(&self, primary: &Entity<EditorState>) -> Vec<Entity<EditorState>> {
        let mut v = vec![primary.clone()];
        v.extend(self.secondary.clone());
        v
    }

    /// 북마크는 문서 단위: 바뀐 칸 것을 다른 칸에 맞춘다(같으면 아무 일도 없음).
    pub fn sync_bookmarks(&mut self, primary: &Entity<EditorState>, cx: &mut App) {
        let Some(secondary) = self.secondary.clone() else {
            return;
        };
        let (p_marks, p_rev) = {
            let p = primary.read(cx);
            (p.bookmarks().to_vec(), p.bookmarks_revision())
        };
        let (s_marks, s_rev) = {
            let s = secondary.read(cx);
            (s.bookmarks().to_vec(), s.bookmarks_revision())
        };
        // 판이 바뀐 칸이 이긴다(편집으로 함께 밀린 것은 같아 아무 일도 없다).
        if p_marks != s_marks {
            if s_rev != self.marks.1 && p_rev == self.marks.0 {
                primary.update(cx, |p, cx| p.set_bookmarks(s_marks, cx));
            } else {
                secondary.update(cx, |s, cx| s.set_bookmarks(p_marks, cx));
            }
        }
        self.marks = (primary.read(cx).bookmarks_revision(), secondary.read(cx).bookmarks_revision());
    }

    /// 주 칸의 진단·코드 렌즈·거터 단추를 둘째 칸에 옮기고, 북마크를 맞춘다(같으면 아무 일도 없음).
    pub fn sync_annotations(&mut self, primary: &Entity<EditorState>, cx: &mut App) {
        let Some(secondary) = self.secondary.clone() else {
            return;
        };
        self.sync_bookmarks(primary, cx);
        let (diags, lenses, gutters) = {
            let p = primary.read(cx);
            (
                p.diagnostics().map(|d| d.iter().map(|e| e.diagnostic.clone()).collect::<Vec<_>>()),
                p.code_lenses().to_vec(),
                p.gutter_actions().to_vec(),
            )
        };
        secondary.update(cx, |s, cx| {
            if let Some(diags) = diags {
                let same = s.diagnostics().is_some_and(|d| d.iter().map(|e| &e.diagnostic).eq(diags.iter()));
                if !same {
                    let rope = s.text().clone();
                    if let Some(set) = s.diagnostics_mut() {
                        set.reset(&rope);
                        set.extend(diags);
                    }
                    cx.notify();
                }
            }
            if s.code_lenses() != lenses.as_slice() {
                s.set_code_lenses(lenses, cx);
            }
            if s.gutter_actions() != gutters.as_slice() {
                s.set_gutter_actions(gutters, cx);
            }
        });
    }

    /// 앱 선택([`SplitHost::SHARE_ANNOTATIONS`])대로 두 칸을 맞춘다.
    fn sync<T: SplitHost>(&mut self, primary: &Entity<EditorState>, cx: &mut App) {
        if T::SHARE_ANNOTATIONS { self.sync_annotations(primary, cx) } else { self.sync_bookmarks(primary, cx) }
    }
}

/// 주 칸 공급자(완성·마우스 설명·정의·빠른 수정·문서 보이기·진단 카드)를 둘째 칸도 쓰게 한다.
fn share_language_services(primary: &Entity<EditorState>, secondary: &Entity<EditorState>, cx: &mut App) {
    let (completion, hover, definition, actions, show, menu, card) = {
        let lsp = primary.read(cx).lsp();
        (
            lsp.completion_provider.clone(),
            lsp.hover_provider.clone(),
            lsp.definition_provider.clone(),
            lsp.code_action_providers.clone(),
            lsp.show_document.clone(),
            lsp.completion_menu,
            lsp.diagnostic_card.clone(),
        )
    };
    secondary.update(cx, |s, cx| {
        let lsp = s.lsp_mut();
        lsp.completion_provider = completion;
        lsp.hover_provider = hover;
        lsp.definition_provider = definition;
        lsp.code_action_providers = actions;
        lsp.show_document = show;
        lsp.completion_menu = menu;
        lsp.diagnostic_card = card;
        s.set_diagnostic_marks(true, cx);
    });
}

/// 나누기 켜기/끄기: 같은 방향으로 나뉘어 있으면 합치고(일하던 칸 보기), 다른 방향이면 방향만 바꾸고, 아니면 나눈다.
pub fn toggle<T: SplitHost>(this: &mut T, dir: SplitDir, window: &mut Window, cx: &mut Context<T>) {
    match this.split_state().dir() {
        Some(d) if d == dir => {
            let keep = this.split_state().active_pane();
            unsplit(this, keep, window, cx);
        }
        Some(_) => {
            this.split_state_mut().dir = dir;
            cx.notify();
        }
        None => {
            if this.can_split(window, cx) {
                split(this, dir, window, cx)
            }
        }
    }
}

/// 나눈다: 둘째 칸을 만들어 주 칸과 묶고(글·캐럿·스크롤·접힘을 받는다) 초점을 둔다.
pub fn split<T: SplitHost>(this: &mut T, dir: SplitDir, window: &mut Window, cx: &mut Context<T>) {
    if this.split_state().is_split() {
        return;
    }
    let primary = this.primary_editor().clone();
    let secondary = this.build_pane(window, cx);
    EditorState::link_split_panes(&primary, &secondary, window, cx);
    if T::SHARE_ANNOTATIONS {
        share_language_services(&primary, &secondary, cx);
    }
    let subs = vec![
        cx.observe(&primary, |this: &mut T, primary, cx| {
            this.split_state_mut().sync::<T>(&primary, cx);
        }),
        cx.observe(&secondary, |this: &mut T, _, cx| {
            let primary = this.primary_editor().clone();
            this.split_state_mut().sync::<T>(&primary, cx);
            this.secondary_notified(cx);
            cx.notify();
        }),
        cx.on_focus_in(&primary.focus_handle(cx), window, |this: &mut T, _, cx| set_active(this, Pane::Primary, cx)),
        cx.on_focus_in(&secondary.focus_handle(cx), window, |this: &mut T, _, cx| set_active(this, Pane::Secondary, cx)),
    ];
    {
        let st = this.split_state_mut();
        st.secondary = Some(secondary.clone());
        st.dir = dir;
        st.ratio = 0.5;
        st.active = Pane::Primary;
        st._subs = subs;
    }
    this.split_state_mut().sync::<T>(&primary, cx);
    this.attach_secondary(&secondary, window, cx);
    secondary.update(cx, |s, cx| s.focus(window, cx));
    set_active(this, Pane::Secondary, cx);
    cx.notify();
}

/// 합친다: `keep` 칸의 캐럿·선택·스크롤·접힘을 주 칸이 받고 둘째 칸을 거둔다(주 칸 엔터티는 그대로라 구독·세션이 안전).
pub fn unsplit<T: SplitHost>(this: &mut T, keep: Pane, window: &mut Window, cx: &mut Context<T>) {
    let Some(secondary) = this.split_state().secondary.clone() else {
        return;
    };
    let primary = this.primary_editor().clone();
    let had_focus = secondary.focus_handle(cx).contains_focused(window, cx) || primary.focus_handle(cx).contains_focused(window, cx);
    let view = (keep == Pane::Secondary).then(|| secondary.read(cx).split_pane_view());
    this.detach_secondary(cx);
    secondary.update(cx, |s, _| s.unlink_split_pane());
    primary.update(cx, |p, cx| {
        p.unlink_split_pane();
        if let Some(view) = &view {
            p.restore_split_pane_view(view, cx);
        }
    });
    {
        let st = this.split_state_mut();
        st.secondary = None;
        st.active = Pane::Primary;
        st._subs.clear();
    }
    if had_focus {
        primary.update(cx, |p, cx| p.focus(window, cx));
    }
    this.active_pane_changed(cx);
    cx.notify();
}

pub fn set_active<T: SplitHost>(this: &mut T, pane: Pane, cx: &mut Context<T>) {
    let st = this.split_state_mut();
    if st.secondary.is_none() || st.active == pane {
        return;
    }
    st.active = pane;
    this.active_pane_changed(cx);
    cx.notify();
}

/// 분할선 끌기: 앞 칸 비율. 남는 칸이 [`COLLAPSE_PX`]보다 작아지면 `None`(놓으면 합친다).
pub fn drag_ratio(start: f32, size: f32, at: f32) -> Option<f32> {
    if size <= COLLAPSE_PX * 2. {
        return None;
    }
    let first = at - start;
    if first < COLLAPSE_PX || size - first < COLLAPSE_PX {
        return None;
    }
    Some(first / size)
}

/// 끝까지 밀어 합칠 때 남는 칸(앞 칸이 작아졌으면 뒤 칸).
pub fn survivor(dir: SplitDir, start: f32, size: f32, at: f32) -> Pane {
    let first_small = at - start < size / 2.;
    // 앞 칸: 위아래 = 둘째 칸(위), 좌우 = 주 칸(왼쪽)
    match (dir, first_small) {
        (SplitDir::Down, true) => Pane::Primary,
        (SplitDir::Down, false) => Pane::Secondary,
        (SplitDir::Right, true) => Pane::Secondary,
        (SplitDir::Right, false) => Pane::Primary,
    }
}

/// 분할선 모양: 늘 보이는 1px 구분선(테마 `border`), 마우스를 올리거나 끄는 동안 주색 — 레퍼런스·도킹 스플리터와 같다.
fn line_appearance(dir: SplitDir) -> gpui_kit::base::ResizeHandleRenderer {
    std::rc::Rc::new(move |handle: &gpui_kit::base::ResizeHandleContext, _: &mut Window, cx: &mut App| {
        let color = if handle.state() != gpui_kit::base::ResizeHandleState::Idle { cx.theme().primary } else { cx.theme().border };
        // 배경 막대가 아니라 테두리 한 변: 1.25·1.5배에서도 기기 1px(docs/24 '구분선 규칙')
        Some(match dir {
            SplitDir::Down => div().flex_none().w_full().h(layout::LINE).border_t_1().border_color(color).into_any_element(),
            SplitDir::Right => div().flex_none().h_full().w(layout::LINE).border_l_1().border_color(color).into_any_element(),
        })
    })
}

/// 편집기 영역: 나뉘지 않았으면 `pane(주 칸)` 그대로, 나뉘었으면 두 칸 + 분할선. `pane`은 칸 하나를 그린다(같은 편집기 요소 설정).
pub fn render<T: SplitHost>(this: &T, pane: impl Fn(&Entity<EditorState>) -> AnyElement, cx: &mut Context<T>) -> AnyElement {
    let primary = this.primary_editor().clone();
    let st = this.split_state();
    let Some(secondary) = st.secondary.clone() else {
        return pane(&primary);
    };
    let (dir, ratio) = (st.dir, st.ratio);
    let id = cx.entity_id();
    let bounds = st.bounds.clone();
    let (b1, b2) = (bounds.clone(), bounds.clone());
    let axis = match dir {
        SplitDir::Down => Axis::Vertical,
        SplitDir::Right => Axis::Horizontal,
    };
    let handle = gpui_kit::component::resize_handle::<DragEditorSplit, SplitDragGhost>("editor-split-line", axis)
        .with_appearance(line_appearance(dir))
        .on_drag(DragEditorSplit(id), |_, _, _, cx| cx.new(|_| SplitDragGhost))
        .debug_selector(|| "editor-split-line".into())
        // 두 번 누르기 = 합치기(일하던 칸 보기가 남는다, 원본 규칙 E5)
        .on_double_click(cx.listener(|this: &mut T, _, window, cx| {
            let keep = this.split_state().active_pane();
            // 분할선 사건 안에서 분할선을 거두지 않게 한 박자 미룬다(원본 함정 9).
            let me = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                let _ = me.update(cx, |this, cx| unsplit(this, keep, window, cx));
            });
        }));
    let pos = move |dir: SplitDir, b: Bounds<Pixels>, p: Point<Pixels>| match dir {
        SplitDir::Down => (b.top().as_f32(), b.size.height.as_f32(), p.y.as_f32()),
        SplitDir::Right => (b.left().as_f32(), b.size.width.as_f32(), p.x.as_f32()),
    };
    let (first, second) = match dir {
        SplitDir::Down => (pane(&secondary), pane(&primary)),
        SplitDir::Right => (pane(&primary), pane(&secondary)),
    };
    let first_box = match dir {
        SplitDir::Down => div().w_full().h(relative(ratio)).flex_none().min_h(px(COLLAPSE_PX)),
        SplitDir::Right => div().h_full().w(relative(ratio)).flex_none().min_w(px(COLLAPSE_PX)),
    }
    .debug_selector(move || match dir {
        SplitDir::Down => "editor-split-secondary".into(),
        SplitDir::Right => "editor-split-primary".into(),
    })
    .child(first);
    let second_box = match dir {
        SplitDir::Down => v_flex().relative().flex_1().min_h(px(COLLAPSE_PX)),
        SplitDir::Right => h_flex().relative().flex_1().min_w(px(COLLAPSE_PX)).h_full(),
    }
    .debug_selector(move || match dir {
        SplitDir::Down => "editor-split-primary".into(),
        SplitDir::Right => "editor-split-secondary".into(),
    })
    .child(div().size_full().child(second))
    .child(handle);
    let base = match dir {
        SplitDir::Down => v_flex(),
        SplitDir::Right => h_flex(),
    };
    base.id("editor-split")
        .debug_selector(|| "editor-split".into())
        .size_full()
        .relative()
        .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().size_full())
        .on_drag_move(cx.listener(move |this: &mut T, e: &DragMoveEvent<DragEditorSplit>, _, cx| {
            if e.drag(cx).0 != id {
                return;
            }
            let (start, size, at) = pos(dir, b1.get(), e.event.position);
            if let Some(r) = drag_ratio(start, size, at) {
                this.split_state_mut().ratio = r;
                cx.notify();
            }
        }))
        .on_drop(cx.listener(move |this: &mut T, d: &DragEditorSplit, window, cx| {
            if d.0 != id {
                return;
            }
            let (start, size, at) = pos(dir, b2.get(), window.mouse_position());
            match drag_ratio(start, size, at) {
                Some(r) => this.split_state_mut().ratio = r,
                // 끝까지 밀었다: 남는 칸 보기로 합친다.
                None => {
                    let keep = survivor(dir, start, size, at);
                    let me = cx.weak_entity();
                    window.defer(cx, move |window, cx| {
                        let _ = me.update(cx, |this, cx| unsplit(this, keep, window, cx));
                    });
                }
            }
            cx.notify();
        }))
        .child(first_box)
        .child(second_box)
        .into_any_element()
}

// ── 두 칸에 같이 거는 꾸밈 모음 ──

/// 범위 꾸밈 모음(문장 상자·실행 상자)을 두 칸에. 둘째 칸이 생기면 마지막 것을 다시 건다.
pub struct MirrorRangeDecos {
    primary: RangeDecorationCollection,
    secondary: Option<RangeDecorationCollection>,
    last: Vec<RangeDecoration>,
}

impl MirrorRangeDecos {
    pub fn new(primary: RangeDecorationCollection) -> Self {
        Self { primary, secondary: None, last: Vec::new() }
    }

    pub fn set(&mut self, decorations: Vec<RangeDecoration>, cx: &mut App) {
        if let Some(s) = &self.secondary {
            s.set(decorations.clone(), cx);
        }
        self.primary.set(decorations.clone(), cx);
        self.last = decorations;
    }

    pub fn clear(&mut self, cx: &mut App) {
        self.set(Vec::new(), cx);
    }

    /// 둘째 칸에 같은 모음을 만들고 지금 것을 건다.
    pub fn attach(&mut self, pane: &Entity<EditorState>, cx: &mut App) {
        let last = self.last.clone();
        self.secondary = Some(pane.update(cx, |s, cx| s.create_range_decorations_collection(last, cx)));
    }

    pub fn detach(&mut self, cx: &mut App) {
        if let Some(s) = self.secondary.take() {
            s.dispose(cx);
        }
    }
}

/// 글자 꾸밈 모음(프리티 주석·파라미터 강조)을 두 칸에.
pub struct MirrorTextDecos {
    primary: TextDecorationCollection,
    secondary: Option<TextDecorationCollection>,
    last: Vec<TextDecoration>,
}

impl MirrorTextDecos {
    pub fn new(primary: TextDecorationCollection) -> Self {
        Self { primary, secondary: None, last: Vec::new() }
    }

    pub fn set(&mut self, decorations: Vec<TextDecoration>, cx: &mut App) {
        if let Some(s) = &self.secondary {
            s.set(decorations.clone(), cx);
        }
        self.primary.set(decorations.clone(), cx);
        self.last = decorations;
    }

    pub fn attach(&mut self, pane: &Entity<EditorState>, cx: &mut App) {
        let last = self.last.clone();
        self.secondary = Some(pane.update(cx, |s, cx| s.create_decorations_collection(last, cx)));
    }

    pub fn detach(&mut self, cx: &mut App) {
        if let Some(s) = self.secondary.take() {
            s.clear(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn drag_ratio_collapses_near_edges() {
        assert_eq!(drag_ratio(0., 400., 200.), Some(0.5));
        assert_eq!(drag_ratio(100., 400., 200.), Some(0.25));
        assert_eq!(drag_ratio(0., 400., 39.), None);
        assert_eq!(drag_ratio(0., 400., 361.), None);
        assert_eq!(drag_ratio(0., 60., 30.), None);
    }

    #[test]
    fn pushed_to_an_edge_keeps_the_pane_that_survives() {
        // 위아래: 앞 칸 = 둘째 칸(위). 위로 밀면 둘째 칸이 사라져 주 칸이 남는다.
        assert_eq!(survivor(SplitDir::Down, 0., 400., 10.), Pane::Primary);
        assert_eq!(survivor(SplitDir::Down, 0., 400., 395.), Pane::Secondary);
        // 좌우: 앞 칸 = 주 칸(왼쪽).
        assert_eq!(survivor(SplitDir::Right, 0., 400., 10.), Pane::Secondary);
        assert_eq!(survivor(SplitDir::Right, 0., 400., 395.), Pane::Primary);
    }
}

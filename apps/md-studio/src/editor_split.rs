//! 편집기 나누기: 같은 문서를 한 탭 안에서 위아래·좌우 두 칸으로 본다. 원본 LumiMD `mdcSplitEditorTopBottom`·
//! `mdcSplitEditorLeftRight`·`mdcUnsplitEditor`(`ChainEditor` — 버퍼·실행 취소 공유, 칸마다 캐럿·스크롤·접기).
//!
//! 엔진은 SQLStudio 와 같은 공용 `lumi_shell::editor_split`(포크 미러 `EditorState::link_split_panes`), 여기는 명령과 이 앱의 규칙:
//! - 글·실행 취소는 하나. 기록은 **주 칸**(탭이 처음 만든 편집기)이 쥐고, 둘째 칸 Ctrl+Z 는 주 칸으로 넘어간다.
//!   문서 본문·미리보기는 주 칸을 지켜보므로 어느 칸에서 쳐도 따라온다.
//! - 칸마다 따로: 캐럿·선택·스크롤·접힘·찾기 패널.
//! - 북마크는 문서 단위: 어느 칸에서 바꿔도 다른 칸에 맞춘다(판이 바뀐 칸이 이긴다).
//! - 명령 대상은 **일하던 칸**(마지막으로 초점을 둔 칸) — 탭의 `editor()`가 그 칸을 돌려준다.
//! - 원본 규칙: 같은 방향으로 다시 누르면 합친다(일하던 칸 보기가 남음), 분할선 두 번 누르기 = 합치기, 끝까지 밀면 남는 칸 보기.
//!   새 칸은 위(위아래)·오른쪽(좌우). 세션에 저장하지 않는다.
//! - 나누기는 단축키·메뉴로만 한다(우상단 끌기 손잡이는 2026-11-06 제거 — 사용자 결정).

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::input::EditorState;
use gpui_kit::*;
use lumi_shell::editor_split::{self as split, SplitHost};
pub(crate) use lumi_shell::editor_split::{EditorSplit, Pane, SplitDir};
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};

use crate::area::AreaHandle;
use crate::tab::MdTab;

gpui_kit::actions!(md_split, [SplitDown, SplitRight, Unsplit]);

/// 메뉴 `보기 > 편집기 나누기 ▸`.
const MENU: &str = "view/split";

impl SplitHost for MdTab {
    /// 둘째 칸은 주 칸과 같은 마크다운 편집기를 스스로 갖춘다 — 북마크만 맞춘다.
    const SHARE_ANNOTATIONS: bool = false;

    fn split_state(&self) -> &EditorSplit {
        &self.split
    }
    fn split_state_mut(&mut self) -> &mut EditorSplit {
        &mut self.split
    }
    fn primary_editor(&self) -> &Entity<EditorState> {
        MdTab::primary_editor(self)
    }
    fn can_split(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // 편집기 단독일 때만 나눈다(이미 나뉜 것을 합치는 것은 늘 된다)
        if !crate::view_mode::editor_only(cx) {
            return false;
        }
        // 편집기째 새 창에 가 있으면(9차 G, 미러 짝은 하나) 나누지 않는다
        if MdTab::primary_editor(self).read(cx).split_role().is_some() {
            use gpui_kit::component::WindowExt as _;
            window.push_notification(gpui_kit::component::notification::Notification::info(lumi_i18n::t!("docwin.in_window")), cx);
            return false;
        }
        true
    }
    fn build_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<EditorState> {
        crate::tab::make_pane(window, cx)
    }
    fn attach_secondary(&mut self, _: &Entity<EditorState>, _: &mut Window, _: &mut Context<Self>) {}
    fn detach_secondary(&mut self, _: &mut Context<Self>) {}
    fn active_pane_changed(&mut self, cx: &mut Context<Self>) {
        // 탭 영역이 다시 그려지면 새 「지금 편집기」를 기능들이 다시 본다(북마크 거터·자동 완성 붙이기 등)
        cx.emit(crate::tab::TabEvent::Changed);
    }
}

impl MdTab {
    /// 나눈 편집기를 하나로 합친다(일하던 칸을 남긴다). 나뉘어 있지 않으면 아무 일 없다.
    pub(crate) fn unsplit_if_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keep = self.split.active_pane();
        split::unsplit(self, keep, window, cx);
    }

    /// 같은 방향이면 합치고, 다른 방향이면 방향만 바꾸고, 아니면 나눈다.
    pub(crate) fn toggle_split(&mut self, dir: SplitDir, window: &mut Window, cx: &mut Context<Self>) {
        split::toggle(self, dir, window, cx);
    }

    /// 합친다: `keep` 칸의 캐럿·스크롤·접힘을 주 칸이 받는다(주 칸 엔터티는 그대로 — 구독·세션이 안전).
    pub(crate) fn unsplit(&mut self, keep: Pane, window: &mut Window, cx: &mut Context<Self>) {
        split::unsplit(self, keep, window, cx);
    }

    /// 편집기 칸들(주 칸, 나뉘었으면 둘째 칸) — 문맥 메뉴가 누른 칸을 찾는다.
    pub(crate) fn panes(&self) -> Vec<Entity<EditorState>> {
        self.split.editors(MdTab::primary_editor(self))
    }

    /// 편집기 영역: 나뉘지 않았으면 `pane(주 칸)`, 나뉘었으면 두 칸 + 분할선.
    pub(crate) fn render_split(&self, pane: impl Fn(&Entity<EditorState>) -> AnyElement, cx: &mut Context<Self>) -> AnyElement {
        split::render(self, pane, cx)
    }
}

/// 문서 나누기는 편집기 단독 보기에서만(미리보기가 함께 보이면 흐림).
fn has_doc(cx: &App) -> bool {
    crate::area::has_docs(cx) && crate::view_mode::editor_only(cx)
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.add_menu(MENU, 150)?;
    reg.register(ActionSpec::new("view.split_down", SplitDown).icon(Lucide::Rows2).key("secondary-shift-\\").menu(MENU, 10).enabled_when(has_doc))?;
    reg.register(ActionSpec::new("view.split_right", SplitRight).icon(Lucide::Columns2).key("secondary-alt-\\").menu(MENU, 20).enabled_when(has_doc))?;
    reg.register(ActionSpec::new("view.unsplit", Unsplit).icon(Lucide::Square).menu(MENU, 30).enabled_when(crate::menu_ctx::split))?;
    Ok(())
}

fn with_tab(cx: &mut App, f: impl FnOnce(&mut MdTab, &mut Window, &mut Context<MdTab>) + 'static) {
    let Some(tab) = AreaHandle::get(cx).and_then(|a| a.read(cx).active_tab()) else { return };
    crate::with_window(cx, move |window, cx| tab.update(cx, |t, cx| f(t, window, cx)));
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &SplitDown, cx| with_tab(cx, |t, w, cx| t.toggle_split(SplitDir::Down, w, cx)));
    cx.on_action(|_: &SplitRight, cx| with_tab(cx, |t, w, cx| t.toggle_split(SplitDir::Right, w, cx)));
    cx.on_action(|_: &Unsplit, cx| with_tab(cx, |t, w, cx| t.unsplit_if_split(w, cx)));
}

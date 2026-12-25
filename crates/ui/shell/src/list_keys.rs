//! 공용 목록 키(2026-10-25 UX 점검 동작 묶음 B, docs/32-ux-audit-behavior.md 1.1·1.2·1.3절 L4~L16·F1~F6).
//!
//! 아래·오른쪽 도구 창 목록(문제·히스토리·북마크·출력·서비스·SQL/JS 레퍼런스)과 창 목록 대화상자가 같은 키를 쓴다.
//! 키는 레지스트리 명령(`list.*`)이라 단축키 설정(도구 > 단축키)·`keymap.toml`로 바꿀 수 있고, 문맥 메뉴에 키캡이 보인다.
//! 전에는 목록마다 `on_key_down`에서 글자를 직접 비교했고 Shift 를 포함한 모든 수정 키를 버렸다.
//!
//! **쓰는 법**
//!
//! - 목록 요소(초점을 받는 요소)에 문맥 [`LIST_CONTEXT`]를 더한다: `.key_context("SqlHistory LumiList")`.
//!   목록 문맥 요소 안에 입력란을 두지 않는다(Space·Delete 가 목록 키로 잡힌다. 둘 수밖에 없으면 처리기가
//!   [`Context::propagate`]로 입력란에 넘긴다).
//! - 목록을 거르는 찾기 칸은 [`crate::SearchInput::drives_list`]로 만든다(문맥 [`SEARCH_CONTEXT`]): 찾기 칸 안에서
//!   ↓·Enter·PgDn·↑·PgUp·Esc 가 같은 목록 액션으로 온다. 처리기는 [`from_search`]로 어디서 왔는지 보고, ↓·Enter 는 목록으로
//!   초점을 옮긴다. Esc 는 칸에 글이 있으면 입력란이 지우고(처리기가 `propagate`), 비었으면 [`leave_list`].
//! - 패널은 `on_action(cx.listener(..))`로 필요한 액션만 받는다. 받지 않은 액션은 다음 바인딩(입력란 키 등)으로 간다.
//!
//! **표준 뜻**(목록마다 대상만 다르다)
//!
//! | 명령 | 키 | 뜻 |
//! |---|---|---|
//! | `list.select_prev` / `select_next` | ↑ / ↓ | 한 줄 위·아래. 맨 위에서 ↑ = 찾기 칸으로(칸이 있으면) |
//! | `list.extend_prev` / `extend_next` | Shift+↑ / ↓ | 여러 줄 고르기(지원하는 목록만: 히스토리) |
//! | `list.page_up` / `page_down` | PgUp / PgDn | 한 화면([`page_step`]) |
//! | `list.first` / `last` | Home / End | 처음·끝 |
//! | `list.activate` | Enter | 실행(가기·넣기·펼치기). 두 번 누르기와 같다 |
//! | `list.activate_alt` | Ctrl+Enter | 다른 실행(레퍼런스: 상세를 거치지 않고 바로 넣기) |
//! | `list.preview` | Space | 초점을 목록에 둔 채 미리 보기(그 자리로 가 보기) |
//! | `list.delete` | Delete | 고른 줄 지우기·해제(확인은 목록이 정한다) |
//! | `list.select_all` | Ctrl+A | 모두 고르기(여러 줄 고르기를 지원하는 목록) |
//! | `list.copy` | Ctrl+C | 고른 줄의 대표 글 복사 |
//! | `list.collapse` / `expand` | ← / → | 머리 줄·묶음 접기·펼치기 |
//! | `list.cancel` | Esc | 타자 찾기 지우기 → 여러 줄 고르기 풀기 → 편집기로 초점([`leave_list`]) |
//! | `list.focus_search` | Ctrl+F | 그 목록의 찾기 칸으로 |
//!
//! 타자 찾기([`TypeAhead`], [`step`])도 여기 있다(전에는 레퍼런스 패널 안). 앞부분 일치·[`TIMEOUT`] 안 연속 입력·Backspace·Esc.

use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::registry::{ActionRegistry, ActionSpec, RegistryError};

/// 목록 요소 키 문맥(다른 문맥 이름과 함께 쓴다: `"SqlHistory LumiList"`).
pub const LIST_CONTEXT: &str = "LumiList";
/// 목록을 거르는 찾기 칸 문맥([`crate::SearchInput::drives_list`]).
pub const SEARCH_CONTEXT: &str = "LumiListSearch";
/// 찾기 칸 안 입력란에서만 맞는 바인딩 문맥. 입력란 자체 키(같은 깊이)보다 나중에 걸려 먼저 온다.
const SEARCH_INPUT: &str = "LumiListSearch > Input";

gpui_kit::actions!(
    lumi_list,
    [
        /// 한 줄 위.
        SelectPrev,
        /// 한 줄 아래.
        SelectNext,
        /// 고른 범위를 위로 넓힌다.
        ExtendPrev,
        /// 고른 범위를 아래로 넓힌다.
        ExtendNext,
        /// 한 화면 위.
        PageUp,
        /// 한 화면 아래.
        PageDown,
        /// 처음.
        SelectFirst,
        /// 끝.
        SelectLast,
        /// 실행(두 번 누르기와 같다).
        Activate,
        /// 다른 실행.
        ActivateAlt,
        /// 미리 보기(초점은 목록에).
        Preview,
        /// 지우기·해제.
        Delete,
        /// 모두 고르기.
        SelectAll,
        /// 대표 글 복사.
        Copy,
        /// 접기.
        Collapse,
        /// 펼치기.
        Expand,
        /// 타자 찾기·여러 줄 고르기를 풀고, 남은 것이 없으면 편집기로.
        Cancel,
        /// 찾기 칸으로.
        FocusSearch,
    ]
);

/// (ID, 액션, 기본 키, 찾기 칸에서도 쓰는가).
fn specs() -> Vec<(&'static str, Box<dyn Action>, &'static str, bool)> {
    vec![
        ("list.select_prev", Box::new(SelectPrev), "up", true),
        ("list.select_next", Box::new(SelectNext), "down", true),
        ("list.extend_prev", Box::new(ExtendPrev), "shift-up", false),
        ("list.extend_next", Box::new(ExtendNext), "shift-down", false),
        ("list.page_up", Box::new(PageUp), "pageup", true),
        ("list.page_down", Box::new(PageDown), "pagedown", true),
        ("list.first", Box::new(SelectFirst), "home", false),
        ("list.last", Box::new(SelectLast), "end", false),
        ("list.activate", Box::new(Activate), "enter", true),
        ("list.activate_alt", Box::new(ActivateAlt), "secondary-enter", true),
        ("list.preview", Box::new(Preview), "space", false),
        ("list.delete", Box::new(Delete), "delete", false),
        ("list.select_all", Box::new(SelectAll), "secondary-a", false),
        ("list.copy", Box::new(Copy), "secondary-c", false),
        ("list.collapse", Box::new(Collapse), "left", false),
        ("list.expand", Box::new(Expand), "right", false),
        ("list.cancel", Box::new(Cancel), "escape", true),
        ("list.focus_search", Box::new(FocusSearch), "secondary-f", false),
    ]
}

/// 목록 명령 ID(등록 순서). 시험·문서용.
pub fn command_ids() -> Vec<&'static str> {
    specs().into_iter().map(|(id, ..)| id).collect()
}

/// 목록 명령을 레지스트리에 등록한다(명령 팔레트에는 숨김). 앱이 `build_registry`에서 한 번 부른다.
/// 키 문맥은 [`LIST_CONTEXT`]와(찾기 칸에서도 쓰는 키는) `LumiListSearch > Input` 두 곳이다. 단축키를 바꾸면 두 문맥에
/// 함께 걸린다(`keymap::override_contexts`).
pub fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    for (id, action, key, in_search) in specs() {
        let mut spec = ActionSpec::boxed(id, action).key_in(key, LIST_CONTEXT).hidden_in_palette();
        if in_search {
            spec = spec.key_in(key, SEARCH_INPUT);
        }
        reg.register(spec)?;
    }
    Ok(())
}

// ── 목록에서 나가기(Esc) ────────────────────────────────────────────────────

type LeaveFn = Rc<dyn Fn(&mut Window, &mut App)>;

struct EscapeTarget(LeaveFn);

impl Global for EscapeTarget {}

/// 목록에서 Esc 로 나갈 곳(앱: 지금 문서 탭의 편집기). 없으면 아무 일도 하지 않는다.
pub fn set_escape_target(cx: &mut App, f: impl Fn(&mut Window, &mut App) + 'static) {
    cx.set_global(EscapeTarget(Rc::new(f)));
}

/// 목록·찾기 칸에서 나간다(IntelliJ 도구 창 Esc = 편집기로, docs/32 A4). 지금 처리가 끝난 뒤 한다.
pub fn leave_list(window: &mut Window, cx: &mut App) {
    let Some(f) = cx.try_global::<EscapeTarget>().map(|t| t.0.clone()) else { return };
    window.defer(cx, move |window, cx| f(window, cx));
}

/// 이 액션이 찾기 칸(입력란 `search`)에서 왔는가: 그 입력란에 초점이 있다.
pub fn from_search(search: &FocusHandle, window: &Window) -> bool {
    search.is_focused(window)
}

// ── 이동 계산 ───────────────────────────────────────────────────────────────

/// 한 화면 이동 줄 수: 보이는 높이 ÷ 줄 높이 − 1(최소 1). 보이는 높이를 아직 모르면(그리기 전) 10.
pub fn page_step(viewport: Pixels, row: Pixels) -> usize {
    page_rows(viewport.as_f32(), row.as_f32())
}

fn page_rows(viewport: f32, row: f32) -> usize {
    if viewport <= 0.0 || row <= 0.0 {
        return 10;
    }
    ((viewport / row).floor() as usize).saturating_sub(1).max(1)
}

/// 고른 줄 `cur`(없으면 `None`)에서 `delta`만큼(끝에서 멈춤). 목록이 비었으면 `None`, 고른 줄이 없으면 처음(↑는 끝).
pub fn step_index(cur: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    Some(match cur {
        None if delta < 0 => len - 1,
        None => 0,
        Some(i) => (i.min(len - 1) as isize + delta).clamp(0, len as isize - 1) as usize,
    })
}

/// 여러 줄 고르기(연속 범위): 기준 줄(`anchor`)과 커서. Shift+↑↓ 가 커서만 옮기고, 보통 이동·누르기는 둘 다 옮긴다.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RangeSelection {
    pub anchor: Option<usize>,
    pub cursor: Option<usize>,
}

impl RangeSelection {
    /// 한 줄만 고른다.
    pub fn set(&mut self, ix: Option<usize>) {
        self.anchor = ix;
        self.cursor = ix;
    }

    /// 커서만 옮겨 범위를 넓힌다(기준 줄이 없으면 지금 커서가 기준).
    pub fn extend(&mut self, ix: usize) {
        if self.anchor.is_none() {
            self.anchor = self.cursor.or(Some(ix));
        }
        self.cursor = Some(ix);
    }

    /// 모두(`len` 줄).
    pub fn all(&mut self, len: usize) {
        if len == 0 {
            self.set(None);
        } else {
            self.anchor = Some(0);
            self.cursor = Some(len - 1);
        }
    }

    /// 고른 범위(작은 쪽부터).
    pub fn range(&self) -> Option<std::ops::RangeInclusive<usize>> {
        let c = self.cursor?;
        let a = self.anchor.unwrap_or(c);
        Some(a.min(c)..=a.max(c))
    }

    pub fn contains(&self, ix: usize) -> bool {
        self.range().is_some_and(|r| r.contains(&ix))
    }

    /// 두 줄 이상 골랐는가.
    pub fn is_multi(&self) -> bool {
        self.range().is_some_and(|r| r.end() > r.start())
    }

    /// 여러 줄 고르기를 커서 한 줄로 줄인다. 줄였으면 `true`.
    pub fn collapse(&mut self) -> bool {
        let multi = self.is_multi();
        self.anchor = self.cursor;
        multi
    }

    /// 줄 수가 바뀐 뒤 범위를 목록 안으로.
    pub fn clamp(&mut self, len: usize) {
        if len == 0 {
            self.set(None);
            return;
        }
        self.anchor = self.anchor.map(|a| a.min(len - 1));
        self.cursor = self.cursor.map(|c| c.min(len - 1));
    }
}

/// 목록 칸 폭: UI 13px 기준 `base`를 지금 글꼴에 비례시킨다(확대·축소를 따름, docs/32 H12).
pub fn col_w(base: f32, cx: &App) -> Pixels {
    px(lumi_theme::layout::scale(lumi_theme::ui_font_size(cx).as_f32(), base))
}

// ── 타자 찾기(type-ahead) ──────────────────────────────────────────────────
//
// 툴킷 독립 부분(접두사 누적·시간 초과·다음 줄 찾기)과 키 이벤트 해석([`step`]).
// - 연속 입력은 [`TIMEOUT`] 안에 접두사로 쌓이고, 지나면 새로 시작한다.
// - 새로 시작한 글자는 지금 줄 **다음**부터, 이어 쌓인 접두사는 지금 줄**부터** 찾는다(맞는 줄에 머문다). 끝에서 처음으로 돈다.
// - 맞는 줄이 없으면 이동하지 않고 접두사만 유지한다.
// - Ctrl·Alt·플랫폼 키가 눌린 글자는 단축키 몫이라 무시한다. IME 조합 중에는 글자 키 이벤트가 오지 않으므로(조합 글자는
//   `key_char`가 없다) 확정된 글자만 쓸 수 있을 때 쌓인다.

/// 접두사가 이어지는 최대 간격.
pub const TIMEOUT: Duration = Duration::from_millis(800);

/// 쌓인 접두사.
#[derive(Debug, Default, Clone)]
pub struct TypeAhead {
    prefix: String,
    last: Option<Instant>,
}

/// 키 하나를 해석한 결과.
#[derive(Debug, PartialEq, Eq)]
pub enum Ahead {
    /// 이 기능과 상관없는 키(원래 처리로).
    Ignore,
    /// 먹었고 이동할 것은 없다(접두사 지움).
    Consumed,
    /// `prefix`로 찾아 이동한다. `inclusive`면 지금 줄부터, 아니면 다음 줄부터.
    Search { prefix: String, inclusive: bool },
}

impl TypeAhead {
    /// 시간이 지나지 않은 접두사(없으면 빈 글).
    pub fn active(&self, now: Instant) -> &str {
        match self.last {
            Some(t) if now.saturating_duration_since(t) <= TIMEOUT => &self.prefix,
            _ => "",
        }
    }

    pub fn reset(&mut self) {
        self.prefix.clear();
        self.last = None;
    }

    /// 글자를 쌓는다. 돌려주는 값 = (접두사, 이어 쌓았는가).
    pub fn push(&mut self, ch: &str, now: Instant) -> (String, bool) {
        let cont = !self.active(now).is_empty();
        if !cont {
            self.prefix.clear();
        }
        self.prefix.push_str(ch);
        self.last = Some(now);
        (self.prefix.clone(), cont)
    }

    /// 마지막 글자를 지운다(시간이 지났거나 비었으면 `None`). 돌려주는 값 = 남은 접두사.
    pub fn backspace(&mut self, now: Instant) -> Option<String> {
        if self.active(now).is_empty() {
            return None;
        }
        self.prefix.pop();
        self.last = Some(now);
        Some(self.prefix.clone())
    }

    /// 지금 쌓인 접두사(시간 초과 무시, 시험용).
    pub fn prefix(&self) -> &str {
        &self.prefix
    }
}

/// 키 이벤트를 해석한다. `detail_open`이면 Esc 는 건드리지 않는다(상세 닫기가 먼저).
pub fn step(ahead: &mut TypeAhead, key: &str, key_char: Option<&str>, ctrl_alt_platform: bool, detail_open: bool, now: Instant) -> Ahead {
    if ctrl_alt_platform {
        return Ahead::Ignore;
    }
    match key {
        "escape" if !detail_open && !ahead.active(now).is_empty() => {
            ahead.reset();
            Ahead::Consumed
        }
        "backspace" => match ahead.backspace(now) {
            Some(p) if !p.is_empty() => Ahead::Search { prefix: p, inclusive: true },
            Some(_) => Ahead::Consumed,
            None => Ahead::Ignore,
        },
        _ => {
            let Some(ch) = key_char.filter(|c| c.chars().count() == 1 && !c.chars().all(char::is_control)) else { return Ahead::Ignore };
            // 공백은 이미 쌓인 접두사 중간에서만 글자다(처음 공백은 무시 — Space 는 목록 미리 보기 키)
            if ch.trim().is_empty() && ahead.active(now).is_empty() {
                return Ahead::Ignore;
            }
            let (prefix, inclusive) = ahead.push(ch, now);
            Ahead::Search { prefix, inclusive }
        }
    }
}

/// 이름이 접두사로 시작하는가(대소문자 무시).
pub fn starts_with_ci(label: &str, prefix: &str) -> bool {
    label.to_lowercase().starts_with(&prefix.to_lowercase())
}

/// `n`줄 중 `pred`가 참인 줄을 찾는다. `cur` 다음(`inclusive`면 `cur`부터)에서 시작해 끝에서 처음으로 돈다.
/// 현재 줄이 없으면 처음부터.
pub fn find_from(n: usize, cur: Option<usize>, inclusive: bool, pred: impl Fn(usize) -> bool) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let start = match cur {
        Some(c) if inclusive => c.min(n - 1),
        Some(c) => (c + 1) % n,
        None => 0,
    };
    (0..n).map(|k| (start + k) % n).find(|&i| pred(i))
}

/// 타자 찾기 한 번: 키를 해석해 맞는 줄로 간다(앞부분 일치, 없으면 포함 일치). 먹은 키면 `Some(새 줄 또는 그대로)`,
/// 상관없는 키면 `None`. `label(i)` = i 번째 줄의 찾을 이름.
pub fn type_ahead(
    ahead: &mut TypeAhead,
    ev: &KeyDownEvent,
    n: usize,
    cur: Option<usize>,
    label: impl Fn(usize) -> String,
) -> Option<Option<usize>> {
    let m = &ev.keystroke.modifiers;
    match step(ahead, &ev.keystroke.key, ev.keystroke.key_char.as_deref(), m.control || m.alt || m.platform, false, Instant::now()) {
        Ahead::Ignore => None,
        Ahead::Consumed => Some(cur),
        Ahead::Search { prefix, inclusive } => {
            let lower = prefix.to_lowercase();
            let hit = find_from(n, cur, inclusive, |i| starts_with_ci(&label(i), &prefix))
                .or_else(|| find_from(n, cur, inclusive, |i| label(i).to_lowercase().contains(&lower)));
            Some(hit.or(cur))
        }
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn page_step_is_one_screen_minus_one() {
        assert_eq!(page_rows(220.0, 22.0), 9);
        assert_eq!(page_rows(30.0, 22.0), 1);
        assert_eq!(page_rows(0.0, 22.0), 10, "그리기 전");
    }

    #[test]
    fn step_index_clamps_and_starts() {
        assert_eq!(step_index(None, 0, 1), None);
        assert_eq!(step_index(None, 5, 1), Some(0));
        assert_eq!(step_index(None, 5, -1), Some(4));
        assert_eq!(step_index(Some(2), 5, 10), Some(4));
        assert_eq!(step_index(Some(2), 5, -10), Some(0));
        assert_eq!(step_index(Some(9), 5, 0), Some(4), "목록이 줄었다");
    }

    #[test]
    fn range_selection_extends_and_collapses() {
        let mut s = RangeSelection::default();
        s.set(Some(3));
        s.extend(5);
        assert_eq!(s.range(), Some(3..=5));
        assert!(s.is_multi() && s.contains(4) && !s.contains(6));
        s.extend(1);
        assert_eq!(s.range(), Some(1..=3));
        assert!(s.collapse());
        assert_eq!(s.range(), Some(1..=1));
        assert!(!s.collapse());
        s.all(4);
        assert_eq!(s.range(), Some(0..=3));
        s.clamp(2);
        assert_eq!(s.range(), Some(0..=1));
        s.clamp(0);
        assert_eq!(s.range(), None);
    }

    #[test]
    fn every_command_has_a_key_and_unique_id() {
        let ids = command_ids();
        let set: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(set.len(), ids.len());
        let mut reg = ActionRegistry::new();
        register(&mut reg).unwrap();
        for id in ids {
            let spec = reg.get(id).unwrap();
            assert!(!spec.in_palette(), "{id}: 팔레트에 숨김");
            assert!(spec.keys().iter().any(|k| k.context.as_deref() == Some(LIST_CONTEXT)), "{id}");
        }
        // 찾기 칸에서 쓰는 키: ↑↓·PgUp/Dn·Enter·Ctrl+Enter·Esc
        let in_search: Vec<&str> =
            reg.specs().iter().filter(|s| s.keys().iter().any(|k| k.context.as_deref() == Some(SEARCH_INPUT))).map(|s| s.id().as_ref()).collect();
        assert_eq!(in_search.len(), 7, "{in_search:?}");
    }

    #[test]
    fn prefix_accumulates_and_times_out() {
        let t0 = Instant::now();
        let mut a = TypeAhead::default();
        assert_eq!(a.push("s", t0), ("s".into(), false));
        assert_eq!(a.push("e", t0 + Duration::from_millis(500)), ("se".into(), true));
        // 마지막 입력에서 800ms 이내면 계속 쌓인다(간격 기준)
        assert_eq!(a.push("l", t0 + Duration::from_millis(1200)), ("sel".into(), true));
        // 지나면 새로 시작
        assert_eq!(a.push("x", t0 + Duration::from_millis(2100)), ("x".into(), false));
        assert_eq!(a.active(t0 + Duration::from_millis(2100) + TIMEOUT + Duration::from_millis(1)), "");
    }

    #[test]
    fn step_handles_backspace_escape_and_modifiers() {
        let t0 = Instant::now();
        let mut a = TypeAhead::default();
        let k = |a: &mut TypeAhead, key: &str, ch: Option<&str>, m: bool, d: bool, ms: u64| step(a, key, ch, m, d, t0 + Duration::from_millis(ms));
        // 단축키 조합·글자 없는 키·조합 중(key_char 없음)은 무시
        assert_eq!(k(&mut a, "s", Some("s"), true, false, 0), Ahead::Ignore);
        assert_eq!(k(&mut a, "f5", None, false, false, 0), Ahead::Ignore);
        assert_eq!(k(&mut a, "tab", Some("\t"), false, false, 0), Ahead::Ignore);
        assert_eq!(k(&mut a, " ", Some(" "), false, false, 0), Ahead::Ignore, "처음 공백은 무시");
        assert_eq!(k(&mut a, "s", Some("s"), false, false, 0), Ahead::Search { prefix: "s".into(), inclusive: false });
        assert_eq!(k(&mut a, "e", Some("e"), false, false, 100), Ahead::Search { prefix: "se".into(), inclusive: true });
        assert_eq!(k(&mut a, "backspace", None, false, false, 200), Ahead::Search { prefix: "s".into(), inclusive: true });
        assert_eq!(k(&mut a, "backspace", None, false, false, 300), Ahead::Consumed);
        assert_eq!(k(&mut a, "backspace", None, false, false, 400), Ahead::Ignore, "쌓인 것이 없으면 원래 처리");
        // Esc: 쌓였으면 지움, 상세가 열려 있으면 건드리지 않음
        k(&mut a, "d", Some("d"), false, false, 500);
        assert_eq!(k(&mut a, "escape", None, false, true, 510), Ahead::Ignore);
        assert_eq!(k(&mut a, "escape", None, false, false, 520), Ahead::Consumed);
        assert_eq!(a.prefix(), "");
        assert_eq!(k(&mut a, "escape", None, false, false, 530), Ahead::Ignore);
        // 한글 확정 글자
        assert_eq!(k(&mut a, "ㅅ", Some("선"), false, false, 600), Ahead::Search { prefix: "선".into(), inclusive: false });
    }

    #[test]
    fn find_moves_to_next_match_and_wraps() {
        let names = ["Alpha", "beta", "Bravo", "gamma", "bold"];
        let by = |p: &'static str| move |i: usize| starts_with_ci(names[i], p);
        // 새로 시작: 지금 줄 다음부터(대소문자 무시)
        assert_eq!(find_from(5, Some(1), false, by("b")), Some(2));
        assert_eq!(find_from(5, Some(2), false, by("b")), Some(4));
        assert_eq!(find_from(5, Some(4), false, by("b")), Some(1), "끝에서 처음으로");
        // 이어 쌓은 접두사: 지금 줄부터(맞으면 머문다)
        assert_eq!(find_from(5, Some(2), true, by("br")), Some(2));
        assert_eq!(find_from(5, Some(1), true, by("br")), Some(2));
        // 현재 줄 없음 → 처음부터, 맞는 줄 없음 → None, 빈 목록
        assert_eq!(find_from(5, None, false, by("g")), Some(3));
        assert_eq!(find_from(5, Some(0), false, by("z")), None);
        assert_eq!(find_from(0, None, false, by("a")), None);
        // 자기 자신만 맞으면 한 바퀴 돌아 자기 자신
        assert_eq!(find_from(5, Some(3), false, by("g")), Some(3));
    }
}

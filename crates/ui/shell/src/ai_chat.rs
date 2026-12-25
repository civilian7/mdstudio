//! AI 채팅 패널 공용 부품(SQLStudio `src/ai/panel.rs`·MDStudio `src/ai_ui.rs`가 함께 쓴다).
//!
//! 두 앱의 채팅 패널은 같은 구성(머리 줄 · 카드 대화 · 작성부 · 슬래시 명령 · 높이 손잡이)이다. 앱마다 다른 것(작업·자료·보안 꼬리표)은
//! 앱에 두고, 여기에는 **툴킷 독립 계산과 작은 모양 조각**만 둔다.
//!
//! | 부분 | 내용 |
//! |---|---|
//! | [`composer`] | 입력란 높이(자동 1~6줄, 손잡이로 정한 수동 줄 수, 패널 높이 한도, 저장 파일 읽기·쓰기) |
//! | [`slash`] | 슬래시 명령(`/`) 목록이 열리는 입력인지, 이름·별칭 거르기 |
//! | [`toolbar_look`] | 작성부 도구 줄 모양(넓음 = 글자 단추, 좁음 = 아이콘만, 아주 좁음 = 보내기도 아이콘) |
//! | [`follow_after`] | 스트리밍 중 따라 내려가기(위로 올려 읽는 중이면 멈춤) |
//! | [`split_line_appearance`] | 높이 손잡이 모양(늘 1px 구분선, 호버·끌기·초점 때 주색) |

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// AI 작성부 입력란 높이(2026-10-26 사용자 "채팅내용을 입력하는 창의 크기조절이 가능해야 한다").
///
/// - 자동(기본): 입력란이 [`AUTO_MIN_ROWS`]줄에서 시작해 글에 따라 [`AUTO_MAX_ROWS`]줄까지 자란다.
/// - 수동: 대화 | 작성부 사이 손잡이를 끌어 정한 줄 수 `m`이 입력란의 **최소 높이**가 된다. 글이 길면 `max(m, 6)`줄까지 자란다.
/// - 한도: 입력란은 1줄 이상, 패널 높이의 [`MAX_RATIO`]와 "대화 영역 [`MIN_MESSAGE_ROWS`]줄 확보" 중 작은 쪽 이하.
/// - 높이는 **줄 수**로 남긴다(글꼴을 키워도 같은 줄 수로 어울린다). 자동이면 `rows: null`. 파일 자리는 앱이 정한다.
pub mod composer {
    use std::path::Path;

    /// 자동 높이의 줄 한도.
    pub const AUTO_MAX_ROWS: usize = 6;
    /// 기본(자동) 높이의 최소 줄 수(2026-10-26 사용자: 기본 높이를 입력란 6행 기준으로).
    pub const AUTO_MIN_ROWS: usize = 6;
    /// 입력란 최대 높이 = 패널 높이의 60%.
    pub const MAX_RATIO: f32 = 0.6;
    /// 대화 영역에 남길 최소 줄 수.
    pub const MIN_MESSAGE_ROWS: f32 = 3.;
    /// 저장 값 상한(파일이 깨졌을 때 터무니없는 값을 막는다).
    const SAVED_MAX: usize = 200;
    /// 아직 패널을 재지 않았을 때의 줄 한도.
    pub const UNKNOWN_MAX: usize = 60;

    /// 한 번의 그리기에서 잰 작성부 치수(창 좌표, 논리 px).
    #[derive(Clone, Copy, Debug, Default, PartialEq)]
    pub struct Geometry {
        /// 패널 전체 높이.
        pub panel_h: f32,
        /// 작성부 위 경계(손잡이 자리).
        pub composer_top: f32,
        /// 작성부 높이.
        pub composer_h: f32,
        /// 입력란 위·아래 경계.
        pub input_top: f32,
        pub input_bottom: f32,
        /// 입력란 한 줄 높이(입력 상태의 지난 배치, 모르면 0).
        pub line_h: f32,
        /// 입력란 테두리 + 안쪽 여백(높이 - 줄 수 × 줄 높이). 입력이 비었을 때(보이는 줄 수를 알 때) 다시 잰다.
        pub pad: f32,
    }

    impl Geometry {
        pub fn input_h(&self) -> f32 {
            (self.input_bottom - self.input_top).max(0.)
        }

        /// 재기를 마쳐 계산에 쓸 수 있는가.
        pub fn known(&self) -> bool {
            self.panel_h > 0. && self.line_h > 0. && self.input_h() > 0.
        }

        /// 지금 보이는 입력란 줄 수(어림, 1 이상).
        pub fn shown_rows(&self) -> usize {
            if !self.known() {
                return 1;
            }
            (((self.input_h() - self.pad) / self.line_h).round() as i64).max(1) as usize
        }

        /// 입력란 최대 줄 수: 패널 높이의 60% 와 "대화 영역 3줄 + 머리 줄 + 작성부의 입력란 밖 부분"을 뺀 높이 중 작은 쪽.
        pub fn max_rows(&self, header_h: f32) -> usize {
            if !self.known() {
                return UNKNOWN_MAX;
            }
            let outside = (self.composer_h - self.input_h()).max(0.);
            let by_ratio = self.panel_h * MAX_RATIO;
            let by_messages = self.panel_h - header_h - outside - MIN_MESSAGE_ROWS * self.line_h;
            let input = by_ratio.min(by_messages);
            (((input - self.pad) / self.line_h).floor() as i64).max(1) as usize
        }

        /// 손잡이를 창 y 로 끌었을 때 입력란 줄 수(1..=max). 입력란 아래 경계·작성부 안 입력란 위 부분은 끄는 동안 그대로다.
        pub fn rows_at(&self, y: f32, max: usize) -> usize {
            if !self.known() {
                return 1;
            }
            let above = (self.input_top - self.composer_top).max(0.);
            let h = self.input_bottom - y - above - self.pad;
            ((h / self.line_h).round() as i64).clamp(1, max.max(1) as i64) as usize
        }
    }

    /// 입력란 자람 범위 (최소 줄, 최대 줄). `manual`이 없으면 자동, 있으면 (m, max(m, 6)), 모두 `max` 안으로.
    pub fn grow_range(manual: Option<usize>, max: usize) -> (usize, usize) {
        let max = max.max(1);
        match manual {
            None => (AUTO_MIN_ROWS.min(max), AUTO_MAX_ROWS.min(max)),
            Some(m) => {
                let m = m.clamp(1, max);
                (m, m.max(AUTO_MAX_ROWS).min(max))
            }
        }
    }

    /// 키보드 조절: ↑ 한 줄 크게, ↓ 한 줄 작게(시작은 지금 보이는 줄 수), Home 자동.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Step {
        Grow,
        Shrink,
        Auto,
    }

    /// 키보드 한 걸음 뒤의 수동 줄 수(`None` = 자동).
    pub fn step(manual: Option<usize>, shown: usize, max: usize, step: Step) -> Option<usize> {
        let base = manual.unwrap_or(shown).max(1);
        match step {
            Step::Auto => None,
            Step::Grow => Some((base + 1).min(max.max(1))),
            Step::Shrink => Some(base.saturating_sub(1).max(1)),
        }
    }

    /// 키 이름(수정 키 없이 누른 것만)을 걸음으로: up = 크게, down = 작게, home = 자동.
    pub fn step_for_key(key: &str) -> Option<Step> {
        match key {
            "up" => Some(Step::Grow),
            "down" => Some(Step::Shrink),
            "home" => Some(Step::Auto),
            _ => None,
        }
    }

    #[derive(serde::Serialize, serde::Deserialize, Default)]
    struct Saved {
        #[serde(default)]
        rows: Option<usize>,
    }

    /// 남긴 수동 줄 수(없거나 깨졌으면 자동).
    pub fn load_from(path: &Path) -> Option<usize> {
        let text = std::fs::read_to_string(path).ok()?;
        let saved: Saved = serde_json::from_str(&text).ok()?;
        saved.rows.filter(|r| (1..=SAVED_MAX).contains(r))
    }

    /// 수동 줄 수를 남긴다(`None` = 자동).
    pub fn save_to(path: &Path, rows: Option<usize>) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let body = serde_json::to_string_pretty(&Saved { rows }).unwrap_or_default();
        lumi_atomic::atomic_write(path, body.as_bytes()).map_err(std::io::Error::other)
    }
}

/// 슬래시 명령(`/`) 목록의 열림 판정과 거르기. 항목 표·실행은 앱이 한다.
pub mod slash {
    /// 슬래시 목록이 열려야 하는 입력인가: `/`로 시작하고 공백(줄 바꿈 포함)이 아직 없다. 열리면 `/` 뒤 글을 돌려준다.
    pub fn query(text: &str) -> Option<&str> {
        let rest = text.strip_prefix('/')?;
        (!rest.chars().any(char::is_whitespace)).then_some(rest)
    }

    /// 이름·별칭이 `q`(소문자)에 맞는 정도: 0 = 이름 앞부분(빈 글 포함), 1 = 별칭 앞부분, 2 = 부분 일치, 안 맞으면 `None`.
    pub fn rank(name: &str, aliases: &[String], q: &str) -> Option<u8> {
        let name = name.to_lowercase();
        if q.is_empty() || name.starts_with(q) {
            return Some(0);
        }
        if aliases.iter().any(|a| a.to_lowercase().starts_with(q)) {
            return Some(1);
        }
        (name.contains(q) || aliases.iter().any(|a| a.to_lowercase().contains(q))).then_some(2)
    }

    /// 항목 번호를 거른 순서로(이름 앞부분 > 별칭 앞부분 > 부분 일치, 같으면 표 순서).
    pub fn filter_by<T>(items: &[T], q: &str, key: impl Fn(&T) -> (&str, &[String])) -> Vec<usize> {
        let q = q.to_lowercase();
        let mut ranked: Vec<(u8, usize)> = items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| {
                let (name, aliases) = key(it);
                rank(name, aliases, &q).map(|r| (r, i))
            })
            .collect();
        ranked.sort();
        ranked.into_iter().map(|(_, i)| i).collect()
    }

    /// 목록 줄 옮기기(돌아감). `n`이 0이면 0.
    pub fn step(sel: usize, n: usize, up: bool) -> usize {
        if n == 0 {
            return 0;
        }
        let sel = sel.min(n - 1);
        if up { (sel + n - 1) % n } else { (sel + 1) % n }
    }
}

/// 작성부 도구 줄 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarLook {
    /// 작업 단추에 글자.
    Full,
    /// 작업 단추는 아이콘만(툴팁에 이름·단축키).
    Icons,
    /// 보내기도 아이콘만.
    Tight,
}

/// 폭(px)과 UI 글꼴 크기로 도구 줄 모양을 고른다. 기준 값은 UI 13px일 때(글꼴을 키우면 함께 커진다). 0(아직 안 잼)은 넓음.
pub fn toolbar_look(width: f32, ui: f32) -> ToolbarLook {
    let s = ui / lumi_theme::layout::BASE_UI;
    if width <= 0. || width >= 480. * s {
        ToolbarLook::Full
    } else if width >= 230. * s {
        ToolbarLook::Icons
    } else {
        ToolbarLook::Tight
    }
}

/// 맨 아래로 볼 여유(논리 px, 값 비교용).
pub const FOLLOW_SLACK: f32 = 2.0;

/// 위로 올린 것으로 보는 최소 움직임(논리 px).
const SCROLL_UP_MIN: f32 = 0.5;

/// 따라가기 판정: 위로 올렸으면(위치 값이 커짐, 맨 아래 아님) 끄고, 맨 아래면 켠다. 그 밖에는 그대로.
pub fn follow_after(follow: bool, last_offset: Pixels, offset: Pixels, at_bottom: bool) -> bool {
    if at_bottom {
        true
    } else if f32::from(offset) > f32::from(last_offset) + SCROLL_UP_MIN {
        false
    } else {
        follow
    }
}

/// 스크롤 손잡이가 맨 아래(또는 넘치지 않음)에 있다.
pub fn at_bottom(scroll: &ScrollHandle) -> bool {
    let max = scroll.max_offset().y;
    let off = -scroll.offset().y;
    f32::from(max - off) <= FOLLOW_SLACK
}

/// 높이 손잡이(스플리터) 모양: 늘 보이는 1px 구분선(테마 `border`), 마우스를 올리거나 끄는 동안·초점이면 주색(`primary`).
/// 배경 1px 막대가 아니라 테두리 한 변이라 1.25·1.5배에서도 기기 1px(docs/24 '구분선 규칙').
pub fn split_line_appearance(focused: bool) -> gpui_kit::base::ResizeHandleRenderer {
    std::rc::Rc::new(move |handle: &gpui_kit::base::ResizeHandleContext, _: &mut Window, cx: &mut App| {
        let active = handle.state() != gpui_kit::base::ResizeHandleState::Idle;
        let color = if focused || active { cx.theme().primary } else { cx.theme().border };
        Some(div().flex_none().w_full().h(lumi_theme::layout::LINE).border_t_1().border_color(color).into_any_element())
    })
}

/// 끄는 동안 마우스를 따라다니는 빈 그림(손잡이 끌기용).
pub struct SplitGhost;

impl Render for SplitGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::composer::*;
    use super::*;

    fn geo() -> Geometry {
        // 패널 600, 작성부 위 500·높이 100, 입력란 530..568(1줄: 여백 18 + 줄 20)
        Geometry { panel_h: 600., composer_top: 500., composer_h: 100., input_top: 530., input_bottom: 568., line_h: 20., pad: 18. }
    }

    #[test]
    fn grow_range_auto_and_manual() {
        assert_eq!(grow_range(None, 60), (6, 6));
        assert_eq!(grow_range(Some(3), 60), (3, 6), "수동 3줄: 글이 길면 6줄까지");
        assert_eq!(grow_range(Some(10), 60), (10, 10), "수동 10줄: 한도도 10");
        assert_eq!(grow_range(Some(10), 8), (8, 8), "패널이 줄면 잘라 보임");
        assert_eq!(grow_range(None, 4), (4, 4));
        assert_eq!(grow_range(Some(0), 0), (1, 1));
    }

    #[test]
    fn geometry_rows_and_limits() {
        let g = geo();
        assert_eq!(g.shown_rows(), 1);
        assert_eq!(g.max_rows(32.), 17);
        assert_eq!(Geometry { panel_h: 200., ..g }.max_rows(32.), 1);
        assert_eq!(g.rows_at(500., 17), 1);
        assert_eq!(g.rows_at(440., 17), 4);
        assert_eq!(g.rows_at(590., 17), 1);
        assert_eq!(g.rows_at(-5000., 17), 17);
        assert_eq!(Geometry::default().max_rows(32.), UNKNOWN_MAX);
    }

    #[test]
    fn keyboard_steps() {
        assert_eq!(step(None, 2, 10, Step::Grow), Some(3), "자동이면 보이는 줄에서 시작");
        assert_eq!(step(Some(3), 5, 10, Step::Shrink), Some(2));
        assert_eq!(step(Some(1), 1, 10, Step::Shrink), Some(1));
        assert_eq!(step(Some(10), 10, 10, Step::Grow), Some(10));
        assert_eq!(step(Some(4), 4, 10, Step::Auto), None);
        assert_eq!(step_for_key("home"), Some(Step::Auto));
        assert_eq!(step_for_key("x"), None);
    }

    #[test]
    fn saved_rows_round_trip() {
        let dir = std::env::temp_dir().join(format!("lumi-shell-ai-composer-{}", std::process::id()));
        let p = dir.join("ai").join("composer.json");
        assert_eq!(load_from(&p), None, "파일 없음 = 자동");
        save_to(&p, Some(5)).unwrap();
        assert_eq!(load_from(&p), Some(5));
        save_to(&p, None).unwrap();
        assert_eq!(load_from(&p), None);
        std::fs::write(&p, "{\"rows\": 100000}").unwrap();
        assert_eq!(load_from(&p), None, "터무니없는 값은 자동");
        std::fs::write(&p, "깨짐").unwrap();
        assert_eq!(load_from(&p), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slash_query_and_filter() {
        use super::slash::*;
        assert_eq!(query("/"), Some(""));
        assert_eq!(query("/sql 글"), None);
        assert_eq!(query("a /b"), None);
        let items: Vec<(String, Vec<String>)> = vec![
            ("설명".into(), vec!["explain".into()]),
            ("요약".into(), vec!["summary".into()]),
            ("explain-plan".into(), vec![]),
        ];
        fn key(it: &(String, Vec<String>)) -> (&str, &[String]) {
            (it.0.as_str(), it.1.as_slice())
        }
        assert_eq!(filter_by(&items, "", key).len(), 3);
        assert_eq!(filter_by(&items, "EXPLAIN", key), vec![2, 0]);
        assert_eq!(filter_by(&items, "mm", key), vec![1]);
        assert_eq!(step(0, 3, true), 2);
        assert_eq!(step(2, 3, false), 0);
        assert_eq!(step(5, 0, false), 0);
    }

    #[test]
    fn toolbar_look_and_follow() {
        assert_eq!(toolbar_look(0., 13.), ToolbarLook::Full);
        assert_eq!(toolbar_look(300., 13.), ToolbarLook::Icons);
        assert_eq!(toolbar_look(100., 13.), ToolbarLook::Tight);
        assert!(follow_after(true, Pixels::from(-100.0_f32), Pixels::from(-100.0_f32), false));
        assert!(!follow_after(true, Pixels::from(-100.0_f32), Pixels::from(-40.0_f32), false));
        assert!(follow_after(false, Pixels::from(-90.0_f32), Pixels::from(-300.0_f32), true));
    }
}

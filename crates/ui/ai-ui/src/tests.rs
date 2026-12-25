use core::prelude::v1::test;

use std::path::PathBuf;

use gpui::TestAppContext;
use lumi_ai::preset::AiPreset;

use crate::cli;

fn keys(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| l.split_once(" =").map(|(k, _)| k.trim().to_string())).filter(|k| !k.starts_with('#') && !k.is_empty()).collect()
}

/// 한국어·영어 카탈로그의 키가 같다.
#[test]
fn catalogs_have_the_same_keys() {
    let (ko, en) = (keys(include_str!("../locales/ko/ai-ui.ftl")), keys(include_str!("../locales/en/ai-ui.ftl")));
    assert_eq!(ko, en);
    assert!(ko.len() >= 10);
}

/// 코드가 쓰는 문구 키가 모두 카탈로그에 있다.
#[test]
fn every_used_string_exists() {
    lumi_i18n::global();
    crate::register_catalogs(lumi_i18n::global()).unwrap();
    for k in [
        "aiui.cli.status.detecting",
        "aiui.cli.status.unknown",
        "aiui.cli.status.missing",
        "aiui.cli.status.broken",
        "aiui.cli.status.unchecked",
        "aiui.cli.detail.unchecked",
        "aiui.cli.detail.options_unchecked",
        "aiui.cli.status.ready",
        "aiui.cli.searched",
        "aiui.cli.no_install",
        "aiui.cli.broken.timeout",
        "aiui.consent.title",
        "aiui.consent.body",
        "aiui.consent.remember",
        "aiui.consent.send",
        "aiui.settings.status_key",
        "aiui.settings.status_key_unsaved",
        "aiui.settings.status_key_clearing",
        "aiui.settings.status_keyless",
        "aiui.settings.status_none",
        "aiui.settings.default_badge",
        "aiui.settings.recommended_badge",
        "aiui.settings.group_detected",
        "aiui.settings.follow_default",
    ] {
        let v = lumi_i18n::t!(k);
        assert!(!v.is_empty() && v != k && v != k.replace('.', "-"), "{k} 문구 없음: {v}");
    }
}

/// 시험 빌드는 검색 폴더를 주입했을 때만 감지한다(실제 CLI 를 보지 않는다).
#[gpui::test]
fn test_builds_detect_only_with_injected_dirs(cx: &mut TestAppContext) {
    cx.update(|cx| {
        assert!(cli::search_dirs(cx, true).is_none());
        cx.set_global(cli::CliSearchDirs(vec![PathBuf::from("nowhere")]));
        assert_eq!(cli::search_dirs(cx, true), Some(vec![PathBuf::from("nowhere")]));
    });
}

/// 빈 폴더만 뒤지면 CLI 셋(Claude·Codex·Gemini) 모두 설치 안 됨으로 잡히고, 로그·진단에는 경로가 없다.
#[gpui::test]
fn detection_in_an_empty_dir_reports_missing(cx: &mut TestAppContext) {
    let dir = std::env::temp_dir().join("lumi-ai-ui-empty-search");
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| {
        crate::register_catalogs(lumi_i18n::global()).unwrap();
        cli::start_detection(vec![dir.clone()], cx, |_| {});
    });
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(!cli::is_detecting(cx) && cli::is_loaded(cx));
        assert!(!cli::ready(cx, AiPreset::ClaudeCli));
        let (text, ok) = cli::badge(cx, AiPreset::ClaudeCli);
        assert!(!ok && text == lumi_i18n::t!("aiui.cli.status.missing"), "{text}");
        let diag = cli::diag_summary(cx);
        assert!(diag.contains("claude_cli missing") && diag.contains("codex_cli missing") && diag.contains("gemini_cli missing") && !diag.contains("lumi-ai-ui-empty"), "{diag}");
        assert_eq!(cli::badge(cx, AiPreset::GeminiCli), (lumi_i18n::t!("aiui.cli.status.missing"), false));
        assert!(cli::probe_timeout(AiPreset::GeminiCli) > cli::probe_timeout(AiPreset::ClaudeCli), "Node CLI 는 넉넉히");
        // 전송 고지는 이번 실행 동안만 기억할 수 있다
        assert!(!cli::session_consented(cx, AiPreset::CodexCli));
        cli::note_session_consent(cx, AiPreset::CodexCli);
        assert!(cli::session_consented(cx, AiPreset::CodexCli));
    });
}

mod chat_tests {
    use core::prelude::v1::test;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use gpui::{AnyElement, Context, IntoElement, Modifiers, ParentElement as _, Render, ScrollHandle, Styled as _, TestAppContext, Window};

    use crate::chat::{SlashIds, SlashRow, slash_popup};

    struct Probe {
        scroll: ScrollHandle,
        picked: Rc<RefCell<Vec<usize>>>,
        hovered: Rc<Cell<usize>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let rows = vec![
                SlashRow { name: "explain".into(), desc: "설명".into(), enabled: true, kbd: None },
                SlashRow { name: "fix".into(), desc: "고치기".into(), enabled: true, kbd: None },
                SlashRow { name: "off".into(), desc: "흐림".into(), enabled: false, kbd: None },
            ];
            let (picked, hovered) = (self.picked.clone(), self.hovered.clone());
            let popup: AnyElement = slash_popup(
                SlashIds { list: "t-slash", row: "t-slash-row" },
                rows,
                0,
                &self.scroll,
                None,
                Rc::new(move |n, _| hovered.set(n)),
                Rc::new(move |n, _, _| picked.borrow_mut().push(n)),
                cx,
            );
            // 목록은 부모 위쪽으로 뜨므로 부모를 창 아래쪽에 둔다
            gpui_kit::component::v_flex().size_full().justify_end().child(gpui::div().relative().h(gpui::px(20.)).w_full().child(popup))
        }
    }

    /// 슬래시 목록: 쓸 수 있는 줄을 누르면 그 순번이 전달되고, 흐린 줄은 눌려도 전달되지 않는다(자동 실행 경로 없음).
    #[gpui::test]
    fn slash_popup_picks_enabled_rows_only(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            lumi_theme::install(cx, lumi_theme::Mode::Light).unwrap();
        });
        let picked = Rc::new(RefCell::new(Vec::new()));
        let hovered = Rc::new(Cell::new(usize::MAX));
        let (p2, h2) = (picked.clone(), hovered.clone());
        let (_view, vcx) = cx.add_window_view(move |_, _| Probe { scroll: ScrollHandle::new(), picked: p2, hovered: h2 });
        vcx.run_until_parked();
        let r1 = vcx.debug_bounds("t-slash-row-1").expect("줄 1 그림");
        let r2 = vcx.debug_bounds("t-slash-row-2").expect("줄 2 그림");
        vcx.simulate_mouse_move(r1.center(), None, Modifiers::default());
        vcx.run_until_parked();
        assert_eq!(hovered.get(), 1);
        vcx.simulate_click(r1.center(), Modifiers::default());
        vcx.simulate_click(r2.center(), Modifiers::default());
        assert_eq!(*picked.borrow(), vec![1], "흐린 줄(2)은 전달되지 않는다");
    }
}

mod card_composer_tests {
    use core::prelude::v1::test;
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{AppContext as _, Context, IntoElement, Modifiers, ParentElement as _, Render, Styled as _, TestAppContext, Window};
    use gpui_kit::assets::IconName as Lucide;

    use crate::composer::ComposerState;
    use crate::message::{AnswerCard, UserCard, answer_card, icon_button, user_card};

    struct Cards {
        clicks: Rc<Cell<usize>>,
    }

    impl Render for Cards {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let clicks = self.clicks.clone();
            let btn = icon_button("t-card-btn".into(), Lucide::Copy, "복사".into(), cx).on_click(move |_, _, _| clicks.set(clicks.get() + 1)).into_any_element();
            let user = user_card(
                UserCard {
                    id: "t-user".into(),
                    head_id: "t-user-head".into(),
                    title: "질문".into(),
                    sub: None,
                    buttons: vec![btn],
                    top_note: None,
                    body: gpui::div().child("본문").into_any_element(),
                    foot: gpui::div().child("시각").into_any_element(),
                },
                cx,
            );
            let answer = answer_card(
                AnswerCard {
                    id: "t-answer".into(),
                    head_id: "t-answer-head".into(),
                    label: "답".into(),
                    sub: Some("모델".into()),
                    buttons: Vec::new(),
                    body: gpui::div().child("답 본문").into_any_element(),
                    inside: None,
                    below: vec![crate::message::error_line("오류".into(), cx)],
                },
                cx,
            );
            gpui_kit::component::v_flex().size_full().child(user).child(answer)
        }
    }

    /// 카드 틀: 질문·답 카드와 헤더가 그려지고, 헤더 단추는 사용자가 누를 때만 앱 클로저를 부른다(자동 실행 경로 없음).
    #[gpui::test]
    fn cards_render_and_header_button_runs_only_on_click(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            lumi_theme::install(cx, lumi_theme::Mode::Light).unwrap();
        });
        let clicks = Rc::new(Cell::new(0));
        let c2 = clicks.clone();
        let (_view, vcx) = cx.add_window_view(move |_, _| Cards { clicks: c2 });
        vcx.run_until_parked();
        for id in ["t-user", "t-user-head", "t-answer", "t-answer-head"] {
            assert!(vcx.debug_bounds(id).is_some(), "{id} 그림");
        }
        assert_eq!(clicks.get(), 0, "그리기만으로는 불리지 않는다");
        let b = vcx.debug_bounds("t-card-btn").expect("헤더 단추 그림");
        vcx.simulate_click(b.center(), Modifiers::default());
        assert_eq!(clicks.get(), 1);
    }

    struct Probe {
        state: ComposerState,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            gpui::div()
        }
    }

    /// 작성부 상태: 수동 높이는 파일에 남고 다시 불러오며, 자동으로 돌리면 `null` 로 남는다. 끄는 중(save=false)에는 남기지 않는다.
    #[gpui::test]
    fn composer_rows_persist_only_when_asked(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            lumi_theme::install(cx, lumi_theme::Mode::Light).unwrap();
        });
        let dir = std::env::temp_dir().join(format!("lumi-ai-ui-composer-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("composer.json");
        let f2 = file.clone();
        let (view, vcx) = cx.add_window_view(move |_, cx| Probe { state: ComposerState::new(Some(f2), cx) });
        view.update(vcx, |p, cx| {
            assert_eq!(p.state.rows, None);
            p.state.set_rows(Some(9), false, cx);
            assert_eq!(p.state.rows, Some(9));
        });
        assert!(!file.exists(), "끄는 중에는 남기지 않는다");
        view.update(vcx, |p, cx| p.state.set_rows(Some(9), true, cx));
        assert_eq!(lumi_shell::ai_chat::composer::load_from(&file), Some(9));
        // 다시 만들면 남긴 값을 불러온다
        let f3 = file.clone();
        let (view2, vcx2) = cx.add_window_view(move |_, cx| Probe { state: ComposerState::new(Some(f3), cx) });
        view2.update(vcx2, |p, cx| {
            assert_eq!(p.state.rows, Some(9));
            p.state.set_rows(None, true, cx);
        });
        assert_eq!(lumi_shell::ai_chat::composer::load_from(&file), None, "자동이면 값이 없다");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

mod settings_tests {
    use core::prelude::v1::test;
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{Context, IntoElement, Modifiers, Render, Styled as _, TestAppContext, Window};

    use crate::settings::{KeyRowStatus, ProviderRow, RosterEntry, Tone, provider_list};

    /// 키 상태 규칙: 입력만 했으면 '저장 안 됨', 지울 예정이면 '지움', 저장돼 있으면 등록됨, 키 없이 쓰는 주소는 키 없이 사용.
    #[test]
    fn key_status_rules_and_tones() {
        assert_eq!(KeyRowStatus::of(true, false, false, true), KeyRowStatus::Unsaved);
        assert_eq!(KeyRowStatus::of(true, true, true, true), KeyRowStatus::Unsaved, "입력이 지움보다 앞선다");
        assert_eq!(KeyRowStatus::of(false, true, true, true), KeyRowStatus::Clearing);
        assert_eq!(KeyRowStatus::of(false, true, false, true), KeyRowStatus::Stored);
        assert_eq!(KeyRowStatus::of(false, false, false, true), KeyRowStatus::Keyless);
        assert_eq!(KeyRowStatus::of(false, false, false, false), KeyRowStatus::None);
        assert_eq!(KeyRowStatus::Unsaved.tone(), Tone::Warn);
        assert_eq!(KeyRowStatus::Clearing.tone(), Tone::Warn);
        assert_eq!(KeyRowStatus::None.tone(), Tone::Muted);
        assert_eq!(KeyRowStatus::Stored.tone(), Tone::Good);
    }

    struct Probe {
        picked: Rc<RefCell<Vec<usize>>>,
    }

    impl Render for Probe {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let row = |index: usize, name: &str, selected: bool| {
                RosterEntry::Row(ProviderRow {
                    index,
                    name: name.into(),
                    model: "모델".into(),
                    status: "키 등록됨".into(),
                    tone: Tone::Good,
                    badge: (index == 0).then(|| "기본".to_string()),
                    tooltip: "안내".into(),
                    selected,
                })
            };
            let entries = vec![row(0, "첫째", true), row(1, "둘째", false), RosterEntry::Separator("자동 감지".into()), row(2, "셋째", false)];
            let picked = self.picked.clone();
            provider_list(entries, Rc::new(move |i, _, _| picked.borrow_mut().push(i)), cx).w(gpui::px(480.))
        }
    }

    /// 등록 목록: 줄을 누르면 그 줄 번호가 전달되고, 구분선은 눌러도 아무 일도 없다.
    #[gpui::test]
    fn provider_list_selects_rows_not_separators(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            lumi_theme::install(cx, lumi_theme::Mode::Light).unwrap();
        });
        let picked = Rc::new(RefCell::new(Vec::new()));
        let p2 = picked.clone();
        let (_view, vcx) = cx.add_window_view(move |_, _| Probe { picked: p2 });
        vcx.run_until_parked();
        let r1 = vcx.debug_bounds("ai-preset-row").or(None);
        let _ = r1;
        // 줄 ID 는 ("ai-preset-row", 번호) 라 debug_selector 가 없다 — 구분선 ID 로 위치를 잡고 위아래 줄을 누른다
        let sep = vcx.debug_bounds("ai-preset-separator").expect("구분선 그림");
        vcx.simulate_click(sep.center(), Modifiers::default());
        assert!(picked.borrow().is_empty(), "구분선은 전달되지 않는다");
        let below = gpui::point(sep.center().x, sep.center().y + sep.size.height + gpui::px(6.));
        vcx.simulate_click(below, Modifiers::default());
        assert_eq!(*picked.borrow(), vec![2], "구분선 아래 줄(셋째)");
        let above = gpui::point(sep.center().x, sep.center().y - sep.size.height - gpui::px(6.));
        vcx.simulate_click(above, Modifiers::default());
        assert_eq!(*picked.borrow(), vec![2, 1], "구분선 위 줄(둘째)");
    }
}

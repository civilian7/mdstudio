//! 명령 장부 시험: 등록 오류(같은 이름공간·중복·정의), 찾기(노출 거르개·켜짐), 실행(거르기 순서·결과 회신·
//! 감싼 액션이 실제로 돌았나·창 닫힘·처리기 안 재진입).

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyWindowHandle, TestAppContext};
use gpui_kit::{AppContext as _, Context, IntoElement, Render, Styled as _, Task, Window, WindowOptions, div};
use serde_json::json;

use super::*;
use crate::registry::{ActionRegistry, ActionSpec};

gpui_kit::actions!(commands_test, [CtToggle, CtLocked, CtWrite]);

struct Blank;

impl Render for Blank {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

/// 감싼 액션이 돈 횟수.
#[derive(Default)]
struct Ran(usize);
impl gpui_kit::Global for Ran {}

const FTL: &str = "action-ctest-toggle = 시험 패널\naction-ctest-toggle-desc = Show or hide the test panel\naction-ctest-locked = 잠긴 시험\naction-ctest-write = 시험 쓰기...\naction-ctest-echo = 메아리\naction-ctest-echo-desc = Echo the text back\naction-ctest-closed = 닫힌 명령\n";

fn start(cx: &mut TestAppContext) -> AnyWindowHandle {
    for lang in ["ko", "en"] {
        lumi_i18n::global().add_ftl(lang, "commands-test.ftl", FTL).unwrap();
    }
    cx.update(|cx| {
        gpui_kit::init(cx);
        let mut reg = ActionRegistry::new();
        reg.register(ActionSpec::new("ctest.toggle", CtToggle)).unwrap();
        reg.register(ActionSpec::new("ctest.locked", CtLocked).enabled_when(|_| false)).unwrap();
        reg.register(ActionSpec::new("ctest.write", CtWrite)).unwrap();
        cx.set_global(reg);
        cx.set_global(Ran::default());
        cx.on_action(|_: &CtToggle, cx| cx.global_mut::<Ran>().0 += 1);
        cx.on_action(|_: &CtWrite, cx| cx.global_mut::<Ran>().0 += 100);
        let w = cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Blank)).unwrap();
        w.into()
    })
}

fn echo_meta() -> CommandMeta {
    CommandMeta::new("ctest.echo", Kind::Read)
        .described()
        .arg_spec(ArgSpec::new("text", ArgType::Str { max: 10 }).required())
        .arg("times", ArgType::Int { min: 1, max: 3 }, false)
        .expose(Exposure::AI)
}

fn echo_handler() -> Handler {
    Rc::new(|inv: Invocation, _: &mut Window, _: &mut App| {
        let text = inv.args["text"].as_str().unwrap_or_default().to_string();
        let times = inv.args.get("times").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
        let out = text.repeat(times);
        Task::ready(Outcome::done_with(json!({ "echo": out, "origin": inv.origin.tag() }), format!("echoed {out}")))
    })
}

/// 등록 + 허용 목록. 닫힌 명령 하나(`ctest.closed`)를 둔다.
fn install(cx: &mut TestAppContext) {
    cx.update(|cx| {
        expose_action(cx, "ctest.toggle", Kind::View, Exposure::ai_and_agent()).unwrap();
        expose_action(cx, "ctest.locked", Kind::View, Exposure::AI).unwrap();
        expose_action(cx, "ctest.write", Kind::Write, Exposure::AI).unwrap();
        register(cx, echo_meta(), echo_handler()).unwrap();
        let closed = CommandMeta::new("ctest.closed", Kind::Read);
        register(cx, closed, Rc::new(|_, _, _| Task::ready(Outcome::done("closed ran")))).unwrap();
    });
}

/// 명령을 돌려 결과를 받는다(UI 스레드 일을 끝까지 돌린다).
fn run_now(cx: &mut TestAppContext, w: AnyWindowHandle, id: &str, args: Value, origin: Origin) -> Outcome {
    let out: Rc<RefCell<Option<Outcome>>> = Rc::default();
    let o = out.clone();
    let id = id.to_string();
    cx.update(move |cx| {
        let task = run(cx, &id, args, origin, w);
        cx.spawn(async move |_| *o.borrow_mut() = Some(task.await)).detach();
    });
    cx.run_until_parked();
    out.borrow_mut().take().expect("결과가 와야 한다")
}

fn chat() -> Origin {
    Origin::Chat { conv: 1, tainted: false }
}

fn ran(cx: &mut TestAppContext) -> usize {
    cx.read(|cx| cx.global::<Ran>().0)
}

#[gpui::test]
fn registration_errors(cx: &mut TestAppContext) {
    let _w = start(cx);
    install(cx);
    cx.update(|cx| {
        // 액션과 같은 이름공간
        let e = register(cx, CommandMeta::new("ctest.toggle", Kind::Read), echo_handler()).unwrap_err();
        assert_eq!(e, CommandError::ActionIdTaken("ctest.toggle".into()));
        // 중복
        assert_eq!(register(cx, echo_meta(), echo_handler()).unwrap_err(), CommandError::DuplicateId("ctest.echo".into()));
        assert_eq!(expose_action(cx, "ctest.toggle", Kind::View, Exposure::AI).unwrap_err(), CommandError::DuplicateId("ctest.toggle".into()));
        // 없는 액션
        assert_eq!(expose_action(cx, "ctest.nope", Kind::View, Exposure::AI).unwrap_err(), CommandError::UnknownAction("ctest.nope".into()));
        // 정의 오류
        let bad = CommandMeta::new("ctest.bad", Kind::Read).arg("X", ArgType::Bool, false);
        assert!(matches!(register(cx, bad, echo_handler()), Err(CommandError::BadDefinition(_))));
        let reg = CommandRegistry::global(cx).unwrap();
        assert_eq!(reg.len(), 5);
        assert!(reg.is_action("ctest.toggle") && !reg.is_action("ctest.echo"));
        // 감싼 액션: 제목 키는 액션 문구, 설명은 문구가 있을 때만
        let m = reg.get("ctest.toggle").unwrap();
        assert_eq!(m.title_key, "action.ctest.toggle");
        assert_eq!(m.desc_key.as_deref(), Some("action.ctest.toggle.desc"));
        assert_eq!(reg.get("ctest.locked").unwrap().desc_key, None);
        assert!(m.args.is_empty());
    });
}

#[gpui::test]
fn find_filters_by_exposure_and_reports_enabled(cx: &mut TestAppContext) {
    let _w = start(cx);
    install(cx);
    cx.update(|cx| {
        let ids = |hits: &[Hit]| hits.iter().map(|h| h.id.clone()).collect::<Vec<_>>();
        let all_ai = find(cx, "", Exposure::AI, 50);
        assert_eq!(ids(&all_ai), ["ctest.toggle", "ctest.locked", "ctest.write", "ctest.echo"], "닫힌 명령은 AI 에 안 보인다");
        assert_eq!(find(cx, "", Exposure::NONE, 50).len(), 5, "거르개 없음 = 사람용 = 모두");
        assert_eq!(ids(&find(cx, "", Exposure::AGENT_CLI, 50)), ["ctest.toggle"]);
        // 설명(영어)·제목(한국어)·ID 로 찾는다
        assert_eq!(ids(&find(cx, "hide panel", Exposure::AI, 5)), ["ctest.toggle"]);
        assert_eq!(ids(&find(cx, "메아리", Exposure::AI, 5)), ["ctest.echo"]);
        assert_eq!(ids(&find(cx, "ctest", Exposure::AI, 2)).len(), 2, "limit");
        let locked = find(cx, "잠긴", Exposure::AI, 5);
        assert_eq!(locked.len(), 1);
        assert!(!locked[0].enabled, "액션 켜짐 조건이 결과에 보인다");
        let echo = &find(cx, "echo", Exposure::AI, 1)[0];
        assert!(echo.enabled);
        assert_eq!(echo.kind, Kind::Read);
        assert_eq!(echo.schema["required"], json!(["text"]));
        let j = echo.to_json();
        assert_eq!(j["kind"], json!("read"));
        assert_eq!(j["args"]["properties"]["times"]["maximum"], json!(3));
    });
}

#[gpui::test]
fn run_checks_in_order_and_replies(cx: &mut TestAppContext) {
    let w = start(cx);
    install(cx);
    // 감싼 액션: 결과가 오기 전에 액션이 돌았다
    let o = run_now(cx, w, "ctest.toggle", json!({}), chat());
    assert!(o.is_done(), "{o:?}");
    assert_eq!(o.summary(), "시험 패널");
    assert_eq!(ran(cx), 1);
    // 인자 명령
    let o = run_now(cx, w, "ctest.echo", json!({ "text": "ab", "times": 2 }), chat());
    assert_eq!(o, Outcome::done_with(json!({ "echo": "abab", "origin": "chat:1" }), "echoed abab"));
    // 인자 검사: 모르는 키·필수·범위·타입
    for (args, what) in [
        (json!({ "text": "a", "x": 1 }), "unknown argument 'x'"),
        (json!({}), "missing required argument 'text'"),
        (json!({ "text": "a", "times": 9 }), "must be in 1..=3"),
        (json!({ "text": 5 }), "argument 'text' must be string"),
        (json!("text"), "must be a JSON object"),
    ] {
        let o = run_now(cx, w, "ctest.echo", args, chat());
        assert!(o.is_refused() && o.summary().contains(what), "{what}: {o:?}");
    }
    // 노출: 닫힌 명령은 AI 에게 없는 명령과 같다, 사람은 부른다
    let o = run_now(cx, w, "ctest.closed", json!({}), chat());
    assert_eq!(o, Outcome::refused("unknown command: ctest.closed"));
    assert_eq!(run_now(cx, w, "ctest.nothing", json!({}), chat()), Outcome::refused("unknown command: ctest.nothing"));
    assert!(run_now(cx, w, "ctest.closed", json!({}), Origin::User).is_done());
    // 통로가 다르면 닫힘(echo 는 AI 만)
    let agent = Origin::Agent { session: "s".into(), tainted: false };
    assert!(run_now(cx, w, "ctest.echo", json!({ "text": "a" }), agent.clone()).is_refused());
    assert!(run_now(cx, w, "ctest.toggle", json!({}), agent).is_done());
    // 켜짐 조건
    let o = run_now(cx, w, "ctest.locked", json!({}), chat());
    assert!(o.summary().contains("not available"), "{o:?}");
    // 쓰기는 사람이 아닌 쪽에서 막힘(E1: 확인 창 없음), 사람은 실행. '...' 제목은 사용자가 마친다
    let before = ran(cx);
    let o = run_now(cx, w, "ctest.write", json!({}), chat());
    assert!(o.summary().contains("needs user confirmation"), "{o:?}");
    assert_eq!(ran(cx), before, "거절된 쓰기는 액션을 보내지 않는다");
    let o = run_now(cx, w, "ctest.write", json!({}), Origin::User);
    assert!(o.summary().ends_with("the user finishes it"), "{o:?}");
    assert_eq!(ran(cx), before + 100);
    // 실행 문맥
    cx.update(|cx| {
        register(cx, CommandMeta::new("ctest.needs", Kind::Read).needs(Needs::Console).expose(Exposure::AI), echo_handler()).unwrap();
        update_registry(cx, |r, _| r.set_needs_check(|n, _| n != Needs::Console));
    });
    assert!(run_now(cx, w, "ctest.needs", json!({}), chat()).summary().contains("not available"));
}

/// 처리기 안에서 장부를 고치고(이중 빌림 없음) 같은 창으로 다시 `run` 해도(창 빌림 중) 패닉 없이 거절된다.
#[gpui::test]
fn reentrant_handler_does_not_panic(cx: &mut TestAppContext) {
    let w = start(cx);
    install(cx);
    cx.update(|cx| {
        let meta = CommandMeta::new("ctest.nested", Kind::Read).expose(Exposure::AI);
        register(
            cx,
            meta,
            Rc::new(move |inv: Invocation, window: &mut Window, cx: &mut App| {
                // 장부 고치기
                register(cx, CommandMeta::new("ctest.late", Kind::Read), echo_handler()).unwrap();
                // 빌린 창으로 run → 거절(바로 끝나는 Task)
                let inner = run(cx, "ctest.echo", json!({ "text": "x" }), inv.origin.clone(), inv.window);
                // 창 안에서는 invoke 로 부른다
                let via_invoke = invoke("ctest.echo", Invocation { args: json!({ "text": "y" }), ..inv }, window, cx);
                cx.spawn(async move |_| {
                    let a = inner.await;
                    let b = via_invoke.await;
                    Outcome::done_with(json!({ "run": a.to_json(), "invoke": b.to_json() }), "nested")
                })
            }),
        )
        .unwrap();
    });
    let o = run_now(cx, w, "ctest.nested", json!({}), chat());
    let Outcome::Done { value, .. } = o else { panic!("{o:?}") };
    assert_eq!(value["run"], json!({ "status": "refused", "reason": "the window is closed or busy" }));
    assert_eq!(value["invoke"]["value"]["echo"], json!("y"));
    assert!(cx.read(|cx| CommandRegistry::global(cx).unwrap().get("ctest.late").is_some()));
}

#[gpui::test]
fn closed_window_is_refused(cx: &mut TestAppContext) {
    let w = start(cx);
    install(cx);
    cx.update_window(w, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    let o = run_now(cx, w, "ctest.toggle", json!({}), chat());
    assert_eq!(o, Outcome::refused("the window is closed or busy"));
    assert_eq!(ran(cx), 0);
}

/// 확인 카드(docs/90 6절, E2): 사람이 아닌 쪽의 쓰기는 `Pending` → 사람이 승인하면 실행·결과, 거절하면 거절,
/// 부른 쪽이 거두면 카드를 닫고 거절. 사람(User)은 확인 없이 바로. 카드를 못 띄우면 거절.
#[gpui::test]
fn confirm_card_gates_writes_from_non_users(cx: &mut TestAppContext) {
    let w = start(cx);
    install(cx);
    // 앱 쪽 카드 흉내: 요청을 모으고, 거둘 때 표시를 남긴다
    let asked: Rc<RefCell<Vec<ConfirmReq>>> = Rc::default();
    let closed: Rc<RefCell<Vec<u64>>> = Rc::default();
    let (a, c) = (asked.clone(), closed.clone());
    cx.update(|cx| {
        update_registry(cx, move |r, _| {
            let (a, c) = (a.clone(), c.clone());
            r.set_confirm(move |req, _, _| {
                let t = req.ticket;
                a.borrow_mut().push(req);
                let c = c.clone();
                Some(Box::new(move |_: &mut App| c.borrow_mut().push(t)))
            })
        })
    });
    let wait_now = |cx: &mut TestAppContext, ticket: u64| -> Rc<RefCell<Option<Outcome>>> {
        let out: Rc<RefCell<Option<Outcome>>> = Rc::default();
        let o = out.clone();
        cx.update(|cx| {
            let t = wait(cx, ticket);
            cx.spawn(async move |_| *o.borrow_mut() = Some(t.await)).detach();
        });
        cx.run_until_parked();
        out
    };
    let pending = |o: &Outcome| match o {
        Outcome::Pending { ticket, summary } => {
            assert!(summary.starts_with("waiting for the user to confirm"), "{summary}");
            *ticket
        }
        other => panic!("Pending 이어야 한다: {other:?}"),
    };
    // 1) 승인 → 실행
    let before = ran(cx);
    let t1 = pending(&run_now(cx, w, "ctest.write", json!({}), chat()));
    assert_eq!(ran(cx), before, "승인 전에는 실행하지 않는다");
    assert_eq!(asked.borrow().len(), 1);
    assert_eq!(asked.borrow()[0].meta.id, "ctest.write");
    assert_eq!(asked.borrow()[0].origin, chat());
    assert_eq!(cx.read(|cx| CommandRegistry::global(cx).unwrap().pending_tickets()), vec![t1]);
    let got = wait_now(cx, t1);
    assert!(got.borrow().is_none(), "답 전에는 기다린다");
    cx.update(|cx| answer(cx, t1, true));
    cx.run_until_parked();
    assert_eq!(ran(cx), before + 100, "승인하면 실행");
    assert!(got.borrow().as_ref().is_some_and(Outcome::is_done), "{:?}", got.borrow());
    assert!(closed.borrow().is_empty(), "답한 카드는 거두지 않는다(스스로 닫힘)");
    // 2) 거절
    let t2 = pending(&run_now(cx, w, "ctest.write", json!({}), chat()));
    let got = wait_now(cx, t2);
    cx.update(|cx| answer(cx, t2, false));
    cx.run_until_parked();
    assert_eq!(*got.borrow(), Some(Outcome::refused("the user declined")));
    assert_eq!(ran(cx), before + 100);
    // 3) 거둠(기한·취소) → 카드 닫기, 늦은 승인은 무시
    let t3 = pending(&run_now(cx, w, "ctest.write", json!({}), chat()));
    let got = wait_now(cx, t3);
    cx.update(|cx| withdraw(cx, t3, "cancelled"));
    cx.run_until_parked();
    assert_eq!(*got.borrow(), Some(Outcome::refused("cancelled")));
    assert_eq!(*closed.borrow(), vec![t3]);
    cx.update(|cx| answer(cx, t3, true));
    cx.run_until_parked();
    assert_eq!(ran(cx), before + 100, "거둔 뒤 승인은 실행하지 않는다");
    assert!(cx.read(|cx| CommandRegistry::global(cx).unwrap().pending_tickets()).is_empty());
    // 4) 사람은 확인 없이 바로, 읽기는 확인 없이
    let asked_before = asked.borrow().len();
    assert!(run_now(cx, w, "ctest.write", json!({}), Origin::User).is_done());
    assert!(run_now(cx, w, "ctest.echo", json!({ "text": "a" }), chat()).is_done());
    assert_eq!(asked.borrow().len(), asked_before);
    // 5) 카드를 못 띄우면 거절, 모르는 표 기다리기는 거절
    cx.update(|cx| update_registry(cx, |r, _| r.set_confirm(|_, _, _| None)));
    assert_eq!(run_now(cx, w, "ctest.write", json!({}), chat()), Outcome::refused("could not ask the user to confirm"));
    assert!(wait_now(cx, 999).borrow().as_ref().is_some_and(Outcome::is_refused));
}

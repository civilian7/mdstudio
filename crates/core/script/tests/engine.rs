//! lumi-script 엔진 시험(DB 없음): 값 변환, sloppy 모드, 멈춤을 잡을 수 없음, 한도, 호스트 패닉, 오류 위치, 구문 검사.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use lumi_script::{
    ErrorKind, HostError, HostModule, HostValue, Level, Limits, ModuleBuilder, Output, ScriptJob, check_syntax, obj,
    run_blocking, spawn,
};
use rust_decimal::Decimal;

#[derive(Default)]
struct Captured(Mutex<Vec<(Level, String)>>);

impl Output for Captured {
    fn print(&self, level: Level, text: &str) {
        self.0.lock().unwrap().push((level, text.to_string()));
    }
}

impl Captured {
    fn lines(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|(_, t)| t.clone()).collect()
    }
}

/// 시험 모듈: 받은 값을 기록하고(`take`), 정한 값을 돌려준다(`give`), 패닉·멈춤을 흉내 낸다.
struct Probe {
    got: Arc<Mutex<Vec<HostValue>>>,
}

impl HostModule for Probe {
    fn install(self: Box<Self>, m: &mut ModuleBuilder) {
        let got = self.got.clone();
        m.function("take", move |_, a| {
            got.lock().unwrap().extend(a);
            Ok(HostValue::Undefined)
        });
        m.function("give", |_, a| {
            Ok(match a.first().and_then(HostValue::as_str).unwrap_or("") {
                "big" => HostValue::Int(9_007_199_254_740_993),
                "bigcol" => HostValue::BigInt(5),
                "safe" => HostValue::Int(9_007_199_254_740_991),
                "dec" => HostValue::Decimal(Decimal::new(1250, 2)),
                "date" => HostValue::Date(0.0),
                "bytes" => HostValue::Bytes(vec![1, 2, 255]),
                "obj" => obj([("이름", "홍길동".into()), ("n", HostValue::Null), ("list", HostValue::Array(vec![1i64.into(), 2.5f64.into()]))]),
                _ => HostValue::Undefined,
            })
        });
        m.function("boom", |_, _| panic!("호스트 결함"));
        m.function("fail", |_, _| Err(HostError::msg("호스트가 거절함")));
        m.function("wait", |cx, _| {
            // DB 대기 흉내: 취소될 때까지 기다린다
            cx.control.wait(None, |max| {
                std::thread::sleep(max);
                None::<()>
            }, || {})?;
            Ok(HostValue::Undefined)
        });
        m.prelude(
            "probe",
            "(function (native, lumi) { lumi.define('probe', native); })",
        );
    }
}

fn run_with(src: &str, limits: Limits) -> (Result<(), lumi_script::ScriptError>, Vec<String>, Vec<HostValue>) {
    let out = Arc::new(Captured::default());
    let got = Arc::new(Mutex::new(Vec::new()));
    let r = run_blocking(ScriptJob {
        source: src.to_string(),
        file_name: "시험.js".into(),
        limits,
        modules: vec![Box::new(Probe { got: got.clone() })],
        output: out.clone(),
    });
    let got = got.lock().unwrap().clone();
    (r, out.lines(), got)
}

fn run(src: &str) -> (Result<(), lumi_script::ScriptError>, Vec<String>, Vec<HostValue>) {
    run_with(src, Limits::default())
}

#[test]
fn sloppy_mode_and_console_output() {
    let (r, out, _) = run("x = 1 + 2; console.log('합', x, {a: [1, '둘']}, null); console.warn(10n, decimal('12.50'));");
    r.unwrap();
    assert_eq!(out, vec!["합 3 {a: [1, \"둘\"]} null", "10n 12.50"]);
}

#[test]
fn values_round_trip_with_precision_rules() {
    let (r, out, got) = run(
        "probe.take(3, 3.0, 2.5, 2n ** 62n, '한글', true, null, undefined, decimal('12.50'), new Date(86400000), new Uint8Array([7, 8]), [1, 'a'], {k: 1});
         const big = probe.give('big'); console.log(typeof big, big);
         console.log(typeof probe.give('safe'), typeof probe.give('bigcol'));
         const d = probe.give('dec'); console.log(d instanceof Decimal, d.toString(), d > 12, `${d}`, d.add('0.25').toString(), JSON.stringify({d}));
         console.log(probe.give('date').toISOString(), probe.give('bytes').length, JSON.stringify(probe.give('obj')));",
    );
    r.unwrap();
    assert_eq!(
        got,
        vec![
            HostValue::Int(3),
            HostValue::Int(3),
            HostValue::Float(2.5),
            HostValue::BigInt(1 << 62),
            HostValue::Text("한글".into()),
            HostValue::Bool(true),
            HostValue::Null,
            HostValue::Undefined,
            HostValue::Decimal(Decimal::new(1250, 2)),
            HostValue::Date(86_400_000.0),
            HostValue::Bytes(vec![7, 8]),
            HostValue::Array(vec![HostValue::Int(1), HostValue::Text("a".into())]),
            HostValue::Object(vec![("k".into(), HostValue::Int(1))]),
        ]
    );
    assert_eq!(out[0], "bigint 9007199254740993n");
    assert_eq!(out[1], "number bigint");
    assert_eq!(out[2], "true 12.50 true 12.50 12.75 {\"d\":\"12.50\"}");
    assert_eq!(out[3], "1970-01-01T00:00:00.000Z 3 {\"이름\":\"홍길동\",\"n\":null,\"list\":[1,2.5]}");
}

#[test]
fn bigint_out_of_range_and_functions_are_type_errors() {
    let (r, out, _) = run(
        "try { probe.take(2n ** 70n) } catch (e) { console.log(e.name, e.message) }
         try { probe.take(() => 1) } catch (e) { console.log(e.name) }
         try { new Decimal('abc') } catch (e) { console.log(e.name) }
         console.log(decimal('1').div(3).toFixed(4), decimal('2.5').round().toString(), decimal(0.1).add(0.2).toString());",
    );
    r.unwrap();
    assert_eq!(out[0], "RangeError BigInt is out of the 64-bit integer range");
    assert_eq!(out[1], "TypeError");
    assert_eq!(out[2], "TypeError");
    assert_eq!(out[3], "0.3333 3 0.3");
}

#[test]
fn error_location_is_in_the_user_file() {
    let (r, _, _) = run("const a = 1;\n\nfunction f() {\n  probe.fail();\n}\nf();\n");
    let e = r.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Exception);
    assert!(e.message.contains("호스트가 거절함"), "{e:?}");
    assert_eq!(e.file.as_deref(), Some("시험.js"));
    assert_eq!(e.line, Some(4), "{e:?}");

    let (r, _, _) = run("let x = 1;\nnull.foo;\n");
    let e = r.unwrap_err();
    assert_eq!(e.line, Some(2), "{e:?}");
    assert!(e.message.starts_with("TypeError"), "{e:?}");
}

#[test]
fn syntax_check_compiles_without_running() {
    assert!(check_syntax("x = 1; while (true) {}", "a.js").is_ok());
    let e = check_syntax("const a = 1;\nlet b = (;\n", "a.js").unwrap_err();
    assert_eq!(e.kind, ErrorKind::Syntax);
    assert_eq!(e.line, Some(2), "{e:?}");
    assert!(e.column.is_some(), "{e:?}");
    // sloppy 판정: with 문은 strict 에서만 오류
    assert!(check_syntax("with (Math) { x = PI }", "a.js").is_ok());
}

#[test]
fn infinite_loop_hits_cpu_limit_and_cannot_be_caught() {
    let t = Instant::now();
    let (r, out, _) = run_with(
        "try { while (true) {} } catch (e) { console.log('잡음') } console.log('계속');",
        Limits { cpu: Duration::from_millis(200), ..Limits::default() },
    );
    assert_eq!(r.unwrap_err().kind, ErrorKind::CpuLimit);
    assert!(out.is_empty(), "{out:?}");
    assert!(t.elapsed() < Duration::from_secs(5));
}

#[test]
fn cancel_during_host_wait_is_not_swallowed() {
    let out = Arc::new(Captured::default());
    let h = spawn(ScriptJob {
        source: "try { probe.wait() } catch (e) { console.log('잡음') } console.log('계속'); while (true) {}".into(),
        file_name: "a.js".into(),
        limits: Limits { cpu: Duration::from_secs(30), ..Limits::default() },
        modules: vec![Box::new(Probe { got: Arc::default() })],
        output: out.clone(),
    });
    let ctl = h.control().clone();
    std::thread::sleep(Duration::from_millis(150));
    ctl.cancel();
    let t = Instant::now();
    let e = h.wait().unwrap_err();
    assert_eq!(e.kind, ErrorKind::Cancelled);
    assert!(t.elapsed() < Duration::from_secs(3));
    assert!(out.lines().is_empty(), "{:?}", out.lines());
}

#[test]
fn sleep_is_cancellable_and_excluded_from_cpu_time() {
    let (r, out, _) = run_with("sleep(300); console.log('깸')", Limits { cpu: Duration::from_millis(100), ..Limits::default() });
    r.unwrap();
    assert_eq!(out, vec!["깸"]);
}

#[test]
fn memory_and_stack_limits() {
    let (r, _, _) = run_with(
        "const a = []; while (true) a.push('x'.repeat(1000) + a.length);",
        Limits { memory: 16 * 1024 * 1024, ..Limits::default() },
    );
    assert_eq!(r.unwrap_err().kind, ErrorKind::Memory);
    let (r, _, _) = run("function f(n) { return f(n + 1) + 1 } f(0)");
    assert_eq!(r.unwrap_err().kind, ErrorKind::Stack);
}

#[test]
fn host_panic_becomes_error() {
    let (r, _, _) = run("probe.boom()");
    let e = r.unwrap_err();
    assert_eq!(e.kind, ErrorKind::HostPanic, "{e:?}");
    assert!(e.message.contains("호스트 결함"));
}

#[test]
fn no_network_process_or_module_globals() {
    let (r, out, _) = run("console.log(typeof fetch, typeof require, typeof process, typeof setTimeout, typeof Intl, typeof std, typeof os)");
    r.unwrap();
    assert_eq!(out, vec!["undefined undefined undefined undefined undefined undefined undefined"]);
}

/// 가리개 모듈: `s3cr3t-value`를 `[secret:k]`로.
struct Scrub;

impl HostModule for Scrub {
    fn install(self: Box<Self>, m: &mut ModuleBuilder) {
        m.scrub(|t| t.replace("s3cr3t-value", "[secret:k]"));
    }
}

#[test]
fn scrubbers_hide_secrets_in_console_and_errors() {
    let out = Arc::new(Captured::default());
    let r = run_blocking(ScriptJob {
        source: "console.log('token=s3cr3t-value'); console.table([{ a: 's3cr3t-value' }]); throw new Error('bad s3cr3t-value')".into(),
        file_name: "t.js".into(),
        limits: Limits::default(),
        modules: vec![Box::new(Scrub)],
        output: out.clone(),
    });
    let lines = out.lines().join("\n");
    assert!(lines.contains("token=[secret:k]") && !lines.contains("s3cr3t"), "{lines}");
    let e = r.unwrap_err();
    assert_eq!(e.message, "bad [secret:k]");
    assert!(!e.stack.unwrap_or_default().contains("s3cr3t"));
}

#[test]
fn exit_ends_the_run_with_a_code_and_cannot_be_caught() {
    // exit(0) = 성공으로 끝(뒤 줄은 돌지 않는다), try/catch·finally 뒤에서도 이어 가지 않는다
    let (r, lines, _) = run("console.log('a');\ntry { exit(0) } catch (e) { console.log('잡음') }\nconsole.log('b');\n");
    assert_eq!(r, Ok(()));
    assert_eq!(lines, ["a"]);
    let (r, lines, _) = run("try { exit(7) } catch (e) { console.log('잡음') }\nconsole.log('b');\n");
    let e = r.unwrap_err();
    assert_eq!((e.kind, e.exit_code(), e.message.as_str()), (ErrorKind::Exit(7), Some(7), "exit(7)"));
    assert!(lines.is_empty(), "{lines:?}");
    // 인자 없음 = 0, 잘못된 값 = RangeError·TypeError(잡을 수 있는 보통 예외)
    assert_eq!(run("exit()").0, Ok(()));
    for bad in ["exit(256)", "exit(-1)", "exit(1.5)", "exit('x')"] {
        let e = run(bad).0.unwrap_err();
        assert_eq!(e.kind, ErrorKind::Exception, "{bad}: {e}");
    }
    // 모듈 안에서도
    let (r, _, _) = run("export const x = 1;\nexit(3);\n");
    assert_eq!(r.unwrap_err().exit_code(), Some(3));
}

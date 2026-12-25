//! ES 모듈(`import`): 메모리 모듈 원천으로 이름 풀기·읽기, 내보낸 함수, 다른 파일 오류 위치(origin), 모듈 평가 오류, 구문 오류,
//! 순환, 깊이 한도, 모듈은 strict, 모듈 없는 스크립트는 그대로 sloppy, 구문 검사(check_syntax)가 모듈 글을 받는다, 중지.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lumi_script::{
    ErrorKind, HostModule, Level, Limits, ModuleBuilder, ModuleSource, Output, RunControl, ScriptError, ScriptJob, check_syntax, is_module_source,
};

#[derive(Default)]
struct Captured(Mutex<Vec<String>>);

impl Output for Captured {
    fn print(&self, _: Level, text: &str) {
        self.0.lock().unwrap().push(text.to_string());
    }
}

/// 메모리 파일들. 이름 = 경로 글(`lib/a.js`), `./`·`../`는 가져오는 파일 폴더 기준.
struct Files {
    files: HashMap<String, String>,
    loads: Arc<Mutex<Vec<String>>>,
}

impl ModuleSource for Files {
    fn resolve(&self, base: &str, spec: &str, _: &RunControl) -> Result<String, String> {
        if !(spec.starts_with("./") || spec.starts_with("../")) {
            return Err(format!("only relative paths: {spec}"));
        }
        let dir: Vec<&str> = if base == "main.js" { Vec::new() } else { base.split('/').collect::<Vec<_>>()[..base.split('/').count() - 1].to_vec() };
        let mut parts: Vec<String> = dir.iter().map(|s| s.to_string()).collect();
        for seg in spec.split('/') {
            match seg {
                "." => {}
                ".." => {
                    parts.pop();
                }
                s => parts.push(s.to_string()),
            }
        }
        let name = parts.join("/");
        if self.files.contains_key(&name) { Ok(name) } else { Err(format!("no file {name}")) }
    }
    fn load(&self, name: &str, _: &RunControl) -> Result<String, String> {
        self.loads.lock().unwrap().push(name.to_string());
        self.files.get(name).cloned().ok_or_else(|| "gone".into())
    }
}

struct Mods(Option<Files>);

impl HostModule for Mods {
    fn install(self: Box<Self>, m: &mut ModuleBuilder) {
        if let Some(f) = self.0 {
            m.module_source(f);
        }
    }
}

fn run(main: &str, files: &[(&str, &str)]) -> (Result<(), ScriptError>, Vec<String>, Vec<String>) {
    run_with(main, files, None)
}

fn run_with(main: &str, files: &[(&str, &str)], cancel: Option<Duration>) -> (Result<(), ScriptError>, Vec<String>, Vec<String>) {
    let out = Arc::new(Captured::default());
    let loads = Arc::new(Mutex::new(Vec::new()));
    let src = Files { files: files.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), loads: loads.clone() };
    let h = lumi_script::spawn(ScriptJob {
        source: main.into(),
        file_name: "main.js".into(),
        limits: Limits::default(),
        modules: vec![Box::new(Mods(Some(src)))],
        output: out.clone(),
    });
    if let Some(d) = cancel {
        let c = h.control().clone();
        std::thread::spawn(move || {
            std::thread::sleep(d);
            c.cancel();
        });
    }
    let r = h.wait();
    let lines = out.0.lock().unwrap().clone();
    let loads = loads.lock().unwrap().clone();
    (r, lines, loads)
}

#[test]
fn imports_named_default_and_namespace_exports_once() {
    let (r, out, loads) = run(
        "import { add, label } from './lib/math.js';\nimport fmt from './lib/fmt.js';\nimport * as m from './lib/math.js';\nconsole.log(add(2, 3), label, fmt(m.add(1, 1)), typeof db);",
        &[
            ("lib/math.js", "export const label = '합';\nexport function add(a, b) { return a + b; }\nconsole.log('math 실행');"),
            ("lib/fmt.js", "import { label } from './math.js';\nexport default (n) => label + '=' + n;"),
        ],
    );
    r.unwrap();
    assert_eq!(out, ["math 실행", "5 합 합=2 undefined"]);
    assert_eq!(loads.iter().filter(|l| *l == "lib/math.js").count(), 1, "같은 파일은 한 번만: {loads:?}");
}

#[test]
fn errors_report_the_module_file_and_the_calling_line() {
    // 모듈 함수 안에서 던짐: origin = 모듈 자리, line = 첫 스크립트에서 부른 줄
    let (r, _, _) = run(
        "import { f } from './lib/a.js';\nconst x = 1;\nf(x);",
        &[("lib/a.js", "export function f(v) {\n  throw new Error('모듈 안 오류 ' + v);\n}")],
    );
    let e = r.unwrap_err();
    assert_eq!(e.kind, ErrorKind::Exception);
    assert!(e.message.contains("모듈 안 오류 1"), "{e}");
    assert!(e.origin.as_deref().is_some_and(|o| o.starts_with("lib/a.js:2")), "{e:?}");
    assert_eq!(e.line, Some(3), "{e:?}");
    assert!(e.to_string().contains("lib/a.js:2"), "{e}");
    // 모듈을 실행하다(최상위) 난 오류
    let (r, _, _) = run("import './lib/b.js';\nconsole.log('안 옴');", &[("lib/b.js", "const y = 2;\nnull.x;")]);
    let e = r.unwrap_err();
    assert!(e.origin.as_deref().is_some_and(|o| o.starts_with("lib/b.js:2")), "{e:?}");
    // 가져온 파일의 구문 오류
    let (r, _, _) = run("import { g } from './lib/c.js';\ng();", &[("lib/c.js", "export function g( {")]);
    let e = r.unwrap_err();
    assert!(e.message.contains("SyntaxError"), "{e:?}");
    assert!(e.origin.as_deref().is_some_and(|o| o.starts_with("lib/c.js")), "{e:?}");
    // 풀 수 없는 이름(호스트가 준 까닭이 보인다)
    let (r, _, _) = run("import { h } from 'lodash';", &[]);
    assert!(r.unwrap_err().message.contains("only relative paths: lodash"));
    let (r, _, _) = run("import { h } from './없음.js';", &[]);
    assert!(r.unwrap_err().message.contains("no file 없음.js"));
    // 첫 스크립트 자체의 오류는 그대로(origin 없음)
    let (r, _, _) = run("import { k } from './k.js';\n\nk.nope.x;", &[("k.js", "export const k = {};")]);
    let e = r.unwrap_err();
    assert_eq!((e.line, e.origin.clone()), (Some(3), None), "{e:?}");
}

#[test]
fn cycles_depth_strictness_and_plain_scripts() {
    // 순환: ES 규칙대로(함수 선언은 끌어올려져 서로 부를 수 있다)
    let (r, out, _) = run(
        "import { a } from './a.js';\nconsole.log(a(3));",
        &[
            ("a.js", "import { b } from './b.js';\nexport function a(n) { return n <= 0 ? 'a' : b(n - 1); }"),
            ("b.js", "import { a } from './a.js';\nexport function b(n) { return 'b' + a(n); }"),
        ],
    );
    r.unwrap();
    assert_eq!(out, ["bbba"]);
    // 깊이 한도(m0 → m1 → … → m40)
    let chain: Vec<(String, String)> = (0..40).map(|i| (format!("m{i}.js"), format!("import './m{}.js';", i + 1))).chain([("m40.js".to_string(), String::new())]).collect();
    let refs: Vec<(&str, &str)> = chain.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let (r, _, _) = run("import './m0.js';", &refs);
    assert!(r.unwrap_err().message.contains("depth"), "깊이 한도");
    // 모듈은 strict: 선언 없는 대입은 오류
    let (r, _, _) = run("import { v } from './v.js';\nundeclared = v;", &[("v.js", "export const v = 1;")]);
    assert!(r.unwrap_err().message.contains("undeclared"));
    // 모듈 문이 없으면 지금처럼 sloppy 전역
    let (r, out, _) = run("undeclared = 5; console.log(undeclared)", &[]);
    r.unwrap();
    assert_eq!(out, ["5"]);
    // 모듈 원천이 없는 실행(호스트가 주지 않음): import 는 오류
    let out = Arc::new(Captured::default());
    let r = lumi_script::run_blocking(ScriptJob {
        source: "import { x } from './x.js';".into(),
        file_name: "main.js".into(),
        limits: Limits::default(),
        modules: vec![Box::new(Mods(None))],
        output: out,
    });
    assert!(r.is_err());
}

#[test]
fn syntax_check_accepts_modules_and_stop_works_inside_modules() {
    assert!(is_module_source("import { a } from './a.js'"));
    check_syntax("import { a } from './a.js';\nexport const b = a + 1;\nconsole.log(b)", "m.js").unwrap();
    let e = check_syntax("import { a } from './a.js';\nexport const = 1;", "m.js").unwrap_err();
    assert_eq!((e.kind, e.line), (ErrorKind::Syntax, Some(2)));
    // 모듈 안 무한 루프도 중지된다(try/catch 로 삼킬 수 없음)
    let (r, _, _) = run_with(
        "import { spin } from './spin.js';\ntry { spin() } catch (e) { console.log('삼킴') }",
        &[("spin.js", "export function spin() { for (;;) {} }")],
        Some(Duration::from_millis(300)),
    );
    assert_eq!(r.unwrap_err().kind, ErrorKind::Cancelled);
}

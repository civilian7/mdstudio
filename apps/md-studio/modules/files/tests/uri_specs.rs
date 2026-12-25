//! 원본 사례 뭉치 `uri.json`(`LumiMarkdownEditor/test/specs`, 사본)을 그대로 먹인다.
//! 풀기·검증은 이 모듈, 만들기(build·roundtrip)는 `md_studio_commands::uri`(묶음 L)를 잰다.

use md_studio_files::uri;
use serde_json::Value;

fn strs(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().map(|x| x.as_str().unwrap().to_string()).collect()).unwrap_or_default()
}

fn check_parse(c: &Value, got: Result<uri::Request, uri::UriError>) {
    let want = c["expect"].as_str().unwrap();
    match got {
        Ok(r) => {
            assert_eq!(want, "none", "case {} — 거절해야 하는데 받았다", c["case"]);
            // roundtrip 사례의 path 는 입력(만들 경로)이다
            if let Some(p) = c.get("path").and_then(Value::as_str).filter(|_| c["fn"] != "roundtrip") {
                assert_eq!(r.path, p, "case {} path", c["case"]);
            }
            if let Some(f) = c.get("folder").and_then(Value::as_str) {
                assert_eq!(r.folder, f, "case {} folder", c["case"]);
            }
            if let Some(f) = c.get("file").and_then(Value::as_str) {
                assert_eq!(r.rel_file, f, "case {} file", c["case"]);
            }
            if let Some(l) = c.get("line").and_then(Value::as_u64) {
                assert_eq!(r.line as u64, l, "case {} line", c["case"]);
            }
        }
        Err(e) => assert_eq!(e.id(), want, "case {}", c["case"]),
    }
}

#[test]
fn uri_cases() {
    let text = std::fs::read_to_string(format!("{}/tests/specs/uri.json", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let cases: Vec<Value> = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
    for c in &cases {
        match c["fn"].as_str().unwrap() {
            "parse" => check_parse(c, uri::parse(c["uri"].as_str().unwrap())),
            "arg" => {
                let got = uri::find_argument(&strs(&c["args"]));
                let s = match got {
                    Some(u) => format!("true|{u}"),
                    None => "false|".into(),
                };
                assert_eq!(s, c["expect"].as_str().unwrap(), "case {}", c["case"]);
            }
            "known" => {
                let got = uri::is_known_place(c["path"].as_str().unwrap(), &strs(&c["files"]), &strs(&c["folders"]));
                assert_eq!(got, c["expect"].as_bool().unwrap(), "case {}", c["case"]);
            }
            "resolve" => {
                let got = uri::resolve_folder(c["name"].as_str().unwrap(), &strs(&c["folders"])).unwrap_or_default();
                assert_eq!(got, c["expect"].as_str().unwrap(), "case {}", c["case"]);
            }
            "build" => {
                let got = md_studio_commands::uri::build_open_uri(c["path"].as_str().unwrap(), &strs(&c["folders"]), c["line"].as_u64().unwrap_or(0) as usize);
                assert_eq!(got, c["expect"].as_str().unwrap(), "case {}", c["case"]);
            }
            "roundtrip" => {
                let built = md_studio_commands::uri::build_open_uri(c["path"].as_str().unwrap(), &strs(&c["folders"]), 0);
                check_parse(c, uri::parse(&built));
            }
            "cmdexe" => assert_eq!(uri::command_exe(c["command"].as_str().unwrap()), c["expect"].as_str().unwrap(), "case {}", c["case"]),
            other => panic!("모르는 fn {other}"),
        }
    }
}

//! 원본 LumiMD 사례 뭉치 `test/specs/hwpeqn.json`(63건)을 그대로 돌린다.
//! `expect` 가 `fail: <까닭>` 이면 실패와 그 까닭(`\nosuch`·`syntax`)을 본다.

use md_studio_export::hwpeqn::tex_to_hwp;
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    case: u32,
    section: String,
    tex: String,
    expect: String,
}

#[test]
fn hwpeqn_specs() {
    let text = include_str!("specs/hwpeqn.json");
    let cases: Vec<Case> = serde_json::from_str(text.trim_start_matches('\u{feff}')).expect("사례 JSON");
    assert_eq!(cases.len(), 63);

    let mut failures = Vec::new();
    for c in &cases {
        let got = match tex_to_hwp(&c.tex) {
            Ok(script) => script,
            Err(err) => format!("fail: {err}"),
        };
        if got != c.expect {
            failures.push(format!("#{} [{}] {:?}\n  기대: {}\n  결과: {}", c.case, c.section, c.tex, c.expect, got));
        }
    }
    assert!(failures.is_empty(), "{}건 실패\n{}", failures.len(), failures.join("\n"));
}

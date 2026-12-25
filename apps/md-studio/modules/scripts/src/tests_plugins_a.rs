//! 기본 플러그인 A 묶음(정리·서식 · 구조 · 변환) — 실제 입력으로 돌려 출력을 견준다(표 기반).
//!
//! 입력 글의 `⟦ … ⟧` 는 선택 영역(둘이 붙어 있으면 캐럿)이고 돌리기 전에 지운다.

use std::path::Path;

use lumi_script::Limits;
use serde_json::{Value, json};

use super::*;

/// 기대하는 결과.
enum Want {
    /// 문서가 이 글이 된다.
    Doc(&'static str),
    /// 새 문서 하나가 이 글로 생긴다(원래 문서는 그대로).
    New(&'static str),
    /// 이 말이 든 오류로 끝난다(또는 사용 안내 알림 — `sc.UsageError`).
    Fails(&'static str),
}

struct Case {
    id: &'static str,
    input: &'static str,
    args: Value,
    want: Want,
    /// 결과 JSON 의 (열쇠, 값) — 값이 맞는지 본다.
    result: &'static [(&'static str, &'static str)],
}

fn run_case(c: &Case) -> Result<RunOutcome, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins").join(format!("{}.js", c.id));
    let m = load_manifest(&dir).map_err(|e| format!("{}: {e}", c.id))?;
    let (start, end) = match (c.input.find('⟦'), c.input.find('⟧')) {
        (Some(s), Some(e)) => (s, e - '⟦'.len_utf8()),
        _ => (0, 0),
    };
    let text = c.input.replace(['⟦', '⟧'], "");
    let s = Session { docs: vec![DocSnapshot::tab(1, "문서.md", None, text, start..end)], active: Some(1), ..Default::default() };
    run_operation(&dir, &m, "run", c.args.clone(), s, Limits::default(), NetOptions::default()).map_err(|(e, log)| format!("{e} / {log:?}"))
}

fn check(c: &Case) {
    let tag = format!("[{} {}]", c.id, c.args);
    match (run_case(c), &c.want) {
        (Ok(out), Want::Doc(want)) => {
            assert_eq!(out.session.docs[0].text, *want, "{tag} 결과 {}", out.result);
            check_result(&tag, &out.result, c.result);
        }
        (Ok(out), Want::New(want)) => {
            let new = out.session.new_doc_texts();
            assert_eq!(new.len(), 1, "{tag} 새 문서 하나");
            assert_eq!(new[0], *want, "{tag}");
            assert_eq!(out.session.docs[0].text, c.input.replace(['⟦', '⟧'], ""), "{tag} 원래 문서는 그대로");
            check_result(&tag, &out.result, c.result);
        }
        (Err(e), Want::Fails(part)) => assert!(e.contains(part), "{tag} {e}"),
        // 사용 안내(`sc.UsageError`): 오류가 아니라 정보 알림 하나로 끝나고 문서는 그대로
        (Ok(out), Want::Fails(part)) => {
            assert!(out.session.notices.len() == 1 && out.session.notices[0].level == "info" && out.session.notices[0].text.contains(part), "{tag} 안내여야 한다: {:?} / {}", out.session.notices, out.result);
            assert_eq!(out.session.docs[0].text, c.input.replace(['⟦', '⟧'], ""), "{tag} 문서는 그대로");
        }
        (Err(e), _) => panic!("{tag} {e}"),
    }
}

fn check_result(tag: &str, got: &Value, want: &[(&str, &str)]) {
    for (k, v) in want {
        let expected: Value = serde_json::from_str(v).unwrap_or_else(|_| json!(v));
        assert_eq!(got[*k], expected, "{tag} 결과 {k}: {got}");
    }
}

/// 정리·서식: 번호 목록 · 제목 수준 · 표 정렬 · 한영 띄어쓰기 · 문장 부호.
#[test]
fn tidy_and_format_plugins_produce_the_expected_text() {
    let cases = [
        Case {
            id: "renumber-lists",
            input: "1. 가\n1. 나\n   1. 하위\n   5. 하위 둘\n3. 다\n\n- 글머리\n\n7) 칠\n7) 팔\n\n```\n1. 코드\n1. 코드\n```\n",
            args: json!({}),
            want: Want::Doc("1. 가\n2. 나\n   1. 하위\n   2. 하위 둘\n3. 다\n\n- 글머리\n\n7) 칠\n8) 팔\n\n```\n1. 코드\n1. 코드\n```\n"),
            result: &[("lists", "3"), ("changed", "3")],
        },
        Case {
            id: "renumber-lists",
            input: "7) 칠\n7) 팔\n",
            args: json!({ "start": "1부터" }),
            want: Want::Doc("1) 칠\n2) 팔\n"),
            result: &[],
        },
        Case {
            id: "heading-shift",
            input: "---\ntitle: x\n---\n# 가\n\n## 나\n\n```\n# 코드\n```\n\n다\n===\n\n###### 끝\n",
            args: json!({}),
            want: Want::Doc("---\ntitle: x\n---\n## 가\n\n### 나\n\n```\n# 코드\n```\n\n## 다\n\n###### 끝\n"),
            result: &[("changed", "3"), ("clamped", "1")],
        },
        Case {
            // 선택한 줄만, 위로
            id: "heading-shift",
            input: "# 가\n\n⟦### 나\n#### 다⟧\n\n## 라\n",
            args: json!({ "delta": -1 }),
            want: Want::Doc("# 가\n\n## 나\n### 다\n\n## 라\n"),
            result: &[("changed", "2")],
        },
        Case {
            id: "table-align",
            input: "앞\n\n| 이름 | 수량 |\n|:--|--:|\n| 사⟦⟧과 | 3 |\n| banana | 12 | 남는 칸 |\n\n뒤\n",
            args: json!({}),
            // 한글은 두 칸: 「남는 칸」 = 7칸
            want: Want::Doc("앞\n\n| 이름   | 수량 |         |\n| :----- | ---: | ------- |\n| 사과   |    3 |         |\n| banana |   12 | 남는 칸 |\n\n뒤\n"),
            result: &[("tables", "1"), ("changed", "1")],
        },
        Case { id: "table-align", input: "표 없음⟦⟧\n", args: json!({}), want: Want::Fails("표 안에"), result: &[] },
        Case {
            id: "cjk-spacing",
            input: "이번Release는 GitHub저장소와 API를 Rust로 씁니다. 2026년 3개 `코드Code` [링크Link](https://x.example/가A)\n",
            args: json!({}),
            want: Want::Doc("이번 Release는 GitHub 저장소와 API를 Rust로 씁니다. 2026년 3개 `코드Code` [링크 Link](https://x.example/가A)\n"),
            result: &[("changed", "3")],
        },
        Case {
            id: "punctuation-tidy",
            input: "Ａ１！\u{3000}“인용” ‘a’ 끝...\n\n`“코드”`\n",
            args: json!({}),
            want: Want::Doc("A1! \"인용\" 'a' 끝...\n\n`“코드”`\n"),
            // 바뀐 글자 수 = 고친 곳(앱 알림 「N곳을 고쳤습니다」)
            result: &[("changed", "8")],
        },
        Case {
            id: "punctuation-tidy",
            input: "He said \"hi\" and it's ok...\n",
            args: json!({ "quotes": "둥근 따옴표", "ellipsis": "…" }),
            want: Want::Doc("He said “hi” and it’s ok…\n"),
            result: &[],
        },
    ];
    for c in &cases {
        check(c);
    }
}

/// 구조: 목차 · 각주 · 링크 꼴.
#[test]
fn structure_plugins_produce_the_expected_text() {
    let cases = [
        Case {
            id: "insert-toc",
            input: "# 제목\n\n⟦⟧\n## 하나 둘\n\n### Sub: A!\n\n## 하나 둘\n\n#### 깊음\n\n```\n# 코드\n```\n",
            args: json!({}),
            want: Want::Doc(
                "# 제목\n\n<!-- toc -->\n- [제목](#제목)\n  - [하나 둘](#하나-둘)\n    - [Sub: A!](#sub-a)\n  - [하나 둘](#하나-둘-1)\n<!-- /toc -->\n\n## 하나 둘\n\n### Sub: A!\n\n## 하나 둘\n\n#### 깊음\n\n```\n# 코드\n```\n",
            ),
            result: &[("headings", "4"), ("updated", "false")],
        },
        Case {
            // 표시가 있으면 그 사이를 새로 쓴다(캐럿 자리와 상관없이)
            id: "insert-toc",
            input: "# 가\n\n<!-- toc -->\n- [옛](#옛)\n<!-- /toc -->\n\n## 나⟦⟧\n",
            args: json!({ "max_level": 2 }),
            want: Want::Doc("# 가\n\n<!-- toc -->\n- [가](#가)\n  - [나](#나)\n<!-- /toc -->\n\n## 나\n"),
            result: &[("updated", "true")],
        },
        Case {
            id: "footnote-tidy",
            input: "본문[^b] 그리고[^a].\n\n[^a]: 에이\n\n중간 글[^b] 다시[^x].\n\n[^b]: 비\n[^z]: 안 씀\n",
            args: json!({}),
            want: Want::Doc("본문[^1] 그리고[^2].\n\n중간 글[^1] 다시[^3].\n\n[^1]: 비\n[^2]: 에이\n[^4]: 안 씀\n"),
            result: &[("footnotes", "4"), ("unused", "[\"4\"]"), ("missing", "[\"3\"]")],
        },
        Case {
            id: "link-style",
            input: "[가](https://a.example) ![그림](img/p.png \"제목\") [나](https://a.example) <https://auto.example>\n\n[1]: https://old.example\n\n[옛][1] `[코드](https://c.example)`\n",
            args: json!({}),
            want: Want::Doc(
                "[가][2] ![그림][3] [나][2] <https://auto.example>\n\n[1]: https://old.example\n\n[옛][1] `[코드](https://c.example)`\n\n[2]: https://a.example\n[3]: img/p.png \"제목\"\n",
            ),
            result: &[("converted", "3"), ("definitions", "2")],
        },
        Case {
            id: "link-style",
            input: "[가][2] ![그림][3] [나][2]\n\n[1]: https://old.example\n\n[옛][1] [안 씀 정의는 남김][]\n\n[2]: https://a.example\n[3]: img/p.png \"제목\"\n[남김]: https://keep.example\n",
            args: json!({ "to": "인라인" }),
            want: Want::Doc(
                "[가](https://a.example) ![그림](img/p.png \"제목\") [나](https://a.example)\n\n[옛](https://old.example) [안 씀 정의는 남김][]\n\n[남김]: https://keep.example\n",
            ),
            result: &[("converted", "4"), ("removed", "3")],
        },
    ];
    for c in &cases {
        check(c);
    }
}

/// 변환: 표 ↔ CSV · 목록 ↔ 표 · HTML 지우기 · 일반 텍스트.
#[test]
fn convert_plugins_produce_the_expected_text() {
    let cases = [
        Case {
            id: "table-csv",
            input: "| 이름 | 메모 |\n|---|---|\n| a\\|b | 쉼표, \"따옴표\" |\n| ⟦⟧c |  |\n",
            args: json!({}),
            want: Want::New("이름,메모\na|b,\"쉼표, \"\"따옴표\"\"\"\nc,\n"),
            result: &[("rows", "3"), ("columns", "2")],
        },
        Case {
            id: "table-csv",
            input: "| a | b |\n|---|---|\n| 1⟦⟧ | 2 |\n",
            args: json!({ "format": "tsv" }),
            want: Want::New("a\tb\n1\t2\n"),
            result: &[],
        },
        Case {
            id: "csv-table",
            input: "앞\n⟦이름,메모\n\"a, b\",\"줄\n바꿈\"\nx|y,\"\"\"q\"\"\"\n⟧뒤\n",
            args: json!({}),
            want: Want::Doc("앞\n| 이름 | 메모 |\n| --- | --- |\n| a, b | 줄<br>바꿈 |\n| x\\|y | \"q\" |\n뒤\n"),
            result: &[("rows", "3"), ("delimiter", "\",\"")],
        },
        Case {
            id: "csv-table",
            input: "⟦a\tb\n1\t2⟧",
            args: json!({}),
            want: Want::Doc("| a | b |\n| --- | --- |\n| 1 | 2 |"),
            result: &[("delimiter", "\"tab\"")],
        },
        Case { id: "csv-table", input: "a,b⟦⟧", args: json!({}), want: Want::Fails("선택"), result: &[] },
        Case {
            id: "list-table",
            input: "⟦- 이름: 홍길동\n- 시간: 10:30\n- 비고⟧\n\n끝\n",
            args: json!({}),
            want: Want::Doc("| 항목 | 내용 |\n| --- | --- |\n| 이름 | 홍길동 |\n| 시간 | 10:30 |\n| 비고 |  |\n\n끝\n"),
            result: &[("rows", "3"), ("columns", "2")],
        },
        Case {
            id: "list-table",
            input: "| 항목 | 내용 |\n| --- | --- |\n| 이름 | 홍길동 |\n| 시⟦⟧간 | 10:30 |\n| 비고 |  |\n\n끝\n",
            args: json!({ "to": "표 → 목록" }),
            want: Want::Doc("- 이름: 홍길동\n- 시간: 10:30\n- 비고\n\n끝\n"),
            result: &[("rows", "3")],
        },
        Case {
            id: "strip-html",
            input: "<p>Hello <b>World</b> &amp; you<br>next</p><p><a href=\"https://x.example\">링크</a> &lt;tag&gt; &#54620;</p>\n\n`<b>keep</b>`\n",
            args: json!({}),
            want: Want::Doc("Hello World & you\nnext\n\n[링크](https://x.example) &lt;tag&gt; 한\n\n`<b>keep</b>`\n"),
            result: &[("changed", "true")],
        },
        Case {
            id: "md-to-text",
            input: "---\ntitle: x\n---\n# 제목\n\n**굵게**와 *기울임*, [링크](https://x.example), ![그림](a.png), `code_x`, snake_case\n\n- [ ] 할 일\n- 항목\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```js\nlet a = 1;\n```\n\n[ref]: https://r.example\n",
            args: json!({}),
            want: Want::New("제목\n\n굵게와 기울임, 링크 (https://x.example), 그림, code_x, snake_case\n\n• 할 일\n• 항목\n\na\tb\n1\t2\n\nlet a = 1;\n"),
            result: &[],
        },
    ];
    for c in &cases {
        check(c);
    }
}

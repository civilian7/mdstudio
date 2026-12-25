//! 반복·조건 블록 시험(docs/101).

use std::collections::BTreeMap;

use serde_json::json;

use super::tests::now;
use super::*;

fn vals(v: serde_json::Value) -> Values {
    parse_values(Some(&v), "x").unwrap()
}

fn go(text: &str, v: serde_json::Value) -> Expanded {
    fill(text, "", now(), None, "ko", &vals(v)).unwrap()
}

const QUOTE: &str = "# 견적서 — {{고객사}}\n\n| 번호 | 품목 | 수량 | 금액 |\n|---|---|---|---|\n{{#each 품목}}\n| {{@번호}} | {{이름}} | {{수량}} | {{금액}} |\n{{/each}}\n\n{{#if 비고}}\n## 비고\n\n{{비고}}\n{{/if}}\n\n참석: {{#each 참석자}}{{this}}{{#unless @last}}, {{/unless}}{{/each}}\n";

/// docs/101 7절 견적서: 표 행 반복(혼자 선 태그 줄은 지움), 객체 배열, 빈 조건, 글 배열·@last.
#[test]
fn quote_example_from_the_design_doc() {
    let v = json!({
        "고객사": "ACME",
        "품목": [ { "이름": "키보드", "수량": "2", "금액": "30,000" }, { "이름": "마우스", "수량": 1, "금액": "10,000" } ],
        "참석자": ["김민수", "이영희"],
        "비고": ""
    });
    let e = go(QUOTE, v);
    assert!(e.issues.is_empty(), "{:?}", e.issues);
    assert_eq!(
        e.text,
        "# 견적서 — ACME\n\n| 번호 | 품목 | 수량 | 금액 |\n|---|---|---|---|\n| 1 | 키보드 | 2 | 30,000 |\n| 2 | 마우스 | 1 | 10,000 |\n\n\n참석: 김민수, 이영희\n"
    );
    // 비고가 있으면 절이 들어간다
    let e = go(QUOTE, json!({ "고객사": "B", "품목": [], "비고": "부가세 별도", "참석자": ["한 명"] }));
    assert!(e.text.contains("|---|---|---|---|\n\n## 비고\n\n부가세 별도\n\n참석: 한 명\n"), "{}", e.text);
}

#[test]
fn string_list_this_and_numbers() {
    let t = "{{#each 할 일}}\n- [ ] {{@번호}}. {{this}} ({{@index}}/{{@number}})\n{{/each}}";
    let e = go(t, json!({ "할 일": ["가", "나", "다"] }));
    assert_eq!(e.text, "- [ ] 1. 가 (0/1)\n- [ ] 2. 나 (1/2)\n- [ ] 3. 다 (2/3)\n");
    // 글 값 하나는 한 항목, 빈 값·없는 값은 0번
    assert_eq!(go(t, json!({ "할 일": "하나" })).text, "- [ ] 1. 하나 (0/1)\n");
    assert_eq!(go(t, json!({ "할 일": "  " })).text, "");
    assert_eq!(go(t, json!({})).text, "");
}

#[test]
fn if_else_unless_and_first_last() {
    let t = "{{#if 비고}}있음: {{비고}}{{else}}없음{{/if}}|{{#unless 비고}}U{{/unless}}";
    assert_eq!(go(t, json!({ "비고": "x" })).text, "있음: x|");
    assert_eq!(go(t, json!({ "비고": " " })).text, "없음|U");
    assert_eq!(go(t, json!({})).text, "없음|U");
    assert_eq!(go("{{#if 목록}}Y{{/if}}", json!({ "목록": [] })).text, "");
    assert_eq!(go("{{#if 목록}}Y{{/if}}", json!({ "목록": ["a"] })).text, "Y");
    let t = "{{#each x}}{{#if @first}}[{{/if}}{{this}}{{#if @last}}]{{else}};{{/if}}{{/each}}";
    assert_eq!(go(t, json!({ "x": ["a", "b", "c"] })).text, "[a;b;c]");
    // each 의 else: 항목이 없을 때
    assert_eq!(go("{{#each x}}{{this}}{{else}}(없음){{/each}}", json!({})).text, "(없음)");
    // 반복 안 조건은 항목 필드 먼저
    let t = "{{#each p}}{{이름}}{{#if 비고}}({{비고}}){{/if}} {{/each}}";
    assert_eq!(go(t, json!({ "p": [{ "이름": "a", "비고": "b" }, { "이름": "c" }], "비고": "바깥" })).text, "a(b) c(바깥) ");
    // 기본 토큰 조건
    let t = "{{#if 이메일}}메일: {{이메일}}{{else}}메일 없음{{/if}}";
    assert_eq!(go(t, json!({})).text, "메일 없음", "사용자 정보가 빈 값이면 거짓");
    let u = UserInfo { name: "홍".into(), org: String::new(), email: "h@x".into() };
    assert_eq!(fill(t, "", now(), Some(&u), "ko", &Values::new()).unwrap().text, "메일: h@x");
}

/// 반복 안 이름: 항목 필드 → 바깥 반복 필드 → 바깥 값, 없으면 빈 글. 반복 밖 값 없는 토큰은 예전처럼 남는다.
#[test]
fn lookup_order_and_missing_fields() {
    let t = "{{#each 팀}}{{팀명}}:{{#each 사람}}{{팀명}}/{{이름}}/{{고객}}/{{없음}} {{/each}}{{/each}}|{{없음}}";
    let v = json!({ "팀": [{ "팀명": "A" }, { "팀명": "B" }], "사람": [{ "이름": "x" }, { "이름": "y" }], "고객": "C" });
    assert_eq!(go(t, v).text, "A:A/x/C/ A/y/C/ B:B/x/C/ B/y/C/ |{{없음}}");
}

#[test]
fn nesting_limits_and_unbalanced_tags_stay_as_text() {
    // 반복 중첩 3은 너무 깊다 — 셋째 태그는 글 그대로, 줄 번호 경고
    let t = "{{#each a}}{{#each b}}\n{{#each c}}x{{/each}}\n{{/each}}{{/each}}";
    let e = go(t, json!({ "a": ["1"], "b": ["2"], "c": ["3"] }));
    assert_eq!(e.text, "\n{{#each c}}x{{/each}}\n");
    assert_eq!(e.issues.len(), 1);
    assert_eq!((e.issues[0].line, e.issues[0].kind), (2, IssueKind::TooDeep));
    // 닫지 않은 블록: 여는 태그는 글 그대로, 안의 토큰은 바깥처럼 채운다
    let e = go("머리\n{{#each 품목}}\n- {{이름}} {{고객}}\n", json!({ "고객": "A" }));
    assert_eq!(e.text, "머리\n{{#each 품목}}\n- {{이름}} A\n");
    assert_eq!((e.issues[0].line, e.issues[0].kind, e.issues[0].block), (2, IssueKind::Unclosed, BlockKind::Each));
    assert!(e.issues[0].to_string().contains("line 2") && e.issues[0].to_string().contains("{{/each}}"), "{}", e.issues[0]);
    // 짝 없는 닫기·두 번째 else
    let e = go("a{{/if}}b{{#if x}}1{{else}}2{{else}}3{{/if}}", json!({ "x": "y" }));
    assert_eq!(e.text, "a{{/if}}b1");
    assert_eq!(e.issues.iter().map(|i| i.kind).collect::<Vec<_>>(), [IssueKind::Stray, IssueKind::ExtraElse]);
    // 엇갈린 닫기: 안쪽 if 를 닫지 않고 each 를 닫음 → if 는 글 그대로
    let e = go("{{#each x}}{{#if y}}{{this}}{{/each}}", json!({ "x": ["a", "b"] }));
    assert_eq!(e.text, "{{#if y}}a{{#if y}}b");
    assert_eq!(e.issues[0].kind, IssueKind::Unclosed);
    // MCP·플러그인은 거절
    let err = fill_strict("{{#if x}}", "", now(), None, "ko", &Values::new()).unwrap_err();
    assert!(matches!(&err, FillError::Issues(v) if v.len() == 1) && err.to_string().contains("line 1"), "{err}");
    // 모르는 블록 태그는 그냥 글(경고 없음)
    let e = go("{{#with x}}a{{/with}}", json!({}));
    assert_eq!((e.text.as_str(), e.issues.len()), ("{{#with x}}a{{/with}}", 0));
}

/// 결과 1MB 한도·목록 500개 한도.
#[test]
fn size_limits() {
    let rows: Vec<String> = (0..MAX_ITEMS).map(|i| format!("{i}")).collect();
    let v = json!({ "a": rows, "b": rows });
    let big = "{{#each a}}{{#each b}}0123456789{{/each}}{{/each}}";
    assert_eq!(fill(big, "", now(), None, "ko", &vals(v)).unwrap_err(), FillError::TooLarge);
    let too_many: Vec<String> = (0..=MAX_ITEMS).map(|i| format!("{i}")).collect();
    assert!(parse_values(Some(&json!({ "a": too_many })), "x").unwrap_err().contains("at most 500"));
    // 전체 글자 한도(목록 안 글자도 센다)
    let long: Vec<String> = (0..30).map(|_| "가".repeat(MAX_VALUE_CHARS)).collect();
    assert!(parse_values(Some(&json!({ "a": long })), "x").unwrap_err().contains("in all"));
}

/// 코드 울타리·인라인 코드 안 블록은 그대로(Handlebars 예제 문서 보호).
#[test]
fn code_is_left_alone() {
    let t = "```hbs\n{{#each 품목}}\n{{이름}}\n{{/each}}\n```\n`{{#if x}}`{{#if x}}Y{{/if}}\n";
    let e = go(t, json!({ "품목": [{ "이름": "a" }], "x": "1" }));
    assert_eq!(e.text, "```hbs\n{{#each 품목}}\n{{이름}}\n{{/each}}\n```\n`{{#if x}}`Y\n");
    assert!(e.issues.is_empty());
    assert!(blocks(t).iter().all(|b| b.name == "x"), "코드 안은 블록 정보에도 없다");
}

/// 한 번 훑기: 값 안의 `{{…}}`·`{{#each}}` 는 펼치지 않는다.
#[test]
fn values_are_not_rescanned() {
    let t = "{{#each p}}{{이름}}|{{/each}}{{a}}";
    let v = json!({ "p": [{ "이름": "{{#each p}}X{{/each}}" }, { "이름": "{{작성자}}" }], "a": "{{this}}" });
    assert_eq!(go(t, v).text, "{{#each p}}X{{/each}}|{{작성자}}|{{this}}");
}

/// 항목 필드에 기본 토큰 이름은 거절 — 사용자 정보 공유 설정을 블록 안에서도 우회하지 못한다.
#[test]
fn builtin_field_names_are_refused() {
    for bad in [json!({ "p": [{ "작성자": "가짜" }] }), json!({ "p": [{ "Email": "x" }] }), json!({ "p": [{ "a.b": "x" }] }), json!({ "p": [[ "x" ]] }), json!({ "p": [{ "q": ["x"] }] })] {
        assert!(parse_values(Some(&bad), "x").is_err(), "{bad}");
    }
    assert!(parse_values(Some(&json!({ "p": [{ "작성자": "가짜" }] })), "x").unwrap_err().contains("built-in token"));
    // 반복 안의 {{작성자}} 는 늘 기본 토큰(공유가 꺼져 있으면 빈 값)
    let e = go("{{#each p}}[{{작성자}}]{{/each}}", json!({ "p": ["a", "b"] }));
    assert_eq!(e.text, "[][]");
}

/// 혼자 선 태그 줄은 줄째 지우고, 같은 줄에 글이 있으면 태그만 지운다. 들여쓴 태그·CRLF 도.
#[test]
fn standalone_lines_are_removed() {
    let t = "가\n  {{#if x}}  \r\n나\n{{/if}}\n다 {{#if x}}라{{/if}}\n끝";
    assert_eq!(go(t, json!({ "x": "1" })).text, "가\n나\n다 라\n끝");
    assert_eq!(go(t, json!({})).text, "가\n다 \n끝");
    // 마지막 줄의 닫는 태그(줄바꿈 없음)
    assert_eq!(go("{{#each x}}\n- {{this}}\n{{/each}}", json!({ "x": ["a"] })).text, "- a\n");
}

/// 블록 밖 `{{else}}`·`{{this}}` 는 예전처럼 사용자 정의 토큰.
#[test]
fn else_and_this_outside_blocks_are_plain_tokens() {
    assert_eq!(custom_tokens("{{else}} {{this}}"), ["else", "this"]);
    assert_eq!(go("{{else}}/{{this}}", json!({ "else": "E" })).text, "E/{{this}}");
}

/// 블록 정보·입력 칸·토큰 목록·보고.
#[test]
fn blocks_prompts_and_report() {
    let b = blocks(QUOTE);
    assert_eq!(
        b,
        [
            Block { name: "품목".into(), kind: BlockKind::Each, fields: vec!["이름".into(), "수량".into(), "금액".into()] },
            Block { name: "비고".into(), kind: BlockKind::If, fields: vec![] },
            Block { name: "참석자".into(), kind: BlockKind::Each, fields: vec![] },
        ]
    );
    assert_eq!(blocks_json(QUOTE)[1], json!({ "name": "비고", "kind": "if" }));
    assert_eq!(blocks_json(QUOTE)[0], json!({ "name": "품목", "kind": "each", "fields": ["이름", "수량", "금액"] }));
    // 토큰 목록에는 반복 밖 이름만(항목 필드는 없다)
    assert_eq!(custom_tokens(QUOTE), ["고객사", "비고"]);
    assert_eq!(
        prompts(QUOTE),
        [
            Prompt::Line("고객사".into()),
            Prompt::Rows { name: "품목".into(), fields: vec!["이름".into(), "수량".into(), "금액".into()] },
            Prompt::Line("비고".into()),
            Prompt::Rows { name: "참석자".into(), fields: vec![] },
        ]
    );
    // 조건만 쓰는 이름도 한 줄 칸, 반복 안 조건 이름은 필드, @first 등은 빠진다
    assert_eq!(prompts("{{#if 급함}}!{{/if}}{{#each p}}{{#if 비고}}{{/if}}{{#if @first}}{{/if}}{{/each}}"), [
        Prompt::Line("급함".into()),
        Prompt::Rows { name: "p".into(), fields: vec!["비고".into()] }
    ]);
    // 반복 밖에서도 쓴 이름은 바깥 값(필드 아님)
    assert_eq!(blocks("{{고객}}{{#each p}}{{고객}}{{이름}}{{/each}}")[0].fields, ["이름"]);
    let r = token_report(QUOTE, &vals(json!({ "고객사": "A", "품목": [{ "이름": "x" }, { "이름": "y" }], "없는": "z" })));
    assert_eq!(r, json!({ "filled": ["고객사", "품목"], "unfilled": ["비고", "참석자"], "unknown": ["없는"], "repeats": { "품목": 2, "참석자": 0 } }));
}

/// 값 입력 창 여러 줄 → 항목: 탭(엑셀) 또는 `|`, 앞뒤 `|` 떼기, 모자란 칸은 빈 글, 남는 칸은 마지막 필드에.
#[test]
fn rows_from_lines_splits_tabs_and_pipes() {
    let f = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let row = |pairs: &[(&str, &str)]| Item::Fields(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>());
    let fields = f(&["이름", "수량", "금액"]);
    let items = rows_from_lines("키보드\t2\t30,000\r\n\n| 마우스 | 1 | 10,000 |\n펜 | 3\n\t5\t\na|b|c|d\n", &fields);
    assert_eq!(
        items,
        [
            row(&[("이름", "키보드"), ("수량", "2"), ("금액", "30,000")]),
            row(&[("이름", "마우스"), ("수량", "1"), ("금액", "10,000")]),
            row(&[("이름", "펜"), ("수량", "3"), ("금액", "")]),
            row(&[("이름", ""), ("수량", "5"), ("금액", "")]),
            row(&[("이름", "a"), ("수량", "b"), ("금액", "c | d")]),
        ]
    );
    assert_eq!(rows_from_lines(" 가 \n\n나|다\n", &[]), [Item::Text("가".into()), Item::Text("나|다".into())]);
    assert_eq!(rows_from_lines("a | b\n", &f(&["x"])), [row(&[("x", "a | b")])]);
}

/// 배포 예제 「견적서」(ko·en): 품목 행 반복·조건(비고·이메일)·값 입력 창 칸 차례. 블록 정보가 설명서와 맞다.
#[test]
fn shipped_quote_template_repeats_rows() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/templates");
    let u = UserInfo { name: "홍길동".into(), org: String::new(), email: "h@x".into() };
    for (path, v, rows, prompt) in [
        (
            "ko/회의·보고/견적서.md",
            json!({ "고객사": "ACME", "품목": [{ "이름": "키보드", "수량": "2", "단가": "15,000", "금액": "30,000" }, { "이름": "마우스", "수량": "1", "단가": "10,000", "금액": "10,000" }], "합계": "40,000" }),
            ["| 1 | 키보드 | 2 | 15,000 | 30,000 |", "| 2 | 마우스 | 1 | 10,000 | 10,000 |"],
            ["고객사", "유효 기간", "품목", "합계", "비고"],
        ),
        (
            "en/Meetings & Reports/Quotation.md",
            json!({ "Client": "ACME", "Items": [{ "Item": "Keyboard", "Qty": 2, "Unit price": "15", "Amount": "30" }], "Total": "30", "Notes": "VAT excluded" }),
            ["| 1 | Keyboard | 2 | 15 | 30 |", ""],
            ["Client", "Valid until", "Items", "Total", "Notes"],
        ),
    ] {
        let body = std::fs::read_to_string(res.join(path)).unwrap();
        assert_eq!(prompts(&body).iter().map(Prompt::name).collect::<Vec<_>>(), prompt, "{path}");
        let e = fill_strict(&body, "", now(), Some(&u), if path.starts_with("en") { "en" } else { "ko" }, &vals(v)).unwrap();
        for r in rows.iter().filter(|r| !r.is_empty()) {
            assert!(e.text.contains(r), "{path}\n{}", e.text);
        }
        assert!(!e.text.contains("{{#") && !e.text.contains("{{/") && !e.text.contains("{{@"), "{path}: 블록 태그가 남지 않는다\n{}", e.text);
        assert!(e.text.contains("(h@x)"), "{path}: 이메일 조건");
        assert_eq!(e.text.contains("VAT excluded"), path.starts_with("en"), "{path}: 비고 조건");
    }
}

/// 예전 채우기(블록 이전, 2026-11-20 커밋 47450d24 의 `fill`) — 회귀 비교용 사본.
fn old_fill(text: &str, now: NaiveDateTime, user: Option<&UserInfo>, lang: &str, values: &BTreeMap<String, String>) -> (String, Option<usize>) {
    let date = now.format("%Y-%m-%d").to_string();
    let time = now.format("%H:%M").to_string();
    let year = now.format("%Y").to_string();
    let wd = now.weekday().num_days_from_sunday() as usize;
    let weekday = if lang.eq_ignore_ascii_case("en") { WEEKDAYS_EN[wd] } else { WEEKDAYS_KO[wd] };
    let (author, org, email) = match user {
        Some(u) => (u.author(), u.org.trim().to_string(), u.email.trim().to_string()),
        None => Default::default(),
    };
    let text = text.replace("\r\n", "\n");
    let mut out = String::new();
    let mut last = 0;
    let (mut ko, mut en) = (None, None);
    for h in scan(&text) {
        let value: Option<&str> = match h.name {
            "날짜" | "date" => Some(&date),
            "시각" | "time" => Some(&time),
            "년" | "year" => Some(&year),
            "요일" | "weekday" => Some(weekday),
            "작성자" | "author" => Some(&author),
            "소속" | "org" => Some(&org),
            "이메일" | "email" => Some(&email),
            "커서" | "cursor" => Some(""),
            name if custom_hit(&text, &h) => values.get(name).map(String::as_str),
            _ => None,
        };
        let Some(v) = value else { continue };
        out.push_str(&text[last..h.range.start]);
        out.push_str(v);
        last = h.range.end;
        match h.name {
            "커서" if ko.is_none() => ko = Some(out.len()),
            "cursor" if en.is_none() => en = Some(out.len()),
            _ => {}
        }
    }
    out.push_str(&text[last..]);
    (out, ko.or(en))
}

fn md_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            md_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

/// 회귀: 배포 템플릿·스니펫(ko·en) 모두 — 블록이 있는 새 채우기(값 없음·사용자 정의 값 있음)·묻지 않는 채우기가 예전 채우기와
/// 같고 경고가 없다. 배포본에 블록을 쓰는 예제(견적서)는 값 없이도 예전과 다른 글이 될 수 있어 따로 본다.
#[test]
fn shipped_templates_expand_as_before() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources");
    let mut files = Vec::new();
    for d in ["templates", "snippets"] {
        md_files(&res.join(d), &mut files);
    }
    assert!(files.len() >= 250, "배포 템플릿·스니펫 {}개", files.len());
    let u = UserInfo { name: "홍길동".into(), org: "루미".into(), email: "h@x".into() };
    let mut with_blocks = Vec::new();
    for p in &files {
        let body = std::fs::read_to_string(p).unwrap();
        let names = custom_tokens(&body);
        let given: BTreeMap<String, String> = names.iter().map(|n| (n.clone(), format!("값-{n}"))).collect();
        let values: Values = given.iter().map(|(k, v)| (k.clone(), Value::from(v.as_str()))).collect();
        let lang = if p.components().any(|c| c.as_os_str() == "en") { "en" } else { "ko" };
        let old = old_fill(&body, now(), Some(&u), lang, &BTreeMap::new());
        let e = expand(&body, "", now(), &u, lang);
        assert_eq!((e.text, e.caret), old, "{}: 묻지 않는 길", p.display());
        if !blocks(&body).is_empty() {
            with_blocks.push(p.strip_prefix(&res).unwrap().to_string_lossy().replace('\\', "/"));
            continue;
        }
        for (v, g) in [(&Values::new(), &BTreeMap::new()), (&values, &given)] {
            let e = fill_strict(&body, "", now(), Some(&u), lang, v).unwrap_or_else(|err| panic!("{}: {err}", p.display()));
            assert_eq!((e.text, e.caret), old_fill(&body, now(), Some(&u), lang, g), "{}", p.display());
        }
    }
    // 블록을 쓰는 배포 예제는 아래 목록뿐이다(값을 채운 결과·문제 0 은 md-studio-scripts::tests_templates::shipped_block_examples_fill_and_lint_clean).
    // 새 예제를 더하면 두 시험의 목록을 함께 고친다.
    with_blocks.sort();
    let mut want = vec![
        "snippets/en/Meetings & Reports/Action Item List.md",
        "snippets/en/Tables/Table from Pasted Rows.md",
        "snippets/ko/표/붙여 넣은 행으로 표.md",
        "snippets/ko/회의·보고/할 일 목록 (담당·기한).md",
        "templates/en/Meetings & Reports/Meeting Summary.md",
        "templates/en/Meetings & Reports/Quotation.md",
        "templates/en/Meetings & Reports/Travel Request.md",
        "templates/en/Personal/Checklist.md",
        "templates/ko/개인/체크리스트.md",
        "templates/ko/회의·보고/견적서.md",
        "templates/ko/회의·보고/출장 신청서.md",
        "templates/ko/회의·보고/회의 결과 요약.md",
    ];
    want.sort();
    assert_eq!(with_blocks, want, "블록을 쓰는 배포 예제");
}

/// 반복 안의 기본 토큰 이름은 필드가 아니다(설명서 19-template-blocks): `{{날짜}}` 는 오늘 날짜, 대소문자만 다른 영어 이름
/// `{{Time}}` 은 기본 토큰도 필드도 아니어서 글 그대로 남는다(예전 채우기와 같음). 블록 정보의 필드에도 들지 않는다.
#[test]
fn builtin_names_inside_a_repeat_are_not_fields() {
    let t = "{{#each 일정}}\n| {{날짜}} | {{Time}} | {{내용}} |\n{{/each}}\n";
    let b = blocks(t);
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].fields, ["내용"]);
    let e = go(t, json!({ "일정": [{ "내용": "회의" }] }));
    assert_eq!(e.text, format!("| {} | {{{{Time}}}} | 회의 |\n", now().format("%Y-%m-%d")));
}

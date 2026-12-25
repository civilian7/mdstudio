//! 망을 쓰지 않는 기본 플러그인(`resources/plugins/<id>.js`)을 실제 엔진으로 돌린다: 문서 사본에 한 변경·결과·알림을 본다.

use std::path::{Path, PathBuf};

use lumi_script::Limits;
use serde_json::json;

use super::*;

fn recipe(id: &str) -> (PathBuf, Manifest) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins").join(format!("{id}.js"));
    let m = load_manifest(&dir).unwrap();
    (dir, m)
}

fn session(text: &str, sel: std::ops::Range<usize>) -> Session {
    Session { docs: vec![DocSnapshot::tab(1, "문서", None, text, sel)], active: Some(1), ..Default::default() }
}

fn run(id: &str, text: &str, sel: std::ops::Range<usize>, args: serde_json::Value) -> Result<(String, serde_json::Value), String> {
    let (dir, m) = recipe(id);
    run_operation(&dir, &m, "run", args, session(text, sel), Limits::default(), NetOptions::default())
        .map(|o| (o.session.docs[0].text.clone(), o.result))
        .map_err(|(e, _)| e.to_string())
}

/// 사전 조건이 안 맞아 `sc.UsageError` 로 끝난 실행의 안내 글(정보 알림 하나, 문서는 그대로여야 한다).
fn usage(id: &str, text: &str, sel: std::ops::Range<usize>) -> String {
    let (dir, m) = recipe(id);
    let o = run_operation(&dir, &m, "run", json!({}), session(text, sel), Limits::default(), NetOptions::default()).unwrap_or_else(|(e, _)| panic!("사용 안내는 실패가 아니다: {e}"));
    assert_eq!(o.session.docs[0].text, text);
    assert_eq!(o.session.notices.len(), 1, "{:?}", o.session.notices);
    assert_eq!(o.session.notices[0].level, "info");
    o.session.notices[0].text.clone()
}

#[test]
fn tidy_whitespace_keeps_code_and_hard_breaks() {
    let text = "# 제목   \n\n\n\n줄바꿈  \n다음 줄\t\n끝 공백   \n\n```\n코드   \n\n\n```\n\n\n";
    let (out, r) = run("tidy-whitespace", text, 0..0, json!({})).unwrap();
    assert_eq!(out, "# 제목\n\n줄바꿈  \n다음 줄\n끝 공백\n\n```\n코드   \n\n\n```\n");
    assert_eq!(r["changed"], json!(true));
    // 이미 깨끗하면 그대로
    let (again, r) = run("tidy-whitespace", &out, 0..0, json!({})).unwrap();
    assert_eq!((again.as_str(), &r["changed"]), (out.as_str(), &json!(false)));
    // 빈 줄 0개
    let (none, _) = run("tidy-whitespace", "a\n\n\nb\n", 0..0, json!({ "max_blank": 0 })).unwrap();
    assert_eq!(none, "a\nb\n");
}

#[test]
fn sort_lines_sorts_selected_whole_lines_naturally() {
    let text = "머리\n항목 10\n항목 2\nb\nB\n항목 2\n꼬리\n";
    let start = text.find("항목 10").unwrap() + 2; // 줄 가운데서 시작해도 줄 전체
    let end = text.find("꼬리").unwrap(); // 다음 줄 처음에서 끝나면 그 줄은 빼고
    let (out, r) = run("sort-lines", text, start..end, json!({})).unwrap();
    assert_eq!(out, "머리\nB\nb\n항목 2\n항목 10\n꼬리\n");
    assert_eq!(r["removed"], json!(1));
    let (out, _) = run("sort-lines", text, start..end, json!({ "order": "내림차순", "unique": false, "ignore_case": true })).unwrap();
    assert_eq!(out, "머리\n항목 10\n항목 2\n항목 2\nb\nB\n꼬리\n");
    assert!(usage("sort-lines", text, 3..3).contains("선택"));
}

#[test]
fn every_bundled_script_parses_and_has_no_slot_clash() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins");
    let found = discover(&root);
    assert!(!found.is_empty());
    assert!(found.iter().all(|f| f.manifest.is_ok()), "{:?}", found.iter().filter_map(|f| f.manifest.as_ref().err()).collect::<Vec<_>>());
    let ids: Vec<String> = found.iter().map(|f| f.manifest.as_ref().unwrap().id.clone()).collect();
    let mut slots = Vec::new();
    slots::assign(&mut slots, &ids);
    // 칸은 [`slots::MAX_SLOTS`] 개까지(기본 플러그인이 그보다 많으면 뒤의 것은 칸 없이 매니저에서만 실행한다)
    assert_eq!(slots.len(), ids.len().min(slots::MAX_SLOTS));
}

/// 기본 플러그인 머리 주석 양식(docs/71 11.7절): 판·만든 이, 정해진 그룹, 설명에 「사용법」·「한계」, 이벤트 없음(묻지 않고 도는
/// 기본 플러그인은 이벤트에 묶지 않는다), id 겹침 없음, 망을 쓰지 않는 것은 AI 에이전트가 부를 수 있다.
#[test]
fn bundled_headers_follow_the_template() {
    // 허용 그룹 = 매니저의 그룹 차례 파일(앱 `plugin_manager::builtin_groups` 와 같은 원천)
    let order = include_str!("../../../resources/plugins-ref/groups.txt");
    // 한 줄 = `한국어 열쇠 | 영어 이름`
    let lines: Vec<&str> = order.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let groups: Vec<&str> = lines.iter().map(|l| l.split('|').next().unwrap().trim()).collect();
    assert!(lines.iter().all(|l| l.split('|').nth(1).is_some_and(|en| !en.trim().is_empty())), "그룹마다 영어 이름: {lines:?}");
    assert_eq!(groups.len(), 8, "{groups:?}");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/plugins");
    let mut ids: Vec<String> = Vec::new();
    let mut bad: Vec<String> = Vec::new();
    for f in discover(&root) {
        let name = f.dir.file_name().unwrap().to_string_lossy().to_string();
        let Ok(m) = &f.manifest else {
            bad.push(format!("{name}: 읽지 못함 {:?}", f.manifest));
            continue;
        };
        if !is_single(&f.dir) {
            bad.push(format!("{name}: 파일 하나짜리가 아님"));
        }
        if m.version.trim().is_empty() || m.author.trim().is_empty() {
            bad.push(format!("{name}: @version·@author 없음"));
        }
        if !groups.contains(&m.group.as_str()) {
            bad.push(format!("{name}: 그룹 '{}'", m.group));
        }
        if !(m.description.contains("**사용법**") && m.description.contains("**한계**")) {
            bad.push(format!("{name}: 설명에 사용법·한계 없음"));
        }
        if !m.events.is_empty() {
            bad.push(format!("{name}: 기본 플러그인은 이벤트를 쓰지 않는다"));
        }
        // 영어 화면 글(2026-11-14): `@name:en`·`@description:en`(Usage·Limits)·입력 칸마다 `@param:en`
        match m.local_in("en") {
            None => bad.push(format!("{name}: 영어 판(@name:en …) 없음")),
            Some(l) => {
                if l.name.trim().is_empty() || !(l.description.contains("**Usage**") && l.description.contains("**Limits**")) {
                    bad.push(format!("{name}: @name:en 또는 @description:en(Usage·Limits) 없음"));
                }
                // 한국어 예시(「되요 → 돼요」 같은)는 둘 수 있다 — 글자의 대부분이 한글이면 번역하지 않은 것
                let hangul = l.description.chars().filter(|c| ('가'..='힣').contains(c)).count();
                let latin = l.description.chars().filter(char::is_ascii_alphabetic).count();
                if hangul * 5 > latin {
                    bad.push(format!("{name}: 영어 설명에 한글이 많음({hangul}/{latin})"));
                }
                let props = m.operations[0].input.get("properties").and_then(|p| p.as_object()).map(|p| p.keys().cloned().collect::<Vec<_>>()).unwrap_or_default();
                for p in props {
                    if !l.params.contains_key(&p) {
                        bad.push(format!("{name}: @param:en {p} 없음"));
                    }
                }
            }
        }
        if m.operations[0].description.trim().is_empty() {
            bad.push(format!("{name}: @agent 없음"));
        }
        if ids.iter().any(|i| i.eq_ignore_ascii_case(&m.id)) {
            bad.push(format!("{name}: id '{}' 겹침", m.id));
        }
        ids.push(m.id.clone());
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// 실행 결과 전부(문서·알림을 보려고).
fn run_full(id: &str, text: &str, sel: std::ops::Range<usize>) -> Result<RunOutcome, String> {
    let (dir, m) = recipe(id);
    run_operation(&dir, &m, "run", json!({}), session(text, sel), Limits::default(), NetOptions::default()).map_err(|(e, _)| e.to_string())
}

/// 표 합계: 쉼표·소수·음수·꼬리 단위를 읽어 맨 끝에 합계 행을 넣고, 다시 돌리면 그 행을 새로 계산한다. 숫자가 아닌 열은 비운다.
#[test]
fn table_sum_adds_and_updates_the_total_row() {
    let text = "앞\n\n| 품목 | 수량 | 금액 | 비율 | 메모 |\n| --- | --: | --: | --: | --- |\n| 사과 | 1,200 | 3,000원 | 12.5% | 좋음 |\n| 배 | -200 | 1,500.5원 | 7.25% | 2 |\n| 감 |  | 10원 | 0.25% | - |\n\n뒤\n";
    let caret = text.find("| 배").unwrap() + 3;
    let (out, r) = run("table-sum", text, caret..caret, json!({})).unwrap();
    assert!(out.contains("| 감 |  | 10원 | 0.25% | - |\n| 합계 | 1,000 | 4,510.5원 | 20.00% |  |\n\n뒤\n"), "{out}");
    assert_eq!((r["columns"].clone(), r["rows"].clone(), r["updated"].clone()), (json!(3), json!(3), json!(false)));
    // 값을 고친 뒤 다시: 합계 행만 바뀐다(행이 늘지 않는다)
    let changed = out.replace("| 배 | -200 |", "| 배 | 800 |");
    let (again, r) = run("table-sum", &changed, caret..caret, json!({})).unwrap();
    assert!(again.contains("| 합계 | 2,000 |") && again.matches("합계").count() == 1, "{again}");
    assert_eq!(r["updated"], json!(true));
    // 표 밖이면 알기 쉬운 오류
    assert!(usage("table-sum", text, 0..0).contains("표 안에"));
    // 숫자 열이 없는 표
    let words = "| 가 | 나 |\n| - | - |\n| a | b |\n";
    assert!(usage("table-sum", words, 3..3).contains("숫자 열"));
}

/// 문서 통계: 코드 블록·앞맺음은 세지 않고, 선택이 있으면 선택만 센다. 문서는 고치지 않고 보고서를 새 탭으로 연다.
#[test]
fn doc_stats_skips_code_and_front_matter_and_counts_the_selection() {
    let text = "---\ntitle: 숨김 글자\n---\n\n# 가나\n\n다라 마바\n\n```\n코드 글자 많이 많이\n```\n\n## 사\n\n- **아자** [차](https://x.example)\n";
    let out = run_full("doc-stats", text, 0..0).unwrap();
    assert_eq!(out.session.docs[0].text, text, "문서는 그대로");
    let r = &out.result;
    // 가나 / 다라 마바 / 사 / 아자 차 → 공백 포함 2+5+1+4 = 12, 제외 2+4+1+3 = 10, 낱말 1+2+1+2 = 6
    assert_eq!((r["chars"].clone(), r["chars_no_spaces"].clone(), r["words"].clone()), (json!(12), json!(10), json!(6)), "{r}");
    assert_eq!(r["paragraphs"], json!(4), "{r}");
    assert_eq!(r["minutes"], json!(1));
    assert_eq!(r["sections"][0]["title"], json!("가나"));
    assert_eq!(r["sections"][1]["title"], json!("사"));
    // 결과는 보고서 새 탭(제목 = 플러그인 이름 — 문서 이름) — 플러그인 알림은 없다
    assert!(out.session.notices.is_empty());
    let report = out.session.docs.iter().find(|d| d.origin == crate::DocOrigin::New).expect("보고서");
    assert_eq!(report.title, "문서 통계 — 문서");
    assert!(report.text.starts_with("# 문서 통계 — 문서\n\n| 항목 | 값 |\n|---|--:|\n| 글자(공백 포함) | 12자 |\n"), "{}", report.text);
    assert!(report.text.contains("## 제목별 글자 수") && report.text.contains("| 가나 |") && report.text.contains("| · 사 |"), "{}", report.text);
    // 선택만
    let a = text.find("다라").unwrap();
    let out = run_full("doc-stats", text, a..a + "다라 마바".len()).unwrap();
    assert_eq!((out.result["chars"].clone(), out.result["words"].clone(), out.result["selection"].clone()), (json!(5), json!(2), json!(true)));
    assert!(out.session.new_doc_texts()[0].starts_with("# 문서 통계 — 문서 (선택 영역)"), "{:?}", out.session.new_doc_texts());
}

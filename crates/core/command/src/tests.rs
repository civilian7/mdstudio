use serde_json::json;

use super::search::{SearchText, rank, score};
use super::*;

fn grid_view() -> CommandMeta {
    CommandMeta::new("grid.view", Kind::View)
        .described()
        .arg_spec(ArgSpec::new("result", ArgType::ResultHandle).required().desc("Result handle, e.g. \"result 3\""))
        .arg("sort", ArgType::List(Box::new(ArgType::Str { max: 20 })), false)
        .arg("limit", ArgType::Int { min: 1, max: 50 }, false)
        .arg("mode", ArgType::Enum(vec!["asc".into(), "desc".into()]), false)
        .arg("reset", ArgType::Bool, false)
        .arg("ratio", ArgType::Num, false)
        .undo(Undo::Reversible)
        .expose(Exposure::ai_and_agent())
        .needs(Needs::ResultTab)
}

#[test]
fn defaults_are_closed_and_keys_follow_action_rule() {
    let m = CommandMeta::new("view.toggle_explorer", Kind::View);
    assert_eq!(m.title_key, "action.view.toggle_explorer");
    assert_eq!(m.desc_key, None);
    assert_eq!(m.exposure, Exposure::NONE, "기본은 닫힘");
    assert_eq!(m.needs, Needs::Any);
    assert_eq!(m.undo, Undo::None);
    assert!(m.args.is_empty());
    assert_eq!(m.described().desc_key.as_deref(), Some("action.view.toggle_explorer.desc"));
}

#[test]
fn schema_export() {
    let s = grid_view().json_schema();
    assert_eq!(
        s,
        json!({
            "type": "object",
            "properties": {
                "result": { "type": "string", "minLength": 1, "maxLength": 512, "description": "Result handle, e.g. \"result 3\"" },
                "sort": { "type": "array", "items": { "type": "string", "maxLength": 20 } },
                "limit": { "type": "integer", "minimum": 1, "maximum": 50 },
                "mode": { "type": "string", "enum": ["asc", "desc"] },
                "reset": { "type": "boolean" },
                "ratio": { "type": "number" }
            },
            "required": ["result"],
            "additionalProperties": false
        })
    );
    // 인자 0개: 빈 properties, required 없음
    let s = CommandMeta::new("explorer.refresh", Kind::View).json_schema();
    assert_eq!(s, json!({ "type": "object", "properties": {}, "additionalProperties": false }));
    // SQL 상한
    let s = CommandMeta::new("editor.insert_sql", Kind::View).arg("sql", ArgType::Sql, true).json_schema();
    assert_eq!(s["properties"]["sql"]["maxLength"], json!(args::SQL_MAX));
}

#[test]
fn validate_accepts_good_args_and_drops_null_optionals() {
    let m = grid_view();
    let out = m
        .validate_args(&json!({ "result": "result 3", "sort": ["amount desc"], "limit": 5.0, "mode": "asc", "reset": null, "ratio": 0.5 }))
        .unwrap();
    assert_eq!(out["limit"], json!(5), "5.0 은 정수로 받는다");
    assert!(!out.contains_key("reset"), "선택 인자의 null 은 없는 것");
    assert_eq!(out["sort"], json!(["amount desc"]));
    // null 인자 = 빈 객체
    assert_eq!(CommandMeta::new("a.b", Kind::Read).validate_args(&json!(null)).unwrap().len(), 0);
}

#[test]
fn validate_rejects_type_required_range_unknown() {
    let m = grid_view();
    let err = |v: serde_json::Value| m.validate_args(&v).unwrap_err();
    assert_eq!(err(json!([1])), ArgError::NotObject);
    assert_eq!(err(json!({ "sort": [] })), ArgError::Missing { name: "result".into() });
    assert_eq!(err(json!({ "result": null })), ArgError::Missing { name: "result".into() });
    assert!(matches!(err(json!({ "result": "r", "colour": 1 })), ArgError::Unknown { name, .. } if name == "colour"));
    assert!(matches!(err(json!({ "result": 3 })), ArgError::Type { name, .. } if name == "result"));
    assert_eq!(err(json!({ "result": "  " })), ArgError::Empty { name: "result".into() });
    assert!(matches!(err(json!({ "result": "r", "limit": 51 })), ArgError::OutOfRange { got: 51, .. }));
    assert!(matches!(err(json!({ "result": "r", "limit": 0 })), ArgError::OutOfRange { got: 0, .. }));
    assert!(matches!(err(json!({ "result": "r", "limit": 2.5 })), ArgError::Type { .. }));
    assert!(matches!(err(json!({ "result": "r", "limit": "3" })), ArgError::Type { .. }));
    assert!(matches!(err(json!({ "result": "r", "mode": "up" })), ArgError::NotAllowed { .. }));
    assert!(matches!(err(json!({ "result": "r", "reset": "yes" })), ArgError::Type { .. }));
    assert!(matches!(err(json!({ "result": "r", "sort": "a" })), ArgError::Type { .. }));
    // 목록 안의 원소는 경로로 알린다
    let e = err(json!({ "result": "r", "sort": ["ok", "x".repeat(21)] }));
    assert_eq!(e, ArgError::TooLong { name: "sort[1]".into(), max: 20 });
    assert_eq!(e.to_string(), "argument 'sort[1]' is longer than 20 characters");
    // 인자 없는 명령에 인자를 주면 거절
    let e = CommandMeta::new("explorer.refresh", Kind::View).validate_args(&json!({ "x": 1 })).unwrap_err();
    assert_eq!(e.to_string(), "unknown argument 'x' (this command takes no arguments)");
    // 글자 수는 바이트가 아니라 글자
    let m = CommandMeta::new("a.b", Kind::Read).arg("s", ArgType::Str { max: 2 }, true);
    assert!(m.validate_args(&json!({ "s": "한글" })).is_ok());
    assert!(m.validate_args(&json!({ "s": "한글a" })).is_err());
}

#[test]
fn check_catches_bad_definitions() {
    assert!(grid_view().check().is_ok());
    assert!(CommandMeta::new("NoDot", Kind::Read).check().is_err());
    assert!(CommandMeta::new("a.b", Kind::Read).arg("Bad", ArgType::Bool, false).check().is_err());
    assert!(CommandMeta::new("a.b", Kind::Read).arg("x", ArgType::Bool, false).arg("x", ArgType::Num, false).check().is_err());
    assert!(CommandMeta::new("a.b", Kind::Read).arg("x", ArgType::Int { min: 5, max: 1 }, false).check().is_err());
    assert!(CommandMeta::new("a.b", Kind::Read).arg("x", ArgType::Enum(vec![]), false).check().is_err());
    assert!(CommandMeta::new("a.b", Kind::Read).arg("x", ArgType::List(Box::new(ArgType::List(Box::new(ArgType::Bool)))), false).check().is_err());
    assert!(is_valid_id("console.new") && is_valid_id("a.b_2.c") && !is_valid_id("a") && !is_valid_id("a..b") && !is_valid_id("A.b"));
}

#[test]
fn exposure_filter() {
    let ai = Exposure::AI;
    assert!(ai.matches(Exposure::NONE), "거르개 없음 = 모두");
    assert!(ai.matches(Exposure::AI));
    assert!(!ai.matches(Exposure::AGENT_CLI));
    assert!(!Exposure::NONE.matches(Exposure::AI), "닫힌 명령은 AI 거르개를 못 지난다");
    assert!(Exposure::ai_and_agent().matches(Exposure::AGENT_CLI));
    assert!(Exposure::all().matches(Exposure::PLUGIN));
}

#[test]
fn outcome_json_and_kind() {
    assert_eq!(Outcome::done("ok").to_json(), json!({ "status": "done", "value": null, "summary": "ok" }));
    assert_eq!(Outcome::refused("no").to_json(), json!({ "status": "refused", "reason": "no" }));
    assert_eq!(Outcome::Pending { ticket: 7, summary: "dialog".into() }.to_json(), json!({ "status": "pending", "ticket": 7, "summary": "dialog" }));
    assert_eq!(Outcome::refused("no").summary(), "no");
    assert!(Kind::Write.needs_confirmation() && Kind::Exec.needs_confirmation());
    assert!(!Kind::Read.needs_confirmation() && !Kind::View.needs_confirmation());
    assert_eq!(serde_json::to_value(Kind::View).unwrap(), json!("view"));
    assert_eq!(serde_json::to_value(Needs::ResultTab).unwrap(), json!("result_tab"));
}

#[test]
fn search_scores_title_id_desc() {
    let t = |id, title, desc| SearchText { id, title, desc };
    let items = [
        t("view.toggle_explorer", "탐색기", "Show or hide the database explorer"),
        t("explorer.refresh", "새로 고침", "Reload the database explorer tree"),
        t("console.new", "새 쿼리 콘솔", "Open a new query console"),
    ];
    // 제목 일치가 설명 일치보다 앞
    assert_eq!(rank("새", items, 10), vec![1, 2], "둘 다 제목 마디 처음 — 같은 점수는 입력 순서");
    assert_eq!(rank("콘솔", items, 10), vec![2]);
    assert_eq!(rank("hide", items, 10), vec![0], "설명에서만 맞음");
    assert_eq!(rank("explorer", items, 10), vec![0, 1], "`_`·`.` 뒤도 마디 처음 — 같은 점수는 입력 순서");
    assert_eq!(rank("plorer", items, 10), vec![0, 1], "마디 중간 일치도 맞는다");
    assert_eq!(rank("reload explorer", items, 10), vec![1], "낱말 둘이 모두 맞는 것만");
    assert_eq!(rank("query console", items, 1), vec![2], "limit");
    assert!(rank("없는말", items, 10).is_empty());
    assert_eq!(rank("", items, 10), vec![0, 1, 2], "빈 질의는 모두, 입력 순서");
    // 부분 수열
    assert_eq!(score("tgexp", &items[0]), Some(5));
    // 모든 낱말이 맞아야 한다
    assert_eq!(score("explorer 콘솔", &items[0]), None);
    // 대소문자 무시
    assert!(score("QUERY", &items[2]).is_some());
}

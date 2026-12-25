//! 매니페스트 `input`(JSON Schema 일부)으로 실행 인자 입력 창을 짓는 규칙. 원본 스크립트 창은 동작에 **필수 칸**이 있으면
//! 입력 창을 자동으로 만든다(예: 기본 플러그인 「웹 문서 스크랩」의 `url`). 칸 종류: 글·정수·수·참거짓·고르기(`enum`)·글 목록(`array` of string, 쉼표로).
//! `doc`(문서 번호)은 묻지 않는다 — 지금 문서가 기본이다.

use serde_json::{Map, Value};

use crate::Manifest;

/// 칸 종류.
#[derive(Clone, Debug, PartialEq)]
pub enum FieldKind {
    Text,
    Integer { min: Option<i64>, max: Option<i64> },
    Number,
    Bool,
    Choice(Vec<String>),
    /// 글 목록(쉼표·줄바꿈으로 나눔).
    List,
}

/// 입력 칸 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub name: String,
    pub title: String,
    pub description: String,
    pub kind: FieldKind,
    pub required: bool,
    /// 처음 보일 글.
    pub initial: String,
}

/// 이 동작의 칸들. 차례: 필수 칸(`required` 차례) 다음 나머지 이름 차례(JSON 객체 차례는 serde_json 이 지키지 않는다). `doc` 는 뺀다.
pub fn fields(manifest: &Manifest, op: &str) -> Vec<Field> {
    let Some(input) = manifest.operations.iter().find(|o| o.name == op).map(|o| &o.input) else { return Vec::new() };
    let required: Vec<&str> = input.get("required").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let Some(props) = input.get("properties").and_then(Value::as_object) else { return Vec::new() };
    // 화면 언어의 칸 제목·설명(`@param:en 이름 제목 — 설명`, 첫 동작만 — 머리 주석은 동작 하나다)
    let first = manifest.operations.first().is_some_and(|o| o.name == op);
    let local = manifest.local_in(&crate::ui_language()).filter(|_| first).map(|l| &l.params);
    let mut names: Vec<&String> = props.keys().filter(|k| k.as_str() != "doc").collect();
    names.sort_by_key(|k| required.iter().position(|r| r == k).unwrap_or(usize::MAX));
    names
        .into_iter()
        .map(|k| (k, &props[k]))
        .map(|(name, s)| {
            let ty = s.get("type").and_then(Value::as_str).unwrap_or("string");
            let kind = if let Some(e) = s.get("enum").and_then(Value::as_array) {
                FieldKind::Choice(e.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect())
            } else {
                match ty {
                    "integer" => FieldKind::Integer { min: s.get("minimum").and_then(Value::as_i64), max: s.get("maximum").and_then(Value::as_i64) },
                    "number" => FieldKind::Number,
                    "boolean" => FieldKind::Bool,
                    "array" => FieldKind::List,
                    _ => FieldKind::Text,
                }
            };
            let initial = match s.get("default") {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(t)) => t.clone(),
                Some(Value::Array(a)) => a.iter().map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).collect::<Vec<_>>().join(", "),
                Some(v) => v.to_string(),
            };
            let (lt, ld) = local.and_then(|p| p.get(name)).map_or(("", ""), |(t, d)| (t.as_str(), d.as_str()));
            let base_title = s.get("title").and_then(Value::as_str).filter(|t| !t.is_empty()).unwrap_or(name);
            let base_desc = s.get("description").and_then(Value::as_str).unwrap_or("");
            Field {
                name: name.clone(),
                title: if lt.trim().is_empty() { base_title } else { lt.trim() }.to_string(),
                description: if lt.trim().is_empty() { base_desc } else { ld.trim() }.to_string(),
                kind,
                required: required.contains(&name.as_str()),
                initial,
            }
        })
        .collect()
}

/// 입력 창을 띄워야 하나(필수 칸이 있을 때 — 원본).
pub fn needs_form(manifest: &Manifest, op: &str) -> bool {
    fields(manifest, op).iter().any(|f| f.required)
}

/// 칸 글 하나를 값으로. 빈 글이면 `None`(인자에서 뺀다 → 기본값). 틀리면 사람에게 보일 까닭(영어 짧은 글 + 칸 이름은 부르는 쪽).
pub fn parse(field: &Field, text: &str) -> Result<Option<Value>, String> {
    let t = text.trim();
    if t.is_empty() {
        return if field.required { Err("required".into()) } else { Ok(None) };
    }
    Ok(Some(match &field.kind {
        FieldKind::Text => Value::String(t.to_string()),
        FieldKind::Integer { min, max } => {
            let n: i64 = t.parse().map_err(|_| "not an integer".to_string())?;
            if min.is_some_and(|m| n < m) || max.is_some_and(|m| n > m) {
                return Err(format!("out of range ({}..{})", min.map(|v| v.to_string()).unwrap_or_default(), max.map(|v| v.to_string()).unwrap_or_default()));
            }
            Value::from(n)
        }
        FieldKind::Number => Value::from(t.parse::<f64>().map_err(|_| "not a number".to_string())?),
        FieldKind::Bool => match t.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "y" | "on" | "예" | "참" => Value::Bool(true),
            "false" | "0" | "no" | "n" | "off" | "아니요" | "거짓" => Value::Bool(false),
            _ => return Err("true or false".into()),
        },
        FieldKind::Choice(opts) => {
            if !opts.iter().any(|o| o == t) {
                return Err(format!("one of: {}", opts.join(", ")));
            }
            Value::String(t.to_string())
        }
        FieldKind::List => Value::Array(t.split([',', '\n']).map(str::trim).filter(|s| !s.is_empty()).map(|s| Value::String(s.to_string())).collect()),
    }))
}

/// 칸 글들로 인자 객체를 짓는다. 실패하면 (칸 이름, 까닭).
pub fn build_args(fields: &[Field], texts: &[String]) -> Result<Value, (String, String)> {
    let mut out = Map::new();
    for (f, t) in fields.iter().zip(texts) {
        if let Some(v) = parse(f, t).map_err(|e| (f.title.clone(), e))? {
            out.insert(f.name.clone(), v);
        }
    }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn github_agenda_like_form() {
        let m = Manifest::parse(
            r#"{"id":"g","operations":[{"name":"run","input":{"type":"object","properties":{
              "repo":{"type":"string","title":"저장소"},"label":{"type":"string","default":"meeting"},
              "state":{"type":"string","enum":["open","closed","all"],"default":"open"},
              "days":{"type":"integer","minimum":1,"maximum":30,"default":1},
              "feeds":{"type":"array","items":{"type":"string"},"default":["a","b"]},
              "dry":{"type":"boolean"},"doc":{"type":"integer"}},"required":["repo"]}}]}"#,
        )
        .unwrap();
        let f = fields(&m, "run");
        // 칸은 적은 순서대로(이름 차례가 아니다)
        assert_eq!(f.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["repo", "label", "state", "days", "feeds", "dry"]);
        assert!(needs_form(&m, "run"));
        assert_eq!(f[3].initial, "1");
        assert_eq!(f[4].initial, "a, b");
        let texts: Vec<String> = ["acme/app", "meeting", "closed", "7", "x, y", "yes"].iter().map(|s| s.to_string()).collect();
        assert_eq!(build_args(&f, &texts).unwrap(), json!({"repo":"acme/app","label":"meeting","state":"closed","days":7,"feeds":["x","y"],"dry":true}));
        let mut bad = texts.clone();
        bad[0].clear();
        assert_eq!(build_args(&f, &bad).unwrap_err().0, "저장소");
        bad = texts.clone();
        bad[3] = "99".into();
        assert!(build_args(&f, &bad).is_err());
        bad = texts;
        bad[2] = "nope".into();
        assert!(build_args(&f, &bad).unwrap_err().1.contains("open"));
        let no = Manifest::parse(r#"{"id":"n","operations":[{"name":"run","input":{"properties":{"dry_run":{"type":"boolean","default":false}}}}]}"#).unwrap();
        assert!(!needs_form(&no, "run"));
    }
}

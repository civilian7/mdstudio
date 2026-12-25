//! 글로 새어 나온 도구 호출 되살리기(OpenAI 호환 로컬 서버용 대체 경로).
//!
//! Ollama 등은 모델 출력에서 도구 호출을 찾아 `tool_calls`로 바꿔 준다. 그런데 모델이 형식을 조금만 어겨도
//! 서버가 못 알아보고 **글(`content`)로** 흘려보낸다. 실제 모델로 본 꼴(docs/24 "실제 모델 검증", docs/25 벤치마크):
//!
//! - Qwen2.5-Coder: `<tool_call>` 태그 없이 JSON 만 줄마다 `{"name": "describe_table", "arguments": {"table": "orders"}}`.
//!   설명 글 한두 줄 뒤에 JSON 줄이 오기도 한다.
//! - Qwen2.5-Coder: 도구 이름과 인자만 쓴 줄 `describe_table v_customer_summary`, `list_tables pattern=order`.
//! - Qwen3-Coder: 여는 `<tool_call>`을 빠뜨린 XML `<function=list_tables>\n</function>\n</tool_call>`.
//!
//! 이 모듈은 요청에 넣은 도구 이름일 때만 호출로 본다. 오인을 막는 규칙:
//! - JSON 꼴은 응답 글 전체가 호출(들)뿐이거나, 코드 울타리 없는 설명 글 **뒤 끝 줄들**이 모두 호출일 때만
//!   (설명 글 중간·뒤에 다른 글이 이어지면 예시로 본다). ```json 울타리·`<tool_call>` 태그는 벗긴다.
//! - XML 꼴(`<function=이름>`)은 앞에 설명 글이 있어도 된다(그 글은 남긴다). 뒤에는 닫는 태그만 와야 한다.
//! - 이름 줄 꼴은 글 **전체**가 `도구이름 인자…` 줄뿐일 때만. 인자는 `키=값` 또는 이름 하나(→ 도구의 첫 인자).
//!
//! 스트리밍 중에는 [`hold_from`]이 "호출일 수 있는 부분"을 알려 주어, 그 앞까지만 화면에 보낸다.

use serde_json::{Map, Value};

use crate::types::ToolSpec;

/// 되살린 호출.
#[derive(Debug, Clone, PartialEq)]
pub struct TextCall {
    pub name: String,
    pub input: Value,
}

/// 요청에 넣은 도구: 이름과, 이름 줄 꼴의 위치 인자(`describe_table orders`)를 넣을 인자 이름.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KnownTool {
    pub name: String,
    pub positional: Option<String>,
}

impl KnownTool {
    /// 위치 인자 = 필수 인자 첫째, 없으면 속성 첫째(속성이 하나뿐일 때).
    pub fn from_spec(spec: &ToolSpec) -> Self {
        let s = &spec.input_schema;
        let required = s.get("required").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str);
        let props = s.get("properties").and_then(Value::as_object);
        let only = props.filter(|p| p.len() == 1).and_then(|p| p.keys().next()).map(String::as_str);
        Self { name: spec.name.clone(), positional: required.or(only).map(str::to_string) }
    }
}

impl From<&str> for KnownTool {
    fn from(name: &str) -> Self {
        Self { name: name.to_string(), positional: None }
    }
}

const XML_OPEN: &str = "<function=";
const TAG_OPEN: &str = "<tool_call>";
const TAG_CLOSE: &str = "</tool_call>";

fn known<'a>(tools: &'a [KnownTool], name: &str) -> Option<&'a KnownTool> {
    tools.iter().find(|t| t.name == name)
}

/// `text`에서 화면에 보내지 말고 붙잡아 둘 시작 위치(바이트). 붙잡을 것이 없으면 `text.len()`.
/// 글 전체가 `{`·```json·도구 이름으로 시작하면(또는 그 앞부분이면) 처음부터, 아니면 첫 `<tool_call>`·`<function=`,
/// `{`로 시작하는 줄 또는 끝에 걸친 그 앞부분부터.
pub fn hold_from(text: &str, tools: &[KnownTool]) -> usize {
    let lead = text.len() - text.trim_start().len();
    let head = &text[lead..];
    if head.starts_with('{') || head.starts_with("```json") || (!head.is_empty() && "```json".starts_with(head)) {
        return 0;
    }
    // 도구 이름으로 시작(이름 줄 꼴): 첫 낱말이 도구 이름이거나 그 앞부분
    let first_word: &str = head.split(|c: char| c.is_whitespace()).next().unwrap_or("");
    let word_done = head.len() > first_word.len();
    if !first_word.is_empty()
        && tools.iter().any(|t| if word_done { t.name == first_word } else { t.name.starts_with(first_word) })
    {
        return 0;
    }
    let mut at = text.len();
    for m in [TAG_OPEN, XML_OPEN, "\n{"] {
        if let Some(i) = text.find(m) {
            at = at.min(if m == "\n{" { i + 1 } else { i });
        }
    }
    if at < text.len() {
        return at;
    }
    // 끝에 걸친 표시 앞부분(`<`, `<func` …)
    if let Some(i) = text.rfind('<') {
        let tail = &text[i..];
        if TAG_OPEN.starts_with(tail) || XML_OPEN.starts_with(tail) {
            return i;
        }
    }
    text.len()
}

/// 글에서 도구 호출을 찾는다. 찾으면 (남길 앞 글, 호출들).
pub fn parse(text: &str, tools: &[KnownTool]) -> Option<(String, Vec<TextCall>)> {
    if tools.is_empty() {
        return None;
    }
    if let Some(r) = parse_xml(text, tools) {
        return Some(r);
    }
    if let Some(calls) = parse_json(text, tools) {
        return Some((String::new(), calls));
    }
    if let Some(r) = parse_trailing_json(text, tools) {
        return Some(r);
    }
    parse_name_lines(text, tools).map(|calls| (String::new(), calls))
}

/// `<function=이름>` … `</function>` 꼴(앞 `<tool_call>`·뒤 `</tool_call>`는 있어도 없어도 된다).
fn parse_xml(text: &str, tools: &[KnownTool]) -> Option<(String, Vec<TextCall>)> {
    let first = text.find(XML_OPEN)?;
    let mut prefix = &text[..first];
    if let Some(stripped) = prefix.trim_end().strip_suffix(TAG_OPEN) {
        prefix = stripped;
    }
    let mut rest = &text[first..];
    let mut calls = Vec::new();
    loop {
        rest = rest.trim_start();
        rest = rest.strip_prefix(TAG_OPEN).unwrap_or(rest).trim_start();
        let Some(after) = rest.strip_prefix(XML_OPEN) else { break };
        let close = after.find('>')?;
        let name = after[..close].trim();
        known(tools, name)?;
        let body_and_rest = &after[close + 1..];
        let end = body_and_rest.find("</function>")?;
        let input = xml_parameters(&body_and_rest[..end])?;
        calls.push(TextCall { name: name.to_string(), input });
        rest = body_and_rest[end + "</function>".len()..].trim_start();
        rest = rest.strip_prefix(TAG_CLOSE).unwrap_or(rest);
    }
    // 뒤에 다른 글이 있으면 호출로 보지 않는다(설명 속 예시일 수 있다).
    (!calls.is_empty() && rest.trim().is_empty()).then(|| (prefix.trim_end().to_string(), calls))
}

/// `<parameter=키>값</parameter>` 들 → JSON 객체. 값이 JSON 이면 그 값, 아니면 글.
fn xml_parameters(body: &str) -> Option<Value> {
    let mut map = Map::new();
    let mut rest = body;
    while let Some(i) = rest.find("<parameter=") {
        let after = &rest[i + "<parameter=".len()..];
        let close = after.find('>')?;
        let key = after[..close].trim().to_string();
        let value_and_rest = &after[close + 1..];
        let end = value_and_rest.find("</parameter>")?;
        let raw = value_and_rest[..end].trim();
        let value = match serde_json::from_str::<Value>(raw) {
            Ok(v @ (Value::Object(_) | Value::Array(_) | Value::Number(_) | Value::Bool(_))) => v,
            _ => Value::String(raw.to_string()),
        };
        map.insert(key, value);
        rest = &value_and_rest[end + "</parameter>".len()..];
    }
    Some(Value::Object(map))
}

/// 글 전체가 `{"name": …, "arguments": {…}}` 객체(들)일 때만.
fn parse_json(text: &str, tools: &[KnownTool]) -> Option<Vec<TextCall>> {
    let mut body = text.trim();
    if let Some(inner) = body.strip_prefix("```json").or_else(|| body.strip_prefix("```")) {
        body = inner.trim().strip_suffix("```")?.trim();
    }
    // 끝에 붙은 따옴표 같은 찌꺼기(Qwen2.5-Coder 에서 본 `…}}\n"`)는 벗긴다.
    let body = body.trim_matches(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`'));
    let cleaned = body.replace(TAG_OPEN, "\n").replace(TAG_CLOSE, "\n");
    let mut calls = Vec::new();
    for v in serde_json::Deserializer::from_str(&cleaned).into_iter::<Value>() {
        let v = v.ok()?;
        let name = v.get("name").and_then(Value::as_str)?;
        known(tools, name)?;
        let input = match v.get("arguments").or_else(|| v.get("parameters")) {
            None | Some(Value::Null) => Value::Object(Map::new()),
            Some(Value::String(s)) => serde_json::from_str::<Value>(s).ok().filter(Value::is_object)?,
            Some(o @ Value::Object(_)) => o.clone(),
            Some(_) => return None,
        };
        calls.push(TextCall { name: name.to_string(), input });
    }
    (!calls.is_empty()).then_some(calls)
}

/// 설명 글 뒤 끝 줄들이 JSON 호출뿐일 때: `먼저 구조를 봅니다.\n{"name": "describe_table", …}`.
/// 설명 글에 코드 울타리가 있으면(SQL 답 등) 보지 않는다.
fn parse_trailing_json(text: &str, tools: &[KnownTool]) -> Option<(String, Vec<TextCall>)> {
    let start = text.find("\n{")? + 1;
    let (prefix, tail) = text.split_at(start);
    if prefix.contains("```") || prefix.trim().is_empty() {
        return None;
    }
    let calls = parse_json(tail, tools)?;
    Some((prefix.trim_end().to_string(), calls))
}

/// 글 전체가 `도구이름 인자…` 줄뿐일 때. 인자: `키=값` 또는 이름(→ 위치 인자, 이름마다 호출 하나).
fn parse_name_lines(text: &str, tools: &[KnownTool]) -> Option<Vec<TextCall>> {
    let body = text.trim().trim_start_matches("```").trim_end_matches("```").trim();
    if body.is_empty() || body.lines().count() > 12 {
        return None;
    }
    // 이름은 ASCII 식별자 꼴만(문장 낱말·마침표로 끝나는 낱말은 아니다)
    let ident = |s: &str| {
        !s.is_empty() && !s.ends_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '%' | '*' | '-' | '"'))
    };
    let mut calls = Vec::new();
    for line in body.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let mut words = line.split_whitespace();
        let tool = known(tools, words.next()?)?;
        let mut named = Map::new();
        let mut positional = Vec::new();
        for w in words {
            if let Some((k, v)) = w.split_once('=') {
                if !ident(k) || !ident(v) {
                    return None;
                }
                named.insert(k.to_string(), Value::String(v.trim_matches('"').to_string()));
            } else if ident(w) {
                positional.push(w.trim_matches('"').to_string());
            } else {
                return None;
            }
        }
        if positional.is_empty() {
            calls.push(TextCall { name: tool.name.clone(), input: Value::Object(named) });
            continue;
        }
        let key = tool.positional.as_ref()?;
        for p in positional {
            let mut input = named.clone();
            input.insert(key.clone(), Value::String(p));
            calls.push(TextCall { name: tool.name.clone(), input: Value::Object(input) });
        }
    }
    (!calls.is_empty()).then_some(calls)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tools() -> Vec<KnownTool> {
        let spec = |name: &str, key: &str| crate::types::ToolSpec {
            name: name.into(),
            description: "d".into(),
            input_schema: json!({ "type": "object", "properties": { key: { "type": "string" } }, "additionalProperties": false }),
        };
        [spec("list_tables", "pattern"), spec("describe_table", "table")].iter().map(KnownTool::from_spec).collect()
    }

    #[test]
    fn known_tool_positional_from_schema() {
        let t = tools();
        assert_eq!(t[0], KnownTool { name: "list_tables".into(), positional: Some("pattern".into()) });
        assert_eq!(t[1], KnownTool { name: "describe_table".into(), positional: Some("table".into()) });
    }

    #[test]
    fn qwen25_bare_json_lines() {
        let t = "{\"name\": \"describe_table\", \"arguments\": {\"table\": \"orders\"}}\n{\"name\": \"describe_table\", \"arguments\": {\"table\": \"customers\"}}";
        let (prefix, calls) = parse(t, &tools()).unwrap();
        assert!(prefix.is_empty());
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[1].input, json!({"table": "customers"}));
        // 태그·울타리·문자열 인자
        let t = "<tool_call>\n{\"name\": \"list_tables\", \"arguments\": \"{}\"}\n</tool_call>";
        assert_eq!(parse(t, &tools()).unwrap().1[0].input, json!({}));
        let t = "\n{\"name\": \"describe_table\", \"arguments\": {\"table\":\"returns\"}}\n\"";
        assert_eq!(parse(t, &tools()).unwrap().1[0].input, json!({"table": "returns"}), "끝 따옴표 찌꺼기");
        let t = "```json\n{\"name\": \"list_tables\", \"arguments\": {\"pattern\": \"ord\"}}\n```";
        assert_eq!(parse(t, &tools()).unwrap().1[0].input, json!({"pattern": "ord"}));
    }

    #[test]
    fn qwen25_json_after_explanation() {
        let t = "먼저 wishlists 테이블의 구조를 확인해보겠습니다.\n{\"name\": \"describe_table\", \"arguments\": {\"table\": \"wishlists\"}}";
        let (prefix, calls) = parse(t, &tools()).unwrap();
        assert_eq!(prefix, "먼저 wishlists 테이블의 구조를 확인해보겠습니다.");
        assert_eq!(calls[0].input, json!({"table": "wishlists"}));
        // 설명 글에 SQL 코드가 있거나 JSON 뒤에 글이 이어지면 호출이 아니다.
        assert!(parse("```sql\nSELECT 1\n```\n{\"name\": \"list_tables\", \"arguments\": {}}", &tools()).is_none());
        assert!(parse("이렇게 부릅니다.\n{\"name\": \"list_tables\", \"arguments\": {}}\n그러면 목록이 나옵니다.", &tools()).is_none());
    }

    #[test]
    fn qwen25_name_lines() {
        let (prefix, calls) = parse("describe_table v_customer_summary", &tools()).unwrap();
        assert!(prefix.is_empty());
        assert_eq!(calls, vec![TextCall { name: "describe_table".into(), input: json!({"table": "v_customer_summary"}) }]);
        let calls = parse("list_tables pattern=v_customer_summary", &tools()).unwrap().1;
        assert_eq!(calls[0].input, json!({"pattern": "v_customer_summary"}));
        let calls = parse("describe_table categories\ndescribe_table order_items\ndescribe_table products", &tools()).unwrap().1;
        assert_eq!(calls.len(), 3);
        let calls = parse("list_tables", &tools()).unwrap().1;
        assert_eq!(calls[0].input, json!({}));
        let calls = parse("describe_table a b", &tools()).unwrap().1;
        assert_eq!(calls.len(), 2, "이름마다 호출 하나");
        // 문장은 호출이 아니다
        assert!(parse("describe_table 로 orders 를 보세요.", &tools()).is_none());
        assert!(parse("list_tables returns all tables.\nThen I will write SQL.", &tools()).is_none());
        assert!(parse("orders 테이블을 봅니다", &tools()).is_none());
        // 위치 인자를 모르는 도구면 되살리지 않는다
        assert!(parse("describe_table orders", &["describe_table".into()]).is_none());
    }

    #[test]
    fn qwen3_xml_without_opening_tag() {
        let t = "<function=list_tables>\n</function>\n</tool_call>";
        let (prefix, calls) = parse(t, &tools()).unwrap();
        assert!(prefix.is_empty());
        assert_eq!(calls, vec![TextCall { name: "list_tables".into(), input: json!({}) }]);
        let t = "먼저 테이블을 봅니다.\n<tool_call>\n<function=describe_table>\n<parameter=table>\nreturns\n</parameter>\n</function>\n</tool_call>";
        let (prefix, calls) = parse(t, &tools()).unwrap();
        assert_eq!(prefix, "먼저 테이블을 봅니다.");
        assert_eq!(calls[0].input, json!({"table": "returns"}));
    }

    #[test]
    fn ordinary_text_is_not_a_call() {
        // 모르는 도구, 설명 속 JSON 예시, 뒤에 글이 있는 XML, 보통 SQL 답
        assert!(parse("{\"name\": \"drop_db\", \"arguments\": {}}", &tools()).is_none());
        assert!(parse("예시: {\"name\": \"list_tables\", \"arguments\": {}} 처럼 부릅니다.", &tools()).is_none());
        assert!(parse("<function=list_tables></function> 이렇게 쓰면 됩니다.", &tools()).is_none());
        assert!(parse("```sql\nSELECT 1;\n```", &tools()).is_none());
        assert!(parse("{\"a\": 1}", &tools()).is_none());
        assert!(parse("{\"name\": \"list_tables\"}", &[]).is_none(), "도구를 보내지 않았으면 보지 않는다");
        assert!(parse("주문 테이블은 orders 입니다.\n{\"a\": 1}", &tools()).is_none());
    }

    #[test]
    fn hold_points() {
        let t = tools();
        assert_eq!(hold_from("SELECT 1", &t), 8);
        assert_eq!(hold_from("  {\"name\"", &t), 0);
        assert_eq!(hold_from("``", &t), 0);
        assert_eq!(hold_from("```sql\nSELECT", &t), 13);
        assert_eq!(hold_from("먼저 봅니다.\n<function=list", &t), "먼저 봅니다.\n".len());
        assert_eq!(hold_from("봅니다 <fun", &t), "봅니다 ".len());
        assert_eq!(hold_from("a < b", &t), 5);
        assert_eq!(hold_from("x <tool_call>", &t), 2);
        assert_eq!(hold_from("먼저 봅니다.\n{\"name\"", &t), "먼저 봅니다.\n".len());
        assert_eq!(hold_from("describe_t", &t), 0, "도구 이름 앞부분");
        assert_eq!(hold_from("describe_table orders", &t), 0);
        assert_eq!(hold_from("desk 위에", &t), "desk 위에".len());
        assert_eq!(hold_from("list", &t), 0);
        assert_eq!(hold_from("listing", &t), "listing".len());
    }
}

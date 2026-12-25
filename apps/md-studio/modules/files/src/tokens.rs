//! 서식·조각의 토큰 채우기 — 원본 `LumiMD.Templates.MdExpandTokens`·`MdAuthorName`·`MdUserInfo`.
//!
//! - 한국어 토큰과 영어 별칭이 같은 일을 한다(`{{날짜}}` = `{{date}}` …). 사용자가 고친 서식이 어느 쪽을 써도 동작한다.
//! - `{{커서}}`/`{{cursor}}` 는 지우기 **전에** 자리를 센다(지운 뒤에는 찾을 수 없다). 그 자리에 `cursor_text`(앞뒤 공백 뺌)를 넣는다.
//! - 작성자는 설정의 이름, 비었으면 OS 계정 이름(`USERNAME`/`USER`).
//! - **사용자 정의 토큰**(2026-11-20): 기본 토큰([`BUILTIN`]) 밖의 `{{이름}}` — 이름 규칙은 [`is_custom_name`]. 울타리 코드 블록과
//!   줄 안 인라인 코드 안은 토큰으로 보지 않는다(Handlebars·Jinja 예제를 건드리지 않게). 값은 [`fill`]의 `values` 로 받고, 값이 없는
//!   토큰은 글 그대로 남긴다. 기본 토큰 이름(대소문자를 가리지 않은 영어 이름 포함)은 사용자 정의 토큰이 될 수 없다 — `values` 로
//!   작성자·이메일 같은 값을 넣을 수 없다(AI 경로에서 사용자 정보 공유 설정을 우회하지 않게, docs/93).
//! - **반복·조건**(2026-11-20, docs/101): Handlebars 부분집합 `{{#each 이름}}…{{/each}}`·`{{#if 이름}}…{{else}}…{{/if}}`·
//!   `{{#unless 이름}}…{{/unless}}` — 규칙은 [`blocks`] 모듈. 값을 묻는 길([`fill`]·[`fill_strict`] — 값 입력 창·MCP·플러그인)에서만
//!   해석하고, 묻지 않는 길([`expand`]·[`expand_withheld`] — 자동 완성 …)은 블록 태그를 글 그대로 둔다.
//! - 채우기는 **한 번 훑기**다: 넣은 값(사용자 정보·사용자 정의 값)은 다시 훑지 않는다 — 값 안의 `{{작성자}}`·`{{#each}}` 는 글 그대로 남는다.

use std::collections::BTreeMap;
use std::ops::Range;

use chrono::{Datelike, NaiveDateTime};

mod blocks;
#[cfg(test)]
mod tests_blocks;

pub use blocks::{Block, BlockIssue, BlockKind, IssueKind, Prompt, blocks, prompts, rows_from_lines};

/// 설정 「사용자」 칸(서식 토큰 `{{작성자}}`·`{{소속}}`·`{{이메일}}`, MCP `get_user_info`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserInfo {
    pub name: String,
    pub org: String,
    pub email: String,
}

impl UserInfo {
    /// 문서에 적을 작성자 이름 — 이름, 비었으면 OS 계정.
    pub fn author(&self) -> String {
        let n = self.name.trim();
        if !n.is_empty() {
            return n.to_string();
        }
        std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default()
    }

    /// 서명 한 줄: 이름·소속·이메일 가운데 있는 것만 ` · ` 로 잇는다.
    pub fn signature(&self) -> String {
        [self.author(), self.org.trim().to_string(), self.email.trim().to_string()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// 채운 결과.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expanded {
    pub text: String,
    /// 커서 토큰이 있던 자리(바이트, 넣은 `cursor_text` 의 끝). 토큰이 없으면 `None`(넣은 글 끝에 둔다).
    pub caret: Option<usize>,
    /// 커서 토큰이 있던 줄(0부터, 원본 `ACaretLine`). 토큰이 없으면 0.
    pub caret_line: usize,
    /// 짝이 맞지 않는 블록 태그 등(그 태그는 글 그대로 남았다). [`fill`] 만 채운다 — 사람 길은 알리고, [`fill_strict`] 는 거절한다.
    pub issues: Vec<BlockIssue>,
}

/// 블록을 펼치다 실패.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FillError {
    /// 결과가 [`MAX_RESULT_BYTES`] 를 넘음.
    TooLarge,
    /// 짝이 맞지 않는 블록 태그 등([`fill_strict`] 만).
    Issues(Vec<BlockIssue>),
}

impl std::fmt::Display for FillError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FillError::TooLarge => write!(f, "the result is larger than {} MB (fewer list items or shorter values)", MAX_RESULT_BYTES / 1024 / 1024),
            FillError::Issues(v) => write!(f, "{}", v.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")),
        }
    }
}

const WEEKDAYS_KO: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];
const WEEKDAYS_EN: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// 기본 토큰 이름(한국어·영어). 이 이름들(영어는 대소문자를 가리지 않고)은 사용자 정의 토큰이 될 수 없다.
pub const BUILTIN: [&str; 16] =
    ["날짜", "date", "시각", "time", "년", "year", "요일", "weekday", "작성자", "author", "소속", "org", "이메일", "email", "커서", "cursor"];

/// 사용자 정의 토큰 이름의 최대 글자 수.
pub const MAX_NAME_CHARS: usize = 40;

/// 반복 값(목록) 한 항목: 글(`{{this}}`) 또는 필드 → 글(`{{이름}}`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Text(String),
    Fields(BTreeMap<String, String>),
}

/// 사용자 정의 토큰 값 하나: 글, 또는 반복 블록(`{{#each}}`)이 도는 목록.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(String),
    List(Vec<Item>),
}

impl Value {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            Value::List(_) => None,
        }
    }

    /// 조건(`{{#if}}`)에서 참인가: 글은 앞뒤 공백을 뺀 것이 비지 않음, 목록은 항목이 있음.
    pub fn truthy(&self) -> bool {
        match self {
            Value::Text(s) => !s.trim().is_empty(),
            Value::List(v) => !v.is_empty(),
        }
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Text(s)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Text(s.to_string())
    }
}

/// 사용자 정의 토큰 값(이름 → 값).
pub type Values = BTreeMap<String, Value>;

/// 기본 토큰 이름인가(영어 이름은 대소문자를 가리지 않는다 — `{{Author}}` 도 기본 이름으로 본다).
pub fn is_builtin(name: &str) -> bool {
    BUILTIN.iter().any(|b| b.eq_ignore_ascii_case(name))
}

/// 사용자 정의 토큰 이름 규칙: 1~[`MAX_NAME_CHARS`]자, 첫 글자는 문자(한글·영문 …), 나머지는 문자·숫자·`_`·`-`·공백(앞뒤 공백·
/// 두 칸 공백은 안 됨), 기본 토큰 이름이 아님. 그래서 `{{ name }}`(앞뒤 공백)·`{{1}}`·`{{a.b}}`·`{{#if x}}` 는 토큰이 아니다.
pub fn is_custom_name(name: &str) -> bool {
    let count = name.chars().count();
    if count == 0 || count > MAX_NAME_CHARS || is_builtin(name) || name.ends_with(' ') || name.contains("  ") {
        return false;
    }
    let mut chars = name.chars();
    chars.next().is_some_and(char::is_alphabetic) && chars.all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
}

/// 글 안의 `{{…}}` 하나.
struct Hit<'a> {
    range: Range<usize>,
    name: &'a str,
    /// 울타리 코드 블록·인라인 코드 안인가.
    in_code: bool,
}

/// 줄 안 인라인 코드 범위(줄 기준 바이트): 백틱 n 개로 연 것을 같은 줄의 백틱 n 개가 닫는다(닫히지 않으면 코드가 아니다).
fn inline_code(line: &str) -> Vec<Range<usize>> {
    let b = line.as_bytes();
    let run_at = |i: usize| b[i..].iter().take_while(|&&c| c == b'`').count();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let n = run_at(i);
        let mut j = i + n;
        let mut closed = None;
        while j < b.len() {
            if b[j] == b'`' {
                let m = run_at(j);
                if m == n {
                    closed = Some(j + m);
                    break;
                }
                j += m;
            } else {
                j += 1;
            }
        }
        match closed {
            Some(end) => {
                out.push(i..end);
                i = end;
            }
            None => i += n,
        }
    }
    out
}

/// 울타리 여는 줄이면 (글자, 길이).
fn fence_open(line: &str) -> Option<(u8, usize)> {
    let t = line.trim_start_matches(' ');
    if line.len() - t.len() > 3 {
        return None;
    }
    let c = *t.as_bytes().first()?;
    if c != b'`' && c != b'~' {
        return None;
    }
    let n = t.bytes().take_while(|&x| x == c).count();
    // 백틱 울타리의 정보 글에는 백틱이 없어야 한다(CommonMark) — 아니면 인라인 코드
    (n >= 3 && !(c == b'`' && t[n..].contains('`'))).then_some((c, n))
}

fn fence_closes(line: &str, (c, n): (u8, usize)) -> bool {
    let t = line.trim_start_matches(' ');
    line.len() - t.len() <= 3 && t.bytes().take_while(|&x| x == c).count() >= n && t.trim_start_matches(c as char).trim().is_empty()
}

/// `{{…}}` 들을 차례대로(안에 `{`·`}`·줄바꿈이 없는 것만). 코드 안인지 함께 적는다.
fn scan(text: &str) -> Vec<Hit<'_>> {
    let mut out = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches('\n');
        let code_line = if let Some(f) = fence {
            if fence_closes(body, f) {
                fence = None;
            }
            true
        } else if let Some(f) = fence_open(body) {
            fence = Some(f);
            true
        } else {
            false
        };
        if body.contains("{{") {
            let spans = if code_line { Vec::new() } else { inline_code(body) };
            let mut from = 0;
            while let Some(i) = body[from..].find("{{").map(|i| from + i) {
                let inner_from = i + 2;
                let Some(close) = body[inner_from..].find("}}").map(|c| inner_from + c) else { break };
                let name = &body[inner_from..close];
                if name.contains(['{', '}']) {
                    from = i + 1;
                    continue;
                }
                let in_code = code_line || spans.iter().any(|s| s.start <= i && close + 2 <= s.end);
                out.push(Hit { range: start + i..start + close + 2, name, in_code });
                from = close + 2;
            }
        }
        start += line.len();
    }
    out
}

/// 코드 밖이고 앞뒤가 `{`·`}` 가 아닌 자리인가(`{{{x}}}` 는 아니다) — 사용자 정의 토큰·블록 태그가 될 수 있는 자리.
fn free_hit(text: &str, h: &Hit<'_>) -> bool {
    !h.in_code && !text[..h.range.start].ends_with('{') && !text[h.range.end..].starts_with('}')
}

/// 사용자 정의 토큰으로 쓸 수 있는 자리인가: 이름 규칙 + [`free_hit`].
fn custom_hit(text: &str, h: &Hit<'_>) -> bool {
    is_custom_name(h.name) && free_hit(text, h)
}

/// 글에 든 사용자 정의 토큰 이름들(처음 나온 차례, 겹치지 않게). 코드 블록·인라인 코드 안은 뺀다. 반복 블록(`{{#each}}`) 안의 항목
/// 필드는 여기 없고 [`blocks`] 의 `fields` 에 있다(블록 밖에서도 쓴 이름은 여기에도 있다).
pub fn custom_tokens(text: &str) -> Vec<String> {
    blocks::analyze(&text.replace("\r\n", "\n")).plain
}

/// `values` 한 값(목록이면 항목 글 하나)의 최대 글자 수.
pub const MAX_VALUE_CHARS: usize = 10_000;
/// `values` 열쇠 수 한도(목록 항목 하나의 필드 수도 같다).
pub const MAX_VALUES: usize = 100;
/// 목록 값 하나의 항목 수 한도.
pub const MAX_ITEMS: usize = 500;
/// `values` 전체(목록 안 글자 포함) 글자 수 한도.
pub const MAX_TOTAL_CHARS: usize = 200_000;
/// 블록을 펼친 결과 글 한도(바이트).
pub const MAX_RESULT_BYTES: usize = 1024 * 1024;

/// 글 잎 하나: 글, 또는 AI 편의로 숫자·참/거짓을 글로 바꾼다.
fn leaf(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.replace("\r\n", "\n")),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn name_check(k: &str, list_hint: &str) -> Result<(), String> {
    if is_builtin(k.trim()) {
        return Err(format!(
            "'{k}' is a built-in token: values can fill only custom tokens (date, time and the user's name, organization and e-mail come from MDStudio and its settings)"
        ));
    }
    if !is_custom_name(k) {
        return Err(format!("'{k}' is not a custom token name (see the tokens list in {list_hint})"));
    }
    Ok(())
}

/// 바깥(MCP `new_from_template`·`insert_snippet`, 플러그인 `template.new`·`snippet.insert`·`template.expand`)이 넘긴 `values`
/// 를 검사해 읽는다 — 두 길이 같은 규칙을 쓴다. 없음·`null` 은 빈 값. 값의 꼴: 글(숫자·참/거짓은 글로 바꿈), 글 목록, 글 잎만
/// 가진 객체 목록(`{{#each}}` 의 항목 — 중첩 1단계). 거절: 객체가 아님·열쇠가 [`MAX_VALUES`] 개 넘음·기본 토큰 이름(열쇠와 항목
/// 필드 모두 — 작성자·이메일 … 사용자 정보 공유 설정을 우회하지 못하게, docs/93)·이름 규칙 밖·꼴 밖의 값·[`MAX_VALUE_CHARS`] 자
/// 넘는 글·[`MAX_ITEMS`] 개 넘는 목록·전체 [`MAX_TOTAL_CHARS`] 자 넘음. `list_hint` 는 오류 문구에 적을 「토큰 목록을 보는 곳」.
pub fn parse_values(v: Option<&serde_json::Value>, list_hint: &str) -> Result<Values, String> {
    let Some(v) = v.filter(|v| !v.is_null()) else { return Ok(Values::new()) };
    let obj = v.as_object().ok_or("values must be an object of custom token name → text or list")?;
    if obj.len() > MAX_VALUES {
        return Err(format!("values has {} entries; at most {MAX_VALUES}", obj.len()));
    }
    let mut out = Values::new();
    let mut total = 0usize;
    let mut count = |k: &str, s: &str| -> Result<(), String> {
        let n = s.chars().count();
        if n > MAX_VALUE_CHARS {
            return Err(format!("the value of '{k}' is longer than {MAX_VALUE_CHARS} characters"));
        }
        total += n;
        if total > MAX_TOTAL_CHARS {
            return Err(format!("values are longer than {MAX_TOTAL_CHARS} characters in all"));
        }
        Ok(())
    };
    for (k, v) in obj {
        name_check(k, list_hint)?;
        if v.is_null() {
            continue;
        }
        if let Some(text) = leaf(v) {
            count(k, &text)?;
            out.insert(k.clone(), Value::Text(text));
            continue;
        }
        let shape = || format!("the value of '{k}' must be text, a list of texts or a list of objects whose values are texts");
        let arr = v.as_array().ok_or_else(shape)?;
        if arr.len() > MAX_ITEMS {
            return Err(format!("the list '{k}' has {} items; at most {MAX_ITEMS}", arr.len()));
        }
        let mut items = Vec::with_capacity(arr.len());
        for (i, it) in arr.iter().enumerate() {
            if let Some(text) = leaf(it) {
                count(k, &text)?;
                items.push(Item::Text(text));
                continue;
            }
            let fields = it.as_object().ok_or_else(shape)?;
            if fields.len() > MAX_VALUES {
                return Err(format!("'{k}[{i}]' has {} fields; at most {MAX_VALUES}", fields.len()));
            }
            let mut m = BTreeMap::new();
            for (f, fv) in fields {
                name_check(f, list_hint).map_err(|e| format!("'{k}[{i}]': {e}"))?;
                if fv.is_null() {
                    continue;
                }
                let text = leaf(fv).ok_or_else(|| format!("the field '{f}' of '{k}[{i}]' must be text (lists cannot nest)"))?;
                count(k, &text)?;
                m.insert(f.clone(), text);
            }
            items.push(Item::Fields(m));
        }
        out.insert(k.clone(), Value::List(items));
    }
    Ok(out)
}

/// 결과에 싣는 토큰 쓰임: 채운 것·값이 없어 남은 것·글에 없는 열쇠(`{filled, unfilled, unknown}`). 글에 반복 블록이 있으면
/// `repeats`(반복 블록 이름 → 반복 수)를 더한다. 이름에는 블록 이름(`{{#each 품목}}`·`{{#if 비고}}` 의 `품목`·`비고`)도 든다.
pub fn token_report(text: &str, values: &Values) -> serde_json::Value {
    let a = blocks::analyze(&text.replace("\r\n", "\n"));
    let mut names: Vec<&String> = a.plain.iter().collect();
    for b in &a.blocks {
        if !names.contains(&&b.name) {
            names.push(&b.name);
        }
    }
    let filled: Vec<&String> = names.iter().copied().filter(|n| values.contains_key(*n)).collect();
    let left: Vec<&String> = names.iter().copied().filter(|n| !values.contains_key(*n)).collect();
    let unknown: Vec<&String> = values.keys().filter(|k| !names.contains(k)).collect();
    let mut r = serde_json::json!({ "filled": filled, "unfilled": left, "unknown": unknown });
    let each: Vec<&Block> = a.blocks.iter().filter(|b| b.kind == BlockKind::Each).collect();
    if !each.is_empty() {
        let repeats: serde_json::Map<String, serde_json::Value> = each
            .iter()
            .map(|b| {
                let n = match values.get(&b.name) {
                    Some(Value::List(v)) => v.len(),
                    Some(Value::Text(s)) if !s.trim().is_empty() => 1,
                    _ => 0,
                };
                (b.name.clone(), n.into())
            })
            .collect();
        r["repeats"] = serde_json::Value::Object(repeats);
    }
    r
}

/// 블록 정보를 JSON 으로(`list_library`·`template.list` 의 `blocks`): `[{name, kind: "each"|"if", fields?}]`.
pub fn blocks_json(text: &str) -> serde_json::Value {
    blocks(text)
        .into_iter()
        .map(|b| match b.kind {
            BlockKind::Each => serde_json::json!({ "name": b.name, "kind": "each", "fields": b.fields }),
            _ => serde_json::json!({ "name": b.name, "kind": "if" }),
        })
        .collect()
}

/// 토큰을 채운다. `lang` 은 요일 이름 언어(`en` 이 아니면 한국어). 묻지 않는 길이라 블록 태그는 글 그대로 둔다.
pub fn expand(text: &str, cursor_text: &str, now: NaiveDateTime, user: &UserInfo, lang: &str) -> Expanded {
    plain(text, cursor_text, now, Some(user), lang)
}

/// 사용자 정보 토큰(`{{작성자}}`·`{{소속}}`·`{{이메일}}`과 영어 별칭)을 **빈 값**으로 채운다 — 날짜·커서는 [`expand`] 와 같다.
/// AI(MCP·에이전트)가 부른 조각·서식 펼치기에서 「AI 앱에 사용자 정보 제공」이 꺼져 있을 때 쓴다: 채운 글이 문서에 들어가면
/// AI 가 문서 읽기 도구로 그것을 얻는다(docs/93). 작성자의 OS 계정 이름 폴백([`UserInfo::author`])도 넣지 않는다.
pub fn expand_withheld(text: &str, cursor_text: &str, now: NaiveDateTime, lang: &str) -> Expanded {
    plain(text, cursor_text, now, None, lang)
}

fn plain(text: &str, cursor_text: &str, now: NaiveDateTime, user: Option<&UserInfo>, lang: &str) -> Expanded {
    run(text, cursor_text, now, user, lang, &Values::new(), false).expect("plain fill has no limit")
}

/// 기본 토큰 + 사용자 정의 토큰(`values`) + 블록(반복·조건)을 한 번 훑어 채운다 — 값을 묻는 길(값 입력 창·MCP·플러그인).
/// `user` 가 `None` 이면 사용자 정보 토큰은 빈 값([`expand_withheld`]). `values` 에 없는 사용자 정의 토큰, 기본 토큰 이름인 열쇠,
/// 코드 안 토큰은 그대로 둔다. 기본 토큰은 예전처럼 코드 안에서도 채운다. 짝이 맞지 않는 블록 태그는 글 그대로 두고
/// [`Expanded::issues`] 에 적는다. 결과가 [`MAX_RESULT_BYTES`] 를 넘으면 [`FillError::TooLarge`].
pub fn fill(text: &str, cursor_text: &str, now: NaiveDateTime, user: Option<&UserInfo>, lang: &str, values: &Values) -> Result<Expanded, FillError> {
    run(text, cursor_text, now, user, lang, values, true)
}

/// [`fill`] 과 같되 짝이 맞지 않는 블록 태그 등이 있으면 [`FillError::Issues`] 로 거절한다(MCP·플러그인 — 줄 번호를 알려 고치게).
pub fn fill_strict(text: &str, cursor_text: &str, now: NaiveDateTime, user: Option<&UserInfo>, lang: &str, values: &Values) -> Result<Expanded, FillError> {
    let e = fill(text, cursor_text, now, user, lang, values)?;
    if e.issues.is_empty() { Ok(e) } else { Err(FillError::Issues(e.issues)) }
}

/// 기본 토큰 값(한 번 채우기 동안).
struct Builtins {
    date: String,
    time: String,
    year: String,
    weekday: &'static str,
    author: String,
    org: String,
    email: String,
    cursor: String,
}

impl Builtins {
    /// 기본 토큰이면 그 값(이름은 정확히 — `{{Author}}` 는 채우지 않는다, 예전 규칙).
    fn get(&self, name: &str) -> Option<&str> {
        Some(match name {
            "날짜" | "date" => &self.date,
            "시각" | "time" => &self.time,
            "년" | "year" => &self.year,
            "요일" | "weekday" => self.weekday,
            "작성자" | "author" => &self.author,
            "소속" | "org" => &self.org,
            "이메일" | "email" => &self.email,
            "커서" | "cursor" => &self.cursor,
            _ => return None,
        })
    }
}

fn run(text: &str, cursor_text: &str, now: NaiveDateTime, user: Option<&UserInfo>, lang: &str, values: &Values, with_blocks: bool) -> Result<Expanded, FillError> {
    let wd = now.weekday().num_days_from_sunday() as usize;
    let (author, org, email) = match user {
        Some(u) => (u.author(), u.org.trim().to_string(), u.email.trim().to_string()),
        None => Default::default(),
    };
    let builtin = Builtins {
        date: now.format("%Y-%m-%d").to_string(),
        time: now.format("%H:%M").to_string(),
        year: now.format("%Y").to_string(),
        weekday: if lang.eq_ignore_ascii_case("en") { WEEKDAYS_EN[wd] } else { WEEKDAYS_KO[wd] },
        author,
        org,
        email,
        cursor: cursor_text.trim().to_string(),
    };
    let text = text.replace("\r\n", "\n");
    let r = blocks::render(&text, &builtin, values, with_blocks)?;
    let caret_line = r.caret.map_or(0, |c| r.text[..c].matches('\n').count());
    Ok(Expanded { text: r.text, caret: r.caret, caret_line, issues: r.issues })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    pub(super) fn now() -> NaiveDateTime {
        // 2026-11-03 은 화요일
        NaiveDate::from_ymd_opt(2026, 11, 3).unwrap().and_hms_opt(9, 5, 0).unwrap()
    }

    fn user() -> UserInfo {
        UserInfo { name: "홍길동".into(), org: "루미".into(), email: "hong@example.com".into() }
    }

    #[test]
    fn expand_fills_tokens_and_aliases() {
        let e = expand("{{날짜}} ({{요일}}) {{시각}} / {{date}} {{weekday}} {{year}} {{년}}", "", now(), &user(), "ko");
        assert_eq!(e.text, "2026-11-03 (화) 09:05 / 2026-11-03 화 2026 2026");
        assert_eq!(e.caret, None);
        let e = expand("{{weekday}}", "", now(), &user(), "en");
        assert_eq!(e.text, "Tue");
        let e = expand("{{작성자}}·{{author}}·{{소속}}·{{org}}·{{이메일}}·{{email}}", "", now(), &user(), "ko");
        assert_eq!(e.text, "홍길동·홍길동·루미·루미·hong@example.com·hong@example.com");
    }

    #[test]
    fn expand_cursor_counts_before_removal() {
        let e = expand("---\ntitle: {{커서}}\nauthor: x\n---", "  제목  ", now(), &user(), "ko");
        assert_eq!(e.text, "---\ntitle: 제목\nauthor: x\n---");
        assert_eq!(e.caret_line, 1);
        assert_eq!(e.caret, Some("---\ntitle: 제목".len()));
        let e = expand("a {{cursor}} b", "", now(), &user(), "en");
        assert_eq!(e.text, "a  b");
        assert_eq!(e.caret, Some(2));
        // 영어 별칭이 앞에 있고 한국어 토큰이 뒤에 있어도 자리가 맞다
        let e = expand("{{cursor}}x{{커서}}", "AB", now(), &user(), "ko");
        assert_eq!(e.text, "ABxAB");
        assert_eq!(e.caret, Some(5));
    }

    /// AI 경로용: 사용자 정보 토큰은 빈 값(OS 계정 이름 폴백도 없음), 날짜·커서는 그대로(docs/93 재점검 1).
    #[test]
    fn withheld_blanks_user_tokens_only() {
        let e = expand_withheld("{{작성자}}|{{author}}|{{소속}}|{{org}}|{{이메일}}|{{email}}|{{date}}|{{커서}}", "x", now(), "ko");
        assert_eq!(e.text, "||||||2026-11-03|x");
        assert_eq!(e.caret, Some(e.text.len()));
    }

    #[test]
    fn custom_name_rules() {
        for ok in ["고객", "고객 이름", "project_name", "v2-값", "Client"] {
            assert!(is_custom_name(ok), "{ok}");
        }
        // 기본 토큰 이름(영어는 대소문자 무시)·앞뒤 공백·두 칸 공백·숫자로 시작·점·`#`·너무 긺
        for bad in ["", "작성자", "author", "Author", "EMAIL", "커서", " 고객", "고객 ", "고 객  이름", "1번", "a.b", "#if x", "x/y", &"가".repeat(41)] {
            assert!(!is_custom_name(bad), "{bad}");
        }
    }

    /// 사용자 정의 토큰: 코드 블록·인라인 코드 안·`{{{x}}}`·규칙 밖 이름은 토큰이 아니다. 차례대로, 겹치지 않게.
    #[test]
    fn custom_tokens_skip_code_and_lookalikes() {
        let t = "# {{제목}}\n고객: {{고객}} / {{제목}} / {{ 공백 }} / {{{삼중}}} / {{a.b}}\n`{{인라인}}` ``{{두 개}}``\n\n```hbs\n{{울타리}}\n```\n~~~~\n{{물결}}\n~~~~\n끝 {{담당 부서}} {{날짜}} {{Author}}\n";
        assert_eq!(custom_tokens(t), ["제목", "고객", "담당 부서"]);
        // 닫히지 않은 울타리는 문서 끝까지 코드
        assert!(custom_tokens("```\n{{x}}\n").is_empty());
        // 닫히지 않은 백틱은 코드가 아니다
        assert_eq!(custom_tokens("`{{x}}"), ["x"]);
        assert_eq!(custom_tokens("a {{x}}\r\nb {{y}}"), ["x", "y"]);
    }

    fn text_values(pairs: &[(&str, &str)]) -> Values {
        pairs.iter().map(|(k, v)| (k.to_string(), Value::from(*v))).collect()
    }

    /// values: 준 것만 바꾸고(없는 토큰은 그대로), 기본 토큰 이름 열쇠는 무시하고, 넣은 값은 다시 훑지 않는다. 커서 자리는 값 길이만큼 옮긴다.
    #[test]
    fn fill_values_keeps_missing_and_protects_builtins() {
        let v = text_values(&[("고객", "ACME {{작성자}}"), ("작성자", "가짜"), ("author", "가짜"), ("코드", "X")]);
        let body = "{{고객}} / {{미정}} / {{작성자}} / {{커서}} / `{{코드}}`\n```\n{{코드}} {{date}}\n```\n";
        let e = fill(body, "", now(), None, "ko", &v).unwrap();
        assert_eq!(e.text, "ACME {{작성자}} / {{미정}} /  /  / `{{코드}}`\n```\n{{코드}} 2026-11-03\n```\n");
        assert_eq!(e.caret, Some("ACME {{작성자}} / {{미정}} /  / ".len()));
        let e = fill(body, "", now(), Some(&user()), "ko", &v).unwrap();
        assert!(e.text.starts_with("ACME {{작성자}} / {{미정}} / 홍길동 / "), "{}", e.text);
        // 값이 여러 줄이면 커서 줄도 따라간다
        let v = text_values(&[("머리", "가\n나")]);
        let e = fill("{{머리}}\n{{cursor}}", "", now(), None, "ko", &v).unwrap();
        assert_eq!((e.text.as_str(), e.caret_line), ("가\n나\n", 2));
    }

    /// 바깥 값 검사(MCP·플러그인 공용): 기본 토큰 이름(대소문자·앞뒤 공백 무시)·규칙 밖 이름·꼴 밖의 값·너무 긴 값·너무 많은 열쇠는 거절.
    #[test]
    fn parse_values_rules() {
        use serde_json::json;
        assert_eq!(parse_values(None, "x").unwrap(), Values::new());
        assert_eq!(parse_values(Some(&json!(null)), "x").unwrap(), Values::new());
        let ok = parse_values(Some(&json!({ "고객": "ACME\r\n2", "담당 부서": "", "수량": 3, "확정": true })), "x").unwrap();
        assert_eq!(ok.get("고객").and_then(Value::as_text), Some("ACME\n2"));
        assert_eq!(ok.get("수량").and_then(Value::as_text), Some("3"), "숫자는 글로");
        assert_eq!(ok.get("확정").and_then(Value::as_text), Some("true"));
        assert_eq!(ok.len(), 4);
        for bad in [json!([1]), json!("s"), json!({ "작성자": "a" }), json!({ " Email ": "a" }), json!({ "a.b": "x" }), json!({ "고객": { "a": "b" } })] {
            assert!(parse_values(Some(&bad), "template.list").is_err(), "{bad}");
        }
        assert!(parse_values(Some(&json!({ "Author": "x" })), "x").unwrap_err().contains("built-in token"));
        assert!(parse_values(Some(&json!({ "a.b": "x" })), "template.list").unwrap_err().contains("template.list"));
        let long = "가".repeat(MAX_VALUE_CHARS + 1);
        assert!(parse_values(Some(&json!({ "긴": long })), "x").is_err());
        let many: serde_json::Map<String, serde_json::Value> = (0..=MAX_VALUES).map(|i| (format!("k{i}"), json!("v"))).collect();
        assert!(parse_values(Some(&serde_json::Value::Object(many)), "x").unwrap_err().contains("at most"));
        let v = text_values(&[("고객", "A"), ("없는", "B")]);
        assert_eq!(token_report("{{고객}} {{제목}}", &v), json!({ "filled": ["고객"], "unfilled": ["제목"], "unknown": ["없는"] }));
    }

    #[test]
    fn author_falls_back_to_os_account() {
        let u = UserInfo::default();
        let os = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
        assert_eq!(u.author(), os);
        let u = UserInfo { name: "  김  ".into(), org: String::new(), email: "k@x".into() };
        assert_eq!(u.signature(), "김 · k@x");
    }
}

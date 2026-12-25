//! 자동 완성(docs/27 9.3). 캐럿 자리를 보고 다음 중 하나를 낸다.
//!
//! | 자리 | 후보 |
//! |---|---|
//! | 주석 `// lumi-disable-next-line ‸` | 린트 규칙 이름 |
//! | `받는쪽.‸` | 받는 쪽 타입의 멤버(레퍼런스·JS 내장). 타입을 모르면 없음 |
//! | 문자열 인자(`[complete.strings]`) | `connectProfile('‸` 프로필 · `connect('profile:‸` · `fs.readText('‸` 파일 · `db.table('‸` 테이블 · `r.get(0, '‸` 열 · `db.select('‸` SQL 자리([`SqlSlot`], 앱이 SQL 완성으로) |
//! | 그 밖의 낱말 | 지역 이름(보이는 선언) · 스크립트 전역 · 스니펫 · JS 전역·키워드 |
//!
//! 바깥 정보(프로필·파일·테이블·열)는 [`Env`]로 받는다(앱이 데이터 소스 모델·워크스페이스 폴더로 답한다).

use std::ops::Range;

use crate::api::{Api, Call, StringSlot};
use crate::builtins;
use crate::infer::{Analysis, MemberView};
use crate::syntax::{self, Region, RegionKind, node_text};

/// 후보 종류(앱이 아이콘·종류 이름을 고른다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Function,
    Method,
    Property,
    /// 스크립트 전역 값(`db`, `fs` …).
    Global,
    Variable,
    Keyword,
    Snippet,
    Profile,
    File,
    Folder,
    Table,
    Column,
    Directive,
    Rule,
}

/// 후보 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub label: String,
    pub kind: ItemKind,
    /// 목록 오른쪽 설명(시그니처·타입).
    pub detail: Option<String>,
    pub insert: String,
    /// 넣은 뒤 캐럿 자리(`insert` 안 바이트). `None`이면 끝.
    pub caret: Option<usize>,
    /// 레퍼런스 항목 번호(호버·설명).
    pub entry: Option<usize>,
    /// 스니펫 문구 키(앱이 이름 뒤 설명을 화면 언어로).
    pub snippet: Option<&'static str>,
}

impl Item {
    fn new(label: impl Into<String>, kind: ItemKind) -> Self {
        let label = label.into();
        Self { insert: label.clone(), label, kind, detail: None, caret: None, entry: None, snippet: None }
    }
}

/// SQL 문자열 자리: 앱이 이 글을 SQL 완성(`lumi_sqlassist::complete`)에 넘기고 범위를 되돌린다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSlot {
    /// 문자열 내용 범위(따옴표 안, 글 전체 기준).
    pub content: Range<usize>,
    /// 템플릿 문자열(백틱)인가: 여러 줄 SQL.
    pub template: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Completions {
    /// 바꿀 범위(입력 중인 낱말).
    pub replace: Range<usize>,
    pub items: Vec<Item>,
    /// SQL 문자열 안이면 그 자리(이때 `items`는 비어 있다).
    pub sql: Option<SqlSlot>,
}

/// 바깥 정보. 모르면 빈 목록.
pub trait Env {
    /// 데이터 소스 프로필 이름.
    fn profiles(&self) -> Vec<String> {
        Vec::new()
    }
    /// 기본 연결(`db`)의 테이블 이름(SQL 에 쓸 이름).
    fn tables(&self) -> Vec<String> {
        Vec::new()
    }
    /// 테이블 열 이름(`SELECT *` 결과 열).
    fn columns(&self, _table: &str) -> Vec<String> {
        Vec::new()
    }
    /// 허가 범위 폴더 안 `dir`(기준 폴더에서의 상대 경로, `/` 구분)의 (이름, 폴더인가). 범위 밖이면 `None`.
    fn files(&self, _dir: &str) -> Option<Vec<(String, bool)>> {
        None
    }
}

/// 아무것도 모르는 바깥.
pub struct NoEnv;
impl Env for NoEnv {}

/// 완성 옵션.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Ctrl+Space(직접 부름): 빈 낱말에도 목록을 낸다.
    pub explicit: bool,
}

/// 문장 자리 스니펫: (이름, 문구 키, 넣을 글 — `$0` = 캐럿).
pub const SNIPPETS: &[(&str, &str, &str)] = &[
    ("select", "jsassist.snippet.select", "const r = db.select('$0')\nr.show()"),
    ("forof", "jsassist.snippet.forof", "for (const row of $0) {\n  \n}"),
    ("each", "jsassist.snippet.each", "db.each('$0', [], (row) => {\n  \n})"),
    ("transaction", "jsassist.snippet.transaction", "db.transaction((tx) => {\n  $0\n})"),
    ("try", "jsassist.snippet.try", "try {\n  $0\n} catch (e) {\n  console.error(e.message)\n}"),
];

/// 쓰는 중인 멤버 자리에 넣는 자리 이름(분석용, 글에는 넣지 않는다).
const PLACEHOLDER: &str = "__lumi_caret__";

/// 오프셋을 글자 경계로.
fn floor(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// 접두어 맞춤 점수(작을수록 앞): 대소문자까지 같은 앞부분 0, 대소문자 무시 앞부분 1, 낱말 안(캐멀 조각) 2, 안에 있음 3.
pub fn match_rank(candidate: &str, prefix: &str) -> Option<u8> {
    if prefix.is_empty() {
        return Some(0);
    }
    if candidate.starts_with(prefix) {
        return Some(0);
    }
    let (c, p) = (candidate.to_lowercase(), prefix.to_lowercase());
    if c.starts_with(&p) {
        return Some(1);
    }
    // 캐멀 조각 앞부분(`ex` → `saveAsExcel`)
    let mut parts = Vec::new();
    for (i, ch) in candidate.char_indices() {
        if i > 0 && (ch.is_uppercase() || ch == '_') {
            parts.push(i);
        }
    }
    if parts.iter().any(|&i| candidate[i..].trim_start_matches('_').to_lowercase().starts_with(&p)) {
        return Some(2);
    }
    (p.len() >= 2 && c.contains(&p)).then_some(3)
}

fn rank_items(items: Vec<(u8, usize, Item)>) -> Vec<Item> {
    let mut items = items;
    items.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| a.2.label.cmp(&b.2.label)));
    let mut seen = std::collections::HashSet::new();
    items.into_iter().filter(|(_, _, i)| seen.insert((i.label.clone(), i.kind as u8))).map(|(_, _, i)| i).collect()
}

fn member_item(m: &MemberView, next: Option<char>) -> Item {
    let kind = match m.call {
        Some(_) => ItemKind::Method,
        None => ItemKind::Property,
    };
    let mut it = Item::new(m.name.clone(), kind);
    it.entry = m.entry;
    it.detail = m.sig.clone().or_else(|| m.returns.clone());
    call_insert(&mut it, m.call, next);
    it
}

/// 부르는 것이면 괄호를 넣는다(뒤에 이미 `(`가 있으면 넣지 않는다).
fn call_insert(it: &mut Item, call: Option<Call>, next: Option<char>) {
    if next == Some('(') {
        return;
    }
    match call {
        Some(Call::NoArgs) => it.insert = format!("{}()", it.label),
        Some(Call::Args) => {
            it.insert = format!("{}()", it.label);
            it.caret = Some(it.label.len() + 1);
        }
        None => {}
    }
}

/// 자동 완성.
pub fn complete(text: &str, offset: usize, api: &Api, env: &dyn Env, opts: Options) -> Completions {
    let offset = floor(text, offset);
    let regions = syntax::regions(text);
    if let Some(r) = syntax::region_at(&regions, offset) {
        return match r.kind {
            RegionKind::LineComment | RegionKind::BlockComment => comment(text, offset, r, api),
            RegionKind::Quote(_) | RegionKind::Template => string(text, offset, r, api, env),
        };
    }
    let word = syntax::word_before(text, offset);
    let prefix = &text[word.clone()];
    if prefix.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return Completions { replace: word, ..Default::default() };
    }
    let next = text[offset..].chars().next();
    // 멤버 자리: `받는쪽 .낱말` (`?.` 포함, 점 앞 공백·줄바꿈 허용)
    let before = text[..word.start].trim_end_matches([' ', '\t']);
    if let Some(dot) = before.strip_suffix('.') {
        // 쓰는 중인 `x.`(속성 없음)는 트리를 깨뜨린다: 캐럿에 자리 이름을 넣은 글로 분석한다(캐럿 앞 자리는 그대로)
        let repaired = format!("{}{PLACEHOLDER}{}", &text[..offset], &text[offset..]);
        let Some(a) = Analysis::new(&repaired, api) else { return Completions { replace: word, ..Default::default() } };
        let recv_end = dot.strip_suffix('?').unwrap_or(dot).trim_end().len();
        let items = match syntax::expression_ending_at(&a.tree, recv_end).and_then(|n| a.type_of(n)) {
            Some(ty) => {
                let mut list: Vec<(u8, usize, Item)> = Vec::new();
                let origin_cols = if ty == "Row" {
                    syntax::expression_ending_at(&a.tree, recv_end).and_then(|n| a.origin_sql(n)).map(|sql| result_columns(&sql, env)).unwrap_or_default()
                } else {
                    Vec::new()
                };
                for (i, c) in origin_cols.into_iter().enumerate() {
                    if let Some(r) = match_rank(&c, prefix) {
                        let mut it = Item::new(c, ItemKind::Column);
                        it.detail = Some("Row".into());
                        list.push((r, i, it));
                    }
                }
                for (i, m) in a.members(&ty).iter().enumerate() {
                    if let Some(r) = match_rank(&m.name, prefix) {
                        list.push((r, 1000 + i, member_item(m, next)));
                    }
                }
                rank_items(list)
            }
            None => Vec::new(),
        };
        return Completions { replace: word, items, sql: None };
    }
    if prefix.is_empty() && !opts.explicit {
        return Completions { replace: word, ..Default::default() };
    }
    let Some(a) = Analysis::new(text, api) else { return Completions { replace: word, ..Default::default() } };
    // 낱말 자리
    let mut list: Vec<(u8, usize, Item)> = Vec::new();
    let mut n = 0usize;
    let mut push = |r: u8, it: Item, list: &mut Vec<(u8, usize, Item)>| {
        n += 1;
        list.push((r, n, it));
    };
    let statement_start = at_statement_start(text, word.start);
    for d in a.scopes.visible(offset) {
        if d.range.start <= offset && offset <= d.range.end {
            continue; // 지금 쓰는 그 이름
        }
        if let Some(r) = match_rank(&d.name, prefix) {
            let mut it = Item::new(d.name.clone(), ItemKind::Variable);
            let ty = a.name_type(&d.name, offset, 0);
            it.detail = ty;
            if d.kind == crate::syntax::DeclKind::Function {
                it.kind = ItemKind::Function;
                call_insert(&mut it, Some(Call::Args), next);
            }
            push(r, it, &mut list);
        }
    }
    let locals: Vec<String> = a.scopes.visible(offset).iter().map(|d| d.name.clone()).collect();
    for m in api.globals() {
        if locals.contains(&m.name) {
            continue;
        }
        if let Some(r) = match_rank(&m.name, prefix) {
            let mut it = Item::new(m.name.clone(), if m.call.is_some() { ItemKind::Function } else { ItemKind::Global });
            it.entry = Some(m.entry);
            it.detail = Some(m.sig.clone());
            call_insert(&mut it, m.call, next);
            push(r, it, &mut list);
        }
    }
    if statement_start {
        for (name, key, body) in SNIPPETS {
            if let Some(r) = match_rank(name, prefix).filter(|r| *r <= 1 && !prefix.is_empty() || opts.explicit && prefix.is_empty()) {
                let mut it = Item::new(*name, ItemKind::Snippet);
                let caret = body.find("$0");
                it.insert = body.replace("$0", "");
                it.caret = caret;
                it.snippet = Some(key);
                push(r + 1, it, &mut list);
            }
        }
    }
    for (g, call) in builtins::GLOBALS {
        if let Some(r) = match_rank(g, prefix).filter(|r| *r <= 2) {
            let mut it = Item::new(*g, if call.is_some() { ItemKind::Function } else { ItemKind::Global });
            call_insert(&mut it, *call, next);
            push(r + 2, it, &mut list);
        }
    }
    for k in builtins::KEYWORDS {
        if let Some(r) = match_rank(k, prefix).filter(|r| *r <= 1 && !prefix.is_empty()) {
            push(r + 2, Item::new(*k, ItemKind::Keyword), &mut list);
        }
    }
    // 이미 다 쓴 낱말 하나뿐이면(그 낱말만 맞음) 목록을 열지 않는다 — Enter 를 가로채지 않게
    let items = rank_items(list);
    let items = if !opts.explicit && items.len() == 1 && items[0].label == prefix && items[0].insert == prefix { Vec::new() } else { items };
    Completions { replace: word, items, sql: None }
}

/// 낱말이 문장 첫머리인가(앞이 줄 시작·`;`·`{`·`}`).
fn at_statement_start(text: &str, at: usize) -> bool {
    let before = text[..at].trim_end();
    before.is_empty() || before.ends_with(';') || before.ends_with('{') || before.ends_with('}') || text[..at].ends_with('\n') || {
        let line = &text[text[..at].rfind('\n').map_or(0, |i| i + 1)..at];
        line.trim().is_empty()
    }
}

// ── 주석 ──

/// 글 머리(앞쪽 `//` 주석·빈 줄만 있는 곳)인가: 첫 코드 줄(또는 `/*` 주석)에서 머리가 끝난다(제목 줄·예전 `// @allow` 줄의 자리).
pub fn in_header(text: &str, at: usize) -> bool {
    text[..at.min(text.len())].lines().all(|l| {
        let t = l.trim();
        t.is_empty() || t.starts_with("//")
    })
}

fn comment(text: &str, offset: usize, r: &Region, _api: &Api) -> Completions {
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1).max(r.range.start);
    let line = &text[line_start..offset];
    let body = line.trim_start().trim_start_matches("//").trim_start();
    let word = {
        let s = offset - text[..offset].chars().rev().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == '@').map(char::len_utf8).sum::<usize>();
        s..offset
    };
    let prefix = &text[word.clone()];
    let mut items = Vec::new();
    if let Some(rest) = [crate::suppress::DISABLE_NEXT_LINE, crate::suppress::DISABLE_LINE, crate::suppress::DISABLE]
            .iter()
            .find_map(|d| body.strip_prefix(d))
        && rest.starts_with([' ', ','])
        && !prefix.contains("lumi-")
    {
        for rule in crate::lint::RULES {
            if match_rank(rule, prefix).is_some() {
                items.push(Item::new(*rule, ItemKind::Rule));
            }
        }
    }
    Completions { replace: word, items, sql: None }
}

// ── 문자열 인자 ──

/// 문자열이 어떤 호출의 몇 번째 인자인가: (전역 함수 이름 또는 `타입.메서드`, 인자 번호, 받는 쪽 식 노드 범위).
fn call_of_string(a: &Analysis, r: &Region) -> Option<(String, usize, Option<Range<usize>>)> {
    let text = a.text;
    // `(` 또는 `,` 앞으로 거슬러 가며 같은 깊이 쉼표를 센다(인자 안 괄호·문자열은 건너뛴다)
    let b = text.as_bytes();
    let regions = syntax::regions(&text[..r.range.start]);
    let in_region = |i: usize| regions.iter().any(|g| g.range.start <= i && i < g.range.end);
    let mut i = r.range.start;
    let mut depth = 0i32;
    let mut index = 0usize;
    let open = loop {
        if i == 0 {
            return None;
        }
        i -= 1;
        if in_region(i) {
            continue;
        }
        match b[i] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' if depth > 0 => depth -= 1,
            b'(' => break i,
            b'[' | b'{' | b';' => return None,
            b',' if depth == 0 => index += 1,
            _ => {}
        }
    };
    let callee_end = text[..open].trim_end().len();
    let word = syntax::word_before(text, callee_end);
    if word.is_empty() {
        return None;
    }
    let name = &text[word.clone()];
    let before = text[..word.start].trim_end();
    if let Some(dot) = before.strip_suffix('.') {
        let recv_end = dot.strip_suffix('?').unwrap_or(dot).trim_end().len();
        let recv = syntax::expression_ending_at(&a.tree, recv_end)?;
        let ty = a.type_of(recv)?;
        Some((format!("{ty}.{name}"), index, Some(recv.byte_range())))
    } else {
        // 지역 함수 이름이면 아니다
        if a.scopes.lookup(name, a.scopes.scope_at(word.start)).is_some() {
            return None;
        }
        Some((name.to_string(), index, None))
    }
}

fn string(text: &str, offset: usize, r: &Region, api: &Api, env: &dyn Env) -> Completions {
    let content = r.content();
    let none = Completions { replace: offset..offset, ..Default::default() };
    // 닫히지 않은 문자열(쓰는 중)은 트리를 깨뜨린다: 문자열 앞까지 + `'')`로 분석한다(받는 쪽·선언은 그 앞에 있다)
    let repaired;
    let src = if r.closed {
        text
    } else {
        repaired = format!("{}'')", &text[..r.range.start]);
        repaired.as_str()
    };
    let Some(a) = Analysis::new(src, api) else { return none };
    let Some((callee, index, recv)) = call_of_string(&a, r) else { return none };
    let Some(slot) = api.string_slot(&callee, index) else { return none };
    let typed = &text[content.start..offset];
    let all = content.start..content.end.max(offset);
    match slot {
        StringSlot::Sql => {
            Completions { replace: offset..offset, items: Vec::new(), sql: Some(SqlSlot { content: all, template: r.kind == RegionKind::Template }) }
        }
        StringSlot::Profile => named(env.profiles(), ItemKind::Profile, typed, all, ""),
        StringSlot::Target => {
            const P: &str = "profile:";
            if let Some(rest) = typed.strip_prefix(P) {
                named(env.profiles(), ItemKind::Profile, rest, content.start + P.len()..all.end, "")
            } else if P.starts_with(typed) || typed.is_empty() {
                named(env.profiles(), ItemKind::Profile, "", all, P)
            } else {
                none
            }
        }
        StringSlot::Table => named(env.tables(), ItemKind::Table, typed, all, ""),
        StringSlot::Column => {
            let cols = recv
                .and_then(|rg| syntax::node_at_range(&a.tree, rg))
                .and_then(|n| a.origin_sql(n))
                .map(|sql| result_columns(&sql, env))
                .unwrap_or_default();
            named(cols, ItemKind::Column, typed, all, "")
        }
        StringSlot::Path => path(typed, content.start, offset, env),
    }
}

fn named(names: Vec<String>, kind: ItemKind, typed: &str, replace: Range<usize>, prefix: &str) -> Completions {
    let mut list = Vec::new();
    for (i, n) in names.into_iter().enumerate() {
        if let Some(r) = match_rank(&n, typed) {
            let mut it = Item::new(n.clone(), kind);
            it.insert = format!("{prefix}{n}");
            list.push((r, i, it));
        }
    }
    Completions { replace, items: rank_items(list), sql: None }
}

/// 파일 경로: 쓴 글의 마지막 `/` 앞이 폴더, 뒤가 이름 앞부분. 절대 경로·`..`는 내지 않는다(허가 범위 밖일 수 있다).
fn path(typed: &str, content_start: usize, offset: usize, env: &dyn Env) -> Completions {
    let typed_norm = typed.replace('\\', "/");
    let none = Completions { replace: offset..offset, ..Default::default() };
    if typed_norm.starts_with('/') || typed_norm.contains(':') || typed_norm.split('/').any(|p| p == "..") {
        return none;
    }
    let (dir, name) = match typed_norm.rfind('/') {
        Some(i) => (&typed_norm[..i], &typed_norm[i + 1..]),
        None => ("", typed_norm.as_str()),
    };
    let Some(entries) = env.files(dir) else { return none };
    let start = content_start + typed.len() - name.len();
    let mut list = Vec::new();
    for (i, (n, is_dir)) in entries.into_iter().enumerate() {
        if n.starts_with('.') && !name.starts_with('.') {
            continue;
        }
        if let Some(r) = match_rank(&n, name) {
            let mut it = Item::new(n.clone(), if is_dir { ItemKind::Folder } else { ItemKind::File });
            if is_dir {
                it.insert = format!("{n}/");
            }
            // 폴더 먼저
            list.push((r, if is_dir { i } else { 100_000 + i }, it));
        }
    }
    Completions { replace: start..offset, items: rank_items(list), sql: None }
}

// ── SELECT 결과 열 ──

/// SELECT 글의 결과 열 이름(최선 노력): 별칭 > 열 이름(한정자 뺌), `*`·`t.*`는 [`Env::columns`]로 펼친다.
/// 식에 별칭이 없으면 뺀다. 첫 SELECT 만 본다(UNION·WITH 본문은 보지 않는다).
pub fn result_columns(sql: &str, env: &dyn Env) -> Vec<String> {
    let lower = sql.to_ascii_lowercase();
    let Some(sel) = find_word(&lower, "select", 0) else { return Vec::new() };
    let mut i = sel + 6;
    let b = sql.as_bytes();
    let mut depth = 0;
    let mut items = Vec::new();
    let mut start = i;
    let mut from = None;
    while i < b.len() {
        match b[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b'\'' | b'"' | b'`' => {
                let q = b[i];
                i += 1;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
            }
            b'[' => {
                while i < b.len() && b[i] != b']' {
                    i += 1;
                }
            }
            b',' if depth == 0 => {
                items.push(sql[start..i].trim().to_string());
                start = i + 1;
            }
            _ if depth == 0 && find_word(&lower, "from", i) == Some(i) => {
                from = Some(i);
                break;
            }
            _ => {}
        }
        i += 1;
    }
    let tail = sql[start..from.unwrap_or(sql.len())].trim();
    if !tail.is_empty() {
        items.push(tail.to_string());
    }
    let first_table = from.and_then(|f| {
        let rest = sql[f + 4..].trim_start();
        let t: String = rest.chars().take_while(|c| !c.is_whitespace() && *c != ',' && *c != ';' && *c != ')').collect();
        (!t.is_empty()).then_some(t)
    });
    let mut out = Vec::new();
    for it in items {
        let it = it.trim();
        let lower = it.to_ascii_lowercase();
        let it = if lower.starts_with("distinct ") { it[9..].trim() } else { it };
        if it == "*" || it.ends_with(".*") {
            if let Some(t) = if it == "*" { first_table.clone() } else { Some(it.trim_end_matches(".*").to_string()) } {
                out.extend(env.columns(&unquote(&t)));
            }
            continue;
        }
        // 마지막 낱말이 별칭인가: `식 AS 별칭` · `식 별칭`(식이 낱말 하나가 아닐 때)
        let owned = sql_words(it);
        let words: Vec<&str> = owned.iter().map(String::as_str).collect();
        let name = if words.len() >= 3 && words[words.len() - 2].eq_ignore_ascii_case("as") {
            Some(words[words.len() - 1].to_string())
        } else if words.len() == 1 {
            let w = words[0];
            let quoted = (w.starts_with('"') && w.ends_with('"')) || (w.starts_with('`') && w.ends_with('`')) || (w.starts_with('[') && w.ends_with(']'));
            let simple = quoted || w.split('.').all(|p| !p.is_empty() && p.chars().all(|c| syntax::is_ident_char(c) || matches!(c, '"' | '`' | '[' | ']')));
            simple.then(|| w.rsplit('.').next().unwrap_or(w).to_string())
        } else if words.len() == 2 && !words[1].contains(['(', ')']) {
            Some(words[1].to_string())
        } else {
            None
        };
        if let Some(n) = name {
            let n = unquote(&n);
            if !n.is_empty() && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// 공백으로 나눈 낱말(따옴표·대괄호 안 공백은 나누지 않는다).
fn sql_words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut close: Option<char> = None;
    for c in s.chars() {
        match close {
            Some(q) => {
                cur.push(c);
                if c == q {
                    close = None;
                }
            }
            None if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => {
                close = match c {
                    '"' => Some('"'),
                    '`' => Some('`'),
                    '[' => Some(']'),
                    _ => None,
                };
                cur.push(c);
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let t = s.trim_matches(|c| c == '"' || c == '`').trim_start_matches('[').trim_end_matches(']');
    t.rsplit('.').next().unwrap_or(t).trim_matches(|c| c == '"' || c == '`' || c == '[' || c == ']').to_string()
}

/// 낱말 경계로 `word`를 `from`부터 찾는다(소문자 글에서).
fn find_word(lower: &str, word: &str, from: usize) -> Option<usize> {
    let mut at = from;
    while let Some(i) = lower.get(at..)?.find(word) {
        let s = at + i;
        let e = s + word.len();
        let ok_before = lower[..s].chars().next_back().is_none_or(|c| !syntax::is_ident_char(c));
        let ok_after = lower[e..].chars().next().is_none_or(|c| !syntax::is_ident_char(c));
        if ok_before && ok_after {
            return Some(s);
        }
        at = e;
        if at > from && lower.len() > 100_000 {
            break;
        }
    }
    None
}

/// 문자열 자리의 SQL 바꿈 범위를 JS 글 전체로 되돌린다(앱이 SQL 완성 결과에 쓴다).
pub fn shift(range: Range<usize>, by: usize) -> Range<usize> {
    range.start + by..range.end + by
}

/// 노드 글(시험).
#[doc(hidden)]
pub fn text_of(node: tree_sitter::Node, text: &str) -> String {
    node_text(node, text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api() -> Api {
        Api::from_toml(include_str!("../tests/fixtures/api.toml")).unwrap()
    }

    struct TestEnv;
    impl Env for TestEnv {
        fn profiles(&self) -> Vec<String> {
            vec!["운영 ERP".into(), "샘플".into()]
        }
        fn tables(&self) -> Vec<String> {
            vec!["customers".into(), "orders".into()]
        }
        fn columns(&self, table: &str) -> Vec<String> {
            if table == "customers" { vec!["id".into(), "name".into()] } else { Vec::new() }
        }
        fn files(&self, dir: &str) -> Option<Vec<(String, bool)>> {
            match dir {
                "" => Some(vec![("data".into(), true), ("a.csv".into(), false), ("b.json".into(), false)]),
                "data" => Some(vec![("x.csv".into(), false)]),
                _ => None,
            }
        }
    }

    fn at(src: &str, explicit: bool) -> Completions {
        let o = src.find('‸').unwrap();
        let text = src.replace('‸', "");
        complete(&text, o, &api(), &TestEnv, Options { explicit })
    }

    fn labels(c: &Completions) -> Vec<&str> {
        c.items.iter().map(|i| i.label.as_str()).collect()
    }

    #[test]
    fn globals_and_members() {
        let c = at("con‸", false);
        let l = labels(&c);
        assert!(l.starts_with(&["connect", "connectProfile", "console"]), "{l:?}");
        let c = at("db.sel‸", false);
        assert_eq!(labels(&c)[..3], ["select", "selectOne", "selectValue"]);
        let it = &c.items[0];
        assert_eq!((it.insert.as_str(), it.caret), ("select()", Some(7)));
        assert!(it.detail.as_deref().unwrap().starts_with("Connection.select("));
        // 인자 없는 메서드는 괄호까지, 뒤에 `(`가 있으면 넣지 않는다
        let c = at("db.clo‸", false);
        assert_eq!((c.items[0].insert.as_str(), c.items[0].caret), ("close()", None));
        let c = at("db.sel‸('x')", false);
        assert_eq!(c.items[0].insert, "select");
        // 속성
        let c = at("const r = db.select('x')\nr.‸", false);
        let l = labels(&c);
        for want in ["rowCount", "columns", "get", "row", "toObjects", "saveAsExcel", "chart", "show", "chunks", "map", "forEach"] {
            assert!(l.contains(&want), "{want} 없음: {l:?}");
        }
        assert_eq!(c.items.iter().find(|i| i.label == "rowCount").unwrap().kind, ItemKind::Property);
        // 캐멀 조각
        let c = at("const r = db.select('x')\nr.ex‸", false);
        assert!(labels(&c).contains(&"saveAsExcel"));
        // fs·rest·console·Chart·Cursor·Table·path
        assert!(labels(&at("fs.read‸", false)).contains(&"readCsv"));
        assert_eq!(labels(&at("rest.p‸", false)), ["post", "put", "patch"]);
        assert!(labels(&at("console.‸", false)).contains(&"table"));
        assert!(labels(&at("const c = db.select('x').chart('bar')\nc.‸", false)).contains(&"toSvg"));
        assert!(labels(&at("const k = db.query('x')\nk.‸", false)).contains(&"fetch"));
        assert!(labels(&at("db.table('t').‸", false)).contains(&"columns"));
        assert!(labels(&at("path.‸", false)).contains(&"join"));
        assert!(labels(&at("JSON.‸", false)).contains(&"stringify"));
        // 모르는 받는 쪽은 없음
        assert!(at("foo().‸", false).items.is_empty());
        // 줄 바꾼 사슬
        assert!(labels(&at("db\n  .sel‸", false)).contains(&"select"));
    }

    #[test]
    fn locals_snippets_keywords() {
        let c = at("const total = 1\nfunction sum(a) { return a }\nto‸", false);
        assert_eq!(c.items[0].label, "total");
        assert_eq!(c.items[0].kind, ItemKind::Variable);
        let c = at("function sum(a) { return a }\nsu‸", false);
        assert_eq!((c.items[0].label.as_str(), c.items[0].kind), ("sum", ItemKind::Function));
        let c = at("const r = db.select('x')\nr‸", false);
        let it = c.items.iter().find(|i| i.label == "r").unwrap();
        assert_eq!(it.detail.as_deref(), Some("Result"));
        // 스니펫
        let c = at("forof‸", false);
        let s = c.items.iter().find(|i| i.kind == ItemKind::Snippet).unwrap();
        assert_eq!(s.label, "forof");
        assert_eq!(&s.insert[..s.caret.unwrap()], "for (const row of ");
        // 키워드
        assert!(labels(&at("ret‸", false)).contains(&"return"));
        // 빈 낱말은 직접 부를 때만
        assert!(at("‸", false).items.is_empty());
        assert!(labels(&at("‸", true)).contains(&"db"));
        // 지역 이름이 전역을 가린다(같은 이름 하나)
        let c = at("function f(db) { d‸ }", false);
        assert_eq!(c.items.iter().filter(|i| i.label == "db").count(), 1);
        assert_eq!(c.items.iter().find(|i| i.label == "db").unwrap().kind, ItemKind::Variable);
    }

    #[test]
    fn rules_in_comments() {
        // 예전 권한 지시어는 완성하지 않는다(권한은 앱의 스크립트 권한, docs/27 '권한 모델')
        assert!(at("// @allow ‸", false).items.is_empty());
        assert!(at("// @al‸", false).items.is_empty());
        // 끄기 주석
        assert!(labels(&at("// lumi-disable-next-line ‸", false)).contains(&"eqeqeq"));
        // 다른 주석 안은 아무것도
        assert!(at("// 메모 db‸", false).items.is_empty());
    }

    #[test]
    fn string_arguments() {
        assert_eq!(labels(&at("connectProfile('‸')", false)), ["운영 ERP", "샘플"]);
        assert_eq!(labels(&at("connectProfile('샘‸')", false)), ["샘플"]);
        let c = at("connect('‸')", false);
        assert_eq!(c.items[0].insert, "profile:운영 ERP");
        let c = at("connect('profile:운‸')", false);
        assert_eq!((labels(&c), c.items[0].insert.as_str()), (vec!["운영 ERP"], "운영 ERP"));
        assert!(at("connect('sqlite:‸')", false).items.is_empty());
        assert_eq!(labels(&at("db.table('o‸')", false)), ["orders"]);
        assert_eq!(labels(&at("db.importCsv('a.csv', '‸')", false)), ["customers", "orders"]);
        // 파일: 폴더 먼저, 하위 폴더, 범위 밖·절대 경로 없음
        assert_eq!(labels(&at("fs.readText('‸')", false)), ["data", "a.csv", "b.json"]);
        let c = at("fs.readCsv('data/‸')", false);
        assert_eq!(labels(&c), ["x.csv"]);
        assert!(at("fs.readCsv('../‸')", false).items.is_empty());
        assert!(at("fs.readCsv('C:/‸')", false).items.is_empty());
        let c = at("db.importCsv('‸', 't')", false);
        assert_eq!(labels(&c)[0], "data");
        // 결과 열
        let c = at("const r = db.select('SELECT id, name AS 이름, count(*) n FROM t')\nr.get(0, '‸')", false);
        assert_eq!(labels(&c), ["id", "이름", "n"]);
        let c = at("const r = db.select('SELECT * FROM customers')\nfor (const row of r) row.‸", false);
        assert!(labels(&c).starts_with(&["id", "name"]), "{:?}", labels(&c));
        // SQL 자리(앱이 SQL 완성으로)
        let src = "db.select('SELECT * FROM ‸')";
        let c = at(src, false);
        let slot = c.sql.unwrap();
        let text = src.replace('‸', "");
        assert_eq!(&text[slot.content.clone()], "SELECT * FROM ");
        assert!(!slot.template);
        let c = at("const x = db\nx.execute(`UPDATE t\n SET ‸`)", false);
        assert!(c.sql.as_ref().is_some_and(|s| s.template));
        // 모르는 함수 문자열은 아무것도
        assert!(at("foo('‸')", false).items.is_empty() && at("foo('‸')", false).sql.is_none());
    }

    #[test]
    fn select_columns() {
        let e = TestEnv;
        assert_eq!(result_columns("SELECT a, t.b, c AS \"C\", count(*) AS n, x + 1 FROM t", &e), ["a", "b", "C", "n"]);
        assert_eq!(result_columns("select distinct pay_method, SUM(amount) total\nfrom payments group by 1", &e), ["pay_method", "total"]);
        assert_eq!(result_columns("SELECT c.* FROM customers c", &e), Vec::<String>::new());
        assert_eq!(result_columns("SELECT * FROM customers", &e), ["id", "name"]);
        assert_eq!(result_columns("SELECT f(a, b) AS v, [x y] FROM t", &e), ["v", "x y"]);
    }
}

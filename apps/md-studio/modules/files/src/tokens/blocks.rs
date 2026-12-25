//! 템플릿 반복·조건 블록(2026-11-20, docs/101) — Handlebars 부분집합을 직접 구현한다(외부 엔진 없음: 식·필터·파셜·include 가
//! 없어 템플릿·값으로 파일·망·환경 변수에 닿을 길이 없다).
//!
//! - 태그: `{{#each 이름}}…{{else}}…{{/each}}`, `{{#if 이름}}…{{else}}…{{/if}}`, `{{#unless 이름}}…{{/unless}}`.
//! - 반복 안: `{{필드}}`(항목 필드 → 바깥 반복의 항목 필드 → 바깥 값, 없으면 빈 글), `{{this}}`(글 항목), `{{@번호}}`/`{{@number}}`
//!   (1부터), `{{@index}}`(0부터). 조건 이름에는 `@first`·`@last`·`this`·기본 토큰 이름도 쓸 수 있다.
//! - 참·거짓: 앞뒤 공백을 뺀 글이 비었음·빈 목록·값 없음은 거짓.
//! - **혼자 선 블록 태그 줄은 줄째 지운다**(Handlebars 명세와 같다) — 표 행 반복에 공백 제어 문법이 필요 없다.
//! - 코드 울타리·인라인 코드 안, `{{{…}}}` 자리는 태그가 아니다. `{{else}}`·`{{this}}` 는 블록 밖에서는 예전처럼 사용자 정의 토큰.
//! - 짝이 맞지 않는 태그·너무 깊은 중첩은 **그 태그를 글 그대로** 두고 [`BlockIssue`] 로 줄 번호를 알린다(안의 내용은 바깥에 속한 듯 처리).
//! - 한도: 반복 중첩 [`MAX_EACH_DEPTH`], 블록 중첩 [`MAX_BLOCK_DEPTH`], 결과 [`super::MAX_RESULT_BYTES`]. 반복 수 = 입력 목록 길이라
//!   무한 반복은 원리상 없다.
//! - 한 번 훑기: 템플릿 글만 해석하고 넣은 값은 다시 보지 않는다(값으로 블록을 주입하지 못한다).

use std::ops::Range;

use super::{Builtins, FillError, Hit, Item, MAX_RESULT_BYTES, Value, Values, custom_hit, free_hit, is_builtin, is_custom_name, scan};

/// 반복 블록 중첩 한도.
pub const MAX_EACH_DEPTH: usize = 2;
/// 블록(반복·조건 모두) 중첩 한도.
pub const MAX_BLOCK_DEPTH: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Each,
    If,
    Unless,
}

impl BlockKind {
    pub fn word(self) -> &'static str {
        match self {
            BlockKind::Each => "each",
            BlockKind::If => "if",
            BlockKind::Unless => "unless",
        }
    }
}

/// 글이 쓰는 블록 하나(값을 넣을 곳). 조건은 `If`(`unless` 도) — 값을 넣는 쪽에서는 같다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub name: String,
    pub kind: BlockKind,
    /// 반복 블록 안에서 쓴 항목 필드(처음 나온 차례). 비면 글 목록(`{{this}}`).
    pub fields: Vec<String>,
}

/// 값 입력 창 칸 하나(처음 나온 차례).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Prompt {
    /// 한 줄 입력(평범한 토큰·조건 이름).
    Line(String),
    /// 여러 줄 입력(반복 블록 — 한 줄 = 한 항목).
    Rows { name: String, fields: Vec<String> },
}

impl Prompt {
    pub fn name(&self) -> &str {
        match self {
            Prompt::Line(n) | Prompt::Rows { name: n, .. } => n,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// 여는 태그를 닫지 않았다.
    Unclosed,
    /// 닫는 태그에 짝이 없다.
    Stray,
    /// 중첩이 너무 깊다.
    TooDeep,
    /// 한 블록에 `{{else}}` 가 둘.
    ExtraElse,
}

/// 블록 태그 문제(그 태그는 글 그대로 남았다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockIssue {
    /// 줄 번호(1부터).
    pub line: usize,
    pub kind: IssueKind,
    pub block: BlockKind,
    /// 원본 태그 글(`{{#each 품목}}`).
    pub tag: String,
}

impl std::fmt::Display for BlockIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (l, t, w) = (self.line, &self.tag, self.block.word());
        match self.kind {
            IssueKind::Unclosed => write!(f, "line {l}: {t} has no closing {{{{/{w}}}}}"),
            IssueKind::Stray => write!(f, "line {l}: {t} has no opening {{{{#{w} …}}}}"),
            IssueKind::TooDeep => {
                write!(f, "line {l}: {t} is nested too deeply (at most {MAX_EACH_DEPTH} each blocks and {MAX_BLOCK_DEPTH} blocks inside each other)")
            }
            IssueKind::ExtraElse => write!(f, "line {l}: a second {t} in one {{{{#{w}}}}} block"),
        }
    }
}

enum Tag<'a> {
    Open(BlockKind, &'a str),
    Else,
    Close(BlockKind),
}

fn tag_of(name: &str) -> Option<Tag<'_>> {
    if let Some(rest) = name.strip_prefix('#') {
        let (kw, arg) = rest.split_once(' ')?;
        let arg = arg.trim();
        let kind = match kw {
            "each" => BlockKind::Each,
            "if" => BlockKind::If,
            "unless" => BlockKind::Unless,
            _ => return None,
        };
        let ok = is_custom_name(arg) || (kind != BlockKind::Each && (is_builtin(arg) || matches!(arg, "@first" | "@last")));
        return ok.then_some(Tag::Open(kind, arg));
    }
    if let Some(rest) = name.strip_prefix('/') {
        return match rest.trim() {
            "each" => Some(Tag::Close(BlockKind::Each)),
            "if" => Some(Tag::Close(BlockKind::If)),
            "unless" => Some(Tag::Close(BlockKind::Unless)),
            _ => None,
        };
    }
    (name == "else").then_some(Tag::Else)
}

/// 태그 혼자 선 줄이면 그 줄 전체(줄 앞 공백부터 줄바꿈까지), 아니면 태그 자리.
fn standalone(text: &str, r: Range<usize>) -> Range<usize> {
    let ls = text[..r.start].rfind('\n').map_or(0, |i| i + 1);
    let le = text[r.end..].find('\n').map_or(text.len(), |i| r.end + i);
    let blank = |s: &str| s.chars().all(|c| matches!(c, ' ' | '\t' | '\r'));
    if blank(&text[ls..r.start]) && blank(&text[r.end..le]) { ls..(le + 1).min(text.len()) } else { r }
}

enum Node {
    Lit(Range<usize>),
    Var(usize),
    Block { kind: BlockKind, name: String, body: Vec<Node>, alt: Vec<Node> },
}

struct Frame {
    kind: BlockKind,
    name: String,
    /// 여는 태그(혼자 선 줄이면 줄 전체) — 글 그대로 둘 때 쓴다.
    open: Range<usize>,
    hit: usize,
    body: Vec<Node>,
    alt: Option<(Range<usize>, Vec<Node>)>,
    /// 너무 깊어 해석하지 않는 블록(닫힐 때 글 그대로 펼친다).
    dead: bool,
}

fn push_lit(v: &mut Vec<Node>, r: Range<usize>) {
    if !r.is_empty() {
        v.push(Node::Lit(r));
    }
}

fn top<'s>(root: &'s mut Vec<Node>, stack: &'s mut [Frame]) -> &'s mut Vec<Node> {
    match stack.last_mut() {
        Some(Frame { alt: Some((_, a)), .. }) => a,
        Some(f) => &mut f.body,
        None => root,
    }
}

/// 해석하지 않을 블록을 글 그대로(여는 태그·내용·else·내용·닫는 태그) 바깥에 붙인다.
fn flatten(f: Frame, close: Option<Range<usize>>, into: &mut Vec<Node>) {
    push_lit(into, f.open);
    into.extend(f.body);
    if let Some((r, alt)) = f.alt {
        push_lit(into, r);
        into.extend(alt);
    }
    if let Some(c) = close {
        push_lit(into, c);
    }
}

/// 글 → 마디. `with_blocks` 가 거짓이면 모든 `{{…}}` 가 평범한 토큰(묻지 않는 길).
fn parse(text: &str, hits: &[Hit<'_>], with_blocks: bool) -> (Vec<Node>, Vec<BlockIssue>) {
    let mut root = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut issues = Vec::new();
    let mut pos = 0;
    let line_of = |at: usize| text[..at].matches('\n').count() + 1;
    let issue = |hit: &Hit<'_>, kind, block| BlockIssue { line: line_of(hit.range.start), kind, block, tag: text[hit.range.clone()].to_string() };
    for (i, h) in hits.iter().enumerate() {
        let tag = if with_blocks && free_hit(text, h) { tag_of(h.name) } else { None };
        // 블록 밖 `{{else}}` 는 예전처럼 사용자 정의 토큰
        let tag = match tag {
            Some(Tag::Else) if stack.is_empty() => None,
            t => t,
        };
        let Some(tag) = tag else {
            let c = top(&mut root, &mut stack);
            push_lit(c, pos..h.range.start);
            c.push(Node::Var(i));
            pos = h.range.end;
            continue;
        };
        let full = standalone(text, h.range.clone());
        push_lit(top(&mut root, &mut stack), pos..full.start);
        pos = full.end;
        match tag {
            Tag::Open(kind, name) => {
                let eaches = stack.iter().filter(|f| f.kind == BlockKind::Each && !f.dead).count();
                let dead = (kind == BlockKind::Each && eaches >= MAX_EACH_DEPTH) || stack.len() >= MAX_BLOCK_DEPTH;
                if dead {
                    issues.push(issue(h, IssueKind::TooDeep, kind));
                }
                stack.push(Frame { kind, name: name.to_string(), open: full, hit: i, body: Vec::new(), alt: None, dead });
            }
            Tag::Else => {
                let f = stack.last_mut().expect("checked above");
                if f.alt.is_some() {
                    issues.push(issue(h, IssueKind::ExtraElse, f.kind));
                    push_lit(top(&mut root, &mut stack), full);
                } else {
                    f.alt = Some((full, Vec::new()));
                }
            }
            Tag::Close(kind) => match stack.iter().rposition(|f| f.kind == kind) {
                None => {
                    issues.push(issue(h, IssueKind::Stray, kind));
                    push_lit(top(&mut root, &mut stack), full);
                }
                Some(j) => {
                    while stack.len() > j + 1 {
                        let f = stack.pop().expect("len > j + 1");
                        issues.push(issue(&hits[f.hit], IssueKind::Unclosed, f.kind));
                        flatten(f, None, top(&mut root, &mut stack));
                    }
                    let f = stack.pop().expect("found at j");
                    if f.dead {
                        flatten(f, Some(full), top(&mut root, &mut stack));
                    } else {
                        let (body, alt) = (f.body, f.alt.map(|(_, a)| a).unwrap_or_default());
                        top(&mut root, &mut stack).push(Node::Block { kind: f.kind, name: f.name, body, alt });
                    }
                }
            },
        }
    }
    push_lit(top(&mut root, &mut stack), pos..text.len());
    while let Some(f) = stack.pop() {
        issues.push(issue(&hits[f.hit], IssueKind::Unclosed, f.kind));
        flatten(f, None, top(&mut root, &mut stack));
    }
    issues.sort_by_key(|x| x.line);
    (root, issues)
}

// ───────────────────────── 펼치기 ─────────────────────────

/// 지금 도는 목록 한 단계.
enum Src<'v> {
    List(&'v [Item]),
    /// 글 값 하나를 한 항목으로 돈다.
    One(String),
}

struct Cur<'v> {
    src: Src<'v>,
    index: usize,
    len: usize,
}

impl Cur<'_> {
    fn this(&self) -> Option<&str> {
        match &self.src {
            Src::List(l) => match &l[self.index] {
                Item::Text(s) => Some(s),
                Item::Fields(_) => None,
            },
            Src::One(s) => Some(s),
        }
    }

    fn field(&self, name: &str) -> Option<&str> {
        match &self.src {
            Src::List(l) => match &l[self.index] {
                Item::Fields(m) => m.get(name).map(String::as_str),
                Item::Text(_) => None,
            },
            Src::One(_) => None,
        }
    }
}

pub(super) struct Rendered {
    pub text: String,
    pub caret: Option<usize>,
    pub issues: Vec<BlockIssue>,
}

struct Renderer<'a, 'v> {
    text: &'a str,
    hits: Vec<Hit<'a>>,
    builtin: &'a Builtins,
    values: &'v Values,
    out: String,
    caret_ko: Option<usize>,
    caret_en: Option<usize>,
    frames: Vec<Cur<'v>>,
    limit: bool,
}

impl<'a, 'v> Renderer<'a, 'v> {
    fn push(&mut self, s: &str) -> Result<(), FillError> {
        self.out.push_str(s);
        if self.limit && self.out.len() > MAX_RESULT_BYTES {
            return Err(FillError::TooLarge);
        }
        Ok(())
    }

    /// 반복 안 이름: 안쪽 항목 필드부터 바깥으로, 그다음 바깥 글 값.
    fn lookup(&self, name: &str) -> Option<&str> {
        self.frames.iter().rev().find_map(|c| c.field(name)).or_else(|| self.values.get(name).and_then(Value::as_text))
    }

    fn truth(&self, name: &str) -> bool {
        let top = self.frames.last();
        match name {
            "@first" => top.is_some_and(|c| c.index == 0),
            "@last" => top.is_some_and(|c| c.index + 1 == c.len),
            "this" if top.is_some() => top.and_then(Cur::this).is_some_and(|s| !s.trim().is_empty()),
            n => {
                if let Some(b) = self.builtin.get(n) {
                    return !b.trim().is_empty();
                }
                if let Some(f) = self.frames.iter().rev().find_map(|c| c.field(n)) {
                    return !f.trim().is_empty();
                }
                self.values.get(n).is_some_and(Value::truthy)
            }
        }
    }

    fn source(&self, name: &str) -> Option<Src<'v>> {
        if let Some(f) = self.frames.iter().rev().find_map(|c| c.field(name)) {
            return (!f.trim().is_empty()).then(|| Src::One(f.to_string()));
        }
        match self.values.get(name)? {
            Value::List(l) => (!l.is_empty()).then_some(Src::List(l)),
            Value::Text(s) => (!s.trim().is_empty()).then(|| Src::One(s.clone())),
        }
    }

    fn var(&mut self, i: usize) -> Result<(), FillError> {
        let h = &self.hits[i];
        let (name, range) = (h.name, h.range.clone());
        if let Some(v) = self.builtin.get(name) {
            self.push(v)?;
            match name {
                "커서" if self.caret_ko.is_none() => self.caret_ko = Some(self.out.len()),
                "cursor" if self.caret_en.is_none() => self.caret_en = Some(self.out.len()),
                _ => {}
            }
            return Ok(());
        }
        let free = free_hit(self.text, h);
        let value: Option<String> = if !free {
            None
        } else if let Some(top) = self.frames.last() {
            match name {
                "this" => Some(top.this().unwrap_or_default().to_string()),
                "@번호" | "@number" => Some((top.index + 1).to_string()),
                "@index" => Some(top.index.to_string()),
                n if is_custom_name(n) => Some(self.lookup(n).unwrap_or_default().to_string()),
                _ => None,
            }
        } else if custom_hit(self.text, h) {
            self.values.get(name).and_then(Value::as_text).map(str::to_string)
        } else {
            None
        };
        match value {
            Some(v) => self.push(&v),
            None => {
                let src = self.text;
                self.push(&src[range])
            }
        }
    }

    fn nodes(&mut self, nodes: &[Node]) -> Result<(), FillError> {
        for n in nodes {
            match n {
                Node::Lit(r) => {
                    let src = self.text;
                    self.push(&src[r.clone()])?;
                }
                Node::Var(i) => self.var(*i)?,
                Node::Block { kind: BlockKind::Each, name, body, alt } => match self.source(name) {
                    Some(src) => {
                        let len = match &src {
                            Src::List(l) => l.len(),
                            Src::One(_) => 1,
                        };
                        self.frames.push(Cur { src, index: 0, len });
                        for ix in 0..len {
                            self.frames.last_mut().expect("pushed").index = ix;
                            let r = self.nodes(body);
                            if r.is_err() {
                                self.frames.pop();
                                return r;
                            }
                        }
                        self.frames.pop();
                    }
                    None => self.nodes(alt)?,
                },
                Node::Block { kind, name, body, alt } => {
                    let yes = self.truth(name) == (*kind == BlockKind::If);
                    self.nodes(if yes { body } else { alt })?;
                }
            }
        }
        Ok(())
    }
}

pub(super) fn render<'a>(text: &'a str, builtin: &'a Builtins, values: &Values, with_blocks: bool) -> Result<Rendered, FillError> {
    let hits = scan(text);
    let (nodes, issues) = parse(text, &hits, with_blocks);
    let mut r = Renderer { text, hits, builtin, values, out: String::with_capacity(text.len()), caret_ko: None, caret_en: None, frames: Vec::new(), limit: with_blocks };
    r.nodes(&nodes)?;
    // 커서 자리: 첫 `{{커서}}`, 없으면 첫 `{{cursor}}`(예전 규칙 — 한국어 토큰이 앞선다)
    let caret = r.caret_ko.or(r.caret_en);
    Ok(Rendered { text: r.out, caret, issues })
}

// ───────────────────────── 쓰임 분석 ─────────────────────────

pub(super) struct Analysis {
    /// 반복 블록 밖 사용자 정의 토큰(처음 나온 차례).
    pub plain: Vec<String>,
    pub blocks: Vec<Block>,
    order: Vec<Entry>,
}

enum Entry {
    Plain(String),
    Block(usize),
}

struct Walker<'a> {
    text: &'a str,
    hits: Vec<Hit<'a>>,
    a: Analysis,
}

impl Walker<'_> {
    fn upsert(&mut self, name: &str, kind: BlockKind) -> usize {
        if let Some(i) = self.a.blocks.iter().position(|b| b.name == name) {
            if kind == BlockKind::Each {
                self.a.blocks[i].kind = BlockKind::Each;
            }
            return i;
        }
        self.a.blocks.push(Block { name: name.to_string(), kind, fields: Vec::new() });
        self.a.order.push(Entry::Block(self.a.blocks.len() - 1));
        self.a.blocks.len() - 1
    }

    fn field(&mut self, each: usize, name: &str) {
        let f = &mut self.a.blocks[each].fields;
        if !f.iter().any(|x| x == name) {
            f.push(name.to_string());
        }
    }

    fn walk(&mut self, nodes: &[Node], each: Option<usize>) {
        for n in nodes {
            match n {
                Node::Lit(_) => {}
                Node::Var(i) => {
                    let h = &self.hits[*i];
                    if !custom_hit(self.text, h) {
                        continue;
                    }
                    let name = h.name.to_string();
                    match each {
                        Some(_) if name == "this" => {}
                        Some(b) => self.field(b, &name),
                        None => {
                            if !self.a.plain.contains(&name) {
                                self.a.plain.push(name.clone());
                                self.a.order.push(Entry::Plain(name));
                            }
                        }
                    }
                }
                Node::Block { kind: BlockKind::Each, name, body, alt } => {
                    let ix = self.upsert(name, BlockKind::Each);
                    self.walk(body, Some(ix));
                    self.walk(alt, each);
                }
                Node::Block { name, body, alt, .. } => {
                    let special = name.starts_with('@') || name == "this" || is_builtin(name);
                    if !special {
                        match each {
                            Some(b) => self.field(b, name),
                            None => {
                                self.upsert(name, BlockKind::If);
                            }
                        }
                    }
                    self.walk(body, each);
                    self.walk(alt, each);
                }
            }
        }
    }
}

/// 글(줄바꿈은 `\n`)의 토큰·블록 쓰임.
pub(super) fn analyze(text: &str) -> Analysis {
    let hits = scan(text);
    let (nodes, _) = parse(text, &hits, true);
    let mut w = Walker { text, hits, a: Analysis { plain: Vec::new(), blocks: Vec::new(), order: Vec::new() } };
    w.walk(&nodes, None);
    let plain = w.a.plain.clone();
    // 반복 밖에서도 쓴 이름은 바깥 값(항목 필드가 아니다)
    for b in &mut w.a.blocks {
        b.fields.retain(|f| !plain.contains(f));
    }
    w.a
}

/// 글이 쓰는 블록(처음 나온 차례): 반복 블록은 항목 필드와 함께, 조건 블록은 이름만(`unless` 도 `If`). 반복 블록 안 조건의 이름은
/// 그 반복의 필드다. `@first`·`this`·기본 토큰 이름 조건은 값이 필요 없어 빠진다.
pub fn blocks(text: &str) -> Vec<Block> {
    analyze(&text.replace("\r\n", "\n")).blocks
}

/// 값 입력 창 칸(처음 나온 차례): 평범한 토큰·조건 이름은 한 줄, 반복 블록은 여러 줄. 같은 이름은 한 번만(반복이 이긴다).
pub fn prompts(text: &str) -> Vec<Prompt> {
    let a = analyze(&text.replace("\r\n", "\n"));
    let each = |n: &str| a.blocks.iter().any(|b| b.kind == BlockKind::Each && b.name == n);
    let mut out: Vec<Prompt> = Vec::new();
    for e in &a.order {
        let p = match e {
            Entry::Plain(n) if each(n) => continue,
            Entry::Plain(n) => Prompt::Line(n.clone()),
            Entry::Block(i) => {
                let b = &a.blocks[*i];
                match b.kind {
                    BlockKind::Each => Prompt::Rows { name: b.name.clone(), fields: b.fields.clone() },
                    _ if a.plain.contains(&b.name) => continue,
                    _ => Prompt::Line(b.name.clone()),
                }
            }
        };
        if !out.iter().any(|x| x.name() == p.name()) {
            out.push(p);
        }
    }
    out
}

/// 값 입력 창의 여러 줄 글 → 목록 항목: 빈 줄은 건너뛰고 한 줄이 한 항목. 필드가 둘 이상이면 칸을 탭(엑셀에서 붙여 넣은 꼴)으로,
/// 탭이 없으면 `|` 로 나눈다(Markdown 표 줄처럼 앞뒤 `|` 는 뗀다). 칸은 앞뒤 공백을 빼고 필드에 차례로 넣는다 — 모자라면 빈 글,
/// 남으면 마지막 필드에 구분자째 붙인다(버리지 않는다). 필드가 없으면 글 항목(`{{this}}`), 하나면 줄 전체가 그 필드.
pub fn rows_from_lines(text: &str, fields: &[String]) -> Vec<Item> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() {
            continue;
        }
        let item = match fields {
            [] => Item::Text(l.to_string()),
            [one] => Item::Fields([(one.clone(), l.to_string())].into_iter().collect()),
            _ => {
                let (cells, sep): (Vec<&str>, &str) = if line.contains('\t') {
                    (line.trim_matches(['\r', '\n']).split('\t').collect(), "\t")
                } else {
                    let body = l.strip_prefix('|').unwrap_or(l);
                    let body = body.strip_suffix('|').unwrap_or(body);
                    (body.split('|').collect(), " | ")
                };
                let n = fields.len();
                let mut m = std::collections::BTreeMap::new();
                for (i, f) in fields.iter().enumerate() {
                    let v = if i + 1 == n && cells.len() > n {
                        cells[i..].iter().map(|c| c.trim()).collect::<Vec<_>>().join(sep)
                    } else {
                        cells.get(i).map_or("", |c| c.trim()).to_string()
                    };
                    m.insert(f.clone(), v);
                }
                Item::Fields(m)
            }
        };
        out.push(item);
    }
    out
}

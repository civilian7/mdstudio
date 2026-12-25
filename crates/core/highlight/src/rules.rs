//! 규칙 트리: 델파이 `TTextEditorRange`·`TTextEditorKeyList`·`TTextEditorSet`·토큰 트라이.
//!
//! 명세는 `E:\SmartWorks\Component\TextEditor\src\TextEditor.Highlighter.Rules.pas`(`Prepare`)·
//! `.Import.JSON.pas`(`ImportRange`·`ImportRangeFile`). 코드를 옮긴 것이 아니라 같은 동작을
//! 다시 쓴 것이고, 객체 대신 번호(색인)로 잇는다.

use crate::json::Json;
use crate::kind::TokenKind;

pub(crate) type RangeId = usize;
pub(crate) type TokId = usize;
pub(crate) type NodeId = usize;
pub(crate) type SetId = usize;

/// 0..=255 글자 집합. 델파이 `set of AnsiChar` — 256 이상 글자는 넣지 않는다.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CharSet([u64; 4]);

impl CharSet {
    pub(crate) const fn from_bytes(bytes: &[u8]) -> CharSet {
        let mut s = [0u64; 4];
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i] as usize;
            s[b >> 6] |= 1 << (b & 63);
            i += 1;
        }
        CharSet(s)
    }
    pub(crate) fn from_str(text: &str) -> CharSet {
        let mut s = CharSet::default();
        for c in text.chars() {
            s.insert(c);
        }
        s
    }
    pub(crate) fn insert(&mut self, c: char) {
        let v = c as u32;
        if v < 256 {
            self.0[(v >> 6) as usize] |= 1 << (v & 63);
        }
    }
    /// ★256 이상 글자는 어떤 집합에도 없다. 델파이는 `WideChar in set` 을 하위 바이트로 잘라
    /// 비교해(경고 W1050) 한글 몇 글자가 우연히 구분자·숫자로 걸리는데, 결함이라 따르지 않는다.
    #[inline]
    pub(crate) fn has(&self, c: char) -> bool {
        let v = c as u32;
        v < 256 && self.0[(v >> 6) as usize] & (1 << (v & 63)) != 0
    }
    pub(crate) fn union(self, o: CharSet) -> CharSet {
        CharSet([self.0[0] | o.0[0], self.0[1] | o.0[1], self.0[2] | o.0[2], self.0[3] | o.0[3]])
    }
    pub(crate) fn minus(self, o: CharSet) -> CharSet {
        CharSet([self.0[0] & !o.0[0], self.0[1] & !o.0[1], self.0[2] & !o.0[2], self.0[3] & !o.0[3]])
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.0 == [0; 4]
    }
}

/// `TCharacterSets.AbsoluteDelimiters`: NUL·탭·LF·CR·공백·SUB·NBSP.
pub(crate) const ABSOLUTE: CharSet = CharSet::from_bytes(&[0, 9, 10, 13, 32, 26, 160]);
/// `TCharacterSets.DefaultDelimiters`.
pub(crate) const DEFAULT_DELIMS: CharSet = CharSet::from_bytes(b"'-!\"#$%&()*,./:;?@[\\]^`{|}~+<=>");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Brk {
    Unspecified,
    Any,
    Term,
}

/// `StrToBreakType`: `Any`, `Term` 또는 빈 글 → Term, 그 밖 → Unspecified.
fn brk(s: &str) -> Brk {
    match s {
        "Any" => Brk::Any,
        "Term" | "" => Brk::Term,
        _ => Brk::Unspecified,
    }
}

/// 요소 하나(`TTextEditorHighlighterAttribute`).
#[derive(Clone)]
pub(crate) struct Attr {
    pub(crate) element: String,
    pub(crate) parent_fg: bool,
    pub(crate) escape: Option<char>,
    /// `parent_fg` 를 풀어 낸 종류(준비 때 채움).
    pub(crate) kind: TokenKind,
}

#[derive(Clone)]
pub(crate) struct Tok {
    pub(crate) symbol: Vec<char>,
    pub(crate) attr: Option<usize>,
    pub(crate) brk: Brk,
    pub(crate) open_rule: Option<RangeId>,
    pub(crate) closing: Option<TokId>,
}

#[derive(Clone)]
pub(crate) struct Node {
    pub(crate) ch: char,
    pub(crate) brk: Brk,
    pub(crate) token: Option<TokId>,
    pub(crate) next: Vec<NodeId>,
}

#[derive(Clone)]
pub(crate) struct KeyList {
    pub(crate) reserved: bool,
    pub(crate) words: Vec<String>,
    pub(crate) attr: usize,
}

#[derive(Clone)]
pub(crate) struct SetRule {
    pub(crate) chars: CharSet,
    pub(crate) attr: usize,
    /// 집합이 맞았을 때 돌려줄 토큰(델파이는 그때마다 임시 토큰을 만든다).
    pub(crate) token: TokId,
}

/// 첫 글자별 해석기 `TTextEditorParser`: 토큰 트라이 + 글자 집합.
///
/// 나머지 둘은 번호로만 둔다(`RangeRule::symbols`): 0 = `TTextEditorDefaultParser`(한 글자 넘기고
/// 실패), 1 = `TDelimitersParser`(구분자 한 글자 = 범위 기본 토큰).
#[derive(Clone)]
pub(crate) struct Parser {
    pub(crate) head: Option<NodeId>,
    pub(crate) sets: Vec<SetId>,
}

#[derive(Clone)]
pub(crate) struct RangeRule {
    pub(crate) attr: usize,
    pub(crate) case_sensitive: bool,
    pub(crate) allowed: CharSet,
    pub(crate) delimiters: CharSet,
    pub(crate) close_on_any_term: bool,
    pub(crate) close_on_eol: bool,
    pub(crate) close_on_term: bool,
    pub(crate) close_parent: bool,
    pub(crate) close_required: bool,
    pub(crate) open_bol: bool,
    pub(crate) open_eol: bool,
    pub(crate) skip_ws: bool,
    pub(crate) skip_ws_once: bool,
    pub(crate) use_delims_for_text: bool,
    pub(crate) alt_close: Vec<Vec<char>>,
    pub(crate) open_syms: Vec<String>,
    pub(crate) open_brk: Brk,
    pub(crate) close_syms: Vec<String>,
    pub(crate) close_brk: Brk,
    pub(crate) ranges: Vec<RangeId>,
    pub(crate) keylists: Vec<KeyList>,
    pub(crate) sets: Vec<SetId>,
    pub(crate) parent: RangeId,
    // ↓ 준비(`prepare`)가 채운다
    pub(crate) tokens: Vec<TokId>,
    pub(crate) default_token: TokId,
    pub(crate) delim_token: TokId,
    /// 0 = Default, 1 = Delim, 2.. = `parsers[n-2]`.
    pub(crate) symbols: Vec<u32>,
    pub(crate) parsers: Vec<Parser>,
}

impl RangeRule {
    fn new(attr: usize, parent: RangeId) -> RangeRule {
        RangeRule {
            attr,
            case_sensitive: false,
            allowed: CharSet::default(),
            delimiters: DEFAULT_DELIMS,
            close_on_any_term: false,
            close_on_eol: false,
            close_on_term: false,
            close_parent: false,
            close_required: false,
            open_bol: false,
            open_eol: false,
            skip_ws: false,
            skip_ws_once: false,
            use_delims_for_text: false,
            alt_close: Vec::new(),
            open_syms: Vec::new(),
            open_brk: Brk::Unspecified,
            close_syms: Vec::new(),
            close_brk: Brk::Unspecified,
            ranges: Vec::new(),
            keylists: Vec::new(),
            sets: Vec::new(),
            parent,
            tokens: Vec::new(),
            default_token: 0,
            delim_token: 0,
            symbols: Vec::new(),
            parsers: Vec::new(),
        }
    }
}

/// 정의 하나의 규칙 전체. `ranges[0]` 이 MainRules(부모 = 자기 자신).
#[derive(Clone)]
pub(crate) struct Rules {
    pub(crate) attrs: Vec<Attr>,
    pub(crate) ranges: Vec<RangeRule>,
    pub(crate) tokens: Vec<Tok>,
    pub(crate) nodes: Vec<Node>,
    pub(crate) sets: Vec<SetRule>,
}

/// 델파이 `CaseUpper`: a–z 와 터키어 특수 글자만 올린다.
#[inline]
pub(crate) fn case_upper(c: char) -> char {
    match c {
        'a'..='z' => c.to_ascii_uppercase(),
        'ç' | 'Ç' => 'C',
        'ı' | 'İ' => 'I',
        'ş' | 'Ş' => 'S',
        'ğ' | 'Ğ' => 'G',
        _ => c,
    }
}

/// 델파이 `AnsiUpperCase`(트라이 둘째 글자부터): 한 글자로 올라가는 것만 올린다.
fn string_upper(c: char) -> char {
    let mut up = c.to_uppercase();
    match (up.next(), up.next()) {
        (Some(u), None) => u,
        _ => c,
    }
}

/// 다른 정의를 이름으로 불러 주는 쪽(포함 `"File"`).
pub(crate) type Loader<'a> = &'a dyn Fn(&str) -> Option<std::sync::Arc<Json>>;

/// 포함이 이보다 깊으면 멈춘다(서로 포함하는 정의 대비).
const MAX_INCLUDE_DEPTH: usize = 6;

/// 정의마다 `Method` 요소의 뜻이 다르다 — 함수 목록(Lua·R …)·형(Arduino …)일 때도 있고, 델파이 계열·Ada·PHP·C++ 처럼
/// **언어 키워드**(`procedure`·`function`, `break`·`case` …)일 때도 있다. 앱은 `Method` 를 함수 색으로 칠하므로 뒤의 경우
/// 키워드와 함수 이름이 같은 색이 됐다(2026-11-12 사용자 지적: 델파이 `procedure` 와 그 이름이 같은 색). 낱말이 모두 흔한
/// 언어 키워드인 `Method` 목록은 `ReservedWord` 로 읽는다(접두어 `code…` 는 그대로).
///
/// 2026-11-12 전수 점검: Elixir(`def`·`do`·`end` …)·Cobol·UnrealScript·Objeck 의 키워드 목록과 Dart·Apex·V·Nim·Chapel·Arduino 의
/// **기본형 목록**(`int`·`double`·`string` …)도 `Method` 라 함수 색이었다 — 기본형은 Java·C·C# 처럼 키워드 색으로 맞춘다. 목록의
/// 3분의 2 이상이 아래 낱말이면 키워드로 본다(Arduino 형 목록의 `HIGH`·`INPUT` 같은 상수가 섞여 있다).
const KEYWORD_LIKE_METHODS: &[&str] = &[
    "break", "case", "constructor", "continue", "default", "destructor", "do", "else", "for", "function", "goto", "if", "procedure",
    "return", "switch", "while",
    // Elixir
    "after", "assert", "catch", "cond", "def", "defexception", "defimpl", "defmacro", "defmodule", "defp", "defstruct", "end", "false",
    "fn", "nil", "quote", "raise", "receive", "rescue", "true", "try", "unless", "unquote", "with",
    // Cobol 나눔·UnrealScript·Objeck
    "identification", "environment", "data", "division", "event", "public", "static", "native", "const",
];

/// 기본형 이름(대소문자 무시).
const PRIMITIVE_TYPES: &[&str] = &[
    "bool", "boolean", "byte", "char", "double", "float", "int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32",
    "uint64", "uint8_t", "uint16_t", "uint32_t", "long", "short", "string", "f32", "f64", "i8", "i16", "i32", "i64", "i128", "u8", "u16",
    "u32", "u64", "u128", "isize", "usize", "rune", "any", "voidptr", "void", "unsigned", "signed", "real", "complex", "imag", "decimal",
    "integer", "object", "date", "time", "datetime", "id", "blob", "float32", "float64",
    // SQL 형(`MethodItalic` 목록)·Modula
    "bigint", "binary", "bit", "character", "datetime2", "datetimeoffset", "int128", "money", "nchar", "ntext", "numeric", "nvarchar",
    "precision", "smalldatetime", "smallint", "smallmoney", "text", "timestamp", "tinyint", "varbinary", "varchar", "varying", "cardinal",
];

/// SQL 정의의 `Value`(`as`·`check`·`primary key` …)·`Number`(`null`·`new`·`old`) 낱말 목록 — tree-sitter SQL·IntelliJ 처럼 키워드 색으로.
const SQL_KEYWORD_VALUES: &[&str] =
    &["as", "check", "constraint", "default", "foreign key", "primary key", "unique", "null", "new", "old"];

fn keyword_like_method(attr: &mut Attr, words: &[String]) {
    let mostly = |set: &[&[&str]]| {
        let hits = words.iter().filter(|w| set.iter().any(|s| s.iter().any(|k| k.eq_ignore_ascii_case(w.trim())))).count();
        !words.is_empty() && hits * 3 >= words.len() * 2
    };
    // 함수 목록(`Method`)·형 목록(`MethodItalic`, SQL·Modula)이 키워드·기본형이면 키워드
    let prefix = attr.element.strip_suffix("MethodItalic").or_else(|| attr.element.strip_suffix("Method"));
    if let Some(prefix) = prefix {
        if mostly(&[KEYWORD_LIKE_METHODS, PRIMITIVE_TYPES]) {
            attr.element = format!("{prefix}ReservedWord");
        }
        return;
    }
    let prefix = attr.element.strip_suffix("Value").or_else(|| attr.element.strip_suffix("Number"));
    if let Some(prefix) = prefix
        && mostly(&[SQL_KEYWORD_VALUES])
    {
        attr.element = format!("{prefix}ReservedWord");
    }
}

pub(crate) struct Importer<'a> {
    pub(crate) rules: Rules,
    multi: bool,
    loader: Loader<'a>,
    depth: usize,
}

impl<'a> Importer<'a> {
    /// `Highlighter` 개체 `h`(MultiHighlighter 판별용)로 시작한다.
    pub(crate) fn new(h: &Json, loader: Loader<'a>) -> Importer<'a> {
        let attrs = vec![Attr { element: String::new(), parent_fg: false, escape: None, kind: TokenKind::Plain }];
        let mut main = RangeRule::new(0, 0);
        main.open_syms.clear();
        Importer {
            rules: Rules { attrs, ranges: vec![main], tokens: Vec::new(), nodes: Vec::new(), sets: Vec::new() },
            multi: h.at("MultiHighlighter").truthy(),
            loader,
            depth: 0,
        }
    }

    fn new_attr(&mut self, obj: Option<&Json>, prefix: &str) -> usize {
        let mut a = Attr { element: String::new(), parent_fg: false, escape: None, kind: TokenKind::Plain };
        if let Some(o) = obj.filter(|o| o.is_obj()) {
            a.element = format!("{prefix}{}", o.at("Element").text());
            a.parent_fg = o.at("ParentForeground").truthy();
            if o.get("EscapeChar").is_some() {
                a.escape = o.at("EscapeChar").text().chars().next();
            }
        }
        self.rules.attrs.push(a);
        self.rules.attrs.len() - 1
    }

    fn new_range(&mut self, parent: RangeId) -> RangeId {
        let attr = self.new_attr(None, "");
        let mut r = RangeRule::new(attr, parent);
        // `TTextEditorRange.Create` 는 빈 여닫이 짝 하나를 넣는다(포함 자리 표시가 그대로 지닌다)
        r.open_syms.push(String::new());
        r.close_syms.push(String::new());
        self.rules.ranges.push(r);
        self.rules.ranges.len() - 1
    }

    /// `ImportRange`. `skip_before` 면 이 범위의 속성은 두고 하위 규칙만 더한다.
    pub(crate) fn import_range(&mut self, target: RangeId, obj: &Json, skip_before: bool, prefix: &str) {
        if !obj.is_obj() {
            return;
        }
        let file = obj.at("File").text();
        if self.multi && !file.is_empty() {
            let inner_prefix = obj.at("ElementPrefix").text();
            let include_range = obj.at("IncludeRange").text();
            let parent = self.rules.ranges[target].parent;
            self.import_range_file(target, parent, &file, &include_range, &inner_prefix);
            return;
        }
        if !skip_before {
            let attr = self.new_attr(obj.get("Attributes"), prefix);
            let r = &mut self.rules.ranges[target];
            r.case_sensitive = obj.at("CaseSensitive").truthy();
            r.attr = attr;
            let allowed = obj.at("AllowedCharacters").text();
            if !allowed.is_empty() {
                r.allowed = CharSet::from_str(&allowed);
            }
            let delims = obj.at("Delimiters").text();
            if !delims.is_empty() {
                r.delimiters = CharSet::from_str(&delims);
            }
            r.close_on_any_term = false;
            r.close_on_eol = false;
            r.close_on_term = false;
            r.close_parent = false;
            r.close_required = false;
            if let Some(p) = obj.get("Properties").filter(|p| p.is_obj()) {
                r.close_on_any_term = p.at("CloseOnAnyTerm").truthy();
                r.close_on_eol = p.at("CloseOnEndOfLine").truthy();
                r.close_on_term = p.at("CloseOnTerm").truthy();
                r.close_parent = p.at("CloseParent").truthy();
                r.close_required = p.at("CloseRequired").truthy();
                r.open_bol = p.at("OpenBeginningOfLine").truthy();
                r.open_eol = p.at("OpenEndOfLine").truthy();
                r.skip_ws = p.at("SkipWhitespace").truthy();
                r.skip_ws_once = p.at("SkipWhitespaceOnce").truthy();
                r.use_delims_for_text = p.at("UseDelimitersForText").truthy();
                let alt = p.at("AlternativeClose").items();
                if !alt.is_empty() {
                    r.alt_close = alt.iter().map(|a| a.text().chars().collect()).collect();
                }
            }
            r.open_syms.clear();
            r.close_syms.clear();
            r.open_brk = Brk::Unspecified;
            r.close_brk = Brk::Unspecified;
            if let Some(tr) = obj.get("TokenRange").filter(|t| t.is_obj()) {
                r.open_syms.push(tr.at("Open").text());
                r.close_syms.push(tr.at("Close").text());
                r.open_brk = brk(&tr.at("OpenBreakType").text());
                r.close_brk = brk(&tr.at("CloseBreakType").text());
            }
        }
        let Some(sub) = obj.get("SubRules") else { return };
        for (name, val) in sub.entries() {
            match name.as_str() {
                "Range" => {
                    for item in val.items() {
                        let child = self.new_range(target);
                        self.import_range(child, item, false, prefix);
                        // 델파이는 내용을 읽은 **뒤에** 붙인다 — 포함한 규칙이 자리 표시 앞에 온다
                        self.rules.ranges[target].ranges.push(child);
                    }
                }
                "KeyList" => {
                    for item in val.items() {
                        let attr = self.new_attr(item.get("Attributes"), prefix);
                        let words: Vec<String> = item.at("Words").items().iter().map(Json::text).collect();
                        keyword_like_method(&mut self.rules.attrs[attr], &words);
                        let reserved = item.at("Type").text() == "ReservedWord";
                        self.rules.ranges[target].keylists.push(KeyList { reserved, words, attr });
                    }
                }
                "Set" => {
                    for item in val.items() {
                        let attr = self.new_attr(item.get("Attributes"), prefix);
                        let chars = CharSet::from_str(&item.at("Symbols").text());
                        self.rules.sets.push(SetRule { chars, attr, token: 0 });
                        let id = self.rules.sets.len() - 1;
                        self.rules.ranges[target].sets.push(id);
                    }
                }
                // ★모르는 키는 지나간다(데이터 파일의 주석 등)
                _ => {}
            }
        }
    }

    /// `ImportRangeFile`: 다른 정의의 MainRules 이름이 `include_range` 면 그 하위 규칙 전체를
    /// `parent` 에 더하고, 아니면 그 정의 맨 위 하위 범위 중 이름이 같은 것을 `target` 에 읽는다.
    fn import_range_file(&mut self, target: RangeId, parent: RangeId, file: &str, include_range: &str, prefix: &str) {
        if self.depth >= MAX_INCLUDE_DEPTH {
            return;
        }
        let Some(doc) = (self.loader)(file) else { return };
        let main = doc.at("Highlighter").at("MainRules");
        self.depth += 1;
        if main.at("Name").text() == include_range {
            self.import_range(parent, main, true, prefix);
        } else if let Some(sub) = main.get("SubRules") {
            'found: for (name, val) in sub.entries() {
                if name != "Range" {
                    continue;
                }
                for item in val.items() {
                    if item.at("Name").text() == include_range {
                        self.import_range(target, item, false, prefix);
                        break 'found;
                    }
                }
            }
        }
        self.depth -= 1;
    }
}

impl Rules {
    fn find_token(&self, list: &[TokId], sym: &[char]) -> Result<usize, usize> {
        list.binary_search_by(|&t| self.tokens[t].symbol.as_slice().cmp(sym))
    }

    /// `InsertTokenDefault`: 같은 글의 토큰이 있으면 그것(속성이 없을 때만 `attr`), 없으면 넣는다.
    fn insert_token_default(&mut self, owner: RangeId, tok: Tok, attr: usize) -> TokId {
        let id = match self.find_token(&self.ranges[owner].tokens, &tok.symbol) {
            Ok(pos) => self.ranges[owner].tokens[pos],
            Err(pos) => {
                self.tokens.push(tok);
                let id = self.tokens.len() - 1;
                self.ranges[owner].tokens.insert(pos, id);
                id
            }
        };
        if self.tokens[id].attr.is_none() {
            self.tokens[id].attr = Some(attr);
        }
        id
    }

    /// `InsertToken`(낱말 목록): 같은 글이 있으면 그 토큰의 속성만 바꾼다.
    fn insert_token(&mut self, owner: RangeId, tok: Tok) {
        match self.find_token(&self.ranges[owner].tokens, &tok.symbol) {
            Ok(pos) => {
                let id = self.ranges[owner].tokens[pos];
                self.tokens[id].attr = tok.attr;
            }
            Err(pos) => {
                self.tokens.push(tok);
                let id = self.tokens.len() - 1;
                self.ranges[owner].tokens.insert(pos, id);
            }
        }
    }

    fn new_token(&mut self, attr: Option<usize>) -> TokId {
        self.tokens.push(Tok { symbol: Vec::new(), attr, brk: Brk::Unspecified, open_rule: None, closing: None });
        self.tokens.len() - 1
    }

    fn new_node(&mut self, ch: char, token: Option<TokId>, brk: Brk) -> NodeId {
        self.nodes.push(Node { ch, brk, token, next: Vec::new() });
        self.nodes.len() - 1
    }

    /// `TTextEditorTokenNodeList.FindNode`: 뒤에서부터 찾는다.
    #[inline]
    pub(crate) fn find_node(&self, list: &[NodeId], c: char) -> Option<NodeId> {
        list.iter().rev().copied().find(|&n| self.nodes[n].ch == c)
    }

    fn add_token_node(&mut self, head: NodeId, rest: &[char], tok: TokId, brk: Brk) {
        let mut cur = head;
        for &c in rest {
            cur = match self.find_node(&self.nodes[cur].next, c) {
                Some(n) => n,
                None => {
                    let n = self.new_node(c, None, Brk::Unspecified);
                    self.nodes[cur].next.push(n);
                    n
                }
            };
        }
        self.nodes[cur].brk = brk;
        self.nodes[cur].token = Some(tok);
    }

    /// 처음부터 준비한다(MainRules → 아래로).
    pub(crate) fn prepare_all(&mut self) {
        self.prepare(0);
        self.resolve_kinds(0, None);
    }

    /// `TTextEditorRange.Prepare`.
    fn prepare(&mut self, r: RangeId) {
        let attr = self.ranges[r].attr;
        let default_token = self.new_token(Some(attr));
        let delim_token = self.new_token(Some(attr));
        self.ranges[r].default_token = default_token;
        self.ranges[r].delim_token = delim_token;
        self.ranges[r].delimiters = self.ranges[r].delimiters.union(ABSOLUTE);

        let children = self.ranges[r].ranges.clone();
        for child in children {
            let (open_syms, open_brk, close_syms, close_brk, child_attr) = {
                let c = &self.ranges[child];
                (c.open_syms.clone(), c.open_brk, c.close_syms.clone(), c.close_brk, c.attr)
            };
            for (i, open) in open_syms.iter().enumerate() {
                let open_tok = Tok { symbol: open.chars().collect(), attr: None, brk: open_brk, open_rule: None, closing: None };
                let tok = self.insert_token_default(r, open_tok, child_attr);
                self.tokens[tok].open_rule = Some(child);
                let close = close_syms.get(i).cloned().unwrap_or_default();
                let close_tok = Tok { symbol: close.chars().collect(), attr: None, brk: close_brk, open_rule: None, closing: None };
                let closing = self.insert_token_default(child, close_tok, child_attr);
                self.tokens[tok].closing = Some(closing);
            }
            self.prepare(child);
        }

        for k in 0..self.ranges[r].keylists.len() {
            let (words, kattr) = {
                let kl = &self.ranges[r].keylists[k];
                (kl.words.clone(), kl.attr)
            };
            for w in words {
                let tok = Tok { symbol: w.chars().collect(), attr: Some(kattr), brk: Brk::Unspecified, open_rule: None, closing: None };
                self.insert_token(r, tok);
            }
        }

        let case_sensitive = self.ranges[r].case_sensitive;
        let delims = self.ranges[r].delimiters;
        let mut symbols = vec![0u32; 256];
        let mut parsers: Vec<Parser> = Vec::new();
        let tokens = self.ranges[r].tokens.clone();
        for tok in tokens {
            let sym = self.tokens[tok].symbol.clone();
            let Some(&first) = sym.first() else { continue };
            let mut b = if delims.has(first) {
                Brk::Any
            } else if self.tokens[tok].brk != Brk::Unspecified {
                self.tokens[tok].brk
            } else {
                Brk::Term
            };
            let ch = if case_sensitive { first } else { case_upper(first) };
            if (ch as u32) <= 255 {
                let slot = ch as usize;
                if symbols[slot] == 0 {
                    let head_tok = if sym.len() == 1 { tok } else { default_token };
                    let head = self.new_node(first, Some(head_tok), b);
                    parsers.push(Parser { head: Some(head), sets: Vec::new() });
                    symbols[slot] = parsers.len() as u32 + 1;
                }
                if delims.has(sym[sym.len() - 1]) {
                    b = Brk::Any;
                }
                if sym.len() != 1
                    && let Some(head) = parsers[symbols[slot] as usize - 2].head
                {
                    let rest: Vec<char> =
                        sym[1..].iter().map(|&c| if case_sensitive { c } else { string_upper(c) }).collect();
                    self.add_token_node(head, &rest, tok, b);
                }
            }
        }

        let set_ids = self.ranges[r].sets.clone();
        for &s in &set_ids {
            let sattr = self.sets[s].attr;
            let t = self.new_token(Some(sattr));
            self.sets[s].token = t;
        }
        if !set_ids.is_empty() {
            for i in 0u32..=255 {
                let c = char::from_u32(i).unwrap_or('\0');
                let a = if case_sensitive { c } else { case_upper(c) };
                let slot = a as usize;
                for &s in &set_ids {
                    if !self.sets[s].chars.has(a) {
                        continue;
                    }
                    if symbols[slot] == 0 {
                        parsers.push(Parser { head: None, sets: vec![s] });
                        symbols[slot] = parsers.len() as u32 + 1;
                    } else {
                        let sets = &mut parsers[symbols[slot] as usize - 2].sets;
                        if !sets.contains(&s) {
                            sets.push(s);
                        }
                    }
                }
            }
        }
        for (i, slot) in symbols.iter_mut().enumerate() {
            if *slot == 0 {
                let c = char::from_u32(i as u32).unwrap_or('\0');
                *slot = if delims.has(c) { 1 } else { 0 };
            }
        }
        let range = &mut self.ranges[r];
        range.symbols = symbols;
        range.parsers = parsers;
    }

    /// 속성의 `ParentForeground` 를 풀어 종류를 정한다(`UpdateAttributes`).
    fn resolve_kinds(&mut self, r: RangeId, parent: Option<RangeId>) {
        let own = self.ranges[r].attr;
        let parent_kind = parent.map(|p| self.attrs[self.ranges[p].attr].kind);
        self.set_kind(own, parent_kind);
        let range_kind = self.attrs[own].kind;
        let kls: Vec<usize> = self.ranges[r].keylists.iter().map(|k| k.attr).collect();
        for a in kls {
            self.set_kind(a, Some(range_kind));
        }
        let sets: Vec<usize> = self.ranges[r].sets.iter().map(|&s| self.sets[s].attr).collect();
        for a in sets {
            self.set_kind(a, Some(range_kind));
        }
        for child in self.ranges[r].ranges.clone() {
            self.resolve_kinds(child, Some(r));
        }
    }

    fn set_kind(&mut self, a: usize, parent_kind: Option<TokenKind>) {
        let attr = &mut self.attrs[a];
        attr.kind = match parent_kind {
            Some(k) if attr.parent_fg => k,
            _ => TokenKind::from_element(&attr.element),
        };
    }

    /// 토큰의 종류(속성이 없으면 보통 글).
    #[inline]
    pub(crate) fn token_kind(&self, t: TokId) -> TokenKind {
        self.tokens[t].attr.map(|a| self.attrs[a].kind).unwrap_or(TokenKind::Plain)
    }

    /// YAML: MainRules 의 ReservedWord 낱말 목록을 지우고(`ClearReservedWords`) `words` 를 더한다.
    pub(crate) fn replace_reserved_words(&mut self, words: Vec<String>) {
        self.ranges[0].keylists.retain(|k| !k.reserved);
        if !words.is_empty() {
            self.attrs.push(Attr { element: "ReservedWord".into(), parent_fg: false, escape: None, kind: TokenKind::ReservedWord });
            let attr = self.attrs.len() - 1;
            self.ranges[0].keylists.push(KeyList { reserved: true, words, attr });
        }
    }
}

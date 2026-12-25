//! 토큰 종류 = 델파이 강조 정의의 요소(`Attributes.Element`) 이름.

/// 강조 정의가 토큰에 붙이는 요소. 델파이 `TElement` 의 이름 하나에 하나씩.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TokenKind {
    /// 보통 글(`Editor`, 또는 모르는 요소). 강조 결과에는 나오지 않는다.
    Plain,
    AssemblerComment,
    AssemblerReservedWord,
    Attribute,
    Character,
    Comment,
    CommentTagBang,
    CommentTagQuestion,
    CommentTagStar,
    CommentTagTodo,
    Directive,
    HexNumber,
    HighlightedBlock,
    HighlightedBlockSymbol,
    LogicalOperator,
    Method,
    MethodItalic,
    MethodName,
    Number,
    ReservedWord,
    String,
    Symbol,
    Value,
    WebLink,
}

/// (요소 이름, 종류). 요소 이름은 델파이 `TElement` 상수 그대로.
const ELEMENTS: &[(&str, TokenKind)] = &[
    ("AssemblerComment", TokenKind::AssemblerComment),
    ("AssemblerReservedWord", TokenKind::AssemblerReservedWord),
    ("Attribute", TokenKind::Attribute),
    ("Character", TokenKind::Character),
    ("Comment", TokenKind::Comment),
    ("CommentTagBang", TokenKind::CommentTagBang),
    ("CommentTagQuestion", TokenKind::CommentTagQuestion),
    ("CommentTagStar", TokenKind::CommentTagStar),
    ("CommentTagTodo", TokenKind::CommentTagTodo),
    ("Directive", TokenKind::Directive),
    ("Editor", TokenKind::Plain),
    ("HexNumber", TokenKind::HexNumber),
    ("HighlightedBlock", TokenKind::HighlightedBlock),
    ("HighlightedBlockSymbol", TokenKind::HighlightedBlockSymbol),
    ("LogicalOperator", TokenKind::LogicalOperator),
    ("Method", TokenKind::Method),
    ("MethodItalic", TokenKind::MethodItalic),
    ("MethodName", TokenKind::MethodName),
    ("Number", TokenKind::Number),
    ("ReservedWord", TokenKind::ReservedWord),
    ("String", TokenKind::String),
    ("Symbol", TokenKind::Symbol),
    ("Value", TokenKind::Value),
    ("WebLink", TokenKind::WebLink),
];

impl TokenKind {
    /// 요소 이름 → 종류. 포함 정의의 접두어(`ElementPrefix`, 예: `codeString`)는 떼고 본다:
    /// 이름이 아는 요소로 **끝나면** 그 요소(가장 긴 것). 모르면 [`TokenKind::Plain`].
    pub fn from_element(name: &str) -> TokenKind {
        if let Some((_, k)) = ELEMENTS.iter().find(|(n, _)| *n == name) {
            return *k;
        }
        ELEMENTS
            .iter()
            .filter(|(n, _)| name.len() > n.len() && name.ends_with(n))
            .max_by_key(|(n, _)| n.len())
            .map(|(_, k)| *k)
            .unwrap_or(TokenKind::Plain)
    }

    /// 요소 이름(델파이 `TElement`). `Plain` 은 `Editor`.
    pub fn element(self) -> &'static str {
        ELEMENTS.iter().find(|(_, k)| *k == self).map(|(n, _)| *n).unwrap_or("Editor")
    }

    /// 에디터 하이라이트 이름(tree-sitter 캡처 이름 꼴: `keyword`·`string` …)으로.
    ///
    /// 앱 테마의 구문 색(`lumi-theme` → gpui-component `HighlightTheme`)이 tree-sitter 언어와
    /// 같은 이름으로 색을 준다 — 그래서 tree-sitter 로 칠한 블록과 이 엔진으로 칠한 블록이
    /// 같은 팔레트를 쓴다. `Plain` 은 `None`(칠하지 않음).
    pub fn capture_name(self) -> Option<&'static str> {
        Some(match self {
            TokenKind::Plain => return None,
            TokenKind::ReservedWord | TokenKind::AssemblerReservedWord | TokenKind::LogicalOperator => "keyword",
            TokenKind::Comment
            | TokenKind::AssemblerComment
            | TokenKind::CommentTagBang
            | TokenKind::CommentTagQuestion
            | TokenKind::CommentTagStar
            | TokenKind::CommentTagTodo => "comment",
            TokenKind::String | TokenKind::Character => "string",
            TokenKind::Number | TokenKind::HexNumber => "number",
            TokenKind::Symbol | TokenKind::HighlightedBlockSymbol => "punctuation",
            TokenKind::Method | TokenKind::MethodName | TokenKind::MethodItalic => "function",
            TokenKind::Directive => "preproc",
            TokenKind::Attribute => "attribute",
            TokenKind::Value => "constant",
            TokenKind::WebLink => "link_uri",
            // `asm … end` 같은 다른 언어 덩이의 바탕: 편집기 글자색
            TokenKind::HighlightedBlock => "embedded",
        })
    }

    /// [`Self::capture_name`] 에 토큰 글을 더 보고 tree-sitter 언어와 같은 이름으로 맞춘다(2026-11-12, 같은 뜻 = 같은 색):
    /// - 문서 주석(`///`·`/** … */`·VB `'''`) → `comment.doc`(Rust·JS·Java 의 tree-sitter 문서 주석과 같은 색).
    /// - 기호로 된 논리 연산자(SQL `=`·`<>` …) → `operator`(낱말 `AND`·`OR` 는 그대로 `keyword`).
    pub fn capture_name_in(self, text: &str) -> Option<&'static str> {
        match self {
            TokenKind::Comment if is_doc_comment(text) => Some("comment.doc"),
            TokenKind::LogicalOperator if !text.chars().any(char::is_alphabetic) => Some("operator"),
            _ => self.capture_name(),
        }
    }
}

/// `///`(`////` 아님)·`/**`(`/**/` 아님)·VB `'''`(`''''` 아님)로 여는 주석.
fn is_doc_comment(text: &str) -> bool {
    (text.starts_with("///") && !text.starts_with("////"))
        || (text.starts_with("/**") && !text.starts_with("/**/"))
        || (text.starts_with("'''") && !text.starts_with("''''"))
}

#[cfg(test)]
mod tests {
    use super::TokenKind;

    #[test]
    fn prefixed_elements() {
        assert_eq!(TokenKind::from_element("String"), TokenKind::String);
        assert_eq!(TokenKind::from_element("codeString"), TokenKind::String);
        assert_eq!(TokenKind::from_element("codeEditor"), TokenKind::Plain);
        assert_eq!(TokenKind::from_element("codeMethodName"), TokenKind::MethodName);
        assert_eq!(TokenKind::from_element(""), TokenKind::Plain);
        assert_eq!(TokenKind::from_element("Whatever"), TokenKind::Plain);
        assert_eq!(TokenKind::MethodName.element(), "MethodName");
    }

    #[test]
    fn capture_names_look_at_the_text() {
        assert_eq!(TokenKind::Comment.capture_name_in("/// 문서"), Some("comment.doc"));
        assert_eq!(TokenKind::Comment.capture_name_in("/** 문서 */"), Some("comment.doc"));
        assert_eq!(TokenKind::Comment.capture_name_in("//// 구분선"), Some("comment"));
        assert_eq!(TokenKind::Comment.capture_name_in("/**/"), Some("comment"));
        assert_eq!(TokenKind::Comment.capture_name_in("// 보통"), Some("comment"));
        assert_eq!(TokenKind::Comment.capture_name_in("''' <summary>"), Some("comment.doc"));
        assert_eq!(TokenKind::Comment.capture_name_in("' 보통"), Some("comment"));
        assert_eq!(TokenKind::LogicalOperator.capture_name_in("<>"), Some("operator"));
        assert_eq!(TokenKind::LogicalOperator.capture_name_in("AND"), Some("keyword"));
        assert_eq!(TokenKind::Plain.capture_name_in("x"), None);
    }
}

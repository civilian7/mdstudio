//! 영→한 교정에서 "이건 영어다"를 가리는 낱말 목록.
//!
//! 라이선스가 분명한 작은 영어 낱말 목록 크레이트를 찾지 못해(로컬 레지스트리·검색) 두 가지를 합친다:
//! - [`COMMON_ENGLISH`]: 직접 적은 자주 쓰는 영어 낱말(기능어·코드 주석에 흔한 낱말). 두벌식으로 완성 음절이 되는 꼴
//!   (`rock` → `개차`, `to` → `새`)이 특히 위험해 그런 낱말을 빠짐없이 넣으려 했다.
//! - 앱이 가진 영어 글(영어 도움말·영어 문구 카탈로그·JS 레퍼런스 영어 설명)에서 [`EnglishWords::add_text`]로 모은 낱말.
//!
//! 굴절형은 줄기로 본다(`rocks`·`rocked`·`rocking` → `rock`).

use std::collections::HashSet;

/// 직접 적은 자주 쓰는 영어 낱말(소문자).
pub const COMMON_ENGLISH: &[&str] = &[
    // 기능어·대명사·조동사
    "a", "an", "the", "to", "of", "in", "on", "at", "by", "for", "from", "with", "as", "is", "are", "was", "were", "be", "been", "being",
    "am", "do", "does", "did", "done", "doing", "go", "goes", "gone", "went", "so", "no", "not", "nor", "or", "and", "but", "if", "then",
    "else", "than", "that", "this", "these", "those", "there", "here", "where", "when", "what", "which", "who", "whom", "whose", "why",
    "how", "it", "its", "he", "she", "we", "you", "they", "me", "him", "her", "us", "them", "my", "your", "our", "their", "his", "mine",
    "yours", "ours", "theirs", "can", "could", "will", "would", "shall", "should", "may", "might", "must", "have", "has", "had", "having",
    "get", "gets", "got", "make", "made", "take", "took", "see", "saw", "seen", "say", "said", "use", "used", "using", "new", "old", "all",
    "any", "some", "each", "every", "both", "few", "more", "most", "less", "least", "many", "much", "own", "same", "such", "only", "also",
    "just", "very", "too", "now", "yet", "still", "even", "ever", "never", "always", "often", "again", "once", "up", "down", "out", "off",
    "over", "under", "into", "onto", "upon", "about", "above", "below", "after", "before", "since", "until", "while", "during", "per",
    "via", "vs", "etc", "eg", "ie", "ok", "okay", "yes", "hi", "hello", "bye",
    // 코드 주석·문서에 흔한 낱말
    "todo", "fixme", "note", "hack", "xxx", "bug", "fix", "fixed", "temp", "test", "tests", "demo", "sample", "example", "data", "date",
    "time", "type", "name", "value", "key", "id", "code", "list", "item", "row", "rows", "col", "column", "table", "view", "index", "user",
    "users", "order", "orders", "customer", "product", "price", "total", "count", "sum", "max", "min", "avg", "first", "last", "next",
    "prev", "previous", "start", "end", "begin", "stop", "run", "read", "write", "load", "save", "open", "close", "check", "keep",
    "drop", "add", "remove", "delete", "update", "insert", "select", "query", "join", "left", "right", "inner", "outer", "group", "sort",
    "filter", "limit", "page", "size", "rock", "star", "world", "word", "words", "work", "works", "role", "rule", "rules", "case", "cases",
    "base", "core", "file", "files", "path", "line", "lines", "text", "char", "string", "number", "int", "float", "bool", "true", "false",
    "null", "none", "nil", "empty", "error", "errors", "warn", "warning", "info", "debug", "trace", "log", "logs", "step", "steps", "part",
    "parts", "pass", "fail", "failed", "slow", "fast", "good", "bad", "big", "small", "long", "short", "high", "low", "top", "bottom",
    "side", "main", "copy", "move", "show", "hide", "help", "here", "tool", "tools", "sql", "api", "url", "http", "https", "json", "xml",
    "csv", "utf", "ascii", "unicode", "korean", "english", "go", "rust", "java", "python", "node", "deno", "react", "vue", "web", "app",
    "apps", "dev", "prod", "local", "remote", "server", "client", "host", "port", "auth", "login", "token", "secret", "role", "admin",
    "root", "home", "dear", "sorry", "thanks", "thank", "please", "well", "wait", "later", "soon", "today", "tomorrow", "yesterday",
];

/// 영어 낱말 집합(소문자).
#[derive(Debug, Clone, Default)]
pub struct EnglishWords {
    words: HashSet<String>,
}

impl EnglishWords {
    pub fn new() -> Self {
        Self::default()
    }

    /// [`COMMON_ENGLISH`]만 든 집합.
    pub fn common() -> Self {
        let mut w = Self::new();
        for s in COMMON_ENGLISH {
            w.add(s);
        }
        w
    }

    pub fn add(&mut self, word: &str) {
        if word.len() >= 2 && word.chars().all(|c| c.is_ascii_alphabetic()) {
            self.words.insert(word.to_ascii_lowercase());
        }
    }

    /// 영어 글에서 낱말을 모은다(영문자만 이어진 것, 두 글자 이상). 글 안 한글 따위는 건너뛴다.
    pub fn add_text(&mut self, text: &str) {
        for w in text.split(|c: char| !c.is_ascii_alphabetic()) {
            self.add(w);
        }
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// 영어 낱말이다(대소문자 무시, 굴절형 `-s`·`-es`·`-ed`·`-ing`·`-ly`는 줄기로도 본다).
    pub fn contains(&self, word: &str) -> bool {
        let w = word.to_ascii_lowercase();
        if self.words.contains(&w) {
            return true;
        }
        ["s", "es", "ed", "d", "ing", "ly", "er"].iter().any(|suf| w.strip_suffix(suf).is_some_and(|stem| stem.len() >= 2 && self.words.contains(stem)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_and_text() {
        let mut e = EnglishWords::common();
        assert!(e.contains("Rocks") && e.contains("rocked") && e.contains("TODO"));
        assert!(!e.contains("gksrmf"));
        e.add_text("Connects to a data source — 데이터 소스에 연결");
        assert!(e.contains("connects") && e.contains("source"));
        assert!(!e.contains("데이터"));
    }
}

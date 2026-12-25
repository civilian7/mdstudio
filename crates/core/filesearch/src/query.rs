//! 찾을 글 해석: 이름 비교기(부분 일치·마스크·정규식·낱말)와 내용 비교기(`grep-regex`), 포함/제외 glob, 루트 검사.

use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use ignore::overrides::{Override, OverrideBuilder};

use crate::{Mode, Options, Request};

/// 시작하지 못한 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryError {
    /// 찾을 글이 비었다(이름 찾기는 포함 glob 이 있으면 빈 글 = 모두).
    Empty,
    /// 정규식 오류(메시지).
    BadRegex(String),
    /// glob 오류(그 glob).
    BadGlob(String),
    /// 찾을 폴더가 없다.
    NoRoots,
    /// 폴더가 아니거나 없다.
    NotDir(PathBuf),
    /// 막은 경로(시스템·자격 증명 폴더) 안이다.
    Blocked(PathBuf),
    /// 스레드를 띄우지 못함 등.
    Io(String),
}

impl fmt::Display for QueryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "empty query"),
            Self::BadRegex(m) => write!(f, "bad regex: {m}"),
            Self::BadGlob(g) => write!(f, "bad glob: {g}"),
            Self::NoRoots => write!(f, "no folder to search"),
            Self::NotDir(p) => write!(f, "not a folder: {}", p.display()),
            Self::Blocked(p) => write!(f, "blocked folder: {}", p.display()),
            Self::Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for QueryError {}

/// 이름 비교기.
#[derive(Clone, Debug)]
pub enum NameMatcher {
    /// 모두(빈 글 + 포함 glob).
    All,
    /// 마스크(`*.sql;*.js`).
    Masks(GlobSet),
    /// 부분 일치·정규식·낱말(모두 정규식으로 만든다).
    Regex(regex::Regex),
}

impl NameMatcher {
    /// 맞으면 `Some(일치 범위)`(마스크·모두는 범위 없음), 아니면 `None`.
    pub fn find(&self, name: &str) -> Option<Option<Range<usize>>> {
        match self {
            Self::All => Some(None),
            Self::Masks(set) => set.is_match(name).then_some(None),
            Self::Regex(re) => re.find(name).map(|m| Some(m.range())),
        }
    }
}

/// `;`·`,`로 나눈 glob 목록(빈 칸 뺌).
pub fn split_globs(text: &str) -> Vec<String> {
    text.split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// 이름 찾기에서 마스크로 볼 글인가(정규식이 아니고 `*`·`?`가 있음).
pub fn is_mask(query: &str, opt: &Options) -> bool {
    !opt.regex && (query.contains('*') || query.contains('?'))
}

/// 정규식 글: 글자 그대로면 이스케이프, 낱말 단위면 `\b…\b`.
fn pattern(query: &str, opt: &Options) -> String {
    let core = if opt.regex { query.to_string() } else { regex::escape(query) };
    if opt.whole_word { format!(r"\b(?:{core})\b") } else { core }
}

/// 이름 비교기를 만든다.
pub fn name_matcher(query: &str, opt: &Options) -> Result<NameMatcher, QueryError> {
    let q = query.trim();
    if q.is_empty() {
        return if opt.include.trim().is_empty() { Err(QueryError::Empty) } else { Ok(NameMatcher::All) };
    }
    if is_mask(q, opt) {
        let mut b = GlobSetBuilder::new();
        for g in split_globs(q) {
            let glob = GlobBuilder::new(&g).case_insensitive(!opt.case_sensitive).literal_separator(true).build().map_err(|_| QueryError::BadGlob(g.clone()))?;
            b.add(glob);
        }
        return b.build().map(NameMatcher::Masks).map_err(|e| QueryError::BadGlob(e.to_string()));
    }
    regex::RegexBuilder::new(&pattern(q, opt))
        .case_insensitive(!opt.case_sensitive)
        .size_limit(1 << 22)
        .build()
        .map(NameMatcher::Regex)
        .map_err(|e| QueryError::BadRegex(e.to_string()))
}

/// 내용 비교기. 보통은 줄 단위(줄을 넘는 일치 없음), `regex && multiline`이면 여러 줄 모드(`grep-regex` `multi_line`:
/// `^`·`$`가 줄마다, 줄 끝 문자를 막지 않음 — 글 전체에 맞춘다, `content::search_file`).
pub fn content_matcher(query: &str, opt: &Options) -> Result<RegexMatcher, QueryError> {
    if query.is_empty() {
        return Err(QueryError::Empty);
    }
    let mut b = RegexMatcherBuilder::new();
    b.case_insensitive(!opt.case_sensitive).word(opt.whole_word).fixed_strings(!opt.regex);
    if opt.regex && opt.multiline {
        // crlf 는 `$`가 CRLF 앞에서도 맞게 하지만 줄 끝 문자를 정해 버리므로 다시 없앤다(차례가 중요, grep-regex 문서)
        b.multi_line(true).crlf(true).line_terminator(None);
    } else {
        b.line_terminator(Some(b'\n'));
    }
    b.build(query).map_err(|e| QueryError::BadRegex(e.to_string()))
}

/// 포함/제외 glob → `ignore` 덮어쓰기(루트 기준). 대소문자는 늘 무시한다(Windows 파일 이름과 같게).
pub fn overrides(root: &Path, opt: &Options) -> Result<Override, QueryError> {
    let mut b = OverrideBuilder::new(root);
    let _ = b.case_insensitive(true);
    for g in split_globs(&opt.include) {
        b.add(&g).map_err(|_| QueryError::BadGlob(g.clone()))?;
    }
    for g in split_globs(&opt.exclude) {
        let line = format!("!{}", g.trim_start_matches('!'));
        b.add(&line).map_err(|_| QueryError::BadGlob(g.clone()))?;
    }
    b.build().map_err(|e| QueryError::BadGlob(e.to_string()))
}

/// `path`가 `prefix` 아래(같음 포함)인가. Windows 는 대소문자 무시.
pub fn is_under(path: &Path, prefix: &Path) -> bool {
    if cfg!(windows) {
        let mut a = path.components();
        for c in prefix.components() {
            match a.next() {
                Some(x) if x.as_os_str().to_string_lossy().to_lowercase() == c.as_os_str().to_string_lossy().to_lowercase() => {}
                _ => return false,
            }
        }
        true
    } else {
        path.starts_with(prefix)
    }
}

/// 찾을 루트 하나.
#[derive(Clone, Debug)]
pub struct Root {
    pub path: PathBuf,
    pub overrides: Override,
}

/// 검사를 마친 요청.
#[derive(Clone, Debug)]
pub struct Prepared {
    pub roots: Vec<Root>,
    pub blocked: Arc<Vec<PathBuf>>,
    pub name: NameMatcher,
    pub content: Option<RegexMatcher>,
}

impl Prepared {
    pub fn new(req: &Request) -> Result<Self, QueryError> {
        let (name, content) = match req.mode {
            Mode::Name => (name_matcher(&req.query, &req.options)?, None),
            Mode::Content => (NameMatcher::All, Some(content_matcher(&req.query, &req.options)?)),
        };
        if req.roots.is_empty() {
            return Err(QueryError::NoRoots);
        }
        let blocked: Vec<PathBuf> = req.blocked.iter().map(|b| dunce::simplified(b).to_path_buf()).collect();
        // 실제 경로로(링크·대소문자), 겹치는 루트는 바깥 것만
        let mut real: Vec<PathBuf> = Vec::new();
        for r in &req.roots {
            let p = dunce::canonicalize(r).map_err(|_| QueryError::NotDir(r.clone()))?;
            if !p.is_dir() {
                return Err(QueryError::NotDir(r.clone()));
            }
            if blocked.iter().any(|b| is_under(&p, b)) {
                return Err(QueryError::Blocked(r.clone()));
            }
            real.push(p);
        }
        real.sort_by_key(|p| p.components().count());
        let mut kept: Vec<PathBuf> = Vec::new();
        for p in real {
            if !kept.iter().any(|k| is_under(&p, k)) {
                kept.push(p);
            }
        }
        let roots = kept.into_iter().map(|path| overrides(&path, &req.options).map(|overrides| Root { path, overrides })).collect::<Result<_, _>>()?;
        Ok(Self { roots, blocked: Arc::new(blocked), name, content })
    }
}

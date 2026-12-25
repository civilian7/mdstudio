//! 링크 읽기·고치기·검사. 원본 `LumiMD.LinkScan`(문서 링크 뽑기)·`LumiMD.LinkResolve`(파일 대상·확장자)·
//! `LumiMD.LinkForm`(캐럿의 `[글](주소 "제목")` 고치기).
//!
//! 규칙(원본):
//! - 문법의 기준은 미리보기다. **코드 안의 링크는 세지 않는다**(울타리·인라인 코드를 같은 길이 공백으로 지우고 훑는다).
//! - 위키링크(`[[이름|별칭#제목^블록]]`)는 이름만. 그림(`![[a.png]]`)·문서가 아닌 확장자는 뺀다. `v1.2 회의`의 `.2 회의`는 확장자가 아니다.
//! - 파일 링크는 `.md`·`.markdown`만(문서 그래프용). 스킴(`https:` 두 글자 이상)은 파일이 아니고, `C:\`의 콜론은 드라이브다.
//! - 퍼센트 인코딩을 푼다. `<…>`로 감싼 주소는 공백을 담을 수 있다.
//!
//! 여기에 더한 것(원본의 「문제」 패널 일부): [`broken_refs`]는 **로컬 그림·파일 링크**가 디스크에 있는지 본다(네트워크 없음).

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::image::is_image_name;

static WIKI: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(!?)\[\[([^\[\]\n]+?)\]\]").unwrap_or_else(|_| unreachable!()));
static FILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[^\[\]\n]*\]\(\s*(?:<([^>\n]+)>|([^)\s]+))").unwrap_or_else(|_| unreachable!()));

/// 링크 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RawKind {
    Wiki,
    Embed,
    File,
}

impl RawKind {
    pub fn name(self) -> &'static str {
        match self {
            RawKind::Wiki => "wiki",
            RawKind::Embed => "embed",
            RawKind::File => "file",
        }
    }
}

/// 문서에 적힌 링크 하나(아직 파일로 풀지 않은 것).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawLink {
    pub kind: RawKind,
    pub target: String,
    /// 줄(0부터).
    pub line: usize,
    pub anchor: String,
}

/// 이름의 확장자(점 포함, 없으면 빈 글). 경로 구분자 뒤의 점만.
pub fn safe_extension(name: &str) -> &str {
    let slash = name.rfind(['\\', '/']);
    match name.rfind('.') {
        Some(d) if slash.is_none_or(|s| d > s) => &name[d..],
        _ => "",
    }
}

/// `%XX`를 UTF-8 로 푼다(풀 수 없으면 원문).
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

/// 링크 주소 → 파일 대상(스킴·`#`만 있는 것은 `None`). 퍼센트 인코딩을 푼다.
pub fn file_target(href: &str) -> Option<String> {
    if href.is_empty() || href.starts_with("sc-wiki:") || href.starts_with('#') {
        return None;
    }
    if let Some(colon) = href.find(':')
        && colon > 1
        && href[..colon].chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    Some(percent_decode(href))
}

fn fence_open(line: &str) -> Option<(char, usize)> {
    let indent = line.bytes().take_while(|&b| b == b' ').count();
    if indent > 3 || indent >= line.len() {
        return None;
    }
    let c = line[indent..].chars().next()?;
    if c != '`' && c != '~' {
        return None;
    }
    let run = line[indent..].chars().take_while(|&x| x == c).count();
    if run < 3 || (c == '`' && line[indent + run..].contains('`')) {
        return None;
    }
    Some((c, run))
}

fn fence_close(line: &str, c: char, len: usize) -> bool {
    let t = line.trim();
    t.chars().count() >= len && t.chars().all(|x| x == c)
}

/// 인라인 코드 구간을 같은 길이(바이트)의 공백으로. 짝 없는 백틱은 그대로.
pub fn blank_inline_code(line: &str) -> String {
    let mut b = line.as_bytes().to_vec();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let run = b[i..].iter().take_while(|&&x| x == b'`').count();
        let mut j = i + run;
        let mut close = None;
        while j < b.len() {
            if b[j] != b'`' {
                j += 1;
                continue;
            }
            let other = b[j..].iter().take_while(|&&x| x == b'`').count();
            if other == run {
                close = Some(j);
                break;
            }
            j += other;
        }
        match close {
            None => i += run,
            Some(c) => {
                let end = c + run;
                b[i..end].fill(b' ');
                i = end;
            }
        }
    }
    String::from_utf8(b).unwrap_or_else(|_| line.to_string())
}

/// 코드(울타리·인라인)를 지운 글 — 길이와 줄 차례는 그대로.
pub fn blank_code(text: &str) -> String {
    let mut st: Option<(char, usize)> = None;
    text.split('\n')
        .map(|l| {
            if let Some((c, n)) = st {
                if fence_close(l, c, n) {
                    st = None;
                }
                return " ".repeat(l.len());
            }
            if let Some(o) = fence_open(l) {
                st = Some(o);
                return " ".repeat(l.len());
            }
            blank_inline_code(l)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn anchor_of(raw: &str, wiki: bool) -> String {
    let t = if wiki { raw.split('|').next().unwrap_or("") } else { raw };
    t.find('#').map(|h| t[h + 1..].trim().to_string()).unwrap_or_default()
}

fn bare_name(raw: &str) -> String {
    let mut s = raw;
    for m in ['|', '#', '^'] {
        if let Some(i) = s.find(m) {
            s = &s[..i];
        }
    }
    s.trim().to_string()
}

fn is_doc_ext(ext: &str) -> bool {
    ext.eq_ignore_ascii_case(".md") || ext.eq_ignore_ascii_case(".markdown")
}

fn is_wiki_doc_name(name: &str) -> bool {
    if is_image_name(name) {
        return false;
    }
    let ext = safe_extension(name);
    if ext.is_empty() || is_doc_ext(ext) || ext.eq_ignore_ascii_case(".txt") {
        return true;
    }
    let body = &ext[1..];
    !(1..=5).contains(&body.len()) || !body.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn wiki_link(m: &regex::Captures) -> Option<RawLink> {
    let inner = m.get(2)?.as_str();
    let name = bare_name(inner);
    if name.is_empty() || !is_wiki_doc_name(&name) {
        return None;
    }
    let kind = if m.get(1).is_some_and(|g| g.as_str() == "!") { RawKind::Embed } else { RawKind::Wiki };
    Some(RawLink { kind, target: name, line: 0, anchor: anchor_of(inner, true) })
}

fn file_link(m: &regex::Captures) -> Option<RawLink> {
    let href = m.get(1).or_else(|| m.get(2))?.as_str();
    let mut path = file_target(href)?;
    let anchor = anchor_of(&path, false);
    for mark in ['#', '^'] {
        if let Some(i) = path.find(mark) {
            path.truncate(i);
        }
    }
    let path = path.trim().to_string();
    if path.is_empty() || !is_doc_ext(safe_extension(&path)) {
        return None;
    }
    Some(RawLink { kind: RawKind::File, target: path, line: 0, anchor })
}

/// `[`로 시작한 일치가 `!`·`[` 뒤면 그림·위키의 안쪽이라 링크가 아니다.
fn preceded_by_bang_or_bracket(text: &str, start: usize) -> bool {
    start > 0 && matches!(text.as_bytes()[start - 1], b'!' | b'[')
}

/// 다른 문서를 가리키는 링크를 나온 차례로(원본 `MdExtractLinks`).
pub fn extract_links(text: &str) -> Vec<RawLink> {
    let t = blank_code(&text.replace('\r', " "));
    let mut placed: Vec<(usize, RawLink)> = Vec::new();
    for m in WIKI.captures_iter(&t) {
        if let Some(l) = wiki_link(&m) {
            placed.push((m.get(0).map_or(0, |g| g.start()), l));
        }
    }
    for m in FILE.captures_iter(&t) {
        let start = m.get(0).map_or(0, |g| g.start());
        if preceded_by_bang_or_bracket(&t, start) {
            continue;
        }
        if let Some(l) = file_link(&m) {
            placed.push((start, l));
        }
    }
    placed.sort_by_key(|(p, _)| *p);
    placed
        .into_iter()
        .map(|(p, mut l)| {
            l.line = t[..p].bytes().filter(|&b| b == b'\n').count();
            l
        })
        .collect()
}

/// 한 줄의 그 칸(글자 차례, 0부터)에 걸친 문서 링크(원본 `MdLinkAt`).
pub fn link_at(line: &str, col: usize) -> Option<RawLink> {
    let t = blank_inline_code(line);
    let at = t.char_indices().nth(col).map_or(t.len(), |(i, _)| i);
    for m in WIKI.captures_iter(&t) {
        let g = m.get(0)?;
        if at < g.start() || at >= g.end() {
            continue;
        }
        return wiki_link(&m);
    }
    for m in FILE.captures_iter(&t) {
        let g = m.get(0)?;
        if preceded_by_bang_or_bracket(&t, g.start()) || at < g.start() || at > g.end() {
            continue;
        }
        return file_link(&m);
    }
    None
}

// ───────────────────────── 캐럿의 인라인 링크·그림 고치기 ─────────────────────────

/// `[글](주소 "제목")` 또는 `![대체](주소 "제목")` 하나.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct InlineLink {
    /// 그림이면 `true`(`!`로 시작).
    pub image: bool,
    pub text: String,
    pub url: String,
    pub title: String,
    /// 원문 바이트 범위(글 전체 기준).
    pub range: std::ops::Range<usize>,
}

static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(!?)\[((?:\\.|[^\]\\\n])*)\]\(\s*(<[^>\n]*>|[^\s)]*)(?:\s+"((?:\\.|[^"\\\n])*)")?\s*\)"#).unwrap_or_else(|_| unreachable!())
});

/// 캐럿(바이트)이 든 인라인 링크·그림(코드 안은 아님). 같은 줄 안에서만 찾는다.
pub fn inline_at(text: &str, caret: usize) -> Option<InlineLink> {
    let mut caret = caret.min(text.len());
    while !text.is_char_boundary(caret) {
        caret -= 1;
    }
    let ls = text[..caret].rfind('\n').map_or(0, |i| i + 1);
    let le = text[caret..].find('\n').map_or(text.len(), |i| caret + i);
    let line = blank_inline_code(&text[ls..le]);
    for m in INLINE.captures_iter(&line) {
        let g = m.get(0)?;
        if caret < ls + g.start() || caret > ls + g.end() {
            continue;
        }
        // 지운 줄이 아니라 원문에서 꺼낸다(코드 지우기는 인라인 코드 바깥만 지웠으니 같은 자리다)
        let orig = &text[ls..le];
        let pick = |i: usize| m.get(i).map_or(String::new(), |x| orig[x.range()].to_string());
        let url_orig = pick(3);
        let url_orig = url_orig.strip_prefix('<').and_then(|u| u.strip_suffix('>')).map(str::to_string).unwrap_or(url_orig);
        return Some(InlineLink {
            image: m.get(1).is_some_and(|x| x.as_str() == "!"),
            text: pick(2),
            url: url_orig,
            title: pick(4).replace("\\\"", "\""),
            range: ls + g.start()..ls + g.end(),
        });
    }
    None
}

/// 링크 목적지 적기: 공백이 있으면 `<…>`로 감싼다.
fn dest(url: &str) -> String {
    let u = url.trim();
    if u.contains(' ') && !u.starts_with('<') { format!("<{u}>") } else { u.to_string() }
}

impl InlineLink {
    /// 다시 적는다. 제목은 따옴표를 `\"`로 가린다.
    pub fn markdown(&self) -> String {
        let bang = if self.image { "!" } else { "" };
        let text = self.text.replace(['\r', '\n'], " ");
        let title = self.title.trim();
        if title.is_empty() {
            format!("{bang}[{text}]({})", dest(&self.url))
        } else {
            format!("{bang}[{text}]({} \"{}\")", dest(&self.url), title.replace('"', "\\\""))
        }
    }
}

// ───────────────────────── 깨진 로컬 참조 ─────────────────────────

/// 디스크에서 찾지 못한 참조 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub line: usize,
    pub image: bool,
    /// 문서에 적힌 대로(퍼센트 인코딩을 푼 것).
    pub target: String,
}

/// 깨진 인라인 링크·그림 하나의 원문 자리(한 줄 안). 빠른 수정(링크 풀기·그림 표식 지우기)이 쓴다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrokenSpan {
    /// `[글](대상)`·`![대체](대상)` 전체의 바이트 범위(줄 안).
    pub range: std::ops::Range<usize>,
    /// 대괄호 안 글의 바이트 범위(줄 안, 원문 그대로).
    pub text: std::ops::Range<usize>,
    pub image: bool,
    /// 문서에 적힌 대로(퍼센트 인코딩을 푼 것).
    pub target: String,
}

/// 코드를 지운 글 `t`에서 깨진 로컬 참조를 찾는다(MD057 판정 하나 — [`broken_refs`]·[`broken_in_line`]이 함께 쓴다).
/// (전체 범위, 대괄호 안 글 범위, 그림인가, 대상)을 나온 차례로.
fn broken_matches(t: &str, doc_dir: &Path, exists: impl Fn(&Path) -> bool) -> Vec<(std::ops::Range<usize>, std::ops::Range<usize>, bool, String)> {
    let mut out = Vec::new();
    for m in INLINE.captures_iter(t) {
        let Some(g) = m.get(0) else { continue };
        let image = m.get(1).is_some_and(|x| x.as_str() == "!");
        if !image && g.start() > 0 && t.as_bytes()[g.start() - 1] == b'[' {
            continue;
        }
        let raw = m.get(3).map_or("", |x| x.as_str());
        let raw = raw.strip_prefix('<').and_then(|u| u.strip_suffix('>')).unwrap_or(raw);
        let Some(mut path) = file_target(raw.trim()) else { continue };
        for mark in ['#', '?'] {
            if let Some(i) = path.find(mark) {
                path.truncate(i);
            }
        }
        let path = path.trim().to_string();
        if path.is_empty() {
            continue;
        }
        // 뿌리 있는 경로(드라이브·`/`·UNC)는 디스크를 보지 않고 건너뛴다 — UNC 존재 검사만으로 SMB 접속(NTLM 누출)이
        // 일어난다(docs/93 H2). 문서 폴더 기준 상대 경로만 판정한다(문서 폴더가 UNC 면 사용자가 고른 자리다).
        if crate::path_guard::is_rooted(&path) {
            continue;
        }
        let full: PathBuf = doc_dir.join(&path);
        if !exists(&full) {
            let text = m.get(2).map_or(g.start()..g.start(), |x| x.range());
            out.push((g.range(), text, image, path));
        }
    }
    out
}

/// 로컬 그림·파일 링크(바깥 주소·앵커만 있는 것 제외)를 문서 폴더 기준으로 찾아보고 없는 것을 돌려준다.
/// `exists`는 시험에서 바꿔 끼운다.
pub fn broken_refs(text: &str, doc_dir: &Path, exists: impl Fn(&Path) -> bool) -> Vec<Broken> {
    let t = blank_code(&text.replace('\r', " "));
    // 줄 번호는 앞에서부터 이어 센다. 예전에는 깨진 참조마다 글 처음부터 그 자리까지 줄바꿈을 다시 셌다 — 깨진 참조가 많은 큰
    // 문서에서 (글 길이 × 참조 수)가 되어, 41 MB 문서의 린트가 몇 분씩 걸렸다(2026-11-12 측정 중 발견).
    let mut found = broken_matches(&t, doc_dir, exists);
    found.sort_by_key(|f| f.0.start);
    let (mut at, mut line) = (0usize, 0usize);
    found
        .into_iter()
        .map(|(range, _, image, target)| {
            let upto = range.start.max(at);
            line += t.as_bytes()[at..upto].iter().filter(|&&b| b == b'\n').count();
            at = upto;
            Broken { line, image, target }
        })
        .collect()
}

/// 한 줄(울타리 밖이라고 본다)의 깨진 인라인 링크·그림 — [`broken_refs`]와 같은 판정(인라인 코드 안은 아님).
/// 여러 줄에 걸친 링크는 찾지 못한다(그 줄만 본다).
pub fn broken_in_line(line: &str, doc_dir: &Path, exists: impl Fn(&Path) -> bool) -> Vec<BrokenSpan> {
    let t = blank_inline_code(&line.replace('\r', " "));
    broken_matches(&t, doc_dir, exists).into_iter().map(|(range, text, image, target)| BrokenSpan { range, text, image, target }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_inline_link_at_caret() {
        let text = "앞 [글](https://a.b/c \"제목\") 뒤";
        let l = inline_at(text, text.find("a.b").unwrap()).unwrap();
        assert_eq!((l.text.as_str(), l.url.as_str(), l.title.as_str(), l.image), ("글", "https://a.b/c", "제목", false));
        assert_eq!(&text[l.range.clone()], "[글](https://a.b/c \"제목\")");
        let mut l2 = l.clone();
        l2.url = "내 문서.md".into();
        l2.title.clear();
        assert_eq!(l2.markdown(), "[글](<내 문서.md>)");
        let img = inline_at("![대체](<a b.png>)", 3).unwrap();
        assert!(img.image);
        assert_eq!(img.url, "a b.png");
        assert!(inline_at("`[a](b)`", 3).is_none());
        assert!(inline_at("그냥 글", 2).is_none());
    }

    #[test]
    fn finds_broken_local_refs() {
        let text = "![a](img/a.png) [b](b.md) [w](https://x) [h](#t)\n```\n![c](c.png)\n```\n![d](d%20e.png)";
        let b = broken_refs(text, Path::new("C:/doc"), |p| p.ends_with("img/a.png"));
        let targets: Vec<_> = b.iter().map(|x| (x.line, x.image, x.target.as_str())).collect();
        assert_eq!(targets, vec![(0, false, "b.md"), (4, true, "d e.png")]);
    }

    #[test]
    fn broken_in_one_line_matches_whole_text() {
        let line = "![a](img/a.png) [글](b.md#h) `[c](c.md)` [w](https://x) ![대체](d%20e.png?x)";
        let b = broken_in_line(line, Path::new("C:/doc"), |p| p.ends_with("img/a.png"));
        let got: Vec<_> = b.iter().map(|x| (&line[x.range.clone()], &line[x.text.clone()], x.image, x.target.as_str())).collect();
        assert_eq!(got, vec![("[글](b.md#h)", "글", false, "b.md"), ("![대체](d%20e.png?x)", "대체", true, "d e.png")]);
        let whole = broken_refs(line, Path::new("C:/doc"), |p| p.ends_with("img/a.png"));
        assert_eq!(whole.len(), b.len());
    }

    #[test]
    fn rooted_and_unc_refs_never_touch_the_disk() {
        let text = r"![a](\\host\share\a.png) ![b](//host/share/b.png) [c](C:/x/c.md) [d](/abs/d.md) ![e](%5C%5Chost%5Cs%5Ce.png) ![f](<\\?\C:\f.png>) ![g](missing.png)";
        let asked = std::cell::RefCell::new(Vec::new());
        let b = broken_refs(text, Path::new("C:/doc"), |p| {
            asked.borrow_mut().push(p.to_path_buf());
            false
        });
        assert_eq!(asked.borrow().as_slice(), [Path::new("C:/doc").join("missing.png")], "상대 경로만 디스크에 묻는다");
        assert_eq!(b.iter().map(|x| x.target.as_str()).collect::<Vec<_>>(), vec!["missing.png"]);
        let line = broken_in_line("![a](//host/s/a.png)", Path::new("C:/doc"), |_| panic!("디스크를 보면 안 된다"));
        assert!(line.is_empty());
    }
}

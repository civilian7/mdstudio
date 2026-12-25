//! 문서를 가리키는 링크를 실제 파일로 바꾼다(원본 `LumiMD.LinkResolve`) + 캐럿 아래 링크 고르기(원본 `LinkScan` 의 Ctrl+클릭 쪽).
//!
//! 찾는 차례(원본 그대로, 가까운 것이 이긴다):
//! ① 지금 문서 옆 ② 탐색기 뿌리에서 그 상대 경로 ③ 뿌리 아래를 **이름으로**(너비 우선, 숨김 폴더 제외, 보면서 2만 개 상한).
//! 문서가 뿌리 밖이거나 뿌리가 없으면 ③ 은 문서 폴더 하위를 먼저 본다.
//! - 확장자가 없으면 `.md` → `.markdown` → `.txt` 를 붙여 본다(위키링크는 확장자를 적지 않는다).
//! - 뿌리 있는 이름(`C:\…`·`\\서버\…`·`/…`)은 받지 않는다 — 남이 보낸 문서가 아무 파일이나 가리키지 못하게.
//! - 찾은 파일은 문서 폴더 아래이거나 뿌리 아래여야 한다(`..` 로 그 밖을 가리키면 못 찾은 것).
//! - `#제목` 은 앵커, `#^아이디` 는 `^아이디` 앵커. `#` 없는 `^…` 는 버린다. `[[#절]]` 은 지금 문서 안.

use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};

use md_studio_insert::links;

const TRY_EXT: [&str; 3] = [".md", ".markdown", ".txt"];
const MAX_SCAN: usize = 20_000;

/// 링크가 가리키는 자리.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    /// 찾은 파일. `None` 이면 못 찾았거나 이름이 없다(`[[#절]]`).
    pub file: Option<PathBuf>,
    pub anchor: String,
    /// 이름은 있었는데 못 찾았다.
    pub missing: bool,
    /// 적힌 이름(못 찾았을 때 보일 것).
    pub wanted: String,
}

/// 대상을 이름과 앵커로 가른다(디스크를 보지 않는다).
pub fn split_target(target: &str) -> (String, String) {
    let (mut name, mut anchor) = (target.to_string(), String::new());
    if let Some(h) = name.find('#') {
        anchor = name[h + 1..].trim().to_string();
        name.truncate(h);
    }
    if let Some(b) = name.find('^') {
        name.truncate(b);
    }
    (name.trim().to_string(), anchor)
}

fn rooted(name: &str) -> bool {
    Path::new(name).has_root() || name.starts_with("\\\\") || name.starts_with("//") || name.as_bytes().get(1) == Some(&b':')
}

/// 경로를 글자 그대로 정리한다(`.`·`..` 풀기, 디스크를 보지 않는다).
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn key(p: &Path) -> String {
    let s = lexical(p).to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// `path` 가 `folder` 아래인가(경계에 구분자를 붙여 견준다 — `C:\docs` 가 `C:\docs-secret` 을 받지 않게).
/// 대체 데이터 스트림(`a.md:x`)은 아래가 아니다. `folder` 가 비면 늘 `false`.
pub fn is_under(path: &Path, folder: &Path) -> bool {
    if folder.as_os_str().is_empty() || path.as_os_str().is_empty() {
        return false;
    }
    let tail = path.to_string_lossy();
    let after_drive = if tail.as_bytes().get(1) == Some(&b':') { &tail[2..] } else { &tail[..] };
    if after_drive.contains(':') {
        return false;
    }
    let (p, f) = (key(path), key(folder));
    p.len() > f.len() && p.starts_with(&f) && p.as_bytes()[f.len()] == b'/'
}

fn try_at(base: Option<&Path>, name: &str) -> Option<PathBuf> {
    let base = base?;
    if name.is_empty() || rooted(name) {
        return None;
    }
    let p = base.join(name);
    if p.is_file() {
        return Some(lexical(&p));
    }
    if !links::safe_extension(name).is_empty() {
        return None;
    }
    TRY_EXT.iter().map(|e| PathBuf::from(format!("{}{e}", p.display()))).find(|c| c.is_file()).map(|c| lexical(&c))
}

fn hidden(name: &str) -> bool {
    name.starts_with('.')
}

/// 뿌리 아래를 이름으로 너비 우선 뒤진다(보면서 센다).
fn scan_by_name(root: &Path, name: &str) -> Option<PathBuf> {
    if !root.is_dir() {
        return None;
    }
    let leaf = name.rsplit(['/', '\\']).next().unwrap_or("");
    if leaf.is_empty() {
        return None;
    }
    let wants: Vec<String> =
        if links::safe_extension(leaf).is_empty() { TRY_EXT.iter().map(|e| format!("{leaf}{e}").to_lowercase()).collect() } else { vec![leaf.to_lowercase()] };
    let mut seen = 0usize;
    let mut queue = VecDeque::from([root.to_path_buf()]);
    while let Some(dir) = queue.pop_front() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut subs = Vec::new();
        for e in rd.flatten() {
            seen += 1;
            if seen > MAX_SCAN {
                return None;
            }
            let fname = e.file_name().to_string_lossy().into_owned();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !hidden(&fname) {
                    subs.push(e.path());
                }
            } else if wants.contains(&fname.to_lowercase()) {
                return Some(e.path());
            }
        }
        subs.sort();
        queue.extend(subs);
    }
    None
}

/// 가리키는 글을 실제 파일로 찾는다. `scan` 이 `false` 면 이름 뒤지기(느린 것)를 건너뛴다.
pub fn resolve(target: &str, doc_dir: Option<&Path>, root: Option<&Path>, scan: bool) -> Target {
    let (name, anchor) = split_target(target);
    let mut out = Target { anchor, wanted: name.clone(), ..Default::default() };
    if name.is_empty() {
        return out;
    }
    let allowed = |p: &Path| doc_dir.is_some_and(|d| is_under(p, d)) || root.is_some_and(|r| is_under(p, r));
    for base in [doc_dir, root] {
        if let Some(p) = try_at(base, &name).filter(|p| allowed(p)) {
            out.file = Some(p);
            return out;
        }
    }
    if scan {
        let doc_in_root = match (doc_dir, root) {
            (Some(d), Some(r)) => key(d) == key(r) || is_under(d, r),
            _ => false,
        };
        let mut found = None;
        if !doc_in_root && let Some(d) = doc_dir {
            found = scan_by_name(d, &name);
        }
        if found.is_none() && let Some(r) = root {
            found = scan_by_name(r, &name);
        }
        out.file = found.filter(|p| allowed(p));
    }
    out.missing = out.file.is_none();
    out
}

/// 못 찾은 위키링크로 새 문서를 만들 자리(문서 폴더 옆, 확장자 없으면 `.md`). 뿌리 있는 이름·`..` 은 거절.
pub fn create_path(name: &str, doc_dir: &Path) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() || rooted(name) || Path::new(name).components().any(|c| matches!(c, Component::ParentDir)) {
        return None;
    }
    if name.chars().any(|c| matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control()) {
        return None;
    }
    let file = if links::safe_extension(name).is_empty() { format!("{name}.md") } else { name.to_string() };
    Some(doc_dir.join(file))
}

/// 캐럿 아래 링크.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clicked {
    /// 문서 링크(위키·`.md` 상대 경로). `target` 은 [`resolve`] 에 넘길 글(앵커 포함).
    Doc { target: String, wiki: bool },
    /// 바깥 주소(`https:`·`mailto:` …).
    Url(String),
    /// 지금 문서 안 앵커(`#제목`·`[[#절]]`).
    Anchor(String),
    /// 문서가 아닌 로컬 파일(그림 등).
    File(String),
}

/// 글의 그 바이트 자리에 걸친 링크.
pub fn link_at(text: &str, caret: usize) -> Option<Clicked> {
    let caret = caret.min(text.len());
    let mut c = caret;
    while !text.is_char_boundary(c) {
        c -= 1;
    }
    let ls = text[..c].rfind('\n').map_or(0, |i| i + 1);
    let le = text[c..].find('\n').map_or(text.len(), |i| c + i);
    let line = &text[ls..le];
    let col = line[..c - ls].chars().count();
    if let Some(raw) = links::link_at(line, col) {
        let wiki = raw.kind != links::RawKind::File;
        let target = if raw.anchor.is_empty() { raw.target } else { format!("{}#{}", raw.target, raw.anchor) };
        return Some(Clicked::Doc { target, wiki });
    }
    // 위키 `[[#절]]` 은 link_at 이 이름 없다고 버린다 — 직접 본다
    if let Some(start) = line[..c - ls].rfind("[[#")
        && let Some(end) = line[start..].find("]]")
        && c - ls <= start + end + 2
    {
        let inner = &line[start + 3..start + end];
        let anchor = inner.split('|').next().unwrap_or("").trim();
        if !anchor.is_empty() {
            return Some(Clicked::Anchor(anchor.to_string()));
        }
    }
    let inline = links::inline_at(text, c)?;
    let url = inline.url.trim().to_string();
    if url.is_empty() {
        return None;
    }
    if let Some(a) = url.strip_prefix('#') {
        return Some(Clicked::Anchor(links::percent_decode(a)));
    }
    match links::file_target(&url) {
        None => Some(Clicked::Url(url)),
        Some(path) => Some(Clicked::File(path)),
    }
}

/// 그 자리에 걸친 링크 글의 바이트 범위(`[[…]]` 또는 `[…](…)`) — Ctrl 을 누른 채 올렸을 때 밑줄 칠 곳.
pub fn link_range_at(text: &str, caret: usize) -> Option<std::ops::Range<usize>> {
    let mut c = caret.min(text.len());
    while !text.is_char_boundary(c) {
        c -= 1;
    }
    let ls = text[..c].rfind('\n').map_or(0, |i| i + 1);
    let le = text[c..].find('\n').map_or(text.len(), |i| c + i);
    let line = &text[ls..le];
    let at = c - ls;
    let mut from = 0;
    while let Some(s) = line[from..].find("[[").map(|i| from + i) {
        let Some(e) = line[s..].find("]]").map(|i| s + i + 2) else { break };
        if at >= s && at < e {
            let s = if s > 0 && line.as_bytes()[s - 1] == b'!' { s - 1 } else { s };
            return Some(ls + s..ls + e);
        }
        from = e;
    }
    links::inline_at(text, c).map(|l| l.range)
}

/// GitHub 식 제목 슬러그(소문자, 공백 → `-`, 글자·숫자·`-`·`_` 만).
pub fn slug(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| if c.is_whitespace() { Some('-') } else if c.is_alphanumeric() || c == '-' || c == '_' { Some(c) } else { None })
        .collect()
}

/// 앵커가 가리키는 줄(0부터). `^아이디` 는 그 블록이 시작하는 줄([`crate::blockref`]), 그 밖은 제목(글 그대로 또는 슬러그).
pub fn anchor_line(text: &str, anchor: &str) -> Option<usize> {
    let anchor = anchor.trim();
    if anchor.is_empty() {
        return None;
    }
    if anchor.starts_with('^') {
        // 블록이 시작하는 줄(원본 `TMdDocTab.GoToAnchor` — 아이디가 붙은 끝 줄이 아니다)
        return crate::blockref::block_anchor(anchor).and_then(|id| crate::blockref::find_block(text, id)).map(|b| b.first);
    }
    // 겹친 제목(`가#나`)은 마지막 조각을 쓴다(옵시디언)
    let want = anchor.rsplit('#').next().unwrap_or(anchor).trim();
    let (want_l, want_s) = (want.to_lowercase(), slug(want));
    let mut fence = false;
    for (i, l) in text.split('\n').enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        if fence || !t.starts_with('#') {
            continue;
        }
        let head = t.trim_start_matches('#');
        if !(head.is_empty() || head.starts_with(' ')) {
            continue;
        }
        let head = head.trim().trim_end_matches('#').trim();
        if head.to_lowercase() == want_l || slug(head) == want_s {
            return Some(i);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_and_anchor() {
        assert_eq!(split_target("문서#제목"), ("문서".into(), "제목".into()));
        assert_eq!(split_target("문서^x"), ("문서".into(), String::new()));
        assert_eq!(split_target("#^b1"), (String::new(), "^b1".into()));
        let text = "# 시작\n본문 ^b1\n```\n# 가짜\n```\n## Hello World";
        assert_eq!(anchor_line(text, "시작"), Some(0));
        assert_eq!(anchor_line(text, "^b1"), Some(1));
        assert_eq!(anchor_line(text, "hello-world"), Some(5));
        assert_eq!(anchor_line(text, "가짜"), None);
    }

    #[test]
    fn under_rules() {
        assert!(is_under(Path::new("C:/docs/a.md"), Path::new("C:/docs")));
        assert!(!is_under(Path::new("C:/docs-secret/a.md"), Path::new("C:/docs")));
        assert!(!is_under(Path::new("C:/docs/../x.md"), Path::new("C:/docs")));
        assert!(!is_under(Path::new("C:/docs/a.md:x"), Path::new("C:/docs")));
        assert!(!is_under(Path::new("C:/docs/a.md"), Path::new("")));
    }

    #[test]
    fn resolve_order_and_scan() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("notes/sub")).unwrap();
        std::fs::create_dir_all(r.join(".git")).unwrap();
        std::fs::write(r.join("notes/회의.md"), "").unwrap();
        std::fs::write(r.join("notes/sub/깊은.md"), "").unwrap();
        std::fs::write(r.join(".git/숨은.md"), "").unwrap();
        std::fs::write(r.join("top.md"), "").unwrap();
        let doc = r.join("notes");
        // ① 문서 옆, 확장자 붙이기
        assert_eq!(resolve("회의", Some(&doc), Some(r), true).file, Some(lexical(&doc.join("회의.md"))));
        // ② 뿌리 상대
        assert_eq!(resolve("top#제목", Some(&doc), Some(r), true).file, Some(lexical(&r.join("top.md"))));
        assert_eq!(resolve("top#제목", Some(&doc), Some(r), true).anchor, "제목");
        // ③ 이름 뒤지기(빠른 길만이면 못 찾음)
        assert!(resolve("깊은", Some(&doc), Some(r), false).missing);
        assert!(resolve("깊은", Some(&doc), Some(r), true).file.is_some());
        // 숨김 폴더·뿌리 밖·절대 경로
        assert!(resolve("숨은", Some(&doc), Some(r), true).missing);
        assert!(resolve("../../밖", Some(&doc), Some(r), true).missing);
        assert!(resolve("C:/Windows/win.ini", Some(&doc), Some(r), true).missing);
        // 이름 없음
        let t = resolve("#절", Some(&doc), Some(r), true);
        assert!(!t.missing && t.file.is_none() && t.anchor == "절");
        assert_eq!(create_path("새 문서", &doc), Some(doc.join("새 문서.md")));
        assert_eq!(create_path("../x", &doc), None);
    }

    #[test]
    fn clicked_kinds() {
        let t = "[[회의#안건|별칭]] [x](https://a.com) [y](b.md) [z](#목차) ![i](p.png) [[#절]]";
        let at = |s: &str| link_at(t, t.find(s).unwrap() + 1);
        assert_eq!(at("회의"), Some(Clicked::Doc { target: "회의#안건".into(), wiki: true }));
        assert_eq!(at("https"), Some(Clicked::Url("https://a.com".into())));
        assert_eq!(at("b.md"), Some(Clicked::Doc { target: "b.md".into(), wiki: false }));
        assert_eq!(at("#목차"), Some(Clicked::Anchor("목차".into())));
        assert_eq!(at("p.png"), Some(Clicked::File("p.png".into())));
        assert_eq!(at("#절"), Some(Clicked::Anchor("절".into())));
        assert_eq!(link_at("그냥 글", 2), None);
    }
}

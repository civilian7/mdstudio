//! 끌어오기 `![[문서]]`·`![[문서#제목]]`·`![[문서#^블록]]`(원본 `LumiMD.Embed`).
//!
//! 원본 규칙 그대로:
//! - **줄을 통째로 차지한** `![[…]]` 만(울타리 코드 블록 안 제외). `|별칭` 은 뗀다. 그림 대상은 그림이라 끌어오지 않는다.
//! - `#제목` 이면 그 제목 줄부터 같거나 더 높은 단계의 다음 제목 앞까지, `#^아이디` 면 그 블록(문단)만.
//! - 품은 글 안의 대상도 **맨 바깥 문서 폴더 기준**으로 푼다. 지나온 파일로 돌면 끊고, 깊이 4·한 문서 64개·글 하나 20만 자.
//!
//! MDStudio 에서 더 좁힌 것(묶음 N): 대상은 **문서 폴더 안**의 마크다운(`.md`·`.markdown`)만 — 탐색기 뿌리 아래 이름 뒤지기는
//! 하지 않는다(미리보기 파서가 배경에서 도는 동안 폴더를 걷지 않게). 파일 읽기는 부르는 쪽 함수(`read`)가 한다.

use std::path::{Path, PathBuf};

use md_studio_nav::resolve;

/// 펼침 최대 깊이(원본 `MAX_DEPTH`).
pub const MAX_DEPTH: usize = 4;
/// 한 문서가 끌어올 수 있는 최대 개수(원본 `MAX_EMBEDS`).
pub const MAX_EMBEDS: usize = 64;
/// 끌어온 글 하나의 최대 글자 수(원본 `MAX_CHARS`). 넘으면 잘라 싣는다.
pub const MAX_CHARS: usize = 200_000;

/// 끌어오지 못한 까닭(부르는 쪽이 문구로 바꾼다).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// 저장하지 않은 문서(폴더가 없다).
    NoFolder,
    /// 대상 이름이 문서 폴더 밖이거나 뿌리 있는 경로·마크다운이 아님.
    Outside(String),
    /// 파일이 없다.
    NotFound(String),
    /// 제목·블록을 찾지 못했다.
    NoAnchor(String),
    /// 지나온 파일로 돈다.
    Cycle(String),
    /// 너무 깊다.
    TooDeep(String),
    /// 한 문서에서 너무 많다.
    TooMany,
}

/// 줄 하나가 통째로 `![[…]]` 이면 그 대상(별칭 뗀 것). 그림 대상·빈 대상은 `None`.
pub fn embed_target(line: &str) -> Option<&str> {
    let t = line.trim();
    if t.len() < 6 || !t.starts_with("![[") || !t.ends_with("]]") {
        return None;
    }
    let body = &t[3..t.len() - 2];
    if body.contains("]]") || body.contains("[[") {
        return None;
    }
    let body = body.split('|').next().unwrap_or("").trim();
    if body.is_empty() || is_image(body) {
        return None;
    }
    Some(body)
}

fn is_image(name: &str) -> bool {
    let name = name.split('#').next().unwrap_or(name).to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg", ".ico", ".avif"].iter().any(|e| name.ends_with(e))
}

/// 울타리 코드 블록 안 줄 표시(``` · ~~~).
fn fence_lines(lines: &[&str]) -> Vec<bool> {
    let mut out = Vec::with_capacity(lines.len());
    let mut open: Option<(char, usize)> = None;
    for l in lines {
        let t = l.trim_start();
        let ch = t.chars().next().unwrap_or(' ');
        let run = if ch == '`' || ch == '~' { t.chars().take_while(|c| *c == ch).count() } else { 0 };
        match open {
            Some((c, n)) => {
                out.push(true);
                if ch == c && run >= n && t[run * c.len_utf8()..].trim().is_empty() {
                    open = None;
                }
            }
            None if run >= 3 => {
                out.push(true);
                open = Some((ch, run));
            }
            None => out.push(false),
        }
    }
    out
}

/// 원문의 끌어오기 줄들: (줄 번호, 대상).
pub fn targets(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.split('\n').collect();
    let fence = fence_lines(&lines);
    lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !fence[*i])
        .filter_map(|(i, l)| embed_target(l).map(|t| (i, t.to_string())))
        .collect()
}

/// 제목 단계(ATX `#`, 울타리 밖만은 부르는 쪽이 본다).
fn heading_level(line: &str) -> Option<usize> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let n = t.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&n).then_some(n).filter(|_| t[n..].is_empty() || t[n..].starts_with([' ', '\t']))
}

/// `#제목` 절만 오린다 — 그 제목 줄부터 같거나 높은 단계의 다음 제목 앞까지. 못 찾으면 `None`.
pub fn cut_section(text: &str, anchor: &str) -> Option<String> {
    let at = resolve::anchor_line(text, anchor)?;
    let lines: Vec<&str> = text.split('\n').collect();
    let level = heading_level(lines[at])?;
    let fence = fence_lines(&lines);
    let end = (at + 1..lines.len()).find(|&i| !fence[i] && heading_level(lines[i]).is_some_and(|l| l <= level)).unwrap_or(lines.len());
    Some(lines[at..end].join("\n").trim_end().to_string())
}

/// `^아이디` 블록만 오린다(범위 규칙은 [`md_studio_nav::blockref`] — 표·코드는 홀로 선 아이디 위 덩이 전체, 목록은 그 항목).
/// 표식 ` ^아이디` 는 뗀다. 못 찾으면 `None`.
pub fn cut_block(text: &str, id: &str) -> Option<String> {
    md_studio_nav::blockref::cut_block(text, id).map(|s| s.trim_end_matches('\n').to_string())
}

/// 대상 이름을 문서 폴더 안 마크다운 파일로(디스크를 보지 않는다 — 있는지는 `read` 가 본다).
pub fn target_path(name: &str, doc_dir: &Path) -> Result<PathBuf, Problem> {
    let n = name.trim().replace('\\', "/");
    if n.is_empty() || Path::new(&n).has_root() || n.as_bytes().get(1) == Some(&b':') || n.starts_with("//") {
        return Err(Problem::Outside(name.to_string()));
    }
    let lower = n.to_ascii_lowercase();
    let last = lower.rsplit('/').next().unwrap_or(&lower);
    let ext = last.rsplit_once('.').map(|(_, e)| e).filter(|e| (1..=5).contains(&e.len()) && e.chars().all(|c| c.is_ascii_alphanumeric()));
    let file = match ext {
        Some("md" | "markdown") => n.clone(),
        // 그림·PDF 등 다른 형식은 마크다운이 아니다
        Some(_) => return Err(Problem::Outside(name.to_string())),
        None => format!("{n}.md"),
    };
    let p = doc_dir.join(&file);
    if !resolve::is_under(&p, doc_dir) {
        return Err(Problem::Outside(name.to_string()));
    }
    Ok(p)
}

/// 펼친 결과: 글과 못 끌어온 것들.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expanded {
    pub markdown: String,
    pub problems: Vec<Problem>,
}

struct Walk<'a> {
    doc_dir: &'a Path,
    read: &'a dyn Fn(&Path) -> Option<String>,
    note: &'a dyn Fn(&Problem) -> String,
    count: usize,
    problems: Vec<Problem>,
}

impl Walk<'_> {
    /// 대상 하나를 읽어(앵커로 오려) 품은 끌어오기까지 펼친다.
    fn one(&mut self, target: &str, depth: usize, stack: &mut Vec<String>) -> Result<String, Problem> {
        if depth > MAX_DEPTH {
            return Err(Problem::TooDeep(target.to_string()));
        }
        self.count += 1;
        if self.count > MAX_EMBEDS {
            return Err(Problem::TooMany);
        }
        let (name, anchor) = resolve::split_target(target);
        // `#^아이디` 는 split_target 이 `^아이디` 앵커로 준다
        let anchor = if anchor.is_empty() { target.split_once("#^").map(|(_, id)| format!("^{}", id.trim())).unwrap_or_default() } else { anchor };
        let path = target_path(&name, self.doc_dir)?;
        let key = path.to_string_lossy().replace('\\', "/").to_lowercase();
        if stack.contains(&key) {
            return Err(Problem::Cycle(target.to_string()));
        }
        let Some(mut text) = (self.read)(&path) else { return Err(Problem::NotFound(name)) };
        text = text.replace("\r\n", "\n");
        let mut body = if anchor.is_empty() {
            text
        } else if let Some(id) = anchor.strip_prefix('^') {
            cut_block(&text, id).ok_or_else(|| Problem::NoAnchor(target.to_string()))?
        } else {
            cut_section(&text, &anchor).ok_or_else(|| Problem::NoAnchor(target.to_string()))?
        };
        if body.chars().count() > MAX_CHARS {
            body = body.chars().take(MAX_CHARS).collect();
            body.push_str("\n\n> …");
        }
        stack.push(key);
        let out = self.lines(&body, depth, stack);
        stack.pop();
        Ok(out)
    }

    /// 글 안의 끌어오기 줄을 펼친 글로 바꾼다.
    fn lines(&mut self, text: &str, depth: usize, stack: &mut Vec<String>) -> String {
        let lines: Vec<&str> = text.split('\n').collect();
        let fence = fence_lines(&lines);
        let mut out = String::with_capacity(text.len());
        for (i, l) in lines.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            match (!fence[i]).then(|| embed_target(l)).flatten() {
                Some(t) => match self.one(t, depth + 1, stack) {
                    Ok(s) => out.push_str(&s),
                    Err(p) => {
                        out.push_str(&format!("> {}", (self.note)(&p)));
                        self.problems.push(p);
                    }
                },
                None => out.push_str(l),
            }
        }
        out
    }
}

/// 대상 하나를 펼친다(맨 바깥 문서의 끌어오기 줄 하나). `doc_dir` 는 맨 바깥 문서 폴더, `self_path` 는 그 문서(돌기 막기).
/// `note` 는 품은 글 안에서 못 끌어온 자리에 넣을 한 줄 문구.
pub fn expand(
    target: &str,
    doc_dir: &Path,
    self_path: Option<&Path>,
    read: &dyn Fn(&Path) -> Option<String>,
    note: &dyn Fn(&Problem) -> String,
) -> Result<Expanded, Problem> {
    let mut walk = Walk { doc_dir, read, note, count: 0, problems: Vec::new() };
    let mut stack: Vec<String> = self_path.map(|p| p.to_string_lossy().replace('\\', "/").to_lowercase()).into_iter().collect();
    let markdown = walk.one(target, 1, &mut stack)?;
    Ok(Expanded { markdown, problems: walk.problems })
}

/// [`read_file`] 이 읽는 최대 바이트(넘는 파일은 앞만 — 큰 파일 하나로 메모리·시간을 잡아먹지 않게, docs/93).
pub const MAX_READ_BYTES: u64 = 2 * 1024 * 1024;

/// 디스크에서 읽는 기본 `read`(UTF-8, BOM 뗌; [`MAX_READ_BYTES`] 넘는 파일은 앞만).
pub fn read_file(path: &Path) -> Option<String> {
    use std::io::Read as _;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len().min(MAX_READ_BYTES) as usize);
    std::fs::File::open(path).ok()?.take(MAX_READ_BYTES).read_to_end(&mut bytes).ok()?;
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    Some(String::from_utf8_lossy(bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    /// 큰 파일은 앞 [`MAX_READ_BYTES`] 만 읽는다.
    #[test]
    fn read_file_reads_only_the_head() {
        let dir = std::env::temp_dir().join(format!("mdstudio-embed-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("big.md");
        let mut big = vec![0xEF, 0xBB, 0xBF];
        big.extend(std::iter::repeat_n(b'a', MAX_READ_BYTES as usize + 1000));
        std::fs::write(&p, &big).unwrap();
        let t = read_file(&p).unwrap();
        assert_eq!(t.len(), MAX_READ_BYTES as usize - 3);
        assert!(read_file(&dir).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn fs(files: &[(&str, &str)]) -> impl Fn(&Path) -> Option<String> {
        let map: HashMap<String, String> = files.iter().map(|(k, v)| (format!("C:/docs/{k}").to_lowercase(), v.to_string())).collect();
        move |p: &Path| map.get(&p.to_string_lossy().replace('\\', "/").to_lowercase()).cloned()
    }

    fn note(p: &Problem) -> String {
        format!("{p:?}")
    }

    #[test]
    fn line_rules() {
        assert_eq!(embed_target("![[회의록]]"), Some("회의록"));
        assert_eq!(embed_target("  ![[회의록#안건|별칭]]  "), Some("회의록#안건"));
        assert_eq!(embed_target("앞 ![[회의록]]"), None);
        assert_eq!(embed_target("![[그림.png]]"), None);
        assert_eq!(embed_target("![[]]"), None);
        let t = "![[가]]\n```\n![[나]]\n```\n![[다]]";
        assert_eq!(targets(t), vec![(0, "가".to_string()), (4, "다".to_string())]);
    }

    #[test]
    fn sections_and_blocks() {
        let t = "# 시작\n머리\n## 안건\n하나\n### 세부\n둘\n## 다음\n셋";
        assert_eq!(cut_section(t, "안건").unwrap(), "## 안건\n하나\n### 세부\n둘");
        assert_eq!(cut_section(t, "없음"), None);
        let b = "첫 문단\n\n둘째 줄\n셋째 줄 ^b1\n\n넷째";
        assert_eq!(cut_block(b, "b1").unwrap(), "둘째 줄\n셋째 줄");
    }

    #[test]
    fn paths_stay_in_folder_and_markdown_only() {
        let d = Path::new("C:/docs");
        assert!(target_path("회의록", d).unwrap().ends_with("회의록.md"));
        assert!(target_path("sub/a.md", d).is_ok());
        assert!(matches!(target_path("../밖", d), Err(Problem::Outside(_))));
        assert!(matches!(target_path("C:/x", d), Err(Problem::Outside(_))));
        assert!(matches!(target_path("보고서.pdf", d), Err(Problem::Outside(_))));
    }

    #[test]
    fn expands_nested_and_stops_cycles() {
        let read = fs(&[("a.md", "A 머리\n![[b]]\nA 끝"), ("b.md", "B\n![[a]]\n![[없음]]"), ("c.md", "# 제목\nC 본문\n# 다른\nX")]);
        let d = Path::new("C:/docs");
        let e = expand("a", d, Some(Path::new("C:/docs/main.md")), &read, &note).unwrap();
        assert!(e.markdown.starts_with("A 머리\nB\n> Cycle"), "{}", e.markdown);
        assert!(e.markdown.contains("NotFound"));
        assert_eq!(e.problems.len(), 2);
        // 자기 자신
        let self_read = fs(&[("main.md", "![[main]]")]);
        assert!(matches!(expand("main", d, Some(Path::new("C:/docs/main.md")), &self_read, &note), Err(Problem::Cycle(_))));
        // 절
        assert_eq!(expand("c#제목", d, None, &read, &note).unwrap().markdown, "# 제목\nC 본문");
        assert!(matches!(expand("c#없다", d, None, &read, &note), Err(Problem::NoAnchor(_))));
    }

    #[test]
    fn depth_limit() {
        let read = fs(&[("l1.md", "![[l2]]"), ("l2.md", "![[l3]]"), ("l3.md", "![[l4]]"), ("l4.md", "![[l5]]"), ("l5.md", "끝")]);
        let e = expand("l1", Path::new("C:/docs"), None, &read, &note).unwrap();
        assert!(e.markdown.contains("TooDeep"), "{}", e.markdown);
    }
}

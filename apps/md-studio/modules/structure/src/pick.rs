//! 빠른 고르기의 거르기 규칙과 문서 목록. 원본 `LumiMD.PickScore`(`MdPickScore`)·`LumiMD.QuickPick`(`ApplyFilter`)·
//! `LumiMD.LinkIndex`(`MdListDocs`).
//!
//! 점수 차례: 통째로 시작 > 낱말 머리에서 시작 > 안에 들어 있음 > 글자가 차례로 흩어져 있음(퍼지). 빈칸으로 나눈 낱말은
//! 모두 맞아야 한다. 대소문자 무시. 빈 검색어는 0(받은 차례 그대로). 같은 점수면 받은 차례(부른 쪽이 앞세운 것을 지킨다).
//! 이름이 아니라 설명·경로에만 맞은 것은 점수를 4로 나눠 늘 뒤에 둔다. 한 번에 보일 상한 300.
//!
//! ★원본 `LinkIndex`의 링크 지도(백링크·태그·별칭 색인)는 원본에서 2026-10-10 걷어 냈다(개인 정보 관리 기능은 LumiNote 로).
//! 남은 것은 빠른 문서 열기용 문서 목록뿐이라 그것만 옮긴다.

use std::path::{Path, PathBuf};

/// 낱말 머리로 치는 바로 앞 글자.
const WORD_BREAKS: &str = " /\\.-_(·";
/// 한 번에 보일 상한.
pub const MAX_SHOWN: usize = 300;
/// 문서 목록을 걸으며 보는 항목 상한.
const MAX_SCAN: usize = 20_000;

fn word_score(word: &[char], text: &[char]) -> i32 {
    let find = |from: usize, pat: &[char]| (from..=text.len().saturating_sub(pat.len())).find(|&i| text[i..].starts_with(pat));
    if text.len() >= word.len() {
        if let Some(at) = find(0, word) {
            if at == 0 {
                return 1.max(1000 - text.len().min(500) as i32);
            }
            if WORD_BREAKS.contains(text[at - 1]) {
                return 1.max(700 - at as i32);
            }
            return 1.max(500 - at as i32);
        }
    }
    let mut at = 0;
    for &c in word {
        match text[at.min(text.len())..].iter().position(|&t| t == c) {
            Some(p) => at = at + p + 1,
            None => return -1,
        }
    }
    1.max(200 - at as i32)
}

/// 검색어가 글에 맞는 점수(클수록 앞). 맞지 않으면 -1.
pub fn pick_score(query: &str, text: &str) -> i32 {
    let q = query.trim().to_lowercase();
    let words: Vec<Vec<char>> = q.split(' ').filter(|w| !w.is_empty()).map(|w| w.chars().collect()).collect();
    if words.is_empty() {
        return 0;
    }
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let mut total = 0;
    for w in &words {
        let s = word_score(w, &text);
        if s < 0 {
            return -1;
        }
        total += s;
    }
    total
}

/// 거른 차례(받은 항목 번호). `items`는 (이름, 함께 거를 글).
pub fn filter(query: &str, items: &[(String, String)]) -> Vec<usize> {
    let mut scored: Vec<(usize, i32)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, (caption, search))| {
            let mut extra = pick_score(query, search);
            if extra >= 0 {
                extra /= 4;
            }
            let s = pick_score(query, caption).max(extra);
            (s >= 0).then_some((i, s))
        })
        .collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    scored.into_iter().take(MAX_SHOWN).map(|(i, _)| i).collect()
}

fn is_doc(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn hidden(name: &str, meta: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        let _ = name;
        meta.file_attributes() & 0x2 != 0
    }
    #[cfg(not(windows))]
    {
        let _ = meta;
        name.starts_with('.')
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, seen: &mut usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name().to_string_lossy().to_lowercase());
    let mut subs = Vec::new();
    for e in entries {
        *seen += 1;
        if *seen > MAX_SCAN {
            return;
        }
        let Ok(meta) = e.metadata() else { continue };
        let path = e.path();
        if meta.is_dir() {
            if !hidden(&e.file_name().to_string_lossy(), &meta) {
                subs.push(path);
            }
        } else if is_doc(&path) {
            out.push(path);
        }
    }
    for s in subs {
        walk(&s, out, seen);
        if *seen > MAX_SCAN {
            return;
        }
    }
}

/// 폴더 아래 문서(`.md`·`.markdown`) — 파일 먼저, 하위 폴더 뒤, 숨김 폴더 제외(원본 `MdListDocs`, 링크 이름 찾기와 같은 차례).
pub fn list_docs(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if root.is_dir() {
        walk(root, &mut out, &mut 0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 원본 사례 뭉치 `test/specs/quickpick.json`.
    #[test]
    fn spec_cases() {
        let spec: serde_json::Value = serde_json::from_str(include_str!("../tests/quickpick.json")).expect("사례");
        for c in spec.as_array().unwrap() {
            let items: Vec<(String, String)> =
                c["items"].as_array().unwrap().iter().map(|v| (v.as_str().unwrap().to_string(), String::new())).collect();
            let got: Vec<&str> = filter(c["query"].as_str().unwrap(), &items).into_iter().map(|i| items[i].0.as_str()).collect();
            let want: Vec<&str> = c["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
            assert_eq!(got, want, "사례 {}", c["case"]);
        }
    }

    #[test]
    fn search_text_ranks_below_caption() {
        let items = vec![("다른 것".to_string(), "notes/plan.md".to_string()), ("plan".to_string(), String::new())];
        assert_eq!(filter("plan", &items), vec![1, 0]);
    }

    #[test]
    fn docs_files_first_hidden_skipped() {
        let dir = std::env::temp_dir().join(format!("md-structure-docs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub/b.md"), "").unwrap();
        std::fs::write(dir.join("z.markdown"), "").unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        let got: Vec<String> = list_docs(&dir).iter().map(|p| p.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(got, vec!["z.markdown", "sub/b.md"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

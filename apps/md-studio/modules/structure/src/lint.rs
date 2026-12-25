//! 문서 전체 자동 수정(F7)이 다루지 않는 마크다운 규칙(markdownlint 번호). 원본은 markdownlint(웹뷰 JS) 결과를 목차 판 「문제」
//! 탭에 받았다(`LumiMD.OutlineController.RefreshProblems`). 린터가 없으므로 답이 문서 밖에 있거나 문서 구조를 바꾸는 규칙 가운데
//! 오탐이 적은 것만 직접 찾는다. F7 이 고치는 12규칙은 `md_studio_editing::autofix::detect`가 찾는다(이 둘을 합쳐 문제 목록 —
//! 두 목록은 겹치지 않는다, 시험 `rules_do_not_overlap_autofix`).
//!
//! 공통: 앞맺음 줄과 울타리 안은 보지 않는다(울타리 판정은 목차와 같은 `fence_lines`).
//!
//! | 규칙 | 뜻 | 빠른 수정(문제 하나만, 앱 `lint_fixes`) |
//! |---|---|---|
//! | MD001 | 제목 단계가 한 번에 둘 이상 깊어짐(H1 → H3) | 그 제목을 앞 제목 + 1 단계로([`set_atx_level`]) |
//! | MD024 | 같은 단계·같은 글의 제목이 또 있음 | 없음 — 어느 쪽을 어떻게 고칠지는 글쓴이가 정한다 |
//! | MD025 | H1 이 둘 이상 | 그 제목을 H2 로([`set_atx_level`], 밑줄식은 밑줄을 `-`로) |
//! | MD042 | 빈 링크 `[글]()`·`[글](#)` | 링크 해제(글만 남김, [`empty_links`]) |
//! | MD045 | 대체 텍스트 없는 그림 `![](…)` | 파일 이름을 대체 텍스트로([`missing_alts`]) |
//! | MD057 | 가리키는 로컬 파일·그림이 없음([`report_with_files`] — 문서 폴더가 있을 때만) | 링크 해제·그림 제거 |
//!
//! MD001·MD025 는 문서 구조(목차)를 바꾸고, MD042·MD045 는 글쓴이가 채울 자리를 기계가 메우므로 F7 에 넣지 않는다.
//! 예전(2026-11-25 전)에 여기서 보고만 하던 MD022·MD026·MD034·MD047 은 F7 규칙이 됐다(`autofix` 머리 설명).
//!
//! 원본 기본 린트(`SC_MDLINT_DEFAULT_RULES`, rumdl 85규칙 중 11개만 켬): MD009·010·011·012·018·019·023·040(고칠 수 있음)
//! + MD042·045·057. 여기는 그 11개를 모두 내고, 더해 위 표의 제목 규칙과 F7 의 제목·URL·파일 끝 규칙을 낸다(묶음 G부터의 MDStudio 보강).
//!
//! 원본의 「설정 파일(`.rumdl.toml`·`.markdownlint.json`)로 규칙 더 켜기」는 없다 — rumdl 을 링크하지 않는다(PORTING.md).

use std::ops::Range;
use std::sync::LazyLock;

use md_studio_document::scan::{fence_lines, front_matter_end, headings, split_lines};
use md_studio_editing::autofix::mask_code_spans;
use regex::Regex;

/// 보고 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub rule: &'static str,
    /// 줄(0부터).
    pub line: usize,
}

/// 이 모듈이 다루는 규칙 번호.
pub const RULES: [&str; 6] = ["MD001", "MD024", "MD025", "MD042", "MD045", "MD057"];

static EMPTY_LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]+)\]\(\s*#?\s*\)").expect("빈 링크"));
static NO_ALT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"!\[(\s*)\]\(([^)]+)\)").expect("대체 글"));

/// 줄 안의 빈 링크 `[글]()`·`[글](#)` (그림 `![…]()`은 아님): (링크 전체 범위, 글 범위). 인라인 코드 안은 보지 않는다.
pub fn empty_links(line: &str) -> Vec<(Range<usize>, Range<usize>)> {
    let s = mask_code_spans(line);
    EMPTY_LINK
        .captures_iter(&s)
        .filter_map(|c| {
            let (m, t) = (c.get(0)?, c.get(1)?);
            (!s[..m.start()].ends_with('!')).then(|| (m.range(), t.range()))
        })
        .collect()
}

/// 줄 안의 대체 텍스트 없는 그림: (대괄호 안 범위, 파일 이름으로 만든 대체 텍스트). 이름을 만들 수 없으면(데이터 URI,
/// `/`로 끝나는 주소) 대체 텍스트가 빈 글이다 — 부르는 쪽이 건너뛴다.
pub fn missing_alts(line: &str) -> Vec<(Range<usize>, String)> {
    let s = mask_code_spans(line);
    NO_ALT
        .captures_iter(&s)
        .filter_map(|c| {
            let (inner, target) = (c.get(1)?, c.get(2)?);
            Some((inner.range(), alt_from_target(&line[target.range()])))
        })
        .collect()
}

/// 그림 주소 → 파일 이름(확장자 뺌). `<주소>`·제목(`"…"`)·질의·조각은 걷는다. 대괄호는 `\`로 막는다.
fn alt_from_target(target: &str) -> String {
    let t = target.trim();
    let t = if let Some(r) = t.strip_prefix('<') { r.split('>').next().unwrap_or("") } else { t.split_whitespace().next().unwrap_or("") };
    if t.starts_with("data:") {
        return String::new();
    }
    let path = t.split(['?', '#']).next().unwrap_or("");
    let name = path.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = match name.rfind('.') {
        Some(p) if p > 0 => &name[..p],
        _ => name,
    };
    stem.replace('[', "\\[").replace(']', "\\]")
}

/// ATX 제목 줄(인용 속도)의 단계를 `level`로 바꾼 줄. ATX 제목이 아니면 `None`.
pub fn set_atx_level(line: &str, level: usize) -> Option<String> {
    if !(1..=6).contains(&level) {
        return None;
    }
    let lead = line.len() - line.trim_start_matches([' ', '\t', '>']).len();
    let rest = &line[lead..];
    let hashes = rest.bytes().take_while(|&c| c == b'#').count();
    if !(1..=6).contains(&hashes) || rest[hashes..].chars().next().is_some_and(|c| c != ' ' && c != '\t') {
        return None;
    }
    Some(format!("{}{}{}", &line[..lead], "#".repeat(level), &rest[hashes..]))
}

/// MD001 이 걸린 제목 줄 `line`이 가져야 할 단계(앞 제목 단계 + 1). `text`는 그 줄까지(다음 줄 하나 더) 들어 있으면 된다.
pub fn md001_target_level(text: &str, line: usize) -> Option<usize> {
    let heads = headings(text);
    let at = heads.iter().position(|h| h.line == line)?;
    let prev = heads[..at].last()?.level;
    (heads[at].level > prev + 1).then_some(prev + 1)
}

/// 보고하는 규칙을 찾는다(줄 차례).
pub fn report(text: &str) -> Vec<Report> {
    let lines = split_lines(text);
    let fence = fence_lines(text);
    let body_from = front_matter_end(&lines);
    let mut out = Vec::new();
    let heads = headings(text);
    let mut prev_level = 0;
    let mut seen: std::collections::HashSet<(usize, String)> = std::collections::HashSet::new();
    let mut h1 = 0;
    for h in &heads {
        if prev_level > 0 && h.level > prev_level + 1 {
            out.push(Report { rule: "MD001", line: h.line });
        }
        prev_level = h.level;
        let key = (h.level, h.title.trim().to_lowercase());
        // 제목이 수십만 개인 큰 문서에서 줄 훑기(Vec::contains)는 제곱으로 느려진다(100 MB 127 초) — 해시로 한 번에 판정한다
        if !key.1.is_empty() && seen.contains(&key) {
            out.push(Report { rule: "MD024", line: h.line });
        }
        seen.insert(key);
        if h.level == 1 {
            h1 += 1;
            if h1 > 1 {
                out.push(Report { rule: "MD025", line: h.line });
            }
        }
    }
    for (i, raw) in lines.iter().enumerate() {
        if i < body_from || fence.get(i).copied().unwrap_or(false) || !raw.contains(['[', ']']) {
            continue;
        }
        if !empty_links(raw).is_empty() {
            out.push(Report { rule: "MD042", line: i });
        }
        if !missing_alts(raw).is_empty() {
            out.push(Report { rule: "MD045", line: i });
        }
    }
    out.sort_by_key(|r| r.line);
    out
}

/// [`report`] + MD057(없는 로컬 파일, 원본 옛 LM001). 저장한 적 없는 문서(`doc_dir` 없음)는 기준이 없어 MD057 을 걸지 않는다
/// (원본 `TSCMarkdownLinter.Create` 와 같음). `exists` 는 시험에서 바꿔 끼운다.
pub fn report_with_files(text: &str, doc_dir: Option<&std::path::Path>, exists: impl Fn(&std::path::Path) -> bool) -> Vec<Report> {
    let mut out = report(text);
    if let Some(dir) = doc_dir {
        out.extend(md_studio_insert::links::broken_refs(text, dir, exists).into_iter().map(|b| Report { rule: "MD057", line: b.line }));
        out.sort_by_key(|r| r.line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(text: &str) -> Vec<(&'static str, usize)> {
        report(text).into_iter().map(|r| (r.rule, r.line)).collect()
    }

    #[test]
    fn headings_rules() {
        let t = "# 가\n\n### 다.\n본문\n\n# 가\n";
        assert_eq!(rules(t), vec![("MD001", 2), ("MD024", 5), ("MD025", 5)]);
    }

    #[test]
    fn inline_rules_skip_code() {
        let t = "주소 https://a.com 끝\n[링크](https://b.com) `[빈]()`\n[빈]() ![](x.png) ![설명](y.png) [샵](#)\n```\n[빈]()\n```\n";
        assert_eq!(rules(t), vec![("MD042", 2), ("MD045", 2)]);
        // 한글 뒤 자리도 바이트 그대로
        let line = "가나 [글]() 다 ![ ](그림/사진.png?v=1)";
        let e = empty_links(line);
        assert_eq!((&line[e[0].0.clone()], &line[e[0].1.clone()]), ("[글]()", "글"));
        let a = missing_alts(line);
        assert_eq!((&line[a[0].0.clone()], a[0].1.as_str()), (" ", "사진"));
        assert!(empty_links("![그림]()").is_empty());
        assert_eq!(missing_alts("![](data:image/png;base64,xx)")[0].1, "");
        assert_eq!(missing_alts("![](<a b/c[1].png> \"제목\")")[0].1, "c\\[1\\]");
    }

    #[test]
    fn heading_level_fixes() {
        assert_eq!(set_atx_level("### 다", 2).as_deref(), Some("## 다"));
        assert_eq!(set_atx_level("> #### 인용 ####", 3).as_deref(), Some("> ### 인용 ####"));
        assert_eq!(set_atx_level("# 가", 2).as_deref(), Some("## 가"));
        assert_eq!(set_atx_level("#태그", 2), None);
        assert_eq!(set_atx_level("본문", 2), None);
        assert_eq!(md001_target_level("# 가\n\n#### 라\n", 2), Some(2));
        assert_eq!(md001_target_level("# 가\n\n## 나\n", 2), None);
    }

    /// F7 규칙(`autofix::RULES`)과 이 모듈의 규칙은 겹치지 않는다 — 문제 목록에 같은 문제가 두 번 오르지 않고,
    /// F7 뒤에는 F7 규칙 문제가 남지 않는다(`autofix` 시험이 확인).
    #[test]
    fn rules_do_not_overlap_autofix() {
        for r in RULES {
            assert!(!md_studio_editing::autofix::RULES.contains(&r), "{r}");
        }
        let t = "#제목.\n본문 https://a.com\n## 둘:\n끝";
        assert!(rules(t).iter().all(|(r, _)| RULES.contains(r)), "{:?}", rules(t));
    }

    #[test]
    fn final_newline_is_not_reported_here() {
        assert!(rules("글").is_empty());
        assert!(rules("").is_empty());
    }

    #[test]
    fn missing_files_only_with_folder() {
        let t = "[a](a.md) [b](b.md)\n";
        assert!(report_with_files(t, None, |_| false).is_empty());
        let r = report_with_files(t, Some(std::path::Path::new("C:/d")), |p| p.ends_with("a.md"));
        assert_eq!(r, vec![Report { rule: "MD057", line: 0 }]);
    }
}

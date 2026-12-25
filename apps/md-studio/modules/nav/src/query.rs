//! 파일에서 찾기의 검색어 연산자(원본 `LumiMD.SearchQuery`, 뜻은 옵시디언과 같다).
//!
//! - `path:조각` 찾을 위치 기준 상대 경로에 그 조각이 있어야(구분자 `\`·`/` 무관, 대소문자 무시).
//! - `file:조각` 파일 **이름**에 그 조각(폴더 이름에 걸리면 안 된다).
//! - `line:(a b)` 같은 줄에 모두 있는 낱말(줄 **번호**가 아니다). 나머지가 비면 첫 낱말로 훑고 나머지는 줄에서 거른다.
//! - 값은 `"따옴표"`로 빈칸을 품고 `(괄호)`로 여럿을 묶는다(모두 맞아야). 값이 빈 연산자(`path:`)는 그냥 낱말이다.
//! - 모르는 연산자(`http://…`)는 낱말. 연산자가 하나도 없으면 적은 그대로(여러 칸 빈칸도) 찾는다.
//!
//! 여기에 더한 것(원본에 없음, 옵시디언의 `-` 를 따름):
//! - `-낱말`·`-"구절"` 그 글이 든 **줄**은 결과에서 뺀다. `-path:…`·`-file:…` 그 파일을 뺀다.
//!   `-` 바로 뒤가 글자·따옴표·괄호일 때만 연산자다(`-1`·`-`·`--` 는 낱말 그대로).

/// 가른 검색어.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Query {
    pub paths: Vec<String>,
    pub files: Vec<String>,
    pub line_terms: Vec<String>,
    /// 빼는 줄 낱말(`-낱말`).
    pub exclude_terms: Vec<String>,
    /// 빼는 경로 조각(`-path:`).
    pub exclude_paths: Vec<String>,
    /// 빼는 이름 조각(`-file:`).
    pub exclude_files: Vec<String>,
    /// 연산자가 아닌 낱말을 빈칸 하나로 이은 것.
    pub rest: String,
    pub has_operators: bool,
}

/// 빈칸으로 가른다(따옴표·괄호 안의 빈칸은 가르지 않는다).
fn split_tokens(text: &str) -> Vec<String> {
    let (mut out, mut cur) = (Vec::new(), String::new());
    let (mut quote, mut depth) = (false, 0usize);
    for c in text.chars() {
        if c == '"' {
            quote = !quote;
        } else if !quote && c == '(' {
            depth += 1;
        } else if !quote && c == ')' && depth > 0 {
            depth -= 1;
        }
        if !quote && depth == 0 && (c == ' ' || c == '\t') {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        cur.push(c);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(s: &str) -> &str {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') { &s[1..s.len() - 1] } else { s }
}

/// 연산자 값: `(a "b c")` 면 여럿, 아니면 하나. 빈 것은 버린다.
fn value_terms(v: &str) -> Vec<String> {
    let parts = if v.len() >= 2 && v.starts_with('(') && v.ends_with(')') { split_tokens(&v[1..v.len() - 1]) } else { vec![v.to_string()] };
    parts.iter().map(|p| unquote(p).to_string()).filter(|t| !t.is_empty()).collect()
}

/// 검색어를 가른다(연산자 이름은 대소문자 무시).
pub fn parse(query: &str) -> Query {
    let mut q = Query::default();
    let mut rest = Vec::new();
    for token in split_tokens(query) {
        let (neg, body) = match token.strip_prefix('-') {
            Some(b) if b.chars().next().is_some_and(|c| c.is_alphabetic() || c == '"' || c == '(') => (true, b),
            _ => (false, token.as_str()),
        };
        if let Some(colon) = body.find(':').filter(|&c| c > 0) {
            let name = body[..colon].to_lowercase();
            if matches!(name.as_str(), "path" | "file" | "line") {
                let terms = value_terms(&body[colon + 1..]);
                if !terms.is_empty() {
                    q.has_operators = true;
                    let list = match (name.as_str(), neg) {
                        ("path", false) => &mut q.paths,
                        ("file", false) => &mut q.files,
                        ("line", false) => &mut q.line_terms,
                        ("path", true) => &mut q.exclude_paths,
                        ("file", true) => &mut q.exclude_files,
                        _ => &mut q.exclude_terms,
                    };
                    list.extend(terms);
                    continue;
                }
            }
        }
        if neg {
            let terms = value_terms(body);
            if !terms.is_empty() {
                q.has_operators = true;
                q.exclude_terms.extend(terms);
                continue;
            }
        }
        rest.push(token);
    }
    q.rest = rest.join(" ");
    q
}

impl Query {
    /// 엔진에 넘길 무늬: 연산자가 없으면 적은 그대로, 있으면 나머지 — 그것도 비면 첫 `line:` 낱말.
    pub fn scan_text(&self, raw: &str) -> String {
        if !self.has_operators {
            return raw.to_string();
        }
        if self.rest.is_empty()
            && let Some(first) = self.line_terms.first()
        {
            return first.clone();
        }
        self.rest.clone()
    }

    /// 그 파일이 경로·이름 조건에 맞는가(대소문자 무시). `rel` 은 찾을 위치 기준 상대 경로.
    pub fn path_matches(&self, rel: &str) -> bool {
        let path = norm(rel);
        let name = path.rsplit('/').next().unwrap_or("");
        self.paths.iter().all(|f| path.contains(&norm(f)))
            && self.files.iter().all(|f| name.contains(&f.to_lowercase()))
            && !self.exclude_paths.iter().any(|f| path.contains(&norm(f)))
            && !self.exclude_files.iter().any(|f| name.contains(&f.to_lowercase()))
    }

    /// 그 줄이 `line:` 낱말을 모두 담고, 빼는 낱말은 하나도 담지 않는가.
    pub fn line_matches(&self, line: &str, case: bool) -> bool {
        let fold = |s: &str| if case { s.to_string() } else { s.to_lowercase() };
        let l = fold(line);
        self.line_terms.iter().all(|t| l.contains(&fold(t))) && !self.exclude_terms.iter().any(|t| l.contains(&fold(t)))
    }

    /// 줄 조건이 있는가(없으면 엔진 결과를 그대로 쓴다).
    pub fn filters_lines(&self) -> bool {
        !self.line_terms.is_empty() || !self.exclude_terms.is_empty()
    }

    pub fn filters_paths(&self) -> bool {
        !(self.paths.is_empty() && self.files.is_empty() && self.exclude_paths.is_empty() && self.exclude_files.is_empty())
    }
}

fn norm(p: &str) -> String {
    p.replace('\\', "/").to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclusions() {
        let q = parse("예산 -초안 -path:archive -file:old");
        assert_eq!(q.rest, "예산");
        assert_eq!(q.exclude_terms, vec!["초안"]);
        assert!(q.path_matches("notes/a.md"));
        assert!(!q.path_matches("Archive\\a.md"));
        assert!(!q.path_matches("x/old-a.md"));
        assert!(q.line_matches("예산 확정", false));
        assert!(!q.line_matches("예산 초안", false));
    }

    #[test]
    fn dash_numbers_stay_words() {
        let q = parse("-1 - --");
        assert!(!q.has_operators);
        assert_eq!(q.scan_text("-1 - --"), "-1 - --");
    }
}

//! 새 문서 서식·조각 목록(원본 `LumiMD.Templates`). 토큰 채우기는 [`crate::tokens`] 가 한다.
//!
//! 원본 규칙:
//! - 곁다리 목록 파일을 두지 않는다 — **한 파일이 곧 한 서식**이고 꾸밈은 파일 맨 위 `<!-- lumi: … -->` 블록에 있다
//!   (front matter 가 아닌 까닭: 서식 중에는 만들 문서의 머리말을 본문으로 갖는 것이 있다).
//! - 종류는 **뿌리**가 정한다(`templates` = 새 문서, `snippets` = 커서 자리 조각). **분류는 폴더**다(한 겹).
//! - 블록이 없어도 목록에 나온다 — 그때는 파일 이름이 표시 이름.
//! - 사용자 것은 사용자 폴더에 둔다. 같은 상대 경로가 양쪽에 있으면 **사용자 것이 이긴다**.
//! - 배포본은 지울 수 없다 — 숨길 뿐(`hidden` 목록, 상대 경로 소문자).
//! - 정렬: 분류 차례 → 항목 차례(`order`, 없으면 맨 뒤) → 이름.
//! - `lumi` 블록은 **떼고** 본문을 돌려준다.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// 서식 종류(어느 뿌리에서 왔나).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Document,
    Snippet,
}

/// 서식 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Template {
    /// 분류(폴더 이름). 뿌리에 있으면 빈 글.
    pub category: String,
    pub name: String,
    pub summary: String,
    pub keywords: String,
    pub path: PathBuf,
    /// 「다른 이름으로 저장」이 권할 이름.
    pub save_as: String,
    pub order: i64,
    pub user: bool,
    /// 뿌리 기준 상대 경로(소문자, `/`). 숨기기 열쇠.
    pub key: String,
}

impl Template {
    /// 찾기: 이름·설명·검색어·분류에 낱말이 모두 들었나(대소문자 무시).
    pub fn matches(&self, query: &str) -> bool {
        let hay = format!("{} {} {} {}", self.name, self.summary, self.keywords, self.category).to_lowercase();
        query.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
    }
}

/// `<!-- lumi: … -->` 블록의 값들과 블록 뒤 본문.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Meta {
    pub fields: BTreeMap<String, String>,
    pub body: String,
}

/// 맨 앞의 `lumi` 블록을 읽는다. 없으면 본문 전체.
pub fn parse_meta(text: &str) -> Meta {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lead = t.trim_start_matches([' ', '\t', '\r', '\n']);
    let Some(rest) = lead.strip_prefix("<!--") else { return Meta { fields: BTreeMap::new(), body: t.to_string() } };
    let rest_trim = rest.trim_start();
    let Some(inner_start) = rest_trim.strip_prefix("lumi:") else { return Meta { fields: BTreeMap::new(), body: t.to_string() } };
    let Some(end) = inner_start.find("-->") else { return Meta { fields: BTreeMap::new(), body: t.to_string() } };
    let mut fields = BTreeMap::new();
    for line in inner_start[..end].lines() {
        if let Some((k, v)) = line.split_once(':') {
            let k = k.trim();
            if !k.is_empty() {
                fields.insert(k.to_string(), v.trim().to_string());
            }
        }
    }
    let mut body = &inner_start[end + 3..];
    // 블록 바로 뒤 줄바꿈 하나는 블록 몫
    body = body.strip_prefix("\r\n").or_else(|| body.strip_prefix('\n')).unwrap_or(body);
    Meta { fields, body: body.to_string() }
}

fn is_md(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn read_root(root: &Path, user: bool, out: &mut BTreeMap<String, Template>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut entries: Vec<(String, PathBuf)> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            let cat = e.file_name().to_string_lossy().into_owned();
            for f in std::fs::read_dir(&p).into_iter().flatten().flatten() {
                let fp = f.path();
                if fp.is_file() && is_md(&fp) {
                    entries.push((cat.clone(), fp));
                }
            }
        } else if p.is_file() && is_md(&p) {
            entries.push((String::new(), p));
        }
    }
    for (category, path) in entries {
        let file = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let key = if category.is_empty() { file.to_lowercase() } else { format!("{}/{}", category, file).to_lowercase() };
        // 블록만 보면 되므로 앞부분만 읽는다
        let text = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b[..b.len().min(4096)]).into_owned()).unwrap_or_default();
        let meta = parse_meta(&text);
        let stem = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let get = |k: &str| meta.fields.get(k).cloned().unwrap_or_default();
        let name = Some(get("name")).filter(|s| !s.is_empty()).unwrap_or(stem);
        let order = get("order").parse::<i64>().unwrap_or(i64::MAX);
        out.insert(
            key.clone(),
            Template { category, name, summary: get("summary"), keywords: get("keywords"), path, save_as: get("saveAs"), order, user, key },
        );
    }
}

/// 배포본 뿌리와 사용자 뿌리를 겹쳐 읽는다(사용자 것이 이긴다, 숨긴 배포본은 뺀다).
pub fn load(shipped: Option<&Path>, user: Option<&Path>, hidden: &[String]) -> Vec<Template> {
    let mut map = BTreeMap::new();
    if let Some(s) = shipped {
        read_root(s, false, &mut map);
        map.retain(|k, _| !hidden.iter().any(|h| h.eq_ignore_ascii_case(k)));
    }
    if let Some(u) = user {
        read_root(u, true, &mut map);
    }
    let mut v: Vec<Template> = map.into_values().collect();
    // 분류 차례: 분류 안 가장 작은 order
    let mut cat_order: BTreeMap<String, i64> = BTreeMap::new();
    for t in &v {
        let e = cat_order.entry(t.category.clone()).or_insert(i64::MAX);
        *e = (*e).min(t.order);
    }
    v.sort_by(|a, b| {
        (cat_order[&a.category], &a.category, a.order, a.name.to_lowercase()).cmp(&(cat_order[&b.category], &b.category, b.order, b.name.to_lowercase()))
    });
    v
}

/// 이름으로 찾는다: 똑같은 이름, 없으면 대소문자를 가리지 않은 이름(MCP `list_library` 이름·플러그인 `template.list` 이름).
pub fn find<'a>(all: &'a [Template], name: &str) -> Option<&'a Template> {
    all.iter().find(|t| t.name == name).or_else(|| all.iter().find(|t| t.name.eq_ignore_ascii_case(name)))
}

/// 본문(블록을 뗀 글)을 읽는다. 못 읽으면 `None`.
pub fn body(t: &Template) -> Option<String> {
    let bytes = std::fs::read(&t.path).ok()?;
    let text = String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    Some(parse_meta(&text).body)
}

/// 언어 폴더(`<root>/<lang>`, 없으면 `ko`).
pub fn lang_dir(root: &Path, lang: &str) -> Option<PathBuf> {
    [lang, "ko"].iter().map(|l| root.join(l)).find(|p| p.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_block_is_parsed_and_stripped() {
        let m = parse_meta("<!-- lumi:\n  summary: 요약\n  order: 30\n  saveAs: README.md\n-->\n# {{커서}}\n");
        assert_eq!(m.fields["summary"], "요약");
        assert_eq!(m.fields["order"], "30");
        assert_eq!(m.body, "# {{커서}}\n");
        // 블록이 아닌 주석·front matter 는 본문 그대로
        let plain = "<!-- 그냥 주석 -->\n본문";
        assert_eq!(parse_meta(plain).body, plain);
        assert_eq!(parse_meta("---\ntitle: x\n---\n").body, "---\ntitle: x\n---\n");
    }

    #[test]
    fn user_overrides_shipped_and_hidden_are_dropped() {
        let t = tempfile::tempdir().unwrap();
        let (ship, user) = (t.path().join("ship"), t.path().join("user"));
        std::fs::create_dir_all(ship.join("개발")).unwrap();
        std::fs::create_dir_all(user.join("개발")).unwrap();
        std::fs::write(ship.join("개발/PR.md"), "<!-- lumi:\n name: PR 설명\n order: 2\n-->\nship").unwrap();
        std::fs::write(ship.join("개발/이슈.md"), "<!-- lumi:\n order: 1\n-->\n이슈").unwrap();
        std::fs::write(ship.join("빈 문서.md"), "").unwrap();
        std::fs::write(ship.join("숨김.md"), "").unwrap();
        std::fs::write(user.join("개발/PR.md"), "user").unwrap();
        let v = load(Some(&ship), Some(&user), &["숨김.md".into()]);
        let names: Vec<&str> = v.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["이슈", "PR", "빈 문서"], "분류 차례 → 항목 차례 → 이름, 블록 없으면 파일 이름");
        let pr = v.iter().find(|t| t.key == "개발/pr.md").unwrap();
        assert!(pr.user, "같은 상대 경로는 사용자 것이 이긴다");
        assert_eq!(body(pr).unwrap(), "user");
        assert!(v[0].matches("이슈 개발"));
        assert!(!v[0].matches("없는말"));
    }
}

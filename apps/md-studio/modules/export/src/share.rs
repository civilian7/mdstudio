//! 붙여넣을 자리 목록 파일 `targets.json`(원본 `LumiMD.ShareTargets`). 대상은 바깥 사정(그 사이트가 무엇을 받는가)으로 늘어나므로
//! 코드가 아니라 **파일**에 둔다: 함께 배포한 `<exe>/resources/share/targets.json`, 사용자 `<설정 폴더>/share/targets.json`
//! (뒤에 온다, 같은 `name` 이면 이긴다).
//!
//! 원본 규칙 그대로:
//! - **내장 목록(인라인 HTML·순수 HTML)은 지우지 않는다** — 파일이 없거나 깨져도 빈 목록이 되지 않는다. 파일은 덧붙이거나 덮어쓴다.
//! - `name` 은 식별자(번역하지 않는다). 다른 언어 화면 글은 `names`·`notes`(`{"en": "…"}`), 없으면 `name`·`note`.
//! - `payload`: `inlineHtml` · `fileHtml` · `markdown`. 모르는 값의 항목은 건너뛴다(앱이 죽지 않게).
//! - `style` 칸은 원본도 아직 읽지 않는다(자리만) — 여기도 읽지 않고 보존만 하지 않는다(파일은 사용자 것, 쓰지 않음).

use std::collections::HashMap;
use std::path::Path;

use serde::Deserialize;

/// 담는 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payload {
    InlineHtml,
    FileHtml,
    Markdown,
}

/// 붙여넣을 자리 하나.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    /// 식별자(파일의 `name`).
    pub name: String,
    pub payload: Payload,
    note: String,
    names: HashMap<String, String>,
    notes: HashMap<String, String>,
    /// 내장(코드)인가.
    pub builtin: bool,
}

impl Target {
    /// 화면 이름(언어별 값이 있으면 그것).
    pub fn label(&self, lang: &str) -> &str {
        self.names.get(lang).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or(&self.name)
    }

    pub fn note(&self, lang: &str) -> &str {
        self.notes.get(lang).map(String::as_str).filter(|s| !s.is_empty()).unwrap_or(&self.note)
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawTarget {
    name: String,
    note: String,
    payload: String,
    names: HashMap<String, String>,
    notes: HashMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawFile {
    targets: Vec<RawTarget>,
}

/// 내장 두 줄(원본 2026-09-22 결정: 인라인 style HTML · 순수 HTML). 이름은 원본 한국어 식별자.
pub fn builtin() -> Vec<Target> {
    let mk = |name: &str, en: &str, payload, note: &str, note_en: &str| Target {
        name: name.into(),
        payload,
        note: note.into(),
        names: HashMap::from([("en".to_string(), en.to_string())]),
        notes: HashMap::from([("en".to_string(), note_en.to_string())]),
        builtin: true,
    };
    vec![
        mk(
            "인라인 스타일 HTML",
            "Inline-styled HTML",
            Payload::InlineHtml,
            "네이버 블로그·티스토리·브런치처럼 리치 에디터에 붙여넣는 곳. 서식이 태그마다 박혀 있어 붙여넣어도 모양이 남습니다.",
            "For rich editors such as blogs: every tag carries its own style, so pasting keeps the look.",
        ),
        mk(
            "순수 HTML",
            "Plain HTML",
            Payload::FileHtml,
            "HTML 을 직접 다루는 곳(워드프레스 HTML 편집, Confluence 소스 등). <style> 을 가진 온전한 HTML 입니다.",
            "For places that take HTML directly (HTML editors, wiki sources): a complete HTML with a <style>.",
        ),
    ]
}

/// 파일 하나를 읽어 `into` 에 덧붙이거나 덮어쓴다. 깨진 파일은 까닭을 돌려주고 목록은 그대로.
pub fn merge_file(into: &mut Vec<Target>, text: &str) -> Result<usize, String> {
    let raw: RawFile = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut n = 0;
    for r in raw.targets {
        let name = r.name.trim().to_string();
        let payload = match r.payload.trim() {
            "inlineHtml" => Payload::InlineHtml,
            "fileHtml" => Payload::FileHtml,
            "markdown" => Payload::Markdown,
            _ => continue,
        };
        if name.is_empty() {
            continue;
        }
        let t = Target { name: name.clone(), payload, note: r.note, names: r.names, notes: r.notes, builtin: false };
        match into.iter_mut().find(|x| x.name == name) {
            Some(x) => *x = t,
            None => into.push(t),
        }
        n += 1;
    }
    Ok(n)
}

/// 내장 + 파일들(차례대로, 없는 파일은 건너뜀). 깨진 파일의 (경로, 까닭)도 돌려준다.
pub fn load(files: &[&Path]) -> (Vec<Target>, Vec<(String, String)>) {
    let mut out = builtin();
    let mut errors = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(f) else { continue };
        if let Err(e) = merge_file(&mut out, &text) {
            errors.push((f.display().to_string(), e));
        }
    }
    (out, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_stays_and_user_file_adds_or_overrides() {
        let mut t = builtin();
        assert_eq!(t.len(), 2);
        let n = merge_file(
            &mut t,
            r#"{ "targets": [
                { "name": "벨로그", "note": "마크다운 그대로", "payload": "markdown", "names": { "en": "Velog" } },
                { "name": "순수 HTML", "note": "덮음", "payload": "fileHtml" },
                { "name": "x", "payload": "pdf" },
                { "name": "", "payload": "markdown" }
            ] }"#,
        )
        .unwrap();
        assert_eq!(n, 2);
        assert_eq!(t.len(), 3);
        assert_eq!(t[1].note("ko"), "덮음");
        assert_eq!(t[2].label("en"), "Velog");
        assert_eq!(t[2].label("ko"), "벨로그");
        assert_eq!(t[2].payload, Payload::Markdown);
        assert!(merge_file(&mut t, "{ broken").is_err());
        assert_eq!(t.len(), 3, "깨진 파일은 목록을 바꾸지 않는다");
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("t.json");
        std::fs::write(&bad, "nope").unwrap();
        let (all, errs) = load(&[&bad, &dir.path().join("none.json")]);
        assert_eq!(all.len(), 2);
        assert_eq!(errs.len(), 1);
    }
}

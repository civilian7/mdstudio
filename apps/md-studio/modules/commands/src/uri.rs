//! `lumimd://` 주소(원본 `LumiMD.Uri`). 만들기(`MdBuildOpenUri`)와, 만든 주소를 되푸는 풀기.
//!
//! - 아는 폴더(탐색기 루트) 안이면 2단계 모양 `lumimd://open?folder=<폴더 이름>&file=<상대 경로>`,
//!   밖이면 1단계 모양 `lumimd://open?path=<절대 경로>`. 줄은 `&line=N`(1부터, 0 이면 넣지 않음).
//! - ★폴더는 **이름**으로 적는다 — 같은 이름의 앞선 폴더가 있으면 풀 때 그쪽으로 가므로 그 폴더로는 만들지 않는다.
//! - 퍼센트 인코딩: UTF-8 바이트마다, `A-Z a-z 0-9 - . _ ~ :` 와(경로면) `/` 만 그대로.
//! - 풀기는 원본 검증 가운데 이 앱이 만드는 모양을 다시 읽는 데 필요한 것만 한다(스킴·동작·인자 겹침·`#`·길이).

/// URL 프로토콜 스킴.
pub const SCHEME: &str = "lumimd";
/// 받아 줄 주소의 최대 길이.
pub const MAX_LEN: usize = 4096;

/// 퍼센트 인코딩(원본 `PercentEncode`).
pub fn percent_encode(text: &str, keep_slash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for &b in text.as_bytes() {
        let c = b as char;
        if b < 0x80 && (c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_' | '~' | ':') || (keep_slash && c == '/')) {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// 퍼센트 인코딩 풀기. 잘못된 `%`·UTF-8 이 아니면 `None`.
pub fn percent_decode(text: &str) -> Option<String> {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = text.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn norm(p: &str) -> String {
    p.replace('/', "\\").trim_end_matches('\\').to_lowercase()
}

/// `path`가 `folder` 아래인가(대소문자·구분자 무시, 같은 경로는 아님).
pub fn is_under(path: &str, folder: &str) -> bool {
    let (p, f) = (norm(path), norm(folder));
    !f.is_empty() && p.len() > f.len() + 1 && p.starts_with(&f) && p.as_bytes()[f.len()] == b'\\'
}

fn last_name(folder: &str) -> &str {
    let t = folder.trim_end_matches(['\\', '/']);
    t.rsplit(['\\', '/']).next().unwrap_or(t)
}

/// 2단계 주소의 폴더 이름 → 아는 폴더(마지막 이름이 같은 첫 폴더, 원본 `MdResolveUriFolder`).
pub fn resolve_folder<'a>(name: &str, folders: &'a [String]) -> Option<&'a str> {
    folders.iter().map(String::as_str).find(|f| !name.is_empty() && last_name(f).to_lowercase() == name.to_lowercase())
}

/// 문서를 여는 주소(원본 `MdBuildOpenUri`).
pub fn build_open_uri(path: &str, folders: &[String], line: usize) -> String {
    let mut uri = String::new();
    for folder in folders {
        let trimmed = folder.trim_end_matches(['\\', '/']);
        if trimmed.is_empty() || !is_under(path, trimmed) {
            continue;
        }
        // 이름으로 되찾을 수 있는 폴더만
        if resolve_folder(last_name(trimmed), folders).is_none_or(|f| norm(f) != norm(trimmed)) {
            continue;
        }
        let rel = path[trimmed.len() + 1..].replace('\\', "/");
        uri = format!("{SCHEME}://open?folder={}&file={}", percent_encode(last_name(trimmed), false), percent_encode(&rel, true));
        break;
    }
    if uri.is_empty() {
        uri = format!("{SCHEME}://open?path={}", percent_encode(&path.replace('\\', "/"), true));
    }
    if line > 0 {
        uri.push_str(&format!("&line={line}"));
    }
    uri
}

/// 열어 달라는 것.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OpenRequest {
    /// 1단계 모양의 절대 경로(역슬래시).
    pub path: Option<String>,
    /// 2단계 모양의 폴더 이름.
    pub folder: Option<String>,
    /// 2단계 모양의 상대 경로(역슬래시).
    pub file: Option<String>,
    /// 줄(1부터, 0 = 지정 없음).
    pub line: usize,
}

/// 풀지 못한 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UriError {
    Syntax,
    Scheme,
    Action,
    Param,
    MissingPath,
    Encoding,
    Line,
    MixedForm,
}

/// 주소를 푼다.
pub fn parse_open_uri(uri: &str) -> Result<OpenRequest, UriError> {
    let uri = uri.trim();
    if uri.is_empty() || uri.len() > MAX_LEN || uri.contains('#') {
        return Err(UriError::Syntax);
    }
    let (scheme, rest) = uri.split_once(':').ok_or(UriError::Scheme)?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return Err(UriError::Scheme);
    }
    let rest = rest.strip_prefix("//").ok_or(UriError::Syntax)?;
    let (action, query) = rest.split_once('?').unwrap_or((rest, ""));
    if !action.trim_end_matches('/').eq_ignore_ascii_case("open") {
        return Err(UriError::Action);
    }
    if query.is_empty() {
        return Err(UriError::MissingPath);
    }
    let mut req = OpenRequest::default();
    let mut seen = std::collections::HashSet::new();
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').ok_or(UriError::Syntax)?;
        let k = k.to_ascii_lowercase();
        if !seen.insert(k.clone()) {
            return Err(UriError::Param);
        }
        let v = percent_decode(v).ok_or(UriError::Encoding)?;
        match k.as_str() {
            "path" => req.path = Some(v.replace('/', "\\")),
            "folder" => req.folder = Some(v),
            "file" => req.file = Some(v.replace('/', "\\")),
            "line" => req.line = v.parse::<usize>().ok().filter(|n| (1..=10_000_000).contains(n)).ok_or(UriError::Line)?,
            _ => return Err(UriError::Param),
        }
    }
    if req.path.is_some() && (req.folder.is_some() || req.file.is_some()) {
        return Err(UriError::MixedForm);
    }
    if req.path.is_none() && (req.folder.is_none() || req.file.is_none()) {
        return Err(UriError::MissingPath);
    }
    Ok(req)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_known_folders_uses_path_form() {
        let u = build_open_uri(r"C:\문서\a b.md", &[], 0);
        assert_eq!(u, "lumimd://open?path=C:/%EB%AC%B8%EC%84%9C/a%20b.md");
        assert_eq!(parse_open_uri(&u).unwrap().path.as_deref(), Some(r"C:\문서\a b.md"));
    }

    #[test]
    fn inside_folder_uses_folder_form_and_line() {
        let f = vec![r"D:\notes\".to_string()];
        let u = build_open_uri(r"D:\Notes\sub\x&y.md", &f, 12);
        assert_eq!(u, "lumimd://open?folder=notes&file=sub/x%26y.md&line=12");
        let r = parse_open_uri(&u).unwrap();
        assert_eq!((r.folder.as_deref(), r.file.as_deref(), r.line), (Some("notes"), Some(r"sub\x&y.md"), 12));
    }

    #[test]
    fn shadowed_folder_name_falls_back() {
        // 같은 이름의 앞선 폴더가 있으면 그 폴더로는 만들지 않는다
        let f = vec![r"C:\a\notes".to_string(), r"D:\notes".to_string()];
        assert!(build_open_uri(r"D:\notes\x.md", &f, 0).contains("path="));
    }

    #[test]
    fn rejects_bad_forms() {
        assert_eq!(parse_open_uri("http://open?path=x"), Err(UriError::Scheme));
        assert_eq!(parse_open_uri("lumimd://run?path=x"), Err(UriError::Action));
        assert_eq!(parse_open_uri("lumimd://open?path=a&path=b"), Err(UriError::Param));
        assert_eq!(parse_open_uri("lumimd://open?path=a&folder=b&file=c"), Err(UriError::MixedForm));
        assert_eq!(parse_open_uri("lumimd://open?path=a&line=0"), Err(UriError::Line));
        assert_eq!(parse_open_uri("lumimd://open?path=a#x"), Err(UriError::Syntax));
    }
}

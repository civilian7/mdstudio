//! 내보내기 창의 저장 자리 규칙(툴킷 독립): 파일 이름 확장자 바꾸기·붙이기, 쓸 수 없는 이름 거르기.
//!
//! - 갈래를 바꾸면 이름은 그대로 두고 **확장자만** 바꾼다([`swap_ext`]). 지금 확장자가 아는 문서 확장자일 때만 떼어 낸다
//!   (`v1.2` 처럼 점이 든 이름의 끝을 확장자로 잘못 떼지 않게).
//! - 고정 확장자 갈래(PDF·HTML·아래한글·Word)는 이름의 확장자가 다르면 갈래 확장자를 붙인다([`final_name`],
//!   Windows 저장 창과 같은 관례). Pandoc 은 확장자로 형식을 고르므로 적은 그대로 쓰고, 없으면 오류.
//! - Windows 에서 만들 수 없는 이름(금지 문자·예약 이름·끝 점/공백)은 모든 OS 에서 거부한다(문서를 옮겨도 열리게).
//!   실행 파일 확장자로는 쓰지 않는다(「내보낸 뒤 열기」가 그 파일을 실행하지 않게).

/// 갈래를 바꿀 때 떼어 낼 수 있는 확장자(우리 갈래 + Pandoc 이 흔히 쓰는 것).
const KNOWN_EXTS: &[&str] = &[
    "pdf", "html", "htm", "hwp", "hwpx", "docx", "doc", "odt", "epub", "rtf", "tex", "latex", "txt", "md", "markdown", "rst", "adoc", "org",
    "pptx", "typ", "xml", "json", "ipynb",
];

/// 쓰지도 열지도 않는 확장자(실행 파일·바로 가기·레지스트리 — `lumi-script-db` 쓰기 금지 목록과 같다).
pub(crate) const BLOCKED_EXTS: &[&str] = &[
    "exe", "dll", "bat", "cmd", "com", "ps1", "psm1", "vbs", "vbe", "wsf", "wsh", "hta", "msi", "msp", "scr", "lnk", "reg", "cpl", "sys",
    "sh", "app", "pif", "js", "jse",
];

const RESERVED: &[&str] = &["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
const MAX_CHARS: usize = 200;

/// 쓸 수 없는 파일 이름의 까닭.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NameError {
    Empty,
    BadChar(char),
    BadEnd,
    Reserved,
    TooLong,
    Blocked,
    /// Pandoc: 확장자가 없다(형식을 고를 수 없다).
    NoExt,
}

/// `(이름, 확장자)` — 맨 앞 점(숨김 파일 꼴)은 확장자로 치지 않는다.
fn split_ext(name: &str) -> (&str, Option<&str>) {
    match name.rfind('.') {
        Some(i) if i > 0 && i + 1 < name.len() => (&name[..i], Some(&name[i + 1..])),
        _ => (name, None),
    }
}

/// 이름의 확장자(소문자).
pub(crate) fn ext_of(name: &str) -> Option<String> {
    split_ext(name.trim()).1.map(str::to_ascii_lowercase)
}

/// 확장자만 `ext`로 바꾼다(지금 확장자가 아는 문서 확장자가 아니면 이름 전체를 남기고 붙인다).
pub(crate) fn swap_ext(name: &str, ext: &str) -> String {
    let name = name.trim();
    let stem = match split_ext(name) {
        (stem, Some(e)) if KNOWN_EXTS.contains(&e.to_ascii_lowercase().as_str()) => stem,
        _ => name,
    };
    if stem.is_empty() {
        return name.to_string();
    }
    format!("{stem}.{ext}")
}

/// 실제로 쓸 이름. `ext` = 갈래 확장자(Pandoc 은 `None` = 적은 그대로).
pub(crate) fn final_name(name: &str, ext: Option<&str>) -> String {
    let name = name.trim();
    let Some(ext) = ext else { return name.to_string() };
    let same = |e: &str| e.eq_ignore_ascii_case(ext) || (ext == "html" && e.eq_ignore_ascii_case("htm"));
    // 맨 앞 점도 확장자로 본다(`.pdf` = 이름 없는 PDF — 검사가 빈 이름으로 거부한다)
    match name.rsplit_once('.') {
        Some((_, e)) if same(e) => name.to_string(),
        _ if name.is_empty() => String::new(),
        _ => format!("{name}.{ext}"),
    }
}

/// 이 이름으로 파일을 만들 수 있는가([`final_name`]을 지난 이름).
pub(crate) fn check_name(name: &str, need_ext: bool) -> Result<(), NameError> {
    if name.trim().is_empty() || name.rsplit_once('.').is_some_and(|(stem, _)| stem.trim().is_empty()) {
        return Err(NameError::Empty);
    }
    if let Some(c) = name.chars().find(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()) {
        return Err(NameError::BadChar(c));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Err(NameError::BadEnd);
    }
    if name.chars().count() > MAX_CHARS {
        return Err(NameError::TooLong);
    }
    // 예약 이름은 확장자가 붙어도 안 된다(`CON.pdf`, `com1.txt`)
    let head = name.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    let numbered = |p: &str| head.len() == 4 && head.starts_with(p) && head.as_bytes()[3].is_ascii_digit() && head.as_bytes()[3] != b'0';
    if RESERVED.contains(&head.as_str()) || numbered("COM") || numbered("LPT") {
        return Err(NameError::Reserved);
    }
    match ext_of(name) {
        Some(e) if BLOCKED_EXTS.contains(&e.as_str()) => Err(NameError::Blocked),
        None if need_ext => Err(NameError::NoExt),
        _ => Ok(()),
    }
}

/// 열어도 되는 파일인가(「내보낸 뒤 열기」 — 실행 파일 확장자는 열지 않는다).
pub(crate) fn safe_to_open(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| !BLOCKED_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swap_keeps_the_name_and_changes_only_known_extensions() {
        assert_eq!(swap_ext("150 킹제임스 흠정역.pdf", "html"), "150 킹제임스 흠정역.html");
        assert_eq!(swap_ext("보고서.HTML", "hwpx"), "보고서.hwpx");
        assert_eq!(swap_ext("v1.2", "pdf"), "v1.2.pdf", "모르는 꼬리는 확장자로 떼지 않는다");
        assert_eq!(swap_ext("이름만", "docx"), "이름만.docx");
        assert_eq!(swap_ext(".pdf", "html"), ".pdf.html");
    }

    #[test]
    fn final_name_appends_the_kind_extension() {
        assert_eq!(final_name("a", Some("pdf")), "a.pdf");
        assert_eq!(final_name("a.PDF", Some("pdf")), "a.PDF");
        assert_eq!(final_name("a.htm", Some("html")), "a.htm");
        assert_eq!(final_name("a.txt", Some("pdf")), "a.txt.pdf");
        assert_eq!(final_name(" a.odt ", None), "a.odt");
    }

    #[test]
    fn bad_names_are_rejected() {
        assert_eq!(check_name("", false), Err(NameError::Empty));
        assert_eq!(check_name(".pdf", false), Err(NameError::Empty));
        assert_eq!(check_name("a?b.pdf", false), Err(NameError::BadChar('?')));
        assert_eq!(check_name("a/b.pdf", false), Err(NameError::BadChar('/')));
        assert_eq!(check_name("a.pdf.", false), Err(NameError::BadEnd));
        assert_eq!(check_name("CON.pdf", false), Err(NameError::Reserved));
        assert_eq!(check_name("com1.pdf", false), Err(NameError::Reserved));
        assert!(check_name("com0.pdf", false).is_ok() && check_name("console.pdf", false).is_ok());
        assert_eq!(check_name("run.bat", false), Err(NameError::Blocked));
        assert_eq!(check_name("문서", true), Err(NameError::NoExt));
        assert_eq!(check_name(&"가".repeat(201), false), Err(NameError::TooLong));
        assert!(check_name("150 킹제임스 흠정역.pdf", false).is_ok());
        assert!(safe_to_open(std::path::Path::new("x.pdf")) && !safe_to_open(std::path::Path::new("x.EXE")) && !safe_to_open(std::path::Path::new("x")));
    }
}

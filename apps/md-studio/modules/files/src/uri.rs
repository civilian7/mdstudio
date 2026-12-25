//! `lumimd://` 주소 — 풀기·검증·명령줄 인자 찾기·알려진 자리 판정·만들기. 원본 `LumiMD.Uri`(사례 뭉치 `uri.json`).
//!
//! 디스크·네트워크를 모른다. **받는 쪽 검증은 이 한 곳**이고 앱은 이것을 지난 뒤에만 연다.
//! 주소 **만들기**(문서 주소 복사)는 `md_studio_commands::uri::build_open_uri`(묶음 L)가 한다 — 그쪽 풀기는 만든 모양을
//! 되읽는 데 필요한 것만 보므로, 바깥(브라우저·다른 앱)에서 오는 주소는 여기의 엄격한 [`parse`]를 지난다.
//! OS 에 스킴을 등록하는 일은 설치 프로그램 몫이다(앱은 `--uri <주소>` 인자를 받아 처리만 한다).
//!
//! 원본 규칙:
//! - 1단계 `lumimd://open?path=<절대 경로>[&line=N]`, 2단계 `lumimd://open?folder=<이름>&file=<상대 경로>[&line=N]`
//!   (옵시디언 vault=&file= 과 같은 생각 — 다른 PC 에서도 같은 주소가 같은 노트를 연다). 두 모양을 섞지 않는다.
//! - `#` 금지(조각), 4096자 상한, 인자 겹침·모르는 인자 거절(검사한 것과 연 것이 갈리는 고전 수법).
//! - 퍼센트는 **엄격히**: `+`는 `+`, 잘못된 UTF-8 은 거절(U+FFFD 로 바꾸면 검사한 경로와 연 경로가 갈린다).
//!   **풀고 나서 검사한다**(인코딩으로 감춘 `..`·`\\`가 비켜 가지 않게). `/`는 `\`로.
//! - 경로: `\\?\`·`\\.\` 장치, `\\` 네트워크, 금지 글자, 드라이브 절대 경로만, 드라이브 뒤 `:`(대체 스트림), 빈 조각,
//!   점 조각, 끝 점·빈칸(윈도우가 말없이 뗀다), 장치 이름(CON …), 문서 확장자만(.md·.markdown·.mdown·.mkd·.txt·.json·.jsonl·.xml).
//! - 줄은 1~10,000,000, 글자 그대로 정수.

/// 스킴(`:` 없이).
pub const SCHEME: &str = "lumimd";
/// 받아 줄 주소 최대 길이.
pub const MAX_LENGTH: usize = 4096;
const LINE_MAX: u32 = 10_000_000;
const DOC_EXTS: [&str; 8] = [".md", ".markdown", ".mdown", ".mkd", ".txt", ".json", ".jsonl", ".xml"];
const DEVICE_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6",
    "LPT7", "LPT8", "LPT9",
];

/// 거절 까닭.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UriError {
    Syntax,
    Scheme,
    Action,
    UnknownParam,
    DuplicateParam,
    MissingPath,
    BadEncoding,
    NotAbsolute,
    NetworkPath,
    DevicePath,
    DotSegment,
    Stream,
    BadChar,
    Extension,
    BadLine,
    MixedForm,
    NotRelative,
}

impl UriError {
    /// 로그·사례 뭉치에 쓰는 ASCII 이름(번역하지 않는다).
    pub fn id(self) -> &'static str {
        match self {
            UriError::Syntax => "syntax",
            UriError::Scheme => "scheme",
            UriError::Action => "action",
            UriError::UnknownParam => "unknownparam",
            UriError::DuplicateParam => "duplicateparam",
            UriError::MissingPath => "missingpath",
            UriError::BadEncoding => "badencoding",
            UriError::NotAbsolute => "notabsolute",
            UriError::NetworkPath => "networkpath",
            UriError::DevicePath => "devicepath",
            UriError::DotSegment => "dotsegment",
            UriError::Stream => "stream",
            UriError::BadChar => "badchar",
            UriError::Extension => "extension",
            UriError::BadLine => "badline",
            UriError::MixedForm => "mixedform",
            UriError::NotRelative => "notrelative",
        }
    }
}

/// 열어 달라는 것.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    /// 2단계 폴더 이름(1단계면 빈 값).
    pub folder: String,
    /// 갈 줄(1부터, 0 = 없음).
    pub line: u32,
    /// 검증을 지난 절대 경로(역슬래시, 1단계).
    pub path: String,
    /// 검증을 지난 폴더 안 상대 경로(역슬래시, 2단계).
    pub rel_file: String,
}

fn percent_decode(v: &str) -> Option<String> {
    let b = v.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'%' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        let hex = |c: u8| (c as char).to_digit(16);
        let (hi, lo) = (b.get(i + 1).copied().and_then(hex)?, b.get(i + 2).copied().and_then(hex)?);
        out.push((hi * 16 + lo) as u8);
        i += 3;
    }
    String::from_utf8(out).ok()
}

const BAD: [char; 6] = ['*', '?', '"', '<', '>', '|'];

fn check_segments(segments: &[&str]) -> Result<(), UriError> {
    for s in segments {
        if s.is_empty() {
            return Err(UriError::Syntax);
        }
        if *s == "." || *s == ".." {
            return Err(UriError::DotSegment);
        }
        if s.ends_with('.') || s.ends_with(' ') {
            return Err(UriError::BadChar);
        }
    }
    let name = segments.last().copied().unwrap_or("");
    let stem = name.split('.').next().unwrap_or("");
    if DEVICE_NAMES.iter().any(|d| d.eq_ignore_ascii_case(stem)) {
        return Err(UriError::DevicePath);
    }
    let ext = name.rfind('.').map(|i| &name[i..]).unwrap_or("");
    if DOC_EXTS.iter().any(|e| e.eq_ignore_ascii_case(ext)) { Ok(()) } else { Err(UriError::Extension) }
}

fn check_path(p: &str) -> Result<(), UriError> {
    if p.is_empty() {
        return Err(UriError::MissingPath);
    }
    // 접두를 먼저 — `\\?\`의 '?'가 금지 글자에 먼저 걸리면 진짜 까닭이 가려진다
    if p.starts_with("\\\\?\\") || p.starts_with("\\\\.\\") {
        return Err(UriError::DevicePath);
    }
    if p.starts_with("\\\\") {
        return Err(UriError::NetworkPath);
    }
    if p.chars().any(|c| c < ' ' || BAD.contains(&c)) {
        return Err(UriError::BadChar);
    }
    let b = p.as_bytes();
    if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
        return Err(UriError::NotAbsolute);
    }
    if p[2..].contains(':') {
        return Err(UriError::Stream);
    }
    check_segments(&p[3..].split('\\').collect::<Vec<_>>())
}

fn check_relative(r: &str) -> Result<(), UriError> {
    if r.is_empty() {
        return Err(UriError::MissingPath);
    }
    if r.starts_with('\\') || r.as_bytes().get(1) == Some(&b':') {
        return Err(UriError::NotRelative);
    }
    if r.chars().any(|c| c < ' ' || BAD.contains(&c)) {
        return Err(UriError::BadChar);
    }
    if r.contains(':') {
        return Err(UriError::Stream);
    }
    check_segments(&r.split('\\').collect::<Vec<_>>())
}

fn check_folder_name(n: &str) -> Result<(), UriError> {
    if n.is_empty() {
        return Err(UriError::MissingPath);
    }
    if n == "." || n == ".." {
        return Err(UriError::DotSegment);
    }
    if n.chars().any(|c| c < ' ' || ['\\', '/', ':'].contains(&c) || BAD.contains(&c)) {
        return Err(UriError::BadChar);
    }
    Ok(())
}

/// 주소를 풀고 검증한다.
pub fn parse(uri: &str) -> Result<Request, UriError> {
    let uri = uri.trim();
    if uri.is_empty() || uri.chars().count() > MAX_LENGTH || uri.contains('#') {
        return Err(UriError::Syntax);
    }
    let colon = uri.find(':').filter(|&c| c > 0).ok_or(UriError::Scheme)?;
    if !uri[..colon].eq_ignore_ascii_case(SCHEME) {
        return Err(UriError::Scheme);
    }
    let rest = uri[colon + 1..].strip_prefix("//").ok_or(UriError::Syntax)?;
    let (action, query) = match rest.find('?') {
        Some(q) => (&rest[..q], &rest[q + 1..]),
        None => (rest, ""),
    };
    // 어떤 브라우저는 authority 뒤에 '/'를 붙인다 — 같은 주소
    let action = action.strip_suffix('/').unwrap_or(action);
    if !action.eq_ignore_ascii_case("open") {
        return Err(UriError::Action);
    }
    if query.is_empty() {
        return Err(UriError::MissingPath);
    }
    let (mut path, mut line, mut folder, mut file): (Option<&str>, Option<&str>, Option<&str>, Option<&str>) = (None, None, None, None);
    for part in query.split('&') {
        let eq = part.find('=').filter(|&e| e > 0).ok_or(UriError::Syntax)?;
        let (name, value) = (part[..eq].to_ascii_lowercase(), &part[eq + 1..]);
        let slot = match name.as_str() {
            "path" => &mut path,
            "line" => &mut line,
            "folder" => &mut folder,
            "file" => &mut file,
            // 모르는 것을 무시하면 다음 판에 생긴 뜻을 옛 판이 조용히 흘린다
            _ => return Err(UriError::UnknownParam),
        };
        if slot.replace(value).is_some() {
            return Err(UriError::DuplicateParam);
        }
    }
    if path.is_some() && (folder.is_some() || file.is_some()) {
        return Err(UriError::MixedForm);
    }
    let mut req = Request::default();
    match (path, folder, file) {
        (Some(p), _, _) => {
            let p = percent_decode(p).ok_or(UriError::BadEncoding)?.replace('/', "\\");
            check_path(&p)?;
            req.path = p;
        }
        (None, Some(fo), Some(fi)) => {
            let fo = percent_decode(fo).ok_or(UriError::BadEncoding)?;
            let fi = percent_decode(fi).ok_or(UriError::BadEncoding)?;
            check_folder_name(&fo)?;
            let fi = fi.replace('/', "\\");
            check_relative(&fi)?;
            req.folder = fo;
            req.rel_file = fi;
        }
        _ => return Err(UriError::MissingPath),
    }
    if let Some(l) = line {
        let n: u32 = l.parse().map_err(|_| UriError::BadLine)?;
        if n < 1 || n > LINE_MAX || n.to_string() != l {
            return Err(UriError::BadLine);
        }
        req.line = n;
    }
    Ok(req)
}

/// 명령줄에서 `--uri`·`-uri`·`/uri` 다음 인자. 스위치가 있으면 `Some`(값이 없으면 빈 글).
pub fn find_argument(args: &[String]) -> Option<String> {
    for (i, a) in args.iter().enumerate() {
        let a = a.trim();
        if !a.starts_with(['-', '/']) {
            continue;
        }
        if a.trim_start_matches(['-', '/']).eq_ignore_ascii_case("uri") {
            return Some(args.get(i + 1).cloned().unwrap_or_default());
        }
    }
    None
}

fn path_under(path: &str, folder: &str) -> bool {
    let f = folder.trim_end_matches(['\\', '/']);
    if f.is_empty() || path.len() <= f.len() {
        return false;
    }
    let (head, tail) = path.split_at(f.len().min(path.len()));
    path.is_char_boundary(f.len()) && head.to_lowercase() == f.to_lowercase() && tail.starts_with(['\\', '/'])
}

/// 열린 파일·아는 폴더 안인가(대소문자 무시).
pub fn is_known_place(path: &str, files: &[String], folders: &[String]) -> bool {
    files.iter().any(|f| f.to_lowercase() == path.to_lowercase()) || folders.iter().any(|f| !f.is_empty() && path_under(path, f))
}

fn last_name(folder: &str) -> &str {
    let t = folder.trim_end_matches(['\\', '/']);
    t.rsplit(['\\', '/']).next().unwrap_or(t)
}

/// 폴더 이름 → 아는 폴더(마지막 이름이 같은 것 중 앞선 것). 없으면 `None`.
pub fn resolve_folder(name: &str, folders: &[String]) -> Option<String> {
    folders
        .iter()
        .map(|f| f.trim_end_matches(['\\', '/']).to_string())
        .find(|t| !t.is_empty() && last_name(t).to_lowercase() == name.to_lowercase())
}

/// 등록된 명령 글에서 실행 파일 경로(따옴표 안 통째, 아니면 첫 빈칸 앞). 비면 빈 글.
pub fn command_exe(command: &str) -> String {
    let c = command.trim();
    if let Some(rest) = c.strip_prefix('"') {
        return rest.split('"').next().unwrap_or("").to_string();
    }
    c.split_whitespace().next().unwrap_or("").to_string()
}

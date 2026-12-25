//! 외부 프로그램 인자·작업 폴더의 매크로 펼치기와 실행 전 검사(툴킷 독립 — 시험이 직접 부른다).
//!
//! **꼴 `$(이름)`**(Visual Studio 외부 도구 `$(ItemPath)` 와 같은 꼴): 템플릿·스니펫 토큰 `{{작성자}}` 와 눈으로 헷갈리지 않고,
//! 이름은 영어 하나로 고정한다(화면 언어를 바꿔도 설정 파일이 그대로 돈다). `$$` 는 글자 `$` 하나, 그 밖의 `$` 는 글자 그대로
//! (`$env:PATH` 같은 인자를 그대로 넘긴다). 모르는 `$(이름)`·닫히지 않은 `$(` 는 실행하지 않는다(오타가 글자 그대로 넘어가지 않게).
//!
//! **주입 막기**(docs/93 「외부 프로그램」):
//! 1. 인자 템플릿을 **먼저** 인자 배열로 나누고(빈칸으로 가르고 `"…"` 로 묶는다, `\"` 는 글자 `"`), 그 **뒤에** 각 인자 안의 매크로를
//!    펼친다 — 매크로 값(파일 이름·선택한 텍스트)에 빈칸·따옴표가 있어도 인자 하나를 벗어나지 못한다. 배열은 셸 없이
//!    `std::process::Command::args` 로 넘긴다(Windows 에서는 표준 C 런타임 규칙으로 따옴표 처리된다).
//! 2. 셸·스크립트 해석기(cmd·PowerShell·bash·wscript …)는 받은 명령 줄을 **다시** 해석하므로 1이 통하지 않는다 — 이런 프로그램에
//!    넘기는 매크로 값에 특수 문자(`" % ! ^ & | < > \` $ ; ( )`·줄바꿈)가 있으면 실행하지 않는다.
//! 3. 인자 맨 앞에 온 매크로 값이 `-` 로 시작하면 실행하지 않는다(`-rf.md` 같은 파일 이름이 옵션이 되지 않게).
//! 4. 실행 파일은 직접 등록한 절대 경로의 `.exe`·`.com` 만(Windows) — `.bat`·`.cmd`·`.ps1` 은 셸을 거치므로 받지 않는다. 네트워크·장치
//!    경로도 받지 않는다. 실행 파일 경로에는 매크로를 쓰지 않는다.
//! 5. macOS·Linux(docs/93 「외부 프로그램 — macOS」): 실행 권한(`x`)이 있는 파일만. `#!` 스크립트(`.sh`·`.command`·`.zsh` …)는 받는다 —
//!    커널이 해석기에 **인자 배열 그대로** 넘기므로(`$1`…) Windows 배치 파일처럼 명령 줄을 다시 해석하지 않는다. 폴더는 받지 않고,
//!    macOS `.app` 묶음만 그 안의 실행 파일(`CFBundleExecutable`, `Contents/MacOS` 안)로 바꿔 직접 띄운다(`open` 을 거치지 않는다).
//!    셸·해석기 판정은 이름 표를 넓히고(`osascript`·`open`·`xargs`·`sudo`·`arch` … 받은 인자를 명령으로 돌리는 것), `python3.12` 같은
//!    판 꼬리를 떼고, 심볼릭 링크면 가리키는 실행 파일 이름도 본다.

use std::path::{Path, PathBuf};

/// 매크로 표: (이름, 설명 문구 키). 화면(매크로 드롭다운·설명서)이 이 차례로 보인다.
pub(crate) const MACROS: &[(&str, &str)] = &[
    ("FilePath", "programs.macro.file_path"),
    ("FileDir", "programs.macro.file_dir"),
    ("FileName", "programs.macro.file_name"),
    ("FileBase", "programs.macro.file_base"),
    ("SelText", "programs.macro.sel_text"),
    ("Line", "programs.macro.line"),
    ("Column", "programs.macro.column"),
    ("WorkspaceDir", "programs.macro.workspace_dir"),
];

/// 명령 줄 전체 길이 한도(Windows `CreateProcess` 는 32,767 글자).
pub(crate) const MAX_COMMAND_LINE: usize = 32_000;

/// 매크로가 펼칠 값(실행 순간의 문서 상태).
#[derive(Clone, Debug, Default)]
pub(crate) struct MacroValues {
    /// 지금 문서 파일(저장한 적 없는 새 문서면 `None`).
    pub file: Option<PathBuf>,
    /// 선택한 텍스트(없으면 빈 글).
    pub selection: String,
    /// 캐럿 줄·칸(1부터, 칸은 글자 수). 문서가 없으면 `None`.
    pub caret: Option<(usize, usize)>,
    /// 탐색기 작업 폴더(문서를 품은 뿌리, 없으면 첫 뿌리).
    pub workspace: Option<PathBuf>,
}

/// 펼치기·검사 실패.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MacroError {
    /// 모르는 매크로 이름.
    Unknown(String),
    /// `$(` 가 닫히지 않았다.
    Unclosed,
    /// 따옴표가 닫히지 않았다.
    UnbalancedQuote,
    /// 이 매크로는 저장한 문서가 있어야 한다.
    NeedsFile(String),
    /// 열린 문서가 없다(줄·칸).
    NeedsDocument(String),
    /// 작업 폴더가 없다.
    NeedsWorkspace,
    /// 셸·해석기에 넘길 값에 특수 문자가 있다(매크로 이름).
    UnsafeForShell(String),
    /// 인자 맨 앞의 매크로 값이 `-` 로 시작한다(매크로 이름).
    LooksLikeOption(String),
    /// 명령 줄이 너무 길다.
    TooLong,
}

impl MacroError {
    /// 화면 문구(문구 키, 인자 `name`).
    pub(crate) fn text(&self) -> String {
        use lumi_i18n::t;
        match self {
            Self::Unknown(n) => t!("programs.err.unknown_macro", name = format!("$({n})")),
            Self::Unclosed => t!("programs.err.unclosed"),
            Self::UnbalancedQuote => t!("programs.err.quote"),
            Self::NeedsFile(n) => t!("programs.err.needs_file", name = format!("$({n})")),
            Self::NeedsDocument(n) => t!("programs.err.needs_doc", name = format!("$({n})")),
            Self::NeedsWorkspace => t!("programs.err.needs_workspace"),
            Self::UnsafeForShell(n) => t!("programs.err.shell_chars", name = format!("$({n})")),
            Self::LooksLikeOption(n) => t!("programs.err.option", name = format!("$({n})")),
            Self::TooLong => t!("programs.err.too_long"),
        }
    }
}

/// 템플릿 조각: 글자 그대로 또는 매크로.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    Macro(String),
}

/// 한 인자 안의 조각들(`$$` → `$`, `$(이름)` → 매크로). 이름 검사는 하지 않는다.
fn pieces(s: &str) -> Result<Vec<Piece>, MacroError> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut it = s.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c != '$' {
            text.push(c);
            continue;
        }
        match it.peek().map(|&(_, n)| n) {
            Some('$') => {
                it.next();
                text.push('$');
            }
            Some('(') => {
                let rest = &s[i + 2..];
                let end = rest.find(')').ok_or(MacroError::Unclosed)?;
                if !text.is_empty() {
                    out.push(Piece::Text(std::mem::take(&mut text)));
                }
                out.push(Piece::Macro(rest[..end].trim().to_string()));
                // `(` 와 이름, `)` 를 건너뛴다
                let skip_to = i + 2 + end;
                while it.peek().is_some_and(|&(j, _)| j <= skip_to) {
                    it.next();
                }
            }
            _ => text.push('$'),
        }
    }
    if !text.is_empty() {
        out.push(Piece::Text(text));
    }
    Ok(out)
}

/// 템플릿 글을 검사만 한다(설정 창의 [저장] — 모르는 매크로·닫히지 않은 괄호·따옴표).
pub(crate) fn check_template(template: &str, split: bool) -> Result<(), MacroError> {
    let parts = if split { split_args(template)? } else { vec![template.to_string()] };
    for part in parts {
        for p in pieces(&part)? {
            if let Piece::Macro(m) = p
                && !MACROS.iter().any(|(n, _)| n.eq_ignore_ascii_case(&m))
            {
                return Err(MacroError::Unknown(m));
            }
        }
    }
    Ok(())
}

/// 인자 템플릿을 인자 배열로 나눈다(매크로를 펼치기 **전**). 빈칸(공백·탭·줄바꿈)이 가르고, `"…"` 안은 한 인자(따옴표는 빠진다),
/// `\"` 는 글자 `"`. 그 밖의 `\` 는 글자 그대로(경로). 빈 `""` 는 빈 인자 하나.
pub(crate) fn split_args(template: &str) -> Result<Vec<String>, MacroError> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_arg = false;
    let mut quoted = false;
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'"') => {
                chars.next();
                cur.push('"');
                in_arg = true;
            }
            '"' => {
                quoted = !quoted;
                in_arg = true;
            }
            c if c.is_whitespace() && !quoted => {
                if in_arg {
                    out.push(std::mem::take(&mut cur));
                    in_arg = false;
                }
            }
            c => {
                cur.push(c);
                in_arg = true;
            }
        }
    }
    if quoted {
        return Err(MacroError::UnbalancedQuote);
    }
    if in_arg {
        out.push(cur);
    }
    Ok(out)
}

/// 매크로 하나의 값.
fn value_of(name: &str, v: &MacroValues) -> Result<String, MacroError> {
    let canon = MACROS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(n, _)| *n).ok_or_else(|| MacroError::Unknown(name.to_string()))?;
    let file = || v.file.as_deref().ok_or_else(|| MacroError::NeedsFile(canon.to_string()));
    let s = |p: Option<&std::ffi::OsStr>| p.map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(match canon {
        "FilePath" => file()?.display().to_string(),
        "FileDir" => file()?.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        "FileName" => s(file()?.file_name()),
        "FileBase" => s(file()?.file_stem()),
        "SelText" => v.selection.clone(),
        "Line" => v.caret.ok_or_else(|| MacroError::NeedsDocument(canon.to_string()))?.0.to_string(),
        "Column" => v.caret.ok_or_else(|| MacroError::NeedsDocument(canon.to_string()))?.1.to_string(),
        "WorkspaceDir" => v.workspace.as_deref().ok_or(MacroError::NeedsWorkspace)?.display().to_string(),
        _ => return Err(MacroError::Unknown(name.to_string())),
    })
}

/// 셸·해석기가 다시 해석하는 글자.
const SHELL_CHARS: &[char] = &['"', '%', '!', '^', '&', '|', '<', '>', '`', '$', ';', '(', ')', '\'', '\r', '\n'];

/// 받은 명령 줄을 다시 해석하는 프로그램(셸·스크립트 해석기)인가 — 실행 파일 이름으로 본다.
pub(crate) fn is_shell(program: &Path) -> bool {
    const SHELLS: &[&str] = &[
        "cmd", "powershell", "powershell_ise", "pwsh", "wsl", "bash", "sh", "zsh", "fish", "wscript", "cscript", "mshta", "conhost", "wt", "start", "env",
        "python", "python3", "pythonw", "py", "pyw", "node", "perl", "ruby", "php",
    ];
    let stem = program.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    if cfg!(windows) {
        return SHELLS.contains(&stem.as_str());
    }
    let by_name = |p: &Path| {
        let stem = p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let name = p.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        // 판 꼬리(`python3.12`·`perl5.34`·`bash-5`)를 뗀 이름도 본다
        let bare = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '-');
        [stem.as_str(), name.as_str(), bare].iter().any(|n| SHELLS.contains(n) || UNIX_SHELLS.contains(n))
    };
    // 심볼릭 링크(`~/bin/run` → `/bin/bash`)면 가리키는 실행 파일 이름도
    by_name(program) || std::fs::canonicalize(program).is_ok_and(|real| by_name(&real))
}

/// macOS·Linux 에서 더 보는 이름: 다른 셸·해석기와, 받은 인자를 **명령으로** 돌리는 감싸개(`open` 은 값을 LaunchServices 로 넘긴다).
const UNIX_SHELLS: &[&str] = &[
    "dash", "ksh", "mksh", "tcsh", "csh", "osascript", "open", "xargs", "sudo", "doas", "su", "nohup", "nice", "time", "timeout", "arch", "caffeinate",
    "script", "exec", "awk", "gawk", "lua", "tclsh", "wish", "expect", "swift", "deno", "bun",
];

/// 한 인자의 매크로를 펼친다. `shell` 이면 매크로 값의 특수 문자를 거절한다.
fn expand_one(part: &str, v: &MacroValues, shell: bool) -> Result<String, MacroError> {
    let mut out = String::new();
    for (i, p) in pieces(part)?.into_iter().enumerate() {
        match p {
            Piece::Text(t) => out.push_str(&t),
            Piece::Macro(m) => {
                let val = value_of(&m, v)?;
                if shell && val.contains(SHELL_CHARS) {
                    return Err(MacroError::UnsafeForShell(m));
                }
                if i == 0 && val.starts_with('-') {
                    return Err(MacroError::LooksLikeOption(m));
                }
                out.push_str(&val);
            }
        }
    }
    Ok(out)
}

/// 인자 템플릿 → 펼친 인자 배열(셸 없이 넘긴다). `program` 은 셸·해석기 판정에만 쓴다.
pub(crate) fn expand_args(template: &str, program: &Path, v: &MacroValues) -> Result<Vec<String>, MacroError> {
    let shell = is_shell(program);
    let args = split_args(template)?.iter().map(|a| expand_one(a, v, shell)).collect::<Result<Vec<_>, _>>()?;
    // 따옴표가 붙는 몫까지 넉넉히 센다
    let len = program.as_os_str().len() + args.iter().map(|a| a.len() + 3 + a.matches('"').count()).sum::<usize>();
    if len > MAX_COMMAND_LINE {
        return Err(MacroError::TooLong);
    }
    Ok(args)
}

/// 작업 폴더 템플릿 → 폴더(나누지 않는다 — 글 전체가 한 경로). 빈 글이면 `None`(부르는 쪽이 기본 폴더를 고른다).
pub(crate) fn expand_folder(template: &str, v: &MacroValues) -> Result<Option<PathBuf>, MacroError> {
    let t = template.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let mut out = String::new();
    for p in pieces(t)? {
        match p {
            Piece::Text(s) => out.push_str(&s),
            Piece::Macro(m) => out.push_str(&value_of(&m, v)?),
        }
    }
    Ok(Some(PathBuf::from(out)))
}

/// 실행 파일 검사 실패.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ProgramError {
    Empty,
    NotAbsolute,
    Network,
    Missing,
    /// `.exe`·`.com` 이 아니다(Windows). macOS·Linux 는 실행 권한이 없는 파일·`.app` 이 아닌 폴더.
    NotExecutable,
    /// `.app` 묶음에서 실행 파일을 찾지 못했다(macOS).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    BadBundle,
}

impl ProgramError {
    pub(crate) fn text(&self, path: &str) -> String {
        use lumi_i18n::t;
        match self {
            Self::Empty => t!("programs.err.no_program"),
            Self::NotAbsolute => t!("programs.err.not_absolute", path = path),
            Self::Network => t!("programs.err.network", path = path),
            Self::Missing => t!("programs.err.missing", path = path),
            Self::NotExecutable if cfg!(windows) => t!("programs.err.not_exe", path = path),
            Self::NotExecutable => t!("programs.err.not_exec_bit", path = path),
            Self::BadBundle => t!("programs.err.bundle", path = path),
        }
    }
}

/// 실행 파일 경로를 글자만으로 검사한다(디스크를 보지 않는다): 비어 있지 않고, 절대 경로, 네트워크·장치 경로가 아니고, Windows 에서는
/// 확장자가 `.exe`·`.com`.
pub(crate) fn check_program_text(path: &str) -> Result<PathBuf, ProgramError> {
    let t = path.trim().trim_matches('"');
    if t.is_empty() {
        return Err(ProgramError::Empty);
    }
    let p = PathBuf::from(t);
    if md_studio_insert::path_guard::is_network_or_device_path(&p) {
        return Err(ProgramError::Network);
    }
    if !p.is_absolute() {
        return Err(ProgramError::NotAbsolute);
    }
    if cfg!(windows) {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        if ext != "exe" && ext != "com" {
            return Err(ProgramError::NotExecutable);
        }
    }
    Ok(p)
}

/// [`check_program_text`] + 파일이 있는가(실행 직전). 돌려주는 것은 실제로 띄울 실행 파일 — macOS `.app` 묶음이면 그 안의 실행 파일.
pub(crate) fn check_program(path: &str) -> Result<PathBuf, ProgramError> {
    let p = check_program_text(path)?;
    #[cfg(not(windows))]
    let p = check_program_unix(p)?;
    #[cfg(windows)]
    if !p.is_file() {
        return Err(ProgramError::Missing);
    }
    Ok(p)
}

/// macOS·Linux: 폴더는 `.app` 묶음(macOS)만 그 실행 파일로, 파일은 실행 권한이 있어야 한다(`#!` 스크립트 포함 — 인자는 배열 그대로 간다).
#[cfg(not(windows))]
fn check_program_unix(p: PathBuf) -> Result<PathBuf, ProgramError> {
    use std::os::unix::fs::PermissionsExt as _;
    let meta = std::fs::metadata(&p).map_err(|_| ProgramError::Missing)?;
    let exe = if meta.is_dir() {
        if !is_app_bundle(&p) {
            return Err(ProgramError::NotExecutable);
        }
        bundle_executable(&p).ok_or(ProgramError::BadBundle)?
    } else {
        p
    };
    let meta = std::fs::metadata(&exe).map_err(|_| ProgramError::Missing)?;
    if !meta.is_file() || meta.permissions().mode() & 0o111 == 0 {
        return Err(ProgramError::NotExecutable);
    }
    Ok(exe)
}

/// macOS `.app` 묶음 폴더인가(이름으로 — 대소문자 무시). 다른 OS 에서는 늘 `false`.
#[cfg(not(windows))]
fn is_app_bundle(p: &Path) -> bool {
    cfg!(target_os = "macos") && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

/// `.app` 묶음의 실행 파일(CoreFoundation `CFBundleCopyExecutableURL` — 바이너리 Info.plist 도 읽는다). 실제 경로가 묶음의
/// `Contents/MacOS` 아래가 아니면(`CFBundleExecutable = ../../bin/sh` 같은 것) `None`.
#[cfg(target_os = "macos")]
fn bundle_executable(app: &Path) -> Option<PathBuf> {
    use std::ffi::c_void;
    use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
    type CfRef = *const c_void;
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFURLCreateFromFileSystemRepresentation(alloc: CfRef, buf: *const u8, len: isize, is_dir: u8) -> CfRef;
        fn CFBundleCreate(alloc: CfRef, url: CfRef) -> CfRef;
        fn CFBundleCopyExecutableURL(bundle: CfRef) -> CfRef;
        fn CFURLGetFileSystemRepresentation(url: CfRef, resolve_against_base: u8, buf: *mut u8, max: isize) -> u8;
        fn CFRelease(cf: CfRef);
    }
    let app = std::fs::canonicalize(app).ok()?;
    let bytes = app.as_os_str().as_bytes();
    let mut buf = vec![0u8; 4096];
    // SAFETY: 만든(Create·Copy) 것만 한 번씩 놓는다. 버퍼 길이를 넘겨 CF 가 NUL 까지 그 안에 쓴다.
    let exe = unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), bytes.len() as isize, 1);
        if url.is_null() {
            return None;
        }
        let bundle = CFBundleCreate(std::ptr::null(), url);
        CFRelease(url);
        if bundle.is_null() {
            return None;
        }
        let exe_url = CFBundleCopyExecutableURL(bundle);
        CFRelease(bundle);
        if exe_url.is_null() {
            return None;
        }
        let ok = CFURLGetFileSystemRepresentation(exe_url, 1, buf.as_mut_ptr(), buf.len() as isize);
        CFRelease(exe_url);
        if ok == 0 {
            return None;
        }
        let len = buf.iter().position(|&b| b == 0)?;
        buf.truncate(len);
        PathBuf::from(std::ffi::OsString::from_vec(buf))
    };
    let real = std::fs::canonicalize(&exe).ok()?;
    real.starts_with(app.join("Contents").join("MacOS")).then_some(real)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn bundle_executable(_app: &Path) -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vals() -> MacroValues {
        MacroValues {
            file: Some(PathBuf::from(if cfg!(windows) { r"C:\docs\주간 보고.md" } else { "/docs/주간 보고.md" })),
            selection: "a \"b\" & calc".into(),
            caret: Some((12, 5)),
            workspace: Some(PathBuf::from(if cfg!(windows) { r"C:\docs" } else { "/docs" })),
        }
    }

    fn exe() -> PathBuf {
        PathBuf::from(if cfg!(windows) { r"C:\tools\viewer.exe" } else { "/usr/bin/viewer" })
    }

    #[test]
    fn split_keeps_quoted_groups_and_escaped_quotes() {
        assert_eq!(split_args(r#"-a "b c"  d"#).unwrap(), ["-a", "b c", "d"]);
        assert_eq!(split_args(r#"--x=\"y\" "" z"#).unwrap(), [r#"--x="y""#, "", "z"]);
        assert_eq!(split_args(r"C:\path\x.md").unwrap(), [r"C:\path\x.md"]);
        assert_eq!(split_args("").unwrap(), Vec::<String>::new());
        assert_eq!(split_args(r#""unclosed"#), Err(MacroError::UnbalancedQuote));
    }

    #[test]
    fn macros_expand_inside_one_argument() {
        let v = vals();
        let args = expand_args("--file $(FilePath) -l $(Line):$(Column) $(FileBase).html \"$(FileDir)\"", &exe(), &v).unwrap();
        let file = v.file.clone().unwrap();
        assert_eq!(args[1], file.display().to_string(), "빈칸 든 경로도 인자 하나");
        assert_eq!(args[3], "12:5");
        assert_eq!(args[4], "주간 보고.html");
        assert_eq!(args[5], file.parent().unwrap().display().to_string());
        // 선택한 텍스트의 따옴표·& 는 그 인자 안에 머문다(일반 프로그램)
        let args = expand_args("x $(SelText) y", &exe(), &v).unwrap();
        assert_eq!(args, ["x", "a \"b\" & calc", "y"]);
        // 이름은 대소문자를 가리지 않고, $$ 는 $ 하나, 홀로 선 $ 는 그대로
        assert_eq!(expand_args("$(filename) $$(Line) $env:X", &exe(), &v).unwrap(), ["주간 보고.md", "$(Line)", "$env:X"]);
    }

    #[test]
    fn bad_templates_and_missing_values_are_refused() {
        let v = vals();
        assert_eq!(expand_args("$(Nope)", &exe(), &v), Err(MacroError::Unknown("Nope".into())));
        assert_eq!(expand_args("$(FilePath", &exe(), &v), Err(MacroError::Unclosed));
        assert_eq!(check_template("a $(FilePath) $(Bogus)", true), Err(MacroError::Unknown("Bogus".into())));
        assert!(check_template("a \"$(FilePath)\" $$x", true).is_ok());
        let untitled = MacroValues { file: None, ..vals() };
        assert_eq!(expand_args("$(FileName)", &exe(), &untitled), Err(MacroError::NeedsFile("FileName".into())));
        assert!(expand_args("$(SelText)", &exe(), &untitled).is_ok(), "선택 텍스트는 새 문서에도 있다");
        let nodoc = MacroValues::default();
        assert_eq!(expand_args("$(Line)", &exe(), &nodoc), Err(MacroError::NeedsDocument("Line".into())));
        assert_eq!(expand_args("$(WorkspaceDir)", &exe(), &nodoc), Err(MacroError::NeedsWorkspace));
        let huge = MacroValues { selection: "x".repeat(MAX_COMMAND_LINE), ..vals() };
        assert_eq!(expand_args("$(SelText)", &exe(), &huge), Err(MacroError::TooLong));
    }

    #[test]
    fn shells_refuse_special_characters_in_macro_values() {
        let v = vals();
        let cmd = PathBuf::from(if cfg!(windows) { r"C:\Windows\System32\cmd.exe" } else { "/bin/sh" });
        assert!(is_shell(&cmd));
        // 대소문자·확장자와 상관없이 이름으로 본다(경로 표기는 그 OS 것)
        assert!(is_shell(Path::new(if cfg!(windows) { r"C:\x\PowerShell.EXE" } else { "/x/PowerShell.EXE" })));
        assert!(!is_shell(&exe()));
        assert_eq!(expand_args("/c type $(SelText)", &cmd, &v), Err(MacroError::UnsafeForShell("SelText".into())));
        // 템플릿에 사용자가 직접 쓴 글자는 그대로(사용자 몫), 값에 특수 문자가 없으면 통과
        let plain = MacroValues { selection: "hello".into(), ..vals() };
        assert_eq!(expand_args("/c echo $(SelText) & dir", &cmd, &plain).unwrap(), ["/c", "echo", "hello", "&", "dir"]);
        let amp = MacroValues { file: Some(PathBuf::from(if cfg!(windows) { r"C:\R&D\a.md" } else { "/R&D/a.md" })), ..plain };
        assert_eq!(expand_args("$(FilePath)", &cmd, &amp), Err(MacroError::UnsafeForShell("FilePath".into())));
        assert!(expand_args("$(FilePath)", &exe(), &amp).is_ok(), "일반 프로그램은 & 든 경로를 인자 하나로 받는다");
    }

    #[test]
    fn option_like_values_at_argument_start_are_refused() {
        let v = MacroValues { selection: "-rf".into(), file: Some(PathBuf::from(if cfg!(windows) { r"C:\d\-x.md" } else { "/d/-x.md" })), ..vals() };
        assert_eq!(expand_args("$(SelText)", &exe(), &v), Err(MacroError::LooksLikeOption("SelText".into())));
        assert_eq!(expand_args("$(FileName)", &exe(), &v), Err(MacroError::LooksLikeOption("FileName".into())));
        assert_eq!(expand_args("--in=$(FileName)", &exe(), &v).unwrap(), ["--in=-x.md"], "앞에 글자가 있으면 옵션이 되지 않는다");
        assert!(expand_args("$(FilePath)", &exe(), &v).is_ok(), "절대 경로는 - 로 시작하지 않는다");
    }

    #[test]
    fn folder_template_is_one_path() {
        let v = vals();
        assert_eq!(expand_folder("  ", &v).unwrap(), None);
        assert_eq!(expand_folder("$(FileDir)", &v).unwrap(), v.file.as_ref().unwrap().parent().map(Path::to_path_buf));
        assert_eq!(expand_folder("$(Bad)", &v), Err(MacroError::Unknown("Bad".into())));
    }

    #[test]
    fn program_paths_must_be_absolute_local_executables() {
        assert_eq!(check_program_text(""), Err(ProgramError::Empty));
        assert_eq!(check_program_text("notepad.exe"), Err(ProgramError::NotAbsolute));
        if cfg!(windows) {
            assert!(check_program_text(r"C:\Windows\System32\where.exe").is_ok());
            assert!(check_program_text(r#""C:\Windows\System32\where.exe""#).is_ok(), "따옴표로 감싼 경로도 받는다");
            assert_eq!(check_program_text(r"\\server\share\x.exe"), Err(ProgramError::Network));
            assert_eq!(check_program_text(r"C:\x\run.bat"), Err(ProgramError::NotExecutable));
            assert_eq!(check_program_text(r"C:\x\run.cmd"), Err(ProgramError::NotExecutable));
            assert_eq!(check_program_text(r"C:\x\run.ps1"), Err(ProgramError::NotExecutable));
            assert_eq!(check_program(r"C:\nowhere\none.exe"), Err(ProgramError::Missing));
        }
    }

    /// macOS·Linux: 실행 권한이 있는 파일만(`#!` 스크립트 포함), 보통 폴더는 받지 않는다.
    #[test]
    #[cfg(unix)]
    fn unix_programs_need_the_execute_bit() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let s = |p: &Path| p.display().to_string();
        for name in ["run.sh", "build.command", "x.zsh", "tool"] {
            let f = dir.path().join(name);
            std::fs::write(&f, "#!/bin/sh\necho hi\n").unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert_eq!(check_program(&s(&f)), Err(ProgramError::NotExecutable), "실행 권한 없음: {name}");
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(check_program(&s(&f)), Ok(f.clone()), "{name}");
            assert!(!is_shell(&f), "스크립트 자체는 셸이 아니다(인자는 $1 … 로 간다): {name}");
        }
        // 보통 폴더·묶음처럼 생긴 다른 폴더(.workflow·.pkg)는 실행하지 않는다
        for d in ["folder", "Flow.workflow", "Setup.pkg"] {
            std::fs::create_dir(dir.path().join(d)).unwrap();
            assert_eq!(check_program(&s(&dir.path().join(d))), Err(ProgramError::NotExecutable), "{d}");
        }
        assert_eq!(check_program(&s(&dir.path().join("none"))), Err(ProgramError::Missing));
        assert_eq!(check_program_text("//server/share/x"), Err(ProgramError::Network));
        assert!(check_program("/bin/sh").is_ok());
    }

    /// macOS·Linux 셸·해석기 판정: 넓힌 이름 표, 판 꼬리, 심볼릭 링크가 가리키는 이름.
    #[test]
    #[cfg(unix)]
    fn unix_shell_detection_covers_wrappers_versions_and_links() {
        for p in [
            "/bin/sh", "/bin/zsh", "/bin/bash", "/bin/dash", "/bin/ksh", "/bin/tcsh", "/usr/bin/osascript", "/usr/bin/open", "/usr/bin/env", "/usr/bin/xargs",
            "/usr/bin/arch", "/usr/bin/caffeinate", "/usr/bin/sudo", "/usr/bin/nohup", "/usr/bin/awk", "/opt/homebrew/bin/fish", "/opt/homebrew/bin/python3.12",
            "/usr/local/bin/perl5.34", "/usr/local/bin/node", "/usr/local/bin/pwsh",
        ] {
            assert!(is_shell(Path::new(p)), "{p}");
        }
        for p in ["/usr/bin/find", "/usr/local/bin/pandoc", "/Applications/X.app/Contents/MacOS/X", "/x/run.sh"] {
            assert!(!is_shell(Path::new(p)), "{p}");
        }
        // 다른 이름의 링크라도 가리키는 것이 셸이면 셸
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("mytool");
        std::os::unix::fs::symlink("/bin/sh", &link).unwrap();
        assert!(is_shell(&link));
        let amp = MacroValues { file: Some(PathBuf::from("/R&D/a.md")), ..vals() };
        assert_eq!(expand_args("-c $(FilePath)", &link, &amp), Err(MacroError::UnsafeForShell("FilePath".into())));
        // osascript·open 도 값의 특수 문자를 거절한다
        assert_eq!(expand_args("-e $(SelText)", Path::new("/usr/bin/osascript"), &vals()), Err(MacroError::UnsafeForShell("SelText".into())));
    }

    /// macOS `.app` 묶음은 그 안의 실행 파일(`CFBundleExecutable`)로 바꿔 띄운다(실행하지 않고 경로만 본다). 묶음 밖을 가리키면 받지 않는다.
    #[test]
    #[cfg(target_os = "macos")]
    fn app_bundles_resolve_to_their_own_executable() {
        use std::os::unix::fs::PermissionsExt as _;
        let calc = check_program("/System/Applications/Calculator.app").unwrap();
        assert!(calc.ends_with("Calculator.app/Contents/MacOS/Calculator"), "{}", calc.display());
        let dir = tempfile::tempdir().unwrap();
        let make = |name: &str, exe_key: &str, exe_file: Option<&str>| {
            let app = dir.path().join(name);
            std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
            std::fs::write(
                app.join("Contents/Info.plist"),
                format!(r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleExecutable</key><string>{exe_key}</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>"#),
            )
            .unwrap();
            if let Some(f) = exe_file {
                let p = app.join("Contents/MacOS").join(f);
                std::fs::write(&p, "#!/bin/sh\n").unwrap();
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            app.display().to_string()
        };
        let good = make("Good.app", "good", Some("good"));
        assert!(check_program(&good).unwrap().ends_with("Good.app/Contents/MacOS/good"));
        assert_eq!(check_program(&make("NoExe.app", "none", None)), Err(ProgramError::BadBundle));
        assert_eq!(check_program(&make("Escape.app", "../../../../../../../../bin/sh", None)), Err(ProgramError::BadBundle), "묶음 밖 실행 파일");
    }
}

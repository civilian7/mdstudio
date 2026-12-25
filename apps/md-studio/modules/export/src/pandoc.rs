//! Pandoc 으로 내보내기 — 원본 `LumiMD.Pandoc`.
//!
//! - **있으면 켜고 없으면 내놓지 않는다**: Pandoc 은 함께 배포하지 않는 바깥 프로그램이다.
//! - **원문(마크다운)을 넘긴다**: Pandoc 이 각주·표·수식을 제 문법으로 읽는다. 읽기 문법은 `gfm+tex_math_dollars`.
//! - 그림은 `--resource-path` 로 문서 폴더를 알려 준다(docx·epub 은 Pandoc 이 안에 넣는다).
//! - **제 이름에 바로 쓰지 않는다**: `<출력>.part` 에 받아 성공했을 때만 바꿔 끼운다(실패·시간 초과로 반쯤 쓴
//!   파일이 기존 문서를 덮지 않게 — 원본 안정성 검토 2026-09-23).
//! - 셸을 거치지 않고 인수 배열로 띄운다. 시간 한도 2분.
//! - **`--sandbox`(docs/93 M3)**: 들여오기·내보내기 모두 — 읽기·쓰기 단계가 명령줄에 준 파일 밖을 읽지 못한다(LaTeX
//!   `\input`·`\include`, RST `include`, 원격·로컬 그림 끌어오기 막기). Pandoc 2.15 미만은 이 선택지를 몰라 실패하므로
//!   [`PandocError::TooOld`] 로 알린다. 샌드박스 안에서는 `--resource-path` 의 그림도 못 읽으므로, 내보내기 전에 문서
//!   폴더 안 그림을 `data:` 주소로 넣어 넘긴다([`embed_local_images`] — 폴더 밖·원격 그림은 넣지 않는다).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 읽기 문법(우리 미리보기와 같게 `$…$` 수식을 읽는다).
pub const READER: &str = "gfm+tex_math_dollars";
/// 시간 한도.
pub const TIMEOUT: Duration = Duration::from_secs(120);

/// 낼 수 있는 갈래: (확장자, Pandoc `--to` 이름, 표시 이름).
pub const FORMATS: [(&str, &str, &str); 9] = [
    ("docx", "docx", "Word (.docx)"),
    ("odt", "odt", "OpenDocument (.odt)"),
    ("epub", "epub3", "EPUB (.epub)"),
    ("rtf", "rtf", "RTF (.rtf)"),
    ("tex", "latex", "LaTeX (.tex)"),
    ("rst", "rst", "reStructuredText (.rst)"),
    ("adoc", "asciidoc", "AsciiDoc (.adoc)"),
    ("org", "org", "Org mode (.org)"),
    ("ipynb", "ipynb", "Jupyter (.ipynb)"),
];

/// 확장자 → Pandoc 쓰기 이름. 모르는 확장자는 `None`.
pub fn writer_for(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    FORMATS.iter().find(|(e, _, _)| *e == ext).map(|(_, w, _)| *w)
}

/// 내려받을 Pandoc 판(원본 `LumiMD.Plugins` 의 `PANDOC_VER`·`PANDOC_SHA256` 와 같은 값).
///
/// ★판을 올리면 **해시도 함께** 바꾼다 — GitHub 릴리스 자산의 `digest` 그대로
/// (`https://api.github.com/repos/jgm/pandoc/releases/tags/<판>` 의 `assets[].digest`, 2026-11-04 다시 맞춰 봄).
/// ★기대값이 없으면 받지 않는다 — 확인할 수 없는 실행 파일을 묻고 받게 하면 사용자는 결국 「예」를 누른다.
pub mod install {
    /// 판.
    pub const VERSION: &str = "3.11";
    /// 내려받는 크기 어림(MB) — 누르기 **전에** 알린다(푼 크기 약 220MB 가 아니다).
    pub const DOWNLOAD_MB: u32 = 40;
    /// Windows x86_64 zip 의 SHA-256(소문자 16진).
    pub const SHA256_WINDOWS_X64: &str = "2ab72baf2399450e148ddf7a2a8689806c42e1bba71862b57e220fd9b8456d3d";
    /// 받는 자리 = 그 저장소의 릴리스.
    pub const REPO: &str = "jgm/pandoc";
    /// 판 → 받을 자산 이름(`{v}` = 판, 원본 `TMdPlugin.AssetName`) — [새 판 확인]이 최신 릴리스에서 이 이름을 찾는다.
    pub const ASSET_PATTERN: &str = "pandoc-{v}-windows-x86_64.zip";
    /// 받을 도구 폴더 아래 이름(그 아래에 zip 을 푼다 — 제거는 폴더째).
    pub const FOLDER: &str = "pandoc";

    /// 이 플랫폼에서 받을 주소. 앱에 판·해시를 적어 둔 것은 Windows x86_64 뿐이다(원본도 Windows 앱).
    pub fn asset_url() -> Option<String> {
        (cfg!(windows) && cfg!(target_arch = "x86_64")).then(|| format!("https://github.com/{REPO}/releases/download/{VERSION}/{}", ASSET_PATTERN.replace("{v}", VERSION)))
    }

    /// 그 주소의 기대 SHA-256.
    pub fn expected_sha256() -> Option<&'static str> {
        asset_url().map(|_| SHA256_WINDOWS_X64)
    }

    /// 16진 64자인가(원본 `MdIsSha256Hex`).
    pub fn is_sha256_hex(s: &str) -> bool {
        s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// 받아 둔 자리의 실행 파일(있을 때만). `tools` = 앱의 도구 폴더.
    pub fn installed_exe(tools: &std::path::Path) -> Option<std::path::PathBuf> {
        let p = tools.join(FOLDER).join(super::exe_name());
        p.is_file().then_some(p)
    }
}

fn exe_name() -> &'static str {
    if cfg!(windows) { "pandoc.exe" } else { "pandoc" }
}

/// `PATH` 와 흔한 설치 자리에서 Pandoc 을 찾는다. 없으면 `None`.
pub fn find() -> Option<PathBuf> {
    let name = exe_name();
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(windows) {
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(PathBuf::from(local).join("Pandoc"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            dirs.push(PathBuf::from(pf).join("Pandoc"));
        }
    } else {
        dirs.extend(["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin"].map(PathBuf::from));
    }
    dirs.into_iter().map(|d| d.join(name)).find(|p| p.is_file())
}

/// 샌드박스 선택지(Pandoc 2.15+).
pub const SANDBOX: &str = "--sandbox";

/// 넘길 인수(입력 파일, 출력 `.part`, 쓰기 이름, 문서 폴더).
pub fn args(input: &Path, part: &Path, writer: &str, doc_dir: Option<&Path>) -> Vec<String> {
    let mut a = vec![
        input.display().to_string(),
        "--from".into(),
        READER.into(),
        "--to".into(),
        writer.into(),
        "--output".into(),
        part.display().to_string(),
        "--standalone".into(),
        SANDBOX.into(),
    ];
    if let Some(d) = doc_dir {
        a.push("--resource-path".into());
        a.push(d.display().to_string());
    }
    a
}

/// 실패 까닭.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PandocError {
    UnknownFormat,
    Spawn(String),
    Timeout,
    Failed(String),
    Io(String),
    /// `--sandbox` 를 모르는 판(2.15 미만).
    TooOld,
}

/// 내보낼 때 `data:` 로 넣는 그림 한 장의 상한.
pub const MAX_IMAGE_BYTES: u64 = crate::html::MAX_EMBED_BYTES;
/// 내보낼 때 `data:` 로 넣는 그림 모두의 상한.
pub const MAX_TOTAL_IMAGE_BYTES: u64 = 100 * 1024 * 1024;

/// 문서 폴더 안 로컬 그림(`![](a.png)`·참조식 `![][r]` 의 정의)을 `data:` 주소로 바꾼 마크다운. 샌드박스의 Pandoc 은
/// 명령줄에 준 파일 밖을 못 읽으므로 그림을 글 안에 넣어 넘긴다. 폴더 밖(`..` 로 나가거나 링크로 나가는)·절대·UNC·원격
/// 주소, 모르는 형식, 상한을 넘는 그림은 그대로 둔다(Pandoc 이 경고하고 대체 글자를 쓴다).
pub fn embed_local_images(markdown: &str, doc_dir: Option<&Path>) -> String {
    use base64::Engine as _;
    use markdown::mdast::Node;
    let Some(dir) = doc_dir else { return markdown.to_string() };
    let Some(root) = md_studio_preview::safe::parse_with(markdown, &crate::ast::parse_options()) else {
        return markdown.to_string();
    };
    let canon_dir = std::fs::canonicalize(dir).ok();
    let mut image_refs = std::collections::HashSet::new();
    // (노드 시작, 끝, 주소)
    let mut spots: Vec<(usize, usize, String)> = Vec::new();
    let mut defs: Vec<(usize, usize, String, String)> = Vec::new();
    let mut stack = vec![&root];
    while let Some(n) = stack.pop() {
        match n {
            Node::Image(i) => {
                if let Some(p) = &i.position {
                    spots.push((p.start.offset, p.end.offset, i.url.clone()));
                }
            }
            Node::ImageReference(r) => {
                image_refs.insert(r.identifier.to_lowercase());
            }
            Node::Definition(d) => {
                if let Some(p) = &d.position {
                    defs.push((p.start.offset, p.end.offset, d.url.clone(), d.identifier.to_lowercase()));
                }
            }
            _ => {}
        }
        if let Some(ch) = n.children() {
            stack.extend(ch.iter());
        }
    }
    spots.extend(defs.into_iter().filter(|d| image_refs.contains(&d.3)).map(|(a, b, u, _)| (a, b, u)));
    spots.sort_by_key(|s| s.0);
    let mut total = 0u64;
    let mut out = String::with_capacity(markdown.len());
    let mut at = 0;
    for (start, end, url) in spots {
        if start < at || url.is_empty() {
            continue;
        }
        let Some(path) = crate::ast::local_image_path(&url, Some(dir)) else { continue };
        let inside = match (&canon_dir, std::fs::canonicalize(&path)) {
            (Some(d), Ok(p)) => p.starts_with(d),
            _ => false,
        };
        let Some(mime) = crate::ast::image_mime(&path) else { continue };
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !inside || !meta.is_file() || meta.len() > MAX_IMAGE_BYTES || total + meta.len() > MAX_TOTAL_IMAGE_BYTES {
            continue;
        }
        let Some(slice) = markdown.get(start..end) else { continue };
        let Some(u_at) = slice.rfind(url.as_str()) else { continue };
        let Ok(bytes) = std::fs::read(&path) else { continue };
        total += meta.len();
        out.push_str(&markdown[at..start + u_at]);
        out.push_str(&format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)));
        at = start + u_at + url.len();
    }
    out.push_str(&markdown[at..]);
    out
}

/// 마크다운을 Pandoc 으로 `out` 에 낸다(갈래는 `out` 확장자). 블로킹 — 백그라운드에서 부른다.
pub fn export(exe: &Path, markdown: &str, out: &Path, doc_dir: Option<&Path>) -> Result<(), PandocError> {
    let writer = writer_for(out).ok_or(PandocError::UnknownFormat)?;
    let tmp_dir = std::env::temp_dir();
    let input = tmp_dir.join(format!("mdstudio-pandoc-{}.md", std::process::id()));
    let markdown = crate::contained(|| embed_local_images(markdown, doc_dir)).map_err(PandocError::Failed)?;
    std::fs::write(&input, markdown.as_bytes()).map_err(|e| PandocError::Io(e.to_string()))?;
    let mut part = out.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let result = run(exe, &args(&input, &part, writer, doc_dir), doc_dir);
    let _ = std::fs::remove_file(&input);
    match result {
        Ok(()) => std::fs::rename(&part, out).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            PandocError::Io(e.to_string())
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// 들여올 수 있는 갈래(8차 F, 원본 `LumiMD.Pandoc` `IMPORTS` 22개 그대로): (확장자, Pandoc `--from` 이름).
/// 마크다운 계열(`.md`·`.txt`)은 넣지 않는다 — 들여올 것이 아니라 그냥 여는 문서(원본 주석). `.docx` 는 앱 변환기가 먼저다.
pub const IMPORTS: [(&str, &str); 22] = [
    ("docx", "docx"),
    ("odt", "odt"),
    ("epub", "epub"),
    ("rtf", "rtf"),
    ("tex", "latex"),
    ("latex", "latex"),
    ("rst", "rst"),
    ("org", "org"),
    ("adoc", "asciidoc"),
    ("ipynb", "ipynb"),
    ("html", "html"),
    ("htm", "html"),
    ("textile", "textile"),
    ("mediawiki", "mediawiki"),
    ("dokuwiki", "dokuwiki"),
    ("creole", "creole"),
    ("opml", "opml"),
    ("docbook", "docbook"),
    ("man", "man"),
    ("muse", "muse"),
    ("typ", "typst"),
    ("fb2", "fb2"),
];

/// 들여온 마크다운 문법(원본 `WRITER_MD`, 내보내기 읽기 문법과 짝).
pub const IMPORT_WRITER: &str = "gfm+tex_math_dollars";

/// 확장자 → Pandoc 읽기 이름.
pub fn reader_for(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    IMPORTS.iter().find(|(e, _)| *e == ext).map(|(_, r)| *r)
}

/// 들여오기 인수(원본 `MdPandocImport`): 줄을 접지 않고(`--wrap=none` — 기본 72칸 접기는 문장 가운데를 끊는다), 그림은
/// `--extract-media <폴더>`(작업 폴더 = 결과 문서 폴더라 링크가 `<이름>.assets/…` 상대 경로가 된다).
pub fn import_args(input: &Path, reader: &str, part: &Path, media: Option<&str>) -> Vec<String> {
    let mut a = vec![
        input.display().to_string(),
        "--from".into(),
        reader.into(),
        "--to".into(),
        IMPORT_WRITER.into(),
        "--output".into(),
        part.display().to_string(),
        "--wrap=none".into(),
        SANDBOX.into(),
    ];
    if let Some(m) = media {
        a.push("--extract-media".into());
        a.push(m.into());
    }
    a
}

/// 다른 형식 → 마크다운 파일 `out`(8차 F, 원본 DocumentService 「Pandoc 들여오기」). 그림은 `out` 옆 `media_dir`(상대 이름)에.
/// `.part` 에 받아 성공했을 때만 제 이름으로. 블로킹 — 백그라운드에서 부른다.
pub fn import(exe: &Path, input: &Path, out: &Path, media_dir: Option<&str>) -> Result<(), PandocError> {
    let reader = reader_for(input).ok_or(PandocError::UnknownFormat)?;
    let mut part = out.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let cwd = out.parent().filter(|p| !p.as_os_str().is_empty());
    let result = run(exe, &import_args(input, reader, &part, media_dir), cwd);
    match result {
        Ok(()) => std::fs::rename(&part, out).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            PandocError::Io(e.to_string())
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

fn run(exe: &Path, args: &[String], dir: Option<&Path>) -> Result<(), PandocError> {
    let mut cmd = Command::new(exe);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.spawn().map_err(|e| PandocError::Spawn(e.to_string()))?;
    // 경고가 많으면 파이프가 차서 멈추므로 따로 읽는다
    let reader = child.stderr.take().map(|mut s| {
        std::thread::spawn(move || {
            use std::io::Read as _;
            let mut err = String::new();
            let _ = s.read_to_string(&mut err);
            err
        })
    });
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(());
                }
                let err = reader.and_then(|r| r.join().ok()).unwrap_or_default();
                return Err(failure(&err));
            }
            Ok(None) if started.elapsed() > TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(PandocError::Timeout);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(PandocError::Failed(e.to_string())),
        }
    }
}

/// 실패 출력 → 까닭. `--sandbox` 를 모른다는 말(2.15 미만: `Unknown option --sandbox.`)이면 [`PandocError::TooOld`].
fn failure(stderr: &str) -> PandocError {
    if stderr.lines().any(|l| l.contains(SANDBOX) && (l.contains("nknown") || l.contains("nrecognized"))) {
        return PandocError::TooOld;
    }
    PandocError::Failed(stderr.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_table_and_args() {
        assert_eq!(IMPORTS.len(), 22);
        assert_eq!(reader_for(Path::new("a.TEX")), Some("latex"));
        assert_eq!(reader_for(Path::new("a.md")), None);
        let a = import_args(Path::new("in.odt"), "odt", Path::new("out.md.part"), Some("out.assets"));
        assert_eq!(
            a,
            ["in.odt", "--from", "odt", "--to", "gfm+tex_math_dollars", "--output", "out.md.part", "--wrap=none", "--sandbox", "--extract-media", "out.assets"]
        );
    }

    /// docs/93 M3: 들여오기·내보내기 모두 샌드박스, 옛 판의 실패는 TooOld 로.
    #[test]
    fn sandbox_everywhere_and_old_pandoc_is_named() {
        assert!(args(Path::new("in.md"), Path::new("o.part"), "docx", None).contains(&SANDBOX.to_string()));
        assert!(import_args(Path::new("in.tex"), "latex", Path::new("o.part"), None).contains(&SANDBOX.to_string()));
        assert_eq!(failure("Unknown option --sandbox.\nTry pandoc --help for more information.\n"), PandocError::TooOld);
        assert_eq!(failure("\nCould not find data file foo\n"), PandocError::Failed("Could not find data file foo".into()));
    }

    /// 문서 폴더 안 그림만 `data:` 로 — 폴더 밖·원격·모르는 형식·참조식 정의.
    #[test]
    fn local_images_are_inlined_for_the_sandbox() {
        let dir = tempfile::tempdir().unwrap();
        let docs = dir.path().join("docs");
        std::fs::create_dir_all(docs.join("img")).unwrap();
        std::fs::write(docs.join("img").join("a b.png"), [137u8, 80, 78, 71]).unwrap();
        std::fs::write(dir.path().join("secret.png"), [1u8]).unwrap();
        std::fs::write(docs.join("x.txt"), b"t").unwrap();
        let md = "# t\n\n![a](<img/a b.png> \"제목\") ![o](../secret.png) ![r](https://e/x.png) ![t](x.txt) ![abs](C:/x.png)\n\n![ref][r1]\n\n[r1]: img/a%20b.png\n[link]: img/a%20b.png\n";
        let out = embed_local_images(md, Some(&docs));
        assert!(out.contains("![a](<data:image/png;base64,iVBORw==> \"제목\")"), "{out}");
        assert!(out.contains("](../secret.png)") && out.contains("](https://e/x.png)") && out.contains("](x.txt)") && out.contains("](C:/x.png)"), "{out}");
        assert!(out.contains("[r1]: data:image/png;base64,iVBORw=="), "{out}");
        assert!(out.contains("[link]: img/a%20b.png"), "참조식 링크 정의(그림 아님)는 그대로 {out}");
        assert_eq!(embed_local_images(md, None), md);
    }

    #[test]
    fn install_table_is_consistent() {
        assert!(install::is_sha256_hex(install::SHA256_WINDOWS_X64));
        if let Some(u) = install::asset_url() {
            assert!(u.starts_with("https://github.com/jgm/pandoc/releases/download/3.11/"));
            assert!(u.ends_with(".zip"));
            assert_eq!(install::expected_sha256(), Some(install::SHA256_WINDOWS_X64));
        }
        let tmp = tempfile::tempdir().unwrap();
        assert!(install::installed_exe(tmp.path()).is_none());
        std::fs::create_dir_all(tmp.path().join("pandoc")).unwrap();
        std::fs::write(tmp.path().join("pandoc").join(super::exe_name()), b"x").unwrap();
        assert!(install::installed_exe(tmp.path()).is_some());
    }

    #[test]
    fn writer_by_extension() {
        assert_eq!(writer_for(Path::new("a.DOCX")), Some("docx"));
        assert_eq!(writer_for(Path::new("a.epub")), Some("epub3"));
        assert_eq!(writer_for(Path::new("a.tex")), Some("latex"));
        assert_eq!(writer_for(Path::new("a.pdf")), None);
    }

    #[test]
    fn args_write_to_part_and_pass_resource_path() {
        let a = args(Path::new("in.md"), Path::new("out.docx.part"), "docx", Some(Path::new("D:/docs")));
        assert_eq!(a[0], "in.md");
        assert!(a.windows(2).any(|w| w[0] == "--from" && w[1] == READER));
        assert!(a.windows(2).any(|w| w[0] == "--output" && w[1] == "out.docx.part"));
        assert!(a.windows(2).any(|w| w[0] == "--resource-path"));
    }

    /// 이 기계에 Pandoc 이 있을 때만 실제로 돌린다.
    #[test]
    fn real_pandoc_if_installed() {
        let Some(exe) = find() else { return };
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("a.docx");
        export(&exe, "# 제목\n\n본문", &out, None).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() > 1000);
        assert!(!dir.path().join("a.docx.part").exists());
    }
}

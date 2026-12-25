//! 문서에서 온 경로를 OS 에 넘기기 전 거르는 순수 규칙(디스크를 보지 않는다, docs/93 H1·H2).
//!
//! - [`is_rooted`]: 뿌리 있는 이름(`C:\…`·`C:…`·`\…`·`/…`·`\\서버\…`) — 문서 폴더 기준으로 풀 수 없는 경로.
//! - [`is_network_or_device`]: UNC(`\\서버\…`·`//서버/…`)·장치 경로(`\\?\`·`\\.\`·`\??\`) — 존재 검사만으로도 SMB 접속(NTLM
//!   누출)이 일어나므로 디스크를 건드리지 않는다.
//! - [`is_os_openable`]: OS 기본 앱으로 「열어도」 되는 형식인가 — **허용 목록**(그림·PDF·오피스 문서·글·오디오·비디오).
//!   그 밖(실행 파일·바로 가기·스크립트·디스크 이미지·원격 연결·테마·매크로 문서·옛 이진 오피스 형식·rtf·압축·확장자 없음…)은 모두 열지 않는다.
//!   차단 목록은 목록에 없는 확장자(`.rdp`·`.iso`·`.theme`·인터프리터 연결 `.py`…)와 확장자 없는 파일(macOS `open` 이 Terminal
//!   에서 실행)을 놓쳤다(docs/93 1단계 재점검). 대소문자·끝 점·끝 공백 무시(`x.PNG.` → png).

use std::path::Path;

/// OS 기본 앱으로 열어도 되는 확장자(소문자, 점 없이). 열어도 프로그램·매크로가 돌지 않는 보기 형식이 원칙이다.
/// 매크로 문서(`docm`·`xlsm`·`pptm`)·압축(`zip`…)·디스크 이미지는 넣지 않는다(폴더에서 보기).
///
/// - **옛 이진 오피스 형식 `doc`·`xls`·`ppt` 와 `rtf` 는 넣지 않는다**(docs/93 재점검 8): 확장자만으로는 매크로가 든 파일과 구별되지
///   않고(`docx`/`docm` 처럼 갈리지 않는다), `rtf` 는 OLE 개체를 품는다. 이 넷은 「폴더에서 보기」로 돌린다 — 사용자가 탐색기에서 직접 연다.
/// - **원칙의 예외 둘(사용 빈도 때문에 남긴다)**: `hwp`(한글 — 스크립트·매크로를 품을 수 있다)·`csv`/`tsv`(Excel 이 열면 수식·DDE 로
///   읽을 수 있다). 이 둘은 한글·Office 가 띄우는 **자체 경고**(보안 수준·제한된 보기·외부 연결 확인)에 기댄다. `hwpx` 도 같다.
/// - `docx`·`xlsx`·`pptx` 는 매크로를 담지 못하는 형식이다(매크로 판은 `docm`·`xlsm`·`pptm` 으로 확장자가 갈린다).
const OPENABLE_EXTS: &[&str] = &[
    // 그림
    "png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff", "ico", "svg", "avif", "heic",
    // PDF·오피스·문서·글(옛 이진 형식 doc·xls·ppt 와 rtf 는 뺐다 — 위 설명)
    "pdf", "docx", "xlsx", "pptx", "odt", "ods", "odp", "hwp", "hwpx", "txt", "csv", "tsv",
    // 오디오·비디오
    "mp3", "wav", "ogg", "flac", "m4a", "mp4", "mov", "webm", "mkv", "avi",
];

/// 뿌리 있는 이름인가(드라이브·뿌리·UNC). 문서 폴더 기준으로 풀지 않는다.
pub fn is_rooted(name: &str) -> bool {
    let name = name.trim();
    name.starts_with(['/', '\\']) || name.as_bytes().get(1) == Some(&b':') || Path::new(name).has_root()
}

/// UNC·장치 경로인가(`\\서버\…`·`//서버/…`·`\\?\…`·`\\.\…`·`\??\…`, 구분자 섞임 포함).
pub fn is_network_or_device(path: &str) -> bool {
    let p = path.trim().replace('/', "\\");
    p.starts_with("\\\\") || p.starts_with("\\??\\")
}

/// [`is_network_or_device`] 를 경로로.
pub fn is_network_or_device_path(path: &Path) -> bool {
    is_network_or_device(&path.to_string_lossy())
}

/// OS 기본 앱으로 열어도 되는 파일 이름인가(확장자로만 본다 — 디스크를 보지 않는다). 허용 목록에 있어야 `true`.
/// 이름이 없거나(`..`·`.` 로 끝나는 경로 — 부르는 쪽이 먼저 어휘 정규화한다) 확장자가 없거나 대체 데이터 스트림(`a.png:x`)이면 `false`.
/// Windows 가 이름 끝 점·공백을 버리므로 그것도 떼고 본다. 8.3 짧은 이름(`REPORT~1.SET`)은 앱이 실제 경로(`canonicalize`, 긴 이름)로 바꾼 뒤 부른다.
pub fn is_os_openable(path: &Path) -> bool {
    let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { return false };
    let name = name.trim_end_matches(['.', ' ']);
    if name.contains(':') {
        return false;
    }
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => OPENABLE_EXTS.contains(&ext.to_ascii_lowercase().as_str()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooted_names() {
        for r in ["C:\\a.png", "c:a.png", "\\a.png", "/a.png", "\\\\host\\s\\a.png", "//host/s/a.png", "\\\\?\\C:\\a.png"] {
            assert!(is_rooted(r), "{r}");
        }
        for r in ["a.png", "img/a.png", "../a.png", "./a b.png"] {
            assert!(!is_rooted(r), "{r}");
        }
    }

    #[test]
    fn network_and_device_paths() {
        for p in ["\\\\host\\share\\a.png", "//host/share/a.png", "\\\\?\\C:\\a.png", "\\\\?\\UNC\\host\\s\\a", "\\\\.\\PhysicalDrive0", "\\??\\C:\\a", "/\\host\\s", " \\\\host\\s"] {
            assert!(is_network_or_device(p), "{p}");
        }
        for p in ["C:\\docs\\a.png", "C:/docs/a.png", "/home/a.png", "a.png", "../a.png"] {
            assert!(!is_network_or_device(p), "{p}");
        }
    }

    #[test]
    fn openable_is_an_allow_list() {
        for p in [
            "a.png", "A.JPG", "doc.pdf", "a.svg", "data.csv", "d.tsv", "n.txt", "r.docx", "s.xlsx", "p.pptx", "h.hwpx", "h.hwp", "o.odt", "v.mp4", "m.mp3",
            "x.png.", "x.png . ", "dir/sub/a.Webp", "a.exe.png",
        ] {
            assert!(is_os_openable(Path::new(p)), "{p}");
        }
        // 옛 이진 오피스 형식(매크로가 든 파일과 확장자로 구별되지 않는다)과 rtf(OLE 개체)는 폴더에서 보기(docs/93 재점검 8)
        for p in ["old.doc", "old.xls", "old.ppt", "memo.rtf", "OLD.DOC", "old.xls.", "dir/Memo.Rtf", "a.dot", "a.xlt", "a.pps"] {
            assert!(!is_os_openable(Path::new(p)), "{p}");
        }
        // 차단 목록이 놓친 것까지: 실행·바로 가기·원격 연결·테마·디스크 이미지·샌드박스·DB·셸 위치·인터프리터 연결·매크로 문서·압축·확장자 없음
        for p in [
            "a.exe", "run.BaT", "report.pdf.lnk", "site.url", "x.bat.", "a.txt:evil.exe", "a.png:x", "s.settingcontent-ms", "REPORT~1.SET",
            "c.rdp", "t.theme", "t.themepack", "t.deskthemepack", "d.iso", "d.img", "d.vhd", "d.vhdx", "s.wsb", "a.mdb", "a.accde", "a.mde", "n.one",
            "a.appinstaller", "l.library-ms", "q.search-ms", "c.searchconnector-ms", "w.website", "d.diagcab", "j.jnlp", "g.gadget", "x.xbap",
            "m.webloc", "m.inetloc", "m.fileloc", "a.ahk", "a.pl", "a.py", "a.rb", "a.ps1", "a.js", "m.docm", "m.xlsm", "m.pptm", "archive.zip",
            "notes.md", "README", "tool", ".png", "x.{645FF040-5081-101B-9F08-00AA002F954E}", "..", ".", "",
        ] {
            assert!(!is_os_openable(Path::new(p)), "{p}");
        }
    }
}

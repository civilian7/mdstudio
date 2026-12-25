//! 로컬 파일을 OS 기본 앱으로 열어도 되는지 가른다(디스크를 보지 않는다, docs/93 H1·1단계 재점검).
//!
//! 문서 링크·그림 메뉴·목차 그림 열기가 함께 쓴다(앱 `safe_open`):
//! - 먼저 [`normalize`] 로 경로를 어휘 정규화한다(`.`·`..` 풀기). 판정도, OS 에 넘기는 것도 정규화한 경로다 —
//!   `evil.bat/x/..` 는 `file_name()` 이 없어 확장자 검사를 빠져나가는데 OS 는 `evil.bat` 로 풀어 실행했다.
//!   끝 마디가 `.`·`..` 이거나 점·공백뿐인 마디가 있으면 거절.
//! - UNC·장치 경로(`\\서버\…`·`//서버/…`·`\\?\…`)는 거절 — 존재 검사도 하지 않는다(SMB 접속 막기).
//! - 문서 폴더나 탐색기 뿌리 **아래**가 아니면 거절([`crate::resolve::is_under`] — `..`·절대 경로로 그 밖을 가리키는 것).
//! - 허용 목록 형식(그림·PDF·문서·미디어, [`path_guard::is_os_openable`])만 열고, 나머지는 「폴더에서 보기」로 돌린다.
//!   8.3 짧은 이름·링크·폴더처럼 디스크를 봐야 아는 것은 앱이 거른다(`safe_open`).

use std::path::{Component, Path, PathBuf};

use md_studio_insert::path_guard;

use crate::resolve;

/// OS 열기 판정.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsOpen {
    /// OS 기본 앱으로 열어도 된다(있는지는 부르는 쪽이 본다).
    Open,
    /// 허용 목록 밖 형식(실행 파일·바로 가기·스크립트·확장자 없음…) — 열지 않고 파일 관리자에서 보인다.
    Reveal,
    /// 바깥·네트워크·장치 경로·풀 수 없는 경로 — 아무것도 하지 않는다(디스크도 보지 않는다).
    Refuse,
}

/// 경로를 어휘 정규화한다(디스크를 보지 않는다). `.` 는 버리고 `..` 는 앞 마디를 지운다.
/// `None`: 빈 경로, 끝 마디가 `.`·`..`(`evil.bat/x/..`), 점·공백만인 마디(`...`·`.. `), 시작보다 위로 올라가는 `..`.
pub fn normalize(path: &Path) -> Option<PathBuf> {
    let raw = path.to_string_lossy();
    let segs: Vec<&str> = raw.split(['/', '\\']).collect();
    // 끝 구분자(`a/b/`)는 보지 않고 마지막 마디를 본다
    let last = raw.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("");
    if last == "." || last == ".." {
        return None;
    }
    if segs.iter().any(|s| !s.is_empty() && *s != "." && *s != ".." && s.trim_end_matches(['.', ' ']).is_empty()) {
        return None;
    }
    let mut out = PathBuf::new();
    let mut depth = 0usize;
    for c in path.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => out.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if depth == 0 {
                    return None;
                }
                out.pop();
                depth -= 1;
            }
            Component::Normal(n) => {
                out.push(n);
                depth += 1;
            }
        }
    }
    (depth > 0).then_some(out)
}

/// `path` 를 OS 로 열어도 되는가. 정규화한 경로([`normalize`])가 `doc_dir`·`root` 중 하나 아래여야 한다.
pub fn decide(path: &Path, doc_dir: Option<&Path>, root: Option<&Path>) -> OsOpen {
    if path_guard::is_network_or_device_path(path) {
        return OsOpen::Refuse;
    }
    let Some(path) = normalize(path) else { return OsOpen::Refuse };
    if path_guard::is_network_or_device_path(&path) {
        return OsOpen::Refuse;
    }
    let under = |base: Option<&Path>| base.is_some_and(|b| resolve::is_under(&path, b));
    if !under(doc_dir) && !under(root) {
        return OsOpen::Refuse;
    }
    if path_guard::is_os_openable(&path) { OsOpen::Open } else { OsOpen::Reveal }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decides_by_place_and_extension() {
        let doc = Path::new("C:/docs/a");
        let root = Path::new("C:/docs");
        let d = |p: &str| decide(&doc.join(p), Some(doc), Some(root));
        assert_eq!(d("img/a.png"), OsOpen::Open);
        assert_eq!(d("../b/c.pdf"), OsOpen::Open, "뿌리 아래면 형제 폴더도");
        assert_eq!(d("../../x.png"), OsOpen::Refuse, "뿌리 밖");
        assert_eq!(d("run.BaT"), OsOpen::Reveal);
        assert_eq!(d("report.pdf.lnk"), OsOpen::Reveal);
        assert_eq!(d("x.exe."), OsOpen::Reveal);
        assert_eq!(decide(Path::new("C:/elsewhere/a.png"), Some(doc), Some(root)), OsOpen::Refuse);
        for p in [r"\\host\share\a.png", "//host/share/a.png", r"\\?\C:\docs\a\img.png", r"\\.\C:\docs\a\b.png"] {
            assert_eq!(decide(Path::new(p), Some(doc), Some(root)), OsOpen::Refuse, "{p}");
        }
        assert_eq!(decide(&doc.join("a.png"), None, None), OsOpen::Refuse, "기준 폴더가 없으면 열지 않는다");
        assert_eq!(decide(&doc.join("a.png:x.exe"), Some(doc), None), OsOpen::Refuse, "대체 데이터 스트림");
    }

    /// 재점검 우회 1: `..`·`.` 로 끝나 이름이 없는 경로, 그림 이름을 거쳐 실행 파일로 돌아오는 경로.
    #[test]
    fn dot_segments_are_normalized_before_judging() {
        let doc = Path::new("C:/docs/a");
        let d = |p: &str| decide(&doc.join(p), Some(doc), None);
        assert_eq!(d("evil.bat/x/.."), OsOpen::Refuse, "끝 마디 `..` — 이름 없이 판정을 빠져나가던 것");
        assert_eq!(d("evil.bat/."), OsOpen::Refuse, "끝 마디 `.`");
        assert_eq!(d("evil.bat/x/../"), OsOpen::Refuse, "끝 구분자가 붙어도");
        assert_eq!(d("a.png/../evil.bat"), OsOpen::Reveal, "정규화한 이름(evil.bat)으로 판정");
        assert_eq!(d("img/../b.png"), OsOpen::Open, "폴더 안 이동은 허용");
        assert_eq!(d("./img/./b.png"), OsOpen::Open);
        assert_eq!(d(".../b.png"), OsOpen::Refuse, "점뿐인 마디는 Windows 가 달리 푼다");
        assert_eq!(d(".. /b.png"), OsOpen::Refuse);
        assert_eq!(normalize(Path::new("C:/docs/a/img/../b.png")), Some(PathBuf::from("C:/docs/a/b.png")));
        assert_eq!(normalize(Path::new("C:/docs/a/a.png/../evil.bat")), Some(PathBuf::from("C:/docs/a/evil.bat")));
        assert_eq!(normalize(Path::new("C:/docs/a/evil.bat/x/..")), None);
        assert_eq!(normalize(Path::new("../x.png")), None, "시작보다 위");
        assert_eq!(normalize(Path::new("")), None);
    }

    /// 재점검 우회 2: 차단 목록이 놓친 형식·확장자 없음은 열지 않는다(허용 목록).
    #[test]
    fn only_allow_listed_types_open() {
        let doc = Path::new("C:/docs/a");
        let d = |p: &str| decide(&doc.join(p), Some(doc), None);
        for p in ["c.rdp", "t.theme", "d.iso", "d.vhdx", "s.wsb", "a.mdb", "n.one", "a.ahk", "a.py", "m.webloc", "m.xlsm", "z.zip", "tool", "REPORT~1.SET", "x.{645FF040-5081-101B-9F08-00AA002F954E}"] {
            assert_eq!(d(p), OsOpen::Reveal, "{p}");
        }
        for p in ["a.png", "b.JPEG", "c.pdf", "d.docx", "e.hwp", "f.mp3", "g.txt"] {
            assert_eq!(d(p), OsOpen::Open, "{p}");
        }
    }

    #[test]
    fn files_on_a_share_are_never_handed_to_the_os() {
        // 공유 폴더에서 연 문서라도 OS 열기는 하지 않는다(로컬 파일만)
        let doc = Path::new(r"\\nas\team\docs");
        assert_eq!(decide(&doc.join("a.png"), Some(doc), None), OsOpen::Refuse, "UNC 경로는 늘 거절(열기 전 존재 검사도 SMB)");
    }
}

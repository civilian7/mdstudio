//! 파일에 닿는 MCP 도구(`search_files`·`find_files`·`open_document`·`save_document`·`export`·`insert_image`)가
//! 들어가지 않을 경로. 목록은 앱이 준다(`lumi_filesearch::blocked_paths()` = 시스템 폴더·자격 증명 폴더·파일 — SQLStudio 파일 찾기와
//! 스크립트 파일 권한이 쓰는 같은 목록 + MDStudio 자기 설정·데이터 폴더). 이 모듈은 툴킷·OS 독립 판정만 한다.
//!
//! 판정은 **실제 경로**로 한다(정션·`..`·8.3 이름·대소문자로 돌아 들어오지 못하게). 아직 없는 대상(다른 이름으로 저장·내보내기)은
//! 가장 가까운 있는 조상을 실제 경로로 바꾸고 나머지를 붙인다.

use std::path::{Component, Path, PathBuf};

/// 막힌 경로 목록.
#[derive(Clone, Debug, Default)]
pub struct PathGuard {
    blocked: Vec<PathBuf>,
}

impl PathGuard {

    /// `blocked` 는 실제 경로로 바꿔 둔다. 없는 경로는 글자 그대로 + 가장 가까운 있는 조상의 실제 경로 + 나머지 둘 다 둔다 — 나중에 생겨도
    /// 막는다. 판정([`Self::is_blocked`])은 실제 경로로 하므로, 조상이 링크인 없는 경로(맥 임시 폴더 `/var` → `/private/var`, Windows 정션)를
    /// 글자로만 두면 생긴 뒤에 빠졌다(2026-11-26 맥 점검).
    pub fn new(blocked: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut v: Vec<PathBuf> = Vec::new();
        let mut add = |p: PathBuf| {
            if !v.contains(&p) {
                v.push(p);
            }
        };
        for p in blocked {
            match std::fs::canonicalize(&p) {
                Ok(real) => add(real),
                Err(_) => {
                    if p.is_absolute() {
                        add(resolve(&p));
                    }
                    add(p);
                }
            }
        }
        Self { blocked: v }
    }

    pub fn blocked(&self) -> &[PathBuf] {
        &self.blocked
    }

    /// 그 경로가 막힌 곳(또는 그 아래)인가.
    pub fn is_blocked(&self, p: &Path) -> bool {
        let real = resolve(p);
        self.blocked.iter().any(|b| under(&real, b))
    }

    /// 글자만 보는 판정(디스크를 보지 않는다) — 색인 결과처럼 이미 걸러 버릴 경로를 셀지 말지 정할 때만 쓴다(허락 판정에는 [`Self::is_blocked`]).
    pub fn is_blocked_listed(&self, p: &Path) -> bool {
        let lex = fold_dots(p);
        self.blocked.iter().any(|b| under(&lex, b))
    }

    /// 막혔으면 에이전트에게 돌려줄 오류.
    pub fn check(&self, p: &Path) -> Result<(), String> {
        if self.is_blocked(p) {
            Err(format!("'{}' is in a protected folder (system or credentials); MDStudio does not let AI tools reach it", p.display()))
        } else {
            Ok(())
        }
    }
}

/// 허용 폴더(2026-11-13): 파일에 닿는 MCP 도구는 이 폴더들(또는 그 아래)만 열고·읽고·쓴다. 앱이 탐색기에 연 폴더 + 열린 문서의
/// 폴더 + 사용자가 설정 > MCP 에 더한 폴더를 준다. 막힌 경로([`PathGuard`])가 앞선다 — 허용 폴더 안이라도 시스템·자격 증명 폴더는 막는다.
#[derive(Clone, Debug, Default)]
pub struct AllowedRoots {
    roots: Vec<PathBuf>,
    /// 받은 그대로의 표기(`..` 만 접음) — [`Self::allows_listed`] 의 글자 거르기용. 맥 임시 폴더(`/var` → `/private/var`)처럼
    /// 실제 경로와 표기가 다른 폴더에서 목록 경로(사용자가 본 표기)를 실제 경로하고만 견주면 안이 밖으로 보였다(2026-11-26 맥 점검).
    shown: Vec<PathBuf>,
}

impl AllowedRoots {
    /// 빈 글·상대 경로는 버리고, 실제 경로로 바꿔 둔다(없는 폴더는 글자 그대로 — 나중에 생기면 그 아래가 허용된다).
    pub fn new(roots: impl IntoIterator<Item = PathBuf>) -> Self {
        let mut v: Vec<PathBuf> = Vec::new();
        let mut shown: Vec<PathBuf> = Vec::new();
        for p in roots {
            if p.as_os_str().is_empty() || !p.is_absolute() {
                continue;
            }
            let real = resolve(&p);
            let lex = fold_dots(&p);
            if lex != real && !shown.contains(&lex) {
                shown.push(lex);
            }
            if !v.iter().any(|q| under(&real, q)) {
                v.retain(|q| !under(q, &real));
                v.push(real);
            }
        }
        Self { roots: v, shown }
    }

    pub fn roots(&self) -> &[PathBuf] {
        &self.roots
    }

    /// 그 경로가 허용 폴더 안인가.
    pub fn allows(&self, p: &Path) -> bool {
        let real = resolve(p);
        self.roots.iter().any(|r| under(&real, r))
    }

    /// 모델이 고르지 않은 경로 목록(Everything 색인 결과 등)을 거를 때(2026-11-13): 글자로 허용 폴더 아래인 것만 실제 경로로 다시 본다 —
    /// 밖이 뻔한 수천 개를 하나하나 디스크에서 풀지 않는다(네트워크 경로도 건드리지 않는다). 링크·정션으로 들어오는 바깥 경로는 밖으로 친다(보수적).
    pub fn allows_listed(&self, p: &Path) -> bool {
        let lex = fold_dots(p);
        self.roots.iter().chain(&self.shown).any(|r| under(&lex, r)) && self.allows(p)
    }

    /// 밖이면 모델이 알아듣고 사용자에게 물을 수 있는 오류(아무것도 하지 않았다는 것까지).
    pub fn check(&self, p: &Path) -> Result<(), String> {
        if self.allows(p) {
            return Ok(());
        }
        let shown = |r: &PathBuf| {
            let s = r.display().to_string();
            s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s)
        };
        let list = if self.roots.is_empty() {
            "none yet".to_string()
        } else {
            self.roots.iter().map(shown).collect::<Vec<_>>().join("; ")
        };
        Err(format!(
            "'{}' is outside the folders MDStudio lets AI tools use (allowed: {list}). Nothing was done. Use a path inside an allowed folder, \
             or ask the user to open that folder in MDStudio's explorer or add it under Settings > MCP > Allowed folders",
            p.display()
        ))
    }
}

/// 실제 경로: 있으면 `canonicalize`, 없으면 가장 가까운 있는 조상의 실제 경로 + 나머지(`..` 는 미리 접는다).
pub fn resolve(p: &Path) -> PathBuf {
    let p = fold_dots(p);
    if let Ok(r) = std::fs::canonicalize(&p) {
        return r;
    }
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p.as_path();
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            rest.push(name.to_os_string());
        }
        if let Ok(r) = std::fs::canonicalize(parent) {
            let mut out = r;
            for n in rest.iter().rev() {
                out.push(n);
            }
            return out;
        }
        cur = parent;
    }
    p
}

/// `a\b\..\c` → `a\c`(글자만, 디스크를 보지 않는다).
fn fold_dots(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `p` 가 `base` 와 같거나 그 아래인가(Windows 는 대소문자 무시).
fn under(p: &Path, base: &Path) -> bool {
    if cfg!(windows) {
        // canonicalize 는 `\\?\C:\…` 꼴을 준다 — 없는 경로(글자 그대로)와 견줄 수 있게 앞붙이를 뗀다
        let low = |x: &Path| {
            let s = x.to_string_lossy().replace('/', "\\").to_lowercase();
            match s.strip_prefix(r"\\?\unc\") {
                Some(r) => format!(r"\\{r}"),
                None => s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s),
            }
        };
        let (p, b) = (low(p), low(base));
        let b = b.trim_end_matches('\\');
        p == b || p.starts_with(&format!("{b}\\"))
    } else {
        p.starts_with(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_inside_and_through_dots_but_not_beside() {
        let tmp = std::env::temp_dir().join(format!("md-mcp-guard-{}", std::process::id()));
        let secret = tmp.join(".ssh");
        let open = tmp.join("docs");
        std::fs::create_dir_all(&secret).unwrap();
        std::fs::create_dir_all(&open).unwrap();
        std::fs::write(secret.join("id_ed25519"), "k").unwrap();
        let g = PathGuard::new([secret.clone(), tmp.join("never-created")]);
        assert!(g.is_blocked(&secret.join("id_ed25519")));
        assert!(g.is_blocked(&secret));
        // 아직 없는 파일(다른 이름으로 저장 대상)도 그 폴더 안이면 막는다
        assert!(g.is_blocked(&secret.join("new.md")));
        // `..` 로 돌아 들어오기
        assert!(g.is_blocked(&open.join("..").join(".ssh").join("id_ed25519")));
        // 이름이 비슷한 옆 폴더는 아니다
        assert!(!g.is_blocked(&tmp.join(".ssh2").join("a.md")));
        assert!(!g.is_blocked(&open.join("a.md")));
        assert!(g.check(&secret.join("x")).unwrap_err().contains("protected"));
        // 목록에 있던 없는 경로가 나중에 생겨도 글자로 막는다
        assert!(g.is_blocked(&tmp.join("never-created").join("x.md")));
        if cfg!(windows) {
            let upper = PathBuf::from(secret.to_string_lossy().to_uppercase()).join("ID_ED25519");
            assert!(g.is_blocked(&upper), "대소문자");
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 허용 폴더: 안(새 파일 포함)만 되고, 옆·위·`..` 로 빠져나가기는 안 된다. 상대·빈 경로는 버리고, 겹친 폴더는 바깥 하나로.
    #[test]
    fn allowed_roots_inside_only() {
        let tmp = std::env::temp_dir().join(format!("md-mcp-allow-{}", std::process::id()));
        let work = tmp.join("work");
        let other = tmp.join("other");
        std::fs::create_dir_all(work.join("sub")).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let a = AllowedRoots::new([work.join("sub"), work.clone(), PathBuf::from("relative"), PathBuf::new()]);
        assert_eq!(a.roots().len(), 1, "{:?}", a.roots());
        assert!(a.allows(&work.join("a.md")));
        assert!(a.allows(&work.join("sub").join("new").join("b.pdf")), "아직 없는 파일");
        assert!(!a.allows(&other.join("a.md")));
        assert!(!a.allows(&tmp.join("work2").join("a.md")), "이름이 비슷한 옆 폴더");
        assert!(!a.allows(&work.join("..").join("other").join("a.md")), "`..` 로 빠져나가기");
        let e = a.check(&other.join("a.md")).unwrap_err();
        assert!(e.contains("outside the folders") && e.contains("Nothing was done") && e.contains("Allowed folders"), "{e}");
        if cfg!(windows) {
            assert!(a.allows(&PathBuf::from(work.to_string_lossy().to_uppercase()).join("A.MD")), "대소문자");
        }
        let none = AllowedRoots::default();
        assert!(!none.allows(&work.join("a.md")));
        assert!(none.check(&work).unwrap_err().contains("none yet"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// 목록 거르기(find_files): 글자로 안 + 실제로 안이어야 허용, `..` 로 빠져나가기·옆 폴더는 밖. 막힌 경로 글자 판정.
    #[test]
    fn listed_paths_use_lexical_then_real_check() {
        let tmp = std::env::temp_dir().join(format!("md-mcp-listed-{}", std::process::id()));
        let work = tmp.join("work");
        let other = tmp.join("other");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        // 색인은 긴 이름·앞붙이 없는 꼴을 준다 — 실제 경로로 맞춘 뿌리와 견줄 수 있어야 한다
        let real_work = std::fs::canonicalize(&work).unwrap();
        let shown = PathBuf::from(real_work.to_string_lossy().trim_start_matches(r"\\?\").to_string());
        let a = AllowedRoots::new([work.clone()]);
        assert!(a.allows_listed(&shown.join("a.md")));
        assert!(!a.allows_listed(&other.join("a.md")));
        assert!(!a.allows_listed(&shown.join("..").join("other").join("a.md")), "`..`");
        assert!(!a.allows_listed(&PathBuf::from(format!("{}2", shown.display())).join("a.md")), "옆 폴더");
        assert!(!AllowedRoots::default().allows_listed(&shown.join("a.md")));
        let g = PathGuard::new([other.clone()]);
        let shown_other = PathBuf::from(std::fs::canonicalize(&other).unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_string());
        assert!(g.is_blocked_listed(&shown_other.join("x.md")));
        assert!(!g.is_blocked_listed(&shown.join("x.md")));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn real_blocked_list_covers_ssh_when_present() {
        // 실제 목록은 앱이 준다 — 여기서는 홈 아래 흔한 자격 증명 폴더 이름만 시험한다(사람 파일을 읽지 않는다)
        let home = std::env::temp_dir().join(format!("md-mcp-home-{}", std::process::id()));
        for d in [".ssh", ".aws", ".gnupg"] {
            std::fs::create_dir_all(home.join(d)).unwrap();
        }
        let g = PathGuard::new([".ssh", ".aws", ".gnupg"].map(|d| home.join(d)));
        assert!(g.is_blocked(&home.join(".aws").join("credentials")));
        assert!(g.is_blocked(&home.join(".gnupg").join("pubring.kbx")));
        assert!(!g.is_blocked(&home.join("notes.md")));
        let _ = std::fs::remove_dir_all(&home);
    }
}

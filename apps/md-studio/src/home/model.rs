//! 홈 탭의 설정과 순수 규칙(툴킷 독립, 단위 시험).
//!
//! - `[home] open_at_start`: 앱을 시작할 때 홈 탭을 연다(기본 켬).
//! - `[home] pinned`: 고정한 최근 파일(고정한 차례). 최근 목록(`[files] recent`, 20개)에서 밀려나도 고정한 것은 남는다.
//! - 최근 폴더는 `[files] recent_folders`(탐색기에 폴더를 더할 때 맨 앞으로, 20개 — 최근 파일과 같은 규칙 `md_studio_files::recent`).
//! - 보일 차례: 고정(고정한 차례) → 나머지 최근(최근 차례). 모두 보인다 — 높이는 묶음이 가변으로 받고 넘치면 묶음 안에서 굴러간다.

use serde::{Deserialize, Serialize};

/// 팁 개수(`home-tip-0..`). 팁마다 단축키를 읽을 명령은 `home.rs` 의 `TIPS`.
pub const TIP_COUNT: usize = 10;

/// `[home]` 설정.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub(crate) struct HomePrefs {
    /// 시작할 때 홈 탭을 연다.
    pub open_at_start: bool,
    /// 고정한 파일(전체 경로, 고정한 차례).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pinned: Vec<String>,
}

impl Default for HomePrefs {
    fn default() -> Self {
        Self { open_at_start: true, pinned: Vec::new() }
    }
}

/// 경로가 같은가(Windows 는 대소문자를 가리지 않는다 — 최근 목록과 같은 규칙).
pub(crate) fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.to_lowercase() == b.to_lowercase() } else { a == b }
}

impl HomePrefs {
    pub fn is_pinned(&self, path: &str) -> bool {
        self.pinned.iter().any(|p| same_path(p, path))
    }

    /// 고정을 켜고 끈다. 지금 고정이면 `true`.
    pub fn toggle_pin(&mut self, path: &str) -> bool {
        if self.is_pinned(path) {
            self.pinned.retain(|p| !same_path(p, path));
            false
        } else {
            self.pinned.push(path.to_string());
            true
        }
    }

    /// 목록에서 뺐다: 고정도 푼다.
    pub fn forget(&mut self, path: &str) {
        self.pinned.retain(|p| !same_path(p, path));
    }
}

/// 최근 파일 한 줄.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FileRow {
    pub path: String,
    pub pinned: bool,
}

/// 보일 차례: 고정(고정한 차례) → 나머지 최근(최근 차례). 같은 경로는 한 번만.
pub fn file_rows(recent: &[String], pinned: &[String]) -> Vec<FileRow> {
    let mut out: Vec<FileRow> = Vec::with_capacity(recent.len() + pinned.len());
    let seen = |out: &Vec<FileRow>, p: &str| out.iter().any(|r| same_path(&r.path, p));
    for p in pinned {
        if !p.trim().is_empty() && !seen(&out, p) {
            out.push(FileRow { path: p.clone(), pinned: true });
        }
    }
    for p in recent {
        if !p.trim().is_empty() && !seen(&out, p) {
            out.push(FileRow { path: p.clone(), pinned: false });
        }
    }
    out
}

/// 보일 최근 폴더: 기록(최근 차례) 뒤에 지금 탐색기에 열린 폴더 중 기록에 없는 것(옛 설정 — 기록이 생기기 전에 연 폴더).
pub fn folder_rows(recent_folders: &[String], roots: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in recent_folders.iter().chain(roots) {
        if !p.trim().is_empty() && !out.iter().any(|o| same_path(o, p)) {
            out.push(p.clone());
        }
    }
    out
}

/// 새로 더한 탐색기 폴더(`now` 에 있고 `before` 에 없는 것) — 최근 폴더 맨 앞으로 올릴 것들.
pub fn added_folders(before: &[String], now: &[String]) -> Vec<String> {
    now.iter().filter(|n| !before.iter().any(|b| same_path(b, n))).cloned().collect()
}

/// 파일 이름과 폴더로 나눈다(표시용). 폴더가 없으면 빈 글.
pub fn split_file(path: &str) -> (String, String) {
    let p = std::path::Path::new(path);
    let name = p.file_name().map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    let dir = p.parent().map(|d| d.display().to_string()).unwrap_or_default();
    (name, dir)
}

/// 오늘의 팁 번호: 날짜(일 수)로 정하고 `offset`(이전·다음 버튼)만큼 옮긴다.
pub fn tip_index(day: u64, offset: isize) -> usize {
    let base = (day % TIP_COUNT as u64) as isize;
    (base + offset).rem_euclid(TIP_COUNT as isize) as usize
}

/// 오늘(유닉스 일 수).
pub fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn pinned_come_first_in_pin_order_then_recent() {
        let rows = file_rows(&v(&["C:/a.md", "C:/b.md", "C:/c.md"]), &v(&["C:/c.md", "C:/gone.md"]));
        let paths: Vec<&str> = rows.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, ["C:/c.md", "C:/gone.md", "C:/a.md", "C:/b.md"]);
        assert!(rows[0].pinned && rows[1].pinned && !rows[2].pinned);
    }

    #[test]
    fn same_path_is_listed_once() {
        let rows = file_rows(&v(&["C:/A.md", "", "c:/a.md"]), &[]);
        if cfg!(windows) {
            assert_eq!(rows.len(), 1);
        }
        assert!(rows.iter().all(|r| !r.path.is_empty()));
    }

    #[test]
    fn pin_toggles_and_forget_unpins() {
        let mut p = HomePrefs::default();
        assert!(p.open_at_start, "기본 켬");
        assert!(p.toggle_pin("C:/x.md"));
        assert!(p.is_pinned("C:/x.md"));
        assert!(!p.toggle_pin("C:/x.md"));
        assert!(!p.is_pinned("C:/x.md"));
        p.toggle_pin("C:/y.md");
        p.forget("C:/y.md");
        assert!(p.pinned.is_empty());
    }

    #[test]
    fn folders_merge_history_and_open_roots() {
        assert_eq!(folder_rows(&v(&["D:/notes", "D:/blog"]), &v(&["D:/blog", "E:/work"])), v(&["D:/notes", "D:/blog", "E:/work"]));
        assert_eq!(added_folders(&v(&["D:/a"]), &v(&["D:/a", "D:/b"])), v(&["D:/b"]));
        assert!(added_folders(&v(&["D:/a", "D:/b"]), &v(&["D:/b"])).is_empty(), "빼기는 기록하지 않는다");
    }

    #[test]
    fn split_file_names() {
        assert_eq!(split_file("C:/docs/readme.md").0, "readme.md");
        assert!(split_file("C:/docs/readme.md").1.ends_with("docs"));
    }

    #[test]
    fn tip_wraps_both_ways() {
        assert_eq!(tip_index(0, -1), TIP_COUNT - 1);
        assert_eq!(tip_index(TIP_COUNT as u64 - 1, 1), 0);
        assert_eq!(tip_index(3, 0), 3);
    }

    #[test]
    fn prefs_default_when_missing_and_round_trip() {
        let p: HomePrefs = toml_edit::de::from_str("").unwrap();
        assert!(p.open_at_start && p.pinned.is_empty());
        let mut p = HomePrefs { open_at_start: false, ..Default::default() };
        p.toggle_pin("C:/a.md");
        let s = toml_edit::ser::to_string(&p).unwrap();
        assert_eq!(toml_edit::de::from_str::<HomePrefs>(&s).unwrap(), p);
    }
}

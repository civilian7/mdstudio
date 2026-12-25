//! 세션(마지막으로 열어 둔 탭). 원본 셸의 세션 복원 — 앱은 늘 되살린다(`--clean` 만 건너뜀).
//!
//! 원본 규칙:
//! - 창 위치·도구 모음 배치는 담지 않는다(창 위치는 모니터에, 도구 모음은 전역 취향에 묶인다).
//! - 쓰기는 원자적이다.
//! - 탭의 보기 모드는 ASCII 이름(`source`·`split`)으로 적는다. 모르는 이름은 기본(`split`).
//!
//! 이름 붙인 작업 영역(원본 `LumiMD.Workspace`, `workspaces.json`)은 2026-11-06 사용자 결정으로 뺐다. 남아 있는 `workspaces.json` 은
//! 지우지 않고 읽지도 않는다.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// 세션 파일 이름(데이터 폴더 아래).
pub const SESSION_FILE: &str = "session.json";

/// 탭 하나.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct TabState {
    pub path: String,
    /// 캐럿(문서 글의 바이트 위치, LF 기준).
    pub caret: usize,
    /// 보기 모드 이름(`source`·`split`).
    pub view: String,
    pub active: bool,
    /// 고정 탭.
    pub pinned: bool,
    /// 목차 도구 창에서 접어 둔 제목(제목 정체성 키 `단계:차례:글`, `md_studio_structure::outline::heading_keys`)과 묶음
    /// (`#group:headings|images|tables` — 2026-11-07, 같은 목록에 담아 옛 파일과 호환). 없으면 적지 않는다
    /// (옛 세션 파일에는 없다 — 비어 있는 것으로 읽는다).
    #[serde(rename = "outlineFolds", skip_serializing_if = "Vec::is_empty")]
    pub outline_folds: Vec<String>,
}

/// 열어 둔 상태 한 벌(세션).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Snapshot {
    pub tabs: Vec<TabState>,
    /// 탐색기에 열어 둔 폴더.
    #[serde(rename = "explorerFolders")]
    pub explorer_folders: Vec<String>,
    /// 탐색기에서 펼쳐 둔 폴더(원본 CaptureExpanded/RestoreExpanded).
    pub expanded: Vec<String>,
    /// 편집 그룹 배치(원본 `sessionLayout`, `md_studio_nav::layout` 판 2 JSON). 나누지 않았으면 빈 글 — 적지 않는다.
    /// 평평한 `tabs` 는 늘 따로 적는다(이 키를 모르는 판으로 내려가도 탭은 다 산다).
    /// ★키 이름이 `layout` 이 아닌 까닭: 예전 작업 영역 파일에 다른 판이 쓴 `layout`(객체)이 있었다 — 같은 이름이면 읽기가 깨진다.
    #[serde(rename = "editorLayout", skip_serializing_if = "String::is_empty")]
    pub layout: String,
}

impl Snapshot {
    /// 고른 탭 차례(없으면 0, 탭이 없으면 `None`).
    pub fn active_index(&self) -> Option<usize> {
        if self.tabs.is_empty() {
            return None;
        }
        Some(self.tabs.iter().position(|t| t.active).unwrap_or(0))
    }

    /// 디스크에 없는 파일의 탭을 뺀다(세션 복원은 사라진 파일을 빈 탭으로 열지 않는다).
    pub fn retain_existing(&mut self) {
        let had_active = self.tabs.iter().any(|t| t.active);
        self.tabs.retain(|t| !t.path.is_empty() && crate::bundle::doc_exists(Path::new(&t.path)));
        if had_active && !self.tabs.iter().any(|t| t.active) && let Some(t) = self.tabs.first_mut() {
            t.active = true;
        }
        self.expanded.retain(|p| Path::new(p).is_dir());
        self.explorer_folders.retain(|p| Path::new(p).is_dir());
    }
}

/// 보기 모드 이름 정리(모르면 `split`).
pub fn view_name(name: &str) -> &'static str {
    match name {
        "source" => "source",
        _ => "split",
    }
}

/// 세션 파일 읽기(없거나 깨졌으면 빈 것).
pub fn load_session(path: &Path) -> Snapshot {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// 세션 파일 쓰기(원자적).
pub fn save_session(path: &Path, snap: &Snapshot) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    lumi_atomic::atomic_write(path, serde_json::to_string_pretty(snap).unwrap_or_default().as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_round_trip_drops_missing_files() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a.md");
        std::fs::write(&a, "x").unwrap();
        let mut s = Snapshot::default();
        s.tabs.push(TabState { path: a.display().to_string(), caret: 3, view: "source".into(), ..Default::default() });
        s.tabs.push(TabState { path: t.path().join("gone.md").display().to_string(), active: true, ..Default::default() });
        let p = t.path().join(SESSION_FILE);
        save_session(&p, &s).unwrap();
        let mut back = load_session(&p);
        assert_eq!(back, s);
        back.retain_existing();
        assert_eq!(back.tabs.len(), 1);
        assert!(back.tabs[0].active, "고른 탭이 사라지면 첫 탭을 고른다");
        assert_eq!(back.active_index(), Some(0));
        assert_eq!(view_name("weird"), "split");
        assert_eq!(load_session(&t.path().join("none.json")), Snapshot::default());
    }

    #[test]
    fn outline_folds_round_trip_and_old_files() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join(SESSION_FILE);
        let mut s = Snapshot::default();
        s.tabs.push(TabState { path: "a.md".into(), outline_folds: vec!["1:0:소개".into(), "2:1:같은".into(), "#group:images".into()], ..Default::default() });
        s.tabs.push(TabState { path: "b.md".into(), ..Default::default() });
        save_session(&p, &s).unwrap();
        let json = std::fs::read_to_string(&p).unwrap();
        assert_eq!(json.matches("outlineFolds").count(), 1, "빈 것은 적지 않는다");
        assert_eq!(load_session(&p), s);
        // 옛 판 파일(키 없음)·모르는 키는 그대로 읽힌다
        std::fs::write(&p, r#"{"tabs":[{"path":"x.md","caret":2,"future":1}],"other":true}"#).unwrap();
        let back = load_session(&p);
        assert_eq!(back.tabs[0].caret, 2);
        assert!(back.tabs[0].outline_folds.is_empty());
    }
}

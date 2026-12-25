//! 편집 영역 배치(그룹 나무·그룹별 활성 문서)를 세션에 적고 읽는다(원본 `LumiMD.EditorLayout`).
//!
//! - 적는 것은 판 2(`{"v":2,"tree":…,"active":n,"groups":[{"files":[…],"active":…}]}`), 판 1(가로 두 그룹)은 읽기만.
//! - 깨진 JSON·다른 판·그룹 없음·나무와 그룹 목록이 어긋남은 `None` — 부르는 쪽은 평평한 탭 목록으로 물러난다.
//! - 빈 파일 이름은 버리고, 그룹의 `active` 는 목록에서 대소문자 무시로 찾아 **목록의 표기**로 적는다(없으면 빈 글).
//! - 판 1 은 그룹 둘까지만 읽는다(더는 평평한 목록이 첫 그룹에 되살린다).

use serde_json::Value;

use crate::tree::{GroupTree, MAX_GROUPS};

const VERSION: i64 = 2;
const VERSION_ROW2: i64 = 1;
const MAX_GROUPS_ROW2: usize = 2;

/// 그룹 하나.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LayoutGroup {
    /// 탭 차례의 파일 경로(저장한 적 없는 새 문서는 없다).
    pub files: Vec<String>,
    /// 앞에 서 있던 파일. 없으면 빈 글.
    pub active: String,
}

/// 배치 한 벌.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorLayout {
    /// 나무 글 표기. 잎 번호 = `groups` 차례.
    pub tree: String,
    /// 입력을 받던 그룹(0부터).
    pub active: usize,
    pub groups: Vec<LayoutGroup>,
}

fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

impl EditorLayout {
    /// 한 줄 JSON(판 2). 값은 그대로 적는다.
    pub fn to_json(&self) -> String {
        let groups: Vec<String> = self
            .groups
            .iter()
            .map(|g| {
                let files: Vec<String> = g.files.iter().map(|f| json_str(f)).collect();
                format!("{{\"files\":[{}],\"active\":{}}}", files.join(","), json_str(&g.active))
            })
            .collect();
        format!("{{\"v\":{VERSION},\"tree\":{},\"active\":{},\"groups\":[{}]}}", json_str(&self.tree), self.active, groups.join(","))
    }

    /// JSON 을 읽는다. 받을 수 없으면 `None`.
    pub fn from_json(text: &str) -> Option<Self> {
        let obj: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let obj = obj.as_object()?;
        let version = obj.get("v").and_then(Value::as_i64).unwrap_or(0);
        if version != VERSION && version != VERSION_ROW2 {
            return None;
        }
        let list = obj.get("groups")?.as_array()?;
        if list.is_empty() {
            return None;
        }
        let max = if version == VERSION_ROW2 { MAX_GROUPS_ROW2 } else { MAX_GROUPS };
        let groups: Vec<LayoutGroup> = list.iter().take(max).map(read_group).collect();
        let tree = if version == VERSION_ROW2 {
            let ratio = obj.get("ratio").and_then(Value::as_f64).unwrap_or(0.5);
            let ratio = if (0.1..=0.9).contains(&ratio) { ratio } else { 0.5 };
            if groups.len() < 2 {
                "g0".into()
            } else {
                GroupTree::parse(&format!("h({ratio},g0,g1)")).map_or_else(|| "h(0.5,g0,g1)".into(), |t| t.to_text(false))
            }
        } else {
            tree_for_groups(obj.get("tree").and_then(Value::as_str).unwrap_or(""), groups.len())?
        };
        let active = obj.get("active").and_then(Value::as_i64).filter(|a| *a >= 0 && (*a as usize) < groups.len()).unwrap_or(0) as usize;
        Some(Self { tree, active, groups })
    }
}

fn read_group(v: &Value) -> LayoutGroup {
    let Some(o) = v.as_object() else { return LayoutGroup::default() };
    let files: Vec<String> = o
        .get("files")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).filter(|s| !s.is_empty()).map(String::from).collect())
        .unwrap_or_default();
    let want = o.get("active").and_then(Value::as_str).unwrap_or("");
    // Windows 경로라 대소문자를 무시해 맞추고, 적을 때는 목록의 표기를 쓴다
    let active = files.iter().find(|f| f.to_lowercase() == want.to_lowercase()).cloned().unwrap_or_default();
    LayoutGroup { files, active }
}

/// 판 2 나무가 그룹 목록과 꼭 맞는가(잎이 0..n-1 을 한 번씩). 맞으면 고쳐 읽은 표기.
fn tree_for_groups(text: &str, count: usize) -> Option<String> {
    let tree = GroupTree::parse(text)?;
    let ids = tree.leaf_ids();
    (ids.len() == count && ids.iter().all(|&i| (i as usize) < count)).then(|| tree.to_text(false))
}

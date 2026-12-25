//! 북마크 세션 저장(원본 보강 — 원본 LumiMD 는 북마크를 세션 사이에 남기지 않았다). 데이터 폴더 `bookmarks.json`:
//! `{ "version": 1, "files": { "<경로>": [[줄, 번호|null], …] } }`. 편집기를 모른다.
//!
//! 규칙: 북마크가 없는 파일은 지운다. 파일 수 상한 [`MAX_FILES`](넘으면 오래된 차례로 버림 — 삽입 차례를 지킨다).
//! 다시 열 때 줄 수를 넘는 북마크는 버린다(바깥에서 줄어든 파일). 깨진 파일은 빈 것으로 읽는다(덮어쓸 때 고쳐진다).

use serde_json::{Map, Value, json};

/// 기억하는 파일 수 상한.
pub const MAX_FILES: usize = 500;
pub const FILE_NAME: &str = "bookmarks.json";

/// 한 파일의 북마크: (줄 0부터, 번호 1~9).
pub type Marks = Vec<(usize, Option<u8>)>;

/// 저장된 북마크(경로 → 북마크, 삽입 차례).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Store {
    files: Vec<(String, Marks)>,
}

impl Store {
    pub fn parse(json: &str) -> Self {
        let Ok(Value::Object(root)) = serde_json::from_str::<Value>(json) else { return Self::default() };
        let Some(Value::Object(files)) = root.get("files") else { return Self::default() };
        let files = files
            .iter()
            .filter_map(|(k, v)| {
                let marks: Marks = v
                    .as_array()?
                    .iter()
                    .filter_map(|m| {
                        let a = m.as_array()?;
                        let line = a.first()?.as_u64()? as usize;
                        let n = a.get(1).and_then(Value::as_u64).filter(|n| (1..=9).contains(n)).map(|n| n as u8);
                        Some((line, n))
                    })
                    .collect();
                (!marks.is_empty()).then(|| (k.clone(), marks))
            })
            .collect();
        Self { files }
    }

    pub fn to_json(&self) -> String {
        let mut files = Map::new();
        for (k, m) in &self.files {
            files.insert(k.clone(), Value::Array(m.iter().map(|(l, n)| json!([l, n])).collect()));
        }
        serde_json::to_string_pretty(&json!({ "version": 1, "files": files })).unwrap_or_default()
    }

    /// 그 파일의 북마크(줄 수 `lines`를 넘는 것은 뺀다).
    pub fn get(&self, path: &str, lines: usize) -> Marks {
        self.files.iter().find(|(k, _)| k == path).map(|(_, m)| m.iter().copied().filter(|(l, _)| *l < lines).collect()).unwrap_or_default()
    }

    /// 바꿨으면 `true`.
    pub fn set(&mut self, path: &str, marks: Marks) -> bool {
        let at = self.files.iter().position(|(k, _)| k == path);
        match (at, marks.is_empty()) {
            (Some(i), true) => {
                self.files.remove(i);
                true
            }
            (Some(i), false) if self.files[i].1 == marks => false,
            (Some(i), false) => {
                self.files.remove(i);
                self.files.push((path.to_string(), marks));
                true
            }
            (None, true) => false,
            (None, false) => {
                self.files.push((path.to_string(), marks));
                if self.files.len() > MAX_FILES {
                    let drop = self.files.len() - MAX_FILES;
                    self.files.drain(..drop);
                }
                true
            }
        }
    }

    /// 경로가 바뀌었다(이름 바꾸기·옮기기).
    pub fn rename(&mut self, from: &str, to: &str) {
        if let Some(e) = self.files.iter_mut().find(|(k, _)| k == from) {
            e.0 = to.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_clamp() {
        let mut s = Store::default();
        assert!(s.set("a.md", vec![(3, Some(1)), (10, None)]));
        assert!(!s.set("a.md", vec![(3, Some(1)), (10, None)]));
        let back = Store::parse(&s.to_json());
        assert_eq!(back, s);
        assert_eq!(back.get("a.md", 5), vec![(3, Some(1))]);
        assert!(s.set("a.md", vec![]));
        assert_eq!(s.get("a.md", 100), vec![]);
        assert_eq!(Store::parse("{깨짐"), Store::default());
    }

    #[test]
    fn cap_drops_oldest() {
        let mut s = Store::default();
        for i in 0..MAX_FILES + 3 {
            s.set(&format!("{i}.md"), vec![(0, None)]);
        }
        assert!(s.get("0.md", 9).is_empty());
        assert_eq!(s.get(&format!("{}.md", MAX_FILES + 2), 9), vec![(0, None)]);
    }
}

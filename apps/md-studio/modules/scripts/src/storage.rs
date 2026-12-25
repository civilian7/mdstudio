//! `sc.storage` — 플러그인별 작은 키-값 저장소(docs/71 11.7절). 실행 사이에 남는 상태(목표 글자 수·마지막으로 고른 값 …)를 둔다.
//!
//! 실행 모델은 다른 앱 기능과 같다: 앱이 실행 **전에** 그 플러그인의 파일을 읽어 [`Session::storage`] 에 싣고(사본), 스크립트는 사본을
//! 읽고 고치고, 실행이 **성공으로 끝난 뒤** 앱이 바뀐 사본을 한 번에 파일로 쓴다([`save`]). 실패·중지한 실행의 변경은 버린다.
//!
//! - 파일: `<설정 폴더>/plugin-data/<id>.json`(id 는 파일 이름에 쓸 수 있는 글자만 — [`file_name`]).
//! - 상한: 직렬화한 크기 [`MAX_BYTES`](64 KB), 키 [`MAX_KEYS`] 개, 키 길이 [`MAX_KEY_CHARS`] 글자. 넘는 `set` 은 오류(사본은 그대로).
//! - 권한 범주 `storage` — 누구나 쓸 수 있다(자기 칸만 읽고 쓰므로). 권한 배지에는 「설정 기억」으로 보인다(머리 주석에 적거나 코드에
//!   `sc.storage` 가 있으면 [`crate::Manifest::from_header`] 가 범주를 더한다).
//! - **비밀값을 넣지 않는다**: 평문 JSON 파일이다. 토큰·암호는 `@secret`(OS 키 저장소)을 쓴다.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::Session;

/// 저장소 하나의 크기 상한(직렬화한 JSON 바이트).
pub const MAX_BYTES: usize = 64 * 1024;
/// 키 개수 상한.
pub const MAX_KEYS: usize = 256;
/// 키 길이 상한(글자).
pub const MAX_KEY_CHARS: usize = 128;

/// 저장소 파일 이름(`<id>.json`): 영숫자·`-`·`_`·`.` 밖의 글자는 `_` 로(경로 구분자·드라이브 글자가 들어가지 않게).
pub fn file_name(id: &str) -> String {
    let stem: String = id.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') { c } else { '_' }).collect();
    let stem = stem.trim_matches('_');
    format!("{}.json", if stem.is_empty() { "plugin" } else { stem })
}

/// 저장소 파일 경로.
pub fn path_for(dir: &Path, id: &str) -> PathBuf {
    dir.join(file_name(id))
}

/// 저장소를 읽는다. 없거나 깨졌으면 빈 저장소(깨진 파일은 다음 저장 때 덮는다).
pub fn load(dir: &Path, id: &str) -> Map<String, Value> {
    std::fs::read(path_for(dir, id))
        .ok()
        .filter(|b| b.len() <= MAX_BYTES * 2)
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| match v {
            Value::Object(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default()
}

/// 저장소를 쓴다(임시 파일 → 이름 바꾸기). 비었으면 파일을 지운다.
pub fn save(dir: &Path, id: &str, map: &Map<String, Value>) -> Result<(), String> {
    let path = path_for(dir, id);
    if map.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(map).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// 저장소를 지운다(플러그인을 지울 때).
pub fn remove(dir: &Path, id: &str) {
    let _ = std::fs::remove_file(path_for(dir, id));
}

fn key_of(args: &Value) -> Result<String, String> {
    let key = args.get("key").and_then(Value::as_str).ok_or("storage: 'key' is required (a string)")?;
    if key.is_empty() || key.chars().count() > MAX_KEY_CHARS {
        return Err(format!("SC_E_INVALID: storage key must be 1..{MAX_KEY_CHARS} characters"));
    }
    Ok(key.to_string())
}

fn size_of(map: &Map<String, Value>) -> usize {
    serde_json::to_string(map).map(|s| s.len()).unwrap_or(usize::MAX)
}

/// `storage.get {key}` · `storage.set {key, value}` · `storage.delete {key}` · `storage.keys` · `storage.clear`.
pub(crate) fn invoke(s: &mut Session, name: &str, args: &Value) -> Result<Value, String> {
    let map = s.storage.get_or_insert_with(Map::new);
    match name {
        "storage.get" => {
            let key = key_of(args)?;
            Ok(match map.get(&key) {
                Some(v) => json!({ "found": true, "value": v }),
                None => json!({ "found": false, "value": Value::Null }),
            })
        }
        "storage.keys" => Ok(json!({ "keys": map.keys().cloned().collect::<Vec<_>>(), "size": size_of(map) })),
        "storage.set" => {
            let key = key_of(args)?;
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            if !map.contains_key(&key) && map.len() >= MAX_KEYS {
                return Err(format!("SC_E_LIMIT: a plugin can keep at most {MAX_KEYS} keys"));
            }
            let mut next = map.clone();
            next.insert(key, value);
            let size = size_of(&next);
            if size > MAX_BYTES {
                return Err(format!("SC_E_LIMIT: plugin storage is limited to {} KB (would be {size} bytes)", MAX_BYTES / 1024));
            }
            *map = next;
            s.storage_changed = true;
            Ok(json!({ "size": size }))
        }
        "storage.delete" => {
            let key = key_of(args)?;
            let deleted = map.remove(&key).is_some();
            s.storage_changed |= deleted;
            Ok(json!({ "deleted": deleted }))
        }
        "storage.clear" => {
            let had = !map.is_empty();
            map.clear();
            s.storage_changed |= had;
            Ok(json!({ "cleared": had }))
        }
        _ => Err(format!("SC_E_UNSUPPORTED: '{name}'")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manifest;

    fn m() -> Manifest {
        Manifest::parse(r#"{ "id": "store-test", "permissions": [] }"#).unwrap()
    }

    #[test]
    fn set_get_delete_and_limits() {
        let mut s = Session::default();
        let m = m();
        assert_eq!(s.invoke(&m, "storage.get", &json!({ "key": "goal" })).unwrap()["found"], json!(false));
        s.invoke(&m, "storage.set", &json!({ "key": "goal", "value": { "chars": 2000 } })).unwrap();
        assert!(s.storage_changed);
        assert_eq!(s.invoke(&m, "storage.get", &json!({ "key": "goal" })).unwrap()["value"]["chars"], json!(2000));
        assert_eq!(s.invoke(&m, "storage.keys", &json!({})).unwrap()["keys"], json!(["goal"]));
        // 크기 상한: 넘는 set 은 오류이고 사본은 그대로
        let big = "가".repeat(MAX_BYTES);
        assert!(s.invoke(&m, "storage.set", &json!({ "key": "big", "value": big })).unwrap_err().starts_with("SC_E_LIMIT"));
        assert_eq!(s.storage.as_ref().unwrap().len(), 1);
        // 키 길이·빈 키
        assert!(s.invoke(&m, "storage.set", &json!({ "key": "", "value": 1 })).is_err());
        assert!(s.invoke(&m, "storage.set", &json!({ "key": "k".repeat(MAX_KEY_CHARS + 1), "value": 1 })).is_err());
        // 키 개수 상한
        for i in 1..MAX_KEYS {
            s.invoke(&m, "storage.set", &json!({ "key": format!("k{i}"), "value": i })).unwrap();
        }
        assert!(s.invoke(&m, "storage.set", &json!({ "key": "one-more", "value": 1 })).unwrap_err().contains("keys"));
        // 있는 키는 바꿀 수 있다
        s.invoke(&m, "storage.set", &json!({ "key": "k1", "value": "x" })).unwrap();
        assert_eq!(s.invoke(&m, "storage.delete", &json!({ "key": "k1" })).unwrap()["deleted"], json!(true));
        assert_eq!(s.invoke(&m, "storage.clear", &json!({})).unwrap()["cleared"], json!(true));
        assert!(s.storage.as_ref().unwrap().is_empty());
    }

    #[test]
    fn files_round_trip_and_names_are_safe() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(file_name("../evil\\x:y"), "evil_x_y.json");
        assert_eq!(file_name("word-goal"), "word-goal.json");
        let mut map = Map::new();
        map.insert("goal".into(), json!(1500));
        save(dir.path(), "word-goal", &map).unwrap();
        assert_eq!(load(dir.path(), "word-goal"), map);
        // 깨진 파일 = 빈 저장소
        std::fs::write(path_for(dir.path(), "broken"), "{not json").unwrap();
        assert!(load(dir.path(), "broken").is_empty());
        // 비우면 파일이 지워진다
        save(dir.path(), "word-goal", &Map::new()).unwrap();
        assert!(!path_for(dir.path(), "word-goal").exists());
    }
}

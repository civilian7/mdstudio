//! 실제 Everything 과 주고받기(이 PC 에 Everything 이 돌고 색인이 올라와 있을 때만, 아니면 SKIP).
#![cfg(windows)]

use std::time::Duration;

use lumi_everything::{Client, Query, Sort, Status, quote};

fn ready() -> Option<Client> {
    let c = Client::new().with_timeout(Duration::from_secs(10));
    match c.status() {
        Status::Ready(v) => {
            eprintln!("Everything {v}");
            Some(c)
        }
        s => {
            eprintln!("SKIP: Everything 상태 {s:?}");
            None
        }
    }
}

#[test]
fn real_everything_finds_a_fresh_file_under_a_folder() {
    let Some(c) = ready() else { return };
    let v = c.version().unwrap();
    assert!(v.supports_query2(), "{v}");
    // 이 크레이트의 원본 파일은 색인에 있어야 한다(NTFS 색인 기본값)
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let dir = dunce_like(&dir);
    if !c.is_drive_indexed(dir.to_string_lossy().chars().next().unwrap()).unwrap_or(false) {
        eprintln!("SKIP: 드라이브가 색인에 없음");
        return;
    }
    let text = format!("{} {}", quote(&format!("{}\\", dir.display())).unwrap(), quote("ipc.rs").unwrap());
    let q = Query { text, sort: Sort::PathAsc, max_results: Some(20), ..Query::default() };
    let r = c.search(&q, &|| false).unwrap();
    eprintln!("{} 개: {:?}", r.total, r.items.iter().map(|i| &i.path).collect::<Vec<_>>());
    let hit = r.items.iter().find(|i| i.name == "ipc.rs").expect("ipc.rs 결과");
    assert_eq!(hit.path, dir.join("ipc.rs"));
    assert!(!hit.is_folder);
    assert!(hit.size.unwrap_or(0) > 1000);
    assert!(hit.modified.is_some());

    // parent: + wfn: 문법(필터가 루트가 색인에 있는지 볼 때 쓰는 꼴)
    let parent = dir.parent().unwrap();
    let text = format!("parent:{} wfn:{}", quote(&parent.display().to_string()).unwrap(), quote("src").unwrap());
    let r = c.search(&Query { text, max_results: Some(4), ..Query::default() }, &|| false).unwrap();
    assert!(r.items.iter().any(|i| i.is_folder && i.path == dir), "{:?}", r.items);
}

/// 돌고 있는 Everything 의 설정 파일을 찾아 읽는다(내용 찾기 후보 좁히기가 제외 규칙을 알아채는 길, docs/44).
#[test]
fn real_everything_settings_are_found() {
    let Some(c) = ready() else { return };
    let s = c.settings().expect("돌고 있는 Everything 의 설정 파일(Everything.ini)을 찾아 읽음");
    eprintln!("NTFS 볼륨 {:?}, 제외 폴더 {:?}, 숨김 {} 시스템 {}", s.ntfs_volumes, s.exclude_folders, s.exclude_hidden, s.exclude_system);
    assert!(!s.ntfs_volumes.is_empty());
}

fn dunce_like(p: &std::path::Path) -> std::path::PathBuf {
    let s = std::fs::canonicalize(p).unwrap().to_string_lossy().into_owned();
    std::path::PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s))
}

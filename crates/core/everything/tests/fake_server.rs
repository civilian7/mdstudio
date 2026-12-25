//! 가짜 Everything 알림 창(`lumi_everything::fake`)과 WM_COPYDATA 왕복. 실제 Everything 이 없어도 돈다.
#![cfg(windows)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use lumi_everything::fake::{Behavior, Config, FakeEverything};
use lumi_everything::ipc::{self, RawItem};
use lumi_everything::{Client, Error, Query, Sort, Status};

fn two_items(text: &str) -> Vec<RawItem> {
    (0..2)
        .map(|i| RawItem {
            flags: if i == 1 { ipc::EVERYTHING_IPC_FOLDER } else { 0 },
            name: Some(format!("{text}{i}")),
            path: Some("C:\\가짜".into()),
            size: Some(if i == 1 { -1 } else { 100 }),
            date_modified: Some(116_444_736_000_000_000),
            attributes: Some(0x20),
            ..RawItem::default()
        })
        .collect()
}

fn with(behavior: Behavior, db_loaded: bool) -> FakeEverything {
    FakeEverything::start(Config { behavior, db_loaded, indexed_drives: vec![2] })
}

#[test]
fn round_trip_with_fake_server() {
    let server = FakeEverything::start(Config { indexed_drives: vec![2], ..Config::reply(|_, t| two_items(t)) });
    let c = server.client();
    assert_eq!(c.version().unwrap().to_string(), "1.4.1.1032");
    assert!(matches!(c.status(), Status::Ready(_)));
    assert_eq!(c.is_drive_indexed('c'), Some(true));
    assert_eq!(c.is_drive_indexed('D'), Some(false));
    let q = Query { text: "한글".into(), match_case: true, sort: Sort::PathAsc, offset: 1, max_results: Some(10), ..Query::default() };
    let r = c.search(&q, &|| false).unwrap();
    assert_eq!((r.total, r.offset, r.items.len()), (2, 1, 1));
    assert_eq!(r.items[0].name, "한글1");
    assert!(r.items[0].is_folder);
    assert_eq!(r.items[0].size, None);
    let r = c.search(&Query { offset: 0, ..q.clone() }, &|| false).unwrap();
    assert_eq!(r.items[0].path, std::path::PathBuf::from("C:\\가짜\\한글0"));
    assert_eq!(r.items[0].size, Some(100));
    let seen = server.seen();
    let (head, text) = &seen[0];
    assert_eq!(text, "한글");
    assert_eq!(head.search_flags, ipc::EVERYTHING_IPC_MATCHCASE);
    assert_eq!((head.offset, head.max_results, head.sort_type), (1, 10, 3));
}

#[test]
fn loading_rejected_silent_garbage_and_cancel() {
    let loading = with(Behavior::Reply(std::sync::Arc::new(|_, t| two_items(t))), false);
    assert!(matches!(loading.client().status(), Status::Loading(_)));

    let reject = with(Behavior::Reject, true);
    assert_eq!(reject.client().search(&Query::default(), &|| false), Err(Error::Rejected));

    let garbage = with(Behavior::Garbage, true);
    assert!(matches!(garbage.client().search(&Query::default(), &|| false), Err(Error::BadReply(_))));

    let silent = with(Behavior::Silent, true);
    let t = Instant::now();
    assert_eq!(silent.client().with_timeout(Duration::from_millis(300)).search(&Query::default(), &|| false), Err(Error::Timeout));
    assert!(t.elapsed() < Duration::from_secs(2));
    let flag = AtomicBool::new(false);
    let t = Instant::now();
    let r = std::thread::scope(|s| {
        s.spawn(|| {
            std::thread::sleep(Duration::from_millis(100));
            flag.store(true, Ordering::SeqCst);
        });
        silent.client().search(&Query::default(), &|| flag.load(Ordering::SeqCst))
    });
    assert_eq!(r, Err(Error::Cancelled));
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
}

#[test]
fn not_running_and_parallel_queries_do_not_mix() {
    let none = Client::with_window_classes(vec!["LumiNoSuchClass".into()]);
    assert_eq!(none.status(), Status::NotRunning);
    assert_eq!(none.search(&Query::default(), &|| false), Err(Error::NotRunning));

    let server = FakeEverything::start(Config::reply(|_, t| two_items(t)));
    let c = server.client();
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let c = c.clone();
                s.spawn(move || {
                    for k in 0..5 {
                        let text = format!("q{i}_{k}_");
                        let r = c.search(&Query { text: text.clone(), ..Query::default() }, &|| false).unwrap();
                        assert_eq!(r.items[0].name, format!("{text}0"));
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().unwrap();
        }
    });
}

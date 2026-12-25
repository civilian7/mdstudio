//! 북마크를 세션 사이에 남긴다(원본 보강, 규칙은 `md_studio_structure::bookmarks`). 데이터 폴더 `bookmarks.json`.
//!
//! - 탭 영역을 지켜보다 경로가 있는 탭의 주 편집기를 처음 보면: 그 편집기에 북마크가 없을 때만 저장된 것을 건다(줄 수를 넘는 것은 버림).
//! - 그 뒤 편집기가 바뀌면(북마크 토글·줄이 밀림) 경로별로 견주어 달라졌을 때만 2초 뒤 한 번에 쓴다(쓰기는 원자적이고 **배경
//!   스레드**에서 — docs/94 속도 11: 북마크가 있는 문서에서 줄을 넣고 빼는 동안 2초마다 UI 스레드가 fsync 를 기다렸다).
//! - 끝낼 때는 종료 가드가 [`flush_now`] 로 한 번 **동기로** 쓴다(2026-11-15 검토 6 — 전에는 북마크를 고치고 2초 안에 끝내면, 또는
//!   배경 쓰기가 끝나기 전에 프로세스가 끝나면 그 변경이 사라졌다. 세션의 `save_session_now` 와 같은 자리).
//! - 이름 없는 문서는 다루지 않는다. 쓰기 실패는 로그만(편집을 막지 않는다).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::base::input::LineBookmark;
use gpui_kit::component::input::{EditorState, RopeExt as _};
use gpui_kit::*;
use md_studio_structure::bookmarks::{FILE_NAME, Marks, Store};

use crate::area::AreaHandle;

#[derive(Default)]
struct State {
    store: Store,
    loaded: bool,
    seen: HashSet<EntityId>,
    subs: Vec<Subscription>,
    /// 편집기 → 경로(지켜볼 때 정함; 다른 이름으로 저장하면 다시 본다).
    paths: HashMap<EntityId, String>,
    pending: bool,
    /// 이 실행에서 북마크가 바뀐 적이 있다 — 끝낼 때 한 번 맞춰 쓴다.
    touched: bool,
}
impl Global for State {}

fn file() -> Option<PathBuf> {
    crate::data_dir().map(|d| d.join(FILE_NAME))
}

fn marks_of(editor: &Entity<EditorState>, cx: &App) -> Marks {
    editor.read(cx).bookmarks().iter().map(|b| (b.line, b.number)).collect()
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.observe_global::<AreaHandle>(|cx| {
        if let Some(area) = AreaHandle::get(cx) {
            attach_all(&area, cx);
            cx.observe(&area, |area, cx| attach_all(&area, cx)).detach();
        }
    })
    .detach();
}

fn attach_all(area: &Entity<crate::area::DocArea>, cx: &mut App) {
    if !cx.default_global::<State>().loaded {
        let store = file().and_then(|p| std::fs::read_to_string(p).ok()).map(|s| Store::parse(&s)).unwrap_or_default();
        let st = cx.default_global::<State>();
        st.store = store;
        st.loaded = true;
    }
    let tabs: Vec<_> = area.read(cx).tabs().to_vec();
    for tab in tabs {
        let (editor, path) = {
            let t = tab.read(cx);
            (t.primary_editor().clone(), t.path().map(|p| p.to_string_lossy().into_owned()))
        };
        let id = editor.entity_id();
        let Some(path) = path else { continue };
        let st = cx.default_global::<State>();
        let known = st.paths.get(&id).cloned();
        if known.as_deref() == Some(path.as_str()) {
            continue;
        }
        st.paths.insert(id, path.clone());
        if known.is_none() {
            // 처음 본 편집기: 저장된 북마크 걸기
            let lines = editor.read(cx).text().lines_len();
            let saved = cx.global::<State>().store.get(&path, lines);
            if !saved.is_empty() && editor.read(cx).bookmarks().is_empty() {
                let items = saved.into_iter().map(|(line, number)| LineBookmark { line, number }).collect();
                editor.update(cx, |e, cx| e.set_bookmarks(items, cx));
            }
        }
        if cx.global_mut::<State>().seen.insert(id) {
            let sub = cx.observe(&editor, |editor, cx| changed(&editor, cx));
            cx.global_mut::<State>().subs.push(sub);
        }
    }
}

fn changed(editor: &Entity<EditorState>, cx: &mut App) {
    let Some(path) = cx.global::<State>().paths.get(&editor.entity_id()).cloned() else { return };
    let marks = marks_of(editor, cx);
    let st = cx.global_mut::<State>();
    if !st.store.set(&path, marks) {
        return;
    }
    st.touched = true;
    if st.pending {
        return;
    }
    st.pending = true;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(Duration::from_secs(2)).await;
        let _ = cx.update(|cx| {
            let st = cx.global_mut::<State>();
            st.pending = false;
            let json = st.store.to_json();
            if let Some(p) = file() {
                // 쓰기는 배경에서. 늦게 끝난 옛 쓰기가 새 것을 덮지 않게 차례 번호를 매긴다(`area::ordered_write`)
                let seq = crate::area::ordered_write::next();
                cx.background_spawn(async move { write_store(&p, &json, seq) }).detach();
            }
        });
    })
    .detach();
}

/// 끝낼 때: 이 실행에서 바뀐 북마크를 지금 **동기로** 쓴다(프로세스가 곧 끝난다 — 2초 뒤의 주기 쓰기·아직 도는 배경 쓰기를 기다릴
/// 수 없다). 차례 번호가 가장 새 것이라, 뒤늦게 끝나는 배경 쓰기가 이것을 덮지 않는다. 바뀐 적이 없으면 아무것도 하지 않는다.
pub(crate) fn flush_now(cx: &App) {
    let Some(st) = cx.try_global::<State>().filter(|st| st.loaded && st.touched) else { return };
    if let Some(p) = file() {
        write_store(&p, &st.store.to_json(), crate::area::ordered_write::next());
    }
}

/// 북마크 파일을 쓴다(어느 스레드에서나). 더 새 것이 이미 쓰였으면 건너뛴다.
fn write_store(path: &std::path::Path, json: &str, seq: u64) {
    let write = || {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        lumi_atomic::atomic_write(path, json.as_bytes())
    };
    if let Err(e) = crate::area::ordered_write::run(path, seq, write) {
        log::warn!("bookmarks.json 쓰기 실패: {e}");
    }
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    /// 배경 쓰기: 폴더가 없으면 만들고, 늦게 온 옛 쓰기는 새 것을 덮지 않는다.
    #[test]
    fn store_write_creates_folder_and_keeps_the_newest() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("깊은").join(FILE_NAME);
        let (old, new) = (crate::area::ordered_write::next(), crate::area::ordered_write::next());
        write_store(&p, "{\"new\":1}", new);
        write_store(&p, "{\"old\":1}", old);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "{\"new\":1}");
    }
}

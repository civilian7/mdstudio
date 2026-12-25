//! 배치 저장·복원(설정 폴더 `layout.json`, docs/34 4.4).
//!
//! - 형식: `{"format":"lumi-shell-layout","version":1,"locked":false,"dock":DockAreaState}`. 포크 `DockAreaState`의
//!   패널 정보가 JSON `null`을 담아 TOML(`config.toml`)에 못 넣어서 따로 둔다. 원자적으로 쓴다(`lumi-atomic`).
//! - 저장: 배치가 바뀔 때마다 600 ms 디바운스(셸 설정 저장과 같은 값) + 종료 때. 같은 글이면 쓰지 않는다.
//! - 복원: 판·형식이 맞고 패널 이름이 겹치지 않고 문서 영역이 가운데에 하나 있으면 그대로. 기본 배치에 있는데
//!   파일에 없는 패널(새 기능)은 기본 자리로 더한다(병합). 파일에 있는데 이 빌드가 모르는 패널은 보이지 않는 자리
//!   지킴이로 다음 저장까지 들고 간다. 깨진 파일·옛 판은 기본 배치 + 경고 로그.
//! - 이주: `layout.json`이 없으면 옛 설정 `[layout]`(보임·크기·고른 탭·닫은 탭)으로 기본 배치를 짓는다. 옛 절은
//!   읽기만 한다(도킹 뒤에는 고치지 않는다, `toolbar`만 계속 쓴다).

use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::base::dock::{DockAreaState, PanelState};
use gpui_kit::{App, Context, Window};
use serde::{Deserialize, Serialize};

use super::host::{DockHost, LAYOUT_VERSION};
use crate::layout::LayoutPrefs;
use crate::workbench::Workbench;

/// 배치 파일 이름(설정 폴더, `config.toml` 옆).
pub const LAYOUT_FILE: &str = "layout.json";
const FORMAT: &str = "lumi-shell-layout";
const FILE_VERSION: u32 = 1;
const DEBOUNCE: Duration = Duration::from_millis(600);

#[derive(Serialize, Deserialize)]
struct LayoutFile {
    format: String,
    version: u32,
    #[serde(default)]
    locked: bool,
    dock: DockAreaState,
}

/// 배치 파일 경로. 설정이 메모리로만 돌면 `None`(저장하지 않는다).
pub fn layout_path(cx: &App) -> Option<PathBuf> {
    crate::prefs::prefs_path(cx).and_then(|p| p.parent().map(|d| d.join(LAYOUT_FILE)))
}

/// 읽기 실패 까닭(로그용).
#[derive(Debug, PartialEq)]
pub(crate) enum LoadError {
    Parse(String),
    Format,
    Version,
    Invalid(&'static str),
}

/// 파일 글 → 배치(검사까지). 순수 함수라 시험한다.
pub(crate) fn parse(text: &str) -> Result<(DockAreaState, bool), LoadError> {
    let file: LayoutFile = serde_json::from_str(text).map_err(|e| LoadError::Parse(e.to_string()))?;
    if file.format != FORMAT {
        return Err(LoadError::Format);
    }
    if file.version != FILE_VERSION || file.dock.version != Some(LAYOUT_VERSION) {
        return Err(LoadError::Version);
    }
    validate(&file.dock)?;
    Ok((file.dock, file.locked))
}

fn names<'a>(state: &'a PanelState, out: &mut Vec<&'a str>) {
    if state.children.is_empty() {
        if !state.panel_name.is_empty() {
            out.push(&state.panel_name);
        }
    } else {
        for c in &state.children {
            names(c, out);
        }
    }
}

/// 같은 패널이 두 곳에 있으면(같은 엔터티가 두 그룹에) 안 되고, 문서 영역은 가운데에 하나만 있어야 한다.
fn validate(state: &DockAreaState) -> Result<(), LoadError> {
    let mut center = Vec::new();
    names(&state.center, &mut center);
    let mut all = center.clone();
    for d in [&state.left_dock, &state.right_dock, &state.bottom_dock].into_iter().flatten() {
        names(d.panel(), &mut all);
    }
    if center.iter().filter(|n| **n == super::DOCUMENTS).count() != 1 {
        return Err(LoadError::Invalid("문서 영역이 가운데에 하나가 아님"));
    }
    let mut seen = std::collections::HashSet::new();
    if !all.iter().all(|n| seen.insert(*n)) {
        return Err(LoadError::Invalid("같은 패널이 두 곳에"));
    }
    Ok(())
}

/// 지금 배치 → 파일 글.
fn render(host: &DockHost, cx: &App) -> String {
    let area = host.area.read(cx);
    let file = LayoutFile { format: FORMAT.into(), version: FILE_VERSION, locked: area.is_locked(), dock: area.dump(cx) };
    serde_json::to_string_pretty(&file).unwrap_or_default()
}

/// 시작 때: `layout.json`이 있으면 복원(+ 병합), 없으면 옛 설정 `[layout]`에서 이주, 깨졌으면 기본 배치.
pub(crate) fn restore_or_default(host: &mut DockHost, window: &mut Window, cx: &mut Context<Workbench>) {
    let path = layout_path(cx);
    let text = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok());
    let Some(text) = text else {
        // 이주(또는 처음 실행): 옛 `[layout]` 값을 따른다. 셸 기본과 같으면(값이 없거나 손대지 않음) 앱 기본(`set_layout_default`).
        let old = crate::prefs::shell_prefs(cx).layout.clone();
        let start = if old.same_placement(&LayoutPrefs::default()) { crate::layout_default(cx, f32::from(window.viewport_size().width)) } else { old };
        host.apply_defaults(&start, window, cx);
        return;
    };
    match parse(&text) {
        Ok((state, locked)) => {
            let loaded = host.area.update(cx, |area, cx| area.load(state, window, cx));
            if let Err(e) = loaded {
                log::warn!("배치 파일을 읽지 못해 기본 배치로 시작: {e}");
                host.apply_defaults(&crate::layout_default(cx, f32::from(window.viewport_size().width)), window, cx);
                return;
            }
            host.merge_missing(window, cx);
            if locked {
                host.area.update(cx, |area, cx| area.set_locked(true, window, cx));
            }
            *host.last_saved.borrow_mut() = Some(text);
            host.after_change(window, cx);
        }
        Err(e) => {
            log::warn!("배치 파일({}) 형식이 맞지 않아 기본 배치로 시작: {e:?}", path.map(|p| p.display().to_string()).unwrap_or_default());
            host.apply_defaults(&crate::layout_default(cx, f32::from(window.viewport_size().width)), window, cx);
        }
    }
}

/// 저장 예약(600 ms 디바운스). 설정이 메모리로만 돌면 아무것도 하지 않는다.
pub(crate) fn schedule_save(host: &DockHost, cx: &mut Context<Workbench>) {
    if host.save_scheduled.get() || layout_path(cx).is_none() {
        return;
    }
    host.save_scheduled.set(true);
    cx.spawn(async move |wb, cx| {
        cx.background_executor().timer(DEBOUNCE).await;
        let _ = wb.update(cx, |wb, cx| {
            wb.dock.save_scheduled.set(false);
            save_now(&wb.dock, cx);
        });
    })
    .detach();
}

/// 지금 저장한다(바뀐 것이 있을 때만). 원자적 쓰기.
pub(crate) fn save_now(host: &DockHost, cx: &App) {
    let Some(path) = layout_path(cx) else { return };
    let text = render(host, cx);
    if host.last_saved.borrow().as_deref() == Some(text.as_str()) {
        return;
    }
    let opts = lumi_atomic::WriteOptions::default().with_new_file_permissions(lumi_atomic::NewFilePermissions::Private);
    match opts.atomic_write(&path, text.as_bytes()) {
        Ok(()) => *host.last_saved.borrow_mut() = Some(text),
        Err(e) => log::warn!("배치 저장 실패({}): {e}", path.display()),
    }
}

/// 종료 때(셸 `flush_prefs`).
pub(crate) fn flush(cx: &mut App) {
    let wb = cx.try_global::<crate::ShellRuntime>().and_then(|r| r.main.as_ref()).and_then(|(_, wb)| wb.upgrade());
    if let Some(wb) = wb {
        save_now(&wb.read(cx).dock, cx);
    }
}

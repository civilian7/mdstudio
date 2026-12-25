//! 고른 글을 새 문서로 떼어 내기(원본 `TMdDocumentService.ExtractSelectionToNote` + `LumiMD.NoteCompose`).
//!
//! 원본 규칙:
//! - 새 문서는 지금 문서가 든 폴더(새 문서면 탐색기 첫 폴더)에 `이름.md` 로 만든다. 폴더가 없으면 하지 않는다.
//! - 이름은 고른 글의 첫 제목(없으면 첫 줄)에서 뽑아 묻는다. 쓸 수 없거나 **같은 이름이 있으면 까닭을 보이고 다시 묻는다**(덮어쓰지 않는다).
//!   `.md` 까지 친 경우 `회의.md.md` 를 만들지 않는다.
//! - 묻는 사이 탭이 닫혔거나 고른 글이 바뀌었으면 옮기지 않는다.
//! - 고른 글은 `[[이름]]` 위키링크로 바뀐다. 줄 끝까지 골랐으면 링크 뒤에도 줄바꿈을 남긴다.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::actions::menus;
use lumi_shell::{ActionRegistry, ActionSpec, RegistryError};
use md_studio_document::Document;
use md_studio_files::{compose, names};

use crate::area::AreaHandle;
use crate::prefs::Prefs;

gpui_kit::actions!(md_compose, [ExtractToNote]);

/// 고른 글(바이트 범위·글).
fn selection(cx: &App) -> Option<(Entity<crate::tab::MdTab>, std::ops::Range<usize>, String)> {
    let tab = AreaHandle::get(cx)?.read(cx).active_tab()?;
    let editor = tab.read(cx).editor().read(cx);
    let r = editor.selected_range();
    let v = editor.value();
    (r.start < r.end && r.end <= v.len()).then(|| (tab.clone(), r.clone(), v[r].to_string()))
}

/// 이름으로 줄기(확장자 앞)를 만든다.
pub(crate) fn stem_of(name: &str) -> String {
    let stem = names::safe_file_stem(name);
    match Path::new(&stem).extension().and_then(|e| e.to_str()) {
        Some(e) if e.eq_ignore_ascii_case("md") => names::safe_file_stem(&stem[..stem.len() - 3]),
        _ => stem,
    }
}

/// 고른 글을 대신할 링크(줄 끝까지 골랐으면 줄바꿈도).
pub(crate) fn link_for(stem: &str, selected: &str) -> String {
    let mut link = compose::wiki_link(stem);
    if selected.ends_with('\n') {
        link.push('\n');
    }
    link
}

fn extract(window: &mut Window, cx: &mut App) {
    let Some((tab, range, selected)) = selection(cx) else {
        window.push_notification(Notification::info(t!("compose.need_selection")), cx);
        return;
    };
    let folder: Option<PathBuf> = tab
        .read(cx)
        .path()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| crate::explorer::state(cx).0.first().map(PathBuf::from));
    let Some(folder) = folder else {
        window.push_notification(Notification::warning(t!("compose.need_folder")), cx);
        return;
    };
    let mut initial = compose::extract_title(&selected);
    if initial.is_empty() {
        initial = t!("compose.default_name");
    }
    let weak = tab.downgrade();
    crate::name_dialog::open(
        || t!("compose.title").into(),
        initial,
        false,
        Rc::new(move |name, window, cx| {
            let stem = stem_of(&name);
            if stem.is_empty() {
                return Err(t!("compose.bad_name"));
            }
            let target = folder.join(format!("{stem}.md"));
            let open_elsewhere = AreaHandle::get(cx).is_some_and(|a| a.read(cx).tab_entities().iter().any(|t| t.read(cx).path() == Some(target.as_path())));
            if target.exists() || open_elsewhere {
                return Err(t!("compose.exists", path = target.display().to_string()));
            }
            // 묻는 사이 탭이 닫혔거나 고른 글이 바뀌었으면 옮기지 않는다
            let Some(tab) = weak.upgrade() else { return Err(t!("compose.changed")) };
            let still = {
                let e = tab.read(cx).editor().read(cx);
                let v = e.value();
                e.selected_range() == range && v.get(range.clone()) == Some(selected.as_str())
            };
            if !still {
                return Err(t!("compose.changed"));
            }
            let opts = lumi_shell::app_prefs::<Prefs>(cx).map(|p| p.document.options()).unwrap_or_default();
            let mut doc = Document::new();
            doc.set_text(md_studio_document::normalize_to_lf(&selected));
            doc.save_as(&target, &opts).map_err(|e| t!("explorer.error.io", name = target.display().to_string(), message = e.to_string()))?;
            let link = link_for(&stem, &selected);
            let editor = tab.read(cx).editor().clone();
            let r = range.clone();
            editor.update(cx, |e, cx| crate::tab_flags::guarded_edits(e, vec![(r, link)], window, cx));
            window.push_notification(Notification::success(t!("compose.done", name = stem)), cx);
            Ok(())
        }),
        window,
        cx,
    );
}

pub(crate) fn register(reg: &mut ActionRegistry) -> Result<(), RegistryError> {
    reg.register(ActionSpec::new("edit.extract_note", ExtractToNote).menu(menus::EDIT, 930).enabled_when(crate::menu_ctx::write_selection))?;
    Ok(())
}

pub(crate) fn register_handlers(cx: &mut App) {
    cx.on_action(|_: &ExtractToNote, cx| crate::with_window(cx, extract));
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn stem_drops_md_extension_and_link_keeps_newline() {
        assert_eq!(stem_of("회의.md"), "회의");
        assert_eq!(stem_of("회의.MD"), "회의");
        assert_eq!(stem_of("a/b"), "a b");
        assert_eq!(link_for("회의", "본문\n"), "[[회의]]\n");
        assert_eq!(link_for("회의", "본문"), "[[회의]]");
    }
}

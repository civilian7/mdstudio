//! 목차 패널의 문맥 메뉴(줄 메뉴·빈 자리 메뉴)와 그 동작.
//! `outline.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

impl OutlinePanel {
    // ── 문맥 메뉴 ───────────────────────────────────────────────────────

    /// `i`번째 줄의 문맥 메뉴 대상(무엇을 할 수 있는지 지금 계산해 둔다 — 메뉴 판정은 이 사본만 읽는다).
    pub(super) fn menu_target(&mut self, i: usize, cx: &mut Context<Self>) -> crate::outline_menu::Target {
        use crate::outline_menu::{Kind, Target};
        self.sync_visible(cx);
        let r = &self.rows[i];
        let kind = match r.kind {
            RowKind::Heading(_) => Kind::Heading,
            RowKind::Figure => Kind::Figure,
            RowKind::Table => Kind::Table,
            RowKind::Group(_) => Kind::Group,
            RowKind::Link => Kind::Link,
        };
        let folds = self.active_tab(cx).map(|t| t.read(cx).files.outline_folds.clone()).unwrap_or_default();
        let kid = self.kids.get(i).copied().unwrap_or(false);
        let folded = kid && self.keys.get(i).cloned().flatten().is_some_and(|k| folds.contains(&k));
        let below = md_studio_structure::outline_ops::descendants(&self.rows, i);
        let below_kids: Vec<usize> = below.filter(|&j| self.kids.get(j).copied().unwrap_or(false)).collect();
        let below_folded = below_kids.iter().filter(|&&j| self.keys.get(j).cloned().flatten().is_some_and(|k| folds.contains(&k))).count();
        let (can_promote, can_demote) = match r.kind {
            RowKind::Heading(_) => {
                let text = crate::editor_ops::text(cx).unwrap_or_default();
                let lines: Vec<&str> = text.split('\n').collect();
                let targets = md_studio_structure::outline_ops::section_heading_lines(&self.rows, i);
                (
                    md_studio_structure::outline_ops::shift_levels(&lines, &targets, -1).is_some(),
                    md_studio_structure::outline_ops::shift_levels(&lines, &targets, 1).is_some(),
                )
            }
            _ => (false, false),
        };
        let image = (r.kind == RowKind::Figure).then(|| self.figure_url(i, cx)).flatten();
        Target {
            row: i,
            line: r.line,
            kind,
            rows_gen: self.rows_gen,
            can_fold: kid && !folded && !self.searching(),
            can_unfold: kid && folded && !self.searching(),
            can_fold_children: below_kids.len() > below_folded && !self.searching(),
            can_unfold_children: below_folded > 0 && !self.searching(),
            can_promote,
            can_demote,
            image,
        }
    }

    /// 그림 줄 `i`의 주소(같은 줄 몇 번째 그림인지로 원문에서 찾는다).
    pub(super) fn figure_url(&self, i: usize, cx: &App) -> Option<String> {
        let r = &self.rows[i];
        let nth = self.rows[..i].iter().filter(|o| o.kind == RowKind::Figure && o.line == r.line).count();
        let text = crate::editor_ops::text(cx)?;
        let line = text.split('\n').nth(r.line)?;
        md_studio_structure::outline::figure_targets(line).into_iter().nth(nth).filter(|u| !u.is_empty())
    }

    /// 메뉴 대상이 지금 줄과 맞는가(그 사이 글이 바뀌어 다시 훑었으면 아니다).
    pub(super) fn target_ok(&self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut App) -> bool {
        let ok = t.rows_gen == self.rows_gen && self.rows.get(t.row).is_some_and(|r| r.line == t.line) && self.is_fresh(cx);
        if !ok {
            window.push_notification(Notification::info(t!("outline.stale")), cx);
        }
        ok
    }

    /// 목차가 지금 편집기 글 판과 같은가(글을 고치는 명령은 늦은 목차로 하지 않는다).
    pub(super) fn is_fresh(&self, cx: &App) -> bool {
        crate::editor_ops::active_editor(cx).is_some_and(|e| self.shown == Some((e.entity_id(), e.read(cx).text_revision())))
    }

    pub(crate) fn menu_go(&mut self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(t.row);
        self.jump(t.line, window, cx);
    }

    /// 절 바이트 범위(지금 글).
    pub(super) fn section_range(&self, row: usize, text: &str) -> Option<std::ops::Range<usize>> {
        let count = text.split('\n').count();
        let (a, b) = md_studio_structure::outline_ops::section_lines(&self.rows, row, count)?;
        Some(line_offset(text, a)..line_offset(text, b))
    }

    pub(crate) fn menu_select_section(&mut self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut Context<Self>) {
        if !self.target_ok(t, window, cx) {
            return;
        }
        let (Some(text), Some(editor)) = (crate::editor_ops::text(cx), crate::editor_ops::active_editor(cx)) else { return };
        let Some(r) = self.section_range(t.row, &text) else { return };
        editor.update(cx, |e, cx| {
            e.set_selected_range(r, cx);
            e.focus(window, cx);
        });
    }

    pub(crate) fn menu_copy_section(&mut self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut Context<Self>) {
        if !self.target_ok(t, window, cx) {
            return;
        }
        let Some(text) = crate::editor_ops::text(cx) else { return };
        let Some(r) = self.section_range(t.row, &text) else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(text[r].to_string()));
    }

    pub(crate) fn menu_delete_section(&mut self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut Context<Self>) {
        if !self.target_ok(t, window, cx) {
            return;
        }
        let Some(text) = crate::editor_ops::text(cx) else { return };
        let Some(range) = self.section_range(t.row, &text) else { return };
        let title = self.rows[t.row].text.clone();
        let subs = md_studio_structure::outline_ops::section_heading_lines(&self.rows, t.row).len().saturating_sub(1);
        let lines = text[range.clone()].matches('\n').count().max(1);
        let rev = crate::editor_ops::active_editor(cx).map(|e| e.read(cx).text_revision());
        lumi_shell::confirm::open_destructive(
            "HelpEditor",
            window,
            cx,
            move |alert, _, _| alert.title(t!("outline.delete-title")).description(t!("outline.delete-desc", title = title.clone(), lines = lines as i64, n = subs as i64)),
            || t!("outline.delete-ok").into(),
            move |window, cx| {
                // 확인하는 사이 글이 바뀌었으면 하지 않는다
                if crate::editor_ops::active_editor(cx).map(|e| e.read(cx).text_revision()) != rev {
                    window.push_notification(Notification::info(t!("outline.stale")), cx);
                    return;
                }
                crate::editor_ops::replace_range(range.clone(), "", Some(0), window, cx);
            },
        );
    }

    /// 제목 단계 올리기(`delta` = -1)·내리기(+1): 이 제목과 하위 제목 모두, 실행 취소 한 번.
    pub(crate) fn menu_shift(&mut self, t: &crate::outline_menu::Target, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        if !self.target_ok(t, window, cx) {
            return;
        }
        let Some(text) = crate::editor_ops::text(cx) else { return };
        let lines: Vec<&str> = text.split('\n').collect();
        let targets = md_studio_structure::outline_ops::section_heading_lines(&self.rows, t.row);
        let Some(changed) = md_studio_structure::outline_ops::shift_levels(&lines, &targets, delta) else {
            window.push_notification(Notification::info(t!("outline.shift-blocked")), cx);
            return;
        };
        let (first, last) = (changed[0].0, changed[changed.len() - 1].0);
        let mut out: Vec<String> = lines[first..=last].iter().map(|l| l.to_string()).collect();
        for (line, new) in changed {
            out[line - first] = new;
        }
        let start = line_offset(&text, first);
        let end = line_offset(&text, last) + lines[last].len();
        crate::editor_ops::replace_range(start..end, &out.join("\n"), Some(0), window, cx);
    }

    /// 접기/펼치기(줄 하나).
    pub(crate) fn menu_fold(&mut self, t: &crate::outline_menu::Target, fold: bool, cx: &mut Context<Self>) {
        if t.rows_gen == self.rows_gen {
            self.selected = Some(t.row);
            self.set_folded(t.row, fold, cx);
        }
    }

    /// 하위 모두 접기/펼치기(이 줄 자신은 그대로).
    pub(crate) fn menu_fold_children(&mut self, t: &crate::outline_menu::Target, fold: bool, cx: &mut Context<Self>) {
        if t.rows_gen != self.rows_gen {
            return;
        }
        let below = md_studio_structure::outline_ops::descendants(&self.rows, t.row);
        let keys: Vec<String> = below.filter(|&j| self.kids.get(j).copied().unwrap_or(false)).filter_map(|j| self.keys.get(j).cloned().flatten()).collect();
        self.user_folded = None;
        self.update_folds(cx, move |_, _, _, folds| {
            let mut changed = false;
            for k in keys {
                changed |= if fold { folds.insert(k) } else { folds.remove(&k) };
            }
            changed
        });
    }

    /// 그림 열기: 웹 주소는 브라우저로, 로컬 파일은 문서 폴더 기준으로 찾아 OS 기본 앱으로 — 관문(`safe_open`)을 거친다:
    /// 문서 폴더·탐색기 뿌리 밖·UNC·장치 경로는 디스크도 보지 않고 거절, 실행 계열은 폴더에서 보이기만(docs/93 H1).
    pub(crate) fn menu_open_image(&mut self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut Context<Self>) {
        let Some(url) = t.image.clone() else { return };
        let low = url.to_ascii_lowercase();
        if low.starts_with("http://") || low.starts_with("https://") {
            // 관문: 따옴표·제어 문자·공백 든 주소는 OS 로 넘기지 않는다(docs/93 재점검 5)
            if !crate::safe_open::open_url(&url, cx) {
                window.push_notification(Notification::warning(t!("nav-link-blocked", url = url)), cx);
            }
            return;
        }
        let doc_dir = crate::editor_ops::path(cx).and_then(|p| p.parent().map(std::path::Path::to_path_buf));
        match md_studio_commands::spot::local_image_path(&url, doc_dir.as_deref()) {
            Some(p) => crate::safe_open::open_local(&p, doc_dir, window, cx),
            None => window.push_notification(Notification::warning(t!("outline.image-missing", path = url.clone())), cx),
        }
    }

    /// 표 편집: 그 표로 가서 편집 > 표 편집 명령(캐럿 표를 고친다).
    pub(crate) fn menu_edit_table(&mut self, t: &crate::outline_menu::Target, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = Some(t.row);
        self.jump(t.line, window, cx);
        cx.defer(|cx| {
            let _ = lumi_shell::dispatch(cx, "table.edit");
        });
    }
}

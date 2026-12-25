//! 찾기 결과 목록의 열과 행(공용 목록 lumi-report-list 의 대리자).
//! `find_panel.rs` 에서 떼어 냈다(2026-11-11 구조 정리).

use super::*;

/// 결과 목록 열: 이름 찾기 = 이름 | 폴더, 내용·문서 찾기 = 줄 | 내용(파일은 묶음 머리 행).
pub(super) fn columns_for(kind: Kind) -> Vec<Column> {
    match kind {
        Kind::Names => vec![
            Column::new("name", t!("findx.col-name")).fraction(2.0).min_width(120.0),
            Column::new("folder", t!("findx.col-folder")).fraction(3.0).min_width(120.0),
        ],
        _ => vec![
            Column::new("line", t!("findx.col-line")).fixed(56.0).right(),
            Column::new("text", t!("findx.col-text")).fraction(1.0).min_width(160.0),
        ],
    }
}

/// 찾기 창이 결과 목록에 행을 알려 준다(결과를 복사하지 않고 그릴 때 묻는다).
pub(super) struct FindRows(pub(super) WeakEntity<FindPanel>);

impl FindRows {
    fn with<R>(&self, cx: &App, f: impl FnOnce(&FindPanel) -> R) -> Option<R> {
        Some(f(self.0.upgrade()?.read(cx)))
    }
}

impl ReportDelegate for FindRows {
    fn row_count(&self, cx: &App) -> usize {
        self.with(cx, |p| p.rows.len()).unwrap_or(0)
    }
    fn row_key(&self, row: usize, cx: &App) -> RowKey {
        self.with(cx, |p| match p.rows.get(row) {
            Some(Row::File(g)) => format!("g{g}").into(),
            Some(Row::Line(g, l)) => format!("g{g}:{l}").into(),
            None => RowKey::default(),
        })
        .unwrap_or_default()
    }
    fn has_groups(&self, _: &App) -> bool {
        true
    }
    fn row_kind(&self, row: usize, cx: &App) -> RowKind {
        self.with(cx, |p| match p.rows.get(row) {
            Some(Row::File(g)) if p.groups[*g].name.is_none() => RowKind::Group { collapsed: p.groups[*g].collapsed },
            _ => RowKind::Item,
        })
        .unwrap_or(RowKind::Item)
    }
    fn group_cell(&self, row: usize, cx: &App) -> Cell {
        self.with(cx, |p| {
            let Some(Row::File(g)) = p.rows.get(row) else { return Cell::empty() };
            let grp = &p.groups[*g];
            let muted = cx.theme().muted_foreground;
            Cell::element(
                h_flex()
                    .min_w_0()
                    .gap(lumi_theme::layout::gap_icon(cx))
                    .child(chrome::icon(Lucide::FileText, IconSize::Medium, cx))
                    .child(div().truncate().child(grp.label.clone()))
                    .child(div().flex_none().text_color(muted).child(format!("({})", grp.lines.len()))),
                grp.label.clone(),
            )
        })
        .unwrap_or_default()
    }
    fn cell(&self, row: usize, column: &Column, cx: &App) -> Cell {
        self.with(cx, |p| match p.rows.get(row) {
            Some(Row::Line(g, l)) => {
                let line = &p.groups[*g].lines[*l];
                match column.id.as_ref() {
                    "line" => Cell::text((line.line + 1).to_string()).muted(),
                    "text" => {
                        let c = Cell::text(line.preview.clone());
                        match line.hl.clone() {
                            Some(r) => c.highlight(r),
                            None => c,
                        }
                    }
                    _ => Cell::empty(),
                }
            }
            Some(Row::File(g)) => {
                let grp = &p.groups[*g];
                let dir = grp.name == Some(true);
                let name = grp.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| grp.label.clone());
                match column.id.as_ref() {
                    "name" => Cell::text(name).icon(if dir { Lucide::Folder } else { Lucide::File }),
                    "folder" => {
                        let parent = Path::new(&grp.label).parent().map(|d| d.display().to_string()).unwrap_or_default();
                        Cell::text(parent).muted()
                    }
                    _ => Cell::text(grp.label.clone()),
                }
            }
            None => Cell::empty(),
        })
        .unwrap_or_default()
    }
}

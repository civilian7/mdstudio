//! Windows ListView(리포트 보기) 같은 공용 목록 컨트롤(docs/78-report-list.md).
//!
//! - **빠르다**: 보이는 행만 그린다(`uniform_list`, 행 높이 `layout::row_h` 고정). 행 데이터는 복사하지 않고 [`ReportDelegate`]에
//!   묻는다(행 수·키·칸). 100만 행이어도 한 화면 그리기 비용은 행 수와 무관하다.
//! - **확장**: 열은 [`Column`](폭 고정/비율/자동·최소 폭·정렬·크기 조절·정렬 요청·고정·보임)로 정의하고, 칸은 [`Cell`](글·아이콘+글·
//!   강조 범위·임의 요소)로 낸다. 새 용도는 열 정의 + 델리게이트만 쓰면 된다.
//! - 머리글(열 구분선·폭 끌기·두 번 누르기 맞춤·정렬 표시), 고정 열(가로 스크롤해도 왼쪽), 체크 상자 열(키 집합, 머리글 = 모두
//!   선택/일부), 행 번호 열, 묶음 머리 행(접기), 단일·여러 행 고르기, 공용 목록 키(`list.*`, 문맥 `LumiList`), 타자 찾기, Space = 체크.
//! - 열 폭·표시·정렬은 [`ReportLayout`](serde)로 꺼내고 되돌린다. 사건은 [`ReportEvent`].
//!
//! ```ignore
//! struct Rows(WeakEntity<MyPanel>);
//! impl ReportDelegate for Rows {
//!     fn row_count(&self, cx: &App) -> usize { self.0.upgrade().map_or(0, |p| p.read(cx).items.len()) }
//!     fn row_key(&self, row: usize, cx: &App) -> RowKey { self.0.upgrade().map(|p| p.read(cx).items[row].id.clone()).unwrap_or_default() }
//!     fn cell(&self, row: usize, col: &Column, cx: &App) -> Cell {
//!         let Some(p) = self.0.upgrade() else { return Cell::empty() };
//!         let it = &p.read(cx).items[row];
//!         match col.id.as_ref() { "name" => Cell::text(it.name.clone()).icon(Lucide::File), _ => Cell::text(it.size.to_string()).muted() }
//!     }
//! }
//! let cols = vec![Column::new("name", "이름").fraction(3.0), Column::new("size", "크기").fixed(80.).right().sortable(true)];
//! let list = cx.new(|cx| ReportList::new("my-list", Rows(weak), cols, cx).checkboxes(true).row_numbers(true));
//! cx.subscribe(&list, |this, _, ev: &ReportEvent, cx| if let ReportEvent::Activated { row, .. } = ev { this.open(*row, cx) }).detach();
//! ```

mod column;
mod delegate;
mod view;
#[cfg(test)]
mod tests;

pub use column::{Align, Column, ColumnGeometry, ColumnLayout, ColumnWidth, Geometry, MIN_WIDTH, ReportLayout, SortState, compute, estimate_text_width};
pub use delegate::{Cell, ReportDelegate, RowKey, RowKind};
pub use view::{CONTEXT, CheckState, MenuBuilder, ReportEvent, ReportList, forward_search_keys};

/// 문구 카탈로그.
pub const CATALOGS: &[(&str, &str, &str)] = &[
    ("ko", "report-list.ftl", include_str!("../locales/ko/report-list.ftl")),
    ("en", "report-list.ftl", include_str!("../locales/en/report-list.ftl")),
];

/// 문구를 넣는다(앱이 시작할 때 한 번).
pub fn register_catalogs(i18n: &lumi_i18n::I18n) -> Result<(), lumi_i18n::Error> {
    for (locale, name, text) in CATALOGS {
        i18n.add_ftl(locale, name, text)?;
    }
    Ok(())
}

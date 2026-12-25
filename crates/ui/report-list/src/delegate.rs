//! 델리게이트(행 데이터 질의)와 칸 내용.
//!
//! 컨트롤은 행 데이터를 복사해 쥐지 않는다. 그릴 때 **보이는 행만** 델리게이트에 묻는다(행 수·행 키·칸). 그래서 행이 100만 개여도
//! 한 화면 그리기 비용은 보이는 행 수에만 든다.
//!
//! **주의**: 델리게이트는 보통 앱 패널 엔터티를 약한 참조로 읽는다. 그 패널을 고치는 중(`update`·`cx.listener` 안)에는 델리게이트를
//! 부르는 목록 메서드(`selected_rows`·`check_all` 등 문서에 "델리게이트를 부른다"고 적힌 것)를 쓰지 않는다 — 같은 엔터티를 두 번
//! 빌리게 된다. 고르기·스크롤·체크 집합 바꾸기처럼 델리게이트를 부르지 않는 메서드는 어디서든 쓸 수 있다.

use std::ops::Range;

use gpui_kit::{AnyElement, App, Hsla, SharedString};
use gpui_kit::component::Icon;

use crate::column::Column;

/// 행 키: 데이터가 바뀌어도 같은 행을 가리키는 값(파일 경로·해시·ID 등). 체크 상태·고른 행은 이 키로 남는다.
pub type RowKey = SharedString;

/// 행 종류.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// 보통 행(열마다 칸).
    Item,
    /// 묶음 머리 행(열을 가로질러 한 칸, 접기 표시). 체크 상자 없음.
    Group { collapsed: bool },
}

/// 칸 내용: 글·아이콘+글·강조 범위·임의 요소.
#[derive(Default)]
pub struct Cell {
    pub text: SharedString,
    pub icon: Option<Icon>,
    pub icon_color: Option<Hsla>,
    pub color: Option<Hsla>,
    pub muted: bool,
    pub mono: bool,
    /// 칠할 바이트 범위(글 기준, 글자 경계가 아니면 무시).
    pub highlights: Vec<Range<usize>>,
    /// 있으면 글·아이콘 대신 이것을 그린다(칸 크기·여백·정렬은 컨트롤이).
    pub element: Option<AnyElement>,
}

impl Cell {
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), ..Default::default() }
    }
    /// 빈 칸.
    pub fn empty() -> Self {
        Self::default()
    }
    /// 임의 요소 칸. `text`는 복사·타자 찾기·자동 폭에 쓰는 대표 글.
    pub fn element(element: impl gpui_kit::IntoElement, text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), element: Some(element.into_any_element()), ..Default::default() }
    }
    pub fn icon(mut self, icon: impl Into<Icon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
    pub fn icon_color(mut self, color: Hsla) -> Self {
        self.icon_color = Some(color);
        self
    }
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
    /// 보조 글자색.
    pub fn muted(mut self) -> Self {
        self.muted = true;
        self
    }
    /// 고정폭 글꼴.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub fn highlight(mut self, range: Range<usize>) -> Self {
        self.highlights.push(range);
        self
    }
}

/// 목록이 행 데이터를 묻는 곳. 행 수·키·칸만 있으면 되고 나머지는 기본값이 있다.
pub trait ReportDelegate: 'static {
    /// 행 수(묶음 머리 행 포함).
    fn row_count(&self, cx: &App) -> usize;

    /// 행 키(같은 목록 안에서 겹치지 않게).
    fn row_key(&self, row: usize, cx: &App) -> RowKey;

    /// 칸 내용. `column`은 정의 그대로(ID 로 고른다).
    fn cell(&self, row: usize, column: &Column, cx: &App) -> Cell;

    /// 행 종류(기본 = 모두 보통 행). 묶음 머리 행을 쓰면 [`Self::has_groups`]도 `true`.
    fn row_kind(&self, _row: usize, _cx: &App) -> RowKind {
        RowKind::Item
    }

    /// 묶음 머리 행이 있는가(체크 상자 수 셈을 빨리 하려고 — `false`면 모든 행이 보통 행).
    fn has_groups(&self, _cx: &App) -> bool {
        false
    }

    /// 묶음 머리 행의 내용(열을 가로지르는 한 칸).
    fn group_cell(&self, _row: usize, _cx: &App) -> Cell {
        Cell::empty()
    }

    /// 보통 행의 들여쓰기 단계(첫 열에 적용, 묶음 안 행 = 1).
    fn row_indent(&self, _row: usize, _cx: &App) -> usize {
        0
    }

    /// 타자 찾기에 쓰는 글(기본 = 첫 보이는 열 글, 묶음 머리는 그 글).
    fn search_text(&self, row: usize, columns: &[Column], cx: &App) -> SharedString {
        if matches!(self.row_kind(row, cx), RowKind::Group { .. }) {
            return self.group_cell(row, cx).text;
        }
        columns.iter().find(|c| c.visible).map(|c| self.cell(row, c, cx).text).unwrap_or_default()
    }

    /// Ctrl+C 로 복사할 글(기본 = 보이는 열 글을 탭으로 잇는다, 묶음 머리는 그 글).
    fn copy_text(&self, row: usize, columns: &[Column], cx: &App) -> String {
        if matches!(self.row_kind(row, cx), RowKind::Group { .. }) {
            return self.group_cell(row, cx).text.to_string();
        }
        columns.iter().filter(|c| c.visible).map(|c| self.cell(row, c, cx).text.to_string()).collect::<Vec<_>>().join("\t")
    }
}

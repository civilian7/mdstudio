//! lumiStudio 포크 추가: 파일 열기 대화상자의 형식 필터(`App::prompt_for_paths_filtered`).
//!
//! `PathPromptOptions`에 칸을 더하면 모든 호출처가 깨지므로, 호출 직전에 이 스레드의 "다음 대화상자 필터"에 맡기고
//! 백엔드가 `prompt_for_paths` 안에서 동기로 꺼내 간다(`take_prompt_filters`). 필터를 모르는 백엔드는 그냥 무시한다.

use std::cell::RefCell;

use crate::SharedString;

/// 대화상자 형식 하나: 이름(`SQL 파일`)과 확장자 목록(점 없이, `["sql", "ddl"]`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTypeFilter {
    /// 목록에 보이는 이름. 확장자 패턴은 백엔드가 뒤에 덧붙인다.
    pub name: SharedString,
    /// 점 없는 확장자들. 비면 모든 파일(`*.*`).
    pub extensions: Vec<String>,
}

thread_local! {
    static NEXT_FILTERS: RefCell<Vec<FileTypeFilter>> = const { RefCell::new(Vec::new()) };
}

/// 다음 `prompt_for_paths` 한 번에 쓸 필터를 정한다.
pub fn set_next_prompt_filters(filters: Vec<FileTypeFilter>) {
    NEXT_FILTERS.with(|f| *f.borrow_mut() = filters);
}

/// 정해 둔 필터를 꺼낸다(꺼내면 비워진다). 백엔드 전용.
pub fn take_prompt_filters() -> Vec<FileTypeFilter> {
    NEXT_FILTERS.with(|f| std::mem::take(&mut *f.borrow_mut()))
}

// lumiStudio: 새 파일 (2026-10-22) — 진단 마우스 카드(VS Code 호버 카드) 앱 연결점 (SQLStudio 문제 보기)
//! 진단 카드 옵션. 카드 자체는 컴포넌트 층(`popovers/diagnostic_card.rs`)이 그린다:
//! 심각도 아이콘 + 메시지, 출처·규칙 줄, 빠른 수정(코드 동작 공급자가 그 범위에 낸 것), "문제 보기" 링크.
//! 이 구조체는 앱이 문구와 처리기를 넣는 자리다(포크에는 앱 문구가 없다).

use std::rc::Rc;

use gpui::{App, SharedString, Window};

use crate::input::{Diagnostic, DiagnosticEntry};

/// 진단의 출처·규칙 줄을 만든다. `None`이면 그 줄을 그리지 않는다.
pub type DiagnosticDescribe = Rc<dyn Fn(&Diagnostic) -> Option<SharedString>>;
/// 카드 링크 처리기.
pub type DiagnosticCardHandler = Rc<dyn Fn(&DiagnosticEntry, &mut Window, &mut App)>;

/// 진단 카드 옵션(`Lsp::diagnostic_card`).
#[derive(Clone, Default)]
pub struct DiagnosticCardOptions {
    /// 출처·규칙 줄(예: `SQL 검사 · eq-null`). 없으면 `source(code)`.
    pub describe: Option<DiagnosticDescribe>,
    /// "문제 보기" 같은 링크 (이름, 단축키 글, 처리기).
    pub view_problem: Option<(SharedString, Option<SharedString>, DiagnosticCardHandler)>,
    /// 빠른 수정 묶음 앞에 붙일 이름(예: "빠른 수정"). 없으면 붙이지 않는다.
    pub quick_fix_label: Option<SharedString>,
    /// 진단 카드가 뜨면 같은 자리의 일반 마우스 설명(`HoverProvider`)을 카드 아래에 함께 보인다(따로 띄우지 않는다).
    pub merge_hover: bool,
    /// 스크롤바 진단 눈금을 눌러 그 진단으로 갔을 때(캐럿 이동·카드 고정 뒤) 부른다. 앱이 문제 목록에서 고른다.
    pub on_tick_reveal: Option<DiagnosticCardHandler>,
}

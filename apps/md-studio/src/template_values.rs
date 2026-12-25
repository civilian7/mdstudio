//! 템플릿·스니펫의 사용자 정의 토큰 값 입력 창(2026-11-20). 사람이 **파일 > 템플릿으로 새 문서**·**서식 > 스니펫**에서 고른 항목에
//! 사용자 정의 토큰(`{{고객}}` 처럼 기본 토큰 밖의 이름 — 규칙은 `md_studio_files::tokens::is_custom_name`)이나 반복·조건 블록
//! (`{{#each 품목}}`·`{{#if 비고}}`, docs/101)이 있으면 넣기 전에 뜬다.
//!
//! - 칸은 처음 나온 차례(`tokens::prompts`): 토큰·조건 이름은 입력란 한 줄, 반복 블록은 여러 줄 입력란 — 한 줄 = 한 항목, 필드는
//!   탭(엑셀에서 복사해 붙인 꼴) 또는 `|` 로 나눈다(`tokens::rows_from_lines`). 여러 줄 칸 위에 필드 이름 안내(`이름 | 수량 | 금액`).
//! - [확인] = 넣기, [취소](Esc) = 아무것도 하지 않음. 여러 줄 칸이 있으면 Enter 는 줄바꿈이라 [확인] 버튼으로만 넣는다.
//! - 비운 칸은 값으로 넘기지 않는다 — 평범한 토큰은 `{{이름}}` 그대로 남고, 조건은 거짓, 반복은 0번.
//! - 이름 바꾸기 창(`name_dialog`)과 같은 공용 양식(`dialog_kit::form_dialog`·`field_row`·`button_row`), F1 은 템플릿 쪽(`HelpTemplates`).

use std::rc::Rc;

use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::notification::Notification;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::component::{Sizable as _, WindowExt as _, v_flex};
use gpui_kit::*;
use lumi_i18n::t;
use lumi_shell::dialog_kit::{self, DialogWidth, LabelWidth};
use md_studio_files::tokens::{self, Prompt, Value, Values};

/// [확인] 처리기: 비우지 않은 값만 받는다.
pub(crate) type OnValues = Rc<dyn Fn(Values, &mut Window, &mut App)>;

/// 칸 높이(한 줄 칸 = 1, 여러 줄 칸 = 4로 셈)가 이보다 크면 칸 목록을 세로로 스크롤한다.
const ROWS_BEFORE_SCROLL: usize = 8;
/// 여러 줄 칸의 줄 수(처음·최대 — 넘으면 칸 안에서 스크롤).
const AREA_ROWS: (usize, usize) = (3, 8);

/// 칸 하나.
#[derive(Clone)]
enum Field {
    Line(String, Entity<InputState>),
    Rows(String, Vec<String>, Entity<TextareaState>),
}

/// 시험이 칸에 쓰고 [확인]을 누른다.
#[cfg(test)]
pub(crate) struct ValuesDialogForTest {
    pub inputs: Vec<(String, Entity<InputState>)>,
    /// 반복 블록 칸(이름, 필드, 여러 줄 입력란).
    pub areas: Vec<(String, Vec<String>, Entity<TextareaState>)>,
    pub submit: dialog_kit::FormSubmit,
}
#[cfg(test)]
impl Global for ValuesDialogForTest {}

/// 칸들에서 값 모으기: 앞뒤 공백을 뺀 값이 빈 칸·항목이 없는 여러 줄 칸은 뺀다. 항목이 너무 많으면 그 칸 이름으로 `Err`.
fn collect(fields: &[Field], cx: &App) -> Result<Values, String> {
    let mut out = Values::new();
    for f in fields {
        match f {
            Field::Line(name, input) => {
                let v = input.read(cx).value().trim().to_string();
                if !v.is_empty() {
                    out.insert(name.clone(), Value::Text(v));
                }
            }
            Field::Rows(name, cols, area) => {
                let items = tokens::rows_from_lines(&area.read(cx).value(), cols);
                if items.len() > tokens::MAX_ITEMS {
                    return Err(name.clone());
                }
                if !items.is_empty() {
                    out.insert(name.clone(), Value::List(items));
                }
            }
        }
    }
    Ok(out)
}

/// 여러 줄 칸 위 안내: 필드가 있으면 `이름 | 수량 | 금액` 과 나누는 법, 없으면 한 줄에 한 항목.
fn rows_guide(cols: &[String]) -> SharedString {
    if cols.len() > 1 { t!("templates.values_rows_hint", fields = cols.join(" | ")).into() } else { t!("templates.values_list_hint").into() }
}

/// 연다. `template` = 고른 템플릿 이름(안내 줄), `prompts` = 칸(비어 있지 않다, `tokens::prompts`), `has_blocks` = 반복·조건
/// 블록이 있음(안내 줄에 빈 반복·조건 규칙을 더한다).
pub(crate) fn open(template: &str, prompts: Vec<Prompt>, has_blocks: bool, on_ok: OnValues, window: &mut Window, cx: &mut App) {
    let fields: Vec<Field> = prompts
        .into_iter()
        .map(|p| match p {
            Prompt::Line(n) => Field::Line(n, cx.new(|cx| InputState::new(window, cx))),
            Prompt::Rows { name, fields } => {
                let ph = if fields.len() > 1 { fields.join(" | ") } else { String::new() };
                Field::Rows(name, fields, cx.new(|cx| TextareaState::new(window, cx).auto_grow(AREA_ROWS.0, AREA_ROWS.1).placeholder(ph)))
            }
        })
        .collect();
    let has_rows = fields.iter().any(|f| matches!(f, Field::Rows(..)));
    let first = fields.first().map(|f| match f {
        Field::Line(_, s) => s.focus_handle(cx),
        Field::Rows(_, _, s) => s.focus_handle(cx),
    });
    let ok_fields = fields.clone();
    let mut form = dialog_kit::form_dialog("HelpTemplates", || t!("templates.values_title").into())
        .width(if has_rows { DialogWidth::M } else { DialogWidth::S })
        // 여러 줄 칸의 Enter 는 줄바꿈이다(플러그인 머리 주석 창과 같다)
        .enter_submits(!has_rows)
        .on_submit(move |window, cx| {
            let values = match collect(&ok_fields, cx) {
                Ok(v) => v,
                Err(name) => {
                    window.push_notification(Notification::error(t!("templates.values_too_many", name = name, max = tokens::MAX_ITEMS.to_string())), cx);
                    return false;
                }
            };
            let on_ok = on_ok.clone();
            // 창이 닫힌 뒤 넣는다(대화상자가 초점을 되돌려도 새 탭·넣은 글이 이기게 — 템플릿 창과 같은 차례)
            window.defer(cx, move |window, cx| on_ok(values, window, cx));
            true
        });
    if let Some(f) = first {
        form = form.initial_focus(f);
    }
    let submit = form.submitter();
    #[cfg(test)]
    cx.set_global(ValuesDialogForTest {
        inputs: fields.iter().filter_map(|f| if let Field::Line(n, s) = f { Some((n.clone(), s.clone())) } else { None }).collect(),
        areas: fields.iter().filter_map(|f| if let Field::Rows(n, c, s) = f { Some((n.clone(), c.clone(), s.clone())) } else { None }).collect(),
        submit: submit.clone(),
    });
    let hint = if has_blocks {
        t!("templates.values_hint_blocks", name = template.to_string())
    } else {
        t!("templates.values_hint", name = template.to_string())
    };
    let height: usize = fields.iter().map(|f| if matches!(f, Field::Rows(..)) { 4 } else { 1 }).sum();
    let scroll = height > ROWS_BEFORE_SCROLL;
    form.open(window, cx, move |d, _, cx| {
        let rows = fields.iter().enumerate().fold(v_flex().gap(dialog_kit::row_gap(cx)), |col, (i, f)| {
            let row = match f {
                Field::Line(name, input) => dialog_kit::field_row(name.clone(), LabelWidth::Long, Input::new(input).small(), cx),
                Field::Rows(name, cols, area) => dialog_kit::field_row_top(
                    name.clone(),
                    LabelWidth::Long,
                    v_flex().gap_1().child(dialog_kit::hint_text(rows_guide(cols), cx)).child(Textarea::new(area)),
                    cx,
                ),
            };
            col.child(row.debug_selector(move || format!("md-tplval-row-{i}")))
        });
        let rows = if scroll {
            div().id("md-tplval-rows").max_h(px(360.)).pr_2().child(rows).overflow_y_scrollbar().into_any_element()
        } else {
            div().id("md-tplval-rows").child(rows).into_any_element()
        };
        d.child(
            v_flex()
                .gap(dialog_kit::row_gap(cx))
                .child(dialog_kit::hint_text(hint.clone(), cx))
                .child(rows)
                .child(
                    dialog_kit::button_row(cx)
                        .ok(submit.button("md-tplval-ok", t!("common.ok")).debug_selector(|| "md-tplval-ok".into()))
                        .cancel(dialog_kit::cancel_button("md-tplval-cancel")),
                ),
        )
    });
}

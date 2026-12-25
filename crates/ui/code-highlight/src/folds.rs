//! 문법 없는 언어의 코드 편집기 접기(2026-11-12 MDStudio, 사용자 지적 「델파이는 접기가 지원되지 않는다」 — 2026-11-17 이 크레이트로).
//!
//! 포크 편집기의 접기 후보는 구문 강조기(`InputHighlighter::fold_ranges`)가 준다 — tree-sitter 문법이 있는 언어만 강조기가
//! 있어서, 델파이 `.pas`·`.dfm`, C#, SQL, XML 처럼 `lumi-highlight` 정의로만 칠하는 편집기([`crate::attach_whole`])는
//! 접을 곳이 없었다. 이 모듈은 그런 탭 편집기에 **색은 주지 않고 접기 후보만 주는 강조기**를 단다(편집기마다 갈아 끼우는
//! `EditorState::set_highlighter_factory` — 포크는 고치지 않았다). 범위 계산은 툴킷 독립 `lumi_highlight::Definition::fold_lines`
//! (델파이 블록·프로시저·유닛 절·`{$REGION}`, 폼 `object … end`, 그 밖은 괄호·들여쓰기·영역 표시, 여러 줄 주석).
//!
//! 비용: 글 전체를 강조해 훑는다. [`SYNC_MAX`] 이하는 편집마다 그 자리에서(포크가 편집에 걸친 후보를 지우고 새로 받는다), 넘으면
//! 쉼([`DEBOUNCE`]) 뒤 배경에서 다시 세어 통째로 바꾼다. [`MAX_BYTES`] 를 넘는 글은 접기 후보를 만들지 않는다.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter, Rope};
use gpui_kit::*;

/// 이 크기까지는 편집마다 그 자리에서 센다([측정 전] 릴리스 강조 70~170 MB/s 기준 128 KiB ≈ 1~2 ms).
const SYNC_MAX: usize = 128 << 10;
/// 이보다 큰 글은 접지 않는다.
const MAX_BYTES: usize = 4 << 20;
/// 큰 글: 편집 뒤 쉼.
const DEBOUNCE: Duration = Duration::from_millis(200);

/// `(첫 줄, 끝 줄)` → 포크 접기 범위.
fn compute(def: &lumi_highlight::Definition, text: &str) -> Vec<FoldRange> {
    if text.len() > MAX_BYTES {
        return Vec::new();
    }
    def.fold_lines(text).into_iter().map(|(s, e)| FoldRange::new(s, e)).collect()
}

struct DefFolds {
    def: Arc<lumi_highlight::Definition>,
    /// 큰 글: 마지막으로 배경에서 센 결과(처음 불릴 때 쓴다).
    cache: Rc<RefCell<Vec<FoldRange>>>,
    task: Rc<RefCell<Option<Task<()>>>>,
}

impl InputHighlighter for DefFolds {
    fn language(&self) -> SharedString {
        "text".into()
    }

    fn update(&mut self, _: Option<InputEdit>, text: &Rope, folding: bool, window: &mut Window, cx: &mut Context<EditorState>) {
        if !folding || text.len() <= SYNC_MAX {
            self.task.borrow_mut().take();
            return;
        }
        let (def, cache, rope) = (self.def.clone(), self.cache.clone(), text.clone());
        let task = cx.spawn_in(window, async move |editor, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let folds = cx.background_spawn(async move { compute(&def, &rope.to_string()) }).await;
            *cache.borrow_mut() = folds.clone();
            let _ = editor.update(cx, |state, cx| state.apply_highlighter_fold_candidates(folds, cx));
        });
        self.task.borrow_mut().replace(task);
    }

    /// 색은 주지 않는다(색은 [`crate::attach_whole`] 꾸밈이 칠한다).
    fn styles(&self, range: &Range<usize>, _: &dyn HighlightStyleResolver) -> Vec<(Range<usize>, HighlightStyle)> {
        vec![(range.clone(), HighlightStyle::default())]
    }

    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        if text.len() > SYNC_MAX {
            return self.cache.borrow().clone();
        }
        let folds = compute(&self.def, &text.to_string());
        *self.cache.borrow_mut() = folds.clone();
        folds
    }

    /// 편집 뒤: 포크는 편집에 걸친 후보를 지우고 이것을 더한다 — 작은 글은 전체를 다시 세어 주고(같은 첫 줄은 포크가 하나로
    /// 줄인다), 큰 글은 배경 결과가 통째로 바꿀 때까지 비운다(옛 결과는 줄이 어긋났을 수 있다).
    fn fold_ranges_for_edit(&self, _: Range<usize>, text: &Rope) -> Vec<FoldRange> {
        if text.len() > SYNC_MAX { Vec::new() } else { self.fold_ranges(text) }
    }
}

/// 코드 편집기에 단다: `lang` = 강조 정의 이름·별칭([`crate::definition_for_path`]). 모르는 언어면 아무것도 하지 않는다.
/// 편집기의 강조기 공장을 갈아 끼우므로 tree-sitter 문법이 있는 언어의 편집기에는 달지 않는다.
pub fn attach_folds(editor: &Entity<EditorState>, lang: &str, cx: &mut App) {
    let Some(def) = lumi_highlight::for_language(lang) else { return };
    editor.update(cx, |state, cx| {
        state.set_highlighter_factory(
            Rc::new(move |_: &str| {
                Some(Box::new(DefFolds { def: def.clone(), cache: Rc::default(), task: Rc::default() }) as Box<dyn InputHighlighter>)
            }),
            cx,
        );
    });
}

#[cfg(test)]
mod tests {
    use core::prelude::v1::test;

    #[test]
    fn delphi_folds_reach_fold_ranges() {
        let def = lumi_highlight::for_language("pascal").unwrap();
        let code = "procedure A;\nbegin\n  B;\nend;\n";
        let got = super::compute(&def, code);
        assert_eq!(got, vec![gpui_kit::component::input::FoldRange::new(0, 3)]);
    }
}

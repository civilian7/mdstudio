// lumiStudio: 수정함 (2026-11-12) — 큰 문서의 창 방식 해석(`Big`, lumi_big_doc.rs), 접기 후보는 편집 자리의 자식만, 옛 트리는 배경에서 버림
use std::{
    cell::RefCell,
    ops::Range,
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use gpui::{HighlightStyle, SharedString, Task};
use gpui_base::input::{
    EditorState, FoldRange, HighlightStyleResolver, InputEdit as BaseInputEdit, InputHighlighter,
    InputHighlighterFactory,
};
use ropey::Rope;
use tree_sitter::{InputEdit, ParseOptions, Point};

use super::lumi_big_doc::{
    BIG_DOC_LEAVE_BYTES, BIG_DOC_MIN_BYTES, BigDocSupport, EditPlace, Win, big_doc_support, clamp_window, local_edit,
    needs_window, place_edit, shift_win,
};
use super::{LanguageRegistry, SyntaxHighlighter, highlighter::parse_input_bytes};

pub(crate) fn input_highlighter_factory() -> InputHighlighterFactory {
    Rc::new(|language| {
        LanguageRegistry::singleton().has_parser(language).then(|| {
            Box::new(TreeSitterInputHighlighter::new(language)) as Box<dyn InputHighlighter>
        })
    })
}

const SYNC_PARSE_TIMEOUT: Duration = Duration::from_millis(2);
const SYNC_PARSE_MAX_BYTES: usize = 256 * 1024;
const PARSE_DEBOUNCE: Duration = Duration::from_millis(150);

struct TreeSitterInputHighlighter {
    inner: Rc<RefCell<SyntaxHighlighter>>,
    parse_task: Rc<RefCell<Option<Task<()>>>>,
    /// lumiStudio: 창 방식 상태(큰 문서 + 지원이 등록된 언어). 이때 `inner` 는 **창 구간의 글과 트리**를 가진다(창 좌표).
    big: Option<Rc<RefCell<Big>>>,
}

/// lumiStudio: 큰 문서의 접기 후보를 다시 훑기 전 쉼.
const BIG_FOLDS_DEBOUNCE: Duration = Duration::from_millis(500);

/// lumiStudio: 창 방식 상태(lumi_big_doc.rs). 좌표는 문서 전체 기준이고, `inner` 로 넘길 때만 창 기준으로 바꾼다.
struct Big {
    support: BigDocSupport,
    /// 문서 전체(마지막 `update` 의 글)와 그 판(편집마다 하나씩).
    text: Rope,
    version: u64,
    /// 지금 해석해 둔 창(없으면 색이 없다 — 만드는 중).
    win: Option<Win>,
    /// 마지막으로 보인 바이트 범위.
    wanted: Range<usize>,
    /// 마지막으로 창을 만든 (보인 범위, 판) — 같은 것을 또 만들지 않는다(앱이 가장자리 여유를 못 준 때의 되풀이 막기).
    built_for: Option<(Range<usize>, u64)>,
    /// 문서 전체 접기 후보(앱이 훑은 것).
    folds: Vec<FoldRange>,
    /// 창을 (다시) 만들라고 일꾼을 깨운다.
    wake: smol::channel::Sender<()>,
    _worker: Task<()>,
    folds_task: Option<Task<()>>,
}

impl Big {
    fn wants_window(&self) -> bool {
        needs_window(self.win.as_ref(), &self.wanted, self.text.len())
            && self.built_for.as_ref() != Some(&(self.wanted.clone(), self.version))
    }

    fn wake(&self) {
        let _ = self.wake.try_send(());
    }
}

impl TreeSitterInputHighlighter {
    fn new(language: &str) -> Self {
        Self {
            inner: Rc::new(RefCell::new(SyntaxHighlighter::new(language))),
            parse_task: Rc::new(RefCell::new(None)),
            big: None,
        }
    }

    /// lumiStudio: 글 크기에 맞는 방식으로 바꾼다(통째 ↔ 창). 바뀌었으면 참 — 그때 `inner` 는 비어 있다(처음부터 다시).
    fn switch_mode(&mut self, text: &Rope, window: &mut gpui::Window, cx: &mut gpui::Context<EditorState>) -> bool {
        let language = self.inner.borrow().language().clone();
        let support = big_doc_support(&language);
        let want = support.is_some()
            && (text.len() >= BIG_DOC_MIN_BYTES || (self.big.is_some() && text.len() >= BIG_DOC_LEAVE_BYTES));
        if want == self.big.is_some() {
            return false;
        }
        self.parse_task.borrow_mut().take();
        *self.inner.borrow_mut() = SyntaxHighlighter::new(&language);
        self.big = support.filter(|_| want).map(|support| self.start_big(support, text, window, cx));
        true
    }

    /// lumiStudio: 창 방식을 시작한다 — 창을 만드는 일꾼(보이는 범위가 창 가장자리에 가까워지면 배경에서 새 창을 해석해 끼운다).
    fn start_big(
        &self,
        support: BigDocSupport,
        text: &Rope,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) -> Rc<RefCell<Big>> {
        let (tx, rx) = smol::channel::unbounded::<()>();
        let inner = self.inner.clone();
        let parse_task = self.parse_task.clone();
        Rc::new_cyclic(|weak: &Weak<RefCell<Big>>| {
            let weak = weak.clone();
            let again = tx.clone();
            let worker = cx.spawn_in(window, async move |entity, cx| {
                while rx.recv().await.is_ok() {
                    while rx.try_recv().is_ok() {}
                    let Some(big) = weak.upgrade() else { break };
                    let job = {
                        let b = big.borrow();
                        b.wants_window().then(|| (b.text.clone(), b.wanted.clone(), b.version, b.support.window.clone()))
                    };
                    let Some((text, wanted, version, window_fn)) = job else { continue };
                    let language = inner.borrow().language().clone();
                    // 새 창은 옛 창과 좌표가 다르다 — 옛 주입 층은 재사용하지 않는다
                    let injection_data = inner.borrow().injection_parse_data().map(|mut data| {
                        data.old_layers.clear();
                        data
                    });
                    let asked = wanted.clone();
                    let built = cx
                        .background_executor()
                        .spawn(async move {
                            use gpui_base::input::RopeExt as _;
                            let range = clamp_window(&text, &wanted, window_fn(&text, wanted.clone()));
                            let start_row = text.offset_to_point(range.start).row;
                            let local = Rope::from(text.slice(range.clone()));
                            let (mut parser, grammar) = LanguageRegistry::singleton().parser(&language).ok()?;
                            parser.set_language(&grammar).ok()?;
                            let tree = parser.parse_with_options(
                                &mut |offset, _| parse_input_bytes(&local, offset),
                                None,
                                None,
                            )?;
                            let injections = injection_data.map_or_else(Default::default, |data| {
                                SyntaxHighlighter::compute_injection_layers(data, &tree, &local)
                            });
                            Some((Win { range, start_row }, local, tree, injections))
                        })
                        .await;
                    let Some((win, local, tree, injections)) = built else { continue };
                    let applied = {
                        let mut b = big.borrow_mut();
                        if b.version != version {
                            // 그 사이 글이 바뀌었다 — 이 창은 옛 글의 것이다. 버리고 다시 만든다
                            false
                        } else {
                            parse_task.borrow_mut().take();
                            let mut hl = inner.borrow_mut();
                            hl.edit_tree(None, &local);
                            let old = hl.apply_background_tree(tree, &local, injections);
                            cx.background_executor().spawn(async move { drop(old) }).detach();
                            b.win = Some(win);
                            b.built_for = Some((asked, version));
                            true
                        }
                    };
                    if applied {
                        let _ = entity.update(cx, |_, cx| cx.notify());
                    } else {
                        let _ = again.try_send(());
                    }
                }
            });
            RefCell::new(Big {
                support,
                text: text.clone(),
                version: 0,
                win: None,
                wanted: 0..0,
                built_for: None,
                folds: Vec::new(),
                wake: tx,
                _worker: worker,
                folds_task: None,
            })
        })
    }

    /// lumiStudio: 창 방식에서 편집 하나를 반영한다. 창 앞의 편집은 창을 옮기기만 하고, 창 안의 편집은 창 트리를 고쳐 다시
    /// 읽고(작은 트리라 빠르다), 창 가장자리에 걸친 편집·통째 바꿈은 창을 버리고 새로 만든다.
    fn big_update(
        &mut self,
        big: &Rc<RefCell<Big>>,
        edit: Option<BaseInputEdit>,
        text: &Rope,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        use gpui_base::input::RopeExt as _;
        let mut local_job = None;
        {
            let mut b = big.borrow_mut();
            let old_len = b.text.len();
            b.text = text.clone();
            b.version += 1;
            let edit = edit.map(to_tree_sitter_edit);
            let place = match (&edit, b.win.as_ref()) {
                (Some(edit), Some(win)) => Some(place_edit(win, edit, old_len)),
                _ => None,
            };
            match (edit, place) {
                (Some(edit), Some(EditPlace::Before)) => {
                    if let Some(win) = b.win.as_mut() {
                        shift_win(win, &edit);
                    }
                }
                (Some(_), Some(EditPlace::After)) => {}
                (Some(edit), Some(EditPlace::Inside)) => {
                    let mut local = self.inner.borrow().text().clone();
                    let win = b.win.as_mut().expect("창 안 편집");
                    let l = local_edit(win, &edit);
                    let inserted = text.slice(edit.start_byte..edit.new_end_byte.min(text.len())).to_string();
                    local.replace(l.start_byte..l.old_end_byte, &inserted);
                    let end = win.range.end as isize + edit.new_end_byte as isize - edit.old_end_byte as isize;
                    win.range.end = end.max(win.range.start as isize) as usize;
                    if local.len() == win.range.len() && win.range.end <= text.len() {
                        local_job = Some((l, local));
                    } else {
                        // 셈이 맞지 않는다(있어서는 안 된다) — 창을 버리고 새로
                        b.win = None;
                    }
                }
                _ => b.win = None,
            }
            if b.win.is_none() {
                b.built_for = None;
                b.wake();
            }
        }
        if let Some((edit, local)) = local_job {
            // 통째 방식과 같은 규칙: 큰 창은 그 자리에서 읽어 보지 않고(읽다 말 것에 글자마다 2 ms) 트리만 고친 뒤 배경에서 읽는다
            let completed = {
                let mut highlighter = self.inner.borrow_mut();
                if local.len() > SYNC_PARSE_MAX_BYTES {
                    highlighter.edit_tree(Some(edit), &local);
                    false
                } else {
                    highlighter.update(Some(edit), &local, Some(SYNC_PARSE_TIMEOUT))
                }
            };
            self.finish_update(completed, &local, false, false, window, cx);
        } else {
            self.parse_task.borrow_mut().take();
        }
    }

    /// lumiStudio: 문서 전체 접기 후보를 쉼 뒤 배경에서 다시 훑는다(앱의 줄 훑기 — 창 트리는 창 밖을 모른다).
    fn schedule_big_folds(big: &Rc<RefCell<Big>>, window: &mut gpui::Window, cx: &mut gpui::Context<EditorState>) {
        let (folds_fn, text, version) = {
            let b = big.borrow();
            (b.support.folds.clone(), b.text.clone(), b.version)
        };
        let Some(folds_fn) = folds_fn else { return };
        let weak = Rc::downgrade(big);
        let task = cx.spawn_in(window, async move |entity, cx| {
            cx.background_executor().timer(BIG_FOLDS_DEBOUNCE).await;
            let folds = cx.background_executor().spawn(async move { folds_fn(&text) }).await;
            let Some(big) = weak.upgrade() else { return };
            {
                let mut b = big.borrow_mut();
                if b.version != version {
                    return;
                }
                b.folds = folds.clone();
            }
            let _ = entity.update(cx, |state, cx| state.apply_highlighter_fold_candidates(folds, cx));
        });
        big.borrow_mut().folds_task = Some(task);
    }

    /// Settle after the edits reached the tree: drop a pending background
    /// parse when the synchronous one `completed`, or schedule one for `text`.
    ///
    /// lumiStudio: `whole` 이 거짓이면(창 방식) 접기 후보는 건드리지 않고 다시 그리기만 한다.
    fn finish_update(
        &mut self,
        completed: bool,
        text: &Rope,
        folding: bool,
        whole: bool,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        if completed {
            self.parse_task.borrow_mut().take();
            return;
        }

        let highlighter = self.inner.clone();
        let parse_task = self.parse_task.clone();
        let language = highlighter.borrow().language().clone();
        let old_tree = highlighter.borrow().tree().cloned();
        let injection_data = highlighter.borrow().injection_parse_data();
        let text = text.clone();
        let text_for_apply = text.clone();
        let cancel = Arc::new(AtomicBool::new(false));

        let task = cx.spawn_in(window, async move |entity, cx| {
            struct CancelOnDrop(Arc<AtomicBool>);
            impl Drop for CancelOnDrop {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::Relaxed);
                }
            }
            let _cancel_guard = CancelOnDrop(cancel.clone());
            cx.background_executor().timer(PARSE_DEBOUNCE).await;

            let parse_cancel = cancel.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let (mut parser, grammar) =
                        LanguageRegistry::singleton().parser(&language).ok()?;
                    parser.set_language(&grammar).ok()?;
                    let mut progress = |_: &tree_sitter::ParseState| {
                        if parse_cancel.load(Ordering::Relaxed) {
                            std::ops::ControlFlow::Break(())
                        } else {
                            std::ops::ControlFlow::Continue(())
                        }
                    };
                    let options = ParseOptions::new().progress_callback(&mut progress);
                    let tree = parser.parse_with_options(
                        &mut |offset, _| parse_input_bytes(&text, offset),
                        old_tree.as_ref(),
                        Some(options),
                    )?;
                    if parse_cancel.load(Ordering::Relaxed) {
                        return None;
                    }
                    let injections = injection_data.map_or_else(Default::default, |data| {
                        SyntaxHighlighter::compute_injection_layers(data, &tree, &text)
                    });
                    let folds = if folding {
                        extract_fold_ranges_in_range(&tree, 0..usize::MAX, fold_kinds_for(&language))
                    } else {
                        Vec::new()
                    };
                    Some((tree, injections, folds))
                })
                .await;

            if let Some((tree, injections, folds)) = result {
                let old = highlighter
                    .borrow_mut()
                    .apply_background_tree(tree, &text_for_apply, injections);
                // lumiStudio: 옛 트리·주입 층은 배경에서 버린다(큰 문서에서 버리는 데만 수백 ms).
                cx.background_executor().spawn(async move { drop(old) }).detach();
                let _ = entity.update(cx, |state, cx| {
                    if whole {
                        state.apply_highlighter_fold_candidates(folds, cx);
                    } else {
                        cx.notify();
                    }
                });
            }
        });
        parse_task.borrow_mut().replace(task);
    }
}

impl SyntaxHighlighter {
    pub(crate) fn update_input(
        &mut self,
        edit: Option<BaseInputEdit>,
        text: &Rope,
        timeout: Option<Duration>,
    ) -> bool {
        self.update(edit.map(to_tree_sitter_edit), text, timeout)
    }
}

impl InputHighlighter for TreeSitterInputHighlighter {
    fn language(&self) -> SharedString {
        self.inner.borrow().language().clone()
    }

    fn update(
        &mut self,
        edit: Option<BaseInputEdit>,
        text: &Rope,
        folding: bool,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        // lumiStudio: 큰 문서는 창 방식으로(방식이 바뀌었으면 처음부터 — 편집 없이)
        let edit = if self.switch_mode(text, window, cx) { None } else { edit };
        if let Some(big) = self.big.clone() {
            self.big_update(&big, edit, text, window, cx);
            if folding {
                Self::schedule_big_folds(&big, window, cx);
            }
            return;
        }
        let edit = edit.map(to_tree_sitter_edit);
        let completed = {
            let mut highlighter = self.inner.borrow_mut();
            if text.len() > SYNC_PARSE_MAX_BYTES {
                highlighter.edit_tree(edit, text);
                false
            } else {
                highlighter.update(edit, text, Some(SYNC_PARSE_TIMEOUT))
            }
        };
        self.finish_update(completed, text, folding, true, window, cx);
    }

    fn update_batch(
        &mut self,
        edits: &[(BaseInputEdit, Rope)],
        folding: bool,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<EditorState>,
    ) {
        let Some((_, text)) = edits.last() else {
            return;
        };
        // lumiStudio: 큰 문서는 창 방식으로 — 편집을 차례로 반영한다(방식이 바뀌었으면 마지막 글로 처음부터)
        let switched = self.switch_mode(text, window, cx);
        if let Some(big) = self.big.clone() {
            if switched {
                self.big_update(&big, None, text, window, cx);
            } else {
                for (edit, text) in edits {
                    self.big_update(&big, Some(*edit), text, window, cx);
                }
            }
            if folding {
                Self::schedule_big_folds(&big, window, cx);
            }
            return;
        }
        let edits: Vec<InputEdit> = if switched {
            Vec::new()
        } else {
            edits.iter().map(|(edit, _)| to_tree_sitter_edit(*edit)).collect()
        };
        let completed = {
            let mut highlighter = self.inner.borrow_mut();
            if text.len() > SYNC_PARSE_MAX_BYTES {
                for edit in edits {
                    highlighter.edit_tree(Some(edit), text);
                }
                false
            } else {
                highlighter.update_edits(&edits, text, Some(SYNC_PARSE_TIMEOUT))
            }
        };
        self.finish_update(completed, text, folding, true, window, cx);
    }

    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        // lumiStudio: 창 방식 — 창과 겹치는 곳만 색이 있다(창 좌표로 묻고 문서 좌표로 돌려준다). 나머지는 기본 모양
        if let Some(big) = &self.big {
            let b = big.borrow();
            let Some(win) = b.win.as_ref() else {
                return vec![(range.clone(), HighlightStyle::default())];
            };
            let (from, to) = (range.start.max(win.range.start), range.end.min(win.range.end));
            if from >= to {
                return vec![(range.clone(), HighlightStyle::default())];
            }
            let base = win.range.start;
            let mut out = Vec::new();
            if range.start < from {
                out.push((range.start..from, HighlightStyle::default()));
            }
            out.extend(
                self.inner
                    .borrow()
                    .styles(&(from - base..to - base), resolver)
                    .into_iter()
                    .map(|(r, style)| (r.start + base..r.end + base, style)),
            );
            if to < range.end {
                out.push((to..range.end, HighlightStyle::default()));
            }
            return out;
        }
        self.inner.borrow().styles(range, resolver)
    }

    fn visible(&self, range: &Range<usize>) {
        // lumiStudio: 보이는 범위가 창 가장자리에 가까워지면 새 창을 만들게 한다
        if let Some(big) = &self.big {
            let mut b = big.borrow_mut();
            if b.wanted != *range {
                b.wanted = range.clone();
            }
            if b.wants_window() {
                b.wake();
            }
        }
    }
    fn fold_ranges(&self, _: &Rope) -> Vec<FoldRange> {
        // lumiStudio: 창 방식의 접기 후보는 앱이 문서 전체를 훑은 것
        if let Some(big) = &self.big {
            return big.borrow().folds.clone();
        }
        let inner = self.inner.borrow();
        let kinds = fold_kinds_for(inner.language());
        inner
            .tree()
            .map(|tree| extract_fold_ranges_in_range(tree, 0..usize::MAX, kinds))
            .unwrap_or_default()
    }

    fn fold_ranges_for_edit(&self, range: Range<usize>, _: &Rope) -> Vec<FoldRange> {
        // lumiStudio: 창 방식 — 편집 자리의 후보는 쉼 뒤 문서 전체 훑기가 다시 넣는다
        if self.big.is_some() {
            return Vec::new();
        }
        let inner = self.inner.borrow();
        let kinds = fold_kinds_for(inner.language());
        inner
            .tree()
            .map(|tree| extract_fold_ranges_in_range(tree, range, kinds))
            .unwrap_or_default()
    }
}

fn to_tree_sitter_edit(edit: BaseInputEdit) -> InputEdit {
    InputEdit {
        start_byte: edit.start_byte,
        old_end_byte: edit.old_end_byte,
        new_end_byte: edit.new_end_byte,
        start_position: Point::new(edit.start_position.row, edit.start_position.column),
        old_end_position: Point::new(edit.old_end_position.row, edit.old_end_position.column),
        new_end_position: Point::new(edit.new_end_position.row, edit.new_end_position.column),
    }
}

/// lumiStudio: 마크다운은 제목 구역·울타리 코드 블록·표·앞맺음만 접는다(목록·문단·인용·HTML 은 접기 후보가 아님 —
/// 한 항목마다 접기 단추가 붙던 문제). `None` 이면 예전처럼 3줄 이상의 모든 노드.
fn fold_kinds_for(language: &str) -> Option<&'static [&'static str]> {
    match language {
        "markdown" => Some(&["section", "fenced_code_block", "pipe_table", "minus_metadata", "plus_metadata"]),
        _ => None,
    }
}

fn extract_fold_ranges_in_range(
    tree: &tree_sitter::Tree,
    byte_range: Range<usize>,
    kinds: Option<&'static [&'static str]>,
) -> Vec<FoldRange> {
    fn collect(
        node: tree_sitter::Node,
        bytes: &Range<usize>,
        kinds: Option<&'static [&'static str]>,
        ranges: &mut Vec<FoldRange>,
    ) {
        if node.end_byte() <= bytes.start || node.start_byte() >= bytes.end {
            return;
        }
        let start = node.start_position().row;
        let end = node.end_position().row;
        if end.saturating_sub(start) < 2 {
            return;
        }
        if kinds.is_none_or(|k| k.contains(&node.kind())) {
            ranges.push(FoldRange::new(start, end));
        }
        children(node, bytes, kinds, ranges);
    }

    // lumiStudio: 편집 자리에 걸친 자식만 본다. 예전에는 단계마다 자식을 처음부터 끝까지 노드로 꺼내 견줬다 — 자식이 수십만 개인
    // 큰 문서(41 MB 마크다운)에서 글자마다 4 ms(2026-11-12 측정). 트리 커서로 편집 자리의 자식으로 바로 가서, 편집 끝을 넘으면 멈춘다.
    fn children(
        node: tree_sitter::Node,
        bytes: &Range<usize>,
        kinds: Option<&'static [&'static str]>,
        ranges: &mut Vec<FoldRange>,
    ) {
        let mut cursor = node.walk();
        if cursor.goto_first_child_for_byte(bytes.start).is_none() {
            return;
        }
        loop {
            let child = cursor.node();
            if child.start_byte() >= bytes.end {
                break;
            }
            if child.is_named() {
                collect(child, bytes, kinds, ranges);
            }
            if !cursor.goto_next_sibling() {
                break;
            }
        }
    }

    let root = tree.root_node();
    let mut ranges = Vec::new();
    children(root, &byte_range, kinds, &mut ranges);
    ranges.sort_by_key(|range| range.start_line);
    ranges.dedup_by_key(|range| range.start_line);
    ranges
}

// lumiStudio: 수정함 (2026-11-12) — 찾기를 켠 채 편집할 때 편집 둘레만 다시 찾는다(`SearchMatcher::apply_edit`·`update_at`, `search_after_edit`)
// lumiStudio: 수정함 (2026-11-17) — 대소문자 무시를 ASCII 밖 글자에도(`SearchQuery`, ASCII 검색어는 예전 그대로 Aho-Corasick)
use crate::input::InputModeKind;
use aho_corasick::AhoCorasick;
use gpui::{Context, Window};
use ropey::Rope;
use std::{ops::Range, rc::Rc};

use super::{
    InputBaseState, Replace, RopeExt as _, Search, movement::MoveDirection, state::ScrollPadding,
};

/// Stateful, presentation-independent search engine used by text inputs.
#[derive(Debug, Clone)]
pub struct SearchMatcher {
    text: Rope,
    /// lumiStudio: the editor text revision the matches belong to (`None`
    /// when the matcher was fed without one).
    rev: Option<u64>,
    pub(crate) query: Option<SearchQuery>,
    matched_ranges: Rc<Vec<Range<usize>>>,
    current_match_ix: usize,
    replacing: bool,
}

/// lumiStudio: the compiled query. An ASCII query (or a case-sensitive one)
/// stays on Aho-Corasick; a case-insensitive query with non-ASCII letters
/// (`é`, `Σ`, `П`) goes through a Unicode case-insensitive regex, because
/// Aho-Corasick only folds ASCII case.
#[derive(Debug, Clone)]
pub(crate) enum SearchQuery {
    Plain(AhoCorasick),
    Unicode { re: regex::bytes::Regex, max_len: usize },
}

impl SearchQuery {
    fn new(query: &str, case_insensitive: bool) -> Self {
        if case_insensitive && !query.is_ascii() {
            let re = regex::bytes::RegexBuilder::new(&regex::escape(query))
                .case_insensitive(true)
                .build()
                .expect("failed to build input search query");
            // Simple case folding maps one char to one char, each at most 4 bytes.
            return Self::Unicode { re, max_len: query.chars().count() * 4 };
        }
        Self::Plain(
            AhoCorasick::builder()
                .ascii_case_insensitive(case_insensitive)
                .build([query])
                .expect("failed to build input search query"),
        )
    }

    fn max_pattern_len(&self) -> usize {
        match self {
            Self::Plain(ac) => ac.max_pattern_len(),
            Self::Unicode { max_len, .. } => *max_len,
        }
    }

    fn find_ranges(&self, hay: &[u8]) -> Vec<Range<usize>> {
        match self {
            Self::Plain(ac) => ac.find_iter(hay).map(|m| m.range()).collect(),
            Self::Unicode { re, .. } => re.find_iter(hay).map(|m| m.range()).collect(),
        }
    }
}

/// One search over an input: the query, how the built-in panel shows it, and
/// its matches. Read it through [`InputBaseState::search_session`]; it is
/// written only through the input state's search methods, and it grows, so
/// build it with `Default` and do not destructure it exhaustively.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct SearchSession {
    /// The built-in search panel is showing.
    pub open: bool,
    pub replace_mode: bool,
    pub case_insensitive: bool,
    pub query: String,
    pub replacement: String,
    pub anchor_offset: Option<usize>,
    pub matcher: SearchMatcher,
    /// A search is in progress and its matches are highlighted: the panel is
    /// open, or a query was set without it and not closed since.
    active: bool,
}

impl Default for SearchSession {
    fn default() -> Self {
        Self {
            open: false,
            active: false,
            replace_mode: false,
            case_insensitive: true,
            query: String::new(),
            replacement: String::new(),
            anchor_offset: None,
            matcher: SearchMatcher::new(),
        }
    }
}

impl SearchSession {
    pub(crate) fn open(&mut self, replace_mode: bool, replaceable: bool) {
        self.open = true;
        self.active = true;
        self.replace_mode = replace_mode && replaceable;
    }

    /// Start a search without the built-in panel. A custom search UI drives
    /// the session through [`InputBaseState::set_search_query`], and the
    /// editor highlights the matches the same way it does for the panel.
    pub(crate) fn activate(&mut self) {
        self.active = true;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
        self.active = false;
    }

    /// Whether a search is in progress: the built-in panel is open, or a
    /// query was set without it and [`InputBaseState::close_search`] has not
    /// run since. Matches are highlighted while this holds.
    pub fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn update_query(&mut self, query: impl Into<String>, case_insensitive: bool) {
        let query = query.into();
        if self.query == query && self.case_insensitive == case_insensitive {
            return;
        }

        self.query = query;
        self.case_insensitive = case_insensitive;
        self.matcher.update_query(&self.query, case_insensitive);
    }
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Open the search session, or re-invoke it if it is already open.
    ///
    /// This is not idempotent: every call advances
    /// [`InputBaseState::search_activation_revision`], and the presentation
    /// layer answers that by re-focusing the search field and selecting its
    /// contents, the same as pressing the shortcut a second time. Call it from
    /// an action or another user gesture, never from a render pass or an
    /// observer that runs every frame — that would re-select the field under
    /// the user on every frame and make it impossible to type.
    pub fn open_search(&mut self, replace_mode: bool, cx: &mut Context<Self>) {
        if !self.searchable {
            return;
        }
        self.search_activation_revision = self.search_activation_revision.wrapping_add(1);
        self.search_session
            .open(replace_mode, self.is_replaceable());
        let selected = self.selected_text().to_string();
        let query = if selected.is_empty() {
            self.search_session.query.clone()
        } else {
            selected
        };
        let query_changed = query != self.search_session.query;
        // A retained query resumes its previous occurrence. Only a new query
        // is anchored to the current viewport.
        self.search_session.anchor_offset = if query_changed {
            self.last_layout
                .as_ref()
                .map(|layout| layout.visible_range_offset.start)
        } else {
            None
        };
        let case_insensitive = self.search_session.case_insensitive;
        self.search_session.update_query(query, case_insensitive);
        self.search_session.matcher.update_at(&self.text, self.text_revision);
        if query_changed && let Some(anchor) = self.search_session.anchor_offset {
            self.search_session.matcher.update_cursor_by_offset(anchor);
        }
        cx.notify();
    }

    pub fn search_session(&self) -> &SearchSession {
        &self.search_session
    }

    /// A counter that advances every time [`InputBaseState::open_search`] runs,
    /// including while the session is already open.
    ///
    /// Re-invoking search leaves the session itself identical, so a presentation
    /// layer that decides what to rebuild by comparing session state cannot see
    /// the second request. Fold this into that comparison to notice it.
    pub fn search_activation_revision(&self) -> u64 {
        self.search_activation_revision
    }

    #[doc(hidden)]
    pub fn set_search_replace_mode(&mut self, replace_mode: bool, cx: &mut Context<Self>) {
        self.search_session.replace_mode = replace_mode && self.is_replaceable();
        cx.notify();
    }

    /// Returns true if the search panel can replace the matches.
    ///
    /// This is false when the input is not `replaceable`, or when it is
    /// `disabled` or `readonly`.
    pub fn is_replaceable(&self) -> bool {
        self.replaceable && self.is_editable()
    }

    /// Set the search query and highlight its matches.
    ///
    /// This is the entry point for a custom search UI: it needs neither
    /// `searchable` nor the built-in panel. Navigate the matches with
    /// [`InputBaseState::next_search_match`] and
    /// [`InputBaseState::previous_search_match`], read the count and the
    /// current index from [`InputBaseState::search_session`], and end the
    /// search with [`InputBaseState::close_search`].
    pub fn set_search_query(
        &mut self,
        query: impl Into<String>,
        case_insensitive: bool,
        cx: &mut Context<Self>,
    ) {
        self.search_session.activate();
        self.search_session.update_query(query, case_insensitive);
        self.search_session.matcher.update_at(&self.text, self.text_revision);
        cx.notify();
    }

    /// End the search: hide the built-in panel and the match highlights. The
    /// query is kept so the next [`InputBaseState::open_search`] resumes it.
    pub fn close_search(&mut self, cx: &mut Context<Self>) {
        self.search_session.close();
        cx.notify();
    }

    pub fn next_search_match(&mut self, cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.sync_search_matcher();
        let range = self.search_session.matcher.next()?;
        // Match order does not describe viewport direction after a manual
        // scroll. Always allow search navigation to reveal the active match.
        self.scroll_to_with_padding(range.end, None, ScrollPadding::SurroundingLines, cx);
        Some(range)
    }

    pub fn previous_search_match(&mut self, cx: &mut Context<Self>) -> Option<Range<usize>> {
        self.sync_search_matcher();
        let range = self.search_session.matcher.next_back()?;
        // Match order does not describe viewport direction after a manual
        // scroll. Always allow search navigation to reveal the active match.
        self.scroll_to_with_padding(range.start, None, ScrollPadding::SurroundingLines, cx);
        Some(range)
    }

    /// Replace the current match and move on to the next one. Returns whether
    /// there was a match to replace.
    pub fn replace_current_search_match(
        &mut self,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_replaceable() {
            return false;
        }
        self.sync_search_matcher();
        let matcher = &mut self.search_session.matcher;
        let Some(range) = matcher
            .matched_ranges()
            .get(matcher.current_match_index())
            .cloned()
        else {
            return false;
        };
        let next = matcher.peek().unwrap_or_else(|| range.clone());
        let direction = matcher
            .has_next_without_wrap()
            .then_some(MoveDirection::Down);
        if direction.is_none() {
            matcher.set_current_match_index(0);
        }
        matcher.begin_replacement();
        let range_utf16 = self.range_to_utf16(&range);
        self.scroll_to(next.end, direction, cx);
        self.replace_text_in_range_silent(Some(range_utf16), replacement, window, cx);
        true
    }

    /// Replace every match. Returns how many were replaced.
    pub fn replace_all_search_matches(
        &mut self,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> usize {
        if !self.is_replaceable() {
            return 0;
        }
        self.sync_search_matcher();
        let ranges = self.search_session.matcher.matched_ranges();
        if ranges.is_empty() {
            return 0;
        }
        let mut text = self.text.clone();
        for range in ranges.iter().rev() {
            text.replace(range.clone(), replacement);
        }
        self.search_session.matcher.begin_replacement();
        let count = ranges.len();
        self.replace_text_in_range_silent(Some(0..self.text.len()), &text.to_string(), window, cx);
        self.scroll_to(0, Some(MoveDirection::Down), cx);
        count
    }

    /// Keep the matches in step with an edit. A closed search skips the scan:
    /// it copies and searches the whole document, and nothing reads the
    /// matches until the search is resumed or navigated, which sync first.
    pub(super) fn update_search(&mut self, _cx: &mut gpui::App) {
        if !self.search_session.is_active() {
            return;
        }
        self.sync_search_matcher();
    }

    /// Recompute the matches if the text changed since the last scan.
    fn sync_search_matcher(&mut self) {
        self.search_session.matcher.update_at(&self.text, self.text_revision);
    }

    /// lumiStudio: one edit was applied to the text — keep an active search in
    /// step by scanning around it instead of the whole document.
    pub(crate) fn search_after_edit(&mut self, range: &Range<usize>, new_len: usize) {
        if self.search_session.is_active() {
            self.search_session.matcher.apply_edit(range, new_len, &self.text, self.text_revision);
        }
    }

    /// An input that is not `searchable` leaves the shortcut to its
    /// ancestors, so a custom search UI can take it.
    pub(super) fn on_action_search(&mut self, _: &Search, _: &mut Window, cx: &mut Context<Self>) {
        if !self.searchable {
            cx.propagate();
            return;
        }
        self.open_search(false, cx);
    }

    pub(super) fn on_action_replace(
        &mut self,
        _: &Replace,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.searchable {
            cx.propagate();
            return;
        }
        self.open_search(true, cx);
    }
}

impl Default for SearchMatcher {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchMatcher {
    pub fn new() -> Self {
        Self {
            text: "".into(),
            rev: None,
            query: None,
            matched_ranges: Rc::new(Vec::new()),
            current_match_ix: 0,
            replacing: false,
        }
    }

    /// Update the source text and recompute matches.
    pub fn update(&mut self, text: &Rope) {
        if self.text.eq(text) {
            self.replacing = false;
            return;
        }
        self.text = text.clone();
        self.rev = None;
        self.update_matches();
    }

    /// lumiStudio: [`Self::update`] for an editor that numbers its text
    /// revisions. A matcher already at `rev` (kept in step by
    /// [`Self::apply_edit`]) returns at once, without comparing two big ropes.
    pub(crate) fn update_at(&mut self, text: &Rope, rev: u64) {
        if self.rev == Some(rev) {
            self.replacing = false;
            return;
        }
        self.update(text);
        self.rev = Some(rev);
    }

    /// lumiStudio: keep the matches in step with one edit (`range` replaced by
    /// `new_len` bytes, `text` and `rev` being the text after it) by scanning
    /// only around the edit.
    ///
    /// A full rescan stringifies and searches the whole document: 0.25 s per
    /// keystroke on a 41 MB document with the search open (2026-11-12,
    /// release). A match that does not touch the edit is still a match, so
    /// those before it are kept, those after it are shifted, and only the
    /// bytes within a pattern length of the edit are searched again.
    ///
    /// The result equals a full rescan except for patterns that overlap
    /// themselves (`aa` in `aaaa`), where the leftmost-first pairing of a full
    /// scan may differ after an edit inside such a run; overlapping matches
    /// are dropped so the ranges stay disjoint.
    pub(crate) fn apply_edit(&mut self, range: &Range<usize>, new_len: usize, text: &Rope, rev: u64) {
        let Some(query) = self.query.as_ref() else {
            self.text = text.clone();
            self.rev = Some(rev);
            return;
        };
        let pad = query.max_pattern_len().saturating_sub(1);
        let new_end = (range.start + new_len).min(text.len());
        // The slice to search again, on char boundaries.
        let mut lo = range.start.saturating_sub(pad).min(text.len());
        while lo > 0 && !text.is_char_boundary(lo) {
            lo -= 1;
        }
        let mut hi = (new_end + pad).min(text.len());
        while hi < text.len() && !text.is_char_boundary(hi) {
            hi += 1;
        }
        let delta = new_len as isize - range.len() as isize;
        let old = self.matched_ranges.clone();
        let mut ranges: Vec<Range<usize>> = Vec::with_capacity(old.len() + 1);
        // Matches that start before the searched slice end before the edit.
        let before = old.partition_point(|m| m.start < lo);
        ranges.extend(old[..before].iter().filter(|m| m.end <= range.start).cloned());
        let slice = text.slice(lo..hi).to_string();
        for found in query.find_ranges(slice.as_bytes()) {
            let m = found.start + lo..found.end + lo;
            // Only matches that begin before the end of the inserted text are
            // new here; later ones are old matches, shifted below.
            if m.start < new_end && ranges.last().is_none_or(|p| p.end <= m.start) {
                ranges.push(m);
            }
        }
        let after = old.partition_point(|m| m.start < range.end);
        for m in &old[after..] {
            let m = (m.start as isize + delta) as usize..(m.end as isize + delta) as usize;
            if ranges.last().is_none_or(|p| p.end <= m.start) {
                ranges.push(m);
            }
        }
        self.matched_ranges = Rc::new(ranges);
        self.current_match_ix = if self.is_empty() { 0 } else { self.current_match_ix.min(self.len() - 1) };
        self.replacing = false;
        self.text = text.clone();
        self.rev = Some(rev);
    }

    pub fn update_query(&mut self, query: &str, case_insensitive: bool) {
        self.query = (!query.is_empty()).then(|| SearchQuery::new(query, case_insensitive));
        self.update_matches();
    }

    pub fn matched_ranges(&self) -> Rc<Vec<Range<usize>>> {
        self.matched_ranges.clone()
    }

    pub fn current_match_index(&self) -> usize {
        self.current_match_ix
    }

    /// The index of the current match into [`SearchMatcher::matched_ranges`],
    /// `None` while there is no match.
    pub fn current(&self) -> Option<usize> {
        (!self.is_empty()).then_some(self.current_match_ix)
    }

    pub fn len(&self) -> usize {
        self.matched_ranges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.matched_ranges.is_empty()
    }

    /// `2/5`: the current match and the total, `0/0` without matches.
    pub fn label(&self) -> String {
        match self.current() {
            Some(ix) => format!("{}/{}", ix + 1, self.len()),
            None => "0/0".into(),
        }
    }

    fn peek(&self) -> Option<Range<usize>> {
        self.next_index()
            .and_then(|ix| self.matched_ranges.get(ix).cloned())
    }

    fn has_next_without_wrap(&self) -> bool {
        self.current_match_ix < self.matched_ranges.len().saturating_sub(1)
    }

    pub fn update_cursor_by_offset(&mut self, offset: usize) {
        for (ix, range) in self.matched_ranges.iter().enumerate() {
            self.current_match_ix = ix;
            if range.contains(&offset) || range.end >= offset {
                return;
            }
        }
    }

    /// Preserve the current logical match while a replacement mutates text.
    fn begin_replacement(&mut self) {
        self.replacing = true;
    }

    fn set_current_match_index(&mut self, index: usize) {
        self.current_match_ix = index.min(self.matched_ranges.len().saturating_sub(1));
    }

    fn next_index(&self) -> Option<usize> {
        if self.is_empty() {
            None
        } else if self.has_next_without_wrap() {
            Some(self.current_match_ix + 1)
        } else {
            Some(0)
        }
    }

    fn update_matches(&mut self) {
        let mut ranges = Vec::new();
        if let Some(query) = &self.query {
            let text = self.text.to_string();
            ranges.extend(query.find_ranges(text.as_bytes()));
        }
        self.matched_ranges = Rc::new(ranges);
        if !self.replacing || self.is_empty() {
            self.current_match_ix = 0;
        } else {
            self.current_match_ix = self.current_match_ix.min(self.len() - 1);
        }
        self.replacing = false;
    }
}

impl Iterator for SearchMatcher {
    type Item = Range<usize>;

    fn next(&mut self) -> Option<Self::Item> {
        let ix = self.next_index()?;
        self.current_match_ix = ix;
        self.matched_ranges.get(ix).cloned()
    }
}

impl DoubleEndedIterator for SearchMatcher {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.is_empty() {
            return None;
        }
        if self.current_match_ix == 0 {
            self.current_match_ix = self.len();
        }
        self.current_match_ix -= 1;
        self.matched_ranges.get(self.current_match_ix).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_navigates_and_preserves_replacement_position() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from("foo FOO foo"));
        matcher.update_query("foo", true);
        assert_eq!(&*matcher.matched_ranges(), &[0..3, 4..7, 8..11]);
        assert_eq!(matcher.next(), Some(4..7));
        assert_eq!(matcher.next_back(), Some(0..3));

        matcher.set_current_match_index(2);
        matcher.begin_replacement();
        matcher.update(&Rope::from("foo FOO bar"));
        assert_eq!(matcher.current_match_index(), 1);
    }

    /// lumiStudio: 편집 둘레만 다시 찾은 결과는 통째로 다시 찾은 결과와 같다(넣기·지우기·바꾸기, 한글, 걸친 일치).
    #[test]
    fn apply_edit_matches_a_full_rescan() {
        let text = "가나 foo 다라 Foo\nfoofoo 끝 fo o foo";
        let edits: Vec<(Range<usize>, &str)> = vec![
            (0..0, "foo "),
            (0..0, "x"),
            (text.find("foo").unwrap() + 1..text.find("foo").unwrap() + 1, "o"),
            (text.find("foo").unwrap()..text.find("foo").unwrap() + 3, ""),
            (text.find("fo o").unwrap() + 2..text.find("fo o").unwrap() + 3, ""),
            (text.find("Foo").unwrap()..text.find("Foo").unwrap() + 1, "g"),
            (text.find("foofoo").unwrap() + 3..text.find("foofoo").unwrap() + 3, " "),
            (text.len()..text.len(), "fo"),
            (text.len() - 1..text.len(), ""),
            (3..text.len() - 3, "foo"),
            (text.find('\n').unwrap()..text.find('\n').unwrap() + 1, "한글 foo"),
        ];
        for case_insensitive in [true, false] {
            for (range, insert) in &edits {
                let mut rope = Rope::from(text);
                let mut fast = SearchMatcher::new();
                fast.update_query("foo", case_insensitive);
                fast.update_at(&rope, 1);
                rope.replace(range.clone(), insert);
                fast.apply_edit(range, insert.len(), &rope, 2);
                let mut full = SearchMatcher::new();
                full.update_query("foo", case_insensitive);
                full.update(&rope);
                assert_eq!(&*fast.matched_ranges(), &*full.matched_ranges(), "{range:?} ← {insert:?} (대소문자 무시 {case_insensitive})");
                // 같은 판이면 다시 훑지 않는다
                fast.update_at(&rope, 2);
                assert_eq!(&*fast.matched_ranges(), &*full.matched_ranges());
                // 이어서 한 번 더
                rope.replace(0..0, "fo");
                fast.apply_edit(&(0..0), 2, &rope, 3);
                full.update(&rope);
                assert_eq!(&*fast.matched_ranges(), &*full.matched_ranges(), "둘째 편집 뒤 {range:?} ← {insert:?}");
            }
        }
    }

    /// lumiStudio: 대소문자 무시는 ASCII 밖(악센트 라틴·그리스·키릴)에도 듣는다. 구분할 때는 그대로 찾는다.
    #[test]
    fn case_insensitive_covers_non_ascii_letters() {
        let text = "Élan élan ÉLAN Σίσυφος σίσυφος Привет привет";
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from(text));
        matcher.update_query("élan", true);
        assert_eq!(matcher.len(), 3, "É/é");
        matcher.update_query("ΣΊΣΥΦΟΣ", true);
        assert_eq!(matcher.len(), 2, "그리스 문자");
        matcher.update_query("ПРИВЕТ", true);
        assert_eq!(matcher.len(), 2, "키릴 문자");
        matcher.update_query("élan", false);
        assert_eq!(&*matcher.matched_ranges(), &[text.find("élan").unwrap()..text.find("élan").unwrap() + "élan".len()]);
        // 편집 둘레만 다시 찾아도 같다
        let mut rope = Rope::from(text);
        let mut fast = SearchMatcher::new();
        fast.update_query("ÉLAN", true);
        fast.update_at(&rope, 1);
        rope.replace(0..0, "élan ");
        fast.apply_edit(&(0..0), "élan ".len(), &rope, 2);
        let mut full = SearchMatcher::new();
        full.update_query("ÉLAN", true);
        full.update(&rope);
        assert_eq!(full.len(), 4);
        assert_eq!(&*fast.matched_ranges(), &*full.matched_ranges());
    }

    #[test]
    fn next_wraps_to_start() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from(".....aaaaa.....aaaaa.....aaaaa"));
        matcher.update_query("aaaaa", false);
        matcher.set_current_match_index(2);
        assert_eq!(matcher.next(), Some(5..10));
    }

    #[test]
    fn a_query_set_without_the_panel_keeps_the_session_active_until_closed() {
        let mut session = SearchSession::default();
        assert!(!session.is_active());

        session.open(false, true);
        assert!(session.is_active());
        session.close();
        assert!(!session.is_active());

        // A custom search UI never opens the panel; setting a query is what
        // turns the match highlights on, and closing turns them off again.
        session.activate();
        assert!(session.is_active());
        assert!(!session.open);
        session.close();
        assert!(!session.is_active());
    }

    #[test]
    fn identical_query_keeps_the_current_match() {
        let mut session = SearchSession::default();
        session.update_query("foo", true);
        session.matcher.update(&Rope::from("foo bar foo baz foo"));
        session.matcher.update_cursor_by_offset(12);
        assert_eq!(session.matcher.current_match_index(), 2);

        // Reopening Find and the styled search panel's initial query echo both
        // update the session with the same query. Neither should reset the
        // previously active occurrence.
        session.update_query("foo", true);

        assert_eq!(session.matcher.current_match_index(), 2);
        assert_eq!(session.matcher.label(), "3/3");
    }

    #[test]
    fn replacement_keeps_current_match_index_on_next_match() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from("foo foo foo"));
        matcher.update_query("foo", true);
        assert_eq!(matcher.label(), "1/3");

        assert!(matcher.has_next_without_wrap());
        matcher.begin_replacement();
        matcher.update(&Rope::from("bar foo foo"));
        assert_eq!(matcher.current_match_index(), 0);
        assert_eq!(matcher.matched_ranges()[0], 4..7);
        assert_eq!(matcher.label(), "1/2");

        matcher.set_current_match_index(1);
        assert!(!matcher.has_next_without_wrap());
        matcher.set_current_match_index(0);
        matcher.begin_replacement();
        matcher.update(&Rope::from("bar foo bar"));
        assert_eq!(matcher.current_match_index(), 0);
        assert_eq!(matcher.matched_ranges()[0], 4..7);
        assert_eq!(matcher.label(), "1/1");
    }

    #[test]
    fn update_matches_clamps_current_match_index_while_replacing() {
        let mut matcher = SearchMatcher::new();
        matcher.update(&Rope::from("foo foo foo"));
        matcher.update_query("foo", true);
        matcher.set_current_match_index(2);
        matcher.begin_replacement();

        matcher.update(&Rope::from("foo xoo foo"));

        assert_eq!(matcher.len(), 2);
        assert_eq!(matcher.current_match_index(), 1);
        assert_eq!(matcher.label(), "2/2");
    }
}

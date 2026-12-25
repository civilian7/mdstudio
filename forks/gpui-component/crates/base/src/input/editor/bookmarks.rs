// lumiStudio: 새 파일 (2026-10-15) — 줄 북마크: 편집 따라가기, 거터 표식, 스크롤바 눈금 (SQLStudio)
//! 줄 북마크(IntelliJ Bookmarks 방식).
//!
//! - 북마크는 줄 하나와 선택적인 번호(0~9)다. [`DisplayMap`](crate::input::DisplayMap)이 갖고 편집마다
//!   따라간다([`adjust_bookmarks_for_edit`]): 편집 위 줄은 그대로, 아래 줄은 늘고 준 줄 수만큼 밀린다.
//!   통째로 지운 줄의 북마크는 사라지고, 줄 합침은 합친 줄로 간다. 바꾼 글 안에 지운 줄과 같은 내용
//!   (공백·대소문자 무시)이 있으면 그 줄로 옮긴다(포맷, 같은 글 다시 붙여넣기).
//! - 거터: 켜면([`InputBaseState::bookmark_gutter`]) 가장 왼쪽(줄 번호 앞)에 칸
//!   ([`BOOKMARK_GUTTER_WIDTH`])을 두고 표식을 그린다(번호가 있으면 숫자 상자, 없으면 리본).
//! - 스크롤바: 문서 안 위치에 짧은 눈금.
//! - 이동·목록·저장은 앱 몫이다([`InputBaseState::go_to_line`]이 접힌 곳을 펴고 캐럿을 옮긴다).

use std::ops::Range;

use gpui::{App, Bounds, Context, Font, FontWeight, Hsla, Pixels, TextAlign, TextRun, Window};
use gpui::{fill, point, px, size};
use ropey::Rope;

use super::{EditorMode, InputBaseState, Position, RopeExt as _};

/// 거터 북마크 칸 너비.
pub(crate) const BOOKMARK_GUTTER_WIDTH: Pixels = px(14.);

/// 줄 북마크 하나. `line`은 0부터, `number`는 1~99(번호 북마크).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LineBookmark {
    pub line: usize,
    pub number: Option<u8>,
}

impl LineBookmark {
    /// 번호 없는 북마크.
    pub fn new(line: usize) -> Self {
        Self { line, number: None }
    }

    /// 번호 북마크(`number`는 1~99, 벗어나면 번호 없음).
    pub fn numbered(line: usize, number: u8) -> Self {
        Self { line, number: (1..=99).contains(&number).then_some(number) }
    }
}

/// 북마크 색: 거터 표식 바탕·글자, 스크롤바 눈금.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BookmarkStyle {
    pub background: Hsla,
    pub foreground: Hsla,
    pub stripe: Hsla,
}

impl Default for BookmarkStyle {
    fn default() -> Self {
        Self {
            background: gpui::hsla(0.10, 0.9, 0.34, 1.0),
            foreground: gpui::white(),
            stripe: gpui::hsla(0.10, 0.9, 0.5, 1.0),
        }
    }
}

/// 편집기의 북마크 모음(줄 순서, 한 줄에 하나, 번호는 겹치지 않음).
#[derive(Debug, Default)]
pub(crate) struct Bookmarks {
    items: Vec<LineBookmark>,
    gutter: bool,
    style: Option<BookmarkStyle>,
    /// 모음이 바뀔 때마다(편집으로 밀린 것 포함) 하나씩 는다.
    revision: u64,
    /// 거터 북마크 칸 처리기(bookmark_click.rs).
    pub(crate) click: super::bookmark_click::BookmarkClick,
}

impl Bookmarks {
    pub(crate) fn items(&self) -> &[LineBookmark] {
        &self.items
    }

    pub(crate) fn gutter(&self) -> bool {
        self.gutter
    }

    pub(crate) fn style(&self) -> BookmarkStyle {
        self.style.unwrap_or_default()
    }

    pub(crate) fn get(&self, line: usize) -> Option<LineBookmark> {
        self.items
            .binary_search_by_key(&line, |b| b.line)
            .ok()
            .map(|i| self.items[i])
    }

    /// 그 줄의 북마크를 켜거나 끈다. 켜졌으면 `true`.
    pub(crate) fn toggle_line(&mut self, line: usize) -> bool {
        let mut items = self.items.clone();
        let on = match items.iter().position(|b| b.line == line) {
            Some(i) => {
                items.remove(i);
                false
            }
            None => {
                items.push(LineBookmark::new(line));
                true
            }
        };
        self.replace(items);
        on
    }

    fn replace(&mut self, items: Vec<LineBookmark>) {
        let items = normalize(items);
        if items != self.items {
            self.items = items;
            self.revision += 1;
        }
    }

    /// 편집 하나를 반영한다. `old_text`는 편집 전 글, `range`는 그 안의 바뀐 범위.
    pub(crate) fn adjust_for_edit(&mut self, old_text: &Rope, range: &Range<usize>, new_text: &str) {
        if self.items.is_empty() {
            return;
        }
        let items = adjust_bookmarks_for_edit(&self.items, old_text, range, new_text);
        self.replace(items);
    }
}

/// 줄 순서로 놓고 같은 줄은 하나로(번호 있는 쪽이 이긴다), 같은 번호는 앞의 것만 남긴다.
fn normalize(mut items: Vec<LineBookmark>) -> Vec<LineBookmark> {
    items.sort_by_key(|b| b.line);
    let mut out: Vec<LineBookmark> = Vec::with_capacity(items.len());
    for b in items {
        match out.last_mut() {
            Some(last) if last.line == b.line => {
                if last.number.is_none() {
                    last.number = b.number;
                }
            }
            _ => out.push(b),
        }
    }
    let mut used = [false; 10];
    for b in &mut out {
        if let Some(n) = b.number {
            let n = n as usize;
            if n > 9 || used[n] {
                b.number = None;
            } else {
                used[n] = true;
            }
        }
    }
    out
}

/// 비교용 줄 내용: 공백을 모두 빼고 소문자로(포맷이 띄어쓰기·대소문자를 바꿔도 같은 줄로 본다).
fn line_key(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect()
}

/// 편집 하나 뒤의 북마크. `old_text`는 편집 전 글, `range`는 그 안에서 `new_text`로 바뀐 바이트 범위.
///
/// 편집이 걸친 줄을 `s..=e`, 새 글의 줄바꿈 수를 `k`라 하면:
/// - `s` 위는 그대로, `e` 아래는 `k - (e - s)`만큼 민다.
/// - 한 줄 안 편집(`s == e`): 그 줄에 남는다. 줄 처음에 줄바꿈을 넣으면 내용을 따라 `s + k`로.
/// - 여러 줄 편집: `s` 줄은 앞부분이 남으면 그대로, 아니면 지워진 것. 사이 줄은 지워진 것.
///   `e` 줄은 뒷부분이 남거나 편집이 그 줄 처음에서 끝났으면(줄을 통째로 고른 삭제) `s + k`로, 아니면 지워진 것.
/// - 지워진 줄은 새 글 줄들(`s..=s + k`)에서 같은 내용(공백·대소문자 무시)을 찾으면 그 줄로 옮기고, 없으면 사라진다.
pub fn adjust_bookmarks_for_edit(
    items: &[LineBookmark],
    old_text: &Rope,
    range: &Range<usize>,
    new_text: &str,
) -> Vec<LineBookmark> {
    let len = old_text.len();
    let start = range.start.min(len);
    let end = range.end.min(len).max(start);
    let s = old_text.offset_to_point(start).row;
    let e = old_text.offset_to_point(end).row;
    let k = new_text.bytes().filter(|b| *b == b'\n').count();
    let shift = |line: usize| (line + k).saturating_sub(e - s);

    let mut out = Vec::with_capacity(items.len());
    let mut lost: Vec<LineBookmark> = Vec::new();
    for &b in items {
        let line = b.line;
        let mapped = if line < s {
            Some(line)
        } else if line > e {
            Some(shift(line))
        } else if s == e {
            let ls = old_text.line_start_offset(line);
            let le = old_text.line_end_offset(line);
            Some(if start == ls && end < le && k > 0 { s + k } else { s })
        } else if line == s {
            (start > old_text.line_start_offset(s)).then_some(s)
        } else if line == e {
            let ls = old_text.line_start_offset(e);
            let le = old_text.line_end_offset(e);
            (end == ls || end < le).then_some(s + k)
        } else {
            None
        };
        match mapped {
            Some(line) => out.push(LineBookmark { line, ..b }),
            None => lost.push(b),
        }
    }

    if !lost.is_empty() && !new_text.is_empty() {
        // 새 글의 줄들: s 줄 앞부분 + 새 글 + e 줄 뒷부분.
        let prefix = old_text.slice(old_text.line_start_offset(s)..start).to_string();
        let suffix = old_text.slice(end..old_text.line_end_offset(e)).to_string();
        let joined = format!("{prefix}{new_text}{suffix}");
        let new_keys: Vec<String> = joined.split('\n').map(line_key).collect();
        let mut taken = vec![false; new_keys.len()];
        for b in lost {
            let key = line_key(&old_text.slice_line(b.line).to_string());
            if key.is_empty() {
                continue;
            }
            if let Some(j) = (0..new_keys.len()).find(|&j| !taken[j] && new_keys[j] == key) {
                taken[j] = true;
                out.push(LineBookmark { line: s + j, ..b });
            }
        }
    }
    normalize(out)
}

/// `from_line`에서 다음(`forward`) 또는 앞 북마크 줄. 끝에 닿으면 반대쪽 끝으로 돈다.
/// `from_line`에만 북마크가 있으면 그 줄을 돌려준다.
pub fn next_bookmark_line(items: &[LineBookmark], from_line: usize, forward: bool) -> Option<usize> {
    if forward {
        items
            .iter()
            .find(|b| b.line > from_line)
            .or_else(|| items.first())
            .map(|b| b.line)
    } else {
        items
            .iter()
            .rev()
            .find(|b| b.line < from_line)
            .or_else(|| items.last())
            .map(|b| b.line)
    }
}

/// 거터 표식 하나를 그린다. `cell`은 북마크 칸 × 줄 높이.
pub(crate) fn paint_gutter_bookmark(
    cell: Bounds<Pixels>,
    number: Option<u8>,
    style: BookmarkStyle,
    font: &Font,
    text_size: Pixels,
    window: &mut Window,
    cx: &mut App,
) {
    let h = (cell.size.height - px(4.)).clamp(px(8.), px(15.));
    let top = cell.origin.y + (cell.size.height - h) / 2.;
    match number {
        Some(n) => {
            // 한 자리는 12px 상자, 두 자리(10~99)는 칸 가득·작은 글자
            let two = n >= 10;
            let w = if two { cell.size.width.min(px(14.)) } else { px(12.) };
            let left = cell.origin.x + (cell.size.width - w) / 2.;
            let rect = Bounds::new(point(left, top), size(w, h));
            window.paint_quad(fill(rect, style.background).corner_radii(px(2.)));
            let label: gpui::SharedString = n.to_string().into();
            let font = Font { weight: FontWeight::BOLD, ..font.clone() };
            let run = TextRun {
                len: label.len(),
                font,
                color: style.foreground,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(label, (text_size * if two { 0.66 } else { 0.8 }).max(px(7.)), &[run], None);
            let x = left + (w - shaped.width) / 2.;
            let _ = shaped.paint(point(x, top), h, TextAlign::Left, None, window, cx);
        }
        None => {
            // 리본: 위는 네모, 아래는 가운데가 들어간 꼬리.
            let w = px(9.);
            let left = cell.origin.x + (cell.size.width - w) / 2.;
            let (right, bottom) = (left + w, top + h);
            let mut builder = gpui::PathBuilder::fill();
            builder.move_to(point(left, top));
            builder.line_to(point(right, top));
            builder.line_to(point(right, bottom));
            builder.line_to(point(left + w / 2., bottom - px(3.5)));
            builder.line_to(point(left, bottom));
            builder.close();
            if let Ok(path) = builder.build() {
                window.paint_path(path, style.background);
            }
        }
    }
}

impl InputBaseState<EditorMode> {
    /// lumiStudio: 북마크 거터(가장 왼쪽, 줄 번호 앞 칸)와 스크롤바 눈금을 켠다. 기본은 꺼짐.
    /// 꺼져 있어도 북마크는 편집을 따라간다(보이지만 않는다).
    pub fn bookmark_gutter(mut self, enabled: bool) -> Self {
        self.display_map.bookmarks.gutter = enabled;
        self
    }

    /// lumiStudio: 북마크 거터를 실행 중에 켜거나 끈다.
    pub fn set_bookmark_gutter(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.display_map.bookmarks.gutter = enabled;
        cx.notify();
    }

    /// lumiStudio: 북마크 색(`None`이면 기본 주황).
    pub fn set_bookmark_style(&mut self, style: Option<BookmarkStyle>, cx: &mut Context<Self>) {
        if self.display_map.bookmarks.style != style {
            self.display_map.bookmarks.style = style;
            cx.notify();
        }
    }

    /// lumiStudio: 지금 북마크(줄 순서).
    pub fn bookmarks(&self) -> &[LineBookmark] {
        self.display_map.bookmarks.items()
    }

    /// lumiStudio: 북마크가 바뀔 때마다(편집으로 밀린 것 포함) 는다. 저장할 때를 알아내는 데 쓴다.
    pub fn bookmarks_revision(&self) -> u64 {
        self.display_map.bookmarks.revision
    }

    /// lumiStudio: 그 줄의 북마크.
    pub fn bookmark_at(&self, line: usize) -> Option<LineBookmark> {
        self.display_map.bookmarks.get(line)
    }

    /// lumiStudio: 북마크를 통째로 바꾼다(복원). 글 밖의 줄은 버린다.
    pub fn set_bookmarks(&mut self, items: Vec<LineBookmark>, cx: &mut Context<Self>) {
        let lines = self.text.lines_len();
        let items = items.into_iter().filter(|b| b.line < lines).collect();
        self.display_map.bookmarks.replace(items);
        cx.notify();
    }

    /// lumiStudio: 그 줄의 북마크를 켜거나 끈다. 켜졌으면 `true`.
    pub fn toggle_bookmark(&mut self, line: usize, cx: &mut Context<Self>) -> bool {
        if line >= self.text.lines_len() {
            return false;
        }
        let on = self.display_map.bookmarks.toggle_line(line);
        cx.notify();
        on
    }

    /// lumiStudio: 그 줄에 번호를 단다(북마크가 없으면 만든다). 같은 번호가 다른 줄에 있으면 옮겨 온다.
    /// `None`이면 번호만 뗀다.
    pub fn set_bookmark_number(&mut self, line: usize, number: Option<u8>, cx: &mut Context<Self>) {
        let number = number.filter(|n| (1..=99).contains(n));
        let mut items: Vec<LineBookmark> = self
            .bookmarks()
            .iter()
            .map(|b| match number {
                Some(n) if b.number == Some(n) && b.line != line => LineBookmark { number: None, ..*b },
                _ => *b,
            })
            .collect();
        match items.iter_mut().find(|b| b.line == line) {
            Some(b) => b.number = number,
            None => items.push(LineBookmark { line, number }),
        }
        self.set_bookmarks(items, cx);
    }

    /// lumiStudio: 그 줄의 북마크를 지운다. 있었으면 `true`.
    pub fn remove_bookmark(&mut self, line: usize, cx: &mut Context<Self>) -> bool {
        let mut items = self.bookmarks().to_vec();
        let before = items.len();
        items.retain(|b| b.line != line);
        let removed = items.len() != before;
        if removed {
            self.set_bookmarks(items, cx);
        }
        removed
    }

    /// lumiStudio: 북마크를 모두 지운다.
    pub fn clear_bookmarks(&mut self, cx: &mut Context<Self>) {
        self.set_bookmarks(Vec::new(), cx);
    }

    /// lumiStudio: 줄로 간다. 접혀 숨은 줄이면 덮은 접기를 펴고, 캐럿을 줄 처음에 두고 보이게 한다.
    pub fn go_to_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let line = line.min(self.text.lines_len().saturating_sub(1)) as u32;
        self.unfold_at(Position::new(line, 0), cx);
        self.set_cursor_position(Position::new(line, 0), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bm(lines: &[usize]) -> Vec<LineBookmark> {
        lines.iter().map(|&l| LineBookmark::new(l)).collect()
    }

    fn lines(items: &[LineBookmark]) -> Vec<usize> {
        items.iter().map(|b| b.line).collect()
    }

    /// `text`의 `range`를 `new`로 바꿨을 때 북마크 줄들.
    fn edit(text: &str, marks: &[usize], range: Range<usize>, new: &str) -> Vec<usize> {
        let rope = Rope::from(text);
        lines(&adjust_bookmarks_for_edit(&bm(marks), &rope, &range, new))
    }

    fn off(text: &str, line: usize) -> usize {
        Rope::from(text).line_start_offset(line)
    }

    const TEXT: &str = "a0\nb1\nc2\nd3\ne4\nf5";

    #[test]
    fn insert_and_delete_lines_shift_below() {
        // 1번 줄 끝에 줄 두 개 넣기: 0,1 그대로, 3 → 5
        let at = off(TEXT, 2) - 1;
        assert_eq!(edit(TEXT, &[0, 1, 3], at..at, "\nx\ny"), vec![0, 1, 5]);
        // 2~3번 줄 통째로 지우기(줄 처음 ~ 다음 줄 처음): 2,3 사라짐, 4 → 2
        let (a, b) = (off(TEXT, 2), off(TEXT, 4));
        assert_eq!(edit(TEXT, &[1, 2, 3, 4, 5], a..b, ""), vec![1, 2, 3]);
        // 위 편집은 아래만 민다
        assert_eq!(edit(TEXT, &[0], a..b, ""), vec![0]);
    }

    #[test]
    fn enter_at_line_start_follows_content() {
        let at = off(TEXT, 2);
        assert_eq!(edit(TEXT, &[2], at..at, "\n"), vec![3]);
        // 줄 가운데나 끝에서 Enter 는 그 줄에 남는다
        assert_eq!(edit(TEXT, &[2], at + 1..at + 1, "\n"), vec![2]);
        assert_eq!(edit(TEXT, &[2], at + 2..at + 2, "\n"), vec![2]);
        // 한 줄 안 글자 입력은 그대로
        assert_eq!(edit(TEXT, &[2], at..at, "xyz"), vec![2]);
    }

    #[test]
    fn join_lines_keeps_both_on_joined_line() {
        // 2번 줄 끝에서 Delete(줄바꿈 지우기): 3 → 2, 2 와 합쳐 하나
        let at = off(TEXT, 3) - 1;
        assert_eq!(edit(TEXT, &[3], at..at + 1, ""), vec![2]);
        let merged = adjust_bookmarks_for_edit(
            &[LineBookmark::new(2), LineBookmark::numbered(3, 4)],
            &Rope::from(TEXT),
            &(at..at + 1),
            "",
        );
        assert_eq!(merged, vec![LineBookmark::numbered(2, 4)]);
        // 빈 줄에서 Delete(그 줄의 줄바꿈 지우기)면 그 북마크는 사라진다(남는 앞부분이 없다)
        let t = "a\n\nb";
        assert_eq!(edit(t, &[1], 2..3, ""), Vec::<usize>::new());
        // 빈 줄 처음에서 Backspace(앞 줄의 줄바꿈 지우기)면 줄 합침처럼 앞 줄로 간다
        assert_eq!(edit(t, &[1], 1..2, ""), vec![0]);
    }

    #[test]
    fn deleting_last_line_removes_it() {
        // 4번 줄 끝 ~ 글 끝(마지막 줄 "f5" 와 앞 줄바꿈) 지우기
        let a = off(TEXT, 5) - 1;
        assert_eq!(edit(TEXT, &[4, 5], a..TEXT.len(), ""), vec![4]);
        // 줄 내용만 지우면(줄바꿈은 남김) 빈 줄로 남는다
        let (a, b) = (off(TEXT, 2), off(TEXT, 3) - 1);
        assert_eq!(edit(TEXT, &[2], a..b, ""), vec![2]);
    }

    #[test]
    fn whole_replace_relocates_by_content() {
        // 포맷처럼 글 전체를 바꿔도 같은 내용 줄을 찾아간다(공백·대소문자 무시)
        let text = "select a,b\nfrom t\nwhere x=1";
        let formatted = "SELECT\n  a, b\nFROM t\nWHERE x = 1";
        let out = adjust_bookmarks_for_edit(
            &[LineBookmark::numbered(1, 2), LineBookmark::new(2)],
            &Rope::from(text),
            &(0..text.len()),
            formatted,
        );
        assert_eq!(out, vec![LineBookmark::numbered(2, 2), LineBookmark::new(3)]);
        // 다른 글로 바꾸면 사라진다
        assert!(adjust_bookmarks_for_edit(&bm(&[0]), &Rope::from(text), &(0..text.len()), "x").is_empty());
    }

    #[test]
    fn paste_over_lines() {
        // 1~2번 줄을 골라(줄 처음 ~ 3번 줄 처음) 세 줄 붙여넣기: 1,2 사라지고 3 → 4
        let (a, b) = (off(TEXT, 1), off(TEXT, 3));
        assert_eq!(edit(TEXT, &[1, 2, 3], a..b, "p\nq\nr\n"), vec![4]);
        // 같은 줄을 다시 붙여넣으면 그 줄로 돌아온다
        assert_eq!(edit(TEXT, &[1, 2], a..b, "b1\nc2\n"), vec![1, 2]);
    }

    #[test]
    fn normalize_dedups_lines_and_numbers() {
        let out = normalize(vec![
            LineBookmark::numbered(5, 1),
            LineBookmark::new(2),
            LineBookmark::numbered(2, 3),
            LineBookmark::numbered(7, 1),
        ]);
        assert_eq!(
            out,
            vec![LineBookmark::numbered(2, 3), LineBookmark::numbered(5, 1), LineBookmark::new(7)]
        );
        assert_eq!(LineBookmark::numbered(0, 100).number, None);
        assert_eq!(LineBookmark::numbered(0, 0).number, None);
        assert_eq!(LineBookmark::numbered(0, 99).number, Some(99));
    }

    #[test]
    fn next_and_prev_cycle() {
        let items = bm(&[2, 5, 9]);
        assert_eq!(next_bookmark_line(&items, 0, true), Some(2));
        assert_eq!(next_bookmark_line(&items, 5, true), Some(9));
        assert_eq!(next_bookmark_line(&items, 9, true), Some(2));
        assert_eq!(next_bookmark_line(&items, 5, false), Some(2));
        assert_eq!(next_bookmark_line(&items, 2, false), Some(9));
        assert_eq!(next_bookmark_line(&items, 1, false), Some(9));
        assert_eq!(next_bookmark_line(&bm(&[4]), 4, true), Some(4));
        assert_eq!(next_bookmark_line(&[], 0, true), None);
    }
}

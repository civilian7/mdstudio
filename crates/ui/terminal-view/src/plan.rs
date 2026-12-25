//! 화면 복사본(`Frame`) → 그릴 조각. GPUI 를 모르는 순수 계산이라 시험할 수 있다.
//!
//! - 배경 조각: 같은 배경색이 이어진 칸 묶음(기본 배경은 그리지 않는다).
//! - 글자 조각: 같은 모양(색·굵기·기울임·밑줄·취소선)이 이어진 글자 묶음. 전각(한글·한자) 글자는 칸 폭이 달라
//!   따로 묶는다(글꼴이 칸 폭을 못 지켜도 칸 격자에 맞추려고 조각마다 칸 폭을 강제한다).

use gpui_kit::Hsla;
use lumi_terminal::{CellFlags, CursorInfo, CursorKind, Frame};

use super::palette::Palette;

/// 배경 한 조각.
#[derive(Clone, Debug, PartialEq)]
pub struct BgRun {
    pub row: usize,
    pub col: usize,
    pub cells: usize,
    pub color: Hsla,
}

/// 글자 한 조각.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    pub row: usize,
    pub col: usize,
    /// 차지하는 칸 수(전각은 글자당 2칸).
    pub cells: usize,
    pub text: String,
    pub fg: Hsla,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// 전각 글자 조각(글자당 2칸).
    pub wide: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub bgs: Vec<BgRun>,
    pub texts: Vec<TextRun>,
}

#[derive(Clone, Copy, PartialEq)]
struct Look {
    fg: Hsla,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    wide: bool,
}

/// 조각 계획. `cursor`는 지금 그릴 커서(깜빡임으로 꺼진 때는 `None`을 준다): 블록 커서 칸은 색을 뒤집는다.
pub fn plan(frame: &Frame, palette: &Palette, cursor: Option<CursorInfo>) -> Plan {
    let mut out = Plan::default();
    for row in 0..frame.rows {
        let mut bg_run: Option<(usize, usize, Hsla)> = None; // (시작 칸, 칸 수, 색)
        let mut text_run: Option<(usize, usize, Look, String, usize)> = None; // (시작 칸, 칸 수, 모양, 글, 뒤따르는 공백 칸)
        let flush_text = |run: &mut Option<(usize, usize, Look, String, usize)>, out: &mut Plan| {
            if let Some((col, cells, look, text, _)) = run.take() {
                out.texts.push(TextRun {
                    row,
                    col,
                    cells,
                    text,
                    fg: look.fg,
                    bold: look.bold,
                    italic: look.italic,
                    underline: look.underline,
                    strike: look.strike,
                    wide: look.wide,
                });
            }
        };
        for col in 0..frame.cols {
            let cell = frame.cell(col, row);
            if cell.flags.has(CellFlags::SPACER) {
                continue;
            }
            let (mut fg, mut bg) = (palette.resolve(cell.fg), palette.resolve(cell.bg));
            let mut default_bg = cell.bg == lumi_terminal::CellColor::Bg;
            if cell.flags.has(CellFlags::INVERSE) {
                std::mem::swap(&mut fg, &mut bg);
                default_bg = false;
            }
            if cell.flags.has(CellFlags::SELECTED) {
                bg = palette.selection;
                default_bg = false;
            }
            if cell.flags.has(CellFlags::CURRENT) {
                bg = palette.find_current;
                fg = palette.bg;
                default_bg = false;
            } else if cell.flags.has(CellFlags::MATCH) {
                bg = palette.find;
                default_bg = false;
            }
            if let Some(c) = cursor.filter(|c| c.row == row && c.col == col && c.kind == CursorKind::Block) {
                let _ = c;
                bg = palette.cursor;
                fg = palette.bg;
                default_bg = false;
            }
            if cell.flags.has(CellFlags::DIM) {
                fg.a *= 0.6;
            }
            if cell.flags.has(CellFlags::HIDDEN) {
                fg = bg;
            }
            let width = if cell.flags.has(CellFlags::WIDE) { 2 } else { 1 };

            // 배경
            match (&mut bg_run, default_bg) {
                (Some((_, n, color)), false) if *color == bg => *n += width,
                (run, false) => {
                    if let Some((start, n, color)) = run.take() {
                        out.bgs.push(BgRun { row, col: start, cells: n, color });
                    }
                    *run = Some((col, width, bg));
                }
                (run, true) => {
                    if let Some((start, n, color)) = run.take() {
                        out.bgs.push(BgRun { row, col: start, cells: n, color });
                    }
                }
            }

            // 글자
            let visible = cell.ch != ' ' && cell.ch != '\0' && cell.ch != '\t' || cell.flags.has(CellFlags::UNDERLINE) || cell.flags.has(CellFlags::STRIKE);
            let look = Look {
                fg,
                bold: cell.flags.has(CellFlags::BOLD),
                italic: cell.flags.has(CellFlags::ITALIC),
                underline: cell.flags.has(CellFlags::UNDERLINE),
                strike: cell.flags.has(CellFlags::STRIKE),
                wide: width == 2,
            };
            if !visible {
                // 보이는 글자가 없는 칸: 같은 모양 조각 안의 공백이면 이어 붙일 수 있게 센다
                match text_run.as_mut() {
                    Some((_, _, l, _, gap)) if !l.wide => *gap += 1,
                    Some(_) => flush_text(&mut text_run, &mut out),
                    None => {}
                }
                continue;
            }
            let ch = if cell.ch == '\0' { ' ' } else { cell.ch };
            let join = match &text_run {
                Some((_, _, l, _, _)) => *l == look,
                None => false,
            };
            if join {
                let (_, cells, _, text, gap) = text_run.as_mut().expect("join");
                for _ in 0..*gap {
                    text.push(' ');
                }
                *cells += *gap;
                *gap = 0;
                text.push(ch);
                if let Some(extra) = &cell.extra {
                    text.extend(extra.iter());
                }
                *cells += width;
            } else {
                flush_text(&mut text_run, &mut out);
                let mut text = String::new();
                text.push(ch);
                if let Some(extra) = &cell.extra {
                    text.extend(extra.iter());
                }
                text_run = Some((col, width, look, text, 0));
            }
        }
        if let Some((start, n, color)) = bg_run.take() {
            out.bgs.push(BgRun { row, col: start, cells: n, color });
        }
        flush_text(&mut text_run, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use lumi_terminal::{Cell, CellColor, CellFlags, Frame, Modes};

    use super::*;

    fn frame(cols: usize, rows: usize, put: impl Fn(usize, usize) -> Option<Cell>) -> Frame {
        let mut cells = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                cells.push(put(c, r).unwrap_or(Cell { ch: ' ', extra: None, fg: CellColor::Fg, bg: CellColor::Bg, flags: CellFlags::default() }));
            }
        }
        Frame { cols, rows, cells, cursor: None, display_offset: 0, history: 0, modes: Modes::default() }
    }

    fn cell(ch: char) -> Cell {
        Cell { ch, extra: None, fg: CellColor::Fg, bg: CellColor::Bg, flags: CellFlags::default() }
    }

    #[test]
    fn same_look_joins_across_spaces_and_trailing_blanks_are_dropped() {
        let p = Palette::fixed();
        let f = frame(10, 1, |c, _| match c {
            0 => Some(cell('a')),
            2 => Some(cell('b')),
            _ => None,
        });
        let plan = plan(&f, &p, None);
        assert_eq!(plan.texts.len(), 1);
        assert_eq!(plan.texts[0].text, "a b");
        assert_eq!((plan.texts[0].col, plan.texts[0].cells), (0, 3));
        assert!(plan.bgs.is_empty());
    }

    #[test]
    fn color_change_splits_runs() {
        let p = Palette::fixed();
        let f = frame(4, 1, |c, _| {
            let mut x = cell(if c < 2 { 'a' } else { 'b' });
            if c >= 2 {
                x.fg = CellColor::Ansi(1);
            }
            Some(x)
        });
        let plan = plan(&f, &p, None);
        assert_eq!(plan.texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["aa", "bb"]);
    }

    #[test]
    fn wide_characters_are_their_own_runs_with_two_cells_each() {
        let p = Palette::fixed();
        let mut wide = cell('한');
        wide.flags = flags(CellFlags::WIDE);
        let mut spacer = cell(' ');
        spacer.flags = flags(CellFlags::SPACER);
        let f = frame(8, 1, |c, _| match c {
            0 => Some(cell('x')),
            1 => Some(wide.clone()),
            2 => Some(spacer.clone()),
            3 => Some(wide.clone()),
            4 => Some(spacer.clone()),
            5 => Some(cell('y')),
            _ => None,
        });
        let plan = plan(&f, &p, None);
        let texts: Vec<_> = plan.texts.iter().map(|t| (t.text.as_str(), t.col, t.cells, t.wide)).collect();
        assert_eq!(texts, [("x", 0, 1, false), ("한한", 1, 4, true), ("y", 5, 1, false)]);
    }

    fn flags(bit: u16) -> CellFlags {
        CellFlags::from_bits(bit)
    }

    #[test]
    fn backgrounds_merge_and_default_background_is_skipped() {
        let p = Palette::fixed();
        let f = frame(6, 1, |c, _| {
            let mut x = cell('x');
            if (1..=3).contains(&c) {
                x.bg = CellColor::Ansi(4);
            }
            Some(x)
        });
        let plan = plan(&f, &p, None);
        assert_eq!(plan.bgs.len(), 1);
        assert_eq!((plan.bgs[0].col, plan.bgs[0].cells), (1, 3));
    }

    #[test]
    fn block_cursor_inverts_its_cell() {
        let p = Palette::fixed();
        let f = frame(3, 1, |c, _| (c == 1).then(|| cell('q')));
        let cur = CursorInfo { col: 1, row: 0, kind: CursorKind::Block };
        let plan = plan(&f, &p, Some(cur));
        assert_eq!(plan.bgs.len(), 1);
        assert_eq!(plan.bgs[0].color, p.cursor);
        assert_eq!(plan.texts[0].fg, p.bg);
    }
}

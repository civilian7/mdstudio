//! 괘선 그리기 모드의 속셈: 화살표로 지나간 칸에 가는 선 글자를 놓는다. 원본 COMPONENT `TextEditor.BoxDraw`
//! (`SCLineDirsOf`·`SCLineCharOf`·`SCSupportedDirs`·`SCPutAtColumn`)와 `TSCMarkdownSourceEditor.BoxDrawStep`.
//!
//! 원본 규칙:
//! - 글자를 「어느 쪽으로 이어지는가」로 되읽고, 있던 방향에 가는 방향을 더해 글자를 다시 고른다(교차에서 `┼`·`├`가 저절로).
//! - 가는 선 열한 글자만(굵은 선·두 줄 섞지 않음).
//! - 칸은 **화면 칸**(한글 두 칸, 원본 자 `md_studio_insert::width`).
//! - 되읽은 뒤 **이웃이 받쳐 주는 방향만** 남기고 시작한다(`─`는 좌우 둘 다로 읽히므로 그대로면 꺾을 때 `┌` 대신 `┬`).
//! - 놓을 때는 끼워 넣지 않고 덮어쓴다. 줄이 짧으면 공백으로 늘리고, 넓은 글자 한가운데면 그 글자를 공백 둘로 바꾼다.
//!   뒤쪽 공백은 털어 낸다.
//! - 아래로 나가려 하면 빈 줄을 하나 더 만든다(위·왼쪽 끝 밖은 아무 일도 하지 않는다). Shift = 지우기(늘리지 않음).

use md_studio_insert::width::char_width;

/// 선이 이어지는 쪽(비트).
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;

const CHARS: [(char, u8); 11] = [
    ('─', LEFT | RIGHT),
    ('│', UP | DOWN),
    ('┌', RIGHT | DOWN),
    ('┐', LEFT | DOWN),
    ('└', RIGHT | UP),
    ('┘', LEFT | UP),
    ('├', UP | DOWN | RIGHT),
    ('┤', UP | DOWN | LEFT),
    ('┬', LEFT | RIGHT | DOWN),
    ('┴', LEFT | RIGHT | UP),
    ('┼', LEFT | RIGHT | UP | DOWN),
];

/// 그 글자가 이어지는 쪽들.
pub fn dirs_of(c: char) -> u8 {
    CHARS.iter().find(|(ch, _)| *ch == c).map_or(0, |(_, d)| *d)
}

/// 방향들을 가진 선 글자(한쪽만이면 그 축의 줄, 없으면 공백).
pub fn char_of(dirs: u8) -> char {
    match dirs {
        0 => ' ',
        LEFT | RIGHT => '─',
        UP | DOWN => '│',
        d => CHARS.iter().find(|(_, x)| *x == d).map_or(' ', |(c, _)| *c),
    }
}

pub fn opposite(dir: u8) -> u8 {
    match dir {
        LEFT => RIGHT,
        RIGHT => LEFT,
        UP => DOWN,
        _ => UP,
    }
}

/// (글자 바이트 자리, 그 글자가 시작하는 칸, 글자) — 칸 `col`을 담은 글자. 줄보다 뒤면 `None`(그때 칸은 줄 폭).
fn find_cell(line: &str, col: usize) -> (Option<(usize, usize, char)>, usize) {
    let mut at = 0;
    for (i, c) in line.char_indices() {
        let w = char_width(c);
        if col >= at && col < at + w {
            return (Some((i, at, c)), at);
        }
        at += w;
    }
    (None, at)
}

/// 화면 칸의 글자(넓은 글자·줄 밖은 공백).
pub fn char_at_column(line: &str, col: usize) -> char {
    match find_cell(line, col).0 {
        Some((_, start, c)) if start == col && char_width(c) == 1 => c,
        _ => ' ',
    }
}

/// 글자 자리(바이트) → 화면 칸.
pub fn column_of(line: &str, byte: usize) -> usize {
    let mut col = 0;
    for (i, c) in line.char_indices() {
        if i >= byte {
            break;
        }
        col += char_width(c);
    }
    col
}

/// 화면 칸 → 글자 자리(바이트). 줄보다 뒤면 줄 끝.
pub fn byte_of_column(line: &str, col: usize) -> usize {
    match find_cell(line, col).0 {
        Some((i, _, _)) => i,
        None => line.len(),
    }
}

/// 칸에 글자를 덮어쓴다.
pub fn put_at_column(line: &str, col: usize, ch: char) -> String {
    let (cell, width) = find_cell(line, col);
    let out = match cell {
        None => format!("{line}{}{ch}", " ".repeat(col - width)),
        Some((i, start, c)) if char_width(c) != 1 => {
            let pair: String = if col == start { format!("{ch} ") } else { format!(" {ch}") };
            format!("{}{}{}", &line[..i], pair, &line[i + c.len_utf8()..])
        }
        Some((i, _, c)) => format!("{}{}{}", &line[..i], ch, &line[i + c.len_utf8()..]),
    };
    out.trim_end().to_string()
}

/// 이웃이 받쳐 주는 방향만.
pub fn supported(dirs: u8, left: char, right: char, up: char, down: char) -> u8 {
    let mut d = dirs;
    if dirs_of(left) & RIGHT == 0 {
        d &= !LEFT;
    }
    if dirs_of(right) & LEFT == 0 {
        d &= !RIGHT;
    }
    if dirs_of(up) & DOWN == 0 {
        d &= !UP;
    }
    if dirs_of(down) & UP == 0 {
        d &= !DOWN;
    }
    d
}

fn at(lines: &[String], line: isize, col: isize) -> char {
    if line < 0 || col < 0 {
        return ' ';
    }
    lines.get(line as usize).map_or(' ', |l| char_at_column(l, col as usize))
}

fn cell(lines: &mut [String], line: usize, col: usize, dir: u8, add: bool) {
    let (li, ci) = (line as isize, col as isize);
    let cur = dirs_of(char_at_column(&lines[line], col));
    let mut d = supported(cur, at(lines, li, ci - 1), at(lines, li, ci + 1), at(lines, li - 1, ci), at(lines, li + 1, ci));
    if add {
        d |= dir;
    } else {
        d &= !dir;
    }
    lines[line] = put_at_column(&lines[line], col, char_of(d));
}

/// 한 걸음 결과: 고친 줄들(같은 줄 수 또는 하나 더)과 새 캐럿(줄, 칸).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub lines: Vec<String>,
    pub line: usize,
    pub col: usize,
}

/// 캐럿(줄, 칸)에서 `dir` 쪽으로 한 걸음. 범위 밖이면 `None`(삼키되 아무 일도 안 함).
pub fn step(lines: &[String], line: usize, col: usize, dir: u8, erase: bool) -> Option<Step> {
    if lines.is_empty() || line >= lines.len() {
        return None;
    }
    let (to_line, to_col) = match dir {
        LEFT => (line as isize, col as isize - 1),
        RIGHT => (line as isize, col as isize + 1),
        UP => (line as isize - 1, col as isize),
        _ => (line as isize + 1, col as isize),
    };
    if to_col < 0 || to_line < 0 {
        return None;
    }
    let mut out = lines.to_vec();
    let grow = dir == DOWN && to_line as usize >= out.len() && !erase;
    if to_line as usize >= out.len() && !grow {
        return None;
    }
    if grow {
        out.push(String::new());
    }
    cell(&mut out, line, col, dir, !erase);
    cell(&mut out, to_line as usize, to_col as usize, opposite(dir), !erase);
    Some(Step { lines: out, line: to_line as usize, col: to_col as usize })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(moves: &[u8]) -> Vec<String> {
        let mut lines = vec![String::new()];
        let (mut l, mut c) = (0, 0);
        for &m in moves {
            let s = step(&lines, l, c, m, false).unwrap();
            lines = s.lines;
            l = s.line;
            c = s.col;
        }
        lines
    }

    #[test]
    fn box_corners() {
        let got = draw(&[RIGHT, RIGHT, DOWN, DOWN, LEFT, LEFT, UP, UP]);
        assert_eq!(got, vec!["┌─┐", "│ │", "└─┘"]);
    }

    #[test]
    fn crossing_makes_tee() {
        let lines = vec!["│".to_string(), "│".to_string(), "│".to_string()];
        let s = step(&lines, 1, 0, RIGHT, false).unwrap();
        assert_eq!(s.lines[1], "├─");
        assert_eq!((s.line, s.col), (1, 1));
    }

    #[test]
    fn erase_returns() {
        let lines = draw(&[RIGHT, RIGHT]);
        let s = step(&lines, 0, 2, LEFT, true).unwrap();
        assert_eq!(s.lines, vec!["──".to_string()]);
    }

    #[test]
    fn wide_char_split() {
        assert_eq!(put_at_column("가나", 1, '│'), " │나");
        assert_eq!(put_at_column("ab", 4, '─'), "ab  ─");
        assert_eq!(column_of("가a", 3), 2);
        assert_eq!(byte_of_column("가a", 2), 3);
    }
}

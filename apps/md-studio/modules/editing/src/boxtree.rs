//! 폴더 트리 그리기(` ```boxtree ` 코드 블록). 원본 `LumiMD.BoxTree` + `TMdDocTab.BoxTreeRange`·`DrawBoxTree`.
//!
//! - 사람은 들여쓰기만 적고 선은 기계가 그린다. 이미 그린 트리도 연결선을 벗겨 다시 읽는다(두 번 눌러도 같다).
//! - 깊이는 칸 수가 아니라 **상대**로 읽는다(앞 줄보다 더 들여썼으면 한 단 아래) — 2칸·4칸·탭이 섞여도 된다.
//! - 칸은 한글을 두 칸으로 센다. 빈 줄은 지우지 않는다(조상 스택도 건드리지 않는다).
//! - 벗겨 낼 앞머리는 공백으로 끝나야 하고 가로줄로 시작하지 않는다(`-foo`·`-- 두줄표.md` 같은 이름을 갉아먹지 않게).

use unicode_width::UnicodeWidthChar;

use crate::lines::{FenceStep, fence_steps, trim};

/// 이 기능을 켜는 울타리 언어 이름.
pub const FENCE_BOXTREE: &str = "boxtree";

/// 선 모양.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TreeStyle {
    /// 괘선 `├─ │ └─`(기본).
    #[default]
    Line,
    /// ASCII `+-- | \`--`(괘선 글리프가 없는 곳에 붙일 글).
    Ascii,
}

impl TreeStyle {
    /// 설정 값(`line`/`ascii`, 모르면 괘선).
    pub fn from_name(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("ascii") { TreeStyle::Ascii } else { TreeStyle::Line }
    }

    /// [가지, 막내, 이어짐, 빈칸]
    fn parts(self) -> [&'static str; 4] {
        match self {
            TreeStyle::Line => ["├─ ", "└─ ", "│  ", "   "],
            TreeStyle::Ascii => ["+-- ", "`-- ", "|   ", "    "],
        }
    }
}

const TAB_WIDTH: usize = 4;

/// 고정폭 칸 수(한글·전각 두 칸, 괘선 한 칸).
pub fn display_width(s: &str) -> usize {
    s.chars().map(|c| c.width().unwrap_or(0)).sum()
}

/// 탭을 탭 자리(칸 기준)까지 공백으로 편다.
pub fn expand_tabs(s: &str, width: usize) -> String {
    if !s.contains('\t') || width == 0 {
        return s.to_string();
    }
    let mut out = String::new();
    let mut col = 0;
    for c in s.chars() {
        if c == '\t' {
            let n = width - col % width;
            out.extend(std::iter::repeat_n(' ', n));
            col += n;
        } else {
            out.push(c);
            col += c.width().unwrap_or(0);
        }
    }
    out
}

fn is_mark(c: char) -> bool {
    matches!(c, ' ' | '\t' | '|' | '+' | '`' | '\\' | '-' | '─' | '│' | '├' | '└')
}

/// 줄을 (연결선·들여쓰기, 이름)으로.
fn split_prefix(line: &str) -> (&str, &str) {
    let mut end = line.char_indices().find(|(_, c)| !is_mark(*c)).map_or(line.len(), |(i, _)| i);
    // 공백으로 끝나지 않으면 이름의 일부였다 — 마지막 공백까지 물러선다
    while end > 0 && !line[..end].ends_with([' ', '\t']) {
        end = line[..end].char_indices().next_back().map_or(0, |(i, _)| i);
    }
    // 앞머리가 가로줄로 시작하면 연결선이 아니다 — 들여쓰기만 남긴다
    let first = line[..end].char_indices().find(|(_, c)| *c != ' ' && *c != '\t');
    if let Some((i, c)) = first
        && (c == '-' || c == '─')
    {
        end = i;
    }
    (&line[..end], line[end..].trim_end())
}

struct Node {
    name: String,
    depth: usize,
    last: bool,
    blank: bool,
}

fn read_nodes(text: &str) -> Vec<Node> {
    let mut open: Vec<usize> = Vec::new();
    md_studio_document::normalize_to_lf(text)
        .split('\n')
        .map(|l| {
            let flat = expand_tabs(l, TAB_WIDTH);
            let (prefix, name) = split_prefix(&flat);
            if name.is_empty() {
                return Node { name: String::new(), depth: 0, last: false, blank: true };
            }
            let col = display_width(prefix);
            while open.last().is_some_and(|&c| col <= c) {
                open.pop();
            }
            let depth = open.len();
            open.push(col);
            Node { name: name.to_string(), depth, last: false, blank: false }
        })
        .collect()
}

fn mark_last(nodes: &mut [Node]) {
    for i in 0..nodes.len() {
        if nodes[i].blank {
            continue;
        }
        let d = nodes[i].depth;
        let mut last = true;
        for n in nodes[i + 1..].iter().filter(|n| !n.blank) {
            if n.depth < d {
                break;
            }
            if n.depth == d {
                last = false;
                break;
            }
        }
        nodes[i].last = last;
    }
}

/// 들여쓰기로 적은 트리에 연결선을 그린다(줄 구분 `\n`).
pub fn draw_tree(text: &str, style: TreeStyle) -> String {
    let mut nodes = read_nodes(text);
    mark_last(&mut nodes);
    let [branch, last, pipe, gap] = style.parts();
    let mut ancestor_last: Vec<bool> = Vec::new();
    let out: Vec<String> = nodes
        .iter()
        .map(|n| {
            if n.blank {
                return String::new();
            }
            if ancestor_last.len() < n.depth + 1 {
                ancestor_last.resize(n.depth + 1, false);
            }
            let mut s = String::new();
            // 칸은 조상(1..d-1)의 것, 뿌리는 칸을 내지 않는다
            for l in 1..n.depth {
                s.push_str(if ancestor_last[l] { gap } else { pipe });
            }
            if n.depth > 0 {
                s.push_str(if n.last { last } else { branch });
            }
            s.push_str(&n.name);
            ancestor_last[n.depth] = n.last;
            s
        })
        .collect();
    out.join("\n")
}

/// 캐럿이 든 울타리 블록의 본문 줄 범위 `(첫 줄, 끝 줄)`(0부터). 블록이 없거나 본문이 비면 `None`.
/// 캐럿이 여는·닫는 울타리 줄에 있어도 그 블록이다.
pub fn fence_body_at(lines: &[&str], caret: usize) -> Option<(usize, usize, usize)> {
    let steps = fence_steps(lines);
    let mut open: Option<usize> = None;
    for (i, (step, _)) in steps.iter().enumerate() {
        match step {
            FenceStep::Open => open = Some(i),
            FenceStep::Close => {
                if let Some(o) = open.take()
                    && (o..=i).contains(&caret)
                {
                    return (i > o + 1).then_some((o, o + 1, i - 1));
                }
            }
            _ => {}
        }
    }
    // 닫히지 않은 블록은 문서 끝까지
    let o = open?;
    (caret >= o && lines.len() > o + 1).then_some((o, o + 1, lines.len() - 1))
}

/// 캐럿이 ` ```boxtree ` 블록 안이면 본문 범위.
pub fn boxtree_range_at(lines: &[&str], caret: usize) -> Option<(usize, usize)> {
    let (open, first, last) = fence_body_at(lines, caret)?;
    let info = trim(trim(lines[open]).trim_start_matches(['`', '~']));
    info.eq_ignore_ascii_case(FENCE_BOXTREE).then_some((first, last))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_relative_depth_and_is_idempotent() {
        let src = "project\n  src\n    main.rs\n    lib.rs\n  README.md";
        let drawn = draw_tree(src, TreeStyle::Line);
        assert_eq!(drawn, "project\n├─ src\n│  ├─ main.rs\n│  └─ lib.rs\n└─ README.md");
        assert_eq!(draw_tree(&drawn, TreeStyle::Line), drawn);
        // 4칸·탭 섞임도 같은 모양
        assert_eq!(draw_tree("project\n\tsrc\n\t\tmain.rs\n\t\tlib.rs\n    README.md", TreeStyle::Line), drawn);
        // 괘선 ↔ ASCII 다시 읽기
        let ascii = draw_tree(&drawn, TreeStyle::Ascii);
        assert_eq!(ascii, "project\n+-- src\n|   +-- main.rs\n|   `-- lib.rs\n`-- README.md");
        assert_eq!(draw_tree(&ascii, TreeStyle::Line), drawn);
    }

    #[test]
    fn names_with_dashes_and_blank_lines_survive() {
        let drawn = draw_tree("root\n  -foo\n\n  -- 두줄표.md", TreeStyle::Line);
        assert_eq!(drawn, "root\n├─ -foo\n\n└─ -- 두줄표.md");
        assert_eq!(display_width("한글a"), 5);
    }

    #[test]
    fn finds_the_boxtree_block_around_the_caret() {
        let lines = ["text", "```boxtree", "a", "  b", "```", "```js", "x", "```"];
        assert_eq!(boxtree_range_at(&lines, 2), Some((2, 3)));
        assert_eq!(boxtree_range_at(&lines, 1), Some((2, 3)));
        assert_eq!(boxtree_range_at(&lines, 6), None);
        assert_eq!(boxtree_range_at(&lines, 0), None);
        assert_eq!(fence_body_at(&lines, 6), Some((5, 6, 6)));
    }
}

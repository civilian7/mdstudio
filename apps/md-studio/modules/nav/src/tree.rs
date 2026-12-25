//! 편집 영역 나누기의 배치 나무(원본 `LumiMD.GroupTree`).
//!
//! - 잎 = 편집 그룹 하나(번호), 갈래 = 좌우(`h`)·위아래(`v`)로 둘씩 나눈 자리. 비율은 앞(왼쪽·위) 몫, 0.1~0.9.
//! - 글 표기: 잎 `g번호`, 갈래 `h(비율,앞,뒤)`·`v(비율,앞,뒤)`. 비율은 소수 넷째 자리까지(뒤 0 은 뗀다).
//! - 읽을 때: 빈칸·대문자는 받아 주고, 범위 밖 비율(NaN 포함)은 0.5. 같은 번호 둘·뒤에 남는 글·그룹 상한(16) 넘음은 거절.
//! - 자리 나누기는 반올림(Delphi `Round` = 은행가)·양쪽 최소 크기(넉넉할 때만)를 지킨다.
//! - 끌어 놓을 자리: 본문 가장자리 4분의 1 띠면 그쪽으로 나누기, 가운데면 그 그룹에 합류. 모서리에서 같으면 좌우가 이긴다.

/// 그룹 상한(원본 `MD_MAX_GROUPS`).
pub const MAX_GROUPS: usize = 16;
const DEFAULT_RATIO: f64 = 0.5;
const MIN_RATIO: f64 = 0.1;
const MAX_RATIO: f64 = 0.9;
/// 가장자리 띠의 몫.
const EDGE_BAND: f64 = 0.25;

/// 나눌 쪽(새 그룹이 서는 자리).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// 탭을 끌어 놓을 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    None,
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

impl Zone {
    pub fn name(self) -> &'static str {
        match self {
            Zone::None => "none",
            Zone::Center => "center",
            Zone::Left => "left",
            Zone::Right => "right",
            Zone::Top => "top",
            Zone::Bottom => "bottom",
        }
    }

    /// 나누는 자리면 그 쪽.
    pub fn side(self) -> Option<Side> {
        match self {
            Zone::Left => Some(Side::Left),
            Zone::Right => Some(Side::Right),
            Zone::Top => Some(Side::Top),
            Zone::Bottom => Some(Side::Bottom),
            _ => None,
        }
    }
}

/// 정수 사각형(왼, 위, 오른, 아래 — 오른·아래는 포함하지 않음).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self { left, top, right, bottom }
    }
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// 나무 마디.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Leaf(u32),
    /// `row` 면 좌우 갈래(세로 선), 아니면 위아래.
    Split { row: bool, ratio: f64, first: Box<Node>, second: Box<Node> },
}

fn normal_ratio(r: f64) -> f64 {
    if r.is_nan() || !(MIN_RATIO..=MAX_RATIO).contains(&r) { DEFAULT_RATIO } else { r }
}

fn ratio_text(r: f64) -> String {
    let s = format!("{r:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() { "0".into() } else { s.to_string() }
}

/// 분할선 하나. `path` 는 뿌리에서 그 갈래까지(`false` = 앞, `true` = 뒤).
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub path: Vec<bool>,
    pub rect: Rect,
    /// 갈래 전체 자리.
    pub span: Rect,
    /// 세로 선(좌우로 끈다).
    pub vertical: bool,
}

/// 편집 그룹의 배치 나무.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupTree {
    root: Node,
}

impl GroupTree {
    /// 그룹 하나짜리.
    pub fn new(id: u32) -> Self {
        Self { root: Node::Leaf(id) }
    }

    pub fn root(&self) -> &Node {
        &self.root
    }

    pub fn contains(&self, id: u32) -> bool {
        self.leaf_ids().contains(&id)
    }

    /// 잎 번호들, 왼쪽·위에서부터.
    pub fn leaf_ids(&self) -> Vec<u32> {
        fn walk(n: &Node, out: &mut Vec<u32>) {
            match n {
                Node::Leaf(id) => out.push(*id),
                Node::Split { first, second, .. } => {
                    walk(first, out);
                    walk(second, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut out);
        out
    }

    pub fn leaf_count(&self) -> usize {
        self.leaf_ids().len()
    }

    /// 그룹을 나눈다(새 잎 `new_id` 를 `side` 쪽에). 없는 번호·이미 있는 새 번호면 `false`.
    pub fn split(&mut self, id: u32, side: Side, new_id: u32) -> bool {
        if !self.contains(id) || self.contains(new_id) {
            return false;
        }
        fn go(n: &mut Node, id: u32, side: Side, new_id: u32) -> bool {
            match n {
                Node::Leaf(x) if *x == id => {
                    let old = Box::new(Node::Leaf(id));
                    let new = Box::new(Node::Leaf(new_id));
                    let (row, first, second) = match side {
                        Side::Left => (true, new, old),
                        Side::Right => (true, old, new),
                        Side::Top => (false, new, old),
                        Side::Bottom => (false, old, new),
                    };
                    *n = Node::Split { row, ratio: DEFAULT_RATIO, first, second };
                    true
                }
                Node::Leaf(_) => false,
                Node::Split { first, second, .. } => go(first, id, side, new_id) || go(second, id, side, new_id),
            }
        }
        go(&mut self.root, id, side, new_id)
    }

    /// 그룹을 빼고 짝이 갈래 자리를 물려받는다. 없는 번호·마지막 그룹이면 `false`.
    pub fn remove(&mut self, id: u32) -> bool {
        if matches!(self.root, Node::Leaf(_)) {
            return false;
        }
        fn go(n: &mut Node, id: u32) -> bool {
            let Node::Split { first, second, .. } = n else { return false };
            let take = if matches!(**first, Node::Leaf(x) if x == id) {
                Some(std::mem::replace(&mut **second, Node::Leaf(0)))
            } else if matches!(**second, Node::Leaf(x) if x == id) {
                Some(std::mem::replace(&mut **first, Node::Leaf(0)))
            } else {
                None
            };
            if let Some(sibling) = take {
                *n = sibling;
                return true;
            }
            go(first, id) || go(second, id)
        }
        go(&mut self.root, id)
    }

    /// 잎 번호를 차례대로 갈아 끼운다. 수가 다르면 `false`.
    pub fn remap_leaves(&mut self, ids: &[u32]) -> bool {
        if ids.len() != self.leaf_count() {
            return false;
        }
        fn go(n: &mut Node, ids: &[u32], at: &mut usize) {
            match n {
                Node::Leaf(x) => {
                    *x = ids[*at];
                    *at += 1;
                }
                Node::Split { first, second, .. } => {
                    go(first, ids, at);
                    go(second, ids, at);
                }
            }
        }
        let mut at = 0;
        go(&mut self.root, ids, &mut at);
        true
    }

    /// 글 표기. `indexed` 면 잎 번호를 왼쪽·위에서부터 0.. 로 다시 매긴다.
    pub fn to_text(&self, indexed: bool) -> String {
        fn go(n: &Node, indexed: bool, at: &mut u32) -> String {
            match n {
                Node::Leaf(id) => {
                    let id = if indexed {
                        *at += 1;
                        *at - 1
                    } else {
                        *id
                    };
                    format!("g{id}")
                }
                Node::Split { row, ratio, first, second } => {
                    let a = go(first, indexed, at);
                    let b = go(second, indexed, at);
                    format!("{}({},{a},{b})", if *row { 'h' } else { 'v' }, ratio_text(*ratio))
                }
            }
        }
        let mut at = 0;
        go(&self.root, indexed, &mut at)
    }

    /// 글 표기를 읽는다(받을 수 없으면 `None`).
    pub fn parse(text: &str) -> Option<Self> {
        let chars: Vec<char> = text.chars().collect();
        let mut p = Parser { s: &chars, pos: 0, ids: Vec::new() };
        let root = p.node(0)?;
        p.skip();
        if p.pos < chars.len() || p.ids.len() > MAX_GROUPS {
            return None;
        }
        Some(Self { root })
    }

    /// 자리를 나눈다: 그룹마다 사각형, 갈래마다 분할선(잎 차례·갈래 먼저 차례).
    pub fn layout(&self, bounds: Rect, bar: i32, min: i32) -> (Vec<(u32, Rect)>, Vec<Bar>) {
        fn first_len(avail: i32, ratio: f64, min: i32) -> i32 {
            let mut r = (avail as f64 * ratio).round_ties_even() as i32;
            if avail >= 2 * min {
                r = r.clamp(min, avail - min);
            }
            r.clamp(0, avail.max(0))
        }
        fn place(n: &Node, rect: Rect, bar: i32, min: i32, path: &mut Vec<bool>, groups: &mut Vec<(u32, Rect)>, bars: &mut Vec<Bar>) {
            match n {
                Node::Leaf(id) => groups.push((*id, rect)),
                Node::Split { row, ratio, first, second } => {
                    let (mut a, mut b) = (rect, rect);
                    let line;
                    if *row {
                        let size = first_len(rect.width() - bar, *ratio, min);
                        a.right = rect.left + size;
                        line = Rect::new(a.right, rect.top, a.right + bar, rect.bottom);
                        b.left = line.right;
                    } else {
                        let size = first_len(rect.height() - bar, *ratio, min);
                        a.bottom = rect.top + size;
                        line = Rect::new(rect.left, a.bottom, rect.right, a.bottom + bar);
                        b.top = line.bottom;
                    }
                    bars.push(Bar { path: path.clone(), rect: line, span: rect, vertical: *row });
                    path.push(false);
                    place(first, a, bar, min, path, groups, bars);
                    path.pop();
                    path.push(true);
                    place(second, b, bar, min, path, groups, bars);
                    path.pop();
                }
            }
        }
        let (mut groups, mut bars) = (Vec::new(), Vec::new());
        place(&self.root, bounds, bar, min, &mut Vec::new(), &mut groups, &mut bars);
        (groups, bars)
    }

    /// 분할선을 `pos`(그 축의 좌표)로 옮긴다 — 비율은 저장 범위(0.1~0.9)로 당긴다.
    pub fn set_bar_position(&mut self, bar: &Bar, pos: i32, bar_size: i32, min: i32) {
        let (avail, mut first) =
            if bar.vertical { (bar.span.width() - bar_size, pos - bar.span.left) } else { (bar.span.height() - bar_size, pos - bar.span.top) };
        if avail <= 0 {
            return;
        }
        if avail >= 2 * min {
            first = first.clamp(min, avail - min);
        }
        self.set_ratio_at(&bar.path, (first as f64 / avail as f64).clamp(MIN_RATIO, MAX_RATIO));
    }

    /// 그 갈래의 비율을 바로 고친다(화면이 비율로 끌 때). 범위로 당긴다.
    pub fn set_ratio_at(&mut self, path: &[bool], value: f64) {
        let mut n = &mut self.root;
        for &second in path {
            match n {
                Node::Split { first, second: s, .. } => n = if second { s } else { first },
                Node::Leaf(_) => return,
            }
        }
        if let Node::Split { ratio, .. } = n {
            *ratio = if value.is_nan() { DEFAULT_RATIO } else { value.clamp(MIN_RATIO, MAX_RATIO) };
        }
    }
}

struct Parser<'a> {
    s: &'a [char],
    pos: usize,
    ids: Vec<u32>,
}

impl Parser<'_> {
    fn skip(&mut self) {
        while self.s.get(self.pos) == Some(&' ') {
            self.pos += 1;
        }
    }
    fn expect(&mut self, c: char) -> bool {
        self.skip();
        if self.s.get(self.pos) == Some(&c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }
    fn token(&mut self) -> String {
        self.skip();
        let start = self.pos;
        while self.s.get(self.pos).is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')) {
            self.pos += 1;
        }
        self.s[start..self.pos].iter().collect()
    }
    fn node(&mut self, depth: usize) -> Option<Node> {
        self.skip();
        // 손으로 고친 설정이 끝없이 깊으면 스택이 넘친다 — 그룹 상한보다 깊을 수는 없다
        if depth > MAX_GROUPS {
            return None;
        }
        let tag = *self.s.get(self.pos)?;
        self.pos += 1;
        match tag {
            'g' | 'G' => {
                let id: u32 = self.token().parse().ok()?;
                if self.ids.contains(&id) {
                    return None;
                }
                self.ids.push(id);
                Some(Node::Leaf(id))
            }
            'h' | 'H' | 'v' | 'V' => {
                if !self.expect('(') {
                    return None;
                }
                let ratio: f64 = self.token().parse().ok()?;
                if !self.expect(',') {
                    return None;
                }
                let first = self.node(depth + 1)?;
                if !self.expect(',') {
                    return None;
                }
                let second = self.node(depth + 1)?;
                if !self.expect(')') {
                    return None;
                }
                Some(Node::Split { row: matches!(tag, 'h' | 'H'), ratio: normal_ratio(ratio), first: Box::new(first), second: Box::new(second) })
            }
            _ => None,
        }
    }
}

/// 본문 안 그 점이 어느 끌어 놓을 자리인가.
pub fn drop_zone_at(body: Rect, x: i32, y: i32) -> Zone {
    if body.is_empty() || !body.contains(x, y) {
        return Zone::None;
    }
    let left = (x - body.left) as f64 / body.width() as f64;
    let top = (y - body.top) as f64 / body.height() as f64;
    let (right, bottom) = (1.0 - left, 1.0 - top);
    let nearest = left.min(right).min(top.min(bottom));
    if nearest >= EDGE_BAND {
        return Zone::Center;
    }
    if nearest == left {
        Zone::Left
    } else if nearest == right {
        Zone::Right
    } else if nearest == top {
        Zone::Top
    } else {
        Zone::Bottom
    }
}

/// 끌어 놓을 자리의 미리 보기 사각형(나누면 반쪽).
pub fn drop_preview(body: Rect, zone: Zone) -> Rect {
    let mut r = body;
    match zone {
        Zone::None => return Rect::default(),
        Zone::Left => r.right = body.left + body.width() / 2,
        Zone::Right => r.left = body.left + body.width() / 2,
        Zone::Top => r.bottom = body.top + body.height() / 2,
        Zone::Bottom => r.top = body.top + body.height() / 2,
        Zone::Center => {}
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_remove_round_trip() {
        let mut t = GroupTree::new(0);
        assert!(t.split(0, Side::Right, 1));
        assert!(t.split(1, Side::Bottom, 2));
        assert_eq!(t.to_text(false), "h(0.5,g0,v(0.5,g1,g2))");
        assert!(t.remove(0));
        assert_eq!(t.to_text(false), "v(0.5,g1,g2)");
        assert!(t.remove(2));
        assert!(!t.remove(1));
    }

    #[test]
    fn ratio_text_trims() {
        assert_eq!(ratio_text(0.5), "0.5");
        assert_eq!(ratio_text(0.75166), "0.7517");
        assert_eq!(ratio_text(0.25), "0.25");
    }
}

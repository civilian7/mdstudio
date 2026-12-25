//! 맨 위 블록 지도: 미리보기(포크 TextView)는 문서의 맨 위 블록 하나를 목록 항목 하나로 그린다.
//! 같은 파서·같은 옵션으로 맨 위 블록의 원문 줄을 알아 두면 원문 줄 ↔ 미리보기 항목을 오갈 수 있다.
//!
//! 원본 `PreviewSync` 는 줄 번호를 그대로 넘기지 않고 제목을 넘겼다(웹 페이지와 블록 규칙이 다를 수 있어서).
//! 여기는 미리보기가 **같은 markdown-rs 로 같은 옵션**을 써서 블록 차례가 같다 — 그래서 블록 번호로 맞춘다.
//! 차례가 어긋나면(블록 수가 다르면) 부르는 쪽이 비율로 떨어진다([`BlockMap::len`]을 견준다).

use markdown::mdast::Node;

/// 맨 위 블록 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// 원문 바이트 범위.
    pub start: usize,
    pub end: usize,
    /// 원문 줄(0부터, 끝 줄 포함).
    pub first_line: usize,
    pub last_line: usize,
}

/// 문서의 맨 위 블록들.
#[derive(Clone, Debug, Default)]
pub struct BlockMap {
    blocks: Vec<Block>,
}

impl BlockMap {
    pub fn build(text: &str) -> Self {
        crate::safe::parse(text).map(|root| Self::from_root(&root)).unwrap_or_default()
    }

    /// 이미 파싱한 루트에서 만든다(블록 지도와 각주 표가 한 번의 파싱을 나눠 쓴다).
    pub fn from_root(root: &Node) -> Self {
        let Node::Root(root) = root else {
            return Self::default();
        };
        let blocks = root
            .children
            .iter()
            .filter_map(|n| {
                let p = n.position()?;
                Some(Block {
                    start: p.start.offset,
                    end: p.end.offset,
                    first_line: p.start.line.saturating_sub(1),
                    // 끝 자리가 줄 처음(열 1)이면 그 줄은 블록에 들지 않는다
                    last_line: if p.end.column == 1 && p.end.line > p.start.line { p.end.line - 2 } else { p.end.line - 1 },
                })
            })
            .collect();
        Self { blocks }
    }

    /// 이미 만든 블록들로(미리보기 창의 항목 ↔ 문서 줄 표, [`crate::view_window`]). 줄 차례대로여야 한다.
    pub fn from_blocks(blocks: Vec<Block>) -> Self {
        Self { blocks }
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// 원문 줄 → (블록 번호, 블록 안 비율 0..1). 블록 사이 빈 줄이면 다음 블록의 처음.
    /// 마지막 블록 뒤면 마지막 블록의 끝(비율 1).
    pub fn block_for_line(&self, line: usize) -> Option<(usize, f32)> {
        if self.blocks.is_empty() {
            return None;
        }
        let ix = self.blocks.partition_point(|b| b.last_line < line);
        if ix >= self.blocks.len() {
            return Some((self.blocks.len() - 1, 1.0));
        }
        let b = &self.blocks[ix];
        if line < b.first_line {
            return Some((ix, 0.0));
        }
        let span = (b.last_line - b.first_line + 1) as f32;
        Some((ix, ((line - b.first_line) as f32 / span).clamp(0.0, 1.0)))
    }

    /// 블록 번호 + 비율 → 원문 줄.
    pub fn line_for_block(&self, ix: usize, frac: f32) -> Option<usize> {
        let b = self.blocks.get(ix)?;
        let span = (b.last_line - b.first_line) as f32;
        Some(b.first_line + (span * frac.clamp(0.0, 1.0)).round() as usize)
    }

    /// 바이트 자리 → 그 자리가 든 블록 번호.
    pub fn block_at_offset(&self, offset: usize) -> Option<usize> {
        let ix = self.blocks.partition_point(|b| b.end <= offset);
        (ix < self.blocks.len()).then_some(ix)
    }
}

/// 바이트 자리 → 줄(0부터).
pub fn line_of_offset(text: &str, offset: usize) -> usize {
    let mut end = offset.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].bytes().filter(|&b| b == b'\n').count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "---\ntitle: x\n---\n\n# 제목\n\n문단 하나\n둘째 줄\n\n- a\n- b\n\n```rust\nfn f() {}\n```\n";

    #[test]
    fn blocks_follow_top_level_nodes() {
        let m = BlockMap::build(DOC);
        // 앞맺음, 제목, 문단, 목록, 코드
        assert_eq!(m.len(), 5);
        assert_eq!((m.blocks()[0].first_line, m.blocks()[0].last_line), (0, 2));
        assert_eq!((m.blocks()[2].first_line, m.blocks()[2].last_line), (6, 7));
        assert_eq!((m.blocks()[4].first_line, m.blocks()[4].last_line), (12, 14));
    }

    #[test]
    fn line_to_block_and_back() {
        let m = BlockMap::build(DOC);
        assert_eq!(m.block_for_line(4), Some((1, 0.0)));
        // 빈 줄 5 → 다음 블록(문단)의 처음
        assert_eq!(m.block_for_line(5), Some((2, 0.0)));
        assert_eq!(m.block_for_line(7), Some((2, 0.5)));
        assert_eq!(m.block_for_line(99), Some((4, 1.0)));
        assert_eq!(m.line_for_block(2, 1.0), Some(7));
        assert_eq!(m.line_for_block(4, 0.0), Some(12));
        assert_eq!(m.line_for_block(9, 0.0), None);
    }

    #[test]
    fn offsets_map_to_blocks_and_lines() {
        let m = BlockMap::build(DOC);
        let at = DOC.find("둘째").unwrap();
        assert_eq!(m.block_at_offset(at), Some(2));
        assert_eq!(line_of_offset(DOC, at), 7);
        assert_eq!(line_of_offset(DOC, at + 1), 7); // 글자 가운데도 안전
        assert!(BlockMap::build("").is_empty());
    }

    #[test]
    fn footnote_definitions_and_math_are_their_own_blocks() {
        let m = BlockMap::build("문단[^1]\n\n[^1]: 각주\n\n$$\nx^2\n$$\n");
        assert_eq!(m.len(), 3);
    }
}

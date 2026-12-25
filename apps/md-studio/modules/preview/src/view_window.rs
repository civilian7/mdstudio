//! 미리보기 창의 **구간 보기**: 큰 문서는 편집기에 보이는 줄 둘레 구간만 미리보기(포크 TextView)에 넣고, 위·아래 먼 부분은
//! 줄 수 × 어림 높이의 빈 칸(```` ```lumi-spacer ```` 블록, 앱 확장이 빈 칸으로 그린다)으로 둔다. 그래서 파싱·배치 비용이 문서
//! 크기와 무관하고, 스크롤 막대 길이·자리는 문서 전체를 어림한 그대로다.
//!
//! 자를 자리는 각주 번호와 같은 [`SegmentIndex`](안전한 시작 줄)를 쓴다 — 구간 텍스트를 따로 파싱해도 그 줄들의 맨 위
//! 블록은 문서 전체를 파싱한 것과 같다(시험 `views_match_whole_parse`). 빈 칸 블록은 앞뒤에 빈 줄을 두고 0열에서 시작하므로
//! 구간의 블록을 바꾸지 않는다. 문서의 참조 정의(`[이름]: 주소`·각주 `[^이름]:`)는 구간 밖에 있어도 구간 안 `[이름]` 이 참조로
//! 읽히도록 **진짜 정의 줄**을 숨김 칸에 붙인다(링크 주소가 맞게). 각주 정의는 이름만(`[^이름]: x`, 번호는 앱이 문서 전체로
//! 센다). 숨김 칸 블록은 앱이 그리지 않는다([`ViewPlan::hidden`]).
//!
//! 미리보기 항목(맨 위 블록) 하나하나가 문서의 어느 줄인지는 [`ViewPlan::blocks`](문서 줄 기준 [`BlockMap`])가 알려 준다 —
//! 빈 칸 블록은 그 빈 칸이 대신하는 줄 전체라서, 스크롤 막대로 먼 곳에 가면 그 비율의 줄로 편집기를 굴리고 앱이 그 둘레로
//! 구간을 다시 만든다.

use std::ops::Range;

use crate::blocks::{Block, BlockMap};
use crate::segment::{Segment, SegmentIndex};

/// 빈 칸 블록의 울타리 언어(값 = 높이 px).
pub const SPACER_LANG: &str = "lumi-spacer";

/// 이보다 작은 문서는 예전처럼 통째로 그린다(작은 문서는 통째가 빠르고 선택·찾기가 문서 전체에 걸린다).
pub const MIN_BYTES: usize = 256 * 1024;

/// 표 줄(`|` 로 시작)이 이만큼(바이트) 넘으면 작은 문서도 구간 보기로 — 표 파싱은 글보다 열 배 넘게 느리다(표 266 KB 0.7초,
/// 글 322 KB 0.05초). 통째로 두면 고칠 때마다 그만큼 미리보기가 늦다.
pub const TABLE_MIN_BYTES: usize = 48 * 1024;

/// 큰 표 안에서 자를 때 보이는 줄 위아래로 넓히는 줄 수([`MARGIN_LINES`] 보다 좁게 — 행마다 파싱이 비싸다).
pub const TABLE_MARGIN_LINES: usize = 200;

/// 줄이 이만큼 넘으면 작은 문서도 구간 보기로 — markdown-rs 는 줄 수에 대해 몇 제곱으로 느리다(짧은 줄 2만 개 약 0.7초,
/// 4만 개 약 3초 — 릴리스, docs/93 재점검). 보통 글(줄 40바이트 남짓)은 이 줄 수 전에 [`MIN_BYTES`] 에 닿는다.
pub const MIN_LINES: usize = 24_000;

/// 이 글을 구간 보기로 그릴 것인가: 큰 문서([`MIN_BYTES`] 이상)·줄이 많은 문서([`MIN_LINES`])이거나 표가 많은 문서([`TABLE_MIN_BYTES`]).
pub fn wants_window(text: &str) -> bool {
    if text.len() >= MIN_BYTES {
        return true;
    }
    if text.len() >= MIN_LINES && text.bytes().filter(|&b| b == b'\n').count() >= MIN_LINES {
        return true;
    }
    if text.len() < TABLE_MIN_BYTES {
        return false;
    }
    let mut bytes = 0;
    for l in text.split('\n') {
        if l.as_bytes().first() == Some(&b'|') {
            bytes += l.len() + 1;
            if bytes >= TABLE_MIN_BYTES {
                return true;
            }
        }
    }
    false
}

/// 보이는 줄 위아래로 넓히는 줄 수(미리보기는 편집기보다 한 줄이 짧게 그려질 수 있어 화면 여럿 분량).
pub const MARGIN_LINES: usize = 300;

/// 맨 윗줄이 구간 끝에서 이만큼 안쪽이면 구간을 다시 만들지 않는다.
pub const SLACK_LINES: usize = 100;

/// 어림 높이(문서 한 줄 = 몇 px)의 처음 값. 그려 본 구간으로 고친다.
pub const DEFAULT_PX_PER_LINE: f32 = 14.0;

/// 숨김 칸 각주 정의의 본문(앱 확장이 이 본문의 각주 정의는 그리지 않는다 — 구간 안 `[^이름]` 이 각주 참조로 읽히게만).
pub const HIDDEN_FOOTNOTE: &str = "lumi-hidden-footnote";

/// 미리보기에 넣을 글과 자리 표.
#[derive(Clone, Debug, Default)]
pub struct ViewPlan {
    /// TextView 에 넣을 글.
    pub text: String,
    /// 문서에서 보이는 구간.
    pub seg: Segment,
    /// `text` 안 구간의 바이트 범위.
    pub seg_view: Range<usize>,
    /// `text` 안 구간 첫 줄(0부터).
    pub seg_view_line: usize,
    /// `text` 안 숨김 칸(붙인 참조 정의) 바이트 범위(없으면 빈 범위).
    pub hidden: Range<usize>,
    /// 미리보기 항목마다 문서 줄·바이트(빈 칸은 대신하는 줄 전체).
    pub blocks: BlockMap,
    /// 문서 줄 수.
    pub doc_lines: usize,
    /// 문서 바이트 수.
    pub doc_len: usize,
    /// 빈 칸 높이를 셀 때 쓴 한 줄 높이.
    pub px_per_line: f32,
}

fn spacer(lines: usize, px_per_line: f32) -> String {
    format!("```{SPACER_LANG}\n{:.1}\n```\n\n", lines as f32 * px_per_line)
}

/// 빈 칸 블록 값 → 높이 px.
pub fn spacer_height(value: &str) -> Option<f32> {
    value.trim().parse::<f32>().ok().filter(|h| h.is_finite() && *h >= 0.0)
}

/// 문서의 참조 정의 줄들을 숨김 칸 글로(링크는 원래 줄, 각주·주소 없는 줄은 이름만).
fn defs_text(doc: &str, index: &SegmentIndex) -> String {
    let mut out = String::new();
    for &l in index.def_lines() {
        let r = index.byte_range(l as usize..l as usize + 1);
        let line = doc.get(r).unwrap_or("").trim_end_matches(['\n', '\r']);
        let t = line.trim_start_matches([' ', '>']);
        let Some(close) = t.find("]:") else { continue };
        let label = &t[..close + 1];
        // 각주 정의 뒤 줄은 그 정의의 게으른 이어짐이 되므로 정의마다 빈 줄로 띄운다
        if label.starts_with("[^") {
            out.push_str(label);
            out.push_str(": ");
            out.push_str(HIDDEN_FOOTNOTE);
            out.push_str("\n\n");
        } else if t[close + 2..].trim().is_empty() {
            out.push_str(label);
            out.push_str(": x\n\n");
        } else {
            out.push_str(t);
            out.push_str("\n\n");
        }
    }
    out
}

/// 구간과 표 자르기: `head` = 구간이 큰 표의 본문 행에서 시작한다(그 표의 머리 줄 — 머리·구분 줄을 구간 앞에 옮겨 쓴다),
/// `tail` = 구간이 표 행 앞에서 끝난다(뒤 빈 칸과 빈 줄로 띄운다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Cut {
    pub seg: Segment,
    pub head: Option<usize>,
    pub tail: bool,
}

/// 맨윗줄 `top` 둘레의 구간. 안전한 경계로 맞춘 구간이 큰 표 때문에 멀리까지 넓어졌으면 표 행 경계에서 자른다.
pub fn cut_around(index: &SegmentIndex, top: usize, rows: usize) -> Cut {
    let seg = segment_around(index, top, rows);
    let n = index.line_count();
    let top = top.min(n.saturating_sub(1));
    let want_start = top.saturating_sub(TABLE_MARGIN_LINES);
    let want_end = (top + rows.max(1) + TABLE_MARGIN_LINES).min(n);
    let (mut start, mut end, mut head, mut tail) = (seg.start_line, seg.end_line, None, false);
    if start + SLACK_LINES < want_start
        && let Some((h, _)) = index.table_row_at(want_start)
        && h >= start
    {
        start = want_start;
        head = Some(h);
    }
    if end > want_end + SLACK_LINES && want_end > start && index.table_row_at(want_end).is_some() {
        end = want_end;
        tail = true;
    }
    if head.is_none() && !tail {
        return Cut { seg, head: None, tail: false };
    }
    Cut { seg: index.lines_segment(start..end), head, tail }
}

/// 맨윗줄 `top` 둘레를 미리보기 글로([`cut_around`] + [`plan_cut`]).
pub fn plan_around(doc: &str, index: &SegmentIndex, top: usize, rows: usize, px_per_line: f32) -> ViewPlan {
    plan_cut(doc, index, cut_around(index, top, rows), px_per_line)
}

/// 문서 `doc`(그 표 `index`)의 `seg` 구간을 미리보기 글로.
pub fn plan(doc: &str, index: &SegmentIndex, seg: Segment, px_per_line: f32) -> ViewPlan {
    plan_cut(doc, index, Cut { seg, head: None, tail: false }, px_per_line)
}

/// [`plan`] 과 같되 표 행 경계에서 자른 구간도 받는다.
pub fn plan_cut(doc: &str, index: &SegmentIndex, cut: Cut, px_per_line: f32) -> ViewPlan {
    let seg = cut.seg;
    let n = index.line_count();
    // 홀로 선 `\r` 은 미리보기 파싱처럼 공백으로(앱은 이미 바꾼 글을 준다 — `prepared`; 구간 끝 `\r` 뒤에 붙인 줄 바꿈이 CRLF 가
    // 되지 않게 붙이기 전에)
    let slice = crate::safe::lone_cr_to_space(doc.get(seg.start_byte..seg.end_byte.min(doc.len())).unwrap_or(""));
    let defs = defs_text(doc, index);
    let mut text = String::with_capacity(slice.len() + defs.len() + 128);
    let mut hidden = 0..0;
    if seg.start_line > 0 {
        if !defs.is_empty() {
            text.push_str(&defs);
            hidden = 0..text.len();
        }
        text.push_str(&spacer(seg.start_line, px_per_line));
    }
    // 표 본문 행에서 시작하면 그 표의 머리·구분 줄을 앞에 옮겨 쓴다(행들이 표로 읽히게). 이 두 줄에서 시작하는 항목(잘린 표)은
    // 구간 첫 줄에서 시작하는 것으로 친다
    let mut head = 0..0;
    if let Some(h) = cut.head.filter(|_| seg.start_line > 0) {
        let at = text.len();
        text.push_str(doc.get(index.byte_range(h..h + 2)).unwrap_or(""));
        head = at..text.len();
    }
    let seg_view_line = text.matches('\n').count();
    let start = text.len();
    text.push_str(&slice);
    let seg_view = start..text.len();
    let at_end = seg.end_line >= n;
    if !at_end {
        if cut.tail {
            // 표 행 뒤에 바로 울타리가 오지 않게(행 뒤 빈 줄에서 표가 끝난다)
            if !text.ends_with('\n') {
                text.push('\n');
            }
            text.push('\n');
        }
        text.push_str(&spacer(n - seg.end_line, px_per_line));
    }
    if seg.start_line == 0 && !defs.is_empty() && !at_end {
        if !text.is_empty() {
            while !text.ends_with("\n\n") {
                text.push('\n');
            }
        }
        let at = text.len();
        text.push_str(&defs);
        hidden = at..text.len();
    }
    // 포크 TextView 는 이 글을 그대로 파싱한다 — 옮겨 쓴 표 머리 줄 안의 홀로 선 `\r` 도 공백으로
    crate::safe::clear_lone_cr(&mut text);
    let view = crate::safe::parse(&text).map(|r| BlockMap::from_root(&r)).unwrap_or_default();
    let last = n.saturating_sub(1);
    let blocks = view
        .blocks()
        .iter()
        .map(|b| {
            if hidden.contains(&b.start) {
                if hidden.start == 0 {
                    Block { start: 0, end: 0, first_line: 0, last_line: 0 }
                } else {
                    Block { start: doc.len(), end: doc.len(), first_line: last, last_line: last }
                }
            } else if head.contains(&b.start) {
                Block {
                    start: seg.start_byte,
                    end: b.end.clamp(seg_view.start, seg_view.end) - seg_view.start + seg.start_byte,
                    first_line: seg.start_line,
                    last_line: (b.last_line.max(seg_view_line) - seg_view_line + seg.start_line).min(last),
                }
            } else if b.start < seg_view.start {
                Block { start: 0, end: seg.start_byte, first_line: 0, last_line: seg.start_line.saturating_sub(1) }
            } else if b.start < seg_view.end || (at_end && b.start == seg_view.end) {
                let shift = |v: usize| v.min(seg_view.end) - seg_view.start + seg.start_byte;
                Block {
                    start: shift(b.start),
                    end: shift(b.end),
                    first_line: b.first_line - seg_view_line + seg.start_line,
                    last_line: (b.last_line - seg_view_line + seg.start_line).min(last),
                }
            } else {
                Block { start: seg.end_byte, end: doc.len(), first_line: seg.end_line, last_line: last }
            }
        })
        .collect();
    ViewPlan { text, seg, seg_view, seg_view_line, hidden, blocks: BlockMap::from_blocks(blocks), doc_lines: n, doc_len: doc.len(), px_per_line }
}

/// 맨윗줄 `top` 둘레의 구간(보이는 줄 = `top` 부터 `rows` 줄).
pub fn segment_around(index: &SegmentIndex, top: usize, rows: usize) -> Segment {
    index.block_segment_for(top..top + rows.max(1), MARGIN_LINES)
}

impl ViewPlan {
    /// 미리보기 글 자리 → 문서 자리(구간 밖·빈 칸·숨김 칸이면 `None`).
    pub fn doc_offset(&self, view: usize) -> Option<usize> {
        (self.seg_view.start <= view && view <= self.seg_view.end).then(|| view - self.seg_view.start + self.seg.start_byte)
    }

    /// 문서 줄 `line` 이 구간 안에, 끝에서 `slack` 줄 넘게 안쪽에 있다(문서 처음·끝 쪽 구간 끝은 따지지 않는다).
    pub fn covers(&self, line: usize, slack: usize) -> bool {
        let s = &self.seg;
        let top_ok = s.start_line == 0 || line >= s.start_line + slack;
        let bottom_ok = s.end_line >= self.doc_lines || line + slack < s.end_line;
        s.lines().contains(&line) && top_ok && bottom_ok
    }

    /// 그려 본 높이로 한 줄 높이를 어림한다: `segment_px` = 구간 블록들을 그린 높이 합.
    pub fn measured_px_per_line(&self, segment_px: f32) -> Option<f32> {
        let lines = self.seg.end_line - self.seg.start_line;
        (lines >= 20 && segment_px.is_finite() && segment_px > 0.0).then(|| (segment_px / lines as f32).clamp(2.0, 400.0))
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use markdown::mdast::Node;

    fn strip(n: &mut Node) {
        n.position_set(None);
        if let Some(c) = n.children_mut() {
            for x in c {
                strip(x);
            }
        }
    }

    fn top_nodes(text: &str) -> Vec<Node> {
        match crate::safe::parse(text) {
            Some(Node::Root(r)) => r.children,
            _ => Vec::new(),
        }
    }

    /// 구간의 맨 위 블록(위치 뺀 나무)·항목 표가 문서 전체 파싱의 그 줄들과 같다.
    fn check_view(doc: &str, idx: &SegmentIndex, seg: Segment) {
        let p = plan(doc, idx, seg, 10.0);
        assert!(crate::safe::parse(&p.text).is_some(), "문서가 파싱되면 보기도 파싱된다 {seg:?}\n{doc}\n---\n{}", p.text);
        let whole: Vec<Node> = top_nodes(doc)
            .into_iter()
            .filter(|n| n.position().is_some_and(|q| seg.lines().contains(&(q.start.line - 1))))
            .map(|mut n| {
                strip(&mut n);
                n
            })
            .collect();
        let view: Vec<Node> = top_nodes(&p.text)
            .into_iter()
            .filter(|n| n.position().is_some_and(|q| p.seg_view.contains(&q.start.offset)))
            .map(|mut n| {
                strip(&mut n);
                n
            })
            .collect();
        assert_eq!(view, whole, "구간 {seg:?}\n--- 문서 ---\n{doc}\n--- 보기 ---\n{}", p.text);
        // 항목 표: 구간 안 항목은 문서 전체의 블록 지도와 같은 줄·바이트
        let wm = BlockMap::build(doc);
        let want: Vec<&Block> = wm.blocks().iter().filter(|b| seg.lines().contains(&b.first_line)).collect();
        let got: Vec<&Block> = p.blocks.blocks().iter().filter(|b| b.end > b.start && b.start >= seg.start_byte && b.start < seg.end_byte.max(seg.start_byte + 1)).collect();
        // 끝 바이트는 컨테이너(각주 정의 등) 뒤 빈 줄 처리에 따라 1 바이트 다를 수 있다(markdown-rs 위치 규칙) — 처음·줄로 견준다
        let key = |b: &&Block| (b.start, b.first_line, b.last_line);
        assert_eq!(got.iter().map(key).collect::<Vec<_>>(), want.iter().map(key).collect::<Vec<_>>(), "항목 표 {seg:?}\n{doc}");
        // 항목 표는 줄 차례(동기화가 이분 탐색한다)
        assert!(p.blocks.blocks().windows(2).all(|w| w[0].last_line <= w[1].last_line), "{:?}", p.blocks);
        // 빈 칸 블록 수: 위·아래 먼 부분이 있을 때만
        let spacers = top_nodes(&p.text).iter().filter(|n| matches!(n, Node::Code(c) if c.lang.as_deref() == Some(SPACER_LANG))).count();
        assert_eq!(spacers, usize::from(seg.start_line > 0) + usize::from(seg.end_line < idx.line_count()));
    }

    /// 문서의 참조 정의 이름(소문자, 차례대로) — 문서 전체 파싱과 표가 다르면 `None`.
    fn defs_agree(doc: &str, idx: &SegmentIndex) -> bool {
        fn walk(n: &Node, out: &mut Vec<String>) {
            match n {
                Node::Definition(d) => out.push(d.identifier.to_lowercase()),
                Node::FootnoteDefinition(d) => out.push(format!("^{}", d.identifier.to_lowercase())),
                _ => {}
            }
            for c in n.children().into_iter().flatten() {
                walk(c, out);
            }
        }
        let mut whole = Vec::new();
        if let Some(r) = crate::safe::parse(doc) {
            walk(&r, &mut whole);
        }
        let mut seen = std::collections::HashSet::new();
        whole.retain(|l| seen.insert(l.clone()));
        let ours: Vec<String> = defs_text(doc, idx).lines().filter(|l| !l.is_empty()).filter_map(|l| l.find("]:").map(|c| l[1..c].to_lowercase())).collect();
        whole == ours
    }

    /// 같음을 따진 문서면 참. 참조 정의를 줄 모양으로 다 찾지 못한 문서(모호한 날 블록 뒤 정의 — 알려진 차이)는 건너뛴다.
    fn check_doc(doc: &str) -> bool {
        let idx = SegmentIndex::new(doc);
        if !defs_agree(doc, &idx) {
            return false;
        }
        let n = idx.line_count();
        for top in [0, n / 3, n / 2, n.saturating_sub(2)] {
            for margin in [0, 1, 4] {
                check_view(doc, &idx, idx.block_segment_for(top..top + 1, margin));
            }
        }
        true
    }

    #[test]
    fn views_match_whole_parse() {
        // 표본마다 앞뒤에 글 문단·참조·정의를 둔 문서(구간이 여럿 나오게)
        let mut checked = 0;
        for s in crate::segment::tests::SAMPLES {
            let mut doc = String::from("---\ntitle: x\n---\n\n");
            for i in 0..6 {
                doc.push_str(&format!("문단 {i} [a] 와 [^n] 와 [r]\n\n"));
            }
            doc.push_str(s);
            doc.push_str("\n\n");
            for i in 0..6 {
                doc.push_str(&format!("뒤 {i} [a] 와 [^n] 와 [참조]\n\n"));
            }
            doc.push_str("[a]: https://example.com/a \"t\"\n\n[^n]: 각주 본문\n");
            checked += usize::from(check_doc(&doc));
        }
        assert!(checked + 2 >= crate::segment::tests::SAMPLES.len(), "표본 대부분: {checked}");
        let docs = crate::segment::tests::random_docs(std::env::var("LUMI_VIEW_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(300));
        let ok = docs.iter().filter(|d| check_doc(d)).count();
        assert!(ok * 10 >= docs.len() * 9, "무작위 문서 대부분: {ok} / {}", docs.len());
        // 홀로 선 `\r` 을 섞은 판(편집기처럼 보통 글자, 미리보기 파싱은 공백 — `segment::tests::mix_lone_cr`)
        let mixed: Vec<String> = docs.iter().filter_map(|d| crate::segment::tests::mix_lone_cr(d)).collect();
        assert!(mixed.len() * 2 >= docs.len(), "섞은 판 대부분: {} / {}", mixed.len(), docs.len());
        let ok = mixed.iter().filter(|d| check_doc(d)).count();
        assert!(ok * 10 >= mixed.len() * 9, "`\\r` 섞은 무작위 문서 대부분: {ok} / {}", mixed.len());
    }

    /// 구간 밖에서 정의한 링크도 진짜 주소로 읽힌다(숨김 칸), 각주는 이름만.
    #[test]
    fn definitions_outside_the_segment_keep_their_urls() {
        let mut doc = String::from("[a]: https://real.example/a\n\n[^f]: 긴 각주\n\n");
        for i in 0..200 {
            doc.push_str(&format!("줄 {i}\n\n"));
        }
        doc.push_str("끝에서 [a] 와 [^f]\n");
        let idx = SegmentIndex::new(&doc);
        let n = idx.line_count();
        let p = plan(&doc, &idx, idx.block_segment_for(n - 2..n - 1, 2), 10.0);
        assert!(p.seg.start_line > 0);
        let hidden = &p.text[p.hidden.clone()];
        assert_eq!(hidden, format!("[a]: https://real.example/a\n\n[^f]: {HIDDEN_FOOTNOTE}\n\n"));
        let root = crate::safe::parse(&p.text).unwrap();
        let mut seen = false;
        fn walk(n: &Node, seen: &mut bool) {
            if let Node::LinkReference(r) = n {
                *seen |= r.identifier == "a";
            }
            for c in n.children().into_iter().flatten() {
                walk(c, seen);
            }
        }
        walk(&root, &mut seen);
        assert!(seen, "구간 안 [a] 는 참조");
        // 숨김 칸 항목은 줄 0 에 붙고, 빈 칸 높이는 줄 수 × 한 줄 높이
        assert_eq!(p.blocks.blocks()[0].first_line, 0);
        let spacer = match &top_nodes(&p.text)[2] {
            Node::Code(c) => spacer_height(&c.value).unwrap(),
            other => panic!("{other:?}"),
        };
        assert_eq!(spacer, p.seg.start_line as f32 * 10.0);
    }

    /// 문서 끝 가까이 보면 구간이 문서 끝까지 든다 — 예전에는 원하는 끝이 문서 끝이면 그 앞 마지막 안전한 경계에서 잘라 마지막
    /// 블록(들)이 늘 빈 칸으로 남았다(끝까지 굴려도 마지막 문단이 그려지지 않음).
    #[test]
    fn segment_near_the_end_reaches_the_document_end() {
        let mut doc = String::new();
        for i in 0..3000 {
            doc.push_str(&format!("줄 {i} 문단

"));
        }
        doc.push_str("마지막 문단
");
        let idx = SegmentIndex::new(&doc);
        let n = idx.line_count();
        for (top, rows) in [(n - 1, 1), (n - 40, 1), (n - 60, 60), (n - 300, 40)] {
            let seg = segment_around(&idx, top, rows);
            assert_eq!(seg.end_line, n, "top {top} rows {rows}: {seg:?}");
            let p = plan(&doc, &idx, seg, 10.0);
            assert!(p.text.contains("마지막 문단"), "{seg:?}");
            check_view(&doc, &idx, seg);
        }
        // 먼 곳은 예전처럼 끝 앞에서 자른다
        assert!(segment_around(&idx, n / 2, 40).end_line < n);
    }

    fn big_table(rows: usize) -> String {
        let mut doc = String::from("# 큰 표\n\n앞 문단\n\n| 가 | 나 | 다 |\n|:--|--:|---|\n");
        for i in 0..rows {
            // 몇 행은 테두리 `|` 없이(그래도 행이다)
            if i % 7 == 3 {
                doc.push_str(&format!("행{i} | {i} | 값\n"));
            } else {
                doc.push_str(&format!("| 행{i} | {i} | 값 \\| 막대 |\n"));
            }
        }
        doc.push_str("\n뒤 문단\n");
        doc
    }

    /// 큰 표 한가운데: 머리 줄을 옮겨 쓴 표 조각만 넣는다(통째로 넣으면 2,000행 표 파싱만 1초 넘게). 항목 표는 문서 줄 그대로.
    #[test]
    fn big_table_is_cut_at_row_boundaries() {
        let doc = big_table(3000);
        let idx = SegmentIndex::new(&doc);
        assert_eq!(idx.table_row_at(1000), Some((4, 3006)));
        assert_eq!(idx.table_row_at(5), None, "구분 줄은 본문 행이 아니다");
        let cut = cut_around(&idx, 1500, 40);
        assert_eq!(cut.head, Some(4));
        assert!(cut.tail);
        assert_eq!(cut.seg.lines(), 1500 - TABLE_MARGIN_LINES..1500 + 40 + TABLE_MARGIN_LINES);
        let p = plan_cut(&doc, &idx, cut, 10.0);
        assert!(p.text.len() < doc.len() / 4, "{} / {}", p.text.len(), doc.len());
        let nodes = top_nodes(&p.text);
        // 빈 칸 · 표 · 빈 칸
        let kinds: Vec<&str> = nodes.iter().map(|n| match n { Node::Code(_) => "spacer", Node::Table(_) => "table", _ => "other" }).collect();
        assert_eq!(kinds, ["spacer", "table", "spacer"], "{}", &p.text[..300]);
        let Node::Table(t) = &nodes[1] else { unreachable!() };
        assert_eq!(t.children.len(), 1 + cut.seg.end_line - cut.seg.start_line, "머리 + 구간 행");
        assert_eq!(t.align.len(), 3);
        // 항목 표: 표 조각은 구간 첫 줄부터 마지막 줄까지, 줄 차례
        let b = p.blocks.blocks();
        assert_eq!((b[1].first_line, b[1].last_line), (cut.seg.start_line, cut.seg.end_line - 1));
        assert_eq!((b[1].start, b[1].end), (cut.seg.start_byte, cut.seg.end_byte - 1));
        assert_eq!((b[0].first_line, b[0].last_line), (0, cut.seg.start_line - 1));
        assert_eq!(b[2].first_line, cut.seg.end_line);
        assert!(p.covers(1500, SLACK_LINES));
        let (ix, _) = p.blocks.block_for_line(1500).unwrap();
        assert_eq!(ix, 1);
        // 미리보기 글 자리 ↔ 문서 자리(옮겨 쓴 머리 줄은 문서 자리가 없다)
        let at = p.text.find("| 행1400 |").unwrap();
        assert_eq!(p.doc_offset(at), Some(doc.find("| 행1400 |").unwrap()));
        // 표 처음: 머리 줄째로 들고 끝만 자른다 / 표 끝: 앞만 자른다
        let first = cut_around(&idx, 0, 40);
        assert_eq!((first.head, first.tail, first.seg.start_line), (None, true, 0));
        let p = plan_cut(&doc, &idx, first, 10.0);
        check_view_prefix(&doc, &p);
        let lastc = cut_around(&idx, 3000, 40);
        assert_eq!((lastc.head, lastc.tail, lastc.seg.end_line), (Some(4), false, idx.line_count()));
        let p = plan_cut(&doc, &idx, lastc, 10.0);
        assert!(p.text.contains("뒤 문단") && matches!(top_nodes(&p.text)[1], Node::Table(_)));
    }

    /// 표 앞에서 시작한 구간: 표 앞 블록은 문서 전체 파싱과 같고 표는 행만 적다.
    fn check_view_prefix(doc: &str, p: &ViewPlan) {
        let whole = top_nodes(doc);
        let view = top_nodes(&p.text);
        assert_eq!(view.len(), whole.len(), "제목 · 문단 · 표 + 빈 칸(뒤 문단 대신)");
        let (Node::Table(a), Node::Table(b)) = (&view[2], &whole[2]) else { panic!("표") };
        assert!(a.children.len() < b.children.len() && a.children.len() > 200);
    }

    /// 작은 표·표 모양 문단(칸 수가 다름)·목록 안 표는 자르지 않는다.
    #[test]
    fn only_big_top_level_tables_are_cut() {
        let idx = SegmentIndex::new(&big_table(30));
        assert_eq!(idx.table_row_at(10), None, "작은 표");
        let mut doc = String::from("| a | b |\n|---|\n");
        for i in 0..500 {
            doc.push_str(&format!("| {i} |\n"));
        }
        assert_eq!(SegmentIndex::new(&doc).table_row_at(100), None, "칸 수가 달라 표가 아니다");
        let mut doc = String::from("- 항목\n\n  | a | b |\n  |---|---|\n");
        for i in 0..500 {
            doc.push_str(&format!("  | {i} | x |\n"));
        }
        assert_eq!(SegmentIndex::new(&doc).table_row_at(100), None, "목록 안 표");
        // 표는 제목·울타리에서 끝난다(그 뒤 줄은 행이 아니다)
        let mut doc = big_table(100);
        doc.truncate(doc.len() - "\n뒤 문단\n".len());
        doc.push_str("# 제목\n");
        for i in 0..300 {
            doc.push_str(&format!("글 {i}\n"));
        }
        let idx = SegmentIndex::new(&doc);
        assert_eq!(idx.table_row_at(50), Some((4, 106)));
        assert_eq!(idx.table_row_at(200), None);
        // 표가 없는 문서는 예전 그대로
        let mut doc = String::new();
        for i in 0..2000 {
            doc.push_str(&format!("줄 {i}\n\n"));
        }
        let idx = SegmentIndex::new(&doc);
        assert_eq!(cut_around(&idx, 1000, 40), Cut { seg: segment_around(&idx, 1000, 40), head: None, tail: false });
    }

    /// 표가 많은 문서는 256 KB 가 안 돼도 구간 보기로.
    #[test]
    fn table_heavy_documents_want_the_window() {
        assert!(!wants_window(&"글 문단\n\n".repeat(10_000)));
        assert!(wants_window(&"글 문단\n\n".repeat(40_000)));
        assert!(!wants_window(&big_table(100)));
        assert!(wants_window(&big_table(4000)));
        // 짧은 줄이 많은 작은 문서(`- a` 4만 줄 = 160 KB 통째 파싱 2.7초)
        assert!(wants_window(&"- a\n".repeat(MIN_LINES)));
        assert!(!wants_window(&"- a\n".repeat(MIN_LINES - 1)));
    }

    /// 줄 ↔ 항목: 빈 칸 블록은 그 줄 전체를 대신한다(먼 줄 → 빈 칸 항목 + 비율).
    #[test]
    fn far_lines_map_into_the_spacers() {
        let mut doc = String::new();
        for i in 0..2000 {
            doc.push_str(&format!("줄 {i}\n\n"));
        }
        let idx = SegmentIndex::new(&doc);
        let seg = segment_around(&idx, 1000, 40);
        let p = plan(&doc, &idx, seg, 12.0);
        assert!(p.seg.start_line > 0 && p.seg.end_line < idx.line_count());
        assert!(p.covers(1000, SLACK_LINES) && !p.covers(10, 0) && !p.covers(3990, 0));
        let (ix, frac) = p.blocks.block_for_line(seg.start_line / 2).unwrap();
        assert_eq!(ix, 0);
        assert!((frac - 0.5).abs() < 0.01);
        let (ix, _) = p.blocks.block_for_line(3990).unwrap();
        assert_eq!(ix, p.blocks.len() - 1);
        // 구간 안 줄은 그 블록(문서 전체 지도와 같은 줄)
        let (ix, _) = p.blocks.block_for_line(1000).unwrap();
        assert_eq!(p.blocks.blocks()[ix].first_line, 1000);
        // 미리보기 글 자리 ↔ 문서 자리
        let at = p.text.find("줄 500\n").unwrap();
        assert_eq!(p.doc_offset(at), Some(doc.find("줄 500\n").unwrap()));
        assert_eq!(p.doc_offset(0), None);
        assert!(p.text.len() < doc.len() / 3, "구간만: {} / {}", p.text.len(), doc.len());
        assert_eq!(p.measured_px_per_line(12000.0), Some(12000.0 / (seg.end_line - seg.start_line) as f32));
    }
}

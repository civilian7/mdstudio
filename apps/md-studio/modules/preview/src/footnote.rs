//! 각주 번호: 참조가 처음 나온 차례로 1, 2, … (원본 `MdLiveFootnoteNumbers` = markdown-it-footnote 차례).
//! 정의가 없는 참조·참조가 없는 정의는 번호가 없다. 같은 이름 정의가 둘이면 뒤의 것(원본과 같음).

use std::collections::HashMap;

use markdown::mdast::Node;

/// 문서의 각주.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Footnotes {
    numbers: HashMap<String, u32>,
    bodies: HashMap<String, String>,
}

impl Footnotes {
    pub fn build(text: &str) -> Self {
        crate::safe::parse(text).map(|root| Self::from_root(&root, text)).unwrap_or_default()
    }

    /// 이미 파싱한 루트에서 만든다(`text` 는 그 루트를 만든 글).
    pub fn from_root(root: &Node, text: &str) -> Self {
        let mut refs = Vec::new();
        let mut bodies = HashMap::new();
        walk(root, text, &mut refs, &mut bodies);
        let mut numbers = HashMap::new();
        let mut next = 1;
        for id in refs {
            if bodies.contains_key(&id) && !numbers.contains_key(&id) {
                numbers.insert(id, next);
                next += 1;
            }
        }
        Self { numbers, bodies }
    }

    /// 이름(대소문자 무시) → 번호.
    pub fn number(&self, identifier: &str) -> Option<u32> {
        self.numbers.get(&identifier.to_lowercase()).copied()
    }

    /// 정의 본문(마우스 설명용, 원문 Markdown).
    pub fn body(&self, identifier: &str) -> Option<&str> {
        self.bodies.get(&identifier.to_lowercase()).map(String::as_str)
    }

    pub fn len(&self) -> usize {
        self.numbers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.numbers.is_empty()
    }
}

/// 구간 하나의 각주 조각(참조 이름 차례·정의 (이름, 본문) 차례).
#[derive(Clone, Debug, Default)]
pub struct SegNotes {
    refs: Vec<String>,
    defs: Vec<(String, String)>,
}

/// 구간 파싱 결과 기억(키 = 파싱 원문 해시). 글자 하나를 고치면 그 구간만 다시 파싱한다.
pub type SegCache = HashMap<u64, SegNotes>;

/// 구간 하나의 대략 크기(바이트). 안전한 시작 줄에서만 자르므로 실제 구간은 이보다 클 수 있다.
pub const SEGMENT_BYTES: usize = 64 * 1024;

impl Footnotes {
    /// 큰 문서용 [`Self::build`]: 문서를 안전한 시작 줄([`crate::segment::SegmentIndex`])에서 잘라 **각주 모양(`[^`)이 있는 구간만**
    /// 따로 파싱하고 합친다(markdown-rs 는 큰 글에서 선형보다 느리다 — 8.8 MB 통째 약 8초). 구간 밖에서 정의된 각주를 참조로
    /// 읽게 정의 모양을 구간에 붙이는 규칙은 구간 파싱 공용 규칙이다([`crate::segment::segment_source`]). 결과는 통째 파싱과
    /// 같다(시험 `segmented_matches_whole_build`). `cancel` 이 서면 `None`(새 글이 와서 버린다). `cache` 는 구간 결과를 판 사이에 이어 쓴다
    /// (이번에 쓴 것만 남긴다).
    pub fn build_segmented(text: &str, index: &crate::segment::SegmentIndex, target: usize, cache: &mut SegCache, cancel: &std::sync::atomic::AtomicBool) -> Option<Self> {
        let mut used = SegCache::new();
        // 구간 하나라도 파서가 panic 하면(통째로는 되는 글일 수 있다) 통째 파싱으로 떨어진다
        let Ok((refs, bodies)) = segmented_pass(text, index, target, "", cache, &mut used, cancel)? else { return Some(Self::build(text)) };
        // 문서 표가 놓친 정의(표는 날 블록 해석 중 하나라도 안이면 정의를 모으지 않는다 — 보수적)가 있으면 그 정의 모양을 더 붙여
        // 한 번 더(앞 구간의 참조가 뒤 구간 정의를 알아보게). 붙인 정의는 구간 밖이라 결과에 들지 않는다.
        let known: std::collections::HashSet<String> = index.def_lines().iter().filter_map(|&l| {
            let r = index.byte_range(l as usize..l as usize + 1);
            text.get(r).and_then(|line| {
                let t = line.trim_start_matches(|c: char| c == '>' || c == ' ');
                t.strip_prefix("[^").and_then(|t| t.find("]:").map(|e| t[..e].to_lowercase()))
            })
        }).collect();
        let mut extra = String::new();
        let mut ids: Vec<&String> = bodies.keys().filter(|id| !known.contains(*id)).collect();
        ids.sort();
        for id in ids {
            if id.contains(['[', ']', '\n']) {
                continue;
            }
            extra.push_str("[^");
            extra.push_str(id);
            extra.push_str("]: x\n\n");
        }
        let (refs, bodies) = if extra.is_empty() {
            (refs, bodies)
        } else {
            let mut again = SegCache::new();
            match segmented_pass(text, index, target, &extra, &mut used, &mut again, cancel)? {
                Ok(v) => v,
                Err(()) => return Some(Self::build(text)),
            }
        };
        *cache = used;
        Some(Self::from_parts(refs, bodies))
    }

    fn from_parts(refs: Vec<String>, bodies: HashMap<String, String>) -> Self {
        let mut numbers = HashMap::new();
        let mut next = 1;
        for id in refs {
            if bodies.contains_key(&id) && !numbers.contains_key(&id) {
                numbers.insert(id, next);
                next += 1;
            }
        }
        Self { numbers, bodies }
    }
}

/// 구간 파싱 한 벌: 각주 모양이 있는 구간마다 (붙일 정의 + `extra`) 와 함께 파싱해 참조 차례·정의를 모은다. 결과를 `used` 에 기억.
#[allow(clippy::type_complexity)]
fn segmented_pass(
    text: &str,
    index: &crate::segment::SegmentIndex,
    target: usize,
    extra: &str,
    cache: &mut SegCache,
    used: &mut SegCache,
    cancel: &std::sync::atomic::AtomicBool,
) -> Option<Result<(Vec<String>, HashMap<String, String>), ()>> {
    use std::hash::{Hash, Hasher};
    use std::sync::atomic::Ordering;
    let safe = index.safe_starts();
    let n = index.line_count();
    let (mut refs, mut bodies) = (Vec::new(), HashMap::new());
    let mut i = 0;
    while i < safe.len() {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let start = safe[i] as usize;
        let from = index.byte_range(start..start).start;
        let mut j = i + 1;
        while j < safe.len() && index.byte_range(start..safe[j] as usize).end - from < target {
            j += 1;
        }
        let end = safe.get(j).map_or(n, |&e| e as usize);
        i = j;
        let bytes = index.byte_range(start..end);
        let Some(slice) = text.get(bytes.clone()) else { continue };
        if !slice.contains("[^") {
            continue;
        }
        let seg = crate::segment::Segment { start_line: start, end_line: end, start_byte: bytes.start, end_byte: bytes.end };
        let (src, mut pre) = crate::segment::segment_source(text, index, &seg);
        // 문서 전체 한 구간이면 덧붙이지 않는다(통째 파싱과 같다)
        let src: std::borrow::Cow<'_, str> = if extra.is_empty() || (start == 0 && end >= n) {
            src
        } else if start > 0 {
            pre += extra.len();
            std::borrow::Cow::Owned(format!("{extra}{src}"))
        } else {
            std::borrow::Cow::Owned(format!("{src}\n\n{extra}"))
        };
        let mut h = std::collections::hash_map::DefaultHasher::new();
        src.hash(&mut h);
        pre.hash(&mut h);
        let key = h.finish();
        let notes = match cache.remove(&key).or_else(|| used.get(&key).cloned()) {
            Some(v) => v,
            None => {
                let Some(root) = crate::safe::parse(&src) else { return Some(Err(())) };
                let mut v = SegNotes::default();
                walk_in(&root, &src, pre..pre + slice.len(), &mut v);
                v
            }
        };
        refs.extend(notes.refs.iter().cloned());
        for (id, body) in &notes.defs {
            bodies.insert(id.clone(), body.clone());
        }
        used.insert(key, notes);
    }
    Some(Ok((refs, bodies)))
}

/// [`walk`] 과 같되 `keep` 바이트 범위 안에서 시작하는 노드만(구간 앞뒤에 붙인 정의에서 나온 것은 버린다).
fn walk_in(node: &Node, text: &str, keep: std::ops::Range<usize>, out: &mut SegNotes) {
    let inside = |n: &Node| n.position().is_some_and(|p| p.start.offset >= keep.start && p.start.offset < keep.end);
    match node {
        Node::FootnoteReference(r) if inside(node) => out.refs.push(r.identifier.to_lowercase()),
        Node::FootnoteDefinition(d) if inside(node) => {
            let body = d
                .children
                .first()
                .and_then(|c| c.position())
                .zip(d.children.last().and_then(|c| c.position()))
                .and_then(|(a, b)| text.get(a.start.offset..b.end.offset))
                .unwrap_or("")
                .to_string();
            out.defs.push((d.identifier.to_lowercase(), body));
        }
        _ => {}
    }
    if let Some(children) = node.children() {
        for c in children {
            walk_in(c, text, keep.clone(), out);
        }
    }
}

fn walk(node: &Node, text: &str, refs: &mut Vec<String>, bodies: &mut HashMap<String, String>) {
    match node {
        Node::FootnoteReference(r) => refs.push(r.identifier.to_lowercase()),
        Node::FootnoteDefinition(d) => {
            let body = d
                .children
                .first()
                .and_then(|c| c.position())
                .zip(d.children.last().and_then(|c| c.position()))
                .and_then(|(a, b)| text.get(a.start.offset..b.end.offset))
                .unwrap_or("")
                .to_string();
            bodies.insert(d.identifier.to_lowercase(), body);
        }
        _ => {}
    }
    if let Some(children) = node.children() {
        for c in children {
            walk(c, text, refs, bodies);
        }
    }
}

/// 번호를 위첨자 숫자로(`12` → `¹²`). 원본 `MdLiveSuperscript`.
pub fn superscript(n: u32) -> String {
    const SUP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    n.to_string().chars().map(|c| SUP[c.to_digit(10).unwrap_or(0) as usize]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_first_reference() {
        let t = "가[^b] 나[^a] 다[^b] 라[^없음]\n\n[^a]: 에이\n[^b]: 비 **굵게**\n[^c]: 참조 없음\n";
        let f = Footnotes::build(t);
        assert_eq!(f.number("b"), Some(1));
        assert_eq!(f.number("A"), Some(2));
        assert_eq!(f.number("c"), None);
        assert_eq!(f.number("없음"), None);
        assert_eq!(f.len(), 2);
        assert_eq!(f.body("b"), Some("비 **굵게**"));
    }

    #[test]
    fn later_definition_wins() {
        let f = Footnotes::build("x[^1]\n\n[^1]: 앞\n\n[^1]: 뒤\n");
        assert_eq!(f.number("1"), Some(1));
        // markdown-rs 는 같은 이름 정의를 둘 다 노드로 낸다 — 뒤의 것이 남는다
        assert_eq!(f.body("1"), Some("뒤"));
    }

    /// 구간 파싱으로 만든 각주 번호·본문이 통째 파싱과 같다: 무작위 문서(구간 파싱 시험 `segment` 의 문서들)에 각주 참조·정의를
    /// 섞고, 구간을 아주 작게(모든 안전한 시작에서) 잘라 본다. 캐시를 이어 써서 한 줄 고친 판도 같다.
    /// 통째 파싱의 맨 위 블록이 안전한 시작 줄을 넘지 않는다(문서 표가 이 글에서 맞다).
    fn index_agrees(text: &str, index: &crate::segment::SegmentIndex) -> bool {
        let Some(root) = crate::safe::parse(text) else { return false };
        let cuts: Vec<usize> = index.safe_starts().iter().skip(1).map(|&l| index.byte_range(l as usize..l as usize).start).collect();
        root.children().into_iter().flatten().filter_map(|c| c.position()).all(|p| !cuts.iter().any(|&c| p.start.offset < c && c < p.end.offset))
    }

    #[test]
    fn segmented_matches_whole_build() {
        use std::sync::atomic::AtomicBool;
        const NOTES: &[&str] = &["글[^a] 끝", "[^a]: 에이 **굵게**", "둘[^B] 셋[^없음]", "[^b]: 비\n\n    이어짐 [^a]", "> 인용[^c]\n\n[^c]: 씨", "`[^a]` 코드", "```\n[^a]: 울타리 안\n```", "- 목록[^b]"];
        let docs = crate::segment::tests::random_docs(std::env::var("LUMI_SEG_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(300));
        let mut seed = 7u64;
        let cancel = AtomicBool::new(false);
        let (mut checked, mut skipped) = (0, 0);
        for (k, doc) in docs.iter().enumerate() {
            let mut parts: Vec<&str> = doc.split("\n\n").collect();
            for _ in 0..4 {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let at = (seed >> 33) as usize % (parts.len() + 1);
                parts.insert(at, NOTES[(seed >> 13) as usize % NOTES.len()]);
            }
            let text = parts.join("\n\n");
            if crate::safe::parse(&text).is_none() {
                continue;
            }
            let index = crate::segment::SegmentIndex::new(&text);
            // 문서 표 자체가 통째 파싱과 어긋나는 글(맨 위 블록이 안전한 시작 줄을 넘는다 — 표의 알려진 한계, 다른 구간
            // 파싱도 같다)은 견주지 않는다. 그런 글이 드물다는 것도 확인한다
            if !index_agrees(&text, &index) {
                skipped += 1;
                continue;
            }
            let whole = Footnotes::build(&text);
            let mut cache = SegCache::new();
            for target in [1, 200, SEGMENT_BYTES] {
                assert_eq!(Footnotes::build_segmented(&text, &index, target, &mut cache, &cancel), Some(whole.clone()), "#{k} target {target}\n{text}");
            }
            // 한 군데 고친 판(캐시 재사용)
            let edited = text.replacen("글", "글[^a]", 1);
            let index = crate::segment::SegmentIndex::new(&edited);
            assert_eq!(Footnotes::build_segmented(&edited, &index, 1, &mut cache, &cancel), Some(Footnotes::build(&edited)), "#{k} edited\n{edited}");
            checked += 1;
        }
        assert!(checked > 200 && skipped * 8 < checked, "{checked} / 건너뜀 {skipped}");
        assert_eq!(Footnotes::build_segmented("x[^1]\n\n[^1]: a\n", &crate::segment::SegmentIndex::new("x[^1]\n\n[^1]: a\n"), 1, &mut SegCache::new(), &AtomicBool::new(true)), None, "취소");
    }

    #[test]
    fn superscripts() {
        assert_eq!(superscript(12), "¹²");
        assert_eq!(superscript(0), "⁰");
    }
}

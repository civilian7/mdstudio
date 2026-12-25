use super::*;

use markdown::mdast::Node;

/// 파싱 나무의 노드(종류, 문서 기준 바이트 범위) 중 `lo..hi` 안의 것(위치는 `shift` 만큼 옮긴다 — 구간 원문 → 문서). 문서 뿌리,
/// 목록 묶음(`List` — 구간 첫 항목에서 새로 열리므로 자리가 다르다), 목록 항목·각주 정의(끝이 뒤따르는 글에 따라 줄 끝을 품는다)는
/// 빼고 그 안의 노드를 견준다.
fn nodes_in(root: &Node, lo: usize, hi: usize, shift: isize, out: &mut Vec<(std::mem::Discriminant<Node>, Range<usize>)>) {
    if !matches!(root, Node::Root(_) | Node::List(_) | Node::ListItem(_) | Node::FootnoteDefinition(_))
        && let Some(p) = root.position()
        && p.start.offset >= lo
        && p.end.offset <= hi
    {
        let at = |o: usize| (o as isize + shift) as usize;
        out.push((std::mem::discriminant(root), at(p.start.offset)..at(p.end.offset)));
    }
    for c in root.children().into_iter().flatten() {
        nodes_in(c, lo, hi, shift, out);
    }
}

/// 안전한 경계로 자른 모든 구간(이웃·두세 칸 건너·처음부터·끝까지)을 [`segment_source`] 로 파싱한 노드가 전체 파싱의 그 구간
/// 노드와 같다(종류·자리). 예전에는 실시간 미리보기의 꾸밈·위젯으로 견줬다(그 기능은 2026-11-06 지웠다).
fn check(text: &str) -> SegmentIndex {
    let idx = SegmentIndex::new(text);
    let whole = idx.whole();
    assert_eq!((whole.start_byte, whole.end_byte), (0, text.len()));
    let Some(full_root) = crate::safe::parse(text) else { return idx };
    let mut full = Vec::new();
    nodes_in(&full_root, 0, text.len(), 0, &mut full);
    let mut cuts: Vec<usize> = idx.safe_starts().iter().map(|&x| x as usize).collect();
    cuts.push(idx.line_count());
    for (i, &s) in cuts.iter().enumerate() {
        for &e in cuts.iter().skip(i + 1).take(3).chain(cuts.last()) {
            let seg = idx.make(s, e);
            let (src, pre) = segment_source(text, &idx, &seg);
            let root = crate::safe::parse(&src).expect("구간 파싱");
            let mut got = Vec::new();
            nodes_in(&root, pre, pre + (seg.end_byte - seg.start_byte), seg.start_byte as isize - pre as isize, &mut got);
            // 구간 끝에 닿는 노드(열린 채 끝나는 블록)는 구간 뒤에 붙인 정의까지 먹을 수 있어 견주지 않는다(문서 끝이면 견준다)
            let tail = |r: &Range<usize>| r.end < seg.end_byte || seg.end_byte == text.len();
            // 끝의 줄바꿈은 뒤따르는 글(붙인 정의)에 따라 노드에 들기도 해서 떼고 견준다
            let trim = |(k, r): (std::mem::Discriminant<Node>, Range<usize>)| (k, r.start..r.start + text[r.clone()].trim_end_matches(['\n', '\r']).len());
            let got: Vec<_> = got.into_iter().filter(|(_, r)| tail(r)).map(trim).collect();
            let want: Vec<_> = full.iter().filter(|(_, r)| r.start >= seg.start_byte && r.end <= seg.end_byte && tail(r)).cloned().map(trim).collect();
            let show = |v: &[(std::mem::Discriminant<Node>, Range<usize>)]| v.iter().map(|(_, r)| format!("{:?}", &text[r.clone()])).collect::<Vec<_>>();
            assert_eq!(got, want, "구간 {s}..{e}: {text:?}\n얻음 {:?}\n전체 {:?}", show(&got), show(&want));
        }
    }
    idx
}

pub(crate) const SAMPLES: &[&str] = &[
    // 울타리 안 빈 줄 + 마크다운 모양
    "# 위\n\n글 **굵게**\n\n```md\n# 코드 제목\n\n**코드 굵게**\n\n| a |\n|---|\n```\n\n뒤 *기울임*\n",
    // ~~~ 안 ``` (닫지 않는다)
    "~~~\n```\n\n# 안\n\n```\n~~~\n\n## 밖\n\n끝 `코드`\n",
    // 닫히지 않은 울타리
    "글\n\n```\n\n# 안\n\n**안**\n",
    // 표·목록·인용
    "| a | b |\n|:--|--:|\n| **1** | 2 |\n\n- 하나 *기*\n- 둘\n\n  이어짐 **굵**\n\n- 셋\n\n> 인용 **굵**\n>\n> | c |\n> |---|\n> | 3 |\n\n> 다음\n끝\n",
    // 앞맺음 YAML·TOML, 본문 가운데 ---
    "---\ntitle: 제목\n\n# 앞맺음 안\n---\n\n# 본문\n\n---\nfoo: bar\n---\n\n**뒤**\n",
    "+++\ntitle = \"x\"\n\n# 안\n+++\n\n# 밖 $a$\n",
    // 블록 수식 안 빈 줄, 문장 속 수식
    "글 $x^2$ 끝\n\n$$\na\n\n# 안\n\nb\n$$\n\n## 뒤 $y$\n\n$$\nz\n$$\n",
    // setext 제목, 겹친 꾸밈
    "제목\n===\n\n둘째\n---\n\n***굵고 기울임*** ~~**지움 굵게**~~ [**링크**](u)\n\n    들여쓴 코드\n\n    # 안\n\n밖 **굵**\n",
    // HTML 주석·pre 안 빈 줄
    "<!--\n\n# 주석 안\n\n-->\n\n# 밖\n\n<pre>\n\n**안**\n\n</pre>\n\n**밖**\n\n<div>\n\n**div 뒤**\n\n</div>\n",
    // 중첩 목록 안 울타리·표·수식
    "- 항목\n\n  ```\n  # 안\n\n  **안**\n  ```\n\n  | c |\n  |---|\n  | 3 |\n\n  $$\n  q\n  $$\n\n- 둘 **굵**\n\n1. 순서\n2. **둘**\n\n   계속\n\n3. 셋\n",
    // 목록 항목 안 울타리가 0열 글로 끝나고 뒤에 진짜 울타리가 열리는 경우
    "- a\n\n  ```\n  code\n\nx **굵**\n```\nmore\n\n# 코드 안 제목\n```\n\n# 밖\n",
    // 링크 참조 정의가 아래에, 각주
    "[참조] 와 [글][r] 와 각주[^1]\n\n**굵**\n\n[r]: http://a\n[참조]: http://b\n\n[^1]: 각주 **굵**\n\n    이어짐\n\n끝\n",
    // CRLF
    "# 제목\r\n\r\n| a |\r\n|---|\r\n| 1 |\r\n\r\n**굵** $m$\r\n\r\n```\r\n\r\n# 안\r\n```\r\n\r\n끝\r\n",
    // 그림·제목 단계
    "![그림](a.png)\n\n#### 넷\n\n### 셋\n\n글 ![안](b.png) 글\n\n> ## 인용 제목\n",
    // 빈 줄 없는 긴 목록(대비책 경계 없음)
    "- 하나 **a**\n- 둘 **b**\n- 셋 **c**\n# 제목 사이\n- 넷\n",
    // 탭 들여쓰기 울타리 모양(코드)
    "\t```\n\n# 밖이다\n\n**굵**\n",
    // 항목 안 울타리 뒤 0열 ``` 는 항목을 끝내고 최상위 울타리를 새로 연다(닫지 않는다)
    "- a\n- b\n\n  ```\n  x\n```\n열린 채\n\n# 안\n\n<pre>\n\n**안**\n",
];

#[test]
fn segments_match_whole_parse() {
    for s in SAMPLES {
        check(s);
    }
}

#[test]
fn safe_start_rules() {
    let t = "# 위\n\n글\n  들여씀\n\n```\n\n# 안\n```\n\n---\n\n- 목록\n\n  이어짐\n\n끝\n";
    let idx = check(t);
    let lines: Vec<&str> = t.split('\n').collect();
    let safe: Vec<&str> = idx.safe_starts().iter().map(|&i| lines[i as usize]).collect();
    // 울타리 안·들여쓴 줄·`---`(구간 맨 앞이면 앞맺음)은 시작이 아니다. 울타리 여는 줄은 시작이 될 수 있다
    assert_eq!(safe, vec!["# 위", "글", "```", "- 목록", "끝"]);
    // 들여쓴(목록 안일 수도 있는) 울타리는 0열 글에서 끝나는 해석도 따른다: 그 뒤 ``` 는 진짜로 열린다
    let t = "- a\n\n  ```\n\nx\n```\n\n# 코드\n```\n\n# 밖\n";
    let idx = check(t);
    let lines: Vec<&str> = t.split('\n').collect();
    let safe: Vec<&str> = idx.safe_starts().iter().map(|&i| lines[i as usize]).collect();
    // 두 해석이 어긋난 뒤는 보수적으로(항목 안 해석이 맞지만 최상위 해석은 마지막 줄도 울타리 안이라 본다) 시작을 고르지 않는다
    assert_eq!(safe, vec!["- a"]);
}

/// 홀로 선 `\r` 은 편집기처럼 보통 글자(미리보기 파싱은 공백으로 읽는다): 줄은 `\n` 으로 세고 구간 보기가 그대로 된다
/// (예전에는 문서 전체를 한 구간으로 봐 `\r` 하나로 큰 문서가 통째 파싱됐다).
#[test]
fn lone_cr_is_an_ordinary_char() {
    let idx = check("a\r\rb\n\nc\n");
    assert_eq!(idx.line_count(), 4);
    assert_eq!(idx.safe_starts(), &[0, 2]);
    // `\r` 로 갈린 모양(제목·울타리·목록)도 한 줄 글이다 — 전체 파싱과 같다
    for t in [
        "글\r# 제목 아님\n\n```\r안 열림\n\n# 밖\n",
        "- a\r- b\n\n> q\r> r\n\n끝\r",
        "a\r\n\rb\r\n\r\n```\r\n\r\n코드\r\n```\r\n\r\n# 밖\r",
        "| a |\r|---|\n| b |\n|---|\n| 1 |\r\n\nx\r",
        "[r]: u\n[s]: v\r\n\n[r] [s]\r\n\n끝 [r]\r",
    ] {
        check(t);
    }
    let Some(Node::Root(root)) = crate::safe::parse("글\r# 제목 아님\n") else { panic!() };
    assert!(matches!(root.children.as_slice(), [Node::Paragraph(_)]));
    // 큰 문서에 `\r` 하나: 구간은 보이는 줄 둘레만(문서 끝까지 넓히지 않는다)
    let mut big = String::from("맨 앞\r뒤\n\n");
    for i in 0..100_000 {
        big.push_str(&format!("문단 {i}\n\n"));
    }
    let idx = SegmentIndex::new(&big);
    let seg = idx.segment_in(&idx.safe, 100_000..100_040, 300);
    assert!(seg.end_line - seg.start_line < 2_000, "{seg:?}");
}

#[test]
fn segments_cover_visible_lines_and_cut_at_boundaries() {
    let mut t = String::new();
    for i in 0..2000 {
        t.push_str(&format!("문단 {i} **굵게**\n둘째 줄\n\n"));
    }
    let idx = SegmentIndex::new(&t);
    let seg = idx.segment_in(&idx.safe, 3000..3040, 80);
    assert!(seg.start_line <= 3000 - 80 && seg.end_line >= 3040 + 80, "{seg:?}");
    assert!(seg.end_line - seg.start_line < 220, "가까운 경계: {seg:?}");
    assert!(idx.safe_starts().contains(&(seg.start_line as u32)));
    assert!(idx.safe_starts().contains(&(seg.end_line as u32)));
    // 미리보기 창 구간(맨 위 블록 경계)도 보이는 줄을 덮는다
    let block = idx.block_segment_for(3000..3040, 80);
    assert!(block.start_line <= 3000 - 80 && block.end_line >= 3040 + 80, "{block:?}");
    // 문서 끝·처음
    let end = idx.segment_in(&idx.safe, 5990..6001, 80);
    assert_eq!(end.end_line, idx.line_count());
    assert_eq!(idx.segment_in(&idx.safe, 0..10, 80).start_line, 0);
}

#[test]
fn long_regions_without_blank_lines_fall_back_to_headings_then_widen() {
    // 빈 줄 없이 5,000줄: 약한 경계(제목)로 자른다
    let mut t = String::from("시작\n\n");
    for i in 0..5000 {
        if i % 100 == 0 {
            t.push_str(&format!("# 제목 {i}\n"));
        }
        t.push_str(&format!("- 항목 {i} *기*\n"));
    }
    let idx = SegmentIndex::new(&t);
    let seg = idx.segment_in(&idx.safe, 2600..2640, 50);
    assert!(seg.end_line - seg.start_line < 400, "{seg:?}");
    assert!(seg.start_line <= 2600 && seg.end_line >= 2640);
    // 경계가 하나도 없으면 멀리(여기서는 문서 처음·끝)까지 넓힌다 — 보이는 줄은 늘 든다
    let t: String = (0..4000).map(|i| format!("- {i}\n")).collect();
    let idx = SegmentIndex::new(&t);
    let seg = idx.segment_in(&idx.safe, 3000..3010, 10);
    assert_eq!((seg.start_line, seg.end_line), (0, idx.line_count()));
}

/// docs/93 재점검: 안전한 시작이 [`HARD_EXTEND`] 줄 안에도 없으면 억지 경계(0열 줄)에서 자른다 — 빈 줄 없는 목록 10만 줄을
/// 문서 끝까지 넓혀 파싱(약 10초)하지 않는다. 보이는 줄은 늘 들고, 구간은 [`HARD_STEP`]·[`MAX_EXTEND`] 만큼만 넓다.
#[test]
fn far_regions_without_any_boundary_cut_at_hard_boundaries() {
    let t: String = (0..100_000).map(|i| format!("- {i}\n")).collect();
    let idx = SegmentIndex::new(&t);
    for (vis, margin) in [(50_000..50_040, 300), (99_950..99_999, 300), (10..40, 300), (7_000..7_010, 10)] {
        for seg in [idx.segment_for(vis.clone(), margin), idx.block_segment_for(vis.clone(), margin)] {
            assert!(seg.start_line <= vis.start && seg.end_line >= vis.end, "{vis:?} {seg:?}");
            assert!(seg.end_line - seg.start_line <= vis.len() + 2 * (margin + HARD_STEP), "{vis:?} {seg:?}");
            // 재점검 4(2026-11-15): 억지 경계에서 잘라도 여유 줄은 남는다 — 보이는 줄 위아래로 원하는 만큼(문서 처음·끝은 빼고).
            // 예전에는 보이는 줄에 가장 가까운 억지 경계를 골라 여유가 0~255줄이었다(미리보기 창은 100줄 넘는 여유가 없으면
            // 구간을 다시 만든다 — 스크롤할 때마다였다)
            assert!(seg.start_line == 0 || vis.start - seg.start_line >= margin, "위 여유 {vis:?} {seg:?}");
            assert!(seg.end_line == idx.line_count() || seg.end_line - vis.end >= margin, "아래 여유 {vis:?} {seg:?}");
        }
    }
    // 미리보기 창의 구간: 방금 만든 구간은 그 줄을 「넉넉히 덮는다」(다시 만들지 않는다)
    for top in [50_000usize, 50_100, 50_255, 50_256, 73_333] {
        let seg = idx.block_segment_for(top..top + 40, crate::view_window::MARGIN_LINES);
        let slack = crate::view_window::SLACK_LINES;
        assert!(top >= seg.start_line + slack && top + slack < seg.end_line, "{top} {seg:?}");
    }

    // 그 구간만 파싱해도 빠르다
    let seg = idx.block_segment_for(50_000..50_040, 300);
    let t0 = std::time::Instant::now();
    assert!(crate::safe::parse(&t[seg.bytes()]).is_some());
    assert!(t0.elapsed() < std::time::Duration::from_secs(2));
    // 날 블록(울타리 코드) 안 줄에서는 자르지 않는다
    let t = format!("```\n{}```\n{}", "- x\n".repeat(20_000), "- y\n".repeat(20_000));
    let idx = SegmentIndex::new(&t);
    let seg = idx.segment_for(10_000..10_010, 10);
    assert_eq!(seg.start_line, 0, "{seg:?}");
}

/// 블록 조각을 무작위(결정적) 차례·빈 줄 유무로 이어 붙인 문서 수백 개에서 같음을 본다.
#[test]
fn random_documents_match_whole_parse() {
    for doc in random_docs(std::env::var("LUMI_SEG_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(400)) {
        check(&doc);
        if let Some(mixed) = mix_lone_cr(&doc) {
            check(&mixed);
        }
    }
}

/// 홀로 선 `\r` 을 섞은 판(줄 바꿈 다섯 개 중 하나를 `\r` 로, 하나를 `\r\n` 으로 — 편집기처럼 `\r` 은 보통 글자, 미리보기 파싱은
/// 공백이라 두 줄이 한 줄이 된다). 합친 줄이 `|` 를 품거나 참조 정의 모양이면 뺀다 — 앞맥락 없이 줄 모양만으로 따라갈 수 없는
/// 기존 한계(인용 문단의 `> |---| …` 뒤 표가 표가 아니게 되는 markdown-rs 결함, 정의가 아닌 `[r]: u [s]: v` 를 정의로 모으는 어림)라
/// `\r` 과 무관하다. 파싱이 panic 하는 글도 뺀다.
///
/// `\r` 로 바꾸는 것은 글 줄 둘을 잇는 줄 바꿈만이다(앞 글자가 줄 바꿈이 아니고 다음 줄이 블록 표시·공백으로 시작하지 않을 때). 그
/// 밖(빈 줄을 `\r` 로 → 다음 줄 앞 공백 한 칸, 목록 표시를 문단에 붙임)은 공백으로 바꾼 LF 글과 똑같아서(`\r` 은 어디서나 공백으로
/// 읽힌다) 줄 모양 어림의 기존 한계(앞 공백 한 칸 목록 안 울타리, 문단 뒤 `2.` 항목 — 둘 다 LF 만으로도 생긴다)를 시험하게 된다.
pub(crate) fn mix_lone_cr(doc: &str) -> Option<String> {
    let b = doc.as_bytes();
    let mut k = 0;
    let mut mixed = String::with_capacity(doc.len() + doc.len() / 8);
    for (i, c) in doc.char_indices() {
        if c != '\n' {
            mixed.push(c);
            continue;
        }
        k += 1;
        // 울타리·수식 여는 줄 뒤는 잇지 않는다(정보 글이 붙은 여는 줄이 되어 바로 뒤 0열 줄이 항목을 닫는 모양 — LF 만으로도
        // 생기는 기존 한계: 항목 안에서 탭으로 연 울타리는 줄 모양 어림이 따라가지 못한다)
        let line = &doc[doc[..i].rfind('\n').map_or(0, |p| p + 1)..i];
        let joins = i > 0
            && b[i - 1] != b'\n'
            && !["```", "~~~", "$$"].iter().any(|f| line.contains(f))
            && b.get(i + 1).is_some_and(|&n| !b"\n \t-*+0123456789>|[#`~$<:=_!".contains(&n));
        mixed.push_str(match k % 5 {
            0 | 3 if joins => "\r",
            2 => "\r\n",
            _ => "\n",
        });
    }
    let merged = |l: &str| {
        let t = l.trim_end_matches('\r');
        t.contains('\r') && (t.contains('|') || t.trim_start_matches([' ', '>']).starts_with('['))
    };
    (!mixed.split('\n').any(merged) && parses(&mixed)).then_some(mixed)
}

/// 같음 시험용 무작위(결정적) 문서들(`rounds` 번 만들어 markdown-rs 결함 모양·panic 하는 글은 뺀다). 미리보기 창 시험도 쓴다.
pub(crate) fn random_docs(rounds: usize) -> Vec<String> {
    const PIECES: &[&str] = &[
        "# 제목 **굵**",
        "## 둘 $q$",
        "글 **굵게** _기울임_ `코드` [링크](u)",
        "제목\n===",
        "| a | b |\n|---|---|\n| **1** | $2$ |",
        "- 하나\n- 둘 **b**",
        "- 항목\n\n  이어짐 *a*",
        "1. 순서\n2. 둘",
        "> 인용 **굵**\n> 둘",
        "> | t |\n> |---|\n> | 1 |",
        "```\n# 안\n\n**안**\n```",
        "~~~ js\n```\n\n**x**\n~~~",
        "```\n열린 채",
        "$$\nx\n\ny\n$$",
        "$$\n열린 수식",
        "<!--\n\n# 주석\n-->",
        "<pre>\n\n**pre**\n</pre>",
        "<div>\n**div**",
        "    들여쓴 코드\n\n    # 안",
        "---",
        "***",
        "![그림](a.png)",
        "[r]: http://x",
        "[^1]: 각주\n\n    이어짐",
        "- a\n\n  ```\n  b\n\nc **c**",
        "  ```\n  들여쓴 울타리\n  ```",
        "글 $a$ 와 $b$",
        "\t```\n탭",
        "<custom-tag>\n```\n$$",
        "<!-- 한 줄 -->",
        "<script>\n\nx **s**\n</script>",
        "> - a\n>   ```\n>   b",
        "글\n---",
        "* 별\n+ 더하기\n10) 열",
        "````\n```\n\n````",
        "$$$\n$$\n\nq\n$$$",
    ];
    let mut seed: u64 = 0x5eed;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as usize) % n
    };
    let mut out = Vec::new();
    for _ in 0..rounds {
        let mut doc = String::new();
        for _ in 0..(3 + next(10)) {
            doc.push_str(PIECES[next(PIECES.len())]);
            doc.push_str(if next(4) == 0 { "\n" } else { "\n\n" });
        }
        // markdown-rs 결함: 인용 문단에 빈 줄 없이 이어진 표 구분 줄(`|---|`, 게으른 줄) 뒤에 오는 HTML 1~5형 블록이 빈 줄에서
        // 끝나 버린다(`> q\n|---|\n\n<pre>\n\n**x**\n</pre>` — 앞 맥락 없이 `<pre>` 부터 파싱하면 바르게 읽는다). 줄 모양만으로
        // 흉내 낼 수 없어 이 모양은 뺀다(docs 의 구간 파싱 메모 '알려진 차이').
        if doc.split('\n').collect::<Vec<_>>().windows(2).any(|w| (w[0].starts_with(['>', ' ', '\t']) || is_list_marker(w[0])) && w[1].starts_with('|')) {
            continue;
        }
        // markdown-rs 자체가 panic 하는 글(앞 맥락과 무관한 결함)은 같음을 따질 수 없다 — 구간 파싱은 가둔다(아래 시험)
        if !parses(&doc) {
            continue;
        }
        out.push(doc);
    }
    out
}

fn parses(doc: &str) -> bool {
    crate::safe::parse(doc).is_some()
}

/// markdown-rs 1.0.0 이 panic 하는 글: 색인은 만들어지고, 파싱은 [`crate::safe::parse`] 가 가둔다(앱이 죽지 않게).
#[test]
fn parser_panic_is_contained() {
    let t = "a
---
---
b
===
";
    assert!(!parses(t), "markdown-rs 결함이 고쳐졌으면 이 시험을 지운다");
    let idx = SegmentIndex::new(t);
    let (src, _) = segment_source(t, &idx, &idx.whole());
    assert!(crate::safe::parse(&src).is_none());
}

/// 큰 문서 비용(무시 시험, `cargo test -p md-studio-preview --lib segment_cost -- --ignored --nocapture`, 디버그 빌드 수치).
/// `MD_PERF_FILE` 이 있으면 그 파일, 없으면 합성 5 MB.
#[test]
#[ignore = "측정"]
fn segment_cost() {
    use std::time::Instant;
    let text = match std::env::var("MD_PERF_FILE") {
        Ok(p) => std::fs::read_to_string(p).expect("읽기"),
        Err(_) => (0..60_000).map(|i| if i % 3 == 2 { "
".to_string() } else { format!("{i} 줄 **굵게** `코드` [링크](u) $x$ 한국어 문장을 길게 이어 씁니다 가나다라마바사.
") }).collect(),
    };
    let t = Instant::now();
    let idx = SegmentIndex::new(&text);
    println!("색인 {} MB · {}줄: {:?}", text.len() / 1_000_000, idx.line_count(), t.elapsed());
    for at in [0, idx.line_count() / 2, idx.line_count().saturating_sub(60)] {
        let seg = idx.block_segment_for(at..at + 60, 120);
        let t = Instant::now();
        let (src, _) = segment_source(&text, &idx, &seg);
        let parsed = crate::safe::parse(&src).is_some();
        println!("구간 {}..{} ({} KB): {:?} · 파싱 {parsed}", seg.start_line, seg.end_line, (seg.end_byte - seg.start_byte) / 1000, t.elapsed());
    }
}

/// 실시간 미리보기 구간 결과(2026-11-08 부활): 구간 = 전체면 예전 세 함수와 같고, 안전한 경계로 자른 구간은 전체 결과의 그 부분과 같다.
#[test]
fn live_scan_matches_whole_scan() {
    use crate::liveblock::{live_blocks, live_inline_math};
    use crate::livemark::{live_conceals, live_marks};
    let restrict = |full: &LiveScan, seg: &Segment| LiveScan {
        marks: full.marks.iter().filter(|(r, _)| r.start >= seg.start_byte && r.end <= seg.end_byte).cloned().collect(),
        conceals: full.conceals.iter().filter(|c| c.range.start >= seg.start_byte && c.range.end <= seg.end_byte).cloned().collect(),
        blocks: full.blocks.iter().filter(|b| b.first_line >= seg.start_line && b.first_line < seg.end_line).cloned().collect(),
        inline_math: full.inline_math.iter().filter(|(r, _)| r.start >= seg.start_byte && r.end <= seg.end_byte).cloned().collect(),
    };
    for text in SAMPLES {
        let idx = SegmentIndex::new(text);
        let full = scan_segment(text, &idx, &idx.whole());
        assert_eq!(full.marks, live_marks(text, None), "{text:?}");
        assert_eq!(full.conceals, live_conceals(text), "{text:?}");
        assert_eq!(full.blocks, live_blocks(text), "{text:?}");
        assert_eq!(full.inline_math, live_inline_math(text), "{text:?}");
        let mut cuts: Vec<usize> = idx.safe_starts().iter().map(|&x| x as usize).collect();
        cuts.push(idx.line_count());
        for (i, &s) in cuts.iter().enumerate() {
            for &e in cuts.iter().skip(i + 1).take(2) {
                let seg = idx.make(s, e);
                assert_eq!(scan_segment(text, &idx, &seg), restrict(&full, &seg), "구간 {s}..{e}: {text:?}");
            }
        }
    }
    // 스크롤로 구간이 바뀌어도 앞 구간 결과를 남긴다
    let mut t = String::new();
    for i in 0..300 {
        t.push_str(&format!("# 제목 {i}\n\n글 **{i}** $x_{i}$\n\n"));
    }
    let idx = SegmentIndex::new(&t);
    let (a, b) = (idx.segment_for(0..20, 10), idx.segment_for(200..220, 10));
    let mut scan_b = scan_segment(&t, &idx, &b);
    scan_b.merge_outside(&scan_segment(&t, &idx, &a), &b, 0..t.len(), 0..idx.line_count());
    let full = scan_segment(&t, &idx, &idx.whole());
    assert_eq!(scan_b.marks.len(), restrict(&full, &a).marks.len() + restrict(&full, &b).marks.len());
}

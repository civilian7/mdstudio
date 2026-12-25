//! graphviz DOT(부분 집합) → layout-rs → SVG → PNG. 흰 바탕으로 굽는다(선·글자가 검정이라 어두운 테마에서도 읽히게).
//!
//! (docs/80 P1) layout-rs 0.1.3 의 낱말 읽기(`lexer.rs` `read_identifier`)는 ASCII 글자·숫자·`_` 만 이름으로 읽어, 따옴표 없는 한글
//! 노드 이름(`시작 -> 열기`)을 `Unknown token` 으로 거절한다. 진짜 Graphviz 는 이름 글자에 0x80 이상 바이트를 넣으므로(DOT 문법
//! `ID` — 원본 미리보기는 viz.js = 진짜 Graphviz) 그리기 전에 그런 이름만 따옴표로 감싼다([`quote_non_ascii_ids`]). 따옴표 이름과
//! 따옴표 없는 이름은 Graphviz 에서 같은 뜻이라 모양은 바뀌지 않는다.

use std::borrow::Cow;

use layout::backends::svg::SVGWriter;
use layout::gv::{DotParser, GraphBuilder, Lexer, Token};

use crate::{DiagramOptions, Picture, RenderError, raster};

/// 괄호(`{`·`[`) 중첩 상한([`nesting_depth`]). layout-rs 0.1.3 의 파서·`GraphBuilder` 는 subgraph 마다 재귀해 `subgraph {`×2000(22KB)이면
/// 스택을 넘친다(프로세스 종료 — `catch_unwind` 로 못 잡는다, docs/93 재점검). 보통 그래프는 몇 단계다.
pub const MAX_DOT_NESTING: usize = 64;

/// 간선·노드 수 상한(docs/93 재점검). layout-rs 0.1.3 배치는 크기에 대해 제곱보다 빨리 늘고 끊을 수 없다(릴리스: 노드 40개에
/// 간선 500 0.6초 · 1000 4.1초 · 2000 22.5초, 사슬 2000 9.4초). 문서 안 그림으로는 넉넉한 값.
pub const MAX_DOT_EDGES: usize = 500;
pub const MAX_DOT_NODES: usize = 1000;

pub(crate) fn render(source: &str, opts: &DiagramOptions) -> Result<Picture, RenderError> {
    // 깊이는 **파서에 넘길 글**(따옴표를 붙인 뒤)로 잰다 — 따옴표가 붙으면 렉서가 보는 문자열 경계가 달라질 수 있다
    let source = quote_non_ascii_ids(source);
    let depth = nesting_depth(&source);
    if depth > MAX_DOT_NESTING {
        return Err(RenderError::Syntax(format!("graph nesting too deep ({depth} > {MAX_DOT_NESTING})")));
    }
    let mut parser = DotParser::new(&source);
    let graph = parser.process().map_err(RenderError::Syntax)?;
    let edges = edge_count(&graph.list);
    if edges > MAX_DOT_EDGES {
        return Err(RenderError::Failed(format!("graph too large ({edges} edges > {MAX_DOT_EDGES})")));
    }
    let mut builder = GraphBuilder::new();
    builder.visit_graph(&graph);
    let mut vg = builder.get();
    if vg.num_nodes() == 0 {
        return Err(RenderError::Empty);
    }
    if vg.num_nodes() > MAX_DOT_NODES {
        return Err(RenderError::Failed(format!("graph too large ({} nodes > {MAX_DOT_NODES})", vg.num_nodes())));
    }
    let mut svg = SVGWriter::new();
    vg.do_it(false, false, false, &mut svg);
    let text = svg.finalize();
    let (png, w, h, _) = raster::svg_to_png(&text, opts.scale, (opts.max_width, opts.max_height), Some([255, 255, 255, 255]), true)?;
    Ok(Picture { png, width: w, height: h, baseline: None })
}

/// 간선 수(`a -> b -> c` 는 둘, subgraph 안도 센다 — 중첩은 [`MAX_DOT_NESTING`] 으로 이미 얕다).
fn edge_count(list: &layout::gv::parser::ast::StmtList) -> usize {
    use layout::gv::parser::ast::Stmt;
    list.list
        .iter()
        .map(|s| match s {
            Stmt::Edge(e) => e.to.len(),
            Stmt::SubGraph(g) => edge_count(&g.list),
            _ => 0,
        })
        .sum()
}

/// 파서가 보게 될 가장 깊은 괄호(`{`·`[`) 중첩. **layout-rs 의 렉서로 직접 토큰을 내어** 센다(재점검 4, 2026-11-15) — 파서가
/// 받는 토큰과 글자 하나 다르지 않다. 예전에는 주석·문자열·HTML 이름을 따로 흉내 냈는데 렉서와 어긋났다: 렉서(`lexer.rs`
/// `skip_comment`)는 `//` 주석을 줄 끝이 아니라 **첫 ASCII 제어 글자**(탭·CR 포함)에서 끝내고, `#` 줄 주석과 `<…>` HTML 이름은
/// 아예 모른다(오류 토큰). 그래서 `digraph G { //<탭> subgraph { …×2000` 한 줄이 검사에는 깊이 1, 파서에는 2000단계 재귀(스택
/// 넘침 = 프로세스 종료)였다. 렉서는 재귀가 없고 선형이다. 오류 토큰·끝(NUL 글자도 끝으로 읽는다)에서 멈춘다 — 파서도 거기서 멈춘다.
/// 짝 없는 닫는 괄호는 무시. [`quote_non_ascii_ids`] 를 거친 글(파서에 넘길 그 글)에 쓸 것.
///
/// **이름·문자열 값 안의 `{` 중첩도 함께 본다**: `shape=record`·`Mrecord` 노드의 라벨은 layout-rs 의 레코드 파서
/// (`gv/record.rs` `RecordParser::parse`)가 `{` 마다 재귀해 읽고, 그리는 쪽도 같은 깊이로 재귀한다 —
/// `a [shape=record label="{{{{…×10만"]` 한 줄이면 스택이 넘친다(문자열 안이라 토큰 중첩은 1이다). 어느 문자열이 레코드 라벨이
/// 될지는 속성 차례에 달려 있어 가리지 않는다(라벨에 짝 없는 `{` 가 64개를 넘는 그래프는 없다시피 하다).
pub fn nesting_depth(source: &str) -> usize {
    let mut lexer = Lexer::from_string(source);
    let (mut depth, mut max) = (0usize, 0usize);
    loop {
        match lexer.next_token() {
            Token::EOF | Token::Error(_) => return max,
            Token::Identifier(text) => {
                let mut inner = 0usize;
                for c in text.chars() {
                    match c {
                        '{' => {
                            inner += 1;
                            max = max.max(inner);
                        }
                        '}' => inner = inner.saturating_sub(1),
                        _ => {}
                    }
                }
            }
            Token::OpenBrace | Token::OpenBracket => {
                depth += 1;
                max = max.max(depth);
            }
            Token::CloseBrace | Token::CloseBracket => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
}

/// 따옴표 없는 이름(글자·숫자·`_`·ASCII 밖 글자가 이어진 것) 중 ASCII 밖 글자가 든 것을 `"…"` 로 감싼다. 문자열 `"…"`·HTML 이름
/// `<…>`·주석(`//`·`/* */`·줄 맨 앞 `#`) 안은 건드리지 않는다. 바꿀 것이 없으면 빌린 글 그대로.
pub fn quote_non_ascii_ids(source: &str) -> Cow<'_, str> {
    if source.is_ascii() {
        return Cow::Borrowed(source);
    }
    let id_char = |c: char| c.is_ascii_alphanumeric() || c == '_' || !c.is_ascii();
    let mut out = String::with_capacity(source.len() + 16);
    let mut changed = false;
    let mut chars = source.char_indices().peekable();
    let mut line_start = true;
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => {
                // 문자열(역슬래시 이스케이프)
                out.push(c);
                let mut esc = false;
                for (_, d) in chars.by_ref() {
                    out.push(d);
                    if esc {
                        esc = false;
                    } else if d == '\\' {
                        esc = true;
                    } else if d == '"' {
                        break;
                    }
                }
            }
            '<' => {
                // HTML 이름(꺾쇠 짝)
                out.push(c);
                let mut depth = 1;
                for (_, d) in chars.by_ref() {
                    out.push(d);
                    match d {
                        '<' => depth += 1,
                        '>' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                }
            }
            '/' if matches!(chars.peek(), Some((_, '/'))) => {
                for (_, d) in std::iter::once((i, c)).chain(chars.by_ref()) {
                    out.push(d);
                    if d == '\n' {
                        break;
                    }
                }
                line_start = true;
                continue;
            }
            '/' if matches!(chars.peek(), Some((_, '*'))) => {
                out.push(c);
                let mut prev = '\0';
                for (_, d) in chars.by_ref() {
                    out.push(d);
                    if prev == '*' && d == '/' {
                        break;
                    }
                    prev = d;
                }
            }
            '#' if line_start => {
                for (_, d) in std::iter::once((i, c)).chain(chars.by_ref()) {
                    out.push(d);
                    if d == '\n' {
                        break;
                    }
                }
                line_start = true;
                continue;
            }
            c if id_char(c) => {
                let mut end = i + c.len_utf8();
                while let Some(&(j, d)) = chars.peek() {
                    if !id_char(d) {
                        break;
                    }
                    end = j + d.len_utf8();
                    chars.next();
                }
                let word = &source[i..end];
                if word.is_ascii() {
                    out.push_str(word);
                } else {
                    out.push('"');
                    out.push_str(word);
                    out.push('"');
                    changed = true;
                }
            }
            c => out.push(c),
        }
        line_start = c == '\n' || (line_start && (c == ' ' || c == '\t' || c == '\r'));
    }
    if changed { Cow::Owned(out) } else { Cow::Borrowed(source) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_only_bare_non_ascii_ids() {
        assert_eq!(quote_non_ascii_ids("digraph g { a -> b }"), "digraph g { a -> b }");
        assert_eq!(
            quote_non_ascii_ids("digraph state {\n  node [shape=circle];\n  시작 -> 열기;\n  편집 -> 편집 [label=\"고치는 중\"];\n}"),
            "digraph state {\n  node [shape=circle];\n  \"시작\" -> \"열기\";\n  \"편집\" -> \"편집\" [label=\"고치는 중\"];\n}"
        );
        // 섞인 이름은 통째로, 문자열·HTML 이름·주석 안은 그대로
        assert_eq!(quote_non_ascii_ids("a1가 -> b; // 주석 가\n/* 나 */ x [label=<가<b>나</b>>]"), "\"a1가\" -> b; // 주석 가\n/* 나 */ x [label=<가<b>나</b>>]");
        assert_eq!(quote_non_ascii_ids("# 줄 주석 가\n가 -> 나"), "# 줄 주석 가\n\"가\" -> \"나\"");
    }

    /// docs/93 재점검: 깊은 subgraph 중첩은 파서에 넘기지 않고 오류(스택 넘침 = 프로세스 종료 대신).
    #[test]
    fn deep_nesting_is_refused_before_parsing() {
        assert_eq!(nesting_depth("digraph G { subgraph cluster_a { a -> b [label=\"{{{\"]; } // {{{\n# {{\n/* {{ */ }"), 3);
        // 렉서는 HTML 이름 `<…>` 을 모른다(오류 토큰 — 파서도 거기서 멈춘다)
        assert_eq!(nesting_depth("digraph { a [label=<<b>{x}</b>>] }"), 2);
        let deep = format!("digraph G {{ {} a; {} }}", "subgraph { ".repeat(2_000), "} ".repeat(2_000));
        let t = std::time::Instant::now();
        assert!(matches!(render(&deep, &DiagramOptions::default()), Err(RenderError::Syntax(m)) if m.contains("too deep")));
        let open = format!("digraph G {{ {}", "{ ".repeat(100_000));
        assert!(render(&open, &DiagramOptions::default()).is_err());
        assert!(t.elapsed() < std::time::Duration::from_secs(1));
        // 상한 안쪽은 그린다
        let ok = format!("digraph G {{ {} a -> b; {} }}", "subgraph { ".repeat(MAX_DOT_NESTING - 1), "} ".repeat(MAX_DOT_NESTING - 1));
        assert!(render(&ok, &DiagramOptions { scale: 1.0, ..Default::default() }).is_ok());
    }

    /// 재점검 4(2026-11-15): 검사가 렉서와 어긋나던 우회 — `//` 주석은 첫 제어 글자(탭·CR)에서 끝난다. 스택 넘침은 시험
    /// 프로세스를 죽이므로 「검사가 거절한다」만 본다(파서에 넘기지 않는다).
    #[test]
    fn comment_tricks_do_not_hide_nesting() {
        let deep = |head: &str| format!("digraph G {{ {head} {} a; {} }}", "subgraph { ".repeat(2_000), "} ".repeat(2_000));
        for head in [
            "//\t",
            "//\r",
            "// 주석\t",
            "//\u{1}",
            "//\u{7f}",
            "//\u{c}",
            "/* */",
            "/**/ //\t",
            "/",
            "/ /",
            "x [label=\"a\\\"\"];",
            "x [label=\"//\"];",
        ] {
            let src = deep(head);
            let depth = nesting_depth(&quote_non_ascii_ids(&src));
            assert!(depth > 2_000, "{head:?}: 깊이 {depth}");
            assert!(matches!(render(&src, &DiagramOptions::default()), Err(RenderError::Syntax(m)) if m.contains("too deep")), "{head:?}");
        }
        // 따옴표를 붙이면 문자열 경계가 달라지는 글(주석 안 따옴표 + 한글 이름): 검사는 파서에 넘길 글로 잰다 — 렉서가 한글에서
        // 오류 토큰을 내고 멈추므로 파서도 깊이 1에서 끝난다(오류로 돌아온다)
        let quoted = deep("//\t\" \n 가 \" ;");
        assert_eq!(nesting_depth(&quote_non_ascii_ids(&quoted)), 1);
        assert!(render(&quoted, &DiagramOptions::default()).is_err());
        // 닫는 괄호를 주석 뒤에 두어도, 줄바꿈 없는 한 줄이어도
        assert!(nesting_depth(&format!("digraph {{ {} //\t {}", "{ ".repeat(100), "} ".repeat(100))) > 64);
        // 렉서가 가리는 것은 그대로 가린다: `/* */`·제어 글자 없는 `//`. 문자열 안 `{` 는 토큰은 아니지만 레코드 라벨의 깊이로 센다
        assert_eq!(nesting_depth("digraph { a [label=\"x\"]; /* {{{{ */ // {{{{ 끝\n }"), 2);
        assert_eq!(nesting_depth("digraph { a [label=\"{{{{\"]; }"), 4);
        assert_eq!(nesting_depth("digraph { a [label=\"{a|{b|c}}|{d}\"]; }"), 2);
        // 레코드 라벨의 `{` 중첩: 레코드 파서가 `{` 마다 재귀한다 — 깊으면 파서에 넘기지 않는다(이스케이프한 `\{` 도 같은 글자다)
        for label in ["{".repeat(100_000), "\\{".repeat(100_000),format!("{}x{}", "{a|".repeat(5_000), "}".repeat(5_000))] {
            let src = format!("digraph {{ a [shape=record label=\"{label}\"]; a -> b; }}");
            assert!(matches!(render(&src, &DiagramOptions::default()), Err(RenderError::Syntax(m)) if m.contains("too deep")), "{}", &label[..8]);
        }
        let record = "digraph { a [shape=record label=\"{left|{mid|{x|y}}|right}\"]; a -> b; }";
        assert!(render(record, &DiagramOptions { scale: 1.0, ..Default::default() }).is_ok());

        // 글 끝에서 끝나는 `//` 주석은 렉서가 **마지막 글자**를 토큰으로 낸다(`skip_comment` 가 끝에서 글자를 비우지 않는다) —
        // 흉내 낸 검사였다면 또 어긋났을 자리
        assert_eq!(nesting_depth("digraph { // {{{{"), 2);
        assert_eq!(nesting_depth("digraph { // {{{{ x"), 1);
        // 큰 글도 선형
        let big = format!("digraph {{ {} }}", "a -> b; // c\n".repeat(200_000));
        let t = std::time::Instant::now();
        assert_eq!(nesting_depth(&big), 1);
        assert!(t.elapsed() < std::time::Duration::from_secs(5));
    }

    /// docs/93 재점검: 배치 전에 크기를 본다(간선 2000 = 22초 → 바로 오류). 상한 안쪽(간선 500 사슬)은 그린다.
    #[test]
    fn large_graphs_are_refused_before_layout() {
        let chain = |n: usize| format!("digraph {{ {} }}", (0..n).map(|i| format!("n{i} -> n{};", i + 1)).collect::<String>());
        let dense = format!("digraph {{ {} }}", (0..2_000).map(|i| format!("n{} -> n{};", i % 40, (i * 7) % 40)).collect::<String>());
        let t = std::time::Instant::now();
        assert!(matches!(render(&dense, &DiagramOptions::default()), Err(RenderError::Failed(m)) if m.contains("2000 edges")));
        assert!(matches!(render(&chain(MAX_DOT_EDGES + 1), &DiagramOptions::default()), Err(RenderError::Failed(m)) if m.contains("edges")));
        // `a -> b -> c` 는 간선 둘, subgraph 안도 센다
        let inner = format!("digraph {{ subgraph {{ {} }} }}", "a -> b -> c; ".repeat(MAX_DOT_EDGES / 2 + 1));
        assert!(matches!(render(&inner, &DiagramOptions::default()), Err(RenderError::Failed(m)) if m.contains("edges")));
        let nodes = format!("digraph {{ {} }}", (0..=MAX_DOT_NODES).map(|i| format!("n{i};")).collect::<String>());
        assert!(matches!(render(&nodes, &DiagramOptions::default()), Err(RenderError::Failed(m)) if m.contains("nodes")));
        assert!(t.elapsed() < std::time::Duration::from_secs(2));
        assert!(render(&chain(MAX_DOT_EDGES), &DiagramOptions { scale: 1.0, ..Default::default() }).is_ok());
    }

    #[test]
    fn korean_node_names_render() {
        let src = "digraph state {\n  node [shape=circle];\n\n  시작 -> 열기;\n  열기 -> 편집;\n  편집 -> 편집 [label=\"고치는 중\"];\n  편집 -> 저장;\n  저장 -> 끝;\n}";
        let pic = render(src, &DiagramOptions { scale: 1.0, ..Default::default() }).expect("한글 이름 그리기");
        assert!(pic.width > 0.0 && pic.height > 0.0);
    }
}

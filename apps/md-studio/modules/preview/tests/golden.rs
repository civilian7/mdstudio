//! 원본 LumiMD 웹 미리보기 골든과의 구조 비교(docs/80 시험 방법).
//!
//! 원본 `sc-mdview` 의 `npm run golden` 결과(`<mdview>\golden\*.html` — markdown-it 단계, 블록마다 `data-line`)를 정규화한
//! 「맨 위 블록 종류 + 그 안 인라인 표기 수」와, 같은 원문을 MDStudio 미리보기 경로(`prepare_blocks` → 파싱 → `transform`)로
//! 만든 같은 꼴을 줄 번호로 맞대어 본다. 원본 HTML 은 저장소에 넣지 않는다(결정 D8) — 경로만:
//! `LUMI_MDVIEW_DIR`(기본 `E:\SmartWorks\Component\web\mdview`)·`LUMI_LUMIMD_DOCS`(기본 `E:\Works\PROJECTS\LumiMarkdownEditor\data\docs`).
//! 없으면 건너뛴다.
//!
//! 알려진 차이는 `tests/golden_expected.txt` 에 적고 **줄어드는 것만 허용**한다(새 차이가 생기면 실패, 고친 것은 알림).
//! 기대 파일 다시 쓰기: `LUMI_GOLDEN_BLESS=1 cargo test -p md-studio-preview --test golden -- --nocapture`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use markdown::mdast::Node;
use md_studio_preview::syntax_ext::{self, ABBR, BLOCK_ID, BOX_LANG, SUB, SUP, TAG};

/// 비교하는 인라인 표기.
const FEATURES: [&str; 12] = ["mark", "sub", "sup", "ins", "tag", "blockid", "abbr", "strong", "em", "code", "del", "math"];

#[derive(Debug, Default, Clone)]
struct Block {
    kind: String,
    line: usize,
    feats: BTreeMap<&'static str, usize>,
}

// ── 골든 HTML ────────────────────────────────────────────────────────────────

struct Tag<'a> {
    name: String,
    closing: bool,
    void: bool,
    attrs: &'a str,
}

fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}=\"");
    let at = attrs.find(&pat)? + pat.len();
    let end = attrs[at..].find('"')?;
    Some(&attrs[at..at + end])
}

fn tags(html: &str) -> Vec<Tag<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    let b = html.as_bytes();
    while let Some(rel) = html[i..].find('<') {
        let s = i + rel;
        if html[s..].starts_with("<!--") {
            i = html[s..].find("-->").map_or(html.len(), |e| s + e + 3);
            continue;
        }
        let mut j = s + 1;
        let mut quote = None;
        while j < b.len() {
            match (quote, b[j]) {
                (None, b'"') | (None, b'\'') => quote = Some(b[j]),
                (Some(q), c) if c == q => quote = None,
                (None, b'>') => break,
                _ => {}
            }
            j += 1;
        }
        let inner = &html[s + 1..j.min(html.len())];
        i = (j + 1).min(html.len());
        let (closing, inner) = match inner.strip_prefix('/') {
            Some(r) => (true, r),
            None => (false, inner),
        };
        let nl = inner.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(inner.len());
        if nl == 0 {
            continue;
        }
        let name = inner[..nl].to_ascii_lowercase();
        let void = inner.ends_with('/') || matches!(name.as_str(), "hr" | "br" | "img" | "input" | "meta");
        out.push(Tag { name, closing, void, attrs: &inner[nl..] });
    }
    out
}

fn golden_blocks(html: &str) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let mut depth = 0usize;
    let mut cur: Option<Block> = None;
    // `<pre>` 안(코드 블록)의 `<code>` 는 인라인 코드가 아니다 — 연 깊이
    let mut pre_at: Option<usize> = None;
    for t in tags(html) {
        if depth == 0 && !t.closing {
            let class = attr(t.attrs, "class").unwrap_or("");
            if class.contains("footnotes") {
                break; // 각주 모음(끝으로 옮겨진 것)은 견주지 않는다
            }
            let kind = match t.name.as_str() {
                "div" if class.contains("md-math-block") => "math".to_string(),
                "div" => "div".to_string(),
                other => other.to_string(),
            };
            let line = attr(t.attrs, "data-line").and_then(|v| v.parse().ok());
            pre_at = (t.name == "pre").then_some(1);
            let block = Block { kind, line: line.unwrap_or(usize::MAX), feats: BTreeMap::new() };
            if t.void {
                if line.is_some() {
                    blocks.push(block);
                }
                continue;
            }
            cur = Some(block);
            depth = 1;
            continue;
        }
        if depth == 0 {
            continue;
        }
        if t.closing {
            if pre_at == Some(depth) {
                pre_at = None;
            }
            depth -= 1;
            if depth == 0
                && let Some(b) = cur.take()
                && b.line != usize::MAX
            {
                blocks.push(b);
            }
            continue;
        }
        let Some(b) = cur.as_mut() else { continue };
        if b.line == usize::MAX
            && let Some(l) = attr(t.attrs, "data-line").and_then(|v| v.parse().ok())
        {
            b.line = l; // `<pre><code data-line>`
        }
        let class = attr(t.attrs, "class").unwrap_or("");
        let feat = match t.name.as_str() {
            "mark" => Some("mark"),
            "sub" => Some("sub"),
            "sup" if !class.contains("footnote-ref") => Some("sup"),
            "ins" => Some("ins"),
            "span" if class.contains("md-tag") => Some("tag"),
            "span" if class.contains("md-block-id") => Some("blockid"),
            "abbr" => Some("abbr"),
            "span" if class.contains("md-math-inline") => Some("math"),
            "strong" => Some("strong"),
            "em" => Some("em"),
            "code" if pre_at.is_none() => Some("code"),
            "del" | "s" => Some("del"),
            _ => None,
        };
        if let Some(f) = feat {
            *b.feats.entry(f).or_default() += 1;
        }
        if !t.void {
            depth += 1;
            if t.name == "pre" && pre_at.is_none() {
                pre_at = Some(depth);
            }
        }
    }
    blocks
}

// ── MDStudio 쪽 ───────────────────────────────────────────────────────────────

fn count(node: &Node, src: &str, feats: &mut BTreeMap<&'static str, usize>) {
    let f = match node {
        Node::Html(h) if h.value == "<mark>" => Some("mark"),
        Node::Html(h) if h.value == "<u>" => Some("ins"),
        Node::MdxJsxTextElement(e) => match e.name.as_deref() {
            Some(SUB) => Some("sub"),
            Some(SUP) => Some("sup"),
            Some(TAG) => Some("tag"),
            Some(BLOCK_ID) => Some("blockid"),
            Some(ABBR) => Some("abbr"),
            _ => None,
        },
        Node::Strong(_) => Some("strong"),
        Node::Emphasis(_) => Some("em"),
        Node::InlineCode(_) => Some("code"),
        Node::Delete(_) => Some("del"),
        // 미리보기와 같은 판정: `$5 에서 $7` 같은 값은 수식으로 그리지 않는다(`MathInline` 플러그인)
        Node::InlineMath(_) => node.position().and_then(|p| {
            let source = src.get(p.start.offset..p.end.offset)?;
            md_studio_preview::inline_math::math_body(source, src[p.end.offset..].chars().next()).map(|_| "math")
        }),
        _ => None,
    };
    if let Some(f) = f {
        *feats.entry(f).or_default() += 1;
    }
    if let Node::Code(c) = node
        && c.lang.as_deref() == Some(BOX_LANG)
    {
        for b in our_blocks(&c.value) {
            for (k, v) in b.feats {
                *feats.entry(k).or_default() += v;
            }
        }
    }
    if let Some(children) = node.children() {
        children.iter().for_each(|c| count(c, src, feats));
    }
}

/// `LUMI_GOLDEN_RAW=1`: P0 앞(확장 문법 없음·단일 물결 취소선)으로 재어 「전」 수를 본다(기대 파일과 견주지 않는다).
fn raw_mode() -> bool {
    std::env::var("LUMI_GOLDEN_RAW").is_ok()
}

fn our_blocks(text: &str) -> Vec<Block> {
    if raw_mode() {
        let mut o = md_studio_preview::parse_options();
        o.gfm_strikethrough_single_tilde = true;
        let Some(root) = md_studio_preview::safe::parse_with(text, &o) else { return Vec::new() };
        return blocks_of(&root, text, false);
    }
    let ready = syntax_ext::prepare_blocks(text).into_owned();
    let Some(mut root) = md_studio_preview::safe::parse(&ready) else { return Vec::new() };
    // 약어 정의는 문서 전체에서 모은다(원본 `env.abbreviations` — 상자 안 글에도 걸린다, 앱 미리보기와 같은 길)
    DOC_ABBRS.with(|a| syntax_ext::transform_with(&mut root, &ready, &a.borrow()));
    blocks_of(&root, &ready, true)
}

thread_local! {
    /// 지금 견주는 문서의 약어 정의(상자 본문을 따로 파싱할 때도 같은 것).
    static DOC_ABBRS: std::cell::RefCell<syntax_ext::Abbrs> = std::cell::RefCell::default();
}

fn blocks_of(root: &Node, ready: &str, ext: bool) -> Vec<Block> {
    let mut out = Vec::new();
    for node in root.children().into_iter().flatten() {
        let Some(pos) = node.position() else { continue };
        let kind = match node {
            Node::Paragraph(_) if ext && syntax_ext::deflist(&ready[pos.start.offset..pos.end.offset]).is_some() => "dl".to_string(),
            Node::Paragraph(_) => "p".to_string(),
            Node::Heading(h) => format!("h{}", h.depth),
            Node::List(l) => if l.ordered { "ol" } else { "ul" }.to_string(),
            Node::Blockquote(_) => "blockquote".to_string(),
            Node::Code(c) if c.lang.as_deref() == Some(BOX_LANG) => "div".to_string(),
            Node::Code(c) if c.lang.as_deref() == Some("math") => "math".to_string(),
            Node::Code(_) => "pre".to_string(),
            Node::Math(_) => "math".to_string(),
            Node::Table(_) => "table".to_string(),
            Node::ThematicBreak(_) => "hr".to_string(),
            _ => continue, // 원시 HTML·앞맺음·각주 정의·링크 정의
        };
        let mut feats = BTreeMap::new();
        count(node, ready, &mut feats);
        out.push(Block { kind, line: pos.start.line - 1, feats });
    }
    out
}

/// 골든이 떼어 낸 앞맺음의 줄 수(원본 `stripFrontMatter`).
fn front_matter_lines(text: &str) -> usize {
    let lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    if lines.first().map(|l| l.trim()) != Some("---") {
        return 0;
    }
    (1..lines.len()).find(|&i| matches!(lines[i].trim(), "---" | "...")).map_or(0, |i| i + 1)
}

/// 문서 하나의 차이 목록.
fn diff(doc: &str, golden: &[Block], ours: &[Block]) -> Vec<String> {
    let mut out = Vec::new();
    let mut gi = 0;
    let mut oi = 0;
    while oi < ours.len() && golden.first().is_none_or(|g| ours[oi].line < g.line) {
        out.push(format!("{doc} · 줄 {}: MDStudio 만 {}", ours[oi].line, ours[oi].kind));
        oi += 1;
    }
    while gi < golden.len() {
        let g = &golden[gi];
        let next = golden.get(gi + 1).map_or(usize::MAX, |n| n.line);
        let mut group: Vec<&Block> = Vec::new();
        while oi < ours.len() && ours[oi].line < next {
            group.push(&ours[oi]);
            oi += 1;
        }
        if group.is_empty() {
            out.push(format!("{doc} · 줄 {}: 원본 {} 없음", g.line, g.kind));
        } else {
            let kinds: BTreeSet<&str> = group.iter().map(|b| b.kind.as_str()).collect();
            if kinds.len() != 1 || !kinds.contains(g.kind.as_str()) {
                out.push(format!("{doc} · 줄 {}: 종류 원본 {} / MDStudio {}", g.line, g.kind, kinds.into_iter().collect::<Vec<_>>().join("+")));
            } else if group.len() > 1 && g.kind != "dl" {
                // 원본은 정의 목록 하나를 빈 줄 너머까지 한 `<dl>` 로 묶는다 — 그것 말고는 블록 수도 같아야 한다
                out.push(format!("{doc} · 줄 {}: 원본 {} 1개 / MDStudio {}개 (줄 {})", g.line, g.kind, group.len(), group.iter().map(|b| b.line.to_string()).collect::<Vec<_>>().join(",")));
            }
            for f in FEATURES {
                let a = g.feats.get(f).copied().unwrap_or(0);
                let b: usize = group.iter().map(|o| o.feats.get(f).copied().unwrap_or(0)).sum();
                if a != b {
                    out.push(format!("{doc} · 줄 {} {}: {f} 원본 {a} / MDStudio {b}", g.line, g.kind));
                }
            }
        }
        gi += 1;
    }
    out
}

fn source_for(stem: &str, mdview: &Path, docs: &Path) -> Option<PathBuf> {
    let sample = mdview.join("samples").join(format!("{stem}.md"));
    if sample.exists() {
        return Some(sample);
    }
    let mut p = docs.to_path_buf();
    let parts: Vec<&str> = stem.split("__").collect();
    for (i, part) in parts.iter().enumerate() {
        // `0. 먼저 읽어 보세요` 처럼 이름에 점이 있으므로 set_extension 을 쓰지 않는다
        if i + 1 == parts.len() { p.push(format!("{part}.md")) } else { p.push(part) }
    }
    p.exists().then_some(p)
}

#[test]
fn golden_structure_matches_original() {
    let mdview = PathBuf::from(std::env::var("LUMI_MDVIEW_DIR").unwrap_or_else(|_| r"E:\SmartWorks\Component\web\mdview".into()));
    let docs = PathBuf::from(std::env::var("LUMI_LUMIMD_DOCS").unwrap_or_else(|_| r"E:\Works\PROJECTS\LumiMarkdownEditor\data\docs".into()));
    let golden_dir = mdview.join("golden");
    let Ok(entries) = std::fs::read_dir(&golden_dir) else {
        eprintln!("골든 비교 건너뜀: {} 없음", golden_dir.display());
        return;
    };
    let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "html")).collect();
    files.sort();
    let mut actual: BTreeSet<String> = BTreeSet::new();
    let mut compared = 0;
    for path in &files {
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let Some(src_path) = source_for(&stem, &mdview, &docs) else {
            eprintln!("원문 없음(건너뜀): {stem}");
            continue;
        };
        let html = std::fs::read_to_string(path).unwrap();
        let src = std::fs::read_to_string(&src_path).unwrap();
        let src = src.strip_prefix('\u{feff}').unwrap_or(&src);
        let off = front_matter_lines(src);
        let golden = golden_blocks(&html);
        DOC_ABBRS.with(|a| *a.borrow_mut() = md_studio_preview::abbr::defs(src));
        let ours: Vec<Block> = our_blocks(src)
            .into_iter()
            .filter(|b| b.line >= off)
            .map(|mut b| {
                b.line -= off;
                b
            })
            .collect();
        actual.extend(diff(&stem, &golden, &ours));
        compared += 1;
    }
    eprintln!("골든 비교: 문서 {compared}개, 차이 {}건", actual.len());
    if raw_mode() {
        actual.iter().for_each(|a| eprintln!("  {a}"));
        return;
    }
    let expected_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("golden_expected.txt");
    if std::env::var("LUMI_GOLDEN_BLESS").is_ok() {
        let mut s = String::from("# 원본 골든과의 알려진 차이(tests/golden.rs). 줄어드는 것만 허용 — 고치면 이 줄을 지운다.\n");
        for a in &actual {
            s.push_str(a);
            s.push('\n');
        }
        std::fs::write(&expected_path, s).unwrap();
        return;
    }
    let expected: BTreeSet<String> = std::fs::read_to_string(&expected_path)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    let fixed: Vec<&String> = expected.difference(&actual).collect();
    if !fixed.is_empty() {
        eprintln!("고쳐진 차이 {}건(기대 파일에서 지워도 된다):", fixed.len());
        fixed.iter().for_each(|f| eprintln!("  {f}"));
    }
    let new: Vec<&String> = actual.difference(&expected).collect();
    assert!(new.is_empty(), "원본 골든과 새 차이 {}건:\n{}", new.len(), new.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
}

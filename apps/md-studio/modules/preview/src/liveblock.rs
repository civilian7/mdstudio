//! 실시간 미리보기의 소스 편집기 안 위젯 자리(7차 D, 원본 `LumiMD.LivePreview`·`LiveScan`·`LiveTable`의 소스 안 덧그림):
//! 맨 위 블록 가운데 제목(1~6단계)·파이프 표·블록 수식(`$$`)·홀로 선 그림(`![](…)` 한 줄)을 찾는다.
//!
//! 미리보기와 **같은 파서·같은 옵션**(`crate::parse_options`)을 써서 코드 블록 안 `#`·`|`는 잡지 않는다.
//! 편집기 쪽(앱 `live_blocks.rs`)은 이 자리마다 포크 편집기 블록(`EditorBlock`: 원문 줄 위 덧그림 + 줄 아래 빈 칸)을 둔다.
//!
//! (9차 G) 목록·인용 **안**의 표·블록 수식도 잡는다(원본 `LiveScan` 은 컨테이너 안 블록도 위젯으로 그렸다). 그 블록의 원문 줄 앞에는
//! 컨테이너 표식(`> `·목록 들여쓰기)이 붙어 있어 [`LiveBlock::indent`] 에 첫 줄 앞 표식 길이를 두고, 표는 표식을 뗀 줄로 읽는다
//! ([`container_prefix`] — 칸 고치기도 같은 함수로 떼고 다시 붙인다). 제목·그림은 예전처럼 맨 위 블록만.
//! (2026-11-06) 울타리 코드 블록 ```` ```mermaid ````·```` ```dot ````(`graphviz`·`gv`)는 [`LiveKind::Diagram`], ```` ```math ```` 는
//! 블록 수식과 같은 [`LiveKind::Math`] 로 낸다 — 편집기가 미리보기와 같은 엔진으로 배경에서 구워 그린다.

use markdown::mdast::Node;
use md_studio_insert::table::{Table, parse_table};

/// 위젯 종류.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveKind {
    /// 제목(단계 1~6)과 보이는 글. 편집기는 원문 줄을 단계별 글자 배율로 키운다(덮지 않음 — 안쪽 꾸밈이 그대로).
    Heading { level: u8, text: String },
    /// 파이프 표(머리글 + 본문).
    Table(Table),
    /// 블록 수식 알맹이(`$$`를 뺀 LaTeX).
    Math(String),
    /// 그림만 든 한 줄 문단(2026-11-06: 여러 개·위키 그림 `![[x.png]]` 도): 그림마다 주소·대체 글.
    Images(Vec<LiveImage>),
    /// 수평선(`---`·`***`·`___`, 2026-11-06) — 편집기는 원문 줄을 덮고 가는 선 하나로 그린다(원본 `RULE_HEIGHT_96`).
    Rule,
    /// 다이어그램 울타리 코드 블록(2026-11-06): 종류와 원문(울타리 안 글).
    Diagram { kind: DiagramLang, source: String },
    /// 그 밖의 울타리 코드 블록(2026-11-06, 코드 블록 상자): 언어 이름(없으면 빈 글)과 안쪽 글 — 편집기는 여는 울타리 줄에 언어
    /// 꼬리표와 [복사] 단추를 그린다.
    Code { lang: String, value: String },
}

/// 줄 안 그림 하나: 주소(위키 그림은 대상 이름)·대체 글.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveImage {
    pub url: String,
    pub alt: String,
}

fn is_image_name(name: &str) -> bool {
    let name = name.split(['#', '?']).next().unwrap_or(name).to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".svg", ".ico", ".avif"].iter().any(|e| name.ends_with(e))
}

/// 줄이 위키 그림(`![[그림.png]]`·`![[그림.png|너비]]`)과 빈칸만으로 되어 있으면 그 그림들. 하나라도 그림이 아니면 `None`.
pub fn wiki_images(line: &str) -> Option<Vec<LiveImage>> {
    let mut rest = line.trim();
    let mut out = Vec::new();
    while !rest.is_empty() {
        // 마크다운 그림 `![대체](주소)` 도 섞일 수 있다(주소 안 빈칸·괄호는 받지 않는다)
        if !rest.starts_with("![[") {
            let alt_end = rest.strip_prefix("![")?.find("](")?;
            let url_end = rest[2 + alt_end + 2..].find(')')?;
            let url = &rest[2 + alt_end + 2..2 + alt_end + 2 + url_end];
            if url.is_empty() || url.contains(char::is_whitespace) {
                return None;
            }
            out.push(LiveImage { url: url.to_string(), alt: rest[2..2 + alt_end].to_string() });
            rest = rest[2 + alt_end + 2 + url_end + 1..].trim_start();
            continue;
        }
        let body_end = rest.strip_prefix("![[")?.find("]]")?;
        let body = &rest[3..3 + body_end];
        let (name, alt) = body.split_once('|').unwrap_or((body, ""));
        if body.contains('[') || !is_image_name(name.trim()) {
            return None;
        }
        // 대체 글: `|너비`(숫자·`100x200`)는 크기라 버린다
        let alt = alt.trim();
        let alt = if alt.chars().all(|c| c.is_ascii_digit() || c == 'x') { "" } else { alt };
        out.push(LiveImage { url: name.trim().to_string(), alt: alt.to_string() });
        rest = rest[3 + body_end + 2..].trim_start();
    }
    (!out.is_empty()).then_some(out)
}

/// 다이어그램 종류(미리보기 `md_studio_render::diagram_kind` 와 같은 언어 이름 — 이 크레이트는 엔진을 모른다).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagramLang {
    Mermaid,
    Graphviz,
}

/// 코드 블록 언어 → 다이어그램 종류(대소문자 무시, 첫 낱말만).
pub fn diagram_lang(lang: &str) -> Option<DiagramLang> {
    let lang = lang.trim().split(|c: char| c.is_whitespace() || c == '{').next().unwrap_or("");
    match lang.to_ascii_lowercase().as_str() {
        "mermaid" | "mmd" => Some(DiagramLang::Mermaid),
        "dot" | "graphviz" | "gv" => Some(DiagramLang::Graphviz),
        _ => None,
    }
}

/// 닫힌 울타리 코드 블록인가(첫 줄이 울타리로 시작하고 마지막 줄이 같은 울타리 글자만). 닫히지 않은 블록은 문서 끝까지 이어져
/// 구간 파싱과 전체 파싱의 끝 줄이 달라지므로 코드 상자를 두지 않는다.
fn closed_fence(lines: &[&str], first: usize, last: usize, indent: usize) -> bool {
    if last <= first {
        return false;
    }
    let (Some(open), Some(close)) = (lines.get(first), lines.get(last)) else { return false };
    let open = open[container_prefix(open, indent, true)..].trim_start();
    let Some(fence) = open.chars().next().filter(|c| *c == '`' || *c == '~') else { return false };
    let close = close[container_prefix(close, indent, false)..].trim();
    close.len() >= 3 && close.chars().all(|c| c == fence)
}

/// 코드 블록 언어가 ```` ```math ```` 인가.
fn is_math_lang(lang: &str) -> bool {
    lang.trim().split(|c: char| c.is_whitespace() || c == '{').next().is_some_and(|l| l.eq_ignore_ascii_case("math"))
}

/// 위젯 하나: 원문 줄(0부터, 끝 줄 포함)과 종류.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveBlock {
    pub first_line: usize,
    pub last_line: usize,
    pub kind: LiveKind,
    /// 첫 줄 앞 컨테이너 표식 길이(바이트, 맨 위 블록은 0). 다른 줄은 [`container_prefix`].
    pub indent: usize,
}

/// 블록 줄 앞 컨테이너 표식 길이(바이트): 첫 줄(`first`)은 `indent` 그대로(목록 표식 `- ` 도 든다), 나머지 줄은 앞의 공백·탭·`>`
/// 를 `indent` 바이트까지.
pub fn container_prefix(line: &str, indent: usize, first: bool) -> usize {
    if first {
        return indent.min(line.len());
    }
    line.bytes().take(indent).take_while(|b| matches!(b, b' ' | b'\t' | b'>')).count()
}

impl LiveBlock {
    /// 같은 위젯이면 같은 값(편집기 블록 표지 — 줄이 움직여도 내용이 같으면 같다, 같은 내용이 여럿이면 차례를 섞는다).
    pub fn key(&self, nth: usize) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        format!("{:?}", self.kind).hash(&mut h);
        nth.hash(&mut h);
        h.finish()
    }
}

fn last_line(p: &markdown::unist::Position) -> usize {
    // 끝 자리가 줄 처음(열 1)이면 그 줄은 블록에 들지 않는다(BlockMap 과 같은 규칙)
    if p.end.column == 1 && p.end.line > p.start.line { p.end.line - 2 } else { p.end.line - 1 }
}

/// 문서의 위젯 자리(줄 순서). 너무 큰 표(행 500 넘음)는 빼고, 그 밖은 모두. 목록·인용 안의 표·블록 수식도.
pub fn live_blocks(text: &str) -> Vec<LiveBlock> {
    crate::safe::parse(text).map(|root| blocks_of(&root, text)).unwrap_or_default()
}

/// 이미 파싱한 나무(`text` 를 파싱한 것)의 위젯 자리(`text` 기준 줄). 구간 파싱([`crate::segment`])이 쓴다.
pub fn blocks_of(root: &Node, text: &str) -> Vec<LiveBlock> {
    let Node::Root(root) = root else { return Vec::new() };
    let lines: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut starts = vec![0usize];
    starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
    let mut out = Vec::new();
    for n in &root.children {
        scan(n, true, &lines, &starts, &mut out);
    }
    out
}

/// 블록 하나(맨 위면 `top`)를 보고, 목록·인용이면 안으로 들어간다.
fn scan(n: &Node, top: bool, lines: &[&str], starts: &[usize], out: &mut Vec<LiveBlock>) {
    match n {
        Node::Blockquote(_) | Node::List(_) | Node::ListItem(_) => {
            for c in n.children().into_iter().flatten() {
                scan(c, false, lines, starts, out);
            }
            return;
        }
        _ => {}
    }
    let Some(p) = n.position() else { return };
    let (first, last) = (p.start.line.saturating_sub(1), last_line(p));
    let indent = if top { 0 } else { p.start.offset.saturating_sub(starts.get(first).copied().unwrap_or(0)) };
    let kind = match n {
        Node::Heading(h) if top && (1..=6).contains(&h.depth) => {
            let text = n.to_string();
            Some(LiveKind::Heading { level: h.depth, text: text.trim().to_string() })
        }
        Node::Table(_) if last - first < 500 && last < lines.len() => {
            if top {
                parse_table(lines, first, last).map(LiveKind::Table)
            } else {
                let body: Vec<&str> = (first..=last).map(|l| &lines[l][container_prefix(lines[l], indent, l == first)..]).collect();
                parse_table(&body, 0, body.len() - 1).map(LiveKind::Table)
            }
        }
        Node::Math(m) if !m.value.trim().is_empty() => Some(LiveKind::Math(m.value.clone())),
        Node::ThematicBreak(_) if first == last => Some(LiveKind::Rule),
        // 울타리 코드 블록만(들여쓴 코드는 언어가 없다), 빈 블록은 그리지 않는다
        Node::Code(c) if !c.value.trim().is_empty() => match c.lang.as_deref() {
            Some(l) if is_math_lang(l) => Some(LiveKind::Math(c.value.clone())),
            Some(l) => match diagram_lang(l) {
                Some(kind) => Some(LiveKind::Diagram { kind, source: c.value.clone() }),
                None => closed_fence(lines, first, last, indent).then(|| LiveKind::Code { lang: l.trim().to_string(), value: c.value.clone() }),
            },
            // 들여쓴 코드는 울타리가 없다
            None => closed_fence(lines, first, last, indent).then(|| LiveKind::Code { lang: String::new(), value: c.value.clone() }),
        },
        // 그림만 든 한 줄 문단(그림 사이 빈칸만 허용), 아니면 위키 그림만 든 줄
        Node::Paragraph(para) if top && first == last => {
            let mut imgs = Vec::new();
            let only = para.children.iter().all(|c| match c {
                Node::Image(img) => {
                    imgs.push(LiveImage { url: img.url.clone(), alt: img.alt.clone() });
                    true
                }
                Node::Text(t) => t.value.trim().is_empty(),
                _ => false,
            });
            if only && !imgs.is_empty() {
                Some(LiveKind::Images(imgs))
            } else {
                lines.get(first).and_then(|l| wiki_images(l)).map(LiveKind::Images)
            }
        }
        _ => None,
    };
    if let Some(kind) = kind {
        out.push(LiveBlock { first_line: first, last_line: last, kind, indent });
    }
}

/// (8차 E) 문장 속 수식 `$…$` 자리(원문 바이트 범위 — `$` 포함, 한 줄 안만)와 LaTeX. 미리보기와 같은 파서라 코드·블록 수식은
/// 잡지 않는다. 목록·인용·표 칸 안 것도 잡는다(편집기 쪽이 그 줄 위에 그림 칸을 둔다).
pub fn live_inline_math(text: &str) -> Vec<(std::ops::Range<usize>, String)> {
    crate::safe::parse(text).map(|root| inline_math_of(&root, text)).unwrap_or_default()
}

/// 이미 파싱한 나무(`text` 를 파싱한 것)의 문장 속 수식 자리. 구간 파싱([`crate::segment`])이 쓴다.
pub fn inline_math_of(root: &Node, text: &str) -> Vec<(std::ops::Range<usize>, String)> {
    fn walk(n: &Node, text: &str, out: &mut Vec<(std::ops::Range<usize>, String)>) {
        if let Node::InlineMath(m) = n {
            if let Some(p) = n.position() {
                let r = p.start.offset..p.end.offset;
                if r.end <= text.len() && !text[r.clone()].contains('\n') && !m.value.trim().is_empty() {
                    out.push((r, m.value.clone()));
                }
            }
            return;
        }
        if let Some(children) = n.children() {
            for c in children {
                walk(c, text, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, text, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_inline_math_in_text_lists_and_cells() {
        let src = "글 $a^2$ 과 $b$\n\n- 항목 $x_1$\n\n| $t$ | 2 |\n|---|---|\n\n`$코드$`\n\n$$\ny\n$$\n";
        let m = live_inline_math(src);
        let got: Vec<(&str, &str)> = m.iter().map(|(r, t)| (&src[r.clone()], t.as_str())).collect();
        assert_eq!(got, vec![("$a^2$", "a^2"), ("$b$", "b"), ("$x_1$", "x_1"), ("$t$", "t")], "코드·블록 수식은 빼고");
    }

    #[test]
    fn finds_headings_tables_math_and_lone_images() {
        let src = "# 제목 *하나*\n\n본문\n\n| a | b |\n|:--|--:|\n| 1 | 2 |\n\n$$\nx^2\n$$\n\n![그림](img/a.png)\n\n### 셋\n\n#### 넷\n\n```\n# 코드\n| x | y |\n```\n\n글 ![안](b.png) 글\n";
        let b = live_blocks(src);
        let kinds: Vec<(usize, usize, String)> = b
            .iter()
            .map(|x| {
                let k = match &x.kind {
                    LiveKind::Heading { level, text } => format!("h{level}:{text}"),
                    LiveKind::Table(t) => format!("table{}x{}", t.row_count(), t.col_count()),
                    LiveKind::Math(m) => format!("math:{}", m.trim()),
                    LiveKind::Images(v) => v.iter().map(|i| format!("img:{}:{}", i.url, i.alt)).collect::<Vec<_>>().join(","),
                    LiveKind::Rule => "rule".to_string(),
                    LiveKind::Diagram { kind, source } => format!("{kind:?}:{source}"),
                    LiveKind::Code { lang, value } => format!("code:{lang}:{}", value.lines().count()),
                };
                (x.first_line, x.last_line, k)
            })
            .collect();
        assert_eq!(
            kinds,
            vec![
                (0, 0, "h1:제목 하나".to_string()),
                (4, 6, "table2x2".to_string()),
                (8, 10, "math:x^2".to_string()),
                (12, 12, "img:img/a.png:그림".to_string()),
                (14, 14, "h3:셋".to_string()),
                (16, 16, "h4:넷".to_string()),
                // 코드 블록 자체는 코드 상자(2026-11-06)
                (18, 21, "code::2".to_string()),
            ],
            "코드 블록 안·문장 속 그림은 빼고"
        );
        // 같은 내용이어도 차례가 다르면 다른 표지
        assert_ne!(b[0].key(0), b[0].key(1));
        assert_eq!(b[0].key(0), live_blocks(src)[0].key(0));
    }

    /// 수평선(맨 위·인용 안), setext 밑줄·앞맺음 `---` 은 수평선이 아니다.
    #[test]
    fn thematic_breaks() {
        let b = live_blocks("---
t: 1
---

가

---

제목
---

> ***
");
        let rules: Vec<(usize, usize)> = b.iter().filter(|x| x.kind == LiveKind::Rule).map(|x| (x.first_line, x.indent)).collect();
        assert_eq!(rules, vec![(6, 0), (11, 2)]);
    }

    /// 다이어그램·수식 울타리: mermaid·dot·graphviz·math 는 위젯, 다른 언어·빈 블록·닫히지 않아도 블록 끝까지.
    #[test]
    fn diagram_and_math_fences() {
        let src = "```mermaid
graph TD; A-->B
```

```DOT
digraph{a->b}
```

```math
x^2
```

```rust
fn a(){}
```

```mermaid
```

- 항목

  ```gv
  graph{a}
  ```
";
        let got: Vec<(usize, usize, String)> = live_blocks(src)
            .iter()
            .map(|x| {
                let k = match &x.kind {
                    LiveKind::Diagram { kind, source } => format!("{kind:?}:{}", source.trim()),
                    LiveKind::Math(m) => format!("math:{}", m.trim()),
                    k => format!("{k:?}"),
                };
                (x.first_line, x.last_line, k)
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (0, 2, "Mermaid:graph TD; A-->B".to_string()),
                (4, 6, "Graphviz:digraph{a->b}".to_string()),
                (8, 10, "math:x^2".to_string()),
                (12, 14, r#"Code { lang: "rust", value: "fn a(){}" }"#.to_string()),
                (21, 23, "Graphviz:graph{a}".to_string()),
            ]
        );
        assert_eq!(diagram_lang("mermaid {theme}"), Some(DiagramLang::Mermaid));
        assert_eq!(diagram_lang("python"), None);
    }

    /// 한 줄 여러 그림·위키 그림(`![[x.png|너비]]`) — 글이 섞이면 아니다, 위키 문서 끌어오기는 그림이 아니다.
    #[test]
    fn several_and_wiki_images() {
        let src = "![가](a.png) ![나](b.jpg)\n\n![[c.png|200]] ![[d.svg|설명]]\n\n![[문서]]\n\n글 ![x](x.png)\n\n![e](e.png) ![[f.png]]\n";
        let got: Vec<(usize, Vec<(String, String)>)> = live_blocks(src)
            .into_iter()
            .filter_map(|b| match b.kind {
                LiveKind::Images(v) => Some((b.first_line, v.into_iter().map(|i| (i.url, i.alt)).collect())),
                _ => None,
            })
            .collect();
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            got,
            vec![
                (0, vec![s("a.png", "가"), s("b.jpg", "나")]),
                (2, vec![s("c.png", ""), s("d.svg", "설명")]),
                (8, vec![s("e.png", "e"), s("f.png", "")]),
            ]
        );
        assert_eq!(wiki_images("![[a.png]]x"), None);
    }

    #[test]
    fn setext_and_crlf() {
        let b = live_blocks("제목\r\n===\r\n\r\n| a |\r\n|---|\r\n| 1 |\r\n");
        assert_eq!((b[0].first_line, b[0].last_line), (0, 1));
        match &b[1].kind {
            LiveKind::Table(t) => assert_eq!(t.rows, vec![vec!["a".to_string()], vec!["1".to_string()]]),
            k => panic!("{k:?}"),
        }
    }

    #[test]
    fn tables_and_math_inside_quotes_and_lists() {
        let src = "> 인용
>
> | a | b |
> |---|---|
> | 1 | 2 |

- 항목

  $$
  x^2
  $$

  | c |
  |---|
  | 3 |

> ## 안 제목
";
        let b = live_blocks(src);
        let got: Vec<(usize, usize, usize, String)> = b
            .iter()
            .map(|x| {
                let k = match &x.kind {
                    LiveKind::Table(t) => format!("{:?}", t.rows),
                    LiveKind::Math(m) => format!("math:{}", m.trim()),
                    k => format!("{k:?}"),
                };
                (x.first_line, x.last_line, x.indent, k)
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (2, 4, 2, r#"[["a", "b"], ["1", "2"]]"#.to_string()),
                (8, 10, 2, "math:x^2".to_string()),
                (12, 14, 2, r#"[["c"], ["3"]]"#.to_string()),
            ],
            "인용 안 제목은 빼고"
        );
        assert_eq!(container_prefix("> | 1 | 2 |", 2, false), 2);
        assert_eq!(container_prefix(">| 1 |", 2, false), 1);
        assert_eq!(container_prefix("- | a |", 2, true), 2);
        assert_eq!(container_prefix("| top |", 0, false), 0);
    }
}

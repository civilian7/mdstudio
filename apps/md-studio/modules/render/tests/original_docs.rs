//! 원본 LumiMD 배포 문서(`LUMI_LUMIMD_DOCS`, 기본 `E:\Works\PROJECTS\LumiMarkdownEditor\data\docs`)와 원본 웹 미리보기 견본
//! (`LUMI_MDVIEW_DIR\samples`)의 수식·다이어그램을 미리보기와 같은 판정으로 모아 RaTeX·merman·layout-rs 로 그려 보고 실패 목록을
//! 찍는다(docs/80 P0 5). 측정용이라 무시 시험이다:
//! `cargo test -p md-studio-render --release --test original_docs -- --ignored --nocapture`

use std::path::{Path, PathBuf};

use markdown::mdast::Node;
use md_studio_render::{self as render, DiagramOptions, MathOptions};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

enum Item {
    Math { tex: String, display: bool },
    Diagram { lang: String, code: String },
}

fn collect(node: &Node, src: &str, line_of: &dyn Fn(usize) -> usize, out: &mut Vec<(usize, Item)>) {
    let line = node.position().map_or(0, |p| line_of(p.start.offset));
    match node {
        Node::Math(m) => out.push((line, Item::Math { tex: m.value.clone(), display: true })),
        Node::InlineMath(m) => {
            if let Some(p) = node.position()
                && let Some(s) = src.get(p.start.offset..p.end.offset)
                && md_studio_preview::inline_math::math_body(s, src[p.end.offset..].chars().next()).is_some()
            {
                out.push((line, Item::Math { tex: m.value.clone(), display: false }));
            }
        }
        Node::Code(c) => match c.lang.as_deref() {
            Some(l) if l.eq_ignore_ascii_case("math") => out.push((line, Item::Math { tex: c.value.clone(), display: true })),
            Some(l) if render::diagram_kind(l).is_some() => out.push((line, Item::Diagram { lang: l.to_string(), code: c.value.clone() })),
            _ => {}
        },
        _ => {}
    }
    if let Some(ch) = node.children() {
        ch.iter().for_each(|c| collect(c, src, line_of, out));
    }
}

#[test]
#[ignore = "측정 — 원본 문서가 있을 때만"]
fn original_docs_math_and_diagrams() {
    let docs = PathBuf::from(std::env::var("LUMI_LUMIMD_DOCS").unwrap_or_else(|_| r"E:\Works\PROJECTS\LumiMarkdownEditor\data\docs".into()));
    let mdview = PathBuf::from(std::env::var("LUMI_MDVIEW_DIR").unwrap_or_else(|_| r"E:\SmartWorks\Component\web\mdview".into()));
    let mut files = Vec::new();
    walk(&docs, &mut files);
    walk(&mdview.join("samples"), &mut files);
    files.sort();
    if files.is_empty() {
        eprintln!("원본 문서 없음 — 건너뜀");
        return;
    }
    let (mut total, mut failed) = (0, 0);
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let ready = md_studio_preview::syntax_ext::prepare_blocks(&text).into_owned();
        let Some(root) = md_studio_preview::safe::parse(&ready) else { continue };
        let line_of = |off: usize| ready[..off.min(ready.len())].matches('\n').count() + 1;
        let mut items = Vec::new();
        collect(&root, &ready, &line_of, &mut items);
        for (line, item) in items {
            total += 1;
            let (what, r) = match &item {
                Item::Math { tex, display } => (
                    format!("수식 `{}`", tex.trim().chars().take(50).collect::<String>().replace('\n', " ")),
                    render::math_svg(tex, &MathOptions { font_px: 16.0, display: *display, color: [0, 0, 0], scale: 1.0 }).map(|_| ()),
                ),
                Item::Diagram { lang, code } => (
                    format!("```{lang} {}", code.lines().next().unwrap_or("")),
                    render::diagram_png(render::diagram_kind(lang).unwrap(), code, &DiagramOptions { scale: 1.0, ..Default::default() }).map(|_| ()),
                ),
            };
            if let Err(e) = r {
                failed += 1;
                let name = f.strip_prefix(&docs).or_else(|_| f.strip_prefix(&mdview)).unwrap_or(f);
                println!("실패 · {} 줄 {line} · {what} · {e}", name.display());
            }
        }
    }
    println!("수식·다이어그램 {total}개 중 실패 {failed}개");
}

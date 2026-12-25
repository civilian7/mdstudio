//! .docx 내보내기 시험: 부품·XML 정형성·스키마 순서·핵심 요소, 그리고 `docx_to_markdown` 으로 되읽는 왕복.

use std::io::Read as _;

use quick_xml::Reader;
use quick_xml::events::Event;

use super::*;

/// 작은 PNG(w×h, 빨강).
fn tiny_png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(&vec![200u8; (w * h * 3) as usize]).unwrap();
    }
    out
}

const SAMPLE: &str = "---\ntitle: 분기 보고서\n---\n\n# 분기 보고\n\n매출이 **늘었다**. *기울임*과 ~~취소선~~, `코드 a<b`.\n\n\
[누리집](<https://example.com/a b?x=1&y=2>) 참고.\n\n## 목록\n\n- 첫째 항목\n  - 안쪽 항목\n- 둘째 항목\n\n3. 셋째부터\n4. 넷째\n\n\
- [ ] 할 일\n- [x] 한 일\n\n> 인용한 글\n> > 겹 인용\n\n```rust\nfn main() {\n\tprintln!(\"안녕\");\n}\n```\n\n\
### 표\n\n| 이름 | 수량 | 비고 |\n|:---|---:|:---:|\n| 사과 | 3 | 빨강 |\n| 배 |  |  |\n\n---\n\n\
![작은 그림](pic.png)\n\n![없는 그림](none.png) ![원격](https://example.com/x.png)\n\n수식 $a^2+b^2$ 끝.\n\n\
각주가 있다[^1].\n\n[^1]: 각주 내용 [링크](https://example.org).\n\n[^orphan]: 가리키지 않은 각주.\n";

fn parts(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
    let mut out = std::collections::BTreeMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        let mut b = Vec::new();
        f.read_to_end(&mut b).unwrap();
        out.insert(f.name().to_string(), b);
    }
    out
}

/// 정형성(이름 짝·깊이) + 몇몇 속성 요소의 자식 순서(ECMA-376 스키마 차례).
fn check_xml(name: &str, text: &str) {
    const ORDERS: &[(&str, &[&str])] = &[
        ("pPr", &["pStyle", "keepNext", "keepLines", "numPr", "pBdr", "shd", "tabs", "spacing", "ind", "jc", "outlineLvl", "rPr"]),
        (
            "rPr",
            &["rStyle", "rFonts", "b", "bCs", "i", "iCs", "strike", "color", "position", "sz", "szCs", "u", "shd", "vertAlign", "lang"],
        ),
        ("tblPr", &["tblStyle", "tblW", "jc", "tblInd", "tblBorders", "shd", "tblLayout", "tblCellMar", "tblLook"]),
        ("tcPr", &["tcW", "gridSpan", "vMerge", "tcBorders", "shd", "vAlign"]),
        ("lvl", &["start", "numFmt", "lvlText", "lvlJc", "pPr", "rPr"]),
        ("style", &["name", "basedOn", "next", "uiPriority", "semiHidden", "unhideWhenUsed", "qFormat", "pPr", "rPr", "tblPr"]),
        ("settings", &["zoom", "defaultTabStop", "characterSpacingControl", "footnotePr", "compat", "themeFontLang"]),
        ("sectPr", &["pgSz", "pgMar", "cols", "docGrid"]),
    ];
    let mut r = Reader::from_str(text);
    // (요소 이름, 마지막 자식 차례)
    let mut stack: Vec<(String, Option<usize>)> = Vec::new();
    let mut seen_root = false;
    loop {
        let ev = r.read_event().unwrap_or_else(|e| panic!("{name}: XML 오류 {e}"));
        let (local, start, end) = match &ev {
            Event::Start(e) => (String::from_utf8_lossy(e.local_name().as_ref()).into_owned(), true, false),
            Event::Empty(e) => (String::from_utf8_lossy(e.local_name().as_ref()).into_owned(), true, true),
            Event::End(_) => (String::new(), false, true),
            Event::Eof => break,
            _ => continue,
        };
        if start {
            if stack.is_empty() {
                assert!(!seen_root, "{name}: 뿌리가 둘");
                seen_root = true;
            }
            if let Some((parent, last)) = stack.last_mut()
                && let Some((_, order)) = ORDERS.iter().find(|(p, _)| p == parent)
                && let Some(ix) = order.iter().position(|c| *c == local)
            {
                assert!(last.is_none_or(|l| l <= ix), "{name}: <{parent}> 안 <{local}> 차례가 틀림");
                *last = Some(ix);
            }
            if !end {
                stack.push((local, None));
            }
        } else if end {
            stack.pop().unwrap_or_else(|| panic!("{name}: 짝 없는 닫는 태그"));
        }
    }
    assert!(stack.is_empty() && seen_root, "{name}: 닫히지 않은 요소");
}

fn render_sample(math: MathMode) -> (DocxResult, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("pic.png"), tiny_png(40, 20)).unwrap();
    let r = render(SAMPLE, &DocxOptions { title: String::new(), author: "홍길동".into(), doc_dir: Some(dir.path().to_path_buf()), math }).unwrap();
    (r, dir)
}

#[test]
fn package_has_required_parts_and_well_formed_xml() {
    let (r, _dir) = render_sample(MathMode::Tex);
    assert_eq!((r.pictures, r.images_as_text, r.footnotes, r.math_images, r.math_as_text), (1, 2, 1, 0, 0), "{r:?}");
    let p = parts(&r.bytes);
    for want in [
        "[Content_Types].xml",
        "_rels/.rels",
        "docProps/core.xml",
        "docProps/app.xml",
        "word/document.xml",
        "word/_rels/document.xml.rels",
        "word/styles.xml",
        "word/numbering.xml",
        "word/settings.xml",
        "word/footnotes.xml",
        "word/media/image1.png",
    ] {
        assert!(p.contains_key(want), "{want} 없음: {:?}", p.keys().collect::<Vec<_>>());
    }
    assert_eq!(p["word/media/image1.png"], tiny_png(40, 20), "그림 바이트 그대로");
    for (name, b) in &p {
        if name.ends_with(".xml") || name.ends_with(".rels") {
            let text = std::str::from_utf8(b).unwrap_or_else(|_| panic!("{name} UTF-8 아님"));
            check_xml(name, text);
        }
    }
    let doc = String::from_utf8(p["word/document.xml"].clone()).unwrap();
    for want in [
        "<w:pStyle w:val=\"Heading1\"/>",
        "<w:pStyle w:val=\"Heading2\"/>",
        "<w:pStyle w:val=\"Heading3\"/>",
        "<w:b/><w:bCs/>",
        "<w:i/><w:iCs/>",
        "<w:strike/>",
        "w:ascii=\"Consolas\"",
        "코드 a&lt;b",
        "<w:hyperlink r:id=",
        "<w:numPr><w:ilvl w:val=\"1\"/>",
        "☐ ",
        "☑ ",
        "<w:pStyle w:val=\"Quote\"/>",
        "<w:pStyle w:val=\"CodeBlock\"/>",
        "<w:tab/>",
        "<w:tbl>",
        "<w:tblHeader/>",
        "<w:jc w:val=\"right\"/>",
        "<w:jc w:val=\"center\"/>",
        "<a:blip r:embed=",
        "[그림: 없는 그림]",
        "[그림: 원격]",
        "$a^2+b^2$",
        "<w:footnoteReference w:id=\"1\"/>",
        "[orphan] ",
        "w:w=\"11906\" w:h=\"16838\"",
        "w:left=\"1134\"",
    ] {
        assert!(doc.contains(want), "document.xml 에 {want}");
    }
    // 빈 칸에도 문단이 있다
    assert!(!doc.contains("</w:tcPr></w:tc>"), "빈 칸");
    let rels = String::from_utf8(p["word/_rels/document.xml.rels"].clone()).unwrap();
    assert!(rels.contains("Target=\"https://example.com/a%20b?x=1&amp;y=2\" TargetMode=\"External\""), "{rels}");
    assert!(rels.contains("Target=\"media/image1.png\""), "{rels}");
    let styles = String::from_utf8(p["word/styles.xml"].clone()).unwrap();
    for (i, n) in (1..=6).enumerate() {
        assert!(styles.contains(&format!("w:styleId=\"Heading{n}\"><w:name w:val=\"heading {n}\"/>")), "제목 {n}");
        assert!(styles.contains(&format!("<w:outlineLvl w:val=\"{i}\"/>")));
    }
    assert!(styles.contains("w:eastAsia=\"맑은 고딕\"") && styles.contains("<w:sz w:val=\"22\"/>"), "맑은 고딕 11pt");
    let num = String::from_utf8(p["word/numbering.xml"].clone()).unwrap();
    assert!(num.contains("<w:startOverride w:val=\"3\"/>"), "번호 목록 시작 번호: {num}");
    let core = String::from_utf8(p["docProps/core.xml"].clone()).unwrap();
    assert!(core.contains("<dc:title>분기 보고서</dc:title>") && core.contains("<dc:creator>홍길동</dc:creator>"), "{core}");
    let notes = String::from_utf8(p["word/footnotes.xml"].clone()).unwrap();
    assert!(notes.contains("<w:footnoteRef/>") && notes.contains("각주 내용") && notes.contains("(https://example.org)"), "{notes}");
    let ct = String::from_utf8(p["[Content_Types].xml"].clone()).unwrap();
    assert!(ct.contains("Extension=\"png\"") && ct.contains("/word/footnotes.xml"), "{ct}");
}

/// 만든 .docx 를 `docx_to_markdown` 으로 되읽으면 제목 수준·목록·표·강조·링크·그림 수가 원문과 같다.
#[test]
fn round_trip_through_docx_importer() {
    let (r, _dir) = render_sample(MathMode::Tex);
    let assets = tempfile::tempdir().unwrap();
    let back = crate::doc_import::docx_to_markdown(&r.bytes, Some(assets.path()), "a/").unwrap();
    let md = &back.markdown;
    let lines: Vec<&str> = md.lines().collect();
    let count = |p: &dyn Fn(&str) -> bool| lines.iter().filter(|l| p(l)).count();
    assert_eq!(count(&|l| l.starts_with("# ")), 1, "{md}");
    assert_eq!(count(&|l| l.starts_with("## ")), 1, "{md}");
    assert_eq!(count(&|l| l.starts_with("### ")), 1, "{md}");
    assert_eq!(count(&|l| l.starts_with("- ")), 2, "글머리표 바깥 항목: {md}");
    assert_eq!(count(&|l| l.starts_with("  - ")), 1, "안쪽 항목: {md}");
    assert_eq!(count(&|l| l.starts_with("1. ")), 2, "번호 항목: {md}");
    assert_eq!(count(&|l| l.starts_with('|')), 4, "표 3행 + 구분 줄: {md}");
    assert!(md.contains("| 사과 | 3 | 빨강 |"), "{md}");
    assert!(md.contains("**늘었다**") && md.contains("*기울임*") && md.contains("~~취소선~~"), "{md}");
    assert!(md.contains("[누리집](<https://example.com/a%20b?x=1&y=2>)"), "{md}");
    assert_eq!(back.images, 1, "그림 수");
    assert_eq!(md.matches("![](a/image1.png)").count(), 1, "{md}");
    assert!(md.contains("분기 보고") && md.contains("첫째 항목") && md.contains("☐ 할 일"), "{md}");
}

#[test]
fn math_becomes_pictures_with_baseline_offset() {
    let md = "글 $a^2$ 와\n\n$$\n\\frac{1}{x}\n$$\n\n같은 $a^2$ 다시, 틀린 $\\frac{$ 그대로\n";
    let r = render(md, &DocxOptions::default()).unwrap();
    assert_eq!((r.math_images, r.math_as_text), (3, 1), "{r:?}");
    let p = parts(&r.bytes);
    // 같은 수식은 그림 하나를 같이 쓴다
    assert_eq!(p.keys().filter(|k| k.starts_with("word/media/")).count(), 2, "{:?}", p.keys().collect::<Vec<_>>());
    let doc = String::from_utf8(p["word/document.xml"].clone()).unwrap();
    assert!(doc.contains("<w:position w:val=\"-"), "문장 속 수식은 베이스라인에 맞춰 내린다");
    assert!(doc.contains("$\\frac{$"), "못 구운 수식은 원문");
    check_xml("document.xml", &doc);
}

#[test]
fn empty_and_odd_input_stay_valid() {
    for md in ["", "\u{1}\u{8}제어 문자 \u{b}\n", "| a |\n|---|\n", "1. \n2. \n", "> \n", "[^x]\n\n[^x]: 각주[^x]\n"] {
        let r = render(md, &DocxOptions::default()).unwrap();
        let p = parts(&r.bytes);
        for (name, b) in &p {
            if name.ends_with(".xml") || name.ends_with(".rels") {
                check_xml(name, std::str::from_utf8(b).unwrap());
            }
        }
        assert!(crate::doc_import::docx_to_markdown(&r.bytes, None, "").is_ok(), "되읽기: {md:?}");
    }
}

#[test]
fn table_cell_images_fit_the_cell_and_tables_are_separated() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big.png"), tiny_png(3000, 100)).unwrap();
    let md = "| a | b |\n|---|---|\n| ![](big.png) | x |\n\n| c |\n|---|\n| d |\n";
    let r = render_in(md, "", Some(dir.path())).unwrap();
    let doc = String::from_utf8(parts(&r.bytes)["word/document.xml"].clone()).unwrap();
    let cx: i64 = doc.split("<wp:extent cx=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
    assert!(cx < TEXT_W * EMU_PER_TWIP / 2, "칸 폭 안: {cx}");
    assert!(doc.contains("</w:tbl><w:p/><w:tbl>"), "맞붙은 표 사이 빈 문단");
}

/// 큰 문서(5 MB) 시간 재기 — `cargo test -p md-studio-export docx::tests::big -- --ignored --nocapture`.
#[test]
#[ignore]
fn big_document_timing() {
    let block = "## 절 제목\n\n본문 **굵게** 글과 [링크](https://example.com) 한 줄입니다. 한글 문장이 이어집니다.\n\n- 항목 하나\n- 항목 둘\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```\ncode line\n```\n\n";
    let kb: usize = std::env::var("DOCX_BIG_KB").ok().and_then(|v| v.parse().ok()).unwrap_or(5 * 1024);
    let md = block.repeat(kb * 1024 / block.len());
    let t = std::time::Instant::now();
    let _ = crate::ast::parse(&md);
    eprintln!("parse {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let r = render(&md, &DocxOptions::default()).unwrap();
    eprintln!("md {} B → docx {} B, {:?}", md.len(), r.bytes.len(), t.elapsed());
}

/// 사람이(또는 Word 자동화로) 열어 볼 견본을 쓴다 — `DOCX_SAMPLE_DIR=폴더 cargo test -p md-studio-export docx::tests::write_sample -- --ignored`.
#[test]
#[ignore]
fn write_sample_for_manual_check() {
    let Ok(dir) = std::env::var("DOCX_SAMPLE_DIR") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("pic.png"), tiny_png(40, 20)).unwrap();
    let math = r"문장 속 수식 $\frac{a}{b}+\sqrt{x}$ 와 블록 수식

$$
\sum_{i=1}^{n} i = \frac{n(n+1)}{2}
$$
";
    let md = format!("{SAMPLE}\n\n{math}");
    for (name, math) in [("sample.docx", MathMode::Image), ("sample-tex.docx", MathMode::Tex)] {
        let r = render(&md, &DocxOptions { title: String::new(), author: "홍길동".into(), doc_dir: Some(dir.clone()), math }).unwrap();
        std::fs::write(dir.join(name), &r.bytes).unwrap();
    }
}

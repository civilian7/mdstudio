//! 아래한글 HWPX(zip + OWPML XML)를 마크다운으로 들여온다. 원본 COMPONENT `SCHwp.Hwpx`(`TSCHwpxDocument`) +
//! `LumiMD.HwpDoc.MdHwpDocImport`.
//!
//! 원본 규칙:
//! - 엔진(rhwp)의 마크다운 내보내기를 쓰지 않고 **직접 읽는다** — 그쪽은 그림을 버리고 제목·굵게를 잃고, 원본의
//!   시각적 줄마다 개행을 넣어 단어 중간에서 문장을 끊는다.
//! - HWPX 판정은 확장자가 아니라 **내용**(zip 의 `mimetype` = `application/hwp+zip`).
//! - 옮기는 것: 문단·제목(문단 속성의 개요 수준 → 없으면 스타일 이름 「개요 3」「제목2」「Heading 1」)·굵게·기울임·
//!   취소선·글머리표·번호 목록·표(GFM, 첫 행이 머리, 칸 안 문단은 `<br>`)·그림.
//!   옮기지 않는 것: 밑줄·글자 색·글꼴·정렬·각주·수식.
//! - `<hp:t>`는 섞인 내용 — 탭·줄바꿈이 글 사이에 낀다(첫 조각만 읽으면 뒤가 사라진다).
//! - 표·그림처럼 줄을 독차지하는 것은 문단 글 **뒤에** 따로 쌓는다. 도형(글상자 등) 안 글도 본문이다
//!   (머리말·꼬리말·각주·미주·숨은 설명·메모는 뺀다 — 쪽마다 머리말이 박힌다).
//! - 글머리표 한 글자만 있는 문단(`•`)은 다음 문단을 목록 항목으로.
//! - 제목 줄에는 강조를 얹지 않는다. 마크다운 기호(`\` `` ` `` `*` `_` `[` `]`)는 막고, 줄머리 `#` `>` `|`도 막는다.
//! - 그림은 원래 BinData 파일 이름으로 그림 폴더에 풀고(같은 그림은 한 번), 공백이 든 경로는 `<…>`로 감싼다.
//! - 빈 줄이 겹치면 하나로.
//!
//! 보강(원본에 없음): zip 항목 크기 상한(XML 64 MB·그림 200 MB), 그림 파일 이름은 이름만(경로 조각 제거).
//! `.hwp`(구형 바이너리)는 읽지 못한다 — [`is_legacy_hwp`]로 가려 부르는 쪽이 알린다.

use std::collections::{HashMap, HashSet};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use quick_xml::events::Event;

const HWPX_MIME: &str = "application/hwp+zip";
const ENTRY_HEADER: &str = "Contents/header.xml";
const ENTRY_MANIFEST: &str = "Contents/content.hpf";
const BULLET_CHARS: [&str; 7] = ["•", "·", "◦", "▪", "‧", "⦁", "∙"];
const MAX_XML: u64 = 64 << 20;
const SKIP_SHAPES: [&str; 6] = ["header", "footer", "footNote", "endNote", "hiddenComment", "memo"];

/// 들여오기 실패.
#[derive(Debug)]
pub enum ImportError {
    /// zip 이 아니거나 열지 못했다.
    Open(String),
    /// HWPX 뼈대(`Contents/header.xml`)가 없다.
    NotHwpx,
    /// 구형 바이너리 `.hwp`(읽지 못함).
    Legacy,
    Xml(String),
    Io(std::io::Error),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImportError::Open(e) | ImportError::Xml(e) => f.write_str(e),
            ImportError::NotHwpx => write!(f, "{ENTRY_HEADER} missing"),
            ImportError::Legacy => f.write_str("legacy binary .hwp"),
            ImportError::Io(e) => write!(f, "{e}"),
        }
    }
}

/// 들여온 결과.
#[derive(Debug, Default)]
pub struct Imported {
    pub markdown: String,
    /// 풀어 낸 그림 수.
    pub images: usize,
    /// 그림 상한([`crate::import_limits`])을 넘어 건너뛴 그림 수.
    pub skipped_images: usize,
}

/// 구형 바이너리 `.hwp`인가(OLE 복합 문서 머리 `D0 CF 11 E0`).
pub fn is_legacy_hwp(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

/// HWPX 인가(내용으로).
pub fn is_hwpx(bytes: &[u8]) -> bool {
    let Ok(mut z) = zip::ZipArchive::new(std::io::Cursor::new(bytes)) else { return false };
    let Ok(mut f) = z.by_name("mimetype") else { return false };
    let mut s = String::new();
    f.by_ref().take(256).read_to_string(&mut s).is_ok() && s.trim() == HWPX_MIME
}

// ───────────────────────── 작은 XML 나무 ─────────────────────────

#[derive(Debug, Default)]
struct Node {
    /// 접두어를 뗀 이름(텍스트 조각은 빈 이름).
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<Node>,
    text: String,
}

impl Node {
    fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    fn attr_i(&self, name: &str) -> i64 {
        self.attr(name).and_then(|v| v.trim().parse().ok()).unwrap_or(-1)
    }
    fn find(&self, name: &str) -> Option<&Node> {
        for c in &self.children {
            if c.is(name) {
                return Some(c);
            }
            if let Some(f) = c.find(name) {
                return Some(f);
            }
        }
        None
    }
}

/// 실체 참조 풀기(미리 정한 다섯 + 숫자 참조, 모르는 것은 그대로).
fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        let tail = &rest[p..];
        let semi = tail.find(';').filter(|&i| i <= 12);
        let ch = semi.and_then(|i| {
            let n = &tail[1..i];
            match n {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if n.starts_with("#x") || n.starts_with("#X") => u32::from_str_radix(&n[2..], 16).ok().and_then(char::from_u32),
                _ if n.starts_with('#') => n[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            }
        });
        match (ch, semi) {
            (Some(c), Some(i)) => {
                out.push(c);
                rest = &tail[i + 1..];
            }
            _ => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn local(name: &[u8]) -> String {
    let s = String::from_utf8_lossy(name);
    match s.rfind(':') {
        Some(p) => s[p + 1..].to_string(),
        None => s.to_string(),
    }
}

/// XML 요소가 겹칠 수 있는 깊이(실제 HWPX 는 수십 겹이다).
const MAX_DEPTH: usize = 256;

fn parse_xml(text: &str) -> Result<Node, ImportError> {
    let mut r = quick_xml::Reader::from_str(text);
    let mut stack: Vec<Node> = vec![Node::default()];
    let open = |e: &quick_xml::events::BytesStart| -> Node {
        let mut it = e.attributes();
        it.with_checks(false);
        let attrs = it.flatten().map(|a| (local(a.key.as_ref()), decode_entities(&String::from_utf8_lossy(&a.value)))).collect();
        Node { name: local(e.name().as_ref()), attrs, ..Default::default() }
    };
    // 글 조각을 붙인다(앞 조각이 글이면 이어 붙여 실체 참조로 갈라진 글을 하나로)
    fn push_text(parent: &mut Node, s: &str) {
        match parent.children.last_mut() {
            Some(last) if last.name.is_empty() => last.text.push_str(s),
            _ => parent.children.push(Node { text: s.to_string(), ..Default::default() }),
        }
    }
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) => {
                // 깊이 상한: 나무를 훑고 버리는 쪽이 재귀라, 끝없이 겹친 요소는 스택을 넘겨 프로세스를 끝낸다
                if stack.len() > MAX_DEPTH {
                    return Err(ImportError::Xml("XML nesting too deep".into()));
                }
                stack.push(open(&e));
            }
            Ok(Event::Empty(e)) => {
                let n = open(&e);
                stack.last_mut().unwrap().children.push(n);
            }
            Ok(Event::End(_)) => {
                if stack.len() > 1 {
                    let n = stack.pop().unwrap();
                    stack.last_mut().unwrap().children.push(n);
                }
            }
            Ok(Event::Text(t)) => push_text(stack.last_mut().unwrap(), &String::from_utf8_lossy(&t)),
            Ok(Event::GeneralRef(r)) => {
                let name = String::from_utf8_lossy(&r).to_string();
                push_text(stack.last_mut().unwrap(), &decode_entities(&format!("&{name};")));
            }
            Ok(Event::CData(t)) => push_text(stack.last_mut().unwrap(), &String::from_utf8_lossy(&t)),
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(ImportError::Xml(e.to_string())),
        }
    }
    while stack.len() > 1 {
        let n = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(n);
    }
    Ok(stack.pop().unwrap())
}

// ───────────────────────── 글 규칙 ─────────────────────────


/// 강조 기호 걷기(막아 둔 `\*`는 그대로).
fn strip_emphasis(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\'
            && let Some(&n) = it.peek()
        {
            out.push(c);
            out.push(n);
            it.next();
            continue;
        }
        if c != '*' && c != '~' {
            out.push(c);
        }
    }
    out
}

fn escape_line_start(s: &str) -> String {
    if s.starts_with('#') || s.starts_with('>') || s.starts_with('|') { format!("\\{s}") } else { s.to_string() }
}

/// 「개요 3」·「제목2」·「Heading 1」 → 3·2·1(숫자 없으면 1, 1~6). 아니면 0.
pub fn heading_level_from_style_name(name: &str) -> usize {
    let name = name.trim();
    for prefix in ["개요", "제목", "Outline", "Heading"] {
        let matches = name.get(..prefix.len()).is_some_and(|h| h.eq_ignore_ascii_case(prefix));
        if !matches {
            continue;
        }
        let rest = name[prefix.len()..].trim();
        let n: usize = rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
        return n.clamp(1, 6);
    }
    0
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    None,
    Outline,
    Bullet,
    Number,
}

struct Reader<'a> {
    zip: zip::ZipArchive<std::io::Cursor<&'a [u8]>>,
    names: Vec<String>,
    bold: HashMap<i64, bool>,
    italic: HashMap<i64, bool>,
    strike: HashMap<i64, bool>,
    para_kind: HashMap<i64, Kind>,
    para_level: HashMap<i64, i64>,
    style_level: HashMap<i64, usize>,
    manifest: HashMap<String, String>,
    pending_bullet: bool,
    asset_dir: Option<PathBuf>,
    asset_prefix: String,
    saved: HashSet<String>,
    images: usize,
    /// 그림 상한 몫과 상한을 넘어 건너뛴 그림 파일 이름(같은 그림을 두 번 세지 않게)
    budget: crate::import_limits::ImageBudget,
    over: HashSet<String>,
}

impl Reader<'_> {
    fn entry(&mut self, name: &str, max: u64) -> Option<Vec<u8>> {
        let f = self.zip.by_name(name).ok()?;
        if f.size() > max {
            return None;
        }
        let mut v = Vec::new();
        f.take(max).read_to_end(&mut v).ok()?;
        Some(v)
    }

    fn entry_text(&mut self, name: &str) -> Option<String> {
        self.entry(name, MAX_XML).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string())
    }

    fn parse_header(&mut self) -> Result<(), ImportError> {
        let text = self.entry_text(ENTRY_HEADER).ok_or(ImportError::NotHwpx)?;
        let root = parse_xml(&text)?;
        self.walk_header(&root);
        Ok(())
    }

    fn walk_header(&mut self, n: &Node) {
        for c in &n.children {
            if c.is("charPr") {
                let id = c.attr_i("id");
                self.bold.insert(id, c.find("bold").is_some());
                self.italic.insert(id, c.find("italic").is_some());
                // ★취소선은 요소가 있어도 `shape="NONE"`이면 꺼짐(한글·rhwp 가 모든 글자 모양에 넣는다 — 원본은 요소 유무만 봤다)
                let strike = c.find("strikeout").is_some_and(|s| s.attr("shape").is_none_or(|v| !v.eq_ignore_ascii_case("NONE")));
                self.strike.insert(id, strike);
            } else if c.is("paraPr") {
                let id = c.attr_i("id");
                if let Some(h) = c.find("heading") {
                    let kind = match h.attr("type").unwrap_or("NONE").to_ascii_uppercase().as_str() {
                        "OUTLINE" => Kind::Outline,
                        "BULLET" => Kind::Bullet,
                        "NUMBER" => Kind::Number,
                        _ => Kind::None,
                    };
                    self.para_kind.insert(id, kind);
                    self.para_level.insert(id, h.attr_i("level").max(0));
                }
            } else if c.is("style") {
                let lv = heading_level_from_style_name(c.attr("name").unwrap_or(""));
                if lv > 0 {
                    self.style_level.insert(c.attr_i("id"), lv);
                }
            }
            self.walk_header(c);
        }
    }

    fn parse_manifest(&mut self) {
        let Some(text) = self.entry_text(ENTRY_MANIFEST) else { return };
        let Ok(root) = parse_xml(&text) else { return };
        let Some(list) = root.find("manifest") else { return };
        for item in list.children.iter().filter(|c| c.is("item")) {
            if let (Some(id), Some(href)) = (item.attr("id"), item.attr("href"))
                && href.starts_with("BinData/")
            {
                self.manifest.insert(id.to_string(), href.to_string());
            }
        }
    }

    fn heading_level(&self, p: &Node) -> usize {
        let pr = p.attr_i("paraPrIDRef");
        if self.para_kind.get(&pr) == Some(&Kind::Outline) {
            return (self.para_level.get(&pr).copied().unwrap_or(0) + 1).clamp(1, 6) as usize;
        }
        self.style_level.get(&p.attr_i("styleIDRef")).copied().unwrap_or(0)
    }

    fn list_marker(&self, p: &Node) -> String {
        let pr = p.attr_i("paraPrIDRef");
        let indent = " ".repeat((self.para_level.get(&pr).copied().unwrap_or(0).clamp(0, 5) * 2) as usize);
        match self.para_kind.get(&pr) {
            Some(Kind::Bullet) => format!("{indent}- "),
            Some(Kind::Number) => format!("{indent}1. "),
            _ => String::new(),
        }
    }

    fn text_of(t: &Node) -> String {
        let mut out = String::new();
        for c in &t.children {
            if c.name.is_empty() {
                out.push_str(&crate::doc_import::escape_fragment(&crate::doc_import::map_pua_numbers(&c.text)));
            } else if c.is("tab") {
                out.push('\t');
            } else if c.is("lineBreak") {
                out.push_str("  \n");
            } else if c.is("nbSpace") || c.is("fwSpace") || c.is("hwSpace") {
                // 묶음·고정폭 빈칸 — 빠뜨리면 "추진<nbSpace/>배경" 이 "추진배경" 으로 붙는다(kordoc section-walker 와 같게)
                out.push(' ');
            } else if c.is("compose") {
                out.push_str(&crate::doc_import::escape_fragment(&Self::compose_text(c)));
            }
        }
        out
    }

    /// 글자 겹치기(`hp:compose`)의 글 — 겹친 글은 `composeText` 속성에 있다. 원·사각형 등으로 둘러싼(`circleType` ≠ `CHAR`)
    /// 한두 자리 숫자는 원 숫자(kordoc 4.22.6 `composeText`, 법령 서식 원 번호 ⑯).
    fn compose_text(c: &Node) -> String {
        crate::doc_import::compose_text(c.attr("composeText").unwrap_or(""), c.attr("circleType").unwrap_or("CHAR") != "CHAR")
    }

    fn run_text(&mut self, run: &Node, blocks: Option<&mut Vec<String>>) -> String {
        let pr = run.attr_i("charPrIDRef");
        let (bold, italic, strike) = (
            self.bold.get(&pr).copied().unwrap_or(false),
            self.italic.get(&pr).copied().unwrap_or(false),
            self.strike.get(&pr).copied().unwrap_or(false),
        );
        let mut text = String::new();
        let mut blocks = blocks;
        for c in &run.children {
            if c.is("t") {
                text.push_str(&Self::text_of(c));
            } else if c.is("compose") {
                text.push_str(&crate::doc_import::escape_fragment(&Self::compose_text(c)));
            } else if !c.name.is_empty()
                && let Some(b) = blocks.as_deref_mut()
            {
                if c.is("tbl") {
                    b.push(self.table(c));
                } else if c.is("pic") {
                    if let Some(link) = self.image_link(c) {
                        b.push(link);
                    }
                    self.shape_text(c, b);
                } else {
                    self.shape_text(c, b);
                }
            }
        }
        if text.trim().is_empty() {
            return text;
        }
        let body = text.trim();
        let lead = &text[..text.len() - text.trim_start().len()];
        let tail = &text[text.trim_end().len()..];
        let mut body = body.to_string();
        if strike {
            body = format!("~~{body}~~");
        }
        if bold {
            body = format!("**{body}**");
        }
        if italic {
            body = format!("*{body}*");
        }
        format!("{lead}{body}{tail}")
    }

    fn shape_text(&mut self, shape: &Node, blocks: &mut Vec<String>) {
        if SKIP_SHAPES.iter().any(|s| shape.is(s)) {
            return;
        }
        for c in &shape.children {
            if c.is("tbl") {
                blocks.push(self.table(c));
            } else if c.is("subList") {
                for p in c.children.iter().filter(|x| x.is("p")) {
                    let mut inner = Vec::new();
                    if self.paragraph(p, &mut inner) {
                        blocks.extend(inner);
                    }
                }
            } else if !c.name.is_empty() {
                self.shape_text(c, blocks);
            }
        }
    }

    fn cell_text(&mut self, tc: &Node) -> String {
        let Some(sub) = tc.find("subList") else { return String::new() };
        let mut lines = Vec::new();
        for p in sub.children.iter().filter(|x| x.is("p")) {
            let mut t = String::new();
            for run in p.children.iter().filter(|x| x.is("run")) {
                t.push_str(&self.run_text(run, None));
            }
            let t = t.trim();
            if !t.is_empty() {
                lines.push(t.to_string());
            }
        }
        lines.join("<br>").replace('|', "\\|")
    }

    fn table(&mut self, tbl: &Node) -> String {
        let mut rows = Vec::new();
        let mut cols = 0;
        for tr in tbl.children.iter().filter(|x| x.is("tr")) {
            let cells: Vec<String> = tr.children.iter().filter(|x| x.is("tc")).map(|tc| self.cell_text(tc)).collect();
            cols = cols.max(cells.len());
            rows.push(format!("| {} |", cells.join(" | ")));
        }
        if rows.is_empty() || cols == 0 {
            return String::new();
        }
        // GFM 은 머리 없는 표를 담지 못한다 — 첫 행을 머리로
        rows.insert(1, format!("|{}", " --- |".repeat(cols)));
        let md = rows.join("\n");
        // 캡션(`hp:caption`)은 굵은 문단으로 표 앞에, 표 아래 캡션(`side="BOTTOM"`)은 표 뒤에(kordoc 4.24.5 — 읽는 차례)
        let Some(cap) = tbl.children.iter().find(|x| x.is("caption")) else { return md };
        let text = self.cell_text(cap).replace("<br>", " ").replace("\\|", "|");
        let text = strip_emphasis(text.trim());
        if text.trim().is_empty() {
            return md;
        }
        let cap_md = format!("**{}**", text.trim());
        if cap.attr("side").is_some_and(|s| s.eq_ignore_ascii_case("BOTTOM")) { format!("{md}\n\n{cap_md}") } else { format!("{cap_md}\n\n{md}") }
    }

    fn image_link(&mut self, pic: &Node) -> Option<String> {
        let dir = self.asset_dir.clone()?;
        let id = pic.find("img")?.attr("binaryItemIDRef")?.to_string();
        let file = self.save_image(&dir, &id)?;
        let link = format!("{}{}", self.asset_prefix, file);
        Some(if link.contains(' ') { format!("![](<{link}>)") } else { format!("![]({link})") })
    }

    fn save_image(&mut self, dir: &Path, id: &str) -> Option<String> {
        let href = self.manifest.get(id).cloned().or_else(|| {
            // 대응표가 없는 문서 — 이름 규칙으로 한 번 더
            self.names.iter().find(|n| Path::new(n).file_stem().is_some_and(|s| s == id)).cloned()
        })?;
        // 이름만(zip 항목의 경로 조각이 그림 폴더 밖으로 나가지 않게)
        let file = Path::new(&href).file_name()?.to_string_lossy().to_string();
        if file.is_empty() || file.starts_with('.') {
            return None;
        }
        if self.saved.contains(&file) {
            return Some(file);
        }
        if self.over.contains(&file) {
            return None;
        }
        let full = dir.join(&file);
        if !full.exists() {
            // 그림 상한: 개수·총량이 찼거나 선언 크기가 넘으면 풀지 않고, 풀어도 상한 + 1 에서 끊는다(zip 폭탄)
            let f = self.zip.by_name(&href).ok()?;
            let bytes = if !self.budget.has_room() || f.size() >= self.budget.read_cap() { None } else { self.budget.read_limited(f) };
            let Some(bytes) = bytes else {
                self.budget.skip();
                self.over.insert(file);
                return None;
            };
            if !self.budget.admit(bytes.len() as u64) {
                self.over.insert(file);
                return None;
            }
            std::fs::create_dir_all(dir).ok()?;
            std::fs::write(&full, bytes).ok()?;
            self.images += 1;
        }
        self.saved.insert(file.clone());
        Some(file)
    }

    fn paragraph(&mut self, p: &Node, blocks: &mut Vec<String>) -> bool {
        let mut text = String::new();
        let mut own = Vec::new();
        for run in p.children.iter().filter(|x| x.is("run")) {
            text.push_str(&self.run_text(run, Some(&mut own)));
        }
        let text = text.trim_end().to_string();
        if !text.is_empty() && own.is_empty() && BULLET_CHARS.contains(&text.trim()) {
            self.pending_bullet = true;
            return false;
        }
        if text.is_empty() {
            let any = !own.is_empty();
            blocks.extend(own);
            return any;
        }
        let level = self.heading_level(p);
        let mut marker = self.list_marker(p);
        if self.pending_bullet {
            self.pending_bullet = false;
            if marker.is_empty() {
                marker = "- ".into();
            }
        }
        let line = if level > 0 {
            format!("{} {}", "#".repeat(level), strip_emphasis(&text).trim())
        } else if marker.is_empty() {
            escape_line_start(&text)
        } else {
            // 항목 글 머리의 목록·인용 표지는 막는다(kordoc 4.24.26) — `- 1. …` 이 번호 목록 안 항목이 되지 않게
            format!("{marker}{}", crate::doc_import::escape_item_head(&escape_line_start(&text)))
        };
        blocks.push(line);
        blocks.extend(own);
        true
    }
}

/// HWPX 바이트를 마크다운으로. `asset_dir`이 있으면 그림을 거기 풀고 링크 앞머리 `asset_prefix`(예: `보고서.assets/`)를 붙인다.
pub fn to_markdown(bytes: &[u8], asset_dir: Option<&Path>, asset_prefix: &str) -> Result<Imported, ImportError> {
    if is_legacy_hwp(bytes) {
        return Err(ImportError::Legacy);
    }
    let zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| ImportError::Open(e.to_string()))?;
    let names: Vec<String> = zip.file_names().map(str::to_string).collect();
    if !names.iter().any(|n| n == ENTRY_HEADER) {
        return Err(ImportError::NotHwpx);
    }
    let mut r = Reader {
        zip,
        names,
        bold: HashMap::new(),
        italic: HashMap::new(),
        strike: HashMap::new(),
        para_kind: HashMap::new(),
        para_level: HashMap::new(),
        style_level: HashMap::new(),
        manifest: HashMap::new(),
        pending_bullet: false,
        asset_dir: asset_dir.map(Path::to_path_buf),
        asset_prefix: asset_prefix.to_string(),
        saved: HashSet::new(),
        images: 0,
        budget: crate::import_limits::ImageBudget::new(),
        over: HashSet::new(),
    };
    r.parse_manifest();
    r.parse_header()?;
    let mut out: Vec<String> = Vec::new();
    for i in 0.. {
        let name = format!("Contents/section{i}.xml");
        if !r.names.contains(&name) {
            break;
        }
        let Some(text) = r.entry_text(&name) else { break };
        let root = parse_xml(&text)?;
        // 문단은 섹션 뿌리 요소 바로 아래
        let sec = root.children.iter().find(|c| !c.name.is_empty()).unwrap_or(&root);
        for p in sec.children.iter().filter(|c| c.is("p")) {
            let mut blocks = Vec::new();
            if r.paragraph(p, &mut blocks) {
                for b in blocks {
                    out.push(b);
                    out.push(String::new());
                }
            }
        }
    }
    let mut lines: Vec<String> = Vec::with_capacity(out.len());
    for l in out {
        if l.is_empty() && lines.last().is_some_and(String::is_empty) {
            continue;
        }
        lines.push(l);
    }
    let md = format!("{}\n", lines.join("\n").trim_end());
    Ok(Imported { markdown: md, images: r.images, skipped_images: r.budget.skipped() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_names() {
        assert_eq!(heading_level_from_style_name("개요 3"), 3);
        assert_eq!(heading_level_from_style_name("제목2"), 2);
        assert_eq!(heading_level_from_style_name("Heading"), 1);
        assert_eq!(heading_level_from_style_name("바탕글"), 0);
        assert_eq!(strip_emphasis("**a** \\* ~~b~~"), "a \\* b");
    }

    #[test]
    fn round_trip_through_our_exporter() {
        let md = "# 제목 하나\n\n본문 **굵게** 그리고 *기울임* 글.\n\n- 항목 가\n- 항목 나\n\n| 가 | 나 |\n|---|---|\n| 1 | 2 |\n";
        let hw = crate::hwpx::render(md, "t").unwrap();
        assert!(is_hwpx(&hw.bytes));
        let got = to_markdown(&hw.bytes, None, "").unwrap();
        let m = &got.markdown;
        assert!(m.contains("제목 하나"), "{m}");
        assert!(m.contains("**굵게**") && !m.contains("~~"), "{m}");
        assert!(m.contains("항목 가") && m.contains("항목 나"), "{m}");
        assert!(m.contains("| 1 | 2 |") && m.contains("| --- |"), "{m}");
        assert!(!m.contains("\n\n\n"));
    }

    #[test]
    fn rejects_non_hwpx() {
        assert!(matches!(to_markdown(b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1rest", None, ""), Err(ImportError::Legacy)));
        assert!(matches!(to_markdown(b"plain", None, ""), Err(ImportError::Open(_))));
        assert!(!is_hwpx(b"plain"));
    }

    #[test]
    fn mixed_text_and_pictures() {
        let header = r#"<hh:head xmlns:hh="h"><hh:charPr id="1"><hh:bold/></hh:charPr><hh:paraPr id="2"><hh:heading type="BULLET" level="1"/></hh:paraPr></hh:head>"#;
        let section = r#"<hs:sec xmlns:hs="s" xmlns:hp="p"><hp:p paraPrIDRef="0"><hp:run charPrIDRef="0"><hp:t>예)<hp:tab/>세금 *별*</hp:t></hp:run></hp:p><hp:p paraPrIDRef="2"><hp:run charPrIDRef="1"><hp:t> 굵은 항목 </hp:t></hp:run></hp:p><hp:p><hp:run><hp:t>•</hp:t></hp:run></hp:p><hp:p><hp:run><hp:t>다음 줄</hp:t><hp:pic><hp:img binaryItemIDRef="image1"/></hp:pic></hp:run></hp:p><hp:p><hp:run><hp:header><hp:subList><hp:p><hp:run><hp:t>머리말</hp:t></hp:run></hp:p></hp:subList></hp:header></hp:run></hp:p></hs:sec>"#;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            use std::io::Write as _;
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, b) in [("mimetype", HWPX_MIME.as_bytes()), (ENTRY_HEADER, header.as_bytes()), ("Contents/section0.xml", section.as_bytes()), ("BinData/image1.png", b"PNGDATA")] {
                z.start_file(n, o).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
        }
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("보고 서.assets");
        let got = to_markdown(buf.get_ref(), Some(&assets), "보고 서.assets/").unwrap();
        let lines: Vec<&str> = got.markdown.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines, vec!["예)\t세금 \\*별\\*", "  -  **굵은 항목**", "- 다음 줄", "![](<보고 서.assets/image1.png>)"]);
        assert_eq!(got.images, 1);
        assert_eq!(got.skipped_images, 0);
        assert_eq!(std::fs::read(assets.join("image1.png")).unwrap(), b"PNGDATA");
    }

    /// 그림 상한(2026-11-13): 개수·한 장·합계·압축 폭탄(선언 크기)을 넘는 그림은 건너뛰고 세며, 글과 나머지 그림은 그대로 가져온다.
    #[test]
    fn pictures_over_the_limits_are_skipped_and_counted() {
        use crate::import_limits::{Limits, with_test_limits};
        // a 10(경계) · z 압축 폭탄(선언 1 MB — 풀지 않음) · b 11(한 장 초과) · c 10 · a 다시(같은 그림 — 한 번만) · d 6(합계 초과: 남은 5)
        // · e 5(합계 경계, 셋째) · f 1(개수 초과)
        let ids = ["a", "z", "b", "c", "a", "d", "e", "f"];
        let pics: String = ids.iter().map(|i| format!(r#"<hp:p><hp:run><hp:t>{i}</hp:t><hp:pic><hp:img binaryItemIDRef="{i}"/></hp:pic></hp:run></hp:p>"#)).collect();
        let section = format!(r#"<hs:sec xmlns:hs="s" xmlns:hp="p">{pics}</hs:sec>"#);
        let bomb = vec![0u8; 1 << 20];
        let files: [(&str, &[u8]); 6] = [("BinData/a.png", &[1; 10]), ("BinData/b.png", &[2; 11]), ("BinData/c.png", &[3; 10]), ("BinData/d.png", &[4; 6]), ("BinData/e.png", &[5; 5]), ("BinData/f.png", &[6; 1])];
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            use std::io::Write as _;
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            let head: [(&str, &[u8]); 4] = [("mimetype", HWPX_MIME.as_bytes()), (ENTRY_HEADER, b"<hh:head xmlns:hh=\"h\"/>"), ("Contents/section0.xml", section.as_bytes()), ("BinData/z.png", bomb.as_slice())];
            for (n, b) in head.into_iter().chain(files) {
                z.start_file(n, o).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
        }
        assert!(buf.get_ref().len() < 64 * 1024, "압축 폭탄 흉내: 1 MB 그림이 작은 zip 에 든다");
        let dir = tempfile::tempdir().unwrap();
        let assets = dir.path().join("x.assets");
        let got = with_test_limits(Limits { count: 3, image_bytes: 10, total_bytes: 25 }, || to_markdown(buf.get_ref(), Some(&assets), "x.assets/")).unwrap();
        assert_eq!((got.images, got.skipped_images), (3, 4), "{}", got.markdown);
        for i in ids {
            assert!(got.markdown.contains(i), "글은 남는다: {i}");
        }
        let links: Vec<&str> = got.markdown.lines().filter(|l| l.starts_with("![](")).collect();
        assert_eq!(links, vec!["![](x.assets/a.png)", "![](x.assets/c.png)", "![](x.assets/a.png)", "![](x.assets/e.png)"]);
        let mut written: Vec<String> = std::fs::read_dir(&assets).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
        written.sort();
        assert_eq!(written, vec!["a.png", "c.png", "e.png"]);
    }

    fn hwpx_of(header: &str, section: &str) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            use std::io::Write as _;
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            for (n, b) in [("mimetype", HWPX_MIME.as_bytes()), (ENTRY_HEADER, header.as_bytes()), ("Contents/section0.xml", section.as_bytes())] {
                z.start_file(n, o).unwrap();
                z.write_all(b).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    /// 묶음·고정폭 빈칸, 글자 겹치기(kordoc 4.22.6), 한컴 번호 글리프, 낱말 안 밑줄·소프트 하이픈(4.22.7·4.24.13),
    /// 항목 머리 표지(4.24.26) — PORTING 17차.
    #[test]
    fn upstream_4_24_spaces_compose_and_escapes() {
        let header = r#"<hh:head xmlns:hh="h"><hh:paraPr id="2"><hh:heading type="BULLET" level="0"/></hh:paraPr></hh:head>"#;
        let section = r#"<hs:sec xmlns:hs="s" xmlns:hp="p">
<hp:p><hp:run><hp:t>추진<hp:nbSpace/>배경<hp:fwSpace/>끝</hp:t></hp:run></hp:p>
<hp:p><hp:run><hp:t>토지 </hp:t></hp:run><hp:run><hp:compose circleType="SHAPE_CIRCLE" composeText="16"/><hp:t> 매수청구</hp:t></hp:run></hp:p>
<hp:p><hp:run><hp:t>번호 &#xF0289;&#xF0298; · MY_VAR · &#xAD;7,445</hp:t></hp:run></hp:p>
<hp:p paraPrIDRef="2"><hp:run><hp:t>1. 번호로 여는 항목</hp:t></hp:run></hp:p>
</hs:sec>"#;
        let got = to_markdown(&hwpx_of(header, section), None, "").unwrap();
        let lines: Vec<&str> = got.markdown.lines().filter(|l| !l.is_empty()).collect();
        assert_eq!(lines, vec!["추진 배경 끝", "토지 ⑯ 매수청구", "번호 ⑯ · MY_VAR · -7,445", "- 1\\. 번호로 여는 항목"]);
    }

    /// 표 캡션 — 위 캡션은 표 앞, `side="BOTTOM"` 은 표 뒤(kordoc 4.24.5). 예전엔 캡션 글이 통째로 빠졌다.
    #[test]
    fn table_captions_keep_their_side() {
        let tbl = |side: &str| {
            format!(
                r#"<hp:p><hp:run><hp:tbl><hp:caption side="{side}"><hp:subList><hp:p><hp:run><hp:t>표 1 인원</hp:t></hp:run></hp:p></hp:subList></hp:caption><hp:tr><hp:tc><hp:subList><hp:p><hp:run><hp:t>가</hp:t></hp:run></hp:p></hp:subList></hp:tc><hp:tc><hp:subList><hp:p><hp:run><hp:t>나</hp:t></hp:run></hp:p></hp:subList></hp:tc></hp:tr></hp:tbl></hp:run></hp:p>"#
            )
        };
        let header = r#"<hh:head xmlns:hh="h"/>"#;
        let md = |side: &str| to_markdown(&hwpx_of(header, &format!(r#"<hs:sec xmlns:hs="s" xmlns:hp="p">{}</hs:sec>"#, tbl(side))), None, "").unwrap().markdown;
        let top = md("TOP");
        assert!(top.find("**표 1 인원**").unwrap() < top.find("| 가 | 나 |").unwrap(), "{top}");
        let bottom = md("BOTTOM");
        assert!(bottom.find("**표 1 인원**").unwrap() > bottom.find("| 가 | 나 |").unwrap(), "{bottom}");
    }

    #[test]
    fn endlessly_nested_xml_is_refused() {
        let deep = "<a>".repeat(100_000);
        assert!(matches!(parse_xml(&deep), Err(ImportError::Xml(_))));
        let ok = format!("{}x{}", "<a>".repeat(50), "</a>".repeat(50));
        assert!(parse_xml(&ok).is_ok());
    }
}

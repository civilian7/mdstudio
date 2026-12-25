//! 제목 번호 매기기·걷어내기. 원본 `LumiMD.Numbering`.
//!
//! 규칙(원본 주석에서):
//! - **번호를 원문에 쓴다.** 마크다운은 평문이 본질이라 보여야 할 것은 글자로 있어야 한다.
//! - 「어느 단계부터 매기는가」는 **서식이** 든다: 십진은 H1 을 문서 제목으로 보고 H2 부터, 「제1장」은 H1 부터.
//! - 걷어내기는 **우리가 찍어내는 모양만** 알아보고, 번호 뒤에 공백이 있어야 한다(「3장의 구조」의 3 을 지우지 않게).
//!   점 없는 번호(`1 제목`)는 문서 전체가 그렇게 매겨졌을 때만, 맨 앞 한 겹만 걷는다.
//! - 제목 글자가 바뀌면 문서 안 `](#슬러그)` 링크를 함께 고치고 **몇 개 고쳤는지 알린다**. 울타리 안은 손대지 않는다.

use std::collections::HashMap;
use std::sync::LazyLock;

use md_studio_document::scan::fence_lines;
use regex::Regex;

use crate::lines::trim;
use crate::toc::{heading_plain_text, slugify};

const LEVELS: usize = 6;

/// 미리 만든 번호 서식(원본 `TMdNumberStyle`). 사용자 정의는 두지 않는다(원본 결정).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NumberStyle {
    /// 번호를 걷어내기만 한다.
    None,
    /// `1.` · `1.1.` · `1.1.1.`
    Decimal,
    /// `1` · `1.1` · `1.1.1`
    DecimalBare,
    /// `1.` · `가.` · `1)` — 한국 공문서.
    Official,
    /// `제1장` · `제1절` · `1.` — H1 부터.
    Chapter,
    /// `I.` · `A.` · `1.` — 영문 개요.
    Outline,
    /// `Ⅰ.` · `1.` · `가.` · `1)` — 한국 보고서.
    Report,
    /// `1)` · `a)` · `i)` — 워드 다단계 목록.
    WordList,
}

impl NumberStyle {
    /// 고르는 창의 차례(원본 열거형 차례).
    pub const ALL: [NumberStyle; 8] = [
        NumberStyle::None,
        NumberStyle::Decimal,
        NumberStyle::DecimalBare,
        NumberStyle::Official,
        NumberStyle::Chapter,
        NumberStyle::Outline,
        NumberStyle::Report,
        NumberStyle::WordList,
    ];

    /// 문구 키 꼬리(`numbering-style-<이것>`)·설정 이름.
    pub fn id(self) -> &'static str {
        match self {
            NumberStyle::None => "none",
            NumberStyle::Decimal => "decimal",
            NumberStyle::DecimalBare => "decimal_bare",
            NumberStyle::Official => "official",
            NumberStyle::Chapter => "chapter",
            NumberStyle::Outline => "outline",
            NumberStyle::Report => "report",
            NumberStyle::WordList => "word_list",
        }
    }

    /// 모양을 보이는 견본(언어와 무관한 것만. 한국어 서식 이름은 앱 문구가 맡는다).
    pub fn sample(self) -> &'static str {
        match self {
            NumberStyle::None => "",
            NumberStyle::Decimal => "1. · 1.1. · 1.1.1.",
            NumberStyle::DecimalBare => "1 · 1.1 · 1.1.1",
            NumberStyle::Official => "1. · 가. · 1)",
            NumberStyle::Chapter => "제1장 · 제1절 · 1.",
            NumberStyle::Outline => "I. · A. · 1.",
            NumberStyle::Report => "Ⅰ. · 1. · 가. · 1)",
            NumberStyle::WordList => "1) · a) · i)",
        }
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Arabic,
    Hangul,
    RomanUpper,
    AlphaUpper,
    AlphaLower,
    RomanGlyph,
    RomanLower,
}

#[derive(Clone, Copy)]
struct Level {
    kind: Kind,
    prefix: &'static str,
    suffix: &'static str,
}

const fn plain(kind: Kind, suffix: &'static str) -> Level {
    Level { kind, prefix: "", suffix }
}
const fn wrap(kind: Kind, prefix: &'static str, suffix: &'static str) -> Level {
    Level { kind, prefix, suffix }
}

struct NumberFormat {
    start_level: usize,
    cumulative: bool,
    tail_dot: bool,
    levels: [Level; LEVELS],
}

fn format_of(style: NumberStyle) -> NumberFormat {
    use Kind::*;
    let none = [plain(Arabic, "."); LEVELS];
    let mk = |levels: [Level; LEVELS]| NumberFormat { start_level: 2, cumulative: false, tail_dot: true, levels };
    match style {
        NumberStyle::None | NumberStyle::Decimal => NumberFormat { start_level: 2, cumulative: true, tail_dot: true, levels: none },
        NumberStyle::DecimalBare => NumberFormat { start_level: 2, cumulative: true, tail_dot: false, levels: none },
        NumberStyle::Official => mk([
            plain(Arabic, "."),
            plain(Hangul, "."),
            plain(Arabic, ")"),
            plain(Hangul, ")"),
            wrap(Arabic, "(", ")"),
            wrap(Hangul, "(", ")"),
        ]),
        NumberStyle::Chapter => NumberFormat {
            start_level: 1,
            ..mk([
                wrap(Arabic, "제", "장"),
                wrap(Arabic, "제", "절"),
                plain(Arabic, "."),
                plain(Hangul, "."),
                plain(Arabic, ")"),
                plain(Hangul, ")"),
            ])
        },
        NumberStyle::Outline => mk([
            plain(RomanUpper, "."),
            plain(AlphaUpper, "."),
            plain(Arabic, "."),
            plain(AlphaLower, "."),
            plain(Arabic, ")"),
            plain(AlphaLower, ")"),
        ]),
        NumberStyle::Report => mk([
            plain(RomanGlyph, "."),
            plain(Arabic, "."),
            plain(Hangul, "."),
            plain(Arabic, ")"),
            plain(Hangul, ")"),
            wrap(Arabic, "(", ")"),
        ]),
        NumberStyle::WordList => mk([
            plain(Arabic, ")"),
            plain(AlphaLower, ")"),
            plain(RomanLower, ")"),
            wrap(Arabic, "(", ")"),
            wrap(AlphaLower, "(", ")"),
            wrap(RomanLower, "(", ")"),
        ]),
    }
}

/// 한글 차례 — 넘으면 아라비아 숫자로 떨어진다(「하」 다음에 정답이 없다).
const HANGUL_ORDER: &str = "가나다라마바사아자차카타파하";

fn roman_upper(mut v: usize) -> String {
    const T: [(usize, &str); 13] =
        [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut s = String::new();
    for (n, sign) in T {
        while v >= n {
            s.push_str(sign);
            v -= n;
        }
    }
    s
}

fn numeral(kind: Kind, v: usize) -> String {
    let v = v.max(1);
    match kind {
        Kind::Arabic => v.to_string(),
        Kind::Hangul => HANGUL_ORDER.chars().nth(v - 1).map_or_else(|| v.to_string(), |c| c.to_string()),
        Kind::RomanUpper => roman_upper(v),
        Kind::AlphaUpper if v <= 26 => char::from(b'A' + (v - 1) as u8).to_string(),
        Kind::AlphaLower if v <= 26 => char::from(b'a' + (v - 1) as u8).to_string(),
        Kind::AlphaUpper | Kind::AlphaLower => v.to_string(),
        // Ⅰ~Ⅻ 열둘뿐 — 넘으면 영문 로마 숫자(XIII)
        Kind::RomanGlyph if v <= 12 => char::from_u32(0x2160 + v as u32 - 1).map_or_else(|| roman_upper(v), |c| c.to_string()),
        Kind::RomanGlyph => roman_upper(v),
        Kind::RomanLower => roman_upper(v).to_lowercase(),
    }
}

fn build_number(f: &NumberFormat, counters: &[usize; LEVELS], depth: usize) -> String {
    if depth < 1 {
        return String::new();
    }
    if !f.cumulative {
        let l = f.levels[depth.clamp(1, LEVELS) - 1];
        return format!("{}{}{}", l.prefix, numeral(l.kind, counters[depth - 1]), l.suffix);
    }
    let mut s = counters[..depth].iter().map(usize::to_string).collect::<Vec<_>>().join(".");
    if f.tail_dot {
        s.push('.');
    }
    s
}

/// 카운터를 한 제목만큼 올리고 깊이(번호를 매기지 않는 단계면 0)를 돌려준다.
fn bump(f: &NumberFormat, counters: &mut [usize; LEVELS], level: usize) -> usize {
    if level < f.start_level {
        return 0;
    }
    let depth = level - f.start_level + 1;
    counters[depth - 1] += 1;
    for c in counters.iter_mut().skip(depth) {
        *c = 0;
    }
    depth
}

static STRIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(제[0-9]+[장절편부]|[0-9]+(\.[0-9]+)+\.?|[0-9]+\.|[가-하][.)]|\(\s*[0-9가-하a-z]+\s*\)|[0-9]+\)|[IVXLCDM]+\.|[\x{2160}-\x{216B}]\.|[ivxlcdm]+\)|[A-Za-z][.)])\s+",
    )
    .expect("번호 패턴")
});
static BARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[0-9]+\s+").expect("점 없는 번호"));
static BARE_DOC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([0-9]+)(\.[0-9]+)*\s+").expect("점 없는 번호 문서"));

/// 제목 본문 앞의 번호를 걷는다(여러 겹, 점 없는 번호는 `allow_bare`일 때 맨 앞 한 겹만).
fn strip_number(body: &str, allow_bare: bool) -> String {
    let mut s = body.to_string();
    if allow_bare && !STRIP.is_match(&s) {
        s = BARE.replacen(&s, 1, "").into_owned();
    }
    for _ in 0..LEVELS {
        let next = STRIP.replace(&s, "").into_owned();
        if next == s {
            break;
        }
        s = next;
    }
    s.trim_start_matches(crate::lines::is_ws).to_string()
}

/// 제목 줄을 (들여쓰기, `#` 수, 나머지)로. 원본 `SplitHeading`: `#` 뒤에는 공백·탭이 와야 한다(빈 제목만 예외).
fn split_heading(line: &str) -> Option<(&str, usize, &str)> {
    let t = line.trim_start_matches([' ', '\t']);
    let hashes = t.bytes().take_while(|&c| c == b'#').count();
    if hashes == 0 || hashes > LEVELS {
        return None;
    }
    let rest = &t[hashes..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((&line[..line.len() - t.len()], hashes, rest))
}

/// 문서가 점 없는 번호로 매겨진 것처럼 보이는가(H2 이하 글 있는 제목이 하나 이상이고 전부 `1`·`1.2` + 공백으로 시작,
/// 첫 번호는 0 이나 1).
fn bare_numbered_doc(lines: &[&str], fence: &[bool]) -> bool {
    let mut count = 0;
    for (i, l) in lines.iter().enumerate() {
        if fence.get(i).copied().unwrap_or(false) {
            continue;
        }
        let Some((_, hashes, rest)) = split_heading(l) else { continue };
        let rest = trim(rest);
        if hashes < 2 || rest.is_empty() {
            continue;
        }
        let Some(m) = BARE_DOC.captures(rest) else { return false };
        if count == 0 && m[1].parse::<u64>().unwrap_or(99) > 1 {
            return false;
        }
        count += 1;
    }
    count > 0
}

/// 번호 매기기 한 판의 결과.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NumberReport {
    /// 번호가 바뀐 제목 수.
    pub headings: usize,
    /// 따라 고친 앵커 링크 수.
    pub links: usize,
}

/// 제목에 번호를 매긴다(`None`이면 걷어내기만). 줄을 고쳐서 돌려준다(줄 수는 그대로).
pub fn number_headings(lines: &mut [String], style: NumberStyle) -> NumberReport {
    let mut report = NumberReport::default();
    if lines.is_empty() {
        return report;
    }
    let f = format_of(style);
    let text = lines.join("\n");
    let fence = fence_lines(&text);
    let allow_bare = {
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        bare_numbered_doc(&refs, &fence)
    };
    let mut map: HashMap<String, String> = HashMap::new();
    let mut counters = [0usize; LEVELS];
    for (i, slot) in lines.iter_mut().enumerate() {
        if fence.get(i).copied().unwrap_or(false) {
            continue;
        }
        let line = slot.clone();
        let Some((indent, hashes, rest)) = split_heading(&line) else { continue };
        let rest_trim = trim(rest);
        let body = strip_number(rest_trim, allow_bare);
        if body.is_empty() {
            continue;
        }
        let depth = if style == NumberStyle::None { 0 } else { bump(&f, &mut counters, hashes) };
        let number = build_number(&f, &counters, depth);
        let title = if number.is_empty() { body } else { format!("{number} {body}") };
        let new = format!("{indent}{} {title}", "#".repeat(hashes));
        if new == line {
            continue;
        }
        let old_slug = slugify(&heading_plain_text(rest_trim));
        let new_slug = slugify(&heading_plain_text(&title));
        if !old_slug.is_empty() && old_slug != new_slug {
            map.insert(old_slug, new_slug);
        }
        *slot = new;
        report.headings += 1;
    }
    if report.headings == 0 || map.is_empty() {
        return report;
    }
    for (i, slot) in lines.iter_mut().enumerate() {
        if fence.get(i).copied().unwrap_or(false) || !slot.contains("](#") {
            continue;
        }
        let mut line = slot.clone();
        for (old, new) in &map {
            let from = format!("](#{old})");
            let n = line.matches(&from).count();
            if n > 0 {
                report.links += n;
                line = line.replace(&from, &format!("](#{new})"));
            }
        }
        *slot = line;
    }
    report
}

/// 제목 단계 목록에 그 서식의 번호 글자만 매긴다(목차가 쓴다). 매기지 않는 단계는 빈 글. [`number_headings`]와 같은 셈.
pub fn number_labels(levels: &[usize], style: NumberStyle) -> Vec<String> {
    if style == NumberStyle::None {
        return vec![String::new(); levels.len()];
    }
    let f = format_of(style);
    let mut counters = [0usize; LEVELS];
    levels
        .iter()
        .map(|&l| {
            let d = bump(&f, &mut counters, l);
            build_number(&f, &counters, d)
        })
        .collect()
}

/// 제목 글자 앞에 이미 붙은 번호를 걷는다(목차가 제 번호를 붙이기 전에). 번호만 있던 제목은 원래 글자를 둔다.
pub fn strip_heading_numbers(titles: &[String], levels: &[usize]) -> Vec<String> {
    let lines: Vec<String> =
        titles.iter().enumerate().map(|(i, t)| format!("{} {t}", "#".repeat(levels.get(i).copied().unwrap_or(1).clamp(1, LEVELS)))).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let allow_bare = bare_numbered_doc(&refs, &[]);
    titles
        .iter()
        .map(|t| {
            let s = strip_number(trim(t), allow_bare);
            if s.is_empty() { trim(t).to_string() } else { s }
        })
        .collect()
}

/// 번호를 매긴 뒤의 제목들을 보이는 모양으로(고르는 창의 미리보기). 단계마다 네 칸 들여쓴다.
pub fn preview_lines(heads: &[md_studio_document::scan::Heading], style: NumberStyle) -> Vec<String> {
    let base = heads.iter().map(|h| h.level).min().unwrap_or(1);
    let titles: Vec<String> = heads.iter().map(|h| h.title.clone()).collect();
    let levels: Vec<usize> = heads.iter().map(|h| h.level).collect();
    let bodies = strip_heading_numbers(&titles, &levels);
    let labels = number_labels(&levels, style);
    heads
        .iter()
        .zip(bodies.into_iter().zip(labels))
        .map(|(h, (b, l))| {
            let pad = " ".repeat((h.level - base) * 4);
            if l.is_empty() { format!("{pad}{b}") } else { format!("{pad}{l} {b}") }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str, style: NumberStyle) -> (String, NumberReport) {
        let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
        let r = number_headings(&mut lines, style);
        (lines.join("\n"), r)
    }

    #[test]
    fn decimal_skips_h1_and_restarts_deeper_levels() {
        let (t, r) = run("# 문서\n## 개요\n### 배경\n### 목적\n## 본문\n### 하나", NumberStyle::Decimal);
        assert_eq!(t, "# 문서\n## 1. 개요\n### 1.1. 배경\n### 1.2. 목적\n## 2. 본문\n### 2.1. 하나");
        assert_eq!(r.headings, 5);
    }

    #[test]
    fn restyling_replaces_rather_than_stacks_and_none_strips() {
        let (t, _) = run("# 문서\n## 1. 개요\n### 1.1. 배경", NumberStyle::Report);
        assert_eq!(t, "# 문서\n## Ⅰ. 개요\n### 1. 배경");
        let (t, r) = run(&t, NumberStyle::None);
        assert_eq!(t, "# 문서\n## 개요\n### 배경");
        assert_eq!(r.headings, 2);
    }

    #[test]
    fn chapter_counts_from_h1() {
        let (t, _) = run("# 서론\n## 배경\n# 본론", NumberStyle::Chapter);
        assert_eq!(t, "# 제1장 서론\n## 제1절 배경\n# 제2장 본론");
    }

    #[test]
    fn numbers_need_a_trailing_space_and_years_survive() {
        let (t, _) = run("# 문서\n## 3장의 구조\n## 2024 사업 계획", NumberStyle::Decimal);
        assert_eq!(t, "# 문서\n## 1. 3장의 구조\n## 2. 2024 사업 계획");
        // 점 없는 번호 문서는 한 겹만 걷는다
        let (t, _) = run("# 문서\n## 1 개요\n## 2 2024 계획", NumberStyle::Decimal);
        assert_eq!(t, "# 문서\n## 1. 개요\n## 2. 2024 계획");
    }

    #[test]
    fn code_blocks_are_not_headings_and_links_follow() {
        // 앵커는 퍼센트 인코딩 슬러그다(목차가 넣는 꼴) — 그 꼴의 링크만 따라 고친다
        let doc = "# Doc\n[go](#intro)\n```\n## code\n[x](#intro)\n```\n## Intro";
        let (t, r) = run(doc, NumberStyle::Decimal);
        assert_eq!(t, "# Doc\n[go](#1.-intro)\n```\n## code\n[x](#intro)\n```\n## 1. Intro");
        assert_eq!(r, NumberReport { headings: 1, links: 1 });
    }

    #[test]
    fn labels_and_numerals() {
        assert_eq!(number_labels(&[1, 2, 3, 2], NumberStyle::Decimal), ["", "1.", "1.1.", "2."]);
        assert_eq!(number_labels(&[2, 2, 3], NumberStyle::Official), ["1.", "2.", "가."]);
        assert_eq!(numeral(Kind::Hangul, 15), "15");
        assert_eq!(numeral(Kind::RomanGlyph, 13), "XIII");
        assert_eq!(numeral(Kind::RomanLower, 4), "iv");
        assert_eq!(strip_heading_numbers(&["1. 개요".into(), "2.".into()], &[2, 2]), ["개요", "2."]);
    }
}

//! 설명서 본문 검증(docs/96 6절): 금지 용어·메뉴 경로·단축키 표기·숨긴 기능 문구·화면 문구 인용.
//! 본문 읽기(코드 울타리·인라인 코드·링크 대상 제외)는 [`super::manual_md`] 한 곳에서 한다.
//! 메뉴 경로·단축키는 설명서 대조와 같은 인벤토리(`manual_inventory`)를 프로세스 안에서 만들어 쓴다(앱을 띄우지 않는다).
//! 기준선(`*_BASELINE_*`)은 **줄어들기만 하는 값**이다 — 설명서를 고쳐 위반이 줄면 같이 내린다.

use std::collections::BTreeMap;

use super::manual::inventory;
use super::manual_md::{self as md, Line};

fn pages(locale: &str) -> &'static [(&'static str, &'static str)] {
    if locale == "en" { crate::ext::help::pages_for("en") } else { crate::ext::help::pages_for("ko") }
}

/// 쪽마다 울타리 밖 줄들.
fn all_lines(locale: &str) -> Vec<(&'static str, Vec<Line>)> {
    pages(locale).iter().map(|(n, t)| (*n, md::lines(t))).collect()
}

fn at(page: &str, l: &Line) -> String {
    format!("{page}:{}", l.no)
}

// ───────────────────────────── 1. 금지 용어(ko) ─────────────────────────────

/// 피할 표기(docs/96 5절). 「고르」 동사류·「글」 은 오탐이 많아 검사하지 않는다.
const FORBIDDEN_KO: &[(&str, &str)] = &[
    ("단추", "버튼"),
    ("미리 보기", "미리보기"),
    ("낱말", "단어"),
    ("되돌리기", "실행 취소"),
    ("본보기", "예제"),
    ("견본", "예제"),
    ("시작 화면", "홈 탭"),
    ("툴바", "도구 모음"),
    ("패널", "도구 창"),
    ("린트 결과", "문제"),
    ("워크스페이스", "작업 폴더"),
    ("작업 영역", "작업 폴더"),
    ("라이브 프리뷰", "실시간 미리보기"),
    ("wysiwyg", "실시간 미리보기"),
    ("앞맺음", "문서 속성"),
    ("머리말", "문서 속성"),
];

/// 용어 검사에서 먼저 지우는 구절: 플러그인 알림의 [되돌리기] 버튼 이름, 플러그인 머리글에 적힌 화면 이름(설명서가 못 바꾼다).
/// 「기본 배치로 되돌리기」 는 공용 셸 카탈로그의 명령 이름(`view.reset_layout`)이라 설명서가 못 바꾼다.
const ALLOWED_PHRASES_KO: &[&str] = &["[되돌리기]", "블로그 앞맺음", "앞맺음 일괄 편집", "기본 배치로 되돌리기"];

fn forbidden_terms(lines: &[(&str, Vec<Line>)]) -> Vec<String> {
    let mut bad = Vec::new();
    for (page, ls) in lines {
        for l in ls {
            let mut s = md::without_quotes(&l.clean).to_lowercase();
            for p in ALLOWED_PHRASES_KO {
                s = s.replace(&p.to_lowercase(), "");
            }
            for (term, fix) in FORBIDDEN_KO {
                if s.contains(term) {
                    bad.push(format!("{} 「{term}」→{fix}", at(page, l)));
                }
            }
        }
    }
    bad
}

#[test]
fn manual_ko_has_no_forbidden_terms() {
    let bad = forbidden_terms(&all_lines("ko"));
    assert!(bad.is_empty(), "금지 용어 {}건(docs/96 5절): {bad:#?}", bad.len());
}

#[test]
fn forbidden_term_rules_skip_code_quotes_and_the_undo_button() {
    let text = "단추 하나\n`단추` 코드\n```\n패널\n```\n「워크스페이스」 인용\n**[되돌리기]** 버튼\n블로그 앞맺음\n앞맺음 쓰기\n";
    let l = vec![("x.md", md::lines(text))];
    let bad = forbidden_terms(&l);
    assert_eq!(bad, vec!["x.md:1 「단추」→버튼".to_string(), "x.md:9 「앞맺음」→문서 속성".to_string()]);
    assert!(forbidden_terms(&[("y.md", md::lines("**기본 배치로 되돌리기**"))]).is_empty());
}

// ───────────────────────────── 1-1. 닫히지 않는 굵은 글씨 ─────────────────────────────

/// 닫히지 않는 굵은 글씨(CommonMark: 닫는 `**` 앞이 문장 부호면 뒤가 공백·문장 부호·줄 끝이어야 닫힌다). `**[확인]**을` 은
/// F1 창·웹(Pandoc) 모두 별표가 그대로 보인다 → `**[확인]** 버튼을`(2026-11-20 일괄 수정, docs/96 3절).
fn unclosed_bold(lines: &[(&str, Vec<Line>)]) -> Vec<String> {
    let is_punct = |c: char| c.is_ascii_punctuation() || (!c.is_alphanumeric() && !c.is_whitespace());
    let mut bad = Vec::new();
    for (page, ls) in lines {
        for l in ls {
            let s: Vec<char> = l.clean.chars().collect();
            let mut open = false;
            let mut i = 0;
            while i + 1 < s.len() {
                if s[i] == '*' && s[i + 1] == '*' {
                    if open {
                        let before = i.checked_sub(1).map(|j| s[j]);
                        let after = s.get(i + 2).copied();
                        if before.is_some_and(is_punct) && after.is_some_and(|c| c.is_alphanumeric()) {
                            bad.push(format!("{}: {}", at(page, l), l.raw.trim()));
                        }
                    }
                    open = !open;
                    i += 2;
                } else {
                    i += 1;
                }
            }
        }
    }
    bad
}

#[test]
fn manual_bold_text_always_closes() {
    for locale in ["ko", "en"] {
        let bad = unclosed_bold(&all_lines(locale));
        assert!(bad.is_empty(), "{locale}: 닫히지 않는 굵은 글씨 {}건 — `**[확인]** 버튼을` 꼴로: {bad:#?}", bad.len());
    }
    let l = vec![("x.md", md::lines("**[확인]**을 누릅니다\n**[확인]** 버튼을\n**파일 > 열기**(Ctrl+O)를\n**표...**를\n**A**·**B**\n"))];
    assert_eq!(unclosed_bold(&l).len(), 2, "1·4 줄만: {:?}", unclosed_bold(&l));
}

// ───────────────────────────── 2·3. 메뉴 경로·단축키 ─────────────────────────────

/// 경로 조각 하나를 비교용으로 다듬는다(끝 `...`·`…`·`▸`·접근 키 표시).
fn seg(s: &str) -> String {
    let mut s = s.replace('&', "");
    loop {
        let t = s.trim().trim_end_matches('▸').trim_end_matches("...").trim_end_matches('…').trim().to_string();
        if t == s {
            return s;
        }
        s = t;
    }
}

pub(super) fn norm_path(p: &str) -> String {
    p.split(" > ").map(seg).collect::<Vec<_>>().join(" > ")
}

/// 메뉴 경로(앞 경로 포함) → 기본 단축키들(등록 키 글, `secondary-s` 꼴 — OS 마다 [`display_on`] 으로 바꿔 본다).
fn menu_index(locale: &str) -> BTreeMap<String, Vec<String>> {
    let inv = inventory(locale);
    let reg = crate::build_registry().unwrap();
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for m in &inv.menus {
        let full = norm_path(&format!("{} > {}", m.menu, m.caption));
        let parts: Vec<&str> = full.split(" > ").collect();
        for n in 1..parts.len() {
            map.entry(parts[..n].join(" > ")).or_default();
        }
        let raw: Vec<String> = reg.get(&m.id).map(|s| s.keys().iter().map(|k| k.keystrokes.clone()).collect()).unwrap_or_default();
        map.entry(full).or_default().extend(raw);
    }
    map
}

// ───────────────────────────── 단축키 OS 별 표기 ─────────────────────────────
//
// 설명서는 단축키를 Windows 와 macOS 두 가지로 적는다(`Ctrl+S / ⌘S`, 2026-11-26 사용자 결정, docs/96 3절).
// 시험이 도는 OS 와 상관없이 두 표를 모두 만든다: 등록 키 글(`secondary-shift-s`)을 OS 마다 풀어(`secondary` = Windows Ctrl, macOS ⌘)
// 앱 키캡 표시(포크 `Kbd::format`)와 같은 차례·기호로 적는다 — Windows `Ctrl+Alt+Shift+Win+키`, macOS `⌃⌥⇧⌘키`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Os {
    Win,
    Mac,
}

/// 이 시험이 도는 OS(호스트 표시와 맞는지 볼 때만 쓴다).
fn host_os() -> Option<Os> {
    if cfg!(target_os = "macos") {
        Some(Os::Mac)
    } else if cfg!(target_os = "windows") {
        Some(Os::Win)
    } else {
        None
    }
}

/// 한 타를 (수식 키 있음, 화면 표시)로. 해석할 수 없는 수식 이름은 키 글자로 남긴다.
fn stroke_on(s: &str, os: Os) -> (bool, String) {
    let (mut ctrl, mut alt, mut shift, mut cmd) = (false, false, false, false);
    let mut rest = s;
    while let Some((m, r)) = rest.split_once('-') {
        if r.is_empty() {
            break;
        }
        match m {
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            "cmd" | "super" | "win" | "platform" => cmd = true,
            "secondary" if os == Os::Mac => cmd = true,
            "secondary" => ctrl = true,
            "fn" | "function" => {}
            _ => break,
        }
        rest = r;
    }
    let mac = os == Os::Mac;
    let name = match rest {
        "backspace" | "delete" if mac => "⌫".to_string(),
        "backspace" => "Backspace".into(),
        "delete" => "Delete".into(),
        "escape" if mac => "⎋".into(),
        "escape" => "Esc".into(),
        "enter" if mac => "⏎".into(),
        "enter" => "Enter".into(),
        "pagedown" => "Page Down".into(),
        "pageup" => "Page Up".into(),
        "left" if mac => "←".into(),
        "right" if mac => "→".into(),
        "up" if mac => "↑".into(),
        "down" if mac => "↓".into(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        k => {
            let mut c = k.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        }
    };
    let mut parts: Vec<String> = Vec::new();
    for (on, w, m) in [(ctrl, "Ctrl", "⌃"), (alt, "Alt", "⌥"), (shift, "Shift", "⇧"), (cmd, "Win", "⌘")] {
        if on {
            parts.push(if mac { m } else { w }.to_string());
        }
    }
    let modified = !parts.is_empty();
    parts.push(name);
    (modified, parts.join(if mac { "" } else { "+" }))
}

/// 등록 키 글(여러 타는 공백)을 그 OS 의 화면 표시로.
pub(super) fn display_on(raw: &str, os: Os) -> String {
    raw.split_whitespace().map(|s| stroke_on(s, os).1).collect::<Vec<_>>().join(" ")
}

/// 수식 키 없이 누르는 키(F3·Esc·Enter 등) — 두 OS 가 같은 키라 설명서에 한 번만 적는다.
fn plain_key(raw: &str) -> bool {
    raw.split_whitespace().all(|s| !stroke_on(s, Os::Win).0 && !stroke_on(s, Os::Mac).0)
}

/// 설명서의 Windows 표기 비교용(공백·대소문자·수식 키 차례 무시, 설명서의 화살표 기호 ↑↓←→ 는 이름으로).
fn canon_win(k: &str) -> String {
    let k = k.replace('↑', "Up").replace('↓', "Down").replace('←', "Left").replace('→', "Right").replace("Page ", "Page");
    k.split(' ').filter(|s| !s.is_empty()).map(canon_key).collect::<Vec<_>>().join(" ")
}

/// 설정 창 쪽을 가리키는 경로의 머리(메뉴 항목 `도구 > 설정` 뒤에 설정 창 쪽 이름이 이어지거나, 창 이름으로 바로 시작).
fn settings_heads(locale: &str) -> (&'static str, &'static str) {
    if locale == "en" { ("Tools > Settings", "Settings") } else { ("도구 > 설정", "설정") }
}

/// Windows 탐색기 자체의 메뉴 경로(앱 메뉴가 아니라 확인할 수 없다).
fn os_menu_path(path: &str, locale: &str) -> bool {
    let first = path.split(" > ").next().unwrap_or("");
    if locale == "en" { first == "Open with" } else { first == "연결 프로그램" }
}

/// 앱 문맥 메뉴 경로(`탐색기에서 … 오른쪽 클릭 > 링크로 등록`) — 마지막 항목 이름이 카탈로그 값에 있어야 한다.
fn context_path(path: &str, locale: &str) -> bool {
    let first = path.split(" > ").next().unwrap_or("");
    if locale == "en" { first == "Explorer" || path.contains("right-click") } else { first.contains("오른쪽 클릭") }
}

fn catalog_text(locale: &str) -> String {
    let mut all = String::new();
    for (l, _, t) in lumi_shell::SHELL_CATALOGS.iter().copied().chain(crate::app_catalogs()) {
        if l == locale {
            all.push_str(t);
            all.push('\n');
        }
    }
    // 기본 플러그인 이름(`@name`)은 플러그인 머리글에 있다 — 설명서가 화면 이름으로 인용한다
    if let Ok(dir) = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/resources/plugins")) {
        for f in dir.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "js")) {
            let text = std::fs::read_to_string(f.path()).unwrap_or_default();
            for l in text.lines().filter_map(|l| l.trim_start().strip_prefix("* @name")) {
                all.push_str(&format!("plugin-name = {}\n", l.trim()));
            }
        }
    }
    all.replace('&', "").to_lowercase()
}

/// 카탈로그 값 전체(`키 = 값` 의 값, 끝 `...` 뺌) 모음 — 설정 창 쪽 이름·문맥 메뉴 항목처럼 이름 전체가 맞아야 하는 곳에 쓴다.
fn catalog_values(locale: &str) -> std::collections::BTreeSet<String> {
    catalog_text(locale)
        .lines()
        .filter_map(|l| l.split_once(" = ").map(|(_, v)| seg(v)))
        .collect()
}

/// 본문에서 찾은 메뉴 경로 한 건.
#[derive(Debug, Clone)]
pub(super) struct PathRef {
    pub at: String,
    pub path: String,
    /// 바로 뒤 괄호의 단축키(있으면): Windows 표기와 macOS 표기(`Ctrl+S / ⌘S` 의 뒤쪽, 한 번만 적었으면 `None`).
    key: Option<(String, Option<String>)>,
}

fn looks_like_key(k: &str) -> bool {
    let first = k.split('+').next().unwrap_or("").to_lowercase();
    matches!(first.as_str(), "ctrl" | "alt" | "shift" | "cmd" | "win" | "meta" | "home" | "end" | "esc" | "enter" | "tab" | "delete" | "insert" | "pageup" | "pagedown")
        || (first.starts_with('f') && first.len() > 1 && first[1..].chars().all(|c| c.is_ascii_digit()))
}

/// 코드 표시(`` `…` ``·``` ``…`` ```)를 벗긴다.
fn strip_code(k: &str) -> &str {
    let k = k.trim();
    if k.starts_with("``") && k.ends_with("``") && k.len() >= 4 {
        k[2..k.len() - 2].trim()
    } else if k.starts_with('`') && k.ends_with('`') && k.len() >= 2 {
        k[1..k.len() - 1].trim()
    } else {
        k
    }
}

/// 괄호 안 단축키: `(Ctrl+S / ⌘S)` → (Windows, macOS), `(F3)` → (F3, 없음). 코드 표시는 쪽마다 벗긴다. 키가 아니면 `None`.
fn key_after(rest: &str) -> Option<(String, Option<String>)> {
    let t = rest.trim_start();
    let inner = t.strip_prefix('(')?;
    let end = inner.find(')')?;
    let inner = inner[..end].trim();
    let (win, mac) = match inner.split_once(" / ") {
        Some((w, m)) => (strip_code(w), Some(strip_code(m).to_string())),
        None => (strip_code(inner), None),
    };
    looks_like_key(win).then(|| (win.to_string(), mac))
}

pub(super) fn path_refs(lines: &[(&str, Vec<Line>)]) -> Vec<PathRef> {
    let mut out = Vec::new();
    for (page, ls) in lines {
        for l in ls {
            for (b, rest) in md::bolds(&l.raw) {
                if !b.contains(" > ") || b.contains('`') || !l.clean.contains(&format!("**{b}**")) {
                    continue;
                }
                out.push(PathRef { at: at(page, l), path: norm_path(&b), key: key_after(rest) });
            }
        }
    }
    out
}

fn canon_key(k: &str) -> String {
    let k = k.replace(' ', "").to_lowercase();
    let mut parts: Vec<&str> = k.split('+').collect();
    // 끝이 `+` 자체인 키(`Ctrl++`)는 빈 조각이 생긴다
    let last = parts.pop().unwrap_or("");
    let last = if last.is_empty() { "+" } else { last };
    parts.retain(|p| !p.is_empty());
    parts.sort_unstable();
    parts.push(last);
    parts.join("+")
}

/// 설명서 키(Windows, macOS)가 그 명령의 기본 키(등록 키 글들) 중 하나와 두 OS 모두 맞는지. 맞으면 `None`, 아니면 까닭.
/// 두 OS 표기가 다른 키(수식 키가 있는 키)를 한쪽만 적었으면 위반이다. 수식 키 없는 키(F3)는 한 번만 적는다.
fn key_problem(win: &str, mac: Option<&str>, raw_keys: &[String]) -> Option<String> {
    let want = canon_win(win);
    let Some(raw) = raw_keys.iter().find(|r| canon_win(&display_on(r, Os::Win)) == want) else {
        let all: Vec<String> = raw_keys.iter().map(|r| format!("{} / {}", display_on(r, Os::Win), display_on(r, Os::Mac))).collect();
        return Some(format!("Windows 키가 다르다 — 실제 {all:?}"));
    };
    let mac_want = display_on(raw, Os::Mac);
    match mac {
        Some(m) if m == mac_want => None,
        Some(m) => Some(format!("macOS 키 {m} ≠ 실제 {mac_want}")),
        None if plain_key(raw) => None,
        None => Some(format!("macOS 표기가 없다 — ({} / {mac_want})", display_on(raw, Os::Win))),
    }
}

/// 경로 위반(없는 경로)과 키 위반(다른 키·한쪽 OS 만).
fn check_paths(locale: &str, refs: &[PathRef]) -> (Vec<String>, Vec<String>) {
    let idx = menu_index(locale);
    let vals = catalog_values(locale);
    let (set_menu, set_win) = settings_heads(locale);
    let in_cat = |s: &str| vals.contains(&s.to_lowercase());
    let (mut bad_paths, mut bad_keys) = (Vec::new(), Vec::new());
    for r in refs {
        let p = &r.path;
        let ok = if idx.contains_key(p) {
            true
        } else if os_menu_path(p, locale) {
            true
        } else if context_path(p, locale) {
            // 문맥 메뉴 항목: 마지막 이름이 카탈로그에 있어야 한다
            in_cat(p.rsplit(" > ").next().unwrap_or(p))
        } else if let Some(rest) = p.strip_prefix(&format!("{set_menu} > ")).or_else(|| p.strip_prefix(&format!("{set_win} > "))) {
            // 설정 창 쪽 이름(메뉴 `도구 > 설정` 뒤): 쪽 이름이 카탈로그에 있어야 한다
            // 쪽 이름은 값 전체, 마지막 항목은 값이 그 이름으로 시작해도 된다(`마크다운 린트(편집기 밑줄·문제 창)`)
            let segs: Vec<&str> = rest.split(" > ").collect();
            let (last, pages) = segs.split_last().expect("한 조각 이상");
            let last_l = last.to_lowercase();
            idx.contains_key(set_menu) && pages.iter().all(|s| in_cat(s)) && (in_cat(last) || vals.iter().any(|v| v.starts_with(&format!("{last_l}(")) || v.starts_with(&format!("{last_l} "))))
        } else {
            false
        };
        if !ok {
            bad_paths.push(format!("{} **{}**", r.at, r.path));
            continue;
        }
        if let (Some((win, mac)), Some(keys)) = (&r.key, idx.get(p)) {
            if let Some(why) = key_problem(win, mac.as_deref(), keys) {
                let shown = mac.as_ref().map_or_else(|| win.clone(), |m| format!("{win} / {m}"));
                bad_keys.push(format!("{} **{}**({shown}) {why}", r.at, r.path));
            }
        }
    }
    (bad_paths, bad_keys)
}

/// 고치지 못한 메뉴 경로 위반 상한(줄어들기만 한다).
const MENU_PATH_BASELINE_KO: usize = 0;
const MENU_PATH_BASELINE_EN: usize = 0;
/// 고치지 못한 단축키 표기 위반 상한.
const MENU_KEY_BASELINE_KO: usize = 0;
const MENU_KEY_BASELINE_EN: usize = 0;

#[test]
fn manual_menu_paths_exist_in_the_menus() {
    for (locale, base) in [("ko", MENU_PATH_BASELINE_KO), ("en", MENU_PATH_BASELINE_EN)] {
        let refs = path_refs(&all_lines(locale));
        assert!(refs.len() > 30, "{locale}: 경로 {}건만 찾음(파서 점검)", refs.len());
        let (bad, _) = check_paths(locale, &refs);
        assert!(bad.len() <= base, "{locale}: 메뉴 경로 위반 {} > 기준선 {base}: {bad:#?}", bad.len());
    }
}

#[test]
fn manual_shortcuts_match_the_menu_default_keys() {
    for (locale, base) in [("ko", MENU_KEY_BASELINE_KO), ("en", MENU_KEY_BASELINE_EN)] {
        let refs = path_refs(&all_lines(locale));
        assert!(refs.iter().filter(|r| r.key.is_some()).count() > 10, "{locale}: 키 달린 경로가 너무 적다(파서 점검)");
        let (_, bad) = check_paths(locale, &refs);
        assert!(bad.len() <= base, "{locale}: 단축키 위반 {} > 기준선 {base}: {bad:#?}", bad.len());
    }
}

#[test]
fn path_and_key_parsing() {
    let l = vec![("x.md", md::lines("**파일 > 저장**(Ctrl+S) 와 **보기 > 도구 창 > 터미널** (``Ctrl+` ``) 와 **도구 > 설정...**(또는 클릭) `**가 > 나**`\n```\n**가 > 다**\n```\n"))];
    let r = path_refs(&l);
    assert_eq!(r.len(), 3, "{r:?}");
    let key = |i: usize| r[i].key.clone().map(|(w, m)| (w, m));
    assert_eq!((r[0].path.as_str(), key(0)), ("파일 > 저장", Some(("Ctrl+S".into(), None))));
    assert_eq!((r[1].path.as_str(), key(1)), ("보기 > 도구 창 > 터미널", Some(("Ctrl+`".into(), None))));
    assert_eq!((r[2].path.as_str(), key(2)), ("도구 > 설정", None));
    let l = vec![("x.md", md::lines("**파일 > 저장**(Ctrl+S / ⌘S) **보기 > 도구 창 > 터미널**(``Ctrl+` `` / ``⌃` ``) **편집 > 줄 주석 켜기/끄기**(Ctrl+/ / ⌘/)\n"))];
    let r = path_refs(&l);
    assert_eq!(r[0].key, Some(("Ctrl+S".into(), Some("⌘S".into()))));
    assert_eq!(r[1].key, Some(("Ctrl+`".into(), Some("⌃`".into()))));
    assert_eq!(r[2].key, Some(("Ctrl+/".into(), Some("⌘/".into()))));
    assert_eq!(canon_key("Shift+Ctrl+N"), canon_key("ctrl + shift + n"));
    assert_eq!(canon_win("Ctrl+Alt+↑"), canon_win("Ctrl+Alt+Up"));
    assert_eq!(norm_path("서식 > 제목 ▸ > 제목 번호..."), "서식 > 제목 > 제목 번호");
}

/// 등록 키 글 → OS 별 표시. 호스트와 상관없이 두 OS 를 모두 만든다(앱 키캡과 같은 차례·기호).
#[test]
fn keys_are_shown_per_os_like_the_keycaps() {
    let cases = [
        ("secondary-s", "Ctrl+S", "⌘S"),
        ("secondary-shift-s", "Ctrl+Shift+S", "⇧⌘S"),
        ("secondary-alt-u", "Ctrl+Alt+U", "⌥⌘U"),
        ("ctrl-tab", "Ctrl+Tab", "⌃Tab"),
        ("alt-left", "Alt+Left", "⌥←"),
        ("ctrl-alt-up", "Ctrl+Alt+Up", "⌃⌥↑"),
        ("shift-enter", "Shift+Enter", "⇧⏎"),
        ("secondary--", "Ctrl+-", "⌘-"),
        ("secondary-shift-\\", "Ctrl+Shift+\\", "⇧⌘\\"),
        ("alt-pagedown", "Alt+Page Down", "⌥Page Down"),
        ("secondary-k secondary-s", "Ctrl+K Ctrl+S", "⌘K ⌘S"),
        ("f3", "F3", "F3"),
    ];
    for (raw, win, mac) in cases {
        assert_eq!((display_on(raw, Os::Win).as_str(), display_on(raw, Os::Mac).as_str()), (win, mac), "{raw}");
    }
    assert!(plain_key("f3") && plain_key("escape") && !plain_key("shift-f3"));
}

/// 위 표시 규칙이 이 OS 에서 앱이 실제로 쓰는 표시(`lumi_shell::keymap::display` → 포크 `Kbd::format`)와 같다 —
/// Windows 에서 돌면 Windows 쪽을, macOS 에서 돌면 macOS 쪽을 앱 코드와 맞춘다(두 OS 에서 모두 돌려 양쪽을 지킨다).
#[test]
fn per_os_display_matches_the_app_on_this_os() {
    let Some(os) = host_os() else { return };
    let reg = crate::build_registry().unwrap();
    let mut bad = Vec::new();
    for spec in reg.specs() {
        for k in spec.keys() {
            let (mine, app) = (display_on(&k.keystrokes, os), lumi_shell::keymap::display(&k.keystrokes));
            if mine != app {
                bad.push(format!("{} {}: {mine} ≠ {app}", spec.id(), k.keystrokes));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    // 인벤토리(덤프·대조율이 쓰는 화면 표시)도 같은 키를 같은 표시로 싣는다
    for m in &inventory("ko").menus {
        let mut want: Vec<String> = reg.get(&m.id).map(|s| s.keys().iter().map(|k| display_on(&k.keystrokes, os)).collect()).unwrap_or_default();
        let mut got: Vec<String> = m.keys.iter().chain(&m.context_keys).cloned().collect();
        want.sort();
        got.sort();
        assert_eq!(got, want, "{}", m.id);
    }
}

/// 등록 키가 OS 마다 다른 명령(포크 입력란 키 — `editor_keys::fork_commands` 가 OS 별 표에서 고른다)은 등록 키 글만으로
/// 다른 OS 의 키를 알 수 없다. 메뉴에 없으므로 메뉴 경로 단축키 검사에 걸리지 않는다 — 메뉴에 오르면 이 시험이 알린다.
#[test]
fn os_specific_commands_are_not_in_the_menus() {
    let inv = inventory("ko");
    let fork: Vec<&str> = crate::manage::editor_keys::fork_commands().iter().map(|(id, _, _)| *id).collect();
    let hit: Vec<&str> = inv.menus.iter().map(|m| m.id.as_str()).filter(|id| fork.contains(id)).collect();
    assert!(hit.is_empty(), "OS 별 키 명령이 메뉴에 올랐다 — 설명서 단축키 검사에 OS 별 표를 더한다: {hit:?}");
}

#[test]
fn wrong_paths_and_keys_are_reported() {
    // 시험이 도는 OS 와 상관없이 같은 결과(두 OS 표를 모두 본다)
    let l = vec![("x.md", md::lines("**도구 > 단축키 설정**
**파일 > 저장**(Ctrl+Shift+S / ⇧⌘S)
**파일 > 저장**(Ctrl+S / ⌘S)
**도구 > 설정... > 없는쪽**
**파일 > 저장**(Ctrl+S)
**파일 > 저장**(Ctrl+S / ⌃S)
**검색 > 다음 찾기**(F3)
**검색 > 이전 찾기**(Shift+F3 / ⇧F3)
**검색 > 이전 찾기**(Shift+F3)
"))];
    let (bp, bk) = check_paths("ko", &path_refs(&l));
    assert_eq!(bp, vec!["x.md:1 **도구 > 단축키 설정**".to_string(), "x.md:4 **도구 > 설정 > 없는쪽**".to_string()]);
    let lines: Vec<&str> = bk.iter().map(|b| b.split(' ').next().unwrap()).collect();
    assert_eq!(lines, vec!["x.md:2", "x.md:5", "x.md:6", "x.md:9"], "{bk:#?}");
    assert!(bk[1].contains("macOS 표기가 없다") && bk[1].contains("Ctrl+S / ⌘S"), "{bk:?}");
    assert!(bk[2].contains("⌃S ≠ 실제 ⌘S"), "{bk:?}");
}

/// 측정·옮겨 적기용: 등록된 모든 명령의 기본 키를 두 OS 표기로.
/// `cargo test -p md-studio key_table_report -- --ignored --nocapture`
#[test]
#[ignore]
fn key_table_report() {
    let reg = crate::build_registry().unwrap();
    for spec in reg.specs() {
        for k in spec.keys() {
            println!("{}\t{}\t{}\t{}\t{:?}", spec.id(), k.keystrokes, display_on(&k.keystrokes, Os::Win), display_on(&k.keystrokes, Os::Mac), k.context);
        }
    }
}

// ───────────────────────────── 3-1. 본문 단축키의 macOS 짝 ─────────────────────────────

/// 본문(메뉴 경로 괄호 밖 포함)의 Windows 단축키(`Ctrl+`·`Alt+`·`Shift+` 로 시작) 뒤에 ` / ` 와 macOS 표기(⌃⌥⇧⌘ 로 시작)가
/// 이어지는지 본다(키 값 자체는 메뉴 경로 괄호만 검사한다 — 본문 키는 문맥마다 명령이 달라 표로 맞출 수 없다).
/// 화면 문구 인용(「…」, 영어 쪽 "…")은 화면 그대로라 건너뛰고, Insert 키는 Mac 키보드에 없어 Windows 표기만 쓴다.
/// 범위(`Alt+1 to Alt+6 / ⌥1 to ⌥6`)는 뒤 키의 짝으로 본다.
fn prose_keys_without_mac(lines: &[(&str, Vec<Line>)]) -> Vec<String> {
    const WIN: [&str; 3] = ["Ctrl+", "Alt+", "Shift+"];
    const MAC: [char; 4] = ['⌃', '⌥', '⇧', '⌘'];
    let mut bad = Vec::new();
    for (page, ls) in lines {
        for l in ls {
            // 인용 빼기(「…」, 곧은 큰따옴표 쌍)
            let mut text = String::new();
            for (i, part) in md::without_quotes(&l.raw).split('"').enumerate() {
                if i % 2 == 0 {
                    text.push_str(part);
                }
            }
            let s = text.as_str();
            let starts_at = |i: usize| {
                WIN.iter().any(|w| s[i..].starts_with(w)) && !s[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '+')
            };
            let idx: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
            let mut k = 0;
            while k < idx.len() {
                let i = idx[k];
                if !starts_at(i) {
                    k += 1;
                    continue;
                }
                let end = s[i..].find(char::is_whitespace).map_or(s.len(), |e| i + e);
                let key = &s[i..end];
                // 다음 키: Windows 키 시작 또는 macOS 기호 중 먼저 나오는 것
                let next = idx.iter().copied().filter(|&j| j >= end).find(|&j| starts_at(j) || s[j..].starts_with(MAC));
                let ok = key.contains("Insert")
                    || match next {
                        Some(j) if s[j..].starts_with(MAC) => s[end..j].contains('/'),
                        Some(j) => s[end..j].trim() == "to",
                        None => false,
                    };
                if !ok {
                    bad.push(format!("{} {key}", at(page, l)));
                }
                k = idx.partition_point(|&j| j < end);
            }
        }
    }
    bad
}

/// 고치지 못한 본문 단축키(macOS 짝 없음) 상한(줄어들기만 한다).
const PROSE_KEY_BASELINE_KO: usize = 0;
const PROSE_KEY_BASELINE_EN: usize = 0;

#[test]
fn manual_prose_shortcuts_have_the_mac_form() {
    for (locale, base) in [("ko", PROSE_KEY_BASELINE_KO), ("en", PROSE_KEY_BASELINE_EN)] {
        let bad = prose_keys_without_mac(&all_lines(locale));
        assert!(bad.len() <= base, "{locale}: macOS 표기가 없는 단축키 {} > 기준선 {base} — `Ctrl+A / ⌘A` 꼴로(docs/96 3절): {bad:#?}", bad.len());
    }
}

#[test]
fn prose_key_pairs_are_checked() {
    let text = "Ctrl+A / ⌘A 를 누르고 Ctrl+C 를 누릅니다.\n「끄면 Ctrl+Space 로만」 \"Ctrl+K only\"\nAlt+Insert(행) Enter·Shift+Enter / ⇧⏎\nAlt+1 to Alt+6 / ⌥1 to ⌥6, Ctrl+Tab, Ctrl+Shift+Tab / ⌃⇧Tab\n(``Ctrl+` `` / ``⌘` ``) Ctrl+Alt+↑/↓ / ⌥⌘↑/↓(행)\n";
    let bad = prose_keys_without_mac(&[("x.md", md::lines(text))]);
    assert_eq!(bad, vec!["x.md:1 Ctrl+C".to_string(), "x.md:4 Ctrl+Tab,".to_string()]);
}

// ───────────────────────────── 4. 숨긴 기능 문구 ─────────────────────────────

/// 설명서 어디에도 나오면 안 되는 문구(소문자 비교). 숨긴 기능은 설명서에서 뺀다(docs/96 6절).
const HIDDEN: &[&str] = &[
    "git 변경",
    "git 기록",
    "git 도구",
    "git 상태",
    "git changes",
    "git history",
    "git panel",
    "블레임",
    "blame",
    "기록 비교",
    "문서 기록",
    "document history",
    "hwp 내보내기",
    "hwp로 내보내기",
    "아래한글 내보내기",
    "export to hwp",
    "export as hwp",
    "pandoc 내려받",
    "pandoc 설치하",
    "pandoc 을 설치",
    "download pandoc",
    "install pandoc",
    "자료 묶음",
    "데이터 팩",
    "data pack",
    "lumimd://",
    "클립아트",
    "clip art",
    "clipart",
    "목차 삽입",
    "수식 편집 창",
    "formula editor",
    "키보드 매크로",
    "keyboard macro",
];

/// 허용 구절(숨긴 낱말을 품었지만 써도 되는 것). 업데이트는 zip 판에서 켜져 있어 이제 숨긴 기능이 아니다.
const HIDDEN_ALLOWED: &[&str] = &[];

fn hidden_features(lines: &[(&str, Vec<Line>)]) -> Vec<String> {
    let mut bad = Vec::new();
    for (page, ls) in lines {
        for l in ls {
            // 인라인 코드 안(예: API 이름)은 클립보드 같은 낱말을 오탐하지 않게 `clean` 으로 본다. 주소(lumimd://)는 원문에서도 본다.
            let mut s = l.clean.to_lowercase();
            for a in HIDDEN_ALLOWED {
                s = s.replace(a, "");
            }
            let raw = l.raw.to_lowercase();
            for h in HIDDEN {
                if s.contains(h) || (h.contains("://") && raw.contains(h)) {
                    bad.push(format!("{} 「{h}」", at(page, l)));
                }
            }
        }
    }
    bad
}

#[test]
fn manual_does_not_mention_hidden_features() {
    for locale in ["ko", "en"] {
        let bad = hidden_features(&all_lines(locale));
        assert!(bad.is_empty(), "{locale}: 숨긴 기능 문구 {}건: {bad:#?}", bad.len());
    }
}

#[test]
fn hidden_feature_rules_allow_updates_and_hwpx_import() {
    let l = vec![("x.md", md::lines("**도움말 > 업데이트 확인(Microsoft Store)**\n한글(.hwp, .hwpx) 열기\n업데이트 확인을 켭니다\n키보드 매크로를 녹화합니다\n`git 변경`\n"))];
    assert_eq!(hidden_features(&l), vec!["x.md:4 「키보드 매크로」".to_string()]);
}

// ───────────────────────────── 5. 화면 문구 인용 ─────────────────────────────

/// 카탈로그에 없는 「…」 인용 상한(줄어들기만 한다).
/// (2026-11-16 측정 10건: 알림 문구 예시·자리 표시 문구·플러그인이 만드는 문서 제목 — 카탈로그에 없는 예시들)
const QUOTE_BASELINE_KO: usize = 10;

fn quote_refs(lines: &[(&str, Vec<Line>)]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (page, ls) in lines {
        for l in ls {
            for q in md::quotes(&l.clean) {
                out.push((at(page, l), q));
            }
        }
    }
    out
}

fn missing_quotes(locale: &str, refs: &[(String, String)]) -> Vec<String> {
    let cat = catalog_text(locale);
    refs.iter()
        .filter(|(_, q)| {
            let q = q.replace('&', "").trim().trim_end_matches("...").trim_end_matches('…').trim().to_lowercase();
            !q.is_empty() && !cat.contains(&q)
        })
        .map(|(a, q)| format!("{a} 「{q}」"))
        .collect()
}

#[test]
fn manual_quoted_screen_texts_exist_in_the_catalogs() {
    let refs = quote_refs(&all_lines("ko"));
    assert!(refs.len() > 30, "인용 {}건만 찾음(파서 점검)", refs.len());
    let bad = missing_quotes("ko", &refs);
    assert!(bad.len() <= QUOTE_BASELINE_KO, "카탈로그에 없는 인용 {} > 기준선 {QUOTE_BASELINE_KO}: {bad:#?}", bad.len());
}

/// 측정용: `cargo test -p md-studio manual_text_report -- --ignored --nocapture`
#[test]
#[ignore]
fn manual_text_report() {
    for locale in ["ko", "en"] {
        let lines = all_lines(locale);
        let refs = path_refs(&lines);
        let (bp, bk) = check_paths(locale, &refs);
        println!("== {locale}: 경로 {}건 위반 {} / 키 위반 {}", refs.len(), bp.len(), bk.len());
        bp.iter().for_each(|x| println!("PATH {x}"));
        bk.iter().for_each(|x| println!("KEY {x}"));
        println!("HIDDEN {:?}", hidden_features(&lines));
    }
    let lines = all_lines("ko");
    println!("FORBIDDEN {:#?}", forbidden_terms(&lines));
    let q = quote_refs(&lines);
    let bad = missing_quotes("ko", &q);
    println!("== 인용 {}건 중 카탈로그에 없음 {}", q.len(), bad.len());
    bad.iter().for_each(|x| println!("QUOTE {x}"));
}

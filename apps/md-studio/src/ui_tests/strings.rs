//! 하드코딩 문구: 사용자에게 보이는 글은 ko/en 카탈로그(`t!`)를 거쳐야 한다.
//!
//! - 한글 문자열 리터럴: 주석·시험 모듈·로그(`log::`·`eprintln!`·`panic!`·`expect(`·`assert`)·`include_str!`·카탈로그 키 밖에 있으면 문제.
//! - 영어: 화면 글을 받는 자리(`.label("…")`·`.tooltip("…")`·`.placeholder("…")`·`.title("…")`·`Notification::…("…")`·
//!   `.child("…")`)에 낱말 글(공백이 든 글이나 대문자로 시작하는 낱말)을 그대로 넣었으면 문제.
//!
//! 고유 이름·기술 표기(파일 형식 이름 등)처럼 번역하지 않는 글은 허용 목록에 이유와 함께 적는다. 허용 목록이 낡으면 실패.

#[allow(unused_imports)]
use gpui::AppContext as _;

/// 문자열 리터럴 하나: (줄, 글, 앞 문맥 — 같은 줄의 리터럴 앞부분).
struct Lit {
    line: usize,
    text: String,
    before: String,
}

/// 아주 작은 Rust 문자열 리터럴 훑기(주석·문자 리터럴·원시 문자열 처리).
fn literals(src: &str) -> Vec<Lit> {
    let b = src.as_bytes();
    let mut out = Vec::new();
    let (mut i, mut line) = (0usize, 1usize);
    let mut line_start = 0usize;
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
            line_start = i;
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let mut depth = 0;
            while i < b.len() {
                if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    if b[i] == b'\n' {
                        line += 1;
                        line_start = i + 1;
                    }
                    i += 1;
                }
            }
            continue;
        }
        // 문자 리터럴('"' 등)과 수명('a)
        if c == b'\'' {
            if b.get(i + 1) == Some(&b'\\') {
                i += 2;
                while i < b.len() && b[i] != b'\'' {
                    i += 1;
                }
                i += 1;
                continue;
            }
            // 'x' 꼴(UTF-8 한 글자)
            let rest = &src[i + 1..];
            if let Some(ch) = rest.chars().next()
                && rest[ch.len_utf8()..].starts_with('\'')
            {
                i += 1 + ch.len_utf8() + 1;
                continue;
            }
            i += 1;
            continue;
        }
        let raw = c == b'r' && (b.get(i + 1) == Some(&b'"') || b.get(i + 1) == Some(&b'#')) && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'));
        if c == b'"' || raw {
            let start_line = line;
            let before = src[line_start..i].to_string();
            let mut text = String::new();
            if raw {
                let mut j = i + 1;
                let mut hashes = 0;
                while b.get(j) == Some(&b'#') {
                    hashes += 1;
                    j += 1;
                }
                if b.get(j) != Some(&b'"') {
                    i += 1;
                    continue;
                }
                j += 1;
                let close = format!("\"{}", "#".repeat(hashes));
                let end = src[j..].find(&close).map_or(src.len(), |e| j + e);
                text.push_str(&src[j..end]);
                line += src[j..end].matches('\n').count();
                i = end + close.len();
            } else {
                let mut j = i + 1;
                while j < b.len() && b[j] != b'"' {
                    if b[j] == b'\\' {
                        j += 1;
                    }
                    if b.get(j) == Some(&b'\n') {
                        line += 1;
                    }
                    j += 1;
                }
                text.push_str(&src[i + 1..j.min(src.len())]);
                i = j + 1;
            }
            out.push(Lit { line: start_line, text, before });
            continue;
        }
        i += 1;
    }
    out
}

fn has_hangul(s: &str) -> bool {
    s.chars().any(|c| ('\u{AC00}'..='\u{D7A3}').contains(&c) || ('\u{3131}'..='\u{318E}').contains(&c))
}

/// 로그·진단·시험 단정 등 사용자 화면이 아닌 자리.
fn non_ui_context(before: &str) -> bool {
    const SKIP: &[&str] = &[
        "log::", "warn!(", "info!(", "debug!(", "error!(", "trace!(", "eprintln!(", "println!(", "panic!(", "unreachable!(", "expect(", "assert",
        "include_str!(", "include_bytes!(", "t!(", "t_args(", "tr(", "#[", "debug_assert", "todo!(", "unimplemented!(",
    ];
    SKIP.iter().any(|s| before.contains(s))
}

/// 한글 리터럴 허용: (파일 끝부분, 글 일부, 이유).
const HANGUL_ALLOWED: &[(&str, &str, &str)] = &[
    ("src/package.rs", "MDStudio 를 시작하지 못했습니다.", "시작 실패 메시지 상자 — 카탈로그 적재 실패도 보여야 해서 카탈로그를 거치지 않고 한·영을 함께 적는다"),
    ("src/ext/keymap_file.rs","# MDStudio 단축키 재정의 / shortcut overrides", "keymap.toml 머리 주석 — 한·영 두 줄(사람이 여는 설정 파일)"),
    ("src/manage/keymap_ui.rs", "# MDStudio 단축키 재정의(도구 > 단축키 설정...)", "keymap.toml 머리 주석(한국어만 — keymap_file 머리와 다르다, 보고 대상)"),
];

/// 영어 화면 글 허용: (파일 끝부분, 글, 이유).
const ENGLISH_ALLOWED: &[(&str, &str, &str)] = &[];

fn src_files() -> Vec<(String, String)> {
    super::dialogs_sources()
}

#[test]
fn no_hardcoded_hangul_ui_strings() {
    let mut problems = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    for (file, src) in src_files() {
        let src = super::without_test_module(&src);
        for lit in literals(src) {
            if !has_hangul(&lit.text) || non_ui_context(&lit.before) {
                continue;
            }
            if let Some(a) = HANGUL_ALLOWED.iter().find(|(f, t, _)| file.replace('\\', "/").ends_with(f) && lit.text.contains(t)) {
                used.insert((a.0, a.1));
                continue;
            }
            problems.push(format!("{file}:{} {:?}", lit.line, lit.text.chars().take(60).collect::<String>()));
        }
    }
    let stale: Vec<_> = HANGUL_ALLOWED.iter().filter(|(f, t, _)| !used.contains(&(*f, *t))).collect();
    assert!(stale.is_empty(), "낡은 한글 허용 목록: {stale:?}");
    assert!(problems.is_empty(), "카탈로그를 거치지 않은 한글 {}개:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn no_hardcoded_english_ui_strings() {
    const SINKS: &[&str] = &[".label(\"", ".tooltip(\"", ".placeholder(\"", ".title(\"", "Notification::info(\"", "Notification::warning(\"", "Notification::error(\"", "Notification::success(\"", ".child(\"", ".description(\""];
    let mut problems = Vec::new();
    let mut used = std::collections::BTreeSet::new();
    for (file, src) in src_files() {
        let src = super::without_test_module(&src);
        for lit in literals(src) {
            let sink = SINKS.iter().any(|s| lit.before.ends_with(&s[..s.len() - 1]));
            let wordy = lit.text.chars().any(|c| c.is_ascii_alphabetic()) && (lit.text.trim().contains(' ') || lit.text.chars().next().is_some_and(|c| c.is_ascii_uppercase()));
            if !sink || !wordy || has_hangul(&lit.text) {
                continue;
            }
            if let Some(a) = ENGLISH_ALLOWED.iter().find(|(f, t, _)| file.replace('\\', "/").ends_with(f) && lit.text == *t) {
                used.insert((a.0, a.1));
                continue;
            }
            problems.push(format!("{file}:{} {:?}", lit.line, lit.text));
        }
    }
    let stale: Vec<_> = ENGLISH_ALLOWED.iter().filter(|(f, t, _)| !used.contains(&(*f, *t))).collect();
    assert!(stale.is_empty(), "낡은 영어 허용 목록: {stale:?}");
    assert!(problems.is_empty(), "카탈로그를 거치지 않은 영어 화면 글 {}개:\n{}", problems.len(), problems.join("\n"));
}

#[test]
fn literal_scanner_handles_comments_chars_and_raw_strings() {
    let src = "let a = '\"'; // \"주석\"\n/* \"블록\" */ let b = r#\"원시 \"따옴표\"\"#; let c = \"보통\\\"글\";\n";
    let lits: Vec<String> = literals(src).into_iter().map(|l| l.text).collect();
    assert_eq!(lits, vec!["원시 \"따옴표\"".to_string(), "보통\\\"글".to_string()]);
}

/// 목록 형식으로 넘치는 영역은 스크롤바가 기본이다(2026-11-11 사용자 규칙 — 빼는 것이 예외): 세로 스크롤(`overflow_y_scroll()`,
/// 양방향 `overflow_scroll()`)을 쓰는 파일은 그 수만큼 스크롤바(`vertical_scrollbar(` 또는 `.scrollbar(핸들, 축)`)를 달거나,
/// 처음부터 `overflow_y_scrollbar()` 를 쓴다.
/// 일부러 뺄 때는 그 줄에 `no-scrollbar:` 와 까닭을 적는다.
#[test]
fn scroll_areas_have_scrollbars_by_default() {
    let mut problems = Vec::new();
    for (file, src) in src_files() {
        let src = super::without_test_module(&src);
        let plain = src.lines().filter(|l| (l.contains(".overflow_y_scroll()") || l.contains(".overflow_scroll()")) && !l.contains("no-scrollbar:")).count();
        let bars = src.matches("vertical_scrollbar(").count() + src.matches(".scrollbar(").count();
        if plain > bars {
            problems.push(format!("{file}: 세로 스크롤 {plain}곳, 스크롤바 {bars}개"));
        }
    }
    assert!(problems.is_empty(), "스크롤바 없는 스크롤 영역:\n{}", problems.join("\n"));
}

/// 입력란·체크박스는 `dialog_kit` 표준 크기(`.small()`)로 맞춘다(2026-11-15 출시 전 점검 — 플러그인·자료 묶음·파일 연결·AI 쪽만
/// 기본 크기라 대화상자마다 높이가 달랐다): `Input::new(..)`·`Checkbox::new(..)` 바로 뒤에 `.small()` 이 온다(줄을 바꿔도 된다).
/// 일부러 다른 크기를 쓰는 곳은 아래 허용 목록에 파일과 개수를 적는다.
#[test]
fn inputs_and_checkboxes_use_the_small_size() {
    // (파일, 허용 개수) — 실시간 미리보기의 칸 안 편집 입력란(`.xsmall()`, 대화상자가 아니다)
    const ALLOWED: [(&str, usize); 1] = [("live_blocks.rs", 1)];
    let mut problems = Vec::new();
    for (file, src) in src_files() {
        let src = super::without_test_module(&src);
        let mut bad = Vec::new();
        for head in ["Input::new(", "Checkbox::new("] {
            let mut from = 0;
            while let Some(i) = src[from..].find(head) {
                let at = from + i;
                from = at + head.len();
                // `SearchInput::new(`·`NumberInput::new(` 같은 다른 컨트롤은 보지 않는다
                if src[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                // 짝이 맞는 닫는 괄호까지(문자열 안의 괄호는 드물어 세지 않는다)
                let mut depth = 0usize;
                let mut end = None;
                for (j, c) in src[from - 1..].char_indices() {
                    match c {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                end = Some(from - 1 + j + 1);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                let Some(end) = end else { continue };
                if !src[end..].trim_start().starts_with(".small()") {
                    bad.push(src[..at].matches('\n').count() + 1);
                }
            }
        }
        let allowed = ALLOWED.iter().find(|(f, _)| file.replace('\\', "/").ends_with(f)).map_or(0, |(_, n)| *n);
        if bad.len() > allowed {
            bad.sort_unstable();
            problems.push(format!("{file}: 줄 {bad:?}"));
        }
    }
    assert!(problems.is_empty(), "`.small()` 이 빠진 입력란·체크박스:\n{}", problems.join("\n"));
}

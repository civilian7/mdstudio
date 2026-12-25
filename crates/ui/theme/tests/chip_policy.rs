//! 칩 규격 재발 방지 시험(2026-10-30 사용자 "칩 스타일의 버튼들도 모두 크기를 맞춰야 함", docs/24 '칩 규격').
//!
//! 정책: 작은 글자 단추(칩)는 `lumi_shell::chrome::chip` / `icon_chip`으로 만든다. 그래서 UI 소스에서
//! - 단추(`Button`)에 포크 크기 `.xsmall()`을 직접 쓰면 실패한다(18.57px·글자 12·여백 3.7 — 칩 규격과 다르다).
//! - `.small()` + `.ghost()` 고스트 단추(22.29px·글자 13)도 실패한다(칩이 아니면 허용 목록에 이유와 함께 둔다).
//!
//! `Spinner`·`Icon`의 `.xsmall()`(아이콘 크기)은 단추가 아니므로 센다지 않는다. 부품을 정의하는 `crates/ui/shell/src/chrome.rs`는 뺀다.
//! `.small()` + `.outline()`(대화상자 양식 칸의 드롭다운·찾아보기, 입력란 높이와 같은 줄)은 칩 규격 밖이라 검사하지 않는다.

use std::path::{Path, PathBuf};

/// `.small().ghost()` 를 써도 되는 파일과 이유.
const SMALL_GHOST_ALLOWED: &[(&str, &str)] = &[
    // 제목 표시줄 단추(언어 전환 — 제목 표시줄 34 단계, 테마 단추와 같은 크기)
    ("crates/ui/shell/src/workbench.rs", "제목 표시줄 단추"),
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().expect("저장소 루트")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if name == "target" || name.starts_with('.') || name == "tests" || name == "ui_tests" {
                continue;
            }
            rust_files(&p, out);
        } else if name.ends_with(".rs") && name != "tests.rs" && name != "ui_tests.rs" {
            out.push(p);
        }
    }
}

fn ui_sources(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    rust_files(&root.join("apps/md-studio/src"), &mut files);
    for base in ["apps/md-studio/modules", "crates/ui"] {
        if let Ok(entries) = std::fs::read_dir(root.join(base)) {
            for e in entries.flatten() {
                if e.file_name() == "theme" {
                    continue;
                }
                rust_files(&e.path().join("src"), &mut files);
            }
        }
    }
    files.sort();
    files
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// `i`번째 줄이 속한 메서드 체인(앞뒤로 `.`로 시작하는 줄, 최대 8줄)을 한 글로.
fn chain_around(lines: &[&str], i: usize) -> String {
    let is_chain = |l: &str| l.trim_start().starts_with('.');
    let mut a = i;
    while a > 0 && i - a < 8 && is_chain(lines[a]) {
        a -= 1;
    }
    let mut b = i;
    while b + 1 < lines.len() && b - i < 8 && is_chain(lines[b + 1]) {
        b += 1;
    }
    lines[a..=b].join("\n")
}

#[test]
fn 칩은_공용_부품으로_만든다() {
    let root = repo_root();
    let files = ui_sources(&root);
    assert!(files.len() > 100, "소스를 못 찾았다: {}", files.len());
    let mut bad = Vec::new();
    for f in &files {
        let r = rel(&root, f);
        if r == "crates/ui/shell/src/chrome.rs" {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            // 입력란(`Input::new(..).xsmall()` — 표 칸 안 인라인 편집 등)도 단추가 아니므로 뺀다
            if code.contains(".xsmall()") && !code.contains("Spinner") && !code.contains("Icon::") && !code.contains("Input::new") {
                let chain = chain_around(&lines, i);
                if !chain.contains("Spinner") && !chain.contains("Icon::new") {
                    bad.push(format!("{r}:{}: .xsmall() 단추 — chrome::chip 을 쓴다", i + 1));
                }
            }
            if code.contains(".small()") && !SMALL_GHOST_ALLOWED.iter().any(|(p, _)| *p == r) {
                let chain = chain_around(&lines, i);
                if chain.contains(".ghost()") && chain.contains("Button") {
                    bad.push(format!("{r}:{}: .small() 고스트 단추 — chrome::chip 을 쓴다", i + 1));
                }
            }
        }
    }
    assert!(bad.is_empty(), "칩 규격 위반 {}개:\n{}", bad.len(), bad.join("\n"));
}

/// 드롭다운 화살표 재발 방지(2026-11-13 사용자 「드롭다운은 드롭다운 마커를 표시해야 하는데 자꾸 그리지 않음」).
///
/// 포크 `Button` 의 화살표(`dropdown_caret`)는 기본이 꺼짐이고 `.dropdown_menu(..)` 를 붙여도 켜지지 않는다. 그래서 글자(`.label`)가
/// 있는 `Button` 에 메뉴를 붙이면서 `.dropdown_caret(true)` 를 빼면 실패한다. 칩(`chrome::chip` — `.dropdown(true)`)과 아이콘만 있는
/// 단추(⋯ 더 보기)는 대상이 아니다.
///
/// 범위: SQLStudio·MDStudio·공용 `crates/ui` 전부(2026-11-14 SQLStudio 정리 뒤 확대).
#[test]
fn 글자_드롭다운_단추에는_화살표가_있다() {
    let root = repo_root();
    let mut bad = Vec::new();
    for path in ui_sources(&root) {
        let name = rel(&root, &path);
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if !line.contains(".dropdown_menu(") {
                continue;
            }
            // 같은 문장 안에서 가장 가까운 `Button::new(` 까지 거슬러 올라간다(최대 15줄, 문장 끝 `;` 에서 멈춤)
            let mut start = None;
            for a in (i.saturating_sub(15)..=i).rev() {
                // 칩(`chrome::chip(..)`)도 글자가 있으면 `.dropdown(true)` 가 있어야 한다
                if lines[a].contains("chip(") && !lines[a].contains("Button::new(") {
                    let chain = lines[a..=i].join("
");
                    let chain = &chain[chain.rfind("chip(").unwrap_or(0)..];
                    let chain = &chain[..chain.find(".dropdown_menu(").unwrap_or(chain.len())];
                    if chain.contains(".label(") && !chain.contains(".dropdown(") && !chain.contains("dropdown_caret") {
                        bad.push(format!("{name}:{} (칩에 `.dropdown(true)` 없음)", i + 1));
                    }
                    break;
                }
                if lines[a].contains("Button::new(") {
                    start = Some(a);
                    break;
                }
                if a != i && lines[a].trim_end().ends_with(';') {
                    break;
                }
            }
            let Some(a) = start else { continue };
            let chain = lines[a..=i].join("\n");
            let chain = &chain[chain.rfind("Button::new(").unwrap_or(0)..];
            let chain = &chain[..chain.find(".dropdown_menu(").unwrap_or(chain.len())];
            if chain.contains(".label(") && !chain.contains("dropdown_caret") {
                bad.push(format!("{name}:{}", i + 1));
            }
        }
    }
    assert!(bad.is_empty(), "글자 드롭다운 단추에 `.dropdown_caret(true)` 가 없다:\n{}", bad.join("\n"));
}

#[test]
fn 허용_목록의_파일이_있다() {
    let root = repo_root();
    for (p, why) in SMALL_GHOST_ALLOWED {
        assert!(root.join(p).exists(), "허용 목록의 파일이 없다(목록에서 지운다): {p} ({why})");
    }
}

//! 스크롤바 규칙 재발 방지 시험(2026-11-11 사용자 "리스트 형식으로 표시하는 모든 컨트롤은 스크롤바를 기본으로 가져야 함.
//! 스크롤바를 빼는 것은 opt-out").
//!
//! 정책: 세로로 넘치는 영역은 스크롤바를 단다. UI 소스에서 `.overflow_y_scroll()` 을 쓰는 파일은 그 수만큼
//! `vertical_scrollbar(` 를 달거나, 처음부터 `.overflow_y_scrollbar()`(스크롤 + 스크롤바)를 쓴다.
//! 일부러 뺄 때는 그 줄에 `no-scrollbar:` 와 까닭을 적는다.
//!
//! 대상: SQLStudio·eGovStudio 와 공용 화면 크레이트(`crates/ui`). MDStudio 는 제 시험이 본다
//! (`apps/md-studio/src/ui_tests/strings.rs` — 시험 모듈을 떼고 센다).

use std::path::{Path, PathBuf};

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
    for app in ["apps/md-studio/src"] {
        rust_files(&root.join(app), &mut files);
    }
    for base in ["apps/md-studio/modules", "crates/ui"] {
        if let Ok(entries) = std::fs::read_dir(root.join(base)) {
            for e in entries.flatten() {
                rust_files(&e.path().join("src"), &mut files);
            }
        }
    }
    files.sort();
    files
}

#[test]
fn 넘치는_목록에는_스크롤바를_단다() {
    let root = repo_root();
    let mut problems = Vec::new();
    for file in ui_sources(&root) {
        let Ok(src) = std::fs::read_to_string(&file) else { continue };
        // 파일 끝의 시험 모듈은 세지 않는다
        let src = src.split("\n#[cfg(test)]\nmod tests").next().unwrap_or(&src);
        let plain = src.lines().filter(|l| l.contains(".overflow_y_scroll()") && !l.contains("no-scrollbar:")).count();
        let bars = src.matches("vertical_scrollbar(").count();
        if plain > bars {
            let rel = file.strip_prefix(&root).unwrap_or(&file).to_string_lossy().replace('\\', "/");
            problems.push(format!("{rel}: 세로 스크롤 {plain}곳, 스크롤바 {bars}개"));
        }
    }
    assert!(problems.is_empty(), "스크롤바 없는 스크롤 영역(`.overflow_y_scrollbar()` 를 쓰거나 `vertical_scrollbar(&손잡이)` 를 단다):\n{}", problems.join("\n"));
}

//! 배치 치수 재발 방지 시험(2026-10-25 UX 점검 묶음 A, docs/32-ux-audit-visual.md 7·8절).
//!
//! 정책: 높이·간격·여백·아이콘·반지름은 `lumi_theme::layout`(UI 글꼴 비례 함수)과 `lumi_shell::chrome`으로 정한다.
//! `px(숫자)` 리터럴은 확대·축소를 따르지 않으므로 새로 늘리지 않는다.
//!
//! 이 시험은 UI 소스(`crates/ui/*/src`; 시험 파일과 토큰을 정의하는
//! `crates/ui/theme` 제외)에서 파일마다 `px(숫자)` 리터럴 수를 세어 [`BASELINE`](파일별 상한)과 비교한다.
//! - 상한보다 많으면 실패한다(새 리터럴 — layout 함수를 쓴다).
//! - 상한보다 적으면 통과하지만 알린다: 줄인 사람이 표의 수를 낮춘다(묶음 B·C·D 가 줄여 나간다).
//! - 표에 없는 파일에 리터럴이 있거나, 표의 파일이 없어지면 실패한다.
//!
//! 표 다시 만들기: `LAYOUT_POLICY_PRINT=1 cargo test -p lumi-theme --test layout_policy -- --nocapture`
//! 로 지금 수를 찍어 붙여 넣는다(줄인 경우에만. 늘리는 것은 이유를 docs/32 에 적고 사용자 결정을 받는다).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `layout` 토큰 기준 값(UI 13px). 이 값과 같은 리터럴은 "토큰 함수로 바꿀 후보"로 따로 알린다.
const TOKEN_VALUES: &[f32] = &[1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 14.0, 16.0, 22.0, 24.0, 28.0, 30.0, 32.0, 240.0];

/// (파일, `px(숫자)` 리터럴 상한). 2026-10-25 묶음 A 이후 값. 묶음 B·C·D 가 줄이면 여기도 낮춘다.
const BASELINE: &[(&str, usize)] = &[
    // 2026-10-26 라이선스 문서 탭·정보 대화상자: help/licenses.rs 7 → 0(파일 옮김, 새 파일 0), workbench.rs 11 → 8(정보 대화상자를 about.rs 로, 0).
    // 2026-10-26 탭 줄 규격 통일: doc_tabs.rs 12 → 0(줄 뺌). 합계 384(대화상자 포함. docs/32 의 304 는 대화상자를 뺀 수). 생성: LAYOUT_POLICY_PRINT=1
    // 차트 그림의 선 굵기·모서리(선택 테두리·강조 상자·범위 상자 등 그리기 기하). UI 배치 치수가 아니라 토큰 대상이 아님(2026-10-28 13 → 19)
    ("crates/ui/grid/src/view.rs", 1),
    ("crates/ui/shell/src/lib.rs", 4),
    ("crates/ui/shell/src/dialog_kit.rs", 2), // 2026-11-07 푸터 점선 굵기 0.5·양식 아래 여백 4
    ("crates/ui/shell/src/doc_tabs.rs", 6), // 2026-11-07 탭 굴리기(±0.5·80)·변경 점 7px
    ("crates/ui/shell/src/help_window.rs", 4), // 2026-11-13 공용 도움말 창: 창 처음 크기 1040×780·최소 520×360(창 크기는 토큰 대상이 아님)
    ("crates/ui/shell/src/workbench.rs", 4), // 2026-11-07 명령 팔레트를 palette/view.rs 로(토큰, 0)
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
            if name == "target" || name.starts_with("target-") || name.starts_with('.') || name == "tests" || name == "ui_tests" {
                continue;
            }
            rust_files(&p, out);
        } else if name.ends_with(".rs") && name != "tests.rs" && name != "ui_tests.rs" {
            out.push(p);
        }
    }
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// 한 줄의 `px(숫자)` 리터럴 값들(주석 뒤는 뺀다).
fn px_literals(line: &str) -> Vec<f32> {
    let code = line.split("//").next().unwrap_or("");
    let mut out = Vec::new();
    for (at, _) in code.match_indices("px(") {
        // `gpui::px(` 도 같다. `rem_px(` 같은 다른 이름은 뺀다.
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let rest = &code[at + 3..];
        let Some(end) = rest.find(')') else { continue };
        let arg = rest[..end].trim().trim_end_matches("_f32").trim_end_matches('.');
        if let Ok(v) = arg.replace('_', "").parse::<f32>() {
            out.push(v);
        }
    }
    out
}

fn ui_sources(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("crates/ui")) {
        for e in entries.flatten() {
            if e.file_name() == "theme" {
                continue;
            }
            rust_files(&e.path().join("src"), &mut files);
        }
    }
    files.sort();
    files
}

#[test]
fn px_리터럴은_늘지_않는다() {
    let root = repo_root();
    let files = ui_sources(&root);
    assert!(files.len() > 100, "소스를 못 찾았다: {}", files.len());
    let mut counts: BTreeMap<String, (usize, Vec<String>)> = BTreeMap::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        let r = rel(&root, f);
        for (i, line) in text.lines().enumerate() {
            for v in px_literals(line) {
                let e = counts.entry(r.clone()).or_default();
                e.0 += 1;
                let hint = if TOKEN_VALUES.contains(&v) { " (토큰 값 — layout 함수 후보)" } else { "" };
                e.1.push(format!("{r}:{}: px({v}){hint}  {}", i + 1, line.trim()));
            }
        }
    }
    let total: usize = counts.values().map(|c| c.0).sum();
    if std::env::var_os("LAYOUT_POLICY_PRINT").is_some() {
        println!("// 합계 {total}");
        for (f, (n, _)) in &counts {
            println!("    (\"{f}\", {n}),");
        }
    }
    let baseline: BTreeMap<&str, usize> = BASELINE.iter().copied().collect();
    let mut errors = Vec::new();
    let mut lowered = Vec::new();
    for (f, (n, lines)) in &counts {
        match baseline.get(f.as_str()) {
            Some(&cap) if *n > cap => {
                errors.push(format!("{f}: px 리터럴 {n}개 > 상한 {cap}\n{}", lines.join("\n")));
            }
            Some(&cap) if *n < cap => lowered.push(format!("{f}: {n} < {cap}")),
            Some(_) => {}
            None => errors.push(format!("{f}: 표에 없는 파일의 px 리터럴 {n}개 — layout 함수를 쓴다\n{}", lines.join("\n"))),
        }
    }
    for f in baseline.keys() {
        if !counts.contains_key(*f) && !root.join(f).exists() {
            errors.push(format!("{f}: 표에 있으나 파일이 없다(표에서 지운다)"));
        }
    }
    if !lowered.is_empty() {
        eprintln!("px 리터럴이 줄었다 — BASELINE 의 수를 낮춘다:\n{}", lowered.join("\n"));
    }
    let cap_total: usize = BASELINE.iter().map(|(_, n)| n).sum();
    assert!(errors.is_empty(), "배치 리터럴 정책 위반(docs/32-ux-audit-visual.md 8절):\n{}", errors.join("\n\n"));
    assert!(total <= cap_total, "합계 {total} > 상한 합계 {cap_total}");
}

#[test]
fn 리터럴_검출기() {
    assert_eq!(px_literals(".h(px(26.)).w(px(240.))"), vec![26.0, 240.0]);
    assert_eq!(px_literals("gpui::px(1.0)"), vec![1.0]);
    assert_eq!(px_literals(".left(px(-(HIT - 1.0) / 2.0))"), Vec::<f32>::new(), "식은 세지 않는다");
    assert_eq!(px_literals(".h(px(h))"), Vec::<f32>::new());
    assert_eq!(px_literals("// .h(px(26.))"), Vec::<f32>::new());
    assert_eq!(px_literals("rem_px(3.)"), Vec::<f32>::new());
}

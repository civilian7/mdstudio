//! 글꼴 정책 재발 방지 시험(2026-10-21, docs/24 '글꼴 정책').
//!
//! 정책: 글자 크기는 역할로만 고른다 — UI(`text_ui()` / `lumi_theme::ui_font_size`, 13px),
//! 작은 글씨(`text_small()` / `small_font_size`, 12px), 고정폭(테마 `mono_font_size`, 13px),
//! 큰 제목(`heading_font_size`, 18px, 시작 화면·정보 대화상자만), 아주 작은 글씨(`text_tiny()` / `tiny_font_size`, 10px,
//! **허용 위치만**: 메뉴 단축키 키캡·탐색기 꼬리표(PK·FK)·탐색기 오른쪽 열 타입 — 2026-10-25 정책 인정).
//! `text_size(변수)`는 변수 이름이 역할 이름(`ui`, `small`, `mono`, `mono_size`, `lumi_theme::*_font_size(cx)`)일 때만
//! 통과한다(2026-10-25 보강: 전에는 변수로 넘긴 10px 이 시험을 빠져나갔다). 글꼴 이름은 테마의 `font_family`(맑은 고딕)와
//! `mono_font_family`(D2Coding)만 쓴다. 강조 굵기는 `SEMIBOLD` 하나다(맑은 고딕은 Regular/Bold 뿐이라 600·700이 같게 보인다).
//!
//! 이 시험은 `apps/`·`crates/` 소스와 포크에서 고친 파일을 훑어 금지 패턴이 나오면 실패한다.
//! 예외는 아래 `ALLOWED`에 (파일, 줄 조각, 이유)로 적는다. 예외가 더는 안 나오면 그것도 실패한다(목록을 낡게 두지 않는다).

use std::path::{Path, PathBuf};

/// rem 기반 고정 크기 메서드: rem = UI/0.875 라서 `text_xs` 11.1px, `text_base` 14.9px 처럼 정책과 어긋난다.
const FORBIDDEN_METHODS: &[&str] = &[
    ".text_xs()",
    ".text_sm()",
    ".text_base()",
    ".text_lg()",
    ".text_xl()",
    ".text_2xl()",
    ".text_3xl()",
];

/// `text_size(..)`에 그대로 넘겨도 되는 역할 이름(변수·함수).
const ROLE_SIZE_ARGS: &[&str] = &[
    "ui",
    "small",
    "mono",
    "mono_size",
    "lumi_theme::ui_font_size(cx)",
    "lumi_theme::small_font_size(cx)",
    "lumi_theme::mono_font_size(cx)",
    "lumi_theme::heading_font_size(cx)",
    "theme.mono_font_size",
];

/// (파일 경로 끝, 그 줄에 들어 있는 조각, 이유)
const ALLOWED: &[(&str, &str, &str)] = &[
    (
        "crates/ui/shell/src/workbench.rs",
        ".text_tiny().line_height(gpui_kit::relative(1.)).child(\"가\")",
        "아주 작은 글씨(10px) 허용 위치: 제목 표시줄 언어 단추의 「가A」 그림 글자(아이콘 대신, 16px 칸에 가·A 를 좌상·우하로) — 2026-11-14 사용자",
    ),
    (
        "crates/ui/shell/src/workbench.rs",
        ".text_tiny().line_height(gpui_kit::relative(1.)).child(\"A\")",
        "위와 같은 언어 단추 그림 글자의 「A」",
    ),
    (
        "crates/ui/terminal-view/src/panel.rs",
        "FontWeight::BOLD",
        "터미널 화면: 셸이 보낸 굵은 글(ANSI SGR 1)을 굵게 그린다 — UI 강조가 아니라 터미널 내용 표현",
    ),
    (
        "crates/ui/grid/src/view.rs",
        ".text_size(font_size)",
        "결과 그리드 셀: font_size = 테마 mono_font_size(고정폭 13px)",
    ),
    (
        "apps/md-studio/src/tab.rs",
        ".line_height(relative(spacing))",
        "편집기 줄 간격: 사용자 설정 `[editor] line_spacing`(설정 대화상자 값) — 역할 크기가 아니라 사용자가 정하는 값",
    ),
    (
        "apps/md-studio/src/preview_ext.rs",
        ".text_size(size)",
        "미리보기 각주 번호 위 첨자: 미리보기 본문 글자 크기(context.font_size) × 0.9 — 문서 내용",
    ),
    (
        "apps/md-studio/src/live_preview.rs",
        ".text_size(px(h * 0.5))",
        "실시간 미리보기의 위첨자·아래첨자: 편집기 줄 높이(h)의 절반 크기로 줄 위·아래에 붙인다 — 문서 내용(줄 높이를 따라가야 한다)",
    ),
    (
        "apps/md-studio/src/live_preview.rs",
        ".line_height(px(h * 0.62))",
        "실시간 미리보기의 위첨자·아래첨자: 작은 글이 줄 칸 안에 들게 줄 높이에 맞춘 행간 — 문서 내용",
    ),
    (
        "apps/md-studio/src/live_blocks.rs",
        "text_size(ctx.text_size",
        "실시간 미리보기 소스 안 위젯(표·코드 머리·그림 상태 글): 편집기 줄 글자 크기(포크 `BlockContext.text_size`)와 그 비율 — 문서 내용",
    ),
    (
        "apps/md-studio/src/preview_syntax.rs",
        ".text_size(doc_px).line_height(doc_lh)",
        "미리보기 확장 문법(첨자·태그·블록 참조, docs/80): 미리보기 본문 글자 크기 × 원본 CSS 비율, 첨자는 기준선 계산에 행간이 필요 — 문서 내용",
    ),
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
            if name == "target" || name.starts_with("target-") || name == "node_modules" || name.starts_with('.') {
                continue;
            }
            rust_files(&p, out);
        } else if name.ends_with(".rs") {
            out.push(p);
        }
    }
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

/// `(` 다음 글에서 짝이 맞는 `)` 앞까지(호출 인자). 줄 안에서 안 닫히면 줄 끝까지.
fn call_argument(rest: &str) -> &str {
    let mut depth = 0usize;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return &rest[..i],
            ')' => depth -= 1,
            _ => {}
        }
    }
    rest
}

/// 한 줄이 정책 위반인가. 위반이면 이유.
fn violation(line: &str) -> Option<&'static str> {
    let code = line.split("//").next().unwrap_or("");
    if FORBIDDEN_METHODS.iter().any(|m| code.contains(m)) {
        return Some("rem 고정 크기 메서드 — text_ui()/text_small()/테마 크기를 쓴다");
    }
    if code.contains(".text_tiny()") || code.contains("tiny_font_size(") || code.contains("TINY_RATIO") {
        return Some("아주 작은 글씨(10px) — 허용 위치(메뉴 키캡·탐색기 꼬리표·열 타입)만 쓴다");
    }
    for (at, _) in code.match_indices("text_size(") {
        // `check_text_size(..)`처럼 이름 끝이 같은 다른 함수(글 길이 한도 검사 등)는 글자 크기 호출이 아니다
        if code[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let arg = call_argument(&code[at + "text_size(".len()..]);
        if arg.contains("px(") || arg.contains('*') || arg.contains(" - ") || arg.contains(" + ") || arg.contains("rems(") {
            return Some("글자 크기 리터럴·계산 — lumi_theme 크기 함수를 쓴다");
        }
        let arg = arg.trim();
        if arg.contains("tiny") {
            return Some("아주 작은 글씨(10px) — 허용 위치(메뉴 키캡·탐색기 꼬리표·열 타입)만 쓴다");
        }
        // 여러 줄에 걸친 호출(줄 안에서 인자가 비었음)은 이 줄로 판단하지 않는다
        if !arg.is_empty() && !ROLE_SIZE_ARGS.contains(&arg) {
            return Some("변수로 넘긴 글자 크기 — 역할 이름(ui/small/mono/lumi_theme::*_font_size)이 아니다");
        }
    }
    if code.contains("font_family(\"") || code.contains("font_family: \"") {
        return Some("글꼴 이름 리터럴 — 테마 font_family / mono_font_family 를 쓴다");
    }
    if code.contains("FontWeight::BOLD")
        || code.contains("FontWeight::MEDIUM")
        || code.contains("FontWeight::EXTRA_BOLD")
        || code.contains(".font_bold()")
        || code.contains(".font_medium()")
    {
        return Some("굵기 — UI 강조는 FontWeight::SEMIBOLD 하나");
    }
    // 값을 읽는 `line_height()`(인자 없음)는 행간 지정이 아니다
    if code.match_indices(".line_height(").any(|(at, _)| !code[at + ".line_height(".len()..].trim_start().starts_with(')')) {
        return Some("행간 직접 지정 — 기본(GPUI 1.618·컨트롤 1.25)을 따른다");
    }
    None
}

#[test]
fn 앱_코드는_글꼴_정책을_따른다() {
    let root = repo_root();
    let mut files = Vec::new();
    rust_files(&root.join("apps"), &mut files);
    rust_files(&root.join("crates"), &mut files);
    assert!(files.len() > 100, "소스를 못 찾았다: {}", files.len());

    let this = rel(&root, Path::new(file!()).canonicalize().as_deref().unwrap_or(Path::new(file!())));
    let mut used = vec![false; ALLOWED.len()];
    let mut errors = Vec::new();
    for f in &files {
        let r = rel(&root, f);
        if r.ends_with("crates/ui/theme/tests/font_policy.rs") || r == this {
            continue;
        }
        let text = std::fs::read_to_string(f).unwrap_or_default();
        // 테마 크레이트는 크기 함수(tiny_font_size 등)를 정의하는 곳이다
        let defines_sizes = r.starts_with("crates/ui/theme/src/");
        for (i, line) in text.lines().enumerate() {
            let Some(why) = violation(line) else { continue };
            if defines_sizes && why.starts_with("아주 작은 글씨") {
                continue;
            }
            if let Some(k) = ALLOWED.iter().position(|(file, frag, _)| r.ends_with(file) && line.contains(frag)) {
                used[k] = true;
                continue;
            }
            errors.push(format!("{r}:{}: {why}\n    {}", i + 1, line.trim()));
        }
    }
    let stale: Vec<_> = ALLOWED.iter().zip(&used).filter(|(_, u)| !**u).map(|((f, s, _), _)| format!("{f}: {s}")).collect();
    assert!(errors.is_empty(), "글꼴 정책 위반 {}곳(docs/24 '글꼴 정책'):\n{}", errors.len(), errors.join("\n"));
    assert!(stale.is_empty(), "더는 쓰이지 않는 예외(ALLOWED에서 지운다):\n{}", stale.join("\n"));
}

#[test]
fn 검사기가_옛_패턴을_잡는다() {
    for bad in [
        "div().text_xs().child(x)",
        "div().text_sm()",
        ".text_xl().font_weight(FontWeight::SEMIBOLD)",
        ".text_size(px(10.))",
        ".text_size(ui * 0.9)",
        ".text_size(explorer_font_size(cx) - px(1.))",
        ".font_family(\"Consolas\")",
        ".font_weight(FontWeight::BOLD)",
        ".line_height(px(18.))",
        ".line_height(relative(1.5))",
        // 2026-10-25 보강: 변수로 넘긴 크기·아주 작은 글씨
        ".text_size(tiny)",
        ".text_size(label_size)",
        "div().text_tiny()",
        ".text_size(lumi_theme::tiny_font_size(cx))",
    ] {
        assert!(violation(bad).is_some(), "{bad}");
    }
    for good in [
        "div().text_small().child(x)",
        ".text_size(small).max_h(px(90.))",
        ".text_size(lumi_theme::heading_font_size(cx))",
        ".text_size(ui)",
        ".text_size(mono_size)",
        ".text_size(lumi_theme::small_font_size(cx))",
        ".font_family(theme.mono_font_family.clone())",
        ".font_weight(FontWeight::SEMIBOLD)",
        "e.read(cx).line_height().unwrap_or(px(20.))",
        "// .text_xs() 는 주석",
    ] {
        assert!(violation(good).is_none(), "{good}");
    }
}

/// 포크에서 고친 위젯이 다시 `text_xs`/`text_base`로 돌아가지 않았는지(업스트림 병합 뒤 확인용).
#[test]
fn 포크_위젯의_보조_글자는_작은_글씨다() {
    let base = repo_root().join("forks/gpui-component/crates/component/src");
    for f in [
        "tooltip.rs",
        "kbd.rs",
        "menu/lumi_menu.rs",
        "lumi_keycap.rs",
        "menu/menu_item.rs",
        "list/list_item.rs",
        "dialog/title.rs",
        "sizing.rs",
        "tab/tab.rs",
        "status_bar.rs",
        "form/field.rs",
        "input/popovers/completion_menu.rs",
        "input/popovers/code_action_menu.rs",
        "input/popovers/hover_popover.rs",
        "input/popovers/diagnostic_popover.rs",
        "input/popovers/diagnostic_card.rs",
        "input/popovers/mod.rs",
    ] {
        let text = std::fs::read_to_string(base.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        for m in [".text_xs()", ".text_base()", "text_size(px("] {
            assert!(!text.contains(m), "{f}: {m} — lumi_text.rs 의 text_small()/text_ui() 를 쓴다");
        }
    }
    // 아주 작은 글씨(text_tiny, 10px)는 단축키 키캡(lumi_keycap.rs: 메뉴·팔레트·툴팁 공용, 2026-10-29)만 쓴다
    // (정의 lumi_text.rs 제외).
    let mut tiny_users = Vec::new();
    let mut files = Vec::new();
    rust_files(&base, &mut files);
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        if text.lines().any(|l| l.split("//").next().unwrap_or("").contains(".text_tiny()")) {
            tiny_users.push(rel(&base, f));
        }
    }
    assert_eq!(tiny_users, vec!["lumi_keycap.rs".to_string()], "포크에서 text_tiny 는 단축키 키캡만(docs/24 '글꼴 정책')");
    let root = std::fs::read_to_string(base.join("root.rs")).unwrap();
    assert!(root.contains(".text_ui()"), "root.rs: 창 기본 글자 크기(text_ui)가 빠졌다 — 대화상자·알림·툴팁이 14.9px로 커진다");
}

//! 시험 체계(docs/92): 대응표 `apps/md-studio/tests/coverage.toml` 를 지킨다.
//!
//! - [`every_command_is_covered`]: 앱 명령 레지스트리의 모든 명령 ID 가 대응표 케이스(또는 이유를 적은 예외)에 걸려 있다.
//!   새 명령을 넣고 대응표를 고치지 않으면 여기서 실패한다. 케이스의 명령 패턴이 아무 명령에도 안 맞아도 실패(낡은 줄).
//! - [`coverage_table_is_consistent`]: 케이스 ID·영역·종류가 맞고, 적힌 시험 이름이 실제로 있고(소스에서 `fn 이름(`),
//!   시나리오의 `cases` 가 대응표에 있다.
//! - [`test_plan_doc_is_current`]: docs/92 의 표(표지 사이)가 대응표에서 만든 것과 같다.
//!   다시 쓰기: `MDSTUDIO_UPDATE_TEST_PLAN=1 cargo test -p md-studio ui_tests::coverage::test_plan_doc_is_current`
//! - `MDSTUDIO_QA_DIR` 이 있으면 `cases.json`(케이스·시험·시나리오·명령 대응)을 써서 `tools/test/mdstudio-qa.ps1` 이 보고서를 만든다.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::*;

#[derive(Deserialize, Serialize, Debug, Clone)]
pub(super) struct Area {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize, Serialize, Debug, Clone)]
pub(super) struct Case {
    pub id: String,
    pub what: String,
    pub kind: String,
    #[serde(default)]
    pub tests: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    /// 이 케이스를 머리 `cases` 에 적은 시나리오(파일 이름) — 읽은 뒤 채운다.
    #[serde(default, skip_deserializing)]
    pub scenarios: Vec<String>,
}

#[derive(Deserialize, Debug)]
pub(super) struct Table {
    pub area: Vec<Area>,
    pub case: Vec<Case>,
    #[serde(default)]
    pub exempt: BTreeMap<String, String>,
}

const KINDS: [&str; 3] = ["unit", "ui", "manual"];

fn app_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn doc_path() -> PathBuf {
    app_dir().join("../../docs/92-mdstudio-test-plan.md")
}

/// 대응표 + 시나리오 연결.
pub(super) fn load() -> Table {
    let path = app_dir().join("tests/coverage.toml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut t: Table = toml_edit::de::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for sc in super::scenario::load_all() {
        for c in &sc.cases {
            if let Some(case) = t.case.iter_mut().find(|k| &k.id == c) {
                case.scenarios.push(sc.name.clone());
            }
        }
    }
    t
}

impl Case {
    pub fn area(&self) -> &str {
        self.id.split('-').nth(1).unwrap_or("")
    }
    /// 자동 시험(단위·UI·시나리오)이 붙었는가.
    pub fn automated(&self) -> bool {
        !self.tests.is_empty() || !self.scenarios.is_empty()
    }
    /// 「자동」·「수동」·「미덮음」.
    pub fn status(&self) -> &'static str {
        if self.kind == "manual" {
            "수동"
        } else if self.automated() {
            "자동"
        } else {
            "미덮음"
        }
    }
}

/// 명령 패턴(끝 `*` = 접두어).
fn matches(pattern: &str, id: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => id.starts_with(prefix),
        None => pattern == id,
    }
}

// ───────────────────────────── 시험 이름 확인 ─────────────────────────────

/// 시험 이름이 가리키는 크레이트 폴더와 그 안의 경로.
fn split_ref(r: &str) -> (PathBuf, &str) {
    if let Some(rest) = r.strip_prefix("md-studio-") {
        let (krate, path) = rest.split_once("::").unwrap_or((rest, ""));
        (app_dir().join("modules").join(krate), path)
    } else if let Some(path) = r.strip_prefix("lumi-code-highlight::") {
        // 공용 크레이트로 옮긴 시험(docs/59 11절)
        (app_dir().join("../../crates/ui/code-highlight"), path)
    } else {
        (app_dir(), r)
    }
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// 크레이트 소스(`src`·`tests`) 글 — 크레이트마다 한 번 읽는다.
struct Sources(BTreeMap<PathBuf, Vec<(PathBuf, String)>>);

impl Sources {
    fn of(&mut self, root: &Path) -> &Vec<(PathBuf, String)> {
        self.0.entry(root.to_path_buf()).or_insert_with(|| {
            let mut files = Vec::new();
            rs_files(&root.join("src"), &mut files);
            rs_files(&root.join("tests"), &mut files);
            files.into_iter().map(|p| (p.clone(), std::fs::read_to_string(&p).unwrap_or_default())).collect()
        })
    }
}

/// 시험 이름이 실제로 있는가(없으면 이유).
fn check_ref(r: &str, src: &mut Sources) -> Result<(), String> {
    let (root, path) = split_ref(r);
    if !root.join("Cargo.toml").is_file() {
        return Err(format!("크레이트 폴더 없음: {}", root.display()));
    }
    if let Some(prefix) = path.strip_suffix("::*") {
        // 모듈 아래 모두: 그 모듈 파일이 있고 시험이 들어 있어야 한다
        let mut segs: Vec<&str> = prefix.split("::").filter(|s| !s.is_empty()).collect();
        if segs.last().is_some_and(|s| *s == "tests" || s.ends_with("_tests")) {
            segs.pop();
        }
        let rel = segs.join("/");
        let candidates = if segs.is_empty() {
            vec![root.join("src/lib.rs"), root.join("src/main.rs"), root.join("src/tests.rs")]
        } else {
            vec![root.join("src").join(format!("{rel}.rs")), root.join("src").join(&rel).join("mod.rs"), root.join("tests").join(format!("{rel}.rs"))]
        };
        let found: Vec<&PathBuf> = candidates.iter().filter(|p| p.is_file()).collect();
        if found.is_empty() {
            return Err(format!("모듈 파일 없음: {}", candidates[0].display()));
        }
        // 그 파일, 같은 이름 폴더(`foo/tests.rs`), 옆 파일(`foo_tests.rs` — `#[path]` 로 붙인 시험) 안에 시험 표지가 있어야 한다
        let has = src.of(&root).iter().any(|(p, body)| {
            let near = found.iter().any(|f| {
                let stem = f.with_extension("");
                *p == **f || p.starts_with(&stem) || p.file_stem().is_some_and(|s| s.to_string_lossy() == format!("{}_tests", stem.file_name().unwrap().to_string_lossy()))
            });
            near && (body.contains("#[test]") || body.contains("#[gpui::test]"))
        });
        return if has { Ok(()) } else { Err(format!("{} 에 시험이 없다", found[0].display())) };
    }
    let name = path.rsplit("::").next().unwrap_or(path);
    let needle = format!("fn {name}(");
    if src.of(&root).iter().any(|(_, body)| body.contains(&needle)) { Ok(()) } else { Err(format!("시험 함수 `{name}` 이(가) {} 에 없다", root.display())) }
}

// ───────────────────────────── 시험 ─────────────────────────────

/// 대응표 형식·시험 이름·시나리오 연결.
#[test]
fn coverage_table_is_consistent() {
    let t = load();
    let areas: BTreeSet<&str> = t.area.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(areas.len(), t.area.len(), "영역 ID 겹침");
    let mut bad = Vec::new();
    let mut seen = BTreeSet::new();
    let mut src = Sources(BTreeMap::new());
    for c in &t.case {
        if !seen.insert(c.id.clone()) {
            bad.push(format!("{}: 케이스 ID 겹침", c.id));
        }
        let parts: Vec<&str> = c.id.split('-').collect();
        if parts.len() != 3 || parts[0] != "MD" || parts[2].len() != 3 || !parts[2].chars().all(|ch| ch.is_ascii_digit()) {
            bad.push(format!("{}: ID 꼴은 MD-<영역>-NNN", c.id));
        }
        if !areas.contains(c.area()) {
            bad.push(format!("{}: 없는 영역 {}", c.id, c.area()));
        }
        if !KINDS.contains(&c.kind.as_str()) {
            bad.push(format!("{}: kind 는 unit|ui|manual — {}", c.id, c.kind));
        }
        if c.kind == "manual" && !c.tests.is_empty() {
            bad.push(format!("{}: 수동 케이스에 자동 시험을 적었다(종류를 ui/unit 로)", c.id));
        }
        for r in &c.tests {
            if let Err(e) = check_ref(r, &mut src) {
                bad.push(format!("{}: {r} — {e}", c.id));
            }
        }
    }
    for sc in super::scenario::load_all() {
        for id in &sc.cases {
            if !seen.contains(id) {
                bad.push(format!("시나리오 {}: 대응표에 없는 케이스 {id}", sc.name));
            }
        }
    }
    assert!(bad.is_empty(), "대응표(tests/coverage.toml) 문제 {}건:\n{}", bad.len(), bad.join("\n"));
}

/// 실행 판(패키지 밖 zip / 패키지 스토어 — `package::desktop_integration`, 2026-11-22 Cargo 기능에서 바뀜)에 따라 등록되는 명령
/// (명령, 지금 판에서 있나). 대응표에는 늘 적어 두고, 없는 판에서는 낡은 줄로 보지 않는다.
/// - `help.check_update`: zip 판만(스토어 판은 스토어가 업데이트, docs/93 M11)
/// - `help.store_update`: 스토어 판만(zip 판은 위 명령)
/// - `tools.file_assoc`: Windows zip 판만(스토어 판은 끔 — 파일 연결은 MSIX 매니페스트 몫, docs/94 4.1절. 다른 OS 는 기능이 없다)
/// - `file.export_hwpx`: 숨긴 동안 등록하지 않는다(`export::HANCOM_EXPORT` — 판과 관계없지만 같은 처리)
fn mode_only_commands() -> [(&'static str, bool); 4] {
    let zip = crate::package::desktop_integration();
    [
        ("help.check_update", crate::package::updater_enabled()),
        ("help.store_update", !crate::package::updater_enabled()),
        ("tools.file_assoc", zip && cfg!(windows)),
        ("file.export_hwpx", crate::export::HANCOM_EXPORT),
    ]
}

/// 명령 단위 덮임: 레지스트리의 모든 명령이 케이스(또는 예외)에 걸린다. 새 명령을 넣으면 대응표도 고친다. 스토어 판.
#[gpui::test]
fn every_command_is_covered(cx: &mut TestAppContext) {
    check_every_command_is_covered(cx, false);
}

/// 같은 검사, zip 판(판마다 다른 명령이 있다 — [`mode_only_commands`]).
#[gpui::test]
fn every_command_is_covered_in_zip_build(cx: &mut TestAppContext) {
    check_every_command_is_covered(cx, true);
}

fn check_every_command_is_covered(cx: &mut TestAppContext, zip: bool) {
    let _mode = crate::package::set_desktop_integration_for_test(zip);
    let _h = start(cx);
    let ids: Vec<String> = cx.read(|cx| lumi_shell::ActionRegistry::global(cx).specs().iter().map(|s| s.id().to_string()).collect());
    let t = load();
    let mut missing = Vec::new();
    for id in &ids {
        let in_case = t.case.iter().any(|c| c.commands.iter().any(|p| matches(p, id)));
        let exempt = t.exempt.keys().any(|p| matches(p, id));
        if !in_case && !exempt {
            missing.push(id.clone());
        }
    }
    let mut stale = Vec::new();
    for c in &t.case {
        for p in &c.commands {
            // 한쪽 판에만 있는 명령: 없는 판에서는 낡은 줄이 아니다
            if mode_only_commands().iter().any(|(cmd, on)| cmd == p && !on) {
                continue;
            }
            if !ids.iter().any(|id| matches(p, id)) {
                stale.push(format!("{}: {p}", c.id));
            }
        }
    }
    for p in t.exempt.keys() {
        if !ids.iter().any(|id| matches(p, id)) {
            stale.push(format!("[exempt] {p}"));
        }
    }
    if !zip {
        export_for_qa(&t, &ids);
    }
    assert!(
        missing.is_empty(),
        "대응표(tests/coverage.toml)에 걸리지 않은 명령 {}개 — 케이스 commands 에 넣거나 [exempt] 에 이유와 함께 적는다:\n{}",
        missing.len(),
        missing.join("\n")
    );
    assert!(stale.is_empty(), "어느 명령에도 맞지 않는 대응표 줄(명령 ID 가 바뀌었나?):\n{}", stale.join("\n"));
}

/// QA 보고서용 자료(`MDSTUDIO_QA_DIR/cases.json`).
fn export_for_qa(t: &Table, ids: &[String]) {
    let Ok(dir) = std::env::var("MDSTUDIO_QA_DIR") else { return };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let commands: Vec<serde_json::Value> = ids
        .iter()
        .map(|id| {
            let cases: Vec<&str> = t.case.iter().filter(|c| c.commands.iter().any(|p| matches(p, id))).map(|c| c.id.as_str()).collect();
            let exempt = t.exempt.iter().find(|(p, _)| matches(p, id)).map(|(_, why)| why.clone());
            serde_json::json!({ "id": id, "cases": cases, "exempt": exempt })
        })
        .collect();
    let v = serde_json::json!({ "areas": t.area, "cases": t.case, "commands": commands });
    std::fs::write(dir.join("cases.json"), serde_json::to_string_pretty(&v).unwrap()).unwrap();
}

// ───────────────────────────── docs/92 표 ─────────────────────────────

const BEGIN: &str = "<!-- BEGIN:coverage (tests/coverage.toml 에서 만든다 — 손으로 고치지 말 것) -->";
const END: &str = "<!-- END:coverage -->";

fn kind_name(k: &str) -> &'static str {
    match k {
        "unit" => "단위",
        "ui" => "UI",
        _ => "눈",
    }
}

fn esc(s: &str) -> String {
    s.replace('|', "\\|")
}

/// 대응표 → Markdown(요약·영역별 표·수동 점검표·미덮음 목록).
pub(super) fn render(t: &Table) -> String {
    let mut out = String::new();
    let total = t.case.len();
    let auto = t.case.iter().filter(|c| c.status() == "자동").count();
    let manual = t.case.iter().filter(|c| c.status() == "수동").count();
    let none = t.case.iter().filter(|c| c.status() == "미덮음").count();
    let scenarios: BTreeSet<&str> = t.case.iter().flat_map(|c| c.scenarios.iter().map(String::as_str)).collect();
    let pct = |n: usize| if total == 0 { 0.0 } else { n as f64 * 100.0 / total as f64 };
    out.push_str(&format!(
        "영역 {}개 · 케이스 {total}개 — 자동 {auto}({:.0}%) · 수동 {manual}({:.0}%) · 미덮음 {none}({:.0}%) · 시나리오 {}개\n\n",
        t.area.len(),
        pct(auto),
        pct(manual),
        pct(none),
        scenarios.len()
    ));
    out.push_str("| 영역 | 이름 | 케이스 | 자동 | 수동 | 미덮음 |\n|---|---|--:|--:|--:|--:|\n");
    for a in &t.area {
        let cs: Vec<&Case> = t.case.iter().filter(|c| c.area() == a.id).collect();
        let n = |s: &str| cs.iter().filter(|c| c.status() == s).count();
        out.push_str(&format!("| {} | {} | {} | {} | {} | {} |\n", a.id, esc(&a.name), cs.len(), n("자동"), n("수동"), n("미덮음")));
    }
    out.push('\n');
    for a in &t.area {
        out.push_str(&format!("### {} — {}\n\n", a.id, a.name));
        out.push_str("| ID | 확인하는 것 | 종류 | 덮는 시험 | 명령 |\n|---|---|---|---|---|\n");
        for c in t.case.iter().filter(|c| c.area() == a.id) {
            let mut tests: Vec<String> = c.tests.iter().map(|r| format!("`{}`", r.strip_prefix("ui_tests::").unwrap_or(r))).collect();
            tests.extend(c.scenarios.iter().map(|s| format!("시나리오 `{s}`")));
            let tests = match c.status() {
                "수동" => "수동 점검".to_string(),
                "미덮음" => "**미덮음**".to_string(),
                _ => tests.join("<br>"),
            };
            let cmds = c.commands.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(" ");
            out.push_str(&format!("| {} | {} | {} | {} | {} |\n", c.id, esc(&c.what), kind_name(&c.kind), tests, cmds));
        }
        out.push('\n');
    }
    out.push_str("### 수동 점검표(사람이 눈으로)\n\n");
    for c in t.case.iter().filter(|c| c.status() == "수동") {
        out.push_str(&format!("- [ ] **{}** {}\n", c.id, c.what));
    }
    out.push_str("\n### 미덮음(자동 시험을 붙일 차례)\n\n");
    let mut any = false;
    for c in t.case.iter().filter(|c| c.status() == "미덮음") {
        any = true;
        let cmds = if c.commands.is_empty() { String::new() } else { format!(" — {}", c.commands.iter().map(|p| format!("`{p}`")).collect::<Vec<_>>().join(" ")) };
        out.push_str(&format!("- **{}** {}{cmds}\n", c.id, c.what));
    }
    if !any {
        out.push_str("- 없음\n");
    }
    out.push_str("\n### 예외(케이스 없이 둔 명령)\n\n");
    for (p, why) in &t.exempt {
        out.push_str(&format!("- `{p}` — {why}\n"));
    }
    out
}

/// docs/92 의 표지 사이가 대응표와 같다(다르면 `MDSTUDIO_UPDATE_TEST_PLAN=1` 로 다시 쓴다).
#[test]
fn test_plan_doc_is_current() {
    let t = load();
    let body = render(&t);
    let path = doc_path();
    let doc = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())).replace("\r\n", "\n");
    let (Some(a), Some(b)) = (doc.find(BEGIN), doc.find(END)) else { panic!("{} 에 표지 {BEGIN} … {END} 가 없다", path.display()) };
    let current = &doc[a + BEGIN.len()..b];
    let want = format!("\n{body}");
    if current == want {
        return;
    }
    if std::env::var_os("MDSTUDIO_UPDATE_TEST_PLAN").is_some() {
        let next = format!("{}{BEGIN}{want}{}", &doc[..a], &doc[b..]);
        std::fs::write(&path, next).unwrap();
        return;
    }
    panic!("docs/92 의 대응표가 tests/coverage.toml 과 다르다 — `MDSTUDIO_UPDATE_TEST_PLAN=1 cargo test -p md-studio ui_tests::coverage::test_plan_doc_is_current` 로 다시 쓴다");
}

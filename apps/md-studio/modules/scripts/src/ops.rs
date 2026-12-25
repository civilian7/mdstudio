//! 원본 `PluginOps`의 나머지 기능: 문서 열기·저장 요청, 린트 목록, 자동 교정, 목차, 제목 번호.
//! 규칙은 이미 옮겨 둔 `md-studio-editing`(자동 교정·목차·번호)을 그대로 부른다 — 같은 규칙을 두 벌 두지 않는다.

use std::path::Path;

use md_studio_editing::autofix;
use md_studio_editing::edits::{apply, edits_from_lines};
use md_studio_editing::numbering::{NumberStyle, number_headings};
use serde_json::{Value, json};

use crate::host::{DocOrigin, DocSnapshot, SaveRequest, Session};

/// 확장이 열고 저장할 수 있는 문서 파일 확장자(원본 `RequireDocumentPath`). 원본에 있던 `json`·`xml` 은 뺐다(2026-11-15 보안 점검
/// H3 — 남의 프로그램 설정 파일을 읽고 고치는 길이 된다).
pub const DOC_EXTS: [&str; 5] = ["md", "markdown", "mdown", "mkd", "txt"];

/// 확장이 다룰 수 있는 경로인가: 문서 확장자 + 이 PC 로컬 절대 경로(UNC·장치 경로 거절 — 여는 것만으로 SMB 접속이
/// 일어나 NTLM 해시가 나간다, 원본 감사 M1). 연결한 네트워크 드라이브(Z: 등)는 판별하지 않는다(보고).
pub fn check_document_path(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    let ext_ok = p.extension().and_then(|e| e.to_str()).is_some_and(|e| DOC_EXTS.iter().any(|x| x.eq_ignore_ascii_case(e)));
    if !ext_ok {
        return Err(format!("SC_E_INVALID: '{path}' is not a document file (.md, .markdown, .mdown, .mkd, .txt)"));
    }
    let lower = path.replace('/', "\\");
    if lower.starts_with("\\\\") || lower.starts_with("\\??\\") {
        return Err(format!("SC_E_INVALID: '{path}' is a network or device path — only local files are allowed"));
    }
    if !p.is_absolute() {
        return Err(format!("SC_E_INVALID: '{path}' must be an absolute path"));
    }
    if has_stream_colon(path) {
        return Err(format!("SC_E_INVALID: '{path}' names an alternate data stream (':' outside the drive letter)"));
    }
    Ok(())
}

/// Windows: 드라이브 문자 뒤(`C:`)가 아닌 `:` 가 있는가 — `C:\work\a.txt:x.md` 는 `a.txt` 의 대체 데이터 스트림(ADS)에 쓴다
/// (확장자 검사는 `x.md` 를 보고 통과한다). Windows 파일 이름에는 `:` 가 올 수 없으니 정상 경로는 걸리지 않는다. 다른 OS 에서는
/// `:` 가 보통 글자라 거절하지 않는다.
pub(crate) fn has_stream_colon(path: &str) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let b = path.as_bytes();
    let rest = if b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' { &path[2..] } else { path };
    rest.contains(':')
}

/// 막힌 폴더·파일 안인가(대소문자 무시). 묻는 경로는 실제 경로로 바꿔 견주고, 없는 파일은 부모 폴더의 실제 경로로 본다.
fn blocked_by(s: &Session, path: &Path) -> bool {
    if s.blocked.is_empty() {
        return false;
    }
    let real = std::fs::canonicalize(path).ok().or_else(|| {
        let parent = std::fs::canonicalize(path.parent()?).ok()?;
        Some(parent.join(path.file_name()?))
    });
    let Some(real) = real else { return false };
    // 막힌 경로는 앱이 실제 경로로 바꿔 넘긴다 — 여기서는 견주기만(Windows 는 대소문자 무시, 그 밖은 경로 성분 — `workspace::under`)
    s.blocked.iter().any(|b| crate::workspace::under(&real, b))
}

fn refuse_blocked(s: &Session, path: &str) -> Result<(), String> {
    if blocked_by(s, Path::new(path)) {
        return Err(format!("SC_E_DENIED: '{path}' is in a protected folder (app or program settings) — a script cannot open or save there"));
    }
    Ok(())
}

/// `document.open {path}` → 파일을 읽어 사본에 더한다(끝나면 앱이 탭으로 연다). 이미 열린 파일이면 그 번호.
/// 열려 있지 않은 파일은 [`Session::roots`](작업 폴더, 하위 전체) 안이나 작업 폴더 밖 열린 문서 폴더 범위(그 폴더의 파일 + 문서가
/// 가리키는 경로, [`Session::doc_scopes`]) 안만 연다. `document.save {path}` 의 다른 이름도 같다.
pub fn document_open(s: &mut Session, args: &Value) -> Result<Value, String> {
    let path = args.get("path").and_then(Value::as_str).ok_or("document.open: 'path' is required")?;
    check_document_path(path)?;
    refuse_blocked(s, path)?;
    let full = std::fs::canonicalize(path).map_err(|e| format!("SC_E_NOT_FOUND: '{path}': {e}"))?;
    if let Some(d) = s.docs.iter().find(|d| d.path.as_deref().is_some_and(|q| same_file(Path::new(q), &full))) {
        return Ok(json!({ "doc": d.id }));
    }
    // 열려 있지 않은 파일은 작업 폴더·열린 문서 폴더 안만(`workspace.*` 와 같은 검사 — 2026-11-15 보안 점검 H3)
    s.reachable(path)?;
    let text = read_document_text(&full).map_err(|e| e.replace("{path}", path))?;
    let title = Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let id = s.add_doc(title, Some(path.to_string()), text, DocOrigin::Opened(path.to_string()));
    Ok(json!({ "doc": id }))
}

/// 확장이 한 번에 읽을 수 있는 파일 크기.
pub const MAX_OPEN_BYTES: u64 = 32 * 1024 * 1024;

/// `document.open` 이 파일을 읽는 방식 그대로의 글(UTF-8 로 읽고 BOM 을 떼고 줄 끝을 LF 로). 크기는 **읽기 전에** 본다.
/// 앱이 실행 뒤 「플러그인이 이 문서를 고쳤나」를 가릴 때도 이것으로 견준다(`scripts_ui::apply_outcome`).
/// 오류 글의 `{path}` 는 부르는 쪽이 채운다.
pub fn read_document_text(full: &Path) -> Result<String, String> {
    let size = std::fs::metadata(full).map_err(|e| format!("SC_E_NOT_FOUND: '{{path}}': {e}"))?.len();
    if size > MAX_OPEN_BYTES {
        return Err("SC_E_INVALID: '{path}' is larger than 32 MB".into());
    }
    let bytes = std::fs::read(full).map_err(|e| format!("SC_E_NOT_FOUND: '{{path}}': {e}"))?;
    Ok(String::from_utf8_lossy(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes)).replace("\r\n", "\n"))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x.to_string_lossy().eq_ignore_ascii_case(&y.to_string_lossy()),
        _ => false,
    }
}

/// `document.save {doc?, path?}` → 저장 요청을 기록한다. 다른 이름이면 문서 파일·로컬만, 이미 있는 **남의** 파일은 덮지 않는다.
pub fn document_save(s: &mut Session, args: &Value) -> Result<Value, String> {
    let want = args.get("doc").and_then(Value::as_i64).or(s.active).ok_or("no active document")?;
    let d = s.docs.iter().find(|d| d.id == want).ok_or_else(|| format!("SC_E_NOT_FOUND: document {want} not found"))?;
    let path = args.get("path").and_then(Value::as_str).filter(|p| !p.trim().is_empty()).map(str::to_string);
    if let Some(p) = &path {
        check_document_path(p)?;
        refuse_blocked(s, p)?;
        let own = d.path.as_deref().is_some_and(|q| same_file(Path::new(q), Path::new(p)));
        if Path::new(p).exists() && !own {
            return Err(format!("SC_E_INVALID: '{p}' already exists — a script cannot overwrite another file"));
        }
        // 다른 이름은 작업 폴더·열린 문서 폴더 안만(H3)
        if !own {
            s.reachable(p)?;
        }
    } else if let Some(own) = &d.path {
        refuse_blocked(s, own)?;
    } else {
        return Err("SC_E_INVALID: the document has no file yet — give 'path'".into());
    }
    let shown = path.clone().or_else(|| d.path.clone()).unwrap_or_default();
    s.saves.push(SaveRequest { doc: want, path });
    Ok(json!({ "doc": want, "path": shown }))
}

/// 규칙 설명(영어 짧은 글, markdownlint 이름 그대로).
fn rule_message(rule: &str) -> &'static str {
    match rule {
        "MD009" => "Trailing spaces",
        "MD010" => "Hard tabs",
        "MD011" => "Reversed link syntax",
        "MD012" => "Multiple consecutive blank lines",
        "MD018" => "No space after hash on atx style heading",
        "MD019" => "Multiple spaces after hash on atx style heading",
        "MD023" => "Headings must start at the beginning of the line",
        "MD040" => "Fenced code blocks should have a language specified",
        "MD001" => "Heading levels should only increment by one level at a time",
        "MD022" => "Headings should be surrounded by blank lines",
        "MD024" => "Multiple headings with the same content",
        "MD025" => "Multiple top-level headings in the same document",
        "MD026" => "Trailing punctuation in heading",
        "MD034" => "Bare URL used",
        "MD042" => "No empty links",
        "MD045" => "Images should have alternate text",
        "MD047" => "Files should end with a single newline character",
        _ => "",
    }
}

fn lines_of(text: &str) -> Vec<&str> {
    md_studio_editing::split_lines(text)
}

/// `lumimd.lint.list` → `{problems:[{rule, message, line, column, end_line, end_column, fixable}]}`.
/// ★원본의 markdownlint 대신 여기 규칙: 기계가 고칠 수 있는 12규칙(`autofix::detect`, fixable) + 그 밖의 5규칙
/// (`md_studio_structure::lint::report`). 줄·칸은 1부터, 칸은 코드 포인트.
pub fn lint_list(text: &str) -> Value {
    let lines = lines_of(text);
    let row = |rule: &str, line: usize, fixable: bool| {
        let len = lines.get(line).map_or(0, |l| l.chars().count());
        json!({ "rule": rule, "message": rule_message(rule), "line": line + 1, "column": 1, "end_line": line + 1, "end_column": len + 1, "fixable": fixable })
    };
    let mut all: Vec<(usize, Value)> = autofix::detect(&lines).into_iter().map(|i| (i.line, row(i.rule, i.line, true))).collect();
    all.extend(md_studio_structure::lint::report(text).into_iter().map(|r| (r.line, row(r.rule, r.line, false))));
    all.sort_by_key(|(l, _)| *l);
    let problems: Vec<Value> = all.into_iter().map(|(_, v)| v).collect();
    json!({ "problems": problems, "count": problems.len() })
}

fn replace_text(d: &mut DocSnapshot, new_text: String) {
    if new_text != d.text {
        d.text = new_text;
        let end = d.selection.start.min(d.text.len());
        let mut e = end;
        while !d.text.is_char_boundary(e) {
            e -= 1;
        }
        d.selection = e..e;
    }
}

/// `lumimd.autofix.run` → `{fixed, uncertain, unfixable, total}`.
pub fn autofix_run(d: &mut DocSnapshot) -> Result<Value, String> {
    let text = d.text.clone();
    let lines = lines_of(&text);
    let issues = autofix::detect(&lines);
    let r = autofix::auto_fix_with_newline(&lines, &issues, md_studio_editing::edits::newline_of(&text));
    let edits = edits_from_lines(&text, &r.lines);
    replace_text(d, apply(&text, &edits));
    Ok(json!({ "fixed": r.report.fixed, "uncertain": r.report.uncertain, "unfixable": r.report.unfixable, "total": r.report.total }))
}

fn style_arg(args: &Value, default: NumberStyle) -> Result<NumberStyle, String> {
    match args.get("style").and_then(Value::as_str) {
        None => Ok(default),
        Some(id) => NumberStyle::ALL
            .iter()
            .copied()
            .find(|s| s.id() == id)
            .ok_or_else(|| format!("SC_E_INVALID: style '{id}' (one of: {})", NumberStyle::ALL.iter().map(|s| s.id()).collect::<Vec<_>>().join(", "))),
    }
}

/// `lumimd.numbering.run {style}` → 제목 번호 매기기(`none` = 걷어내기). `{headings, links}`.
pub fn numbering_run(d: &mut DocSnapshot, args: &Value) -> Result<Value, String> {
    let style = style_arg(args, NumberStyle::Decimal)?;
    let had_final_newline = d.text.ends_with('\n');
    let mut lines: Vec<String> = lines_of(&d.text).into_iter().map(str::to_string).collect();
    let r = number_headings(&mut lines, style);
    let mut new_text = lines.join("\n");
    if had_final_newline && !new_text.ends_with('\n') {
        new_text.push('\n');
    }
    replace_text(d, new_text);
    Ok(json!({ "headings": r.headings, "links": r.links }))
}

#[cfg(test)]
mod blocked_tests {
    use super::*;

    /// 막힌 폴더 안의 문서는 열지도 저장하지도 못한다(확장자가 문서여도). 옆 폴더는 된다.
    #[test]
    fn protected_folders_are_refused() {
        let root = tempfile::tempdir().unwrap();
        let (secret, docs) = (root.path().join("Settings"), root.path().join("Settings2"));
        std::fs::create_dir_all(&secret).unwrap();
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(secret.join("config.md"), "{}").unwrap();
        std::fs::write(docs.join("a.md"), "x").unwrap();
        let mut s = Session { blocked: vec![std::fs::canonicalize(&secret).unwrap()], roots: vec![root.path().to_path_buf()], ..Default::default() };
        let open = |s: &mut Session, p: &Path| document_open(s, &json!({ "path": p.display().to_string() }));
        assert!(open(&mut s, &secret.join("config.md")).unwrap_err().contains("SC_E_DENIED"));
        // 이름이 같은 글자로 시작하는 옆 폴더는 막지 않는다
        let doc = open(&mut s, &docs.join("a.md")).unwrap()["doc"].as_i64().unwrap();
        // 다른 이름으로 저장: 막힌 폴더로는 못 간다(없는 파일이어도)
        let to = secret.join("new.md").display().to_string();
        assert!(document_save(&mut s, &json!({ "doc": doc, "path": to })).unwrap_err().contains("SC_E_DENIED"));
        assert!(document_save(&mut s, &json!({ "doc": doc })).is_ok());
    }

    /// H3(2026-11-15): 열려 있지 않은 파일은 작업 폴더·열린 문서 폴더 안만 열고, 다른 이름 저장도 그 안만. 이미 열린 문서는 폴더 밖이어도
    /// 그대로 다룬다. `json`·`xml` 은 문서가 아니다. 뿌리 아래 숨김 폴더는 경로를 바로 적어도 거절.
    #[test]
    fn open_and_save_stay_inside_the_workspace() {
        let (ws, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(ws.path().join("in.md"), "in").unwrap();
        std::fs::create_dir_all(ws.path().join(".secret")).unwrap();
        std::fs::write(ws.path().join(".secret/k.md"), "k").unwrap();
        std::fs::write(ws.path().join("conf.json"), "{}").unwrap();
        std::fs::write(out.path().join("far.md"), "far").unwrap();
        let open_tab = out.path().join("tab.md");
        std::fs::write(&open_tab, "tab").unwrap();
        let mut s = Session { roots: vec![ws.path().to_path_buf()], ..Default::default() };
        s.docs.push(DocSnapshot::tab(1, "tab.md", Some(open_tab.display().to_string()), "tab", 0..0));
        s.active = Some(1);
        let open = |s: &mut Session, p: &Path| document_open(s, &json!({ "path": p.display().to_string() }));
        // 폴더 밖 열기 거절, 안은 된다
        assert!(open(&mut s, &out.path().join("far.md")).unwrap_err().starts_with("SC_E_DENIED"));
        let inside = open(&mut s, &ws.path().join("in.md")).unwrap()["doc"].as_i64().unwrap();
        // 이미 열린 문서(폴더 밖)는 그 번호를 돌려주고, 제 파일로 저장할 수 있다
        assert_eq!(open(&mut s, &open_tab).unwrap()["doc"], json!(1));
        assert!(document_save(&mut s, &json!({ "doc": 1 })).is_ok());
        // json·xml 은 문서가 아니다
        assert!(open(&mut s, &ws.path().join("conf.json")).unwrap_err().contains("not a document"));
        assert!(document_save(&mut s, &json!({ "doc": inside, "path": ws.path().join("new.xml").display().to_string() })).unwrap_err().contains("not a document"));
        // 다른 이름 저장: 폴더 밖 거절, 안은 된다
        assert!(document_save(&mut s, &json!({ "doc": inside, "path": out.path().join("copy.md").display().to_string() })).unwrap_err().starts_with("SC_E_DENIED"));
        assert!(document_save(&mut s, &json!({ "doc": inside, "path": ws.path().join("copy.md").display().to_string() })).is_ok());
        // 숨김 폴더
        assert!(open(&mut s, &ws.path().join(".secret/k.md")).unwrap_err().contains("hidden"));
        // 뿌리가 없으면(작업 폴더도 열린 문서 폴더도 없음) 열지 못한다
        let mut none = Session::default();
        assert!(open(&mut none, &ws.path().join("in.md")).unwrap_err().starts_with("SC_E_DENIED"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_paths() {
        // 절대 경로 표기는 그 OS 것(다른 OS 에서 `C:\docs\a.md` 는 상대 경로라 거절된다)
        let root = if cfg!(windows) { r"C:\docs\" } else { "/docs/" };
        assert!(check_document_path(&format!("{root}a.md")).is_ok());
        assert!(check_document_path(&format!("{root}a.exe")).is_err());
        if !cfg!(windows) {
            assert!(check_document_path(r"C:\docs\a.md").is_err(), "드라이브 문자 경로는 Windows 밖에서 상대 경로");
        }
        assert!(check_document_path(r"\\server\share\a.md").is_err());
        assert!(check_document_path(r"\\?\C:\a.md").is_err());
        assert!(check_document_path("a.md").is_err());
        // 대체 데이터 스트림(ADS): 드라이브 문자 뒤가 아닌 `:` (Windows — 확장자 검사는 `x.md` 를 보고 통과한다)
        if cfg!(windows) {
            for ads in [r"C:\work\a.txt:x.md", r"C:\work\a.md:stream:$DATA.md", r"C:\work:x\a.md", "C:/work/a.txt:x.md"] {
                assert!(check_document_path(ads).unwrap_err().contains("alternate data stream"), "{ads}");
            }
            assert!(check_document_path("C:/docs/a.md").is_ok());
        }
    }

    #[test]
    fn lint_autofix_numbering() {
        let mut d = DocSnapshot::tab(1, "t", None, "#제목\n\n\n\n## 둘  \n```\nx\n```\n", 0..0);
        let v = lint_list(&d.text);
        let rules: Vec<&str> = v["problems"].as_array().unwrap().iter().map(|p| p["rule"].as_str().unwrap()).collect();
        assert!(rules.contains(&"MD018") && rules.contains(&"MD040"), "{rules:?}");
        let r = autofix_run(&mut d).unwrap();
        assert!(r["fixed"].as_u64().unwrap() >= 2, "{r}");
        assert!(d.text.starts_with("# 제목\n"), "{}", d.text);
        let mut n = DocSnapshot::tab(1, "t", None, "# 문서\n\n## 가\n\n## 나\n", 0..0);
        let r = numbering_run(&mut n, &json!({ "style": "decimal" })).unwrap();
        assert_eq!(r["headings"], json!(2));
        assert!(n.text.contains("## 1. 가") && n.text.contains("## 2. 나"), "{}", n.text);
        assert!(numbering_run(&mut n, &json!({ "style": "bogus" })).is_err());
    }
}

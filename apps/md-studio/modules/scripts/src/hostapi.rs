//! 호스트 API — Delphi ToolsAPI 에 해당하는 층(docs/71 11절). 스크립트가 **앱의 구성**을 읽고(`app.describe`), 앱 명령을 실행하고
//! (`app.command.run`), 상태 표시줄 칸을 쓰고(`ui.status.set`), 알림을 띄우고(`ui.notify`), 앱 이벤트에 동작을 묶는다(매니페스트 `events`).
//!
//! 실행 모델은 다른 앱 기능과 같다: 스크립트는 전용 스레드에서 **사본**으로 돈다. 그래서
//! - 읽기(`app.describe`)는 실행 전에 앱이 떠 둔 구성 사본([`Session::app`])을 돌려주고,
//! - 쓰기(명령 실행·상태·알림)는 **요청으로 적어 두었다가** 실행이 끝난 뒤 앱이 차례대로 한다(문서 편집 → 저장 → 명령 → 상태·알림).
//!   실패·중지한 실행의 요청은 버린다.
//!
//! 이름·권한은 `lumi-plugin-api`(프로세스 밖·네이티브 플러그인용 호출 창구)와 맞췄다: `ui.status`, 이벤트 이름 `document.saved`.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::{Manifest, Session};

/// 묶을 수 있는 앱 이벤트. 새 이름은 늘려도 되지만 있는 이름의 뜻은 바꾸지 않는다.
/// - `document.saved`: 사용자가 문서를 저장했다(자동 저장·스크립트가 한 저장은 뺀다). 인자 `{ event, doc, path, title }`.
/// - `document.opened`(2026-11-14): 사용자가 **파일**을 열었다. 지난 세션 복원·새 문서·플러그인 코드 탭·스크립트나 AI 에이전트(MCP)가
///   연 파일은 내지 않는다(이벤트 스크립트가 연 문서가 다시 이벤트를 내는 고리를 막는다). 인자 `{ event, doc, path, title }`.
/// - `document.closed`(2026-11-14): 파일이 있는 문서 탭을 닫았다(앱 종료로 닫히는 것은 내지 않는다). 탭이 없으므로 `doc` 은 없다.
///   인자 `{ event, path, title }`.
pub const EVENTS: [&str; 3] = ["document.saved", "document.opened", "document.closed"];

/// 한 실행이 적을 수 있는 명령 요청 수.
pub const MAX_COMMANDS: usize = 16;
/// 한 실행이 띄울 수 있는 알림 수.
pub const MAX_NOTICES: usize = 5;
/// 상태 칸 글 길이(글자).
pub const STATUS_CHARS: usize = 60;
/// 알림·툴팁 글 길이(글자).
pub const NOTICE_CHARS: usize = 300;

/// 매니페스트 `events` 항목 하나.
#[derive(Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct EventHook {
    /// 이벤트 이름([`EVENTS`]).
    pub on: String,
    /// 실행할 동작 이름(`operations` 에 있는 것).
    pub run: String,
}

/// 상태 표시줄 칸 요청. 글이 비면 칸을 지운다.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StatusRequest {
    pub text: String,
    pub tooltip: String,
}

/// 알림 요청.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    /// `info` | `success` | `warning` | `error`.
    pub level: String,
    pub text: String,
}

/// 한 실행이 낼 수 있는 발견 사항 수(넘는 것은 버리고 [`Session::findings_dropped`] 에 센다).
pub const MAX_FINDINGS: usize = 1_000;
/// 발견 사항 글 길이(글자).
pub const FINDING_CHARS: usize = 500;

/// 점검형 플러그인의 발견 사항 하나(`sc.findings.add`, 2026-11-14). 끝나면 앱이 아래 도크 「점검 결과」 탭에 그 플러그인 이름으로
/// 묶어 보인다(다시 실행하면 그 묶음만 바뀐다). 줄·칸은 1부터(칸 = 코드 포인트).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// `error` | `warning` | `info`.
    pub severity: String,
    pub message: String,
    /// 그 파일(절대 경로). 문서를 가리키면 그 문서의 경로.
    pub path: Option<String>,
    /// 실행 사본의 문서 번호(열린 탭·새 문서를 가리킬 때 — 저장하지 않은 문서도 찾아간다).
    pub doc: Option<i64>,
    pub line: Option<usize>,
    pub column: Option<usize>,
}

fn positive(v: Option<&Value>, what: &str) -> Result<Option<usize>, String> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_u64() {
            Some(n) if n >= 1 => Ok(Some(n as usize)),
            _ => Err(format!("'{what}' must be a whole number from 1")),
        },
    }
}

fn same_path(a: &str, b: &str) -> bool {
    let n = |p: &str| p.trim_start_matches(r"\\?\").replace('/', "\\").to_lowercase();
    n(a) == n(b)
}

/// 항목 하나를 검사해 [`Finding`] 으로(위치가 없으면 `doc` 또는 지금 문서).
fn parse_finding(s: &Session, v: &Value) -> Result<Finding, String> {
    if !v.is_object() {
        return Err("each finding must be an object { message, file?, line?, col?, severity? }".into());
    }
    let message = clean(v.get("message").and_then(Value::as_str).ok_or("'message' is required")?, FINDING_CHARS);
    if message.is_empty() {
        return Err("'message' is empty".into());
    }
    let severity = match v.get("severity").and_then(Value::as_str).unwrap_or("warning") {
        l @ ("error" | "warning" | "info") => l.to_string(),
        other => return Err(format!("severity '{other}' (error, warning, info)")),
    };
    let line = positive(v.get("line"), "line")?;
    let column = positive(v.get("col").or_else(|| v.get("column")), "col")?;
    let want_doc = match v.get("doc") {
        None | Some(Value::Null) => None,
        Some(d) => Some(d.as_i64().ok_or("'doc' must be a document id")?),
    };
    let (doc, path) = match v.get("file").or_else(|| v.get("path")).and_then(Value::as_str).map(str::trim).filter(|f| !f.is_empty()) {
        Some(file) => {
            // 상대 경로는 기준 문서(doc 또는 지금 문서)의 폴더에서
            let base = want_doc.or(s.active).and_then(|id| s.docs.iter().find(|d| d.id == id)).and_then(|d| d.path.clone());
            let full = if std::path::Path::new(file).is_absolute() {
                file.to_string()
            } else {
                match base.as_deref().and_then(|b| std::path::Path::new(b).parent()) {
                    Some(dir) => dir.join(file).display().to_string(),
                    None => file.to_string(),
                }
            };
            let doc = s.docs.iter().find(|d| d.path.as_deref().is_some_and(|p| same_path(p, &full))).map(|d| d.id);
            (doc, Some(full))
        }
        None => match want_doc.or(s.active) {
            Some(id) => {
                let d = s.docs.iter().find(|d| d.id == id).ok_or_else(|| format!("document {id} not found"))?;
                (Some(d.id), d.path.clone())
            }
            None => (None, None),
        },
    };
    Ok(Finding { severity, message, path, doc, line, column })
}

/// `ui.findings.add {items:[…]}` 또는 항목 하나 → 발견 사항을 적는다(권한 없이 — 문서를 바꾸지 않는다). 빈 목록도 「점검했고 문제
/// 없음」으로 친다([`Session::findings_reported`] — 앱이 그 플러그인의 지난 묶음을 지우고 「문제가 없습니다」를 알린다).
/// 항목 하나라도 잘못되면 아무것도 적지 않는다. 한 실행 [`MAX_FINDINGS`] 개까지.
pub(crate) fn findings_add(s: &mut Session, args: &Value) -> Result<Value, String> {
    let items: Vec<&Value> = match args.get("items") {
        Some(Value::Array(a)) => a.iter().collect(),
        Some(_) => return Err("ui.findings.add: 'items' must be an array".into()),
        None => vec![args],
    };
    let mut parsed = Vec::with_capacity(items.len());
    for (i, it) in items.iter().enumerate() {
        parsed.push(parse_finding(s, it).map_err(|e| format!("SC_E_INVALID: ui.findings.add item {i}: {e}"))?);
    }
    s.findings_reported = true;
    let room = MAX_FINDINGS.saturating_sub(s.findings.len());
    let added = parsed.len().min(room);
    s.findings_dropped += parsed.len() - added;
    s.findings.extend(parsed.into_iter().take(added));
    Ok(json!({ "added": added, "total": s.findings.len(), "dropped": s.findings_dropped }))
}

/// 매니페스트 `events` 검사: 아는 이벤트, 있는 동작, 같은 이벤트는 한 번.
pub(crate) fn check_events(m: &Manifest) -> Result<(), String> {
    for (i, h) in m.events.iter().enumerate() {
        if !EVENTS.contains(&h.on.as_str()) {
            return Err(format!("manifest: unknown event '{}' (one of: {})", h.on, EVENTS.join(", ")));
        }
        if !m.operations.iter().any(|o| o.name == h.run) {
            return Err(format!("manifest: event '{}' runs '{}', which is not in operations", h.on, h.run));
        }
        if m.events[..i].iter().any(|p| p.on == h.on) {
            return Err(format!("manifest: event '{}' is listed twice", h.on));
        }
    }
    Ok(())
}

impl Manifest {
    /// 그 이벤트에 묶은 동작.
    pub fn event_operation(&self, event: &str) -> Option<&str> {
        self.events.iter().find(|h| h.on == event).map(|h| h.run.as_str())
    }

    /// 앱 구성 사본이 필요한가(읽거나, 명령을 실행하려면 목록이 있어야 한다).
    pub fn wants_app(&self) -> bool {
        self.allows("app.read") || self.allows("app.commands")
    }

    /// 템플릿·스니펫 기능(`template.*`·`snippet.insert`)을 하나라도 부를 수 있나 — 앱은 이때만 `Session::library` 를 싣는다.
    pub fn wants_templates(&self) -> bool {
        ["template.list", "template.expand", "template.new", "snippet.insert"].iter().any(|op| crate::op_category(op).is_some_and(|c| self.allows(c)))
    }
}

/// 화면에 보일 한 줄 글로(제어 문자를 빈칸으로, 길이 한도).
fn clean(text: &str, max: usize) -> String {
    let t: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let t = t.trim();
    if t.chars().count() > max { t.chars().take(max - 1).collect::<String>() + "…" } else { t.to_string() }
}

/// `app.describe {part?}` → 앱 구성 사본(전체 또는 한 부분: `app`·`commands`·`menus`·`workspace`·`events`).
pub(crate) fn describe(s: &Session, args: &Value) -> Result<Value, String> {
    if !s.app.is_object() {
        return Err("SC_E_UNSUPPORTED: the app description is not available in this run".into());
    }
    match args.get("part").and_then(Value::as_str) {
        None | Some("") => Ok(s.app.clone()),
        Some(part) => s.app.get(part).map(|v| json!({ part: v })).ok_or_else(|| {
            let keys: Vec<&str> = s.app.as_object().map(|o| o.keys().map(String::as_str).collect()).unwrap_or_default();
            format!("SC_E_INVALID: app.describe has no part '{part}' (one of: {})", keys.join(", "))
        }),
    }
}

/// `app.command.run {command}` → 명령 실행을 적어 둔다. 앱 구성 사본의 명령 목록에 있고(앱이 스크립트에 내주는 것만 들어 있다)
/// 한 실행에 [`MAX_COMMANDS`] 개까지. 실제 실행은 끝난 뒤 — 그때 꺼져 있는 명령은 건너뛰고 출력 판에 적는다.
pub(crate) fn command_run(s: &mut Session, args: &Value) -> Result<Value, String> {
    let id = args.get("command").or_else(|| args.get("id")).and_then(Value::as_str).ok_or("app.command.run: 'command' is required")?;
    let known = s.app.get("commands").and_then(Value::as_array).is_some_and(|a| a.iter().any(|c| c.get("id").and_then(Value::as_str) == Some(id)));
    if !known {
        return Err(format!("SC_E_NOT_FOUND: '{id}' is not a command scripts can run (see app.describe commands)"));
    }
    if s.commands.len() >= MAX_COMMANDS {
        return Err(format!("SC_E_INVALID: a run can queue at most {MAX_COMMANDS} commands"));
    }
    s.commands.push(id.to_string());
    Ok(json!({ "command": id, "queued": s.commands.len(), "note": "runs after the script ends and its edits are applied" }))
}

/// `ui.status.set {text, tooltip?}` → 이 스크립트의 상태 표시줄 칸(스크립트마다 하나). 빈 글이면 지운다.
pub(crate) fn status_set(s: &mut Session, args: &Value) -> Result<Value, String> {
    let text = clean(args.get("text").and_then(Value::as_str).unwrap_or(""), STATUS_CHARS);
    let tooltip = clean(args.get("tooltip").and_then(Value::as_str).unwrap_or(""), NOTICE_CHARS);
    s.status = Some(StatusRequest { text: text.clone(), tooltip });
    Ok(json!({ "text": text }))
}

/// `ui.notify {text, level?}` → 알림 하나(끝난 뒤). 한 실행에 [`MAX_NOTICES`] 개까지(넘으면 버리고 `shown: false`).
pub(crate) fn notify(s: &mut Session, args: &Value) -> Result<Value, String> {
    let text = clean(args.get("text").and_then(Value::as_str).ok_or("ui.notify: 'text' is required")?, NOTICE_CHARS);
    if text.is_empty() {
        return Err("ui.notify: 'text' is empty".into());
    }
    let level = match args.get("level").and_then(Value::as_str).unwrap_or("info") {
        l @ ("info" | "success" | "warning" | "error") => l.to_string(),
        other => return Err(format!("SC_E_INVALID: ui.notify level '{other}' (info, success, warning, error)")),
    };
    if s.notices.len() >= MAX_NOTICES {
        return Ok(json!({ "shown": false }));
    }
    s.notices.push(Notice { level, text });
    Ok(json!({ "shown": true }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DocSnapshot;

    fn manifest(perms: &str, extra: &str) -> Manifest {
        Manifest::parse(&format!(r#"{{ "id": "host-test", "permissions": [{perms}], "operations": [{{ "name": "run" }}, {{ "name": "saved" }}]{extra} }}"#)).unwrap()
    }

    fn session() -> Session {
        Session {
            docs: vec![DocSnapshot::tab(1, "a", None, "본문", 0..0)],
            active: Some(1),
            app: json!({
                "app": { "name": "MDStudio", "api": 1 },
                "commands": [{ "id": "view.zoom_in", "title": "확대", "enabled": true }, { "id": "edit.undo", "title": "실행 취소", "enabled": false }],
            }),
            ..Default::default()
        }
    }

    #[test]
    fn permissions_gate_the_host_api() {
        let none = manifest("", "");
        let mut s = session();
        for (op, args) in [("app.describe", json!({})), ("app.command.run", json!({ "command": "view.zoom_in" })), ("ui.status.set", json!({ "text": "x" }))] {
            let e = s.invoke(&none, op, &args).unwrap_err();
            assert!(e.starts_with("SC_E_DENIED"), "{op}: {e}");
        }
        assert!(s.commands.is_empty() && s.status.is_none());
        // 알림은 누구나
        assert_eq!(s.invoke(&none, "ui.notify", &json!({ "text": "끝" })).unwrap()["shown"], json!(true));
    }

    #[test]
    fn describe_returns_the_snapshot_or_one_part() {
        let m = manifest(r#""app.read""#, "");
        let mut s = session();
        let all = s.invoke(&m, "app.describe", &json!({})).unwrap();
        assert_eq!(all["app"]["name"], json!("MDStudio"));
        let part = s.invoke(&m, "app.describe", &json!({ "part": "commands" })).unwrap();
        assert_eq!(part["commands"].as_array().unwrap().len(), 2);
        assert!(part.get("app").is_none());
        assert!(s.invoke(&m, "app.describe", &json!({ "part": "nope" })).unwrap_err().contains("commands"));
        // 사본이 없는 실행
        let mut bare = Session::default();
        assert!(bare.invoke(&m, "app.describe", &json!({})).unwrap_err().starts_with("SC_E_UNSUPPORTED"));
    }

    #[test]
    fn command_requests_are_queued_checked_and_limited() {
        let m = manifest(r#""app.commands""#, "");
        let mut s = session();
        assert_eq!(s.invoke(&m, "app.command.run", &json!({ "command": "view.zoom_in" })).unwrap()["queued"], json!(1));
        // 목록에 없는 명령(앱이 내주지 않은 것)
        assert!(s.invoke(&m, "app.command.run", &json!({ "command": "app.quit" })).unwrap_err().starts_with("SC_E_NOT_FOUND"));
        assert!(s.invoke(&m, "app.command.run", &json!({})).is_err());
        for _ in 1..MAX_COMMANDS {
            s.invoke(&m, "app.command.run", &json!({ "command": "view.zoom_in" })).unwrap();
        }
        assert!(s.invoke(&m, "app.command.run", &json!({ "command": "view.zoom_in" })).unwrap_err().contains("at most"));
        assert_eq!(s.commands.len(), MAX_COMMANDS);
    }

    #[test]
    fn status_and_notices_are_cleaned_and_limited() {
        let m = manifest(r#""ui.status""#, "");
        let mut s = session();
        s.invoke(&m, "ui.status.set", &json!({ "text": "글자 1,234\n/ 2,000", "tooltip": "목표" })).unwrap();
        assert_eq!(s.status, Some(StatusRequest { text: "글자 1,234 / 2,000".into(), tooltip: "목표".into() }));
        let long = "가".repeat(200);
        s.invoke(&m, "ui.status.set", &json!({ "text": long })).unwrap();
        assert_eq!(s.status.as_ref().unwrap().text.chars().count(), STATUS_CHARS);
        s.invoke(&m, "ui.status.set", &json!({ "text": "" })).unwrap();
        assert_eq!(s.status.as_ref().unwrap().text, "", "빈 글 = 지우기 요청");
        for i in 0..MAX_NOTICES + 2 {
            let r = s.invoke(&m, "ui.notify", &json!({ "text": format!("알림 {i}"), "level": "warning" })).unwrap();
            assert_eq!(r["shown"], json!(i < MAX_NOTICES));
        }
        assert_eq!(s.notices.len(), MAX_NOTICES);
        assert!(s.invoke(&m, "ui.notify", &json!({ "text": "x", "level": "loud" })).is_err());
    }

    /// 발견 사항: 권한 없이, 위치가 없으면 지금 문서, 파일은 열린 문서와 견줘 번호를 붙이고, 잘못된 항목이 하나라도 있으면 아무것도
    /// 적지 않는다. 빈 목록도 「점검함」. 실행당 한도를 넘는 것은 버리고 센다.
    #[test]
    fn findings_are_checked_resolved_and_limited() {
        let none = manifest("", "");
        // 경로 표기는 그 OS 것(다른 OS 에서 `C:\docs\a.md` 는 상대 경로다). Windows 는 대소문자·구분자를 가리지 않는다
        let (doc, doc_other_spelling, img) =
            if cfg!(windows) { (r"C:\docs\a.md", "c:/DOCS/a.md", r"C:\docs\img/b.png") } else { ("/docs/a.md", "/docs/a.md", "/docs/img/b.png") };
        let mut s = Session {
            docs: vec![DocSnapshot::tab(1, "a.md", Some(doc.into()), "본문", 0..0), DocSnapshot::tab(2, "새 문서", None, "x", 0..0)],
            active: Some(1),
            ..Default::default()
        };
        assert!(!s.findings_reported);
        let r = s.invoke(&none, "ui.findings.add", &json!({ "items": [] })).unwrap();
        assert_eq!((r["added"].clone(), s.findings_reported), (json!(0), true), "빈 목록 = 점검했고 문제 없음");
        // 항목 하나(객체 그대로): 지금 문서로
        s.invoke(&none, "ui.findings.add", &json!({ "message": "제목 단계\n건너뜀", "line": 3, "col": 2 })).unwrap();
        assert_eq!(
            s.findings[0],
            Finding { severity: "warning".into(), message: "제목 단계 건너뜀".into(), path: Some(doc.into()), doc: Some(1), line: Some(3), column: Some(2) }
        );
        // 파일: 열린 문서와 같은 경로(대소문자·구분자 무시)면 그 문서 번호, 상대 경로는 지금 문서 폴더에서, 저장 안 한 문서는 doc 으로
        s.invoke(
            &none,
            "ui.findings.add",
            &json!({ "items": [
                { "message": "x", "file": doc_other_spelling, "severity": "error" },
                { "message": "y", "file": "img/b.png", "severity": "info" },
                { "message": "z", "doc": 2, "line": 1 },
            ] }),
        )
        .unwrap();
        assert_eq!((s.findings[1].doc, s.findings[1].severity.as_str()), (Some(1), "error"));
        assert_eq!((s.findings[2].doc, s.findings[2].path.as_deref()), (None, Some(img)));
        assert_eq!((s.findings[3].doc, s.findings[3].path.as_deref()), (Some(2), None));
        // 잘못된 항목: 하나라도 있으면 아무것도 적지 않는다
        for bad in [json!({ "items": [{ "message": "ok" }, { "line": 1 }] }), json!({ "message": "" }), json!({ "message": "m", "severity": "loud" }), json!({ "message": "m", "line": 0 }), json!({ "message": "m", "doc": 9 }), json!({ "items": "x" })] {
            let n = s.findings.len();
            let e = s.invoke(&none, "ui.findings.add", &bad).unwrap_err();
            assert!(e.contains("ui.findings.add"), "{bad}: {e}");
            assert_eq!(s.findings.len(), n, "{bad}");
        }
        // 한도
        let many: Vec<Value> = (0..MAX_FINDINGS + 5).map(|i| json!({ "message": format!("m{i}") })).collect();
        let r = s.invoke(&none, "ui.findings.add", &json!({ "items": many })).unwrap();
        assert_eq!(s.findings.len(), MAX_FINDINGS);
        assert_eq!(r["dropped"], json!(4 + 5), "남은 자리 {} + 넘친 5", MAX_FINDINGS - 4);
        let long = "가".repeat(FINDING_CHARS + 50);
        let mut t = Session::default();
        t.invoke(&none, "ui.findings.add", &json!({ "message": long })).unwrap();
        assert_eq!(t.findings[0].message.chars().count(), FINDING_CHARS);
        assert_eq!((t.findings[0].doc, t.findings[0].path.clone()), (None, None), "문서가 없는 실행은 위치 없이");
    }

    #[test]
    fn event_hooks_are_validated() {
        let m = manifest("", r#", "events": [{ "on": "document.saved", "run": "saved" }]"#);
        assert_eq!(m.event_operation("document.saved"), Some("saved"));
        assert_eq!(m.event_operation("document.opened"), None);
        let both = manifest("", r#", "events": [{ "on": "document.opened", "run": "run" }, { "on": "document.closed", "run": "saved" }]"#);
        assert_eq!((both.event_operation("document.opened"), both.event_operation("document.closed")), (Some("run"), Some("saved")));
        // 머리 주석 `@event` 로도
        let h = Manifest::from_header("x", "x.js", "/**\n * @event document.opened\n */\nsc.operation('run', async () => 1);\n").unwrap();
        assert_eq!(h.event_operation("document.opened"), Some("run"));
        let bad = |extra: &str| Manifest::parse(&format!(r#"{{ "id": "x", "operations": [{{ "name": "run" }}]{extra} }}"#)).unwrap_err();
        assert!(bad(r#", "events": [{ "on": "app.quit", "run": "run" }]"#).contains("unknown event"));
        assert!(bad(r#", "events": [{ "on": "document.saved", "run": "nope" }]"#).contains("not in operations"));
        assert!(bad(r#", "events": [{ "on": "document.saved", "run": "run" }, { "on": "document.saved", "run": "run" }]"#).contains("twice"));
    }
}

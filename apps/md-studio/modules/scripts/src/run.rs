//! 확장 작업 하나 실행: 러너 모듈(`import './main.js'; await __mdRun(op, args)`) → `lumi-script` 전용 스레드.
//! `import` 는 폴더 확장이면 **그 폴더 안** `.js` 만 읽는다(지문에 드는 파일만 — 바깥·절대 경로·공용 `_lib` 거절, 2026-11-15).
//! 파일 하나짜리 확장은 다른 파일을 들이지 못한다.

use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};

use lumi_script::{HostError, HostModule, HostValue, Level, Limits, ModuleBuilder, ModuleSource, Output, RunControl, RunHandle, ScriptError, ScriptJob};
use serde_json::Value;

use crate::net::{Net, NetOptions, Peer, url_parts};
use crate::{Manifest, Session};

const PRELUDE: &str = include_str!("prelude.js");
const RUNNER: &str = "__mdstudio_runner__.js";

/// 실행 결과.
#[derive(Debug)]
pub struct RunOutcome {
    /// 실행 뒤 문서 사본들(바뀐 글)과 새 문서.
    pub session: Session,
    /// 작업이 돌려준 값(JSON).
    pub result: Value,
    /// `console.*` 줄.
    pub log: Vec<(Level, String)>,
}

impl RunOutcome {
    /// 고친 곳 수: 돌려준 값의 `changed`(양의 정수)를 고치는 형 플러그인이 알린 수로 본다(알림 「3곳을 고쳤습니다」).
    /// 없거나 수가 아니면 `None`(앱은 바뀐 문서 수를 쓴다).
    pub fn changed_spots(&self) -> Option<u64> {
        self.result.get("changed").and_then(Value::as_u64).filter(|n| *n > 0)
    }

    /// 부른 쪽(AI 에이전트 `invoke_extension`)에 돌려줄 값: 돌려준 값 + 발견 사항(있으면 `findings` 로, 앞의 200개).
    /// 점검형 플러그인은 발견 사항을 값이 아니라 `sc.findings` 로 내므로, 에이전트가 내용을 받으려면 여기서 붙인다.
    pub fn reply(&self) -> Value {
        if !self.session.findings_reported {
            return self.result.clone();
        }
        let items: Vec<Value> = self
            .session
            .findings
            .iter()
            .take(200)
            .map(|f| serde_json::json!({ "severity": f.severity, "message": f.message, "file": f.path, "line": f.line, "col": f.column }))
            .collect();
        let mut out = match &self.result {
            Value::Object(o) => o.clone(),
            Value::Null => serde_json::Map::new(),
            other => {
                let mut m = serde_json::Map::new();
                m.insert("result".into(), other.clone());
                m
            }
        };
        out.insert("findings".into(), Value::Array(items));
        out.insert("findings_total".into(), Value::from(self.session.findings.len() + self.session.findings_dropped));
        Value::Object(out)
    }
}

/// 출력 줄 수 한도(넘으면 버리고 마지막에 「잘렸다」 한 줄).
pub const MAX_LOG_LINES: usize = 2_000;
/// 출력 한 줄의 글자 한도(바이트 — 넘으면 자른다).
pub const MAX_LOG_LINE_BYTES: usize = 4_096;

/// 출력 모으기. **한도가 있다**(2026-11-11 검토): `console.log` 를 도는 루프 하나가 메모리를 다 쓰지 않게 줄 수와 줄 길이를
/// 자른다 — QuickJS 의 메모리 한도는 JS 힙에만 걸리고 이 버퍼는 Rust 쪽이다.
#[derive(Default)]
pub struct Collect(Mutex<Vec<(Level, String)>>);

impl Output for Collect {
    fn print(&self, level: Level, text: &str) {
        if let Ok(mut v) = self.0.lock() {
            match v.len() {
                n if n < MAX_LOG_LINES => {
                    let mut end = text.len().min(MAX_LOG_LINE_BYTES);
                    while !text.is_char_boundary(end) {
                        end -= 1;
                    }
                    v.push((level, if end < text.len() { format!("{}…", &text[..end]) } else { text.to_string() }));
                }
                n if n == MAX_LOG_LINES => v.push((Level::Warn, format!("… output truncated after {MAX_LOG_LINES} lines"))),
                _ => {}
            }
        }
    }
}

/// 경로를 `/` 로 잇고 `.`·`..` 를 푼 글. 루트 밖으로 나가면 `None`.
fn normalize(p: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

fn name_of(p: &Path) -> String {
    p.to_string_lossy().replace('\\', "/")
}

struct PluginSource {
    root: PathBuf,
    runner_name: String,
    runner: String,
    /// 파일 하나짜리 확장: 들일 수 있는 파일은 이 하나(그 확장 파일)뿐. 폴더 확장은 `None`(그 폴더 안 `.js` 모두 — 지문에 든다).
    only: Option<PathBuf>,
}

impl ModuleSource for PluginSource {
    fn resolve(&self, base: &str, specifier: &str, _control: &RunControl) -> Result<String, String> {
        if !(specifier.starts_with("./") || specifier.starts_with("../")) || !specifier.ends_with(".js") {
            return Err(format!("import '{specifier}': only relative './x.js' imports inside the plugin folder are allowed"));
        }
        let parent = Path::new(base).parent().ok_or("bad module name")?;
        let p = normalize(&parent.join(specifier)).ok_or_else(|| format!("import '{specifier}': outside the plugin folder"))?;
        let root = normalize(&self.root).unwrap_or_else(|| self.root.clone());
        if !p.starts_with(&root) {
            return Err(format!("import '{specifier}': outside the plugin folder"));
        }
        // 들인 파일도 실행 허락(지문)에 들어야 한다(2026-11-15 보안 점검): 폴더 확장은 제 폴더 안만(지문이 폴더 전체),
        // 파일 하나짜리는 다른 파일을 들이지 못한다(옆 파일·공용 `_lib` 는 지문 밖이다)
        if let Some(only) = &self.only
            && normalize(only).is_none_or(|o| o != p)
        {
            return Err(format!("import '{specifier}': a single-file plugin cannot import other files — make it a folder plugin"));
        }
        Ok(name_of(&p))
    }

    fn load(&self, name: &str, _control: &RunControl) -> Result<String, String> {
        if name == self.runner_name {
            return Ok(self.runner.clone());
        }
        std::fs::read_to_string(name).map(|s| s.trim_start_matches('\u{feff}').to_string()).map_err(|e| format!("{name}: {e}"))
    }
}

struct MdModule {
    manifest: Manifest,
    session: Arc<Mutex<Session>>,
    result: Arc<Mutex<Option<String>>>,
    source: Option<PluginSource>,
    net: NetOptions,
}

fn arg_text(a: &[HostValue], i: usize) -> Result<String, HostError> {
    a.get(i).and_then(HostValue::as_str).map(str::to_string).ok_or_else(|| HostError::type_err("expected a string"))
}

impl HostModule for MdModule {
    fn install(self: Box<Self>, m: &mut ModuleBuilder) {
        let MdModule { manifest, session, result, source, net } = *self;
        // 작업 폴더 밖 문서 폴더 범위(문서가 가리키는 경로 목록): 스크립트가 돌기 전(문서를 고치기 전)의 글로 한 번, 스크립트 스레드에서
        // (큰 문서를 읽느라 화면 스레드를 막지 않게). 이미 있으면 — `@calls` 로 불린 쪽 — 부른 쪽 것 그대로
        if let Ok(mut s) = session.lock() {
            s.scope_open_documents();
        }
        let peers = std::rc::Rc::new(net.peers.clone());
        let net = std::rc::Rc::new(Net::new(&manifest, net));
        let n = net.clone();
        m.scrub(move |t| n.scrub(t));
        let n = net.clone();
        m.function("fetch", move |cx, a| {
            let req: Value = serde_json::from_str(&arg_text(&a, 0)?).map_err(|e| HostError::type_err(e.to_string()))?;
            let out = n.fetch(&req, cx.control)?;
            Ok(HostValue::Text(out.to_string()))
        });
        let n = net.clone();
        m.function("fetchStart", move |_, a| {
            let req: Value = serde_json::from_str(&arg_text(&a, 0)?).map_err(|e| HostError::type_err(e.to_string()))?;
            Ok(HostValue::Text(n.fetch_start(&req).to_string()))
        });
        let n = net.clone();
        m.function("fetchWait", move |cx, a| {
            let id = arg_text(&a, 0)?.parse::<u64>().map_err(|e| HostError::type_err(e.to_string()))?;
            let out = n.fetch_wait(id, cx.control)?;
            Ok(HostValue::Text(out.to_string()))
        });
        let self_id = manifest.id.clone();
        m.function("selfId", move |_, _| Ok(HostValue::Text(self_id.clone())));
        let (n, man) = (net.clone(), manifest.clone());
        m.function("secret", move |_, a| {
            let name = arg_text(&a, 0)?;
            n.secret(&man, &name).map(HostValue::Text).map_err(|e| if e.starts_with("SC_E_DENIED") { HostError::Denied(e) } else { HostError::msg(e) })
        });
        m.function("aborted", |cx, _| Ok(HostValue::Bool(cx.control.is_cancelled() || cx.control.stop_reason().is_some())));
        m.function("url", |_, a| {
            let input = arg_text(&a, 0)?;
            let base = a.get(1).and_then(HostValue::as_str).map(str::to_string);
            url_parts(&input, base.as_deref()).map(|v| HostValue::Text(v.to_string())).map_err(HostError::type_err)
        });
        m.function("invoke", move |cx, a| {
            let name = arg_text(&a, 0)?;
            let args: Value = serde_json::from_str(&arg_text(&a, 1)?).map_err(|e| HostError::type_err(e.to_string()))?;
            let denied = |e: String| if e.starts_with("SC_E_DENIED") { HostError::Denied(e) } else { HostError::msg(e) };
            if let Some((id, op)) = cross_target(&manifest, &name) {
                return call_peer(&manifest, &peers, id, op, &name, args, &session, cx.control).map(|v| HostValue::Text(v.to_string())).map_err(denied);
            }
            let mut s = session.lock().map_err(|_| HostError::msg("session poisoned"))?;
            let out = s.invoke(&manifest, &name, &args).map_err(|e| if e.starts_with("SC_E_DENIED") { HostError::Denied(e) } else { HostError::msg(e) })?;
            Ok(HostValue::Text(out.to_string()))
        });
        m.function("result", move |_, a| {
            *result.lock().map_err(|_| HostError::msg("poisoned"))? = Some(arg_text(&a, 0)?);
            Ok(HostValue::Undefined)
        });
        m.prelude("mdstudio-sc", PRELUDE);
        if let Some(src) = source {
            m.module_source(src);
        }
    }
}

/// `<다른 확장 id>.<동작>` 이면 (id, 동작). 앱 동작(`document.*`·`text.*`·`lumimd.*`)과 자기 자신은 아니다(자기 동작은
/// 프렐류드가 바로 부른다).
pub(crate) fn cross_target<'a>(manifest: &Manifest, name: &'a str) -> Option<(&'a str, &'a str)> {
    if crate::op_category(name).is_some() {
        return None;
    }
    let (id, op) = name.split_once('.')?;
    (!id.is_empty() && !op.is_empty() && id != manifest.id).then_some((id, op))
}

/// 다른 확장의 동작을 부른다(원본 H4 규칙): 부르는 쪽 매니페스트 `calls` 에 그 이름이 있어야 하고, 앱이 넘긴 `peers`(켜져 있고
/// 실행을 허락한 확장)에 있어야 한다. 부른 확장은 지금 문서 사본으로 돌고, 끝나면 그 사본이 부른 쪽 사본이 된다(문서 편집이 이어진다).
/// 한 단계만(부른 확장은 다시 부르지 못한다). 부른 쪽이 멈추면 함께 멈춘다.
#[allow(clippy::too_many_arguments)]
pub(crate) fn call_peer(
    caller: &Manifest,
    peers: &[Peer],
    id: &str,
    op: &str,
    full: &str,
    args: Value,
    session: &Arc<Mutex<Session>>,
    control: &RunControl,
) -> Result<Value, String> {
    if !caller.calls.iter().any(|c| c == full) {
        return Err(format!("SC_E_DENIED: \"{full}\" is not listed in manifest.json calls, so extension {} cannot call it", caller.id));
    }
    let peer = peers.iter().find(|p| p.manifest.id == crate::id_key(id)).ok_or_else(|| format!("SC_E_NOT_FOUND: extension '{id}' is not installed, enabled or allowed to run"))?;
    if !peer.manifest.operations.iter().any(|o| o.name == op) {
        return Err(format!("SC_E_NOT_FOUND: '{full}' is not an operation of extension '{id}'"));
    }
    let mut snapshot = session.lock().map_err(|_| "session poisoned".to_string())?.clone();
    // 저장소는 불린 쪽 자신의 것(부른 쪽 저장소를 읽거나 고치지 못한다). 불린 동안 고친 것은 버린다 — 끝나면 부른 쪽 저장소로 되돌린다
    let caller_storage = (snapshot.storage.take(), snapshot.storage_changed);
    snapshot.storage = Some(peer.storage.clone().unwrap_or_default());
    snapshot.storage_changed = false;
    let mut net = peer.net.clone();
    net.peers.clear();
    // 불린 쪽은 부른 쪽 권한 안에서만(접속할 곳·비밀값·자기 저장소는 불린 쪽 것): 그 결과(문서 편집·저장·작업 폴더 쓰기 …)가
    // 부른 쪽 결과로 적용되므로, `text.read` 만 가진 확장이 `calls` 로 작업 폴더 전체를 바꾸지 못하게(2026-11-15 보안 점검 후속)
    let narrowed = narrowed_for_call(&peer.manifest, caller);
    let mut nested = start(&peer.dir, &narrowed, op, args, snapshot, control.limits(), net);
    let stop = nested.control().clone();
    let done = control
        .wait(
            None,
            |max| {
                if let Some(d) = nested.try_finish() {
                    return Some(d);
                }
                std::thread::sleep(max.min(std::time::Duration::from_millis(5)));
                None
            },
            move || stop.cancel(),
        )
        .map_err(|e| format!("{full}: {e:?}"))?;
    match done {
        Ok(out) => {
            let mut next = out.session;
            (next.storage, next.storage_changed) = caller_storage;
            *session.lock().map_err(|_| "session poisoned".to_string())? = next;
            Ok(out.result)
        }
        Err(e) => Err(format!("{full} failed: {e}")),
    }
}

/// `calls` 로 불린 확장이 도는 권한: 불린 쪽 `permissions` 와 부른 쪽 `permissions` 의 교집합(넓은 범주 `text` 와 좁은 범주
/// `text.read` 가 만나면 좁은 쪽). `network`·`secrets` 는 불린 쪽 것 그대로(빌려 쓰는 접속은 실행 확인 상자가 보인다 — M6),
/// 자기 저장소는 누구나([`Manifest::allows`]).
pub fn narrowed_for_call(callee: &Manifest, caller: &Manifest) -> Manifest {
    let mut m = callee.clone();
    let mut perms: Vec<String> = callee.permissions.iter().filter(|p| caller.allows(p)).cloned().collect();
    for p in &caller.permissions {
        if callee.allows(p) && !perms.contains(p) {
            perms.push(p.clone());
        }
    }
    m.permissions = perms;
    m
}

/// 입력 스키마 기본값(`input.properties.*.default`)을 채운 인자.
pub fn with_defaults(manifest: &Manifest, op: &str, mut args: Value) -> Value {
    if !args.is_object() {
        args = Value::Object(Default::default());
    }
    let props = manifest.operations.iter().find(|o| o.name == op).and_then(|o| o.input.get("properties")).and_then(Value::as_object).cloned();
    if let (Some(props), Some(obj)) = (props, args.as_object_mut()) {
        for (k, schema) in props {
            if let Some(d) = schema.get("default")
                && !obj.contains_key(&k)
            {
                obj.insert(k, d.clone());
            }
        }
    }
    args
}

/// 실행 중인 작업.
pub struct Running {
    handle: RunHandle,
    session: Arc<Mutex<Session>>,
    result: Arc<Mutex<Option<String>>>,
    output: Arc<Collect>,
}

impl Running {
    pub fn control(&self) -> &RunControl {
        self.handle.control()
    }

    /// 끝났으면 결과.
    pub fn try_finish(&mut self) -> Option<Result<RunOutcome, ScriptError>> {
        let r = self.handle.try_result()?;
        Some(r.map(|()| self.outcome()))
    }

    fn outcome(&self) -> RunOutcome {
        let session = self.session.lock().map(|s| s.clone()).unwrap_or_default();
        let result = self.result.lock().ok().and_then(|r| r.clone()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let log = self.output.0.lock().map(|v| v.clone()).unwrap_or_default();
        RunOutcome { session, result, log }
    }

    /// 지금까지의 `console.*` 줄(실패했을 때도 보인다).
    pub fn log(&self) -> Vec<(Level, String)> {
        self.output.0.lock().map(|v| v.clone()).unwrap_or_default()
    }

    /// `from` 번째부터의 새 줄만(실행 중에 흘려 보일 때 — 전체를 매번 복사하지 않는다).
    pub fn log_from(&self, from: usize) -> Vec<(Level, String)> {
        self.output.0.lock().map(|v| v.get(from..).map(<[_]>::to_vec).unwrap_or_default()).unwrap_or_default()
    }
}

/// 작업을 시작한다(전용 스레드). `dir` = 확장 폴더(또는 파일 하나짜리의 `.js` 파일). `import` 는 폴더 확장이면 그 폴더 안만.
pub fn start(dir: &Path, manifest: &Manifest, op: &str, args: Value, session: Session, limits: Limits, net: NetOptions) -> Running {
    // 파일 하나짜리(`dir` = `.js` 파일): 러너를 그 파일 옆(플러그인 폴더)에 둔 것으로 치고 그 파일 하나만 들인다
    let single = crate::is_single(dir);
    let root = if single { dir.parent().map(Path::to_path_buf).unwrap_or_else(|| dir.to_path_buf()) } else { dir.to_path_buf() };
    let runner_path = if single { root.join(RUNNER) } else { dir.join(RUNNER) };
    let runner_path = normalize(&runner_path).unwrap_or(runner_path);
    let runner_name = name_of(&runner_path);
    let args = with_defaults(manifest, op, args);
    let entry_file = if single { dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default() } else { manifest.entry.clone() };
    let entry = format!("./{}", entry_file.trim_start_matches("./").replace('\\', "/"));
    let runner = format!(
        "import {};\nawait __mdRun({}, {});\n",
        serde_json::to_string(&entry).unwrap_or_default(),
        serde_json::to_string(op).unwrap_or_default(),
        serde_json::to_string(&args.to_string()).unwrap_or_default()
    );
    let session = Arc::new(Mutex::new(session));
    let result = Arc::new(Mutex::new(None));
    let output = Arc::new(Collect::default());
    let module = MdModule {
        manifest: manifest.clone(),
        session: session.clone(),
        result: result.clone(),
        source: Some(PluginSource { root, runner_name: runner_name.clone(), runner: runner.clone(), only: single.then(|| dir.to_path_buf()) }),
        net,
    };
    let job = ScriptJob { source: runner, file_name: runner_name, limits, modules: vec![Box::new(module)], output: output.clone() };
    Running { handle: lumi_script::spawn(job), session, result, output }
}

/// 끝날 때까지 기다린다(시험·MCP 처럼 이미 다른 스레드인 곳).
pub fn run_operation(
    dir: &Path,
    manifest: &Manifest,
    op: &str,
    args: Value,
    session: Session,
    limits: Limits,
    net: NetOptions,
) -> Result<RunOutcome, (ScriptError, Vec<(Level, String)>)> {
    let mut r = start(dir, manifest, op, args, session, limits, net);
    loop {
        if let Some(done) = r.try_finish() {
            let log = r.log();
            return done.map_err(|e| (e, log));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

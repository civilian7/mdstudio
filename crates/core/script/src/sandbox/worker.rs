//! 샌드박스 스레드: 런타임·컨텍스트 하나를 쥐고 요청(계획·묶음·뒤처리)을 차례로 처리한다. rquickjs 는 이 파일 안에만.
//!
//! - 능력 없음: 호스트 모듈·`core.js`(sleep·exit·today·now·Decimal)를 설치하지 않는다. 숨은 전역 칸도 쓰지 않는다 — 진짜 `Date`
//!   생성자 같은 것은 [`Persistent`]로 Rust 만 쥔다(전역에 두면 스크립트가 꺼내 `new Date()`로 비결정 값을 얻는다).
//! - `import`(정적·동적)는 로더가 거절한다 → [`SandboxError::Api`].
//! - API 오류·`emit` 상한은 **잡을 수 없는** 예외로 던지고 상태에 남긴다 — 스크립트가 `try/catch`로 삼켜도 호스트가 본다.
//! - 호스트 함수 클로저는 JS 값을 쥐지 않는다(`Rc<RefCell<State>>`만) — 런타임을 닫을 때 GC 가 못 보는 고리가 생기지 않게.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::sync::mpsc;

use rquickjs::context::EvalOptions;
use rquickjs::function::{Rest, This};
use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::object::Property;
use rquickjs::promise::PromiseState;
use rquickjs::{Array, Atom, CaughtError, Context, Ctx, Exception, Function, Module, Object, Persistent, Runtime, TypedArray, Value};

use super::{
    AfterAction, AfterBuilder, Batch, EmittedRow, ImportPlan, Limit, LogLevel, LogLine, MAX_LOG_BYTES, MAX_LOG_LINES, OutputSchema, Phase,
    Phases, PlanBuilder, PlanInput, Request, Response, RowValue, SandboxConfig, SandboxError, EMIT_SLACK, options_value, package_value,
    target_value,
};
use crate::control::{RunControl, StopReason};
use crate::engine::{caught, make_runtime, panic_text};
use crate::error::{ErrorKind, ScriptError};
use crate::value::{HostValue, MAX_SAFE_INTEGER};

/// 호스트 함수 인자 변환 한도(API 인자는 작다).
const ARG_MAX_DEPTH: usize = 16;
const ARG_MAX_ITEMS: usize = 10_000;
const ARG_MAX_STRING: usize = 1024 * 1024;

/// 잡을 수 없는 API 오류의 `name`.
const API_ERROR: &str = "SandboxApiError";

/// 호스트 함수가 쓰는 상태.
struct State {
    phase: Phase,
    plan: Option<PlanBuilder>,
    after: Option<AfterBuilder>,
    api_error: Option<String>,
    emit_limit: Option<usize>,
    logs: Vec<LogLine>,
    log_bytes: usize,
    log_dropped: bool,
}

/// Rust 만 쥐는 JS 값(런타임보다 먼저 버린다).
struct Handles {
    main: Persistent<Object<'static>>,
    api: Persistent<Object<'static>>,
    uint8: Persistent<Function<'static>>,
    arraybuffer: Persistent<Function<'static>>,
    date: Persistent<Function<'static>>,
    date_to_iso: Persistent<Function<'static>>,
}

/// 출력 스키마(테이블 이름·열 이름, 차례 그대로).
struct Compiled {
    names: Vec<String>,
    columns: Vec<Vec<String>>,
}

pub(super) fn run(
    source: String,
    config: SandboxConfig,
    control: RunControl,
    init: mpsc::Sender<Result<Phases, SandboxError>>,
    requests: mpsc::Receiver<Request>,
    responses: mpsc::Sender<Response>,
) {
    let outcome = std::panic::catch_unwind(AssertUnwindSafe(|| serve(source, config, &control, &init, requests, responses)));
    if let Err(p) = outcome {
        // 받는 쪽이 이미 init 을 받았으면 이 send 는 무시된다(요청 쪽은 채널이 닫혀 Engine 오류를 본다)
        let _ = init.send(Err(SandboxError::Engine(panic_text(&p))));
    }
}

fn serve(
    source: String,
    config: SandboxConfig,
    control: &RunControl,
    init: &mpsc::Sender<Result<Phases, SandboxError>>,
    requests: mpsc::Receiver<Request>,
    responses: mpsc::Sender<Response>,
) {
    let state = Rc::new(RefCell::new(State {
        phase: Phase::Load,
        plan: None,
        after: None,
        api_error: None,
        emit_limit: None,
        logs: Vec::new(),
        log_bytes: 0,
        log_dropped: false,
    }));
    let rt = match make_runtime(config.limits.clamped(), control) {
        Ok(rt) => rt,
        Err(e) => {
            let _ = init.send(Err(SandboxError::Engine(e.message)));
            return;
        }
    };
    let blocked = Rc::new(Cell::new(false));
    rt.set_loader(DenyImports(blocked.clone()), DenyImports(blocked.clone()));
    let context = match Context::full(&rt) {
        Ok(c) => c,
        Err(e) => {
            let _ = init.send(Err(SandboxError::Engine(format!("could not create the JS context: {e}"))));
            return;
        }
    };
    let mut w = Worker { rt: &rt, context: &context, control, state, config, handles: None, compiled: None, options: Vec::new(), blocked };

    control.start();
    let loaded = w.load(&source);
    let loaded = w.finish_call(Phase::Load, loaded);
    match loaded {
        Ok(p) => {
            if init.send(Ok(p)).is_err() {
                return;
            }
        }
        Err(e) => {
            let _ = init.send(Err(e));
            w.handles = None;
            return;
        }
    }

    while let Ok(req) = requests.recv() {
        let resp = match req {
            Request::Plan(input) => Response::Plan(w.call(Phase::Plan, |w| w.plan(&input))),
            Request::SetOutput(schema) => Response::Unit(w.set_output(schema)),
            Request::Hook(phase) => Response::Rows(w.call(phase, |w| w.hook(phase))),
            Request::Transform(batch) => Response::Rows(w.call(Phase::Transform, |w| w.transform(batch))),
            Request::After => Response::After(w.call(Phase::After, |w| w.after())),
            Request::Logs => Response::Logs(std::mem::take(&mut w.state.borrow_mut().logs)),
        };
        if responses.send(resp).is_err() {
            break;
        }
    }
    // Persistent 는 런타임보다 먼저(남으면 런타임을 닫을 때 프로세스가 죽는다)
    w.handles = None;
}

struct Worker<'a> {
    rt: &'a Runtime,
    context: &'a Context,
    control: &'a RunControl,
    state: Rc<RefCell<State>>,
    config: SandboxConfig,
    handles: Option<Handles>,
    compiled: Option<Compiled>,
    options: Vec<(String, super::OptionValue)>,
    blocked: Rc<Cell<bool>>,
}

impl Worker<'_> {
    /// 단계 호출 하나: 멈춘 샌드박스 거절 → 한도 새로 시작 → 실행 → 남은 Promise 작업 → 오류 분류.
    fn call<T>(&mut self, phase: Phase, f: impl FnOnce(&mut Self) -> Result<T, Raw>) -> Result<T, SandboxError> {
        if let Some(r) = self.control.stop_reason() {
            return Err(stopped(phase, r));
        }
        if self.handles.is_none() {
            return Err(SandboxError::Engine("the sandbox is not loaded".into()));
        }
        {
            let mut s = self.state.borrow_mut();
            s.phase = phase;
            s.api_error = None;
            s.emit_limit = None;
        }
        self.blocked.set(false);
        self.control.start();
        let r = std::panic::catch_unwind(AssertUnwindSafe(|| f(self))).unwrap_or_else(|p| Err(Raw::Engine(panic_text(&p))));
        self.finish_call(phase, r)
    }

    fn finish_call<T>(&mut self, phase: Phase, r: Result<T, Raw>) -> Result<T, SandboxError> {
        // Promise 작업(async 단계·then). 런타임을 빌리므로 컨텍스트 밖에서.
        let r = match r {
            Ok(v) => self.drain_jobs().map(|_| v),
            Err(e) => Err(e),
        };
        let (api, limit, import) = {
            let mut s = self.state.borrow_mut();
            s.plan = None;
            s.after = None;
            (s.api_error.take(), s.emit_limit.take(), self.blocked.get())
        };
        let r = match r {
            Ok(v) => Ok(v),
            Err(Raw::Sandbox(e)) => Err(*e),
            Err(Raw::Engine(m)) => Err(SandboxError::Engine(m)),
            Err(Raw::Script(e)) => Err(classify(phase, *e, self.control)),
        };
        // 스크립트가 잡을 수 없는 오류를 받았는데 끝은 다른 오류로 났거나(또는 정상으로 끝났으면) 그것을 앞세운다
        if let Some(r) = self.control.stop_reason() {
            return Err(stopped(phase, r));
        }
        if let Some(cap) = limit {
            return Err(SandboxError::Limit { phase, limit: Limit::Emits(cap) });
        }
        if let Some(message) = api {
            let (line, column) = match &r {
                Err(SandboxError::Script { error, .. }) | Err(SandboxError::Syntax(error)) => (error.line, error.column),
                Err(SandboxError::Api { line, column, .. }) => (*line, *column),
                _ => (None, None),
            };
            return Err(SandboxError::Api { phase, message, line, column });
        }
        if import && r.is_err() {
            let (line, column) = match &r {
                Err(SandboxError::Script { error, .. }) | Err(SandboxError::Syntax(error)) => (error.line, error.column),
                _ => (None, None),
            };
            return Err(SandboxError::Api { phase, message: "import is not available in sandbox scripts".into(), line, column });
        }
        r
    }

    fn drain_jobs(&self) -> Result<(), Raw> {
        loop {
            if self.control.stop_reason().is_some() {
                return Ok(()); // finish_call 이 까닭을 본다
            }
            match self.rt.execute_pending_job() {
                Ok(true) => continue,
                Ok(false) => return Ok(()),
                Err(_) => {
                    return Err(self.context.with(|ctx| {
                        let v = ctx.catch();
                        let e = match v.clone().into_object().and_then(Exception::from_object) {
                            Some(ex) => CaughtError::Exception(ex),
                            None => CaughtError::Value(v),
                        };
                        Raw::script(caught(e, self.control, &self.config.file_name))
                    }));
                }
            }
        }
    }

    // ── 읽기 ──

    fn load(&mut self, source: &str) -> Result<Phases, Raw> {
        let file = self.config.file_name.clone();
        let control = self.control;
        let state = self.state.clone();
        let (now, info) = (self.config.now.clone(), self.config.info.clone());
        let (handles, phases) = self.context.with(|ctx| -> Result<(Handles, Phases), Raw> {
            let js = |e: rquickjs::Error| Raw::script(caught(CaughtError::from_error(&ctx, e), control, &file));
            // 머리글이 전역을 바꾸기 전에 진짜 생성자를 쥔다
            let g = ctx.globals();
            let date: Function = g.get("Date").map_err(js)?;
            let date_proto: Object = date.get("prototype").map_err(js)?;
            let date_to_iso: Function = date_proto.get("toISOString").map_err(js)?;
            let uint8: Function = g.get("Uint8Array").map_err(js)?;
            let arraybuffer: Function = g.get("ArrayBuffer").map_err(js)?;
            let native = natives(&ctx, &state).map_err(js)?;
            let cfg = Object::new(ctx.clone()).map_err(js)?;
            cfg.set("now", now.as_str()).map_err(js)?;
            cfg.set("info", host_to_js(&ctx, &info).map_err(js)?).map_err(js)?;
            let mut o = EvalOptions::default();
            o.strict = true;
            o.global = true;
            o.filename = Some("<sandbox>".into());
            let prelude: Function = ctx.eval_with_options(include_str!("prelude.js").as_bytes().to_vec(), o).map_err(|e| {
                Raw::Engine(format!("sandbox prelude: {}", caught(CaughtError::from_error(&ctx, e), control, "<sandbox>")))
            })?;
            let api: Object = prelude.call((native, cfg)).map_err(|e| {
                Raw::Engine(format!("sandbox prelude: {}", caught(CaughtError::from_error(&ctx, e), control, "<sandbox>")))
            })?;
            // 모듈 판정은 줄 첫머리의 import/export 만 본다. `let n = 0; export default …`처럼 한 줄에 쓴 것은 일반 스크립트
            // 컴파일이 구문 오류("unsupported keyword: export")를 내므로 그때 모듈로 다시 읽는다(컴파일 오류라 실행된 코드가 없다).
            let main = if crate::module::is_module_source(source) {
                eval_module(&ctx, source, &file, control)?
            } else {
                match eval_script(&ctx, source, &file, control) {
                    Err(Raw::Script(e)) if e.message.contains("unsupported keyword: export") || e.message.contains("unsupported keyword: import") => {
                        eval_module(&ctx, source, &file, control)?
                    }
                    other => other?,
                }
            };
            let pick: Function = api.get("fn").map_err(js)?;
            let has = |name: &str| -> Result<bool, Raw> {
                let f: Value = pick.call((main.clone(), name)).map_err(js)?;
                Ok(f.is_function())
            };
            let phases = Phases { plan: has("plan")?, begin: has("begin")?, transform: has("transform")?, end: has("end")?, after: has("after")? };
            let handles = Handles {
                main: Persistent::save(&ctx, main),
                api: Persistent::save(&ctx, api),
                uint8: Persistent::save(&ctx, uint8),
                arraybuffer: Persistent::save(&ctx, arraybuffer),
                date: Persistent::save(&ctx, date),
                date_to_iso: Persistent::save(&ctx, date_to_iso),
            };
            Ok((handles, phases))
        })?;
        self.handles = Some(handles);
        Ok(phases)
    }

    // ── 단계 ──

    /// 단계 함수를 부른다(없으면 `None`). 돌려준 값이 Promise 면 끝날 때까지 작업을 돌린다.
    fn invoke<'js>(&self, ctx: &Ctx<'js>, name: &str, args: Vec<Value<'js>>) -> Result<Option<Value<'js>>, Raw> {
        let file = &self.config.file_name;
        let h = self.handles.as_ref().ok_or_else(|| Raw::Engine("not loaded".into()))?;
        let main = h.main.clone().restore(ctx).map_err(|e| Raw::Engine(e.to_string()))?;
        let api = h.api.clone().restore(ctx).map_err(|e| Raw::Engine(e.to_string()))?;
        let js = |e: rquickjs::Error| Raw::script(caught(CaughtError::from_error(ctx, e), self.control, file));
        let pick: Function = api.get("fn").map_err(js)?;
        let f: Value = pick.call((main.clone(), name)).map_err(js)?;
        let Some(f) = f.into_function() else { return Ok(None) };
        let mut a = rquickjs::function::Args::new(ctx.clone(), args.len());
        a.this(main).map_err(js)?;
        for v in args {
            a.push_arg(v).map_err(js)?;
        }
        let ret: Value = f.call_arg(a).map_err(js)?;
        if let Some(p) = ret.as_promise() {
            loop {
                match p.state() {
                    PromiseState::Resolved => break,
                    PromiseState::Rejected => {
                        let r: rquickjs::Result<()> = p.result::<Value>().map(|r| r.map(|_| ())).unwrap_or(Ok(()));
                        r.map_err(js)?;
                        break;
                    }
                    PromiseState::Pending => {
                        if self.control.stop_reason().is_some() {
                            return Err(Raw::Engine("stopped".into()));
                        }
                        if !ctx.execute_pending_job() {
                            return Err(Raw::sandbox(SandboxError::Api {
                                phase: self.state.borrow().phase,
                                message: format!("{name}() returned a promise that never settles"),
                                line: None,
                                column: None,
                            }));
                        }
                    }
                }
            }
        }
        Ok(Some(ret))
    }

    fn api<'js>(&self, ctx: &Ctx<'js>) -> Result<Object<'js>, Raw> {
        let h = self.handles.as_ref().ok_or_else(|| Raw::Engine("not loaded".into()))?;
        h.api.clone().restore(ctx).map_err(|e| Raw::Engine(e.to_string()))
    }

    fn api_call<'js, R: rquickjs::FromJs<'js>>(&self, ctx: &Ctx<'js>, name: &str, args: impl rquickjs::function::IntoArgs<'js>) -> Result<R, Raw> {
        let api = self.api(ctx)?;
        let f: Function = api.get(name).map_err(|e| Raw::Engine(e.to_string()))?;
        f.call(args).map_err(|e| Raw::script(caught(CaughtError::from_error(ctx, e), self.control, &self.config.file_name)))
    }

    fn plan(&mut self, input: &PlanInput) -> Result<ImportPlan, Raw> {
        self.state.borrow_mut().plan = Some(PlanBuilder::new(input));
        self.context.with(|ctx| -> Result<(), Raw> {
            let js = |e: rquickjs::Error| Raw::Engine(e.to_string());
            let target = host_to_js(&ctx, &target_value(&input.target)).map_err(js)?;
            let package = host_to_js(&ctx, &package_value(&input.package)).map_err(js)?;
            let answers = host_to_js(&ctx, &options_value(&input.options)).map_err(js)?;
            let pctx: Value = self.api_call(&ctx, "planCtx", (target, package, answers))?;
            self.invoke(&ctx, "plan", vec![pctx])?;
            Ok(())
        })?;
        let builder = self.state.borrow_mut().plan.take().ok_or_else(|| Raw::Engine("plan state lost".into()))?;
        let plan = builder.finish().map_err(|m| Raw::sandbox(SandboxError::Api { phase: Phase::Plan, message: m, line: None, column: None }))?;
        // 다음 단계의 ctx.options
        self.options = plan.options.clone();
        let opts = options_value(&self.options);
        self.context.with(|ctx| -> Result<(), Raw> {
            let v = host_to_js(&ctx, &opts).map_err(|e| Raw::Engine(e.to_string()))?;
            self.api_call::<()>(&ctx, "setOptions", (v,))
        })?;
        Ok(plan)
    }

    fn set_output(&mut self, schema: OutputSchema) -> Result<(), SandboxError> {
        let names: Vec<String> = schema.tables.iter().map(|t| t.name.clone()).collect();
        let r = self.context.with(|ctx| -> Result<(), Raw> {
            let arr = Array::new(ctx.clone()).map_err(|e| Raw::Engine(e.to_string()))?;
            for (i, n) in names.iter().enumerate() {
                arr.set(i, n.as_str()).map_err(|e| Raw::Engine(e.to_string()))?;
            }
            self.api_call::<()>(&ctx, "setOutput", (arr,))
        });
        match r {
            Ok(()) => {
                self.compiled = Some(Compiled { names, columns: schema.tables.into_iter().map(|t| t.columns).collect() });
                Ok(())
            }
            Err(Raw::Sandbox(e)) => Err(*e),
            Err(Raw::Engine(m)) => Err(SandboxError::Engine(m)),
            Err(Raw::Script(e)) => Err(SandboxError::Engine(e.message)),
        }
    }

    fn emits_phase(&self, phase: Phase, cap: usize, call: impl for<'js> FnOnce(&Self, &Ctx<'js>, Value<'js>) -> Result<bool, Raw>) -> Result<Vec<EmittedRow>, Raw> {
        if self.compiled.is_none() {
            return Err(Raw::sandbox(SandboxError::Input(format!("{}: call set_output (the tables ctx.emit may write) first", phase.name()))));
        }
        self.context.with(|ctx| -> Result<Vec<EmittedRow>, Raw> {
            self.api_call::<()>(&ctx, "beginEmits", (cap as f64,))?;
            let tctx: Value = self.api_call(&ctx, "transformCtx", ())?;
            let ran = call(self, &ctx, tctx);
            // 버퍼는 실패해도 비운다(앞의 오류가 먼저)
            let taken: Result<Array, Raw> = self.api_call(&ctx, "takeEmits", ());
            ran?;
            self.collect(&ctx, taken?, cap)
        })
    }

    fn hook(&mut self, phase: Phase) -> Result<Vec<EmittedRow>, Raw> {
        let name = phase.name();
        if self.compiled.is_none() {
            // emit 할 곳이 없어도 훅이 없으면 빈 결과
            let defined = self.context.with(|ctx| -> Result<bool, Raw> {
                let h = self.handles.as_ref().ok_or_else(|| Raw::Engine("not loaded".into()))?;
                let main = h.main.clone().restore(&ctx).map_err(|e| Raw::Engine(e.to_string()))?;
                let f: Value = self.api_call(&ctx, "fn", (main, name))?;
                Ok(f.is_function())
            })?;
            if !defined {
                return Ok(Vec::new());
            }
        }
        let cap = self.config.hook_emit_cap;
        self.emits_phase(phase, cap, |w, ctx, tctx| Ok(w.invoke(ctx, name, vec![tctx])?.is_some()))
    }

    fn transform(&mut self, batch: Batch) -> Result<Vec<EmittedRow>, Raw> {
        let cap = batch.rows.len().saturating_mul(self.config.emit_factor.max(1)).saturating_add(EMIT_SLACK);
        let out = self.emits_phase(Phase::Transform, cap, move |w, ctx, tctx| {
            let b = batch_to_js(ctx, batch).map_err(|e| Raw::Engine(format!("building the batch: {e}")))?;
            match w.invoke(ctx, "transform", vec![b, tctx])? {
                Some(_) => Ok(true),
                None => Err(Raw::sandbox(SandboxError::Api {
                    phase: Phase::Transform,
                    message: "the script has no transform(batch, ctx) function".into(),
                    line: None,
                    column: None,
                })),
            }
        })?;
        Ok(out)
    }

    fn after(&mut self) -> Result<Vec<AfterAction>, Raw> {
        let known: HashSet<String> = self.compiled.as_ref().map(|c| c.names.iter().cloned().collect()).unwrap_or_default();
        self.state.borrow_mut().after = Some(AfterBuilder::new(known));
        let r = self.context.with(|ctx| -> Result<(), Raw> {
            let actx: Value = self.api_call(&ctx, "afterCtx", ())?;
            self.invoke(&ctx, "after", vec![actx])?;
            Ok(())
        });
        let b = self.state.borrow_mut().after.take();
        r?;
        Ok(b.map(|b| b.actions).unwrap_or_default())
    }

    // ── emit 결과 읽기(묶음 끝에 한 번) ──

    fn collect<'js>(&self, ctx: &Ctx<'js>, taken: Array<'js>, cap: usize) -> Result<Vec<EmittedRow>, Raw> {
        let phase = self.state.borrow().phase;
        let bad = |m: String| Raw::sandbox(SandboxError::Api { phase, message: m, line: None, column: None });
        let eng = |e: rquickjs::Error| Raw::Engine(e.to_string());
        let compiled = self.compiled.as_ref().ok_or_else(|| Raw::Engine("no output schema".into()))?;
        let h = self.handles.as_ref().ok_or_else(|| Raw::Engine("not loaded".into()))?;
        let ctors = Ctors {
            uint8: h.uint8.clone().restore(ctx).map_err(eng)?,
            arraybuffer: h.arraybuffer.clone().restore(ctx).map_err(eng)?,
            date: h.date.clone().restore(ctx).map_err(eng)?,
            date_to_iso: h.date_to_iso.clone().restore(ctx).map_err(eng)?,
        };
        let tables: Array = taken.get(0).map_err(eng)?;
        let rows: Array = taken.get(1).map_err(eng)?;
        let n: f64 = taken.get(2).map_err(eng)?;
        let n = if n.is_finite() && n >= 0.0 { n as usize } else { 0 };
        if n > cap {
            return Err(Raw::sandbox(SandboxError::Limit { phase, limit: Limit::Emits(cap) }));
        }
        // 이름 비교는 Atom(엔진의 인턴 번호)으로 — 행마다 글을 만들지 않는다. 테이블별 열 표는 처음 쓸 때 만든다.
        let mut table_atoms: HashMap<Atom<'js>, usize> = HashMap::with_capacity(compiled.names.len());
        for (i, name) in compiled.names.iter().enumerate() {
            table_atoms.insert(Atom::from_str(ctx.clone(), name).map_err(eng)?, i);
        }
        let mut col_atoms: Vec<Option<HashMap<Atom<'js>, usize>>> = vec![None; compiled.names.len()];
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let table: Value = tables.get(i).map_err(eng)?;
            if !table.is_string() {
                return Err(bad(format!("emit #{i}: the emit buffer was tampered with")));
            }
            let atom = Atom::from_value(ctx.clone(), &table).map_err(eng)?;
            let Some(&ti) = table_atoms.get(&atom) else {
                let name = atom.to_string().unwrap_or_default();
                return Err(bad(format!("ctx.emit: unknown table {name:?}")));
            };
            let cols = match &mut col_atoms[ti] {
                Some(c) => c,
                slot => {
                    let mut m = HashMap::with_capacity(compiled.columns[ti].len());
                    for (j, c) in compiled.columns[ti].iter().enumerate() {
                        m.insert(Atom::from_str(ctx.clone(), c).map_err(eng)?, j);
                    }
                    slot.insert(m)
                }
            };
            let row: Value = rows.get(i).map_err(eng)?;
            let row = row.into_object().ok_or_else(|| bad(format!("emit #{i}: the emit buffer was tampered with")))?;
            let mut values: Vec<Option<RowValue>> = vec![None; compiled.columns[ti].len()];
            for p in row.props::<Atom, Value>() {
                let (k, v) = p.map_err(eng)?;
                let table = &compiled.names[ti];
                let Some(&ci) = cols.get(&k) else {
                    let k = k.to_string().unwrap_or_default();
                    return Err(bad(format!("ctx.emit({table:?}, row): unknown column {k:?}")));
                };
                let cell = cell_from_js(&ctors, v).map_err(|m| bad(format!("ctx.emit({table:?}, row): column {:?}: {m}", compiled.columns[ti][ci])))?;
                values[ci] = Some(cell);
            }
            out.push(EmittedRow { table: ti, values });
        }
        Ok(out)
    }
}

/// 단계 안 오류(분류 전).
enum Raw {
    Script(Box<ScriptError>),
    Sandbox(Box<SandboxError>),
    Engine(String),
}

impl Raw {
    fn script(e: ScriptError) -> Self {
        Raw::Script(Box::new(e))
    }

    fn sandbox(e: SandboxError) -> Self {
        Raw::Sandbox(Box::new(e))
    }
}

fn stopped(phase: Phase, r: StopReason) -> SandboxError {
    match r {
        StopReason::CpuTimeout => SandboxError::Limit { phase, limit: Limit::Cpu },
        StopReason::WallTimeout => SandboxError::Limit { phase, limit: Limit::Wall },
        StopReason::Cancelled | StopReason::Exit(_) => SandboxError::Cancelled { phase },
    }
}

fn classify(phase: Phase, e: ScriptError, control: &RunControl) -> SandboxError {
    if let Some(r) = control.stop_reason() {
        return stopped(phase, r);
    }
    match e.kind {
        ErrorKind::Syntax => SandboxError::Syntax(e),
        ErrorKind::Memory => SandboxError::Limit { phase, limit: Limit::Memory },
        ErrorKind::Stack => SandboxError::Limit { phase, limit: Limit::Stack },
        ErrorKind::Cancelled | ErrorKind::Exit(_) => SandboxError::Cancelled { phase },
        ErrorKind::Timeout => SandboxError::Limit { phase, limit: Limit::Wall },
        ErrorKind::CpuLimit => SandboxError::Limit { phase, limit: Limit::Cpu },
        ErrorKind::Engine | ErrorKind::HostPanic => SandboxError::Engine(e.message),
        ErrorKind::Exception | ErrorKind::Permission => {
            if phase == Phase::Load && e.message.starts_with("SyntaxError") {
                SandboxError::Syntax(ScriptError { kind: ErrorKind::Syntax, ..e })
            } else {
                SandboxError::Script { phase, error: e }
            }
        }
    }
}

// ── 스크립트 읽기 ──

/// 정식 꼴: ES 모듈 `export default { … }`. 기본 내보내기가 없으면 이름 붙은 내보내기 묶음(namespace).
fn eval_module<'js>(ctx: &Ctx<'js>, source: &str, file: &str, control: &RunControl) -> Result<Object<'js>, Raw> {
    let err = |e: rquickjs::Error| {
        let mut se = caught(CaughtError::from_error(ctx, e), control, file);
        if se.kind == ErrorKind::Exception && se.message.starts_with("SyntaxError") {
            se.kind = ErrorKind::Syntax;
        }
        Raw::script(se)
    };
    let declared = Module::declare(ctx.clone(), file, source.as_bytes().to_vec()).map_err(err)?;
    let (module, promise) = declared.eval().map_err(err)?;
    loop {
        match promise.state() {
            PromiseState::Resolved => break,
            PromiseState::Rejected => {
                let r: rquickjs::Result<()> = promise.result::<Value>().map(|r| r.map(|_| ())).unwrap_or(Ok(()));
                r.map_err(err)?;
                break;
            }
            PromiseState::Pending => {
                if control.stop_reason().is_some() {
                    return Err(Raw::Engine("stopped".into()));
                }
                if !ctx.execute_pending_job() {
                    return Err(Raw::sandbox(SandboxError::Api {
                        phase: Phase::Load,
                        message: "the module is still waiting (top-level await on a promise that never settles)".into(),
                        line: None,
                        column: None,
                    }));
                }
            }
        }
    }
    let ns = module.namespace().map_err(err)?;
    let default: Value = ns.get("default").map_err(err)?;
    if let Some(o) = default.as_object()
        && !default.is_function()
    {
        return Ok(o.clone());
    }
    if !default.is_undefined() {
        return Err(Raw::sandbox(SandboxError::Api {
            phase: Phase::Load,
            message: "export default must be an object { plan, transform, after }".into(),
            line: None,
            column: None,
        }));
    }
    Ok(ns)
}

/// 일반 스크립트(전역 함수 `plan`·`transform`·`after` …). sloppy 모드(lumi-script 와 같음).
fn eval_script<'js>(ctx: &Ctx<'js>, source: &str, file: &str, control: &RunControl) -> Result<Object<'js>, Raw> {
    let mut o = EvalOptions::default();
    o.strict = false;
    o.global = true;
    o.filename = Some(file.to_string());
    let r: rquickjs::Result<Value> = ctx.eval_with_options(source.as_bytes().to_vec(), o);
    r.map_err(|e| Raw::script(caught(CaughtError::from_error(ctx, e), control, file)))?;
    Ok(ctx.globals())
}

// ── import 거절 ──

struct DenyImports(Rc<Cell<bool>>);

impl Resolver for DenyImports {
    fn resolve<'js>(&mut self, ctx: &Ctx<'js>, _base: &str, name: &str, _attributes: Option<ImportAttributes<'js>>) -> rquickjs::Result<String> {
        self.0.set(true);
        Err(Exception::throw_message(ctx, &format!("import '{name}': import is not available in sandbox scripts")))
    }
}

impl Loader for DenyImports {
    fn load<'js>(&mut self, ctx: &Ctx<'js>, name: &str, _attributes: Option<ImportAttributes<'js>>) -> rquickjs::Result<Module<'js, Declared>> {
        self.0.set(true);
        Err(Exception::throw_message(ctx, &format!("import '{name}': import is not available in sandbox scripts")))
    }
}

// ── 호스트 함수 ──

/// 잡을 수 없는 오류(`name` = SandboxApiError)를 던진다. 스택에 스크립트 줄이 남는다.
fn throw_fatal(ctx: &Ctx<'_>, message: &str) -> rquickjs::Error {
    match Exception::from_message(ctx.clone(), message) {
        Ok(ex) => {
            let _ = ex.as_object().set("name", API_ERROR);
            let v = ex.into_value();
            // SAFETY: ctx 와 v 는 같은 런타임의 살아 있는 값이다. 잡을 수 없다는 표시만 단다(engine.rs 의 멈춤과 같은 길).
            unsafe { rquickjs::qjs::JS_SetUncatchableError(ctx.as_raw().as_ptr(), v.as_raw()) };
            ctx.throw(v)
        }
        Err(e) => e,
    }
}

type NativeFn = Box<dyn Fn(&mut State, &[HostValue]) -> Result<HostValue, String>>;

fn natives<'js>(ctx: &Ctx<'js>, state: &Rc<RefCell<State>>) -> rquickjs::Result<Object<'js>> {
    let native = Object::new(ctx.clone())?;
    let plan_only = |f: fn(&mut PlanBuilder, &[HostValue]) -> Result<(), String>, what: &'static str| -> NativeFn {
        Box::new(move |s: &mut State, a: &[HostValue]| {
            let b = s.plan.as_mut().filter(|_| s.phase == Phase::Plan).ok_or_else(|| format!("ctx.{what} can only be called during plan"))?;
            f(b, a).map(|_| HostValue::Undefined)
        })
    };
    let after_only = |f: fn(&mut AfterBuilder, &[HostValue]) -> Result<(), String>, what: &'static str| -> NativeFn {
        Box::new(move |s: &mut State, a: &[HostValue]| {
            let b = s.after.as_mut().filter(|_| s.phase == Phase::After).ok_or_else(|| format!("ctx.{what} can only be called during after"))?;
            f(b, a).map(|_| HostValue::Undefined)
        })
    };
    let mut table: Vec<(&str, NativeFn)> = vec![
        ("include", plan_only(PlanBuilder::include, "include")),
        ("exclude", plan_only(PlanBuilder::exclude, "exclude")),
        ("onConflict", plan_only(PlanBuilder::on_conflict, "onConflict")),
        ("rename", plan_only(PlanBuilder::rename, "rename")),
        (
            "ask",
            Box::new(|s: &mut State, a: &[HostValue]| {
                let b = s.plan.as_mut().filter(|_| s.phase == Phase::Plan).ok_or("ctx.ask can only be called during plan")?;
                Ok(match b.ask(a)? {
                    super::OptionValue::Bool(v) => HostValue::Bool(v),
                    super::OptionValue::Text(t) => HostValue::Text(t),
                })
            }),
        ),
        ("resetSequences", after_only(AfterBuilder::reset_sequences, "resetSequences")),
        ("createIndexes", after_only(|b, _| b.simple(AfterAction::CreateIndexes), "createIndexes")),
        ("analyze", after_only(|b, _| b.simple(AfterAction::Analyze), "analyze")),
        ("openErd", after_only(AfterBuilder::open_erd, "openErd")),
        (
            "sql",
            Box::new(|s: &mut State, a: &[HostValue]| {
                match s.phase {
                    Phase::Plan => s.plan.as_mut().ok_or("ctx.sql: no plan")?.sql(a)?,
                    Phase::After => s.after.as_mut().ok_or("ctx.sql: no after")?.sql(a)?,
                    _ => return Err("ctx.sql can only be called during plan or after".into()),
                }
                Ok(HostValue::Undefined)
            }),
        ),
        (
            "note",
            Box::new(|s: &mut State, a: &[HostValue]| {
                match s.phase {
                    Phase::Plan => s.plan.as_mut().ok_or("ctx.note: no plan")?.note(a)?,
                    Phase::After => s.after.as_mut().ok_or("ctx.note: no after")?.note(a)?,
                    _ => return Err("ctx.note can only be called during plan or after".into()),
                }
                Ok(HostValue::Undefined)
            }),
        ),
    ];
    // apiError(message): 머리글이 찾은 잘못 쓰기
    table.push(("apiError", Box::new(|_: &mut State, a: &[HostValue]| Err(a.first().and_then(HostValue::as_str).unwrap_or("invalid API use").to_string()))));
    for (name, f) in table {
        let st = state.clone();
        let func = Function::new(ctx.clone(), move |ctx: Ctx<'js>, args: Rest<Value<'js>>| -> rquickjs::Result<Value<'js>> {
            let mut host = Vec::with_capacity(args.0.len());
            for v in args.0 {
                match arg_from_js(v, 0) {
                    Ok(h) => host.push(h),
                    Err(m) => {
                        st.borrow_mut().api_error = Some(m.clone());
                        return Err(throw_fatal(&ctx, &m));
                    }
                }
            }
            let r = f(&mut st.borrow_mut(), &host);
            match r {
                Ok(v) => host_to_js(&ctx, &v),
                Err(m) => {
                    st.borrow_mut().api_error = Some(m.clone());
                    Err(throw_fatal(&ctx, &m))
                }
            }
        })?
        .with_name(name)?;
        native.set(name, func)?;
    }
    // emitLimit(cap)
    let st = state.clone();
    let f = Function::new(ctx.clone(), move |ctx: Ctx<'js>, cap: f64| -> rquickjs::Result<()> {
        let cap = if cap.is_finite() && cap >= 0.0 { cap as usize } else { 0 };
        st.borrow_mut().emit_limit = Some(cap);
        Err(throw_fatal(&ctx, &format!("ctx.emit: more than {cap} rows emitted in one call")))
    })?
    .with_name("emitLimit")?;
    native.set("emitLimit", f)?;
    // log(level, text)
    let st = state.clone();
    let f = Function::new(ctx.clone(), move |level: String, text: String| {
        let mut s = st.borrow_mut();
        if s.log_dropped {
            return;
        }
        let phase = s.phase;
        if s.logs.len() >= MAX_LOG_LINES || s.log_bytes + text.len() > MAX_LOG_BYTES {
            s.log_dropped = true;
            s.logs.push(LogLine { phase, level: LogLevel::Warn, text: "… more console output was dropped".into() });
            return;
        }
        s.log_bytes += text.len();
        let level = match level.as_str() {
            "info" => LogLevel::Info,
            "warn" => LogLevel::Warn,
            "error" => LogLevel::Error,
            _ => LogLevel::Log,
        };
        s.logs.push(LogLine { phase, level, text });
    })?
    .with_name("log")?;
    native.set("log", f)?;
    Ok(native)
}

/// API 인자 JS → 호스트 값(작은 값만: 깊이·개수·길이 한도). 함수·심벌·특수 객체는 거절.
fn arg_from_js(v: Value<'_>, depth: usize) -> Result<HostValue, String> {
    if depth > ARG_MAX_DEPTH {
        return Err("argument is nested too deeply (or circular)".into());
    }
    if v.is_undefined() {
        return Ok(HostValue::Undefined);
    }
    if v.is_null() {
        return Ok(HostValue::Null);
    }
    if let Some(b) = v.as_bool() {
        return Ok(HostValue::Bool(b));
    }
    if let Some(i) = v.as_int() {
        return Ok(HostValue::Int(i64::from(i)));
    }
    if let Some(f) = v.as_float() {
        return Ok(if f.fract() == 0.0 && f.abs() <= MAX_SAFE_INTEGER as f64 { HostValue::Int(f as i64) } else { HostValue::Float(f) });
    }
    if let Some(s) = v.as_string() {
        let s = s.to_string().map_err(|e| e.to_string())?;
        if s.len() > ARG_MAX_STRING {
            return Err(format!("string argument is longer than {ARG_MAX_STRING} bytes"));
        }
        return Ok(HostValue::Text(s));
    }
    if v.is_function() || v.is_symbol() || v.is_big_int() {
        return Err(format!("unsupported argument type {}", v.type_name()));
    }
    if v.is_array() {
        let arr = v.into_array().ok_or("bad array")?;
        if arr.len() > ARG_MAX_ITEMS {
            return Err(format!("array argument has more than {ARG_MAX_ITEMS} items"));
        }
        let mut out = Vec::with_capacity(arr.len());
        for x in arr.iter::<Value>() {
            out.push(arg_from_js(x.map_err(|e| e.to_string())?, depth + 1)?);
        }
        return Ok(HostValue::Array(out));
    }
    let obj = v.into_object().ok_or("unsupported argument")?;
    let mut fields = Vec::new();
    for p in obj.props::<String, Value>() {
        let (k, x) = p.map_err(|e| e.to_string())?;
        if fields.len() >= ARG_MAX_ITEMS {
            return Err(format!("object argument has more than {ARG_MAX_ITEMS} fields"));
        }
        if x.is_function() {
            continue;
        }
        fields.push((k, arg_from_js(x, depth + 1)?));
    }
    Ok(HostValue::Object(fields))
}

/// 호스트 값 → JS(ctx 자료). `Decimal`은 글, `Date`는 ISO 글, `Bytes`는 Uint8Array.
fn host_to_js<'js>(ctx: &Ctx<'js>, v: &HostValue) -> rquickjs::Result<Value<'js>> {
    Ok(match v {
        HostValue::Undefined => Value::new_undefined(ctx.clone()),
        HostValue::Null => Value::new_null(ctx.clone()),
        HostValue::Bool(b) => Value::new_bool(ctx.clone(), *b),
        HostValue::Int(i) | HostValue::BigInt(i) => Value::new_number(ctx.clone(), *i as f64),
        HostValue::Float(f) => Value::new_float(ctx.clone(), *f),
        HostValue::Text(s) => rquickjs::String::from_str(ctx.clone(), s)?.into_value(),
        HostValue::Bytes(b) => TypedArray::<u8>::new(ctx.clone(), b.clone())?.into_value(),
        HostValue::Decimal(d) => rquickjs::String::from_str(ctx.clone(), &d.to_string())?.into_value(),
        HostValue::Date(ms) => {
            let text = chrono::DateTime::from_timestamp_millis(*ms as i64).map(|d| d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()).unwrap_or_default();
            rquickjs::String::from_str(ctx.clone(), &text)?.into_value()
        }
        HostValue::Array(items) => {
            let arr = Array::new(ctx.clone())?;
            for (i, x) in items.iter().enumerate() {
                arr.set(i, host_to_js(ctx, x)?)?;
            }
            arr.into_value()
        }
        HostValue::Object(fields) => {
            let o = Object::new(ctx.clone())?;
            for (k, x) in fields {
                o.prop(k.as_str(), Property::from(host_to_js(ctx, x)?).writable().enumerable().configurable())?;
            }
            o.into_value()
        }
    })
}

// ── 행 변환 ──

fn cell_to_js<'js>(ctx: &Ctx<'js>, v: RowValue) -> rquickjs::Result<Value<'js>> {
    Ok(match v {
        RowValue::Null => Value::new_null(ctx.clone()),
        RowValue::Bool(b) => Value::new_bool(ctx.clone(), b),
        RowValue::Int(i) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&i) => Value::new_number(ctx.clone(), i as f64),
        RowValue::Int(i) => Value::new_big_int(ctx.clone(), i)?,
        RowValue::Float(f) => Value::new_float(ctx.clone(), f),
        RowValue::Text(s) => rquickjs::String::from_str(ctx.clone(), &s)?.into_value(),
        RowValue::Bytes(b) => TypedArray::<u8>::new(ctx.clone(), b)?.into_value(),
    })
}

/// 묶음 → `{ table, columns, rows: [{열: 값}, …] }`. 열 이름은 Atom 으로 한 번만 만든다. 행 칸은 정의(define)로 넣는다 —
/// 스크립트가 `Object.prototype`에 세터를 달아도 칸이 행 자기 것으로 들어간다.
fn batch_to_js<'js>(ctx: &Ctx<'js>, batch: Batch) -> rquickjs::Result<Value<'js>> {
    let b = Object::new(ctx.clone())?;
    b.prop("table", Property::from(batch.table.as_str()).enumerable())?;
    let cols = Array::new(ctx.clone())?;
    let mut atoms = Vec::with_capacity(batch.columns.len());
    for (i, c) in batch.columns.iter().enumerate() {
        cols.set(i, c.as_str())?;
        atoms.push(Atom::from_str(ctx.clone(), c)?);
    }
    let rows = Array::new(ctx.clone())?;
    for (i, r) in batch.rows.into_iter().enumerate() {
        let o = Object::new(ctx.clone())?;
        for (j, v) in r.into_iter().enumerate() {
            o.prop(atoms[j].clone(), Property::from(cell_to_js(ctx, v)?).writable().enumerable().configurable())?;
        }
        rows.set(i, o)?;
    }
    let freeze: Function = ctx.globals().get::<_, Object>("Object")?.get("freeze")?;
    let cols: Value = freeze.call((cols,))?;
    b.prop("columns", Property::from(cols).enumerable())?;
    b.prop("rows", Property::from(rows).writable().enumerable())?;
    Ok(b.into_value())
}

struct Ctors<'js> {
    uint8: Function<'js>,
    arraybuffer: Function<'js>,
    date: Function<'js>,
    date_to_iso: Function<'js>,
}

/// `emit` 칸 값 → 행 값. 숫자: 안전 범위 정수 → Int, 그 밖 → Float. BigInt → Int(i64 범위). Uint8Array·ArrayBuffer → Bytes,
/// Date → ISO 글. 객체·배열·함수·심벌은 거절(JSON 열이면 `JSON.stringify`).
fn cell_from_js<'js>(ctors: &Ctors<'js>, v: Value<'js>) -> Result<RowValue, String> {
    if v.is_undefined() || v.is_null() {
        return Ok(RowValue::Null);
    }
    if let Some(b) = v.as_bool() {
        return Ok(RowValue::Bool(b));
    }
    if let Some(i) = v.as_int() {
        return Ok(RowValue::Int(i64::from(i)));
    }
    if let Some(f) = v.as_float() {
        return Ok(if f.fract() == 0.0 && f.abs() <= MAX_SAFE_INTEGER as f64 { RowValue::Int(f as i64) } else { RowValue::Float(f) });
    }
    if let Some(s) = v.as_string() {
        return s.to_string().map(RowValue::Text).map_err(|e| e.to_string());
    }
    if v.is_big_int() {
        let text: rquickjs::convert::Coerced<String> = v.get().map_err(|e| e.to_string())?;
        return text.0.parse::<i64>().map(RowValue::Int).map_err(|_| "BigInt is out of the 64-bit integer range".into());
    }
    if v.is_function() || v.is_symbol() || v.is_array() {
        return Err(format!("a {} cannot be stored (use JSON.stringify for JSON columns)", v.type_name()));
    }
    let Some(obj) = v.into_object() else { return Err("unsupported value".into()) };
    if obj.is_instance_of(&ctors.uint8) {
        let ta = TypedArray::<u8>::from_object(obj).map_err(|e| e.to_string())?;
        // SAFETY: 곧바로 복사한다(그사이 이 스레드는 JS 를 돌리지 않는다).
        return Ok(RowValue::Bytes(unsafe { ta.as_bytes() }.map(<[u8]>::to_vec).unwrap_or_default()));
    }
    if obj.is_instance_of(&ctors.arraybuffer) {
        let ab = rquickjs::ArrayBuffer::from_object(obj).ok_or("bad ArrayBuffer")?;
        // SAFETY: 위와 같다.
        return Ok(RowValue::Bytes(unsafe { ab.as_bytes() }.map(<[u8]>::to_vec).unwrap_or_default()));
    }
    if obj.is_instance_of(&ctors.date) {
        let s: rquickjs::Result<String> = ctors.date_to_iso.call((This(obj),));
        return s.map(RowValue::Text).map_err(|_| "invalid Date".to_string());
    }
    Err("an object cannot be stored (use JSON.stringify for JSON columns)".into())
}

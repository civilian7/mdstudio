//! rquickjs 위의 실행: 전용 스레드, 런타임 한도·인터럽트, 호스트 모듈 설치, 값 변환, 오류 위치.
//! rquickjs 타입은 이 파일 밖으로 나가지 않는다(docs/26 6.1).

use std::cell::RefCell;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::str::FromStr as _;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use rquickjs::context::EvalOptions;
use rquickjs::function::Rest;
use rquickjs::{
    Array, ArrayBuffer, CaughtError, Constructor, Context, Ctx, Exception, Function, Module, Object, Runtime, TypedArray, Value,
};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::control::{Limits, RunControl, StopReason, THREAD_STACK};
use crate::error::{ErrorKind, HostError, ScriptError, location_in_stack};
use crate::module::{ModuleSource, is_module_source};
use crate::value::{HostValue, MAX_SAFE_INTEGER};

/// 출력 단계.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Log,
    Info,
    Warn,
    Error,
}

/// `console.*`·`progress()` 받는 곳(앱 출력 탭, CLI stdout/stderr). 스크립트 스레드에서 불린다.
pub trait Output: Send + Sync {
    fn print(&self, level: Level, text: &str);
    /// `console.*`를 부른 스크립트 줄(1부터, 모르면 0)과 함께. 기본은 [`Output::print`].
    fn print_at(&self, level: Level, text: &str, _line: u32) {
        self.print(level, text);
    }
    fn progress(&self, _done: f64, _total: Option<f64>, _text: Option<&str>) {}
}

/// 호스트 함수가 받는 문맥.
pub struct CallCx<'a> {
    pub control: &'a RunControl,
    pub output: &'a dyn Output,
}

/// 호스트 함수(스크립트 스레드에서만 불린다. `Send`가 아니어도 된다).
pub type HostFn = Box<dyn Fn(&CallCx<'_>, Vec<HostValue>) -> Result<HostValue, HostError>>;

/// 호스트 모듈(DB·리포트 …). 스크립트 스레드로 옮겨져 [`HostModule::install`]이 불린다.
pub trait HostModule: Send {
    fn install(self: Box<Self>, m: &mut ModuleBuilder);
}

/// 모듈이 등록하는 것: 이름 붙은 호스트 함수, JS 머리글(`(function (native, lumi) { … })` 꼴, strict),
/// 실행이 끝날 때(정상·오류·취소) 부를 정리 함수.
pub struct ModuleBuilder {
    name: String,
    functions: Vec<(String, HostFn)>,
    prelude: Option<String>,
    finish: Vec<Finisher>,
    scrubbers: Vec<Scrubber>,
    module_source: Option<Box<dyn ModuleSource>>,
}

/// 실행이 끝날 때 부르는 정리 함수.
type Finisher = Box<dyn FnOnce(&dyn Output)>;

/// 출력 글 가리개(비밀 값 → 표시 이름). `console.*`·`progress` 글과 실행 오류 문구·스택에 차례로 건다.
pub type Scrubber = Box<dyn Fn(&str) -> String>;

type Scrubbers = Rc<RefCell<Vec<Scrubber>>>;

fn scrub_all(scrubbers: &Scrubbers, text: &str) -> String {
    let list = scrubbers.borrow();
    if list.is_empty() {
        return text.to_string();
    }
    list.iter().fold(text.to_string(), |t, f| f(&t))
}

impl ModuleBuilder {
    fn new(name: &str) -> Self {
        Self { name: name.to_string(), functions: Vec::new(), prelude: None, finish: Vec::new(), scrubbers: Vec::new(), module_source: None }
    }

    /// ES 모듈(`import`) 이름 풀기·읽기. 여러 모듈이 주면 처음 것만 쓴다. 없으면 `import`가 "모듈을 읽을 수 없음" 오류다.
    pub fn module_source(&mut self, source: impl ModuleSource + 'static) -> &mut Self {
        if self.module_source.is_none() {
            self.module_source = Some(Box::new(source));
        }
        self
    }

    /// 출력 가리개를 단다(비밀 값을 `console.log`·오류 문구에서 가린다). 스크립트 스레드에서만 불린다.
    pub fn scrub(&mut self, f: impl Fn(&str) -> String + 'static) -> &mut Self {
        self.scrubbers.push(Box::new(f));
        self
    }

    /// 머리글에 `native.<name>`으로 보이는 함수.
    pub fn function(
        &mut self,
        name: &str,
        f: impl Fn(&CallCx<'_>, Vec<HostValue>) -> Result<HostValue, HostError> + 'static,
    ) -> &mut Self {
        self.functions.push((name.to_string(), Box::new(f)));
        self
    }

    /// JS 머리글. 돌려준 값은 쓰지 않는다. 전역은 `lumi.define(이름, 값)`으로 단다.
    pub fn prelude(&mut self, name: &str, source: impl Into<String>) -> &mut Self {
        self.name = name.to_string();
        self.prelude = Some(source.into());
        self
    }

    pub fn on_finish(&mut self, f: impl FnOnce(&dyn Output) + 'static) -> &mut Self {
        self.finish.push(Box::new(f));
        self
    }
}

/// 실행 하나.
pub struct ScriptJob {
    pub source: String,
    /// 오류 위치에 쓰는 파일 이름(보통 `월매출.js`).
    pub file_name: String,
    pub limits: Limits,
    pub modules: Vec<Box<dyn HostModule>>,
    pub output: Arc<dyn Output>,
}

/// 실행 중인 스크립트 손잡이.
pub struct RunHandle {
    control: RunControl,
    rx: mpsc::Receiver<Result<(), ScriptError>>,
    done: Option<Result<(), ScriptError>>,
}

impl RunHandle {
    pub fn control(&self) -> &RunControl {
        &self.control
    }

    /// 끝났으면 결과(한 번 꺼낸 뒤에도 같은 값).
    pub fn try_result(&mut self) -> Option<Result<(), ScriptError>> {
        if self.done.is_none() {
            match self.rx.try_recv() {
                Ok(r) => self.done = Some(r),
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.done = Some(Err(ScriptError::new(ErrorKind::Engine, "script thread ended without a result")))
                }
            }
        }
        self.done.clone()
    }

    /// 끝날 때까지 기다린다(UI 스레드에서 부르지 않는다).
    pub fn wait(mut self) -> Result<(), ScriptError> {
        if let Some(r) = self.done.take() {
            return r;
        }
        self.rx
            .recv()
            .unwrap_or_else(|_| Err(ScriptError::new(ErrorKind::Engine, "script thread ended without a result")))
    }
}

/// 전용 스레드(스택 8MB)에서 실행을 시작한다. 실행마다 새 런타임·컨텍스트다.
pub fn spawn(job: ScriptJob) -> RunHandle {
    let control = RunControl::new(job.limits);
    let (tx, rx) = mpsc::channel();
    let ctl = control.clone();
    let spawned = std::thread::Builder::new().name("lumi-script".into()).stack_size(THREAD_STACK).spawn(move || {
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| run_job(job, &ctl)))
            .unwrap_or_else(|p| Err(ScriptError::new(ErrorKind::HostPanic, panic_text(&p))));
        let _ = tx.send(result);
    });
    let mut handle = RunHandle { control, rx, done: None };
    if let Err(e) = spawned {
        handle.done = Some(Err(ScriptError::new(ErrorKind::Engine, format!("could not start the script thread: {e}"))));
    }
    handle
}

/// [`spawn`] 하고 기다린다(시험·CLI).
pub fn run_blocking(job: ScriptJob) -> Result<(), ScriptError> {
    spawn(job).wait()
}

pub(crate) fn panic_text(p: &Box<dyn std::any::Any + Send>) -> String {
    let what = p
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".into());
    format!("internal error in a host function: {what}")
}

/// 엔진 런타임(한도·인터럽트 포함). 설정은 컨텍스트에 들어가기 전에 한다(`ctx.with` 안에서 하면 패닉, docs/26 5.5).
pub(crate) fn make_runtime(limits: Limits, control: &RunControl) -> Result<Runtime, ScriptError> {
    let rt = Runtime::new().map_err(|e| ScriptError::new(ErrorKind::Engine, format!("could not create the JS runtime: {e}")))?;
    rt.set_memory_limit(limits.memory);
    rt.set_max_stack_size(limits.stack);
    let ctl = control.clone();
    rt.set_interrupt_handler(Some(Box::new(move || ctl.should_stop().is_some())));
    Ok(rt)
}

/// 변환에 쓰는 생성자들. 호스트 함수 클로저가 JS 값을 붙잡으면 GC 가 볼 수 없는 고리가 생겨 런타임을 닫을 때
/// 객체가 남는다(quickjs `gc_obj_list` 단언으로 프로세스가 죽는다). 그래서 생성자는 전역 객체의 숨은 칸에 두고
/// 호스트 함수가 불릴 때마다 꺼낸다.
const HIDDEN_DECIMAL: &str = "\u{1}lumi.Decimal";
const HIDDEN_DATE: &str = "\u{1}lumi.Date";
const HIDDEN_UINT8: &str = "\u{1}lumi.Uint8Array";
const HIDDEN_ARRAYBUFFER: &str = "\u{1}lumi.ArrayBuffer";

struct Shared<'js> {
    decimal: Option<Constructor<'js>>,
    date: Constructor<'js>,
    uint8: Function<'js>,
    arraybuffer: Function<'js>,
}

impl<'js> Shared<'js> {
    fn get(ctx: &Ctx<'js>) -> rquickjs::Result<Self> {
        let g = ctx.globals();
        Ok(Self {
            decimal: g.get::<_, Option<Constructor>>(HIDDEN_DECIMAL)?,
            date: g.get(HIDDEN_DATE)?,
            uint8: g.get(HIDDEN_UINT8)?,
            arraybuffer: g.get(HIDDEN_ARRAYBUFFER)?,
        })
    }
}

/// 전역 객체의 숨은 칸(열거·쓰기·지우기 안 됨)에 값을 둔다.
fn hide<'js>(ctx: &Ctx<'js>, key: &str, value: Value<'js>) -> rquickjs::Result<()> {
    let define: Function = ctx.eval("(o, k, v) => { Object.defineProperty(o, k, { value: v }) }")?;
    define.call::<_, Value>((ctx.globals(), key, value))?;
    Ok(())
}

fn run_job(job: ScriptJob, control: &RunControl) -> Result<(), ScriptError> {
    let ScriptJob { source, file_name, limits, modules, output } = job;
    let rt = make_runtime(limits.clamped(), control)?;
    // 모듈 등록은 컨텍스트 밖에서 먼저 한다: ES 모듈 로더는 런타임 설정이라 `ctx.with` 안에서 걸 수 없다(RefCell 패닉, docs/26 5.5).
    let mut finishers: Vec<Finisher> = Vec::new();
    let scrubbers: Scrubbers = Rc::new(RefCell::new(Vec::new()));
    let mut builders = Vec::with_capacity(modules.len());
    let mut module_source: Option<Box<dyn ModuleSource>> = None;
    for m in modules {
        let mut b = ModuleBuilder::new("module");
        m.install(&mut b);
        finishers.append(&mut b.finish);
        scrubbers.borrow_mut().append(&mut b.scrubbers);
        if module_source.is_none() {
            module_source = b.module_source.take();
        }
        builders.push(b);
    }
    if let Some(src) = module_source {
        let (resolver, loader) = crate::module::loader(src, control.clone(), &file_name);
        rt.set_loader(resolver, loader);
    }
    let context = Context::full(&rt).map_err(|e| ScriptError::new(ErrorKind::Engine, format!("could not create the JS context: {e}")))?;
    control.start();
    let as_module = is_module_source(&source);
    let result = context.with(|ctx| -> Result<(), ScriptError> {
        make_shared(&ctx).map_err(|e| engine_err(&ctx, e, &file_name))?;
        let core = install_core(&ctx, control, &output, &file_name, &scrubbers)?;
        for b in builders {
            install_module(&ctx, control, &output, &core, b, &file_name)?;
        }
        if as_module {
            return eval_module(&ctx, &source, &file_name, control);
        }
        let opts = {
            let mut o = EvalOptions::default();
            o.strict = false;
            o.global = true;
            o.filename = Some(file_name.clone());
            o
        };
        let r: rquickjs::Result<Value> = ctx.eval_with_options(source.as_bytes().to_vec(), opts);
        match CaughtError::catch(&ctx, r.map(|_| ())) {
            Ok(()) => Ok(()),
            Err(e) => Err(caught(e, control, &file_name)),
        }
    });
    // Promise 작업(then 콜백 등). 런타임을 빌리므로 컨텍스트 밖에서 돌린다(`ctx.with` 안이면 RefCell 패닉).
    let result = result.and_then(|_| run_pending_jobs(&rt, &context, control, &file_name));
    // 오류 문구·스택에 비밀 값이 섞였으면 가린다(정리 함수가 가리개 상태를 지우기 전에)
    let result = result.map_err(|mut e| {
        e.message = scrub_all(&scrubbers, &e.message);
        e.stack = e.stack.map(|s| scrub_all(&scrubbers, &s));
        e
    });
    // 정리(연결 닫기 등)는 성공·실패·취소 모두. 정리 중 패닉은 실행 결과를 덮지 않는다.
    for f in finishers {
        if std::panic::catch_unwind(AssertUnwindSafe(|| f(&*output))).is_err() {
            log::warn!("스크립트 정리 함수가 패닉함");
        }
    }
    // 실행이 멈췄으면(취소·한도) JS 가 예외를 잡고 정상으로 끝났어도 멈춘 것으로 본다.
    match (control.stop_reason(), result) {
        // exit(0): 스크립트가 스스로 성공으로 끝냈다
        (Some(StopReason::Exit(0)), _) => Ok(()),
        (Some(r), _) => Err(ScriptError::stopped(r)),
        (None, r) => r,
    }
}

/// 첫 스크립트를 ES 모듈로: 선언(구문 검사·`import` 풀기) → 평가 → 끝 Promise(동기 모듈은 곧바로 끝난다, top-level `await`이면 작업을 돌린다).
fn eval_module(ctx: &Ctx<'_>, source: &str, file: &str, control: &RunControl) -> Result<(), ScriptError> {
    let declared = Module::declare(ctx.clone(), file, source.as_bytes().to_vec());
    let declared = match CaughtError::catch(ctx, declared) {
        Ok(m) => m,
        Err(e) => {
            let mut err = caught(e, control, file);
            if err.kind == ErrorKind::Exception && err.message.starts_with("SyntaxError") {
                err.kind = ErrorKind::Syntax;
            }
            return Err(err);
        }
    };
    let evaluated = CaughtError::catch(ctx, declared.eval());
    let (_, promise) = match evaluated {
        Ok(v) => v,
        Err(e) => return Err(caught(e, control, file)),
    };
    loop {
        match promise.state() {
            rquickjs::promise::PromiseState::Resolved => return Ok(()),
            rquickjs::promise::PromiseState::Rejected => {
                let r: rquickjs::Result<()> = promise.result::<Value>().map(|r| r.map(|_| ())).unwrap_or(Ok(()));
                return match CaughtError::catch(ctx, r) {
                    Ok(()) => Ok(()),
                    Err(e) => Err(caught(e, control, file)),
                };
            }
            rquickjs::promise::PromiseState::Pending => {
                if let Some(r) = control.stop_reason() {
                    return Err(ScriptError::stopped(r));
                }
                if !ctx.execute_pending_job() {
                    return Err(ScriptError::new(ErrorKind::Exception, "the module is still waiting (top-level await on a promise that never settles)"));
                }
            }
        }
    }
}

fn run_pending_jobs(rt: &Runtime, context: &Context, control: &RunControl, file: &str) -> Result<(), ScriptError> {
    loop {
        match rt.execute_pending_job() {
            Ok(true) => continue,
            Ok(false) => return Ok(()),
            Err(_) => {
                return Err(context.with(|ctx| {
                    let v = ctx.catch();
                    let e = match v.clone().into_object().and_then(Exception::from_object) {
                        Some(ex) => CaughtError::Exception(ex),
                        None => CaughtError::Value(v),
                    };
                    caught(e, control, file)
                }));
            }
        }
    }
}

fn make_shared(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    let g = ctx.globals();
    hide(ctx, HIDDEN_DATE, g.get("Date")?)?;
    hide(ctx, HIDDEN_UINT8, g.get("Uint8Array")?)?;
    hide(ctx, HIDDEN_ARRAYBUFFER, g.get("ArrayBuffer")?)?;
    Ok(())
}

fn engine_err(ctx: &Ctx<'_>, e: rquickjs::Error, file: &str) -> ScriptError {
    match CaughtError::from_error(ctx, e) {
        CaughtError::Exception(ex) => exception_error(&ex, ErrorKind::Engine, file),
        other => ScriptError::new(ErrorKind::Engine, other.to_string()),
    }
}

pub(crate) fn caught(e: CaughtError<'_>, control: &RunControl, file: &str) -> ScriptError {
    if let Some(r) = control.stop_reason() {
        return ScriptError::stopped(r);
    }
    let mut err = match &e {
        CaughtError::Exception(ex) => exception_error(ex, ErrorKind::Exception, file),
        CaughtError::Value(v) => {
            let text = v
                .as_string()
                .and_then(|s| s.to_string().ok())
                .or_else(|| v.as_number().map(|n| n.to_string()))
                .unwrap_or_else(|| format!("uncaught {}", v.type_name()));
            ScriptError::new(ErrorKind::Exception, text)
        }
        CaughtError::Error(e) => ScriptError::new(ErrorKind::Exception, e.to_string()),
    };
    let m = err.message.to_ascii_lowercase();
    if m.contains("out of memory") {
        err.kind = ErrorKind::Memory;
    } else if m.contains("maximum call stack size exceeded") || m.contains("stack overflow") {
        err.kind = ErrorKind::Stack;
    }
    err
}

fn exception_error(ex: &Exception<'_>, kind: ErrorKind, file: &str) -> ScriptError {
    let obj = ex.as_object();
    let name: Option<String> = obj.get::<_, Option<String>>("name").ok().flatten();
    let message = ex.message().unwrap_or_default();
    let stack = ex.stack();
    let kind = match name.as_deref() {
        Some("SyntaxError") if kind == ErrorKind::Engine => ErrorKind::Syntax,
        Some("PermissionError") => ErrorKind::Permission,
        _ => kind,
    };
    let text = match name.as_deref() {
        Some(n) if !n.is_empty() && n != "Error" && n != "PermissionError" => format!("{n}: {message}"),
        _ => message,
    };
    let mut err = ScriptError::new(kind, text);
    err.file = Some(file.to_string());
    // quickjs-ng 오류 객체의 lineNumber/columnNumber(던진 자리) → 없으면 스택에서 그 파일의 첫 줄
    let own_file: Option<String> = obj.get::<_, Option<String>>("fileName").ok().flatten();
    let line: Option<u32> = obj.get::<_, Option<f64>>("lineNumber").ok().flatten().map(|v| v as u32);
    let col: Option<u32> = obj.get::<_, Option<f64>>("columnNumber").ok().flatten().map(|v| v as u32);
    if own_file.as_deref() == Some(file) && line.is_some_and(|l| l > 0) {
        err.line = line;
        err.column = col.filter(|c| *c > 0);
    } else {
        // 다른 모듈(import 한 파일)에서 났다: 그 자리는 origin, 첫 스크립트 줄은 스택에서. 던진 자리는 오류 객체(fileName)에
        // 없으면 스택의 첫 사용자 자리다.
        let thrown = match own_file.as_deref().filter(|f| !f.is_empty() && !f.starts_with('<')) {
            Some(f) => line.filter(|l| *l > 0).map(|l| (f.to_string(), l, col.filter(|c| *c > 0))),
            None => stack.as_deref().and_then(crate::error::first_user_frame),
        };
        if let Some((other, l, c)) = thrown.filter(|(f, _, _)| f != file) {
            err.origin = Some(match c {
                Some(c) => format!("{other}:{l}:{c}"),
                None => format!("{other}:{l}"),
            });
        }
        if let Some((l, c)) = stack.as_deref().and_then(|s| location_in_stack(s, file)) {
            err.line = Some(l);
            err.column = c;
        }
    }
    err.stack = stack.filter(|s| !s.trim().is_empty());
    err
}

// ── 모듈 설치 ──

fn make_native<'js>(
    ctx: &Ctx<'js>,
    control: &RunControl,
    output: &Arc<dyn Output>,
    functions: Vec<(String, HostFn)>,
) -> rquickjs::Result<Object<'js>> {
    let native = Object::new(ctx.clone())?;
    for (name, f) in functions {
        let control = control.clone();
        let output = output.clone();
        let func = Function::new(ctx.clone(), move |ctx: Ctx<'js>, args: Rest<Value<'js>>| -> rquickjs::Result<Value<'js>> {
            let shared = Shared::get(&ctx)?;
            let mut host_args = Vec::with_capacity(args.0.len());
            for a in args.0 {
                match from_js(&shared, a, 0) {
                    Ok(v) => host_args.push(v),
                    Err(e) => return Err(throw(&ctx, &control, e)),
                }
            }
            let cx = CallCx { control: &control, output: &*output };
            match f(&cx, host_args) {
                Ok(v) => to_js(&ctx, &shared, v),
                Err(e) => Err(throw(&ctx, &control, e)),
            }
        })?
        .with_name(name.as_str())?;
        native.set(name.as_str(), func)?;
    }
    Ok(native)
}

/// 호스트 오류 → JS 예외. 멈춤(취소·한도)은 잡을 수 없는 예외로 던져 `try/catch`가 삼키지 못하게 한다.
fn throw<'js>(ctx: &Ctx<'js>, control: &RunControl, e: HostError) -> rquickjs::Error {
    match e {
        HostError::Message(m) => Exception::throw_message(ctx, &m),
        HostError::Type(m) => Exception::throw_type(ctx, &m),
        HostError::Range(m) => Exception::throw_range(ctx, &m),
        HostError::Denied(m) => match Exception::from_message(ctx.clone(), &m) {
            Ok(ex) => {
                let _ = ex.as_object().set("name", "PermissionError");
                ctx.throw(ex.into_value())
            }
            Err(e) => e,
        },
        HostError::Stopped(r) => {
            let _ = control.should_stop();
            if control.stop_reason().is_none() {
                // 호스트가 멈춤을 알렸는데 제어에 까닭이 없으면 취소로 둔다
                control.cancel();
            }
            let text = ScriptError::stopped(r).message;
            match Exception::from_message(ctx.clone(), &text) {
                Ok(ex) => {
                    let v = ex.into_value();
                    // SAFETY: ctx 와 v 는 같은 런타임의 살아 있는 값이다. 잡을 수 없다는 표시만 단다.
                    unsafe { rquickjs::qjs::JS_SetUncatchableError(ctx.as_raw().as_ptr(), v.as_raw()) };
                    ctx.throw(v)
                }
                Err(e) => e,
            }
        }
    }
}

fn eval_prelude<'js>(ctx: &Ctx<'js>, name: &str, source: &str) -> rquickjs::Result<Function<'js>> {
    let mut o = EvalOptions::default();
    o.strict = true;
    o.global = true;
    o.filename = Some(format!("<{name}>"));
    ctx.eval_with_options(source.as_bytes().to_vec(), o)
}

fn install_core<'js>(
    ctx: &Ctx<'js>,
    control: &RunControl,
    output: &Arc<dyn Output>,
    file: &str,
    scrubbers: &Scrubbers,
) -> Result<Object<'js>, ScriptError> {
    let mut b = ModuleBuilder::new("lumi-core");
    core_functions(&mut b, scrubbers);
    let run = || -> rquickjs::Result<Object<'js>> {
        let native = make_native(ctx, control, output, b.functions)?;
        let f = eval_prelude(ctx, "lumi-core", include_str!("core.js"))?;
        let lumi: Object = f.call((native, file.to_string()))?;
        let decimal: Value = lumi.get("Decimal")?;
        hide(ctx, HIDDEN_DECIMAL, decimal)?;
        Ok(lumi)
    };
    run().map_err(|e| engine_err(ctx, e, file))
}

fn install_module<'js>(
    ctx: &Ctx<'js>,
    control: &RunControl,
    output: &Arc<dyn Output>,
    core: &Object<'js>,
    b: ModuleBuilder,
    file: &str,
) -> Result<(), ScriptError> {
    let ModuleBuilder { name, functions, prelude, .. } = b;
    let run = || -> rquickjs::Result<()> {
        let native = make_native(ctx, control, output, functions)?;
        if let Some(src) = prelude {
            let f = eval_prelude(ctx, &name, &src)?;
            let _: Value = f.call((native, core.clone()))?;
        }
        Ok(())
    };
    run().map_err(|e| engine_err(ctx, e, file))
}

fn core_functions(b: &mut ModuleBuilder, scrubbers: &Scrubbers) {
    let sc = scrubbers.clone();
    b.function("print", move |cx, a| {
        let level = match a.first().and_then(HostValue::as_str) {
            Some("info") => Level::Info,
            Some("warn") => Level::Warn,
            Some("error") => Level::Error,
            _ => Level::Log,
        };
        let text = scrub_all(&sc, a.get(1).and_then(HostValue::as_str).unwrap_or(""));
        let line = a.get(2).and_then(HostValue::as_i64).unwrap_or(0).clamp(0, u32::MAX as i64) as u32;
        cx.output.print_at(level, &text, line);
        Ok(HostValue::Undefined)
    });
    let sc = scrubbers.clone();
    b.function("progress", move |cx, a| {
        let done = a.first().and_then(HostValue::as_f64).unwrap_or(0.0);
        let total = a.get(1).and_then(HostValue::as_f64);
        let text = a.get(2).and_then(HostValue::as_str).map(|t| scrub_all(&sc, t));
        cx.output.progress(done, total, text.as_deref());
        Ok(HostValue::Undefined)
    });
    b.function("sleep", |cx, a| {
        let ms = a.first().and_then(HostValue::as_f64).unwrap_or(0.0).max(0.0);
        cx.control.sleep(Duration::from_millis(ms as u64))?;
        Ok(HostValue::Undefined)
    });
    // exit(code): 0~255 정수. 실행을 멈추는 길(취소와 같음)로 끝낸다 — JS try/catch 로 삼킬 수 없고, 정리(트랜잭션 롤백 등)는 그대로 돈다.
    b.function("exit", |cx, a| {
        let code = match a.first() {
            None | Some(HostValue::Undefined) | Some(HostValue::Null) => 0.0,
            Some(v) => v.as_f64().ok_or_else(|| HostError::type_err("exit(code): code must be an integer 0..255"))?,
        };
        if !(code.fract() == 0.0 && (0.0..=255.0).contains(&code)) {
            return Err(HostError::Range(format!("exit(code): code must be an integer 0..255 (got {code})")));
        }
        cx.control.exit(code as i32);
        Err(HostError::Stopped(StopReason::Exit(code as i32)))
    });
    b.function("today", |_, _| Ok(HostValue::Text(chrono::Local::now().format("%Y-%m-%d").to_string())));
    b.function("decNorm", |_, a| Ok(HostValue::Text(dec_arg(&a, 0)?.normalize_keep_scale())));
    b.function("decOp", |_, a| {
        let op = a.first().and_then(HostValue::as_str).unwrap_or("");
        let x = dec_arg(&a, 1)?;
        let y = dec_arg(&a, 2)?;
        let r = match op {
            "add" => x.checked_add(y),
            "sub" => x.checked_sub(y),
            "mul" => x.checked_mul(y),
            "div" if y.is_zero() => return Err(HostError::Range("Decimal: division by zero".into())),
            "div" => x.checked_div(y),
            "rem" if y.is_zero() => return Err(HostError::Range("Decimal: division by zero".into())),
            "rem" => x.checked_rem(y),
            "neg" => Some(-x),
            "abs" => Some(x.abs()),
            _ => return Err(HostError::type_err(format!("Decimal: unknown operation {op}"))),
        };
        r.map(|d| HostValue::Text(d.to_string())).ok_or_else(|| HostError::Range("Decimal: overflow".into()))
    });
    b.function("decCmp", |_, a| Ok(HostValue::Int(dec_arg(&a, 0)?.cmp(&dec_arg(&a, 1)?) as i64)));
    b.function("decRound", |_, a| {
        let dp = dp_arg(&a)?;
        Ok(HostValue::Text(dec_arg(&a, 0)?.round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero).to_string()))
    });
    b.function("decFixed", |_, a| {
        let dp = dp_arg(&a)?;
        let mut d = dec_arg(&a, 0)?.round_dp_with_strategy(dp, RoundingStrategy::MidpointAwayFromZero);
        d.rescale(dp);
        Ok(HostValue::Text(d.to_string()))
    });
}

trait KeepScale {
    fn normalize_keep_scale(&self) -> String;
}

impl KeepScale for Decimal {
    /// 값 그대로(끝자리 0 보존: `12.50`).
    fn normalize_keep_scale(&self) -> String {
        self.to_string()
    }
}

fn dec_arg(a: &[HostValue], i: usize) -> Result<Decimal, HostError> {
    match a.get(i) {
        Some(HostValue::Text(s)) => parse_decimal(s),
        Some(HostValue::Decimal(d)) => Ok(*d),
        Some(HostValue::Int(v)) | Some(HostValue::BigInt(v)) => Ok(Decimal::from(*v)),
        Some(other) => Err(HostError::type_err(format!("Decimal: expected a number text, got {}", other.type_name()))),
        None => Err(HostError::type_err("Decimal: missing value")),
    }
}

fn dp_arg(a: &[HostValue]) -> Result<u32, HostError> {
    match a.get(1).and_then(HostValue::as_i64) {
        Some(n) if (0..=28).contains(&n) => Ok(n as u32),
        _ => Err(HostError::Range("Decimal: digits must be 0..28".into())),
    }
}

/// `12.50`, `-1e3`, ` 7 ` 같은 글 → Decimal(정밀도 28자리). 숫자가 아니면 오류.
pub(crate) fn parse_decimal(s: &str) -> Result<Decimal, HostError> {
    let t = s.trim();
    Decimal::from_str(t)
        .or_else(|_| Decimal::from_scientific(t))
        .map_err(|_| HostError::type_err(format!("Decimal: not a number: {s:?}")))
}

// ── 값 변환 ──

fn to_js<'js>(ctx: &Ctx<'js>, shared: &Shared<'js>, v: HostValue) -> rquickjs::Result<Value<'js>> {
    Ok(match v {
        HostValue::Undefined => Value::new_undefined(ctx.clone()),
        HostValue::Null => Value::new_null(ctx.clone()),
        HostValue::Bool(b) => Value::new_bool(ctx.clone(), b),
        HostValue::Int(i) if (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&i) => Value::new_number(ctx.clone(), i as f64),
        HostValue::Int(i) | HostValue::BigInt(i) => Value::new_big_int(ctx.clone(), i)?,
        HostValue::Float(f) => Value::new_float(ctx.clone(), f),
        HostValue::Text(s) => rquickjs::String::from_str(ctx.clone(), &s)?.into_value(),
        HostValue::Bytes(b) => TypedArray::<u8>::new(ctx.clone(), b)?.into_value(),
        HostValue::Decimal(d) => {
            let ctor = shared.decimal.clone().ok_or(rquickjs::Error::Unknown)?;
            ctor.construct((d.to_string(),))?
        }
        HostValue::Date(ms) => shared.date.construct((ms,))?,
        HostValue::Array(items) => {
            let arr = Array::new(ctx.clone())?;
            for (i, x) in items.into_iter().enumerate() {
                arr.set(i, to_js(ctx, shared, x)?)?;
            }
            arr.into_value()
        }
        HostValue::Object(fields) => {
            let o = Object::new(ctx.clone())?;
            for (k, x) in fields {
                let v = to_js(ctx, shared, x)?;
                if k == "__proto__" {
                    // `set`은 프로토타입을 바꾼다. JSON.parse 처럼 자기 칸으로 둔다.
                    o.prop(k.as_str(), rquickjs::object::Property::from(v).writable().enumerable().configurable())?;
                } else {
                    o.set(k.as_str(), v)?;
                }
            }
            o.into_value()
        }
    })
}

/// JS 값 → 호스트 값의 중첩 한도(순환 값도 여기서 멈춘다). JSON 해석 한도(`lumi-script-db` `json::MAX_DEPTH`)와 같아,
/// 해석한 값은 늘 다시 넘길 수 있다(예전 32). 재귀 깊이 256 은 스크립트 스레드 스택(`THREAD_STACK`)에 넉넉하다.
pub const MAX_VALUE_DEPTH: usize = 256;

fn from_js<'js>(shared: &Shared<'js>, v: Value<'js>, depth: usize) -> Result<HostValue, HostError> {
    if depth > MAX_VALUE_DEPTH {
        return Err(HostError::Range("value is nested too deeply (or circular)".into()));
    }
    let js = |e: rquickjs::Error| HostError::msg(e.to_string());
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
        return Ok(HostValue::Int(i as i64));
    }
    if let Some(f) = v.as_float() {
        return Ok(if f.fract() == 0.0 && f.abs() <= MAX_SAFE_INTEGER as f64 { HostValue::Int(f as i64) } else { HostValue::Float(f) });
    }
    if let Some(s) = v.as_string() {
        return Ok(HostValue::Text(s.to_string().map_err(js)?));
    }
    if v.is_big_int() {
        // `BigInt::to_i64`는 2^64 로 감아 버리므로(JS_ToInt64Ext) 10진 글로 읽어 범위를 확인한다.
        let text: rquickjs::convert::Coerced<String> = v.get().map_err(js)?;
        return text.0.parse::<i64>().map(HostValue::BigInt).map_err(|_| HostError::Range("BigInt is out of the 64-bit integer range".into()));
    }
    if v.is_function() {
        return Err(HostError::type_err("a function cannot be passed here"));
    }
    if v.is_symbol() {
        return Err(HostError::type_err("a symbol cannot be passed here"));
    }
    if v.is_array() {
        let arr = v.into_array().ok_or_else(|| HostError::type_err("bad array"))?;
        let mut out = Vec::with_capacity(arr.len());
        for x in arr.iter::<Value>() {
            out.push(from_js(shared, x.map_err(js)?, depth + 1)?);
        }
        return Ok(HostValue::Array(out));
    }
    let Some(obj) = v.into_object() else {
        return Err(HostError::type_err("unsupported value"));
    };
    if let Some(dec) = shared.decimal.as_ref()
        && obj.is_instance_of(dec)
    {
        let to_string: Function = obj.get("toString").map_err(js)?;
        let s: String = to_string.call((rquickjs::function::This(obj.clone()),)).map_err(js)?;
        return parse_decimal(&s).map(HostValue::Decimal);
    }
    if obj.is_instance_of(&shared.date) {
        let get_time: Function = obj.get("getTime").map_err(js)?;
        let ms: f64 = get_time.call((rquickjs::function::This(obj.clone()),)).map_err(js)?;
        return Ok(HostValue::Date(ms));
    }
    if obj.is_instance_of(&shared.uint8) {
        let ta = TypedArray::<u8>::from_object(obj).map_err(js)?;
        // SAFETY: 곧바로 복사한다(그사이 JS 가 버퍼를 떼어 낼 수 없다: 이 스레드가 JS 를 돌리지 않는다).
        let bytes = unsafe { ta.as_bytes() }.map(<[u8]>::to_vec).unwrap_or_default();
        return Ok(HostValue::Bytes(bytes));
    }
    if obj.is_instance_of(&shared.arraybuffer) {
        let ab = ArrayBuffer::from_object(obj).ok_or_else(|| HostError::type_err("bad ArrayBuffer"))?;
        // SAFETY: 위와 같다.
        let bytes = unsafe { ab.as_bytes() }.map(<[u8]>::to_vec).unwrap_or_default();
        return Ok(HostValue::Bytes(bytes));
    }
    let mut fields = Vec::new();
    for p in obj.props::<String, Value>() {
        let (k, x) = p.map_err(js)?;
        if x.is_function() {
            continue;
        }
        fields.push((k, from_js(shared, x, depth + 1)?));
    }
    Ok(HostValue::Object(fields))
}

// ── 구문 검사 ──

/// 실행하지 않고 컴파일만 한다(sloppy 전역 스크립트, 실제 엔진 판정). 전용 스레드에서 돌고 기다린다.
pub fn check_syntax(source: &str, file_name: &str) -> Result<(), ScriptError> {
    let (source, file) = (source.to_string(), file_name.to_string());
    let handle = std::thread::Builder::new().name("lumi-script-check".into()).stack_size(THREAD_STACK).spawn(move || {
        std::panic::catch_unwind(AssertUnwindSafe(|| compile_only(&source, &file)))
            .unwrap_or_else(|p| Err(ScriptError::new(ErrorKind::HostPanic, panic_text(&p))))
    });
    match handle {
        Ok(h) => h.join().unwrap_or_else(|_| Err(ScriptError::new(ErrorKind::Engine, "syntax check thread panicked"))),
        Err(e) => Err(ScriptError::new(ErrorKind::Engine, format!("could not start the syntax check: {e}"))),
    }
}

fn compile_only(source: &str, file: &str) -> Result<(), ScriptError> {
    let module = is_module_source(source);
    let control = RunControl::new(Limits { wall: Duration::from_secs(10), cpu: Duration::from_secs(10), memory: 64 * 1024 * 1024, ..Limits::default() });
    let rt = make_runtime(control.limits(), &control)?;
    if module {
        // 컴파일만 해도 quickjs 는 import 이름을 풀고 읽는다: 무엇이든 빈 모듈로 답하는 로더(구문만 본다)
        rt.set_loader(crate::module::AnyResolver, crate::module::EmptyLoader);
    }
    let context = Context::full(&rt).map_err(|e| ScriptError::new(ErrorKind::Engine, e.to_string()))?;
    control.start();
    context.with(|ctx| {
        let src = std::ffi::CString::new(source.as_bytes().to_vec())
            .map_err(|_| ScriptError::new(ErrorKind::Syntax, "the script contains a NUL character"))?;
        let name = std::ffi::CString::new(file.as_bytes().to_vec()).unwrap_or_else(|_| c"script.js".to_owned());
        // 모듈 글은 모듈로(strict, `import` 는 풀지 않는다 — 컴파일만)
        let kind = if module { rquickjs::qjs::JS_EVAL_TYPE_MODULE | rquickjs::qjs::JS_EVAL_FLAG_STRICT } else { rquickjs::qjs::JS_EVAL_TYPE_GLOBAL };
        let flags = (kind | rquickjs::qjs::JS_EVAL_FLAG_COMPILE_ONLY) as i32;
        // SAFETY: 살아 있는 컨텍스트에 NUL 로 끝나는 글을 넘긴다. 돌려받은 값은 `Value`가 소유해 버릴 때 해제한다.
        let raw = unsafe {
            rquickjs::qjs::JS_Eval(ctx.as_raw().as_ptr(), src.as_ptr(), source.len() as _, name.as_ptr(), flags)
        };
        // SAFETY: JS_Eval 이 돌려준 값의 소유권을 넘겨받는다.
        let value = unsafe { Value::from_raw(ctx.clone(), raw) };
        if value.is_exception() {
            let ex = ctx.catch();
            let mut err = match Exception::from_object(ex.clone().into_object().unwrap_or_else(|| Object::new(ctx.clone()).unwrap())) {
                Some(ex) => exception_error(&ex, ErrorKind::Syntax, file),
                None => ScriptError::new(ErrorKind::Syntax, "syntax error"),
            };
            err.kind = ErrorKind::Syntax;
            err.stack = None;
            return Err(err);
        }
        Ok(())
    })
}

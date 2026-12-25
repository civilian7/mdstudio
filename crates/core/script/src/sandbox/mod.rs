//! **능력 없는 샌드박스 실행기** — 패키지 가져오기 스크립트(docs/110 §8)와 샘플 변환 스크립트(docs/109 §7.9)가 함께 쓴다.
//!
//! 받은 코드(패키지·샘플에 든 `import.js`/`transform.js`)를 돌리므로 DB·파일·네트워크·`import`·시간·난수 같은 **능력이 하나도 없는**
//! QuickJS 컨텍스트에서 돈다. 스크립트가 할 수 있는 일은 정해진 API 로 **계획·행·동작을 돌려주는 것**뿐이고, 모든 값은 호스트(Rust)가
//! 검증한다 — JS 쪽 검사는 줄 번호가 붙은 친절한 오류를 위한 것일 뿐 경계가 아니다.
//!
//! # 스크립트 모양(정식 꼴 하나)
//!
//! ```js
//! export default {
//!   plan(ctx) { ... },               // 계획(부작용 없음, 여러 번 다시 돌 수 있다)
//!   transform(batch, ctx) { ... },   // 행 묶음마다 한 번: ctx.emit(table, row)
//!   after(ctx) { ... },              // 뒤처리: 정해진 동작만 큐에 넣는다
//! }
//! ```
//!
//! 모두 선택이다. 샘플 변환(docs/109 §7.9)은 `begin(ctx)`·`end(ctx)`(코드 테이블 채우기 등, `emit` 가능)도 쓴다.
//! 이름 붙은 내보내기(`export function plan`)와 전역 함수만 정의한 일반 스크립트도 받지만 문서·`.d.ts`는 위 꼴 하나만 쓴다.
//!
//! # 구성
//!
//! - [`Sandbox`]: 전용 스레드(스택 8MB) 하나에 런타임·컨텍스트 하나. 단계 호출(계획·묶음·뒤처리)마다 [`Limits`] 한도가 새로 시작한다.
//!   다른 스레드에서 [`Sandbox::control`]로 중지할 수 있다.
//! - 타입: 입력 [`PlanInput`]·[`Batch`]·[`OutputSchema`], 출력 [`ImportPlan`]·[`EmittedRow`]·[`AfterAction`], 오류 [`SandboxError`].
//! - `.d.ts`: [`SANDBOX_DTS`](편집기 완성·외부 편집기용).
//!
//! rquickjs 타입은 이 크레이트 밖으로 나가지 않는다(docs/26 6.1) — 그래서 새 크레이트가 아니라 `lumi-script` 안의 모듈이다.

mod worker;

use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use crate::control::{Limits, RunControl, THREAD_STACK};
use crate::error::ScriptError;
use crate::value::HostValue;

/// 편집기·외부 편집기용 API 선언(`lumi-sandbox.d.ts`).
pub const SANDBOX_DTS: &str = include_str!("../../types/lumi-sandbox.d.ts");

// ── 상한 ──

/// `ctx.ask` 질문 수.
pub const MAX_QUESTIONS: usize = 32;
/// 선택지 수(질문 하나).
pub const MAX_CHOICES: usize = 64;
/// `ctx.sql` 제안 수(계획·뒤처리 각각).
pub const MAX_SQL: usize = 64;
/// `ctx.sql` 문장 하나의 바이트.
pub const MAX_SQL_BYTES: usize = 256 * 1024;
/// `ctx.sql` 문장 합계 바이트(단계마다).
pub const MAX_SQL_TOTAL_BYTES: usize = 1024 * 1024;
/// `ctx.note` 수(단계마다).
pub const MAX_NOTES: usize = 32;
/// 표시 글(라벨·알림 한 언어)의 글자 수.
pub const MAX_TEXT_CHARS: usize = 2000;
/// 테이블 이름·질문 값 글자 수.
pub const MAX_NAME_CHARS: usize = 128;
/// `text` 질문의 값 글자 수.
pub const MAX_ANSWER_CHARS: usize = 4000;
/// 뒤처리 동작 수.
pub const MAX_AFTER_ACTIONS: usize = 128;
/// `console.*` 줄 수와 합계 바이트(넘으면 버리고 끝에 한 줄로 알린다).
pub const MAX_LOG_LINES: usize = 1000;
pub const MAX_LOG_BYTES: usize = 256 * 1024;
/// 기본 `emit` 배수: 묶음 하나에서 `원본 행 수 × 배수 + 여유`까지.
pub const DEFAULT_EMIT_FACTOR: usize = 8;
pub const EMIT_SLACK: usize = 1024;
/// 기본 `begin`/`end` 훅의 `emit` 상한.
pub const DEFAULT_HOOK_EMIT_CAP: usize = 100_000;

// ── 값 ──

/// 행 값(입력 묶음·`emit` 결과). 10진수는 글(`"12.50"`)로 오간다 — 호스트가 열 타입으로 바인딩한다.
#[derive(Clone, Debug, PartialEq)]
pub enum RowValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Bytes(Vec<u8>),
}

/// 두 언어 글. 스크립트가 글 하나만 주면 두 칸이 같고, `{ko}`·`{en}` 하나만 주면 빈 칸을 다른 것으로 채운다.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LocalText {
    pub ko: String,
    pub en: String,
}

/// `ctx.ask` 값(선택은 고른 `value` 글).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptionValue {
    Bool(bool),
    Text(String),
}

// ── 계획 입력 ──

/// 가져올 대상(`ctx.target`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetInfo {
    /// `sqlite`·`postgresql`·`mysql`·`mariadb`·`sqlserver`·`oracle` …
    pub dialect: String,
    pub version: String,
    pub schema: Option<String>,
    /// 대상에 이미 있는 테이블 이름.
    pub tables: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageColumn {
    pub name: String,
    /// 방언 중립 타입 이름(패키지 스키마 그대로).
    pub type_name: String,
    pub nullable: bool,
    pub primary_key: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageTable {
    pub name: String,
    pub columns: Vec<PackageColumn>,
    pub rows: u64,
}

/// 패키지 안의 것(`ctx.package`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageInfo {
    pub tables: Vec<PackageTable>,
}

/// `plan(ctx)` 입력. `options`는 사람이 고른 답(첫 실행은 비어 있고, 답을 받아 다시 돌린다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlanInput {
    pub target: TargetInfo,
    pub package: PackageInfo,
    pub options: Vec<(String, OptionValue)>,
}

// ── 계획 결과 ──

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictMode {
    Skip,
    Replace,
    MergeByKey,
    Rename,
}

impl ConflictMode {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "skip" => Self::Skip,
            "replace" => Self::Replace,
            "merge-by-key" => Self::MergeByKey,
            "rename" => Self::Rename,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedTable {
    /// 패키지 안 이름(`batch.table`·`emit` 이름).
    pub source: String,
    /// 대상에 쓸 이름(`rename`이 없으면 `source`).
    pub target: String,
    /// 이미 있을 때(`None`이면 호스트 기본).
    pub on_conflict: Option<ConflictMode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub value: String,
    pub label: LocalText,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestionKind {
    Bool,
    Choice(Vec<Choice>),
    Text,
}

/// 가져오기 첫 화면의 옵션 칸 하나.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Question {
    pub id: String,
    pub kind: QuestionKind,
    pub label: LocalText,
    pub default: OptionValue,
}

/// 사람이 승인해야 도는 SQL 제안(docs/110 §8.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqlProposal {
    pub text: String,
    pub label: Option<LocalText>,
}

/// 검증된 가져오기 계획.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ImportPlan {
    /// 가져올 테이블(패키지 차례).
    pub tables: Vec<PlannedTable>,
    /// 가져오지 않는 패키지 테이블.
    pub excluded: Vec<String>,
    pub questions: Vec<Question>,
    /// 질문마다 쓸 값(답이 맞으면 답, 아니면 기본값) — 다음 단계의 `ctx.options`.
    pub options: Vec<(String, OptionValue)>,
    pub sql: Vec<SqlProposal>,
    pub notes: Vec<LocalText>,
}

impl ImportPlan {
    pub fn option(&self, id: &str) -> Option<&OptionValue> {
        self.options.iter().find(|(k, _)| k == id).map(|(_, v)| v)
    }
}

// ── 변환 ──

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputTable {
    pub name: String,
    pub columns: Vec<String>,
}

/// `ctx.emit`이 받을 테이블·열(그 밖의 이름은 오류). 이름은 대소문자까지 그대로 맞춘다.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OutputSchema {
    pub tables: Vec<OutputTable>,
}

impl OutputSchema {
    pub fn table_name(&self, index: usize) -> &str {
        &self.tables[index].name
    }
}

/// 원본 행 묶음(`transform(batch, ctx)`의 `batch`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Batch {
    pub table: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<RowValue>>,
}

/// `ctx.emit` 한 번. `values`는 [`OutputSchema`] 그 테이블의 열 차례이고, 스크립트가 주지 않은 열은 `None`(호스트 기본값).
#[derive(Clone, Debug, PartialEq)]
pub struct EmittedRow {
    pub table: usize,
    pub values: Vec<Option<RowValue>>,
}

// ── 뒤처리 ──

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AfterAction {
    /// 자동 증가·시퀀스를 최대값 뒤로(`None`이면 가져온 모든 테이블).
    ResetSequences(Option<Vec<String>>),
    CreateIndexes,
    Analyze,
    /// 패키지 안 상대 경로(`.erd`, 옛 `.lerd`).
    OpenErd(String),
    Note(LocalText),
    Sql(SqlProposal),
}

// ── 오류 ──

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// 스크립트 읽기(최상위 코드).
    Load,
    Plan,
    Begin,
    Transform,
    End,
    After,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Load => "load",
            Phase::Plan => "plan",
            Phase::Begin => "begin",
            Phase::Transform => "transform",
            Phase::End => "end",
            Phase::After => "after",
        }
    }
}

/// 넘은 한도.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// JS 실행 시간(무한 루프).
    Cpu,
    /// 벽시계.
    Wall,
    /// JS 힙.
    Memory,
    /// JS 스택(깊은 재귀).
    Stack,
    /// 한 번의 단계 호출에서 `emit` 수(상한 값).
    Emits(usize),
}

/// 샌드박스 오류. 패닉하지 않는다 — 적대적인 스크립트도 이 중 하나로 끝난다.
#[derive(Clone, Debug, PartialEq)]
pub enum SandboxError {
    /// 구문 오류(읽기 단계).
    Syntax(ScriptError),
    /// 스크립트가 던진(잡지 않은) 예외. 줄·열은 `error.line`·`error.column`.
    Script { phase: Phase, error: ScriptError },
    /// API 를 잘못 썼다(모르는 테이블·이름 규칙·상한·단계 밖 호출·`import` …). JS 가 잡을 수 없다.
    Api { phase: Phase, message: String, line: Option<u32>, column: Option<u32> },
    /// 한도를 넘었다.
    Limit { phase: Phase, limit: Limit },
    /// 사람이 중지했다.
    Cancelled { phase: Phase },
    /// 호스트가 준 입력이 틀렸다(열 수가 다른 행 등).
    Input(String),
    /// 엔진·스레드 문제(또는 앞서 멈춘 샌드박스를 다시 부름).
    Engine(String),
}

impl SandboxError {
    pub fn line(&self) -> Option<u32> {
        match self {
            SandboxError::Syntax(e) | SandboxError::Script { error: e, .. } => e.line,
            SandboxError::Api { line, .. } => *line,
            _ => None,
        }
    }
}

impl std::fmt::Display for SandboxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SandboxError::Syntax(e) => write!(f, "syntax error: {e}"),
            SandboxError::Script { phase, error } => write!(f, "{}: {error}", phase.name()),
            SandboxError::Api { phase, message, line, .. } => match line {
                Some(l) => write!(f, "{}: {message} (line {l})", phase.name()),
                None => write!(f, "{}: {message}", phase.name()),
            },
            SandboxError::Limit { phase, limit } => match limit {
                Limit::Cpu => write!(f, "{}: script CPU time limit exceeded", phase.name()),
                Limit::Wall => write!(f, "{}: time limit exceeded", phase.name()),
                Limit::Memory => write!(f, "{}: script memory limit exceeded", phase.name()),
                Limit::Stack => write!(f, "{}: script stack limit exceeded (recursion too deep)", phase.name()),
                Limit::Emits(n) => write!(f, "{}: more than {n} rows emitted in one call", phase.name()),
            },
            SandboxError::Cancelled { phase } => write!(f, "{}: cancelled", phase.name()),
            SandboxError::Input(m) => write!(f, "invalid input: {m}"),
            SandboxError::Engine(m) => write!(f, "script engine: {m}"),
        }
    }
}

impl std::error::Error for SandboxError {}

// ── 설정·로그 ──

/// 샌드박스 설정.
#[derive(Clone, Debug)]
pub struct SandboxConfig {
    /// 오류 위치에 쓰는 파일 이름.
    pub file_name: String,
    /// 단계 호출마다의 한도(호출마다 새로 센다). 기본 [`Sandbox::default_limits`].
    pub limits: Limits,
    /// `ctx.now`(ISO 8601, UTC). 호스트가 가져오기 시작 시각으로 정한다 — 같은 값이면 같은 결과.
    pub now: String,
    /// `ctx.info`(얼려서 준다): 샘플 원천·조각 정보(`source`·`shard`)와 `lookups`(`ctx.lookup(name, key)`가 찾는 표).
    pub info: HostValue,
    /// 묶음 하나의 `emit` 상한 = 원본 행 수 × 이 값 + [`EMIT_SLACK`].
    pub emit_factor: usize,
    /// `begin`·`end` 훅의 `emit` 상한.
    pub hook_emit_cap: usize,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            file_name: "import.js".into(),
            limits: Sandbox::default_limits(),
            now: "1970-01-01T00:00:00.000Z".into(),
            info: HostValue::Null,
            emit_factor: DEFAULT_EMIT_FACTOR,
            hook_emit_cap: DEFAULT_HOOK_EMIT_CAP,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel {
    Log,
    Info,
    Warn,
    Error,
}

/// `console.*` 한 줄(디버깅용, 상한 있음).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogLine {
    pub phase: Phase,
    pub level: LogLevel,
    pub text: String,
}

/// 스크립트가 정의한 단계.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Phases {
    pub plan: bool,
    pub begin: bool,
    pub transform: bool,
    pub end: bool,
    pub after: bool,
}

// ── 샌드박스 ──

enum Request {
    Plan(PlanInput),
    SetOutput(OutputSchema),
    Hook(Phase),
    Transform(Batch),
    After,
    Logs,
}

enum Response {
    Plan(Result<ImportPlan, SandboxError>),
    Unit(Result<(), SandboxError>),
    Rows(Result<Vec<EmittedRow>, SandboxError>),
    After(Result<Vec<AfterAction>, SandboxError>),
    Logs(Vec<LogLine>),
}

/// 능력 없는 스크립트 실행기 하나(스크립트 하나 = 런타임 하나 = 스레드 하나). `Send`라 작업 스레드로 옮겨 쓴다.
/// 호출은 끝날 때까지 기다린다(UI 스레드에서 부르지 않는다). 버리면 스레드를 닫는다.
pub struct Sandbox {
    tx: Option<mpsc::Sender<Request>>,
    rx: mpsc::Receiver<Response>,
    thread: Option<JoinHandle<()>>,
    control: RunControl,
    phases: Phases,
    output: Option<OutputSchema>,
}

impl std::fmt::Debug for Sandbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sandbox").field("phases", &self.phases).finish()
    }
}

impl Sandbox {
    /// 샌드박스 기본 한도(단계 호출 하나): 벽시계 60초, JS 실행 30초, 힙 256MB, 스택 1MB.
    pub fn default_limits() -> Limits {
        Limits { wall: Duration::from_secs(60), cpu: Duration::from_secs(30), memory: 256 * 1024 * 1024, stack: 1024 * 1024 }
    }

    /// 스크립트를 읽어(최상위 코드 실행) 샌드박스를 만든다.
    pub fn new(source: &str, limits: Limits) -> Result<Self, SandboxError> {
        Self::with_config(source, SandboxConfig { limits, ..SandboxConfig::default() })
    }

    pub fn with_config(source: &str, config: SandboxConfig) -> Result<Self, SandboxError> {
        let control = RunControl::new(config.limits);
        let (req_tx, req_rx) = mpsc::channel::<Request>();
        let (resp_tx, resp_rx) = mpsc::channel::<Response>();
        let (init_tx, init_rx) = mpsc::channel::<Result<Phases, SandboxError>>();
        let source = source.to_string();
        let ctl = control.clone();
        let thread = std::thread::Builder::new()
            .name("lumi-sandbox".into())
            .stack_size(THREAD_STACK)
            .spawn(move || worker::run(source, config, ctl, init_tx, req_rx, resp_tx))
            .map_err(|e| SandboxError::Engine(format!("could not start the sandbox thread: {e}")))?;
        let phases = match init_rx.recv() {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => {
                let _ = thread.join();
                return Err(e);
            }
            Err(_) => {
                let _ = thread.join();
                return Err(SandboxError::Engine("the sandbox thread ended while loading the script".into()));
            }
        };
        Ok(Self { tx: Some(req_tx), rx: resp_rx, thread: Some(thread), control, phases, output: None })
    }

    /// 스크립트가 정의한 단계.
    pub fn phases(&self) -> Phases {
        self.phases
    }

    /// 중지 손잡이(다른 스레드에서 `cancel()`). 한 번 멈추면 이 샌드박스는 더 쓸 수 없다.
    pub fn control(&self) -> RunControl {
        self.control.clone()
    }

    /// [`Sandbox::set_output`]으로 정한 스키마.
    pub fn output(&self) -> Option<&OutputSchema> {
        self.output.as_ref()
    }

    fn call(&mut self, req: Request) -> Result<Response, SandboxError> {
        let tx = self.tx.as_ref().ok_or_else(|| SandboxError::Engine("the sandbox is closed".into()))?;
        tx.send(req).map_err(|_| SandboxError::Engine("the sandbox thread has ended".into()))?;
        self.rx.recv().map_err(|_| SandboxError::Engine("the sandbox thread has ended".into()))
    }

    /// 계획을 짠다(`plan`이 없으면 모든 테이블·기본 충돌 처리). 답(`input.options`)을 바꿔 여러 번 돌릴 수 있다 — 매번 새 계획이다.
    /// 마지막 계획의 [`ImportPlan::options`]가 다음 단계의 `ctx.options`가 된다.
    pub fn plan(&mut self, input: &PlanInput) -> Result<ImportPlan, SandboxError> {
        match self.call(Request::Plan(input.clone()))? {
            Response::Plan(r) => r,
            _ => Err(protocol()),
        }
    }

    /// `ctx.emit`이 받을 테이블·열. 변환 전에 한 번(바꿀 수도 있다).
    pub fn set_output(&mut self, schema: OutputSchema) -> Result<(), SandboxError> {
        validate_output(&schema)?;
        match self.call(Request::SetOutput(schema.clone()))? {
            Response::Unit(r) => r?,
            _ => return Err(protocol()),
        }
        self.output = Some(schema);
        Ok(())
    }

    /// 샘플 훅 `begin(ctx)`(없으면 빈 결과).
    pub fn begin(&mut self) -> Result<Vec<EmittedRow>, SandboxError> {
        self.hook(Phase::Begin)
    }

    /// 샘플 훅 `end(ctx)`(없으면 빈 결과).
    pub fn end(&mut self) -> Result<Vec<EmittedRow>, SandboxError> {
        self.hook(Phase::End)
    }

    fn hook(&mut self, phase: Phase) -> Result<Vec<EmittedRow>, SandboxError> {
        match self.call(Request::Hook(phase))? {
            Response::Rows(r) => r,
            _ => Err(protocol()),
        }
    }

    /// 묶음 하나를 `transform(batch, ctx)`에 넘기고 `emit`된 행을 받는다. `transform`이 없으면 [`SandboxError::Api`]
    /// (호스트는 [`Sandbox::phases`]를 보고 스크립트 없는 길로 간다).
    pub fn transform(&mut self, batch: Batch) -> Result<Vec<EmittedRow>, SandboxError> {
        if let Some(bad) = batch.rows.iter().position(|r| r.len() != batch.columns.len()) {
            return Err(SandboxError::Input(format!(
                "batch row {bad} has {} values but the batch has {} columns",
                batch.rows[bad].len(),
                batch.columns.len()
            )));
        }
        match self.call(Request::Transform(batch))? {
            Response::Rows(r) => r,
            _ => Err(protocol()),
        }
    }

    /// `after(ctx)`가 큐에 넣은 동작(없으면 빈 목록).
    pub fn after(&mut self) -> Result<Vec<AfterAction>, SandboxError> {
        match self.call(Request::After)? {
            Response::After(r) => r,
            _ => Err(protocol()),
        }
    }

    /// 지금까지의 `console.*` 줄을 꺼낸다.
    pub fn take_logs(&mut self) -> Vec<LogLine> {
        match self.call(Request::Logs) {
            Ok(Response::Logs(l)) => l,
            _ => Vec::new(),
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // 보내는 쪽을 닫으면 스레드가 고리를 끝내고 런타임을 정리한다.
        self.tx.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn protocol() -> SandboxError {
    SandboxError::Engine("unexpected response from the sandbox thread".into())
}

fn validate_output(schema: &OutputSchema) -> Result<(), SandboxError> {
    let mut seen = HashSet::new();
    for t in &schema.tables {
        if !seen.insert(t.name.as_str()) {
            return Err(SandboxError::Input(format!("output schema: table {:?} is listed twice", t.name)));
        }
        let mut cols = HashSet::new();
        for c in &t.columns {
            if !cols.insert(c.as_str()) {
                return Err(SandboxError::Input(format!("output schema: column {:?} is listed twice in {:?}", c, t.name)));
            }
        }
    }
    Ok(())
}

// ── 검증(엔진을 모르는 순수 Rust) ──

/// 대상 이름 규칙: 1~128자, 앞뒤 공백·제어 문자·`"` `` ` `` `[` `]` `.` 없음(호스트가 따옴표로 감싸지만 스키마 구분·따옴표 혼동을 막는다).
pub fn check_table_name(s: &str) -> Result<(), String> {
    let n = s.chars().count();
    if n == 0 || n > MAX_NAME_CHARS {
        return Err(format!("table name must be 1..{MAX_NAME_CHARS} characters"));
    }
    if s.trim() != s {
        return Err(format!("table name {s:?} has leading or trailing spaces"));
    }
    if let Some(c) = s.chars().find(|c| c.is_control() || matches!(c, '"' | '`' | '[' | ']' | '.')) {
        return Err(format!("table name {s:?} contains a character that is not allowed ({c:?})"));
    }
    Ok(())
}

/// 질문 ID: `[A-Za-z_][A-Za-z0-9_]{0,63}`.
pub fn check_question_id(s: &str) -> Result<(), String> {
    let ok = !s.is_empty()
        && s.len() <= 64
        && s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok { Ok(()) } else { Err(format!("question id {s:?} must match [A-Za-z_][A-Za-z0-9_]{{0,63}}")) }
}

/// ERD 경로: 패키지 안 상대 경로, `..`·`.`·빈 칸·드라이브·`:` 없음, `.erd`(옛 `.lerd`)로 끝남, 260자 이하.
pub fn check_erd_path(s: &str) -> Result<String, String> {
    if s.is_empty() || s.chars().count() > 260 {
        return Err("openErd(path): path must be 1..260 characters".into());
    }
    if s.chars().any(|c| c.is_control() || c == ':') {
        return Err(format!("openErd(path): {s:?} contains a character that is not allowed"));
    }
    let norm = s.replace('\\', "/");
    if norm.starts_with('/') {
        return Err(format!("openErd(path): {s:?} must be a relative path inside the package"));
    }
    if norm.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return Err(format!("openErd(path): {s:?} must not contain empty, '.' or '..' parts"));
    }
    let lower = norm.to_ascii_lowercase();
    if !lower.ends_with(".erd") && !lower.ends_with(".lerd") {
        return Err(format!("openErd(path): {s:?} is not an .erd file"));
    }
    Ok(norm)
}

fn text_arg(v: &HostValue, what: &str, max_chars: usize) -> Result<String, String> {
    let s = v.as_str().ok_or_else(|| format!("{what} must be a string (got {})", v.type_name()))?;
    if s.chars().count() > max_chars {
        return Err(format!("{what} is longer than {max_chars} characters"));
    }
    Ok(s.to_string())
}

/// 글 하나 또는 `{ko, en}`.
pub(crate) fn local_text(v: &HostValue, what: &str) -> Result<LocalText, String> {
    let (ko, en) = match v {
        HostValue::Text(_) => {
            let t = text_arg(v, what, MAX_TEXT_CHARS)?;
            (t.clone(), t)
        }
        HostValue::Object(_) => {
            let ko = match v.field("ko") {
                None | Some(HostValue::Undefined) | Some(HostValue::Null) => String::new(),
                Some(x) => text_arg(x, &format!("{what}.ko"), MAX_TEXT_CHARS)?,
            };
            let en = match v.field("en") {
                None | Some(HostValue::Undefined) | Some(HostValue::Null) => String::new(),
                Some(x) => text_arg(x, &format!("{what}.en"), MAX_TEXT_CHARS)?,
            };
            (ko, en)
        }
        other => return Err(format!("{what} must be a string or {{ko, en}} (got {})", other.type_name())),
    };
    if ko.trim().is_empty() && en.trim().is_empty() {
        return Err(format!("{what} is empty"));
    }
    Ok(match (ko.is_empty(), en.is_empty()) {
        (true, _) => LocalText { ko: en.clone(), en },
        (_, true) => LocalText { en: ko.clone(), ko },
        _ => LocalText { ko, en },
    })
}

/// 이름 하나 또는 이름 배열.
fn name_list(v: &HostValue, what: &str) -> Result<Vec<String>, String> {
    match v {
        HostValue::Text(s) => Ok(vec![s.clone()]),
        HostValue::Array(items) => items
            .iter()
            .map(|x| x.as_str().map(str::to_string).ok_or_else(|| format!("{what}: every name must be a string (got {})", x.type_name())))
            .collect(),
        other => Err(format!("{what}: expected a table name or an array of names (got {})", other.type_name())),
    }
}

/// SQL 제안 누적(단계마다 상한).
#[derive(Default)]
pub(crate) struct SqlList {
    pub items: Vec<SqlProposal>,
    bytes: usize,
}

impl SqlList {
    pub(crate) fn push(&mut self, args: &[HostValue]) -> Result<SqlProposal, String> {
        let text = args.first().and_then(HostValue::as_str).ok_or("sql(text, {label}): text must be a string")?;
        if text.trim().is_empty() {
            return Err("sql(text): text is empty".into());
        }
        if text.len() > MAX_SQL_BYTES {
            return Err(format!("sql(text): statement is larger than {MAX_SQL_BYTES} bytes"));
        }
        if self.items.len() >= MAX_SQL {
            return Err(format!("sql(text): more than {MAX_SQL} proposals"));
        }
        if self.bytes + text.len() > MAX_SQL_TOTAL_BYTES {
            return Err(format!("sql(text): proposals are larger than {MAX_SQL_TOTAL_BYTES} bytes in total"));
        }
        let label = match args.get(1) {
            None | Some(HostValue::Undefined) | Some(HostValue::Null) => None,
            Some(o @ HostValue::Object(_)) => match o.field("label") {
                None | Some(HostValue::Undefined) | Some(HostValue::Null) => None,
                Some(l) => Some(local_text(l, "sql(text, {label}): label")?),
            },
            Some(other) => return Err(format!("sql(text, options): options must be an object (got {})", other.type_name())),
        };
        self.bytes += text.len();
        let p = SqlProposal { text: text.to_string(), label };
        self.items.push(p.clone());
        Ok(p)
    }
}

/// 계획 단계 상태(호스트 함수가 채운다).
pub(crate) struct PlanBuilder {
    package: Vec<String>,
    known: HashSet<String>,
    answers: HashMap<String, OptionValue>,
    include: Option<Vec<String>>,
    exclude: HashSet<String>,
    conflicts: HashMap<String, ConflictMode>,
    default_conflict: Option<ConflictMode>,
    renames: HashMap<String, String>,
    questions: Vec<Question>,
    resolved: Vec<(String, OptionValue)>,
    sql: SqlList,
    notes: Vec<LocalText>,
}

impl PlanBuilder {
    pub(crate) fn new(input: &PlanInput) -> Self {
        let package: Vec<String> = input.package.tables.iter().map(|t| t.name.clone()).collect();
        Self {
            known: package.iter().cloned().collect(),
            package,
            answers: input.options.iter().cloned().collect(),
            include: None,
            exclude: HashSet::new(),
            conflicts: HashMap::new(),
            default_conflict: None,
            renames: HashMap::new(),
            questions: Vec::new(),
            resolved: Vec::new(),
            sql: SqlList::default(),
            notes: Vec::new(),
        }
    }

    fn known_table(&self, name: &str, what: &str) -> Result<(), String> {
        if self.known.contains(name) {
            Ok(())
        } else {
            Err(format!("{what}: unknown table {name:?} (not in the package)"))
        }
    }

    pub(crate) fn include(&mut self, a: &[HostValue]) -> Result<(), String> {
        let names = name_list(a.first().unwrap_or(&HostValue::Undefined), "include(names)")?;
        for n in &names {
            self.known_table(n, "include(names)")?;
        }
        let list = self.include.get_or_insert_with(Vec::new);
        for n in names {
            if !list.contains(&n) {
                list.push(n);
            }
        }
        Ok(())
    }

    pub(crate) fn exclude(&mut self, a: &[HostValue]) -> Result<(), String> {
        let names = name_list(a.first().unwrap_or(&HostValue::Undefined), "exclude(names)")?;
        for n in &names {
            self.known_table(n, "exclude(names)")?;
        }
        self.exclude.extend(names);
        Ok(())
    }

    pub(crate) fn on_conflict(&mut self, a: &[HostValue]) -> Result<(), String> {
        let table = a.first().and_then(HostValue::as_str).ok_or("onConflict(table, mode): table must be a string")?;
        let mode = a.get(1).and_then(HostValue::as_str).ok_or("onConflict(table, mode): mode must be a string")?;
        let mode = ConflictMode::parse(mode)
            .ok_or_else(|| format!("onConflict(table, mode): mode {mode:?} must be one of skip, replace, merge-by-key, rename"))?;
        if table == "*" {
            self.default_conflict = Some(mode);
        } else {
            self.known_table(table, "onConflict(table, mode)")?;
            self.conflicts.insert(table.to_string(), mode);
        }
        Ok(())
    }

    pub(crate) fn rename(&mut self, a: &[HostValue]) -> Result<(), String> {
        let from = a.first().and_then(HostValue::as_str).ok_or("rename(from, to): from must be a string")?;
        let to = a.get(1).and_then(HostValue::as_str).ok_or("rename(from, to): to must be a string")?;
        self.known_table(from, "rename(from, to)")?;
        check_table_name(to).map_err(|e| format!("rename(from, to): {e}"))?;
        self.renames.insert(from.to_string(), to.to_string());
        Ok(())
    }

    /// 질문을 더하고 지금 쓸 값(맞는 답 또는 기본값)을 돌려준다.
    pub(crate) fn ask(&mut self, a: &[HostValue]) -> Result<OptionValue, String> {
        let id = a.first().and_then(HostValue::as_str).ok_or("ask(id, spec): id must be a string")?;
        check_question_id(id).map_err(|e| format!("ask(id, spec): {e}"))?;
        if self.questions.iter().any(|q| q.id == id) {
            return Err(format!("ask(id, spec): question {id:?} is asked twice"));
        }
        if self.questions.len() >= MAX_QUESTIONS {
            return Err(format!("ask(id, spec): more than {MAX_QUESTIONS} questions"));
        }
        let spec = match a.get(1) {
            Some(o @ HostValue::Object(_)) => o,
            _ => return Err("ask(id, spec): spec must be an object {type, label, default}".into()),
        };
        let ty = spec.field("type").and_then(HostValue::as_str).ok_or("ask(id, spec): spec.type must be \"bool\", \"choice\" or \"text\"")?;
        let label = local_text(spec.field("label").unwrap_or(&HostValue::Undefined), "ask(id, spec): spec.label")?;
        let default = spec.field("default").filter(|v| !v.is_nullish());
        let (kind, default) = match ty {
            "bool" => {
                let d = match default {
                    None => false,
                    Some(v) => v.as_bool().ok_or("ask(id, spec): default of a bool question must be true or false")?,
                };
                (QuestionKind::Bool, OptionValue::Bool(d))
            }
            "text" => {
                let d = match default {
                    None => String::new(),
                    Some(v) => text_arg(v, "ask(id, spec): default of a text question", MAX_ANSWER_CHARS)?,
                };
                (QuestionKind::Text, OptionValue::Text(d))
            }
            "choice" => {
                let items = match spec.field("choices") {
                    Some(HostValue::Array(items)) if !items.is_empty() => items,
                    _ => return Err("ask(id, spec): a choice question needs a non-empty choices array".into()),
                };
                if items.len() > MAX_CHOICES {
                    return Err(format!("ask(id, spec): more than {MAX_CHOICES} choices"));
                }
                let mut choices = Vec::with_capacity(items.len());
                for (i, c) in items.iter().enumerate() {
                    let choice = match c {
                        HostValue::Text(v) => Choice { value: text_arg(c, "choice", MAX_NAME_CHARS)?, label: LocalText { ko: v.clone(), en: v.clone() } },
                        HostValue::Object(_) => {
                            let value = text_arg(c.field("value").unwrap_or(&HostValue::Undefined), &format!("choices[{i}].value"), MAX_NAME_CHARS)?;
                            let label = match c.field("label") {
                                None | Some(HostValue::Undefined) | Some(HostValue::Null) => LocalText { ko: value.clone(), en: value.clone() },
                                Some(l) => local_text(l, &format!("choices[{i}].label"))?,
                            };
                            Choice { value, label }
                        }
                        other => return Err(format!("ask(id, spec): choices[{i}] must be a string or {{value, label}} (got {})", other.type_name())),
                    };
                    if choices.iter().any(|x: &Choice| x.value == choice.value) {
                        return Err(format!("ask(id, spec): choice {:?} is listed twice", choice.value));
                    }
                    choices.push(choice);
                }
                let d = match default {
                    None => choices[0].value.clone(),
                    Some(v) => {
                        let d = v.as_str().ok_or("ask(id, spec): default of a choice question must be one of the choice values")?;
                        if !choices.iter().any(|c| c.value == d) {
                            return Err(format!("ask(id, spec): default {d:?} is not one of the choices"));
                        }
                        d.to_string()
                    }
                };
                (QuestionKind::Choice(choices), OptionValue::Text(d))
            }
            other => return Err(format!("ask(id, spec): spec.type {other:?} must be \"bool\", \"choice\" or \"text\"")),
        };
        // 답이 이 질문 꼴에 맞으면 답, 아니면 기본값
        let value = match (self.answers.get(id), &kind) {
            (Some(OptionValue::Bool(b)), QuestionKind::Bool) => OptionValue::Bool(*b),
            (Some(OptionValue::Text(t)), QuestionKind::Text) if t.chars().count() <= MAX_ANSWER_CHARS => OptionValue::Text(t.clone()),
            (Some(OptionValue::Text(t)), QuestionKind::Choice(cs)) if cs.iter().any(|c| &c.value == t) => OptionValue::Text(t.clone()),
            _ => default.clone(),
        };
        self.questions.push(Question { id: id.to_string(), kind, label, default });
        self.resolved.push((id.to_string(), value.clone()));
        Ok(value)
    }

    pub(crate) fn sql(&mut self, a: &[HostValue]) -> Result<(), String> {
        self.sql.push(a).map(|_| ())
    }

    pub(crate) fn note(&mut self, a: &[HostValue]) -> Result<(), String> {
        if self.notes.len() >= MAX_NOTES {
            return Err(format!("note(message): more than {MAX_NOTES} notes"));
        }
        self.notes.push(local_text(a.first().unwrap_or(&HostValue::Undefined), "note(message)")?);
        Ok(())
    }

    /// 계획 확정(이름 겹침 검사).
    pub(crate) fn finish(self) -> Result<ImportPlan, String> {
        let mut tables = Vec::new();
        let mut excluded = Vec::new();
        let mut targets: HashMap<String, String> = HashMap::new();
        for name in &self.package {
            let included = self.include.as_ref().is_none_or(|l| l.contains(name)) && !self.exclude.contains(name);
            if !included {
                excluded.push(name.clone());
                continue;
            }
            let target = self.renames.get(name).cloned().unwrap_or_else(|| name.clone());
            // 대소문자를 가리지 않는 DB 가 있어 대소문자 무시로 겹침을 본다
            if let Some(other) = targets.insert(target.to_lowercase(), name.clone()) {
                return Err(format!("rename: tables {other:?} and {name:?} would both be written to {target:?}"));
            }
            let on_conflict = self.conflicts.get(name).copied().or(self.default_conflict);
            tables.push(PlannedTable { source: name.clone(), target, on_conflict });
        }
        Ok(ImportPlan { tables, excluded, questions: self.questions, options: self.resolved, sql: self.sql.items, notes: self.notes })
    }
}

/// 뒤처리 단계 상태.
pub(crate) struct AfterBuilder {
    known: HashSet<String>,
    pub(crate) actions: Vec<AfterAction>,
    sql: SqlList,
    notes: usize,
}

impl AfterBuilder {
    pub(crate) fn new(known: HashSet<String>) -> Self {
        Self { known, actions: Vec::new(), sql: SqlList::default(), notes: 0 }
    }

    fn push(&mut self, a: AfterAction) -> Result<(), String> {
        if self.actions.contains(&a) {
            return Ok(());
        }
        if self.actions.len() >= MAX_AFTER_ACTIONS {
            return Err(format!("after: more than {MAX_AFTER_ACTIONS} actions"));
        }
        self.actions.push(a);
        Ok(())
    }

    pub(crate) fn reset_sequences(&mut self, a: &[HostValue]) -> Result<(), String> {
        let tables = match a.first() {
            None | Some(HostValue::Undefined) | Some(HostValue::Null) => None,
            Some(v) => {
                let names = name_list(v, "resetSequences(tables)")?;
                for n in &names {
                    if self.known.is_empty() {
                        check_table_name(n).map_err(|e| format!("resetSequences(tables): {e}"))?;
                    } else if !self.known.contains(n) {
                        return Err(format!("resetSequences(tables): unknown table {n:?}"));
                    }
                }
                Some(names)
            }
        };
        self.push(AfterAction::ResetSequences(tables))
    }

    pub(crate) fn simple(&mut self, a: AfterAction) -> Result<(), String> {
        self.push(a)
    }

    pub(crate) fn open_erd(&mut self, a: &[HostValue]) -> Result<(), String> {
        let p = a.first().and_then(HostValue::as_str).ok_or("openErd(path): path must be a string")?;
        let p = check_erd_path(p)?;
        self.push(AfterAction::OpenErd(p))
    }

    pub(crate) fn note(&mut self, a: &[HostValue]) -> Result<(), String> {
        if self.notes >= MAX_NOTES {
            return Err(format!("note(message): more than {MAX_NOTES} notes"));
        }
        let t = local_text(a.first().unwrap_or(&HostValue::Undefined), "note(message)")?;
        self.notes += 1;
        self.push(AfterAction::Note(t))
    }

    pub(crate) fn sql(&mut self, a: &[HostValue]) -> Result<(), String> {
        let p = self.sql.push(a)?;
        self.push(AfterAction::Sql(p))
    }
}

/// 질문 값 → `ctx.options` 객체.
pub(crate) fn options_value(options: &[(String, OptionValue)]) -> HostValue {
    HostValue::Object(
        options
            .iter()
            .map(|(k, v)| {
                (k.clone(), match v {
                    OptionValue::Bool(b) => HostValue::Bool(*b),
                    OptionValue::Text(t) => HostValue::Text(t.clone()),
                })
            })
            .collect(),
    )
}

pub(crate) fn target_value(t: &TargetInfo) -> HostValue {
    HostValue::Object(vec![
        ("dialect".into(), HostValue::Text(t.dialect.clone())),
        ("version".into(), HostValue::Text(t.version.clone())),
        ("schema".into(), t.schema.clone().map_or(HostValue::Null, HostValue::Text)),
        ("tables".into(), HostValue::Array(t.tables.iter().cloned().map(HostValue::Text).collect())),
    ])
}

pub(crate) fn package_value(p: &PackageInfo) -> HostValue {
    let tables = p
        .tables
        .iter()
        .map(|t| {
            HostValue::Object(vec![
                ("name".into(), HostValue::Text(t.name.clone())),
                (
                    "columns".into(),
                    HostValue::Array(
                        t.columns
                            .iter()
                            .map(|c| {
                                HostValue::Object(vec![
                                    ("name".into(), HostValue::Text(c.name.clone())),
                                    ("type".into(), HostValue::Text(c.type_name.clone())),
                                    ("nullable".into(), HostValue::Bool(c.nullable)),
                                    ("primaryKey".into(), HostValue::Bool(c.primary_key)),
                                ])
                            })
                            .collect(),
                    ),
                ),
                ("rows".into(), if t.rows <= crate::value::MAX_SAFE_INTEGER as u64 { HostValue::Int(t.rows as i64) } else { HostValue::Float(t.rows as f64) }),
            ])
        })
        .collect();
    HostValue::Object(vec![("tables".into(), HostValue::Array(tables))])
}

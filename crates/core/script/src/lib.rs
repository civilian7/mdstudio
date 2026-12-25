//! lumiStudio 스크립트 엔진 (docs/26 6.1, docs/27 5·8.4). rquickjs(quickjs-ng)를 **이 크레이트 안에만** 가둔다.
//!
//! - [`spawn`]: 전용 스레드(스택 8MB)에서 실행마다 새 런타임·컨텍스트로 돈다. UI 스레드는 기다리지 않는다.
//! - [`Limits`]: 벽시계·JS 실행 시간(호스트 대기 제외)·힙·스택 한도. "제한 없음"은 없다.
//! - [`RunControl`]: 중지(인터럽트 + 호스트 대기 깃발). 멈춤은 JS `try/catch`로 삼킬 수 없다(잡을 수 없는 예외).
//! - [`HostModule`]: 호스트 API(DB 등)를 등록한다. 함수는 [`HostValue`]만 주고받아 바깥에 엔진 타입이 없다.
//!   JS 쪽 모양(클래스·이터레이터)은 모듈의 JS 머리글이 만든다.
//! - 사용자 스크립트는 **sloppy 모드**로 돈다(`db = …` 같은 선언 없는 대입, docs/26 5.5 함정 1).
//! - 내장 전역: `console.*`, `Decimal`/`decimal()`(정확한 10진수, `valueOf` = Number), `sleep`, `progress`, `today`, `now`.
//! - [`ModuleBuilder::scrub`]: 모듈이 단 가리개가 `console.*`·`progress` 글과 실행 오류 문구·스택에서 비밀 값을 가린다.
//! - [`check_syntax`]: 실행 없이 컴파일만(편집기 구문 오류·실행 전 확인). 모듈 글(`import`·`export`)은 모듈로 컴파일한다.
//! - ES 모듈: 첫 스크립트에 `import`·`export`가 있으면 모듈(strict)로 돈다. 이름 풀기·읽기는 [`ModuleSource`](호스트)가 한다
//!   ([`ModuleBuilder::module_source`]). 오류가 다른 파일에서 나면 [`ScriptError::origin`]에 `파일:줄:열`.
//! - [`sandbox`]: **능력 없는** 실행기(패키지 가져오기 스크립트 docs/110 §8·샘플 변환 docs/109 §7.9). DB·파일·네트워크·`import`·시간·난수가
//!   없고, 계획·`emit` 행·뒤처리 동작만 돌려준다(docs/110 §10).

mod control;
mod engine;
mod error;
mod module;
pub mod sandbox;
mod value;

pub use control::{Limits, RunControl, StopReason, THREAD_STACK, WaitError};
pub use engine::{CallCx, HostFn, HostModule, Level, MAX_VALUE_DEPTH, ModuleBuilder, Output, RunHandle, ScriptJob, Scrubber, check_syntax, run_blocking, spawn};
pub use error::{ErrorKind, HostError, ScriptError};
pub use module::{MAX_IMPORT_DEPTH, MAX_MODULES, ModuleSource, is_module_source};
pub use value::{HostValue, MAX_SAFE_INTEGER, obj};

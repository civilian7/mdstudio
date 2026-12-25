//! 인자를 가진 앱 명령의 정의 (docs/90 2절). **툴킷 독립** — GPUI 를 모른다.
//!
//! - [`CommandMeta`]: 식별자, 제목·설명 문구 키, 종류([`Kind`]), 인자([`ArgSpec`] → [`CommandMeta::json_schema`]),
//!   되돌리기([`Undo`]), 노출([`Exposure`], 기본 모두 닫힘), 실행 문맥([`Needs`]).
//! - [`CommandMeta::validate_args`]: 실행 전 인자 검사(타입·필수·범위·모르는 키 거절).
//! - [`Outcome`]: 실행 결과(`Done`/`Pending`/`Refused`) — 구조화된 값과 사람이 읽을 한 줄.
//! - [`search`]: 제목·설명·ID 로 찾기 점수(명령 장부의 `find` 가 쓴다).
//!
//! 실행 장부(등록·찾기·실행)는 GPUI 쪽 `lumi_shell::commands` 에 있다. 이 크레이트는 lumi-ai·lumi-mcp·lumi-script·
//! lumi-plugin-api 처럼 GPUI 를 모르는 쪽이 메타만 보도록 나눴다.

mod args;
pub mod search;

pub use args::{ArgError, ArgSpec, ArgType};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// 명령의 종류. 확인 규칙과 기한이 여기서 갈린다(docs/90 2.2·6절).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// 아무것도 바꾸지 않는다(묻지 않음).
    Read,
    /// 화면 상태만 바꾼다(정렬·차트·탭 열기, 되돌리기 가능, 묻지 않음).
    View,
    /// 데이터·파일·편집기 글을 바꾼다 → 늘 기존 확인 경로.
    Write,
    /// 대화상자·창을 열어 사람이 마친다(준비형) 또는 외부 실행.
    Exec,
}

impl Kind {
    /// 모델·로그에 쓰는 이름(`read`·`view`·`write`·`exec`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::View => "view",
            Self::Write => "write",
            Self::Exec => "exec",
        }
    }

    /// 사람이 아닌 쪽(AI·플러그인)이 부르면 확인이 필요한 종류인가(`Write`·`Exec`).
    pub fn needs_confirmation(self) -> bool {
        matches!(self, Self::Write | Self::Exec)
    }
}

/// 되돌리기.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Undo {
    #[default]
    None,
    /// 같은 명령의 되돌리기 칩으로 되돌릴 수 있다.
    Reversible,
}

/// 누구에게 여는가. **기본은 모두 닫힘** — 허용 목록에 올린 것만 연다(docs/90 2.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Exposure {
    /// 앱 챗(HTTP 제공자 도구 루프).
    pub ai: bool,
    /// 플러그인 `lumi.commands.execute`.
    pub plugin: bool,
    /// CLI 에이전트(MCP 세션 범위).
    pub agent_cli: bool,
}

impl Exposure {
    /// 아무 데도 열지 않음(기본). 찾기 거르개로 쓰면 "거르지 않음"이다([`Self::matches`]).
    pub const NONE: Self = Self { ai: false, plugin: false, agent_cli: false };
    /// 챗만.
    pub const AI: Self = Self { ai: true, plugin: false, agent_cli: false };
    /// 플러그인만.
    pub const PLUGIN: Self = Self { ai: false, plugin: true, agent_cli: false };
    /// CLI 에이전트만.
    pub const AGENT_CLI: Self = Self { ai: false, plugin: false, agent_cli: true };

    /// 챗과 CLI 에이전트.
    pub const fn ai_and_agent() -> Self {
        Self { ai: true, plugin: false, agent_cli: true }
    }

    /// 모두.
    pub const fn all() -> Self {
        Self { ai: true, plugin: true, agent_cli: true }
    }

    pub const fn is_none(self) -> bool {
        !self.ai && !self.plugin && !self.agent_cli
    }

    /// 이 노출이 거르개 `filter`를 지나는가: 거르개가 [`Self::NONE`]이면 늘 지나고(사람이 쓰는 팔레트 등),
    /// 아니면 거르개가 켠 통로 중 하나라도 이 노출이 켜져 있어야 한다.
    pub const fn matches(self, filter: Self) -> bool {
        filter.is_none() || (filter.ai && self.ai) || (filter.plugin && self.plugin) || (filter.agent_cli && self.agent_cli)
    }
}

/// 실행에 필요한 문맥. 장부가 실행 전에 앱이 준 판정으로 확인한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Needs {
    /// 문맥 없음.
    #[default]
    Any,
    /// 열린(활성) 콘솔.
    Console,
    /// 결과 탭.
    ResultTab,
    /// 지금 데이터 소스.
    Source,
}

impl Needs {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Console => "console",
            Self::ResultTab => "result_tab",
            Self::Source => "source",
        }
    }
}

/// 실행 결과.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Outcome {
    /// 끝났다. `summary` = 사람이 읽을 한 줄(단계 칩 글).
    Done { value: Value, summary: String },
    /// 대화상자를 열었다 — 닫히면 `ticket` 으로 회신한다(준비형, docs/90 5.2).
    Pending { ticket: u64, summary: String },
    /// 하지 않았다: "없음"·"지금 할 수 없음"·"사용자가 거절"·"시간 초과" …
    Refused { reason: String },
}

impl Outcome {
    /// 값 없이 끝남(`value` = `null`).
    pub fn done(summary: impl Into<String>) -> Self {
        Self::Done { value: Value::Null, summary: summary.into() }
    }

    pub fn done_with(value: Value, summary: impl Into<String>) -> Self {
        Self::Done { value, summary: summary.into() }
    }

    pub fn refused(reason: impl Into<String>) -> Self {
        Self::Refused { reason: reason.into() }
    }

    pub fn is_done(&self) -> bool {
        matches!(self, Self::Done { .. })
    }

    pub fn is_refused(&self) -> bool {
        matches!(self, Self::Refused { .. })
    }

    /// 사람이 읽을 한 줄(거절이면 그 까닭).
    pub fn summary(&self) -> &str {
        match self {
            Self::Done { summary, .. } | Self::Pending { summary, .. } => summary,
            Self::Refused { reason } => reason,
        }
    }

    /// 모델·MCP 에 돌려줄 JSON(`{"status":"done","value":…,"summary":…}`).
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// ID 형식: 점으로 구분한 마디 2개 이상, 마디는 소문자·숫자·`_`(액션 ID 규칙과 같음, `lumi_shell::registry`).
pub fn is_valid_id(id: &str) -> bool {
    let mut n = 0;
    for p in id.split('.') {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
            return false;
        }
        n += 1;
    }
    n >= 2
}

/// 명령 하나의 정의(메타). 처리기는 장부가 따로 든다.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandMeta {
    /// `grid.sort` — 액션 ID 규칙과 같다([`is_valid_id`]). 액션과 같은 이름공간이다.
    pub id: String,
    /// 제목 문구 키. 기본 `action.<id>`(기존 문구 재사용).
    pub title_key: String,
    /// 설명 문구 키(`action.<id>.desc`) — 모델·팔레트 툴팁용 한 줄. 없으면 제목만.
    pub desc_key: Option<String>,
    pub kind: Kind,
    /// 비면 인자 0개.
    pub args: Vec<ArgSpec>,
    pub undo: Undo,
    /// 기본 모두 닫힘.
    pub exposure: Exposure,
    pub needs: Needs,
}

impl CommandMeta {
    /// 인자 0개, 노출 닫힘, 문맥 없음, 제목 키 `action.<id>`.
    pub fn new(id: impl Into<String>, kind: Kind) -> Self {
        let id = id.into();
        Self {
            title_key: format!("action.{id}"),
            id,
            desc_key: None,
            kind,
            args: Vec::new(),
            undo: Undo::None,
            exposure: Exposure::NONE,
            needs: Needs::Any,
        }
    }

    /// 제목 문구 키를 바꾼다.
    pub fn title_key(mut self, key: impl Into<String>) -> Self {
        self.title_key = key.into();
        self
    }

    /// 설명 문구 키를 정한다.
    pub fn desc_key(mut self, key: impl Into<String>) -> Self {
        self.desc_key = Some(key.into());
        self
    }

    /// 설명 문구 키를 기본 이름 `action.<id>.desc` 로 정한다.
    pub fn described(mut self) -> Self {
        self.desc_key = Some(format!("action.{}.desc", self.id));
        self
    }

    /// 인자를 더한다(설명 없음).
    pub fn arg(mut self, name: impl Into<String>, ty: ArgType, required: bool) -> Self {
        self.args.push(ArgSpec { name: name.into(), ty, required, desc: String::new() });
        self
    }

    /// 다 만든 인자를 더한다.
    pub fn arg_spec(mut self, spec: ArgSpec) -> Self {
        self.args.push(spec);
        self
    }

    pub fn undo(mut self, undo: Undo) -> Self {
        self.undo = undo;
        self
    }

    pub fn expose(mut self, exposure: Exposure) -> Self {
        self.exposure = exposure;
        self
    }

    pub fn needs(mut self, needs: Needs) -> Self {
        self.needs = needs;
        self
    }

    /// 인자 정의의 형식 오류(ID·인자 이름·중복·범위). 장부가 등록 때 부른다.
    pub fn check(&self) -> Result<(), String> {
        if !is_valid_id(&self.id) {
            return Err(format!("invalid command ID: {}", self.id));
        }
        let mut seen = std::collections::BTreeSet::new();
        for a in &self.args {
            if !args::is_valid_arg_name(&a.name) {
                return Err(format!("invalid argument name [{}]: {}", self.id, a.name));
            }
            if !seen.insert(a.name.as_str()) {
                return Err(format!("duplicate argument [{}]: {}", self.id, a.name));
            }
            a.ty.check().map_err(|e| format!("bad argument type [{}] {}: {e}", self.id, a.name))?;
        }
        Ok(())
    }

    /// 인자의 JSON Schema(`type: object`, `properties`, `required`, `additionalProperties: false`).
    /// 인자가 없으면 빈 `properties` 의 객체다(제공자들이 빈 스키마 객체를 받는다).
    pub fn json_schema(&self) -> Value {
        let mut props = Map::new();
        let mut required = Vec::new();
        for a in &self.args {
            props.insert(a.name.clone(), a.json_schema());
            if a.required {
                required.push(Value::String(a.name.clone()));
            }
        }
        let mut o = Map::new();
        o.insert("type".into(), "object".into());
        o.insert("properties".into(), Value::Object(props));
        if !required.is_empty() {
            o.insert("required".into(), Value::Array(required));
        }
        o.insert("additionalProperties".into(), false.into());
        Value::Object(o)
    }

    /// 실행 전 인자 검사. `null`은 빈 객체로 본다. 선택 인자의 `null` 값은 없는 것으로 친다(돌려주는 맵에서 빠진다).
    /// 모르는 키·빠진 필수 인자·타입·범위·길이·열거 밖 값은 거절한다. 오류는 영어(모델이 읽고 고친다).
    pub fn validate_args(&self, args: &Value) -> Result<Map<String, Value>, ArgError> {
        args::validate(&self.args, args)
    }
}

#[cfg(test)]
mod tests;

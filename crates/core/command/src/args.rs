//! 인자 정의([`ArgSpec`]·[`ArgType`]) → JSON Schema, 그리고 실행 전 검사.

use std::fmt;

use serde_json::{Map, Value, json};

/// 인자 하나.
#[derive(Debug, Clone, PartialEq)]
pub struct ArgSpec {
    /// 소문자 snake_case(모델·스크립트가 쓰는 키).
    pub name: String,
    pub ty: ArgType,
    pub required: bool,
    /// 모델에게 주는 한 줄 설명(영어 권장, docs/90 2.2). 비면 스키마에 넣지 않는다.
    pub desc: String,
}

impl ArgSpec {
    pub fn new(name: impl Into<String>, ty: ArgType) -> Self {
        Self { name: name.into(), ty, required: false, desc: String::new() }
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn desc(mut self, desc: impl Into<String>) -> Self {
        self.desc = desc.into();
        self
    }

    pub(crate) fn json_schema(&self) -> Value {
        let mut s = self.ty.json_schema();
        if !self.desc.is_empty()
            && let Value::Object(o) = &mut s
        {
            o.insert("description".into(), Value::String(self.desc.clone()));
        }
        s
    }
}

/// 인자 타입. `Source/Table/Column/ResultHandle/Sql` 은 JSON 으로는 문자열이고, 장부(앱)가 실행 전에
/// 해석·검사한다(AI 카탈로그에서 숨긴 것은 "없음" — docs/90 2.2).
#[derive(Debug, Clone, PartialEq)]
pub enum ArgType {
    /// 문자열, 최대 `max` 글자(유니코드 스칼라 수).
    Str { max: usize },
    /// 정수, `min..=max`.
    Int { min: i64, max: i64 },
    /// 수(유한).
    Num,
    Bool,
    /// 주어진 값 중 하나(문자열).
    Enum(Vec<String>),
    /// 같은 타입의 배열.
    List(Box<ArgType>),
    /// 데이터 소스 이름 또는 ID.
    Source,
    /// 테이블 이름(스키마로 한정할 수 있음).
    Table,
    /// 열 이름.
    Column,
    /// 결과 핸들("결과 3").
    ResultHandle,
    /// SQL 글.
    Sql,
}

/// 이름·핸들 류 문자열의 길이 상한.
const NAME_MAX: usize = 512;
/// SQL 글의 길이 상한(모델이 보낸 거대한 글을 막는다).
pub const SQL_MAX: usize = 100_000;

impl ArgType {
    pub(crate) fn check(&self) -> Result<(), String> {
        match self {
            Self::Str { max } if *max == 0 => Err("Str max is 0".into()),
            Self::Int { min, max } if min > max => Err(format!("Int min {min} > max {max}")),
            Self::Enum(v) if v.is_empty() => Err("empty Enum".into()),
            Self::List(inner) if matches!(**inner, Self::List(_)) => Err("nested List".into()),
            Self::List(inner) => inner.check(),
            _ => Ok(()),
        }
    }

    /// 사람이 읽을 타입 이름(오류 글).
    fn expected(&self) -> String {
        match self {
            Self::Str { max } => format!("string (at most {max} characters)"),
            Self::Int { min, max } => format!("integer in {min}..={max}"),
            Self::Num => "number".into(),
            Self::Bool => "boolean".into(),
            Self::Enum(v) => format!("one of {}", v.join(", ")),
            Self::List(inner) => format!("array of {}", inner.expected()),
            Self::Source => "data source name (string)".into(),
            Self::Table => "table name (string)".into(),
            Self::Column => "column name (string)".into(),
            Self::ResultHandle => "result handle such as \"result 3\" (string)".into(),
            Self::Sql => "SQL text (string)".into(),
        }
    }

    pub(crate) fn json_schema(&self) -> Value {
        match self {
            Self::Str { max } => json!({ "type": "string", "maxLength": max }),
            Self::Int { min, max } => json!({ "type": "integer", "minimum": min, "maximum": max }),
            Self::Num => json!({ "type": "number" }),
            Self::Bool => json!({ "type": "boolean" }),
            Self::Enum(v) => json!({ "type": "string", "enum": v }),
            Self::List(inner) => json!({ "type": "array", "items": inner.json_schema() }),
            Self::Source | Self::Table | Self::Column | Self::ResultHandle => {
                json!({ "type": "string", "minLength": 1, "maxLength": NAME_MAX })
            }
            Self::Sql => json!({ "type": "string", "minLength": 1, "maxLength": SQL_MAX }),
        }
    }

    fn validate(&self, path: &str, v: &Value) -> Result<Value, ArgError> {
        let bad = || ArgError::Type { name: path.to_string(), expected: self.expected() };
        match self {
            Self::Str { max } => {
                let s = v.as_str().ok_or_else(bad)?;
                if s.chars().count() > *max {
                    return Err(ArgError::TooLong { name: path.to_string(), max: *max });
                }
                Ok(v.clone())
            }
            Self::Int { min, max } => {
                // 모델이 `5.0` 처럼 보내는 정수도 받는다(소수부가 없을 때만).
                let n = match v {
                    Value::Number(n) => n.as_i64().or_else(|| n.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 9.0e15).map(|f| f as i64)),
                    _ => None,
                }
                .ok_or_else(bad)?;
                if n < *min || n > *max {
                    return Err(ArgError::OutOfRange { name: path.to_string(), min: *min, max: *max, got: n });
                }
                Ok(Value::from(n))
            }
            Self::Num => match v.as_f64() {
                Some(f) if f.is_finite() => Ok(v.clone()),
                _ => Err(bad()),
            },
            Self::Bool => v.is_boolean().then(|| v.clone()).ok_or_else(bad),
            Self::Enum(allowed) => {
                let s = v.as_str().ok_or_else(bad)?;
                if allowed.iter().any(|a| a == s) {
                    Ok(v.clone())
                } else {
                    Err(ArgError::NotAllowed { name: path.to_string(), got: s.to_string(), allowed: allowed.clone() })
                }
            }
            Self::List(inner) => {
                let items = v.as_array().ok_or_else(bad)?;
                items
                    .iter()
                    .enumerate()
                    .map(|(i, item)| inner.validate(&format!("{path}[{i}]"), item))
                    .collect::<Result<Vec<_>, _>>()
                    .map(Value::Array)
            }
            Self::Source | Self::Table | Self::Column | Self::ResultHandle | Self::Sql => {
                let s = v.as_str().ok_or_else(bad)?;
                if s.trim().is_empty() {
                    return Err(ArgError::Empty { name: path.to_string() });
                }
                let max = if matches!(self, Self::Sql) { SQL_MAX } else { NAME_MAX };
                if s.chars().count() > max {
                    return Err(ArgError::TooLong { name: path.to_string(), max });
                }
                Ok(v.clone())
            }
        }
    }
}

/// 인자 이름: 소문자로 시작하는 소문자·숫자·`_`.
pub(crate) fn is_valid_arg_name(name: &str) -> bool {
    name.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

/// 인자 검사 오류. 글은 영어(모델이 읽고 고친다).
#[derive(Debug, Clone, PartialEq)]
pub enum ArgError {
    /// 인자가 JSON 객체가 아니다.
    NotObject,
    /// 모르는 인자.
    Unknown { name: String, known: Vec<String> },
    /// 필수 인자가 없다.
    Missing { name: String },
    /// 타입이 틀렸다.
    Type { name: String, expected: String },
    /// 정수가 범위 밖.
    OutOfRange { name: String, min: i64, max: i64, got: i64 },
    /// 글이 너무 길다.
    TooLong { name: String, max: usize },
    /// 빈 이름·SQL.
    Empty { name: String },
    /// 열거 밖 값.
    NotAllowed { name: String, got: String, allowed: Vec<String> },
}

impl fmt::Display for ArgError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotObject => write!(f, "arguments must be a JSON object"),
            Self::Unknown { name, known } if known.is_empty() => write!(f, "unknown argument '{name}' (this command takes no arguments)"),
            Self::Unknown { name, known } => write!(f, "unknown argument '{name}' (known: {})", known.join(", ")),
            Self::Missing { name } => write!(f, "missing required argument '{name}'"),
            Self::Type { name, expected } => write!(f, "argument '{name}' must be {expected}"),
            Self::OutOfRange { name, min, max, got } => write!(f, "argument '{name}' is {got}, must be in {min}..={max}"),
            Self::TooLong { name, max } => write!(f, "argument '{name}' is longer than {max} characters"),
            Self::Empty { name } => write!(f, "argument '{name}' must not be empty"),
            Self::NotAllowed { name, got, allowed } => write!(f, "argument '{name}' is '{got}', must be one of {}", allowed.join(", ")),
        }
    }
}

impl std::error::Error for ArgError {}

pub(crate) fn validate(specs: &[ArgSpec], args: &Value) -> Result<Map<String, Value>, ArgError> {
    let empty = Map::new();
    let obj = match args {
        Value::Null => &empty,
        Value::Object(o) => o,
        _ => return Err(ArgError::NotObject),
    };
    // 모르는 키부터: 철자가 틀린 선택 인자를 조용히 버리지 않는다.
    if let Some(k) = obj.keys().find(|k| !specs.iter().any(|s| &s.name == *k)) {
        return Err(ArgError::Unknown { name: k.clone(), known: specs.iter().map(|s| s.name.clone()).collect() });
    }
    let mut out = Map::new();
    for spec in specs {
        match obj.get(&spec.name) {
            None | Some(Value::Null) if spec.required => return Err(ArgError::Missing { name: spec.name.clone() }),
            None | Some(Value::Null) => {}
            Some(v) => {
                out.insert(spec.name.clone(), spec.ty.validate(&spec.name, v)?);
            }
        }
    }
    Ok(out)
}

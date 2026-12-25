//! 호스트 값: 엔진 밖(호스트 모듈)이 JS 값을 주고받는 꼴. 엔진 타입(rquickjs)을 밖으로 내보내지 않으려고 둔다.

use rust_decimal::Decimal;

/// JS 안전 정수 범위(±(2^53−1)). 이 안의 정수는 JS number 로 정확하다.
pub const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;

/// 호스트 함수의 인자·반환값.
///
/// JS 로 바꿀 때:
/// - `Int`: 안전 범위면 number, 넘으면 BigInt(값 하나 단위). 열 단위로 BigInt 를 고르려면 호출자가 `BigInt`를 쓴다.
/// - `Decimal`: 엔진 내장 `Decimal` 객체(정확한 `toString`, `valueOf` = Number).
/// - `Date`: JS `Date`(UTC 기준 밀리초).
/// - `Bytes`: `Uint8Array`(복사).
/// - `Object`: 일반 객체(순서 유지).
///
/// JS 에서 받을 때: 정수인 number(안전 범위)는 `Int`, 그 밖의 number 는 `Float`, BigInt 는 `BigInt`(i64 를 넘으면 오류),
/// `Decimal`·`Date`·`Uint8Array`·`ArrayBuffer`는 위 꼴로, 배열은 `Array`, 그 밖의 객체는 `Object`.
/// 함수·심벌은 받지 않는다(오류).
#[derive(Clone, Debug, PartialEq, Default)]
pub enum HostValue {
    #[default]
    Undefined,
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    BigInt(i64),
    Text(String),
    Bytes(Vec<u8>),
    Decimal(Decimal),
    /// UTC 1970-01-01 부터 밀리초.
    Date(f64),
    Array(Vec<HostValue>),
    Object(Vec<(String, HostValue)>),
}

impl HostValue {
    /// 객체 필드(이름 그대로).
    pub fn field(&self, name: &str) -> Option<&HostValue> {
        match self {
            HostValue::Object(fields) => fields.iter().find(|(k, _)| k == name).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn is_nullish(&self) -> bool {
        matches!(self, HostValue::Undefined | HostValue::Null)
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            HostValue::Text(s) => Some(s),
            _ => None,
        }
    }

    /// 정수로 읽기(number 정수·BigInt).
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            HostValue::Int(v) | HostValue::BigInt(v) => Some(*v),
            HostValue::Float(f) if f.fract() == 0.0 && f.abs() <= MAX_SAFE_INTEGER as f64 => Some(*f as i64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            HostValue::Int(v) | HostValue::BigInt(v) => Some(*v as f64),
            HostValue::Float(f) => Some(*f),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            HostValue::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// 오류 문구용 JS 타입 이름.
    pub fn type_name(&self) -> &'static str {
        match self {
            HostValue::Undefined => "undefined",
            HostValue::Null => "null",
            HostValue::Bool(_) => "boolean",
            HostValue::Int(_) | HostValue::Float(_) => "number",
            HostValue::BigInt(_) => "bigint",
            HostValue::Text(_) => "string",
            HostValue::Bytes(_) => "Uint8Array",
            HostValue::Decimal(_) => "Decimal",
            HostValue::Date(_) => "Date",
            HostValue::Array(_) => "Array",
            HostValue::Object(_) => "object",
        }
    }
}

impl From<&str> for HostValue {
    fn from(s: &str) -> Self {
        HostValue::Text(s.to_string())
    }
}

impl From<String> for HostValue {
    fn from(s: String) -> Self {
        HostValue::Text(s)
    }
}

impl From<bool> for HostValue {
    fn from(b: bool) -> Self {
        HostValue::Bool(b)
    }
}

impl From<i64> for HostValue {
    fn from(v: i64) -> Self {
        HostValue::Int(v)
    }
}

impl From<f64> for HostValue {
    fn from(v: f64) -> Self {
        HostValue::Float(v)
    }
}

impl<T: Into<HostValue>> From<Option<T>> for HostValue {
    fn from(v: Option<T>) -> Self {
        v.map_or(HostValue::Null, Into::into)
    }
}

/// 객체 만들기 도우미: `obj([("a", 1.into())])`.
pub fn obj<const N: usize>(fields: [(&str, HostValue); N]) -> HostValue {
    HostValue::Object(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

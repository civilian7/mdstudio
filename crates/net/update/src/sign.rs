//! 매니페스트 Ed25519 서명 검증(업데이트 서버 프로젝트 `lumi-update-core`의 규칙을 **바이트 단위로 같게** 따로 구현했다 —
//! 저장소 사이 path 의존을 만들지 않으려고). 대응 시험 벡터: `tests/vectors/server-v1.json`(서버 core 로 만든 공개 값).
//!
//! - 서명 대상 = `signature` 를 뺀 JSON 의 **정규형** 바이트: 객체 키를 바이트 순으로 정렬, 공백 없음, 문자열은 serde_json
//!   이스케이프(비 ASCII 는 UTF-8 그대로, 제어 문자만 이스케이프), 숫자는 정수만(부동소수가 있으면 거부).
//! - `signature` = `{alg: "ed25519", key_id, value}`. `value`는 base64(표준) 64바이트. `key_id` = SHA-256(공개 키 32바이트)의
//!   앞 8바이트 16진수.
//! - 공개 키는 앱 설정에 **고정(pin)**한다. 매니페스트가 알려 주는 키는 믿지 않는다.
//! - Ed25519 검증은 `ring`(rustls 가 이미 쓰는 판)이 한다.

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// 서명 검증 실패 이유.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignError {
    /// `signature` 가 없다.
    Missing,
    /// 알고리즘·형식이 틀리다.
    Format(&'static str),
    /// 키 ID 가 고정한 공개 키와 다르다.
    KeyMismatch,
    /// 서명이 맞지 않는다(변조 또는 다른 키).
    Invalid,
    /// 정규형을 만들 수 없는 값(부동소수 등).
    Canonical(&'static str),
}

impl std::fmt::Display for SignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SignError::Missing => write!(f, "no signature"),
            SignError::Format(m) | SignError::Canonical(m) => write!(f, "{m}"),
            SignError::KeyMismatch => write!(f, "the signature key id differs from the pinned public key"),
            SignError::Invalid => write!(f, "the signature is not valid"),
        }
    }
}

impl std::error::Error for SignError {}

/// 고정한 공개 키(32바이트).
#[derive(Clone, PartialEq, Eq)]
pub struct PublicKey([u8; 32]);

impl std::fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PublicKey({})", self.key_id())
    }
}

impl PublicKey {
    /// base64(표준) 32바이트. 앞뒤 공백은 무시한다.
    pub fn parse(text: &str) -> Result<PublicKey, &'static str> {
        let raw = STANDARD.decode(text.trim()).map_err(|_| "not valid base64")?;
        let raw: [u8; 32] = raw.try_into().map_err(|_| "an Ed25519 public key is 32 bytes")?;
        Ok(PublicKey(raw))
    }

    /// 공백·쉼표·세미콜론으로 나눈 여러 키(base64 32바이트씩). 비어 있으면 빈 목록, 같은 키는 한 번만.
    pub fn parse_list(text: &str) -> Result<Vec<PublicKey>, &'static str> {
        let mut out: Vec<PublicKey> = Vec::new();
        for part in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|p| !p.is_empty()) {
            let k = PublicKey::parse(part)?;
            if !out.contains(&k) {
                out.push(k);
            }
        }
        Ok(out)
    }

    /// 원시 32바이트.
    pub fn from_bytes(raw: [u8; 32]) -> PublicKey {
        PublicKey(raw)
    }

    /// 원시 32바이트(검증용).
    pub(crate) fn bytes(&self) -> &[u8; 32] {
        &self.0
    }

    /// base64(표준) 글.
    pub fn to_base64(&self) -> String {
        STANDARD.encode(self.0)
    }

    /// 키 ID: SHA-256(공개 키)의 앞 8바이트 16진수(16자).
    pub fn key_id(&self) -> String {
        Sha256::digest(self.0)[..8].iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// 정규형 JSON 바이트.
pub fn canonical_json(v: &Value) -> Result<Vec<u8>, SignError> {
    let mut out = Vec::new();
    write_canonical(v, &mut out)?;
    Ok(out)
}

fn write_canonical(v: &Value, out: &mut Vec<u8>) -> Result<(), SignError> {
    match v {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Number(n) => {
            if n.is_f64() {
                return Err(SignError::Canonical("floating-point numbers cannot be signed"));
            }
            out.extend_from_slice(n.to_string().as_bytes());
        }
        Value::String(s) => out.extend_from_slice(json_string(s).as_bytes()),
        Value::Array(a) => {
            out.push(b'[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_canonical(x, out)?;
            }
            out.push(b']');
        }
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
            out.push(b'{');
            for (i, k) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                out.extend_from_slice(json_string(k).as_bytes());
                out.push(b':');
                write_canonical(&m[k], out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

/// serde_json 이 문자열을 쓰는 규칙(서버와 같다).
fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// `signature` 를 뺀 정규형 바이트.
fn payload(v: &Value) -> Result<Vec<u8>, SignError> {
    let mut v = v.clone();
    match v.as_object_mut() {
        Some(o) => {
            o.remove("signature");
        }
        None => return Err(SignError::Format("the manifest is not a JSON object")),
    }
    canonical_json(&v)
}

/// 고정한 공개 키 하나로 검증한다([`verify_value_any`]의 한 키 판).
pub fn verify_value(v: &Value, key: &PublicKey) -> Result<(), SignError> {
    verify_value_any(v, std::slice::from_ref(key)).map(|_| ())
}

/// 고정한 공개 키 **여러 개**로 검증한다(키 교체 전환). `signature` 는 객체 하나이거나 객체 배열이다.
/// 서명마다 `alg`·`key_id`를 읽어 고정 키 중 키 ID 가 같은 것으로 검증하고, 하나라도 맞으면 그 키를 돌려준다.
/// 맞는 키 ID 가 하나도 없으면 [`SignError::KeyMismatch`], 키 ID 는 맞지만 서명이 틀리면 [`SignError::Invalid`].
pub fn verify_value_any<'k>(v: &Value, keys: &'k [PublicKey]) -> Result<&'k PublicKey, SignError> {
    let sig = v.get("signature").ok_or(SignError::Missing)?;
    let entries: Vec<&Value> = match sig {
        Value::Array(a) if !a.is_empty() => a.iter().collect(),
        Value::Array(_) => return Err(SignError::Missing),
        other => vec![other],
    };
    let payload = payload(v)?;
    let mut seen_id = false;
    let mut first_err: Option<SignError> = None;
    for entry in entries {
        match verify_entry(entry, keys, &payload) {
            Ok(k) => return Ok(k),
            Err(SignError::KeyMismatch) => {}
            Err(e) => {
                seen_id |= matches!(e, SignError::Invalid);
                first_err.get_or_insert(e);
            }
        }
    }
    if seen_id { Err(SignError::Invalid) } else { Err(first_err.unwrap_or(SignError::KeyMismatch)) }
}

fn verify_entry<'k>(sig: &Value, keys: &'k [PublicKey], payload: &[u8]) -> Result<&'k PublicKey, SignError> {
    let field = |name: &str| sig.get(name).and_then(Value::as_str).ok_or(SignError::Format("the signature field is malformed"));
    if field("alg")? != "ed25519" {
        return Err(SignError::Format("unsupported signature algorithm"));
    }
    let id = field("key_id")?;
    let key = keys.iter().find(|k| k.key_id() == id).ok_or(SignError::KeyMismatch)?;
    let raw = STANDARD.decode(field("value")?).map_err(|_| SignError::Format("the signature is not valid base64"))?;
    if raw.len() != 64 {
        return Err(SignError::Format("the signature has the wrong length"));
    }
    UnparsedPublicKey::new(&ED25519, key.0).verify(payload, &raw).map_err(|_| SignError::Invalid)?;
    Ok(key)
}

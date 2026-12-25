//! 매니페스트 서명 검증(docs/41): 업데이트 서버 프로젝트(`lumi-update-core`)가 만든 고정 벡터와 같은 결과를 내는지,
//! 정규형 바이트가 서버와 같은지, 변조·키 불일치·서명 없음·롤백, 서명 요구 fetch.
//!
//! 벡터 `vectors/server-v1.json`: 서버 core 의 `sign_value`로 시험 키(공개 시험 시드)로 만든 **공개 값**(공개 키·매니페스트·서명·
//! 정규형 바이트)만 들어 있다. 비밀 키는 없다.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use lumi_update::{FetchOptions, PublicKey, SignError, Signed, UpdateError, Verdict, canonical_json, compare, fetch_with, manifest_from_value, verify_value};
use serde_json::{Value, json};

fn vector() -> Value {
    serde_json::from_str(include_str!("vectors/server-v1.json")).unwrap()
}

fn key_of(v: &Value) -> PublicKey {
    PublicKey::parse(v["public_key"].as_str().unwrap()).unwrap()
}

#[test]
fn server_vector_verifies_and_canonical_bytes_are_identical() {
    let v = vector();
    let key = key_of(&v);
    assert_eq!(key.key_id(), v["key_id"].as_str().unwrap(), "키 ID 규칙이 서버와 같다");
    verify_value(&v["manifest"], &key).expect("서버가 만든 서명이 통과");
    // 서명 대상 바이트가 서버 정규형과 한 바이트도 다르지 않다(한글·이스케이프·키 정렬 포함)
    let mut unsigned = v["manifest"].clone();
    unsigned.as_object_mut().unwrap().remove("signature");
    assert_eq!(String::from_utf8(canonical_json(&unsigned).unwrap()).unwrap(), v["canonical"].as_str().unwrap());
    // 직렬화를 거쳐 키 순서·공백이 바뀌어도 통과
    let pretty: Value = serde_json::from_str(&serde_json::to_string_pretty(&v["manifest"]).unwrap()).unwrap();
    verify_value(&pretty, &key).unwrap();
    let reversed = {
        let mut m = serde_json::Map::new();
        for (k, x) in v["manifest"].as_object().unwrap().iter().rev() {
            m.insert(k.clone(), x.clone());
        }
        Value::Object(m)
    };
    verify_value(&reversed, &key).unwrap();
}

#[test]
fn tamper_wrong_key_missing_and_odd_signatures_fail() {
    let v = vector();
    let key = key_of(&v);
    let m = &v["manifest"];
    let mut t = m.clone();
    t["download_url"] = json!("https://evil.test/x.zip");
    assert_eq!(verify_value(&t, &key), Err(SignError::Invalid));
    let mut t = m.clone();
    t["future"]["z"][2]["b"] = json!(false);
    assert_eq!(verify_value(&t, &key), Err(SignError::Invalid), "모르는 필드도 서명 범위");
    let mut t = m.clone();
    t.as_object_mut().unwrap().remove("signature");
    assert_eq!(verify_value(&t, &key), Err(SignError::Missing));
    let other = PublicKey::parse("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=").unwrap();
    assert_eq!(verify_value(m, &other), Err(SignError::KeyMismatch));
    let mut t = m.clone();
    t["signature"]["alg"] = json!("rsa");
    assert!(matches!(verify_value(&t, &key), Err(SignError::Format(_))));
    let mut t = m.clone();
    t["signature"]["value"] = json!("AAAA");
    assert!(matches!(verify_value(&t, &key), Err(SignError::Format(_))));
    // 부동소수가 끼면 정규형을 만들 수 없어 거부
    let mut t = m.clone();
    t["size_ratio"] = json!(1.5);
    assert!(matches!(verify_value(&t, &key), Err(SignError::Canonical(_))));
}

#[test]
fn public_key_text_must_be_32_bytes_of_base64() {
    assert!(PublicKey::parse(vector()["public_key"].as_str().unwrap()).is_ok());
    assert!(PublicKey::parse("  6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=\n").is_ok(), "앞뒤 공백 무시");
    assert!(PublicKey::parse("").is_err());
    assert!(PublicKey::parse("not base64!").is_err());
    assert!(PublicKey::parse("AAAA").is_err(), "길이");
}

#[test]
fn manifest_reads_downloads_platform_channel_and_ignores_unknown_fields() {
    let m = manifest_from_value(&vector()["manifest"]).unwrap();
    assert_eq!(m.version.to_string(), "9.9.9");
    assert_eq!((m.channel.as_deref(), m.platform.as_deref()), (Some("stable"), Some("win-x64")));
    assert_eq!(m.downloads.len(), 2);
    let mac = m.download_for("mac-arm64").unwrap();
    assert_eq!((mac.sha256.as_deref(), mac.size), (Some("bb22"), Some(90000000)));
    assert!(m.download_for("linux-x64").is_none());
    // https 가 아닌 downloads 항목은 버린다
    let v = json!({"version":"1.0.0","downloads":[{"platform":"win-x64","url":"http://x/a.zip","sha256":"a","size":1},{"platform":"mac-x64","url":"https://x/b.zip"}]});
    let m = manifest_from_value(&v).unwrap();
    assert_eq!(m.downloads.len(), 1);
    assert_eq!(m.downloads[0].platform, "mac-x64");
    // 더 새 schema 는 알림을 건너뛴다
    assert_eq!(manifest_from_value(&json!({"version":"1.0.0","schema":2})), Err(UpdateError::UnsupportedSchema(2)));
}

#[test]
fn rollback_is_ignored_even_when_signed() {
    let m = manifest_from_value(&vector()["manifest"]).unwrap(); // 9.9.9
    assert!(matches!(compare("9.9.9", m.clone(), None).unwrap(), Verdict::UpToDate(_)));
    assert!(matches!(compare("10.0.0", m.clone(), None).unwrap(), Verdict::UpToDate(_)), "서명된 오래된 매니페스트 재전송은 무시");
    assert!(matches!(compare("9.9.8", m, None).unwrap(), Verdict::Newer(_)));
}

/// 요청마다 `(상태, 본문)`을 차례로 돌려주는 서버. `(주소, 받은 요청 첫 줄들)`.
fn serve(responses: Vec<(&'static str, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/sqlstudio/latest.json", listener.local_addr().unwrap());
    let lines = Arc::new(Mutex::new(Vec::new()));
    let l2 = lines.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut buf = [0u8; 4096];
            let n = stream.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let i = {
                let mut g = l2.lock().unwrap();
                g.push(head.lines().next().unwrap_or("").to_string());
                g.len() - 1
            };
            let (status, body) = &responses[i.min(responses.len() - 1)];
            let out = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            let _ = stream.write_all(out.as_bytes());
        }
    });
    (url, lines)
}

fn opts(key: Option<&str>) -> FetchOptions {
    FetchOptions { platform: Some("win-x64".into()), channel: Some("stable".into()), public_key: key.map(str::to_string) }
}

#[tokio::test(flavor = "multi_thread")]
async fn signed_manifest_is_required_when_a_key_is_pinned() {
    let v = vector();
    let key = v["public_key"].as_str().unwrap().to_string();
    let signed = v["manifest"].to_string();
    // 서명 통과 + 쿼리가 붙는다
    let (url, lines) = serve(vec![("200 OK", signed.clone())]);
    let f = fetch_with(&url, "0.1.0", &opts(Some(&key))).await.unwrap();
    assert_eq!(f.signed, Signed::Verified(v["key_id"].as_str().unwrap().to_string()));
    assert_eq!(f.manifest.version.to_string(), "9.9.9");
    let first = lines.lock().unwrap()[0].clone();
    assert!(first.starts_with("GET /sqlstudio/latest.json?channel=stable&platform=win-x64 "), "{first}");
    // 변조
    let mut t = v["manifest"].clone();
    t["download_url"] = json!("https://evil.test/x.zip");
    let (url, _) = serve(vec![("200 OK", t.to_string())]);
    assert!(matches!(fetch_with(&url, "0.1.0", &opts(Some(&key))).await, Err(UpdateError::BadSignature(_))));
    // 서명 없음
    let mut u = v["manifest"].clone();
    u.as_object_mut().unwrap().remove("signature");
    let (url, _) = serve(vec![("200 OK", u.to_string())]);
    assert_eq!(fetch_with(&url, "0.1.0", &opts(Some(&key))).await, Err(UpdateError::Unsigned));
    // 키가 없으면 서명 없이 받되 검증 안 함으로 표시
    let (url, _) = serve(vec![("200 OK", u.to_string())]);
    let f = fetch_with(&url, "0.1.0", &opts(None)).await.unwrap();
    assert_eq!(f.signed, Signed::NotChecked);
    // 틀린 키·망가진 키
    let (url, _) = serve(vec![("200 OK", signed.clone())]);
    assert!(matches!(fetch_with(&url, "0.1.0", &opts(Some("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="))).await, Err(UpdateError::BadSignature(_))));
    assert!(matches!(fetch_with(&url, "0.1.0", &opts(Some("zzz"))).await, Err(UpdateError::BadSignature(_))));
    // 더 새 schema
    let (url, _) = serve(vec![("200 OK", json!({"schema": 2, "version": "9.9.9"}).to_string())]);
    assert_eq!(fetch_with(&url, "0.1.0", &opts(None)).await, Err(UpdateError::UnsupportedSchema(2)));
}

#[tokio::test(flavor = "multi_thread")]
async fn platform_404_retries_without_the_platform_query() {
    let (url, lines) = serve(vec![("404 Not Found", "{}".into()), ("200 OK", json!({"version": "2.0.0"}).to_string())]);
    let f = fetch_with(&url, "0.1.0", &opts(None)).await.unwrap();
    assert_eq!(f.manifest.version.to_string(), "2.0.0");
    let g = lines.lock().unwrap().clone();
    assert!(g[0].contains("platform=win-x64") && g[1].contains("channel=stable") && !g[1].contains("platform"), "{g:?}");
}

// ---- 공개 키 여러 개(키 교체 전환) ----

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};

struct TestKey {
    pair: Ed25519KeyPair,
}

impl TestKey {
    fn from_seed(seed: u8) -> TestKey {
        TestKey { pair: Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap() }
    }
    fn public(&self) -> String {
        STANDARD.encode(self.pair.public_key().as_ref())
    }
    fn id(&self) -> String {
        PublicKey::parse(&self.public()).unwrap().key_id()
    }
    /// 서버 규칙과 같은 서명 항목.
    fn entry(&self, manifest_without_sig: &Value) -> Value {
        let bytes = canonical_json(manifest_without_sig).unwrap();
        json!({"alg": "ed25519", "key_id": self.id(), "value": STANDARD.encode(self.pair.sign(&bytes).as_ref())})
    }
}

fn base_manifest() -> Value {
    json!({"schema": 1, "version": "3.0.0", "download_url": "https://example.test/x.zip"})
}

fn with_sigs(sigs: Vec<Value>, as_array: bool) -> Value {
    let mut m = base_manifest();
    m["signature"] = if as_array { Value::Array(sigs) } else { sigs.into_iter().next().unwrap() };
    m
}

#[test]
fn several_pinned_keys_accept_a_signature_from_any_of_them() {
    let (old, new) = (TestKey::from_seed(1), TestKey::from_seed(2));
    let list = PublicKey::parse_list(&format!("{}, {}\n{}", old.public(), new.public(), old.public())).unwrap();
    assert_eq!(list.len(), 2, "같은 키는 한 번만");
    let m_old = with_sigs(vec![old.entry(&base_manifest())], false);
    let m_new = with_sigs(vec![new.entry(&base_manifest())], false);
    assert_eq!(lumi_update::verify_value_any(&m_old, &list).unwrap().key_id(), old.id());
    assert_eq!(lumi_update::verify_value_any(&m_new, &list).unwrap().key_id(), new.id());
    // 새 키만 고정한 앱은 옛 키 서명을 거절한다
    let only_new = PublicKey::parse_list(&new.public()).unwrap();
    assert_eq!(lumi_update::verify_value_any(&m_old, &only_new), Err(SignError::KeyMismatch));
}

#[test]
fn signature_array_lets_old_and_new_clients_both_verify() {
    let (old, new) = (TestKey::from_seed(1), TestKey::from_seed(2));
    // 서버가 전환 기간에 두 키로 모두 서명한다
    let m = with_sigs(vec![new.entry(&base_manifest()), old.entry(&base_manifest())], true);
    for k in [&old, &new] {
        let keys = PublicKey::parse_list(&k.public()).unwrap();
        assert_eq!(lumi_update::verify_value_any(&m, &keys).unwrap().key_id(), k.id());
    }
    // 한 서명이 깨져도 맞는 다른 서명이 있으면 통과, 고정한 키의 서명이 깨졌으면 실패
    let mut broken = m.clone();
    broken["signature"][1]["value"] = json!(STANDARD.encode([0u8; 64]));
    let only_new = PublicKey::parse_list(&new.public()).unwrap();
    assert!(lumi_update::verify_value_any(&broken, &only_new).is_ok());
    let only_old = PublicKey::parse_list(&old.public()).unwrap();
    assert_eq!(lumi_update::verify_value_any(&broken, &only_old), Err(SignError::Invalid));
    // 내용을 바꾸면 모두 실패
    let mut t = m.clone();
    t["version"] = json!("9.0.0");
    assert_eq!(lumi_update::verify_value_any(&t, &only_new), Err(SignError::Invalid));
    // 빈 배열은 서명 없음
    let mut e = base_manifest();
    e["signature"] = json!([]);
    assert_eq!(lumi_update::verify_value_any(&e, &only_new), Err(SignError::Missing));
}

#[test]
fn parse_list_rejects_one_bad_entry_and_accepts_empty() {
    assert!(PublicKey::parse_list("").unwrap().is_empty());
    let k = TestKey::from_seed(3).public();
    assert!(PublicKey::parse_list(&format!("{k} nope")).is_err());
    assert_eq!(PublicKey::parse_list(&format!("  {k};{k} ")).unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn fetch_with_two_pinned_keys_reports_which_one_verified() {
    let (old, new) = (TestKey::from_seed(1), TestKey::from_seed(2));
    let m = with_sigs(vec![new.entry(&base_manifest())], false);
    let pinned = format!("{} {}", old.public(), new.public());
    let (url, _) = serve(vec![("200 OK", m.to_string())]);
    let f = fetch_with(&url, "0.1.0", &opts(Some(&pinned))).await.unwrap();
    assert_eq!(f.signed, Signed::Verified(new.id()));
    let (url, _) = serve(vec![("200 OK", m.to_string())]);
    let only_old = old.public();
    assert!(matches!(fetch_with(&url, "0.1.0", &opts(Some(&only_old))).await, Err(UpdateError::BadSignature(_))));
}

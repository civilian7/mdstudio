//! 릴리스 해시 파일 `SHA256SUMS`와 그 분리 서명 `SHA256SUMS.sig`(docs/50 2.4·2.5).
//!
//! - `SHA256SUMS` = `sha256sum` 꼴 줄: `<64 hex>  <이름>`(이진 표시 `*<이름>` 허용), `#` 주석·빈 줄 무시.
//! - `SHA256SUMS.sig` = 줄마다 `ed25519 <key_id> <base64 서명 64바이트>`. 서명 대상은 `SHA256SUMS` **파일 바이트 그대로**.
//!   키 교체 기간엔 줄을 여러 개 둔다(고정 키 중 키 ID 가 맞는 줄 하나만 검증되면 통과).

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, Ed25519KeyPair, KeyPair, UnparsedPublicKey};

use crate::sign::{PublicKey, SignError};

/// 해시 파일 한 줄.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SumEntry {
    /// 소문자 64자 16진.
    pub sha256: String,
    pub name: String,
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `SHA256SUMS` 글을 읽는다. 형식이 틀린 줄이 있으면 오류(조용히 건너뛰지 않는다).
pub fn parse_sums(text: &str) -> Result<Vec<SumEntry>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let (hash, rest) = line.split_once(char::is_whitespace).ok_or_else(|| format!("line {}: expected '<sha256>  <name>'", i + 1))?;
        if !is_hex64(hash) {
            return Err(format!("line {}: not a SHA-256 hash", i + 1));
        }
        let name = rest.trim_start();
        let name = name.strip_prefix('*').unwrap_or(name).trim_end();
        if name.is_empty() || name.contains(['/', '\\']) {
            return Err(format!("line {}: bad file name", i + 1));
        }
        out.push(SumEntry { sha256: hash.to_ascii_lowercase(), name: name.to_string() });
    }
    if out.is_empty() {
        return Err("no entries".into());
    }
    Ok(out)
}

/// 이름(대소문자 무시)으로 해시를 찾는다. 같은 이름이 여럿이고 값이 다르면 `None`(애매하면 믿지 않는다).
pub fn find_sum<'a>(sums: &'a [SumEntry], name: &str) -> Option<&'a str> {
    let mut found: Option<&str> = None;
    for e in sums.iter().filter(|e| e.name.eq_ignore_ascii_case(name)) {
        match found {
            Some(h) if h != e.sha256 => return None,
            _ => found = Some(&e.sha256),
        }
    }
    found
}

/// 해시 파일 바이트에 대한 분리 서명을 고정 키 여러 개로 검증한다. 맞는 키를 돌려준다.
pub fn verify_sums_sig<'k>(sums: &[u8], sig_text: &str, keys: &'k [PublicKey]) -> Result<&'k PublicKey, SignError> {
    let mut seen_id = false;
    let mut any_line = false;
    for line in sig_text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        any_line = true;
        let parts: Vec<&str> = line.split_whitespace().collect();
        let [alg, id, value] = parts[..] else { return Err(SignError::Format("the signature line is malformed")) };
        if alg != "ed25519" {
            return Err(SignError::Format("unsupported signature algorithm"));
        }
        let Some(key) = keys.iter().find(|k| k.key_id() == id) else { continue };
        seen_id = true;
        let raw = STANDARD.decode(value).map_err(|_| SignError::Format("the signature is not valid base64"))?;
        if raw.len() != 64 {
            return Err(SignError::Format("the signature has the wrong length"));
        }
        if UnparsedPublicKey::new(&ED25519, key.bytes()).verify(sums, &raw).is_ok() {
            return Ok(key);
        }
    }
    if !any_line {
        Err(SignError::Missing)
    } else if seen_id {
        Err(SignError::Invalid)
    } else {
        Err(SignError::KeyMismatch)
    }
}

/// 서명 한 줄을 만든다(릴리스 도구·시험용). `pkcs8` = Ed25519 개인 키(PKCS#8 v2, `ring` 이 만든 꼴).
pub fn sign_sums_line(sums: &[u8], pkcs8: &[u8]) -> Result<String, String> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|_| "not an Ed25519 PKCS#8 private key".to_string())?;
    let public = PublicKey::from_bytes(pair.public_key().as_ref().try_into().map_err(|_| "bad public key length".to_string())?);
    let sig = pair.sign(sums);
    Ok(format!("ed25519 {} {}", public.key_id(), STANDARD.encode(sig.as_ref())))
}

/// 개인 키에서 공개 키(릴리스 도구·시험용).
pub fn public_key_of(pkcs8: &[u8]) -> Result<PublicKey, String> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8).map_err(|_| "not an Ed25519 PKCS#8 private key".to_string())?;
    Ok(PublicKey::from_bytes(pair.public_key().as_ref().try_into().map_err(|_| "bad public key length".to_string())?))
}

/// 새 개인 키(PKCS#8 바이트, 릴리스 도구·시험용). 운영 키는 앱 밖에서 한 번 만들고 저장소에 넣지 않는다.
pub fn generate_pkcs8() -> Result<Vec<u8>, String> {
    let rng = ring::rand::SystemRandom::new();
    Ed25519KeyPair::generate_pkcs8(&rng).map(|d| d.as_ref().to_vec()).map_err(|_| "key generation failed".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    #[test]
    fn sums_parse_both_markers_and_reject_bad_lines() {
        let s = parse_sums(&format!("# c\n{H}  SQLStudio-1.0.0-win-x64.zip\r\n{}  *other.zip\n\n", H.to_uppercase())).unwrap();
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].sha256, H, "소문자로");
        assert_eq!(s[1].name, "other.zip");
        assert_eq!(find_sum(&s, "sqlstudio-1.0.0-WIN-x64.zip"), Some(H));
        assert!(parse_sums("abc  x.zip").is_err());
        assert!(parse_sums(&format!("{H}  ../x.zip")).is_err());
        assert!(parse_sums("").is_err());
        let other = H.replace('0', "1");
        let twice = parse_sums(&format!("{H}  a.zip\n{other}  A.ZIP")).unwrap();
        assert_eq!(find_sum(&twice, "a.zip"), None, "값이 다른 같은 이름은 믿지 않는다");
    }

    #[test]
    fn signature_round_trip_rotation_and_tamper() {
        let k1 = generate_pkcs8().unwrap();
        let k2 = generate_pkcs8().unwrap();
        let sums = format!("{H}  SQLStudio-1.0.0-win-x64.zip\n");
        let line1 = sign_sums_line(sums.as_bytes(), &k1).unwrap();
        let line2 = sign_sums_line(sums.as_bytes(), &k2).unwrap();
        let p1 = public_key_of(&k1).unwrap();
        let p2 = public_key_of(&k2).unwrap();
        assert_eq!(verify_sums_sig(sums.as_bytes(), &line1, std::slice::from_ref(&p1)).unwrap(), &p1);
        // 교체 기간: 두 줄, 고정 키는 새 키 하나
        let both = format!("# v1\n{line1}\n{line2}\n");
        assert_eq!(verify_sums_sig(sums.as_bytes(), &both, std::slice::from_ref(&p2)).unwrap(), &p2);
        // 변조
        assert_eq!(verify_sums_sig(format!("{sums} ").as_bytes(), &line1, std::slice::from_ref(&p1)), Err(SignError::Invalid));
        // 다른 키만 고정
        assert_eq!(verify_sums_sig(sums.as_bytes(), &line1, std::slice::from_ref(&p2)), Err(SignError::KeyMismatch));
        assert_eq!(verify_sums_sig(sums.as_bytes(), "# empty\n", std::slice::from_ref(&p1)), Err(SignError::Missing));
        assert!(matches!(verify_sums_sig(sums.as_bytes(), "rsa x y", std::slice::from_ref(&p1)), Err(SignError::Format(_))));
    }
}

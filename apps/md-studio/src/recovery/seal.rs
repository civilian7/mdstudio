//! 복구 사본 봉인(2026-11-15, docs/93 「받아들인 위험」 정리): 디스크에 남는 복구 사본을 암호화한다.
//!
//! - **형식**: 머리 8바이트 = 마법 `MDSRCV` + 판(1) + 방식, 그 뒤 방식별 본문. 머리가 없으면 옛 판의 평문 JSON 이다
//!   (읽어서 복구 제안만 하고, 되살린 뒤 지운다 — 다음 틱이 암호문으로 다시 적는다).
//! - **Windows**: DPAPI 사용자 범위(`CryptProtectData`, `CRYPTPROTECT_UI_FORBIDDEN`) — 키는 OS 가 사용자 로그온 비밀에서
//!   끌어내므로 따로 둘 키가 없다. 머리 8바이트를 추가 엔트로피로 넘겨 머리를 바꾼 사본은 풀리지 않는다.
//! - **macOS·Linux**: OS 키 저장소(`ext::secrets`, keyring — 키체인·Secret Service)의 계정 [`KEY_ACCOUNT`] 에 무작위
//!   32바이트 키를 두고 ChaCha20-Poly1305(ring, 저장소가 이미 쓰는 크레이트)로 봉인한다. 본문 = 논스 12 + 암호문 + 태그 16,
//!   머리는 AAD.
//! - **키를 못 얻으면 쓰지 않는다**(평문 폴백 없음). 한 번 정한 결과는 실행 끝까지 둔다(키체인 거절 창이 틱마다 뜨지 않게).

use std::sync::OnceLock;

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};

/// 마법 바이트.
const MAGIC: &[u8; 6] = b"MDSRCV";
/// 형식 판.
const VERSION: u8 = 1;
/// 머리 길이(마법 + 판 + 방식).
const HEAD: usize = 8;
/// 방식: DPAPI 사용자 범위.
const SCHEME_DPAPI: u8 = 1;
/// 방식: ChaCha20-Poly1305, 키는 OS 키 저장소.
const SCHEME_AEAD: u8 = 2;
/// macOS·Linux 키를 두는 키 저장소 계정(서비스는 `ext::secrets::service()`).
#[cfg_attr(windows, allow(dead_code))]
pub(crate) const KEY_ACCOUNT: &str = "recovery-key";

/// 봉인 수단.
pub(crate) enum Sealer {
    #[cfg(windows)]
    Dpapi,
    // Windows 는 DPAPI 를 쓰고 AEAD 는 다른 OS·시험에서만 만든다
    #[cfg_attr(windows, allow(dead_code))]
    Aead(LessSafeKey),
}

impl Sealer {
    /// 주어진 32바이트 키의 AEAD 봉인(키 저장소 키, 시험).
    #[cfg_attr(windows, allow(dead_code))]
    pub(crate) fn aead(key: &[u8; 32]) -> Option<Self> {
        UnboundKey::new(&CHACHA20_POLY1305, key).ok().map(|k| Self::Aead(LessSafeKey::new(k)))
    }

    fn scheme(&self) -> u8 {
        match self {
            #[cfg(windows)]
            Self::Dpapi => SCHEME_DPAPI,
            Self::Aead(_) => SCHEME_AEAD,
        }
    }
}

fn head(scheme: u8) -> [u8; HEAD] {
    let mut h = [0u8; HEAD];
    h[..6].copy_from_slice(MAGIC);
    h[6] = VERSION;
    h[7] = scheme;
    h
}

/// 이 실행이 쓸 봉인 수단(처음 부를 때 정한다). `None` 이면 복구 사본 기능을 끈다.
pub(crate) fn sealer() -> Option<&'static Sealer> {
    static S: OnceLock<Option<Sealer>> = OnceLock::new();
    S.get_or_init(|| {
        let s = platform_sealer();
        if s.is_none() {
            log::warn!("복구 사본 키를 얻지 못해 복구 사본을 쓰지 않는다(평문으로 쓰지 않음)");
        }
        s
    })
    .as_ref()
}

#[cfg(windows)]
fn platform_sealer() -> Option<Sealer> {
    // DPAPI 가 이 사용자 문맥에서 실제로 되는지 한 번 확인한다(서비스 계정·프로필 없는 문맥 등)
    let probe = seal(&Sealer::Dpapi, b"probe")?;
    (open_with(Some(&Sealer::Dpapi), &probe)?.as_slice() == b"probe").then_some(Sealer::Dpapi)
}

#[cfg(not(windows))]
fn platform_sealer() -> Option<Sealer> {
    let decode = |s: &str| -> Option<[u8; 32]> {
        let s = s.trim();
        if s.len() != 64 {
            return None;
        }
        let mut k = [0u8; 32];
        for (i, b) in k.iter_mut().enumerate() {
            *b = u8::from_str_radix(s.get(i * 2..i * 2 + 2)?, 16).ok()?;
        }
        Some(k)
    };
    let key = match crate::ext::secrets::get(KEY_ACCOUNT) {
        Ok(Some(s)) => decode(&s)?,
        Ok(None) => {
            let mut k = [0u8; 32];
            SystemRandom::new().fill(&mut k).ok()?;
            let hex: String = k.iter().map(|b| format!("{b:02x}")).collect();
            crate::ext::secrets::set(KEY_ACCOUNT, &hex).map_err(|e| log::warn!("복구 사본 키를 키 저장소에 두지 못함: {e}")).ok()?;
            // 다시 읽어 실제로 들어갔는지 확인한다(저장이 조용히 무시되는 백엔드)
            match crate::ext::secrets::get(KEY_ACCOUNT) {
                Ok(Some(s)) if decode(&s) == Some(k) => k,
                _ => return None,
            }
        }
        Err(e) => {
            log::warn!("복구 사본 키를 키 저장소에서 읽지 못함: {e}");
            return None;
        }
    };
    Sealer::aead(&key)
}

/// 봉인: 머리 + 본문. 실패하면 `None`(그때는 쓰지 않는다).
pub(crate) fn seal(s: &Sealer, plain: &[u8]) -> Option<Vec<u8>> {
    seal_owned(s, plain.to_vec())
}

/// [`seal`] 과 같은 결과. 평문을 넘겨받아 암호문이 나오는 대로 놓는다 — 큰 사본(100 MB)에서 평문·암호문·결과가 한꺼번에 떠 있지
/// 않게(2026-11-18: 셋 → 둘).
pub(crate) fn seal_owned(s: &Sealer, plain: Vec<u8>) -> Option<Vec<u8>> {
    let h = head(s.scheme());
    let mut out = h.to_vec();
    match s {
        #[cfg(windows)]
        Sealer::Dpapi => dpapi::protect_into(plain, &h, &mut out)?,
        Sealer::Aead(key) => {
            let mut nonce = [0u8; NONCE_LEN];
            SystemRandom::new().fill(&mut nonce).ok()?;
            let mut buf = plain;
            key.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(h), &mut buf).ok()?;
            out.reserve_exact(NONCE_LEN + buf.len());
            out.extend_from_slice(&nonce);
            out.extend_from_slice(&buf);
        }
    }
    Some(out)
}

/// 봉인된 사본인가(머리로 가린다).
pub(crate) fn is_sealed(bytes: &[u8]) -> bool {
    bytes.len() >= HEAD && &bytes[..6] == MAGIC
}

/// 읽기: 봉인된 사본이면 주어진 봉인 수단으로 풀고, 머리가 없으면 옛 평문으로 보고 그대로 돌려준다. 풀 수 없으면 `None`.
pub(crate) fn open_with(s: Option<&Sealer>, bytes: &[u8]) -> Option<Vec<u8>> {
    if !is_sealed(bytes) {
        return Some(bytes.to_vec());
    }
    let (h, body) = bytes.split_at(HEAD);
    if h[6] != VERSION {
        return None;
    }
    match (h[7], s?) {
        #[cfg(windows)]
        (SCHEME_DPAPI, _) => dpapi::unprotect(body, h),
        (SCHEME_AEAD, Sealer::Aead(key)) => {
            if body.len() < NONCE_LEN {
                return None;
            }
            let (nonce, ct) = body.split_at(NONCE_LEN);
            let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
            let mut buf = ct.to_vec();
            let plain = key.open_in_place(nonce, Aad::from(h), &mut buf).ok()?;
            Some(plain.to_vec())
        }
        _ => None,
    }
}

#[cfg(windows)]
mod dpapi {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

    fn blob(b: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() }
    }

    /// DPAPI 가 돌려준 블롭을 복사하고 풀어 준다.
    fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        if out.pbData.is_null() {
            return Vec::new();
        }
        // SAFETY: 성공한 CryptProtectData/CryptUnprotectData 가 LocalAlloc 으로 cbData 바이트를 돌려준다. 복사한 뒤 LocalFree.
        let v = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
        // SAFETY: 위 블롭은 DPAPI 가 LocalAlloc 한 것이다.
        unsafe { LocalFree(out.pbData.cast()) };
        v
    }

    /// 평문을 봉인해 `out` 뒤에 붙인다. 평문은 DPAPI 가 끝나자마자 놓고(그 뒤에 암호문을 옮긴다), 암호문은 한 번만 복사한다.
    pub(super) fn protect_into(plain: Vec<u8>, entropy: &[u8], out: &mut Vec<u8>) -> Option<()> {
        if u32::try_from(plain.len()).is_err() {
            return None;
        }
        let (input, ent) = (blob(&plain), blob(entropy));
        let mut sealed = CRYPT_INTEGER_BLOB::default();
        // SAFETY: 입력 블롭은 호출 동안 살아 있는 `plain`·`entropy` 를 가리키고(DPAPI 는 읽기만 한다), 출력은 아래에서 푼다.
        let ok = unsafe { CryptProtectData(&input, std::ptr::null(), &ent, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut sealed) };
        drop(plain);
        if ok == 0 || sealed.pbData.is_null() {
            return None;
        }
        out.reserve_exact(sealed.cbData as usize);
        // SAFETY: 성공한 CryptProtectData 가 LocalAlloc 으로 cbData 바이트를 돌려준다. 복사한 뒤 LocalFree.
        out.extend_from_slice(unsafe { std::slice::from_raw_parts(sealed.pbData, sealed.cbData as usize) });
        // SAFETY: 위 블롭은 DPAPI 가 LocalAlloc 한 것이다.
        unsafe { LocalFree(sealed.pbData.cast()) };
        Some(())
    }

    pub(super) fn unprotect(sealed: &[u8], entropy: &[u8]) -> Option<Vec<u8>> {
        let (input, ent) = (blob(sealed), blob(entropy));
        let mut out = CRYPT_INTEGER_BLOB::default();
        // SAFETY: protect 와 같다. 설명 문자열은 받지 않는다(null).
        let ok = unsafe { CryptUnprotectData(&input, std::ptr::null_mut(), &ent, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out) };
        (ok != 0).then(|| take(out))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aead_round_trip_and_tamper() {
        let s = Sealer::aead(&[7u8; 32]).unwrap();
        let sealed = seal(&s, b"{\"text\":\"\xED\x95\x9C\xEA\xB8\x80\"}").unwrap();
        assert!(is_sealed(&sealed) && sealed[7] == SCHEME_AEAD);
        assert!(!sealed.windows(6).any(|w| w == b"\"text\""), "평문이 남지 않는다");
        assert_eq!(open_with(Some(&s), &sealed).unwrap(), b"{\"text\":\"\xED\x95\x9C\xEA\xB8\x80\"}");
        // 다른 키·바뀐 본문·바뀐 머리는 풀리지 않는다
        assert!(open_with(Some(&Sealer::aead(&[8u8; 32]).unwrap()), &sealed).is_none());
        let mut t = sealed.clone();
        *t.last_mut().unwrap() ^= 1;
        assert!(open_with(Some(&s), &t).is_none());
        let mut t = sealed.clone();
        t[6] = 9;
        assert!(open_with(Some(&s), &t).is_none());
        // 키가 없으면 봉인된 사본은 읽지 못하고, 옛 평문은 그대로 읽힌다
        assert!(open_with(None, &sealed).is_none());
        assert_eq!(open_with(None, b"{\"a\":1}").unwrap(), b"{\"a\":1}");
    }

    #[cfg(windows)]
    #[test]
    fn dpapi_round_trip() {
        let s = Sealer::Dpapi;
        let sealed = seal(&s, "비밀 글".as_bytes()).unwrap();
        assert!(is_sealed(&sealed) && sealed[7] == SCHEME_DPAPI);
        assert_eq!(open_with(Some(&s), &sealed).unwrap(), "비밀 글".as_bytes());
        // 다른 엔트로피(머리)로는 풀리지 않고, 바뀐 본문도 풀리지 않는다
        assert!(dpapi::unprotect(&sealed[HEAD..], b"MDSRCV\x01\x02").is_none());
        let mut t = sealed.clone();
        *t.last_mut().unwrap() ^= 1;
        assert!(open_with(Some(&s), &t).is_none());
        assert!(sealer().is_some(), "이 PC 사용자 문맥에서 DPAPI 가 된다");
    }
}

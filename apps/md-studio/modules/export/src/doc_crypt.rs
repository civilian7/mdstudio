//! 열기 암호가 걸린 아래한글 문서 풀기(원본 `LumiMD.PasswordForm` → `MdKordocImport(APassword)` → kordoc 의 암호 갈래).
//!
//! 원본은 암호를 kordoc(Node, MIT — `kordoc` 4.21.31 `src/hwp5/pw-crypto.ts`·`src/hwpx/crypto`)에 넘겼다. 여기는 그 규칙을
//! 그대로 Rust 로 옮겼다(코드가 아니라 **알고리즘**만 — 모두 RustCrypto 크레이트의 블록 암호·해시·PBKDF2 를 쓴다):
//!
//! - **HWP 5**(`FileHeader` 속성 비트 1, `EncryptVersion`(머리 44바이트) = 4 만): 열쇠 = SHA-1(암호 UTF-8 바이트마다
//!   「앞 바이트(첫째는 236)를 왼쪽으로 1비트 돌린 값, 그 바이트」를 이은 것)의 앞 16바이트, 스트림마다 AES-128 **CFB-1**
//!   (IV 0). 푼 뒤 압축 문서면 deflate 를 푼다. 틀린 암호 판정: `DocInfo` 첫 레코드가 `DOCUMENT_PROPERTIES`(16)이고
//!   `ID_MAPPINGS`(17)이 있어야 한다.
//! - **HWPX**(`META-INF/manifest.xml` 의 `encryption-data`): 시작 열쇠 = SHA-256(암호), 항목 열쇠 = PBKDF2(HMAC-SHA1, 안 맞으면
//!   HMAC-SHA256, `salt`·`iteration-count` ≤ 100만, 32바이트), AES-256-CBC(`initialisation-vector`) → raw deflate 풀기 →
//!   푼 글 앞 1KiB 의 SHA-256 이 `checksum` 과 같아야 맞는 암호. 알고리즘 이름이 다르면(`aes256-cbc`·`sha256`·`sha256-1k` 밖)
//!   [`DocError::Open`] 으로 그 이름을 알린다. 푼 항목으로 zip 을 다시 지어(`encryption-data` 를 뗀 매니페스트) 보통 HWPX 로 읽는다.
//!
//! 암호는 이 함수들 안에서만 쓰고 어디에도 남기지 않는다. 배포용 문서(HWP 비트 2, HWPX `distribution="1"`)는 암호로 풀리지 않는다
//! — 원본 kordoc 도 「배포용 복호는 지원하지 않음」.

use std::io::{Cursor, Read, Write};

use aes::cipher::{BlockDecryptMut, BlockEncrypt, BlockEncryptMut, KeyInit, KeyIvInit};
use sha1::{Digest, Sha1};
use sha2::Sha256;

use crate::doc_import::DocError;

/// HWP 5 암호 문서의 지원 판(kordoc `SUPPORTED_ENCRYPT_VERSION`).
pub const HWP_ENCRYPT_VERSION: u32 = 4;
const HWP_KEY_SEED: u8 = 236;

/// HWP 5 열기 암호 → AES-128 열쇠.
pub fn hwp_password_key(password: &str) -> [u8; 16] {
    let pw = password.as_bytes();
    let mut buf = Vec::with_capacity(pw.len() * 2);
    for (i, &b) in pw.iter().enumerate() {
        let prev = if i == 0 { HWP_KEY_SEED } else { pw[i - 1] };
        buf.push(prev.rotate_left(1));
        buf.push(b);
    }
    let digest = Sha1::digest(&buf);
    let mut key = [0u8; 16];
    key.copy_from_slice(&digest[..16]);
    key
}

/// AES-128 CFB-1(IV 0). `decrypt` 가 거짓이면 암호화(시험 짓기용).
fn aes128_cfb1(data: &[u8], key: &[u8; 16], decrypt: bool) -> Vec<u8> {
    let cipher = aes::Aes128::new(key.into());
    let mut reg = [0u8; 16];
    let mut out = data.to_vec();
    for byte in out.iter_mut() {
        let mut b = *byte;
        for bit in 0..8 {
            let mut block = aes::Block::from(reg);
            cipher.encrypt_block(&mut block);
            let ks = block[0] >> 7;
            let in_bit = (b >> (7 - bit)) & 1;
            let out_bit = in_bit ^ ks;
            // 되먹임은 늘 암호 글 비트
            let cipher_bit = if decrypt { in_bit } else { out_bit };
            for i in 0..15 {
                reg[i] = (reg[i] << 1) | (reg[i + 1] >> 7);
            }
            reg[15] = (reg[15] << 1) | cipher_bit;
            b = (b & !(0x80 >> bit)) | (out_bit << (7 - bit));
        }
        *byte = b;
    }
    out
}

/// HWP 5 스트림 하나를 푼다(압축은 부르는 쪽이 푼다).
pub fn hwp_decrypt_stream(raw: &[u8], key: &[u8; 16]) -> Vec<u8> {
    aes128_cfb1(raw, key, true)
}

/// 시험·짓기용: HWP 5 스트림을 잠근다.
pub fn hwp_encrypt_stream(plain: &[u8], key: &[u8; 16]) -> Vec<u8> {
    aes128_cfb1(plain, key, false)
}

/// 시험·짓기용: 보통 HWP 5 를 암호 문서로 바꾼다(속성 비트 1·EncryptVersion 4, `FileHeader`·요약 정보 밖 모든 스트림을 잠근다).
pub fn hwp_encrypt_document(bytes: &[u8], password: &str) -> Result<Vec<u8>, DocError> {
    let open = |e: std::io::Error| DocError::Open(e.to_string());
    let mut src = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(open)?;
    let key = hwp_password_key(password);
    let entries: Vec<(String, bool)> = src.walk().map(|e| (e.path().to_string_lossy().replace('\\', "/"), e.is_stream())).collect();
    let mut dst = cfb::CompoundFile::create(Cursor::new(Vec::new())).map_err(open)?;
    for (path, stream) in entries {
        if path == "/" {
            continue;
        }
        if !stream {
            dst.create_storage(&path).map_err(open)?;
            continue;
        }
        let mut data = Vec::new();
        src.open_stream(&path).map_err(open)?.read_to_end(&mut data).map_err(open)?;
        if path == "/FileHeader" {
            let props = u32::from_le_bytes(data.get(36..40).and_then(|s| s.try_into().ok()).unwrap_or([0; 4])) | 0x2;
            data[36..40].copy_from_slice(&props.to_le_bytes());
            data[44..48].copy_from_slice(&HWP_ENCRYPT_VERSION.to_le_bytes());
        } else if !path.starts_with("/\u{5}") {
            data = hwp_encrypt_stream(&data, &key);
        }
        dst.create_stream(&path).map_err(open)?.write_all(&data).map_err(open)?;
    }
    dst.flush().map_err(open)?;
    Ok(dst.into_inner().into_inner())
}

// ───────────────────────── HWPX ─────────────────────────

const AES256_CBC: &str = "http://www.w3.org/2001/04/xmlenc#aes256-cbc";
const START_KEY_SHA256: &str = "http://www.w3.org/2000/09/xmldsig#sha256";
const CHECKSUM_1K: &str = "sha256-1k";
const MAX_ITERATIONS: u32 = 1_000_000;
/// 푼 항목 합 상한(zip 폭탄 막기).
const MAX_PLAIN: usize = 512 * 1024 * 1024;
const MANIFEST: &str = "META-INF/manifest.xml";

/// 매니페스트 속 암호 항목 하나.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    path: String,
    checksum: Vec<u8>,
    iv: Vec<u8>,
    salt: Vec<u8>,
    iterations: u32,
}

fn attr<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    // 속성 이름 앞은 공백이나 `:`(이름공간) — `checksum` 이 `checksum-type` 안에서 걸리지 않게 `="` 까지 맞춘다
    let pat = format!("{name}=\"");
    let mut from = 0;
    while let Some(i) = xml[from..].find(&pat) {
        let at = from + i;
        let before = xml[..at].chars().next_back();
        if before.is_none_or(|c| c.is_whitespace() || c == ':') {
            let start = at + pat.len();
            return xml[start..].find('"').map(|e| &xml[start..start + e]);
        }
        from = at + pat.len();
    }
    None
}

fn b64(s: Option<&str>) -> Vec<u8> {
    use base64::Engine as _;
    s.and_then(|s| base64::engine::general_purpose::STANDARD.decode(s.trim()).ok()).unwrap_or_default()
}

/// 매니페스트를 읽어 암호 항목들(없으면 빈 목록). 모르는 방식이면 그 이름.
fn parse_manifest(xml: &str) -> Result<Vec<Entry>, DocError> {
    let re = regex::Regex::new(r"(?s)<([A-Za-z0-9_.-]+:)?file-entry\b([^>]*)>(.*?)</([A-Za-z0-9_.-]+:)?file-entry>").expect("정규식");
    let mut out = Vec::new();
    for c in re.captures_iter(xml) {
        let (attrs, inner) = (&c[2], &c[3]);
        if !inner.contains("encryption-data") {
            continue;
        }
        let Some(path) = attr(attrs, "full-path") else { continue };
        let alg = attr(inner, "algorithm-name").unwrap_or("");
        if alg != AES256_CBC {
            return Err(DocError::Open(format!("unsupported HWPX encryption: {alg}")));
        }
        let start = attr(inner, "start-key-generation-name").unwrap_or("");
        if start != START_KEY_SHA256 {
            return Err(DocError::Open(format!("unsupported HWPX start key: {start}")));
        }
        let sum = attr(inner, "checksum-type").unwrap_or("");
        if !sum.ends_with(CHECKSUM_1K) {
            return Err(DocError::Open(format!("unsupported HWPX checksum: {sum}")));
        }
        let iterations: u32 = attr(inner, "iteration-count").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let key_size: usize = attr(inner, "key-size").and_then(|s| s.trim().parse().ok()).unwrap_or(0);
        let e = Entry {
            path: path.to_string(),
            checksum: b64(attr(inner, "checksum")),
            iv: b64(attr(inner, "initialisation-vector")),
            salt: b64(attr(inner, "salt")),
            iterations,
        };
        if !(1..=MAX_ITERATIONS).contains(&iterations) || key_size != 32 || e.iv.len() != 16 || e.salt.is_empty() || e.checksum.len() != 32 {
            return Err(DocError::Open(format!("bad HWPX encryption parameters ({path})")));
        }
        out.push(e);
    }
    Ok(out)
}

fn zip_entry(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str, limit: usize) -> Option<Vec<u8>> {
    let mut f = z.by_name(name).ok()?;
    let mut v = Vec::new();
    f.by_ref().take(limit as u64 + 1).read_to_end(&mut v).ok()?;
    (v.len() <= limit).then_some(v)
}

/// 암호가 걸린 HWPX 인가(매니페스트에 `encryption-data`). zip 이 아니거나 읽지 못하면 거짓.
pub fn hwpx_is_encrypted(bytes: &[u8]) -> bool {
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(bytes)) else { return false };
    zip_entry(&mut z, MANIFEST, 4 * 1024 * 1024).is_some_and(|m| String::from_utf8_lossy(&m).contains("encryption-data"))
}

/// 배포용으로 잠근 HWPX 인가(`Contents/content.hpf` 의 `distribution="1"`, kordoc 판정).
pub fn hwpx_is_distribution(bytes: &[u8]) -> bool {
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(bytes)) else { return false };
    zip_entry(&mut z, "Contents/content.hpf", 4 * 1024 * 1024).is_some_and(|m| String::from_utf8_lossy(&m).contains("distribution=\"1\""))
}

fn inflate_raw(raw: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(raw).take(limit as u64 + 1).read_to_end(&mut out).ok()?;
    (out.len() <= limit).then_some(out)
}

fn decrypt_entry(cipher: &[u8], e: &Entry, start_key: &[u8], limit: usize) -> Option<Vec<u8>> {
    if cipher.is_empty() || cipher.len() % 16 != 0 {
        return None;
    }
    for prf_sha256 in [false, true] {
        let mut key = [0u8; 32];
        if prf_sha256 {
            pbkdf2::pbkdf2_hmac::<Sha256>(start_key, &e.salt, e.iterations, &mut key);
        } else {
            pbkdf2::pbkdf2_hmac::<Sha1>(start_key, &e.salt, e.iterations, &mut key);
        }
        let mut buf = cipher.to_vec();
        let dec = cbc::Decryptor::<aes::Aes256>::new(&key.into(), e.iv.as_slice().into());
        let Ok(raw) = dec.decrypt_padded_mut::<aes::cipher::block_padding::NoPadding>(&mut buf) else { continue };
        let Some(plain) = inflate_raw(raw, limit) else { continue };
        let sum = Sha256::digest(&plain[..plain.len().min(1024)]);
        if sum.as_slice() == e.checksum.as_slice() {
            return Some(plain);
        }
    }
    None
}

/// 암호 HWPX 를 풀어 보통 HWPX zip 바이트로. 틀린 암호면 [`DocError::Locked`].
pub fn hwpx_decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>, DocError> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| DocError::Open(e.to_string()))?;
    let manifest = zip_entry(&mut z, MANIFEST, 4 * 1024 * 1024).ok_or_else(|| DocError::Open(MANIFEST.into()))?;
    let manifest = String::from_utf8_lossy(&manifest).into_owned();
    let entries = parse_manifest(&manifest)?;
    if entries.is_empty() {
        return Ok(bytes.to_vec());
    }
    let start_key = Sha256::digest(password.as_bytes());
    let mut plain = std::collections::HashMap::new();
    let mut used = 0usize;
    for e in &entries {
        let cipher = zip_entry(&mut z, &e.path, MAX_PLAIN).ok_or_else(|| DocError::Open(format!("missing {}", e.path)))?;
        let p = decrypt_entry(&cipher, e, &start_key, MAX_PLAIN - used).ok_or(DocError::Locked)?;
        used += p.len();
        if used > MAX_PLAIN {
            return Err(DocError::TooLarge);
        }
        plain.insert(e.path.clone(), p);
    }
    let stripped = regex::Regex::new(r"(?s)<([A-Za-z0-9_.-]+:)?encryption-data\b.*?</([A-Za-z0-9_.-]+:)?encryption-data>").expect("정규식").replace_all(&manifest, "").into_owned();
    // 같은 차례로 다시 짓는다(첫 항목 mimetype 은 그대로 복사 — 압축 없음 유지)
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let io = |e: zip::result::ZipError| DocError::Open(e.to_string());
    for i in 0..z.len() {
        let name = z.by_index_raw(i).map_err(io)?.name().to_string();
        if name == MANIFEST {
            w.start_file(name, deflated).map_err(io)?;
            w.write_all(stripped.as_bytes()).map_err(|e| DocError::Open(e.to_string()))?;
        } else if let Some(p) = plain.remove(&name) {
            w.start_file(name, deflated).map_err(io)?;
            w.write_all(&p).map_err(|e| DocError::Open(e.to_string()))?;
        } else {
            let f = z.by_index_raw(i).map_err(io)?;
            w.raw_copy_file(f).map_err(io)?;
        }
    }
    Ok(w.finish().map_err(io)?.into_inner())
}

/// 시험·짓기용: 보통 HWPX 의 `paths` 항목을 잠근다(PBKDF2-HMAC-SHA1, kordoc 이 읽는 꼴).
pub fn hwpx_encrypt(bytes: &[u8], password: &str, paths: &[&str], iterations: u32) -> Result<Vec<u8>, DocError> {
    use base64::Engine as _;
    let io = |e: zip::result::ZipError| DocError::Open(e.to_string());
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(io)?;
    let start_key = Sha256::digest(password.as_bytes());
    let enc = base64::engine::general_purpose::STANDARD;
    let mut file_entries = String::new();
    let mut sealed = std::collections::HashMap::new();
    for (n, path) in paths.iter().enumerate() {
        let plain = zip_entry(&mut z, path, MAX_PLAIN).ok_or_else(|| DocError::Open(format!("missing {path}")))?;
        let salt: Vec<u8> = (0..16u8).map(|k| k.wrapping_mul(31).wrapping_add(n as u8)).collect();
        let iv: Vec<u8> = (0..16u8).map(|k| k.wrapping_mul(7).wrapping_add(3 + n as u8)).collect();
        let mut key = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<Sha1>(&start_key, &salt, iterations, &mut key);
        let mut deflater = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        deflater.write_all(&plain).map_err(|e| DocError::Open(e.to_string()))?;
        let mut raw = deflater.finish().map_err(|e| DocError::Open(e.to_string()))?;
        // PKCS#7 채움(푸는 쪽은 채움을 보지 않고 deflate 끝에서 멈춘다)
        let pad = 16 - raw.len() % 16;
        raw.extend(std::iter::repeat_n(pad as u8, pad));
        let len = raw.len();
        let cipher = cbc::Encryptor::<aes::Aes256>::new(&key.into(), iv.as_slice().into())
            .encrypt_padded_mut::<aes::cipher::block_padding::NoPadding>(&mut raw, len)
            .map_err(|_| DocError::Open("pad".into()))?
            .to_vec();
        let sum = Sha256::digest(&plain[..plain.len().min(1024)]);
        file_entries.push_str(&format!(
            "<odf:file-entry odf:full-path=\"{path}\" odf:media-type=\"application/xml\" odf:size=\"{}\"><odf:encryption-data odf:checksum-type=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0#sha256-1k\" odf:checksum=\"{}\"><odf:algorithm odf:algorithm-name=\"{AES256_CBC}\" odf:initialisation-vector=\"{}\"/><odf:start-key-generation odf:start-key-generation-name=\"{START_KEY_SHA256}\" odf:key-size=\"32\"/><odf:key-derivation odf:key-derivation-name=\"PBKDF2\" odf:key-size=\"32\" odf:iteration-count=\"{iterations}\" odf:salt=\"{}\"/></odf:encryption-data></odf:file-entry>",
            plain.len(),
            enc.encode(sum),
            enc.encode(&iv),
            enc.encode(&salt)
        ));
        sealed.insert(path.to_string(), cipher);
    }
    let manifest = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\" ?><odf:manifest xmlns:odf=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\">{file_entries}</odf:manifest>"
    );
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut wrote_manifest = false;
    for i in 0..z.len() {
        let name = z.by_index_raw(i).map_err(io)?.name().to_string();
        if name == MANIFEST {
            continue;
        }
        if let Some(c) = sealed.remove(&name) {
            w.start_file(name, stored).map_err(io)?;
            w.write_all(&c).map_err(|e| DocError::Open(e.to_string()))?;
        } else {
            let f = z.by_index_raw(i).map_err(io)?;
            w.raw_copy_file(f).map_err(io)?;
        }
        if i == 0 && !wrote_manifest {
            w.start_file(MANIFEST, stored).map_err(io)?;
            w.write_all(manifest.as_bytes()).map_err(|e| DocError::Open(e.to_string()))?;
            wrote_manifest = true;
        }
    }
    Ok(w.finish().map_err(io)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hwp_key_and_cfb1_round_trip() {
        // 열쇠: 앞 바이트(첫째 236)를 1비트 돌린 값 + 그 바이트를 이은 것의 SHA-1 앞 16바이트
        let buf = [236u8.rotate_left(1), b'a', b'a'.rotate_left(1), b'b'];
        let want: [u8; 16] = Sha1::digest(buf)[..16].try_into().unwrap();
        assert_eq!(hwp_password_key("ab"), want);
        let key = hwp_password_key("암호1234");
        let plain: Vec<u8> = (0..1000u32).map(|i| (i * 37 % 251) as u8).collect();
        let sealed = hwp_encrypt_stream(&plain, &key);
        assert_ne!(sealed, plain);
        assert_eq!(sealed.len(), plain.len(), "CFB-1 은 길이를 바꾸지 않는다(17바이트처럼 블록에 안 맞아도)");
        assert_eq!(hwp_decrypt_stream(&sealed, &key), plain);
        assert_ne!(hwp_decrypt_stream(&sealed, &hwp_password_key("틀림")), plain);
        // 첫 비트 열쇠 흐름은 E(0)의 첫 비트 — 알려진 값과 견준다(AES-128, 열쇠 0, 평문 0 → 66 e9 4b d4 …)
        let zero = hwp_encrypt_stream(&[0u8], &[0u8; 16]);
        assert_eq!(zero[0] >> 7, 0x66 >> 7);
    }

    fn sample_hwpx() -> Vec<u8> {
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        w.start_file("mimetype", stored).unwrap();
        w.write_all(b"application/hwp+zip").unwrap();
        w.start_file("Contents/section0.xml", stored).unwrap();
        w.write_all("<sec>비밀 본문 ".repeat(200).as_bytes()).unwrap();
        w.start_file("Contents/content.hpf", stored).unwrap();
        w.write_all(b"<opf/>").unwrap();
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn hwpx_round_trip_wrong_password_and_manifest() {
        let plain = sample_hwpx();
        assert!(!hwpx_is_encrypted(&plain));
        let sealed = hwpx_encrypt(&plain, "열려라", &["Contents/section0.xml"], 1024).unwrap();
        assert!(hwpx_is_encrypted(&sealed));
        assert!(!hwpx_is_distribution(&sealed));
        assert_eq!(hwpx_decrypt(&sealed, "틀린 암호"), Err(DocError::Locked));
        let open = hwpx_decrypt(&sealed, "열려라").unwrap();
        assert!(!hwpx_is_encrypted(&open), "encryption-data 를 뗀 매니페스트");
        let mut z = zip::ZipArchive::new(Cursor::new(open.as_slice())).unwrap();
        assert_eq!(z.by_index(0).unwrap().name(), "mimetype", "mimetype 이 맨 앞 그대로");
        let body = zip_entry(&mut z, "Contents/section0.xml", 1 << 20).unwrap();
        assert!(String::from_utf8(body).unwrap().starts_with("<sec>비밀 본문"));
        // 모르는 방식은 이름으로 알린다
        let odd = String::from_utf8_lossy(&zip_entry(&mut zip::ZipArchive::new(Cursor::new(sealed.as_slice())).unwrap(), MANIFEST, 1 << 20).unwrap()).replace(AES256_CBC, "urn:blowfish");
        assert!(matches!(parse_manifest(&odd), Err(DocError::Open(m)) if m.contains("blowfish")));
        // 반복 횟수 상한
        let many = odd.replace("urn:blowfish", AES256_CBC).replace("iteration-count=\"1024\"", "iteration-count=\"9999999\"");
        assert!(matches!(parse_manifest(&many), Err(DocError::Open(_))));
    }

    /// 우리 HWP 5 내보내기(압축·실제 DocInfo 레코드)를 잠가 다시 읽는다 — 틀린 암호는 DocInfo 레코드 판정으로 걸린다.
    #[test]
    fn exported_hwp_locks_and_opens() {
        let plain = crate::hwp5::render("# 제목\n\n한글 본문 | 표\n", "t").unwrap().bytes;
        let want = crate::doc_import::hwp_to_markdown(&plain).unwrap().markdown;
        let sealed = hwp_encrypt_document(&plain, "비번").unwrap();
        assert_eq!(crate::doc_import::hwp_to_markdown(&sealed), Err(DocError::Locked));
        assert_eq!(crate::doc_import::hwp_to_markdown_with_password(&sealed, None, "", "다름"), Err(DocError::Locked));
        assert_eq!(crate::doc_import::hwp_to_markdown_with_password(&sealed, None, "", "비번").unwrap().markdown, want);
    }

    /// 오라클 고정물: `LUMI_KORDOC_FIXTURES=<폴더>` 면 잠근 .hwp·.hwpx 를 써 둔다 — 원본 엔진 kordoc 으로 풀어 본다
    /// (`node kordoc/dist/cli.js <파일> --password 4321`, 결과는 PORTING.md 11차 감사 절).
    #[test]
    #[ignore]
    fn write_kordoc_oracle_fixtures() {
        let Some(dir) = std::env::var_os("LUMI_KORDOC_FIXTURES") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let md = "# 암호 시험\n\n잠긴 한글 본문입니다.\n";
        let hwp = hwp_encrypt_document(&crate::hwp5::render(md, "t").unwrap().bytes, "4321").unwrap();
        std::fs::write(dir.join("locked.hwp"), hwp).unwrap();
        let hwpx = hwpx_encrypt(&crate::hwpx::render(md, "t").unwrap().bytes, "4321", &["Contents/header.xml", "Contents/section0.xml"], 4096).unwrap();
        std::fs::write(dir.join("locked.hwpx"), hwpx).unwrap();
    }

    #[test]
    fn attr_does_not_match_prefix_names() {
        let x = r#"<e odf:checksum-type="t" odf:checksum="c2Vj"/>"#;
        assert_eq!(attr(x, "checksum"), Some("c2Vj"));
        assert_eq!(attr(x, "checksum-type"), Some("t"));
        assert_eq!(attr(x, "salt"), None);
    }
}

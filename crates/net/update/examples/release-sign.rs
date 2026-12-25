//! 릴리스 도구(docs/50 6절): 서명 키 만들기·`SHA256SUMS` 만들기·분리 서명·검증. **사람이 앱 밖에서 돌린다.**
//!
//! ```text
//! cargo run -p lumi-update --example release-sign -- keygen <개인 키 파일>
//! cargo run -p lumi-update --example release-sign -- pubkey <개인 키 파일>
//! cargo run -p lumi-update --example release-sign -- sums <SHA256SUMS 출력> <파일>...
//! cargo run -p lumi-update --example release-sign -- sign <SHA256SUMS> <서명 출력> <개인 키 파일>...
//! cargo run -p lumi-update --example release-sign -- verify <SHA256SUMS> <서명> <공개 키 base64>...
//! ```
//!
//! 개인 키 파일 = PKCS#8(Ed25519) 바이트의 base64 한 줄. **값은 화면·로그에 내지 않는다**(공개 키·키 ID 만 출력).
//! 키 파일은 저장소 밖 안전한 곳에 둔다. 이미 있는 키 파일은 덮어쓰지 않는다.

use std::path::Path;
use std::process::ExitCode;

use base64::{Engine, engine::general_purpose::STANDARD};
use lumi_update::PublicKey;
use lumi_update::sums::{generate_pkcs8, parse_sums, public_key_of, sign_sums_line, verify_sums_sig};

fn read_key(path: &str) -> Result<Vec<u8>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read the key file: {e}"))?;
    STANDARD.decode(text.trim()).map_err(|_| "the key file is not base64".to_string())
}

/// 새 개인 키 파일을 만들고(이미 있으면 거절) 공개 키를 돌려준다.
fn write_new_key(out: &str) -> Result<PublicKey, String> {
    if Path::new(out).exists() {
        return Err("the key file already exists (not overwritten)".into());
    }
    let pkcs8 = generate_pkcs8()?;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(out).map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, STANDARD.encode(&pkcs8).as_bytes()).map_err(|e| e.to_string())?;
    public_key_of(&pkcs8)
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let pk = write_new_key(args.get(1).ok_or("usage: keygen <private key file>")?)?;
            println!("public key: {}", pk.to_base64());
            println!("key id:     {}", pk.key_id());
            println!("Keep the private key file outside the repository. Put the public key in [update] public_key.");
            Ok(())
        }
        Some("pubkey") => {
            let pk = public_key_of(&read_key(args.get(1).ok_or("usage: pubkey <private key file>")?)?)?;
            println!("public key: {}", pk.to_base64());
            println!("key id:     {}", pk.key_id());
            Ok(())
        }
        Some("sums") => {
            let out = args.get(1).ok_or("usage: sums <SHA256SUMS> <file>...")?;
            if args.len() < 3 {
                return Err("no files".into());
            }
            let mut text = String::new();
            for f in &args[2..] {
                let p = Path::new(f);
                let name = p.file_name().and_then(|n| n.to_str()).ok_or("bad file name")?;
                let hash = lumi_update::stage::sha256_file(p).map_err(|e| format!("{f}: {e}"))?;
                text.push_str(&format!("{hash}  {name}\n"));
            }
            parse_sums(&text)?;
            std::fs::write(out, &text).map_err(|e| e.to_string())?;
            print!("{text}");
            Ok(())
        }
        Some("sign") => {
            let (sums, out) = (args.get(1).ok_or("usage: sign <SHA256SUMS> <out> <key>...")?, args.get(2).ok_or("no output")?);
            if args.len() < 4 {
                return Err("no private key file".into());
            }
            let bytes = std::fs::read(sums).map_err(|e| e.to_string())?;
            parse_sums(std::str::from_utf8(&bytes).map_err(|_| "SHA256SUMS is not UTF-8")?)?;
            let mut text = String::from("# SQLStudio release signature v1\n");
            for k in &args[3..] {
                let pkcs8 = read_key(k)?;
                text.push_str(&sign_sums_line(&bytes, &pkcs8)?);
                text.push('\n');
                println!("signed with key id {}", public_key_of(&pkcs8)?.key_id());
            }
            std::fs::write(out, text).map_err(|e| e.to_string())?;
            Ok(())
        }
        Some("verify") => {
            let (sums, sig) = (args.get(1).ok_or("usage: verify <SHA256SUMS> <sig> <public key>...")?, args.get(2).ok_or("no signature file")?);
            let keys: Vec<PublicKey> = args[3..].iter().map(|k| PublicKey::parse(k)).collect::<Result<_, _>>()?;
            let bytes = std::fs::read(sums).map_err(|e| e.to_string())?;
            let sig_text = std::fs::read_to_string(sig).map_err(|e| e.to_string())?;
            let k = verify_sums_sig(&bytes, &sig_text, &keys).map_err(|e| e.to_string())?;
            println!("OK: key id {}", k.key_id());
            Ok(())
        }
        _ => Err("commands: keygen | pubkey | sums | sign | verify".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// 도구 왕복: keygen → sums → sign → verify. 이미 있는 키 파일은 덮어쓰지 않는다.
    #[test]
    fn keygen_sums_sign_verify_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let p = |n: &str| dir.path().join(n).to_string_lossy().to_string();
        let (key, asset, sums, sig) = (p("release.key"), p("App-1.0.0-win-x64.zip"), p("SHA256SUMS"), p("SHA256SUMS.sig"));
        run(&s(&["keygen", &key])).unwrap();
        assert!(run(&s(&["keygen", &key])).is_err(), "덮어쓰지 않는다");
        let pk = public_key_of(&read_key(&key).unwrap()).unwrap().to_base64();
        std::fs::write(&asset, b"zip").unwrap();
        run(&s(&["sums", &sums, &asset])).unwrap();
        run(&s(&["sign", &sums, &sig, &key])).unwrap();
        run(&s(&["verify", &sums, &sig, &pk])).unwrap();
        let other = public_key_of(&generate_pkcs8().unwrap()).unwrap().to_base64();
        assert!(run(&s(&["verify", &sums, &sig, &other])).is_err(), "다른 키로는 검증되지 않는다");
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("release-sign: {e}");
            ExitCode::FAILURE
        }
    }
}

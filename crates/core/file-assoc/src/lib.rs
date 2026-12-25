//! 파일 연결·URL 프로토콜(Windows 현재 사용자 레지스트리 `HKCU\Software\Classes`). 툴킷 독립, 단위 시험(메모리 레지스트리).
//!
//! SQLStudio `open_with/assoc.rs`(2026-10-27)와 MDStudio `modules/files/src/assoc.rs`(8차 F, 원본 `LumiMD.Product`
//! `MdFileAssocSpec`·`MdUrlProtocolSpec`)가 같은 규칙을 따로 들고 있던 것을 9차 G 에서 여기로 모았다. 표(그룹·ProgID·확장자)는
//! 앱마다 다르므로 앱이 쥐고, 이 크레이트는 규칙만 둔다.
//!
//! - 그룹마다: ProgID 키에 설명·`DefaultIcon`·`shell\open\command` = `"실행 파일" "%1"`, 확장자 키의 `OpenWithProgids` 에 ProgID
//!   값(`REG_NONE`) — **「연결 프로그램」 후보에 올리기만 하고 기본 앱은 건드리지 않는다**(Windows 10+ 은 사용자가 고른 기본 앱을
//!   프로그램이 바꾸지 못한다). 지울 때는 우리 ProgID 트리와 확장자 키 안의 우리 값만.
//! - URL 프로토콜: 키 기본값 `URL:<표식>`·빈 `URL Protocol` 값·명령 `"실행 파일" --uri "%1"`. 지울 때는 명령이 우리 꼴(`--uri`)일
//!   때만(다른 프로그램이 같은 이름을 쓰면 두다).
//! - 레지스트리는 `reg.exe` 를 인수 배열로 부른다(셸·권한 상승 없음). macOS·Linux 는 설치 패키지 몫(docs/31) — 호출이 실패한다.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

/// 연결 그룹 하나(대화상자 체크 상자 하나).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Group {
    /// 안정 이름(앱의 문구 키에 쓴다).
    pub id: &'static str,
    /// 레지스트리 ProgID.
    pub prog_id: &'static str,
    /// 확장자(점 포함, 소문자).
    pub exts: &'static [&'static str],
}

/// 사용자 단위 클래스 키.
pub const CLASSES: &str = "HKCU\\Software\\Classes";

/// 레지스트리 접근(시험은 [`MemoryRegistry`]).
pub trait Registry {
    /// 기본값(`name` 없음) 또는 이름 값을 쓴다. `none`이면 `REG_NONE`(빈 값), 아니면 `REG_SZ`.
    fn set(&self, key: &str, name: Option<&str>, data: &str, none: bool) -> Result<(), String>;
    /// 키 트리를 지운다(없어도 성공).
    fn delete_key(&self, key: &str) -> Result<(), String>;
    /// 이름 값을 지운다(없어도 성공).
    fn delete_value(&self, key: &str, name: &str) -> Result<(), String>;
    /// 기본값(`name` 없음) 또는 이름 값이 있으면 글(REG_NONE 은 빈 글), 없으면 `None`.
    fn get(&self, key: &str, name: Option<&str>) -> Option<String>;
}

/// 현재 등록 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// 등록 안 됨.
    Off,
    /// 등록됨(명령이 이 실행 파일을 가리킴).
    On,
    /// 일부만 등록됐거나 명령이 다른 실행 파일을 가리킨다(설치 위치가 바뀜) — 다시 적용하면 고쳐진다.
    Stale,
}

/// 열기 명령 `"exe" "%1"`.
pub fn open_command(exe: &Path) -> String {
    format!("\"{}\" \"%1\"", exe.display())
}

/// URL 프로토콜 명령 `"exe" --uri "%1"`.
pub fn uri_command(exe: &Path) -> String {
    format!("\"{}\" --uri \"%1\"", exe.display())
}

/// `HKCU\Software\Classes\<이름>`.
pub fn class_key(name: &str) -> String {
    format!("{CLASSES}\\{name}")
}

/// `HKCU\Software\Classes\<확장자>\OpenWithProgids`.
pub fn ext_key(ext: &str) -> String {
    format!("{CLASSES}\\{ext}\\OpenWithProgids")
}

fn same(a: &str, b: &str) -> bool {
    if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b }
}

/// 그룹을 등록한다(여러 번 해도 같다).
pub fn register(reg: &dyn Registry, exe: &Path, g: &Group, description: &str) -> Result<(), String> {
    let k = class_key(g.prog_id);
    reg.set(&k, None, description, false)?;
    reg.set(&format!("{k}\\DefaultIcon"), None, &format!("\"{}\",0", exe.display()), false)?;
    reg.set(&format!("{k}\\shell\\open\\command"), None, &open_command(exe), false)?;
    for ext in g.exts {
        reg.set(&ext_key(ext), Some(g.prog_id), "", true)?;
    }
    Ok(())
}

/// 그룹 등록을 지운다: 우리 ProgID 트리와 확장자 키 안의 우리 값만(확장자 키·다른 프로그램 값은 그대로).
pub fn unregister(reg: &dyn Registry, g: &Group) -> Result<(), String> {
    for ext in g.exts {
        reg.delete_value(&ext_key(ext), g.prog_id)?;
    }
    reg.delete_key(&class_key(g.prog_id))
}

/// 그룹의 등록 상태.
pub fn status(reg: &dyn Registry, exe: &Path, g: &Group) -> Status {
    let cmd = reg.get(&format!("{}\\shell\\open\\command", class_key(g.prog_id)), None);
    let listed = g.exts.iter().filter(|e| reg.get(&ext_key(e), Some(g.prog_id)).is_some()).count();
    match cmd {
        None if listed == 0 => Status::Off,
        Some(c) if listed == g.exts.len() && same(&c, &open_command(exe)) => Status::On,
        _ => Status::Stale,
    }
}

/// URL 프로토콜 `scheme:` 등록(키 기본값 `URL:<label>`).
pub fn register_protocol(reg: &dyn Registry, exe: &Path, scheme: &str, label: &str) -> Result<(), String> {
    let k = class_key(scheme);
    reg.set(&k, None, &format!("URL:{label}"), false)?;
    reg.set(&k, Some("URL Protocol"), "", false)?;
    reg.set(&format!("{k}\\DefaultIcon"), None, &format!("\"{}\",0", exe.display()), false)?;
    reg.set(&format!("{k}\\shell\\open\\command"), None, &uri_command(exe), false)
}

/// URL 프로토콜 지우기 — 명령이 우리 꼴(`--uri`)일 때만. 다른 프로그램 것이면 `Err("other-owner")`.
pub fn unregister_protocol(reg: &dyn Registry, exe: &Path, scheme: &str) -> Result<(), String> {
    match protocol_status(reg, exe, scheme) {
        Status::Off => Ok(()),
        Status::On => reg.delete_key(&class_key(scheme)),
        Status::Stale => {
            let cmd = reg.get(&format!("{}\\shell\\open\\command", class_key(scheme)), None).unwrap_or_default();
            if cmd.contains("--uri") { reg.delete_key(&class_key(scheme)) } else { Err("other-owner".into()) }
        }
    }
}

/// URL 프로토콜의 등록 상태.
pub fn protocol_status(reg: &dyn Registry, exe: &Path, scheme: &str) -> Status {
    let k = class_key(scheme);
    let cmd = reg.get(&format!("{k}\\shell\\open\\command"), None);
    let marked = reg.get(&k, Some("URL Protocol")).is_some();
    match cmd {
        None if !marked => Status::Off,
        Some(c) if marked && same(&c, &uri_command(exe)) => Status::On,
        _ => Status::Stale,
    }
}

// ── reg.exe 구현(Windows) ──

/// `reg.exe` 로 읽고 쓰는 실제 레지스트리. Windows 가 아니면 모든 호출이 실패한다.
pub struct RegExe;

#[cfg(windows)]
fn reg(args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt as _;
    let out = std::process::Command::new("reg")
        .args(args)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).into_owned()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

#[cfg(not(windows))]
fn reg(_: &[&str]) -> Result<String, String> {
    Err("not windows".into())
}

impl Registry for RegExe {
    fn set(&self, key: &str, name: Option<&str>, data: &str, none: bool) -> Result<(), String> {
        let mut args: Vec<&str> = vec!["add", key];
        match name {
            Some(n) => args.extend(["/v", n]),
            None => args.push("/ve"),
        }
        args.extend(["/t", if none { "REG_NONE" } else { "REG_SZ" }]);
        if !none {
            args.extend(["/d", data]);
        }
        args.push("/f");
        reg(&args).map(|_| ())
    }

    fn delete_key(&self, key: &str) -> Result<(), String> {
        if reg(&["query", key]).is_err() {
            return Ok(());
        }
        reg(&["delete", key, "/f"]).map(|_| ())
    }

    fn delete_value(&self, key: &str, name: &str) -> Result<(), String> {
        if self.get(key, Some(name)).is_none() {
            return Ok(());
        }
        reg(&["delete", key, "/v", name, "/f"]).map(|_| ())
    }

    fn get(&self, key: &str, name: Option<&str>) -> Option<String> {
        let out = match name {
            Some(n) => reg(&["query", key, "/v", n]).ok()?,
            None => reg(&["query", key, "/ve"]).ok()?,
        };
        parse_query(&out, name)
    }
}

/// `reg query` 출력에서 값 줄을 읽는다. 줄 모양: `    이름    REG_SZ    데이터` (기본값 이름은 OS 언어에 따라 `(Default)`·`(기본값)`).
pub fn parse_query(out: &str, name: Option<&str>) -> Option<String> {
    for line in out.lines() {
        let t = line.trim_start();
        let (head, none, rest) = if let Some(i) = t.find("REG_SZ") {
            (&t[..i], false, &t[i + 6..])
        } else if let Some(i) = t.find("REG_NONE") {
            (&t[..i], true, &t[i + 8..])
        } else {
            continue;
        };
        if let Some(n) = name
            && !head.trim().eq_ignore_ascii_case(n)
        {
            continue;
        }
        return Some(if none { String::new() } else { rest.trim().to_string() });
    }
    None
}

/// 메모리 레지스트리(시험·UI 시험용): (키 소문자, 이름 소문자 또는 "") → 데이터.
#[derive(Default, Debug)]
pub struct MemoryRegistry(pub RefCell<BTreeMap<(String, String), String>>);

fn mem_key(key: &str, name: Option<&str>) -> (String, String) {
    (key.to_ascii_lowercase(), name.unwrap_or("").to_ascii_lowercase())
}

impl Registry for MemoryRegistry {
    fn set(&self, key: &str, name: Option<&str>, data: &str, _none: bool) -> Result<(), String> {
        self.0.borrow_mut().insert(mem_key(key, name), data.to_string());
        Ok(())
    }
    fn delete_key(&self, key: &str) -> Result<(), String> {
        let prefix = key.to_ascii_lowercase();
        self.0.borrow_mut().retain(|(kk, _), _| !(kk == &prefix || kk.starts_with(&format!("{prefix}\\"))));
        Ok(())
    }
    fn delete_value(&self, key: &str, name: &str) -> Result<(), String> {
        self.0.borrow_mut().remove(&mem_key(key, Some(name)));
        Ok(())
    }
    fn get(&self, key: &str, name: Option<&str>) -> Option<String> {
        self.0.borrow().get(&mem_key(key, name)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    const G: Group = Group { id: "md", prog_id: "Test.Document.1", exts: &[".md", ".markdown"] };

    fn exe() -> PathBuf {
        PathBuf::from("C:\\Program Files\\App\\App.exe")
    }

    #[test]
    fn register_status_unregister_keeps_others() {
        let m = MemoryRegistry::default();
        m.set(&ext_key(".md"), Some("Other.Md"), "", true).unwrap();
        m.set(&class_key(".md"), None, "OtherDefault", false).unwrap();
        assert_eq!(status(&m, &exe(), &G), Status::Off);
        register(&m, &exe(), &G, "Markdown").unwrap();
        register(&m, &exe(), &G, "Markdown").unwrap();
        assert_eq!(status(&m, &exe(), &G), Status::On);
        assert_eq!(m.get(&format!("{}\\shell\\open\\command", class_key(G.prog_id)), None).unwrap(), "\"C:\\Program Files\\App\\App.exe\" \"%1\"");
        // 확장자 키의 기본값(= 기본 앱)은 건드리지 않는다
        assert_eq!(m.get(&class_key(".md"), None).as_deref(), Some("OtherDefault"));
        assert_eq!(status(&m, Path::new("D:\\new\\App.exe"), &G), Status::Stale);
        m.delete_value(&ext_key(".markdown"), G.prog_id).unwrap();
        assert_eq!(status(&m, &exe(), &G), Status::Stale, "값 하나가 빠져도");
        unregister(&m, &G).unwrap();
        unregister(&m, &G).unwrap();
        assert_eq!(status(&m, &exe(), &G), Status::Off);
        assert!(m.get(&ext_key(".md"), Some("Other.Md")).is_some());
        assert!(m.0.borrow().keys().all(|(k, _)| !k.contains("test.document")));
    }

    #[test]
    fn protocol_round_trip_and_foreign_owner() {
        let r = MemoryRegistry::default();
        register_protocol(&r, &exe(), "lumimd", "LumiMD").unwrap();
        assert_eq!(protocol_status(&r, &exe(), "lumimd"), Status::On);
        assert_eq!(r.get(&class_key("lumimd"), None).as_deref(), Some("URL:LumiMD"));
        assert_eq!(r.get(&format!("{CLASSES}\\lumimd\\shell\\open\\command"), None).unwrap(), "\"C:\\Program Files\\App\\App.exe\" --uri \"%1\"");
        unregister_protocol(&r, &exe(), "lumimd").unwrap();
        assert_eq!(protocol_status(&r, &exe(), "lumimd"), Status::Off);
        r.set(&class_key("lumimd"), Some("URL Protocol"), "", false).unwrap();
        r.set(&format!("{CLASSES}\\lumimd\\shell\\open\\command"), None, "\"C:\\x\\other.exe\" \"%1\"", false).unwrap();
        assert!(unregister_protocol(&r, &exe(), "lumimd").is_err());
        assert_eq!(protocol_status(&r, &exe(), "lumimd"), Status::Stale);
    }

    #[test]
    fn reg_query_output_is_read_in_any_language() {
        let ko = "\r\nHKEY_CURRENT_USER\\Software\\Classes\\X\r\n    (기본값)    REG_SZ    \"C:\\a b\\x.exe\" \"%1\"\r\n\r\n";
        assert_eq!(parse_query(ko, None).as_deref(), Some("\"C:\\a b\\x.exe\" \"%1\""));
        let named = "\r\nHKEY_CURRENT_USER\\Software\\Classes\\.db\\OpenWithProgids\r\n    SQLStudio.Database    REG_NONE\r\n\r\n";
        assert_eq!(parse_query(named, Some("SQLStudio.Database")).as_deref(), Some(""));
        assert_eq!(parse_query(named, Some("Other")), None);
        assert_eq!(parse_query("", None), None);
    }

    /// 실제 레지스트리 왕복(Windows 만): 시험 전용 ProgID·가짜 확장자만 쓰고 끝에 지운다.
    #[cfg(windows)]
    #[test]
    fn real_registry_round_trip_with_a_test_only_group() {
        let g = Group { id: "uitest", prog_id: "LumiFileAssoc-uitest.Group", exts: &[".lumi-file-assoc-uitest"] };
        let exe = std::env::current_exe().unwrap();
        let _ = unregister(&RegExe, &g);
        let result = std::panic::catch_unwind(|| {
            let exe = std::env::current_exe().unwrap();
            register(&RegExe, &exe, &g, "시험").unwrap();
            assert_eq!(status(&RegExe, &exe, &g), Status::On);
        });
        unregister(&RegExe, &g).unwrap();
        let _ = RegExe.delete_key(&class_key(".lumi-file-assoc-uitest"));
        assert_eq!(status(&RegExe, &exe, &g), Status::Off);
        if let Err(e) = result {
            std::panic::resume_unwind(e);
        }
    }
}

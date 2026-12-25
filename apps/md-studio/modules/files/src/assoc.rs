//! 파일 연결·URL 프로토콜(8차 F, 원본 `LumiMD.Product` `MdFileAssocSpec`·`MdFileAssocSpecFor`·`MdUrlProtocolSpec` + 설정 「파일 연결」).
//!
//! 규칙(현재 사용자 레지스트리만, 「연결 프로그램」 후보에 올리기만 하고 기본 앱은 바꾸지 않음, 지울 때 우리 값만)은 SQLStudio 와 공용인
//! `lumi-file-assoc` 크레이트에 있다(9차 G 에서 올림). 여기는 MDStudio 의 표만 둔다:
//! - 원본 표(.md 기본 + .txt·.json·.xml), ProgID 는 앱 이름이 바뀌었으므로 `MDStudio.*`.
//! - URL 프로토콜 `lumimd:`(원본 `MD_URI_SCHEME`): 키 기본값 `URL:LumiMD`(원본과 같은 표식, 번역하지 않음)·명령 `"실행 파일" --uri "%1"`
//!   (받는 쪽 검증은 `crate::uri`).
//! - macOS·Linux 는 설치 패키지(Info.plist·.desktop) 몫이라 하지 않는다(docs/31).

use std::path::Path;

pub use lumi_file_assoc::{Group, MemoryRegistry, RegExe, Registry, Status, register, status, unregister};

/// 원본 표(.md 기본 + .txt·.json·.xml)에 `.textpack`·`.lumiplugin`·`.jsonl`(JSON 줄에 함께, 2026-11-22)을 더했다.
pub const GROUPS: [Group; 6] = [
    Group { id: "md", prog_id: "MDStudio.Document.1", exts: &[".md", ".markdown"] },
    // TextPack 묶음 문서(본문 + 그림이 든 zip 하나 — 2026-11-11 사용자 요청). `.textbundle` 은 폴더라 연결 대상이 아니다
    Group { id: "textpack", prog_id: "MDStudio.TextPack.1", exts: &[".textpack"] },
    Group { id: "txt", prog_id: "MDStudio.Text.1", exts: &[".txt"] },
    Group { id: "json", prog_id: "MDStudio.Json.1", exts: &[".json", ".jsonl"] },
    Group { id: "xml", prog_id: "MDStudio.Xml.1", exts: &[".xml"] },
    // 플러그인 묶음(2026-11-14): 문서가 아니라 앱이 설치 확인 상자로 받는다(`src/ext/plugin_package.rs`). 시작할 때 묻기에는 넣지 않는다
    Group { id: PLUGIN_GROUP, prog_id: "MDStudio.Plugin.1", exts: &[".lumiplugin"] },
];

/// 플러그인 묶음(`.lumiplugin`) 그룹 id — 문서 형식이 아니라 「시작할 때 묻기」 대상에서 뺀다.
pub const PLUGIN_GROUP: &str = "lumiplugin";

/// 시작할 때 묻는 대상인가(문서 형식만).
pub fn asked_at_start(g: &Group) -> bool {
    g.id != PLUGIN_GROUP
}

/// URL 프로토콜 키 이름(= `crate::uri::SCHEME`).
pub const PROTOCOL: &str = crate::uri::SCHEME;
/// URL 프로토콜 표식(키 기본값 `URL:LumiMD`).
pub const PROTOCOL_LABEL: &str = "LumiMD";

/// URL 프로토콜 `lumimd:` 등록.
pub fn register_protocol(reg: &dyn Registry, exe: &Path) -> Result<(), String> {
    lumi_file_assoc::register_protocol(reg, exe, PROTOCOL, PROTOCOL_LABEL)
}

/// URL 프로토콜 지우기 — 명령이 우리 실행 파일 꼴(`--uri`)일 때만(다른 프로그램이 같은 이름을 쓰면 두다).
pub fn unregister_protocol(reg: &dyn Registry, exe: &Path) -> Result<(), String> {
    lumi_file_assoc::unregister_protocol(reg, exe, PROTOCOL)
}

pub fn protocol_status(reg: &dyn Registry, exe: &Path) -> Status {
    lumi_file_assoc::protocol_status(reg, exe, PROTOCOL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn md_table_and_protocol() {
        let r = MemoryRegistry::default();
        let exe = Path::new("C:\\Apps\\MDStudio.exe");
        let g = &GROUPS[0];
        r.set("HKCU\\Software\\Classes\\.md\\OpenWithProgids", Some("Other.Md"), "", true).unwrap();
        register(&r, exe, g, "Markdown").unwrap();
        assert_eq!(status(&r, exe, g), Status::On);
        unregister(&r, g).unwrap();
        assert_eq!(status(&r, exe, g), Status::Off);
        assert!(r.get("HKCU\\Software\\Classes\\.md\\OpenWithProgids", Some("Other.Md")).is_some());
        register_protocol(&r, exe).unwrap();
        assert_eq!(r.get("HKCU\\Software\\Classes\\lumimd", None).as_deref(), Some("URL:LumiMD"));
        assert_eq!(protocol_status(&r, exe), Status::On);
        unregister_protocol(&r, exe).unwrap();
        assert_eq!(protocol_status(&r, exe), Status::Off);
    }

    /// `.jsonl` 은 JSON 줄에 함께 오른다. `.json` 만 연결해 둔 예전 판은 「수정 필요」가 되어 [적용]으로 채운다.
    #[test]
    fn jsonl_shares_the_json_row() {
        let r = MemoryRegistry::default();
        let exe = Path::new(r"C:\Apps\MDStudio.exe");
        let g = GROUPS.iter().find(|g| g.id == "json").expect("JSON 줄");
        register(&r, exe, &Group { exts: &[".json"], ..*g }, "JSON").unwrap();
        assert_eq!(status(&r, exe, g), Status::Stale);
        register(&r, exe, g, "JSON").unwrap();
        assert_eq!(status(&r, exe, g), Status::On);
        assert!(r.get(r"HKCU\Software\Classes\.jsonl\OpenWithProgids", Some("MDStudio.Json.1")).is_some());
        unregister(&r, g).unwrap();
        assert_eq!(status(&r, exe, g), Status::Off);
    }

    #[test]
    fn plugin_package_row_registers_open_command_but_is_not_asked() {
        let r = MemoryRegistry::default();
        let exe = Path::new(r"C:\Apps\MDStudio.exe");
        let g = GROUPS.iter().find(|g| g.exts.contains(&".lumiplugin")).expect(".lumiplugin 줄");
        assert_eq!(g.id, PLUGIN_GROUP);
        assert!(!asked_at_start(g) && GROUPS.iter().filter(|g| !asked_at_start(g)).count() == 1);
        register(&r, exe, g, "MDStudio plugin").unwrap();
        assert_eq!(status(&r, exe, g), Status::On);
        assert!(r.get(r"HKCU\Software\Classes\.lumiplugin\OpenWithProgids", Some("MDStudio.Plugin.1")).is_some());
        // 여는 명령은 다른 문서와 같다(`"exe" "%1"`) — 앱이 확장자를 보고 설치 확인 상자로 보낸다
        assert_eq!(r.get(r"HKCU\Software\Classes\MDStudio.Plugin.1\shell\open\command", None).as_deref(), Some(r#""C:\Apps\MDStudio.exe" "%1""#));
        unregister(&r, g).unwrap();
        assert_eq!(status(&r, exe, g), Status::Off);
    }

    /// MSIX 매니페스트(스토어 판의 파일 연결)가 이 표의 확장자를 모두 선언한다.
    #[test]
    fn manifest_declares_every_extension() {
        let manifest = include_str!("../../../packaging/AppxManifest.xml");
        for ext in GROUPS.iter().flat_map(|g| g.exts) {
            assert!(manifest.contains(&format!("<uap:FileType>{ext}</uap:FileType>")), "{ext}");
        }
    }
}

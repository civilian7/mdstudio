//! Windows 에서 앱 아이콘(`assets/icon/mdstudio.ico`, 리소스 ID 1 — 창·작업 표시줄 아이콘도 이것을 읽는다)과 버전 정보
//! (`Cargo.toml` 의 `version`)를 MDStudio.exe 에 넣는다. 아이콘은 Delphi 원본 앱(LumiMarkdownEditor `src/LumiMD.ico`)의 것이다.
//! 제목 표시줄·정보 창의 버전은 실행할 때 이 버전 정보를 읽어 보인다(`src/app_version.rs`).
//! .rc 를 만드는 조각은 `assets/icon/winres.rs`(MCP 다리 `crates/net/mcp-bridge/build.rs` 와 같이 쓴다).

fn main() {
    embed_windows_resources_for(
        "MDStudio",
        std::path::Path::new("assets/icon/mdstudio.ico"),
        &[WinRes { bin: "MDStudio", description: "MDStudio", original_name: "MDStudio.exe" }],
    );
    println!("cargo:rerun-if-changed=assets/icon/winres.rs");
    // docs/93 재점검: 실행 파일의 정적 가져오기 DLL 은 `main` 전에 풀려 `dll_search::harden` 이 막지 못한다 — 로더가 그 DLL 들도
    // System32 에서만 찾게 한다(LOAD_LIBRARY_SEARCH_SYSTEM32 = 0x800). 앱 폴더·현재 폴더의 같은 이름 DLL 을 먹지 않는다.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=MDStudio=/DEPENDENTLOADFLAG:0x800");
    }
}

include!("assets/icon/winres.rs");

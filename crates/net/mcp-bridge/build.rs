//! Windows 에서 다리 실행 파일에 아이콘과 버전 정보를 넣는다. 다른 OS 에서는 아무 일도 안 한다.
//! 두 바이너리(`lumi-mcp-bridge`·`mdstudio-mcp` — 배포 이름 `MDStudio.MCP.exe`) 모두 MDStudio 아이콘·판을 쓴다.
//! 리소스 조각은 앱 쪽 한 곳(`apps/md-studio/assets/icon/winres.rs`)을 쓴다.

fn main() {
    // 판은 이 크레이트가 아니라 앱의 판(배포 폴더의 실행 파일 판을 모두 맞춘다)
    let md_studio = app_version(std::path::Path::new("../../../apps/md-studio/Cargo.toml"));
    embed_windows_resources_versioned(
        "MDStudio",
        &md_studio,
        std::path::Path::new("../../../apps/md-studio/assets/icon/mdstudio.ico"),
        &[
            WinRes { bin: "lumi-mcp-bridge", description: "MDStudio MCP stdio bridge", original_name: "MDStudio.MCP.exe" },
            WinRes { bin: "mdstudio-mcp", description: "MDStudio MCP stdio bridge", original_name: "MDStudio.MCP.exe" },
        ],
    );
    // 정적 가져오기 DLL 은 `main` 전에 풀려 `dll_search::harden` 이 막지 못한다 — 로더가 그 DLL 들도 System32 에서만
    // 찾게 한다(LOAD_LIBRARY_SEARCH_SYSTEM32 = 0x800, MDStudio `build.rs` 와 같다). 다리는 AI 앱의 작업 폴더에서 뜬다. MSVC 대상만.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for bin in ["lumi-mcp-bridge", "mdstudio-mcp"] {
            println!("cargo:rustc-link-arg-bin={bin}=/DEPENDENTLOADFLAG:0x800");
        }
    }
}

include!("../../../apps/md-studio/assets/icon/winres.rs");

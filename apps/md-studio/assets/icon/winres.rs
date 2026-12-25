// Windows 실행 파일 리소스(아이콘 + 버전 정보) 공용 조각. build.rs 가 `include!`로 가져다 쓴다:
//   apps/md-studio/build.rs(MDStudio.exe), crates/net/mcp-bridge/build.rs(MCP 다리).
// .rc 는 OUT_DIR 에 만들어 embed-resource(rc.exe, GPUI 매니페스트와 같은 크레이트·판)로 컴파일한다.
// 리소스 ID 1 = 아이콘: 포크 GPUI Windows 백엔드 `load_icon()`이 ID 1 을 창 클래스 아이콘으로 읽는다.

#[allow(dead_code)]
struct WinRes<'a> {
    /// 이 리소스를 붙일 실행 파일 이름(`[[bin]] name`).
    bin: &'a str,
    /// 파일 속성 '파일 설명'.
    description: &'a str,
    /// 원래 파일 이름(확장자 포함).
    original_name: &'a str,
}

/// 제품 이름(`ProductName`)을 주는 꼴 — 다른 앱(apps/md-studio/build.rs)이 같은 조각을 쓴다.
#[allow(dead_code)]
fn embed_windows_resources_for(product: &str, icon: &std::path::Path, items: &[WinRes<'_>]) {
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    embed_windows_resources_versioned(product, &version, icon, items)
}

/// 앱 `Cargo.toml`의 `[package] version`(다른 크레이트가 만드는 실행 파일 — MCP 다리 — 에 앱 판을 찍을 때).
/// 못 읽으면 빌드를 멈춘다(판이 어긋난 채 배포되지 않게).
#[allow(dead_code)]
fn app_version(manifest: &std::path::Path) -> String {
    println!("cargo:rerun-if-changed={}", manifest.display());
    let text = std::fs::read_to_string(manifest).unwrap_or_else(|e| panic!("{} 읽기: {e}", manifest.display()));
    let mut in_package = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_package = t == "[package]";
        } else if in_package {
            if let Some(v) = t.strip_prefix("version").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                return v.trim().trim_matches('"').to_string();
            }
        }
    }
    panic!("{} 에 [package] version 이 없다", manifest.display())
}

/// 판을 직접 주는 꼴(`version` = `0.7.2` 등).
#[allow(dead_code)]
fn embed_windows_resources_versioned(product: &str, version: &str, icon: &std::path::Path, items: &[WinRes<'_>]) {
    println!("cargo:rerun-if-changed={}", icon.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut nums: Vec<u16> = version
        .split(|c: char| c == '.' || c == '-' || c == '+')
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    nums.resize(4, 0);
    let numeric = nums.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    let icon_abs = std::fs::canonicalize(icon).unwrap_or_else(|_| icon.to_path_buf());
    // rc 문자열 안의 경로: \\?\ 접두를 떼고 백슬래시를 두 번
    let icon_str = icon_abs.display().to_string();
    let icon_str = icon_str.strip_prefix(r"\\?\").unwrap_or(&icon_str).replace('\\', "\\\\");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    for item in items {
        let rc = format!(
            r#"#pragma code_page(65001)
#include <winver.h>
1 ICON "{icon_str}"
VS_VERSION_INFO VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS VOS_NT_WINDOWS32
FILETYPE VFT_APP
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Fullbit Computing"
      VALUE "FileDescription", "{desc}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{bin}"
      VALUE "LegalCopyright", "Copyright © 2026 Fullbit Computing"
      VALUE "OriginalFilename", "{orig}"
      VALUE "ProductName", "{product}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#,
            desc = item.description,
            bin = item.bin,
            orig = item.original_name,
        );
        let path = out.join(format!("{}.rc", item.bin));
        std::fs::write(&path, rc).expect("write .rc");
        embed_resource::compile_for(&path, [item.bin], embed_resource::NONE)
            .manifest_optional()
            .expect("embed Windows resources (rc.exe)");
    }
}

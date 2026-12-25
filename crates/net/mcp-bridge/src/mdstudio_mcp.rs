//! `mdstudio-mcp`: MDStudio 배포판 MCP 다리(배포 이름 `MDStudio.MCP.exe` — `tools\build\mdstudio-dist.ps1` 이 이름을 바꾼다).
//!
//! 동작은 `lumi-mcp-bridge`(SQLStudio)와 똑같다 — 같은 소스(`main.rs`)를 모듈로 가져와 그 `main` 을 부른다. 바이너리를 따로 두는
//! 까닭은 실행 파일 리소스뿐이다: 아이콘·파일 설명·원래 파일 이름을 MDStudio 것으로 넣는다(`build.rs`). 기능(feature)으로 고르면
//! 같은 target 폴더에서 SQLStudio 빌드와 서로 덮어쓴다.

#[path = "main.rs"]
mod bridge;

fn main() {
    bridge::main();
}

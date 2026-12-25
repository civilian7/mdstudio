# MDStudio

MDStudio는 Windows용 Markdown 편집기입니다. 왼쪽 편집기에 쓰면 오른쪽 미리보기에 바로 나타납니다. 미리보기는 웹뷰를 쓰지 않고 앱이 직접 그리기 때문에 큰 문서도 가볍게 열립니다. Rust와 GPUI로 만들었습니다.

문서는 사용자 PC에만 저장됩니다. 계정이 없고 사용 통계나 광고 식별자도 모으지 않습니다.

![편집기와 미리보기를 나란히 놓은 화면](assets/screenshot-split.png)

## 기능

| 영역 | 내용 |
|---|---|
| 쓰기 | 구문 강조, 접기, 여러 커서, 북마크, 자동 완성, 문제 자동 수정. 서식·표·그림·링크·기호·수식 삽입, 템플릿과 스니펫 |
| 보기 | 편집기만 / 나란히 / 미리보기만 전환, 목차와 문제 창, 수식·Mermaid·Graphviz 그림, 각주·콜아웃·할 일 목록 |
| 파일 | 여러 탭과 세션 복원, 인코딩 판별, 저장하지 않은 텍스트 복구, TextBundle·TextPack, 탐색기와 파일에서 찾기·바꾸기 |
| 내보내기 | PDF, HTML, Word(.docx), 블로그용 HTML. Pandoc을 설치하면 odt·epub 같은 형식도 지원 |
| AI | 채팅과 선택한 텍스트 편집. 제공자와 API 키는 사용자가 정하고, 키는 Windows 자격 증명 관리자에만 저장 |
| 확장 | 자바스크립트 파일 하나로 만드는 플러그인, AI 앱이 열린 문서를 읽고 고치는 MCP 서버(기본 꺼짐) |
| 터미널 | 아래 도구 창의 내장 터미널(PowerShell·cmd·bash) |

사용법은 앱에서 F1을 누르면 나오는 설명서에 있습니다. 같은 내용을 [웹 설명서](https://civilian7.github.io/mdstudio/guide/01-start.html)로도 볼 수 있습니다.

## 설치

Windows 10 1809 이상(64비트)에서 동작합니다.

1. [Releases](https://github.com/civilian7/mdstudio/releases)에서 `MDStudio-<버전>-win-x64.zip`을 내려받습니다.
2. 원하는 폴더에 압축을 풀고 `MDStudio.exe`를 실행합니다.

새 버전이 나오면 앱이 시작할 때 알려 줍니다. **[업데이트]** 버튼을 누르면 내려받아 검증한 뒤 앱을 끝낼 때 바꿉니다. 직접 확인하려면 **도움말 > 업데이트 확인**을 누릅니다. 쓰기 권한이 없는 폴더(Program Files 등)에 풀었다면 릴리스 페이지에서 직접 내려받아야 합니다.

릴리스에는 `SHA256SUMS`와 Ed25519 서명 `SHA256SUMS.sig`가 함께 올라갑니다. 앱은 서명이 맞는 릴리스만 받습니다.

## 빌드

Rust 1.99(저장소의 `rust-toolchain.toml`이 맞춰 줍니다)와 Visual Studio C++ 빌드 도구가 필요합니다.

```powershell
cargo run -p md-studio                 # 개발 실행
cargo build --release -p md-studio -p lumi-mcp-bridge
powershell -ExecutionPolicy Bypass -File tools\build\mdstudio-dist.ps1 -Zip   # 배포 폴더와 zip
```

릴리스 빌드는 실행 파일 옆의 `resources` 폴더에서 글꼴·문구·설명서를 읽으므로, 배포 모양은 `mdstudio-dist.ps1`이 만든 폴더를 씁니다.

## 저장소 구조

| 폴더 | 내용 |
|---|---|
| `apps/md-studio` | 앱. `modules/`에 문서·미리보기·내보내기 같은 기능 크레이트가 있습니다 |
| `crates/` | 앱이 쓰는 공용 크레이트(셸, 테마, AI 제공자, 업데이트, 터미널 등) |
| `forks/` | 직접 관리하는 GPUI·gpui-component 포크 |
| `docs/` | 기능 검토와 시험 문서 |
| `tools/` | 빌드, 패키지, 릴리스 스크립트 |
| `index.html`, `guide/`, `assets/` 등 | [소개 페이지](https://civilian7.github.io/mdstudio/) |

## 후원

MDStudio는 무료이고 소스를 공개합니다. 도움이 되었다면 후원으로 응원해 주세요. 시험하고 고치고 새 기능을 넣는 시간에 쓰입니다.

[♥ GitHub Sponsors에서 후원하기](https://github.com/sponsors/civilian7)

## 라이선스

MDStudio의 소스는 [MIT](LICENSE) 라이선스입니다. 함께 들어 있는 다른 사람의 코드와 자료는 각자의 라이선스를 따릅니다.

- `forks/gpui`, `forks/gpui-component`: Apache-2.0
- `crates/core/everything`의 `ipc.rs`·`win.rs`: MPL-2.0(`NOTICE` 참고)
- `crates/ui/theme`의 색 값: JetBrains Islands 테마에서 가져옴, Apache-2.0(`NOTICE` 참고)
- D2Coding 글꼴: SIL Open Font License 1.1
- Lucide 아이콘: ISC

실행 파일에 들어가는 크레이트의 라이선스 전문은 배포 zip의 `LICENSES` 폴더와 앱의 **도움말 > 오픈소스 라이선스**에 있습니다.

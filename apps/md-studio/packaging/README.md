# MDStudio MSIX 패키징 (Microsoft Store)

docs/94 B1(「MSIX 패키징 자산이 없다」)의 골격이다. 2026-11-15 에 이 PC 에서 **`.msix` 생성까지** 확인했고, **설치·실행·스토어 제출은 하지 않았다**
(아래 「확인하지 못한 것」).

| 파일 | 내용 |
|---|---|
| `tools/package/mdstudio-msix.ps1` | 빌드 → 스테이징 → `resources.pri` → `.msix`(→ 선택 서명) |
| `tools/package/mdstudio-store-assets.ps1` | 앱 아이콘에서 스토어 그림(`Assets/*.png`) 만들기 |
| `AppxManifest.xml` | 매니페스트 **템플릿**(`{{…}}` 자리 표시 — 스크립트가 채운다) |
| `identity.sample.json` | 패키지 신원 본보기. `identity.json` 으로 복사해 채운다(`identity.json` 은 `.gitignore`) |
| `Assets/` | 스토어 그림 22개(만든 결과물을 저장소에 둔다) |

## 쓰는 법

저장소 뿌리에서, Windows PowerShell 5.1 또는 pwsh.

```powershell
# 1. (처음 한 번) 신원 값 채우기 — 아래 「채워야 할 값」
Copy-Item apps\md-studio\packaging\identity.sample.json apps\md-studio\packaging\identity.json

# 2. 패키지 만들기(릴리스 빌드 포함 — 전체 빌드 약 15분)
powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1

# 이미 빌드된 release 산출물로
powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1 -SkipBuild
# .msix 를 둘 폴더
powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-msix.ps1 -SkipBuild -Out D:\out

# 아이콘이 바뀌었으면 그림 다시 만들기(-Source 로 큰 원본 PNG 를 줄 수 있다)
powershell -ExecutionPolicy Bypass -File tools\package\mdstudio-store-assets.ps1
```

결과(`<target-dir>` = `.cargo/config.toml` 의 `target-dir`, 지금 `D:\lumi-target`):

| 경로 | 내용 |
|---|---|
| `<target-dir>\package\mdstudio-msix\` | 스테이징 폴더(패키지 내용 그대로) |
| `<target-dir>\package\MDStudio-<x.y.z.0>-x64.msix` | 패키지. `identity.json` 없이 만들면 이름 끝에 `-SAMPLE`(제출 불가) |
| `<target-dir>\package\symbols\<버전>\` | `MDStudio.pdb`·`lumi_mcp_bridge.pdb`(다리 `MDStudio.MCP.exe` 의 pdb — cargo 이름 그대로) — 패키지에 넣지 않는 크래시 분석용 보관본 |

- 버전은 `apps/md-studio/Cargo.toml` 의 `version` → `x.y.z.0`(넷째 자리는 스토어 몫이라 0).
- `makeappx.exe`·`makepri.exe`(Windows SDK, `%ProgramFiles(x86)%\Windows Kits\10\bin\<판>\x64\`)가 없으면 스테이징까지만 하고 안내를 낸다.
- 스크립트는 패키지를 설치하지 않는다.

### 패키지에 드는 것

```
MDStudio.exe                 zip 판과 같은 exe(패키지 신원으로 실행되면 업데이트·데스크톱 통합을 끈다)
MDStudio.MCP.exe             MCP stdio 다리(cargo 결과 lumi-mcp-bridge.exe 를 dist 스크립트가 이름 바꿈)
AppxManifest.xml, resources.pri, Assets\
resources\plugins\           기본 플러그인 33개          ┐ 릴리스 빌드에 내장 폴백이 없다 —
resources\packs\             기본 자료 묶음              │ 없으면 그 기능이 빈다
resources\plugin-samples\    플러그인 예제 문서          │
data\templates\, data\snippets\  템플릿·조각(원본은 resources\templates·snippets — 앱은 `data\` 에서 찾는다) ┘
resources\legal\             이용약관 HTML(내장 폴백이 있지만 설치 폴더의 파일을 열게 넣는다 — 아래 「MSIX 에서 달라지는 동작」)
LICENSES\                    고지, THIRD-PARTY-LICENSES.txt(전문), MPL-2.0-source\lumi-everything\{ipc.rs,win.rs}
```

넣지 않는 것: `resources\{history,help,i18n,keymaps,licenses,plugins-ref}`(실행 파일에 내장), `resources\share\targets.json`(저장소에 원본 없음).
근거가 되는 코드 위치는 `mdstudio-msix.ps1` 머리 주석에 있다.

## 채워야 할 값

`identity.json` — Partner Center 에서 앱 이름을 예약한 뒤 **제품 관리 > 제품 ID** 에 나오는 값 그대로.

| 키 | Partner Center 항목 | 꼴 |
|---|---|---|
| `identityName` | Package/Identity/Name | `12345Publisher.MDStudio` |
| `publisher` | Package/Identity/Publisher | `CN=XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX` |
| `publisherDisplayName` | Package/Properties/PublisherDisplayName | 게시자 표시 이름 |

값이 하나라도 다르면 제출할 때 거절된다. 매니페스트 템플릿에 직접 적혀 있어 필요하면 고칠 것:

- 표시 이름 `MDStudio`(Partner Center 에 예약한 이름과 같아야 한다), `Description`.
- `Resources` 의 언어: 첫 출시는 `ko-KR` 만(2026-11-15 결정). 영어 판을 낼 때 `en-US` 를 더한다(docs/94 10절).
- `MaxVersionTested`(지금 `10.0.26100.0` = Windows 11 24H2).

## 스토어 제출 전 점검

1. `identity.json` 을 채우고 다시 만든다(이름에 `-SAMPLE` 이 없어야 한다). 서명은 하지 않는다 — 스토어가 서명한다.
2. Windows 앱 인증 키트(WACK). 이 PC 에 있다: `C:\Program Files (x86)\Windows Kits\10\App Certification Kit\appcert.exe`.
   **패키지를 설치해서 검사하므로**(관리자 권한 명령 창) 시험용 PC·VM 에서 돌리기를 권한다.
   ```powershell
   & "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" reset
   & "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" test `
       -appxpackagepath D:\lumi-target\package\MDStudio-1.0.0.0-x64.msix -reportoutputpath D:\lumi-target\package\wack.xml
   ```
   서명 없는 패키지는 설치되지 않으므로(WACK 도 설치부터 한다) 시험용 자체 서명 인증서(주체 = `identity.json` 의 `publisher`)로
   `-Sign <pfx>` 를 주고(비밀번호는 환경 변수 `MDSTUDIO_PFX_PASSWORD`), 그 인증서를 시험 PC 의 「신뢰할 수 있는 사용자」에 넣는다.
   제출용 패키지는 서명 없이 다시 만든다.
3. 설치해서 아래 「확인하지 못한 것」을 하나씩 본다.
4. Partner Center: `runFullTrust` 는 제한된 기능이라 제출 양식에서 쓰는 까닭을 적어야 한다(「Win32 데스크톱 앱」).
5. 법적 요건(docs/94 B3~B6: 라이선스 목록 갱신, 개인정보 처리방침, 약관 시행일)은 이 패키징과 따로 남아 있다.
   `LICENSES\THIRD-PARTY-LICENSES.txt` 는 `resources/licenses/*.tsv` 에서 만들므로 그 자료가 낡으면 같이 낡는다.

## 매니페스트가 하는 일

| 항목 | 내용 |
|---|---|
| 대상 | `Windows.Desktop`, 최소 `10.0.17763.0`(1809), x64 |
| 기능 | `internetClient`, `runFullTrust` |
| 파일 형식 | `.md`·`.markdown` / `.textpack` / `.lumiplugin` / `.txt` / `.json`·`.jsonl` / `.xml` — `modules/files/src/assoc.rs` `GROUPS` 와 같은 표 |
| 프로토콜 | `lumimd:` → `MDStudio.exe --uri "<주소>"`(`uap3:Protocol` 의 `Parameters`) |
| 실행 별칭 | `mdstudio.exe`, `MDStudio.MCP.exe`(콘솔) — `%LOCALAPPDATA%\Microsoft\WindowsApps\` |

- 파일 형식 선언은 「열 수 있는 앱」으로 올리기만 한다. 이미 기본 앱이 있는 확장자(`.txt`·`.json`·`.xml`)는 기본 앱이 바뀌지 않고
  「연결 프로그램」 목록에 더해진다. 처리기가 없던 확장자(`.textpack`·`.lumiplugin`)는 MDStudio 로 열린다(문서로 아는 동작, 미확인).
- 프로토콜을 `uap:Protocol` 이 아니라 `uap3:Protocol` 로 한 까닭: 앱이 `--uri <주소>` 꼴만 주소로 받는다(`uri.rs` `find_argument`).
  `uap:Protocol` 은 주소를 맨 인자로 넘겨 파일 경로로 읽힌다.
- 다리(`MDStudio.MCP.exe`)는 시작 목록에 없는 둘째 `Application` 이다(`AppListEntry="none"`). 콘솔 별칭이라
  `desktop4:SupportsMultipleInstances="true"` 가 붙는다(makeappx 가 요구).

## MSIX 에서 달라지는 동작 (추정 — 설치해 보지 않았다)

| 대상 | 달라지는 점 | 지금 상태 |
|---|---|---|
| 설치 폴더 | `C:\Program Files\WindowsApps\<이름>_<판>_x64__<게시자 ID>\` — 읽기 전용, 판마다 경로가 바뀐다 | 앱은 설치 폴더에 쓰지 않는다(읽기만) |
| AppData 쓰기 | `%APPDATA%`·`%LOCALAPPDATA%` 아래 쓰기가 패키지 전용 폴더(`%LOCALAPPDATA%\Packages\<패밀리 이름>\LocalCache\…`)로 돌려진다. 앱은 원래 경로로 읽고 쓰지만 **다른 프로세스는 그 경로에서 파일을 못 본다** | 설정·세션·로그·복구 사본은 앱 안에서는 그대로 동작할 것으로 본다 |
| 이용약관 열기 | 내장 폴백은 데이터 폴더에 HTML 을 써서 브라우저로 연다 → 브라우저가 못 볼 수 있다 | `resources\legal` 을 넣어 설치 폴더의 파일을 열게 했다(`licenses.rs` `terms_path` 는 설치본이 먼저) |
| 오픈소스 라이선스 열기 | `licenses.rs` `write_html` 이 늘 데이터 폴더 `legal\` 에 써서 브라우저로 연다 → 같은 문제 | **앱 쪽 후속 작업** |
| 로그·크래시 폴더 열기, 데이터 폴더 열기 | 탐색기에 넘기는 경로가 돌려지기 전 경로라 빈 폴더(또는 없는 폴더)가 열릴 수 있다 | **앱 쪽 후속 작업**(확인 먼저) |
| 내보낸 파일·임시 파일을 다른 앱으로 열기 | 사용자가 고른 폴더(문서 등)에 쓴 것은 문제없다. AppData·데이터 폴더에 쓰고 넘기는 길만 해당 | 확인 필요 |
| MCP 설정 조각의 다리 경로 | 앱이 「실행 파일 옆」 경로(= WindowsApps 안, 판마다 바뀜)를 적는다 | **앱 쪽 후속 작업** — 별칭 경로를 적게 |
| 파일 연결·`lumimd:`·글꼴 설치·MCP [등록] | 패키지 신원으로 실행되면 앱이 끈다(`package::desktop_integration`, docs/94 4.1절 — zip 판과 같은 exe). 연결·프로토콜은 매니페스트가 맡는다 | 처리됨(설치본 확인 필요) |
| 미니덤프 감시(`system_prefs.rs` `start_monitor`) | 자기 실행 파일을 감시 프로세스로 다시 띄운다 — 패키지 안에서 그대로 되는지 | 확인 필요 |
| 포터블 모드 | 실행 파일 옆 표시 파일로 켠다 — 설치 폴더가 읽기 전용이라 켤 수 없다 | 스토어 판에서 메뉴를 숨길지 확인 필요 |
| 터미널·외부 도구(Pandoc, AI CLI) | 자식 프로세스가 패키지 신원을 물려받아 그 프로세스의 AppData 쓰기도 돌려질 수 있다 | 확인 필요 |
| 자격 증명(keyring) | Windows 자격 증명 관리자는 돌려지지 않는 것으로 안다 — 다리가 앱이 넣은 토큰을 읽는 길 | 확인 필요 |

## 앱 쪽 후속 작업 (이 골격에서는 손대지 않았다)

1. **다리 경로를 별칭으로**: 패키지로 실행 중이면(`GetCurrentPackageFullName` 성공, 또는 실행 파일 경로가 `\WindowsApps\` 아래)
   `%LOCALAPPDATA%\Microsoft\WindowsApps\MDStudio.MCP.exe` 를 적는다 — `src/ext/mcp_ui.rs` `copy_claude_desktop`,
   `src/mcp_connect.rs` `bridge_path`, `src/ext/ai_agent.rs` `bridge_exe`. 도움말 `13-mcp.md` 의 경로 설명도.
2. **오픈소스 라이선스 HTML**: 다른 프로세스가 볼 수 있는 곳에 쓰기(임시 폴더도 돌려지는지 확인 필요) 또는 앱 안 창으로 보이기.
3. **폴더 열기**(로그·크래시·데이터): 패키지 판에서는 실제 경로(`LocalCache\…`)를 열기.
4. **`crates/core/everything/NOTICE`** 문구가 「SQLStudio 설치본은 …」만 말한다 — MDStudio 패키지에도 같은 자리
   (`LICENSES\MPL-2.0-source\lumi-everything\`)에 소스가 든다고 고친다(docs/94 B4). 앱의 구성 요소 표(`licenses.rs`)에서 그 위치를 알리는 것도.
5. **`resources\share\targets.json`**: 배포본 목록을 둘 것이면 저장소에 원본을 만들고 스크립트의 자료 목록에 더한다.
6. **패키지 판 감지 함수** 하나로 1~3 과 포터블 모드 숨김을 묶는다.

## 업데이트와 릴리스 절차 (2026-11-16)

스토어 판은 **스토어가 업데이트한다** — 자체 업데이트는 패키지 신원으로 실행되면 꺼진다(`package::updater_enabled`, 2026-11-22 — zip 판과 같은 exe 이고 따로 빌드하지 않는다). 도움말 메뉴 「업데이트 확인(Microsoft Store)」(`help.store_update`)은
스토어의 「다운로드 및 업데이트」 화면(`ms-windows-store://downloadsandupdates`)을 열기만 한다(`safe_open::open_store_updates` — 이 스킴은 일반 주소 관문 허용 목록에 없고 고정 상수로만 연다).

**새 버전을 낼 때**
1. `apps/md-studio/Cargo.toml` 의 `version` 을 올린다(`x.y.z`). MSIX 판은 스크립트가 `x.y.z.0` 으로 만든다 — **네 번째 자리는 스토어 예약이라 반드시 0**, 첫 자리는 0 이 아니어야 하고,
   새 제출은 이전 제출보다 높아야 한다(마지막 규칙은 문서로 확인하지 못함).
2. `apps/md-studio/resources/history/history-ko.md`·`history-en.md` 에 새 버전 항목(「## 1.0.1」 …)을 더한다. 업데이트된 PC 에서 첫 시작 때 그 버전의 앞 세 항목이 「새 기능」 알림으로 뜬다(`src/whats_new.rs`, 누르면 프로그램 정보 창) — 사용자가 읽을 문장으로 쓴다.
3. 설명서·처리방침·약관이 바뀌었으면 함께 고친다(웹 사이트 `E:\works\PROJECTS\mdstudio` 의 `guide/` 는 `build_guide.py` 로 다시 만들어 푸시).
4. 전체 회귀(`tools	est\mdstudio-qa.ps1`)가 통과하는지 확인한다.
5. `tools\package\mdstudio-msix.ps1` 로 패키지를 만든다(`identity.json` 은 Partner Center 의 값).
6. Partner Center 에서 앱의 **새 제출**을 만들고 패키지를 올려 제출한다. 인증을 통과하면 스토어가 설치된 PC 를 갱신한다. 반영까지 **보통 몇 시간, 길면 하루**(문서 값).
7. 심각한 오류·보안 수정이면 제출 때 **필수 업데이트(mandatory)** 로 표시할 수 있다. 다만 스토어가 강제하지 않고 앱이 API(`StorePackageUpdate.Mandatory`)로 읽어 따라야 하며,
   설정하지 않았는데도 참으로 읽혔다는 보고가 있어 믿지 않는다 — 앱은 이 값을 아직 쓰지 않는다.

**하지 않은 것(2.0 이후 후보)**: 앱 안에서 새 버전을 감지해 알리기(`StoreContext.GetAppAndOptionalStorePackageUpdatesAsync` — 30분에 1회·하루 10회 제한, 창 소유자 지정 필요,
라이선스 조회와 같은 Store API 기반이라 그때 함께).

## 확인하지 못한 것

- **설치·실행 전부**: `Add-AppxPackage`, 시작 목록·작업 표시줄 그림, 파일 두 번 클릭, `lumimd:` 링크, 별칭 `mdstudio`·`MDStudio.MCP` 실행,
  다리의 표준 입출력 왕복(AI 클라이언트가 별칭을 자식 프로세스로 띄울 때), 위 표의 「추정」 전부.
- **WACK**(`appcert.exe`)와 **Partner Center 제출 검사**: 돌리지 않았다. makeappx 의 매니페스트 검사만 통과했다.
- **서명 경로**(`-Sign`): 인증서를 만들지 않아 돌려 보지 않았다.
- **makepri·makeappx 가 없는 PC 의 갈래**: 코드만 있고 돌려 보지 않았다.
- **버전 첫 자리**: 스토어가 `0.x.y.0` 을 받지 않는다고 알고 있다(문서 확인 필요) — 스크립트는 0 이면 경고만 낸다. 지금 `Cargo.toml` 은 1.0.0.
- **`MaxVersionTested`**, `Description` 의 한글, `BackgroundColor="transparent"` 가 제출 검사에서 문제없는지.
- **`.md` 기본 앱**: 처리기가 여럿일 때 Windows 가 무엇을 묻는지, `.txt`·`.json`·`.xml` 선언이 스토어 심사에서 문제 되는지.
- **Windows 10 1809 실기**: `uap3`·`uap5`·`desktop4` 요소는 1809 보다 앞선 판에서 들어왔지만 실기 확인은 없다.
- **그림 품질**: 원본이 256px 래스터(`mdstudio.ico`)뿐이다. `Square310x310Logo.scale-200`(아이콘 310px)은 늘려 그렸다.
  배율 400%·스토어 목록용 큰 그림(300x300 이상, 스크린샷·포스터)은 만들지 않았다 — 벡터 또는 1024px 원본이 필요하다.
  아이콘 테두리가 검은색이라 어두운 작업 표시줄에서 테두리가 묻힌다(안쪽은 흰색이라 글자는 보인다).

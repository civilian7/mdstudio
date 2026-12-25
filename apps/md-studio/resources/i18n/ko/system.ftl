## 6차 A: 설정 「네트워크」(프록시), 진단(미니덤프·동의·기록 폴더), 확대 상한·기억, 미니 도구 모음, 편집기 나누기 손잡이,
## MCP 연결 칸(토큰·Claude 등록·연결할 앱 명령). 원본 LumiMD.Settings.Ui. 키 규칙은 crates/core/i18n/README.md.

mdsys-page = 시스템

mdsys-net-section = 프록시
mdsys-net-mode = 프록시
mdsys-net-system = 시스템 설정 따르기(권장)
mdsys-net-direct = 사용 안 함
mdsys-net-manual = 직접 지정
mdsys-net-address = 프록시 주소
mdsys-net-address_invalid = 주소는 host:port 형식으로 적으세요(예: proxy.company.com:8080).
mdsys-net-bypass = 거치지 않을 주소
mdsys-net-user = 프록시 계정
mdsys-net-password = 프록시 암호
mdsys-net-password_save = 암호 저장
mdsys-net-password_saved = 저장됨(바꾸려면 새 암호)
mdsys-net-password_stored = 암호를 OS 키 저장소에 저장했습니다.
mdsys-net-password_cleared = 저장한 암호를 지웠습니다.
mdsys-net-password_failed = 암호를 저장하지 못했습니다: { $error }
mdsys-net-manual_hint = 우회 주소는 세미콜론(;)으로 나눕니다.

mdsys-crash-minidumps = 크래시 증거(미니덤프)
mdsys-crash-ask = 남기고 다음 시작 때 묻기
mdsys-crash-on = 남기기
mdsys-crash-off = 남기지 않기
mdsys-crash-keep = 보관할 미니덤프 수
mdsys-crash-notify = 다음 시작 때 비정상 종료 알리기
mdsys-crash-hint = 이 PC 에만 저장합니다. 문서 내용이 들어갈 수 있습니다.
mdsys-crash-open_logs = 로그 폴더 열기
mdsys-crash-open_folder = 크래시 폴더 열기
mdsys-crash-notice_title = 지난 실행이 비정상 종료되었습니다
mdsys-crash-notice_message = 보고서 { $reports }개, 미니덤프 { $dumps }개를 남겼습니다. 클릭해서 폴더를 엽니다.
mdsys-crash-consent_title = 미니덤프 보관
mdsys-crash-consent_message = 지난 실행이 비정상 종료되었습니다(보고서 { $reports }개, 미니덤프 { $dumps }개). 앞으로도 미니덤프를 남길까요?
mdsys-crash-consent_hint = 미니덤프는 이 PC 에만 남고 보내지 않습니다. 메모리 내용(문서 내용 등)이 들어갈 수 있습니다.
mdsys-crash-consent_on = 계속 남기기
mdsys-crash-consent_off = 남기지 않고 삭제

mdsys-zoom-max = 확대 상한
mdsys-zoom-no_cap = 최대
mdsys-zoom-remember = 확대 비율 기억

mdsys-editor-mini_toolbar = 미니 도구 모음 표시

mdsys-mcp-section = 연결
mdsys-mcp-token = 토큰
mdsys-mcp-token_show = 보기
mdsys-mcp-token_hide = 숨기기
mdsys-mcp-token_new = 새로 만들기
mdsys-mcp-token_failed = 토큰을 준비하지 못했습니다: { $error }
mdsys-mcp-regen_title = 토큰 새로 만들기
mdsys-mcp-regen_confirm = [복사]로 연결한 AI 앱(Claude Desktop·Claude Code·Codex·Gemini CLI)은 키 저장소에서 토큰을 읽으므로 그대로 연결됩니다. 토큰을 직접 넣어 연결한 앱만 새 토큰으로 다시 연결해야 합니다.
mdsys-mcp-regen_ok = 새로 만들기
mdsys-mcp-regen_done = 토큰을 새로 만들었습니다.
mdsys-mcp-copied = 클립보드에 복사했습니다.
mdsys-mcp-claude_desktop = Claude Desktop에 등록
mdsys-mcp-claude_desktop_confirm = 먼저 Claude Desktop을 완전히 끄세요(트레이 포함). 다음 파일의 mcpServers에 mdstudio 항목을 넣습니다(다른 설정은 그대로, 원래 파일은 .bak으로 남김):
mdsys-mcp-claude_desktop_ok = 등록
mdsys-mcp-claude_desktop_done = Claude Desktop에 등록했습니다: { $path }
mdsys-mcp-claude_desktop_failed = Claude Desktop에 등록하지 못했습니다: { $error }
mdsys-mcp-no_bridge = MDStudio.MCP가 MDStudio 폴더에 없습니다: { $path }
mdsys-mcp-app_claude_code = Claude Code
mdsys-mcp-app_gemini = Gemini CLI
mdsys-mcp-app_codex = Codex
mdsys-mcp-apps = AI 앱 연결
mdsys-mcp-app_desktop = Claude Desktop
mdsys-mcp-copy = 복사
mdsys-mcp-register = 등록
mdsys-mcp-cc_confirm = Claude Code에 mdstudio 서버를 등록합니다(claude mcp add --scope user). 이미 있으면 바꿉니다.
mdsys-mcp-cc_missing = claude 명령을 찾지 못했습니다. [복사]한 명령을 터미널에서 실행하세요.
mdsys-mcp-cc_done = Claude Code에 등록했습니다.
mdsys-mcp-cc_failed = Claude Code에 등록하지 못했습니다: { $error }
mdsys-mcp-codex_confirm = 다음 파일의 mcp_servers에 mdstudio 항목을 넣습니다(원래 파일은 .bak으로 남김). 토큰은 파일·환경 변수에 두지 않고 MDStudio.MCP가 OS 키 저장소에서 읽습니다. 예전 버전이 둔 사용자 환경 변수 { $env } 는 삭제합니다.
mdsys-mcp-codex_done = Codex에 등록했습니다: { $path }
mdsys-mcp-codex_failed = Codex에 등록하지 못했습니다: { $error }
mdsys-mcp-app_vscode = VS Code(MCP: Open User Configuration으로 연 mcp.json)
mdsys-mcp-app_cursor = Cursor(사용자 폴더의 .cursor/mcp.json)
mdsys-whats_new-title = MDStudio가 { $version } 버전으로 업데이트되었습니다
mdsys-whats_new-more = 클릭하면 전체 변경 내역을 봅니다.
mdsys-whats_new-message_empty = 클릭하면 변경 내역을 봅니다.

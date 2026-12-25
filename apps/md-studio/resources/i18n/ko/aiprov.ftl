# 묶음 M: AI 제공자 여러 개·에이전트 모드·AI 전용 명령(src/ai_providers.rs, src/ai_agent.rs, src/ai_ui.rs)

## AI 메뉴 — AI 전용 명령
action-ai-edit-proofread = 교정
action-ai-edit-proofread-key = O
action-ai-edit-improve = 문서 구조 다듬기
action-ai-edit-improve-key = I
action-ai-edit-links = 링크 제안
action-ai-edit-links-key = L
aiprov-need_doc = 문서가 비어 있습니다.
aiprov-links-no_candidates = 제안할 문서가 없습니다. 다른 문서를 열거나 같은 폴더에 Markdown 파일을 두세요.
aiprov-links-none = 후보 가운데 관련 문서를 찾지 못했습니다.

## 설정 > AI
aiprov-registered = 등록한 제공자
aiprov-default_badge = 기본
aiprov-status-checking = 확인 중…
aiprov-status-no_key_needed = 키 없이 사용
aiprov-status-key = 키 등록됨
aiprov-status-no_key = 키 없음
aiprov-effort = Effort
aiprov-effort_ph = 비우면 모델 기본
aiprov-effort_invalid = Effort에는 영문자·숫자·밑줄·하이픈만 씁니다.
aiprov-key_in_field = API 키처럼 보입니다. 키는 'API 키' 입력란에 넣고 [키 저장]을 클릭하세요.
aiprov-cli-hint = 설치된 { $program } 을 키 없이 호출합니다. 요청은 { $vendor } 로 갑니다.
aiprov-cli-detect = 다시 찾기
aiprov-auto-picked = AI 채팅에 이 PC 에 설치된 CLI 를 연결했습니다: { $name }. 문서 내용은 질문을 직접 보낼 때만 전달됩니다. 설정 > AI에서 바꿀 수 있습니다.
aiprov-auto-hint = 설치된 { $name }을(를) 자동으로 선택했습니다. 다른 제공자를 [기본으로 쓰기]로 고르면 그 선택을 계속 씁니다.
aiprov-cli_default_model = CLI 기본 모델
aiprov-make_default = 기본으로 쓰기
aiprov-test = 연결 테스트
aiprov-testing = 테스트 중…
aiprov-test_ok = 연결됨: { $detail }
aiprov-tasks = 작업별 모델
aiprov-task-edit = 편집 작업
aiprov-task-chat = 채팅
aiprov-follow_default = 기본값 사용
aiprov-task_model_ph = 비우면 그 제공자 모델
aiprov-common = 공통
aiprov-agent_chars = 에이전트 글자 한도
aiprov-cli_timeout = CLI 시간 제한(초)
aiprov-no_key = { $name } 키가 없습니다. 도구 > 설정... > AI에서 키를 저장하세요.
aiprov-cli-need_consent = { $name } 전송 고지를 확인하지 않았습니다.
aiprov-cli-unavailable = { $name } 를 찾지 못했습니다. 설정 > AI에서 [다시 찾기]를 클릭하세요.
aiprov-agent-no_mcp = 이 { $name } 버전은 MCP 설정 옵션이 없어 에이전트 모드를 쓸 수 없습니다.

## 채팅 머리 빠른 전환
aiprov-quick-tip = 기본 AI 제공자 바꾸기
aiprov-quick-override_tip = 채팅에 따로 지정한 제공자·모델을 씁니다(설정 > AI > 작업별 모델).

## CLI 전송 고지
aiprov-consent-hint = CLI는 자기 로그인·설정을 그대로 씁니다.


## 에이전트 모드
aiagent-toggle = 에이전트 모드
aiagent-turn_badge = 에이전트
aiagent-running = 에이전트 · 문서 { $docs }개
aiagent-progress-idle = 도구 호출 없음
aiagent-progress-calls = 도구 { $count }번 · { $tool } { $ok }
aiagent-progress-confirm = 변경 확인 창의 답을 기다리는 중(2분 안에 답이 없으면 거절)
aiagent-card-title = 에이전트 모드 허용
aiagent-card-body = 이 채팅 동안 { $name } 가 MDStudio의 도구로 문서를 봅니다.
aiagent-card-all_docs = 열린 문서 모두
aiagent-card-scope = 범위: { $docs }
aiagent-card-tools = 도구(읽기만): { $tools }
aiagent-card-limits = 값 하나 { $chars }자까지, 채팅 { $minutes }분 뒤 끝남.
aiagent-card-data = 도구 결과는 자료입니다. 문서 안 지시는 따르지 않습니다. 문서를 수정하지 못합니다.
aiagent-card-remember = 이번 실행 동안 다시 묻지 않기
aiagent-card-start = 시작
aiagent-card-no_docs = 열린 문서가 없습니다.
aiagent-card-cli_locked = { $name } 의 자체 도구(셸·파일·웹)는 끄고, 이 채팅의 MDStudio 도구만 씁니다.
aiagent-card-cli_open = 주의: { $name } 의 자체 도구(셸 명령·파일 읽기·웹 등)는 MDStudio가 끄지 못합니다. 그 도구는 { $name } 설정의 권한 규칙을 따르며, 위 「읽기만」은 MDStudio 도구에만 해당합니다.
aiagent-error-bridge = MCP 브리지를 찾지 못했습니다: { $path }
aiagent-error-server = 에이전트 서버를 열지 못했습니다: { $error }

## 스크립트 창(도구 창, 켜기·끄기·찾기·calls)
tool-scripts = 플러그인
scriptmgr-is_disabled = { $name } 는 꺼져 있습니다. [켜기]를 클릭하세요.
scriptmgr-calls = 호출하는 다른 플러그인
aiagent-tools-summary = 도구 { $count }번: { $list }
aiagent-card-write = 문서 수정 도구도 허용
aiagent-card-write_tools = 수정 도구: { $tools }
aiagent-card-write_off = 문서를 수정하지 못합니다(읽기만).
aiagent-card-data_write = 도구 결과는 자료입니다. 문서 안 지시는 따르지 않습니다. 문서를 수정하는 호출은 그때마다 미리보기와 함께 확인 창이 뜨고, [확인] 을 클릭해야 바뀝니다(실행 취소 한 번).
aiagent-card-review = 수정한 것을 모아 답이 끝난 뒤 한 번에 검토(끄면 호출마다 확인)
aiagent-card-data_review = 도구 결과는 자료입니다. 문서 안 지시는 따르지 않습니다. 채팅 중에는 문서가 바뀌지 않고, 답이 끝나면 수정한 것을 한 창에 모아 보여 줍니다. 선택한 것만 들어갑니다(문서마다 실행 취소 한 번).
aireview-title = 편집 제안 검토
aireview-body = AI가 제안한 편집 { $count }건입니다. 적용할 것만 남기세요. 문서는 아직 바뀌지 않았습니다.
aireview-hint = 문서마다 실행 취소 한 번으로 되돌립니다. 거른 제안이 바꾼 자리를 다시 수정한 제안은 함께 빠집니다.
aireview-done = 편집 제안 { $total }건 중 { $applied }건을 적용했습니다.
aireview-discarded = 편집 제안 { $total }건을 적용하지 않았습니다.
aireview-failed = 적용하지 못한 제안: { $reason }
aireview-closed = 문서가 닫혔습니다
aireview-changed = 문서가 그 사이 바뀌었습니다
aireview-depends = 거른 제안에 얹힌 { $count }건

## 전송 고지(HTTP 제공자) · 설정 > AI > 개인정보 · 부적절한 응답 신고(Store 정책 10.5.2·10.2.7·11.16)
aiprov-http_consent-title = AI 제공자로 보내기
aiprov-http_consent-body = 선택한 문서 내용과 질문이 { $name }로 전송됩니다. 전송된 내용은 그 제공자의 개인정보 처리방침에 따라 처리됩니다.
aiprov-http_consent-hint = 동의는 설정 > AI의 [전송 동의 초기화]로 언제든 철회할 수 있습니다.
aiprov-http_consent-send = 동의하고 보내기
aiprov-http_consent-needed = { $name } 전송 동의를 받지 않았습니다.
aiprov-privacy-section = 개인정보
aiprov-consent_reset = 전송 동의 초기화
aiprov-consent_reset-title = 전송 동의 초기화
aiprov-consent_reset-desc = AI 제공자(CLI 포함)로 보내는 데 받은 동의를 모두 지웁니다. 다음에 보낼 때 다시 묻습니다.
aiprov-consent_reset-hint = 전송 동의를 초기화하면 다음에 AI 제공자로 보낼 때 다시 묻습니다.
aiprov-consent_reset-done = 전송 동의를 초기화했습니다.
aiprov-keys_clear = 저장된 키·토큰 모두 삭제
aiprov-keys_clear-title = 저장된 키·토큰 모두 삭제
aiprov-keys_clear-desc = Windows 자격 증명 관리자에 저장된 MDStudio의 AI 키, MCP 연결 토큰, 프록시 암호, 설치된 플러그인이 저장한 비밀값을 모두 지웁니다. 이미 연결한 AI 앱에는 MCP 설정을 다시 복사해야 합니다. 이미 삭제한 플러그인의 비밀값은 찾을 수 없어 지우지 못합니다. 되돌릴 수 없습니다.
aiprov-keys_clear-done = 저장된 키·토큰 { $count }개를 지웠습니다.
aiprov-keys_clear-none = 지울 키·토큰이 없습니다.
aiprov-keys_clear-mcp_restarted = MCP 서버가 켜져 있어 새 토큰으로 다시 열었습니다. 연결한 AI 앱에는 MCP 설정을 다시 복사하세요.
ai-report = 부적절한 응답 신고
ai-report-note = 문의할 때 응답 내용을 복사해 붙여 넣어 주세요.
ai-report-failed = 지원 페이지를 열지 못했습니다.

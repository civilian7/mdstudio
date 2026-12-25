# lumi-ai

AI 제공자 계층(툴킷 독립). SQLStudio AI 채팅·NL→SQL 이 쓴다(docs/24 8절 "M5 AI 채팅·NL→SQL").

| 모듈 | 내용 |
|---|---|
| `types` | 메시지(`Role`, `Block`: 글·도구 호출(제공자 불투명 부가값 `extra`, 예: Gemini thought_signature)·도구 결과·제공자 고유 블록), `ToolSpec`, `Request`, `Response`, `StopReason`(끝·잘림·도구·거절), `Usage`, `StreamEvent` |
| `config` | `ProviderKind`(Anthropic / OpenAI 호환), `ProviderConfig`, `ApiKey`(Debug·Display 가림), `mask`·`redact`, `RetryPolicy` |
| `provider` | `Provider` 트레잇(요청 한 번 = `attempt`), `build_provider`, `stream`(재시도·취소·끝 알림), `complete`. reqwest 0.13 + rustls(우리 클라이언트는 ring + OS 인증서 검증기로 TLS 를 직접 만든다; reqwest 기능은 `rustls` — `rustls-no-provider`는 기능 합침으로 다른 크레이트의 `Client::new()`를 패닉시킨다), HTTP/1.1, SSE 는 `eventsource-stream` |
| `anthropic` | Messages API: `x-api-key`·`anthropic-version: 2023-06-01`, 시스템 글 `cache_control`, 도구 `eager_input_streaming`(받은 JSON 직접 검사), `temperature`는 설정했을 때만, Claude 5 세대 이상에는 설정해도 보내지 않음(기본값 아니면 400, `accepts_temperature`), 공식 주소면 `fallbacks: "default"`(+ `anthropic-beta: server-side-fallback-2026-07-01`), thinking 등 모르는 블록은 그대로 돌려준다 |
| `openai` | Chat Completions(OpenAI·Gemini `…/v1beta/openai`·Meta·Ollama 등, 프리셋은 앱이 정한다): `Bearer`(로컬 주소는 키 없이), `stream_options.include_usage`(그 칸 때문에 400 이면 빼고 한 번 다시, 이후 안 보냄), 추론 모델(`o`+숫자·`gpt-5…`, 프록시 `openai/gpt-5.5`도)은 `max_completion_tokens`·temperature 없음, 도구 인자 조각 모으기(`index`가 없으면 — Gemini — `id`·이름으로 호출 나누기), `extra_content`(Gemini 3 `thought_signature`)를 받은 주소와 함께 `ToolUse.extra`에 두었다가 같은 주소로 보낼 때 같은 tool_call 에 되붙이기, 글로 새어 나온 도구 호출 되살리기(`textcall`, 그럴 수 있는 글은 화면에 보내지 않고 붙잡음) |
| `textcall` | 로컬 서버(Ollama)가 못 알아보고 글로 보낸 도구 호출 되살리기: Qwen3-Coder XML(`<function=…>`, 여는 `<tool_call>` 빠짐), Qwen2.5-Coder JSON 줄(`{"name":…,"arguments":…}`; 글 전체이거나 울타리 없는 설명 글 뒤 끝 줄들), 이름 줄(`describe_table orders`, `list_tables pattern=ord`; 글 전체가 그런 줄일 때만, 이름 하나는 도구의 첫 인자 `KnownTool::positional`). 요청한 도구 이름만 |
| `agent` | `converse`: 스키마 도구 왕복(최대 N 차례, 결과는 한 메시지), 끝난 답 검토(`ToolHandler::review`, 한 번, `StreamEvent::Reviewing`), `Conversation::answer`(마지막 답), `trim_history`(결과가 뒤따르지 않는 도구 호출은 뺀다). `converse_checked`: + **SQL 검사 자가 수정**(`SqlChecker`: 앱이 실행하지 않고 준비·`EXPLAIN`으로 검사 → 실패하면 DB 오류를 모델에게 한 번 돌려줌, 알림 `StreamEvent::Checking` → `CheckFailed(오류)` → `Reviewing`, docs/25) |
| `schema` | `build_schema_context`: 관련 테이블만 고르는 RAG(아래), `render_relation`(짧은 DDL 꼴), `SchemaTools`(`list_tables`·`describe_table`, 스냅샷만, 데이터 없음; `with_seen_tables`면 열을 본 적 없는 테이블을 쓴 답을 되묻는다) |
| `knowledge` | 데이터 소스별 **지식 팩**(사람이 편집하는 TOML: `[[term]]` 지표·용어, `[[rule]]` 조인·값 규칙과 함정, `[[example]]` 검증된 예시). `select_knowledge`가 질문(+고른 SQL)과 관련된 항목만 골라 `<knowledge>` 글을 만든다(아래). `PromptContext::knowledge`로 스키마 뒤에 붙는다. 측정·작성 가이드는 docs/25 "지식 팩" |
| `sensitive` | 민감 열 가리기 `SensitiveColumns`: 기본 패턴(`DEFAULT_PATTERNS`: password·pwd·secret·token·apikey·ssn·주민·카드·계좌·cvv·pin …) + 사용자 목록(더 가릴 것 `hide` / 가리지 않을 것 `allow`, `테이블.열`·`*` 글로브, ASCII 4자 이하는 낱말 조각 일치), 이름 숨김. 스키마 글·`describe_table` 결과에서 주석·DEFAULT 를 빼고 `[sensitive]` 표시(이름 숨김이면 줄을 빼고 개수만, 그 열이 든 인덱스·FK 도 뺌), 결과 셀 표는 값 `***`(이름 숨김이면 열 제거) |
| `prompt` | `Task`(채팅·설명·최적화·NL→SQL·오류 고치기), `system_prompt`, `task_message` |
| `codeblock` | 응답 Markdown 의 울타리 코드 블록(`markdown` 1.0 mdast, 포크 TextView 와 같은 파서) |
| `tokens` | 토큰 어림(ASCII 4자 ≈ 1, 그 밖 1자 ≈ 1). 정확한 값은 응답 `usage` |

## 제공자 프리셋(앱)

OpenAI·Gemini·Meta 는 새 제공자가 아니라 OpenAI 호환(`ProviderKind::OpenAiCompatible`)에 주소·모델을 넣은 것이다. 프리셋(이름·기본 주소·모델·키 계정)·작업별 모델은 SQLStudio `src/ai/preset.rs`(docs/24 "제공자 프리셋" 절). 대화 중 제공자를 바꿔도 다른 서버에서 받은 서명은 새 서버로 보내지 않는다(`extra.origin`).

## 재시도·취소

- 다시 보내는 오류: HTTP 408·409·429·5xx(529 포함), 스트림 안 `overloaded_error`·`rate_limit_error`·`api_error`, 연결·시간 초과.
- 대기: `retry-after-ms` → `retry-after`(초) → 지수(기본 0.8초부터, 최대 20초) × 0.75~1.0 흔들기. 기본 3번.
- **글을 하나라도 보낸 뒤에는 다시 보내지 않는다**(같은 글이 두 번 보이지 않게).
- 취소는 `CancellationToken`: 요청 퓨처를 버려 연결을 끊는다. 취소·오류여도 마지막 사건 `Finished`를 **반드시** 보낸다.
  사건은 채널 하나로 순서대로 간다(원본 LumiQuery 는 취소 때 끝 알림이 빠지고, 글 조각과 끝 알림 순서가 바뀔 수 있었다).
- 잘림(`max_tokens`/`length`)·거절(`refusal`/`content_filter`)을 `StopReason`으로 알린다(원본은 스트림에서 무시했다).

## 스키마 컨텍스트(RAG)

스키마 전체를 보내지 않는다. 데이터 행은 넣지 않는다.

1. SQL 안 테이블 이름 → 반드시(`InSql`).
2. 질문 낱말: 영문 소문자·`_` 조각·단수형, 한글은 조사 한 번 떼기 + 작은 한영 동의어 표(31개). 점수: 테이블 이름 같음 +6, 조각 +3, 부분 +2, 테이블 주석 +3, 열 이름 +2(최대 +4), 열 주석 +1(최대 +3). 2점 이상, 높은 순 12개(`Matched`).
3. 고른 테이블이 참조하는 테이블(FK 한 걸음, `ForeignKey`).
4. 15개 이하 DB 는 모두(`SmallDatabase`).
5. 토큰 예산(기본 6000)을 넘는 것과 고르지 않은 것은 이름 목록만(300개 넘으면 개수만). 모델은 `describe_table`로 더 본다.
6. 열 정보(L2)가 없는 고른 테이블은 `needs_details`로 알린다(앱이 읽고 다시 만든다).
7. 민감 열(`ContextOptions::sensitive`)은 주석·DEFAULT 를 빼거나 이름까지 숨기고, 가린 열은 `SchemaContext::masked`(`테이블.열`)에 모은다. 민감 열 주석(이름 숨김이면 이름도)은 고르는 점수에도 쓰지 않는다.

원본 LumiQuery(`SCAIKeywordRetriever`: 조사 떼기·동의어·점수, `SCAIContext`: SQL 테이블 + FK 확장, 크기별 단계)의 설계를 다시 정리했다. 임베딩 검색·ENUM DISTINCT 값(데이터를 읽는다)은 하지 않는다.

## 지식 팩 고르기

임베딩 없이 낱말로만 고른다(스키마 RAG 의 조사 떼기를 다시 쓴다, 동의어 표는 쓰지 않는다).

- 용어: 이름이 질문에 그대로 나오면 +10, 동의어 +8(한글은 공백을 빼고 부분 일치라 조사가 붙어도 맞음, 영문은 낱말 경계),
  태그 +3(최대 +6), 관련 테이블이 SQL 안 +3 · 스키마 RAG 중심 테이블(`focus_tables`: SQL 안 + 점수로 고른 앞 6개) +1(최대 +4). 6점 이상.
- 규칙: 태그 +4(최대 +8), 제목·태그 낱말 겹침(최대 +4), 테이블 SQL 안 +4 · 중심 +1(최대 +6). 4점 이상. `always = true`는 늘.
- 예시: 질문 낱말 겹침(같은 낱말 3점, 팩 항목 20% 이상에 나오는 흔한 낱말 1점, 한쪽이 다른 쪽을 품는 한글 낱말 1점, 최대 10),
  태그 +2(최대 +4), 테이블(최대 +2). 5점 이상.
- 요청 동사·의문사(`보여줘`·`몇`·`가장` …)와 숫자로 시작하는 낱말(`2026년`)은 버린다.
- 늘 넣는 것 → 점수 순으로 종류별 최대(용어 6·규칙 6·예시 3)와 토큰 예산(기본 600, docs/25 7절 측정)을 지킨다. 넘친 것은 `dropped`.
- 민감 열(`sensitive_column_names`) 이름이 정의·SQL·메모에 나오는 항목은 보내지 않고 `withheld`로 알린다.

## 시험

- `knowledge` 단위 6: 읽기(빈 항목 버림·알 수 없는 필드·새 판 거절·쓰고 다시 읽기), 용어(조사·동의어·영문 경계), 규칙(태그·SQL 테이블·늘 넣기),
  예시(흔한 낱말만 겹치면 안 고름), 부분·최대 개수·예산, 민감 열 항목 빼기. `tests/knowledge_sample.rs` 3: 샘플 DB 지식 팩
  (`tools/sample-db/ecommerce-ko.knowledge.toml`)이 읽히고 **검증된 예시 SQL 이 모두 샘플 DB 에서 돈다**, 스키마 RAG 와 함께 고르기·민감 열,
  `tables_in_sql`, 관계없는 질문엔 용어·예시 없음, 예산을 줄이면 점수 높은 것만.
- 단위 29(글 도구 호출 7·수집기 붙잡기 1 포함): 민감 열(기본 패턴 일치·비일치, 사용자 목록·`테이블.열`·글로브·allow, 표 가리기·열 제거, 목록 나누기), `ProviderKind` 설정 이름(`openai_compatible`, 예전 `open_ai_compatible`도 읽음), 키 가림·재시도 대기·로컬 주소, 토큰, 오류 본문, Anthropic 본문 모양·사건 모으기(thinking·도구 JSON 조각·잘못된 JSON·스트림 오류), OpenAI 본문·조각, 낱말·단수·SQL 식별자, 프롬프트, 코드 블록, 기록 자르기. 2026-10-21 추가 6: index 없는 tool_calls 나누기·서명 보존, 서명은 같은 서버로만·없으면 안 붙임, 추론 모델 이름(`gpt-5.5`·`o4-mini`·`openai/gpt-5.5` / `olmo2`·`gemini-2.5-flash`), `stream_options` 거절 판별, `ToolUse.extra` 없는 예전 JSON 읽기·쓰기, 결과 없는 도구 호출 기록에서 빼기.
- `tests/fake_server.rs` 15(Gemini 꼴: index 없는 병렬 호출 + 서명 되돌려 보내기(안 돌려주면 400)·대화 기록 JSON 왕복, `stream_options` 400 → 빼고 다시·두 번째부터 처음부터 뺌·다른 400 은 그대로, HTTP 경로 빈 응답 오류 추가. 글로 온 도구 호출 되살리기·답 검토·SQL 검사 되묻기 포함): axum 가짜 서버로 실제 HTTP·SSE — 스트리밍(머리글·한글), 429(`retry-after`)·529 재시도, 401 은 재시도 없음·키 가림, 503 한도, 글 뒤 스트림 오류는 재시도 없음, **멈춘 스트림 취소**(끝 알림 보장), 도구 왕복, OpenAI 호환(키 없이·잘림), 잘못된 설정 거절.
- `tests/schema_sample.rs` 6(답 검토 포함): 샘플 DB(49개)로 한국어 질문 고르기, SQL 테이블 + FK, 예산·L1, 스키마 도구, 민감 열(`customers.password_hash`·`payments.account_no` 기본 패턴, 데이터 소스 목록 `customers.phone`, 이름 숨김, 도구 결과).
- `tests/ollama.rs` 6(`#[ignore]`, 실제 로컬 모델): `LUMI_AI_OLLAMA=1 [LUMI_AI_OLLAMA_MODEL=…] cargo test -p lumi-ai --test ollama -- --ignored --test-threads=1 --nocapture`. 스트리밍·한글, 취소, 없는 모델, 긴 답·잘림, 도구 왕복, NL→SQL 품질 13문항(샘플 DB 에서 실행, 결과 표 출력). 결과는 docs/24 "실제 모델 검증".
- `tests/bench.rs`(`#[ignore]`): **난이도별 벤치마크**(docs/25). 문항 `tests/bench/questions.toml`(난이도 1~5, NL→SQL·오류 고치기·최적화·방언 변환·설명, 기준 SQL 결과와 값 비교), 결과 `tests/bench/results/*.jsonl` → `report.md`. `validate_questions`(모델 없음) · `run_bench`(`LUMI_AI_OLLAMA=1`, `LUMI_AI_BENCH_MODELS`·`_REPEAT`·`_VARIANT`, 변형 뒤 `+kb-all|terms|rules|examples`로 지식 팩, `_KB_BUDGET`) · `knowledge_dry_run`(모델 없음: 문항마다 고른 지식 항목·토큰, 검증 세트는 개수만) · `bench_report`(조건 비교 표 포함).

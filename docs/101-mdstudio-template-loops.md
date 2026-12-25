# 101. MDStudio 템플릿·스니펫의 반복·조건 조사 (2026-11-20)

사용자 질문: 「htmx 처럼 루프 처리 이런 것도 할 수 있는지」. 1~7절은 조사(소스 고치지 않음), **8절은 권장안 구현 기록(2026-11-20, 사용자 승인 「진행해」)**.

## 1. 질문 해석

htmx 는 HTML 속성(`hx-get`·`hx-swap` …)으로 서버에 요청하고 응답 조각으로 화면 일부를 바꾸는 라이브러리다. **htmx 에는 루프·조건
문법이 없다.** htmx 를 쓸 때 반복은 서버 템플릿(Jinja·Go template·Handlebars 의 `for`/`each`)이 하고, 브라우저 쪽에서 반복하려면
Alpine.js(`x-for`·`x-if`)를 함께 쓴다. 그래서 질문은 아래 둘 중 하나로 읽었다.

| 해석 | 뜻 | 판단 |
|---|---|---|
| **A. 서버 템플릿식 반복·조건** | 템플릿을 넣을 때 목록 값으로 줄을 반복(`{{#each 품목}}`)하고, 값이 있을 때만 절을 넣음(`{{#if 비고}}`) | **이 문서의 대상.** 지금 토큰 엔진의 자연스러운 확장 |
| B. 문서 안 살아 있는 반복 블록 | 문서에 데이터·반복 블록을 두고 미리 보기 때마다 다시 그림(Obsidian Dataview 식) | 다른 기능. 미리 보기·내보내기·다른 편집기 호환이 모두 걸린다. 지금은 권하지 않음 |

이하 A 기준이다.

## 2. 현황

- 토큰 엔진 `apps/md-studio/modules/files/src/tokens.rs`: 기본 토큰(`{{날짜}}`·`{{커서}}` … 16개 이름) + 사용자 정의 토큰
  (`{{고객사}}`·`{{담당 부서}}` — 첫 글자는 문자, 글자·숫자·`_`·`-`·공백 40자). 값은 `Values = BTreeMap<String, String>`(문자열만).
  한 번 훑어 채우고, 값이 없는 사용자 정의 토큰은 `{{이름}}` 그대로 남긴다. 코드 울타리·인라인 코드 안은 사용자 정의 토큰이 아니다.
  기본 토큰 이름은 `values` 로 못 넣는다(사용자 정보 공유 설정 우회 방지, docs/93).
- `{{#…}}`·`{{/…}}`·`{{.x}}`는 이름 규칙에 걸려 **지금은 아무 일도 하지 않고 글 그대로 남는다.** 문법을 넓힐 여지가 있다.
- 값이 들어오는 길: 사람 = 값 입력 창(`src/template_values.rs`, 토큰마다 한 줄 입력, 빈 칸은 넘기지 않음), AI = MCP
  `new_from_template`·`insert_snippet` 의 `values`(`modules/mcp/src/catalog.rs` `values_schema`, 검사는 `tokens::parse_values`),
  플러그인 = `template.new`·`snippet.insert`·`template.expand`(같은 `parse_values`). 자동 완성(Ctrl+Space)으로 넣은 스니펫은 값을 묻지 않는다.
- 기본 템플릿·스니펫 250개(ko·en)에 쓰인 토큰은 기본 토큰 7종뿐이고 `{{#`·`{{/`·`{%`·`{#`는 **하나도 없다**(grep 확인).

## 3. 후보 엔진 비교

스파이크: 임시 cargo 프로젝트(스크래치 폴더, 끝나고 삭제)에서 네 엔진에 같은 견적서 템플릿·값(`고객사`, 품목 배열 2행, 빈 `비고`,
참석자 문자열 배열)을 넣어 돌렸다. 크기는 serde_json 만 쓰는 빈 exe(121KB) 대비 release·strip 증가분이라 대략값이다(MDStudio 에서는
serde 등이 이미 있어 조금 작아진다).

| 항목 | minijinja 3.1.0 | handlebars 6.4.4 | tera 2.4.0 | upon 0.11.0 | 자체 최소 문법 |
|---|---|---|---|---|---|
| 라이선스 | Apache-2.0 | MIT | MIT | MIT/Apache-2.0 | — |
| exe 증가(실측) | +1.37MB(builtins·unicode·fuel, debug 끔) / +1.41MB(debug 켬) | +0.70MB | (측정 안 함, 한글 불가로 탈락) | +0.30MB | 0 |
| 의존 크레이트(cargo tree, 정상 의존) | 적음(unicode-ident·serde) | 많음(pest·pest_derive·derive_builder·num-order·walkdir …, 트리 46줄) | ahash·globset·walkdir … | aho-corasick·unicode-ident·unicode-width | 없음 |
| **한글 식별자** `{{고객사}}`·`for p in 품목`·`p.이름` | **됨**(`unicode` 기능 필요, 소스 `lexer.rs` XID) | **됨**(문법 `symbol_char` 가 U+0080 이상 허용) | **안 됨** — 식별자가 ASCII 뿐(`lexer.rs` `is_ascii_alphabetic`), 실측 "Unexpected character" | **됨**(XID) | 됨(지금 규칙 그대로) |
| 기존 이름 `{{담당 부서}}` | 문법 오류 | 오류 "Helper not found 담당" | — | 문법 오류 | 됨 |
| 기존 이름 `{{담당-부서}}` | **뺄셈으로 해석** → 오류 | 오류 없이 빈 글 | — | — | 됨 |
| `{{날짜}}`·`{{커서}}`·값 없는 토큰 | **빈 글로 사라짐**(lenient) | **빈 글로 사라짐** | — | 오류(strict) | 지금처럼 기본 토큰은 채우고 값 없는 것은 남김 |
| Markdown 충돌 | 제목 속성 `{#my-id}` 가 **주석 시작으로 잡혀 문법 오류**(구분자 바꾸면 피함) | 기본 HTML 이스케이프(`<` → `&lt;`) — `no_escape` 필요 | — | — | 없음 |
| 코드 블록 안 `{{…}}` | 구분 못 함 — 예제 코드도 실행 | 구분 못 함 | — | 구분 못 함 | 지금처럼 코드 안은 건드리지 않음 |
| 표 행 반복 줄 공백 | `trim_blocks`+`lstrip_blocks` 설정으로 깔끔(실측) | 혼자 선 블록 줄 자동 제거(Handlebars 명세, 실측 깔끔) | — | 설정 없음, 모든 태그에 `-%}` 를 써야 함(안 쓰면 빈 줄 3개 남음, 실측) | Handlebars 와 같은 「혼자 선 블록 줄 제거」를 직접 구현 |
| 오류 메시지 | 줄 번호 + 해당 줄 표시 + 참조 변수(아주 좋음) | 줄:열 + 주변 줄 | 줄:열 | 줄:열 + 화살표 | 직접 만듦(줄 번호) |
| 샌드박스 | `multi_template` 끄면 `include` 가 「unknown statement」(실측), 파일·네트워크 없음. `fuel` 로 무한 루프 차단(실측 "ran out of fuel"), `range` 1만 개 상한(실측), `'x' * 10억` 도 fuel 로 막힘(실측) | 파셜 `{{> 경로}}` 는 등록 안 하면 「Partial not found」(실측). 반복·출력 한도 없음 | — | 반복 한도 없음 | 기능 자체가 없음(필터·include·식 없음) + 반복 수·출력 크기 한도 |
| 할 수 있는 것 | 식·산술(합계)·필터(`join`·`format`)·매크로 | 도우미(helper) | — | 필터 | `each`·`if`/`else`·항목 필드·번호뿐(계산 없음) |

정리:

- **tera 는 한글 식별자가 안 돼 탈락**(소스·실측).
- minijinja·handlebars·upon 은 한글은 되지만 **지금 문법과 겹친다.** 같은 `{{ }}` 를 쓰면서 ① 띄어쓰기·`-` 가 든 기존 이름을
  깨뜨리고 ② 값 없는 토큰·`{{날짜}}`·`{{커서}}` 를 지우거나 오류를 내며 ③ 코드 블록 안 예제까지 실행한다. 쓰려면 앞뒤로
  「기본 토큰·값 없는 토큰·코드 영역 가리기 → 엔진 → 되살리기」 두 번 훑기가 필요하고, 그 가리기 코드가 자체 문법 구현만큼 커진다.
- 외부 엔진의 장점은 식·필터(합계 계산 등)인데, 그 기능이 곧 AI·플러그인이 넘긴 템플릿의 공격면이다(아래 5절).

## 4. 값의 꼴

`values` 를 문자열 맵에서 아래로 넓힌다(잎은 모두 문자열; 숫자·불은 AI 편의로 받아 글로 바꾼다).

```json
{
  "고객사": "ACME",
  "품목": [ { "이름": "키보드", "수량": "2", "금액": "30,000" }, { "이름": "마우스", "수량": "1", "금액": "10,000" } ],
  "참석자": ["김민수", "이영희"],
  "비고": ""
}
```

- 배열의 항목은 문자열(→ `{{this}}`) 또는 문자열 잎만 가진 객체(→ `{{이름}}`). 중첩 배열은 받지 않는다(1단계만).
- 항목 필드 이름도 사용자 정의 토큰 이름 규칙을 따르고 **기본 토큰 이름은 거절**한다(`parse_values` 를 넓혀 한 곳에서 — MCP·플러그인
  같은 규칙 유지).
- MCP 스키마: `additionalProperties: oneOf[string, array<string>, array<object<string>>]`. `list_library` 의 `tokens` 옆에
  `blocks: [{name:"품목", kind:"each", fields:["이름","수량","금액"]}, {name:"비고", kind:"if"}]` 를 실어 AI 가 꼴을 알게 한다.
  결과의 `token_report` 에 반복 수를 더한다.
- **사람 입력 창**: 반복 블록마다 여러 줄 입력란 하나 — 「한 줄에 한 항목, 필드는 탭 또는 `|` 로 구분」, 안내 줄에 필드 이름
  (`이름 | 수량 | 금액`)을 보여 준다. 엑셀에서 복사해 붙이면 탭 구분이라 그대로 된다. 문자열 목록(`{{this}}`)은 줄마다 한 항목.
  조건만 쓰는 이름(`{{#if 비고}}`)은 기존 한 줄 입력(비우면 거짓). 표 편집기(그리드)는 쓰임을 본 뒤 버전업 때 검토.

## 5. 보안 (docs/93 기준)

- 자체 문법은 include·파셜·매크로·필터·식이 **아예 없다** → 템플릿·값으로 파일·네트워크·환경 변수에 닿을 길이 없다.
- 기본 토큰은 언제나 먼저 해석한다. 항목 필드에 `작성자`·`email` 등을 넣는 것은 `parse_values` 가 거절하므로 블록 안에서도
  사용자 정보 공유 설정(「AI 앱에 사용자 정보 제공」 끔 → 빈 값)을 우회하지 못한다.
- **한 번 훑기 유지**: 넣은 값 안의 `{{…}}`·`{{#each}}` 는 다시 해석하지 않는다(값으로 블록을 주입하지 못함).
- 한도: 배열 하나 항목 500개, 블록 중첩 깊이 2, 결과 글 1MB(넘으면 거절하고 오류), 기존 값 1만 자·열쇠 100개 한도는 유지하되
  배열 안 글자 합계도 센다. 식이 없으므로 무한 루프는 원리상 없다(반복 수 = 입력 배열 길이).
- 외부 엔진을 쓴다면 minijinja 는 `multi_template` 끔(include 불가)·`fuel`·`set_recursion_limit` 로 막을 수 있다(실측). handlebars·upon 은
  출력·반복 한도가 없어 바깥에서 막아야 한다.

## 6. 호환

- 기본 템플릿·스니펫 250개에 블록 문법이 없어 **전부 그대로 동작**(grep).
- 지금 `{{#…}}`·`{{/…}}`·`{{@…}}` 는 토큰이 아니어서 사용자 템플릿에 이것이 글로 있을 가능성만 남는다. 대응: 짝이 맞지 않거나
  모르는 블록 태그는 글 그대로 두고 경고만 낸다. `{{else}}`·`{{this}}` 는 지금 유효한 사용자 정의 토큰 이름이므로 **블록 안에서만**
  특별하게 보고, 블록 밖에서는 예전처럼 사용자 정의 토큰으로 둔다.
- 코드 블록·인라인 코드 안의 블록 태그는 해석하지 않는다(Handlebars·Jinja 예제 문서 보호 — 지금 규칙과 같음).
- 자동 완성(Ctrl+Space)처럼 값을 묻지 않는 길은 블록도 글 그대로 둔다(지금 사용자 정의 토큰과 같은 규칙).
- Jinja 의 `{% %}`·`{# #}` 는 쓰지 않으므로 Markdown 제목 속성 `{#id}` 와 충돌하지 않는다.

## 7. 권장안

**자체 최소 문법(Handlebars 부분집합)을 `tokens.rs` 에 넣는다.** 외부 엔진은 쓰지 않는다.

```markdown
# 견적서 — {{고객사}}

| 번호 | 품목 | 수량 | 금액 |
|---|---|---|---|
{{#each 품목}}
| {{@번호}} | {{이름}} | {{수량}} | {{금액}} |
{{/each}}

{{#if 비고}}
## 비고

{{비고}}
{{/if}}

참석: {{#each 참석자}}{{this}}{{#unless @last}}, {{/unless}}{{/each}}
```

- 태그: `{{#each 이름}}…{{/each}}`, `{{#if 이름}}…{{else}}…{{/if}}`, `{{#unless 이름}}…{{/unless}}`. 블록 안: `{{필드}}`(항목 필드 →
  없으면 바깥 값), `{{this}}`(문자열 항목), `{{@번호}}`/`{{@number}}`(1부터), `{{@index}}`(0부터, Handlebars 호환), `@first`·`@last`(조건용).
- 참·거짓: 빈 글(앞뒤 공백 뺌)·빈 배열·값 없음은 거짓.
- 값 없는 처리: 평범한 `{{이름}}` 은 지금처럼 남긴다. 블록은 값을 묻는 길(입력 창·MCP·플러그인)에서는 값이 없으면 빈 것으로 본다
  (반복 0회, 조건 거짓) — 입력 창이 빈 칸을 넘기지 않기 때문이다.
- 혼자 선 블록 태그 줄은 줄째 지운다(Handlebars 명세와 같고 handlebars-rust 실측과 같은 결과) → 표 행 반복에 공백 제어 문법이 필요 없다.
- 오류: 닫히지 않은 블록·짝 안 맞는 닫기는 「n줄: `{{#each 품목}}` 을 닫는 `{{/each}}` 가 없습니다」로 줄 번호를 알리고, MCP·플러그인은
  오류로 거절, 사람 길은 알림 후 글 그대로 넣는다.
- 계산(합계·부가세)은 하지 않는다. 필요하면 값으로 넘기거나(AI 는 계산해서 넘길 수 있다) 플러그인 스크립트(JS)가 `template.expand`
  전에 계산한다. 식 언어를 넣는 것은 공격면·문법 충돌 대비 얻는 것이 작다.
- Handlebars 부분집합으로 고른 까닭: 중괄호 모양이 지금 토큰과 같고, AI 가 이미 잘 아는 문법이며, 나중에 정말 식이 필요해 handlebars
  엔진으로 바꿔도 템플릿이 그대로 맞는다.

### 순서·크기

| 단계 | 내용 | 크기(대략) |
|---|---|---|
| 1 | `tokens.rs`: 값 꼴 넓히기(`Values` 를 글·목록·표 열거형으로), `parse_values` 한도, 블록 파서·평가(기존 `scan` 의 코드 영역 판정 재사용), 혼자 선 줄 제거, `custom_tokens` → 블록 정보, 단위 시험 | 코드 350~450줄 + 시험 250줄, 1~1.5일 |
| 2 | MCP 스키마·`list_library` `blocks`·`token_report`, 플러그인 API(같은 `parse_values` 라 자동) — **지금 다른 에이전트가 플러그인 `template.*` 을 고치는 중이라 그 뒤에** | 80~120줄, 0.5일 |
| 3 | 값 입력 창: 반복 블록 여러 줄 입력란(탭/`|` 구분)·안내 줄, UI 시험 | 120~180줄, 1일 |
| 4 | 설명서 18-templates(ko·en)·41-mcp, 예제 템플릿 1개(견적서), `tests/coverage.toml`·시나리오(docs/92) | 0.5일 |

합계 약 3~3.5일.

### 위험

- 사용자 템플릿에 우연히 `{{#each …}}` 같은 글이 있으면 동작이 바뀐다 — 가능성 낮음, 짝 안 맞는 태그는 그대로 두어 완화.
- 기존 `custom_tokens()`·`token_report` 결과 꼴을 쓰는 곳(MCP·플러그인·시험)이 함께 바뀐다 — 필드를 더하는 방식으로 하위 호환.
- 사람 입력 창의 여러 줄 구분자 규칙이 낯설 수 있다 — 안내 줄과 엑셀 붙여 넣기로 보완, 반응을 보고 그리드 검토.
- 계산이 없다는 한계 — 「적더라도 안정된 기능」 원칙에 맞춰 1차에서는 넣지 않는다.

## 8. 구현 기록 (2026-11-20)

7절 권장안대로 자체 Handlebars 부분집합을 넣었다. 외부 엔진 의존 없음.

### 8.1 엔진 — `apps/md-studio/modules/files/src/tokens.rs` + `tokens/blocks.rs`

- **값 꼴**: `Values = BTreeMap<String, Value>`, `Value::Text | Value::List(Vec<Item>)`, `Item::Text | Item::Fields(BTreeMap<String,String>)`
  (중첩 1단계). `parse_values` 는 글·글 목록·글 잎 객체 목록을 받고 숫자·참/거짓은 글로 바꾼다(예전에는 숫자를 거절 — 받는 쪽으로
  넓힘). 항목 필드 이름도 사용자 정의 토큰 규칙 + **기본 토큰 이름 거절**. 한도: 열쇠 100·글 하나 1만 자(예전 그대로), 목록 500개,
  값 전체 20만 자(`MAX_TOTAL_CHARS`).
- **문법**: `{{#each 이름}}…{{else}}…{{/each}}`, `{{#if 이름}}…{{else}}…{{/if}}`, `{{#unless 이름}}…{{/unless}}`. 반복 안
  `{{필드}}`(안쪽 항목 → 바깥 반복 항목 → 바깥 글 값, 없으면 빈 글), `{{this}}`, `{{@번호}}`/`{{@number}}`(1부터), `{{@index}}`(0부터),
  조건 이름 `@first`·`@last`·`this`·기본 토큰(`{{#if 이메일}}`). 글 값 하나를 `each` 하면 한 항목으로 돈다. 모르는 `{{#with}}` 등은
  그냥 글(경고 없음 — 예전에도 토큰이 아니었다).
- **파서**: `scan` 의 코드 영역 판정 재사용 → 마디 나무. 혼자 선 태그 줄은 줄째 지움. 짝 안 맞음은 **회복**: 짝 없는 닫기·닫히지
  않은 여는 태그·두 번째 `{{else}}`·너무 깊은 블록은 그 태그만 글 그대로 두고 안쪽은 바깥 소속으로 처리, `BlockIssue{line, kind, block, tag}`.
  중첩 한도 반복 2·블록 4(`MAX_EACH_DEPTH`·`MAX_BLOCK_DEPTH`) — 7절의 「중첩 2」를 반복에만 적용하고 조건까지 2로 막으면
  `each` 안 `unless @last` 를 겹친 예제가 이미 2라 여유가 없어 블록 전체는 4로 했다.
- **API**: `expand`·`expand_withheld` = 묻지 않는 길(블록 태그 글 그대로 — 자동 완성), `fill` = 사람 길(문제는 `Expanded::issues`
  로 돌려주고 회복한 결과), `fill_strict` = MCP·플러그인(문제가 있으면 `FillError::Issues` 거절), 결과 1MB 넘으면 둘 다
  `FillError::TooLarge`. `custom_tokens` 는 반복 블록 **밖** 이름만(조건 안 `{{비고}}` 는 포함), `blocks`(이름·종류·필드),
  `prompts`(입력 창 칸 차례), `rows_from_lines`(여러 줄 → 항목), `token_report(text, values)` — 블록 이름도 `filled`·`unfilled`·
  `unknown` 에 들고, 반복 블록이 있을 때만 `repeats` 를 더한다(블록 없는 템플릿의 결과 꼴은 예전과 같다), `blocks_json`.

### 8.2 바깥 길

- MCP: `values_schema` = `oneOf[글·수·불, 배열(글 | 글 잎 객체), maxItems 500]`, `list_library` 항목에 `blocks`, 도구 설명에 블록 규칙,
  확인 창 요약은 목록을 `[n items]` 로. `templates_ui::expanded_for_agent` 는 `fill_strict` → 짝 안 맞음·1MB 는 줄 번호 오류.
- 플러그인: `template.list` 에 `blocks`, `template.new`·`snippet.insert`·`template.expand` 는 `fill_strict`, `sc.d.ts`
  (`ScTokenValues`·`ScTokenText`·`ScTemplateBlock`·`ScTokenReport.repeats`).
- 값 입력 창(`src/template_values.rs`): `prompts` 차례로 한 줄 칸(토큰·조건 이름)과 여러 줄 칸(반복 — `Textarea` auto_grow 3~8줄,
  칸 위에 「한 줄에 한 항목, 필드는 탭 또는 |로 구분: 이름 | 수량 | 금액」, 자리 표시 글 `이름 | 수량 | 금액`). 여러 줄 칸이 있으면
  Enter 는 줄바꿈(`enter_submits(false)`, 플러그인 머리 주석 창과 같다), 폭 M. 500개 넘으면 오류 알림 후 창 유지. 블록이 있으면
  안내 줄이 「비운 반복은 0번, 비운 조건은 거짓」까지 알린다. 사람 길에서 짝 안 맞는 태그는 경고 알림(앞 3개, 줄 번호) 후 넣는다.
  조건만 있고 값이 필요 없는 템플릿(`{{#if 이메일}}` 등)은 창 없이 바로 넣는다.
- 자동 완성(Ctrl+Space)은 예전처럼 묻지 않고 블록 태그도 글 그대로.

### 8.3 예제 판단

기본 템플릿에 **「견적서」(ko `회의·보고/견적서.md`, en `Meetings & Reports/Quotation.md`)를 더했다.** 근거: 배포 템플릿 개수·목록을
고정하는 시험·문서가 없고(grep — 설명서에도 개수 표기 없음), 자료 묶음(`resources/packs`)은 따로라 손대지 않았다. 사용자가 기능을
발견하는 가장 짧은 길이 템플릿 창이고, 설명서 18-templates 「반복과 조건 쓰기」가 이 템플릿을 예제로 가리킨다. 시험
`shipped_quote_template_repeats_rows` 가 두 언어 파일을 실제로 채워 본다. 회귀 시험은 배포본 중 블록을 쓰는 파일을 이 둘(≤2)로 묶는다.

### 8.4 시험

- 엔진 `md-studio-files::tokens::tests_blocks::*`: 견적서(7절 예제), 글 배열·번호, if/else/unless·@first/@last·each else,
  찾는 차례·빈 필드, 중첩 한도·짝 안 맞음·엇갈린 닫기·strict 거절·모르는 태그, 1MB·500개·전체 글자 한도, 코드 울타리·인라인 코드,
  한 번 훑기, 기본 토큰 필드 거절, 혼자 선 줄 지우기(CRLF·들여쓰기·마지막 줄), 블록 밖 else/this, blocks·prompts·report,
  여러 줄 나누기(탭·|·앞뒤 |·모자람·남음), 배포 견적서, **회귀: 배포 템플릿·스니펫 252개 전부 — 예전 `fill` 사본(`old_fill`)과
  묻지 않는 길·값 없음·사용자 정의 값 채움 세 경우가 글·캐럿 모두 같다**(견적서 2개는 블록이 있어 묻지 않는 길만 비교).
- MCP `ui_tests::mcp_review::template_blocks_repeat_rows_from_list_values`, 플러그인 `md-studio-scripts::tests_templates::repeat_and_condition_blocks`,
  값 입력 창 `ui_tests::template_window::repeat_blocks_ask_for_rows_in_a_multiline_field`(탭·`|`·빈 줄, 조건 비움, 취소, 501줄 거절).
- 설명서 18-templates(ko·en) 「반복과 조건 쓰기」·41-mcp·43-plugin-dev, 근거 facts 3개, `tests/coverage.toml`(MD-INS-008·MD-PLUG-016·
  MD-MCP-001)·docs/92 재생성, docs/93 한 줄.

### 8.5 남은 것

- 계산(합계·부가세) 없음 — 값으로 넘기거나 플러그인 JS 에서 계산 후 `template.expand`.
- 사람 입력 창은 여러 줄 글 — 표 편집기(그리드)는 쓰임을 보고 검토.
- ~~MCP 는 짝 안 맞는 템플릿을 확인 창 뒤에 거절한다~~ → **고침(2026-11-20 사용자 지시)**: `mcp_tools_more::template_precheck` 가 확인 창 전에 이름·값·블록 구조를 실제로 펼쳐 검사한다(펼친 결과는 버리고 확인 뒤 다시 펼침). 시험 `mcp_review::template_blocks_repeat_rows_from_list_values`.

### 8.6 설명서·예제 보강 (2026-11-20)

- 설명서: 18-templates 의 「반복과 조건 쓰기」 절을 새 쪽 **19-template-blocks**(템플릿 반복과 조건, ko·en)로 옮겨 넓혔다 — 예제
  템플릿 표·따라 해 보기(견적서 두 품목), 반복 값 입력(탭·`|`·엑셀·빈 줄·필드 없는 반복), 표 행·목록·문장 안 반복, 조건, 태그 표,
  「막힐 때」(짝 안 맞음 알림·칸 밀림·기본 토큰 이름을 필드로 쓰지 않음·자동 완성은 값을 묻지 않음). 18 에는 요약 한 문단 + 링크,
  01-start 길잡이에 링크. 근거 `facts/19-template-blocks.toml`(18 의 블록 근거를 옮김).
- 43-plugin-dev: 두 번째 예제 「선택한 목록으로 체크리스트」(`text.selection` → 줄 머리 떼기 → `template.new` `values.항목` 배열).
  시험 `help_page_example_runs_with_shipped_templates` 가 절의 js 예제 둘을 모두 실제로 돌린다. `template.list` 결과 꼴에 `blocks` 를 적었다.
- 41-mcp: 견적서에 품목 두 개를 넣는 `values` 예 한 줄(계산은 값으로).
- 45-tut-agents: 연습 파일 `양식/견적서.md`(en `forms/Quote.md`)의 품목 행을 `{{#each 품목}}` 반복으로 바꾸고 예제 요청을 「키보드 2개,
  마우스 1개」로, 내 템플릿 이름을 `우리 견적서` 로 바꿨다(기본 템플릿 「견적서」와 이름이 겹치면 `list_library` 에 같은 이름이 둘 —
  `templates::find` 는 내 템플릿을 먼저 고르지만 에이전트가 헷갈린다). 시험 `tutorial_agents` ⑧·시나리오 `tut-45-agents` 함께.
- 08-tut-template 은 바꾸지 않았다 — 「작성일을 토큰으로」 한 가지를 7분에 익히는 따라하기라 반복을 넣으면 단계·시나리오가 늘고 초점이 흐려진다.
- 배포 예제 더함(기존 파일은 그대로): 템플릿 회의·보고/회의 결과 요약·출장 신청서, 개인/체크리스트(en Meeting Summary·Travel
  Request·Checklist), 스니펫 회의·보고/할 일 목록 (담당·기한), 표/붙여 넣은 행으로 표(en Action Item List·Table from Pasted Rows).
  ★ 영어 필드 이름이 기본 토큰과 대소문자만 다르면(`{{Time}}`) 필드도 기본 토큰도 아니어서 글 그대로 남는다 — 출장 신청서(en)의 시간
  칸은 `{{Hour}}`. 시험 `md-studio-scripts::tests_templates::shipped_block_examples_fill_and_lint_clean`(칸 차례·빈 값·채운 값·문제 0),
  `tests_blocks::shipped_templates_expand_as_before` 는 블록을 쓰는 배포 파일 목록을 이름으로 묶는다, `builtin_names_inside_a_repeat_are_not_fields`.
- 플러그인 예제 묶음(`resources/plugin-samples`)에는 넣지 않았다 — 그 폴더는 **기본 플러그인 33개를 시험해 보는 문서 묶음**이고 README
  표 = `resources/plugins` 목록을 시험이 강제한다. 템플릿 API 예제 플러그인을 넣으려면 새 기본 플러그인(42-plugins 표·개수·검수 시험)이
  필요해 제품 기능을 늘리는 일이 된다. 대신 43 의 설명서 예제 + 실행 시험으로 했다.

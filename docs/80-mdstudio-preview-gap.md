# 80. MDStudio 미리보기 — 원본(LumiMD) 대비 격차와 따라잡는 방법 (2026-11-08)

> 검토 보고서. 코드는 바꾸지 않았다. 표의 **[소스]** 는 소스로 확인한 것, **[추정]** 은 추정, **[미측정]** 은 재지 않은 것이다.
> 화면 비교(두 앱을 나란히 띄워 보기)는 하지 않았다.

## 0. 요약

- 원본의 '미리보기'는 **둘**이다. ① 미리보기 창 = WebView2 + markdown-it 렌더 전용 번들 `sc-mdview`(`E:\SmartWorks\Component\web\mdview`, 2026-09-11 TipTap 편집기에서 바꿈) ② 메뉴 이름이 정확히 「실시간 미리보기」인 것 = **소스 편집기 안** 표기 감추기·꾸밈·위젯(`LumiMD.LivePreview.pas` 4,375줄 + `LiveScan` 1,950 + `LiveTable` 728 + `LiveSvg` 333).
- MDStudio 는 ①을 포크 `TextView`(markdown-rs 1.0.0 mdast + 확장 플러그인)로 이식했고, ②는 8단계까지 만들었다가 **2026-11-06 사용자 결정으로 지웠다가 2026-11-08 되살렸다**(편집기만 보기에서만 그림, PORTING.md LivePreview 줄)(지운 까닭: "미리보기 렌더러와 모양이 달라 의미가 적다". 관련 파일 — `live_preview.rs`·`live_blocks.rs`·`live_window.rs`·`live_boxes.rs`·`livemark.rs`·`liveblock.rs`. PORTING.md LivePreview 줄). `blockdiff.rs` 삭제는 기록 비교 쪽 정리로 미리보기와 무관.
- 따라서 지금 체감하는 부족은 대부분 **①의 문법 확장·표시 품질** 쪽이다. 수식(RaTeX)·mermaid(merman)·DOT(layout-rs)·알림·각주·앞맺음·끌어오기·위키링크·코드 복사·찾기·자리 맞추기는 이미 있다. **빠진 것은 markdown-it 플러그인 열 개 남짓이 주던 문법**(형광펜·첨자·정의 목록·`:::` 상자·속성 `{…}`·이모지·약어·옵시디언 주석/태그)과 **표시 사용자 지정·이미지로 복사·괘선 표** 같은 마감이다.
- **발견(결함)** [소스]: markdown-rs `ParseOptions::gfm()` 은 `gfm_strikethrough_single_tilde: true` 가 기본이라 `H~2~O` 가 **취소선**으로 그려진다(원본은 아래첨자, GFM·markdown-it 은 `~~`만 취소선). 포크 `markdown_ext.rs` `parse_options` 가 이 값을 끄지 않는다. 원본 배포 문서 「보기/확장 문법 모음.md」가 바로 이 예를 쓴다.
- **권장**: 파서를 갈지 않고(안 A) 지금 플러그인 구조를 넓힌다. 문법 확장은 툴킷 독립 모듈(`md_studio_preview::syntax_ext` 제안)에 모으고, 원본 골든(`sc-mdview` `npm run golden` 14문서)과 구조 비교 시험으로 맞춘다. P0(약 8~10일 [추정]) = 단일 물결 결함 + 인라인 확장 4종 + 정의 목록 + `:::` 상자 + 속성 + 주석/태그 + 비교 시험.

## 1. 원본 조사 [소스]

### 1.1 미리보기 창 — `TSCMarkdownViewer` + `sc-mdview`

- 위치: `E:\SmartWorks\Component\controls\src\SCMarkdownViewer.pas`, 웹 번들 `E:\SmartWorks\Component\web\mdview\src`(TS 약 1만 줄, `style.css` 1,674줄). 설계: `LumiMarkdownEditor\design\2026-09-11-마크다운 뷰어로 교체.md`.
- 파이프라인(`render.ts`): 앞맺음 떼기 → markdown-it → `sanitizeHtml`(허용 목록) → `innerHTML` → 알림·수식(KaTeX)·빈 머리글 행 빼기 → 목차 수집 → 비동기 그림(mermaid·Graphviz(viz.js)·괘선 표 PNG), 그림은 원문 열쇠 LRU 64개 캐시. 타자마다 문서 전체를 다시 그린다(증분 DOM 갱신 없음).
- markdown-it 설정(`md.ts`): `html: true`(정화 필수)·`linkify: true`·`breaks: false`·`typographer: false`, `data:image/svg+xml` 허용.
- 플러그인(`plugins.ts`, 등록 순서가 의미): deflist · footnote · container(`note tip warning caution details columns`) · 수식 규칙(`$`,`$$`, sub/sup 보다 먼저) · sub · sup · ins(`++`) · mark(`==`) · abbr · emoji(full) · task-lists(**누를 수 없게** `enabled:false`) · attrs(`id class width height`만) · anchor(제목 id) · 위키링크 · 옵시디언(임베드 `![[…]]`·태그 `#태그`·블록 참조 `^id`·주석 `%%…%%`, 오디오 확장자는 `<audio>`) · `data-line`/`data-line-end`(블록마다 원문 줄).
  - `markdown-it-multimd-table` 은 **일부러 뺐다**(`\|` 이스케이프 깨짐·나란한 표 합쳐짐).
- 후처리·장식: GitHub 알림 5종(`alerts.ts`), 코드 강조 lowlight common 37개 + delphi·powershell(`highlight.ts`), 괘선 표 `boxtable`(글자 그대로, 줄 높이 1)·`boxtable-image`(PNG)·`boxtree`·언어 없이 첫 줄이 괘선이면 자동(`boxtable.ts`), 유튜브 썸네일 링크 → 검은 16:9 카드 + 재생(누를 때만 nocookie iframe, 썸네일도 안 받음)(`youtube.ts`), 끌어오기 본문은 호스트가 실어 보냄(깊이 4, 순환 차단)(`embeds.ts`).
- 블록 단추(`blockActions.ts`): 코드 「복사」, 표 「이미지로 복사」(foreignObject 로 보이는 그대로 PNG), 다이어그램 「그림으로 복사」, 순서도 「편집」(기본 꺼짐).
- 호스트 ↔ 페이지(`protocol.ts`): `render`·`setAssetsBase`·`setTypography`(본문 글꼴·크기·**단 너비 mm**·코드 색 6·**표기 색**(h1~h6·굵게·기울임·취소선·링크·인용·코드 바탕 — 소스 편집기와 같은 색))·`find`/`findClear`·`scrollToLine`(블록 안 보간)·`scrollToPlace`(제목 글자·수준·순번 → 비율 대체)·`setOutline`(페이지 안 목차)·`exportHtml`(file/naver/doc)·`print`·`copySelection`·`selectAll`·`setBlockReport`(나란히 보기 블록 연결 띠). 페이지 → 호스트: `rendered`(목차)·`viewPlace`·`findResult`·`contextMenu`·`copyText`·`copyImage`·`openLink`·`linkHover`·`notice`·`dropFiles`·`imageFailed`·`editBlock`·`blockPositions`.
- 보안: CSP `connect-src 'none'`, 이미지는 앱 자산 호스트·`data:`만(원격 그림 안 보임 — MDStudio 와 같은 규칙), 정화 허용 태그 52개(`details/summary`·`dl`·`sub/sup`·`mark`·`kbd`·`audio` 등).
- 문맥 메뉴(`MainForm.BuildViewerPopup`): 복사·모두 선택 | 찾기·다음·이전 | 확대·축소·원래대로 | 인쇄 | 공유 복사.
- 자리 맞추기(`LumiMD.PreviewSync.pas`): 나란히에서 편집기 맨 윗줄을 지켜 미리보기를 굴림(한 방향), 화면을 바꿀 때 제목 글자로 자리 넘기기.
- 골든: `npm run golden` 이 샘플 문서(`mdview\samples\문법 견본.md` + `LumiMarkdownEditor\data\docs` 13개)를 markdown-it 단계 HTML 로 `golden\` 에 떨군다(정화·DOM 후처리 전).

### 1.2 「실시간 미리보기」 — 소스 편집기 안 (`LumiMD.LivePreview.pas`)

- 보기 ▸ 편집기 표시 ▸ 실시간 미리보기. 판정은 순수 함수 `LiveScan`(CommonMark 구분자 규칙, `test\specs\livescan.json`), 그리기는 TextEditor 코어(감추기·구간 스타일·줄 덧그림·줄 아래 뷰 존).
- 표기 갈래: 굵게·기울임·취소선·코드·링크·위키링크·자동 링크·태그·이스케이프·제목·글머리·할 일·인용·수평선·형광펜·그림·울타리·각주(참조·정의·인라인)·수식.
- 위젯: 그림(줄 아래 뷰 존, 워커 디코드, 원격은 자리표시), 표(열 폭 맞춤·칸 접기·단추: 맞추기·TSV 복사·이미지로 복사·편집), 코드 블록 단추(복사·교체), 알림 5종(웹 미리보기와 같은 이름), mermaid(`SCMermaid`, 브라우저 없이)·수식(`SCRaTeX`, KaTeX 과 같은 모양).
- MDStudio 는 이것을 1~8단계로 다 옮겼다가(커밋 `2b51afd5`~`0ef731e7`) 2026-11-06 지웠다가 2026-11-08 되살렸다(편집기만 보기에서만). 포크 층(`conceal`·`blocks`·`row_heights`·`inline_box_click`·`viewport_watch`)은 남아 있다.

## 2. 현재 MDStudio [소스]

- `apps/md-studio/src/preview.rs`(1,387줄): 포크 `TextView` 읽기 전용, 250 ms 쉼 뒤 다시 그림, 큰 문서(256 KiB↑)는 편집기 맨 윗줄 둘레 구간만(`view_window`), 블록 높이 재기 예산 8 ms, 편집기 → 미리보기 자리 맞추기(블록 + 블록 안 비율) **와 미리보기 → 편집기**, 두 번 누르기 원문 이동, 찾기(칠하기·다음/이전), 링크(http(s)·`#앵커`·`.md`·위키링크), 로컬 그림만(문서 폴더 밖 `..` 금지, SVG 외부 참조 제거), 본문 최대 폭 `[preview] max_width`(px), 문서 확대 비율 연동.
- `src/preview_ext.rs`: 블록·문장 속 수식(RaTeX 그림), mermaid(merman 0.9.3)·DOT(layout-rs 0.1.3 — 원본 viz.js 대신), 알림 5종, 각주 참조 위첨자·정의, 앞맺음 이름표, `content` 울타리, 코드 복사 단추, 할 일 상자 **누르면 원문 토글**(원본은 누를 수 없음).
- `src/preview_more.rs`: 앞맺음 속성 표, 끌어오기 `![[…]]`(캐시 읽기), 표 아래 도구(열 정렬·TSV 복사·표 편집 창).
- 모듈 `modules/preview`: `blocks`(블록 지도)·`callout`·`embed`·`footnote`·`segment`(안전한 자를 자리)·`view_window`·`safe`(markdown-rs panic 가두기)·`livesvg`·`livetable`·`srccolor`·`task`.
- 포크 `forks/gpui-component/crates/base/src/text`: markdown-rs `ParseOptions::gfm()` + frontmatter + `math_text`/`math_flow`, `MarkdownPlugin`(블록·인라인, 인라인은 `InlineElement` 로 기준선 지정 가능), HTML 은 html5ever 부분집합(`format/html.rs`: a b blockquote br code del em h1~h6 i img(width/height) li mark ol p pre s strong table u ul — **sup/sub/kbd/details 접기/dl 없음**).
- 문맥 메뉴 `md_preview`(원본 `BuildViewerPopup` 차례, `ui_tests/delphi_parity.rs` 시험), 인쇄·PDF·HTML 내보내기는 `modules/export`(자체 길).
- 렌더 부품: `modules/render`(ratex 0.1.15 MIT · merman 0.9.3 MIT/Apache · layout-rs 0.1.3 MIT · resvg 0.46). 저장소에 `pulldown-cmark 0.13.6`(MIT)도 잠금에 있다(merman-render 의존) — `ENABLE_DEFINITION_LIST`·`SUPERSCRIPT`·`SUBSCRIPT`·`WIKILINKS`·GFM 알림 지원 [소스, 레지스트리 lib.rs].

## 3. 격차 표

중요도 = 사용자 체감(상·중·하). 공수는 1인·[추정]. "막는 것"이 비면 앱·모듈 안에서 끝난다.

| # | 기능 | 원본 | 현재 | 차이 | 중요 | 공수 | 막는 것 |
|---|---|---|---|---|---|---|---|
| 1 | 아래첨자 `~x~` | sub | **취소선으로 그림** | 틀린 렌더(결함) | 상 | 0.5 + 2와 함께 | 포크 `parse_options` 한 줄(`gfm_strikethrough_single_tilde=false`) |
| 2 | 형광펜 `==` · 위첨자 `^x^` · 아래첨자 `~x~` · 밑줄 `++` | mark·sup·sub·ins | 글자 그대로 | 없음 | 상 | 2~3 | 위/아래첨자 기준선은 `InlineElement` 로(포크 수정 없음 [추정]) |
| 3 | `:::` 상자(note·tip·warning·caution·details·columns) | 컨테이너 div, details 접기 | `:::` 글자가 문단으로 | 없음 | 상 | 2~3 | details 접기 상태는 앱 Ctx 에 둠 |
| 4 | 정의 목록 | `dl/dt/dd` | 문단 하나(`:   ` 글자 보임) | 없음 | 중 | 1~1.5 | 여러 문단 정의는 1차 제외 |
| 5 | 속성 `{#id .cls width=…}` | 제목 id·그림 크기 | `{…}` 글자 보임 | 없음 | 중 | 1.5 | 그림 크기는 포크 이미지 크기 칸 확인 필요 |
| 6 | 옵시디언 주석 `%%…%%`·태그 `#태그`·블록 참조 `^id` | 주석 숨김·태그 칩·참조 흐리게 | 그대로 보임(주석이 **노출**) | 없음 | 상(주석)·하 | 1.5 | — |
| 7 | 이모지 `:smile:` | full 단축 이름 | 글자 그대로 | 없음 | 중 | 0.5~1 | 새 크레이트(`emojis` 등, 라이선스 확인) 또는 표 직접 |
| 8 | 약어 `*[HTML]: …` | `<abbr>` 툴팁 | 정의 줄이 문단으로 보임 | 없음 | 하 | 1 | — |
| 9 | 표시 사용자 지정(본문 글꼴·크기·단 너비 mm·코드 색 6·제목/표기 색) | `setTypography` | 테마 고정, 최대 폭 px 만 | 일부 | 중 | 2 | 제목 색은 `TextViewStyle::heading` 에 색 칸 [추정: 포크 소폭] |
| 10 | 괘선 표 `boxtable`/`boxtree`/자동 판정 | 고정폭·줄 높이 1(괘선 이어짐) | 일반 코드 블록(줄 간격 틈) [추정] | 모양 | 중 | 0.5~1 | — |
| 11 | `boxtable-image` | PNG 로 굽기 | 코드 블록 | 없음 | 하 | 1 | resvg 경로 재사용 |
| 12 | 이미지로 복사(표·다이어그램·괘선 표) | 블록 단추 | 없음(표는 TSV·코드는 글 복사만) | 없음 | 중 | 다이어그램 0.5 · 표 2~3 | GPUI 요소 → 그림 API 없음 → 표는 SVG 로 다시 그려 resvg |
| 13 | 원시 HTML 범위 | 허용 52태그 | html5ever 부분집합(sup/sub/kbd/details/dl/figure 캡션 일부 없음) | 일부 | 중 | 2~4 | 포크 `format/html.rs` 수정 |
| 14 | 유튜브 카드 | 검은 16:9 + 재생 | 썸네일 막혀 빈 그림 링크 [소스: PORTING] | 모양 | 하 | 0.5 | 재생은 브라우저로(iframe 없음) |
| 15 | 링크 위 머무르기 | `linkHover` 로 주소 표시 | **구현(2026-11-09)**: 포크 `HoveredLink` 전역 + 미리보기 아래 왼쪽 표시 | 없음 | 하 | 1 | 포크 `lumi_link_hover.rs` |
| 16 | 그림 못 읽음 알림 | `imageFailed` 알림 | 확인 안 함 | ? | 하 | 0.5 | — |
| 17 | 오디오 임베드 `![[x.opus]]` | `<audio>` | 없음 | 없음 | 하 | 재생은 범위 밖, 파일 카드 0.5 | GPUI 소리 재생 없음 |
| 18 | 페이지 안 목차(`setOutline`) | 떠 있는 목차 | 앱 목차 판(F8) | 다른 자리 | 하 | — | 의도된 차이로 둠 |
| 19 | 수식·다이어그램 호환 | KaTeX·mermaid.js·viz.js | RaTeX·merman·layout-rs | 지원 범위 차 | 중 | 측정 1일 + 결함마다 | 상류 크레이트 한계 [미측정] |
| 20 | 코드 강조 언어 | lowlight 37 + 2 | tree-sitter 주입(PORTING: 언어 10종 추가) | 언어 수 차 [미측정] | 하 | 측정 0.5 | — |
| 21 | 편집기 안 「실시간 미리보기」 | 있음 | **지움(11-06 결정)** | 없음 | 결정에 달림 | 되살리기 3~5 | 결정 D1 |

MDStudio 가 원본보다 나은 것(유지): 할 일 상자 누르기, 표 정렬·편집 도구, 각주 누르면 정의로, 미리보기 → 편집기 굴림 맞추기, 큰 문서 구간 보기(원본은 매번 전체 다시 그림), 파서 panic 가두기, 웹뷰 없음(「닫히지 않는다」 계열 결함 원천 없음).

## 4. 따라잡는 방법 (웹뷰 금지 전제)

### 안 A — 지금 구조 넓히기(권장)

markdown-rs mdast + 포크 `MarkdownPlugin` 을 그대로 쓰고, 빠진 문법을 세 갈래로 채운다.

1. **인라인 확장**(2·6·7): mdast `Text` 노드를 나누는 인라인 플러그인. 코드·수식 노드 안은 mdast 가 이미 `InlineCode`/`InlineMath` 로 떼어 주므로 안전하다. 구분자 판정(앞뒤 공백·이스케이프)은 markdown-it-mark/sub/sup 규칙을 순수 함수로 옮겨 `modules/preview` 에 두고 원본 결과로 시험한다. 위/아래첨자는 작은 글자 `InlineElement` + 기준선. 단, 문자 하나 노드에 걸친 강조(`==**굵게**==`)는 mdast 가 이미 노드를 나눈 뒤라 형제 노드를 이어 보는 규칙이 필요하다 [추정 0.5일 추가].
2. **블록 확장**(3·4·8): 줄 수를 지키는 사전 변환(지금 `content` 울타리 `prepared()` 와 같은 길). `:::이름 제목` … `:::` 를 같은 줄 수의 울타리 코드(` ````lumi-box 이름 제목`, 안쪽 백틱 길이보다 길게)로 바꾸고 블록 플러그인이 기존 `preview_ext::nested()`(중첩 TextView)로 안쪽을 그린다 → 블록 지도·자리 맞추기 줄 번호가 그대로다. 정의 목록은 markdown-rs 가 「용어\n:   뜻」을 문단 하나로 묶으므로 그 문단을 알아보는 블록 플러그인으로 충분하다. 자를 자리 표(`segment`)에 `:::` 를 날 블록으로 더해야 구간 보기와 맞는다.
3. **표시·마감**(9~16): 앱 쪽 Ctx·설정 + 포크 소폭(제목 색, HTML 태그 몇, 링크 hover).

- 장점: 이미 있는 블록 지도·구간 보기·각주·safe·시험이 그대로 산다. 하나씩 넣고 바로 쓸 수 있다.
- 단점: markdown-rs 는 확장 생태계가 없어 문법을 직접 옮긴다(규칙 수는 작다 — 원본도 플러그인 열 개). 사전 변환은 원본과 판정이 갈릴 수 있어 비교 시험이 필수.
- 공수: P0~P1 합 15~20일 [추정].

### 안 B — 포크 TextView 파서를 comrak 또는 pulldown-cmark 로 교체

- comrak(BSD-2-Clause [확인 필요 — 기억, 검색에서 라이선스 미확인], 0.52~0.53): 형광펜 `==`·위/아래첨자·정의 목록·GitHub 알림·위키링크·앞맺음·수식·각주·제목 id·소스 위치를 갖췄다(docs.rs `ExtensionOptions`). pulldown-cmark 0.13(MIT, 이미 잠금에 있음): 정의 목록·위/아래첨자·위키링크·알림·제목 속성은 있으나 `==`·`:::`·이모지는 없다.
- 장점: 문법 판정을 검증된 구현에 맡김.
- 단점: 포크 `format/markdown.rs`(2,543줄) mdast 변환과 앱 플러그인 전부·`segment`·`footnote`·`safe`·내보내기·스크립트가 markdown-rs 에 묶여 있어 전면 교체다. `:::`·이모지·속성(comrak 은 일부)은 어차피 직접. 공수 20~30일 [추정], 회귀 위험 큼.
- 판단: 지금은 안 함. 안 A 의 인라인 규칙이 감당 못 할 만큼 늘면 다시 본다.

### 안 C — 자체 블록 트리 렌더러(마크다운 → 블록 → GPUI 요소)

- 원본의 HTML/CSS 표현력(겹친 상자·여러 단·표 병합)을 가장 가깝게 낼 수 있으나 TextView 의 선택·찾기·가상화·인라인 흐름(`inline_flow.rs` 2,148줄)을 다시 만들어야 한다. 40일 이상 [추정]. 하지 않는다.

### 부품 재사용

- 수식: RaTeX 그대로(MIT). 순수 Rust 대안(`pulldown-latex` → MathML 은 GPUI 가 MathML 을 못 그려 다시 래스터 필요)은 이득이 없다. 할 일은 **원본 「보기/수식.md」 전체를 RaTeX 로 돌려 실패 목록 만들기**.
- 다이어그램: merman(mermaid 순수 Rust 구현)·layout-rs 그대로. 원본 「보기/다이어그램.md」·`12-system-architecture-mermaid.md` 로 실패 목록. Graphviz 는 원본이 viz.js(진짜 Graphviz)라 layout-rs 와 모양이 다를 수 있다 [미측정].
- SVG → 그림: `modules/render/raster.rs`(resvg 0.46). 표·괘선 표 이미지 복사도 SVG 를 만들어 이 길로.
- 코드 색: 포크 tree-sitter 강조 그대로.
- 이모지 이름 표: 새 크레이트 후보(`emojis`, MIT/Apache [확인 필요]) — 아니면 gemoji 표를 자산으로.

### 편집기 안 「실시간 미리보기」(격차 21)

지운 까닭이 "모양이 미리보기와 다르다"였으므로, 되살린다면 **위젯을 미리보기와 같은 플러그인·스타일로 그리는 것**이 조건이다(같은 `TextViewStyle` 값으로 제목 배율·알림 색·표·수식 그림). 지운 코드는 HEAD 이력(`2b51afd5`~`0ef731e7`)에 있고 포크 층도 남아 있어 되살리기 + 모양 맞추기 3~5일 [추정]. 결정 D1 전에는 하지 않는다.

## 5. 단계별 로드맵

### P0 — 체감 큰 것 (8~10일 [추정])

1. 단일 물결 결함 고침(포크 `parse_options`), 기존 취소선 시험·각주 표·`segment` 같음 시험 돌리기.
2. 인라인 확장: `==`·`^ ^`·`~ ~`·`++` + 옵시디언 `%%주석%%`(숨김, 블록 주석 포함)·`#태그` 칩·`^id` 흐리게.
3. 블록 확장: `:::` 상자 6종(details 접기 포함 — `columns` 의 원본 나누기 규칙은 확인 후), 정의 목록.
4. 속성 `{#id}`(제목 앵커)·`{width= height=}`(그림).
5. **비교 시험 틀**(아래) + 원본 14문서 수식·다이어그램 실패 목록(1일).

### P1 — 마감 (5~7일 [추정])

이모지·약어, 표시 사용자 지정(본문 글꼴·크기·단 너비 mm·코드/제목/표기 색 — 소스 편집기 구문 색 `srccolor` 와 같은 값), 괘선 표 줄 높이 1·자동 판정, 다이어그램 그림으로 복사, 유튜브 카드, 그림 실패 알림, P0 비교에서 나온 수식·다이어그램 결함.

### P2 — 무거운 것 (6~10일 [추정])

표 이미지로 복사(SVG 다시 그리기), `boxtable-image`, 원시 HTML 태그 넓히기(포크), 링크 hover(포크), (결정 시) 편집기 안 실시간 미리보기 되살리기.

### 시험 방법

- **구조 골든 비교**: 원본 `sc-mdview` `npm run golden` 결과(`E:\SmartWorks\Component\web\mdview\golden\*.html`, markdown-it 단계·`data-line` 포함)를 정규화(태그 이름 + 클래스 일부 + 글자, `data-line` 은 블록 줄로)한 「블록·인라인 종류 열」과, MDStudio 쪽 같은 문서를 `TextView` 노드 트리(이미 `rendered_for_test` 가 있음)에서 뽑은 같은 꼴의 열을 견준다. 차이 목록을 기대 파일로 커밋하고 줄어드는 것만 허용(원본 표와 같은 관문 방식). 원본 HTML 은 저장소에 사본으로 넣지 말고 경로를 환경 변수로(없으면 건너뜀).
- **단위 시험**: 인라인 구분자 판정은 markdown-it-mark/sub/sup 의 자체 시험 사례를 옮겨 쓴다.
- **화면 비교**: 사람 확인용 — 같은 문서를 원본(WebView)과 MDStudio 에서 같은 폭·글꼴로 캡처해 나란히(자동 화소 비교는 엔진이 달라 의미 없음). UI 시험에서는 수식·다이어그램 실패 개수만 센다.
- **성능 회귀**: 기존 `perf_*`(무시 시험)로 5 MB 문서 다시 그리기 시간이 사전 변환 뒤에도 같은지.

## 6. 결정이 필요한 것

| # | 질문 | 선택지 | 권장 |
|---|---|---|---|
| D1 | "실시간 미리보기"가 가리키는 것 | (a) 미리보기 창 품질 (b) 편집기 안 모드 되살리기 (c) 둘 다 | **(a) 먼저**, (b)는 P0 끝난 뒤 미리보기와 같은 스타일로만 |
| D2 | 접근 방식 | 안 A / B / C | **안 A** |
| D3 | 할 일 상자 누르기 | 원본처럼 막기 / 지금처럼 원문 토글 | 지금 유지(원본보다 나음, 원문만 바꿈) |
| D4 | `:::` 상자 이름 | 원본 6개만 / Pandoc 임의 이름도 | 원본 6개 + 모르는 이름은 테두리 상자 |
| D5 | 이모지 자료 | 새 크레이트 / 자산 표 | 크레이트(라이선스 MIT/Apache 확인 뒤) |
| D6 | 표시 사용자 지정 범위 | 원본 전부(단 너비 mm 포함) / 글꼴·색만 | 원본 전부(설정 칸은 이미 소스 편집기 쪽에 있음) |
| D7 | 표 이미지로 복사 | P2 에서 SVG 다시 그리기 / 하지 않음 | P2 |
| D8 | 원본 골든 HTML 을 시험 자료로 저장소에 넣기 | 넣음 / 경로만 | 경로만(원본 저장소가 따로 있음) |

## 7. P0 구현 상태 (2026-11-08, 권장안 안 A·결정 D1~D8 권장대로)

### 7.1 무엇을 했나

| # | 항목 | 어디 | 비고 |
|---|---|---|---|
| 1 | 단일 물결 결함 | 포크 `markdown_ext.rs` `parse_options`(+ 앱 `md_studio_preview::parse_options` 같게) | `gfm_strikethrough_single_tilde = false`. 시험 `lumi_mdast_transform::tests::single_tilde_is_not_strikethrough` 는 고치기 전 실패(`H2O and gone`)를 확인했다 |
| 2 | 인라인 확장 | 툴킷 독립 `modules/preview/src/syntax_ext.rs` + 포크 새 고리 `MarkdownExtensions::mdast_transform`(`lumi_mdast_transform.rs`) | `==`·`++` → `<mark>`/`<u>` 짝 HTML 노드(포크의 기존 형제 꼬리표 짝짓기가 그린다, 형제 노드를 넘는 `==**굵게**==` 도), `~x~`·`^x^`·`#태그`·`^id` → 이름 붙은 `MdxJsxTextElement` → 앱 `preview_syntax::InlineExt`(작은 글자 + 기준선·칩·흐리게), `%%주석%%`(형제를 넘어서도) 지움. 구분자 판정은 markdown-it-mark/ins(구분자 더미·좌우 flanking)·sub/sup(공백 없음, `~~` 는 취소선 몫)·`obsidian.ts`(태그 앞 글자·숫자만 태그 아님·블록 참조는 문단 끝만) 규칙. 이스케이프·문자 참조는 원문과 글 값을 맞춰(`text_map`) 구분자에서 뺀다 |
| 3 | `:::` 상자·여러 줄 주석·정의 목록 | `syntax_ext::prepare_blocks`(앱 `preview::prepared` 가 부름) + 앱 `preview_syntax::{BoxBlock, DefList}` | 상자는 줄 수를 지키는 사전 변환으로 `~~~~lumi-box 이름 제목` 울타리(안쪽 울타리·자식 상자보다 길게, 쌓기로 짝 — 원본 markdown-it-container 는 같은 쌍점 수 중첩을 잘못 닫는다), 중첩 TextView(`nested_at`)로 본문. note·tip·warning·caution = 알림 블록과 같은 색·막대, details = 머리 누르면 접기/펴기(처음 접힘, 상태는 `Ctx`), columns = 자식 상자(또는 빈 줄로 나뉜 덩어리)마다 한 열, 모르는 이름 = 테두리 상자(D4). `%%` 한 줄로 감싼 주석은 같은 바이트 수의 공백으로. 정의 목록은 markdown-rs 가 묶은 문단(`용어\n:   뜻`)을 블록 플러그인이 알아본다(빈 줄 뒤 뜻풀이만 오는 문단도 dd 로) |
| 4 | 속성 | `syntax_ext` + 앱 `preview::scroll_to_anchor` | 제목·문단 끝 `{#id .cls k=v}` 은 떼고, `[가기](#id)` 는 `heading_id_line` 으로 그 제목 줄로 간다. 그림 바로 뒤 `{width= height=}` 은 `<img>` HTML 노드로(포크 html 경로가 크기를 안다). 낱말만 있는 `{아님}` 은 속성이 아니다 |
| 5 | 비교 시험 | `modules/preview/tests/golden.rs` + `tests/golden_expected.txt`, `modules/render/tests/original_docs.rs` | 아래 7.2·7.3 |
| — | 원문 자리 | 앱 `Preview::doc_offset` | 다듬은 글(상자 울타리·`content` 울타리)은 줄 수만 같고 바이트 자리가 달라, 할 일 상자 누르기·두 번 누르기·표 도구가 원문 자리를 잘못 짚을 수 있었다 → `syntax_ext::map_offset`(같은 줄·같은 칸)로 옮긴다. 상자 안 할 일 상자는 본문 시작 자리를 더해 넘긴다(`extensions_at(ctx, base)`) |
| — | 형광펜 글자색 | 포크 `lumi_mark_contrast.rs` + `node.rs` 한 줄 | 바탕 밝기로 글자색을 고른다(어두운 테마에서 노란 바탕 위 밝은 글자가 되던 것 — 원본 `.md-view mark` 와 같은 뜻) |

문구: `prv-box-details`(ko 자세히 / en Details). 도움말 「마크다운 문법 요약」 끝에 「확장 문법」 절(ko/en). 글꼴 정책 예외 1줄(`preview_syntax.rs` 첨자·태그·블록 참조 = 본문 크기 × 원본 CSS 비율).

### 7.2 원본 골든 구조 비교

`cargo test -p md-studio-preview --test golden`(원본 `golden\*.html` 14개 — 경로만, 없으면 건너뜀). 맨 위 블록 종류와 그 안 인라인 표기 수(mark·sub·sup·ins·tag·blockid·strong·em·code·del·math)를 원본 `data-line` 줄로 맞대어 본다. `LUMI_GOLDEN_RAW=1` 은 P0 앞 상태(확장 없음·단일 물결 취소선)로 잰다.

| | 차이 |
|---|---|
| P0 앞 | **20건**(문서 3개: 문법 견본 11·확장 문법 모음 7·알림 상자와 인용 2) |
| P0 뒤 | **1건**(기대 파일 `golden_expected.txt`) |

P0 앞 20건(블록 단위 차이 줄): 형광펜 3·아래첨자 2(+ 같은 자리를 취소선으로 잘못 그림 2)·위첨자 3·밑줄 1·태그 1(문단 안 3개)·블록 참조 1·정의 목록 2·`:::` 상자 3·여러 줄 주석(문단이 둘로) 1·약어 1. 남은 1건 = **약어 `*[HTML]: …`**(문법 견본 줄 30 — 원본은 정의 줄을 삼키고 `<abbr>` 로, MDStudio 는 문단으로 보인다) → **P1 에서 0건**(8절).

구조 비교가 보지 않는 것(사람 확인): 이모지 `:smile:`(P1 — 글자 그대로), 원시 HTML 블록(정화 차이), 그림·코드 강조 모양.

### 7.3 「보기/확장 문법 모음.md」 실패 목록

| 문법 | 원본 | MDStudio(P0 뒤) |
|---|---|---|
| 앞맺음 | 떼어 냄 | 이름표 목록(의도된 차이) |
| 알림 `> [!WARNING]`·`> [!IMPORTANT]` | 상자 | 같음 |
| 형광펜 `==…==` ×3 | `<mark>` | 같음 |
| 아래첨자 `H~2~O`·`CO~2~` | `<sub>` | 같음(전에는 취소선) |
| 위첨자 `9m^2^`·`27m^3^`·`내용^1^` | `<sup>` | 같음 |
| 각주 3 | 위첨자 번호·모음 | 같음(기존) |
| 정의 목록 3쌍 | 한 `<dl>` | 쌍마다 정의 목록 블록(빈 줄로 나뉜 쌍은 따로 — 모양은 같다) |
| 위키 링크 2 | 링크 | 같음(기존) |
| 표 | 표 | 같음 |

실패 0건. 수식·다이어그램(`cargo test -p md-studio-render --release --test original_docs -- --ignored --nocapture`, 원본 배포 문서 + 견본): **54개 중 실패 1개** — `보기\다이어그램.md` 줄 100 ```` ```graphviz ```` 의 한글 노드 이름(`시작 -> 열기`)을 layout-rs 0.1.3 이 `Unknown token` 으로 거절(따옴표 없는 비 ASCII 이름). P1: 그리기 전에 비 ASCII 이름을 따옴표로 감싸기 → **P1 에서 실패 0개**(8절).

### 7.4 성능 [측정, 릴리스]

`cargo test -p md-studio-preview --release --test perf_view -- --ignored --nocapture syntax_ext`: 다듬기·다시 쓰기는 한 번 훑기(O(n)).

| 문서 | 다듬기 | 파싱 | 다시 쓰기 | (다듬기+다시 쓰기)/파싱 |
|---|---|---|---|---|
| 합성 1 MiB(굵게·코드·링크) | 0.5 ms | 367 ms | 3.5 ms | 1.1% |
| 합성 5 MiB | 2.6 ms | 3,989 ms | 27.6 ms | 0.8% |
| 확장 문법이 줄마다 7개인 5 MiB | 8.3 ms | 4,530 ms | 329 ms | 7.4% |

확장 문법 글자(`= + ~ ^ # % {`)가 없는 문단은 손대지 않고 넘긴다. 미리보기는 큰 문서를 구간으로 파싱하므로(`view_window`) 실제 한 번 비용은 구간 크기에 비례한다. 앱 `perf_*` UI 측정 시험은 돌리지 않았다.

### 7.5 남은 것

- **P1**: 이모지·약어, graphviz 한글 이름 따옴표, 표시 사용자 지정, 괘선 표 줄 높이·자동 판정, 다이어그램 그림으로 복사, 유튜브 카드, 그림 실패 알림, 정의 목록 여러 문단 뜻풀이·빈 줄 너머 한 목록, 다른 인라인 속성(`**x**{.cls}` 은 떼기만 — 클래스 효과 없음).
- **P2**: 표 이미지로 복사, `boxtable-image`, 원시 HTML 태그 넓히기(`<sup>`·`<sub>`·`<details>`·`<dl>` — 지금은 마크다운 문법만), 링크 hover, (결정 시) 편집기 안 실시간 미리보기.
- 알려진 한계: `~**x**~` 처럼 첨자 안에 다른 표기가 있으면 첨자가 아니다(원본은 글자 그대로 첨자), 인용 안 정의 목록은 문단으로, 상자 여는 줄은 들여쓰기 3칸까지(인용 `>` 안 상자 없음), 알림·각주 본문 안 할 일 상자는 예전처럼 원문 자리를 못 짚는다(상자·정의 목록만 고침), HTML·PDF 내보내기(`modules/export`)는 확장 문법을 아직 모른다.
- **화면 미확인**: 모든 새 모양(첨자 기준선·태그 칩·블록 참조 흐림·상자 색·details 접기 누르기·columns 열·정의 목록 들여쓰기·형광펜 어두운 테마 글자색). UI 시험은 그린 글(`rendered_text`)과 할 일 상자 자리 옮기기만 본다.

## 8. P1 구현 상태 (2026-11-08)

### 8.1 무엇을 했나

| # | 항목 | 어디 | 원본 규칙 · 비고 |
|---|---|---|---|
| 1 | 이모지 `:smile:` | 새 `modules/preview/src/emoji.rs` + `syntax_ext` 다시 쓰기 | `markdown-it-emoji` 3.1.0 `full`: 이름 표는 원본이 쓰던 `lib/data/full.mjs` 1,903개를 자료로 옮김(`modules/preview/data/emoji.tsv`, MIT — 고지 `data/LICENSE-markdown-it-emoji`·라이선스 화면 「앱 구성 요소」). **새 크레이트 없음**(gemoji 계열 크레이트는 이름 몇 개가 달라 원본과 어긋난다). 감정 기호 단축(`:)`·`<3`·`:D` … `shortcuts.mjs` 25종)도 원본처럼 켬 — 앞뒤가 공백·문장 부호일 때만(`http://` 의 `:/`·`예:)` 는 아님), 가장 왼쪽·가장 긴 것. 코드·수식·이스케이프(`\:smile:`)·자동 링크 글자 안은 안 바꾼다. 이모지 노드는 글 노드(값 = 이모지, 위치 = 원문 `:이름:`) |
| 2 | 약어 `*[HTML]: …` | 새 `modules/preview/src/abbr.rs`, `syntax_ext::{prepare_blocks, transform_with, ABBR, abbr_title}`, 앱 `preview_syntax::InlineExt`·`preview_ext::Ctx::set_abbrs_from` | `markdown-it-abbr`: 정의 줄(들여쓰기 3칸까지, 이름 안 `[` 안 됨·`\` 이스케이프, 풀이 필수, 같은 이름은 처음 것)은 **다듬기에서 같은 바이트 수 공백**으로(문단을 끊는다 — 원본 `alt: paragraph`), 쓰인 자리는 앞뒤가 글 끝·공백·문장 부호일 때만(`HTML은`·`XHTML` 은 아님 — 원본과 같다), 긴 이름 먼저. 정의는 **문서 전체 원문**에서 모아(`Preview::show`, 큰 문서 구간 보기·`:::` 상자 본문에도 걸림) 파서 판(`parser_revision`)에 정의 해시를 섞는다 — 풀이만 같은 길이로 고치면 다듬은 글이 같아도 다시 파싱된다. 그림: 점선 밑줄(`border_dashed`) + 머무르면 풀이 툴팁(원본 `abbr[title]`, 도움 커서는 GPUI 에 없음) |
| 3 | Graphviz 한글 노드 이름 | `modules/render/src/dot.rs` `quote_non_ascii_ids` | 원인: layout-rs 0.1.3 낱말 읽기(`lexer.rs` `read_identifier`)가 ASCII 글자·숫자·`_` 만 받아 `시작 -> 열기` 를 `Unknown token` 으로 거절. 진짜 Graphviz(원본 viz.js)는 0x80 이상 바이트를 이름 글자로 받으므로, 그리기 전에 ASCII 밖 글자가 든 따옴표 없는 이름만 `"…"` 로 감싼다(문자열·HTML 이름 `<…>`·`//`·`/* */`·줄 맨 앞 `#` 주석 안은 그대로, 따옴표 이름과 뜻이 같아 모양 불변) |
| 4 | 괘선 표 | 포크 새 `base/src/text/lumi_box_text.rs` + `node.rs` 한 줄 | 원본 `boxtable.ts`: 표로 바꾸지 **않고**(원본도 글자 그대로) 코드 블록의 **줄 높이를 1** 로 — 언어 `boxtable`·`boxtree`, 또는 언어 없이 첫 줄이 괘선·`+ - |`·공백뿐이고 `┌ ╔ ─ ═` 를 품은 블록. 글꼴은 테마 고정폭(번들 D2Coding). `boxtable-image`(그림으로 굽기)는 P2 그대로 |
| 5 | 표시 사용자 지정 | 포크 새 `component/src/text/lumi_text_colors.rs` + `compat.rs` 몇 줄, 앱 `source_colors::for_preview`·`preview.rs` | 원본 `ApplyViewerSyntaxColors`(사용자 지시 2026-10-05 「소스에디터와 미리보기의 색을 맞춰야 한다」): 설정 「구문 색」의 **제목 1~6·링크 글자색, 코드 블록·인라인 코드 바탕**(편집기와 같은 0.55 짙기)을 미리보기에도. 「구문 강조」를 끄면 원본처럼 미리보기도 테마 색. 원본에 미리보기 전용 칸은 「본문 폭(mm)」·「문서 위 속성」뿐이고 둘 다 이미 있다(`[preview] max_width`(px)·`show_properties`) — **새 설정 칸은 만들지 않았다**. 컴포넌트 `TextViewStyle` 은 호환 시험(`theme_compat.rs`)이 구조체 모양을 묶어 칸을 못 더해 `TextView::lumi_text_colors` 로 따로 얹는다 |

### 8.2 시험

- `md-studio-preview` 단위: `emoji::tests` 3·`abbr::tests` 3·`syntax_ext::tests::{emoji_shortcodes, abbreviations}`(코드·이스케이프·자동 링크·링크 글·표기 안·제목, 정의 줄 공백·줄 수·바이트 수 같음, 울타리 안 정의 무시) — lib 61 통과.
- 골든(`tests/golden.rs`): 인라인 표기에 `abbr` 를 더해 셈(원본 `<abbr>` ↔ `lumi-abbr`), 정의는 문서 원문에서 → **차이 1 → 0건**(기대 파일 비움).
- `md-studio-render`: `dot::tests` 2(따옴표 감싸기 규칙, 한글 이름 그림). 원본 문서 수식·다이어그램(`--release --test original_docs -- --ignored`): **54개 중 실패 1 → 0**.
- 포크: `lumi_box_text::tests` 1(`gpui-base --lib lumi_` 13 통과), `lumi_text_colors::tests` 1(컴포넌트 라이브러리 단위 시험은 원래 컴파일 안 됨 — `examples/fixtures/test.md` 없음, 돌리지 못함), `--test integration theme_compat` 2 통과.
- 앱: `ui_tests::preview_syntax::emoji_and_abbreviations_render_in_the_preview`(그린 글에 😄, 코드 안 `:smile:` 그대로, 정의 줄 숨김, 같은 길이로 풀이만 고치면 다듬은 글은 같고 정의 해시가 바뀜), `source_colors::tests::preview_colors_follow_source_prefs`.

### 8.3 성능 [측정, 릴리스] (`perf_view syntax_ext`)

| 문서 | 다듬기 | 파싱 | 다시 쓰기 | (다듬기+다시 쓰기)/파싱 |
|---|---|---|---|---|
| 합성 1 MiB(P0 표와 같은 글) | 0.5 ms | 400 ms | 4.1 ms (P0 3.5) | 1.1% |
| 합성 5 MiB | 2.6 ms | 4,211 ms | 22.6 ms (P0 27.6) | 0.6% |
| 확장 문법 5 MiB | 5.0 ms | 4,193 ms | 222 ms | 5.4% |
| 새 P1 5 MiB(줄마다 약어 3·이모지 2·`12:30`·`:코드:`) | 6.0 ms(정의 모으기 포함) | 3,488 ms | 240 ms | 7.0% |

이모지 빨리 묻기(`:`·`<`·`;`·`)` 가 없으면 건너뜀, 단축 후보 첫 글자 거르기) 전에는 합성 1 MiB 가 9.5 ms 였다. `Preview::show` 의 약어 정의 모으기는 `*[` 가 없으면 훑지 않는다.

### 8.4 못 한 것·남은 것

- **글꼴**: 원본은 미리보기 본문 글꼴·크기를 **소스 편집기 글꼴**로 맞췄다(사용자 지시 2026-10-12 — 까닭은 「실시간 미리보기와 웹 미리보기가 같은 글자」). 실시간 미리보기는 11-06 에 지웠다가 11-08 에 되살렸으므로 그 까닭이 다시 생겼고(편집기만 보기에서만), 따르면 고정폭 편집기 글꼴이 본문이 된다 → **결정(D9, 2026-11-09 사용자): (a) 원본처럼 편집기 글꼴·크기를 따른다 — 적용함**(`preview.rs` 바깥 div 에 `mono_font_family`·`mono_font_size`, 확대·축소는 편집기 크기에 이미 들어 있음; 시험 `ui_tests::preview_font`, 글꼴 종류는 시험 플랫폼이 가짜 글꼴이라 화면 확인 몫).
- **단 너비 단위**: 원본 「본문 폭」은 mm(0~400, 5 단위, 170 = A4 줄 길이), MDStudio 는 px(0~4000). 단위를 바꾸면 기존 설정 값 뜻이 바뀐다 → **결정(D10, 2026-11-09 사용자): px 유지 — 코드 변경 없음**.
- **인용·취소선·굵게·기울임 글자색**: 소스 색 설정에는 있으나 포크 미리보기 스타일에 칸이 없다(인라인 꾸밈에 색을 더하려면 포크 `inline`·`node.rs` 강조 경로 수정 필요, 1일 [추정]). 원본은 보냈다.
- **코드 블록 안 언어별 색 6**(원본 `syntax`): 원본도 소스 쪽 「코드 요소 색」에서 왔는데 MDStudio 는 그 설정이 없다(코드 강조는 테마) — 해당 없음.
- 괘선 표: 모호폭 원문자(`①`)를 한 칸으로 눌러 넣기(원본 `fitAmbiguousWide` `scaleX`) 없음 — GPUI 글자에 가로 비율 변환이 없다. `boxtable-image` 는 P2.
- 약어: 목록·인용 안 정의 줄(`> *[A]: …`)은 정의로 보지 않는다(맨 위 줄만), ASCII 밖 경계 판정은 「글자·숫자가 아니면 문장 부호」 근사(유니코드 기호 S 도 경계로 침).
- 이모지·약어는 HTML·PDF 내보내기(`modules/export`)에 아직 없다(P0 확장 문법과 같은 상태).
- P1 목록의 다이어그램 그림으로 복사·유튜브 카드·그림 실패 알림·정의 목록 여러 문단은 이번 범위(1~5) 밖.
- **화면 미확인**: 이모지 글꼴(색 이모지), 약어 점선 밑줄·툴팁, 괘선 표 줄 높이 1 에서 세로줄이 실제로 이어지는지(D2Coding 글리프 높이 1.16em 이라 이어져야 함 [추정]), 사용자 제목·링크·코드 바탕 색.

## 9. 표 — 원본 대비 격차와 구현 (2026-11-08)

원본 = sc-mdview(`style.css` `.md-view table`·`.md-table-wrap`·`@media print`, `render.ts` `dropEmptyTableHeads`, `blockActions.ts` 표 단추, `dataLine.ts`, `exportHtml.ts`, `plugins.ts`). 원본 미리보기에 표 편집·정렬·열 끌기는 **없다**(TipTap 시절 `editableTable.ts`·`.md-table-raw` 규칙은 뷰어로 바꾼 뒤 죽은 CSS — 2026-09-11). 표 위젯(맞추기·TSV·이미지·편집)은 소스 편집기 안 `LumiMD.LiveTable` 몫이었다(MDStudio 는 지움, 그 단추를 미리보기 표 위로 옮겨 둠).

### 9.1 격차 표

| # | 항목 | 원본 | 전 MDStudio | 지금 |
|---|---|---|---|---|
| 1 | 표 폭 | 내용 폭(`width` 없음 — 창 폭으로 늘이면 머리글이 접혀 일부러 뺌) | 칸을 가득 채우고 남는 폭을 열에 나눔 | **같음**(`TableLook.content_width`) |
| 2 | 넓은 표 | `.md-table-wrap { overflow-x: auto }` 가로 굴림, 열은 가장 긴 낱말(min-content)까지 줄어듦 | 기본: 열을 4rem 까지 깎고 **오른쪽을 잘라 냄**(닿을 수 없음) / 설정 「가로로 굴리기」면 160~480px 바닥 | **같음**: 늘 가로 굴림 + 낱말 바닥 폭(`word_floor`). 설정 칸은 「표 열 최소 폭 유지(160px)」로 뜻을 바꿈 |
| 3 | 머리글 | `th`: 글자색 6% 음영·굵기 600·`white-space: nowrap` | 코드 바탕(강조색) 음영·보통 굵기·접힘 | **같음**(앱 `table_head` + `head_nowrap`) |
| 4 | 칸 여백 | 4px 8px, `vertical-align: top` | 7px 12px, 위 | **같음**(앱 `table_cell`) |
| 5 | 테두리 | 칸마다 1px `--md-border`, `border-collapse` | 틀 1px + 행·열 선(테마 border) | 같음(그대로) |
| 6 | 표 바탕 | 투명(문서 바탕) | 테마 surface | **같음**(투명) |
| 7 | 줄무늬(zebra) | 없음 | 없음 | 같음 |
| 8 | 열 정렬 `:--:` | `style="text-align"`(머리글 포함) | 같음 | 같음 |
| 9 | 칸 안 꾸밈·`\|`·`<br>`·수식·그림 | markdown-it(html: true) | 같음 | 같음(UI 시험 추가) |
| 10 | 빈 머리글 행 | `dropEmptyTableHeads`로 뺌(그림·수식 칸은 빈 칸 아님) | 빈 음영 띠 | **같음**(`drop_empty_head`, 머리글만 있는 표는 그대로) |
| 11 | 병합 칸·캡션 | 없음(`multimd-table` 일부러 뺌) | 없음 | 같음 |
| 12 | 표 단추 | 마우스가 표 위에 오면 오른쪽 위 24px 아이콘 「표를 이미지로 복사」 | 정렬·복사·편집 글자 단추(같은 날 다른 작업이 표 아래 줄 → 오른쪽 위 겹침·마우스 올릴 때만으로 바꿈) | **아이콘만 + 툴팁**: 정렬 ▾·탭 글 복사·**이미지로 복사**(새)·편집 |
| 13 | 이미지로 복사 | `foreignObject` 로 보이는 그대로 PNG(배율 ≥2, 한 변 8192) | 없음 | **있음**: 화면 글꼴로 재서 SVG → resvg PNG(`md_studio_render::table`), 지금 테마 색·머리글 음영·정렬·빈 머리글 빼기, 배율 ≥2·8192 상한. 칸 안 꾸밈은 글만 |
| 14 | 탭 글 복사 | (LiveTable) | 줄바꿈 든 칸이 행을 가름 | 엑셀식 큰따옴표로 감쌈 |
| 15 | 누르면 원문으로 | 없음(`data-line` 은 자리 맞추기용) | 두 번 누르기 원문 이동·블록 안 비율 자리 맞추기 | 그대로(원본보다 나음) |
| 16 | 테마 | 어두운/밝은 모두 글자색 파생 | 테마 토큰 | 같음(음영 = `foreground` 6%) |
| 17 | 인쇄·내보내기 | HTML `th,td{border:1px solid #c8c8c8;padding:6px 10px}` `th{background:#f2f2f2}` | `modules/export/html.rs` 같은 CSS | 같음 |

### 9.2 구현

- 포크: 새 `base/src/text/lumi_table_look.rs`(`TableLook`, `node.rs` 자식) + `node.rs`·`style.rs`·`mod.rs`·컴포넌트 `compat.rs`·`mod.rs` 몇 줄(`forks/CHANGES.md`). 바닥 폭 재료(머리글 폭·가장 긴 낱말)는 기존 열 폭 측정의 **같은 모양 잡기**에서 `x_for_index` 로 얻어 캐시에 둔다(추가 모양 잡기 없음). 선택을 주지 않으면 예전과 같다.
- 앱: `preview.rs` 표 스타일(투명 바탕·여백 4/8·머리글 음영·굵기 + `lumi_table_look`), `look_prefs.rs` `table_layout() → (굴림, 한 줄, 낱말 바닥)`(늘 굴림), 새 `preview_table.rs`(이미지로 복사·탭 글), `preview_more.rs` 도구 아이콘화, 새 `modules/render/src/table.rs`(툴킷 독립 표 → SVG/PNG, 글 폭은 부르는 쪽이 줌). 문구 `prv-table-edit_tip`·`prv-table-image*`(ko/en), 설정 문구 2줄.
- 깨지던 포크 시험 `table_actions_render_below_the_table`: 다른 작업이 단추를 표 오른쪽 위로 옮긴 변경(커밋 안 됨)과 시험이 어긋났던 것 — 새 동작에 맞춰 `table_actions_float_over_the_table_top_right` 로 고침.

### 9.3 시험·성능

- 포크 `lumi_table_look::tests` 7, `text_view::tests::table_actions_float_over_the_table_top_right`. render `table::tests` 3. 앱 단위 `preview_table::tests` 2, UI `ui_tests::preview_tables` 3(원본 모양: 내용 폭·머리글 음영·빈 머리글 빼기 / 칸 안 `\|`·`<br>`·꾸밈 / 이미지 PNG), `look_prefs` 시험 갱신.
- 측정(디버그, `perf_tables -- --ignored`, 3회): 표 200개(10행) 다시 그리기 14.6 → 13.6~14.6 ms, 표 1개 1,000행 173 → 175 ms, 표 20개(200행) 8.2 → 7.2 ms. 열기·굴리기도 차이 없음(잡음 범위). 1,000행 표는 보이는 동안 프레임마다 행 전부를 다시 배치한다(전부터) — 행 가상화는 하지 않았다.

### 9.4 못 한 것·결정 필요 (큰 표 가상화는 구현함, 이미지로 복사 칸 꾸밈은 결정 대기)

- **이미지로 복사의 칸 꾸밈**: 굵게·코드·링크 색은 글만. 보이는 그대로 굽으려면 GPUI 요소 → 그림 경로가 필요(포크 오프스크린 그리기, 3~5일 [추정]) — 지금 방식으로 둘지 결정.
- 「표 열 최소 폭 유지」 설정의 뜻을 바꿨다(예전 기본 = 칸 폭에 맞춰 자름은 없앰 — 원본에도 없음). 예전 「맞추기」 동작이 꼭 필요하면 되살릴 수 있다.
- **큰 표 행 가상화 — 구현함(2026-11-09, 사용자 결정)**: 행 200개 이상이면 보이는 행 앞뒤 한 화면만 만들고 위·아래는 같은 높이의 빈 칸(`lumi_table_window.rs`, forks/CHANGES.md). 스크롤 한 프레임 약 2.5ms(1만 행, 디버그), 첫 그리기 16ms. **남은 비용은 파싱**: markdown-rs `to_mdast` 가 표 행 수에 제곱으로 느리다(2,500행 0.31s·5,000행 1.12s·1만 행 5.07s) — 고치려면 표를 행 묶음으로 나눠 파싱한 뒤 mdast 표 하나로 합치는 전처리가 필요하다(미구현, 필요하면 별도 작업). 화면 미확인: 빠르게 굴릴 때 빈 칸이 한 프레임 보이는지, 스크롤 막대 길이가 배우면서 조금 움직이는 정도.
- 화면 미확인: 실제 앱에서 내용 폭 표·머리글 음영(밝은/어두운)·가로 굴림·아이콘 단추 겹침·이미지로 복사 붙여넣기 결과(그림판·워드).

## 참고

- 원본: `E:\SmartWorks\Component\web\mdview\README.md`·`src\{md,plugins,render,protocol,blockActions,obsidian,embeds,youtube,boxtable,sanitizeHtml}.ts`, `E:\Works\PROJECTS\LumiMarkdownEditor\src\LumiMD.{LivePreview,LiveScan,PreviewSync,MainForm}.pas`, `design\2026-09-11-마크다운 뷰어로 교체.md`, `data\docs\보기\확장 문법 모음.md`.
- MDStudio: `apps/md-studio/src/{preview,preview_ext,preview_more}.rs`, `apps/md-studio/modules/preview/src/*`, `apps/md-studio/PORTING.md`(LivePreview·LiveScan 줄), `docs/75-md-live-preview-segment.md`, 포크 `crates/base/src/text/{markdown_ext.rs,format/html.rs}`.
- comrak 확장 목록: https://docs.rs/comrak/latest/comrak/struct.ExtensionOptions.html, https://docs.rs/crate/comrak/latest

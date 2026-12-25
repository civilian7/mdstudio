# lumi-theme

SQLStudio를 비롯한 lumiStudio 앱의 테마. **JetBrains Islands 테마**(DataGrip의 새 UI) 모양을 gpui-component 위에서 낸다.
값은 intellij-community 공개 소스(Apache-2.0)에서 `tools/gen_theme.py`로 변환한다(`NOTICE`).

## 토큰 3단 (+ 에디터, 구문, 치수)

`themes/islands-{dark,light}.json`은 자체로 완결된 토큰 파일이다(부모 테마·색 이름 참조를 모두 풀어 썼다).

| 단계 | 내용 | 개수 |
|---|---|---:|
| `palette` | 이름 있는 원색: gray/blue/green/red/yellow/orange/purple 10~160 단계, 흑백, 반투명 흑백 | 124 |
| `semantic` | 면(깊이 층 `window` < `panel`), 테두리, 글자 단계, 브랜드 강조, 상태 4색(fg/bg/border/solid/solid_hover), 선택, 호버·눌림 덮개, 포커스, 아이콘 | 63 |
| `component` | 창, 도구 모음, 탭, 도구 창, 상태 표시줄, 트리, 목록, **그리드(제출 전 변경 셀 색 포함)**, 팝업, 메뉴, 툴팁, 버튼, 입력, 스크롤바, 분할선, 토글, 진행 막대, **ERD 다이어그램(`diagram.*` 10개: 캔버스·격자·엔티티 바탕·머리·테두리·선·강조·키·영역·메모, 원본에 대응 키가 없어 `ours`)** | 108 |
| `editor` | 바탕, 글자, 캐럿, 현재 줄, 선택, 줄 번호, 거터, 들여쓰기 선, 검색·괄호·식별자 강조, 오류·경고, 인레이, 북마크(표식 바탕·글자, 스크롤바 눈금) | 22 |
| `syntax` | SQL용: keyword, string, number, comment, doc_comment, identifier, function, type, table, column, constant, operator, punctuation, parameter, attribute, error (색 + 굵게/기울임) | 17 |
| `metrics` | 글꼴 후보와 크기, 모서리 반경, 간격, 행·컨트롤 높이(px) | 25 |
| `sources` | 모든 토큰의 출처: `colors:`/`ui:`/`scheme:`(JetBrains 원본 키) 또는 `ours`(우리 선택) | |

Islands의 특징은 토큰에 그대로 있다: 섬 바깥(`surface.window`)이 섬 안쪽(`surface.panel`)보다 밝고(다크), 호버·눌림은 반투명 흰색 덮개(`overlay.*`)다.

## 사용

```rust
gpui_kit::application().run(|cx| {
    gpui_kit::init(cx);
    lumi_theme::install(cx, lumi_theme::Mode::Dark).unwrap(); // 두 모드를 설치하고 Dark로 시작
    // ... 창 열기 ...
    // 전환: lumi_theme::set_mode(cx, lumi_theme::Mode::Light);
});

let t = lumi_theme::tokens(lumi_theme::Mode::Dark); // 모델이 직접 필요할 때
let accent = t.semantic.accent.brand;               // lumi_theme::Color { r, g, b, a }
```

적용 방식: 토큰으로 gpui-component `ThemeConfig`(색 키 약 100개 + `highlight`)를 만들어 `Theme::apply_config`로 설치한다.
포크는 고치지 않았다. 토큰 → gpui 색 키 대응표는 `src/apply.rs`의 `gpui_colors`다. 앱 고유 위젯(그리드, 탐색기 등)은 `component.*` 토큰을 직접 읽는다.

코드 에디터 구문 색: `lumi_theme::highlight_theme(mode)`(`HighlightTheme`)와 `highlight_theme_json(&Tokens)`(Zed 호환 `highlight` JSON).
`install`이 이미 `Theme::highlight_theme`에 넣어 두므로 `Editor`는 그대로 쓴다. tree-sitter 캡처 이름과의 대응은 `apply.rs`의 `highlight_theme_json` 주석을 본다.

## 다시 만들기

```bash
python -I crates/ui/theme/tools/gen_theme.py [--src <intellij-community 폴더>]
```

기본 소스 위치는 `E:\works\projects\_external\intellij-community@facf403`(커밋 `facf403338f27999a983900b052ff328c3bb1796`, 저장소 밖)다.
토큰을 추가하려면 `gen_theme.py`의 표와 `src/model.rs`의 `tokens!` 목록(JSON과 같은 순서, `deny_unknown_fields`로 어긋나면 시험이 실패)을 함께 고친다.

## 시험과 갤러리

```bash
cargo test -p lumi-theme
cargo clippy -p lumi-theme --all-targets
cargo run -p lumi-theme --example gallery          # 다크로 시작, 위쪽 버튼으로 전환. 인자 light 면 라이트
```

## 알려진 한계

- 구문 색: DataGrip의 SQL 전용 속성(테이블, 컬럼 등)은 공개 소스에 없어 `DEFAULT_*` 속성에 대응시켰다(`sources`에 표시). 특히 `table`, `type`은 식별자와 같은 색이다.
- 라이트 UI 일부 키(메뉴 테두리, 스크롤바, 버튼 바탕)는 원본의 부모 테마(IntelliJ Light)에 있어 이 소스 범위에 없다. 해당 토큰은 다른 토큰으로 대신하거나 `ours` 값을 두었고 `sources`에 표시했다.
- gpui-component의 `ThemeConfig`가 모르는 항목은 토큰에만 있고 위젯에는 반영되지 않는다. 셸(`lumi-shell`)이 `metrics.*`를 읽어 직접 그린다.
  단 Islands의 섬 모서리·틈(`metrics.radius.panel`, `metrics.spacing.island_gap`)은 **2026-10-15 사용자 결정으로 셸이 쓰지 않는다**(작업 공간이 줄어서. 패널은 맞붙고 1px 구분선만 둔다). 원본 대응을 위해 토큰에는 남겨 둔다.
- 글꼴 크기 기본값은 UI 13px, 작은 글씨 12px, 고정폭 13px(`gen_theme.py` `METRICS`. 2026-10-15 사용자 피드백으로 13/11/13 → 14/13/14 → 13/12/13로 맞췄다). 실행 중 크기는 `set_font_sizes(cx, ui, mono)`로 바꾸고, 셸이 설정 값(`appearance.ui_font_size`/`editor_font_size`)으로 건다.
- 루트 워크스페이스에서는 `tree-sitter-sql`(tree-sitter-sequel이 `cc ~1.2`를 요구) 기능을 켜면 `cc 1.8`과 충돌해 의존성 해석이 실패한다. SQL 구문 색 확인은 이 문제를 푼 뒤에 한다(갤러리는 JSON 문법을 쓴다).
- 글꼴 Inter / D2Coding(한글 고정폭 우선) / JetBrains Mono는 이름만 후보로 두었고 번들하지 않는다. 설치된 첫 후보를 쓴다.

## 라이선스

코드는 `MIT OR Apache-2.0`. `themes/*.json`의 값은 JetBrains s.r.o. intellij-community(Apache-2.0)에서 변환했다. `NOTICE` 참조.

## 글꼴 크기와 rem (2026-10-15 점검)

gpui-component 컨트롤의 보통 글자는 `text_sm`(0.875 rem), 보조 글자는 `text_xs`(0.75 rem)이고 창의 rem은 테마 `font_size`다.
전에는 `font_size` = UI 13px이라 메뉴·탭·입력란·버튼이 **11.4px**로 그려졌다("기본 글꼴이 작다"의 원인).
이제 `set_font_sizes`/설치 값은 **rem = UI / 0.875**(13px → 14.86px)이고, 그래서 `text_sm` = 13px, `text_xs` = 11.1px다.

- 앱 코드는 `lumi_theme::ui_font_size(cx)`(13, 확대·축소 반영)와 `small_font_size(cx)`(UI − 1 = 12)를 쓴다. `cx.theme().font_size`는 rem이라 직접 쓰지 않는다.
- 셸은 주 창 뿌리에 `text_size(ui_font_size)`를 걸어 크기를 정하지 않은 글자도 13px이 되게 한다(1rem을 그대로 물려받으면 14.86px).
- 보조 정보(상태 표시줄, 열 타입, 개수)는 12px, 단축키 키캡·작은 단추(`text_xs`)는 11.1px.

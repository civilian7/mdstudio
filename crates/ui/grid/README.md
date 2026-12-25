# lumi-grid

범용 데이터 그리드. SQLStudio 콘솔 결과가 첫 사용처이고, 다른 앱(GenogramStudio 목록 등)이 이 위에 얹는다.
읽기(M2)와 **편집**(M3: 오버레이 + 셀 편집기 + 새 행·삭제·되돌리기·붙여넣기)을 한다. DB 저장은 모르고 앱이 한다
(SQLStudio 는 `lumi-recordset`으로 DML 을 만든다, docs/24 8절 M3).

## 구조

| 모듈 | 내용 | 툴킷 |
|---|---|---|
| `data` | `GridColumn`(이름, 타입 표시, 논리 타입, 정렬 힌트, 표시 마스크, **편집 가능·NULL 허용·새 행 DEFAULT**), `GridSource` 트레잇(열·행 수·`value(row, col)`·잘린 셀·**숨은 뒤쪽 열**(행 ID)), `DatasetSource`(`with_hidden_tail`), `MemorySource`(제출 결과를 반영한 원천), `RowsSource` | 독립 |
| `edit` | 편집기 처음 글(고정 소수 자릿수 유지), 입력 글 → 값(정수·고정 소수(정확)·실수·논리·날짜·일시·시간대), TSV 해석(Excel 인용), 거절 이유 `EditRejection` | 독립 |
| `format` | 셀 값 → 화면 글자: NULL `<null>`(흐림), 숫자(마스크가 있으면 `lumi_numfmt::delphi::format`, 없으면 기본 표기), 날짜·시각, 바이너리 `0x…`(32바이트 미리보기 + 크기), 줄바꿈 `↵`·탭 `→`, 1,000자에서 자름, 잘린 값 `…` | 독립 |
| `selection` | 기준점 + 커서 = 직사각형 하나. 셀/행 전체/열 전체, Shift 넓히기, 키보드 이동(범위 자르기) | 독립 |
| `sort` | 읽은 행만 정렬(안정, NULL이 가장 작다, 숫자끼리 값 비교, 다른 타입은 타입 순서). `SortMode::Delegate`면 표시만 바꾸고 이벤트로 알린다(앱이 `ORDER BY`로 다시 조회) | 독립 |
| `copy` | 선택 범위 → TSV(Excel 인용), CSV(RFC 4180), JSON(객체 배열, 숫자는 숫자), Markdown 표(`\|` 이스케이프, 숫자 열 오른쪽 정렬), SQL INSERT(필요할 때만 식별자 인용, `X'..'`/PG `'\x..'`). 화면 서식이 아니라 원래 값 | 독립 |
| `width` | 자동 열 너비: 머리글 + 앞 200행 화면 글자의 칸 수(동아시아 2칸, `unicode-width`) × 실제 글자 너비, 40~400px | 독립 |
| `geometry` | 누적 열 경계, 보이는 행·열 범위, 누른 위치 → 열·경계, 스크롤 자르기·보이게 하기, 스크롤 막대 손잡이 | 독립 |
| `overlay` | 원천 행 번호를 키로 고친 셀·지운 행·새 행(번호는 지워도 안 바뀜, 셀은 값 또는 `DEFAULT`). 원래 값으로 돌아오면 고침을 지운다. `CellState`(Clean/Edited/Inserted/Deleted) | 독립 |
| `model` | `GridModel` = 원천 + 화면 순서(정렬, **새 행은 늘 끝**) + 선택 + 열 너비 + 오버레이. 편집 API: `can_edit`, `set_text`/`set_value`, `toggle_bool`, `set_selection_null`/`_default`, `insert_row`, `duplicate_rows`, `delete_selected_rows`, `revert_selection`/`revert_all`, `paste_tsv`, `pending`(제출할 전체 행 값), `apply_submitted`(RETURNING 반영 새 원천), `replace_original_row`(충돌 뒤 다시 읽기), `selection_stats`(셀 수·합계) | 독립 |
| `view` | `DataGrid`(GPUI): `canvas` 하나가 **보이는 행·열만** 그린다(두 방향 가상화) | GPUI |

## 뷰

- 배치: 왼쪽 위 모서리(모두 선택) · 고정 머리글(이름 + 흐린 타입 + 오른쪽 정렬 표시 ▲▼/⇅) · 행 번호 칸(페이지 시작 번호부터) · 본문. 스크롤 막대는 본문 위에 얇게 겹친다.
- 글꼴: 셀·행 번호는 **고정폭**(테마 `mono_font_*`, DataGrip처럼 편집기 글꼴), 머리글은 UI 글꼴. 확대·축소를 따른다. 글자 너비는 실제 글꼴(대체 글꼴 포함)로 모양을 만들어 잰다.
- 색: `lumi-theme` `component.grid.*`(바탕, 줄무늬, 선, 머리글, 선택·비활성 선택, NULL, 제출 전 셀 색 3종). 커서 셀은 `semantic.focus.ring` 1px. 안쪽 둥근 모서리는 없다.
- 마우스: 셀 누르기·Shift·끌기(밖으로 끌면 스크롤), 행 번호·머리글(행·열 전체, 끌기), 왼쪽 위(모두), 머리글 경계 끌기(너비)·두 번 누르기(내용에 맞춤), 머리글 오른쪽 18px(정렬 순환), 휠(Shift = 가로), 스크롤 막대 끌기·빈 곳 누르기(한 화면).
- 키보드(문맥 `LumiGrid`, `lumi_grid::init`): 화살표, Shift+화살표, Tab/Shift+Tab(옆 셀), Home/End(행 처음·끝), Ctrl+Home/End, PageUp/Down(+Shift), Ctrl+A, Ctrl+C(TSV).
- 편집(`GridModel::editable`이고 열이 `editable`일 때): F2·Enter·두 번 누르기·글자 입력으로 셀 위 편집기(여러 줄 입력란, 1~8줄). 편집기 문맥 `LumiGridEditor > Input`에서 Enter 확정+아래, Tab/Shift+Tab 확정+옆, Esc 취소, Shift+Enter 줄바꿈. 다른 곳을 누르면 확정. 형식이 틀리면 `GridEvent::EditRejected`를 보내고 편집기를 둔다(앱이 `show_editor_error`로 문구). 논리 열은 F2·Enter·스페이스로 뒤집기. Ctrl+Alt+N NULL, Ctrl+Alt+D DEFAULT(새 행), Alt+Insert 새 행, Ctrl+D 복제, Ctrl+Y 행 삭제, Ctrl+Alt+Z 선택 되돌리기, Ctrl+V TSV 붙여넣기(앱 레지스트리가 같은 키를 다시 건다). 변경이 바뀌면 `GridEvent::ChangesChanged`.
- 지운 행은 흐리게 줄을 긋고, 새 행의 번호 칸은 `+`, DEFAULT 셀은 `<default>`.
- ★ 한글 IME 조합으로는 편집을 시작하지 못한다(키 이벤트로 시작). F2 로 연 뒤 입력한다.
- 문맥 메뉴는 앱이 준다(`on_context_menu`). 복사 변형·행 수 세기 같은 명령은 앱의 액션 레지스트리에 있다.

```rust
lumi_grid::init(cx);                                   // 키 바인딩
let grid = cx.new(|cx| DataGrid::new(cx));
grid.update(cx, |g, cx| {
    g.set_source(Rc::new(DatasetSource::new(page.data).with_truncated(cells)), false, cx);
    g.set_row_number_offset(skip, cx);                 // 501부터
    g.on_context_menu(|menu, _, cx| lumi_shell::fill_popup_menu(menu, "console/grid", cx));
});
let tsv = grid.read(cx).copy_text(&CopyFormat::Tsv, true);
```

## 편집 흐름 (앱 쪽)

```rust
grid.update(cx, |g, cx| g.set_editable(true, Some(columns_with_edit_flags), cx));   // 결과가 편집 가능하면
let pending = grid.read(cx).model().pending();          // 제출: 원래 값·지금 값(숨은 열 포함), 새 행 셀
// … DML 실행 …
grid.update(cx, |g, cx| g.update_model(cx, |m| m.apply_submitted(&returned)));      // RETURNING 반영
```

## 시험

```bash
cargo test -p lumi-grid      # 31개: 서식, 선택, 정렬, 복사 5형식, 너비, 기하, 오버레이, 입력 검사·TSV, 모델(정렬 중 편집, 새 행·삭제·되돌리기·붙여넣기, 제출 반영·다시 읽기, 선택 요약)
```

## 보기(docs/33 묶음 A·B, 2026-10-25)

- `filter` 모듈(툴킷 독립): 열쇠 글(글 그대로·수 평문·바이너리 앞 32바이트 + 크기), `ColumnFilter`(남길 값·NULL), 고유 값·개수(`distinct`, NULL 맨 앞), 체크 목록 → 필터.
- 모델: 필터(`set_filter`·`distinct_values` — 다른 열 필터를 통과한 행 기준, 새 행은 늘 보임), 숨긴 열(`set_column_hidden`, 배치 폭 0·키 이동·복사·채우기에서 제외), 고정(`set_frozen`), 잘린 셀 전체 값(`set_full_value`), 합계(`column_totals`). 같은 열 구성의 다음 페이지에 이어 간다. 복사 형식에 HTML 표.
- 뷰: 머리글 깔때기(`GridEvent::FilterRequested`), 고정 열 두 영역 그리기·맞힘, 합계 줄, 편집할 수 없는 셀 두 번 누르기(`GridEvent::CellActivated`), 오른쪽 누르기 자리(`context_target`).
- 측정: `cargo test -p lumi-grid --release --test perf -- --ignored --nocapture`(50만 행 × 6열).

## 나중

- 한글 IME 로 편집 시작, 붙여넣기로 새 행 만들기, 열 순서 바꾸기, 여러 직사각형 선택, 그룹
- 셀 단위 툴팁(타입 전체 이름), 키보드로 열 너비 바꾸기

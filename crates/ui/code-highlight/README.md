# lumi-code-highlight

코드 구문 강조 연결 크레이트. 툴킷 독립 강조 엔진 `lumi-highlight`(델파이 TextEditor 정의 125종)와 포크 gpui-component 의
tree-sitter 강조기를 앱에 잇는다. MDStudio 에서 떼어 냈다(2026-11-17, docs/59 11절) — 앞으로 만들 개발도구가 같은 길을 쓴다.

차례: **앱에 들어 있는 tree-sitter 문법이 먼저**, 그 밖 언어는 강조 정의. 색은 둘 다 같은 테마(`HighlightTheme`)의 같은 이름에서 온다.

## 앱이 할 일(3줄)

```toml
# 1) 앱 Cargo.toml: 넣을 tree-sitter 문법을 고른다(워크스페이스 공통 SQL·Java·JS·XML·C·Markdown 에 더해). 나머지 언어는 강조 정의가 칠한다.
gpui-kit = { workspace = true, features = ["tree-sitter-rust", "tree-sitter-python"] }
lumi-code-highlight = { path = "../../crates/ui/code-highlight" }
```

```rust
// 2) 첫 창을 그리기 전에(launch 맨 앞): 미리보기 코드 블록 대체 강조기
lumi_code_highlight::install();

// 3) 편집기를 만들 때: 마크다운이면 울타리 블록 색, 문법 없는 언어의 코드 편집기면 문서 전체 색 + 접기
lumi_code_highlight::attach(&editor, Some(tab_id), cx);                     // 마크다운
if let lumi_code_highlight::Route::Definition(lang) = lumi_code_highlight::route(path) {
    lumi_code_highlight::attach_whole(&editor, lang, cx);                   // 코드 탭(편집기 언어는 "text")
    lumi_code_highlight::attach_folds(&editor, lang, cx);
}
```

설정·보기 형태로 끄려면 정책을 건다(걸지 않으면 늘 칠한다). 정책이 바뀌면 `refresh_all(cx)`.

```rust
struct MyHost;
impl lumi_code_highlight::HighlightHost for MyHost {
    fn enabled(&self, owner: Option<EntityId>, cx: &App) -> bool { my_prefs(cx).syntax_highlight }
}
lumi_code_highlight::set_host(MyHost, cx);
```

## 모듈

| 모듈 | 공개 API | 툴킷 |
|---|---|---|
| `colors` | `spans`(언어, 코드 → (범위, 테마 이름)), `install`, `MAX_BLOCK_BYTES`(1 MiB) | 포크 고리만 |
| `fences` | `fences`(CommonMark 울타리 찾기), `fence_spans`(문법 없는 블록·줄 창 안 범위), `Fence`, `SpanCache` | 독립 |
| `decorate` | `attach`·`attach_whole`·`refresh_all`, `HighlightHost`·`set_host`·`has_host`, `MARGIN`(보이는 줄 ± 300) | GPUI |
| `folds` | `attach_folds`(강조 정의 `fold_lines` → 편집기 접기 후보, 색 없음) | GPUI |
| `route` | `route`(경로 → `Route::{TreeSitter, Definition, Plain}`), `tree_sitter_language`(확장자 → 문법 이름), `definition_for_path` | 독립(+ `LanguageRegistry` 조회) |

## 한계

- tree-sitter 문법 선택은 앱 빌드 기능이라 런타임에 늘리지 못한다(이 크레이트는 `LanguageRegistry` 로 있는지만 묻는다).
- 꾸밈 상태는 프로세스 전역(GPUI `Global`) 하나 — 정책(`HighlightHost`)도 앱에 하나다.
- 시험: `cargo test -p lumi-code-highlight`(툴킷 독립 부분). 테마 색·편집기 꾸밈 UI 시험은 문법 묶음에 기대므로 앱(MDStudio `code_colors`·`ui_tests::fence_colors`)에 있다.

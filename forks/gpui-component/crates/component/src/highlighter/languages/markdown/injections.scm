; lumiStudio: 수정함 (2026-11-24) — 코드 블록 층에서 줄 앞 `>`·목록 들여쓰기(block_continuation 자식)를 뺀다(injection.exclude-children)
; lumiStudio: 수정함 (2026-11-03) — 코드 블록 언어 층 아래 `embedded`(문법이 안 칠한 낱말 = 편집기 글자색, SQL 콘솔과 같은 모양)
(fenced_code_block
  (info_string
    (language) @injection.language)
  (code_fence_content) @injection.content
  (#set! injection.host-style "embedded")
  (#set! injection.exclude-children))

((html_block) @injection.content (#set! injection.language "html"))

(document . (section . (thematic_break) (_) @injection.content (thematic_break)) (#set! injection.language "yaml"))

((minus_metadata) @injection.content (#set! injection.language "yaml"))

((plus_metadata) @injection.content (#set! injection.language "toml"))

((inline) @injection.content
  (#set! injection.language "markdown_inline")
  (#set! injection.combined))

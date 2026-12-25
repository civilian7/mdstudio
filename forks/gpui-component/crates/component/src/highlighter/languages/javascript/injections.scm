; lumiStudio: 수정함 (2026-10-28) — SQLStudio 스크립트 SQL 주입(sql 태그 조각 묶음, DB 메서드 첫 인자, `/* sql */` 표지 주석), injection.host-style·placeholder
(((comment) @_jsdoc_comment
  (#match? @_jsdoc_comment "(?s)^/[*][*][^*].*[*]/$")) @injection.content
  (#set! injection.language "jsdoc"))

((regex) @injection.content
  (#set! injection.language "regex"))

(call_expression
  function: (identifier) @_name (#eq? @_name "css")
  arguments: (template_string (string_fragment) @injection.content
                              (#set! injection.language "css"))
)

(call_expression
  function: (identifier) @_name (#eq? @_name "html")
  arguments: (template_string) @injection.content
                              (#set! injection.language "html")
)

(call_expression
  function: (identifier) @_name (#eq? @_name "js")
  arguments: (template_string (string_fragment) @injection.content
                              (#set! injection.language "javascript"))
)

(call_expression
  function: (identifier) @_name (#eq? @_name "json")
  arguments: (template_string (string_fragment) @injection.content
                              (#set! injection.language "json"))
)

; lumiStudio: `sql` tag parses every fragment of the template as ONE SQL
; tree; each `${…}` substitution takes part as its `$` only
; (`injection.placeholder`) so the statement stays whole and the JavaScript
; inside keeps its own colors. The editor foreground is laid
; under the SQL tokens (`injection.host-style`).
(call_expression
  function: (identifier) @_name (#eq? @_name "sql")
  arguments: (template_string [(string_fragment) (template_substitution)]+ @injection.content)
  (#set! injection.language "sql")
  (#set! injection.placeholder "template_substitution")
  (#set! injection.host-style "embedded"))

; lumiStudio: a `/* sql */` block comment right before a template or string
; marks it as SQL anywhere (`const q = /* sql */ `select …``, a call argument,
; an array item). Only this exact marker (spaces and case of `sql` free).
(
  (comment) @_sql_marker
  .
  (template_string [(string_fragment) (template_substitution)]+ @injection.content)
  (#match? @_sql_marker "^/[*][ \t]*[sS][qQ][lL][ \t]*[*]/$")
  (#set! injection.language "sql")
  (#set! injection.placeholder "template_substitution")
  (#set! injection.host-style "embedded"))

(
  (comment) @_sql_marker
  .
  (string (string_fragment)+ @injection.content)
  (#match? @_sql_marker "^/[*][ \t]*[sS][qQ][lL][ \t]*[*]/$")
  (#set! injection.language "sql")
  (#set! injection.host-style "embedded"))

; lumiStudio: SQLStudio DB scripts — the first argument of a SQL-taking
; method (`db.select(`…`)`, `conn.execute('…')`) is SQL. The method list
; must equal the `"Connection.<method>" = "sql"` entries of `[complete.strings]`
; in apps/sql-studio/assets/jsref/jsref.toml (checked by a lumi-jsassist test).
; lumi:sql-methods-begin
((call_expression
  function: (member_expression
    property: (property_identifier) @_method)
  arguments: (arguments
    .
    (template_string [(string_fragment) (template_substitution)]+ @injection.content)))
  (#any-of? @_method "select" "selectOne" "selectValue" "execute" "run" "query" "cursor" "each" "exportQuery")
  (#set! injection.language "sql")
  (#set! injection.placeholder "template_substitution")
  (#set! injection.host-style "embedded"))

((call_expression
  function: (member_expression
    property: (property_identifier) @_method)
  arguments: (arguments
    .
    (string (string_fragment)+ @injection.content)))
  (#any-of? @_method "select" "selectOne" "selectValue" "execute" "run" "query" "cursor" "each" "exportQuery")
  (#set! injection.language "sql")
  (#set! injection.host-style "embedded"))
; lumi:sql-methods-end

(call_expression
  function: (identifier) @_name (#eq? @_name "ts")
  arguments: (template_string (string_fragment) @injection.content
                              (#set! injection.language "typescript"))
)

(call_expression
  function: (identifier) @_name (#match? @_name "^ya?ml$")
  arguments: (template_string (string_fragment) @injection.content
                              (#set! injection.language "yaml"))
)

(call_expression
  function: (identifier) @_name (#match? @_name "^g(raph)?ql$")
  arguments: (template_string (string_fragment) @injection.content
                              (#set! injection.language "graphql"))
)

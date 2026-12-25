;; lumiStudio: 새 파일 (2026-11-02) — Oracle Pro*C `EXEC SQL … ;` 안 SQL 주입(SQLStudio Pro*C 글 문서)
;;
;; The C grammar cannot parse embedded SQL, so the statements are found by
;; scanning the text of the whole file (`injection.exec-sql`, see
;; `lumi_exec_sql.rs`): one SQL layer per `EXEC SQL` statement, host
;; variables taking part as their names. Text the SQL grammar leaves
;; uncaptured is laid on `embedded` (editor foreground) instead of the colors
;; the C grammar gave the unparsable line. A plain C file has no `EXEC SQL`
;; and gets no layer.

((translation_unit) @injection.content
  (#set! injection.language "sql")
  (#set! injection.exec-sql "")
  (#set! injection.host-style "embedded"))

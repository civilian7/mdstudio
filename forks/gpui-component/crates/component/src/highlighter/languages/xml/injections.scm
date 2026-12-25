;; lumiStudio: 새 파일 (2026-11-02) — MyBatis 매퍼(.xml 글 문서) 문장 본문 SQL 주입(SQLStudio 파일 형식별 편집기)
;;
;; Only a document whose root element is `<mapper>` (no namespace prefix) is
;; touched. The statements are its direct children `<select>` `<insert>`
;; `<update>` `<delete>` `<sql>`, plus a `<selectKey>` directly inside one of
;; them. Each statement is one SQL tree made of every text piece under it
;; (`injection.descendants`: `CharData` and the inside of `<![CDATA[ … ]]>`),
;; at any depth (`<if>` `<where>` `<foreach>` … add their text, their tags drop
;; out). A nested `<selectKey>` is its own match, so its text is left out of the
;; enclosing `<insert>`. `&lt;` and other references take part as their `&`
;; (`injection.placeholder`), `#{name, jdbcType=…}` / `${name}` as `name`
;; (`injection.brace-placeholders`), so the statement reads a value there.
;; Text the SQL grammar leaves uncaptured is laid on `embedded` (editor
;; foreground) instead of the XML CDATA color.

(document
  (element
    (STag (Name) @_root)
    (content
      (element
        (STag (Name) @_tag)
        (content) @injection.content)))
  (#eq? @_root "mapper")
  (#any-of? @_tag "select" "insert" "update" "delete" "sql")
  (#set! injection.language "sql")
  (#set! injection.descendants "CharData CData")
  (#set! injection.placeholder "EntityRef CharRef")
  (#set! injection.brace-placeholders "#$")
  (#set! injection.host-style "embedded"))

(document
  (element
    (STag (Name) @_root)
    (content
      (element
        (STag (Name) @_stmt)
        (content
          (element
            (STag (Name) @_tag)
            (content) @injection.content)))))
  (#eq? @_root "mapper")
  (#any-of? @_stmt "insert" "update" "select")
  (#eq? @_tag "selectKey")
  (#set! injection.language "sql")
  (#set! injection.descendants "CharData CData")
  (#set! injection.placeholder "EntityRef CharRef")
  (#set! injection.brace-placeholders "#$")
  (#set! injection.host-style "embedded"))

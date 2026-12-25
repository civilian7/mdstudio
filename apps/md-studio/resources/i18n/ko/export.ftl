## 내보내기·가져오기·인쇄·발표 (원본 LumiMD.ExportForm·ExportController·Pandoc·HwpExport·ClipboardHtml·HtmlToMarkdown·WebArticle·SlideShow). 키 규칙은 crates/core/i18n/README.md.

menu-file-export = 다른 형식으로 내보내기
menu-file-export-key = T

action-file-export = 내보내기...
action-file-export-key = E
action-file-export_pdf = PDF로 내보내기...
action-file-export_pdf-key = P
action-file-export_html = HTML로 내보내기...
action-file-export_html-key = H
action-file-export_hwpx = 아래한글(.hwpx)로 내보내기...
action-file-export_hwpx-key = K
action-file-export_docx = Word 문서(.docx)로 내보내기...
action-file-export_docx-key = W
action-file-export_pandoc = Pandoc으로 내보내기...
action-file-export_pandoc-key = N
action-file-open_url = URL에서 열기...
action-file-open_url-key = U

export-title = 내보내기
export-copy = 복사
export-export = 내보내기
export-folder = 폴더
export-file_name = 파일 이름
export-open_after = 내보낸 뒤 열기
export-pick_folder = 내보낼 폴더 선택
export-info_path = 저장할 파일: { $path }
export-overwrite_title = 파일 덮어쓰기
export-overwrite = 「{ $name }」 파일이 이미 있습니다. 덮어쓸까요?
export-overwrite_ok = 덮어쓰기
export-err_dir_empty = 폴더를 입력하세요.
export-err_dir_relative = 폴더는 전체 경로로 입력하세요.
export-err_dir_missing = 폴더가 없습니다.
export-err_name_empty = 파일 이름을 입력하세요.
export-err_name_char = 파일 이름에 { $ch } 문자를 쓸 수 없습니다.
export-err_name_end = 파일 이름은 점이나 공백으로 끝날 수 없습니다.
export-err_name_reserved = 시스템 예약 이름이라 쓸 수 없습니다.
export-err_name_long = 파일 이름이 너무 깁니다.
export-err_name_blocked = 실행 파일 확장자로는 저장할 수 없습니다.
export-err_name_noext = 확장자를 입력하세요(예: .docx, .epub).
export-err_name_is_dir = 같은 이름의 폴더가 있습니다.
export-default_name = 문서

export-kind-pdf = PDF 파일
export-kind-html = HTML 파일
export-kind-hwp = 아래한글(.hwp)
export-kind-hwpx = 아래한글(.hwpx)
export-kind-docx = Word 문서(.docx)
export-kind-textpack = TextPack 파일(.textpack)
export-kind-pandoc = Pandoc으로…
export-kind-inline = 인라인 스타일 HTML
export-kind-plain = 순수 HTML

export-note-pdf = 미리보기 모양대로 PDF로 저장합니다(한글 글꼴 포함).
export-note-html = 스타일·그림을 담은 HTML 파일 하나로 저장합니다.
export-note-hwp = 아래한글 문서(.hwp)로 저장합니다. 아래한글이 없어도 됩니다.
export-note-hwpx = 아래한글 표준 문서(.hwpx)로 저장합니다. 문서 폴더 안의 그림은 그림 개체로 넣고, 넣지 못한 그림(웹 그림 등)은 텍스트로 남습니다.
export-note-docx = Word 문서로 저장합니다. Word나 Pandoc이 없어도 됩니다.
export-note-textpack = 본문과 그림을 한 파일(zip)에 담아 TextBundle 형식으로 저장합니다. 현재 문서는 그대로입니다.
export-note-pandoc = Pandoc으로 저장합니다. 형식은 파일 확장자로 정합니다(예: .epub, .odt).
export-note-inline = 서식을 style 속성에 넣은 조각입니다. 블로그 편집기에 붙여넣습니다.
export-note-plain = style 태그를 포함한 HTML 문서입니다. HTML 편집기에 붙여넣습니다.

export-info_chars = { $chars }자. 보이는 그대로 담깁니다.
export-info_images = { $chars }자. 그림 { $count }장은 「그림 #N.」 자리 표시자로 바뀝니다.
export-preview_cut = 미리보기는 앞부분만 보여 줍니다.

export-working = 내보내는 중…
export-saved = 저장했습니다: { $path }
export-failed = 내보내지 못했습니다: { $message }
export-note_missing_images = 그림 { $count }장은 찾지 못해 넣지 않았습니다.
export-note_math_failed = 수식 { $count }개는 조판하지 못해 원문으로 넣었습니다.
export-note_hwpx_images = 그림 { $count }장은 대체 텍스트로 남았습니다.
export-note_docx_images = 그림 { $count }장은 찾지 못해 대체 텍스트로 넣었습니다.
export-err_no_font = 한글 글꼴을 찾지 못했습니다(맑은 고딕·Noto Sans CJK KR·나눔고딕).
export-err_pdf = PDF를 만들지 못했습니다({ $message }).
export-err_no_pandoc = Pandoc을 찾지 못했습니다.
export-pandoc_unknown_format = Pandoc이 모르는 파일 확장자입니다.
export-pandoc_timeout = Pandoc이 2분 안에 끝나지 않았습니다.
export-pandoc_too_old = 이 Pandoc은 너무 오래되었습니다. 안전 모드(--sandbox)가 있는 2.15 이상이 필요합니다 — 새 버전의 Pandoc을 직접 설치하세요.
export-copied = 복사했습니다. 붙여넣을 편집기에 붙여넣으세요.
export-copied_images = 복사했습니다 — 그림 { $count }장은 「그림 #N.」 자리 표시자로 바뀌었습니다.
export-copied_as_text = 서식 형식으로 넣지 못해 HTML 글자로 복사했습니다({ $message }).

export-url-title = URL에서 열기
export-url-label = 주소
export-url-hint = 웹 페이지의 본문만 추려 새 문서로 엽니다. 사설·내부 주소는 열지 않습니다.
export-url-open = 열기
export-url-bad = http:// 또는 https:// 주소를 입력하세요.
export-url-loading = 불러오는 중: { $url }
export-url-status = 서버 응답 { $status }
export-url-no_article = 본문을 찾지 못했습니다.
export-url-failed = 열지 못했습니다: { $message }
export-url-clear = 기록 지우기
export-url-clear_confirm = 전에 연 주소 기록을 모두 지울까요?

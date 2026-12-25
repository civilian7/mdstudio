# 묶음 N: 미리보기 잔여·편집기 모양·자동 완성 칸·새 창 미러

mdlook-page = 미리보기
mdlook-editor-features = 기능
mdlook-editor-spacing = 줄 간격
mdlook-editor-spacing_hint = 글자 크기의 배수(1~3, 기본 1.5)
mdlook-editor-margin = 오른쪽 안내선
mdlook-editor-margin_hint = 열 수(0 = 없음, 예: 80)
mdlook-editor-active_line = 커서 줄 강조
mdlook-editor-lint = 마크다운 린트(편집기 밑줄·문제 창)
mdlook-editor-live_preview = 실시간 미리보기(편집기만 보기)
mdlook-editor-search_color = 찾은 텍스트 색
mdlook-editor-box_tree = 박스 트리 선 모양
mdlook-search-theme = 테마 기본
mdlook-search-yellow = 노랑
mdlook-search-orange = 주황
mdlook-search-green = 초록
mdlook-search-blue = 파랑
mdlook-box_tree-line = 괘선(├─)
mdlook-box_tree-ascii = ASCII(+--)
mdlook-preview-section = 미리보기
mdlook-preview-width = 본문 폭
mdlook-preview-width_hint = 최대 폭(px, 0 = 창 너비에 맞춤)
mdlook-preview-properties = 문서 위 속성 표시
mdlook-preview-table_tools = 표 도구(정렬·복사·편집)
mdlook-preview-table_scroll = 표 열 최소 폭 유지(160px)
mdlook-preview-table_wrap = 표 셀 줄 바꿈(끄면 한 줄, 늘 가로로 스크롤)
mdlook-preview-embeds = 임베드 ![[문서]] 펼치기
mdlook-preview-sync = 미리보기를 스크롤하면 편집기도 따라 스크롤
mdlook-complete-section = 자동 완성
mdlook-complete-auto = 입력하는 동안 자동으로 열기(끄면 Ctrl+Space 로만)
mdlook-complete-languages = 코드 블록 언어 이름
mdlook-complete-syntax = 문법 스니펫·코드 블록
mdlook-complete-symbols = 이모지·기호(:)
mdlook-complete-links = 링크 대상(제목·블록 아이디)
mdlook-complete-snippets = 스니펫(이름, Ctrl+Space)

prv-embed-no_folder = 임베드: 저장하지 않은 문서는 폴더가 없어 임베드할 수 없습니다.
prv-embed-outside = 임베드: 「{ $name }」은(는) 문서 폴더 안 마크다운이 아닙니다.
prv-embed-not_found = 임베드: 「{ $name }」 문서를 찾지 못했습니다.
prv-embed-no_anchor = 임베드: 「{ $name }」의 제목·블록을 찾지 못했습니다.
prv-embed-cycle = 임베드: 「{ $name }」이(가) 다시 자신을 임베드합니다(중지).
prv-embed-too_deep = 임베드: 「{ $name }」 — 너무 깊습니다(4단계까지).
prv-embed-too_many = 임베드: 한 문서에서 64개까지만 펼칩니다.

prv-table-sort = 정렬
prv-table-sort_tip = 원문 표의 행을 열로 정렬합니다(Ctrl+Z로 실행 취소).
prv-table-column = { $n }열
prv-table-asc = { $name } ↑ 오름차순
prv-table-desc = { $name } ↓ 내림차순
prv-table-copy = 복사
prv-table-copy_tip = 탭으로 구분한 텍스트로 복사(Excel에 붙여넣기)
prv-table-copied = 표를 탭으로 구분한 텍스트로 복사했습니다.
prv-table-edit = 편집...
prv-table-edit_tip = 표 편집
prv-table-image = 그림으로 복사
prv-table-image_done = 표를 그림으로 복사했습니다.
prv-table-image_failed = 표를 그림으로 만들지 못했습니다.
prv-table-image_too_big = 표가 너무 커서 그림으로 복사할 수 없습니다. (행 { $rows }개, 셀 { $cells }개 이하만 가능) 'TSV 복사'를 쓰세요.
prv-table-stale = 미리보기가 원문보다 오래됐습니다. 잠시 뒤 다시 하세요.
prv-table-already = 이미 그 순서로 정렬되어 있습니다.

docwin-closed = 문서 탭이 닫혔습니다(마지막 내용).
docwin-edit_title = { $name } — 편집기
docwin-editable = 같은 문서를 편집합니다(실행 취소·저장은 주 창 탭과 같음).
docwin-in_window = 이 문서는 새 창에서 편집 중입니다. 먼저 주 창으로 돌려놓으세요.
action-window-move_to_new_window = 편집기를 새 창으로 이동
action-window-move_to_new_window-key = E
action-window-move_to_main_window = 주 창으로 되돌리기
action-window-move_to_main_window-key = B
export-note_hwpx_math = 수식 { $count }개는 한글 수식으로 옮기지 못해 원문으로 남았습니다.

# 구문·제목 색(9차 G, 원본 SourceConfig 제목 색·MD_SYNTAX)
mdcolor-page = 구문 색
mdcolor-hint = 비우면 테마 색입니다.
mdcolor-theme = 테마
mdcolor-headings = 제목
mdcolor-syntax = 구문
mdcolor-heading = 제목 { $level }
mdcolor-code_block = 코드 블록(바탕)
mdcolor-inline_code = 인라인 코드(바탕)
mdcolor-link = 링크
mdcolor-quote = 인용 블록
mdcolor-strike = 취소선
mdcolor-bold = 굵게
mdcolor-italic = 기울임
mdcolor-default = 기본값
mdcolor-reset_all = 모두 기본값으로
mdcolor-preview = 미리보기
mdcolor-bad = #rrggbb 형식으로 적으세요.
mdcolor-low_contrast = 대비가 낮습니다({ $ratio }:1, 권장 4.5:1 이상). 읽기 어려울 수 있습니다.

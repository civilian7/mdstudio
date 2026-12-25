## 삽입 메뉴: 표·그림·링크·기호·수식 (원본 LumiMD.EditActions). 키 규칙은 crates/core/i18n/README.md.


action-insert-table = 표 삽입...
action-insert-table-key = A
action-insert-image = 그림 삽입...
action-insert-image-key = G
action-insert-paste_image = 그림 붙여넣기
action-insert-link = 링크 삽입...
action-insert-link-key = L
action-insert-check_links = 깨진 링크·그림 찾기
action-insert-check_links-key = K
action-insert-symbol = 기호 삽입...
action-insert-symbol-key = Y

action-table-edit = 표 편집...
action-table-edit-key = E
action-table-fit = 표 맞추기
action-table-fit-key = F
action-table-row_below = 행 아래에 넣기
action-table-row_below-key = R
action-table-col_right = 열 오른쪽에 넣기
action-table-col_right-key = N
action-table-compact = 표 압축
action-table-compact-key = W
action-table-copy_tsv = 표를 탭 구분 텍스트로 복사
action-table-copy_tsv-key = S
action-table-to_html = HTML 표로 바꾸기...
action-table-to_html-key = H
action-table-align_box = 박스 표 맞추기
action-table-align_box-key = A

ins-table-pick_title = 표 삽입
ins-table-size = { $rows }행 × { $cols }열 (머리글 포함)
ins-table-need_caret = 커서를 표 안에 두세요.
ins-table-already_fit = 이미 맞춰진 표입니다.
ins-table-already_compact = 이미 압축된 표입니다.
ins-table-fitted = 표를 맞췄습니다.
ins-table-compacted = 표를 압축했습니다.
ins-table-copied = 표({ $rows }행 × { $cols }열)를 탭 구분 텍스트로 복사했습니다.
ins-table-to_html_title = HTML 표로 바꾸기
ins-table-to_html_warn = HTML 표는 열 폭을 정할 수 있지만, 바꾼 뒤에는 표 편집·맞추기·압축을 쓸 수 없습니다.
ins-table-converted_html = HTML 표로 바꿨습니다.
ins-table-edit_title = 표 편집
ins-table-edited = 표를 수정했습니다.
ins-table-row_above = 위에 행 추가
ins-table-row_below = 아래에 행 추가
ins-table-row_delete = 행 삭제
ins-table-col_left = 왼쪽에 열 추가
ins-table-col_right = 오른쪽에 열 추가
ins-table-col_delete = 열 삭제
ins-table-row_up = 행을 위로
ins-table-row_down = 행을 아래로
ins-table-col_move_left = 열을 왼쪽으로
ins-table-col_move_right = 열을 오른쪽으로
ins-table-align_left = 왼쪽 정렬
ins-table-align_center = 가운데 정렬
ins-table-align_right = 오른쪽 정렬
ins-table-align_none = 정렬 해제
ins-table-as_html = HTML 표로 바꾸기
ins-table-copy = 복사
ins-table-paste = 붙여넣기
ins-table-clear = 내용 지우기
ins-table-undo = 실행 취소
ins-table-redo = 다시 실행
ins-table-header_kept = 머리글 행은 삭제할 수 없습니다.
ins-table-enter = Enter 키 동작
ins-table-enter_caption = Enter: { $key }
ins-table-enter_stay = 제자리
ins-table-enter_right = 오른쪽 셀
ins-table-enter_down = 아래 행
ins-table-enter_short_stay = 제자리
ins-table-enter_short_right = 오른쪽
ins-table-enter_short_down = 아래
ins-table-discard_title = 표 편집
ins-table-discard_msg = 수정한 내용을 버릴까요?
ins-box-not_found = 맞출 박스 표가 없습니다. 줄을 선택하거나 코드 블록 안에 커서를 두세요.
ins-box-already = 이미 맞춰진 박스 표입니다.
ins-box-aligned = 박스 표를 맞췄습니다.

ins-link-new_title = 링크 삽입
ins-link-edit_title = 링크 편집
ins-link-image_title = 그림 편집
ins-link-text = 글자
ins-link-alt = 대체 텍스트
ins-link-url = 주소
ins-link-desc = 설명
ins-link-url_hint = https://… 또는 문서.md#제목
ins-link-url_required = 주소를 적어 주세요.

ins-check-save_first = 문서를 먼저 저장하세요(문서 폴더를 기준으로 찾습니다).
ins-check-none = 깨진 로컬 링크·그림이 없습니다.
ins-check-title = 깨진 링크·그림
ins-check-found = 찾지 못한 대상 { $count }개. 줄을 클릭하면 그 자리로 갑니다.
ins-check-line = { $line }줄
ins-check-image = 그림
ins-check-file = 링크

ins-image-save_first = 문서를 먼저 저장해야 그림을 넣을 폴더가 정해집니다.
ins-image-empty = 파일이 비어 있어 넣지 못했습니다.
ins-image-folder_failed = 그림 폴더를 만들지 못했습니다: { $path } ({ $message })
ins-image-create_failed = 파일을 만들지 못했습니다: { $path }
ins-image-read_failed = 파일을 읽지 못했습니다: { $path } ({ $message })
ins-image-limit_skipped = 상한을 넘은 그림 { $count }개는 건너뛰었습니다(한 번에 { $max }개, 한 장에 { $image_mb }MB, 합계 { $total_mb }MB까지).
ins-image-too_large = 그림이 너무 큽니다({ $size }MB). 한 장에 { $image_mb }MB까지 넣을 수 있습니다.
ins-image-alt_default = 그림
ins-image-inserted = 그림을 넣었습니다: { $path }
ins-image-no_clipboard = 클립보드에 넣을 그림이 없습니다.
ins-image-filter = 그림 파일
ins-image-filter_all = 모든 파일
ins-image-alt_hint = 문서 옆 「문서이름.assets」 폴더로 복사합니다.

ins-symbol-title = 기호 삽입
ins-symbol-recent = 최근 쓴 것
ins-symbol-all = 전체 ({ $count })
ins-symbol-empty = 표시할 기호가 없습니다.
ins-symbol-basket = 삽입할 기호
ins-symbol-hint = 더블클릭하거나 Space로 추가합니다. 삽입할 기호가 없으면 선택한 기호를 넣습니다.


ins-box-symbols = 글꼴에서 칸 폭이 맞지 않는 글자 { $n }개를 바꾸고 맞췄습니다: { $list } (실행 취소로 되돌릴 수 있습니다)
ins-box-offgrid = 칸 폭이 맞지 않아 어긋나 보일 수 있는 글자가 남아 있습니다: { $list }
ins-box-font_grid = 편집기 글꼴({ $font })에서 한글·괘선의 폭이 영문 칸과 맞지 않아, 칸 수로 맞춘 표도 화면에서는 어긋나 보입니다. 설정에서 편집기 글꼴을 D2Coding으로 바꾸세요.

## 메뉴에서만 쓰는 짧은 이름: 상위 메뉴가 「삽입」이라 항목마다 「삽입」을 붙이지 않는다(2026-11-12 사용자). 명령 팔레트·툴팁은 위의 이름.
action-insert-table-menu = 표...
action-insert-image-menu = 그림...
action-insert-link-menu = 링크...
action-insert-symbol-menu = 기호...

## 삽입 > 다이어그램 ▸ (Mermaid 예제)

## 다이어그램 예제에 넣는 낱말(삽입 > 다이어그램)
action-insert-diagram = 다이어그램 삽입
action-insert-diagram-menu = 다이어그램
action-insert-diagram-key = D
mddiag-start = 시작
mddiag-condition = 조건
mddiag-yes = 예
mddiag-no = 아니오
mddiag-process = 처리
mddiag-end = 끝
ins-table-paste_large_title = 큰 표 붙여넣기
ins-table-paste_large_message = 붙여넣을 표가 큽니다({ $rows }행 × { $cols }열, 약 { $kb } KB). 마크다운 표로 바꿔 붙여넣을까요?

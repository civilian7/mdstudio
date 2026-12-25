# 편집 > 줄 ▸ · 선택 ▸, 열 블록 선택 모드, 도움말 「제스처와 숨은 기능」(manage/selection_cmds.rs)

action-editor-line_duplicate-key = N
action-editor-line_delete-key = L
action-editor-delete_to_line_end-key = E
action-editor-line_insert_above-key = N
action-editor-line_move_up-key = R
action-editor-line_move_down-key = O
action-editor-indent-key = I
action-editor-outdent-key = G
action-editor-line_comment-key = M
action-editor-select_word-key = W
action-editor-add_cursor_above-key = V
action-editor-add_cursor_below-key = O
action-editor-matching_pair-key = M

action-editor-select_next_occurrence = 다음 같은 단어 선택
action-editor-select_next_occurrence-key = N
action-editor-unselect_occurrence = 마지막 선택 해제
action-editor-unselect_occurrence-key = U
action-editor-select_all_occurrences = 같은 단어 모두 선택
action-editor-select_all_occurrences-key = A
action-editor-add_carets_to_line_ends = 선택한 줄마다 커서
action-editor-add_carets_to_line_ends-key = K
action-editor-column_mode = 열 블록 선택 모드
action-editor-column_mode-key = B
action-editor-column_select_up = 열 블록 위로 넓히기
action-editor-column_select_up-key = P
action-editor-column_select_down = 열 블록 아래로 넓히기
action-editor-column_select_down-key = D

mdsel-occurrences_limit = 같은 단어가 너무 많아 앞쪽 { $selected }개만 선택했습니다(전체 { $total }개).
mdsel-status-column = 열 블록
mdsel-status-column_tip = 열 블록 선택 모드

mdsel-g-title = 제스처와 숨은 기능
mdsel-g-intro = 마우스 동작과 메뉴에 잘 드러나지 않는 기능입니다. 키는 현재 단축키 설정 기준입니다.
mdsel-g-feature = 기능
mdsel-g-how = 하는 법
mdsel-g-column = 열 블록(사각형) 선택
mdsel-g-column-how = { $alt }+Shift+끌기, { $up } / { $down }(넓히기), 또는 편집 > { $mode }를 켜고 그냥 끌기
mdsel-g-carets = 여러 커서
mdsel-g-carets-how = { $alt }+클릭(커서 추가), { $above } / { $below }(위·아래), { $next }(다음 같은 단어), { $all }(모두), { $lines }(선택한 줄마다)
mdsel-g-esc = 여러 커서·열 블록 끝내기
mdsel-g-esc-how = Esc(열 블록 선택 모드는 켜진 채)
mdsel-g-link = 링크 따라가기
mdsel-g-link-how = { $modifier }+클릭
mdsel-g-word = 단어·줄 선택
mdsel-g-word-how = 더블클릭 = 단어, 세 번 클릭 = 줄
mdsel-g-bookmark = 북마크
mdsel-g-bookmark-how = 거터 맨 왼쪽 칸 클릭, { $toggle }, 번호 지정 { $set }~9, 번호로 이동 { $goto }~9
mdsel-g-fold = 접기·펼치기
mdsel-g-fold-how = { $fold } / { $unfold }, 접기 여백 클릭
mdsel-g-lines = 줄 옮기기·복제
mdsel-g-lines-how = { $up } / { $down }, 편집 > { $dup }
mdsel-g-image = 그림 넣기
mdsel-g-image-how = 그림 파일을 편집기에 끌어 놓기, 복사한 그림 붙여넣기
mdsel-g-context = 문맥 메뉴
mdsel-g-context-how = 문서 탭·목차·탐색기·편집기 본문·거터·미니맵·스크롤바를 오른쪽 클릭
mdsel-g-status = 상태 표시줄
mdsel-g-status-how = 제목 경로(그 제목으로 이동)·읽기 전용·열 블록 칩 클릭
mdsel-g-palette = 모든 명령 찾기
mdsel-g-palette-how = { $key }(명령 팔레트): 메뉴에 없는 명령도 이름으로 찾아 실행

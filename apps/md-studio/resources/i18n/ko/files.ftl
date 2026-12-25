## MDStudio 파일·이력(묶음 C). 키 규칙은 crates/core/i18n/README.md.

## 탐색기
explorer-new_file_name = 새 문서
explorer-new_folder_name = 새 폴더
explorer-error-io = { $name }: { $message }
action-explorer-new_file = 새 파일...
action-explorer-new_file-key = N
action-explorer-new_folder = 새 폴더...
action-explorer-new_folder-key = F
action-explorer-open = 열기
action-explorer-open-key = O
action-explorer-rename = 이름 바꾸기...
action-explorer-rename-key = M
action-explorer-copy_path = 경로 복사
action-explorer-copy_path-key = C
action-explorer-reveal = 파일 탐색기에서 보기
action-explorer-reveal-key = X
action-explorer-toggle_hidden = 숨김 파일 보이기
action-explorer-toggle_hidden-key = H
action-explorer-remove_root = 작업 폴더에서 닫기
action-explorer-remove_root-key = L
action-explorer-delete = 휴지통으로...
action-explorer-delete-key = D

## 이름 규칙
files-name-empty = 이름을 입력하세요.
files-name-separator = 이름에 \ 나 / 를 쓸 수 없습니다.
files-name-bad_char = 이름에 쓸 수 없는 글자가 있습니다( : * ? " < > | ).
files-name-reserved = 장치 이름(CON·NUL·COM1 …)은 쓸 수 없습니다.
files-name-trailing_dot = 이름 끝에 마침표나 공백을 둘 수 없습니다.
files-name-dots = 이름으로 . 이나 .. 는 쓸 수 없습니다.
files-name-exists = 같은 이름이 이미 있습니다.
files-name-into_itself = 폴더를 자기 자신이나 그 안으로 옮길 수 없습니다.

## 바깥 변경
files-watch-missing = { $name } — 디스크에서 사라졌습니다. 저장하면 다시 만들어집니다.
files-watch-reloaded = { $name } — 외부에서 바뀌어 다시 불러왔습니다.
files-watch-reloaded_discarded = { $name } — 외부에서 바뀌어 다시 불러왔습니다. 저장하지 않았던 변경은 사라졌습니다.
files-watch-changed_title = 파일이 바뀌었습니다
files-watch-confirm = '{ $name }'이(가) 외부에서 바뀌었습니다. 디스크 내용으로 다시 불러올까요? 저장하지 않은 변경은 사라집니다.
files-watch-kept = { $name } — 디스크의 변경을 반영하지 않았습니다. 저장하면 덮어씁니다.
files-recent-missing = 파일을 찾을 수 없어 최근 목록에서 뺐습니다: { $path }

## 탭
tabs-close-dirty_left = 수정한 문서 { $count }개는 저장 여부를 하나씩 묻습니다.
tabs-save_all-untitled = 이름 없는 새 문서 { $count }개는 저장하지 않았습니다.
action-tabs-close_others = 다른 탭 닫기
action-tabs-close_others-key = O
action-tabs-close_right = 오른쪽 탭 닫기
action-tabs-close_right-key = R
action-tabs-close_saved = 저장한 탭 닫기
action-tabs-close_saved-key = S
action-tabs-close_all = 모두 닫기
action-tabs-close_all-key = W
action-tabs-pin = 탭 고정
action-tabs-pin-key = P
action-tabs-copy_path = 경로 복사
action-tabs-copy_path-key = Y
action-tabs-reveal = 파일 탐색기에서 보기
action-tabs-reveal-key = X
action-file-save_all = 모두 저장
action-file-save_all-key = L
menu-file-recent = 최근 파일
menu-file-recent-key = R
action-file-clear_recent = 최근 파일 비우기
action-file-clear_recent-key = C
action-file-recent_0 = 최근 파일 1
action-file-recent_1 = 최근 파일 2
action-file-recent_2 = 최근 파일 3
action-file-recent_3 = 최근 파일 4
action-file-recent_4 = 최근 파일 5
action-file-recent_5 = 최근 파일 6
action-file-recent_6 = 최근 파일 7
action-file-recent_7 = 최근 파일 8
action-file-recent_8 = 최근 파일 9
action-file-recent_9 = 최근 파일 10

## 아래 도크: 찾기
tool-find = 찾기
action-view-toggle_find = 찾기
action-view-toggle_find-key = I
action-edit-find_in_files = 파일에서 찾기
action-edit-find_in_files-key = I
action-edit-find_in_document = 문서에서 모두 찾기
action-edit-find_in_document-key = D
find-query = 검색어
find-include = 포함할 파일(*.md;*.txt)
find-go = 찾기
find-scope-content = 내용
find-scope-names = 파일 이름
find-scope-document = 이 문서
find-opt-case = 대소문자 구분
find-opt-word = 단어 단위
find-opt-regex = 정규식
find-opt-wildcard = 와일드카드(* 아무 글자, ? 한 글자 또는 없음)
find-no_roots = 찾을 폴더가 없습니다. 탐색기에서 폴더를 열어 주세요.
find-no_document = 열린 문서가 없습니다.
find-bad_query = 찾을 수 없습니다: { $message }
find-searching = 찾는 중…
find-progress = 찾는 중… 파일 { $files }개 일치 · { $scanned }개 검색함
find-done = 파일 { $files }개 · 일치 { $matches }개 · { $secs }초
find-done_limit = 파일 { $files }개 · 일치 { $matches }개 · { $secs }초 (한도에서 중지)

## 새 문서 서식·조각
action-file-new_from_template = 템플릿으로 새 문서...
action-file-new_from_template-key = F
action-file-open_template_folder = 내 템플릿 폴더 열기
action-edit-insert_snippet_file = 스니펫 삽입...
action-edit-insert_snippet_file-key = P
templates-title_doc = 템플릿으로 새 문서
templates-title_snippet = 스니펫 삽입
templates-filter = 템플릿 찾기
templates-empty = 템플릿이 없습니다.
templates-use = 쓰기
templates-values_title = 템플릿 값 입력
templates-values_hint = 「{ $name }」에 넣을 값을 입력하세요. 비워 둔 항목은 {"{{"}이름{"}}"} 그대로 남습니다.
templates-values_hint_blocks = 「{ $name }」에 넣을 값을 입력하세요. 비워 둔 항목은 {"{{"}이름{"}}"} 그대로 남고, 비운 반복은 0번, 비운 조건은 거짓입니다.
templates-values_rows_hint = 한 줄에 한 항목, 필드는 탭 또는 |로 구분: { $fields }
templates-values_list_hint = 한 줄에 한 항목
templates-values_too_many = 「{ $name }」 항목은 { $max }개까지 넣을 수 있습니다.
templates-block_too_large = 결과가 1MB를 넘어 넣지 않았습니다. 항목 수나 값을 줄이세요.
templates-block_issues = 짝이 맞지 않는 블록 태그는 그대로 두었습니다: { $list }
templates-block_unclosed = { $line }행 { $tag }(닫는 태그 없음)
templates-block_stray = { $line }행 { $tag }(여는 태그 없음)
templates-block_too_deep = { $line }행 { $tag }(중첩이 너무 깊음)
templates-block_extra_else = { $line }행 { $tag }(else 중복)

## 선택한 글을 새 문서로
action-edit-extract_note = 선택한 텍스트를 새 문서로...
action-edit-extract_note-key = G
compose-title = 새 문서 이름
compose-default_name = 새 노트
compose-need_selection = 새 문서로 옮길 텍스트를 먼저 선택하세요.
compose-need_folder = 새 문서를 둘 폴더가 없습니다. 문서를 먼저 저장하거나 탐색기에서 폴더를 여세요.
compose-bad_name = 파일 이름으로 쓸 수 있는 글자가 없습니다.
compose-exists = 같은 이름의 문서가 이미 있습니다: { $path }
compose-changed = 선택한 텍스트가 바뀌어 옮기지 않았습니다. 다시 선택한 뒤 실행하세요.
compose-done = '{ $name }' 문서로 옮기고 링크로 바꿨습니다.

## 묶음 문서
bundle-error = { $path }: 번들 문서를 열 수 없습니다. { $message }

## 안내판
welcome-drop = 마크다운 파일을 여기로 끌어다 놓아도 열립니다.
action-explorer-cut = 잘라내기
action-explorer-cut-key = T
action-explorer-copy = 복사
action-explorer-copy-key = Y
action-explorer-paste = 붙여넣기
action-explorer-paste-key = P
action-explorer-copy_relative_path = 상대 경로 복사
action-explorer-copy_relative_path-key = R
action-explorer-collapse_all = 폴더 모두 접기
action-explorer-collapse_all-key = A
action-explorer-expand_all = 폴더 펼치기
action-explorer-expand_all-key = E
explorer-go_up = 상위 폴더
explorer-change_drive = 드라이브 바꾸기
explorer-this_pc = 내 컴퓨터
action-explorer-move_root_up = 위로 이동
action-explorer-move_root_up-key = K
action-explorer-move_root_down = 아래로 이동
action-explorer-move_root_down-key = W
action-explorer-pin_folder = 작업 폴더에 추가
action-explorer-pin_folder-key = S
action-explorer-link_document = 링크로 등록
action-explorer-link_document-key = L
font-installed = { $family } 글꼴을 현재 사용자 계정에 설치했습니다.
font-ask-title = 글꼴 설치
font-ask-instruction = { $family } 글꼴을 이 PC에 설치할까요?
font-ask-body = 이 글꼴은 한글이 영문 칸의 정확히 두 배라 표·괘선의 세로줄이 맞습니다. MDStudio 화면에는 이미 쓰이고 있지만, PC에 설치해 두면 내보낸 PDF·HTML·Word 문서와 다른 프로그램에서도 줄이 맞습니다. 현재 사용자 계정에만 설치하며 관리자 권한이 필요 없습니다.
font-ask-yes = 설치
font-ask-later = 나중에
font-ask-never = 다시 묻지 않음
font-install_failed = 글꼴을 설치하지 못했습니다: { $message }

tabs-save_all-outside = 외부에서 바뀐 문서 { $count }개는 저장하지 않았습니다. 그 탭을 선택하면 어떻게 할지 묻습니다.
files-recovered = 지난번에 저장하지 못하고 끝난 문서 { $count }개를 복구했습니다. 내용을 확인하고 저장하세요.
action-edit-insert_snippet_file-menu = 스니펫...

# 문서 열기·저장 보강(docs/94 H2·M3·M6·M7·L2·L6)
files-damaged-opened = { $name } — 읽을 수 없는 바이트가 있어 읽기 전용으로 열었습니다. 원본 파일에는 저장할 수 없고, 다른 이름으로 저장할 수 있습니다.
files-damaged-save_as_title = 다른 이름으로 저장
files-damaged-save_as_confirm = '{ $name }'에는 읽을 수 없는 바이트가 있습니다. 다른 이름으로 저장하면 그 자리가 대체 문자(�)로 바뀐 사본이 만들어집니다. 원본 파일은 그대로 남습니다. 계속할까요?
files-damaged-save_as_go = 계속
files-save_conflict-message = '{ $name }'이(가) 외부에서 바뀌었습니다. 지금 내용으로 덮어쓸까요?
files-save_conflict-overwrite = 덮어쓰기
files-save_conflict-reload = 다시 불러오기
files-save_conflict-reload_tip = 저장하지 않은 변경을 버리고 디스크 내용으로 다시 불러옵니다.
files-open-too_large = { $path }: 파일이 너무 커서 열 수 없습니다({ $max }MB 초과).
files-open-cancel = 열기 취소
files-open-mixed_eol = { $name } — 줄 끝(CRLF·LF)이 섞여 있습니다. 저장하면 { $eol }(으)로 통일됩니다.
files-save-converted_utf8 = 원래 인코딩({ $from })이 UTF-8로 바뀌어 저장되었습니다.
files-recovery-unsealed = 복구 사본을 암호화할 수 없어 만들지 못했습니다. 저장하지 않은 내용은 비정상 종료 때 복구되지 않습니다.
files-open-timeout = { $name } — 응답이 없어 열기를 중단했습니다. 잠시 뒤에 다시 열어 보세요.

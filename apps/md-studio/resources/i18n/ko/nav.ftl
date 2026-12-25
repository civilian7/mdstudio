# 묶음 J: 창·편집 그룹·링크·찾기 (src/area/groups.rs, src/nav_links.rs, src/find_panel.rs …)

menu-window = 창
menu-window-key = W
action-window-split_right = 탭 그룹을 오른쪽에 나누기
action-window-split_right-key = I
action-window-split_down = 탭 그룹을 아래에 나누기
action-window-split_down-key = D
action-window-move_to_other_group = 다른 그룹으로 이동
action-window-move_to_other_group-key = G
action-window-join_groups = 탭 그룹 합치기
action-window-join_groups-key = J
action-window-focus_next_group = 다음 그룹으로 이동
action-window-focus_next_group-key = N

nav-scope-needs_root = 탐색기에서 폴더를 열면 쓸 수 있습니다.

action-go-follow_link = 링크 따라가기
action-go-follow_link-key = G
nav-link-none = 커서 자리에 링크가 없습니다.
nav-link-blocked = 이 주소는 열지 않습니다: { $url }
nav-link-unsaved = 저장하지 않은 문서라 상대 경로를 풀 수 없습니다.
nav-link-missing = 「{ $name }」을(를) 찾지 못했습니다.
nav-link-outside = 문서 폴더 밖이나 네트워크 경로의 파일은 열지 않습니다: { $name }
nav-link-risky = 「{ $name }」은(는) 앱에서 바로 열지 않는 형식이라 폴더에서 보여 줍니다.
nav-link-folder = 「{ $name }」은(는) 폴더라 열지 않고 파일 관리자에서 보여 줍니다.
nav-link-no_anchor = 「{ $anchor }」 제목을 찾지 못했습니다.
nav-link-no_block = 「^{ $id }」 블록을 찾지 못했습니다.
nav-link-create_title = 문서 만들기
nav-link-create_body = 「{ $name }」 문서가 없습니다. 새로 만들까요?
    { $path }
nav-link-create_failed = 문서를 만들지 못했습니다: { $message }

nav-find-no_terms = 찾을 단어가 없습니다(연산자만 있음). 단어나 line:(…) 을 추가해 주세요.
nav-find-replace_with = 바꿀 내용
nav-find-replace_toggle = 바꾸기
nav-find-replace_preview = 미리보기…
nav-find-replace_one = 하나 바꾸기
nav-find-replace_one_tip = 커서 자리부터 다음 일치 하나를 바꿉니다(끝이면 처음부터).
nav-find-replace_first = 먼저 찾기를 실행해 주세요.
nav-find-replace_title = 찾은 내용 바꾸기
nav-find-replace_apply = 바꾸기
nav-find-replace_summary = 파일 { $files }개 · { $count }곳을 바꿉니다. 바꾸지 않을 줄은 체크를 끄세요.
nav-find-replace_undo_note = 파일을 탭으로 열어 수정합니다. 저장하지 않으며, 탭마다 Ctrl+Z 한 번으로 실행 취소할 수 있습니다.
nav-find-replaced = 파일 { $files }개에서 { $count }곳을 바꿨습니다(저장하지 않음).
nav-find-nothing_to_replace = 바꿀 곳이 없습니다.
nav-find-bad_pattern = 검색 패턴이 틀렸습니다: { $message }
nav-find-too_many = 파일이 너무 많습니다(최대 { $max }개). 찾는 범위를 줄여 주세요.
nav-find-more_hidden = … 그 밖에 { $count }줄(모두 바뀝니다)
nav-find-sort-found = 찾은 순서
nav-find-sort-path = 경로순
nav-find-sort-count = 일치 많은 순
nav-find-sort-tip = 결과 정렬 바꾸기
nav-find-collapse_all = 모두 접기
nav-find-expand_all = 모두 펼치기

action-view-context_bar = 미니 도구 모음
action-view-context_bar-key = T

nav-doclink-added = { $n }개 문서를 「{ $doc }」의 연결 문서로 등록했습니다.
nav-doclink-exists = 이미 연결되어 있습니다.
nav-doclink-self = 문서 자신은 연결할 수 없습니다.
nav-doclink-unsaved = 저장한 문서에서만 연결을 등록할 수 있습니다. 먼저 저장하세요.
nav-doclink-readonly = 읽기 전용 문서에는 연결을 등록할 수 없습니다.
nav-doclink-other_drive = 다른 드라이브의 문서는 상대 경로로 적을 수 없어 건너뜁니다: { $name }
nav-find-replace_tab_note = 열려 있는 탭 { $files }개는 편집기에서 바꿉니다. 저장하지 않으며, 탭마다 Ctrl+Z 한 번으로 실행 취소할 수 있습니다.
nav-find-replace_disk_note = 열려 있지 않은 파일 { $files }개는 디스크에 바로 저장합니다. 이 변경은 실행 취소할 수 없습니다.
nav-find-replace_left_out = 파일 { $count }개는 목록에서 뺐습니다(읽지 못했거나, 손상되었거나, UTF-8이 아닌 문서).
nav-find-replaced_disk = 파일 { $files }개에서 { $count }곳을 바꿨습니다(디스크에 저장 { $disk }개 · 열린 탭 { $tabs }개는 저장하지 않음).
nav-find-replace_skipped = 파일 { $count }개는 건너뛰었습니다(읽기 실패 · 읽기 전용 · 손상되었거나 UTF-8이 아닌 문서 · 그새 바뀐 파일).

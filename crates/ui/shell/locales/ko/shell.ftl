## lumi-shell 공통 문구. 키 규칙은 crates/core/i18n/README.md (점 → -, 마디 안은 _).

# 표준 메뉴
menu-file = 파일
menu-edit = 편집
menu-view = 보기
menu-view-tool_windows = 도구 창
menu-view-appearance = 모양
menu-view-language = 언어
menu-help = 도움말

# 표준 명령 (action.<ID>)
action-app-command_palette = 명령 팔레트...
action-app-settings = 설정...
action-app-quit = 종료
action-app-toggle_theme = 테마 전환
action-app-theme-dark = 다크
action-app-theme-light = 라이트
action-app-switch_language = 언어 전환
action-app-language-ko = 한국어
action-app-language-en = English
action-view-zoom_in = 글꼴 크게
action-view-zoom_out = 글꼴 작게
action-view-zoom_reset = 글꼴 크기 기본값으로
action-app-about = 프로그램 정보...

# 셸 화면
shell-palette-placeholder = 명령 이름이나 ID를 입력하세요
shell-palette-empty = 맞는 명령이 없습니다
shell-palette-close = 닫기
shell-palette-count = 명령 { $count }개 · ↑↓ 이동 · Enter 실행 · Esc 닫기
shell-palette-recent = 최근 사용
shell-palette-other = 기타
shell-palette-sort = 정렬
shell-palette-sort-recommended = 추천
shell-palette-sort-group = 기능별
shell-palette-sort-name = 이름순
shell-palette-sort-tip = 정렬 방식 바꾸기
shell-status-ready = 준비
shell-tool_window-hide = 숨기기
shell-tool_window-close_tab = 탭 닫기
shell-tool_window-tab_aria = { $name } — Alt+←/→ 로 순서 바꾸기
shell-settings-memory_only = 설정이 메모리에만 있어 열 파일이 없습니다.
shell-settings-categories = 설정 범주
shell-window-recovered = 창을 현재 화면으로 옮겼습니다.
shell-about-title = 프로그램 정보
shell-about-history = 버전 히스토리
shell-about-version = 버전
shell-about-copy_tip = 클릭해서 복사
shell-about-copied = 버전 정보를 복사했습니다.
shell-about-edition = 에디션
shell-about-license_holder = 라이선스 보유자
shell-about-notices = 오픈소스 고지

# 메뉴 접근 키(Alt+글자, 열린 메뉴에서 글자). 이름에 그 글자가 있으면 밑줄, 없으면 "(X)"를 붙인다.
menu-file-key = F
menu-edit-key = E
menu-view-key = V
menu-view-tool_windows-key = T
menu-view-appearance-key = A
menu-view-language-key = L
menu-help-key = H
action-app-command_palette-key = P
action-app-settings-key = S
action-app-quit-key = X
action-app-toggle_theme-key = T
action-app-theme-dark-key = D
action-app-theme-light-key = L
action-app-switch_language-key = S
action-app-language-ko-key = K
action-app-language-en-key = E
action-view-zoom_in-key = I
action-view-zoom_out-key = O
action-view-zoom_reset-key = R
action-app-about-key = A
action-view-toggle_toolbar = 주 도구 모음
action-view-toggle_toolbar-key = B
action-toolbar-customize = 도구 모음 사용자 지정...
action-toolbar-customize-key = B
action-toolbar-reset = 도구 모음 기본값으로 되돌리기
shell-toolbar-menu-reset = 기본값으로 되돌리기
shell-toolbar-menu-reset-key = R
shell-toolbar-menu-customize = 사용자 지정...
shell-toolbar-menu-customize-key = C
shell-toolbar-menu-hide = 도구 모음 숨기기
shell-toolbar-menu-hide-key = H
shell-toolbar-menu-show = 도구 모음 표시
shell-toolbar-menu-show-key = S
shell-toolbar-dialog-up = 위로
shell-toolbar-dialog-down = 아래로
shell-toolbar-dialog-reset = 기본값으로
shell-toolbar-menu-more = 더 추가
shell-toolbar-menu-more-key = A
shell-toolbar-group-added = 추가한 명령
shell-toolbar-only = 도구 모음
shell-toolbar-overflow = 더 보기
shell-toolbar-dialog-find = 명령 찾기
shell-toolbar-dialog-commands = 명령(메뉴별)
shell-toolbar-dialog-toolbar = 도구 모음 버튼
shell-toolbar-dialog-none = 찾는 명령 없음
shell-buttons-page = 도구 모음·버튼
shell-buttons-tab-toolbar = 주 도구 모음
shell-buttons-tab-editor_toolbar = 편집기 도구 모음
shell-buttons-tab-activity = 활동 바
shell-buttons-tab-statusbar = 상태 표시줄
shell-search-placeholder = 명령 찾기
# 공용 목록 키(list_keys, docs/32 동작 묶음 B). 단축키 설정 대화상자·문맥 메뉴 키캡에 보인다.
action-list-select_prev = 목록: 위로
action-list-select_next = 목록: 아래로
action-list-extend_prev = 목록: 위로 선택 확장
action-list-extend_next = 목록: 아래로 선택 확장
action-list-page_up = 목록: 한 화면 위
action-list-page_down = 목록: 한 화면 아래
action-list-first = 목록: 처음
action-list-last = 목록: 끝
action-list-activate = 목록: 열기·실행
action-list-activate_alt = 목록: 다른 실행(바로 삽입)
action-list-preview = 목록: 미리 보기
action-list-delete = 목록: 삭제
action-list-select_all = 목록: 모두 선택
action-list-copy = 목록: 복사
action-list-collapse = 목록: 접기
action-list-expand = 목록: 펼치기
action-list-cancel = 목록: 나가기(편집기로)
action-list-focus_search = 목록: 검색란으로

# 단축키 파일 경고(keymap.toml 을 읽을 때 뺀 항목, docs/32 대화상자 11.5 마무리)
shell-keymap-unknown_id = 모르는 명령 ID: { $id }
shell-keymap-bad_key = { $id }: 해석할 수 없는 키 { $key }
shell-keymap-reserved = { $id }: 예약 키 { $key } ({ $reason })

# 도구 창 도킹(docs/34)
action-view-reset_layout = 기본 배치로 되돌리기
action-view-reset_layout-key = S
action-view-lock_layout = 배치 잠금
action-view-lock_layout-key = K

# 도구 창 도킹 D3·D4(docs/34): 도구 창 띠·도크 열기/닫기·패널 옮기기·숨기기·최대화
action-view-activity_bar = 활동 바
action-view-activity_bar-key = W
action-view-dock-left = 왼쪽 도구 창
action-view-dock-left-key = E
action-view-dock-right = 오른쪽 도구 창
action-view-dock-right-key = G
action-view-dock-bottom = 아래 도구 창
action-view-dock-bottom-key = M
menu-view-tool_windows-move = 패널 옮기기
menu-view-tool_windows-move-key = V
action-view-dock-move_left = 왼쪽 도크로 옮기기
action-view-dock-move_left-key = L
action-view-dock-move_right = 오른쪽 도크로 옮기기
action-view-dock-move_right-key = R
action-view-dock-move_bottom = 아래 도크로 옮기기
action-view-dock-move_bottom-key = B
action-view-dock-move_top = 문서 영역 위로 옮기기
action-view-dock-move_top-key = T
action-view-dock-hide = 패널 숨기기
action-view-dock-hide-key = I
action-view-dock-zoom = 패널 최대화
action-view-dock-zoom-key = Z

# 제목 표시줄 버전 칩
shell-version-tip = 버전 { $version }
shell-version-tip_update = 새 버전 { $version } 사용 가능 — 클릭하면 업데이트 확인
# 제목 표시줄 언어 단추(툴팁·접근성 이름)
shell-title-language = 언어: { $name }
action-view-statusbar = 상태 표시줄
action-view-statusbar-key = S
action-view-statusbar_customize = 상태 표시줄 사용자 지정...
action-view-statusbar_customize-key = S
shell-statusbar-customize = 사용자 지정...
shell-statusbar-chip_aria = { $name } — Alt+←/→ 로 순서 바꾸기
shell-activity-item_aria = { $name } — Alt+↑/↓ 로 순서 바꾸기
shell-statusbar-group-0 = 왼쪽
shell-statusbar-group-1 = 편집기
shell-statusbar-group-2 = 실행
shell-statusbar-reset = 기본값으로 되돌리기
shell-activity-menu-up = 위로 이동
shell-activity-menu-up-key = U
shell-activity-menu-down = 아래로 이동
shell-activity-menu-down-key = D
action-view-activity_bar_customize = 활동 바 사용자 지정...
action-view-activity_bar_customize-key = W
shell-activity-menu-customize = 사용자 지정...
shell-activity-menu-customize-key = C
shell-activity-dialog-bar = 활동 바 버튼
shell-editor_toolbar-dialog-bar = 편집기 도구 모음 버튼
shell-activity-menu-reset = 기본값으로 되돌리기
shell-activity-menu-reset-key = R
shell-activity-menu-hide = 활동 바 숨기기
shell-activity-menu-hide-key = H
shell-activity-overflow = 더 보기
shell-activity-label = 활동 바
shell-toolbar-elsewhere-tab = 탭 도구 모음에 있음
shell-toolbar-elsewhere-activity = 활동 바에 있음
shell-toolbar-elsewhere-main = 주 도구 모음에 있음

# 표준 메시지 상자 단추(msgbox.rs, Windows MessageBox 관례). `&` 다음 글자가 접근 키다.
msgbox-ok = 확인
msgbox-cancel = 취소
msgbox-yes = 예(&Y)
msgbox-no = 아니요(&N)
msgbox-retry = 다시 시도(&R)
msgbox-ignore = 무시(&I)
msgbox-close = 닫기
msgbox-countdown_tip = 다시 누르면 실행합니다
msgbox-more = 자세히 보기
msgbox-less = 간단히 보기
msgbox-copy = 복사
msgbox-dont_ask = 다시 묻지 않기
msgbox-timeout_tip = 시간이 다 되면 이 버튼을 자동으로 누릅니다
# 공용 도움말 창(help_window)
shell-help-search = 모든 페이지에서 찾기
shell-help-no_match = 찾은 페이지가 없습니다.
shell-update_card-title = 새 버전이 있습니다
shell-update_card-notes = 업데이트 내용
shell-update_card-update = 업데이트
shell-update_card-later = 보류
shell-update_card-later_tip = 카드를 닫습니다. 제목 표시줄 버전 표시를 눌러 다시 열 수 있습니다
shell-update_card-skip = 건너뛰기
shell-update_card-skip_tip = 이 버전은 다시 알리지 않습니다
shell-update_card-skipped_tip = 이미 건너뛴 버전입니다
shell-update_card-full_notes = 릴리스 노트 전체 보기

# macOS 앱 메뉴(메뉴 막대 맨 앞, mac_menu.rs)
shell-macos-about = { $app }에 관하여
shell-macos-services = 서비스
shell-macos-hide = { $app } 가리기
shell-macos-hide_others = 기타 가리기
shell-macos-show_all = 모두 보기
shell-macos-quit = { $app } 종료

## 묶음 K: 그림 넣기 창(자르기·크기)·웹 그림 다운로드·HTML 표 편집·아래한글 가져오기·설정 「파일·그림·인쇄」.
## 원본 LumiMD.ImageForm·CropImage·WebImages·TableHtml·HwpDoc·Settings.Ui. 키 규칙은 crates/core/i18n/README.md.

action-insert-download_images = 웹 그림 다운로드
action-insert-download_images-key = W
action-file-import_hwp = 문서 가져오기(아래한글·Word·Excel·PDF)...
action-file-import_hwp-key = J

mdmedia-youtube-alt = 유튜브 영상

## 그림 넣기 창
ins-imgform-title = 그림 넣기
ins-imgform-alt = 보여줄 텍스트
ins-imgform-alt_placeholder = 그림을 표시할 수 없을 때 대신 보이는 텍스트 (비우면 파일 이름)
ins-imgform-open = 그림 파일 열기
ins-imgform-select_all = 그림 전체를 선택합니다. 모서리를 끌어 줄일 수 있습니다.
ins-imgform-clear = 선택 해제
ins-imgform-crop = 선택 영역만 남기고 잘라냅니다.
ins-imgform-ratio = 비율 유지
ins-imgform-resize = 입력한 크기로 그림 크기를 바꿉니다.
ins-imgform-revert = 변경 내용을 모두 취소하고 원본으로 되돌립니다.
ins-imgform-read_failed = 파일을 읽지 못했습니다: { $message }
ins-imgform-missing = 파일이 없습니다: { $path }
ins-imgform-not_image = 이 파일은 그림으로 읽지 못했습니다. 형식을 확인하세요.
ins-imgform-bad_size = 크기는 1~{ $max } 사이의 정수여야 합니다.
ins-imgform-edit_failed = 편집하지 못했습니다: { $message }

## 웹 그림 다운로드
mdmedia-web-nothing = 본문에 웹 주소로 걸린 그림이 없습니다.
mdmedia-web-save_first = 문서를 먼저 저장해야 그림을 저장할 폴더가 정해집니다.
mdmedia-web-downloading = 그림 { $count }개를 다운로드하는 중…
mdmedia-web-none_saved = 그림 { $total }개를 하나도 다운로드하지 못했습니다. 웹 주소 그대로 두었습니다.
mdmedia-web-saved = 그림 { $count }개를 「{ $folder }」 폴더에 저장했습니다.
mdmedia-web-partial = 그림 { $total }개 중 { $count }개를 「{ $folder }」 폴더에 저장했습니다. 나머지는 웹 주소 그대로 두었습니다.
mdmedia-web-limit_skipped = 상한을 넘은 그림 { $count }개는 건너뛰었습니다(한 번에 { $max }개, 한 장에 { $image_mb }MB, 합계 { $total_mb }MB까지). 웹 주소 그대로 두었습니다.

## HTML 표 편집
mdmedia-thtml-title = HTML 표 편집
mdmedia-thtml-nested = 표 안에 또 표가 있어 표 편집으로 열 수 없습니다.
mdmedia-thtml-caption = <caption>이 있어 표 편집으로 열 수 없습니다.
mdmedia-thtml-tfoot = <tfoot>이 있어 표 편집으로 열 수 없습니다.
mdmedia-thtml-multi_tbody = <tbody>가 둘 이상이라 표 편집으로 열 수 없습니다.
mdmedia-thtml-outside_row = <tr> 밖에 셀이 있어 표 편집으로 열 수 없습니다.
mdmedia-thtml-unclosed = <{ $tag }>가 닫히지 않았습니다.
mdmedia-thtml-span_large = 셀 병합이 너무 커서({ $max }셀 넘음) 표 편집으로 열 수 없습니다.
mdmedia-thtml-grid_large = 표가 너무 커서({ $max }셀 넘음) 표 편집으로 열 수 없습니다.
mdmedia-thtml-no_rows = 표에서 줄을 찾지 못했습니다.
mdmedia-thtml-fix_manually = 직접 수정하세요: { $reason }
mdmedia-thtml-merge_title = 셀 병합
mdmedia-thtml-merge_lost = 병합하면 왼쪽 위 셀의 내용만 남고 나머지는 사라집니다. 병합할까요?
mdmedia-thtml-already_merged = 병합할 자리에 이미 병합된 셀이 있습니다. 먼저 병합을 해제하세요.
mdmedia-thtml-not_merged = 병합된 셀이 아닙니다.
mdmedia-thtml-select_first = 두 셀 이상이어야 병합할 수 있습니다.
mdmedia-thtml-edge = 표 끝이라 더 병합할 셀이 없습니다.
mdmedia-thtml-merge = 셀 병합
mdmedia-thtml-split = 병합 해제
mdmedia-thtml-width = { $col }열 폭
mdmedia-thtml-head_row = 첫 줄 머리글
mdmedia-thtml-to_markdown = 마크다운 표로 바꾸기
mdmedia-thtml-to_md_warn = 마크다운 표로 바꾸면 열 폭이 없어지고 되돌릴 수 없습니다.
mdmedia-thtml-covered = 병합된 셀에 덮인 자리입니다. 병합을 해제한 뒤 수정하세요.
mdmedia-thtml-structure_locked = 병합된 셀이 있어 행·열을 옮길 수 없습니다. 먼저 병합을 해제하세요.
mdmedia-thtml-merged_cells = 병합된 셀이 있어 마크다운 표로 바꿀 수 없습니다. 파이프 표에는 병합 문법이 없습니다.
mdmedia-thtml-converted_md = 마크다운 표로 바꿨습니다.
mdmedia-thtml-edited = HTML 표를 수정했습니다.

## 아래한글 가져오기
mdmedia-hwp-filter = 문서(아래한글·Word·Excel·PDF)
mdmedia-hwp-read_failed = 파일을 읽지 못했습니다: { $message }
mdmedia-hwp-legacy = 구형 .hwp(바이너리)는 열 수 없습니다. 아래한글에서 .hwpx로 저장한 뒤 가져오세요.
mdmedia-hwp-not_hwpx = HWPX 문서가 아닙니다.
mdmedia-hwp-tab_open = 「{ $name }」이 열려 있습니다. 탭을 닫거나 다른 이름을 선택하세요.
mdmedia-hwp-converting = 마크다운으로 바꾸는 중…
mdmedia-hwp-done = 가져왔습니다.
mdmedia-hwp-done_images = 가져왔습니다. 그림 { $count }개는 「{ $folder }」 폴더에 있습니다.
mdmedia-hwp-images_skipped = 「{ $name }」: 그림 { $count }개를 건너뛰었습니다. 문서 하나에서 그림은 { $max }개, 한 장에 { $image_mb }MB, 합계 { $total_mb }MB까지만 가져옵니다.
mdmedia-hwp-failed = 가져오지 못했습니다: { $message }
mdmedia-hwp-failed_file = 「{ $name }」을(를) 가져오지 못했습니다: { $message }
mdmedia-hwp-batch_converting = 문서 { $count }개를 마크다운으로 바꾸는 중…
mdmedia-hwp-batch_done = 문서 { $count }개를 마크다운으로 바꿔 열었습니다.
mdmedia-hwp-batch_partial = 문서 { $ok }개를 바꿔 열었습니다. { $skipped }개는 열지 못했습니다.
## 파일 > 열기 대화상자 필터(열기·가져오기 통합)
doc-open_filter-all = 지원하는 모든 문서
doc-open_filter-markdown = 마크다운 문서
doc-open_filter-import = 가져올 수 있는 문서(아래한글·Word·Excel·PDF …)

## 설정 「파일·그림」
mdmedia-page = 파일·그림
mdmedia-image-section = 그림
mdmedia-image-paste_download = 붙여넣은 텍스트의 웹 그림을 문서 옆에 다운로드
mdmedia-image-alt = 대체 텍스트
mdmedia-image-prefix = 그림 이름 접두어
mdmedia-export-math = 내보내기 수식
mdmedia-export-math_image = 그림(조판)
mdmedia-export-math_tex = 원문 TeX
mdmedia-lib-section = 폴더
mdmedia-lib-docs_folder = 기본 문서 폴더
mdmedia-lib-docs_placeholder = 비우면 지난번 폴더
mdmedia-lib-docs_missing = 없는 폴더입니다.
mdmedia-lib-recent_max = 최근 파일 개수
mdmedia-lib-config_folder = 설정 폴더
mdmedia-lib-mode_portable = 포터블
mdmedia-lib-mode_installed = 설치형
mdmedia-lib-open_folder = 폴더 열기
mdmedia-lib-switch_to = { $mode }으로 바꾸기
mdmedia-lib-switch_hint = 설정·내 템플릿을 두는 자리를 바꿉니다. 포터블은 프로그램 옆 config 폴더, 설치형은 사용자별 설정 폴더입니다.
mdmedia-lib-switch_confirm = 사용자 파일을 { $mode } 자리로 복사합니다. 현재 자리의 파일은 삭제하지 않고, 새 자리에 이미 있는 파일은 덮지 않습니다. 바뀐 자리는 다음에 시작할 때부터 씁니다.
mdmedia-lib-switch_done = { $mode }으로 바꿨습니다 — 다음에 시작할 때부터 { $path } 를 씁니다.
mdmedia-lib-switch_failed = 사용자 폴더를 옮기지 못했습니다: { $message }
mdmedia-lib-switch_system = Program Files 아래 설치본은 포터블로 바꿀 수 없습니다.
mdmedia-lib-switch_overridden = 설정 자리를 { $name }(으)로 정해 두어 바꿀 수 없습니다.
mdmedia-lib-switch_no_exe = 프로그램 자리를 알 수 없어 바꿀 수 없습니다.
mdmedia-lib-marker_note = 이 파일이 있으면 MDStudio가 설정을 옆 config 폴더에 둡니다(포터블).
mdmedia-diag-section = 진단
mdmedia-diag-level = 로그 수준
mdmedia-diag-log_days = 로그 보관 일수
mdmedia-diag-next_run = 진단 설정은 다음 실행부터 적용됩니다.

## 설정 > 외부 도구(2026-11-07 설정 대화상자 쪽으로)
action-tools-external = 외부 도구...
action-tools-external-key = X
mdtools-title = 외부 도구
mdtools-status = 상태
mdtools-pandoc-summary = Word·ODT·EPUB 내보내기에 씁니다.
mdtools-pandoc-path = 경로
mdtools-pandoc-auto = 비우면 자동으로 찾기
mdtools-pandoc-found = { $version } — { $path }
mdtools-pandoc-found_nover = 찾음 — { $path }
mdtools-pandoc-missing = 찾지 못했습니다.
mdtools-pandoc-bad_path = pandoc 실행 파일이 아닙니다.
mdtools-pandoc-install = 설치 안내 열기
mdtools-pandoc-download = 다운로드
mdtools-pandoc-download_tip = 공식 릴리스에서 약 { $mb }MB를 다운로드해 SHA-256 을 맞춰 본 뒤 설치합니다.
mdtools-pandoc-download_confirm = Pandoc { $version }을(를) GitHub 공식 릴리스에서 다운로드합니다(약 { $mb }MB, 풀면 약 220MB). 릴리스에 적힌 SHA-256과 같을 때만 설치합니다.
mdtools-pandoc-downloading = 다운로드하는 중… { $got } / { $total } MB
mdtools-pandoc-already = 이미 다운로드 중입니다.
mdtools-pandoc-no_package = 이 운영체제에서 다운로드할 Pandoc 파일이 정해져 있지 않습니다 — 설치 안내를 여세요.
mdtools-pandoc-no_hash = 확인할 해시(SHA-256)가 없어 다운로드하지 않습니다.
mdtools-pandoc-no_data_dir = 데이터 폴더가 없어 다운로드할 자리가 없습니다.
mdtools-pandoc-download_failed = 다운로드하지 못했습니다: { $message }
mdtools-pandoc-hash_mismatch = 다운로드한 파일이 배포된 파일과 다릅니다(SHA-256 불일치). 설치하지 않았습니다.
mdtools-pandoc-install_failed = 설치에 실패했습니다: { $message }
mdtools-pandoc-main_missing = 다운로드했지만 pandoc 실행 파일이 없습니다 — 배포 파일이 바뀐 것으로 보입니다.
mdtools-pandoc-remove = 삭제
mdtools-pandoc-remove_confirm = 다운로드해 둔 Pandoc을 삭제합니다(약 220MB). 직접 설치한 Pandoc은 그대로 둡니다.
mdtools-pandoc-check_latest = 새 버전 확인
mdtools-pandoc-checking = 새 버전을 확인하는 중…
mdtools-pandoc-latest_newer = 새 버전 { $version } 이(가) 있습니다.
mdtools-pandoc-latest_same = 최신 버전입니다({ $version }).
mdtools-pandoc-latest_failed = 새 버전을 확인하지 못했습니다. 네트워크 연결을 확인하세요.
mdtools-pandoc-latest_no_asset = 새 버전 { $version } 에는 이 프로그램이 다운로드할 파일이 아직 없습니다.
mdtools-pandoc-latest_bad_url = 새 버전의 다운로드 주소가 올바르지 않습니다.
mdtools-pandoc-latest_no_hash = 새 버전 { $version } 에는 파일을 확인할 해시(SHA-256)가 없어 다운로드하지 않습니다.
mdtools-pandoc-download_latest = 새 버전 다운로드
mdtools-pandoc-download_latest_confirm = Pandoc { $version }을(를) GitHub 공식 릴리스에서 다운로드합니다. 릴리스에 적힌 SHA-256과 같을 때만 설치합니다.
mdtools-pandoc-resumable = 다운로드하다 만 파일 { $mb }MB가 있습니다 — 다운로드를 클릭하면 이어서 다운로드합니다.
mdtools-pandoc-stop = 중지
mdtools-pandoc-stopped = 중지했습니다. 다시 클릭하면 받은 데서부터 이어서 다운로드합니다.

## 도구 > 외부 프로그램(src/programs.rs)
menu-tools-programs = 외부 프로그램
menu-tools-programs-key = P
action-tools-programs = 외부 프로그램 설정...
action-tools-programs-key = C
action-tools-programs_first = 외부 프로그램 설정...
action-tools-programs_first-key = P
action-tools-program_stop = 실행 중지
action-tools-program_stop-key = T
action-tools-program_1 = 외부 프로그램 1
action-tools-program_2 = 외부 프로그램 2
action-tools-program_3 = 외부 프로그램 3
action-tools-program_4 = 외부 프로그램 4
action-tools-program_5 = 외부 프로그램 5
action-tools-program_6 = 외부 프로그램 6
action-tools-program_7 = 외부 프로그램 7
action-tools-program_8 = 외부 프로그램 8
action-tools-program_9 = 외부 프로그램 9
action-tools-program_10 = 외부 프로그램 10
action-tools-program_11 = 외부 프로그램 11
action-tools-program_12 = 외부 프로그램 12
action-tools-program_13 = 외부 프로그램 13
action-tools-program_14 = 외부 프로그램 14
action-tools-program_15 = 외부 프로그램 15
action-tools-program_16 = 외부 프로그램 16
action-tools-program_17 = 외부 프로그램 17
action-tools-program_18 = 외부 프로그램 18
action-tools-program_19 = 외부 프로그램 19
action-tools-program_20 = 외부 프로그램 20
programs-palette = 외부 프로그램: { $name }
programs-unnamed = (이름 없음)
programs-new_name = 새 프로그램

## 설정 창
programs-title = 외부 프로그램
programs-empty = 등록한 프로그램이 없습니다. [추가]를 눌러 등록합니다.
programs-pick_hint = 왼쪽 목록에서 프로그램을 선택하거나 [추가]를 누릅니다.
programs-add = 추가
programs-remove = 삭제
programs-up = 위로
programs-down = 아래로
programs-field-name = 이름
programs-field-program = 프로그램
programs-field-args = 인자
programs-field-folder = 작업 폴더
programs-field-output = 출력
programs-field-save_first = 실행 전에 현재 문서 저장
programs-args_placeholder = 예: $(FilePath)
programs-folder_placeholder = 비우면 문서 폴더
programs-macro = 매크로
programs-pick_program = 실행할 프로그램 선택
programs-output-none = 받지 않음
programs-output-messages = 메시지 창
programs-output-new_document = 새 문서
programs-output_hint = 출력은 1MB까지 받고, { $seconds }초가 지나면 프로그램을 끝냅니다.
programs-hint = 셸을 거치지 않고 실행합니다. 목록 순서대로 「외부 프로그램 1」~「외부 프로그램 20」 명령이 되고, 단축키 설정에서 키를 지정할 수 있습니다.

## 매크로 설명
programs-macro-file_path = 현재 문서의 전체 경로
programs-macro-file_dir = 현재 문서의 폴더
programs-macro-file_name = 현재 문서의 파일 이름
programs-macro-file_base = 확장자를 뺀 파일 이름
programs-macro-sel_text = 선택한 텍스트
programs-macro-line = 커서 줄 번호
programs-macro-column = 커서 칸 번호
programs-macro-workspace_dir = 탐색기 작업 폴더

## 실행
programs-confirm-title = 외부 프로그램 실행
programs-confirm-body = 「{ $name }」은(는) 이 창에서 확인한 적이 없는 항목입니다. 아래 명령을 실행할까요?

    { $detail }
programs-busy = 「{ $name }」의 출력을 받는 중입니다. 끝난 뒤 다시 실행하거나 [실행 중지]를 누릅니다.
programs-no_output = 「{ $name }」의 출력이 없습니다.
programs-log-start = ▶ { $name }: { $command }
programs-log-end = ■ { $name } 끝(종료 코드 { $code })
programs-log-timeout = ■ { $name }: { $seconds }초가 지나 끝냈습니다.
programs-log-cancelled = ■ { $name }: 실행을 중지했습니다.
programs-log-truncated = 출력이 { $size }KB를 넘어 뒷부분을 버렸습니다.

## 오류
programs-err-title = 「{ $name }」을(를) 실행하지 못했습니다: { $message }
programs-err-full = 프로그램은 { $count }개까지 등록할 수 있습니다.
programs-err-no_program = 실행 파일을 지정하세요.
programs-err-not_absolute = 실행 파일은 전체 경로로 지정하세요: { $path }
programs-err-network = 네트워크 경로의 프로그램은 실행하지 않습니다: { $path }
programs-err-missing = 실행 파일이 없습니다: { $path }
programs-err-not_exe = .exe 프로그램만 등록할 수 있습니다(배치·스크립트 파일은 셸을 거치므로 받지 않음): { $path }
programs-err-not_exec_bit = 실행 권한이 있는 파일이나 .app 앱만 등록할 수 있습니다(스크립트는 chmod +x): { $path }
programs-err-bundle = 앱 묶음에서 실행 파일을 찾지 못했습니다: { $path }
programs-err-unknown_macro = 모르는 매크로입니다: { $name }
programs-err-unclosed = 매크로의 괄호가 닫히지 않았습니다.
programs-err-quote = 인자의 따옴표가 닫히지 않았습니다.
programs-err-needs_file = { $name }은(는) 저장한 문서가 있어야 합니다.
programs-err-needs_doc = { $name }은(는) 열린 문서가 있어야 합니다.
programs-err-needs_workspace = 탐색기에 작업 폴더가 없습니다.
programs-err-shell_chars = { $name }의 값에 특수 문자가 있어 셸·스크립트 프로그램에 넘기지 않습니다.
programs-err-option = { $name }의 값이 -로 시작해 옵션으로 읽힐 수 있어 실행하지 않습니다.
programs-err-too_long = 명령 줄이 너무 깁니다.
programs-err-folder = 작업 폴더가 없습니다: { $path }

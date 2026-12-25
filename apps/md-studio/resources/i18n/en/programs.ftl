## Tools > External Programs (src/programs.rs)
menu-tools-programs = External Programs
menu-tools-programs-key = P
action-tools-programs = Configure External Programs...
action-tools-programs-key = C
action-tools-programs_first = Configure External Programs...
action-tools-programs_first-key = P
action-tools-program_stop = Stop Running Program
action-tools-program_stop-key = T
action-tools-program_1 = External Program 1
action-tools-program_2 = External Program 2
action-tools-program_3 = External Program 3
action-tools-program_4 = External Program 4
action-tools-program_5 = External Program 5
action-tools-program_6 = External Program 6
action-tools-program_7 = External Program 7
action-tools-program_8 = External Program 8
action-tools-program_9 = External Program 9
action-tools-program_10 = External Program 10
action-tools-program_11 = External Program 11
action-tools-program_12 = External Program 12
action-tools-program_13 = External Program 13
action-tools-program_14 = External Program 14
action-tools-program_15 = External Program 15
action-tools-program_16 = External Program 16
action-tools-program_17 = External Program 17
action-tools-program_18 = External Program 18
action-tools-program_19 = External Program 19
action-tools-program_20 = External Program 20
programs-palette = External Program: { $name }
programs-unnamed = (unnamed)
programs-new_name = New Program

## Dialog
programs-title = External Programs
programs-empty = No programs yet. Click [Add] to register one.
programs-pick_hint = Select a program in the list or click [Add].
programs-add = Add
programs-remove = Delete
programs-up = Up
programs-down = Down
programs-field-name = Name
programs-field-program = Program
programs-field-args = Arguments
programs-field-folder = Working folder
programs-field-output = Output
programs-field-save_first = Save the current document before running
programs-args_placeholder = e.g. $(FilePath)
programs-folder_placeholder = Empty = document folder
programs-macro = Macro
programs-pick_program = Select the program to run
programs-output-none = Don't capture
programs-output-messages = Messages window
programs-output-new_document = New document
programs-output_hint = Up to 1 MB of output is captured; the program is ended after { $seconds } seconds.
programs-hint = Programs run without a shell. In list order they become the commands "External Program 1" to "External Program 20", which you can bind to keys in the shortcut settings.

## Macros
programs-macro-file_path = Full path of the current document
programs-macro-file_dir = Folder of the current document
programs-macro-file_name = File name of the current document
programs-macro-file_base = File name without extension
programs-macro-sel_text = Selected text
programs-macro-line = Caret line number
programs-macro-column = Caret column number
programs-macro-workspace_dir = Explorer work folder

## Running
programs-confirm-title = Run External Program
programs-confirm-body = "{ $name }" has not been confirmed in the External Programs dialog. Run the command below?

    { $detail }
programs-busy = Still capturing the output of "{ $name }". Run again when it finishes, or click [Stop Running Program].
programs-no_output = "{ $name }" produced no output.
programs-log-start = ▶ { $name }: { $command }
programs-log-end = ■ { $name } finished (exit code { $code })
programs-log-timeout = ■ { $name }: ended after { $seconds } seconds.
programs-log-cancelled = ■ { $name }: stopped.
programs-log-truncated = Output exceeded { $size } KB; the rest was dropped.

## Errors
programs-err-title = Could not run "{ $name }": { $message }
programs-err-full = You can register up to { $count } programs.
programs-err-no_program = Specify the program file.
programs-err-not_absolute = Specify the program with a full path: { $path }
programs-err-network = Programs on network paths are not run: { $path }
programs-err-missing = The program file does not exist: { $path }
programs-err-not_exe = Only .exe programs can be registered (batch and script files run through a shell): { $path }
programs-err-not_exec_bit = Only files with execute permission or .app applications can be registered (for a script, chmod +x): { $path }
programs-err-bundle = Could not find the executable inside the application bundle: { $path }
programs-err-unknown_macro = Unknown macro: { $name }
programs-err-unclosed = A macro's parenthesis is not closed.
programs-err-quote = A quotation mark in the arguments is not closed.
programs-err-needs_file = { $name } needs a saved document.
programs-err-needs_doc = { $name } needs an open document.
programs-err-needs_workspace = The explorer has no work folder.
programs-err-shell_chars = The value of { $name } has special characters, so it is not passed to a shell or script program.
programs-err-option = The value of { $name } starts with - and could be read as an option, so the program was not run.
programs-err-too_long = The command line is too long.
programs-err-folder = The working folder does not exist: { $path }

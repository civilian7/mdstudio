## MDStudio files, history (bundle C).

## Explorer
explorer-new_file_name = New Document
explorer-new_folder_name = New Folder
explorer-error-io = { $name }: { $message }
action-explorer-new_file = New File...
action-explorer-new_file-key = N
action-explorer-new_folder = New Folder...
action-explorer-new_folder-key = F
action-explorer-open = Open
action-explorer-open-key = O
action-explorer-rename = Rename...
action-explorer-rename-key = M
action-explorer-copy_path = Copy Path
action-explorer-copy_path-key = C
action-explorer-reveal = Reveal in File Explorer
action-explorer-reveal-key = X
action-explorer-toggle_hidden = Show Hidden Files
action-explorer-toggle_hidden-key = H
action-explorer-remove_root = Remove from Workspace
action-explorer-remove_root-key = R
action-explorer-delete = Move to Recycle Bin...
action-explorer-delete-key = T

## Name rules
files-name-empty = Enter a name.
files-name-separator = A name cannot contain \ or /.
files-name-bad_char = The name contains a character that is not allowed ( : * ? " < > | ).
files-name-reserved = Device names (CON, NUL, COM1, ...) cannot be used.
files-name-trailing_dot = A name cannot end with a period or a space.
files-name-dots = . and .. cannot be used as names.
files-name-exists = An item with that name already exists.
files-name-into_itself = A folder cannot be moved into itself.

## External changes
files-watch-missing = { $name } was removed from disk. Saving will create it again.
files-watch-reloaded = { $name } changed outside and was reloaded.
files-watch-reloaded_discarded = { $name } changed outside and was reloaded. Unsaved changes were discarded.
files-watch-changed_title = File Changed
files-watch-confirm = '{ $name }' changed outside the editor. Reload it from disk? Unsaved changes will be lost.
files-watch-kept = { $name }: the change on disk was not loaded. Saving will overwrite it.
files-recent-missing = The file was not found and was removed from the recent list: { $path }

## Tabs
tabs-close-dirty_left = { $count } modified documents will be asked about one by one.
tabs-save_all-untitled = { $count } untitled new documents were not saved.
action-tabs-close_others = Close Other Tabs
action-tabs-close_others-key = O
action-tabs-close_right = Close Tabs to the Right
action-tabs-close_right-key = R
action-tabs-close_saved = Close Saved Tabs
action-tabs-close_saved-key = S
action-tabs-close_all = Close All
action-tabs-close_all-key = L
action-tabs-pin = Pin Tab
action-tabs-pin-key = P
action-tabs-copy_path = Copy Path
action-tabs-copy_path-key = H
action-tabs-reveal = Reveal in File Explorer
action-tabs-reveal-key = X
action-file-save_all = Save All
action-file-save_all-key = V
menu-file-recent = Recent Files
menu-file-recent-key = R
action-file-clear_recent = Clear Recent Files
action-file-clear_recent-key = C
action-file-recent_0 = Recent File 1
action-file-recent_1 = Recent File 2
action-file-recent_2 = Recent File 3
action-file-recent_3 = Recent File 4
action-file-recent_4 = Recent File 5
action-file-recent_5 = Recent File 6
action-file-recent_6 = Recent File 7
action-file-recent_7 = Recent File 8
action-file-recent_8 = Recent File 9
action-file-recent_9 = Recent File 10

## Bottom dock: Find
tool-find = Find
action-view-toggle_find = Find
action-view-toggle_find-key = I
action-edit-find_in_files = Find in Files
action-edit-find_in_files-key = I
action-edit-find_in_document = Find All in Document
action-edit-find_in_document-key = O
find-query = Text to find
find-include = Files to include (*.md;*.txt)
find-go = Find
find-scope-content = Content
find-scope-names = File Names
find-scope-document = This Document
find-opt-case = Match Case
find-opt-word = Whole Word
find-opt-regex = Regular Expression
find-opt-wildcard = Wildcards (* any text, ? one or no character)
find-no_roots = There is no folder to search. Open a folder in the explorer.
find-no_document = No document is open.
find-bad_query = Cannot search: { $message }
find-searching = Searching…
find-progress = Searching… { $files } files match · { $scanned } scanned
find-done = { $files } files · { $matches } matches · { $secs } s
find-done_limit = { $files } files · { $matches } matches · { $secs } s (stopped at the limit)

## New document templates and snippets
action-file-new_from_template = New from Template...
action-file-new_from_template-key = F
action-file-open_template_folder = Open My Templates Folder
action-edit-insert_snippet_file = Insert Snippet...
action-edit-insert_snippet_file-key = P
templates-title_doc = New from Template
templates-title_snippet = Insert Snippet
templates-filter = Find a template
templates-empty = No templates.
templates-use = Use
templates-values_title = Fill In Template Values
templates-values_hint = Enter the values for "{ $name }". Fields left empty keep their {"{{"}name{"}}"} in the text.
templates-values_hint_blocks = Enter the values for "{ $name }". Fields left empty keep their {"{{"}name{"}}"} in the text; empty repeats run 0 times and empty conditions are false.
templates-values_rows_hint = One item per line. Separate fields with Tab or |: { $fields }
templates-values_list_hint = One item per line
templates-values_too_many = "{ $name }" can have at most { $max } items.
templates-block_too_large = Not inserted: the result is larger than 1 MB. Use fewer items or shorter values.
templates-block_issues = Block tags without a match were left as text: { $list }
templates-block_unclosed = line { $line } { $tag } (not closed)
templates-block_stray = line { $line } { $tag } (no opening tag)
templates-block_too_deep = line { $line } { $tag } (nested too deeply)
templates-block_extra_else = line { $line } { $tag } (second else)

## Selection to a new document
action-edit-extract_note = Move Selection to New Document...
action-edit-extract_note-key = M
compose-title = New Document Name
compose-default_name = New Note
compose-need_selection = Select the text to move to a new document first.
compose-need_folder = There is no folder for the new document. Save the document first or open a folder in the explorer.
compose-bad_name = The name has no characters usable in a file name.
compose-exists = A document with that name already exists: { $path }
compose-changed = The selection changed, so nothing was moved. Select again and retry.
compose-done = Moved to the document '{ $name }' and replaced with a link.

## Bundle documents
bundle-error = { $path }: cannot open the bundle document. { $message }

## Welcome board
welcome-drop = You can also drop Markdown files here to open them.
action-explorer-cut = Cut
action-explorer-cut-key = U
action-explorer-copy = Copy
action-explorer-copy-key = Y
action-explorer-paste = Paste
action-explorer-paste-key = P
action-explorer-copy_relative_path = Copy Relative Path
action-explorer-copy_relative_path-key = R
action-explorer-collapse_all = Collapse Folders in Explorer
action-explorer-collapse_all-key = A
action-explorer-expand_all = Expand Subfolders
action-explorer-expand_all-key = B
explorer-go_up = Parent Folder
explorer-change_drive = Change Drive
explorer-this_pc = This PC
action-explorer-move_root_up = Move Up
action-explorer-move_root_up-key = V
action-explorer-move_root_down = Move Down
action-explorer-move_root_down-key = W
action-explorer-pin_folder = Add to Workspace
action-explorer-pin_folder-key = S
action-explorer-link_document = Register as Link
action-explorer-link_document-key = L
font-installed = The { $family } font has been installed for your account.
font-ask-title = Install Font
font-ask-instruction = Install the { $family } font on this PC?
font-ask-body = Korean characters in this font are exactly two Latin cells wide, so tables and box drawings line up. MDStudio already uses it on screen; installing it also keeps exported PDF, HTML and Word documents and other apps aligned. It is installed for your account only and needs no administrator rights.
font-ask-yes = Install
font-ask-later = Later
font-ask-never = Don't Ask Again
font-install_failed = Could not install the font: { $message }

tabs-save_all-outside = { $count } documents changed outside were not saved. Select the tab to decide what to do.
files-recovered = Restored { $count } documents that were not saved when the app last ended. Check them and save.
action-edit-insert_snippet_file-menu = Snippet...

# Open/save hardening (docs/94 H2, M3, M6, M7, L2, L6)
files-damaged-opened = { $name } — opened read-only because it contains bytes that cannot be read. You cannot save over the original file, but you can save it under another name.
files-damaged-save_as_title = Save As
files-damaged-save_as_confirm = '{ $name }' contains bytes that cannot be read. Saving under another name creates a copy in which they become replacement characters (�). The original file is left untouched. Continue?
files-damaged-save_as_go = Continue
files-save_conflict-message = '{ $name }' was changed outside. Overwrite it with the current content?
files-save_conflict-overwrite = Overwrite
files-save_conflict-reload = Reload
files-save_conflict-reload_tip = Discards unsaved changes and reloads the content on disk.
files-open-too_large = { $path }: the file is too large to open (over { $max } MB).
files-open-cancel = Cancel opening
files-open-mixed_eol = { $name } — line endings are mixed (CRLF and LF). Saving will make them all { $eol }.
files-save-converted_utf8 = Saved as UTF-8 (the file was originally { $from }).
files-recovery-unsealed = Recovery copies could not be encrypted, so none were written. Unsaved content will not be recovered after an abnormal exit.
files-open-timeout = { $name } — Opening was stopped because the file did not respond. Try opening it again later.

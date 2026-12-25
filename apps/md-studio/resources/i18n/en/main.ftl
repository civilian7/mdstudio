## MDStudio strings. Key rules: crates/core/i18n/README.md (dot -> '-', underscore inside a segment).

action-file-new = New Document
action-file-new-key = N
action-file-open = Open...
action-file-open-key = O
action-file-save = Save
action-file-save-key = S
action-file-save_as = Save As...
action-file-save_as-key = A
action-file-close = Close Document
action-file-close-key = C
action-view-preview = Cycle View Mode
action-view-preview-key = C
action-view-mode_editor = Editor Only
action-view-mode_editor-key = E
action-view-mode_split = Editor + Preview
action-view-mode_split-key = P
action-view-mode_preview = Preview Only
action-view-mode_preview-key = V

doc-untitled = Untitled
doc-new_tab = New document
doc-tab_dropdown = Open Tabs
doc-open_prompt = Open
doc-converted = Opened a non-UTF-8 document ({ $from }) after conversion. Saving writes UTF-8.
doc-damaged_open = The file has bytes that cannot be read as UTF-8, so it cannot be saved. This protects the original file.
doc-opening = Opening document… { $name }
doc-error-damaged = { $path }: This document has unreadable bytes and cannot be saved.
doc-error-no_path = There is no path to save to.
doc-error-io = { $path }: { $message }
doc-save_prompt-title = Save
doc-save_prompt-one = Save '{ $name }'?
doc-save_prompt-save = Save
doc-save_prompt-discard = Don't Save

menu-format = Format
menu-format-key = O
menu-format-heading = Heading
menu-format-heading-key = E
action-format-bold = Bold
action-format-bold-key = B
action-format-italic = Italic
action-format-italic-key = I
action-format-strike = Strikethrough
action-format-strike-key = S
action-format-code = Inline Code
action-format-code-key = C
action-format-link = Link
action-format-link-key = L
action-format-paragraph = Paragraph
action-format-paragraph-key = P
action-format-h1 = Heading 1
action-format-h1-key = 1
action-format-h2 = Heading 2
action-format-h2-key = 2
action-format-h3 = Heading 3
action-format-h3-key = 3
action-format-h4 = Heading 4
action-format-h4-key = 4
action-format-h5 = Heading 5
action-format-h5-key = 5
action-format-h6 = Heading 6
action-format-h6-key = 6
action-format-bullet = Bulleted List
action-format-bullet-key = U
action-format-ordered = Numbered List
action-format-ordered-key = N
action-format-task = Task List
action-format-task-key = T
action-format-quote = Quote
action-format-quote-key = Q
action-format-code_block = Code Block
action-format-code_block-key = K
action-format-rule = Horizontal Rule
action-format-rule-key = R

tool-outline = Outline
action-view-toggle_outline = Outline
action-view-toggle_outline-key = T
outline-empty = No headings.

action-edit-find = Find
action-edit-find-key = F
action-edit-replace = Replace
action-edit-replace-key = E
action-edit-find_next = Find Next
action-edit-find_next-key = N
action-edit-find_previous = Find Previous
action-edit-find_previous-key = V
edit-find_none = '{ $query }' was not found.

tool-explorer = Explorer
action-view-toggle_explorer = Explorer
action-view-toggle_explorer-key = E
action-file-open_folder = Open Folder...
action-file-open_folder-key = D
action-explorer-refresh = Refresh Explorer
action-explorer-refresh-key = E

action-edit-undo = Undo
action-edit-undo-key = U
action-edit-redo = Redo
action-edit-redo-key = R
action-edit-cut = Cut
action-edit-cut-key = T
action-edit-copy = Copy
action-edit-copy-key = C
action-edit-paste = Paste
action-edit-paste-key = P
action-edit-select_all = Select All
action-edit-select_all-key = A

menu-view-mode = View Mode
menu-view-mode-key = M

# Files missing from the install folder resources\ (resources.rs) - shown once
resources-missing = Some program files are missing. Please reinstall MDStudio. ({ $files })

# Bundle J: windows, editor groups, links, find

menu-window = Window
menu-window-key = W
action-window-split_right = Split Tab Group Right
action-window-split_right-key = I
action-window-split_down = Split Tab Group Down
action-window-split_down-key = D
action-window-move_to_other_group = Move to Other Group
action-window-move_to_other_group-key = G
action-window-join_groups = Join Tab Groups
action-window-join_groups-key = J
action-window-focus_next_group = Go to Next Group
action-window-focus_next_group-key = N

nav-scope-needs_root = Open a folder in the Explorer to use this.

action-go-follow_link = Follow Link
action-go-follow_link-key = W
nav-link-none = No link at the caret.
nav-link-blocked = This address is not opened: { $url }
nav-link-unsaved = The document is not saved, so relative paths cannot be resolved.
nav-link-missing = Could not find "{ $name }".
nav-link-outside = Files outside the document folder or on a network path are not opened: { $name }
nav-link-risky = "{ $name }" is not a file type that is opened directly, so it is shown in its folder instead.
nav-link-folder = "{ $name }" is a folder, so it is shown in the file manager instead of being opened.
nav-link-no_anchor = Could not find the heading "{ $anchor }".
nav-link-no_block = Could not find the block "^{ $id }".
nav-link-create_title = Create Document
nav-link-create_body = "{ $name }" does not exist. Create it?
    { $path }
nav-link-create_failed = Could not create the document: { $message }

nav-find-no_terms = Nothing to search for (operators only). Add a word or line:(…).
nav-find-replace_with = Replace with
nav-find-replace_toggle = Replace
nav-find-replace_preview = Preview…
nav-find-replace_one = Replace One
nav-find-replace_one_tip = Replaces the next match from the caret (wraps to the start).
nav-find-replace_first = Run a search first.
nav-find-replace_title = Replace Found Text
nav-find-replace_apply = Replace
nav-find-replace_summary = Replace { $count } places in { $files } files. Uncheck lines to keep.
nav-find-replace_undo_note = Files are opened in tabs and edited, not saved. Ctrl+Z once per tab undoes it.
nav-find-replaced = Replaced { $count } places in { $files } files (not saved).
nav-find-nothing_to_replace = Nothing to replace.
nav-find-bad_pattern = Invalid pattern: { $message }
nav-find-too_many = Too many files (max { $max }). Narrow the search.
nav-find-more_hidden = … { $count } more lines (all will be replaced)
nav-find-sort-found = Found order
nav-find-sort-path = By path
nav-find-sort-count = Most matches
nav-find-sort-tip = Change result order
nav-find-collapse_all = Collapse All
nav-find-expand_all = Expand All

action-view-context_bar = Mini Toolbar
action-view-context_bar-key = T

nav-doclink-added = Registered { $n } document(s) as linked documents of '{ $doc }'.
nav-doclink-exists = Already linked.
nav-doclink-self = A document cannot link to itself.
nav-doclink-unsaved = Save the document first; links can only be registered in a saved document.
nav-doclink-readonly = Links cannot be registered in a read-only document.
nav-doclink-other_drive = Skipped (a document on another drive has no relative path): { $name }
nav-find-replace_tab_note = { $files } open tabs are edited in the editor, not saved. Ctrl+Z once per tab undoes it.
nav-find-replace_disk_note = { $files } files that are not open are written straight to disk. This cannot be undone.
nav-find-replace_left_out = { $count } files were left out (unreadable, damaged, or not UTF-8).
nav-find-replaced_disk = Replaced { $count } places in { $files } files ({ $disk } saved to disk · { $tabs } open tabs not saved).
nav-find-replace_skipped = { $count } files were skipped (read failure · read-only · damaged or not UTF-8 · changed in the meantime).

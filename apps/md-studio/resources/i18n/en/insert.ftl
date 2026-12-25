## Insert menu: tables, images, links, symbols, math (from LumiMD.EditActions).


action-insert-table = Insert Table...
action-insert-table-key = A
action-insert-image = Insert Image...
action-insert-image-key = G
action-insert-paste_image = Paste Image
action-insert-link = Insert Link...
action-insert-link-key = L
action-insert-check_links = Find Broken Links and Images
action-insert-check_links-key = K
action-insert-symbol = Insert Symbol...
action-insert-symbol-key = Y

action-table-edit = Edit Table...
action-table-edit-key = E
action-table-fit = Fit Table
action-table-fit-key = F
action-table-row_below = Insert Row Below
action-table-row_below-key = R
action-table-col_right = Insert Column Right
action-table-col_right-key = U
action-table-compact = Compact Table
action-table-compact-key = O
action-table-copy_tsv = Copy Table as Tab-Separated Text
action-table-copy_tsv-key = Y
action-table-to_html = Convert to HTML Table...
action-table-to_html-key = H
action-table-align_box = Align Box Table
action-table-align_box-key = T

ins-table-pick_title = Insert Table
ins-table-size = { $rows } Rows × { $cols } Columns (Header Included)
ins-table-need_caret = Place the cursor inside a table.
ins-table-already_fit = The table is already fitted.
ins-table-already_compact = The table is already compact.
ins-table-fitted = Table fitted.
ins-table-compacted = Table compacted.
ins-table-copied = Copied the table ({ $rows } × { $cols }) as tab-separated text.
ins-table-to_html_title = Convert to HTML Table
ins-table-to_html_warn = HTML tables can fix column widths, but table editing, fitting and compacting no longer work on them.
ins-table-converted_html = Converted to an HTML table.
ins-table-edit_title = Edit Table
ins-table-edited = Table updated.
ins-table-row_above = Insert Row Above
ins-table-row_below = Insert Row Below
ins-table-row_delete = Delete Row
ins-table-col_left = Insert Column Left
ins-table-col_right = Insert Column Right
ins-table-col_delete = Delete Column
ins-table-row_up = Move Row Up
ins-table-row_down = Move Row Down
ins-table-col_move_left = Move Column Left
ins-table-col_move_right = Move Column Right
ins-table-align_left = Align Left
ins-table-align_center = Align Center
ins-table-align_right = Align Right
ins-table-align_none = Clear Alignment
ins-table-as_html = Convert to HTML Table
ins-table-copy = Copy
ins-table-paste = Paste
ins-table-clear = Clear Contents
ins-table-undo = Undo
ins-table-redo = Redo
ins-table-header_kept = The header row cannot be deleted.
ins-table-enter = Enter Key
ins-table-enter_caption = Enter: { $key }
ins-table-enter_stay = Stay
ins-table-enter_right = Right Cell
ins-table-enter_down = Next Row
ins-table-enter_short_stay = Stay
ins-table-enter_short_right = Right
ins-table-enter_short_down = Down
ins-table-discard_title = Edit Table
ins-table-discard_msg = Discard your changes?
ins-box-not_found = No box table to align. Select lines or place the cursor in a code block.
ins-box-already = The box table is already aligned.
ins-box-aligned = Box table aligned.

ins-link-new_title = Insert Link
ins-link-edit_title = Edit Link
ins-link-image_title = Edit Image
ins-link-text = Text
ins-link-alt = Alt Text
ins-link-url = Address
ins-link-desc = Title
ins-link-url_hint = https://… or document.md#heading
ins-link-url_required = Enter an address.

ins-check-save_first = Save the document first (targets are resolved from its folder).
ins-check-none = No broken local links or images.
ins-check-title = Broken Links and Images
ins-check-found = { $count } targets not found. Click a line to go there.
ins-check-line = Line { $line }
ins-check-image = Image
ins-check-file = Link

ins-image-save_first = Save the document first so the image folder can be decided.
ins-image-empty = The file is empty.
ins-image-folder_failed = Could not create the image folder: { $path } ({ $message })
ins-image-create_failed = Could not create the file: { $path }
ins-image-read_failed = Could not read the file: { $path } ({ $message })
ins-image-limit_skipped = Skipped { $count } images over the limit (up to { $max } images, { $image_mb } MB each and { $total_mb } MB in total at a time).
ins-image-too_large = The image is too large ({ $size } MB). Images up to { $image_mb } MB can be inserted.
ins-image-alt_default = image
ins-image-inserted = Image inserted: { $path }
ins-image-no_clipboard = The clipboard has no image.
ins-image-filter = Image Files
ins-image-filter_all = All Files
ins-image-alt_hint = The file is copied to the "document.assets" folder next to the document.

ins-symbol-title = Insert Symbol
ins-symbol-recent = Recent
ins-symbol-all = All ({ $count })
ins-symbol-empty = No symbols to show.
ins-symbol-basket = Collected
ins-symbol-hint = Double-click or press Space to collect. With nothing collected, the selected symbol is inserted.


ins-box-symbols = Replaced { $n } character(s) that do not fit the font grid and aligned: { $list } (Undo restores them)
ins-box-offgrid = Characters that do not fit the font grid remain and may look misaligned: { $list }
ins-box-font_grid = In the editor font ({ $font }), Korean and box-drawing characters do not match the character cell width, so a box table aligned by cells still looks misaligned on screen. Change the editor font to D2Coding in Settings.

## Short names for the menu only: the parent menu is "Insert", so the items do not repeat it. The command palette and tooltips use the names above.
action-insert-table-menu = Table...
action-insert-image-menu = Image...
action-insert-link-menu = Link...
action-insert-symbol-menu = Symbol...

## Insert > Diagram (Mermaid samples)

## Words used in the diagram samples (Insert > Diagram)
action-insert-diagram = Insert Diagram
action-insert-diagram-menu = Diagram
action-insert-diagram-key = D
mddiag-start = Start
mddiag-condition = Condition
mddiag-yes = Yes
mddiag-no = No
mddiag-process = Process
mddiag-end = End
ins-table-paste_large_title = Paste Large Table
ins-table-paste_large_message = The table to paste is large ({ $rows } rows × { $cols } columns, about { $kb } KB). Convert it to a Markdown table and paste?

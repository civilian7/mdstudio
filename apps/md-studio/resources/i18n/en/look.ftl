# Bundle N: preview leftovers, editor look, completion fields, mirror window

mdlook-page = Preview
mdlook-editor-features = Features
mdlook-editor-spacing = Line spacing
mdlook-editor-spacing_hint = Multiple of font size (1–3, default 1.5)
mdlook-editor-margin = Right margin guide
mdlook-editor-margin_hint = Columns (0 = none, e.g. 80)
mdlook-editor-active_line = Highlight caret line
mdlook-editor-lint = Markdown lint (editor underlines, Problems window)
mdlook-editor-live_preview = Live preview (Editor-only view)
mdlook-editor-search_color = Find match color
mdlook-editor-box_tree = Box tree line style
mdlook-search-theme = Theme default
mdlook-search-yellow = Yellow
mdlook-search-orange = Orange
mdlook-search-green = Green
mdlook-search-blue = Blue
mdlook-box_tree-line = Box drawing (├─)
mdlook-box_tree-ascii = ASCII (+--)
mdlook-preview-section = Preview
mdlook-preview-width = Body width
mdlook-preview-width_hint = Max width (px, 0 = full)
mdlook-preview-properties = Show properties above the document
mdlook-preview-table_tools = Table tools (sort, copy, edit)
mdlook-preview-table_scroll = Keep a minimum table column width (160px)
mdlook-preview-table_wrap = Wrap text in table cells (off: one line, always scroll)
mdlook-preview-embeds = Expand embeds ![[note]]
mdlook-preview-sync = Scroll the editor when the preview scrolls
mdlook-complete-section = Auto completion
mdlook-complete-auto = Open while typing (off = Ctrl+Space only)
mdlook-complete-languages = Code block language names
mdlook-complete-syntax = Syntax snippets and code blocks
mdlook-complete-symbols = Emoji and symbols (:)
mdlook-complete-links = Link targets (headings, block IDs)
mdlook-complete-snippets = Snippets (by name, Ctrl+Space)

prv-embed-no_folder = Embed: an unsaved document has no folder to embed from.
prv-embed-outside = Embed: "{ $name }" is not a Markdown file in the document folder.
prv-embed-not_found = Embed: document "{ $name }" not found.
prv-embed-no_anchor = Embed: heading or block of "{ $name }" not found.
prv-embed-cycle = Embed: "{ $name }" embeds itself again (stopped).
prv-embed-too_deep = Embed: "{ $name }" is nested too deep (4 levels max).
prv-embed-too_many = Embed: at most 64 embeds per document.

prv-table-sort = Sort
prv-table-sort_tip = Sort the table rows in the source by a column (Ctrl+Z to undo).
prv-table-column = Column { $n }
prv-table-asc = { $name } ↑ Ascending
prv-table-desc = { $name } ↓ Descending
prv-table-copy = Copy
prv-table-copy_tip = Copy as tab-separated text (paste into Excel)
prv-table-copied = Copied the table as tab-separated text.
prv-table-edit = Edit...
prv-table-edit_tip = Edit table
prv-table-image = Copy as Image
prv-table-image_done = Copied the table as an image.
prv-table-image_failed = Could not make an image of the table.
prv-table-image_too_big = The table is too large to copy as an image (up to { $rows } rows and { $cells } cells). Use "Copy TSV" instead.
prv-table-stale = The preview is behind the source. Try again in a moment.
prv-table-already = Already in that order.

docwin-closed = The document tab was closed (last content).
docwin-edit_title = { $name } — Editor
docwin-editable = Editing the same document (undo and save are shared with the main window tab).
docwin-in_window = This document is being edited in another window. Move it back to the main window first.
action-window-move_to_new_window = Move Editor to New Window
action-window-move_to_new_window-key = E
action-window-move_to_main_window = Back to Main Window
action-window-move_to_main_window-key = B
export-note_hwpx_math = { $count } formulas could not be converted to Hangul equations and remain as source text.

# Syntax and heading colors (9G)
mdcolor-page = Syntax colors
mdcolor-hint = Leave empty for the theme color.
mdcolor-theme = Theme
mdcolor-headings = Headings
mdcolor-syntax = Syntax
mdcolor-heading = Heading { $level }
mdcolor-code_block = Code block (background)
mdcolor-inline_code = Inline code (background)
mdcolor-link = Link
mdcolor-quote = Block quote
mdcolor-strike = Strikethrough
mdcolor-bold = Bold
mdcolor-italic = Italic
mdcolor-default = Default
mdcolor-reset_all = Reset all
mdcolor-preview = Preview
mdcolor-bad = Use the #rrggbb form.
mdcolor-low_contrast = Low contrast ({ $ratio }:1, 4.5:1 or more is recommended). It may be hard to read.

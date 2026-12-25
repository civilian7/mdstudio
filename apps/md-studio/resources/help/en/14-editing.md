# Editing

This page covers line editing, folding, bookmarks, completion, multiple carets, column blocks and Korean/English typing conversion. For formatting such as bold, see [Formatting](13-format.md); for tables, see [Tables](15-tables.md). Find and replace are in the **Search** menu.

## Edit lines

Line commands act on the line with the caret or on every line a selection touches, and undo in one step.

- **Edit > Duplicate Line**: with no selection, copies the current line below it. With a selection, copies the selected text right after itself.
- **Edit > Delete Line**(Ctrl+Shift+K / ⇧⌘K): deletes every line the caret or selection touches.
- **Edit > Move Line Up** and **Edit > Move Line Down**: also on Alt+↑ / ⌥↑ and Alt+↓ / ⌥↓.
- **Edit > Toggle Line Comment**: wraps each line in `<!-- … -->` or removes it, on Ctrl+/ / ⌘/.
- **Edit > Indent** and **Edit > Outdent**: Ctrl+] / ⌘] and Ctrl+[ / ⌘[. Tab and Shift+Tab / ⇧Tab follow the same rules.

Indent and Outdent follow the kind of line. On a heading they change the heading level together with its sub-headings, and on a list item they change the list level. Inside a code block they add or remove spaces. On a plain paragraph or a table they do nothing.

Commands that are not in the menus are found by name in the command palette (Ctrl+K / ⌘K): "Delete to Line End" (Ctrl+Shift+Y / ⇧⌘Y), "New Line Above", "Upper Case", "Lower Case" and "Toggle Case". The case commands change the selected text, or the word at the caret when nothing is selected.

## Go to a place

- **Search > Go to Line**(Ctrl+G / ⌘G): enter a line number.
- **Search > Go to Last Edit**(Ctrl+Shift+Q / ⇧⌘Q): jumps to where you last edited in this tab.
- **Search > Next Heading** and **Search > Previous Heading**: Alt+PageDown / ⌥Page Down and Alt+PageUp / ⌥Page Up.
- **Search > Go to Matching Pair**(Ctrl+M / ⌘M): jumps to the other end of the pair at the caret. Pairs are HTML tags, the opening and closing line of a code block, `$$` math lines, HTML comments, brackets `() [] {}` and emphasis marks (`**` `~~`).

## Use bookmarks

- **Search > Toggle Bookmark**(Ctrl+F2 / ⌃F2): turns the bookmark on the caret line on or off. It takes the lowest free number (1–9) and tells you when all 9 are used.
- **Search > Next Bookmark**(F2), **Search > Previous Bookmark**(Shift+F2 / ⇧F2): move between bookmarks.
- **Search > Clear All Bookmarks**: removes every bookmark in this tab.
- Ctrl+1–9 / ⌘1–9 goes to that numbered bookmark, and Ctrl+Shift+1–9 / ⇧⌘1–9 puts that number on the caret line.
- Clicking the bookmark column at the left end of the line numbers also toggles it.

Bookmarks of a saved document come back the next time you open it. Bookmarks of an untitled document are not kept.

## Fold

Heading sections, code blocks and tables can be folded. List items cannot.

1. Right-click the folding margin next to the line numbers.
2. Choose "Fold This Section", "Unfold This Section", "Fold All", "Unfold All" or "Fold to Heading Level".

With "Fold to Heading Level", choosing a level unfolds everything and then folds the sections of headings at that level. Ctrl+Alt+← / ⌃⌥← folds the section at the caret and Ctrl+Alt+→ / ⌃⌥→ unfolds it. Turn the folding margin on or off with **View > Editor Display > Folding Margin**.

## Use completion

Press Ctrl+Space / ⌃Space to open a list that fits the caret position. The setting "Open while typing (off = Ctrl+Space only)" in **Tools > Settings > Editor** decides whether the list also opens while you type.

- After the start of a code block (```` ``` ````): language names
- After `[[#`: headings of this document
- After `[[#^`: block IDs of this document
- After `:`: emoji and symbols
- Anywhere else: Markdown syntax snippets and code blocks

You can turn each kind off in the "Auto completion" group on the same page.

## Use multiple carets and column blocks

These commands are not in the menus. Use the shortcuts or the command palette (Ctrl+K / ⌘K).

- "Add Next Occurrence" (Alt+J / ⌥J): the first press selects the word under the caret, and each further press adds the next identical word. Matching is case-sensitive.
- "Remove Last Occurrence" (Alt+Shift+J / ⌥⇧J), "Select All Occurrences" (Ctrl+Alt+J / ⌃⌥J): when there are too many matches, only the first ones are selected and you are told.
- "Add Carets to Line Ends" (Alt+Shift+G / ⌥⇧G): puts a caret at the end of every line the selection touches.
- "Add Caret Above" and "Add Caret Below": Ctrl+Alt+↑ / ⌥⌘↑ and Ctrl+Alt+↓ / ⌥⌘↓. Alt+click / ⌥click adds a caret too.
- Typing, deleting and pasting apply to all carets at once.
- Make a column block with Alt+Shift+drag / ⌥⇧drag and extend it with Alt+Shift+↑ / ⌃⌘↑ and Alt+Shift+↓ / ⌃⌘↓. Hangul counts as two cells, and short lines are selected only up to their end. Text copied from a column block pastes row by row at the same column when you paste it at a single caret.
- With **Edit > Column Selection Mode** on, a plain drag makes a column block. While it is on, "Column" shows in the status bar, and clicking it turns the mode off.
- Esc ends multiple carets and column blocks and leaves a single caret.

With text selected, right-clicking also offers "Select All Occurrences" and "Add Carets to Line Ends".

## Convert Korean/English typing

This swaps text typed with the wrong keyboard state.

1. Put the caret right after the word to convert, or select several words.
2. Choose **Tools > Convert Korean/English Typing**(Ctrl+Alt+H / ⌃⌥H).

`gksrmf` becomes `한글`, and `한글` becomes `gksrmf`. With a selection, Latin text becomes Hangul and Hangul becomes the keys typed, while digits, spaces and punctuation stay.

> **Note:** Nothing converts by itself. Even the English word `title` is converted to `샤싣` when you ask, so use it only when needed.

## Related pages

- [Formatting](13-format.md)
- [Tables](15-tables.md)
- [Changing Shortcuts](51-keymap.md)

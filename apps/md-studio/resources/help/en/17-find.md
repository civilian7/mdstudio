# Find and Replace

Find and replace inside a document, or across many files in a folder at once.

## Finding in a document

1. Click **Search > Find** (Ctrl+F / ⌘F). The find bar opens with the selected text as the search text.
2. Type the search text. Matches are highlighted, and the position and count appear, like `2/5`.
3. Enter goes to the next match and Shift+Enter / ⇧⏎ to the previous one. At the end it wraps to the start.
4. Press Esc to close the find bar and return to the editor.

- The button at the right of the search box turns on case matching. The search text is matched literally.
- **Search > Find Next** (F3) and **Search > Find Previous** (Shift+F3 / ⇧F3) use the last search text.
- You can also right-click a word and select **Find This Word**.

![The find bar open above the source editor with the match highlighted](img/17-find-document.png)

## Replacing in a document

1. Click **Search > Replace** (Ctrl+H / ⌘H). A replacement box opens as well.
2. Type the search text, press Tab and type the replacement.
3. **[Replace]** replaces the current match, and **[Replace All]** replaces every match.

Replace All is also undone with one Ctrl+Z / ⌘Z. In a read-only document the replacement box does not appear.

## Finding in files

1. Click **Search > Find in Files** (Ctrl+Shift+F / ⌃⇧F). The Find tab opens in the bottom tool window.
2. Select what to search: "Content", "File Names" or "This Document".
3. In the scope drop-down, select "Explorer folders", "Current document folder" or "Choose Folder...".
4. Type the search text and press Enter.

Results are grouped by file, and the status line shows the match count.

| Option | Meaning |
|---|---|
| "Match Case", "Whole Word", "Regular Expression" | How the search text is read |
| "Multiline" | In a content search, the regular expression can span lines |
| "Wildcards" | "This Document" only. `*` is any text, `?` is one character or none. Cannot be on together with regular expressions |
| Include and "Exclude" boxes | File masks separated by `;`, like `*.md;*.txt` |
| "Include hidden files", "Respect .gitignore" | At first, hidden files are not searched and `.gitignore` is respected |

- The search text can mix in `path:notes` (path), `file:report` (file name), `line:(sugar flour)` (all on the same line) and `-draft` (leave out that line).
- ↑ and ↓ in the search box bring back the last 10 searches. Options and scope are kept for the next start.
- "Find All in Document" (Ctrl+Alt+F / ⌥⌘F) in the command palette (Ctrl+K / ⌘K) opens the "This Document" side.

## Working with results

- Click a result line to open that document with the match selected.
- The right-click menu has "Copy Path", "Reveal in File Explorer", "Collapse All" and more.
- The sort button in the status line switches between "Found order", "By path" and "Most matches".
- While searching, press Esc or "Stop" to stop.
- At 5,000 result files or 20,000 matches the search stops and "Limit reached" appears.
- Files over 16 MB and binary files are skipped and counted as "Skipped".

## Replacing found text

1. Search first with "Content" or "This Document".
2. Click the replace button in the Find tool window and type "Replace with".
3. Click "Preview". The "Replace Found Text" window shows each changed line before and after, file by file.
4. Uncheck the lines to keep, then click **[OK]**.

- Open tabs are changed in the editor and not saved. One Ctrl+Z / ⌘Z per tab undoes it.
- With more than 300 result files nothing is replaced. Narrow the scope and search again.
- Read-only tabs, damaged documents, documents that are not UTF-8 and files changed since the preview are skipped, and their count is reported.
- In "This Document", "Replace One" replaces the next match after the caret, one at a time. At the end it starts again from the top.

> **Caution:** Files that are not open are saved to disk directly, and this cannot be undone.

## Finding in the preview

When the view mode is **View > View Mode > Preview Only**, the editor toolbar has a "Find in preview" box.

- Matches are highlighted and counted as you type. Case is ignored.
- Enter, Shift+Enter / ⇧⏎, the arrows next to the box and F3 or Shift+F3 / ⇧F3 move to the next or previous match. Ctrl+F / ⌘F goes to this box.

## Related pages

- [Editing](14-editing.md)
- [Explorer and Search](23-explorer.md)
- [Preview and View Modes](20-preview.md)

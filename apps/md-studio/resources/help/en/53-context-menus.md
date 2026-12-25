# Context Menus

This page collects the menus that appear when you right-click, by where you click. Item names are exactly as they appear in the menu, and — marks a separator. For how to use them, see [Formatting](13-format.md), [Editing](14-editing.md), [Tables](15-tables.md), [Insert](16-insert.md), [Outline](21-outline.md), [Problems](22-problems.md), [Explorer](23-explorer.md), and [Tabs](24-tabs-windows.md).

## Source Editor Text

Right-clicking the text moves the caret to that spot (inside selected text, the selection stays). The items for that spot are added at the top. Items that do not apply are hidden, not dimmed. When spots overlap, groups stack in this order: selection, link or image, table, code block, line type, word, problem.

| Where you click | Items added at the top |
|---|---|
| Selected text | Bold, Italic, Inline Code, Link — Move Selection to New Document... — Select All Occurrences, Add Carets to Line Ends |
| Link | Follow Link, Edit Link... — Copy Address, Remove Link (Keep Text) |
| Image | Edit Image... — Open Image File, Copy Path, Reveal in File Explorer |
| Table | Edit Table... — Fit Table, Compact Table — Insert Row Below, Insert Column Right — Copy Table as Tab-Separated Text, Convert to HTML Table... |
| Code block | Copy Code, Change Language... (for JSON or XML, also Format JSON/XML and Minify JSON/XML) |
| Heading line | Promote Heading, Demote Heading, Convert to Paragraph — Select This Section, Fold This Section, Copy This Section — Number Headings... |
| List line | Mark as Done or Mark as Not Done — Indent One Level, Outdent One Level — Convert to Bulleted List, Convert to Numbered List, Convert to Task List |
| Quote line | Remove Quote |
| Plain paragraph line | Convert to Heading 1, Convert to Heading 2, Convert to Heading 3 — Convert to Bulleted List, Convert to Numbered List, Convert to Task List — Convert to Quote, Convert to Code Block |
| Blank line | Insert Table..., Insert Image..., Insert Link..., Insert Diagram |
| Word | Find This Word, Select All Occurrences |
| Line with a fixable problem | Fix This Problem |

- Only items that fit the current state appear. A list line does not offer a conversion to its current type, and a Heading 1 line does not offer "Promote Heading".
- In documents that are not Markdown, only the selection and word items are added.
- Below them the menu is always the same: Undo, Redo — Cut, Copy — Paste, Paste as Code Block — Delete (with a selection) — Select All — Find — Duplicate Line, Delete Line.

## Other Places

| Where you click | Items |
|---|---|
| Line number or bookmark column | Toggle Bookmark Here, Next Bookmark, Previous Bookmark, Clear All Bookmarks — Go to This Line, Select This Line, Copy This Line, Duplicate This Line, Delete This Line, Fix This Problem (only on a line with a problem) — Line Numbers |
| Folding column | Fold This Section or Unfold This Section — Fold All, Unfold All, Fold to Heading Level — Folding Margin |
| Minimap | Go Here — Scroll to Top, Scroll to Bottom — Minimap |
| Scrollbar | Scroll Here — Scroll to Top, Scroll to Bottom — Page Up, Page Down (vertical). The horizontal one has Scroll to Left End and Scroll to Right End |
| Document tab | Close Document, Close Other Tabs, Close Tabs to the Right, Close Saved Tabs, Close All — Pin Tab — Copy Path, Reveal in File Explorer — Split Tab Group Right, Split Tab Group Down |
| Explorer file | Open, Register as Link — Cut, Copy, Paste — Copy Path, Copy Relative Path, Reveal in File Explorer — Rename..., Move to Recycle Bin... |
| Explorer folder or work folder row | New File..., New Folder... (the toolbar has no buttons for them) and the file items. A work folder row adds Open Folder..., Show Hidden Files, Remove from Workspace, and more |
| Outline item, Problems row | The outline menu differs for headings, images, tables, and group header rows. The Problems window has Go To, Preview, Fix This Problem, Quick Fix..., Copy Message |
| Preview | Copy (only with a selection), Select All — Find, Find Next and Find Previous (only when there are matches) — Export... |

- The line number column, folding column, minimap, and scrollbars do not move the caret or selection. They act on the line or spot you clicked.

## Items Missing from the Menu Bar

- Commands removed from the menu bar are used from context menus: Move Selection to New Document..., Format JSON/XML, Follow Link, table commands such as Edit Table... and Fit Table, and Fold All and Fold to Heading Level. They are also in the command palette (Ctrl+K / ⌘K).
- Items that work only on the spot you clicked, such as Find This Word, Select This Section, Copy Code, Remove Link (Keep Text), Copy Address, and Duplicate This Line, exist only in context menus and are not in the command palette either.

## Related Pages

- [Editing](14-editing.md)
- [Tables](15-tables.md)
- [Explorer](23-explorer.md)
- [Tabs, Tab Groups, and Tool Windows](24-tabs-windows.md)

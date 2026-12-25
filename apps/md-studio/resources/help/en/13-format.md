# Formatting

Add character formats such as bold and italic, headings, lists and quotes, number headings, and see how pasting works. Format commands add or remove Markdown marks directly in the text. For tables see [Tables](15-tables.md); for line editing and completion see [Editing](14-editing.md).

> **Note:** Format commands are on only in a Markdown document whose editor is visible. In the preview-only view, in a read-only document, and in source-code or plain-text documents the menu items are dimmed.

## Applying character formats

1. Select the text to format.
2. Click **Format > Bold**(Ctrl+B / ⌘B).

**What you see:** `**` is added before and after the selection, and the cursor sits after the closing mark.

| Command | Shortcut | Mark added |
|---|---|---|
| Bold | Ctrl+B / ⌘B | `**text**` |
| Italic | Ctrl+I / ⌘I | `*text*` |
| Strikethrough | Alt+D / ⌥D | `~~text~~` |
| Inline Code | Alt+C / ⌥C | `` `text` `` |
| Link | Alt+L / ⌥L | `[text]()` |

Bold, Italic, Strikethrough and Inline Code are in the **Format** menu. The link command is not in the menu; use its shortcut or the link button on the mini toolbar. To set the address and title in a window, use **Format > Link**; see [Insert](16-insert.md).

- With no selection, a cursor inside or at the end of a word formats that word. Where there is no word, only a pair of marks is inserted and the cursor is placed between them.
- Select the text including the marks, or put the cursor inside a word wrapped in marks, and run the same command again to remove them.
- The link command turns the selection into `[text]()` and places the cursor at the address. The same command does not remove it.

## Making headings

1. Put the cursor on the line to turn into a heading. For several lines, select them all.
2. Click **Format > Heading > Heading 2**(Alt+2 / ⌥2).

**What you see:** `## ` is added at the start of the line.

- Headings 1 to 6 are Alt+1 to Alt+6 / ⌥1 to ⌥6. **Format > Heading > Paragraph**(Alt+0 / ⌥0) removes the heading mark.
- Applying another level to a heading replaces the mark: Heading 3 on `# Title` gives `### Title`. Applying the same level again turns it into a paragraph.

## Making lists and quotes

1. Put the cursor on a line, or select several lines.
2. Click **Format > Bulleted List**(Alt+7 / ⌥7).

**What you see:** `- ` is added to every line.

| Command | Shortcut | Mark added at the line start |
|---|---|---|
| Bulleted List | Alt+7 / ⌥7 | `- ` |
| Numbered List | Alt+8 / ⌥8 | `1. ` `2. ` … |
| Task List | Alt+9 / ⌥9 | `- [ ] ` |
| Quote | Alt+Q / ⌥Q | `> ` |

All four commands are in the **Format** menu. Running the same command again removes the mark. Another list, quote or heading command replaces the mark instead of stacking it.

Right-clicking a line also changes its format. A heading line offers "Promote Heading", "Demote Heading" and "Convert to Paragraph"; an ordinary paragraph offers commands such as "Convert to Heading 1", "Convert to Bulleted List", "Convert to Quote" and "Convert to Code Block"; a quote line offers "Remove Quote". On a task line, select "Mark as Done" or "Mark as Not Done".

## Inserting code blocks and horizontal rules

- **Format > Code Block**(Alt+K / ⌥K): wraps the selection in a ```` ``` ```` fence. No language name is written, so right-click inside the fence and select "Change Language..." to set it.
- **Format > Horizontal Rule**(Alt+R / ⌥R): inserts a `---` line at the cursor. If text is selected, the selected text is replaced by the rule.

## Numbering headings

1. In a document with headings, click **Format > Heading > Number Headings**. Right-clicking a heading line and selecting "Number Headings..." opens the same window.
2. In the "Number Headings" window, select a style from the list on the left. A preview of the result appears on the right.
3. Click **[OK]**.

**What you see:** Numbers are added in front of the headings, and a notification tells how many were numbered. In a document without headings this menu item is dimmed.

The eight styles are "Remove Numbers", "Decimal", "Decimal (No Trailing Dot)", "Korean Official", "Chapter/Section", "Outline", "Korean Report" and "Word List".

- The numbers go into the heading text as real characters. Decimal treats Heading 1 as the document title and starts at Heading 2, giving `## 1. Overview` and `### 1.1. Background`. Chapter/Section starts at Heading 1, giving `# 제1장 서론` and `## 제1절 배경`.
- Numbering a heading that already has a number replaces the number instead of stacking. "Remove Numbers" only removes numbers. `#` lines inside code blocks are left alone.
- Heading links in the document (`](#…)`) are updated to match the changed headings, and the notification adds how many were changed.

## Pasting

- **Edit > Paste as Code Block**(Ctrl+Shift+V / ⇧⌘V): inserts the clipboard text as a code block. The language is written only when it is certain, otherwise `text`.
- Tab-separated text, such as cells copied from Excel, pasted with Ctrl+V / ⌘V becomes a table whose first row is the header. This happens only with two or more lines that all have the same number of cells, and never inside a code block. Above 300 lines or 100 KB, the "Paste Large Table" window asks first. **[OK]** pastes it as a table and **[Cancel]** pastes nothing.
- A clipboard holding only an image is saved as an image file and inserted into the document. For an unsaved document you get the notification "Save the document first so the image folder can be decided".
- Any other paste brings in the text only. Formats from other programs, such as bold or color, are not pasted, so apply formats with the commands on this page after pasting.

## Related pages

- For line editing, completion and multiple cursors, see [Editing](14-editing.md).
- To create and edit tables, see [Tables](15-tables.md).
- For images, links, symbols and diagrams, see [Insert](16-insert.md).
- For the whole Markdown syntax, see [Markdown Syntax Summary](52-markdown.md).

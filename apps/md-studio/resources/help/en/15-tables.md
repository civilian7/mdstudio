# Tables

Insert Markdown tables, edit them in a window, and keep their lines tidy. HTML tables and box tables (┌─┐) are covered too.

## Inserting a table

1. Put the cursor where the table goes.
2. Click **Format > Table...**. The "Insert Table" window shows a grid of cells.
3. Move the mouse or press the arrow keys to set the size. It starts at 3 rows × 3 columns, and the chosen size is shown below the grid.
4. Click a cell, or click **[OK]**.

**What you see:** An empty table is inserted and the cursor sits in its first cell. Blank lines are placed before and after the table.

- The row count includes the header row, and the first row is the header. The grid goes up to 10 rows × 10 columns.

## Editing in the table window

1. Put the cursor inside the table you want to edit.
2. Open table editing in one of three ways.
   - Press Ctrl+Shift+T / ⇧⌘T or Ctrl+Enter / ⌘⏎.
   - Right-click the table and select the table editing item.
   - Run "Edit Table" from the command palette (Ctrl+K / ⌘K).
3. Edit the cells. See the table below.
4. Click **[OK]**.

**What you see:** The table is rewritten in one step, and Ctrl+Z / ⌘Z once in the document restores it. If you changed nothing, the document stays as it was.

Column titles appear as A, B, …, and a column with alignment shows a mark such as `--:` next to its title.

| To do this | Do this |
|---|---|
| Edit a cell | Select the cell and type, or press F2. Korean input starts right away. |
| Confirm a cell | Press Enter or Tab. The window stays open. |
| Line break in a cell | Press Shift+Enter / ⇧⏎ while editing the cell. It is written as `<br>`. |
| Add or delete rows | Toolbar, right-click menu, Alt+Insert (insert row below), Ctrl+Y / ⌘Y (delete row) |
| Add or delete columns | Toolbar, right-click menu, Alt+Shift+Insert (insert column right), Ctrl+Shift+Y / ⇧⌘Y (delete column) |
| Move rows and columns | Ctrl+Alt+↑/↓ / ⌥⌘↑/↓ (rows), Ctrl+Alt+←/→ / ⌥⌘←/→ (columns) |
| Align | Select left, center or right alignment, or clear alignment, on the toolbar. It applies to all selected columns. |
| Copy | Ctrl+C / ⌘C. The selected range is copied as tab-separated text. |
| Paste | Ctrl+V / ⌘V. Excel or tab-separated text overwrites from the selected cell and adds rows and columns if needed. |
| Clear contents | Delete |
| Undo and redo | Ctrl+Z / ⌘Z, Ctrl+Shift+Z / ⇧⌘Z |

- The Enter drop-down on the toolbar sets where the cursor goes after Enter: Stay, Right Cell or Next Row.
- The header row cannot be deleted, and one column always remains.
- A `|` inside a cell is written as `\|`, and a line break as `<br>`.
- If you press Esc or **[Cancel]** after editing, it asks "Discard your changes?". With no changes, the window closes at once.

![The Edit Table window editing a table cell by cell](img/15-table-editor.png)

## Converting to an HTML table

Convert a Markdown table to an HTML table when you need to set column widths.

1. Click **[Convert to HTML Table]** at the lower left of the table window. You can also use the right-click menu on the table or "Convert to HTML Table" in the command palette (Ctrl+K / ⌘K).
2. Read the notice and click **[OK]**.

**What you see:** The table becomes `<table>` tags. After that, fitting and compacting no longer work on it.

## Editing an HTML table

When the cursor is inside a `<table>`, the same table editing command opens the "Edit HTML Table" window.

- Merge cells: select a range and click "Merge Cells" on the toolbar. Only the top-left cell text remains. It asks first if text would be lost.
- Unmerge: select the merged cell and click "Unmerge Cells".
- Check "First Row Is Header" to make the first row the header.
- Use the column width box at the bottom to change the width of the column with the cursor.
- A position covered by a merged cell cannot be edited. Rows and columns cannot be moved while merged cells exist, so unmerge first.
- **[Convert to Markdown Table]** drops the column widths and cannot be undone back to HTML, as the notice says. It does not work when merged cells exist.
- An HTML table the window cannot read, such as one containing another table, gets an explanation and the document is left alone. Edit it by hand.

## Fitting and compacting

Put the cursor in the table and run the command from the right-click menu or the command palette (Ctrl+K / ⌘K).

- "Fit Table": pads cells to the longest cell so the vertical lines line up.
- "Compact Table": removes the padding to shorten the table.

If the table is already in that form, it says "The table is already fitted" or "The table is already compact".

## Copying a table as tab-separated text

Put the cursor in the table and run "Copy Table as Tab-Separated Text" from the right-click menu or the command palette (Ctrl+K / ⌘K). The whole table is copied to the clipboard and can be pasted into Excel.

## Aligning box tables and drawing lines

This covers ┌─┐ box tables inside code blocks.

1. Select the lines to align, or put the cursor in the code block that holds the box table.
2. Click **Tools > Align Box Table** (Ctrl+Shift+B / ⇧⌘B).

**What you see:** The right border lines up at the same width. Symbols whose width does not fit the font's character cell are replaced with similar characters, and the notification lists them. Undo restores them.

Draw lines yourself with **Tools > Draw Box Lines** (Ctrl+Alt+L / ⌥⌘L). While it is on, the arrow keys draw lines in the source editor, Shift+arrow keys / ⇧arrow keys erase them, and Esc ends it.

> **Tip:** If Korean and box-drawing characters do not match the character cell width in the editor font, an aligned table still looks misaligned on screen. When the notification appears, change the editor font to D2Coding in Settings.

## Aligning Box Trees

Draw tree lines for a list written with indentation.

1. In a code block whose language is `boxtree`, write one item per line and indent lower levels further.
2. Put the cursor in the block and click **Tools > Align Box Tree**.

- After you add or move lines, run it again to redraw the lines.
- Choose "Box tree line style" in **Tools > Settings > Editor**.

## Related pages

- To try inserting a table from scratch, follow [Dress Up a Report: Tables, Images and Links](05-tut-report.md).
- For bold, lists and other formatting, see [Formatting](13-format.md).
- For images, links and diagrams, see [Insert](16-insert.md).
- For the table syntax, see [Markdown Syntax](52-markdown.md).

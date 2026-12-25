# Images, Links, Symbols, Diagrams and Math

Put images, links, special symbols, diagrams and math into a document. For tables, see [Tables](15-tables.md).

## Inserting an image

1. Save the document. For an unsaved document the notification "Save the document first so the image folder can be decided." appears and no image can be inserted.
2. Click **Format > Image**. The "Insert Image" window opens.
3. Click the folder icon at the top of the window ("Open image file") and select an image file.
4. Enter the "Alt text". If you leave it empty, the file name is used.
5. Click **[OK]**.

The image file is copied to a `<document name>.assets` folder next to the document, with a number, like `<document name>_0001.png`. At the caret, `![text](report.assets/report_0001.png)` is inserted.

- The number follows the largest number in the folder, and existing files are never overwritten.
- Drag over the image to select an area and click the crop icon to crop it. You can also resize it by entering a width and a height. SVG images cannot be cropped or resized.
- When the caret is on an image next to the document, that image opens in the same window.

### Pasting and dropping

- If the clipboard holds only an image, Ctrl+V / ⌘V inserts it the same way. If text comes with it (for example Excel cells), the text is pasted.
- Dragging image files from File Explorer into the editor also copies and inserts them. Several files go in one per line.
- Images over 2,000 files, 100 MB each or 1 GB in total at a time are skipped, and a notification about "images over the limit" appears.

## Downloading web images

Images linked by a web address, like `![](https://…)`, are downloaded to the folder next to the document, and the links are changed to relative paths.

1. Save the document.
2. Click **Tools > Download Web Images**.
3. The notification shows how many images were saved. One Undo (Ctrl+Z / ⌘Z) restores the original addresses.

- Images that could not be downloaded keep their web address. Images over 100 files, 20 MB each or 200 MB in total at a time are skipped.
- If you turn on "Download web images of pasted text next to the document" in **Tools > Settings > Document**, web images in pasted text are downloaded automatically.

## Inserting a link

1. Select the text to turn into a link.
2. Click **Format > Link**. The "Insert Link" window opens.
3. Enter `https://…` or `document.md#heading` in "Address". Change "Text" and "Title" if needed.
4. Click **[OK]**.

`[text](address "title")` is inserted. If the address is empty, "Enter an address." appears. When the caret is on a link or an image, Ctrl+Enter / ⌘⏎ also opens the window that edits it.

Right-click a link to get "Follow Link", "Edit Link", "Copy Address" and "Remove Link (Keep Text)". Right-click an image to get "Edit Image", "Open Image File", "Copy Path" and "Reveal in File Explorer".

## Finding broken links

In a saved document, a link is broken when the file or image it points to is not in the document's folder.

- The Problems window and an underline in the editor show "Linked file does not exist." (see [Screen Layout](03-layout.md)). Right-click the problem and select "Fix This Problem" to choose "Unlink" or "Remove Image".
- To see them all at once, run "Find Broken Links and Images" in the Command Palette (Ctrl+K / ⌘K). Move with the arrow keys and press Enter to go to that line.
- Web addresses, `#heading` links, drive and network paths, and code blocks are not checked.

## Inserting a symbol

1. Click **Format > Symbol** (Ctrl+. / ⌘.). The "Insert Symbol" window opens.
2. On the left, select "Recent", "All" or a category, then select a symbol in the grid.
3. Double-click it or press Space to add it to the "Collected" field.
4. Click **[OK]**.

If nothing is collected, the selected symbol is inserted.

## Drawing a diagram

**Format > Diagram** inserts a code block with a flowchart example at the caret. Edit the example.

````markdown
```mermaid
flowchart TD
    A[Start] --> B[Process]
    B --> C[End]
```
````

- A code block whose language is `mermaid` is drawn as mermaid, and `dot` or `graphviz` as Graphviz.
- In the preview, point at a diagram to get the "Copy as image" icon.
- In the live preview, double-click a diagram to edit its code. It becomes a picture again when the caret leaves the block.
- Code that cannot be drawn is shown as plain source instead of a picture.

## Writing math

There is no menu for math. Type it in LaTeX.

- In a sentence: `$a^2+b^2=c^2$`
- As a block: write it between `$$` lines, or in a ```` ```math ```` code block.
- It is not math if there is a space right after the opening `$` or right before the closing `$`, or if a digit follows the closing `$`. Amounts like `$5 and $10` stay as they are.

## Related pages

- For inserting and editing tables, see [Tables](15-tables.md).
- For Markdown syntax, see [Markdown Syntax](52-markdown.md).
- To exchange documents with their images, see [TextBundle and TextPack](31-textbundle.md).

# Preview and View Modes

A Markdown document is shown in the source editor, where you edit the text, and in the preview, which draws it with formatting. The view mode decides how the two are arranged.

## Which one to use

| View mode | What you see | Use it when |
|---|---|---|
| Editor Only | The source editor. Live preview and editor splitting are available | You edit a lot of text, or want to see two places in one document |
| Editor + Preview | Source editor on the left, preview on the right | You want to check the result while you edit |
| Preview Only | The preview. Editing commands are dimmed | You read or search a finished document |

## Changing the view mode

- Select **View > View Mode > Editor Only**, **View > View Mode > Editor + Preview** or **View > View Mode > Preview Only**. The view mode buttons at the start of the editor toolbar do the same.
- **View > View Mode > Cycle View Mode** (F9) goes Editor Only → Editor + Preview → Preview Only in turn.
- Text and source code documents have no preview, so these commands are dimmed there.
- To always open documents in Preview Only, check "Open Documents in Preview" in **Tools > Settings > General**.

The preview is redrawn shortly after you stop typing. Clicking a task box in the preview switches `[ ]` and `[x]` in the text.

![The split view with the editor and preview side by side](img/20-preview-split.png)

## Reading in Preview Only

- Click the preview, then scroll with ↑, ↓, Page Up, Page Down, Space, Home and End.
- The editor toolbar keeps only Copy, Select All, the find box and Export, and find searches inside the preview.
- Right-click the preview for Copy, Select All, Find, Find Next, Find Previous and Export.

![The preview-only view with the preview search box](img/20-preview-only.png)

## Turning on live preview

In Editor Only, live preview draws the formatting inside the source editor. Only the markup at the cursor shows as plain text.

1. Select **View > View Mode > Editor Only**.
2. Click the eye icon "Live preview" in the status bar. **View > Editor Display > Live Preview** does the same.

- Bold, links and headings take their shape; list bullets, task boxes, quotes, tables, math and diagrams are drawn as pictures.
- Other view modes do not draw it, and the status bar item is hidden. It comes back when you return to Editor Only.
- "Live preview (Editor-only view)" in **Tools > Settings > Editor** is the same setting.

## Scroll sync

- In Editor + Preview, scrolling the editor moves the preview to the content at the editor's top line.
- Whether the editor follows the other way is set by "Scroll the editor when the preview scrolls" in **Tools > Settings > Preview**.
- Double-click the preview to move the editor cursor to that line of the text.

## Splitting the editor

You can see one document in two panes within a tab. This works only in Editor Only.

- **View > Split Editor > Split Top/Bottom** (`Ctrl+Shift+\` / `⇧⌘\`)
- **View > Split Editor > Split Left/Right** (`Ctrl+Alt+\` / `⌥⌘\`)
- **View > Split Editor > Unsplit**

Both panes share the text and the undo history; the cursor, selection and scroll position are separate. Splitting the same way again, or double-clicking the divider, joins them. Switching to another view mode joins them too.

## Large documents and what is not drawn

- For a large document, the preview draws only the part around what the editor shows. After a far scroll, that part is drawn a moment later.
- Only images inside the document folder are shown. Web addresses, images outside the folder and images in unsaved documents show a broken image mark.
- A document nested too deeply is shown as plain text without formatting.
- Embeds of other documents (`![[document]]`) open up to 4 levels deep and up to 64 per document.

## Zooming in and out

- Select **View > Increase Font Size** (Ctrl+= / ⌘=), **View > Decrease Font Size** (Ctrl+- / ⌘-) or **View > Reset Font Size** (Ctrl+0 / ⌘0).
- The − and + buttons and the slider in the status bar do the same. Click the percentage to return to the default size.
- Only the editor and preview text changes; menus and other screen fonts stay the same.
- The limit and whether the zoom is kept are set by "Zoom Limit" and "Remember Zoom" in **Tools > Settings > General**.

## Related pages

- [Screen Layout](03-layout.md)
- [Markdown Syntax](52-markdown.md)
- [Find and Replace](17-find.md)
- [Settings](50-settings.md)

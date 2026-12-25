# Export

You can save a document as a PDF, HTML or Word file, or copy styled HTML into a blog editor. Export makes a copy, and the document does not change.

## Formats

Click **File > Export**(Ctrl+E / ⌘E) to open the Export dialog. Pick a format in the list on the left, and its fields appear on the right.

| Format | Description |
|---|---|
| PDF File | Saved as the preview looks, with Korean fonts embedded |
| HTML File | One HTML file with styles and images inside |
| Word Document (.docx) | Saved without Word or Pandoc |
| TextPack file (.textpack) | A zip file with the text and its images. The open document stays as it is |
| With Pandoc… | Saved with Pandoc. See the Pandoc Formats section below |
| Inline-Style HTML | A fragment for pasting into blog editors. Copied |
| Plain HTML | A complete HTML document with a style tag. Copied |

PDF, HTML, Word and Pandoc can also be run from the command palette (Ctrl+K / ⌘K). Find them by name, such as "Export to PDF...". Each command opens the dialog with that format already selected. These commands are not in the menu bar.

## Export to a File

File formats (PDF, HTML, Word, TextPack and Pandoc) are written straight to the chosen folder, without a Save dialog.

1. Click **File > Export**(Ctrl+E / ⌘E).
2. Pick a format in the list. The extension in the File name box changes to match, and the rest of the name stays.
3. Check "Folder" and "File name". To choose another folder, click **[Browse...]**.
4. To open the saved file right away, turn on "Open after exporting". Executable files are never opened.
5. Click **[OK]**. Pressing Enter also runs it.

**What you see:** The dialog closes, and a "Saved: ..." notification shows the saved path.

> **Note:** If a file with the same name exists, "Overwrite File" asks first. The first selection is "Cancel".

> **Note:** A name the system cannot use (such as `\ / : * ? " < > |`, or a reserved name like `CON`) shows the reason under the field, and **[OK]** is dimmed.

- If you leave out the extension, the format's extension is added. Pandoc picks the format from the extension, so type it yourself.
- The default folder is the document's folder. An unsaved document uses the folder you last exported to.
- The last format, folder and "Open after exporting" setting are remembered.

![The Export window with PDF selected](img/30-export-dialog.png)

## Paste Formats

Inline-Style HTML and Plain HTML are copied to the clipboard without creating a file.

1. Pick a format. The preview on the right shows the result.
2. Click **[OK]**. The dialog closes and a "Copied" notification appears.
3. Paste into a blog or HTML editor.

- Inline-Style HTML puts the styles into each tag's style attribute. Images become placeholders such as "그림 #N.".
- Plain HTML is a complete HTML document with a style tag, and its images are embedded in the document.
- The preview shows only the beginning of a long document (about 64 KB or 600 lines). Copying uses the whole document.

## Pandoc Formats

Pandoc formats (ODT, EPUB and others) appear in the list only when Pandoc is turned on and the program is found.

1. Open **Settings > System > External Tools** and turn on "Use Pandoc".
2. Enter the Pandoc executable in the "Path" box. If the box is empty, Pandoc is searched for automatically.
3. Type the extension in the File name box, such as `.epub`. The extension picks the format.

- If Pandoc does not finish within 2 minutes, it reports a failure.
- Pandoc 2.15 or later is required. Older versions cannot be used.

## Related Pages

- [Export to PDF and Word](06-tut-export.md)
- [Opening and Saving](10-documents.md)
- [Opening Other Document Formats](11-import.md)
- [TextBundle and TextPack](31-textbundle.md)

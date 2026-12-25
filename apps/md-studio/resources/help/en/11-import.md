# Opening Other Document Formats

Open Hangul, Word, Excel and PDF documents and web pages as Markdown documents. The original file is not changed.

## Opening a document file

1. Click **File > Open** (Ctrl+O / ⌘O).
2. Select the document in the open window. You can select several at once.
3. Click the Open button of the open window.

A Markdown file is created in the same folder as the original and opens in a new tab. The format is recognized by the file contents, not by the extension.

| Format | Extension | What is carried over |
|---|---|---|
| Hangul | `.hwp`, `.hwpx` | Body text, outline headings, tables, images |
| Word | `.docx` | Headings, lists, bold and italic, links, tables, images |
| Excel | `.xlsx`, `.xls`, `.ods` | One heading with the sheet name and a table per sheet |
| PDF | `.pdf` | Body text, headings, ruled tables. Page numbers and lines repeated at the top and bottom of every page are left out |

- Formatting that Markdown does not have, such as fonts and text colors, is not carried over. Open the converted document and compare it with the original.
- A scanned PDF shows "This PDF has no text layer" and does not open.
- Dropping a document file onto the window converts and opens it the same way.

## Result file names

- The result is `name.md` in the same folder as the original. Example: `report.docx` → `report.md`
- If a `.md` file or a `name.assets` folder with that name already exists, nothing is overwritten; `name (2).md`, `name (3).md` and so on are used.
- Images are extracted to the `name.assets` folder.
- If the folder is not writable, a save window opens. Choose where to save and the name. If you cancel the save window, that document is not opened.
- When you open several documents at once, they are converted one by one and a "Converted and opened" notification appears at the end.

## Opening a password-protected document

1. Open a Hangul or PDF document that has an open password. The "Password-Protected Document" window opens.
2. Type the password in the "Password" field.
3. Click **[OK]**.

If the password is correct, the document is converted and opened. If it is wrong, "The password is not correct." appears and you are asked again. Click **[Cancel]** to skip the document. The password you type is not saved.

- Password-protected Word and Excel documents cannot be opened. Remove the password in the original program and open the file again.
- Hangul distribution documents cannot be opened.

## Limits

- Up to 2,000 images, 100 MB each and 1,024 MB in total are carried over per document. Images over the limits are skipped, the rest are carried over, and a notification tells how many were skipped.
- A document that is too large shows "The document is too large." and does not open.

## Opening other formats with Pandoc

When "Use Pandoc" is turned on in **Settings > System > External Tools** and Pandoc can be found, documents such as ODT and EPUB open the same way. The result file name and image folder rules are the same as above. If Pandoc cannot be used, opening such a document shows "This format is imported with Pandoc."

## Opening a web page

1. Click **File > Open from URL** (Ctrl+Alt+U / ⌥⌘U). If the clipboard holds an address, it is already in the "Address" field.
2. Type an address that starts with `https://` in the "Address" field. You can also click an address you opened before in the list below the field.
3. To get the images too, select "Download Images Too".
4. Click **[OK]**.

Only the main text of the web page opens in a new document tab. If "Download Images Too" is selected, the document is saved first and the web images are downloaded into a folder next to it.

- An address of a Markdown or text file opens its contents as they are.
- Private and internal addresses are not opened. If the response exceeds 8 MB or does not arrive within 30 seconds, the page does not open.
- If no main text is found, "No main text was found." appears and no document is created.

## Related pages

- To open and save Markdown documents, see [Opening and Saving](10-documents.md).
- To save a Markdown document in another format, see [Export](30-export.md).
- For settings such as "Use Pandoc", see [Settings](50-settings.md).

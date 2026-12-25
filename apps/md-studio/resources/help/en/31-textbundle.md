# TextBundle and TextPack

A TextBundle carries a document's text and images together as one unit. A TextPack is the same bundle packed into a single zip file. This page explains how to open and save bundles, export them, and turn an ordinary document into a bundle.

## Open

1. Click **File > Open**.
2. Select a `.textpack` file, or the `text.md` inside a `.textbundle` folder.
3. The bundle opens as one Markdown document. The tab is named `name.textpack` or `name.textbundle`.

> **Note:** In the Explorer, a `.textbundle` folder is shown as a document, not a folder. You can open it without expanding it.

## Save

Saving a bundle document writes your edited text back into the bundle. Other apps' entries and images stay as they are.

- A `.textbundle` folder is edited in place, and its images are left alone.
- A `.textpack` is unpacked into a temporary folder when opened. Saving rebuilds the whole zip file.
- If the bundle cannot be written, the save does not count as finished, and the document stays marked as modified.
- Closing the tab deletes the temporary folder that holds an unpacked `.textpack`.

## Export as a bundle

1. Click **File > Export**.
2. In the format list, select "TextPack file (.textpack)".
3. Check "Folder" and "File name".
4. Click **[Export]**.

**What you see:** The file is saved at once, without a save dialog. A "Exported to ..." notification shows the number of images.

In the copy, local images that the text links to are copied into an `assets` folder and their links are rewritten. Web image addresses are left as they are. The open document does not change.

> **Note:** You cannot export to the file of a document that is open in a tab.

## Turn a document into a bundle

1. Click **File > Save As**.
2. Type a file name that ends with `.textbundle` (a folder) or `.textpack` (a zip file).
3. Save in the save dialog.

**What you see:** The tab is renamed to `name.textbundle`. Images are copied into the bundle's `assets` folder, and the links in the text change to `assets/file name`. The original file and images stay where they are.

> **Tip:** You can also run "Save as TextBundle..." from the command palette (Ctrl+K / ⌘K). This command is not in the menus. In the save dialog, typing only a name adds `.textbundle` to it.

To go back, save a bundle document with **File > Save As** under a `.md` name. The images are moved to a `name.assets` folder and the links are rewritten. After that, the document is no longer a bundle.

## Insert images

Images pasted into a bundle document are saved in the bundle's `assets` folder, and the images are looked up relative to the `assets` folder next to the text. For how to insert images and links, see [Insert](16-insert.md).

## Related pages

- For the general way to open and save documents, see [Opening and Saving](10-documents.md).
- For TextPack and other export formats, see [Export](30-export.md).
- For image links and inserting images, see [Insert](16-insert.md).

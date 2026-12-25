# Opening and Saving

How to open and save documents. It also covers encoding, read-only mode, damaged documents and files changed by other programs.

## Opening Documents

1. Click **File > Open...** (Ctrl+O / ⌘O).
2. In the Open dialog, select one or more files.

**You will see:** A tab appears for each file. A document that is already open just switches to its tab.

- You can also drop files onto the window.
- **File > Recent Files** reopens recently used documents. A file that no longer exists is reported and removed from the list.
- Text files such as `.txt`, `.log` and `.csv`, and source or config files such as `.js`, `.py`, `.json`, `.jsonl`, `.yaml` and `.toml`, open for editing too. Such tabs offer syntax colors, find and replace and saving only. Preview, outline, formatting, insert and table commands are available for Markdown documents only.
- In a `.json` or `.xml` file, right-click the source editor and select "Format JSON/XML" or "Minify JSON/XML". These commands do not apply to `.jsonl` and `.ndjson` files, where each line is one value.
- A file over 256 MB is not opened, and "the file is too large to open" is shown.

## Opening with a Double-Click

1. Under "File Associations" in **Tools > Settings > Document**, select the types to open.
2. Click **[Apply]**. The state changes to "Associated" and MDStudio appears in the Windows Open with list.
3. In File Explorer, right-click a file of that type and choose another app under Open with.
4. Select MDStudio and choose to always open with this app.

- If "File Associations" is not shown, start from step 3.
- To remove an association, clear the type and click **[Apply]**.
- For "Needs repair", keep the type selected and click **[Apply]**.
- "Ask about file associations at startup" turns the startup question on or off.

## Saving Documents

1. Click **File > Save** (Ctrl+S / ⌘S).
2. For a new document, a save dialog opens. Choose a folder and a file name, then save.

**You will see:** The tab name changes to the file name.

- **File > Save As...** (Ctrl+Shift+S / ⇧⌘S) saves under another name or in another location.
- **File > Save All** saves every open document. Untitled new documents are skipped.
- Closing a modified document or choosing **File > Exit** asks whether to save. Select "Save" or "Don't Save".

## Checking Encoding and Line Endings

The status bar shows the encoding and line ending (CRLF or LF) on the right. The same information is under "Encoding" in **File > Document Info...**.

- A document that is not UTF-8 (CP949, UTF-16) is converted when opened. A notification says "Saving writes UTF-8."
- Saving writes UTF-8. After the first save, a notification "Saved as UTF-8" appears once.
- Set the save format in **Tools > Settings... > Document** under "BOM on save" and "Line endings on save". With "Keep the opened file's", the opened file's BOM and line ending are kept. For the defaults, see [Settings](50-settings.md).

When a document has mixed line endings (CRLF and LF), you are told when it opens. With "Keep the opened file's", saving makes them all the more common one.

## Viewing Read-Only

1. Click **Edit > Read-Only**.

**You will see:** The lock icon in the status bar changes to locked, and the document cannot be edited.

You can also click the lock icon in the status bar to turn it on and off.

## Opening a Damaged Document

A document with bytes that cannot be read as UTF-8 opens read-only with the notification "opened read-only because it contains bytes that cannot be read". You cannot save over the original file.

1. Click **File > Save As...** (Ctrl+Shift+S / ⇧⌘S).
2. In the confirmation dialog, click **[Continue]**. The copy replaces unreadable bytes with replacement characters (�).
3. In the save dialog, enter a name different from the original.

**You will see:** The tab becomes the copy and can be edited and saved like any document. The original is left untouched.

> **Caution:** You cannot save to the same path as the original.

## Files Changed by Other Programs

MDStudio notices when another program changes a file you have open.

- An unmodified document is reloaded automatically. The tab you are viewing shows "changed outside and was reloaded."
- For a modified document, **Tools > Settings... > Document** "Changed outside" applies. Select "Ask", "Reload" or "Keep mine".
- If the file on disk changed since you opened it, saving asks "Overwrite it with the current content?" whatever the setting. Select **[Overwrite]**, **[Reload]** or **[Cancel]**.

> **Caution:** Choosing "Reload" discards unsaved changes.

## Moving Selected Text to a New Document

1. Select the text to move in the source editor.
2. Right-click the selection and select "Move Selection to New Document".
3. In the "New Document Name" dialog, enter a name. The first heading of the selection is suggested.

**You will see:** The selected text moves to a new `.md` file in the folder of the current document, and a `[[name]]` link takes its place. If a document with that name exists, nothing is overwritten and you are asked again.

## Related Pages

- [Opening Other Formats](11-import.md): Hangul, Word, Excel and PDF documents
- [Session Restore, Autosave and Recovery Copies](12-recovery.md)
- [TextBundle and TextPack](31-textbundle.md)

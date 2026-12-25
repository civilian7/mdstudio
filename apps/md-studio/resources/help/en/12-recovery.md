# Session Restore, Autosave and Recovery Copies

MDStudio remembers the open tabs and reopens them the next time it starts. Unsaved content is kept in recovery copies, so it comes back even after an abnormal exit.

## What is kept, and when

| Feature | What it keeps | When |
|---|---|---|
| Session | Open tabs, caret positions, pinned tabs, tab group splits, Explorer folders | When the tab state changes and on exit |
| Autosave | The content of a document saved at least once, written to its file | At the interval you set |
| Recovery copy | The content of unsaved documents (untitled new documents included) | At short intervals while you edit |

## Reopening the last tabs

Session restore is always on.

- On start, the last tabs reopen in the same order, with their carets and pinned state.
- Tabs whose files are gone from disk are not reopened.
- Untitled new documents are not part of the session. If you typed something, you are asked whether to save it on exit.
- When you start the app with a file, only that file opens and the last tabs are not reopened.

## Turning on autosave

1. Open **Tools > Settings > Document**.
2. Enter an interval in seconds in "Autosave interval (s)". With 0, autosave is off.
3. Click **[OK]**.

Autosave only saves documents that already have a file. Files changed outside are not overwritten.
If autosave fails, you are told once per document.

## Recovering after an abnormal exit

1. Start MDStudio again. Recovery copies are restored automatically.
2. When the "Check them and save" notification appears, check the restored tabs.
3. Save with **File > Save** (Ctrl+S / ⌘S).

- If a tab for the same file is open, the restored content goes into that tab and the tab is marked modified. The file on disk stays as it was until you save.
- Other documents, untitled ones included, open in new document tabs.
- A recovery copy is deleted when you save the document or close its tab. A normal exit deletes it too.
- Recovery copies are encrypted and kept in the recovery copy folder.

> **Caution:** If the notification "Recovery copies could not be encrypted" appears, there are no recovery copies for that session. Save often.

## Handling files changed outside

MDStudio notices when another program changes an open file.

- If you have not edited the document in the app, it reloads without asking.
- If you have edited it too, the "Changed outside" setting in **Tools > Settings > Document** decides.
  - "Ask": in the "File Changed" window, **[Yes]** reloads and **[No]** keeps the current content. A document in another tab asks when you select that tab.
  - "Reload": discards unsaved changes and loads the content on disk.
  - "Keep mine": keeps the current content.
- If the file is deleted, the tab keeps its content. Saving creates the file again.
- Saving a file changed outside always asks, whatever the setting. Select **[Overwrite]** or **[Reload]**.

## Starting without the last tabs

Add `--clean` when starting the app to skip reopening the last tabs and recovery copies.
Recovery copies are not deleted, so they come back the next time you start without `--clean`.

## Related pages

- For opening, saving and encodings, see [Opening and Saving](10-documents.md).
- For the other items in the settings window, see [Settings](50-settings.md).
- For where your data is stored and how to delete it, see [My data and security](61-data.md).

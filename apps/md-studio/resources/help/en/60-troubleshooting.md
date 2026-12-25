# Troubleshooting and FAQ

Common problems, grouped by symptom. Look them up by the text shown in the notification.

## When a document looks garbled or does not open

**The text looks garbled.**
The encoding is detected in this order: BOM, UTF-8, CP949. A document written in any other encoding may show garbled text or open read-only. Save it as UTF-8 in the original program and open it again.

**The document opens read-only and cannot be edited.**
- If "opened read-only because it contains bytes that cannot be read" appeared, the document is damaged. Make a copy with **File > Save As...** (Ctrl+Shift+S / ⇧⌘S) and edit the copy.
- Without that notification, **Edit > Read-Only** is on. Click the lock icon in the status bar to turn it off.

**The document does not open.**
- "The file is too large to open": the file is over 256 MB. Split it with another tool, then open it.
- "Opening was stopped because the file did not respond": reading the file took too long. Open it again a little later.
- "The file was not found and was removed from the recent list": the file was moved or deleted. Open it from its new location with **File > Open...** (Ctrl+O / ⌘O).

## A notification says program files are missing

"Some program files are missing. Please reinstall MDStudio." means that part of the `resources` folder next to the program is missing.

- If you installed the app, install it again.
- If you run it from an extracted archive, extract the whole archive again instead of moving only the executable.

## When another format cannot be imported

- "This PDF has no text layer": the PDF is a scan. Open a PDF that went through text recognition (OCR), or the original document.
- "The password is not correct": type the password again. For password-protected Word and Excel documents, remove the password in the original program first.
- "Distribution documents have an encrypted body and cannot be imported": Hangul distribution documents cannot be opened.
- "This format is imported with Pandoc": documents such as ODT and EPUB open only when "Use Pandoc" is on and Pandoc can be found.
- For "The document is too large." or missing images, see the limits in [Opening Other Document Formats](11-import.md).

## When saving fails

**A save error notification appears.**
The notification shows the file path and the reason reported by the operating system. When saving fails, the file on disk stays as it was and the tab stays modified. Save to a folder you can write to with **File > Save As...** (Ctrl+Shift+S / ⇧⌘S).

**"Overwrite it with the current content?" is asked.**
Another program changed the file before you saved. **[Overwrite]** writes the current content; **[Reload]** replaces it with the content on disk.

**"Saved as UTF-8" appears.**
CP949 and UTF-16 documents are also saved as UTF-8 only. If you need the original encoding, convert the file in another program.

## Notifications that another program changed the file

- "changed outside and was reloaded": the document had no edits, so the new content was loaded.
- The "File Changed" window: the document has edits in the app too. **[Yes]** reloads and **[No]** keeps the current content.
- "was removed from disk. Saving will create it again.": the content in the tab stays as it is.

Change how this is asked with the "Changed outside" setting ([Session Restore, Autosave and Recovery Copies](12-recovery.md)).

## Unsaved content and abnormal exits

- After an abnormal exit, recovery copies come back by themselves when you start the app again. When "Check them and save" appears, check the tabs and save them.
- A document closed with "Don't Save" cannot be recovered. Recovery copies are deleted when you close the tab or exit normally.
- If "Recovery copies could not be encrypted, so none were written" appears, there are no recovery copies for that run. Save often.
- "The last run ended abnormally" means diagnostic files were kept on this PC. They are not sent anywhere automatically. Open their location with "Open Log Folder" and "Open Crash Folder" in **Tools > Settings > System**.

> **Note:** Diagnostic files can contain document content. When you contact support, describe what you were doing and what text appeared.

## Exported PDFs and images

- "No Korean font found": there is no Korean font to embed in the PDF. Install one of Malgun Gothic, Noto Sans CJK KR or NanumGothic.
- "were not found and were left out": missing images and images outside the document folder are not put in the PDF.
- Images linked by a web address are not included in the PDF. Download them next to the document with **Tools > Download Web Images**, then export.
- If the preview shows a broken image mark, save the document and keep the image inside the document folder. Web addresses, images outside the folder and images in unsaved documents are not shown in the preview.

## When AI does not answer

- "No key for": save a key in **Tools > Settings > AI**. Click **[Test Connection]** and check that "Connected" appears.
- "Press [Detect Again] in Settings > AI": check that the CLI you want is installed, then click **[Detect Again]** in **Tools > Settings > AI**.
- "Select the text for AI first.": select text in the editor and run the action again.
- "The answer was cut at the output limit": raise "Max output tokens".

## When an AI app cannot connect to MDStudio

- If the server icon in the status bar shows "MCP server off", click **Tools > MCP Server** to turn it on.
- "Cannot start the MCP server": the port may be used by another program. Change "Port" in **Tools > Settings > MCP**, then paste the connection settings again with **[Copy]**.
- If the tools that edit documents do not appear, select "Allow write tools".

## Related Pages

- [Opening and Saving](10-documents.md)
- [Export](30-export.md)
- [AI](40-ai.md)
- [AI Agent Connection (MCP)](41-mcp.md)
- [Settings](50-settings.md)

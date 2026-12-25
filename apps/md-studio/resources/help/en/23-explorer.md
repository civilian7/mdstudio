# Explorer

In the Explorer tool window, you browse the files of your work folders, open documents, and create and organize files and folders.

## Open the Explorer

1. Click **View > Tool Windows > Explorer**(Ctrl+Shift+E / ⇧⌘E).
2. The Explorer opens in the left tool window.

The tree has two sections. The "Workspace" section holds the folders you have opened (work folders), and the "This PC" section lists your drives. Click a section header line to collapse it.

## Open a Work Folder

1. Click **File > Open Folder**.
2. Select a folder in the folder dialog.
3. The folder is added to the "Workspace" section.

- The **+** in the section header opens the "Choose Root Folder" window. Select a folder and press Enter.
- To pin a folder from the "This PC" section, use **On a folder, right-click > Add to Workspace**.
- On a work folder row, "Move Up" and "Move Down" change the order, and "Change Root Folder" swaps the folder.
- "Remove from Workspace" only removes it from the list. The disk is untouched.

## Open Documents

1. Double-click a file, or select it and press Enter.
2. The document opens in a tab. One click on a folder expands or collapses it.

- Text and source code files open too. Files that cannot be opened look dimmed.
- When you change the current document, the Explorer expands and selects that file.
- Type in the "Filter by name" box to show only items whose name contains the text.

## Create and Rename

1. Right-click a folder and select "New File" or "New Folder".
2. Type the name in the input box inside the tree and press Enter. A new file opens right away.

- A new file name without an extension gets `.md`.
- Rename with F2 or "Rename". Esc cancels, and clicking elsewhere confirms.
- If the name already exists or cannot be used, the input box stays with a reason such as "That name cannot be used."
- When you rename or move an item, open tabs follow the new path.

## Copy, Move, and Delete

1. Select items and press Ctrl+C / ⌘C (copy) or Ctrl+X / ⌘X (cut). Click with Ctrl / ⌘ or Shift / ⇧ held to select several items.
2. Select the target folder and press Ctrl+V / ⌘V. If the same name exists, the copy is named `name (2)`.

- Drag items onto a folder to move them within the same work folder.
- Delete or "Move to Recycle Bin" runs only after you click **[Move to Recycle Bin]** in the confirmation window. Nothing is deleted permanently.

## Context Menu

Only the items that fit where you clicked appear. "Show Hidden Files" and "Refresh Explorer" are in the work folder row menu and in the command palette (Ctrl+K / ⌘K).

- **File**: "Open", "Register as Link", "Cut", "Copy", "Paste", "Copy Path", "Copy Relative Path", "Reveal in File Explorer", "Rename", "Move to Recycle Bin"
- **Folder**: the File items plus "New File", "New Folder", "Add to Workspace", and more.
- **Work folder row**: "New File", "New Folder", "Open Folder", "Paste", "Copy Path", "Show Hidden Files", "Remove from Workspace", and more.

## Keys

| Key | Action |
|---|---|
| ↑ ↓ PgUp PgDn Home End | Move. Shift+↑↓ / ⇧↑↓ extends the selection |
| ← / → | Collapse or go to parent / expand or go to first child |
| Enter | Open a file; expand or collapse a folder |
| Ctrl+F / ⌘F | Go to the "Filter by name" box |
| F2 / Delete | Rename / move to the Recycle Bin |
| Shift+Alt+C / ⌥⇧C, Shift+Alt+R / ⌥⇧R | Copy path / reveal in File Explorer |
| Alt+↑ / ⌥↑ | Up one folder |
| Esc | Cancel name input; otherwise clear the selection and return to the editor |

## Register as Link

This adds the selected document to `links:` of the current document. The links appear under "Linked documents" in the [Outline](21-outline.md).

1. Keep a saved document open.
2. Select one or more Markdown documents in the Explorer.
3. Select **On a file, right-click > Register as Link**.

- Each `links:` entry is added as a path relative to the current document's folder, one per line, and new documents go to the end.
- Existing links and the document itself are not added. You cannot register in an unsaved or read-only document.
- Undo one step at a time with **Edit > Undo**.

## Related Pages

- [Find and Replace](17-find.md): searching inside folders
- [Outline](21-outline.md)
- [Opening and Saving Documents](10-documents.md)

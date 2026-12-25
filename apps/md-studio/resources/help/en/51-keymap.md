# Changing Shortcuts

Change or clear the shortcut of each command. Shortcuts are changed on the **Keyboard Shortcuts** page of the settings dialog.

> **Note:** A changed shortcut applies and is saved at once. It stays even if you press **[Cancel]** in the settings dialog.

## Opening the Shortcuts Page

1. Select **Tools > Settings**(Ctrl+, / ⌘,).
2. Click the "Keyboard Shortcuts" category in the settings dialog.

"Keyboard Shortcuts..." in the command palette (Ctrl+K / ⌘K) opens the same page.

## Changing a Shortcut

1. Type a command name, ID, menu or key in the search box ("Search by command name, ID, menu or key"). For example: `format.bold`, `ctrl-b`
2. Pick a command in the list and click **[Assign Key]**. Pressing Enter or double-clicking the command does the same.
3. When "Press a key…" appears, press the key. Press Esc to stop.
4. **[Replace]** sets the command's key to the key you pressed. **[Add]** adds it to the current keys.
5. If another command uses the same key, the "Shortcut Conflict" dialog appears. Press **[OK]** to remove the key from that command and assign it.

## Clearing and Resetting

- **[Clear]** removes all keys of the selected command. No confirmation appears.
- Pressing Delete in the list opens "Clear Shortcut". Press **[OK]** to remove the keys.
- **[Reset]** restores the selected command to its default key. It is available only for changed commands.
- **[Reset All]** restores every changed shortcut. Confirm in "Reset All Shortcuts" with **[OK]**.

A ● mark in front of a key means the command was changed. The warning icon means the key overlaps with another command in the same context.

## Keys That Cannot Be Assigned

The dialog gives the reason when you press one of these keys. The shortcut is not assigned.

| Key | Reason |
|---|---|
| Letters, Enter, Tab, Esc, or arrows without Ctrl or Alt (⌃, ⌥ or ⌘ on macOS) | The editor and input fields use them. F1–F24 may be used alone |
| Ctrl+C, V, X, Z, Y, A / ⌘C, V, X, Z, Y, A | Essential editing keys such as copy, paste and undo |
| Alt+Tab / ⌘Tab, Alt+F4 / ⌘Q, and similar | The operating system uses them |
| Alt / ⌥ with a menu bar letter | Menu bar access keys |
| Four or more keys in one stroke | A stroke can have at most 3 keys |

## Editing the File

1. Run "Open Keymap File" from the command palette (Ctrl+K / ⌘K). If the file does not exist, it is created and opened in an editor tab.
2. Write entries like `"format.bold" = ["ctrl-shift-b"]`. An empty list `[]` means no key.
3. Save, then run "Reload Keymap" from the command palette. Unknown commands and keys that cannot be assigned are skipped.

> **Caution:** When you change a shortcut in the settings dialog, the app rewrites `keymap.toml`. Comments you wrote in it are removed.

## Editor Keymap

Click **[Editor Keymap...]** at the bottom of the page to choose a layout such as Visual Studio, Borland, JetBrains or VS Code. Check the number of changed commands and click **[OK]**. It is not in the command palette.

## Viewing Shortcuts in the Appendix

Press F1 and select "Appendix: Shortcuts" at the end of the contents. "Keyboard Shortcuts" in the command palette opens it too. Only commands with keys are listed, grouped by menu. The table is built when the window opens.

## Related Pages

- [Settings](50-settings.md)
- [Screen Layout](03-layout.md)
- [Editing](14-editing.md)

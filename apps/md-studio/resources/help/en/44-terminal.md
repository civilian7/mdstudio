# Terminal

A shell (PowerShell, cmd, Git Bash, and so on) runs in the **Terminal** tab of the tool window below. It is a tool window, so you can move it to another dock or group it with other tabs.

## Open and Close

1. Click **View > Tool Windows > Terminal** (``Ctrl+` `` / ``⌘` ``).
2. The first time it opens, one terminal starts automatically.
3. Press ``Ctrl+` `` / ``⌘` `` again to close it. Focus returns to where it was before (or to the editor if there was none).

## New Terminals and Shells

1. Click **View > Tool Windows > New Terminal** (``Ctrl+Shift+` `` / ``⇧⌘` ``).
2. The **+** button on the toolbar opens a new terminal with the shell you set.
3. Click the **▾** button to open the "Choose Shell" list, and pick another shell there.
4. Click **×** ("Close") next to the terminal name to close it. The running shell and its child processes end too.
5. When a shell exits, a notice appears on the bottom line and a "Restart" button appears. Click it to start again with the same settings.

## Keys

When the terminal has focus, keys go to the shell. Ctrl+C / ⌃C interrupts, and Ctrl+D / ⌃D, Ctrl+Z / ⌃Z, Tab, Esc, and Alt+digit / ⌥digit also go to the shell. Only these keys reach the application:

| Key | Action |
|---|---|
| F1 | Help |
| Ctrl+Tab / ⌃Tab, Ctrl+Shift+Tab / ⌃⇧Tab | Switch document tabs |
| Ctrl+F4 / ⌃F4, Alt+F4 / ⌘Q | Close document or window |
| ``Ctrl+` `` / ``⌘` `` | Show or hide the terminal |
| ``Ctrl+Shift+` `` / ``⇧⌘` `` | New terminal |
| Ctrl+Shift+F / ⌃⇧F | Find in the terminal. Outside the terminal, see [Find and Replace](17-find.md) |

Keys used inside the terminal: Ctrl+Shift+C / ⌘C copies, Ctrl+Shift+V / ⌘V pastes, and Ctrl+Shift+A / ⌘A selects all. Ctrl+Insert and Shift+Insert work the same way. Shift+PageUp / ⇧Page Up and Shift+PageDown / ⇧Page Down scroll the scrollback, and Shift+Home / ⇧Home and Shift+End / ⇧End jump to the top and bottom. Inside a full-screen program, that program receives these keys instead.

> **Note:** Ctrl+C / ⌃C interrupts; it does not copy. To copy, use Ctrl+Shift+C / ⌘C.

## Find

1. Press Ctrl+Shift+F / ⌃⇧F in the terminal. Selected text fills the search box.
2. Type the search text. The whole scrollback is searched literally, and matches are highlighted. The box shows the placeholder "Find in terminal".
3. Enter or F3 goes to the next match. Shift+Enter / ⇧⏎ or Shift+F3 / ⇧F3 goes to the previous one.
4. Click the **Aa** button ("Match Case") to match case.
5. Press Esc to close the find bar. Focus returns to the terminal.

Keys typed in the find bar never reach the shell.

## Mouse

- Drag to select text. Double-click selects a word, triple-click selects a line, and Alt+drag / ⌥drag selects a block.
- The wheel scrolls the scrollback. Drag the scroll bar on the right, or click outside its thumb, to move one screen at a time.
- In a program that uses the mouse, such as vim or less, clicks and the wheel go to that program. Hold Shift / ⇧ to select text again.
- The middle button pastes. The right-click menu has "Copy", "Paste", "Select All", and "Clear Scrollback".

## Paste

Pasting several lines may run them one by one, so MDStudio first shows the "Paste multiple lines?" dialog. Click **[Paste]** to paste. Line ends become a single CR, and control characters other than tab, such as ESC, are removed.

## Settings

Change these in **Tools > Settings > Terminal**. In the settings file they are in the `[terminal]` section. Changes apply to new terminals.

For default values, see the default value table on the [Settings](50-settings.md) page.

| Setting | Meaning |
|---|---|
| Shell | `auto` (looks for PowerShell 7, then Windows PowerShell, then cmd), `pwsh`, `powershell`, `cmd`, `gitbash`, or a program path |
| Scrollback lines | 500 to 100,000 lines |
| Font size | 8 to 40. 0 uses the editor font size and follows zoom |
| Blinking cursor | Whether the cursor blinks |
| Confirm multi-line paste | When off, several lines are pasted at once |
| Start in the current document's folder | When off, starts in the home folder |
| Pass the current document path as an environment variable | When on, `LUMI_DOC` holds the path of a saved document. Nothing else and no secrets are passed |

## Good to Know

- Only your own input reaches the shell. AI, plugins, and MCP have no way to send text to the terminal.
- Windows 10 version 1809 or later is required.
- Text being composed with an input method is underlined until it is confirmed.
- Windows PowerShell 5.1 (`powershell.exe`) cannot print emoji. Use PowerShell 7 (`pwsh`) instead.

## Related Pages

- [Tabs, Tab Groups, and Tool Windows](24-tabs-windows.md)
- [Find and Replace](17-find.md)
- [Settings](50-settings.md)

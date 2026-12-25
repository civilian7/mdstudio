# External programs

Register programs you use often and run them straight from the Tools menu. You can pass the current document's path or the selected text as arguments, and capture a program's output in the Messages window or a new document.

## Register a program

1. Click **Tools > Configure External Programs**. Once programs are registered, this command is at the bottom of the "External Programs" submenu.
2. Click the **[Add]** button.
3. Click the **[Browse...]** button next to "Program" and select the program file (.exe). "Name" is filled with the program name; you can change it.
4. Type the values to pass in "Arguments". The **[Macro]** button appends a macro from the table below.
5. If needed, set "Working folder" and "Output", and turn on "Save the current document before running".
6. Click the **[Save]** button. The **[Cancel]** button discards your changes.

Use the **[Up]** and **[Down]** buttons to reorder the list and the **[Delete]** button to remove a program. You can register up to 20 programs.

## Run a program

- Click the program's name in the "External Programs" submenu of the Tools menu.
- In the command palette (Ctrl+K / ⌘K), type `External Program:` followed by the name.
- To use a shortcut, assign a key to the commands "External Program 1" to "External Program 20" in [Change shortcuts](51-keymap.md). The number is the position in the dialog's list. If you reorder the list, the key stays with the position.

## Macros

Macros work in the arguments and the working folder. Names are not case-sensitive.

| Macro | Value |
|---|---|
| `$(FilePath)` | Full path of the current document |
| `$(FileDir)` | Folder of the current document |
| `$(FileName)` | File name of the current document |
| `$(FileBase)` | File name without extension |
| `$(SelText)` | Selected text |
| `$(Line)` | Caret line number |
| `$(Column)` | Caret column number |
| `$(WorkspaceDir)` | Explorer work folder |

- Arguments are separated by spaces. Wrap a value that contains spaces in `"…"`. A macro value is passed as one argument even if it contains spaces.
- To pass the characters `$(` literally, write `$$(`.
- File macros need a saved document. Programs with an unknown macro are not saved.
- If "Working folder" is empty, the program runs in the document's folder, or in the program's folder for an unsaved document.

## Capture output

| Output | What happens |
|---|---|
| Don't capture | The program is only started. Console programs open their own window. |
| Messages window | The output and exit code go to the **Messages** tab of the bottom tool window. |
| New document | The output opens as a new, unsaved document tab. |

- Up to 1 MB of output is captured, and the program is ended after 120 seconds. To stop it earlier, click **Stop Running Program** in the "External Programs" submenu.
- Output is read as UTF-8, otherwise in the Korean Windows encoding (CP949).

## Use it safely

- Programs run without a shell (command prompt). Batch files (.bat, .cmd) and scripts can't be registered.
- If you register a shell or script runner such as Command Prompt or PowerShell, the program is not run when a macro value contains special characters such as `&`, `|`, `"` or `%`.
- A macro at the start of an argument whose value begins with `-` could be read as an option, so the program is not run.
- Entries added by editing the settings file show the command and ask for confirmation the first time they run.
- Programs on network paths are not run.

> **Note:** AI chat, MCP and plugins can't run external programs.

## Related pages

- [Terminal](44-terminal.md)
- [Change shortcuts](51-keymap.md)
- [Settings](50-settings.md)

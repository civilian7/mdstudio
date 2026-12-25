# Settings

The Settings dialog changes how the app behaves: fonts, saving, the editor, the preview and more. The default tables on this page show the values after a fresh install.

## Open the Settings Dialog

1. Click **Tools > Settings**(Ctrl+Alt+S / ⌃⌥S). Ctrl+, / ⌘, does the same.
2. Select a page in the list on the left. The first time "General" opens; after that, the page you saw last.
3. Change values and click **[OK]**.

- The pages are General · Document · Editor · Keyboard Shortcuts · Preview · Syntax colors · AI · MCP · Updates · System · Terminal, in this order (the Microsoft Store edition has no Updates page).
- Changes show on screen at once while the dialog is open; they are written to the file only by **[OK]** or Enter.
- **[Cancel]** or Esc puts back the values from when the dialog was opened.
- If a value is invalid, a red message appears and **[OK]** keeps the dialog open.
- Shortcut changes, saving an API key or proxy password, creating an MCP token, registering an AI app and **[Apply]** in File Associations take effect at once and are not undone by **[Cancel]**.
- **[Open Settings File]** opens the settings file `config.toml`.

## Defaults

### General

| Item | Description | Default |
|---|---|---|
| "Name", "Organization", "Email" | Author, organization and email in templates | Empty |
| "UI font", "Editor font" | Menus and windows / editor and code | Malgun Gothic / D2Coding |
| "UI font size", "Editor font size" | | 13 / 13 |
| "Zoom Limit" | Limit for making fonts larger | "Max" |
| "Remember Zoom" | | On |
| "Remember Window Position and Size" | | On |
| "Open Documents in Preview" | Opened documents show Preview only | Off |
| "Open Home tab at startup" | | On |

### Document

| Item | Description | Default |
|---|---|---|
| "BOM on save", "Line endings on save" | A new document uses CRLF | "Keep the opened file's" |
| "Tab width" | 1–16, from newly opened tabs | 4 |
| "Autosave interval (s)" | 0–3600, 0 = off, saved documents only | 0 (off) |
| "Changed outside" | When another program changes a document you are editing | "Ask" |
| "Download web images of pasted text next to the document" | | Off |
| "Exported math" | How math looks in HTML and PDF exports | "Picture (typeset)" |
| "Default document folder" | Empty = the last folder | Empty |
| "Recent files" | 1–8 | 8 |
| "Ask about file associations at startup" | [Opening with a double-click](10-documents.md) | On |

### Editor

| Item | Description | Default |
|---|---|---|
| "Show line numbers", "Show folding margin", "Show indent guides" | | On |
| "Soft wrap", "Show Mini Toolbar", "Highlight caret line" | | On |
| "Line spacing" | Multiple of the font size, 1–3 | 1.5 |
| "Right margin guide" | Columns, 0 = none | 0 |
| "Find match color", "Current Match Color" | | "Theme default" |
| "Box tree line style" | | "Box drawing (├─)" |
| "Markdown lint (editor underlines, Problems window)" | Shows [Problems](22-problems.md) | On |
| "Live preview (Editor-only view)" | | Off |
| "Open while typing (off = Ctrl+Space only)" | Completion list | On |
| The five completion kinds | Language names, syntax snippets, emoji, link targets, snippets | All on |

### Preview

| Item | Description | Default |
|---|---|---|
| "Body width" | Max width (px), 0 = fit the window | 0 |
| "Show properties above the document" | Document properties (front matter) on top | On |
| "Table tools (sort, copy, edit)" | | On |
| "Keep a minimum table column width (160px)" | | Off |
| "Wrap text in table cells (off: one line, always scroll)" | | On |
| "Expand embeds ![[note]]" | | On |
| "Scroll the editor when the preview scrolls" | | On |

### AI · MCP · System · Terminal

| Item | Description | Default |
|---|---|---|
| Default AI provider (**[Use as Default]**) | AI | One installed CLI (in the order Claude Code CLI, Codex CLI, Gemini CLI). None if no CLI is installed. Not picked automatically when an API key is saved for a provider |
| "Max output tokens" | AI, 256–64000 | 4096 |
| "Save the conversation after each answer" | AI | On |
| "Keep for (days, 0 = forever)" | AI chat history | 30 |
| "Enable the MCP server", "Allow write tools" | MCP | Off |
| "Share user info with AI apps (name, organization, e-mail)" | MCP | Off |
| "Port" | MCP, 1024–65535 | 7710 |
| "Check for updates at startup" | Updates. When a new version exists you are told, and **[Update]** downloads it and replaces the app when it exits. **Help > Check for Updates** checks on demand. The Microsoft Store edition has no such page (the Store updates it) | On |
| "Proxy" | System | "Use System Settings (Recommended)" |
| Proxy address, bypass list, account | System, with "Manual". Separate bypass addresses with `;` | Empty |
| "Use Pandoc" | System | Off |
| "Name search index" | System | "Scan folders" |
| "Keep Diagnostic Log" | System | On |
| "Log level", "Keep logs (days)" | System | info / 14 |
| "Crash Evidence (Minidumps)" | System | "Keep and Ask at Next Start" |
| "Minidumps to Keep" | System, 3, 10, 30 or 100 | 10 |
| "Tell me about abnormal exits at the next start" | System | On |
| "Shell" | Terminal | "Automatic" |
| "Scrollback lines" | Terminal | 5000 |
| "Pass the current document path as an environment variable" | Terminal | Off |

### Outside the Settings Dialog

| Item | Where to change | Default |
|---|---|---|
| Theme | The "Toggle Theme" button in the title bar | Dark |
| View mode | **View > View Mode** | Editor + Preview |
| Syntax highlighting | **View > Editor Display > Syntax Highlighting** | On |
| Heading path | **View > Editor Display > Heading Path** | On |
| Syntax colors | **Tools > Settings > Syntax colors** | Empty (theme colors) |
| Tool window layout | Drag tabs and borders; Reset Layout in the command palette | Explorer and Outline on the left (17% of the window width, 200-260px), AI Chat open on the right (25% of the window width, 300-420px) |

## Where the Settings Are Stored

Settings are stored in `config.toml` in the settings folder, and changed shortcuts in `keymap.toml`. The folder path is shown under "Settings folder" in **Tools > Settings > Document**; **[Open Folder]** opens it.

- The button on the same row switches between Portable (a `config` folder next to the program) and Installed (the per-user settings folder). The new location is used from the next start.
- If the environment variable `MDSTUDIO_CONFIG_DIR` names a folder, that folder is used as the settings folder.

## Command-Line Options

Run `MDStudio.exe [options] [files...]`. Options may start with `--`, `-` or `/`.

| Option | What it does |
|---|---|
| File path | Opens that document. You can give several |
| `--clean` | Starts without reopening the last tabs and recovery copies |
| `--size 1280x800` | Window size (width x height, each 320–8192) |
| `--pos X,Y` | Window position. Negative values are allowed |
| `--monitor N` | Monitor number for the window (1–16). Without `--pos`, the center of that monitor |

- You can also write `--size=1280x800` with `=`. An invalid value makes only that option ignored.
- If MDStudio is already running, the files are passed to the running window.

## Related Pages

- [Session Restore, Autosave and Recovery Copies](12-recovery.md)
- [Preview and View Modes](20-preview.md)
- [Changing Shortcuts](51-keymap.md)
- [Terminal](44-terminal.md)

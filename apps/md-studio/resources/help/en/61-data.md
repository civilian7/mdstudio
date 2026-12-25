# Your Data and Security

This page lists the files MDStudio keeps on this PC and what it sends off the PC. Documents stay where you save them; the app keeps its own files in the folders below.

## What is stored on this PC

Locations are for Windows.

| Folder | Default location | Contents |
|---|---|---|
| Settings folder | `%APPDATA%\MDStudio` | Settings `config.toml` (including recent files, folders and URLs), shortcuts `keymap.toml`, AI chat history `ai-chat-history.db`, your templates and snippets, plugins |
| Data folder | `%LOCALAPPDATA%\MDStudio` | Session `session.json`, bookmarks, Find in Files history, recovery copies `recovery`, work folders of open TextPacks `textpack` |
| Log folder | `%LOCALAPPDATA%\MDStudio\data\logs` | Diagnostic logs, abnormal-exit reports and minidumps (`crashes`) |

- Switching to portable makes the `config` folder next to the program the settings folder. The data and log folders stay where they are.
- Open the settings folder with **[Open Folder]** in **Tools > Settings > Document**.
- Open the log folder with **[Open Log Folder]** or **[Open Crash Folder]** in **Tools > Settings > System**.
- Recovery copies are stored encrypted. For how they work, see [Session Restore, Autosave and Recovery Copies](12-recovery.md).
- Chat history holds only questions, answers and the names of attached material. It does not hold document text.
- A minidump holds memory of the running app, so it may contain document content. It stays on this PC.
- Turning off "Keep Diagnostic Log" in **Tools > Settings > System** stops writing logs from the next start.
- Setting "Crash Evidence (Minidumps)" to "Don't Keep" stops keeping minidumps.

## What Changes Outside the App

These change when you run the action or allow it in a dialog.

| Feature | What changes |
|---|---|
| File associations | The current user's Windows Open with information |
| MCP **[Register]** | The settings of the AI app you chose |
| D2Coding font installation | The current user's font folder and font list |

MCP entries registered by an earlier MDStudio version are updated to the new format at startup without asking. Entries you edited and entries for other servers are left as they are.

**Help > Privacy Policy** opens the policy in your browser.

## API keys and passwords

AI API keys, the MCP connection token, plugin secrets and the proxy password are stored in the operating system's key store (Windows Credential Manager). They are not written to the settings file or the logs.

## What leaves this PC

MDStudio does not send usage statistics or error reports. The following features use the network when you run them.

| Feature | Sent to | What is sent |
|---|---|---|
| AI tasks and AI chat | The AI provider you set up | Your question and the material you selected |
| Agent mode | The installed AI CLI (the CLI does the sending) | Your question and documents within the scope you allowed |
| **File > Open from URL** | The address you entered | A request for the page |
| **Tools > Download Web Images** | Image addresses in the document | Requests for the images |
| Plugins with internet access | Addresses the plugin declares | The plugin's requests |

- The first time you send to an AI provider, a window shows where it goes. For details, see [AI](40-ai.md).
- With "Download web images of pasted text next to the document" on, images are also downloaded when you paste.
- The preview does not load web images; it shows a broken-image placeholder instead.
- The MCP server accepts connections only from this PC (`127.0.0.1`), and only when you turn it on.

## Deleting your data

| What | How |
|---|---|
| Recent files list | **File > Recent Files > Clear Recent Files** |
| AI chat history | **[Clear chat history]** in **Tools > Settings > AI** |
| AI keys, MCP token, plugin secrets | **[Delete all saved keys and tokens]** in **Tools > Settings > AI** |
| Logs and minidumps | Files in the folders opened with **[Open Log Folder]** or **[Open Crash Folder]** |

- Chat history is deleted after its retention period, and only the most recent log files, up to the log retention days, are kept. For the defaults, see [Settings](50-settings.md).
- To delete all settings and history, exit MDStudio and delete the settings folder and the data folder. The next start uses the defaults.

> **Caution:** Deleted chat history, keys and folders cannot be restored. Deleting the data folder also removes the recovery copies.

## Related pages

- [Session Restore, Autosave and Recovery Copies](12-recovery.md)
- [AI](40-ai.md)
- [AI Agent Connection (MCP)](41-mcp.md)
- [Settings](50-settings.md)

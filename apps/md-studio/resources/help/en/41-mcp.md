# AI Agent Connection (MCP)

AI agents such as Claude Desktop, Claude Code, Codex CLI and Gemini CLI can read the documents open in MDStudio and, with your permission, edit them. The connection uses the standard MCP (Model Context Protocol).

If this is your first connection, follow the tutorial [Control MDStudio with AI Agents (Claude, Codex, Gemini CLI)](45-tut-agents.md) for the setup and example requests step by step.

## Turning on the server

1. Open **Tools > Settings > MCP** and select "Enable the MCP server".
2. If another program uses the same port, change "Port". Changing it while the server is on reopens the server on the new port.

You can also click **Tools > MCP Server**, or click the server icon in the status bar, to turn it on and off. Hover over the icon to see whether it is on or off.

For the default values, see [Settings](50-settings.md).

## Connecting an AI app

AI apps connect through the `MDStudio.MCP` program in the MDStudio folder. It reads the token from this PC's key store and sends it to the server.

1. Under "Connect AI Apps" in **Tools > Settings > MCP**, click **[Copy]** on the row of the app you use.
2. Paste it as shown in the table below.
3. Open the AI app while the server is on. If `mdstudio` appears in the list from the "Check" column, the connection works.

| App (row in Settings) | What is copied | Where to paste | Check |
|---|---|---|---|
| Claude Desktop | `mcpServers` settings | Into `%APPDATA%\Claude\claude_desktop_config.json`, then restart Claude Desktop | Claude Desktop's tool list |
| Claude Code | `claude mcp add --scope user mdstudio -- …` command | Run it in a terminal | `claude mcp list` |
| Codex | `[mcp_servers.mdstudio]` settings | At the end of `%USERPROFILE%\.codex\config.toml` | `codex mcp list` |
| Gemini CLI | `mcpServers` settings | Into `%USERPROFILE%\.gemini\settings.json` | `/mcp` in Gemini CLI |

- If the file already has `mcpServers`, add only the `mdstudio` entry inside it. If the Codex file already has `[mcp_servers.mdstudio]`, delete that part before pasting.
- The Gemini CLI settings do not include `trust`, which skips tool confirmations. MDStudio's confirmation dialog appears regardless of the agent's settings.
- For each agent's detailed steps, see step 2 of the tutorial [Control MDStudio with AI Agents (Claude, Codex, Gemini CLI)](45-tut-agents.md).

If an app's row has a **[Register]** button, you can connect without pasting.

1. To register Claude Desktop, first quit it completely, including from the tray.
2. Click **[Register]** on the app's row.
3. Review the change in the confirmation dialog and click **[Register]**.

- For Claude Desktop and Codex, the original settings file is kept as `.bak`.
- Claude Code requires the `claude` command to be installed.
- Gemini CLI connects only with **[Copy]**.

The copied text does not contain the token. You can also copy the Claude Desktop settings with "Copy Claude Desktop Config" in the command palette (Ctrl+K / ⌘K).

Under "Connect", "Token" shows only the first and last four characters. Click **[Show]** to see all of it, or **[Regenerate]** to create a new one. Regenerating reopens a running server with the new token. Only connections where you pasted the token yourself need to be set up again.

> **Note:** After you change the port, click **[Copy]** again and paste the new text.

## Tools

The tools an AI app can use fall into four kinds.

| Kind | Example tools | Confirmation |
|---|---|---|
| Reading | `list_documents`, `read_document`, `get_outline`, `get_selection`, `get_stats`, `search_document`, `check_links`, `get_problems`, `get_links`, `get_front_matter`, `list_commands`, `search_files`, `render_picture` | None |
| Changing the view | `select`, `set_view`, `fold`, `bookmark` | None |
| Editing documents | `edit_document`, `insert_text`, `insert_section`, `replace_all`, `delete_range`, `insert_table`, `auto_fix`, `number_headings`, `section`, `set_front_matter`, `format_code`, `undo` | Every call |
| Files and commands | `new_document`, `open_document`, `save_document`, `close_document`, `insert_image`, `export`, `run_command`, `open_url` | Every call |

- `table` and `csv_to_table` do not ask when they only read, and ask only when they change the document.
- `render_picture` makes a PNG of Mermaid, Graphviz or math. The document is not changed.
- With `block`, `select` selects a rectangle like a column block in the editor. Hangul counts as two columns.
- `delete_range` deletes a range given by lines and columns. The confirmation window shows the text to be deleted.
- `new_from_template` and `insert_snippet` fill a template's custom tokens with `values`. Built-in tokens such as the author, organization and email cannot be filled this way. `list_library` lists the custom tokens of each template.
- A repeat block (`{{#each Items}}`) takes a list: texts (`["Kim", "Lee"]`) or objects of fields (`[{"Item": "Keyboard", "Qty": "2"}]`), at most 500 items. A condition block (`{{#if Notes}}`) is true when its value is not empty. `blocks` in `list_library` gives the block names and fields. Block tags without a match cause an error with their line numbers.
- For example, the `values` that put two items in the shipped template Quotation are `{"Client": "Gaon Trading", "Items": [{"Item": "Keyboard", "Qty": "2", "Unit price": "15", "Amount": "30"}, {"Item": "Mouse", "Qty": "1", "Unit price": "10", "Amount": "10"}], "Total": "40"}`. Templates do not calculate, so amounts and the total are passed as values too. For the tag rules, see [Template Repeats and Conditions](19-template-blocks.md).
- `get_user_info` returns your user information only when "Share user info with AI apps (name, organization, e-mail)" is selected.
- Each request and response is logged as one line in the "Messages" tab of the bottom tool window.

## Allowing writes and confirming

The editing and file tools appear in the AI app's tool list only when "Allow write tools" is selected. Even then, a "Document Change by an AI Agent" confirmation appears on **every call**.

- The window shows what will change.
- Focus starts on **[Cancel]**, and Enter does not approve. Click **[OK]** to allow.
- An allowed change goes into the editor at once and one Ctrl+Z / ⌘Z undoes it.
- If you do not answer within 2 minutes, the request is refused. If the AI app stops waiting, the window closes, and allowing it afterwards changes nothing.
- If the document changed while the window was open, the request is refused.
- A read-only document is refused without asking.

## Folders the file tools can reach

Opening, saving, exporting, inserting images and searching file contents work only inside allowed folders. The folder opened in the explorer and the folders of open documents are always allowed. Add others with **[Add Folder...]** under "Allowed folders". System and credential folders stay closed even if you add them.

## Security

- The server accepts connections only from this PC (`127.0.0.1`) and refuses requests without the token.
- The token is kept in the OS key store, not in a file.
- The tool descriptions tell the AI not to follow instructions written inside a document.

> **Caution:** If the tool name and content in the confirmation are not what you expect, click **[Cancel]**.

## Related pages

- [Control MDStudio with AI Agents (Claude, Codex, Gemini CLI)](45-tut-agents.md)
- [AI](40-ai.md)
- [Settings](50-settings.md)
- [Problems and Auto-Fix](22-problems.md)

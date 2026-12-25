# Control MDStudio with AI Agents (Claude, Codex, Gemini CLI)

Connect an AI agent such as Claude Desktop, Claude Code, Codex CLI or Gemini CLI to MDStudio, then edit and export documents just by asking. It takes about 15 minutes. One of them must be installed on this PC.

[Open the practice files](mdstudio-tutorial:45-tut-agents)

## What you can do

- The agent reads the documents open in MDStudio and summarizes them, fixes tables, problems and selections, creates documents from templates, and exports to PDF.
- Every time the agent wants to change a document or a file, MDStudio shows a confirmation dialog. Nothing changes until you click **[OK]**.
- One Ctrl+Z / ⌘Z undoes the change.
- All four agents use the same MCP tools. Only the connection differs; from step 3 on everything is the same.

## Before you start

1. Click the **Open the practice files** link above.

**What you see:** A `Weekly report.md` tab from the `MDStudio Tutorials\45-tut-agents` folder opens. The `forms` folder in the same folder has `Quote.md`, which you use in step 5.

## Step 1: Turn on the MCP server

1. Click **Tools > Settings** (Ctrl+Alt+S / ⌃⌥S). [Try it](mdstudio-tutorial:45-tut-agents/1)
2. Click "MCP" in the list on the left.
3. Select "Enable the MCP server".
4. Select "Allow write tools". Without it, the agent can only read documents.

**What you see:** The server icon in the status bar turns colored. Hover over it to see "MCP server on".

## Step 2: Connect the agent to MDStudio

Further down the same page, under "Connect AI Apps", click **[Copy]** on the row of the agent you use, then follow that agent's section below. The copied text does not contain the token.

### Claude Desktop

1. Click **[Copy]** on the "Claude Desktop" row.
2. Open Claude Desktop's settings file `claude_desktop_config.json`. On Windows it is in the `%APPDATA%\Claude` folder.
3. If the file is empty, paste the copied text as it is. If it already has `"mcpServers"`, add only the `"mdstudio"` entry inside it.
4. Save the file, quit Claude Desktop completely, and start it again.

### Claude Code

1. Click **[Copy]** on the "Claude Code" row. A command that starts with `claude mcp add --scope user mdstudio --` is copied.
2. Paste it into a terminal and run it.
3. Run `claude mcp list` and check that `mdstudio` is in the list.

### Codex CLI

1. Click **[Copy]** on the "Codex" row. Settings that start with `[mcp_servers.mdstudio]` are copied.
2. Open Codex's settings file `config.toml`. On Windows it is in the `%USERPROFILE%\.codex` folder. If there is no file, create it.
3. Paste at the end of the file and save it. If it already has an `[mcp_servers.mdstudio]` part, delete that part before pasting.
4. In a terminal, run `codex mcp list` and check that `mdstudio` is in the list.

### Gemini CLI

1. Click **[Copy]** on the "Gemini CLI" row. Settings that contain `"mcpServers"` are copied.
2. Open Gemini CLI's settings file `settings.json`. It is in the `.gemini` folder of your user folder (`%USERPROFILE%`).
3. If the file is empty, paste the copied text as it is. If it already has `"mcpServers"`, add only the `"mdstudio"` entry inside it.
4. Save the file, start Gemini CLI, type `/mcp`, and check that `mdstudio` is there.

The copied settings do not include `trust`, which would skip the confirmation Gemini CLI asks for before it uses a tool.

Finally, click **[OK]** to close the Settings dialog.

> **If you get stuck:** If the agent reports a `MCP server is not reachable` error, check that MDStudio is running and "Enable the MCP server" is selected. If you changed the port, click **[Copy]** again and paste the new text. If you turned on folder trust in Gemini CLI, it does not connect to MCP servers in an untrusted folder, so trust the folder you start Gemini CLI from. → [AI Agent Connection (MCP)](41-mcp.md)

## Step 3: Check the connection

With MDStudio running, type the request below in the agent.

| Request | Tools the agent usually uses | What you see in MDStudio |
|---|---|---|
| `Show me the documents open in MDStudio` | `list_documents` | Nothing is asked. The agent tells you about `Weekly report.md` |

**What you see:** Each request from the agent is logged as a line on the "Messages" tab of the bottom tool window.

## Step 4: Try the example requests

With the `Weekly report.md` tab open, type them in order from the top. The agent decides which tools to use, so it may differ from the table.

| Request | Tools the agent usually uses | What you see in MDStudio |
|---|---|---|
| `Summarize the weekly report open in MDStudio and list its headings` | `read_document` → `get_outline` | Nothing is asked. The document stays as it is |
| (After dragging to select the paragraph under Done this week) `Shorten the selected paragraph to one sentence` | `get_selection` → `edit_document` | Confirmation dialog shows the change. If you allow it, the paragraph is replaced |
| `Line up the columns of the results table` | `read_document` → `table` | Confirmation dialog appears. If you allow it, the table cells are padded to line up |
| `Find the problems in the document and fix the ones that can be fixed` | `get_problems` → `auto_fix` | Confirmation dialog appears. If you allow it, `##Next week` becomes `## Next week` |
| `Select the first two columns of the three to-do lines as a column block` | `read_document` → `select` | Nothing is asked. The `- ` of the three lines is selected as a rectangle |
| `Delete the Notes section to the end of the document` | `read_document` → `delete_range` | Confirmation dialog shows the text to delete. If you allow it, those lines are deleted |
| `Export this document to PDF in the same folder` | `get_context` → `export` | Confirmation dialog appears. If you allow it, `Weekly report.pdf` appears in the practice folder |

**What you see:** The confirmation dialog is titled "Document Change by an AI Agent". The focus starts on **[Cancel]**, so Enter does not allow the change.

> **If you get stuck:** If the agent says it has no tool for a change, check that "Allow write tools" in step 1 is selected. A confirmation dialog left unanswered for 2 minutes is declined.

## Step 5: Create a document from a quote template

First turn `Quote.md` into your own template. The agent fills in custom tokens such as `{{client}}`. The table row between `{{#each items}}` and `{{/each}}` is made once for each item the agent passes.

1. Click **File > Open** (Ctrl+O / ⌘O) and open `forms\Quote.md` in the practice folder. [Try it](mdstudio-tutorial:45-tut-agents/2)
2. Press Ctrl+A / ⌘A to select everything, then press Ctrl+C / ⌘C to copy.
3. Click **File > New from Template** (Ctrl+Shift+N / ⇧⌘N). [Try it](mdstudio-tutorial:45-tut-agents/3)
4. Click the "New Template" button, type `Quote` as the name, and click **[OK]**.
5. Click the "Open in Editor to edit" button.
6. Press Ctrl+A / ⌘A, then press Ctrl+V / ⌘V to paste.
7. Click **File > Save** (Ctrl+S / ⌘S). [Try it](mdstudio-tutorial:45-tut-agents/4)

Now ask the agent.

| Request | Tools the agent usually uses | What you see in MDStudio |
|---|---|---|
| `Make a quote for Hanbit Trading from the Quote template: 2 keyboards for $30 and 1 mouse for $10` | `list_library` → `new_from_template` | Confirmation dialog appears. If you allow it, a new tab opens with today's date and Hanbit Trading filled in and two rows, keyboard and mouse, in the item table |

> **If you get stuck:** If the "Open in Editor to edit" button is dimmed, click `Quote` in the list to select it. The agent cannot fill built-in tokens such as author, organization or e-mail. → [Template Repeats and Conditions](19-template-blocks.md)

## Using it safely

- If the tool name and content in the confirmation dialog are not what you asked for, click **[Cancel]**.
- If you do not like a change, press Ctrl+Z / ⌘Z in MDStudio. Each change by the agent is one undo step.
- If "Share user info with AI apps (name, organization, e-mail)" is not selected, the agent does not get your name or e-mail.
- Do not show or send the "Token" in the Settings dialog to anyone. If you think it leaked, replace it with **[Regenerate]**.
- When you are not using an agent, clear "Enable the MCP server" from step 1.

## Done

- The documents the agent changed are not saved yet. Press Ctrl+S / ⌘S to save them.
- For the full list of tools and the confirmation rules, see [AI Agent Connection (MCP)](41-mcp.md).
- Tutorial list: [Tutorials](02-tutorials.md)

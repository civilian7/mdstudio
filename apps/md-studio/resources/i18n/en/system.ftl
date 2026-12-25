## Round 6 A: settings "Network" (proxy), diagnostics (minidumps, consent, log folder), zoom cap and memory,
## mini toolbar, editor split handles, MCP connection fields (token, Claude registration, app commands). Original LumiMD.Settings.Ui.

mdsys-page = System

mdsys-net-section = Proxy
mdsys-net-mode = Proxy
mdsys-net-system = Use System Settings (Recommended)
mdsys-net-direct = None
mdsys-net-manual = Manual
mdsys-net-address = Proxy Address
mdsys-net-address_invalid = Write the address as host:port (for example proxy.company.com:8080).
mdsys-net-bypass = Bypass For
mdsys-net-user = Proxy Account
mdsys-net-password = Proxy Password
mdsys-net-password_save = Save Password
mdsys-net-password_saved = Saved (type a new one to change)
mdsys-net-password_stored = The password was saved in the OS keyring.
mdsys-net-password_cleared = The saved password was removed.
mdsys-net-password_failed = Could not save the password: { $error }
mdsys-net-manual_hint = Separate bypass addresses with semicolons (;).

mdsys-crash-minidumps = Crash Evidence (Minidumps)
mdsys-crash-ask = Keep and Ask at Next Start
mdsys-crash-on = Keep
mdsys-crash-off = Don't Keep
mdsys-crash-keep = Minidumps to Keep
mdsys-crash-notify = Tell me about abnormal exits at the next start
mdsys-crash-hint = Saved on this PC only. May contain document content.
mdsys-crash-open_logs = Open Log Folder
mdsys-crash-open_folder = Open Crash Folder
mdsys-crash-notice_title = The last run ended abnormally
mdsys-crash-notice_message = { $reports } report(s) and { $dumps } minidump(s) were kept. Click to open the folder.
mdsys-crash-consent_title = Keep Minidumps
mdsys-crash-consent_message = The last run ended abnormally ({ $reports } report(s), { $dumps } minidump(s)). Keep minidumps from now on?
mdsys-crash-consent_hint = Minidumps stay on this computer and are never sent. They may contain memory (document text and so on).
mdsys-crash-consent_on = Keep
mdsys-crash-consent_off = Don't Keep and Delete

mdsys-zoom-max = Zoom Limit
mdsys-zoom-no_cap = Max
mdsys-zoom-remember = Remember Zoom

mdsys-editor-mini_toolbar = Show Mini Toolbar

mdsys-mcp-section = Connect
mdsys-mcp-token = Token
mdsys-mcp-token_show = Show
mdsys-mcp-token_hide = Hide
mdsys-mcp-token_new = Regenerate
mdsys-mcp-token_failed = Could not prepare the token: { $error }
mdsys-mcp-regen_title = Regenerate Token
mdsys-mcp-regen_confirm = AI apps connected with [Copy] (Claude Desktop, Claude Code, Codex, Gemini CLI) read the token from the key store and keep working. Only apps where you pasted the token itself must be reconnected with the new token.
mdsys-mcp-regen_ok = Regenerate
mdsys-mcp-regen_done = A new token was created.
mdsys-mcp-copied = Copied to the clipboard.
mdsys-mcp-claude_desktop = Register in Claude Desktop
mdsys-mcp-claude_desktop_confirm = First quit Claude Desktop completely (including the tray). An mdstudio entry is added to mcpServers in this file (other settings stay, the original is kept as .bak):
mdsys-mcp-claude_desktop_ok = Register
mdsys-mcp-claude_desktop_done = Registered in Claude Desktop: { $path }
mdsys-mcp-claude_desktop_failed = Could not register in Claude Desktop: { $error }
mdsys-mcp-no_bridge = MDStudio.MCP is not in the MDStudio folder: { $path }
mdsys-mcp-app_claude_code = Claude Code
mdsys-mcp-app_gemini = Gemini CLI
mdsys-mcp-app_codex = Codex
mdsys-mcp-apps = Connect AI Apps
mdsys-mcp-app_desktop = Claude Desktop
mdsys-mcp-copy = Copy
mdsys-mcp-register = Register
mdsys-mcp-cc_confirm = Registers the mdstudio server in Claude Code (claude mcp add --scope user). An existing entry is replaced.
mdsys-mcp-cc_missing = The claude command was not found. Run the copied command in a terminal.
mdsys-mcp-cc_done = Registered in Claude Code.
mdsys-mcp-cc_failed = Could not register in Claude Code: { $error }
mdsys-mcp-codex_confirm = An mdstudio entry is added to mcp_servers in this file (the original is kept as .bak). The token is not stored in the file or in an environment variable: MDStudio.MCP reads it from the OS key store. The user environment variable { $env } set by earlier versions is removed.
mdsys-mcp-codex_done = Registered in Codex: { $path }
mdsys-mcp-codex_failed = Could not register in Codex: { $error }
mdsys-mcp-app_vscode = VS Code (mcp.json opened by MCP: Open User Configuration)
mdsys-mcp-app_cursor = Cursor (.cursor/mcp.json in your user folder)
mdsys-whats_new-title = MDStudio was updated to { $version }
mdsys-whats_new-more = Click to see the full change history.
mdsys-whats_new-message_empty = Click to see the change history.

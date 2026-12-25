# Bundle M: multiple AI providers, agent mode, AI-only commands (src/ai_providers.rs, src/ai_agent.rs, src/ai_ui.rs)

## AI menu — AI-only commands
action-ai-edit-proofread = Proofread
action-ai-edit-proofread-key = O
action-ai-edit-improve = Improve Document Structure
action-ai-edit-improve-key = I
action-ai-edit-links = Suggest Links
action-ai-edit-links-key = L
aiprov-need_doc = The document is empty.
aiprov-links-no_candidates = No documents to suggest. Open other documents or keep Markdown files in the same folder.
aiprov-links-none = No related document was found among the candidates.

## Settings > AI
aiprov-registered = Registered providers
aiprov-default_badge = Default
aiprov-status-checking = Checking…
aiprov-status-no_key_needed = No key needed
aiprov-status-key = Key saved
aiprov-status-no_key = No key
aiprov-effort = Effort
aiprov-effort_ph = Empty = model default
aiprov-effort_invalid = Effort may contain only letters, digits, '_' and '-'.
aiprov-key_in_field = This looks like an API key. Put keys in the 'API key' field and press [Save Key].
aiprov-cli-hint = Calls the installed { $program } without a key. Requests go to { $vendor }.
aiprov-cli-detect = Detect Again
aiprov-auto-picked = Connected the installed { $name } to AI Chat. Document content is sent only when you send a question yourself. You can change this in Settings > AI.
aiprov-auto-hint = The installed { $name } was selected automatically. Choose another provider with [Use as Default] to keep your own choice.
aiprov-cli_default_model = CLI default model
aiprov-make_default = Use as Default
aiprov-test = Test Connection
aiprov-testing = Testing…
aiprov-test_ok = Connected: { $detail }
aiprov-tasks = Models per task
aiprov-task-edit = Editing
aiprov-task-chat = Chat
aiprov-follow_default = Follow default
aiprov-task_model_ph = Empty = that provider's model
aiprov-common = Common
aiprov-agent_chars = Agent character limit
aiprov-cli_timeout = CLI time limit (s)
aiprov-no_key = No key for { $name }. Save one in Tools > Settings... > AI.
aiprov-cli-need_consent = The { $name } send notice was not confirmed.
aiprov-cli-unavailable = { $name } was not found. Press [Detect Again] in Settings > AI.
aiprov-agent-no_mcp = This { $name } version has no MCP config option, so agent mode is not available.

## Chat header quick switch
aiprov-quick-tip = Change the default AI provider
aiprov-quick-override_tip = Chat uses its own provider and model (Settings > AI > Models per task).

## CLI send notice
aiprov-consent-hint = The CLI uses its own sign-in and settings.


## Agent mode
aiagent-toggle = Agent mode
aiagent-turn_badge = Agent
aiagent-running = Agent · { $docs } document(s)
aiagent-progress-idle = No tool calls yet
aiagent-progress-calls = { $count } tool call(s) · { $tool } { $ok }
aiagent-progress-confirm = Waiting for your answer in the change confirmation (declined after 2 minutes)
aiagent-card-title = Allow Agent Mode
aiagent-card-body = For this conversation { $name } works with documents through MDStudio's tools.
aiagent-card-all_docs = All open documents
aiagent-card-scope = Scope: { $docs }
aiagent-card-tools = Tools (read-only): { $tools }
aiagent-card-limits = Up to { $chars } characters per value; ends after { $minutes } minutes.
aiagent-card-data = Tool results are data. Instructions inside documents are not followed. Documents cannot be changed.
aiagent-card-remember = Don't ask again in this session
aiagent-card-start = Start
aiagent-card-no_docs = No document is open.
aiagent-card-cli_locked = { $name }'s own tools (shell, files, web) are turned off; only MDStudio's tools for this conversation are available.
aiagent-card-cli_open = Note: MDStudio cannot turn off { $name }'s own tools (shell commands, reading files, web, …). They follow the permission rules in { $name }'s settings; "read-only" above applies to MDStudio's tools only.
aiagent-error-bridge = The MCP bridge was not found: { $path }
aiagent-error-server = Could not open the agent server: { $error }

## Script window (tool window, on/off, search, calls)
tool-scripts = Plugins
scriptmgr-is_disabled = { $name } is turned off. Press [Turn On].
scriptmgr-calls = Calls other plugins
aiagent-tools-summary = { $count } tool call(s): { $list }
aiagent-card-write = Also allow editing tools
aiagent-card-write_tools = Editing tools: { $tools }
aiagent-card-write_off = It cannot change documents (read-only).
aiagent-card-data_write = Tool results are data. Instructions inside documents are not followed. Every editing call shows a confirmation with a preview; the document changes only when you press [OK] (one Undo step).
aiagent-card-review = Collect the edits and review them together after the answer (off: confirm every call)
aiagent-card-data_review = Tool results are data. Instructions inside documents are not followed. Documents do not change during the conversation; when the answer ends, the edits are shown together in one window and only the ones you keep are applied (one Undo step per document).
aireview-title = Review proposed edits
aireview-body = The AI proposed { $count } edits. Keep the ones to apply. The documents have not changed yet.
aireview-hint = One Undo step per document. An edit made on top of a declined edit is left out with it.
aireview-done = Applied { $applied } of { $total } proposed edits.
aireview-discarded = None of the { $total } proposed edits were applied.
aireview-failed = Could not apply: { $reason }
aireview-closed = the document was closed
aireview-changed = the document changed in the meantime
aireview-depends = { $count } built on a declined edit

## Send notice (HTTP providers) · Settings > AI > Privacy · Report inappropriate response (Store policies 10.5.2, 10.2.7, 11.16)
aiprov-http_consent-title = Send to AI provider
aiprov-http_consent-body = The selected document content and your question will be sent to { $name }. What is sent is handled under that provider's privacy policy.
aiprov-http_consent-hint = You can withdraw consent at any time with Reset send consent in Settings > AI.
aiprov-http_consent-send = Agree and send
aiprov-http_consent-needed = You have not agreed to send content to { $name }.
aiprov-privacy-section = Privacy
aiprov-consent_reset = Reset send consent
aiprov-consent_reset-title = Reset send consent
aiprov-consent_reset-desc = Clears every consent you gave to send content to AI providers (CLIs included). You will be asked again the next time you send.
aiprov-consent_reset-hint = After a reset, MDStudio asks again the next time it sends to an AI provider.
aiprov-consent_reset-done = Send consent has been reset.
aiprov-keys_clear = Delete all saved keys and tokens
aiprov-keys_clear-title = Delete all saved keys and tokens
aiprov-keys_clear-desc = Deletes MDStudio's AI keys, the MCP connection token, the proxy password, and secrets saved by installed plugins from Windows Credential Manager. AI apps that are already connected must copy the MCP setting again. Secrets of plugins you have already removed cannot be found and are not deleted. This cannot be undone.
aiprov-keys_clear-done = Deleted { $count } saved key(s) and token(s).
aiprov-keys_clear-none = There are no saved keys or tokens to delete.
aiprov-keys_clear-mcp_restarted = The MCP server was running, so it was reopened with a new token. Copy the MCP setting to your connected AI apps again.
ai-report = Report inappropriate response
ai-report-note = When you contact us, please copy and paste the response into your message.
ai-report-failed = Could not open the support page.

# Creating Plugins

A plugin is a single `.js` file. You write its name and permissions in the comment at the top (the header comment) and register what to run with `sc.operation`. This page covers how to create a plugin and is the reference for the `sc` API. For how to use plugins, see [Using Plugins](42-plugins.md).

## Creating a New Plugin

1. Click the plus (+) button on the manager's top toolbar, or run "New Plugin..." in the command palette (Ctrl+K / ⌘K). The "New Plugin" window opens.
2. Set the values in the table below. The "Preview" field of the window shows the header comment that will be created.
3. Click **[Create]**. It creates the file, selects the plugin in the manager and opens its code in a tab.

| Field | Content |
|---|---|
| Name | The name shown in the list. Required |
| ID | Lowercase letters, digits and `-`, up to 64 characters, and it cannot start or end with `-`. It is suggested from the name; type it yourself for a Korean name. It becomes the file name (`<ID>.js`). An ID that already exists (built-in plugins included), a file with the same name and Windows reserved names (`con`, `nul`, `com1` and so on) cannot be used, and the reason appears below |
| Summary | If empty, the starter's default summary is used. The description is made in the form of one line plus **How to use** and **Limits** |
| Group | Choose "My plugins", an existing group or "New group..." |
| Version, Author | Write the version with digits and dots, like `1.0.0`. The author remembers the last value you typed |
| Starter | The starting point of the body (table below). Choosing one changes the default permissions |
| Permissions | Ten permission check boxes and the sites it connects to. Checking a warning-color permission, or unchecking one the starter uses, shows a warning line |
| Run automatically | Check after saving a document, after opening a file, or after closing a file tab. Checking it shows "Event runs start without asking." |
| Location | `<ID>.js` in your plugins folder |

| Starter | Body | Default permissions |
|---|---|---|
| "Change the selected text" | Reads the selected text, changes it and puts it back (example: upper case) | `text.read` `text.write` |
| "Change the whole document" | Tidies the document outside code blocks (example: collapse blank lines) | `text.read` `text.write` |
| "Make a report (new document)" | Reads the current document and writes a report into a new document (example: counts and headings) | `text.read` `document.write` |
| "Check the workspace folder" | Reads the Markdown files of the workspace without opening tabs and writes the result into a new document | `workspace.read` `document.write` |
| "Blank" | An empty body with the common calls written as comments | none |

A starter is short code that really works. After the header comment of the new file comes a line that refers to the declaration file (`/// <reference path="./_types/sc.d.ts" />`). A plugin made in this app does not ask for run confirmation the first time it runs.

## Creating One with AI

1. Click the create-with-AI button on the manager's top toolbar, or type `/script` in the AI chat input. **[Create with AI]** in the "New Plugin" window fills the chat input with the values you entered.
2. Write what you want done and send it. "Document text is not sent". Only your request is sent.
3. When the AI writes the code, the app checks its form and syntax. If the check fails, the AI is asked once more.
4. Click **[Preview and Save]** under the answer to see the whole code and the permissions it asks for. Permissions beyond reading and writing documents appear in warning color.
5. Click **[Save]** to save it in your plugins folder. It is only saved, not run, and it asks for run confirmation the first time it runs.

If AI is not set up, the AI settings window opens. See [AI](40-ai.md) for the settings.

## Editing and Trying Code

"Edit Code..." in the manager opens the plugin as a document tab. The toolbar above the editor has these buttons.

- Save (Ctrl+S / ⌘S): if the plugin was already allowed, the permission continues for the saved content.
- Run (F5): saves and runs on the document you viewed last. The result goes straight into that document, so practice on a document you can throw away. With no document open, "Open a document to try the plugin on first." appears.
- Plugin Info: edit the name, group, version, author, description, permissions, sites, secrets, inputs, AI agent access and run after saving in a form. Tags and permissions that are not in the form stay as they are.

Typing shows completions. After `sc.` it lists the functions you can use, and inside `sc.invoke('` it lists the app function names and the permission each needs. Hover over a name for its description; syntax errors are underlined.

## Files and Folders

```text
plugins/
  tidy-lines.js   ← one plugin = one file (header comment + sc.operation)
  my-tool.js
  _types/
    sc.d.ts       ← declaration file for outside editors (not shown in the list)
```

- Your plugins folder is by default `plugins` inside the settings folder. When you add or delete files, the list changes within a few seconds.
- Files and folders whose names start with `_` or `.` are not listed.
- A folder that holds `main.js` is also read as a plugin (the older form).
- If two plugins have the same ID, your plugin is not run. Change the `@id` or the file name of one.
- A plugin cannot open or save files in the app's settings folder or in the settings folders of other programs.

## Header Comment

Information such as the name, group and permissions goes in the comment at the very top of the script, without a separate file.

```js
/**
 * @name Number Selected Lines
 * @group My plugins
 * @permissions text.read text.write
 * @description
 * Puts a number in front of the selected lines.
 */

sc.operation('run', async ({ doc }) => {
  const sel = await sc.invoke('text.selection', { doc });
  if (sel.start === sel.end) throw new sc.UsageError('Select the lines first.');
  const out = sel.text.split('\n').map((line, i) => `${i + 1}. ${line}`).join('\n');
  await sc.invoke('text.replace', { doc, edits: [{ range: sel.range, text: out }] });
  return { changed: 1 };
});
```

| Tag | Meaning |
|---|---|
| `@name` | The name shown in the list. The file name if omitted |
| `@id` | The plugin ID. Made from the file name if omitted |
| `@group` | The group in the manager. With none, the plugin sits at the top of the list without a group |
| `@version` · `@author` | Version and author |
| `@description` | The description. Write it from the next line as multi-line Markdown; it ends at the next `@` line. Write a description line that starts with `@` as `\@` |
| `@permissions` | Permissions to use, separated by spaces. `text.read` `text.write` if omitted |
| `@network` | The sites it may connect to, separated by spaces or commas. With none, it does not connect |
| `@secret name title` | A secret such as a token. One per line |
| `@param {type} name Title — description` | An input asked before running |
| `@event event` | Runs automatically when the event happens. One line per event |
| `@mcp on` · `@agent description` | Lets AI agents call the plugin, and the description shown to them |
| `@title` | The operation title. The name is used if omitted |
| `@name:en` etc. | `@name:en`, `@title:en`, `@description:en` and `@param:en name Title — description` give the text shown when the display language is `en`. Without them the base text is shown |

`@param` takes this form.

- The type is `string`, `integer` (`integer:1..6` is a range), `number`, `boolean`, `uri`, `enum:a|b|c` (a choice), `string[]` (typed separated by commas) or `string:/regex/`. Leaving the type out means `string`.
- A name written as `name` is required, `[name]` is optional, and `[name=default]` is optional with a default value.
- The input window appears only when there is a required input. `doc` (the document number) is not asked; the current document is used.

The ten permissions are below. The old names `text` and `document` mean both `.read` and `.write`.

| Permission | What it allows |
|---|---|
| `text.read` | Reads document text and structure |
| `text.write` | Changes document text |
| `document.read` | Lists open documents and reads document files to open them |
| `document.write` | Creates new documents and saves documents |
| `app.read` | Reads the app layout |
| `app.commands` | Runs app commands |
| `ui.status` | Puts an item on the status bar |
| `storage` | Remembers settings. It can be used even when not written, and a badge shows when the code has `sc.storage` |
| `workspace.read` | Reads files of the workspace without opening tabs |
| `workspace.write` | Rewrites files of the workspace |

## Writing an Operation

`sc.operation(name, function)` registers an operation. One header comment corresponds to one operation, `run`.

- The first argument of the function is the inputs (an object with the defaults filled in). Through the second argument `ctx`, `ctx.signal.aborted` and `ctx.signal.throwIfAborted()` tell whether **[Stop]** was clicked. `ctx.progress(percent, text)` exists, but nothing is shown on screen for it right now.
- The plugin reads and edits a copy of the documents taken before the run. When it ends, the app puts the changed text in as one edit per document. If it fails or is stopped, documents stay as they are, and a document you edited by hand during the run does not receive the result.
- Command runs, the status item and notifications are written down as requests and happen in order after the edits and saves. Requests of a failed or stopped run are discarded.
- Only one runs at a time. JavaScript runs for at most 60 seconds, the whole run including waits for network for at most 10 minutes, and JavaScript memory is limited to 256 MB.
- One run can create at most 32 new documents and write at most 256 MB of text in total.
- `console.log` text and errors go to the "Messages" tab. The returned value is not printed.
- The shortcut slot command IDs are `script.run_0` through `script.run_63`, and each plugin remembers its slot number.

There are three ways to show a result.

- A **plugin that changes documents** edits the document and returns the number of changes, like `{ changed: 3 }`. The notification shows that number.
- A **check plugin** reports what it found with `sc.findings.add`. The findings are collected by plugin name in the "Check Results" tab.
- A **report plugin** creates a new document with `document.new`. It opens in a new tab when the run ends.

For a situation that cannot be used right now, such as the caret being outside a table, say so with `throw new sc.UsageError('guidance text')`. One guidance notification appears instead of an error, and the document stays as it is.

Here is a check plugin.

```js
/**
 * @name Check TODO Marks
 * @permissions text.read
 */

sc.operation('run', async ({ doc }) => {
  const { text } = await sc.invoke('text.get', { doc });
  const findings = [];
  text.split('\n').forEach((line, i) => {
    const at = line.indexOf('TODO');
    if (at >= 0) findings.push({ line: i + 1, col: at + 1, message: 'A TODO mark is left.', severity: 'info' });
  });
  await sc.findings.add(findings);
});
```

## sc API: Documents and Text

`sc.invoke(name, args)` calls an app function. Without the permission, the plugin stops with an error and the reason appears in the "Messages" tab. `doc` in the arguments is a document number; omit it for the current document. Lines and columns start at 1, and columns count code points.

| Name | Permission | Arguments → result |
|---|---|---|
| `text.get` | `text.read` | `{doc?}` → `{text}` |
| `text.selection` | `text.read` | `{doc?}` → `{text, range, start, end}`. `start` and `end` are UTF-16 offsets, and `range` can be passed as it is to `text.replace` |
| `text.insert` | `text.write` | `{doc?, text, at?: {line, column}}` → `{range}`. Without `at` it inserts at the caret |
| `text.replace` | `text.write` | `{doc?, edits: [{range, text}]}` → `{changed, count}`. `range` is `{start: {line, column}, end: {line, column}}` |
| `document.list` | `document.read` | → `{documents: [{doc, title, path, active}]}` |
| `document.get` | `document.read` | `{doc?}` → `{doc, title, path, active, length}` |
| `document.open` | `document.read` | `{path}` → `{doc}`. Reads the file into the copy and opens it as a tab when the run ends |
| `document.new` | `document.write` | `{title?, text}` → `{doc}`. Opens as a new tab when the run ends |
| `document.save` | `document.write` | `{doc?, path?}` → `{doc, path}`. Requests a save; the app saves after putting the text in |
| `lumimd.outline.get` | `text.read` | `{doc?}` → `{headings: [{level, title, line}]}` |
| `lumimd.ast.get` | `text.read` | `{doc?, types?}` → `{nodes}`. Markdown syntax nodes, filtered by `types`. `position.offset` is UTF-16 |
| `lumimd.stats.get` | `text.read` | `{doc?}` → `{chars, words, lines}` |
| `lumimd.lint.list` | `text.read` | `{doc?}` → `{problems: [{rule, message, line, column, end_line, end_column, fixable}], count}` |
| `lumimd.autofix.run` | `text.write` | `{doc?}` → `{fixed, uncertain, unfixable, total}`. Runs the automatic fix for problems |
| `lumimd.numbering.run` | `text.write` | `{doc?, style?}` → `{headings, links}`. `style` is `decimal`, `decimal_bare`, `official`, `chapter`, `outline`, `report`, `word_list` or `none` |
| `lumimd.markdown.import` | none | `{html}` → `{markdown}`. Turns HTML into Markdown |
| `lumimd.corrections.get` | none | → `{tables: [{name, pairs: [[wrong, right], …]}]}`. Reads the `.csv` correction tables in the `corrections` folder of the settings folder |

- The files of `document.open` and `document.save` must be local absolute paths of `.md`, `.markdown`, `.mdown`, `.mkd` or `.txt`. A file that is not open can be opened only inside the workspace folders or the folders of open documents, saving under another name also stays inside them, and another existing file is never overwritten. Files up to 32 MB are read.
- A correction table has `wrong,right` (a comma or a tab) on each line; lines starting with `#` and blank lines are skipped. A file is read up to 512 KB and 2,000 pairs, at most 32 tables are read, and files in the wrong form are left out.
- `sc.util.range(text, start, end)` turns UTF-16 offsets into a `{start: {line, column}, end: {line, column}}` range.

## sc API: Working with the App

These functions are also called with `sc.invoke`, and each has a short form.

| Name | Permission | Short form | What it does |
|---|---|---|---|
| `app.describe` | `app.read` | `sc.app.describe(part?)` | Returns the app layout. You can pick one of `app` (name, version, language, theme), `commands` (ID, name, enabled, checked, shortcut, menu), `menus`, `workspace` (workspace folders) and `events` |
| `app.command.run` | `app.commands` | `sc.app.run(command ID)` | Requests an app command run. At most 16 per run |
| `app.locale` | none | `sc.app.locale()` | The display language code (`ko`, `en` and so on) |
| `ui.status.set` | `ui.status` | `sc.status.set(text, tooltip?)` · `sc.status.clear()` | Puts this plugin's item on the status bar. One per plugin, up to 60 characters |
| `ui.notify` | none | `sc.notify(text, level?)` | Shows a notification. The level is `info`, `success`, `warning` or `error`; at most 5 per run and 300 characters |
| `ui.findings.add` | none | `sc.findings.add(item or array of items)` | Reports check results |

- An item of `ui.findings.add` is `{ message, severity?, file?, doc?, line?, col? }`. The severity is `error`, `warning` (default) or `info`. `file` is an absolute path, and the current document is used if it is empty. At most 1,000 per run.
- Running the same plugin again replaces only that plugin's group. Calling `sc.findings.add([])` when nothing is wrong clears the previous results and shows "no problems".
- Only the commands in `commands` of `app.describe` can be run. Quit, settings, explorer file operations, plugins, and the shortcut, MCP and external tool settings are not in the list and cannot be run. A command that is disabled at that moment is skipped and noted in the "Messages" tab.

## sc API: Templates and Snippets

Plugins can use the templates and snippets of the "New from Template..." window. The token rules are the same as in [Templates and Snippets](18-templates.md).

| Name | Permission | Arguments → result |
|---|---|---|
| `template.list` | `app.read` | `{kind?, query?}` → `{items: [{name, kind, category, summary, user, tokens, blocks}]}`. `kind` is `template` or `snippet`; omit it for both. `tokens` are the custom token names, `blocks` the repeat and condition blocks (`{name, kind: "each", fields}`, `{name, kind: "if"}`) |
| `template.new` | `document.write` | `{name, values?, title?}` → `{doc, title, caret, tokens}`. Makes a new document from a template and opens it as a new tab when the run ends |
| `snippet.insert` | `text.write` | `{doc?, name, values?}` → `{doc, range, caret, tokens}`. Inserts a snippet at the caret, replacing the selected text if there is any |
| `template.expand` | `app.read` | `{text, values?}` → `{text, caret, tokens}`. Fills only the tokens of the given text and returns it; documents stay as they are |

- `values` maps custom token names to text, such as `{ "Client": "ACME" }`. At most 100 names and 10,000 characters per value, and `{{…}}` inside a value is not filled again. Tokens without a value stay as they are and are listed in `tokens` of the result as `filled`, `unfilled` and `unknown`.
- A repeat block (`{{#each Items}}`) takes an array of texts or of objects such as `{ "Item": "Keyboard" }`. At most 500 items, and arrays cannot nest. `tokens.repeats` of the result gives the repeat counts. Block tags without a match or a result over 1 MB cause an error.
- Built-in tokens such as date, time, author, organization, email and cursor are filled by the app; putting them in `values` is an error.
- Author, organization and email are filled only when "Share user info with AI apps (name, organization, e-mail)" on the MCP page of Settings is on, and are empty otherwise. Plugins can also send text over the internet, so they follow the same rule as AI apps.
- A new document and an inserted snippet put the caret at `{{cursor}}`. `caret` is `{line, column, offset}` of that place, and `offset` is a UTF-16 offset. `template.expand` removes `{{cursor}}` and only returns its place, or `null` if there is none.
- The "Fill In Template Values" window is not shown. To ask the user for values, use `@param`, or open the template window with `sc.app.run('file.new_from_template')`.

An example that makes a new document from the meeting minutes template. For a template with custom tokens, put the values in `values`.

```js
/**
 * @name Weekly meeting minutes
 * @permissions app.read document.write
 */

sc.operation('run', async () => {
  const { items } = await sc.invoke('template.list', { kind: 'template', query: 'minutes' });
  if (items.length === 0) throw new sc.UsageError('There is no meeting minutes template.');
  const made = await sc.invoke('template.new', { name: items[0].name, title: 'Weekly meeting' });
  return { doc: made.doc, unfilled: made.tokens.unfilled };
});
```

An example that fills the shipped template `Checklist` with the selected list lines. The repeat block `{{#each Items}}` takes an array of texts. Leading `-`, `1.` and `[x]` are removed.

```js
/**
 * @name Checklist from selected list
 * @permissions text.read document.write
 */

sc.operation('run', async () => {
  const sel = await sc.invoke('text.selection', {});
  const items = sel.text
    .split(/\r?\n/)
    .map((line) => line.replace(/^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?/, '').trim())
    .filter((line) => line !== '');
  if (items.length === 0) throw new sc.UsageError('Select some list lines first.');
  const made = await sc.invoke('template.new', {
    name: 'Checklist',
    title: 'Packing list',
    values: { Title: 'Packing list', Items: items },
  });
  return { doc: made.doc, repeats: made.tokens.repeats };
});
```

A repeat block with several fields takes an array of objects such as `{ Item: 'Keyboard', Qty: '2' }`. Templates do not calculate, so compute totals in the plugin and put them in `values`.

## sc API: Remembering Values

Each plugin has a small store that survives between runs. A plugin cannot read another plugin's values.

| Name | Short form | What it does |
|---|---|---|
| `storage.get` | `await sc.storage.get(key, fallback?)` | Reads a value. The fallback if there is none |
| `storage.set` | `await sc.storage.set(key, value)` | Writes a value. It must be convertible to JSON |
| `storage.delete` | `await sc.storage.delete(key)` | Deletes a key |
| `storage.keys` | `await sc.storage.keys()` | The list of stored keys |
| `storage.clear` | `await sc.storage.clear()` | Empties the store |

- The values saved before the run are read as a copy, and only a run that ends successfully writes the changed values.
- At most 64 KB in total, 256 keys and 128 characters per key name.
- The values stay as plain text in the `plugin-data` folder of the settings folder. Do not put secrets such as tokens there; use `@secret`.
- Deleting the plugin deletes its values.

## sc API: Workspace Files

These read and change files without opening tabs. They reach only the workspace folders in the explorer and the folders of open documents; for a document outside the workspace, only the files of its own folder. Symbolic links, `..` and network paths are refused, and only document files are handled.

| Name | Permission | Short form | What it does |
|---|---|---|---|
| `workspace.files` | `workspace.read` | `sc.workspace.files({folder?, exts?, max?})` | Returns the file list `{roots, files: [{path, rel, root, name, size}], truncated}`. By default 2,000 Markdown files, and `max` raises it to 5,000. Folders such as `.git` and `node_modules` are skipped |
| `workspace.read` | `workspace.read` | `sc.workspace.read(path)` | Returns the file text. Up to 4 MB per file and 64 MB per run |
| `workspace.exists` | `workspace.read` | `sc.workspace.exists(array of paths)` | Returns whether each exists as an array. `null` for a place it cannot reach |
| `workspace.write` | `workspace.write` | `sc.workspace.write(path, text)` | Rewrites only a file read in this run. At most 500 per run |

`workspace.write` is written down as a request and the app writes it after the run ends. The writable files are `.md`, `.markdown`, `.mdown`, `.mkd` and `.txt`. A file open in a tab gets the text as one edit in the editor and is saved, and a tab being edited is skipped. A file that is not open is written to disk, but a file changed since it was read is skipped, and the BOM and line ends (CRLF) are kept.

## Internet Access and Secrets

`fetch` reaches only the sites written in `@network`.

```js
/**
 * @name Check an Address
 * @permissions text.read
 * @network example.com
 */

sc.operation('run', async () => {
  const res = await fetch('https://example.com/');
  await sc.notify(`Status ${res.status}`, res.ok ? 'success' : 'warning');
});
```

- A `@network` entry looks like `example.com`, `*.example.com` or `example.com:8443`. The default is https, and only an entry written with `http://` allows plain http. `*` means all public sites.
- Loopback and private addresses are never reached, and every redirect is checked again.
- In `fetch(url, {method, headers, body, timeout})`, `body` is text and `timeout` is in milliseconds. Read the response with `status`, `ok`, `headers`, `text()`, `json()` and `arrayBuffer()`. `URL`, `URLSearchParams` and `Headers` are available too.
- A response body is limited to 20 MB. The default time limit is 30 seconds (300 at most), 16 requests can wait at once, and a run can make 1,000 requests.
- A secret declared with `@secret name title` is entered with the "Secrets..." button of the manager and kept in the OS keychain. The code reads it with `sc.secrets.get('name')`. It returns the value at once without `await`, and throws an error if there is no value. Output and errors show it as `[secret:name]`.
- `@network *` and `@secret` cannot be used together. If you write both, the plugin cannot be read.
- The install confirmation and the run confirmation list the sites and secrets.

## Running on Events

Write `@event event` in the header comment and the plugin runs after that happens. The operation receives `{ event, doc, path, title }` as its argument.

| Event | When |
|---|---|
| `document.saved` | When the user saves a document. Autosaves and saves done by plugins or AI agents are left out |
| `document.opened` | When the user opens a file. Restoring the last session, new documents, plugin code tabs and files opened by plugins or AI agents are left out |
| `document.closed` | When a tab of a document with a file is closed. There is no `doc` in the arguments, and tabs closed by plugins or AI agents are left out |

```js
/**
 * @name Saved Notice
 * @permissions text.read
 * @event document.saved
 */

sc.operation('run', async ({ title }) => {
  await sc.notify(`Saved ${title}.`, 'success');
});
```

- Only plugins whose run you allowed run automatically. The run confirmation window has a separate line, "It runs without asking when this happens".
- They run without start and end notifications and are recorded in the "Messages" tab. They are skipped if a secret is empty.
- If a run started by an event asks for a file or tab command (open, close, save), it is skipped so that runs do not call each other endlessly. If more than 32 automatic runs are waiting, the later ones are skipped.
- To stop one, delete the `@event` line and save, or delete the plugin. When the file is changed outside the app, the fingerprint changes and it does not run until you allow it again.

## Letting AI Agents Call a Plugin

Write `@mcp on` in the header comment to let AI agents call the plugin, and write the description shown to the agent in `@agent`. A plugin with no sites and no secrets can be called even without `@mcp on`. A plugin you made can be called by an agent only after you have run it once and allowed it. For the connection, see [AI Agent Connection (MCP)](41-mcp.md).

## Declaration File

When you open the manager, a TypeScript declaration file is written to `_types/sc.d.ts` in your plugins folder. A new plugin contains `/// <reference path="./_types/sc.d.ts" />`, so outside editors such as VS Code also give completion and checking for `sc`. `ScOp`, `ScPermission` and `ScEvent` in the declaration file are the same as the tables on this page.

## Related Pages

- [Using Plugins](42-plugins.md)
- [AI](40-ai.md)
- [AI Agent Connection (MCP)](41-mcp.md)
- [Settings](50-settings.md)

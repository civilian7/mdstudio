# Using Plugins

A **plugin** is a small extension written in JavaScript that reads and edits documents. It turns the same chore into one run. A plugin without internet access permission never sends a document out of your computer.

The app comes with 33 built-in plugins. You can also write your own ([Creating Plugins](43-plugin-dev.md)) or install a `.lumiplugin` file someone sent you.

## Opening the Plugin Manager

Click the **Plugins** button on the activity bar, or run "Plugins" in the command palette (Ctrl+K / ⌘K). The manager opens in the right tool window.

- **Top toolbar**: a search box and icon buttons (new plugin, create with AI, install, sample documents, open my plugins folder).
- **List**: plugins are grouped. At first, groups holding only built-in plugins are folded. Right-click a row or a group for rename, move to group, collapse all and expand all.
- **Middle toolbar**: **[Run]** for the selected plugin and the icon buttons "Edit Code...", "Duplicate", "Export...", "Open Folder" and "Delete".
- **Bottom**: the description, what it can do, where it connects, how to run it and the last run.

## Running a Plugin

1. Select a plugin in the list.
2. Click **[Run]**. It runs on the current document.

- Typing `Plugin:` in the command palette (Ctrl+K / ⌘K) also lists and runs them.
- Assign shortcuts on the shortcuts page of the settings, to "Plugin Slot 1" through "Plugin Slot 64". A slot number follows its plugin when you add or delete plugins. See [Changing Shortcuts](51-keymap.md).
- A plugin with a required input (for example Web Clip) shows an input window before it runs. Optional inputs are not asked; the plugin runs with their defaults.
- Only one plugin runs at a time. Click **[Stop]** to stop a running plugin.

## Checking the Result

| Result | Where it appears |
|---|---|
| The document was changed | It goes into the document at once. The notification shows the plugin name and a summary, and an **[Undo]** button stays for 12 seconds. With nothing to change, "nothing to change" is shown |
| Problems were found | They are collected by plugin name in the "Check Results" tab of the bottom tool window. With none, "no problems" is shown |
| A report or new document | It opens in a new tab (an unsaved document) |

- Each changed document is one edit, so one Ctrl+Z / ⌘Z also undoes it. **[Undo]** leaves alone documents you edited afterwards and anything the plugin wrote straight to a file.
- A situation that cannot be used right now, such as the caret being outside a table, appears as a guidance notification instead of an error, and the document stays as it is.
- The "Messages" tab collects the run record, `console.log` text and errors.

## Permissions and Run Confirmation

What a plugin can do is shown as badges under its details. The badges in warning color are "Open document files", "Create and save documents", "Run app commands", "Change workspace files", "Internet access", "Uses secrets", "Calls other plugins" and "Runs automatically (save, open, close)". The others, "Read documents", "Edit documents", "Read app layout", "Status bar", "Remembers settings" and "Read workspace files", are in the normal color.

Plugins you wrote or changed, and plugins you installed, show the "Run Plugin?" window the first time they run.

1. It lists the folder, permissions, network, secrets and the fingerprint (the first 16 characters of a SHA-256 value made from the file contents). The initial focus is on **[Cancel]**.
2. Click **[OK]** to allow that fingerprint and run.
3. When the file changes, the fingerprint changes and it asks again ("changed since you allowed it").

Built-in plugins and plugins made with the **New Plugin** window do not ask. Saving an already allowed plugin in the app's code tab keeps the permission.

## Installing and Exporting

A received `.lumiplugin` file always shows an install confirmation first, whichever way you open it.

1. Open the file with the "Install plugin (.lumiplugin)..." button on the top toolbar, "Install Plugin..." in the command palette, or by dropping it on the app window or the manager. Double-clicking an associated file in Windows Explorer works too.
2. Read the name, version, author, what it can do and where it connects. "See details" shows the first 80 lines of the code.
3. Click **[Install]**. If the same ID exists, the versions are compared and the button becomes **[Overwrite]**.

A plugin that runs automatically, runs app commands, changes files, creates or saves documents, connects to all sites or uses secrets has **[Cancel]** as the default button.

> **Caution:** Installing does not trust a plugin. An installed plugin also asks for run confirmation the first time it runs. The fingerprint of a package only checks that the file is not damaged; it is not the author's signature.

To export, select a plugin, click "Export..." and choose where to save. The default name is `<ID>-<version>.lumiplugin`. Secrets and remembered values are not packed.

## Managing Plugins

- "Edit Code..." opens a code tab. For a built-in plugin it makes a copy in your plugins folder and edits the copy. Only the copy shows in the list, and your changes survive app updates.
- "Delete" asks first. A built-in plugin is only hidden from the list; bring it back with "Show Hidden Built-in Plugins" in the list's right-click menu. Deleting a changed copy sends only the copy to the trash and the original shows again. Your own plugin goes to the trash, and its secrets and remembered values are deleted.
- There is no on/off switch. A `.js` file in your plugins folder appears in the list. By default this folder is `plugins` inside the settings folder ([Settings](50-settings.md)).

## Built-in plugins

These 33 plugins are installed with the app. Each is a single file and none runs on events. Usage and limits are in the description below the manager.

| Group | Name | File | What it does |
|---|---|---|---|
| Tidy and Format | Sort Lines and Remove Duplicates | `sort-lines.js` | Sorts selected lines, removes duplicates |
| Tidy and Format | Tidy Whitespace | `tidy-whitespace.js` | Tidies trailing spaces and repeated blank lines |
| Tidy and Format | Renumber Lists | `renumber-lists.js` | Renumbers numbered lists |
| Tidy and Format | Shift Heading Level | `heading-shift.js` | Raises or lowers heading levels |
| Tidy and Format | Table Align | `table-align.js` | Lines up the column bars of a table |
| Tidy and Format | Hangul-Latin Spacing | `cjk-spacing.js` | Adds a space between Hangul and Latin words |
| Tidy and Format | Punctuation and Full-width Tidy | `punctuation-tidy.js` | Converts full-width characters, unifies quotes |
| Structure | Insert / Update TOC | `insert-toc.js` | Inserts or refreshes a linked table of contents |
| Structure | Footnote Tidy | `footnote-tidy.js` | Renumbers footnotes |
| Structure | Link Style | `link-style.js` | Switches the link notation style |
| Convert | Add Table Total | `table-sum.js` | Adds a total row for numeric columns |
| Convert | Table to CSV/TSV | `table-csv.js` | Opens the table as CSV or TSV in a new document |
| Convert | CSV/TSV to Table | `csv-table.js` | Turns CSV or TSV text into a table |
| Convert | List / Table | `list-table.js` | Converts a `- key: value` list and a table both ways |
| Convert | Strip HTML | `strip-html.js` | Removes HTML tags from pasted text |
| Convert | Markdown to Plain Text | `md-to-text.js` | Makes a new document without Markdown marks |
| Check | Check External Links | `link-check.js` | Lists links that do not open (internet access) |
| Check | Check Images | `image-check.js` | Lists broken and unused images |
| Check | Check Links in Document | `doc-links-check.js` | Lists links to missing headings or files |
| Check | Check Document Structure | `structure-check.js` | Lists duplicate headings, skipped levels and empty links |
| Check | Frequent Typos | `ko-typos.js` | Lists frequently misspelled Korean expressions |
| Create | Daily Note | `daily-note.js` | Creates a daily note in a new document |
| Create | Meeting Note | `meeting-note.js` | Creates meeting notes in a new document |
| Create | Weekly Report | `weekly-report.js` | Gathers daily notes into a weekly report |
| Create | README Skeleton | `readme-skeleton.js` | Creates a README in a new document |
| Create | Blog Front Matter | `blog-front-matter.js` | Creates or fills in the front matter of a blog post |
| Create | Web Clip | `web-clip.js` | Inserts a web page as Markdown (internet access) |
| Statistics | Document Statistics | `doc-stats.js` | Reports characters and words of a document |
| Statistics | Folder Statistics | `folder-stats.js` | Reports statistics per file in a folder |
| Statistics | Collect Tasks | `task-collector.js` | Collects unfinished tasks into a new document |
| Batch | Batch Front Matter Edit | `front-matter-batch.js` | Edits one front matter key in every file of a folder (a report by default) |
| Batch | Check File Name Rules | `filename-check.js` | Checks the file names in a folder |
| Examples | Word Goal | `word-goal.js` | Shows the character count against a goal in the status bar |

### Trying the plugins on sample documents

1. Click the "Sample documents (for trying plugins)" button on the top toolbar.
2. The samples are copied into the `plugin-samples` folder inside the settings folder, the folder is added to the explorer and `README.md` opens.
3. The table in the README tells which document to open for each plugin and what to expect. Run them.

The documents are messy on purpose, so edit them freely. If you copied the samples before, the app asks. **[Yes]** copies them again from scratch and **[No]** opens what is there as it is.

## Common Questions

**A plugin does not show in the list.** Check that the search box is empty and click a group name to unfold it. Bring back a hidden built-in plugin with the list's right-click menu.

**I installed it, but it asks again when I run it.** That is normal. Installing does not allow running, so you read the permissions and the fingerprint and allow it.

## Related Pages

- [Creating Plugins](43-plugin-dev.md)
- [Changing Shortcuts](51-keymap.md)
- [AI](40-ai.md)
- [Settings](50-settings.md)

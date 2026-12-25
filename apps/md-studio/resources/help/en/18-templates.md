# Templates and Snippets

A **template** is the starting point of a new document. A **snippet** is a block, such as a table or diagram skeleton, inserted at the caret. This page covers how to use them, how to manage your own templates, and the token list.

## Create a Document from a Template

1. Click **File > New from Template**(Ctrl+Shift+N / ⇧⌘N).
2. Select a template in the list. Only items whose name, description, keywords or group contain all the words typed in the "Find a template" box stay in the list.
3. Check the content in the preview on the right (first 200 lines).
4. Click **[Create]**. Double-clicking an item also works.

The window closes and a new document tab opens. The tokens are replaced with their values, and the caret goes to `{{cursor}}`. If the template has [custom tokens](#custom-tokens), a window asking for their values opens first.

![The New from Template window with the template list and preview](img/18-templates-window.png)

## Insert a Snippet

1. In the editor, put the caret where you want the snippet.
2. Click **Format > Snippet**(Ctrl+Shift+A / ⇧⌘A).
3. Select a snippet in the list and click **[Insert]**.

The snippet goes in at the caret. If it has no `{{cursor}}`, the caret goes to the end of the inserted text. If text is selected, the selected text is replaced.

> **Note:** You cannot insert a snippet into a read-only document.

In the editor, type the word that calls a snippet and press Ctrl+Space / ⌃Space. Snippets appear in the list. The calling word is the first English word in the snippet's keywords, or the snippet's name if there is none. To hide snippets from this list, turn off "Snippets (by name, Ctrl+Space)" in the Autocomplete section of Settings.

## Make Your Own Template

Your templates and snippets are `.md` files in the `templates` and `snippets` folders of the settings folder. Bundled templates cannot be edited, so duplicate one and edit the copy.

1. Click **File > New from Template**, and choose "Templates" or "Snippets" with the chips at the top.
2. Click "New Template" on the toolbar and type a name. Click "New Group" if you need a folder.
3. The new file contains one line, `# {{cursor}}`, and stays selected.
4. Click "Open in Editor to edit" on the toolbar, and write in the tab.

A name cannot be empty, contain `/ \ : * ? " < > |`, or end with a period. If a file with the same name exists, nothing is created. Only the first folder level below the root is used as a category.

### Header Block

An optional `<!-- lumi: … -->` block at the top of a file sets the name, search keywords and order. It is removed when the template is used.

| Key | Meaning |
|---|---|
| `name` | Name in the list. If absent, the file name |
| `summary` | Description. Searched by the find box |
| `keywords` | Search keywords. Also chooses the word that calls a snippet |
| `saveAs` | File name suggested when you save the document |
| `order` | List order. Smaller numbers come first; no value means last |

## Manage Your Templates

Selecting an item enables only the commands that apply to it. Right-clicking an item shows the same commands.

- **Open in Editor to edit**: yours only.
- **Duplicate to Mine**: bundled templates only. If a file with the same name exists, nothing is copied.
- **Rename** (F2): yours only.
- **Delete** (Delete): for yours, click **[Delete]** in the confirmation window. This cannot be undone, and deleting a group also deletes the templates in it.
- **Delete** on a bundled template: the file stays and the template is hidden. Hidden items appear dimmed as "hidden", and **Show Again** brings them back. Bundled groups cannot be hidden.
- "Open My Templates Folder" on the toolbar opens your folder in File Explorer. The folder is created the first time you open it.

## Tokens

When a template or snippet is inserted, these tokens are replaced. The Korean and English names give the same values.

| Token | Value |
|---|---|
| `{{date}}` `{{날짜}}` | Today's date (2026-11-16 format) |
| `{{time}}` `{{시각}}` | Current time (09:05 format) |
| `{{weekday}}` `{{요일}}` | Day of the week (English UI: Tue format) |
| `{{year}}` `{{년}}` | Four-digit year |
| `{{author}}` `{{작성자}}` | "Name" in settings. If empty, the OS account name |
| `{{org}}` `{{소속}}` | "Organization" in settings |
| `{{email}}` `{{이메일}}` | "Email" in settings |
| `{{cursor}}` `{{커서}}` | Where the caret goes after insertion |

- A token can appear more than once. If there are several `{{cursor}}` tokens, the caret goes to the first.
- Set your name, organization and email in **Tools > Settings**, under "User Information" on the "General" page.
- If you turn off "Share user info with AI apps (name, organization, e-mail)" on the MCP page of Settings, the author, organization and email tokens in templates that AI apps or plugins insert are left empty.

## Custom Tokens

Any other name, such as `{{Client}}` or `{{Project name}}`, is a custom token. When you use the template or snippet, the "Fill In Template Values" window opens.

1. Type a value in the box for each token. A token used several times is asked once.
2. Click **[OK]**. Click **[Cancel]** to insert nothing.

A token left empty stays as `{{Client}}` in the text, so you can fill it in later. Without custom tokens, the template is used at once.

- A name starts with a letter and may contain letters, digits, `_`, `-` and spaces, up to 40 characters. With spaces at either end (`{{ name }}`) or symbols such as a period or `#`, it is not a token.
- The names in the table above cannot be custom tokens. English names are not case-sensitive (`{{Author}}`).
- `{{…}}` inside code blocks and inline code is not a token.
- A snippet inserted with autocomplete (Ctrl+Space / ⌃Space) does not ask and leaves its custom tokens as they are.
- AI apps pass values with `values` in the MCP tools. They cannot pass the author, organization or email. See [AI Agent Connection (MCP)](41-mcp.md).

## Use Repeats and Conditions

With tags such as `{{#each Items}}` and `{{#if Notes}}` you can make a table row for each item or insert a section only when it has a value. In the "Fill In Template Values" window, a repeat block has a multi-line box that takes one item per line. For example templates, how to enter values and the tag table, see [Template Repeats and Conditions](19-template-blocks.md).

## Related Pages

- [Open and Save Documents](10-documents.md)
- [Template Repeats and Conditions](19-template-blocks.md)
- [Insert](16-insert.md)
- [Settings](50-settings.md)
- [AI Agent Connection (MCP)](41-mcp.md)

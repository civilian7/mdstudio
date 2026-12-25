# Problems and Auto-Fix

MDStudio finds Markdown syntax and formatting problems while you write and shows them in a list. Problems that can be fixed mechanically are fixed in one step.

## Opening the Problems window

1. Choose **View > Tool Windows > Problems**(Ctrl+Alt+P / ⌥⌘P).
2. The bottom tool window lists the problems of the current document. The number next to the tab name is the problem count.

- In the editor, problem spots get wavy underlines. After you edit, the document is checked again a moment later.

## Reading the list and jumping

The columns are Severity, Message, Fix, Rule and Position. Severity is Error, Warning or Info. A wrench icon in the Fix column marks a problem that can be fixed.

- Click a row to move the editor caret to that spot. The focus stays in the list.
- Double-click a row or press Enter to go to the editor and open that problem's detail card.
- Click the Error, Warning or Info icon in the toolbar to hide or show that severity.
- Type words into the search box ("Find Problems") to keep only the problems whose message, rule or line number contains all of them.
- Right-click a row for Go To, Preview, Fix This Problem, Quick Fix and Copy Message.

To jump to the next or previous problem in the document, press Ctrl+F8 / ⌘F8 or Ctrl+Shift+F8 / ⇧⌘F8. They are not in the menus, so you can also find "Next Problem" and "Previous Problem" in the command palette (Ctrl+K / ⌘K).

> **Note:** If a document has more than 5,000 problems, only the 5,000 most severe are shown. Fix some and the rest appear.

![The Problems window listing a warning, an error and an info item](img/22-problems-window.png)

## Fixing problems

- One problem: click the wrench icon in the list, or select a row and click **[Fix Selected]**. "Fix This Problem" in the menu you get by right-clicking an underlined line or a line number in the editor does the same. Only that problem is fixed, and one undo (Ctrl+Z / ⌘Z) reverts it.
- The whole document: choose **Tools > Auto-Fix Problems**(F7) or click **[Auto Fix]** in the Problems window. A notice reports how many were fixed, how many were left alone, and how many need a manual fix. If there is nothing to fix, you see "Nothing to fix".
- Broken links: select the row and click **[Fix Selected]** to open the quick fix list. Choose to unlink (keep the text) or to remove the image.

Auto-fix of the whole document is not available for read-only documents.

## Rules that are checked

| Rule | Problem | Severity | Fix |
|---|---|---|---|
| MD001 | Heading level jumps by more than one | Warning | One problem only |
| MD009 | Trailing spaces (two spaces are a line break and are skipped) | Info | Auto |
| MD010 | Tab character | Info | Auto |
| MD011 | Reversed link `(text)[address]` | Error | Auto |
| MD012 | Three or more blank lines in a row | Info | Auto |
| MD018 | No space after `#` | Warning | Auto |
| MD019 | Several spaces after `#` | Info | Auto |
| MD022 | No blank line above or below a heading | Info | Auto |
| MD023 | Heading is indented | Info | Auto |
| MD024 | Duplicate heading | Warning | Manual |
| MD025 | More than one top-level heading (H1) | Warning | One problem only |
| MD026 | Punctuation at the end of a heading | Info | Auto |
| MD034 | URL not wrapped in `<>` | Info | Auto |
| MD040 | Code block without a language | Warning | Auto |
| MD042 | Empty link target | Warning | One problem only |
| MD045 | Image without alternate text | Warning | One problem only |
| MD047 | No line break at the end of the file | Info | Auto |
| MD057 | Linked file does not exist | Error | Quick fix |

- "Auto" rules are fixed by F7 and **[Auto Fix]**. Spaces and tabs inside code blocks are left alone.
- "One problem only" is fixed with **[Fix Selected]** or a quick fix, one problem at a time. F7 leaves these alone because they change the document structure or fill in content the author should decide. "Manual" means you fix it yourself.
- MD057 is checked only in documents that have been saved.

How the Auto and One-problem-only rules are fixed:

- MD022: inserts blank lines above and below the heading. For `===`/`---` underlined headings, only below.
- MD026: removes `.` `,` `;` `:` `!` (including full-width forms) at the end of a heading. Headings ending in `...` or an emoji code like `:smile:` are left alone.
- MD034: wraps the URL in angle brackets, like `<https://…>`. Trailing punctuation, an unmatched `)`, and Korean text attached right after the URL (`에서` in `https://a.com에서`) stay outside. URLs in code, links, and HTML are left alone.
- MD047: adds a line break at the end of the file, using the document's line endings (CRLF/LF).
- MD001: makes the heading one level deeper than the heading before it (for example, H3 after H1 becomes H2).
- MD025: changes the second and later H1 headings to H2.
- MD042: removes the empty link and keeps the text.
- MD045: uses the image file name (without the extension) as the alternate text.
- MD024 is fixed by hand because only you can decide which heading to change and how.

## Turning the check on or off

1. Open **Tools > Settings > Editor**.
2. In the "Features" group, select or clear "Markdown lint (editor underlines, Problems window)".
3. Click **[OK]**.

When it is off, the underlines and the list disappear, and the Problems window shows "Markdown lint is off".

## Related pages

- For where the Problems window sits, see [Screen Layout](03-layout.md).
- For the settings list, see [Settings](50-settings.md).
- For links and images, see [Images, Links, Symbols, Diagrams and Math](16-insert.md).

# Markdown Syntax

This page lists the Markdown elements the preview draws and how to write them. The preview draws the standard (CommonMark) and GFM (tables, task lists, strikethrough) plus extended syntax.

## Text and paragraphs

| Write | Result |
|---|---|
| `**bold**` | **bold** |
| `*italic*` | *italic* |
| `~~strike~~` | ~~strike~~ |
| `` `code` `` | Code span |
| A blank line | New paragraph |
| Two trailing spaces or `\` | Line break inside a paragraph (a plain line break becomes a space) |

## Block elements

```markdown
# Heading 1
## Heading 2

- Bulleted list
  - Indent for a sub-level
1. Numbered list
- [ ] To do
- [x] Done

> Quote

> [!NOTE]
> Callout block

---
```

| Element | In the preview |
|---|---|
| Task list | Click a box in the preview to flip `[ ]` / `[x]` in the source |
| Callout block | Five kinds: NOTE, TIP, IMPORTANT, WARNING, CAUTION. Text after the marker becomes the title |
| Code block | Monospaced font, copy button |
| Footnote | `sentence[^1]` and `[^1]: text`. The reference is a superscript number; click it to go to the definition |
| Document properties | `name: value` lines between `---` at the top are shown as a list |

You can hide document properties with "Show properties above the document" in **Tools > Settings > Preview**.

## Tables

````markdown
| Name | Value |
|:--|--:|
| a | 1 |
````

- `:--` aligns left, `--:` right and `:-:` center.
- The header row is shaded; if every header cell is empty, the header row is not drawn.
- `\|`, `<br>`, bold and strikethrough inside a cell are drawn as written.

## Math and diagrams

| Write | Result |
|---|---|
| `$a^2+b^2=c^2$` | Inline math |
| `$$ … $$` | Display math |
| ```` ```mermaid ```` | mermaid diagram |
| ```` ```dot ```` · ```` ```graphviz ```` | Graphviz diagram |

- If a space is just inside the `$`, or a digit follows the closing `$`, it is plain text, not math (`$5 and $10`).
- Math and diagrams that cannot be drawn show an error message in their place.

## Links and images

```markdown
[text](https://example.com "title")
[a heading in this document](#heading-2)
[[note#heading|alias]]
![[note#heading]]
![alt text](picture.png)
```

- Click to open web (http, https) and mail addresses, `#heading` in this document, other Markdown documents and `[[…]]`. Other addresses are not opened.
- `![[note]]` alone on a line expands that document (or its `#heading` part). Only Markdown inside the document folder works, up to 4 levels and 64 per document. Turn it off with "Expand embeds ![[note]]" in **Tools > Settings > Preview**.
- Images show only for files inside the document folder.

## Extended syntax

| Syntax | Shown as |
|---|---|
| `==highlight==` | Highlight |
| `++underline++` | Underline |
| `H~2~O` · `9m^2^` | Subscript · superscript (no spaces inside; `~~` is strikethrough) |
| `#tag` | Tag chip |
| `%%comment%%` | Hidden (a `%%` line above and below hides several lines) |
| `sentence ^block-id` | Block reference at the end of a paragraph (dimmed) |
| `## Heading {#my-id}` | Heading ID — `[go](#my-id)` jumps to it |
| `![image](a.png){width=320}` | Image size |
| `:smile:` · `:+1:` · `:)` | Emoji (left as is inside code) |
| `*[HTML]: Hyper Text Markup Language` | Abbreviation — the definition line is hidden; `HTML` in the document gets a dotted underline and a tooltip |
| `<kbd>`·`<b>`·`<i>`·`<u>`·`<del>`·`<mark>` | The matching style |
| `<br>` · `<img src="a.png" width="32">` | Line break · image with a size |

A code block without a language whose first line is box drawing (`┌─┐`), and ```` ```boxtable ````·```` ```boxtree ````, are drawn without gaps between lines.

```markdown
::: note Title
note · tip · warning · caution · details (collapsible) · columns (side by side)
:::

Term
:   Definition
```

- Text inside a box is drawn as Markdown, and unknown names get a bordered box. Put `::: column` boxes inside `::: columns` to place them side by side.
- Click the header of a details box to fold or unfold it; it starts folded. HTML `<details><summary>` is drawn as the same box.

> **Caution:** Web addresses, images outside the folder and images in an unsaved document show as broken images. A document nested too deeply appears as plain source without formatting, and the contents of `<script>` and `<style>` are not drawn.

## Common mistakes

- No space after the heading mark: `#Heading` → `# Heading`.
- Mixing tabs and spaces for indentation — **Tools > Auto-Fix Problems** (F7) fixes it.

## Related pages

- [Formatting](13-format.md)
- [Tables](15-tables.md)
- [Images, Links, Symbols, Diagrams and Math](16-insert.md)
- [Preview and View Modes](20-preview.md)

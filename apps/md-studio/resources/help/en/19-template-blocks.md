# Template Repeats and Conditions

A repeat tag in a template makes a table row or a list line for each item. A condition tag inserts a section only when it has a value. For the basic token rules, see [Templates and Snippets](18-templates.md).

## Try an Example Template

These shipped templates and snippets use repeats and conditions.

| Name | Kind and group | Repeats and conditions |
|---|---|---|
| Quotation | Template, Meetings & Reports | Item table rows, a Notes section only when there are notes |
| Meeting Summary | Template, Meetings & Reports | Attendees joined with commas, agenda table rows, action item check boxes, a Next Meeting section |
| Travel Request | Template, Meetings & Reports | Schedule table rows, a companion list, a Notes section |
| Checklist | Template, Personal | One check box line per item, a due date line |
| Action Item List | Snippet, Meetings & Reports | One check box line per action item |
| Table from Pasted Rows | Snippet, Tables | One table row per pasted row |

1. Click **File > New from Template**(Ctrl+Shift+N / ⇧⌘N).
2. Type `Quotation` in the search box and click the **[Create]** button. The "Fill In Template Values" window opens.
3. In the Items box, type `Keyboard | 2 | 15 | 30` and press Enter.
4. On the next line, type `Mouse | 1 | 10 | 10`.
5. Click the **[OK]** button.

The item table of the new document gets two rows, numbered 1 and 2. If you left the Notes box empty, the Notes section is left out.

![The multi-line boxes of the Fill In Template Values window with one item per line](img/19-template-blocks-values.png)

## Enter Repeat Values

The box of a repeat block takes several lines. Above the box, the field order (for the Quotation, `Item | Qty | Unit price | Amount`) is shown.

- Type one item per line. Enter starts a new line.
- Separate fields with Tab or `|`. You can also paste cells copied from Excel in the same order.
- A line with too few fields leaves the rest empty. Extra cells are added to the last field.
- Leading and trailing `|`, as in `| Mouse | 1 |`, are ignored. Empty lines are skipped.
- A repeat without fields (only names, like attendees) shows "One item per line".
- A condition box is false when empty and true when it has any text.

## Repeat Table Rows

The part between `{{#each name}}` and `{{/each}}` is repeated for each item. A line with only a tag is removed with its line break, so table rows get no blank lines.

```markdown
| No. | Item | Qty | Amount |
| --: | ---- | --: | -----: |
{{#each Items}}
| {{@number}} | {{Item}} | {{Qty}} | {{Amount}} |
{{/each}}
```

- Tokens inside, such as `{{Item}}`, are the fields of the item. The box splits fields in the order they first appear.
- `{{@number}}` counts from 1.
- With no items, the table has no rows. To insert other text instead, write it after `{{else}}`.

## Repeat in Lists and Sentences

A repeat of plain lines without fields uses `{{this}}` for the item.

```markdown
{{#each Items}}
- [ ] {{this}}
{{/each}}

Attendees: {{#each Attendees}}{{this}}{{#unless @last}}, {{/unless}}{{else}}(not recorded){{/each}}
```

The first block makes a check box line for each item. The second line joins the attendees with commas and puts no comma after the last one. With no attendees, `(not recorded)` is inserted.

## Insert Only When There Is a Value

```markdown
{{#if Notes}}
## Notes

{{Notes}}
{{else}}
No notes
{{/if}}
```

With a value, the part before `{{else}}` is inserted; without one, the part after it. `{{else}}` is optional. `{{#unless name}}` inserts only when the value is empty. Built-in tokens can be conditions too, as in `{{#if email}}`.

## Tag Table

| Tag | Meaning |
|---|---|
| `{{#each name}}` … `{{/each}}` | Repeats the inside for each item. With no items, inserts what follows `{{else}}` |
| `{{#if name}}` … `{{else}}` … `{{/if}}` | Inserts the first part when the value is not empty, otherwise what follows `{{else}}`. `{{else}}` is optional |
| `{{#unless name}}` … `{{/unless}}` | Inserts the inside only when the value is empty |
| `{{field}}` | Inside a repeat, the item's field. If the item has none, the outer value; if neither exists, empty |
| `{{this}}` | Inside a repeat, the item itself (a list of lines without fields) |
| `{{@number}}` `{{@번호}}` | The item number from 1. `{{@index}}` counts from 0 |
| `@first` `@last` | For conditions. True for the first or the last item |

- A value of only spaces, an empty list and a value not given are false. A repeat then runs 0 times.
- A line with only a tag is removed with its line break, so table rows get no blank lines.
- Repeats nest two deep and blocks four deep. A list holds at most 500 items.
- Tags without a match are left as they are, and their line numbers are shown. Tags inside code blocks are not changed.
- Nothing is calculated. Type totals and similar values yourself.

## If You Get Stuck

- If the notice "Block tags without a match were left as text" appears, check at the line numbers in the notice that each `{{#each}}` and `{{#if}}` has a closing tag. A closing tag must be of the same kind as its opening tag.
- If field values shift by one cell, match the cells of the line to the field order above the box. When pasting from Excel, match the column order.
- Do not use built-in token names such as `date` or `author` as field names. They are filled with today's date or the author even inside a repeat.
- A snippet inserted with autocomplete (Ctrl+Space / ⌃Space) does not ask for values, so its tags stay as they are. Insert it with **Format > Snippet**(Ctrl+Shift+A / ⇧⌘A).

## Related Pages

- [Templates and Snippets](18-templates.md)
- [AI Agent Connection (MCP)](41-mcp.md)
- [Creating Plugins](43-plugin-dev.md)

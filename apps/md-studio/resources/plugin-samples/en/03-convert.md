# Meeting Material Conversions

> Sample document. It mixes text for the convert plugins (List ↔ Table, Strip HTML, Markdown to Plain Text, Table to CSV/TSV, CSV/TSV to Table). Select or place the caret as each section says, then run the plugin.

## 1. List to table

Select the four lines below and run 「목록 ↔ 표」 (List ↔ Table) as 「목록 → 표」 with separator `:` and 2 columns. The `:` inside `10:30` stays because the rest goes into the last cell.

- Time: 10:30 ~ 11:30
- Place: Room 3F-2, headquarters
- Attendees: Chris, Dana, Sam
- Agenda: Q4 operations review and budget adjustment

## 2. Table to list and table to CSV/TSV

Put the caret inside the table and run List ↔ Table as 「표 → 목록」, or run 「표 → CSV·TSV」 (the CSV opens in a new document).

| Department | Owner | Budget (k) | Note |
|---|---|--:|---|
| Infrastructure | Chris | 1,200 | Includes equipment swap |
| Development | Dana | 3,400 | Includes "on-call" contractors, settled at quarter end |
| Operations | Sam | 800 | Night shift \| holiday pay |

## 3. Strip HTML

This is text copied from a web page. Select the whole `<p>` block below and run Strip HTML. `<a>` becomes a Markdown link and character references such as `&amp;` become characters.

<p>The new plan applies from <b>the first of next month</b>.<br>See the <a href="https://example.com/pricing">pricing page</a> for details.</p><p>Questions &amp; sign-up: support&#64;example.com&nbsp;(weekdays 9-18)</p>
<!-- this comment is removed too -->

## 4. Markdown to plain text

Run Markdown to Plain Text on the whole document to get a copy without Markdown marks in a new document (the original stays). This section has mixed formatting, a table and a list.

**Bold**, *italic*, `inline code`, ~~strikethrough~~, a [link](https://example.com) and ![alt text](images/ok.png) share one paragraph.

> A quote loses its mark too.

- Bullets become `•`
- Second item

## 5. CSV/TSV to table

Select the CSV text below from start to end and run CSV/TSV to Table (the delimiter is detected from the first line). Commas inside quotes stay in one cell. To try a file, open `data.csv` or `data.tsv`, select all and run it.

Item,Qty,Unit price,Note
Pencil,120,300,"12 pcs, 1 dozen"
Notebook,45,1500,
Stapler,8,6500,"Office use, large"

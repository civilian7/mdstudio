# Plugin Sample Documents

A set of documents for trying the 33 default plugins yourself. Each document is **messy on purpose** so you can see what a plugin does. This folder is a **copy** in the app settings folder, so feel free to change it. The original stays untouched, and pressing the [Sample documents] button in the Plugin Manager again gets you a fresh copy (your changes are lost).

Plugin names in the first column are the names shown in the Plugin Manager (names, groups and descriptions follow the app language). The other columns tell which document to open, what to do and what to expect.

## How to use

1. Pick a plugin from the tables and open its document from the Explorer.
2. Select text or put the caret as the "Try" column says, then run the plugin (choose it in the Plugin Manager or search its name in the command palette). The first run shows a confirmation box.
3. Each kind of result shows up where it is useful. A plugin that changes the document shows a notification such as "fixed 3 place(s)" whose **[Undo]** button (or Ctrl+Z) takes it back. Problems found by a check plugin are collected in the **Check Results** tab of the bottom tool window under the plugin's name; click a row to go there. Reports and result documents open in a **new tab** (unsaved) and leave the original alone. The Messages tab only keeps a log of the runs.
4. Folder plugins (Folder Statistics, Check File Name Rules, Batch Front Matter Edit) work on this folder opened in the Explorer. Batch Front Matter Edit starts with "preview only" turned on, so it changes no file at first. Check File Name Rules also flags `README.md` for its capital letters, so paste the full path of the `06-front-matter` folder into the folder field (it accepts full paths only; copy the folder path in the Explorer).
5. Check External Links and Web Clip use the internet. Only the test address `example.com` is used.

## Tidy and format

| Plugin | Open | Try | Expected |
|---|---|---|---|
| Tidy Whitespace | `01-cleanup.md` | Run on the document | Trailing spaces go and runs of blank lines shrink to one |
| Renumber Lists | `01-cleanup.md` | Run with the caret in the numbered list of "2. Issue order" | Numbers become 1, 2, 3 and the nested list counts on its own |
| Shift Heading Level | `02-structure.md` | Run with delta `-1` | Every heading moves up one level (`###` to `##`) |
| Table Align | `01-cleanup.md` | Put the caret in the table of "3. Metrics summary" and run | The column bars line up and the short row is padded |
| Hangul-Latin Spacing | `01-cleanup.md` | Run with no selection | `이번Release` becomes `이번 Release`; text before particles such as `API를` is left alone |
| Punctuation and Full-width Tidy | `01-cleanup.md` | Select the "4. Notation cleanup" paragraph and run | Full-width letters and digits become half-width and quotes become straight quotes |
| Sort Lines and Remove Duplicates | `01-cleanup.md` | Select the lines of "5. Servers to check" and run | Natural sort (`web-2` before `web-10`) and duplicate lines collapse to one |

## Structure

| Plugin | Open | Try | Expected |
|---|---|---|---|
| Insert / Update TOC | `02-structure.md` | Put the caret on the blank line under the top quote and run | A linked table of contents appears between the TOC markers, and running again updates it |
| Footnote Tidy | `02-structure.md` | Run on the document | Footnotes become 1, 2, 3 in order of first reference and are gathered at the end (unused definitions and empty references go to the Check Results tab) |
| Link Style | `02-structure.md` | Run with `참조식`, then run with `인라인` to go back | Inline links become `[text][1]` with definitions at the end (one definition per address) |

## Convert

| Plugin | Open | Try | Expected |
|---|---|---|---|
| CSV/TSV to Table | `data.csv` · `data.tsv` · `03-convert.md` | Select the whole text and run | A Markdown table whose first line is the header (commas in quotes stay in one cell) |
| Table to CSV/TSV | `03-convert.md` | Put the caret in the table of "2. Table to list" and run (format `csv` or `tsv`) | CSV or TSV text opens in a new tab (the original stays) |
| List / Table | `03-convert.md` | Select the four lines of "1. List to table" and run, then run 「표 → 목록」 in the table | A `name: value` list becomes a two-column table (the `:` in `10:30` is kept) |
| Markdown to Plain Text | `03-convert.md` | Run on the document | A copy without Markdown marks opens in a new tab |
| Strip HTML | `03-convert.md` | Select the `<p>` lines of "3. Strip HTML" and run | Tags and comments go, `<a>` becomes a Markdown link and `&amp;` becomes `&` |
| Add Table Total | `08-table-total.md` | Run with the caret in the first table, then in the second | A "합계" row that sums numeric columns (units, commas and percents allowed) appears at the bottom; the second table's existing total row is replaced |

## Check

| Plugin | Open | Try | Expected |
|---|---|---|---|
| Check Document Structure | `04-check.md` | Run on the document | Duplicate headings, skipped levels, a second level-1 heading, empty links and images without alt text are listed in the Check Results tab with line and column (click a row to go there) |
| Check Links in Document | `04-check.md` | Run on the document | The missing `#security-training` heading and the missing files (`design/spec.md`, `budget.md`) are listed in the Check Results tab |
| Check Images | `04-check.md` · `images/` | Run on the document | The missing `images/diagram.png` and the unused `images/unused.png` are listed in the Check Results tab (an unused image opens in the file manager) |
| Check External Links | `04-check.md` | Run on the document (needs the internet) | Only the `example.invalid` address that does not open is listed in the Check Results tab |
| Frequent Typos | `04-check.md` | Run with mode `report`, then with `fix` | `되요` to `돼요`, `몇일` to `며칠`, `금새` to `금세` and more are listed in the Check Results tab; `fix` corrects the document directly (notification with [Undo]; code and links stay) |

## Batch

| Plugin | Open | Try | Expected |
|---|---|---|---|
| Check File Name Rules | `06-front-matter/` | Paste the full path of `06-front-matter` into the folder field and run | `Team Intro.md` (space, capitals), `release.md.md` (doubled extension) and `Photo 1.PNG` are listed in the Check Results tab with suggested names |
| Batch Front Matter Edit | `06-front-matter/` | Run with key `author`, value `Pat Doe` and the full path of `06-front-matter` as the folder, read the report, then turn off "preview only" and run again | First only the list of files that would change, in a new tab; after that the files get an `author` field (`memo.md` gets a new block) |

## Statistics and collecting

| Plugin | Open | Try | Expected |
|---|---|---|---|
| Document Statistics | `07-stats.md` | Run on the document, then select part of it and run again | A report with characters, words, paragraphs, reading time and per-heading counts opens in a new tab ("Document statistics — 07-stats") |
| Folder Statistics | the whole folder | Run with this folder open in the Explorer | A report in a new tab that lists each document's characters, words, headings and reading time, biggest first |
| Collect Tasks | `05-task-roundup/` | Open all three documents of the folder and run | Unfinished items are collected per document with line numbers in a new tab (`project-c.md` has none) |
| Word Goal | `07-stats.md` | Run with goal `1500`, later run with the goal empty | The status bar shows `Characters N / 1,500 (P%)` and the goal is remembered per document |

## Make

| Plugin | Open | Try | Expected |
|---|---|---|---|
| Blog Front Matter | `09-new-post.md` | Run with tags `review, opensource` | `title`, `date`, `tags`, `slug` and `draft: true` appear at the top |
| Web Clip | `09-new-post.md` | Put the caret on the blank line under "References" and run with `https://example.com` (needs the internet) | The page's main content is inserted as Markdown with a source link |
| Daily Note | `10-daily/` | Open the three notes and run | A new note titled with today's date opens, with unfinished items of the notes moved into its "to do" |
| Weekly Report | `10-daily/` | Open the three notes and run with date `2026-11-12` | Finished and unfinished items of the week of Nov 9-13 are gathered into "this week" and "next week" (duplicates merged) |
| Meeting Note | any document | Enter a meeting name, date and attendees (comma separated) and run | A new document with agenda, discussion, decisions and an action item table opens |
| README Skeleton | any document | Enter a project name and a one-line summary and run | A new README document with introduction, install, usage, configuration, contributing and license sections opens |

## Notes

- The first heading of each note in `10-daily/` looks like `# 2026-11-10 Tuesday`. Daily Note and Weekly Report read this shape.
- Hangul-Latin Spacing and Frequent Typos work on **Korean text** only, so the sample documents contain Korean sentences for them even in this English set.
- This set has no real secrets, personal data or real addresses (all names and numbers are invented).

# Turn a Weekly Report into a Template

Save the weekly report you write every week as your own template, then use it to create next week's report. The date fills itself in with the day you create the report. It takes about 7 minutes.

[Open the practice files](mdstudio-tutorial:08-tut-template)

## What you will make

- Your own template "Weekly memo"
- `Weekly memo.md` created from that template, with today's date

## Before you start

1. Click the **Open the practice files** link above.

**What you see:** A `Weekly report.md` tab from the `MDStudio Tutorials\08-tut-template` folder opens. The line under the title is `Date: 2026-11-16`.

## Step 1: Turn the date into a token and copy

1. Drag with the mouse to select `2026-11-16` after `Date:`.
2. Type `{{date}}`.
3. Press Ctrl+A / ⌘A to select everything, then press Ctrl+C / ⌘C to copy.

**What you see:** The line becomes `Date: {{date}}`. `{{date}}` is a token that turns into today's date when you create a document from the template.

## Step 2: Create your template

1. Click **File > New from Template** (Ctrl+Shift+N / ⇧⌘N). The "New from Template" dialog opens. [Try it](mdstudio-tutorial:08-tut-template/1)
2. Click the "New Template" button on the toolbar at the top of the dialog.
3. Type `Weekly memo` as the name and click **[OK]**.
4. Click the "Open in Editor to edit" button on the toolbar.

**What you see:** The dialog closes and a `Weekly memo.md` tab opens. Its content is the single line `# {{cursor}}`.

> **If you get stuck:** If the "Open in Editor to edit" button is dimmed, the new "Weekly memo" is not selected in the list. Click it in the list to select it. → [Templates and Snippets](18-templates.md)

## Step 3: Put the report into the template

1. Press Ctrl+A / ⌘A to select all of `# {{cursor}}`.
2. Press Ctrl+V / ⌘V to paste the report you copied in step 1.
3. Click **File > Save** (Ctrl+S / ⌘S). [Try it](mdstudio-tutorial:08-tut-template/2)

**What you see:** The template tab is saved with the report that has `Date: {{date}}`. Template files are in the `templates` folder of the settings folder.

## Step 4: Create next week's report from the template

1. Click **File > New from Template** (Ctrl+Shift+N / ⇧⌘N). [Try it](mdstudio-tutorial:08-tut-template/3)
2. Type `memo` in the find box. "Weekly memo" is selected in the list.
3. Click **[Create]**.

**What you see:** A new document tab opens, and `Date:` is followed by today's date (for example `2026-11-20`).

## Step 5: Save the new report

1. Click **File > Save** (Ctrl+S / ⌘S). [Try it](mdstudio-tutorial:08-tut-template/4)
2. In the Save dialog, select the `MDStudio Tutorials\08-tut-template` folder and check that the file name is `Weekly memo.md`.
3. Click the Save button of the Save dialog.

**What you see:** The tab name changes to `Weekly memo.md`.

## You are done

- From next week on, step 4 alone gives you a new report with today's date.
- Next tutorial: [Recover from Mistakes](09-tut-recover.md)
- For other tokens (time, weekday, author) and renaming or deleting templates see [Templates and Snippets](18-templates.md).

# Import and Fix a Received Hangul or Word Document

Import a Hangul document and a Word document you received by email as Markdown documents, fix them with find and replace, and save. It takes about 7 minutes.

[Open the practice files](mdstudio-tutorial:07-tut-import)

## What you will make

- `Received report.md`, imported from the Hangul document `Received report.hwpx` and fixed
- `Received report (2).md`, imported from the Word document `Received report.docx`

## Before you start

1. Click the **Open the practice files** link above.

**What you see:** `Received report.hwpx` and `Received report.docx` are copied into the `MDStudio Tutorials\07-tut-import` folder in your Documents folder, and a notification tells you the folder.

## Step 1: Import the Hangul document

1. Click **File > Open** (Ctrl+O / ⌘O). [Try it](mdstudio-tutorial:07-tut-import/1)
2. In the Open dialog, go to the `MDStudio Tutorials\07-tut-import` folder in your Documents folder.
3. Select `Received report.hwpx` and click the Open button.

**What you see:** `Received report.md` is created in the same folder and opens in a new tab. The title becomes `# Weekly status report`, section titles become lines like `## Numbers`, and the table comes along too. The original `Received report.hwpx` is unchanged.

![A received Hangul document imported and shown in the source editor and the preview](img/07-tut-import-result.png)

> **If you get stuck:** If the Open dialog does not show `.hwpx` files, select "All Supported Documents" in the file type list at the bottom of the dialog. → [Opening Other Document Formats](11-import.md)

## Step 2: Turn the bullets into a list

The three to-do lines in this document are paragraphs that start with `• `. Change them to the Markdown list mark `- `.

1. Click **Search > Replace** (Ctrl+H / ⌘H). The find bar opens above the source editor. [Try it](mdstudio-tutorial:07-tut-import/2)
2. Type `• ` in the search box, including the space after the bullet.
3. Press Tab to go to the replacement box and type `- `.
4. Click **[Replace All]**.

**What you see:** The three lines become lines like `- Improved the sign-in screen of the customer web site`, and the preview shows a bulleted list.

## Step 3: Fix a word

1. Click **Search > Replace** (Ctrl+H / ⌘H). [Try it](mdstudio-tutorial:07-tut-import/3)
2. Type `web site` in the search box.
3. Press Tab to go to the replacement box. It still holds `- ` from the previous step, so press Ctrl+A / ⌘A and type `website`.
4. Click **[Replace All]**.
5. Press Esc to close the find bar.

**What you see:** All three `web site` in the document become `website`.

> **If you get stuck:** If you replaced the wrong thing, press Esc to close the find bar and press Ctrl+Z / ⌘Z. Replace All is also undone with a single Ctrl+Z / ⌘Z. → [Find and Replace](17-find.md)

## Step 4: Save

1. Click **File > Save** (Ctrl+S / ⌘S). [Try it](mdstudio-tutorial:07-tut-import/4)

**What you see:** Your fixes are saved to `Received report.md`.

## Step 5: Import the Word document too

1. Click **File > Open** (Ctrl+O / ⌘O). [Try it](mdstudio-tutorial:07-tut-import/5)
2. In the same folder, select `Received report.docx` and click the Open button.

**What you see:** `Received report.md` already exists, so it is not overwritten. `Received report (2).md` is created and opens in a new tab. The lists of the Word document come in as `- ` lists from the start.

## You are done

- The practice folder `MDStudio Tutorials\07-tut-import` now has the fixed `Received report.md` and `Received report (2).md` imported from the Word document.
- Next tutorial: [Turn a Weekly Report into a Template](08-tut-template.md)
- For Excel, PDF and web pages see [Opening Other Document Formats](11-import.md). To replace across many files see [Find and Replace](17-find.md).

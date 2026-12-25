# Recover from Mistakes

Pretend you deleted a section of the weekly report by mistake, and bring it back with Undo and Redo. You also recover a mistake you notice only after saving. It takes about 5 minutes.

[Open the practice files](mdstudio-tutorial:09-tut-recover)

## What you will make

- `Weekly report.md` with the `## Results this week` and `## References` sections deleted and brought back

## Before you start

1. Click the **Open the practice files** link above.

**What you see:** A `Weekly report.md` tab from the `MDStudio Tutorials\09-tut-recover` folder opens.

## Step 1: Delete something by mistake

1. Drag with the mouse from the `## Results this week` line to the last line of the table.
2. Press Delete.

**What you see:** The heading and the table disappear. The tab name gets the modified mark.

## Step 2: Bring it back with Undo

1. Click **Edit > Undo**. You can also press Ctrl+Z / ⌘Z. [Try it](mdstudio-tutorial:09-tut-recover/1)

**What you see:** The deleted heading and table come back in place.

## Step 3: Redo and Undo

Redo undoes an Undo.

1. Click **Edit > Redo**. You can also press Ctrl+Y / ⇧⌘Z. [Try it](mdstudio-tutorial:09-tut-recover/2)
2. Check that the heading and the table are deleted again.
3. Click **Edit > Undo**. [Try it](mdstudio-tutorial:09-tut-recover/3)

**What you see:** The heading and table that Redo deleted come back with Undo.

> **If you get stuck:** If you pressed Undo too many times and went back too far, go forward one step at a time with Redo (Ctrl+Y / ⇧⌘Z). → [Editing](14-editing.md)

## Step 4: Recover a mistake noticed after saving

1. Drag to select the `## References` line and the sentence under it, then press Delete.
2. Click **File > Save** (Ctrl+S / ⌘S). [Try it](mdstudio-tutorial:09-tut-recover/4)
3. Click **Edit > Undo**. [Try it](mdstudio-tutorial:09-tut-recover/5)
4. Click **File > Save** (Ctrl+S / ⌘S). [Try it](mdstudio-tutorial:09-tut-recover/6)

**What you see:** Even after saving, Undo brings the deleted section back and the tab gets the modified mark again. Saving again puts the `## References` section back in the file too.

## You are done

- `Weekly report.md` has both sections you deleted.
- To recover after the app closed suddenly, or to reopen your last tabs, see [Session Restore, Autosave and Recovery Copies](12-recovery.md).
- To start over, go back to the [Tutorials](02-tutorials.md) list.

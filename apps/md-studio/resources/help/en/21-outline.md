# Outline

The Outline tool window lists the headings, images, tables, and linked documents of the document. Click an item to go to its line, drag a heading to reorder sections, and filter the list with the search box.

## Open the Outline

1. Click **View > Tool Windows > Outline**(F8).
2. The Outline opens as a tab in the left tool window, next to **Explorer**.

![The Outline tool window on the left listing headings and tables](img/21-outline-window.png)

## What the Outline Shows

The Outline is divided into four groups. A group with no items is hidden.

| Group | What it contains | Name |
|---|---|---|
| Outline | Headings that start with `#` | Heading text |
| Images | `![alt text](address)` images and `<img>` tags | Number and alt text, or the file name if there is no alt text |
| Tables | Markdown tables | Number and first header cell |
| Linked documents | `links:` in the document properties (front matter) | The name as written |

## Go to an Item

1. Click a heading, image, or table item.
2. The caret moves to that line, and focus returns to the editor. A table goes to the first line of the table.

## Collapse and Expand

1. Click **▸** (collapsed) or **▾** (expanded) in front of a heading. Group header lines work the same way.
2. The fold state is remembered for each document. It stays when you move the tab or reopen the document.
3. Moving the caret into a collapsed heading does not expand it. Leaving the section and coming back expands it.
4. Right-click an item and choose **Collapse All** (keeps only top-level headings) or **Expand All**.

## Use the List with the Keyboard

Click the empty space at the bottom of the list to move focus to the list.

| Key | Action |
|---|---|
| ↑ / ↓ | Move up or down one line |
| ← | Collapse an expanded heading; otherwise go to the parent heading |
| → | Expand a collapsed heading; if it is already expanded, go to its first subheading |
| Enter | Go to that line and return focus to the editor |
| Space | Keep focus in the list and look at that line |

## Drag a Heading

1. Drag a heading onto another heading. The section, including its subsections, moves before that heading.
2. Drop the heading on the end of the heading group (above the next group header) to move it to the end of the document.

> **Note:** Images and tables cannot be dragged. A heading cannot be moved into its own section.

If the Outline is behind the text, nothing changes and the message "The outline was behind the text; nothing moved. Try again." appears.

## Filter with the Search Box

1. Type a search term in the **Search Outline** box at the top of the Outline.
2. Only items that contain all the words you typed, and their parent headings, are shown. Items inside collapsed headings are also searched.
3. If nothing matches, "No matching items." appears. Clearing the box restores the previous fold state.

## Context Menu

Right-click an item to open the menu for its kind.

- **Heading**: Go To, Select Section, Collapse, Expand, Collapse All Below, Expand All Below, Collapse All, Expand All, Promote Heading, Demote Heading, Copy Section, Delete Section...
- **Image**: Go To, Open Image, Copy Image Address, Collapse All, Expand All
- **Table**: Go To, Edit Table..., Collapse All, Expand All
- **Group header**: Collapse, Expand, Collapse All Below, Expand All Below, Collapse All, Expand All

Promote Heading and Demote Heading also change the subheadings. An item is unavailable when its change is not possible.

Delete Section asks for confirmation. Click **[Delete]** to remove the section. You can undo the deletion with **Edit > Undo**.

## Linked Documents

Documents listed as `links:` in the document properties (front matter) appear under the Linked documents group at the bottom of the Outline.

- Write `links:` followed by lines such as `  - 01-readme.md`, or write `links: [01-readme.md, 02-api.md]`. If the document has no properties, write `-- links: 01-readme.md` on the first line.
- Click an item to open that document in a tab. An item for a missing file is still listed.
- Drag an item to change the order in `links:`. Drop it on the empty space at the bottom to move it to the end. **Edit > Undo** reverts one move.
- An item on a line with several links (`links: [a.md, b.md]`) cannot be dragged. In a read-only tab, the order is not changed.

## Related Pages

- See [Screen Layout](03-layout.md) for where the Outline sits.
- See [Explorer and Search](23-explorer.md) for the Explorer and search.

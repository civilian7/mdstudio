# Tabs, Tab Groups, and Tool Windows

Work with document tabs, split the editing area into tab groups, and place tool windows where you want them.

## Work with Tabs

Click a tab to go to its document. Right-click a tab to open the close menu.

- "Close Document", "Close Other Tabs", "Close Tabs to the Right", "Close Saved Tabs", "Close All": "Close Saved Tabs" keeps tabs with unsaved changes.
- "Pin Tab": a pinned tab is skipped by the commands that close several tabs. Select it again to unpin.
- "Copy Path", "Reveal in File Explorer": these appear only for a saved document.

A tab with unsaved changes asks whether to save when you close it. You can also close a tab with its close mark or the middle mouse button. A pinned tab does not close with the middle button. From the menu, use **File > Close Document**(Ctrl+W / ⌘W) and **File > Close All**(Ctrl+Shift+W / ⇧⌘W).

Drag a tab and drop it before another tab to change the order. When there are many tabs, scroll the strip with the mouse wheel or choose a tab from "Open Tabs". The **+** at the end of the strip creates a new document.

## Split into Tab Groups

1. Select the tab to move. Its group must have two or more tabs.
2. Click **Window > Split Tab Group Right** or **Window > Split Tab Group Down**.
3. The selected tab moves to a new group, placed side by side or one above the other.

Dropping a tab near an edge of the editing area also splits it. The drop position is previewed near an edge, and dropping in the middle moves the tab to that group. Drag the divider between groups to resize them.

- Click a group to type in it.
- A group whose tabs have all moved away disappears by itself.
- The end of the **Window** menu lists up to the first ten open documents. Click one to go to its tab.

Joining and moving groups are in the Command Palette (Ctrl+K / ⌘K).

- "Join Tab Groups": gathers all tabs into the first group.
- "Move to Other Group": sends the selected tab to the next group.
- "Go to Next Group": changes only which group receives input.

> **Note:** **View > Split Editor**, which shows one document in two panes, is a different feature. See [Preview and View Modes](20-preview.md).

## Open and Close Tool Windows

1. Click an item under **View > Tool Windows**: Explorer(Ctrl+Shift+E / ⇧⌘E), Outline(F8), Find, Problems(Ctrl+Alt+P / ⌥⌘P), Terminal, or AI Chat(Ctrl+Alt+I / ⌥⌘I).
2. The tool window opens. Click the same item again to close it.

Activity Bar buttons work the same way. Turn the Activity Bar on or off with **View > Activity Bar**. The close mark on a tool window tab hides that tab, and "Hide" in the header closes the whole tool window.

## Move Tool Windows

- Drag a tab onto another tool window's tab strip or onto a window edge. The drop position is shown while you drag, and Esc cancels.
- Right-click a tab and choose "Hide Panel", "Move to Left Dock", "Move to Right Dock", "Move to Bottom Dock", "Move Above Documents", or "Maximize Panel".
- Double-click a tab to maximize it, and double-click again to restore it.
- Drag the border between a tool window and the document area to resize it.

The layout is saved and kept for the next launch. In the Command Palette, "Lock Layout" prevents dragging, and "Reset Layout" restores the original layout.

## Customize the Toolbar

1. Click **View > Customize Editor Toolbar...**. You can also right-click the editor toolbar.
2. Check the buttons to show, and change the order by dragging a row or pressing Ctrl+Up / ⌘↑, Ctrl+Down / ⌘↓.
3. Click **[OK]** to apply. **[Cancel]** discards the changes.

Use **View > Editor Toolbars** to turn whole groups on or off. Change Activity Bar buttons with "Customize..." in their right-click menu.

## Related Pages

- For the screen areas, see [Screen Layout](03-layout.md).
- For the Outline tool window, see [Outline](21-outline.md).
- For how tabs and tab groups are restored on the next launch, see [Session Restore, Autosave and Recovery Copies](12-recovery.md).

## lumi-shell shared strings. Key rules: crates/core/i18n/README.md (dot -> -, _ inside a segment).

# Standard menus
menu-file = File
menu-edit = Edit
menu-view = View
menu-view-tool_windows = Tool Windows
menu-view-appearance = Appearance
menu-view-language = Language
menu-help = Help

# Standard commands (action.<ID>)
action-app-command_palette = Command Palette...
action-app-settings = Settings...
action-app-quit = Exit
action-app-toggle_theme = Toggle Theme
action-app-theme-dark = Dark
action-app-theme-light = Light
action-app-switch_language = Switch Language
action-app-language-ko = 한국어
action-app-language-en = English
action-view-zoom_in = Increase Font Size
action-view-zoom_out = Decrease Font Size
action-view-zoom_reset = Reset Font Size
action-app-about = About...

# Shell UI
shell-palette-placeholder = Type a command name or ID
shell-palette-empty = No matching commands
shell-palette-close = Close
shell-palette-count = { $count } commands · ↑↓ move · Enter run · Esc close
shell-palette-recent = Recently Used
shell-palette-other = Other
shell-palette-sort = Sort
shell-palette-sort-recommended = Suggested
shell-palette-sort-group = By Category
shell-palette-sort-name = By Name
shell-palette-sort-tip = Change sort order
shell-status-ready = Ready
shell-tool_window-hide = Hide
shell-tool_window-close_tab = Close tab
shell-tool_window-tab_aria = { $name } — Alt+Left/Right moves it
shell-settings-memory_only = Settings are in memory only; no file to open.
shell-settings-categories = Settings Categories
shell-window-recovered = Moved the window onto the current screen.
shell-about-title = About
shell-about-history = Version History
shell-about-version = Version
shell-about-copy_tip = Click to copy
shell-about-copied = Version info copied.
shell-about-edition = Edition
shell-about-license_holder = Licensed to
shell-about-notices = Open-source notices

# 메뉴 접근 키(Alt+글자, 열린 메뉴에서 글자). 이름에 그 글자가 있으면 밑줄, 없으면 "(X)"를 붙인다.
menu-file-key = F
menu-edit-key = E
menu-view-key = V
menu-view-tool_windows-key = T
menu-view-appearance-key = A
menu-view-language-key = L
menu-help-key = H
action-app-command_palette-key = P
action-app-settings-key = S
action-app-quit-key = X
action-app-toggle_theme-key = T
action-app-theme-dark-key = D
action-app-theme-light-key = L
action-app-switch_language-key = S
action-app-language-ko-key = K
action-app-language-en-key = E
action-view-zoom_in-key = I
action-view-zoom_out-key = O
action-view-zoom_reset-key = R
action-app-about-key = A
action-view-toggle_toolbar = Main Toolbar
action-view-toggle_toolbar-key = B
action-toolbar-customize = Customize Toolbar...
action-toolbar-customize-key = T
action-toolbar-reset = Reset Toolbar
shell-toolbar-menu-reset = Reset to Default
shell-toolbar-menu-reset-key = R
shell-toolbar-menu-customize = Customize...
shell-toolbar-menu-customize-key = C
shell-toolbar-menu-hide = Hide Toolbar
shell-toolbar-menu-hide-key = H
shell-toolbar-menu-show = Show Toolbar
shell-toolbar-menu-show-key = S
shell-toolbar-dialog-up = Move Up
shell-toolbar-dialog-down = Move Down
shell-toolbar-dialog-reset = Reset to Defaults
shell-toolbar-menu-more = Add More
shell-toolbar-menu-more-key = A
shell-toolbar-group-added = Added Commands
shell-toolbar-only = Toolbar
shell-toolbar-overflow = More
shell-toolbar-dialog-find = Find command
shell-toolbar-dialog-commands = Commands (by Menu)
shell-toolbar-dialog-toolbar = Toolbar Buttons
shell-toolbar-dialog-none = No matching commands
shell-buttons-page = Toolbars & Buttons
shell-buttons-tab-toolbar = Main Toolbar
shell-buttons-tab-editor_toolbar = Editor Toolbar
shell-buttons-tab-activity = Activity Bar
shell-buttons-tab-statusbar = Status Bar
shell-search-placeholder = Search commands
# Shared list keys (list_keys, docs/32 behavior bundle B).
action-list-select_prev = List: Up
action-list-select_next = List: Down
action-list-extend_prev = List: Extend Selection Up
action-list-extend_next = List: Extend Selection Down
action-list-page_up = List: Page Up
action-list-page_down = List: Page Down
action-list-first = List: First
action-list-last = List: Last
action-list-activate = List: Open / Run
action-list-activate_alt = List: Alternate Run (Insert Directly)
action-list-preview = List: Preview
action-list-delete = List: Delete
action-list-select_all = List: Select All
action-list-copy = List: Copy
action-list-collapse = List: Collapse
action-list-expand = List: Expand
action-list-cancel = List: Leave (to Editor)
action-list-focus_search = List: Go to Search Field

# 단축키 파일 경고(keymap.toml 을 읽을 때 뺀 항목, docs/32 대화상자 11.5 마무리)
shell-keymap-unknown_id = Unknown command ID: { $id }
shell-keymap-bad_key = { $id }: cannot read key { $key }
shell-keymap-reserved = { $id }: reserved key { $key } ({ $reason })

# 도구 창 도킹(docs/34)
action-view-reset_layout = Reset Layout
action-view-reset_layout-key = S
action-view-lock_layout = Lock Layout
action-view-lock_layout-key = K

# Tool window docking D3·D4 (docs/34)
action-view-activity_bar = Activity Bar
action-view-activity_bar-key = Y
action-view-dock-left = Left Tool Window
action-view-dock-left-key = E
action-view-dock-right = Right Tool Window
action-view-dock-right-key = G
action-view-dock-bottom = Bottom Tool Window
action-view-dock-bottom-key = M
menu-view-tool_windows-move = Move Panel
menu-view-tool_windows-move-key = V
action-view-dock-move_left = Move to Left Dock
action-view-dock-move_left-key = L
action-view-dock-move_right = Move to Right Dock
action-view-dock-move_right-key = R
action-view-dock-move_bottom = Move to Bottom Dock
action-view-dock-move_bottom-key = B
action-view-dock-move_top = Move Above Documents
action-view-dock-move_top-key = T
action-view-dock-hide = Hide Panel
action-view-dock-hide-key = I
action-view-dock-zoom = Maximize Panel
action-view-dock-zoom-key = Z

# Title bar version chip
shell-version-tip = Version { $version }
shell-version-tip_update = New version { $version } available — click to check for updates
# Title bar language button (tooltip, accessible name)
shell-title-language = Language: { $name }
action-view-statusbar = Status Bar
action-view-statusbar-key = S
action-view-statusbar_customize = Customize Status Bar...
action-view-statusbar_customize-key = S
shell-statusbar-customize = Customize...
shell-statusbar-chip_aria = { $name } — Alt+Left/Right moves it
shell-activity-item_aria = { $name } — Alt+Up/Down moves it
shell-statusbar-group-0 = Left
shell-statusbar-group-1 = Editor
shell-statusbar-group-2 = Execution
shell-statusbar-reset = Reset to Default
shell-activity-menu-up = Move Up
shell-activity-menu-up-key = U
shell-activity-menu-down = Move Down
shell-activity-menu-down-key = D
action-view-activity_bar_customize = Customize Activity Bar...
action-view-activity_bar_customize-key = A
shell-activity-menu-customize = Customize...
shell-activity-menu-customize-key = C
shell-activity-dialog-bar = Activity Bar Buttons
shell-editor_toolbar-dialog-bar = Editor Toolbar Buttons
shell-activity-menu-reset = Reset to Default
shell-activity-menu-reset-key = R
shell-activity-menu-hide = Hide Activity Bar
shell-activity-menu-hide-key = H
shell-activity-overflow = More
shell-activity-label = Activity Bar
shell-toolbar-elsewhere-tab = In tab toolbar
shell-toolbar-elsewhere-activity = In activity bar
shell-toolbar-elsewhere-main = In main toolbar

# Standard message box buttons (msgbox.rs, Windows MessageBox convention). The letter after `&` is the access key.
msgbox-ok = OK
msgbox-cancel = Cancel
msgbox-yes = &Yes
msgbox-no = &No
msgbox-retry = &Retry
msgbox-ignore = &Ignore
msgbox-close = Close
msgbox-countdown_tip = Press again to run
msgbox-more = See details
msgbox-less = Hide details
msgbox-copy = Copy
msgbox-dont_ask = Don't ask again
msgbox-timeout_tip = Pressed automatically when the time runs out

# 공용 도움말 창(help_window)
shell-help-search = Search all pages
shell-help-no_match = No page matches.
shell-update_card-title = A new version is available
shell-update_card-notes = What's new
shell-update_card-update = Update
shell-update_card-later = Later
shell-update_card-later_tip = Close the card. Click the version in the title bar to open it again
shell-update_card-skip = Skip
shell-update_card-skip_tip = Do not notify about this version again
shell-update_card-skipped_tip = This version is already skipped
shell-update_card-full_notes = View Full Release Notes

# macOS app menu (first in the menu bar, mac_menu.rs)
shell-macos-about = About { $app }
shell-macos-services = Services
shell-macos-hide = Hide { $app }
shell-macos-hide_others = Hide Others
shell-macos-show_all = Show All
shell-macos-quit = Quit { $app }

# Changelog

## Unreleased

- After you sign in, the icons of Windows don't show first anymore. Spaces and loose items appear with their names and pictures from last time, and each one updates as soon as Windows has the new one. For this, “Show desktop icons” is saved as off while Desk Space runs with “Start with Windows” on, and turned on again without the icons showing. If Desk Space takes longer than 5 seconds, or closes, the icons of Windows come back.
- The log has how long each part of a start took.

## 0.5.0 — Spaces hold your desktop items

- Spaces hold desktop items now. Drop items on a Space and they are added to it, and move along with it. Drag them within a Space to change the order. Spaces that only sit behind the icons of Windows are gone.
- Spaces can hold files and folders from anywhere. They stay where they are, and the Space only refers to them.
- Spaces follow files that are renamed or moved, also while Desk Space is closed. For a missing one, you can show where it is.
- Select several items with Ctrl, Shift or a box, and drag them or open their menu together. Rename with F2 or a second click on the name.
- Undo and redo with Ctrl+Z and Ctrl+Y for items and Spaces, together with what Windows can undo with files.
- Sort the items of a Space by name, type or date.
- Each Space can have its own icon size, in Customize, for icons and for the list.
- The menu of the notification-area icon has Controls, Settings and Exit. Controls is a new window with all shortcuts and what the mouse does.
- The shortcuts to create a Space, search, hide all Spaces and make a Space of selected items can be changed in Controls.
- Customize is smaller, with one part for this Space and one for all Spaces. The color picker opens from the rainbow circle, and each part has its own reset.
- Make a new Space of the selected items with Ctrl+G.
- Optionally add New Space and Settings to the menu of the empty desktop.
- Search all items with Ctrl+Alt+F, then open one, show where it is on the desktop, or show it in File Explorer.
- Optional rules let a Space take in items by itself: by type, name, extension, what a shortcut opens, who made an app, or date. A list shows what they take before you save, and what you place by hand stays that way.
- A Space can show a folder, recent downloads, recent files, the most used apps or what was recently deleted. Its files can be moved, copied and deleted there as in File Explorer, with the menu of Windows. A Space can also hold apps.
- Rules can tell games from other apps.
- Choose a light or dark theme in Settings, or let it follow Windows. The text size and the contrast themes of Windows are used too.
- Settings shows the version below its title.
- Screen readers can read Spaces, items and all windows. More keys work on the desktop: Home, End, Shift+F10, Esc, and typing the beginning of a name.
- Save the layout to a file and load it again, also on another computer. You see what is in it before anything changes.
- An item can show in several Spaces: hold Ctrl while you drop it on another one.
- You decide the size of a Space. Items wrap to its width, and a scrollbar shows when they don't fit. Items outside of Spaces stop a Space that is moved or resized.
- Each Space can show its items as icons or as a list.
- Use the arrow keys, Enter, Delete, copy, paste and undo on items, and drag them onto folders and the Recycle Bin, and to and from other windows.
- The layout from before this is kept as `layout.v0.4.json`.
- Add a Settings window. A double-click on the icon, or opening Desk Space a second time, opens Settings.
- The header of a Space is lower, with an icon, the name, a line below it and three dots for the menu. The menu has everything about the Space, and Delete asks first. Choose another icon in Customize, or none.
- The corners of a Space are less round.
- Remove the Outline style. Spaces that used it open as Glass.
- “Start with Windows” keeps working after an update. If it is on, opening a newer version makes it start that one.
- Close when another program asks for it, such as an installer.

## 0.4.4 — Spaces stay when the wallpaper window is replaced

- Fix Spaces that could disappear until Desk Space was restarted, when another app, such as a live wallpaper app, made Windows replace its wallpaper window. The new window covered them.

## 0.4.3 — Smoother renaming

- Show the new name of a Space right away. The old one used to flash when the name box closed.
- Line the text in the name box up with the name on the header, so it doesn't move sideways.

## 0.4.2 — Color picker in the Customize panel

- Add a color picker to the Customize panel, in place of the Windows color window. It has a square for saturation and brightness, a hue bar and a hex code to read or type. It always shows the color of the Space, including the ready-made ones.
- Lay the panel out in two columns: the color of the Space on the left, and the look of all Spaces on the right. It is shorter than before, so it fits more displays at full size.
- Open the panel below or above a Space when there is no room beside it.
- The rainbow circle brings back the last color of your own while the panel is open.

## 0.4.1 — Faster drawing

- Draw Spaces faster while they are moved and resized, most of all in the Matte style.
- Redraw only the header, not the whole Space, when the menu button appears or disappears.
- Nothing looks different. See [the measurements](docs/PERFORMANCE.md).

## 0.4.0 — Rust, and Spaces behind the icons

- Rewrite the application in Rust. The .NET project, its build and its runtime notices are removed.
- Draw Spaces behind the desktop icons instead of in front of them.
- Replace the look of Spaces with three styles: Glass, a blurred copy of the wallpaper; Matte, almost solid color; and Outline, a line with the name set into it. Glass is the default.
- Add a Customize panel with a color for each Space, and a style, blur strength, tint strength and border brightness for all of them. It replaces the color submenu. The header menu now has Customize and Delete, and “Start with Windows” is in the notification-area menu.
- Open the menu of a Space with a button that shows while the pointer is on the header, instead of a right-click. The menu looks like the Customize panel.
- Rename a Space by double-clicking its header.
- Shrink the Customize panel on displays too short to fit it.
- While resizing against another Space, keep the last size that fits instead of going back to the original size.
- Read and write the same layout file as v0.3, including the fields that only older releases use. Keep the hotkeys, alignment rules, display handling and startup task.

## 0.3.11 — Windows logon startup

- Use a per-user Task Scheduler logon task for new startup registrations. Offer explicit migration from the legacy Run entry, verify the replacement before removing that entry, and attempt to restore the previous task if migration fails.
- Read and update startup settings in the background. Attempt initial Space rendering before registering the tray icon, retry tray registration if Explorer is busy, and check for the desktop more frequently during initial discovery.

## 0.3.10 — Codebase cleanup and release simplification

- Remove the historical WPF project, retired icon arrangement, growth, artwork, menu dismissal and desktop recovery algorithms, and unused Win32 helpers. Preserve the active overlay engine and existing layout JSON fields for rollback.
- Retire framework-dependent public release packaging and its obsolete signing workflow. Retain conventional .NET developer builds and Windows CI.
- Keep Native AOT as the sole public distribution; retain the four release assets, license notices, checksums, and draft-only release automation. Update SignPath preparation for the standalone executable; signing is not enabled or verified.
- Remove tests for retired behavior, retain and strengthen current overlay and persistence checks, and refresh maintainer documentation. No intended user-facing behavior or performance change.

## 0.3.9 — Native AOT and faster startup

- Compile the standalone Windows x64 executable with .NET 10 Native AOT. No separate runtime or single-file runtime extraction is required.
- Draw text with Native GDI and composite premultiplied-alpha masks using the existing GDI+ canvas. Preserve Segoe UI, existing geometry, colors, Space controls and native desktop interaction; retain the previous text path as a fallback.
- Cache font handles, text measurements and rasterized text with bounded caches. Use DPI-scaled font sizes and menu measurement.
- Use source-generated JSON metadata for the legacy recovery journal without changing its persisted format.
- Build and test the standalone Native AOT executable in the portable CI and draft-release workflow; include runtime and compiler notices, checksums and a tracked-source archive. Preserve the separate framework-dependent signing workflow.
- Remove experimental startup profiling from the production source. The measurements are in Git history. Cross-monitor dragging behavior is unchanged and remains a follow-up.

## 0.3.8 — Overlay-only architecture

- Removed native icon enumeration, COM/accessibility integration, membership tracking, automatic growth, Arrange icons, Sort by name and icon-position recovery from the active Win32 application.
- Restored direct dragging on the entire Space header, with a right-click adaptive context menu and narrow resize handles. Space interiors remain click-through; rename is available in the context menu. Removed both header buttons and border-only mode. No icon positions are read.
- Replaced grid presets with free placement, magnetic Space and monitor-edge snapping, and temporary edge, center, size and equal-gap alignment guides for nearby Spaces. Existing Space geometry is not re-snapped on startup.
- Preserved existing Space configuration files, display handling, hotkeys and colors. Removed the legacy 0.2 layout import. Monitor reconciliation moves only Space rectangles.
- Startup now requires only the native desktop window and display information, not an icon snapshot. Performance gains require Windows measurement.

## 0.3.7 — Space creation and visibility shortcuts

- Added Ctrl+Alt+N and tray-based click-and-drag Space creation with grid-snapped preview, overlap prevention, cancellation and inline naming.
- Added Ctrl+Alt+H and a tray action to temporarily hide or show all Space decorations and input surfaces without hiding native desktop icons.
- Removed the native controls window; the tray menu now includes startup and a Recovery submenu for legacy layout import and original icon positions.
- Retained native desktop interaction, layout persistence and existing per-Space controls.

## 0.3.6 — Notification-area context menu

- Added Clear Spaces and Open Layout folder to the tray menu.
- Removed the controls entry from the tray context menu; double-click still opens the controls window.
- Clear Spaces requires confirmation and is disabled when there are no Spaces.
- See [PR #4](https://github.com/TR3P/DeskSpace/pull/4).

## 0.3.5 — Cross-monitor drag hotfix

- Updated Space dragging across monitor edges, including negative coordinates and mixed DPI.
- Retained grid snapping, overlap rules and native icon membership behavior.
- See [PR #2](https://github.com/TR3P/DeskSpace/pull/2).

## 0.3.4 — first public preview candidate

- Native-first Windows 11 desktop organization: existing Explorer icons remain native.
- Named, movable and resizable Spaces, grid-aware icon arrangement, per-Space colors and border-only mode.
- Multi-monitor handling, startup toggle and local layout persistence.
- Optimized Win32/GDI+ implementation with a framework-dependent .NET 10 build; previous WPF source remains available for reference.
- Open-source repository documentation, Windows CI, release packaging and optional signing infrastructure.

The above describes the supplied 0.3.4 source and release preparation, not a claim of new runtime bug fixes or of completed Windows interactive validation.

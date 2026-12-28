# Windows manual release checklist

Use disposable shortcuts and back up `%LOCALAPPDATA%\DeskSpace\Native` before updating. The automated tests cover the layout file, placement rules and drawing. They do not cover Windows layering, keyboard or mouse behavior.

## Upgrading

- Exit v0.3.11, copy its layout aside, then open the new executable. Names, places, colors and displays must match, and Spaces must look the same apart from sitting behind the icons.
- Go back to v0.3.11 with the new layout file. It must open.
- Restart the app and Windows, and check that the layout stays.

## Spaces and icons

- Spaces appear behind the icons, with zero, few and many icons, and after changing the wallpaper, its fit, and Windows' “Show desktop icons”. Hidden icons also hide Spaces.
- Inside a Space, click, double-click, right-click, rectangle-select and drag shortcuts. Windows must handle all of it. Moving or resizing a Space must never move an icon.
- Drag the header, all edges and all corners. The edge under the pointer lights up. Spaces snap within 8 DIPs to displays and to Spaces within 128 DIPs, show guides, and never overlap. Guides disappear when the drag ends.
- Double-click a header to rename. Enter and a click elsewhere save, Esc cancels, and an empty name keeps the old one. Try long and non-English names.
- Right-click a header, also near the edges of the display: Rename, Customize and Delete.

## Customize panel

- It opens beside the Space and stays on its display. Every control changes the real Space at once. Try light and dark mode, 100% to 200% scaling, Tab, arrows, Space and Esc.
- Tint strength and border brightness are off for Classic. Tint strength is also off for Glass without a color.
- “Use for all Spaces” changes all of them. Turning it off before closing the panel brings the other looks back. New Spaces get the shared look.
- A click elsewhere closes the panel, but the Windows color picker does not.

## Creating and hiding

- Press Ctrl+Alt+N and draw in every direction on each display. A click, a thin drag, an overlap, Esc, a right-click and Alt+Tab must create nothing and leave nothing behind.
- Press Ctrl+Alt+H repeatedly. Creating a Space while hidden shows all of them.
- Reserve each hotkey in another app first. The other hotkey and the notification-area menu must still work.

## Displays and Explorer

- Test mixed scaling, displays left of or above the main one, moving Spaces between displays, Win+D, changing resolution, and disconnecting and reconnecting a display. Spaces return to their old places.
- Restart Explorer. Spaces and the notification-area icon come back.
- Leave another app open above the desktop. It must never be covered by a Space or a guide.

## Startup

- Turn on “Start with Windows”. The task `DeskSpace-<user SID>` points to the exact executable with `--startup`, at priority 4. Restart Windows and check that Spaces appear. Turn it off and check that the task is gone.
- With a v0.3.10 Run entry, choose “Migrate startup to Task Scheduler”. The old entry is removed only once the task exists.
- Opening the executable a second time opens the menu of the running copy.

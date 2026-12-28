# Windows manual release checklist

Use disposable shortcuts and back up `%LOCALAPPDATA%\DeskSpace\Native` before updating. The automated tests cover the layout file, placement rules and drawing. They do not cover Windows layering, keyboard or mouse behavior.

## Upgrading

- Exit v0.3.11, copy its layout aside, then open the new executable. Names, places, colors and displays must match, and Spaces must appear as Glass.
- Go back to v0.3.11 with the new layout file. It must open.
- Restart the app and Windows, and check that the layout stays.

## Spaces and icons

- Spaces appear behind the icons, with zero, few and many icons, and after changing the wallpaper, its fit, and Windows' “Show desktop icons”. Hidden icons also hide Spaces.
- Inside a Space, click, double-click, right-click, rectangle-select and drag shortcuts. Windows must handle all of it. Moving or resizing a Space must never move an icon.
- Drag the header, all edges and all corners. The edge under the pointer lights up. Spaces snap within 8 DIPs to displays and to Spaces within 128 DIPs, show guides, and never overlap. Guides disappear when the drag ends.
- Double-click a header to rename. Enter and a click elsewhere save, Esc cancels, and an empty name keeps the old one. Try long and non-English names.
- Right-click a header, also near the edges of the display. The menu has Customize and Delete, and stays on the display. Try the arrow keys, Enter and Esc. A click elsewhere closes it.
- Point at a header. A button with three dots shows, long names make room for it, and it is gone when the pointer leaves. A click opens the menu below it, and a second click closes the menu. Dragging the button must not move the Space. Spaces narrower than 80 DIPs have no button.

## Customize panel

- It opens beside the Space and stays on its display. Every control changes the real Space at once. Try light and dark mode, 100% to 200% scaling, Tab, arrows, Space and Esc.
- The color changes only one Space. The style and sliders change all of them, and new Spaces too.
- Check Glass, Matte and Outline on a light, a dark and a busy wallpaper. Names must stay readable. The wallpaper inside an Outline must line up with the desktop.
- Drag the blur slider from 0% to 100% on a large display. The Spaces must follow without a long delay.
- All sliders are off for Outline, and border brightness is off for Matte.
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

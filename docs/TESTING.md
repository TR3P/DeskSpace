# Windows manual release checklist

Use disposable shortcuts and back up `%LOCALAPPDATA%\DeskSpace\Native` before updating. The automated tests cover the layout file, placement rules and drawing. They do not cover Windows layering, keyboard or mouse behavior.

## Upgrading

- Exit v0.3.11, copy its layout aside, then open the new executable. Names, places, colors and displays must match, and Spaces must appear as Glass.
- Go back to v0.3.11 with the new layout file. It must open.
- Restart the app and Windows, and check that the layout stays.

## Spaces and icons

- Spaces appear with their items, with zero, few and many icons, and after changing the wallpaper, its fit, and Windows' “Show desktop icons”. Hidden icons also hide Spaces.
- Inside a Space, click, double-click, right-click, rectangle-select and drag shortcuts. Moving or resizing a Space must never move an item outside of it.
- Drag the header, all edges and all corners. The edge under the pointer lights up. Spaces snap within 8 DIPs to displays and to Spaces within 128 DIPs, show guides, and never overlap. Guides disappear when the drag ends.
- Double-click a header to rename. Enter and a click elsewhere save, Esc cancels, and an empty name keeps the old one. Try long and non-English names.
- Point at a header. Three dots show, long names make room for them, and they are gone when the pointer leaves. A click on them and a right-click on the header open the menu of the Space. Delete asks first, and only Yes deletes. Dragging the button moves the Space and does nothing else.

## Items

- Start with a layout of 0.4.4 that only used Overlay, and draw a new Space around items. The items are added to it.
- Drag files, folders and a drive from File Explorer onto a Space. They stay where they are. Open them, move them to another Space, take them out with the menu, with Delete, and by dragging them to the empty desktop. Drop them on a folder and in a window: they are copied. Try each with throwaway files, and compare the folders before and after.
- Rename and move such a file, the folder it is in, and the folder above, with Desk Space running and closed: the Space follows. Delete it: it is paler and keeps its place. Put it back, or choose **Find it...** in its menu. Save it with an app like Word. Unplug a drive that has some, and connect it again.
- Undo and redo each: moving one and several items, order, moving and resizing a Space, its name and color, a new and a deleted Space, a file from elsewhere. Then delete a file in between: Ctrl+Z goes back in the order that it was done.
- Sort by name, type and date. Add, rename and change files. Drag one to another place: the sorting ends. Undo that.
- Every icon size, also in a Space with a list, a scrollbar, and while renaming.
- Exit and start again, also while a menu, a question, a search or the box for a name is open, during a drag, and right after moving something. The program ends each time, Windows' icons come back, and nothing has moved after.
- Ctrl+G with one and several items, on a full desktop, with items from two Spaces, and with files from other folders. Undo it.
- Turn on the entry in the menu of the desktop, use both of its commands with the app running and closed, and turn it off.
- Search with Ctrl+Alt+F from the desktop and from other apps, also full-screen ones. Open, show and reveal loose items, items in hidden Spaces, files from other folders and missing ones. Use the keyboard, the mouse and the wheel, with both themes.
- Give a Space rules, with every kind of condition, all or any of them, and other folders. Untick items, save, and undo it. Create, rename and download files that fit. Take items out by hand, restart, and check that they stay out. Two Spaces that want the same item follow their order. Without rules, nothing sorts itself.
- Let a Space show a folder, change files in it with Explorer and with other apps, rename the folder and one above it, and disconnect its drive. Also try recent downloads, recent files and used apps.
- Use copies of files for this. In such a Space, drag files to the desktop, another folder Space, a folder and a window of Explorer, also with Ctrl, and press Ctrl+Z after each. Delete with the key, the menu and the Recycle Bin, also several at once, and press Ctrl+Z. Shift+Delete must ask. An app must never be deleted.
- Show Recently deleted. Restore from the menu and by dragging. Delete one there: Windows must ask first.
- With games of several launchers, check the condition “Type is Game”.
- Rename such a file with F2, with a second click on its name, and from its menu, in both views. Try Esc, a click elsewhere, a name that is taken, another extension, and undo.
- Drag an item over a Space, also over its header, its items and its scrollbar: it goes to the end. Try Esc, a quick flick, and several items.
- Drag items within a Space: the others make room, and the order stays after a restart. Try several, the last place, and holding them near the top and bottom edge while the Space scrolls.
- Fill a Space until the scrollbar shows. Try the wheel, the thumb and a click beside it, clicks on items that are cut off, and making the Space larger while it is scrolled to the end.
- Move and resize a Space into items outside of Spaces from each side, slowly and in one flick. It stops, slides along, and never covers one.
- Change a Space to the list and back, rename there, and restart. Click the three dots: the menu opens below them, and a second click closes it. Try every icon by the name, and a very narrow Space.
- Use the arrow keys, also with Shift and in a Space that scrolls, then Enter, Delete, Ctrl+Z, Ctrl+C and Ctrl+V. Delete without a selection does nothing. Keys go to other apps as soon as they are in front. Keys that are pressed right after a change, while Explorer is busy, aren't lost, and Shift isn't taken for held after it was released.
- With throwaway files, drop items on a folder, the Recycle Bin and an app, loose and in a Space, one and several, with Ctrl, and undo it. Drag items to a File Explorer window and back without letting go. Drag files from there to the desktop, into a Space and onto a folder, also with the right button.
- Select items with a click, Ctrl, Shift and a box over the empty desktop, loose and in Spaces. Drag several into a Space and out of it. Try Esc, and the menu of several.
- Rename with F2, and with a second click on the name after a pause. A quick second click opens the item, and a click on the picture doesn't rename. Click elsewhere while the name box is open: the name is saved.
- Move the Space quickly, also to a display with another scale, and resize it from each side. Items move as one with the glass, and wrap to its width.
- Double-click and right-click files, folders, shortcuts and the Recycle Bin, loose and in a Space. The Windows 11 menu opens as fast as without Desk Space, also with "Show more options". Rename and delete with it. The empty desktop keeps its own menu.
- Create, rename and delete files on the desktop from another window. Change the icon size with the menu of the desktop, and the display scale.
- Compare the names of items with Explorer’s own, with “Use drop shadows for icon labels on the desktop” on and off, at 100% to 200% scaling. They look the same.
- Point at the empty part of a Space: the three dots show, and a right-click opens the menu of the desktop. Drop a file from a folder window there.
- End Desk Space in Task Manager, restart Explorer, exit from the menu, and unplug a display. Windows' icons, or the items, must be there each time.
- With 100 items, look at the memory in Task Manager, and that Desk Space uses no processor time while nothing happens.

## Themes, text and screen readers

- Choose each theme in Settings, with light and dark mode of Windows, and change the text size of Windows. Every window, the Spaces and the names of items follow at once, and nothing is cut off.
- Turn on each contrast theme of Windows and off again while Desk Space runs, also with each of its windows open.
- With Narrator: the items and Spaces, all windows, the search and its results. Select, open and use the menu with the keyboard alone.
- Home, End, Shift+F10, the menu key, Esc, and typing a name, loose and in Spaces, also in one that scrolls.

## Layout in a file

- Save the layout, change Spaces and items, and load it: everything is as it was. The one before is in the layout folder, and can be loaded too.
- Load it with another arrangement of displays, for another user, and with files that are gone. The picture shows where the Spaces go, and what is missing.
- Load a layout of an older release, one that is damaged, and any other JSON file. Nothing changes before you choose to load it.

## Customize panel

- It opens beside the Space, or below or above it if there is no room, and stays on its display. Every control changes the real Space at once. Try light and dark mode, 100% to 200% scaling, Tab, arrows, Space and Esc.
- What is under This Space changes only one Space. All Spaces changes all of them, and new Spaces too. Each reset leaves the other part alone.
- The rainbow circle opens the color picker and the panel grows. Near the bottom of a display it moves up, so that all of it shows. Another circle closes the picker.
- Check Glass and Matte on a light, a dark and a busy wallpaper. Names must stay readable.
- Drag the blur slider from 0% to 100% on a large display. The Spaces must follow without a long delay.
- Border brightness is off for Matte.
- Drag in the color square and the hue bar, also past their edges. Click each ready-made color: the markers and the hex code follow. With no color, the code reads “No color” and the markers are gone.
- Click the hex code and type or paste one, with and without #. The Space changes at the sixth digit. Enter, Tab and a click elsewhere keep the color, Esc brings the old one back, and a bad code changes nothing. Check the text box in light and dark mode at 100% to 200% scaling.
- A click elsewhere closes the panel and keeps the color.

## Creating and hiding

- Press Ctrl+Alt+N and draw in every direction on each display. A click, a thin drag, an overlap, Esc, a right-click and Alt+Tab must create nothing and leave nothing behind.
- Press Ctrl+Alt+H repeatedly. Creating a Space while hidden shows all of them.
- Reserve each hotkey in another app first. The others and the buttons in Controls must still work, and Controls tells which one is taken.
- Change each shortcut in Controls: the new keys work at once and after a restart, and the old ones don't. Try keys that another shortcut, another app or Windows has, too few keys, Esc, Backspace, Tab, a click elsewhere, and closing the window. After each, the shortcuts work again. Restore one and all of them. The menu of an item from another folder shows the current one for New Space from selection.

## Several Spaces

- Drop an item on another Space with Ctrl. Rename it, take it out of the second one, drag it out, and undo each. Delete the Space that had it first: it stays in the other.
- Open a layout of the last release, change something, and open the result with that release again. Nothing is lost.

## Settings and Controls

- Open both from the icon's menu, and Settings with a double-click on the icon and with a second copy. Only one is open at a time. Use each control with the mouse and the keyboard. Esc closes it, a click elsewhere doesn't.
- Check it in light and dark mode, at 100% to 200% scaling, and while it moves to a display with another scale.

## Displays and Explorer

- Test mixed scaling, displays left of or above the main one, moving Spaces between displays, Win+D, changing resolution, and disconnecting and reconnecting a display. Spaces return to their old places.
- With Spaces showing, start and exit another app that draws behind the icons, such as DeskTiles or a live wallpaper app. The Spaces are back within a second.
- Restart Explorer. Spaces and the notification-area icon come back.
- Leave another app open above the desktop. It must never be covered by a Space or a guide.

## Startup

- Turn on “Start with Windows”. The task `DeskSpace-<user SID>` points to the exact executable with `--startup`, at priority 4. Restart Windows and check that Spaces appear. Turn it off and check that the task is gone.
- With it on, restart Windows, sign out and in, and turn the power off without shutting down. At the next sign-in, the icons of Windows never show, and Spaces and loose items appear with their pictures. Change, add and delete files while Desk Space is closed: the items are right a moment later. `diagnostics.log` has the times, in the line “Seconds from the start”.
- With it on, exit Desk Space and sign in again with the startup task disabled: the icons of Windows are there. End both Desk Space processes at once instead: the desktop is empty at the next sign-in, and **View** > **Show desktop icons** brings them back.
- Turn **Show desktop icons** off and on in the menu of the desktop, and restart after each: it stays as you left it.
- With it on, open a newer version under another file name, with the old file still there and with it deleted. The task points to the newer one. Opening an older version, or a copy of the same one, doesn't change it, and it stays off if it was off.
- With a v0.3.10 Run entry, choose “Update” next to “Update the startup entry” in Settings. The old entry is removed only once the task exists.
- Opening the executable a second time opens the settings of the running copy, in front of other windows.

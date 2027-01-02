# Desk Space

A lightweight visual desktop organizer for Windows 11. Create named Spaces that hold your desktop items, and files from anywhere else.

<img width="661" height="1182" alt="Three Spaces on a Windows 11 desktop: Games, Launchers and Recently Deleted" src="docs/screenshot.png" />


## Features

- Draw, rename, move and resize Spaces, or temporarily hide all Spaces with a hotkey.
- Give each Space a color, and pick one style for all of them: frosted **Glass** or calm **Matte**.
- Drop desktop items on a Space, and they move along with it. Drop files and folders from anywhere else, and they stay where they are.
- Let a Space show a folder, recent downloads, recent files, your most used apps or what was recently deleted.
- Search all items with a hotkey, and open, show or find them in File Explorer.
- Optionally, set rules for what a Space takes in by itself.
- Undo and redo, sort, and show items as icons or a list, in a light or dark theme.
- Save the layout to a file, and load it again.
- Work across multiple monitors with free placement, magnetic alignment and temporary guides.
- Keep native Windows drag-and-drop and desktop context menus.
- Optionally start Desk Space with Windows.

Desk Space is a public preview. The current source version is v0.5.0. It is written in Rust and uses Win32 directly. Releases up to v0.3.11 were written in C#, and their source is in Git history.

## Download and run

Download the standalone Windows x64 **DeskSpace.exe** from the project's [Releases](../../releases) and double-click it. It is a single file, and needs no installation or runtime. Save it to a permanent folder before you turn on startup. Exit the existing Desk Space version before opening a new one.

Verify release checksums and download only from the trusted repository. Unsigned previews may display SmartScreen warnings. See the [code signing policy](CODE_SIGNING.md).

## Use

| To | Do this |
| --- | --- |
| Create a Space | Press **Ctrl+Alt+N**, then click and drag on the display under your pointer. Esc or a right-click cancels. |
| Make a Space of items | Select them, then press **Ctrl+G**. The new Space goes next to them. |
| Move | Drag the header. |
| Resize | Drag an edge or corner. |
| Rename | Double-click the header. Enter saves and Esc cancels. |
| Change the look | Click the three dots on the header and choose **Customize**. |
| Delete | Choose **Delete Space** in the same menu, and confirm. Your files and icons stay where they are. |
| Search all items | Press **Ctrl+Alt+F** and type a part of the name. Enter opens the item, **Ctrl+Enter** shows it on the desktop, and **Shift+Enter** shows it in File Explorer. It finds loose items and those in every Space, also in hidden ones. |
| Let a Space fill itself | Right-click its header and choose **Rules**. See below. |
| Hide or show all Spaces | Press **Ctrl+Alt+H**. Hiding is temporary, and creating a Space shows them all again. |

Right-click the notification-area icon for **Controls**, **Settings** and **Exit**.

- **Controls** lists the shortcuts and what the mouse does, with buttons to create a Space, search and hide the Spaces. The first four shortcuts can be changed: click one and press the new keys. Esc cancels, and Backspace leaves it without keys. Desk Space tells you if another shortcut or another app has them. **Restore default shortcuts** brings back the ones in the table above.
- **Settings** has Delete all Spaces, Start with Windows and the layout folder. A double-click on the icon, or opening Desk Space a second time, opens it too. **Show in the desktop's menu** adds New Space and Settings to the menu that opens with a right-click on the empty desktop, under Show more options. Turn it off again before you delete the app.
- **Settings** also has the **theme**, light or dark. It follows Windows until you choose one. The size of text always follows Windows. The contrast themes of Windows always win.
- **Layout in a file** in Settings saves where your Spaces and items are, with the rules and looks. **Load...** shows a picture of a saved layout first, and which items aren't on this computer. The file has the names and folders of your items, but not the files. What you had before loading is kept in the layout folder, as “Before loading” with the date.
- **Exit** closes Desk Space, and Windows shows its own icons again. Everything is where it was when you open it the next time.

**Customize** opens a panel beside the Space, and each change shows on the desktop at once.

- **This Space** has its icon, color and icon size. For the color, click a ready-made one, or click the rainbow circle to make your own with the square, the hue bar or a hex code.
- **All Spaces** has the style, blur strength, tint strength and border brightness, which every Space shares. Matte has no border, so it doesn't use that slider.
- Each part has its own **Reset**, which leaves the other one alone. The one for all Spaces puts the sliders back and keeps the style.

### Items

Desk Space hides the icons of Windows and draws every desktop item itself, so the items in a Space move with it. No file is moved. Windows settings stay as they are, except for what you turn on yourself: the entry in the desktop's menu, and Start with Windows, which also saves **Show desktop icons** as off while Desk Space runs. That way, Windows doesn't show its icons before your Spaces at the next start.

- Drag one or more items over a Space and let go. They go to the end of it, or to their place if it is sorted. Press Esc to call it off.
- Drag items within their Space to change the order. The others make room. Drag them out to put them back on the desktop.
- You decide the size of a Space. Items follow each other and wrap to its width, and a scrollbar shows when they don't fit. Turn the wheel, or drag the scrollbar.
- Items that are not in a Space keep Spaces away. A Space stops at them when you move or resize it, and slides along them, so you can steer it around.
- Click the three dots on the header for the menu of a Space, or right-click the header. **List view** shows names in a list instead of icons. **Sort by** keeps its items in order of name, type or date, also new ones. It starts as your own order, and goes back to that when you drag an item to another place in the Space.
- **Customize** also has the size of the icons in a Space, for icons and for the list, and the small icon before its name.
- Click an item to select it. Ctrl+click adds or removes one, Shift+click selects a range, and a box drawn over the empty desktop selects what is in it. Selected items move together.
- Double-click an item to open it. A right-click opens the same Windows menu as always, for all selected items.
- To rename an item, press F2, or select it and click its name again after a short pause.
- With the keyboard: type the beginning of a name to go to that item, Home and End go to the first and last one, **Shift+F10** or the menu key opens the menu, and Esc clears the selection.
- To reach the menu of a Space without the mouse, press Ctrl+Alt+F, type its name, and press Enter.
- The arrow keys, Enter, Delete, Ctrl+A, and copying, pasting and undoing work as usual while the desktop is in front.
- Drop items on a folder, the Recycle Bin or an app to move or open them, like in Windows. In their own Space, drop them on the middle of it, since the sides change the order.
- Drag items to other windows, and files from there to the desktop or onto an item.
- **Files from other folders** can be in a Space too. Drag them from File Explorer onto it. They stay in their folder, and the Space only refers to them. Hold Ctrl or Shift to copy or move them to the desktop instead, like in Windows.
- A right-click on such a file opens the older Windows menu, with **Remove from Space**, **Show in File Explorer** and **Delete original file**. The Delete key only takes it out of the Space. Dropped on a folder or another window, it is copied, never moved. Dropped on the empty desktop, it asks whether to create a shortcut there.
- When a file in a Space is renamed or moved elsewhere on its drive, the Space follows it, also if that happened while Desk Space was closed. On most USB sticks it only follows what you do in File Explorer while Desk Space runs, and on other computers it cannot.
- A file that is missing, for example because it was deleted or its drive is disconnected, keeps its place and is shown paler. Right-click it for **Find it...**, if you know where it is.
- **Ctrl+Z undoes and Ctrl+Y repeats** what you did on the desktop: moving items and changing their order, moving, resizing, renaming, coloring, creating and deleting Spaces, and adding or taking out files. Changes to files themselves, such as deleting one, are undone by Windows, in the same order. The list starts over when Desk Space restarts.
- Items that you draw a new Space around are added to it.
- Deleting a Space leaves its items on the desktop.
- The icons of Windows return when you exit. A second small Desk Space process brings them back if the app crashes, or if it takes more than 5 seconds to show your items.
- If the desktop is empty after you sign in, Desk Space didn't start. Open it, or right-click the desktop and choose **View** > **Show desktop icons**.

Spaces snap to display edges and to Spaces within 128 device-independent pixels, once they are 8 pixels away. Temporary guides show aligned edges and centers, equal widths and heights, and equal gaps. Spaces can't overlap.

### Rules

Nothing sorts itself unless you ask for it. Right-click the header of a Space and choose **Rules** to let it take in items by itself.

- Conditions are about the type, name, extension, what a shortcut opens, who made an app, or when a file was changed or created. A name can have `*` and `?` in it, and commas between several.
- The list on the right shows what fits now. Untick what you don't want there. Nothing happens until you save.
- It looks at the desktop, and at other folders only if you add them. Files from those stay in their folder, and new ones show up within a minute.
- What you put into a Space, or take out of one, stays that way. No rules move it again.
- If several Spaces want an item, “This one goes first” decides. Otherwise the older Space gets it.
- One Ctrl+Z takes back what saving the rules did. Items that come later are not a step of their own.

### One item in several Spaces

Hold **Ctrl** while you drop an item on another Space, and it shows in both. There is still only one file.

- **Delete** or **Remove from Space** in the second Space takes it out of that one only.
- Dragging it out onto the desktop takes it out of all of them.
- In the second Space, such items come after its own.

### Folders and recent files

Right-click the header of a Space and choose **Show**:

- **A folder** shows the files of any folder on the computer, and follows changes in it within a few seconds. Up to 500 files show.
- **Recent downloads**, **Recent files** and **Most used apps** keep themselves up to date. The last two come from lists that Windows keeps. If those are turned off in Windows, nothing shows.
- **Recently deleted** shows what is in the Recycle Bin, the newest first. Up to 50 files show. Drag one out, or choose **Restore** in its menu, to get it back.
- Such a Space can also show only documents, pictures, music and videos, or folders.

You control these files as in File Explorer:

- Drag them to the desktop, to another Space that shows a folder, or onto a folder or window, and they move there. Hold Ctrl to copy. To another drive, Windows copies. Files that you drop on a Space that shows a folder go into that folder.
- Delete, or dragging to the Recycle Bin, deletes them. Ctrl+Z brings them back. Shift+Delete deletes for good, and Windows asks first.
- A right-click opens the menu of Windows, without anything from Desk Space. It is the older menu, as Windows has no dependable way to open the newer one for these files.
- Drop one on a Space that doesn't show a folder, and it stays where it is and shows in both.

Apps in **Most used apps** can't be moved or deleted this way. Dragged to the desktop, they make a shortcut.

## Updates and removal

Exit Desk Space from its notification-area menu before replacing the file with a newer release. “Start with Windows” follows when you open the newer version, if it was on. Turn it off before you remove Desk Space, and exit the app, so that Windows shows its icons again. To uninstall, delete the executable. Also turn off **Show in the desktop's menu**, if it is on. Settings are stored under `%LOCALAPPDATA%\DeskSpace`; back them up before removing them.

Layouts of older releases open with the same names, places and colors. Desktop items that are on a Space are added to it, and the layout from before is kept as `layout.v0.4.json`. v0.4 releases can open the layout again, but don’t show the items in Spaces.

If an older release set up startup without Task Scheduler, choose **Update** next to “Update the startup entry” in Settings.

## Requirements and limitations

- Windows 11, x64, with the normal Explorer desktop. Alternative shells are not supported.
- Desktop items can't be dragged with the right button, which in Windows asks whether to copy or move. Hold Ctrl or Shift while you drop them on a folder instead.
- Spaces are drawn over a still copy of your wallpaper. Animated wallpapers don't show through them.
- When a display is disconnected, its Spaces move to another one if there is room, and return when it is back.
- Screen readers can read the Spaces, their items and every window of Desk Space. So far that was only checked automatically. Some things need the mouse, such as moving and resizing a Space.
- If Spaces don't show, `diagnostics.log` in the layout folder lists what Desk Space tried.

## Build from source

Install Git, PowerShell, [Rust](https://rustup.rs) and the Visual Studio C++ build tools on Windows.

```powershell
./build.ps1
```

This runs the tests and builds `artifacts/win-x64/DeskSpace.exe`. `cargo test --lib` runs the layout, placement and drawing tests on any system. For the release files, run `./scripts/Build-Portable.ps1`. See [Releasing](docs/RELEASING.md).

## Project information

- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Privacy](PRIVACY.md)
- [Security](SECURITY.md)
- [Code signing policy](CODE_SIGNING.md)
- [License](LICENSE) — MIT

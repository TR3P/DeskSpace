# Desk Space

A lightweight visual desktop organizer for Windows 11. Create named Spaces that hold your desktop items, and files from anywhere else.

<img width="813" height="987" alt="image" src="https://github.com/user-attachments/assets/90907b16-e25e-422b-ab82-8f10aaab5b94" />


## Features

- Draw, rename, move and resize Spaces, or temporarily hide all Spaces with a hotkey.
- Give each Space a color, and pick one style for all of them: frosted **Glass** or calm **Matte**.
- Drop desktop items on a Space, and they move along with it. Drop files and folders from anywhere else, and they stay where they are.
- Work across multiple monitors with free placement, magnetic alignment and temporary guides.
- Keep native Windows drag-and-drop and desktop context menus.
- Optionally start Desk Space with Windows.

Desk Space is a public preview. The current source version is v0.4.4. It is written in Rust and uses Win32 directly. Releases up to v0.3.11 were written in C#, and their source is in Git history.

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
| Change the look | Point at the header and click the pencil. |
| Delete | Click the red trash can next to it, and confirm. Your files and icons stay where they are. |
| Turn Desk Space off or on | Right-click the notification-area icon, or use Settings. While it is off, Windows shows its own icons and there are no Spaces. Everything is where it was when you turn it on again. |
| Search all items | Press **Ctrl+Alt+F** and type a part of the name. Enter opens the item, **Ctrl+Enter** shows it on the desktop, and **Shift+Enter** shows it in File Explorer. It finds loose items and those in every Space, also in hidden or collapsed ones. |
| Let a Space fill itself | Right-click its header and choose **Rules**. See below. |
| Change the profile | Press **Ctrl+Alt+P** and then its number, or right-click the notification-area icon. See below. |
| Hide or show all Spaces | Press **Ctrl+Alt+H**. Hiding is temporary, and creating a Space shows them all again. |

**Settings** has everything else: both hotkey actions in case another app has reserved a hotkey, Delete all Spaces, Start with Windows and the layout folder. Double-click the notification-area icon, choose Settings in its menu, or open Desk Space a second time. The menu also creates, hides and shows Spaces, and has Exit. **Show in the desktop's menu** adds New Space and Settings to the menu that opens with a right-click on the empty desktop, under Show more options. Turn it off again before you delete the app.

**Customize** opens a panel beside the Space, and each change shows on the desktop at once. The color, opacity and icon size belong to that Space. For the color, click a ready-made one, or make your own with the square, the hue bar or a hex code. The style, blur strength, tint strength and border brightness are shared by all Spaces. Matte has no border, so it doesn't use that slider. **Reset** removes the color of that Space and puts the sliders back.

### Items

Desk Space hides the icons of Windows and draws every desktop item itself, so the items in a Space move with it. No file is moved. Windows settings stay as they are, except for what you turn on yourself: Start with Windows and the entry in the desktop's menu.

- Drag one or more items over a Space and let go. They go to the end of it, or to their place if it is sorted. Press Esc to call it off.
- Drag items within their Space to change the order. The others make room. Drag them out to put them back on the desktop.
- You decide the size of a Space. Items follow each other and wrap to its width, and a scrollbar shows when they don't fit. Turn the wheel, or drag the scrollbar.
- Items that are not in a Space keep Spaces away. A Space stops at them when you move or resize it, and slides along them, so you can steer it around.
- **Collapse** a Space to its header with the button that has an arrow, and open it again the same way. Its whole place stays free meanwhile, so nothing is in the way when it opens. Items that you drop on its header go into it.
- Right-click the header for the menu of a Space. **Lock position and size** keeps it from being moved by accident. **Sort by** keeps its items in order of name, type or date, also new ones. It starts as your own order, and goes back to that when you drag an item to another place in the Space.
- **Opacity** and **icon size** are set for each Space in Customize. With an opacity of 0%, only the items and the name show on your wallpaper.
- Five buttons show while the pointer is anywhere in a Space: **Search**, **List view** or **Icon view**, Collapse, Customize and Delete. Search shows only the items of that Space with the text in their name, as you type. Enter keeps it that way, and Esc or another click on the button shows everything again. Each Space remembers its own view.
- Click an item to select it. Ctrl+click adds or removes one, Shift+click selects a range, and a box drawn over the empty desktop selects what is in it. Selected items move together.
- Double-click an item to open it. A right-click opens the same Windows menu as always, for all selected items.
- To rename an item, press F2, or select it and click its name again after a short pause.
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
- The icons of Windows return when you exit. A second small Desk Space process brings them back if the app crashes.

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

Hold **Ctrl** while you drop an item on another Space, and it shows in both. Or select it, right-click the other Space's header and choose **Also show the selected items here**. There is still only one file.

- **Delete** or **Remove from Space** in the second Space takes it out of that one only.
- Dragging it out onto the desktop takes it out of all of them.
- In the second Space, such items come after its own.

### Tabs

Right-click a Space's header and choose **Tabs** to put it together with another one, in the same place. Click a tab to see its Space, or hold a dragged item over it until it opens. They move, change size and collapse together. The same menu takes them apart.

### Profiles

A profile is another arrangement of the same desktop, for example for work or for games. Press **Ctrl+Alt+P** and choose **Edit profiles** to make one.

- Each profile has its own places for Spaces and items, and shows only the Spaces that you tick. What is in a Space is the same in all of them.
- **Everything** is always there, and shows all Spaces and items.
- When a Space doesn't show, its desktop items are outside of Spaces meanwhile. Untick “Items outside of Spaces” to hide those too. A **clean** profile starts with nothing at all.
- A new Space shows in the profile you made it in, and in Everything. Right-click its header for **Hide in this profile**.
- A profile can be used by itself while an app is open. When you close the app, the one before comes back.
- Choose which profile Desk Space starts with at the bottom of the window.
- Undo and redo are separate for each profile. Deleting a Space deletes it from all of them.

### Folders, recent files and web links

Right-click the header of a Space and choose **Show**:

- **A folder** shows the files of any folder on the computer, and follows changes in it within a few seconds. Up to 500 files show.
- **Recent downloads**, **Recent files** and **Most used apps** keep themselves up to date. The last two come from lists that Windows keeps. If those are turned off in Windows, nothing shows.
- Such a Space can also show only documents, pictures, music and videos, or folders.

Files that show this way are not moved. One that is on the desktop stays there too. **Hide in this Space** in the menu of a file, or Delete, only leaves it out here. **Keep in this Space** makes it an item of the Space, even after it is gone from the list. If you drop files on a Space that shows a folder, it asks whether to move or copy them to the folder, or only show them in the Space.

**Add web link...** in the same menu puts the address of a web page in a Space.

### Suggestions

- **Suggest places for loose items**, in the menu of the notification-area icon, looks for a Space that fits each of them: one that already holds most items of that sort, or one with a name for it, such as Games or Documents. A small card asks. Nothing moves until you agree.
- **Suggest a Space for new items**, in Settings, does the same when something new appears on the desktop. It is off at first. The card goes away by itself, and stays away while an app fills the screen.
- “Leave on desktop” is remembered. “Make a rule” opens the rules of that Space.
- Games are recognized on this computer alone, from what Windows and the launchers noted here. Others count as apps, and a rule can name them.

## Updates and removal

Exit Desk Space from its notification-area menu before replacing the file with a newer release. “Start with Windows” follows when you open the newer version, if it was on. Turn it off before you remove Desk Space. To uninstall, delete the executable. Settings are stored under `%LOCALAPPDATA%\DeskSpace`; back them up before removing them.

v0.4.0 opens the layout of v0.3 releases, with the same names, places and colors, and shows its Spaces as Glass. An older release can open the layout again, in its own look, but forgets the style and slider settings when it saves.

If an older release set up startup without Task Scheduler, choose **Update** next to “Update the startup entry” in Settings.

## Requirements and limitations

- Windows 11, x64, with the normal Explorer desktop. Alternative shells are not supported.
- Spaces are drawn over a still copy of your wallpaper. Animated wallpapers don't show through them.
- When a display is disconnected, its Spaces move to another one if there is room, and return when it is back.
- The panel and Space controls may have accessibility limitations. The Customize panel works with the keyboard, but not with screen readers.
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

# Desk Space

A lightweight visual desktop organizer for Windows 11. Create named Spaces around your desktop icons, or let the Spaces hold them.

<img width="813" height="987" alt="image" src="https://github.com/user-attachments/assets/90907b16-e25e-422b-ab82-8f10aaab5b94" />


## Features

- Draw, rename, move and resize Spaces, or temporarily hide all Spaces with a hotkey.
- Give each Space a color, and pick one style for all of them: frosted **Glass** or calm **Matte**.
- Choose **Overlay**, where Spaces sit behind the icons of Windows, or **Containers**, where Spaces hold desktop items that move along with them.
- Work across multiple monitors with free placement, magnetic alignment and temporary guides.
- Keep native Windows icons, drag-and-drop and desktop context menus.
- Optionally start Desk Space with Windows.

Desk Space is a public preview. The current source version is v0.4.4. It is written in Rust and uses Win32 directly. Releases up to v0.3.11 were written in C#, and their source is in Git history.

## Download and run

Download the standalone Windows x64 **DeskSpace.exe** from the project's [Releases](../../releases) and double-click it. It is a single file, and needs no installation or runtime. Save it to a permanent folder before you turn on startup. Exit the existing Desk Space version before opening a new one.

Verify release checksums and download only from the trusted repository. Unsigned previews may display SmartScreen warnings. See the [code signing policy](CODE_SIGNING.md).

## Use

| To | Do this |
| --- | --- |
| Create a Space | Press **Ctrl+Alt+N**, then click and drag on the display under your pointer. Esc or a right-click cancels. |
| Move | Drag the header. |
| Resize | Drag an edge or corner. |
| Rename | Double-click the header. Enter saves and Esc cancels. |
| Change the look | Point at the header and click the pencil. |
| Delete | Click the red trash can next to it, and confirm. Your files and icons stay where they are. |
| Hide or show all Spaces | Press **Ctrl+Alt+H**. Hiding is temporary, and creating a Space shows them all again. |

**Settings** has everything else: how Spaces work, both hotkey actions in case another app has reserved a hotkey, Delete all Spaces, Start with Windows and the layout folder. Double-click the notification-area icon, choose Settings in its menu, or open Desk Space a second time. The menu also has Exit.

**Customize** opens a panel beside the Space, and each change shows on the desktop at once. The color belongs to that Space: click a ready-made one, or make your own with the square, the hue bar or a hex code. The style, blur strength, tint strength and border brightness are shared by all Spaces. Matte has no border, so it doesn't use that slider. **Reset** removes the color of that Space and puts the sliders back.

### Overlay and Containers

Settings has one choice for all Spaces. Each mode remembers its own places: where Spaces are and how large, and where the items are. So you can change between them at any time, and find both as you left them. The Spaces themselves, with their names, colors and style, are the same in both.

**Overlay** is the default. The inside of a Space belongs to the desktop: clicks, drag-and-drop and Windows menus work as usual there. An icon under a header or edge can't be clicked on the covered part. Press Ctrl+Alt+H to reach it. In this mode Desk Space never moves, sorts or reads your icons.

**Containers** is experimental. Desk Space hides the icons of Windows and draws every desktop item itself, so the items in a Space move with it. No file is moved, and no Windows setting changes.

- Drag one or more items over a Space and let go. They go to the end of it, wherever you drop them. Press Esc to call it off.
- Drag items within their Space to change the order. The others make room. Drag them out to put them back on the desktop.
- You decide the size of a Space. Items follow each other and wrap to its width, and a scrollbar shows when they don't fit. Turn the wheel, or drag the scrollbar.
- Items that are not in a Space keep Spaces away. A Space that you move stops at them, and slides along them, so you can steer it around. When you resize it, its edge pushes them along, and they come back with it until you let go. The edge stops when an item has no room left.
- Four buttons show while the pointer is anywhere in a Space: **Search**, **List view** or **Icon view**, Customize and Delete. Search shows only the items of that Space with the text in their name, as you type. Enter keeps it that way, and Esc or another click on the button shows everything again. Each Space remembers its own view.
- Click an item to select it. Ctrl+click adds or removes one, Shift+click selects a range, and a box drawn over the empty desktop selects what is in it. Selected items move together.
- Double-click an item to open it. A right-click opens the same Windows menu as always, for all selected items.
- To rename an item, press F2, or select it and click its name again after a short pause.
- The arrow keys, Enter, Delete, Ctrl+A, and copying, pasting and undoing work as usual while the desktop is in front.
- Drop items on a folder, the Recycle Bin or an app to move or open them, like in Windows. In their own Space, drop them on the middle of it, since the sides change the order.
- Drag items to other windows, and files from there to the desktop, into a Space, or onto an item.
- Items that are inside a Space when you turn Containers on, or when you draw a Space around them, are added to it.
- **Match my desktop** in Settings starts Containers over from Overlay: Spaces and items go where they are there. It asks first, because the arrangement in Containers is lost. Overlay never changes to match Containers.
- Deleting a Space leaves its items on the desktop.
- The icons of Windows return when you choose Overlay or exit. A second small Desk Space process brings them back if the app crashes.

Spaces snap to display edges and to Spaces within 128 device-independent pixels, once they are 8 pixels away. Temporary guides show aligned edges and centers, equal widths and heights, and equal gaps. Spaces can't overlap.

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

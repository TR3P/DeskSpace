# Desk Space

A lightweight visual desktop organizer for Windows 11. Create named, decorative Spaces around your existing desktop icons. Windows retains full ownership of icons, their positions and their behavior.

<img width="813" height="987" alt="image" src="https://github.com/user-attachments/assets/90907b16-e25e-422b-ab82-8f10aaab5b94" />


## Features

- Draw, rename, move and resize Spaces, or temporarily hide all Spaces with a hotkey.
- Give each Space a color, and pick one style for all of them: frosted **Glass**, calm **Matte** or a simple **Outline**.
- Spaces sit behind your icons, so they never cover them.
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
| Change the look | Point at the header, click the three dots, and choose Customize. |
| Delete | Choose Delete in the same menu. Your files and icons stay where they are. |
| Hide or show all Spaces | Press **Ctrl+Alt+H**. Hiding is temporary, and creating a Space shows them all again. |

The notification-area icon has both hotkey actions, in case another app has reserved a hotkey. It also has Clear Spaces, Start with Windows, the layout folder and Exit. Right-click or double-click it, or open Desk Space a second time.

**Customize** opens a panel beside the Space, and each change shows on the desktop at once. The color belongs to that Space: click a ready-made one, or make your own with the square, the hue bar or a hex code. The style, blur strength, tint strength and border brightness are shared by all Spaces. Outline uses none of the three sliders, and Matte has no border. **Reset** removes the color of that Space and puts the sliders back.

The inside of a Space belongs to the desktop: clicks, drag-and-drop and Windows menus work as usual there. An icon under a header or edge can't be clicked on the covered part. Press Ctrl+Alt+H to reach it. Desk Space never moves, sorts or reads your icons.

Spaces snap to display edges and to Spaces within 128 device-independent pixels, once they are 8 pixels away. Temporary guides show aligned edges and centers, equal widths and heights, and equal gaps. Spaces can't overlap.

## Updates and removal

Exit Desk Space from its notification-area menu before replacing the file with a newer release. Turn off “Start with Windows” before you move or remove it. To uninstall, delete the executable. Settings are stored under `%LOCALAPPDATA%\DeskSpace`; back them up before removing them.

v0.4.0 opens the layout of v0.3 releases, with the same names, places and colors, and shows its Spaces as Glass. An older release can open the layout again, in its own look, but forgets the style and slider settings when it saves.

If an older release set up startup without Task Scheduler, choose **Migrate startup to Task Scheduler** in the notification-area menu.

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

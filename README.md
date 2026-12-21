# Desk Space

A lightweight visual desktop organizer for Windows 11. Create named, decorative Spaces around your existing desktop icons. Windows retains full ownership of icons, their positions and their behavior.

<img width="813" height="987" alt="image" src="https://github.com/user-attachments/assets/90907b16-e25e-422b-ab82-8f10aaab5b94" />


## Features

- Draw, rename, move and resize Spaces, or temporarily hide all Spaces with a hotkey.
- Customize each Space's color or use border-only mode.
- Work across multiple monitors with independent, configurable Space grid spacing.
- Keep native Windows icons, drag-and-drop and desktop context menus.
- Optionally start Desk Space with Windows.

Desk Space is a public preview. The current source version is v0.3.8 and uses direct Win32 and GDI+ rather than WPF.

## Download and run

Download the standalone Windows x64 **DeskSpace.exe** from the project's [Releases](../../releases) and double-click it. No separate .NET installation or PowerShell commands are needed for this self-contained package. Save it to a permanent folder before enabling startup. The first launch may extract native runtime components to a temporary cache. Exit the existing Desk Space version before opening it.

An alternative, smaller framework-dependent ZIP requires the [Microsoft .NET 10 Runtime](https://dotnet.microsoft.com/download/dotnet/10.0) (Windows x64). Extract all files and run DeskSpace.exe.

Verify release checksums and download only from the trusted repository. Unsigned previews may display SmartScreen warnings. See the [code signing policy](CODE_SIGNING.md). The standalone bundle is unsigned until signing is separately verified.

## Use

With the desktop visible, press **Ctrl+Alt+N** (or choose Create Space in the notification-area menu). Click and drag on the monitor beneath your pointer to outline a new Space. Release to create it at the previewed, grid-snapped bounds, then enter a name. Esc or right-click cancels drawing; a click, small drag or overlapping selection creates nothing.

Press **Ctrl+Alt+H** to hide or show all Spaces across monitors without hiding Windows icons. Creating a new Space successfully shows all Spaces again. Visibility is temporary; Spaces are shown by default when Desk Space starts. Both actions are also in the notification-area menu if another application has reserved a hotkey.

Hold **Ctrl+Alt** while dragging a header to move a Space or an edge or corner to resize it. Hold the same keys while double-clicking a title to rename it or right-clicking the header to open its customization, deletion and startup menu. Releasing the keys returns Spaces to fully click-through mode. An in-progress drag can finish after releasing the keys. Use Windows to move, sort or arrange native icons.

Space decorations are always mouse-transparent. Only the header and resize targets become interactive while editing. Space grid spacing is independent of Windows icon spacing: select Fine, Medium, Compact, Standard (96 × 90, default), or Large from the tray **Grid spacing** submenu. Dimensions are device-independent pixels. New Spaces snap to the grid, moving preserves dimensions, and resizing changes the selected edges in grid increments. Changing a preset leaves existing Spaces in place. Advanced users can set OverlayGrid.CellWidth and OverlayGrid.CellHeight (8–256) in layout.json while Desk Space is closed.

The notification-area menu also includes startup, layout folder, exit and a geometry-only import of 0.2 Space layouts (when the current layout is empty). There is no icon recovery or positioning command; Desk Space never repositions icons. Older saved icon data is retained only for compatibility.

## Updates and removal

Exit Desk Space from its tray menu before replacing its files with a newer release. Disable “Start with Windows” before moving or uninstalling it. Delete the extracted application folder to uninstall. Settings are stored under `%LOCALAPPDATA%\DeskSpace`; back them up before removing them. Deleting a Space does not delete your desktop files. Existing v0.3.7 Space names, bounds, appearance and monitor assignments use the same layout file. Older icon-position backups are left untouched; the new release does not use them.

## Requirements and limitations

- Windows 11, x64. The standalone build includes .NET; the smaller ZIP requires the .NET 10 base Runtime.
- Native Explorer desktop; alternative shells are not supported.
- Multi-monitor and mixed-DPI behavior depends on the display configuration. On disconnection, only Spaces may relocate; if no free location exists their saved placement is retained.
- The Win32 owner-drawn menus and custom Space controls may have accessibility limitations.
- Windows shell integration needs real desktop testing; CI alone cannot validate interactive behavior.

## Build from source

Install Git, PowerShell and the [.NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0) on Windows.

```powershell
./build.ps1
```

The default build runs the core layout tests and publishes the framework-dependent x64 Win32 app to `artifacts/win-x64-framework-dependent/`. To produce a standalone executable, run `./scripts/Build-Portable.ps1`. For development and release instructions see [Releasing](docs/RELEASING.md). The earlier WPF implementation is retained under `src/DeskSpace` for reference and is not part of the supported public binary.

## Project information

- [Changelog](CHANGELOG.md)
- [Contributing](CONTRIBUTING.md)
- [Privacy](PRIVACY.md)
- [Security](SECURITY.md)
- [Code signing policy](CODE_SIGNING.md)
- [License](LICENSE) — MIT

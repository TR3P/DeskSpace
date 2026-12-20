# Desk Space

A lightweight desktop organizer for Windows 11. Create named Spaces around your existing desktop icons, without replacing Windows Explorer or moving your files into folders.

<img width="813" height="987" alt="image" src="https://github.com/user-attachments/assets/90907b16-e25e-422b-ab82-8f10aaab5b94" />


## Features

- Create, rename, move and resize Spaces.
- Arrange or sort native desktop icons within a Space.
- Customize each Space's color or use border-only mode.
- Work across multiple monitors, using the native desktop icon grid.
- Keep native Windows icons, drag-and-drop and desktop context menus.
- Optionally start Desk Space with Windows.

Desk Space is a public preview. The current source version is v0.3.6 and uses direct Win32 and GDI+ rather than WPF.

## Download and run

Download the standalone Windows x64 **DeskSpace.exe** from the project's [Releases](../../releases) and double-click it. No separate .NET installation or PowerShell commands are needed for this self-contained package. Save it to a permanent folder before enabling startup. The first launch may extract native runtime components to a temporary cache. Exit the existing Desk Space version before opening it.

An alternative, smaller framework-dependent ZIP requires the [Microsoft .NET 10 Runtime](https://dotnet.microsoft.com/download/dotnet/10.0) (Windows x64). Extract all files and run DeskSpace.exe.

Verify release checksums and download only from the trusted repository. Unsigned previews may display SmartScreen warnings. See the [code signing policy](CODE_SIGNING.md). The standalone bundle is unsigned until signing is separately verified.

## Use

Open the Desk Space controls from its notification-area icon to create a Space. Drag the header to move it and its edges or corners to resize it. Double-click its title to rename it. Right-click the header for arrangement, sorting, customization, deletion and the Windows startup toggle. Drag normal desktop icons into or out of a Space using Windows.

The translucent body is designed to allow clicks through to native desktop icons. Space boundaries snap to the native desktop grid; icon arrangement can be affected by Explorer settings. Ctrl+Alt provides an interaction override (see the [test checklist](docs/TESTING.md)).

## Updates and removal

Exit Desk Space from its tray controls before replacing its files with a newer release. Disable “Start with Windows” before moving or uninstalling it. Delete the extracted application folder to uninstall. Settings are stored under `%LOCALAPPDATA%\DeskSpace`; back them up before removing them. Deleting a Space does not delete your desktop files. A separate original-layout snapshot is kept for recovery.

## Requirements and limitations

- Windows 11, x64. The standalone build includes .NET; the smaller ZIP requires the .NET 10 base Runtime.
- Native Explorer desktop; alternative shells are not supported.
- Multi-monitor and mixed-DPI behavior depend on Explorer's icon layout and display configuration.
- The Win32 owner-drawn menus and custom controls may have accessibility limitations.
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

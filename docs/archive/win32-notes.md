# Win32 build (experimental)

`src/DeskSpace.Win32` is the same app with the WPF UI layer replaced by direct Win32 + GDI+ calls.
Shell/Explorer integration, layout, snapping, and all Core logic are shared in behaviour with the WPF project.

Build: `./build.ps1 -Win32 -FrameworkDependent` (needs only the .NET 10 base runtime), or without
`-FrameworkDependent` for a self-contained build (no WPF, so far smaller than the WPF one).
Optional: add `-p:PublishAot=true` to the publish line for a native-AOT build (untested).

Replaced: Space overlay (two layered windows per Space, GDI+ drawn), context menu (owner-drawn HMENU),
rename box (EDIT control), controls window (custom painted), message loop/timers (`Win.cs`).
Untested on Windows when written. Diagnostics: `%LOCALAPPDATA%\DeskSpace\Native\diagnostics.log`.

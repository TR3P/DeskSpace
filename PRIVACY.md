# Privacy

Desk Space is intended to operate locally, without an account or cloud service. The supplied Win32 application has no application-level telemetry or upload feature. Windows has its own privacy practices.

Desk Space uses standard Windows window and input APIs to locate the Explorer desktop window, manage overlay layering, register two hotkeys and handle mouse input at explicit controls. It reads the wallpaper picture to draw Spaces over it. The first time it runs on a Windows build, it also compares a few points of the screen in memory to check that a Space is visible; no picture is saved. In Overlay, it does not enumerate, measure or reposition desktop icons. In Containers, it reads the names, positions and pictures of the desktop items and draws them itself, it is told by Windows when an item on the desktop changes, and it saves the paths and positions of the items. It does not monitor raw keyboard input. It saves Space names, geometry, appearance and display information under `%LOCALAPPDATA%\DeskSpace\Native`. Local diagnostics may record operation details. The optional startup setting creates a Task Scheduler task for your account.

Layout files from older versions can still contain historical icon identities/paths and positions, retained for compatibility; older position backups are left untouched. Settings and diagnostics can contain personal information. Do not attach raw settings or diagnostics to public GitHub issues without checking and redacting them.

Desk Space does not deliberately transfer these records to a network service. You can exit the app, turn off startup, and remove its settings directory if you no longer want the local data retained; back up layouts first if needed.

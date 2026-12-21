# Privacy

Desk Space is intended to operate locally, without an account or cloud service. The supplied Win32 application has no application-level telemetry or upload feature. Windows and the separately installed .NET runtime have their own privacy practices.

Desk Space uses standard Windows window and input APIs to locate the Explorer desktop window, manage overlay layering, register two hotkeys and handle mouse input at explicit controls. The active Win32 app does not enumerate, measure or reposition desktop icons, and does not monitor raw keyboard input. It saves Space names, geometry, appearance, grid settings and display information under `%LOCALAPPDATA%\DeskSpace\Native`. Local diagnostics may record operation details. The optional startup setting writes a per-user Windows Run registry entry.

Layout files from older versions can still contain historical icon identities/paths and positions, retained for compatibility; older position backups are left untouched. Settings and diagnostics can contain personal information. Do not attach raw settings or diagnostics to public GitHub issues without checking and redacting them.

Desk Space does not deliberately transfer these records to a network service. You can exit the app, turn off startup, and remove its settings directory if you no longer want the local data retained; back up layouts first if needed.

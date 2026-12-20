# Privacy

Desk Space is intended to operate locally, without an account or cloud service. The supplied Win32 application has no application-level telemetry or upload feature. Windows and the separately installed .NET runtime have their own privacy practices.

Desk Space uses Windows Explorer APIs and local window/input notifications to identify and arrange desktop icons and detect relevant interactions. The Win32 input sink receives keyboard-event notifications solely to recheck Ctrl+Alt; it does not read or store the raw key data. It saves Space names, geometry, appearance, desktop icon identities/paths, positions and display information under `%LOCALAPPDATA%\DeskSpace\Native`. Local diagnostics may record operation details. The optional startup setting writes a per-user Windows Run registry entry.

These settings can contain personal information (for example, desktop filenames). Do not attach raw settings or diagnostics to public GitHub issues without checking and redacting them.

Desk Space does not deliberately transfer these records to a network service. You can exit the app, turn off startup, and remove its settings directory if you no longer want the local data retained; back up layouts first if needed.

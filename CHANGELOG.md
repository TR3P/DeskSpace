# Changelog

## 0.3.6 — Notification-area context menu

- Added Clear Spaces and Open Layout folder to the tray menu.
- Removed the controls entry from the tray context menu; double-click still opens the controls window.
- Clear Spaces requires confirmation and is disabled when there are no Spaces.
- See [PR #4](https://github.com/TR3P/DeskSpace/pull/4).

## 0.3.5 — Cross-monitor drag hotfix

- Updated Space dragging across monitor edges, including negative coordinates and mixed DPI.
- Retained grid snapping, overlap rules and native icon membership behavior.
- See [PR #2](https://github.com/TR3P/DeskSpace/pull/2).

## 0.3.4 — first public preview candidate

- Native-first Windows 11 desktop organization: existing Explorer icons remain native.
- Named, movable and resizable Spaces, grid-aware icon arrangement, per-Space colors and border-only mode.
- Multi-monitor handling, startup toggle and local layout persistence.
- Optimized Win32/GDI+ implementation with a framework-dependent .NET 10 build; previous WPF source remains available for reference.
- Open-source repository documentation, Windows CI, release packaging and optional signing infrastructure.

The above describes the supplied 0.3.4 source and release preparation, not a claim of new runtime bug fixes or of completed Windows interactive validation.

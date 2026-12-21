# Changelog

## 0.3.8 — Overlay-only architecture

- Removed native icon enumeration, COM/accessibility integration, membership tracking, automatic growth, Arrange icons, Sort by name and icon-position recovery from the active Win32 application.
- Restored direct dragging on the entire Space header, with a right-click adaptive context menu and narrow resize handles. Space interiors remain click-through; rename is available in the context menu. Removed both header buttons and border-only mode. No icon positions are read.
- Replaced grid presets with free placement, magnetic Space and monitor-edge snapping, and temporary edge, center, size and equal-gap alignment guides for nearby Spaces. Existing Space geometry is not re-snapped on startup.
- Preserved existing Space configuration files, display handling, hotkeys and colors. Removed the legacy 0.2 layout import. Monitor reconciliation moves only Space rectangles.
- Startup now requires only the native desktop window and display information, not an icon snapshot. Performance gains require Windows measurement.

## 0.3.7 — Space creation and visibility shortcuts

- Added Ctrl+Alt+N and tray-based click-and-drag Space creation with grid-snapped preview, overlap prevention, cancellation and inline naming.
- Added Ctrl+Alt+H and a tray action to temporarily hide or show all Space decorations and input surfaces without hiding native desktop icons.
- Removed the native controls window; the tray menu now includes startup and a Recovery submenu for legacy layout import and original icon positions.
- Retained native desktop interaction, layout persistence and existing per-Space controls.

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

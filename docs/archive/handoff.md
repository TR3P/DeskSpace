# Optional fresh-chat handoff

Attach the 0.3.4 native-first source archive and use the following prompt if continuing in a fresh session:

I'm developing Desk Space, a lightweight Windows 11 desktop organizer intended for public GitHub distribution. This source is the native-first 0.3.4 preview. Read the project README, docs/design-decisions.md and docs/native-first-tests.md before changing anything.

The architectural rule is that Windows owns its real desktop icons, selection, context menus, clipboard, file operations, drag and drop, and icon-size/sort settings. Desk Space only draws translucent named regions and arranges native icon positions through documented Shell APIs. Do not reintroduce hiding/replacing the desktop icons, shell injection, a watchdog, recreation of native context menus, or virtual icon tiles. No scrollable/collapsible containers or custom icon artwork in this architecture.

Keep the existing original design (rounded, subtle translucent Spaces, in-place naming, grid resizing, automatic non-overlapping expansion when feasible), and preserve multi-monitor layout, optional startup and local settings. Never move or delete files simply to group them. Respect Windows Auto arrange and Show desktop icons settings. Keep the native layout separate from the 0.2.x legacy layout; this lets us revert. Prioritize live Windows interaction testing and native functionality above adding features or optimizing superficial memory metrics. The preview has been cross-compiled and core tests pass, but live Windows behavior has not yet been verified. Address my test results before adding features.

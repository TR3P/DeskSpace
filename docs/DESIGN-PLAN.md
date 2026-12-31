# Building the design document

The build order for the desktop organizer design (version 1.0), on the experimental branch. Each step is one test build. “Collections” in the document are **Spaces** here.

## Decided

- The whole document is built, including what it plans for after the first release.
- Overlay is gone. Desk Space draws the desktop items, and Windows' icons come back when it ends.
- Nothing sorts itself unless it is turned on. Items outside of Spaces never move by themselves, and only the user sets the size of a Space.
- A Space refers to files that are not on the desktop. They are never moved, copied or deleted by adding them, removing them or dragging them elsewhere.
- Desk Space never changes a file by itself. Everything that does goes through Windows, with its own questions and undo.
- The saved layout stays readable for the build from before this branch (0.4.4). The first layout that is opened is also kept as `layout.v0.4.json`.

## Where it differs from the document

Decided after trying the test builds. Later steps don't bring these back.

- No suggestions for loose or new items (5.4). Rules can still tell games from other apps.
- No turning off and on while the app runs (7). Exit does that.
- No opacity for a single Space (4.3). All Spaces share the look of the glass.
- The menu of the notification-area icon only has Controls, Settings and Exit (4.3).
- No collapsing (4.1) for now. A Space that was collapsed opens at its full size.
- No search in a single Space. The one for everything finds its items too.
- No profiles (6) for now. Every Space shows. A layout that had profiles is kept as `layout.profiles.json`.
- No text size of its own (7). Text follows the size in Windows.
- Customize has one part for the Space and one for all of them. The shortcuts that Desk Space adds can be changed in Controls, those of Windows can't.
- The header has one button, which opens the menu of the Space.

## Steps

| Step | What it adds | Document |
| --- | --- | --- |
| 1 | Built: files from anywhere in a Space: add, open, take out, menu, copy elsewhere. Overlay removed | 2.1, 2.2, 3, A02, A05, A06 |
| 2 | Built: follow those files when they are renamed, moved or deleted elsewhere. Rename them here. Find a missing one by hand | 3, 9.1, 10, A07, A08, A13 |
| 3 | Built: undo and redo for moves, order, sizes, and creating and removing Spaces | 3, 4.3, 7, A04 |
| 4 | Built: sorting, icon size for each Space. Locking, collapsing and opacity were removed again | 4.1, A01 |
| 5 | Built: restore Windows' icons, more entries in menus, create a Space from the selection. Turning off and on was removed again | 4.3, 7, 8.2, A09, A12 |
| 6 | Built: search across all Spaces and loose items, with a shortcut | 7 |
| 7 | Built: rules: optional, with a preview, an order, and exceptions for items placed by hand | 5.1, 5.3 |
| 8 | Built: recognize games and apps. Suggestions were removed again | 5.2, 5.4 |
| 9 | Built: Spaces that show a folder, and ones for recent downloads and files. Web links were removed again | 4.2 |
| 10 | Profiles were built and removed again | 6 |
| 11 | Built: an item in several Spaces. Tabs were removed again | 2.3, 6 |
| 12 | Built: themes, screen readers and high contrast | 4.3, 7 |
| 13 | Built: export and import with a preview. The document also has suggestions about duplicate and unused items, which are left out unless asked for | 7 |
| 14 | Checked on Windows Server 2025: A01 to A14. Open: a PC restart, several displays and Windows 11 | 8.2, 12 |

The order can change after each test build.

## The Windows checks of the document (8.2)

Most were answered by the work before this branch: listing the personal and the shared desktop, hiding and restoring Windows' icons, a crash of Desk Space or Explorer, launching, dragging to and from Explorer, and the Recycle Bin. Still open: several displays, full-screen apps, and a longer run on a real PC. Windows 10 is not checked.

The Windows 11 menu belongs to Explorer. Desktop items get it, because Explorer lists them. Files from elsewhere get the older Windows menu.

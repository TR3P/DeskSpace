# Building the design document

The build order for the desktop organizer design (version 1.0), on the experimental branch. Each step is one test build. “Collections” in the document are **Spaces** here.

## Decided

- The whole document is built, including what it plans for after the first release.
- Overlay is gone. Desk Space draws the desktop items, and Windows' icons come back when it ends.
- A collapsed Space keeps its full area reserved, so nothing is in the way when it opens again.
- Nothing sorts itself unless it is turned on. Items outside of Spaces never move by themselves, and only the user sets the size of a Space.
- A Space refers to files that are not on the desktop. They are never moved, copied or deleted by adding them, removing them or dragging them elsewhere.
- Desk Space never changes a file by itself. Everything that does goes through Windows, with its own questions and undo.
- The saved layout stays readable for the build from before this branch (0.4.4). The first layout that is opened is also kept as `layout.v0.4.json`.

## Steps

| Step | What it adds | Document |
| --- | --- | --- |
| 1 | Built: files from anywhere in a Space: add, open, take out, menu, copy elsewhere. Overlay removed | 2.1, 2.2, 3, A02, A05, A06 |
| 2 | Built: follow those files when they are renamed, moved or deleted elsewhere. Rename them here. Find a missing one by hand | 3, 9.1, 10, A07, A08, A13 |
| 3 | Built: undo and redo for moves, order, sizes, and creating and removing Spaces | 3, 4.3, 7, A04 |
| 4 | Built: collapse and lock a Space, sorting, opacity and icon size for each Space | 4.1, A01 |
| 5 | Built: turn Desk Space off and on from the notification area, restore Windows' icons, more entries in menus, create a Space from the selection | 4.3, 7, 8.2, A09, A12 |
| 6 | Built: search across all Spaces and loose items, with a shortcut | 7 |
| 7 | Built: rules: optional, with a preview, an order, and exceptions for items placed by hand | 5.1, 5.3 |
| 8 | Built: recognize games and apps, and optional suggestions | 5.2, 5.4 |
| 9 | Built: Spaces that show a folder, and ones for recent downloads and files. Web links | 4.2 |
| 10 | Built: profiles, a clean one, and switching by shortcut or app | 6 |
| 11 | Built: an item in several Spaces, and Spaces with tabs | 2.3, 6 |
| 12 | Themes, text sizes, screen readers and high contrast | 4.3, 7 |
| 13 | Export and import with a preview. Duplicate and unused items, as suggestions only | 7 |
| 14 | A full check of A01 to A14 on Windows 11, with several displays, and a report of what was seen | 8.2, 12 |

The order can change after each test build.

## The Windows checks of the document (8.2)

Most were answered by the work before this branch: listing the personal and the shared desktop, hiding and restoring Windows' icons, a crash of Desk Space or Explorer, launching, dragging to and from Explorer, and the Recycle Bin. Still open: several displays, full-screen apps, and a longer run on a real PC. Windows 10 is not checked.

The Windows 11 menu belongs to Explorer. Desktop items get it, because Explorer lists them. Files from elsewhere get the older Windows menu.

# DeskSpace agent instructions

## Project and scope
- DeskSpace organizes Windows 11 desktop items with a Win32 app written in Rust. The release target is Windows x64 (`x86_64-pc-windows-msvc`). `src/win` holds the Windows code; the rest of `src` is platform-independent and tested on any system.
- Spaces are drawn in child windows of the desktop, behind the items in them. Read the comments in `src/win/desktop.rs` before changing how they are layered: Windows builds differ, and calls can succeed without anything appearing.
- Desk Space draws every desktop item (`src/win/items.rs`, `src/flow.rs`). Files from elsewhere that the user put in a Space (`src/win/outside.rs`) are only referred to: never move or delete them because of a drag, a key or a removal. Files that a Space shows by itself (`src/win/shows.rs`), such as those of a folder, are the other way around: dragging, Delete and the menu work on the files, as in File Explorer. Windows does that work, so that it can be undone and asks where it always does. Files in a Space are recognized by path first, then by their number on the drive (`src/win/identity.rs`), and never by name alone. Explorer's icons are hidden by cutting their window down to an empty region. Don't hide them in another way: Explorer opens the menu of an item only while it believes that the icons are shown. The icons must come back whenever the app ends, so a second process (`--guard`) waits for that, and also shows them if ours take too long at a start. With “Start with Windows” on, `src/win/hiding.rs` saves “Show desktop icons” as off for the next Explorer while it is on in the running one. Nothing may undo that while Windows signs out, and everything else that ends the app must.
- Keep changes focused. Preserve the existing UI and native Explorer behavior unless the requested change explicitly alters them.
- Do not commit build outputs, personal layout data, credentials, certificates or signing secrets.

## Build and test
- Run core tests with `cargo test --lib`.
- On Windows with Rust, the C++ build tools and PowerShell, run `./build.ps1`; use `./scripts/Build-Portable.ps1` for the standalone distribution.
- Follow `docs/TESTING.md` for changes involving the desktop shell, UI, icon layout, DPI or multiple monitors. Report actual results and clearly identify checks not run. A CI pass is not evidence of interactive Windows testing.

## Code Review Rules
- Flag changes that intercept native desktop icon clicks, drag-and-drop or Explorer context menus outside intended Space controls, or move/delete user files in other ways than the user asked for. Preserve native interactions and the explicit interaction override.
- Flag changes that lose or corrupt saved layouts, mishandle original-layout recovery, or cause positions to be applied on the wrong monitor. Preserve compatibility with existing settings and handle negative coordinates and mixed DPI.
- Flag unsafe release or startup changes, including version mismatches, missing license notices, unverified signatures, or changes that bypass a maintainer's publication approval.

## Release and pull requests
- Use semantic versioning. Keep `Cargo.toml`, `assets/app.manifest` and version documentation consistent with the intended release.
- Base summaries and changelog entries on verified changes; do not invent features or successful test results.
- Use the existing build and release scripts for deterministic packaging, SHA-256 checksums and licensing notices. Include a source-only archive when requested by the release workflow.
- Treat releases as unsigned unless the expected Authenticode signature is verified. Never silently fall back from a requested signed build to an unsigned build.
- Follow `docs/RELEASING.md`. Create draft releases for review; never merge a PR, publish a release, or replace published artifacts without explicit maintainer approval.

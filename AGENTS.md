# DeskSpace agent instructions

## Project and scope
- DeskSpace organizes existing Windows 11 desktop icons using Win32 and GDI+ on .NET 10. The release target is `src/DeskSpace.Win32` on Windows x64; the earlier WPF project under `src/DeskSpace` is historical.
- Keep changes focused. Preserve the existing UI and native Explorer behavior unless the requested change explicitly alters them.
- Do not commit build outputs, personal layout data, credentials, certificates or signing secrets.

## Build and test
- Run core tests with `dotnet run --project tests/DeskSpace.Core.Tests -c Release`.
- On Windows with the .NET 10 SDK and PowerShell, run `./build.ps1`; use `./scripts/Build-Portable.ps1` for the standalone distribution.
- Follow `docs/TESTING.md` for changes involving the desktop shell, UI, icon layout, DPI or multiple monitors. Report actual results and clearly identify checks not run. A CI pass is not evidence of interactive Windows testing.

## Code Review Rules
- Flag changes that intercept native desktop icon clicks, drag-and-drop or Explorer context menus outside intended Space controls, or move/delete user files. Preserve native interactions and the explicit interaction override.
- Flag changes that lose or corrupt saved layouts, mishandle original-layout recovery, or cause positions to be applied on the wrong monitor. Preserve compatibility with existing settings and handle negative coordinates and mixed DPI.
- Flag unsafe release or startup changes, including version mismatches, missing runtime notices, unverified signatures, or changes that bypass a maintainer's publication approval.

## Release and pull requests
- Use semantic versioning. Keep `Directory.Build.props`, both Windows application manifests and version documentation consistent with the intended release.
- Base summaries and changelog entries on verified changes; do not invent features or successful test results.
- Use the existing build and release scripts for deterministic packaging, SHA-256 checksums and runtime licensing notices. Include a source-only archive when requested by the release workflow.
- Treat releases as unsigned unless the expected Authenticode signature is verified. Never silently fall back from a requested signed build to an unsigned build.
- Follow `docs/RELEASING.md`. Create draft releases for review; never merge a PR, publish a release, or replace published artifacts without explicit maintainer approval.

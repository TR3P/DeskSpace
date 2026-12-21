# Native AOT experiment

This branch compares the unchanged v0.3.8 desktop behavior using two publishing modes. It is not a release and does not change the production workflow, version, layout location, instance mutex, startup registration, or UI. Do not merge/publish the experiment before interactive validation.

## Download

Open the **Experimental Native AOT** workflow run for this branch and download the two artifacts (unsigned):
- `DeskSpace-standard-experimental`
- `DeskSpace-native-aot-experimental`

Extract separately. Each contains DeskSpace.exe, its SHA-256 checksum and license notices. The Native AOT build requires a Windows x64 build machine with the .NET 10 SDK and Visual Studio C++ desktop toolchain; the downloaded executables do not require these build tools.

## Compare startup

1. Exit Desk Space from the tray. Back up `%LOCALAPPDATA%\DeskSpace\Native` (both variants use the same settings).
2. Run one experimental EXE at a time, using the same Windows account, layout, monitor arrangement and desktop icon visibility. Test at least five launches per variant, alternating variants; exit the tray app between launches. Keep file locations consistent. First launches after download and cold cache may be different.
3. Check the tray, all existing Spaces, global Ctrl+Alt+N/H, movement/resize, magnetic alignment, menus, Explorer restart, mixed DPI and native desktop interactions. Follow TESTING.md. Do not run variants simultaneously.
4. For reboot/sign-in testing, choose Start with Windows from the running variant's tray menu (toggle off then on if necessary so registration points to that variant). Keep EXEs in permanent folders. Reboot and repeat with the other variant, alternating where practical. Restore the normal release's startup registration after testing.
5. Compare `startup-profile-v2-standard.tsv` and `startup-profile-v2-aot.tsv` in the same Native folder. Use the `ready-message` rows, separated by manual/startup and comparing like counts. Report median and range; examine each stage to locate delays. `ms_from_main` is monotonic; `approx_ms_from_process_start` includes an approximate process-creation-to-Main interval but not time before Windows launches the app. Logs are appended after the first visible desktop refresh and ready message, not before drawing. If Explorer is unavailable or desktop icons are hidden until later, the profile includes that wait. No completed profile means readiness was not observed (or diagnostic I/O failed). `first-render-submitted` is an application-side marker, not a measurement of pixels reaching the screen. Empty layouts measure readiness without overlay windows. The tray marker records a request, not confirmation of shell visibility.
6. Never infer a speedup from executable size, build success, or this experiment alone. Compare actual timing and verify behavior.

## Phase 2: rendering diagnostics

The v2 profiles use separate filenames to preserve phase 1 measurements. They retain the original 13 milestone rows and add ordered, repeated `detail:<scope>:<operation>:begin/end` rows for the first render pass. Pair each begin/end within the same process launch; subtract their monotonic `ms_from_main` values to measure elapsed wall time. Nested pairs are inclusive; do not sum a parent and its children. Repeated operations are intentionally not deduplicated. `pixel_width` and `pixel_height` identify the buffer/window dimensions where applicable; `item_count` reports visible Space or scanned-window counts where applicable (zero otherwise). No names, monitor identifiers, window titles, handles or layout positions are recorded. All detailed instrumentation is compiled out of non-experimental builds, and the file is written only after readiness as before.

The new markers separate native window class registration and creation, input/decor buffer allocation and clearing, GDI+ canvas setup/shapes/title/font creation, layered-window uploads, first-show positioning, and per-layer z-order resolution, ordinary-window scanning and final positioning. The timings are inclusive elapsed time (including OS blocking/scheduling), not CPU time or actual screen presentation. The renderer and window stacking behavior have not been changed.

For this round, test both v2 builds with the same layout and monitors; two or three manual launches each plus one automatic launch each are a useful first diagnostic sample. An extra sign-out/sign-in or restart is warranted only if the slow interval does not recur. If a launch has no completed profile, do not assume it was successful.

## Follow-up: cross-monitor movement

The maintainer observed a Space staying at the source-monitor edge until dragging it approximately its width across the boundary. Investigate pointer-based monitor selection, clamping, grab offset, and mixed-DPI preview handoff separately. Do not change this behavior as part of the startup instrumentation.

For a local Windows build: set `$env:DeskSpaceStartupExperiment = 'true'`, run `./scripts/Build-Portable.ps1`, then `./scripts/Build-AotExperiment.ps1`. Clear the environment variable afterwards. No startup profiling is compiled into ordinary builds.

## Standalone font probe

Detailed profiles identified GdipCreateFontFamilyFromName as a major delay on the maintainer's machine. The separate `DeskSpace-font-probe-experimental` artifact tests five fonts with four creation/rendering methods (two GDI+ controls, native GDI and DirectWrite/Direct2D) in fresh child processes. See [font probe instructions](../tools/DeskSpace.FontProbe/README.md). It does not change the DeskSpace application or benchmark results from previous phases.

## Phase 3: hybrid Native GDI text

Font Probe v2 on the maintainer's machine showed approximately 0.68 ms median setup/draw using Native GDI versus 171.48 ms using GDI+ family lookup (40 successful tests; opaque probe surfaces). This is not an application startup result.

Experimental standard and AOT executables now default to GDI text rendering with GDI+ shapes and compositing. Font handles are cached by face and pixel height; text measurement and colorized premultiplied masks have bounded caches. GDI draws into an opaque memory DIB with grayscale antialiasing; the mask is converted to premultiplied alpha and composited using the original canvas transform. Space titles, Space menu labels/measurement and the draw hint use the shared path. The existing native edit control and native tray/menu behavior are unchanged. The legacy renderer is retained as fallback if GDI operations fail, and nonexperimental builds retain the original renderer. A fallback before readiness adds a `native-text-fallback` marker, so check for it during profiling.

The same EXE can run the GDI+ control for a paired manual comparison. Exit DeskSpace between runs. From PowerShell in the extracted directory:
```powershell
$env:DESKSPACE_TEXT_RENDERER = 'gdiplus'
Start-Process .\DeskSpace.exe
# Exit from the tray before running the next command.
Remove-Item Env:DESKSPACE_TEXT_RENDERER
Start-Process .\DeskSpace.exe
```
The default (no environment override) applies to normal automatic startup. Do not set a persistent environment override. New files in %LOCALAPPDATA%\DeskSpace\Native: `startup-profile-v3-aot-gdi.tsv`, `startup-profile-v3-aot-gdiplus.tsv`, and equivalent `standard` files. Historical v1/v2 files are untouched. Compare ready-message time and nested native-text operations; do not sum inclusive durations. Use at least five manual launches with the same layout before testing automatic startup. Two restart samples are a useful initial sanity check, not a conclusive benchmark. Restore the normal release's startup registration after testing.

The workflow runs `--text-renderer-smoke` on both standalone executables before upload. It checks color/alpha math, cached masks, text measurement, actual transparent buffer compositing, HDC drawing and four scale factors without opening a desktop window or changing settings. It does not verify typography, bidirectional text, ellipsis appearance, actual mixed-DPI monitors or desktop interactions. Manually compare short/long names, literal ampersands, Unicode text, faint/disabled menu labels, clipping, creation hint, resizing, and menu placement at each monitor scale. See TESTING.md for the broader desktop checks. This experiment deliberately does not address the documented cross-monitor movement issue.

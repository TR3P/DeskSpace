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
5. Compare `startup-profile-standard.tsv` and `startup-profile-aot.tsv` in the same Native folder. Use the `ready-message` rows, separated by manual/startup and comparing like counts. Report median and range; examine each stage to locate delays. `ms_from_main` is monotonic; `approx_ms_from_process_start` includes an approximate process-creation-to-Main interval but not time before Windows launches the app. Logs are appended after the first visible desktop refresh and ready message, not before drawing. If Explorer is unavailable or desktop icons are hidden until later, the profile includes that wait. No completed profile means readiness was not observed (or diagnostic I/O failed). `first-render-submitted` is an application-side marker, not a measurement of pixels reaching the screen. Empty layouts measure readiness without overlay windows. The tray marker records a request, not confirmation of shell visibility.
6. Never infer a speedup from executable size, build success, or this experiment alone. Compare actual timing and verify behavior.

For a local Windows build: set `$env:DeskSpaceStartupExperiment = 'true'`, run `./scripts/Build-Portable.ps1`, then `./scripts/Build-AotExperiment.ps1`. Clear the environment variable afterwards. No startup profiling is compiled into ordinary builds.

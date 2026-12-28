# Fast logon experiment

> Historical, for the C# release v0.3.11. The Rust version keeps the task name, priority, discovery intervals and tray retries described here, but uses the Task Scheduler API instead of `schtasks.exe`.

Branch: `experiment/fast-logon` (based on v0.3.10). This is not a release and has no new version number, startup profiler, or measured performance claim.

## Changes

- Replace new Start with Windows registrations with a per-user Windows Task Scheduler logon task named `DeskSpace-<user SID>` in the root Task Scheduler Library. Launch the exact executable with `--startup` using the current user's interactive token, least privilege, zero trigger delay, priority 4 (normal), no idle/network/battery restriction, unlimited execution time and IgnoreNew for duplicate task launches. The existing application mutex still protects against duplicate DeskSpace processes.
- Use the inbox `schtasks.exe` for startup-setting queries and changes. The v0.3.11 candidate runs those operations in the background and waits for a menu request before querying at automatic logon. No service, password, registry-wide startup policy or elevation is requested. Windows policy may deny task registration; the error is shown instead of silently falling back.
- Initialize the session and attempt to render Spaces before requesting tray registration. Run shell tray registration on a worker so a slow Explorer response does not hold the UI message loop. Retry unsuccessful registration/version negotiation after 250 ms, 500 ms, 1 s, 2 s and then 5 s until successful. Retain TaskbarCreated recovery and stop retrying on exit.
- Discover the desktop immediately, then at 50 ms for the first 5 seconds, 100 ms until 15 seconds, 250 ms until 30 seconds, and 500 ms thereafter. Bypass the ordinary 100 ms debounce for initial polling. Once a desktop and monitor topology are available, return to normal polling, including when Windows desktop icons are hidden. Do not reconcile saved monitor geometry before the initial desktop exists.

## Try the experiment

1. Exit the currently running DeskSpace before replacing it or launching the experimental executable. Keep a backup of the existing executable and layout.
2. Build the branch using the existing Windows Native AOT portable build workflow or `scripts/Build-Portable.ps1`. The version remains 0.3.10; keep this executable separate from the published release.
3. Put the executable at a permanent path and launch it normally.
4. If the tray menu has **Migrate startup to Task Scheduler**, select it. This registers and verifies the replacement task before removing the old per-user DeskSpace Run value, including an entry pointing at an older executable. Otherwise enable **Start with Windows**. The migration is explicit; automatic launch never rewrites startup settings and never overrides a disabled startup preference.
5. Restart Windows normally. Check the Spaces and tray icon. The scheduled task is visible in Task Scheduler Library; its trigger has no delay and its priority is 4. The task must use the current user's interactive session.
6. To roll back, uncheck **Start with Windows** in the experimental build to remove its scheduled task and any old DeskSpace Run entry. Exit, restore the previous executable, and re-enable startup in that version if desired. Do not leave an experimental scheduled task pointing at a removed or moved executable.

The maintainer reported a successful first reboot trial of the experimental build. No formal logon timings or broader interactive Windows results were recorded for that trial. The v0.3.11 candidate still needs the Windows checks in [TESTING.md](TESTING.md).

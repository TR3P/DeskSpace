# Comparing v0.2.0 and v0.2.1 on Windows 11

Use the same desktop contents, layout, connected monitors, scaling, and Windows power settings. Back up the layout directory before comparing; always exit the running version before launching the other. Let the desktop settle for 30 seconds before each measurement. Use the same steps for each version.

- Task Manager > Details: add Working set (memory), Memory (private working set), CPU, CPU time, GPU, GPU engine if available. Record the idle values for DeskSpace.exe. Values fluctuate, so repeat three times. Do not confuse installation size or total system memory with Desk Space private memory.
- For a reproducible 15-second idle sample in PowerShell, with Desk Space active:

```powershell
$p = Get-Process DeskSpace -ErrorAction Stop
$cpu = $p.CPU
$sw = [Diagnostics.Stopwatch]::StartNew()
Start-Sleep -Seconds 15
$p.Refresh()
[pscustomobject]@{
  WorkingSetMiB = [math]::Round($p.WorkingSet64 / 1MB, 1)
  PrivateBytesMiB = [math]::Round($p.PrivateMemorySize64 / 1MB, 1)
  AverageCPUPercent = [math]::Round(100 * ($p.CPU - $cpu) / $sw.Elapsed.TotalSeconds / [Environment]::ProcessorCount, 3)
}
```

- Repeat with 100+ existing/test desktop shortcuts, and with mixed-DPI monitors. Use the same files on each release. Compare startup to fully visible icons and repeated native/Space menu response; for timings, a screen recording or stopwatch can provide an approximate result. Existing shell-diagnostics.log includes native menu setup timing.
- Save a large temporary ordinary file to Desktop or repeatedly append to it for several seconds. Desk Space should not repeatedly re-fetch its icon, reconstruct unrelated Spaces or reset their scroll positions. Rename, move and delete the test file; verify the UI updates. Modify an existing test shortcut's icon, and verify it refreshes. Manual Refresh Desk Space should refresh all displayed artwork.
- Rename an existing Space while a different Space is scrolled down. The unrelated scroll position should remain unchanged. Move/resize, reorder and drag across monitors; verify selected tiles, menu placement, drag preview and rounded resize indications remain correct. Right-click both the title and blank area inside a Space; both should open the menu on the first click. Leave a Space menu open while creating a desktop file; after dismissal the file should appear.
- Perform the v0.2.0 multi-monitor hot-plug checks and verify normal exit / relaunch. Task Manager termination may leave native icons hidden; reopen Desk Space or use Restore Desktop.cmd. Do not intentionally crash your main desktop session to test the managed exception handler.

Raw bitmap payload, theoretical example for 100 jumbo icons: 25 MiB at 256x256x4 vs 0.879 MiB at 48x48x4. This is not a process memory measurement. The actual savings depend on the number and size of cached icons, which Shell source resolution is available, WPF/rendering overhead, and Windows.

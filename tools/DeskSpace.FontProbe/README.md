# DeskSpace Font Probe (experimental, Windows x64)

1. Extract the entire ZIP to a writable, local folder.
2. Double-click DeskSpace.FontProbe.exe (or run it from PowerShell). No admin, .NET SDK, WSL, or restart required.
3. Wait for all 20 cases. Each test launches a separate child process; a slow test times out after 30 seconds, and the remaining cases continue.
4. Send the timestamped `font-benchmark-results-*.tsv` in the same folder to the maintainer.

This is a standalone diagnostic, not DeskSpace. It does not modify DeskSpace layouts, Windows settings, fonts or startup registration. It draws a fixed sample into memory, not onto the desktop, and sends nothing over the network. The output is unsigned. Close the regular DeskSpace application while testing if practical to minimize contention.

Five installed-font requests (Segoe UI Semibold, Segoe UI, Tahoma, Arial, Verdana), two loading paths, and two rounds are tested in interleaved order. The second round reverses the first. Named GDI+ loads via GdipCreateFontFamilyFromName and GdipCreateFont. The alternative uses GdipCreateFontFromLogfontW and a logical font with a requested 13-pixel height. Both draw and flush the same sample text, and check for nonzero alpha pixels. The resolved family, font size/unit and draw status help detect fallback, although visual equivalence is not guaranteed. The GDI+ family lookup column is intentionally empty for the logical-font path.

`font_through_draw_ms` is the time from the beginning of the font-loading path through the first text draw and synchronous flush (not including initial GDI+ and surface setup). `child_ms` also includes process launch, initialization, identity reporting and cleanup. Timing rows with failed status are not valid speed comparisons. Separate processes remove process-local font caches, not system-level caches; order effects, machine load and font installation can still affect results. CI smoke checks exercise Arial only and are not a performance benchmark.

The probe is not a release or an alternative renderer shipped to users. Native AOT builds retain the repository's .NET notices and provide a SHA-256 checksum.

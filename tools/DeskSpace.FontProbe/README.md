# DeskSpace Font Probe v2 (experimental, Windows x64)

1. Extract the entire ZIP to a writable local folder.
2. Double-click DeskSpace.FontProbe.exe (or run it from PowerShell). No admin, .NET SDK, WSL, or restart required.
3. Wait for all 40 cases. Each test launches a separate child process, and a slow test times out after 30 seconds; remaining cases continue.
4. Send the timestamped `font-benchmark-v2-results-*.tsv` beside the EXE to the maintainer.

This is a standalone diagnostic, not DeskSpace. It does not modify DeskSpace layouts, fonts, Windows settings or startup registration. It draws a fixed sample only into memory and sends nothing over the network. The output is unsigned. Close DeskSpace while testing if practical to minimize contention.

Five fonts (Segoe UI Semibold, Segoe UI, Tahoma, Arial, Verdana), four loading/rendering methods and two rounds are tested in interleaved order; the second round reverses the first. All cases use the same fixed sample and requested 13-pixel size.

- `family-name`: Original GDI+ font family lookup and font creation, then GDI+ text draw into premultiplied-alpha pixels.
- `logical-font`: GDI+ creation from a GDI LOGFONT, then the same GDI+ draw.
- `native-gdi`: GDI CreateFontIndirectW, SelectObject and TextOutW into a 32-bit DIB, then flush. The selected font face is reported.
- `directwrite`: DirectWrite CreateTextFormat and Direct2D software DC render target DrawText, followed by EndDraw and GdiFlush. Segoe UI Semibold requests the Segoe UI family at weight 600. The family and closest matching weight are checked after timing using DirectWrite's system collection; this does not verify per-glyph fallback.

New columns: `engine_start_ms` measures engine startup (both factories for DirectWrite; GDI has no separate startup API). `surface_ms` includes allocation/render-target preparation. `font_through_draw_ms` measures font creation through the first flushed text draw. `measured_setup_and_draw_ms` sums those three stages; `child_ms` also includes process launch, metadata checks and cleanup. The family lookup column is intentionally blank for the three methods that do not explicitly invoke GdipCreateFontFamilyFromName. Compare the combined metric to ensure a delay has not moved earlier in the pipeline.

GDI+ checks nonzero alpha pixels; GDI and D2D check non-black RGB pixels on an opaque surface. The latter methods are not production transparent-surface implementations; pixel counts and font sizing are not proof of identical text rendering. The native GDI size is requested pixels; DirectWrite size is DIPs at 96 DPI. Failed cases are recorded, not counted as successful speed measurements.

Fresh processes remove process-local font caches, not OS-level caches; order effects and machine load can still affect results. CI smoke tests draw Arial using all four methods; they are not a performance benchmark.

The probe is not a release or a replacement renderer shipped to users. Native AOT builds retain runtime notices and provide a SHA-256 checksum.

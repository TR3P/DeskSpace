# Runtime weight changes (0.3.4 working copy)

Compile-checked against the shipped WPF assemblies and the Core tests pass (101). NOT run on a live Windows desktop: validate with docs/native-first-tests.md and docs/performance-testing.md before release.

1. Overlay windows are now one decoration + one input window per Space, sized to the Space (previously two full-monitor layered windows per monitor). Clip holes for native icons are computed per window. Watch for flicker while resizing a Space, and for z-order regressions with several Spaces.
2. Ctrl+Alt override is event-driven (raw keyboard input, no key data read). A 50 ms timer runs only while the override is held, or if raw input registration fails.
3. Pulse fallback: 1 s tick; a released mouse button or key press refreshes immediately; other input (mouse movement) refreshes at most every 4 s.
4. Explorer WinEvent hook is filtered to the desktop list view's thread. If icon moves stop updating Spaces, restore thread 0 in Native.DesktopEvents.
5. Desktop list view HWND is cached (revalidated each call); a Refresh whose Shell snapshot equals the previous one skips membership, hit-testing and drawing.
6. Controls window is built on first use and destroyed when closed; logo decoded at 104 px.
7. Layout JSON uses a source-generated context (byte-identical output, test added); Save reads the existing file once.
8. csproj: workstation non-concurrent GC, TieredPGO off, ReadyToRun on publish.
9. Software-only WPF rendering (no Direct3D device); revert by deleting the ProcessRenderMode line in Program.cs.
10. Idle memory trim: 20 s after the last draw or controls-window close, compact the heap and release cold pages.

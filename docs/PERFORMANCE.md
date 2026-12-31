# Performance

## v0.4.1 (December 28, 2026)

Medians on GitHub's Windows Server 2025 machine: one 1920 × 1080 display, 4 processor cores, no graphics card. The Space is 900 × 600 pixels. Real PCs will differ, and multiple displays, 4K and an actual sign-in were not measured.

| | v0.4.0 | v0.4.1 |
| --- | ---: | ---: |
| Draw a Space: Glass / Matte / Outline | 17.5 / 24.2 / 4.4 ms | 9.0 / 9.3 / 3.3 ms |
| Pointer enters or leaves a header: Glass / Matte / Outline | 18.3 / 25.4 / 7.2 ms | 2.6 / 2.5 / 3.2 ms |
| One step of a move: Glass / Matte / Outline | 32.3 / 47.1 / 29.2 ms | 31.2 / 32.7 / 26.1 ms |

About 20 ms of each step of a move is a wait for the screen to refresh (`DwmFlush`). It keeps the background from shifting while a Space moves, so it stays.

In v0.4.0, four Spaces showed 0.16 to 0.18 seconds after the app was started, private memory was 11 to 18 MB, and idling took about 0.03% of one core. v0.4.1 was not aimed at these.

In Containers, a Space keeps its finished glass while only its items change, and hands it back after 20 seconds. On a GitHub Windows Server 2025 machine, December 31, 2026, moving the pointer to another item of a 560 × 560 Space took 6 to 13 ms of processor time before and 0.4 to 1.8 ms with it. Private memory rose from 7.5 MB to between 8.5 and 9.9 MB meanwhile, and went back.

## Startup experiment with the C# releases

> These measurements are of the C# releases. The Rust version has not been measured against them.

Desktop organization behavior is unchanged from v0.3.8. The v0.3.9 standalone build promotes the Native AOT and hybrid GDI text implementation from `experiment/native-aot`. Historical profiling code, Font Probe, and experimental workflows remain on that branch; they are not part of production. No profiling TSV is written by the new release.

### Measurements (maintainer's Windows 11 machine, December 21, 2026)

All comparisons below use four Spaces and two monitors. Times are approximate process creation to application-side ready message, not OS boot time or screen presentation. Builds were instrumented, launched in separate sessions, and measured on one machine; results are descriptive rather than performance guarantees.

| Build | Manual median (matched layout) | Automatic median (phase 2/3 profiles) |
| --- | ---: | ---: |
| Standard .NET + GDI+ | 305.53 ms (7 runs, initial profile) | 4,243.99 ms (3 runs) |
| Native AOT + GDI+ | 218.86 ms (6 runs, initial profile) | 3,290.27 ms (3 runs) |
| Native AOT + GDI text | 68.87 ms (6 runs) | 183.50 ms (3 runs) |

The six manual GDI-text runs ranged from 56.67 to 77.81 ms; the three automatic runs ranged from 171.41 to 188.93 ms. There were no recorded startup text-renderer fallbacks. Automatic startup on this computer was about 23 times faster than the phase-2 standard build. The original experimental Native AOT executable was approximately 3.86 MiB versus 81.33 MiB for the original standard standalone executable. Those are experiment results, not the size or timing of the final production package.

The earlier detailed measurements localized the multi-second delay to the first GDI+ font-family lookup. The separate Font Probe v2 compared fresh processes on opaque surfaces; native GDI delivered a median of approximately 0.68 ms versus 171.48 ms for the GDI+ family path, including setup and draw. The production renderer preserves GDI+ shapes/compositing and uses grayscale text masks with bounded caches. Its fallback uses the former GDI+ font path if a native operation fails.

### Validation

CI runs the core tests and a memory-only smoke test of the actual executable at four simulated DPI scale factors, including premultiplied alpha, text measurement/cache and opaque HDC compositing. It does not prove actual screen appearance or shell compatibility. Follow [the manual checklist](TESTING.md) on the production-configured executable before publishing. The observed cross-monitor drag handoff remains a separate follow-up. Do not claim that it was fixed in v0.3.9.

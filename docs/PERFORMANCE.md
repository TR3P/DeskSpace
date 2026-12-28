# Startup performance experiment

> These measurements are of the C# releases. The Rust version (v0.4.0) has not been measured against them.

Desktop organization behavior is unchanged from v0.3.8. The v0.3.9 standalone build promotes the Native AOT and hybrid GDI text implementation from `experiment/native-aot`. Historical profiling code, Font Probe, and experimental workflows remain on that branch; they are not part of production. No profiling TSV is written by the new release.

## Measurements (maintainer's Windows 11 machine, December 21, 2026)

All comparisons below use four Spaces and two monitors. Times are approximate process creation to application-side ready message, not OS boot time or screen presentation. Builds were instrumented, launched in separate sessions, and measured on one machine; results are descriptive rather than performance guarantees.

| Build | Manual median (matched layout) | Automatic median (phase 2/3 profiles) |
| --- | ---: | ---: |
| Standard .NET + GDI+ | 305.53 ms (7 runs, initial profile) | 4,243.99 ms (3 runs) |
| Native AOT + GDI+ | 218.86 ms (6 runs, initial profile) | 3,290.27 ms (3 runs) |
| Native AOT + GDI text | 68.87 ms (6 runs) | 183.50 ms (3 runs) |

The six manual GDI-text runs ranged from 56.67 to 77.81 ms; the three automatic runs ranged from 171.41 to 188.93 ms. There were no recorded startup text-renderer fallbacks. Automatic startup on this computer was about 23 times faster than the phase-2 standard build. The original experimental Native AOT executable was approximately 3.86 MiB versus 81.33 MiB for the original standard standalone executable. Those are experiment results, not the size or timing of the final production package.

The earlier detailed measurements localized the multi-second delay to the first GDI+ font-family lookup. The separate Font Probe v2 compared fresh processes on opaque surfaces; native GDI delivered a median of approximately 0.68 ms versus 171.48 ms for the GDI+ family path, including setup and draw. The production renderer preserves GDI+ shapes/compositing and uses grayscale text masks with bounded caches. Its fallback uses the former GDI+ font path if a native operation fails.

## Validation

CI runs the core tests and a memory-only smoke test of the actual executable at four simulated DPI scale factors, including premultiplied alpha, text measurement/cache and opaque HDC compositing. It does not prove actual screen appearance or shell compatibility. Follow [the manual checklist](TESTING.md) on the production-configured executable before publishing. The observed cross-monitor drag handoff remains a separate follow-up. Do not claim that it was fixed in v0.3.9.

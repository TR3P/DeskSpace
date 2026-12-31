# Performance

## v0.5.0 (December 31, 2026)

On GitHub's Windows Server 2025 machines, one run each, with 5 Spaces that hold 80 items and 25 items outside of them. Memory was read after four minutes, and processor time during the last three of them, while nothing happened.

| | v0.5.0 |
| --- | ---: |
| Private memory | 11.2 MB, and 1.4 MB for the process that brings back the icons after a crash |
| Processor time while idle | 0.2 s in 3 minutes, about 0.1% of one core |
| With a rule about names, and a folder of 500 shortcuts | 0.1 s in 3 minutes (2.8 s before rules read only what they need) |
| With a rule about who made an app, and the same folder | 3.8 s in 3 minutes, about 2% of one core |

Every shortcut has to be opened to find out who made its app, once a minute. That is the most work that a rule can cause.

## v0.4.1 (December 28, 2026)

Medians on GitHub's Windows Server 2025 machine: one 1920 × 1080 display, 4 processor cores, no graphics card. The Space is 900 × 600 pixels. The Outline style was removed later. Real PCs will differ, and multiple displays, 4K and an actual sign-in were not measured.

| | v0.4.0 | v0.4.1 |
| --- | ---: | ---: |
| Draw a Space: Glass / Matte / Outline | 17.5 / 24.2 / 4.4 ms | 9.0 / 9.3 / 3.3 ms |
| Pointer enters or leaves a header: Glass / Matte / Outline | 18.3 / 25.4 / 7.2 ms | 2.6 / 2.5 / 3.2 ms |
| One step of a move: Glass / Matte / Outline | 32.3 / 47.1 / 29.2 ms | 31.2 / 32.7 / 26.1 ms |

About 20 ms of each step of a move is a wait for the screen to refresh (`DwmFlush`). It keeps the background from shifting while a Space moves, so it stays.

In v0.4.0, four Spaces showed 0.16 to 0.18 seconds after the app was started, private memory was 11 to 18 MB, and idling took about 0.03% of one core. v0.4.1 was not aimed at these.

A Space keeps its finished glass while only its items change, and hands it back after 20 seconds. On a GitHub Windows Server 2025 machine, December 31, 2026, moving the pointer to another item of a 560 × 560 Space took 6 to 13 ms of processor time before and 0.4 to 1.8 ms with it. Private memory rose from 7.5 MB to between 8.5 and 9.9 MB meanwhile, and went back.

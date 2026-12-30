# Maintainer checklist

1. Work from a clean branch, follow [AGENTS.md](../AGENTS.md), and prepare a reviewed PR.
2. Run core and packaging tests; check Portable Windows build. It doesn't run on pull requests that only change documentation, or on pushes to main.
3. Follow [RELEASING.md](RELEASING.md) to prepare an unsigned draft with four verified assets.
4. Test the actual portable executable on Windows 11 using [TESTING.md](TESTING.md). Verify the checksum before manually publishing.
5. Pursue [SignPath approval](SIGNPATH.md) before enabling signing.

The supported standalone Windows x64 release is a single executable built with Rust. Download DeskSpace.exe and double-click; no runtime install is required.

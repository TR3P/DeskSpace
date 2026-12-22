# Maintainer checklist

1. Work from a clean branch, follow [AGENTS.md](../AGENTS.md), and prepare a reviewed PR.
2. Run core and packaging tests; check both Windows CI and Portable Windows build.
3. Follow [RELEASING.md](RELEASING.md) to prepare an unsigned draft with four verified assets.
4. Test the actual portable executable on Windows 11 using [TESTING.md](TESTING.md). Verify the checksum before manually publishing.
5. Pursue [SignPath approval](SIGNPATH.md) for the Native AOT executable before enabling signing.

The supported standalone Windows x64 release uses Native AOT and hybrid GDI/GDI+ rendering. Download DeskSpace.exe and double-click; no runtime install is required. The conventional build is a developer option only.

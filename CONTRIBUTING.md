# Contributing

Report bugs using GitHub Issues with the Desk Space version, Windows build, monitor arrangement, scaling, and steps to reproduce. Avoid posting your desktop layout file, personal desktop names or sensitive screenshots.

Build on Windows with Rust and the Visual Studio C++ build tools using `./build.ps1`. Run the core tests on any system with `cargo test --lib`. Follow [manual testing](docs/TESTING.md) for shell/UI changes.

Keep changes focused; describe the problem, test results, and any native Windows interaction changes in pull requests. The output of `scripts/Build-Portable.ps1` is the only public release target. Do not commit binaries, personal data, signing secrets, or certificates. Contributions are made under the project MIT license. Maintainers review changes before merging or signing releases.

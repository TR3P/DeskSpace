# Contributing

Report bugs using GitHub Issues with the Desk Space version, Windows build, monitor arrangement, scaling, and steps to reproduce. Avoid posting your desktop layout file, personal desktop names or sensitive screenshots.

Build on Windows with the .NET 10 SDK using `./build.ps1`. Run the core tests independently with `dotnet run --project tests/DeskSpace.Core.Tests -c Release`. Follow [manual testing](docs/TESTING.md) for shell/UI changes.

Keep changes focused; describe the problem, test results, and any native Windows interaction changes in pull requests. Win32 Native AOT is the only public release target; conventional .NET builds are for development. Do not commit binaries, personal data, signing secrets, or certificates. Contributions are made under the project MIT license. Maintainers review changes before merging or signing releases.

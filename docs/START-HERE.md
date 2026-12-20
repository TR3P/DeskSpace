# Maintainer checklist

1. Confirm ownership/permission for all source and artwork and the MIT license; personalize LICENSE and Directory.Build.props if desired.
2. Replace the owner and role placeholders in CODE_SIGNING.md with real GitHub identities.
3. Follow [RELEASING.md](RELEASING.md) to create a public repository and run CI.
4. Test the generated unsigned ZIP in Windows 11 using [TESTING.md](TESTING.md).
5. Create and review the draft v0.3.4 preview and then publish manually.
6. [Apply to SignPath Foundation](SIGNPATH.md) once the project meets their release and reputation requirements. Configure credentials and approved policies only when accepted.

## Portable build

This source package uses the pre-AOT v0.3.4 baseline. It adds a self-contained, single-file Windows x64 publish target; the only app-source edit replaces the dotnet-host-only Assembly.Location fallback with AppContext.BaseDirectory. For users, download DeskSpace.exe and double-click. The framework-dependent workflow remains available. See RELEASING.md for the portable workflow and signing caveats.

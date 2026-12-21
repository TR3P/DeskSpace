# Maintainer checklist

1. Confirm ownership/permission for all source and artwork and the MIT license; personalize LICENSE and Directory.Build.props if desired.
2. Replace the owner and role placeholders in CODE_SIGNING.md with real GitHub identities.
3. Follow [RELEASING.md](RELEASING.md) to create a public repository and run CI.
4. Test the generated unsigned ZIP in Windows 11 using [TESTING.md](TESTING.md).
5. Create and review the draft v0.3.4 preview and then publish manually.
6. [Apply to SignPath Foundation](SIGNPATH.md) once the project meets their release and reputation requirements. Configure credentials and approved policies only when accepted.

## Portable build

The supported v0.3.9 standalone Windows x64 executable uses Native AOT and the hybrid text renderer. Download DeskSpace.exe and double-click. The framework-dependent workflow remains available for development and optional legacy signing. See RELEASING.md for the portable workflow and signing caveats.

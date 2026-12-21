# Publish Desk Space on GitHub

## Automated standalone draft release (recommended)

From WSL, with Git, GitHub CLI, Python 3 and Codex signed in to ChatGPT, prepare a version-update PR first (update Directory.Build.props, both manifests, README and changelog). Merge it and sync the default branch. For example, for v0.3.9:

```bash
git switch main
git pull --ff-only
./scripts/create-release.sh v0.3.9 --preview
./scripts/create-release.sh v0.3.9
```

The command requires the requested version to match all committed build metadata and the local default branch to match its remote. It compares against the latest published version, proposes release notes using local Codex, and asks before pushing a new tag and starting **Prepare portable draft release**. The workflow builds from the exact tag, verifies all four assets and leaves an unsigned draft prerelease. It never publishes, signs or replaces an existing release. The WSL session can close after successful dispatch. Check Actions and Releases, download and test the executable on Windows, verify its checksum, and manually publish only when satisfied.

If dispatch fails after the tag is pushed, check Actions first; retry with `--resume` only if no release exists and the tag still points to the current reviewed commit. A failed run can be rerun in Actions; if a partial draft exists, inspect it and resolve it manually rather than overwriting it. Do not move or delete a published tag. `--preview` does not push tags or start workflows. The command does not bump versions itself.

## Standalone portable download

Run **Actions > Portable Windows build > Run workflow** on the reviewed branch or matching version tag. It runs core tests, builds and smoke-tests the unsigned, self-contained Native AOT executable, validates version metadata, and uploads one artifact named `DeskSpace-portable-unsigned` containing four versioned files (using v0.3.9 as an example):

- `DeskSpace-v0.3.9.exe`
- `DeskSpace-v0.3.9.exe.sha256`
- `DeskSpace-v0.3.9-NOTICES.txt`
- `DeskSpace-v0.3.9-source-update.zip` (tracked source from the exact checkout commit)

Download the artifact, extract it, verify the executable checksum, test it on Windows, and attach the four files to a draft release manually. Source and packaging PRs also run this workflow without publishing anything. The supported standalone build is Native AOT; local compilation requires the .NET 10 SDK, Visual Studio C++ desktop workload and Windows SDK. A local Windows build can use `./scripts/Build-Portable.ps1` followed by `python scripts/package-portable-release.py` (Python 3.11+ and Git required; use a clean committed checkout and fresh output directory). No PowerShell or runtime install is needed for users. The existing optional framework-dependent draft release and SignPath workflow remain separate and do not sign the Native AOT executable; do not claim the bundled executable is signed until an approved signing configuration has been verified.


This repository is ready for an initial public preview, but does not publish anything automatically. The Windows x64 Win32 build is the release target. Do not upload `bin`, `obj`, the supplied historical executable ZIP or personal layout files as source.

## 1. Before making the repository public

- Confirm the source and artwork may be distributed under MIT; edit the copyright holder in LICENSE and Directory.Build.props if appropriate.
- Fill in your real GitHub handle and contributor/approver roles in CODE_SIGNING.md.
- Add actual screenshots to the README if desired (redact private files).
- Enable GitHub two-factor authentication, private vulnerability reporting and appropriate repository protections. Require Windows CI to pass before merging where feasible. Restrict release-tag creation to trusted maintainers.
- Review and pin all third-party workflow actions to their verified full commit SHAs before enabling signing. The prepared workflows use major-version tags for easy initial setup; review them and SDK/toolchain versions when updating.
- Run the [manual release checklist](TESTING.md) on Windows 11 using the actual CI build.

## 2. Create the repository

Create an empty public repository on GitHub, for example `DeskSpace`. Do not initialize another README or license; this package includes them. Extract the source ZIP and run these commands from inside the DeskSpace folder:

```powershell
git init -b main
git add .
git commit -m "Prepare Desk Space v0.3.4 public preview"
git remote add origin https://github.com/YOUR-HANDLE/DeskSpace.git
git push -u origin main
```

Alternatively, use GitHub Desktop to publish the folder, making sure **Keep this code private** is unchecked if you intend this to be open source. Ensure hidden `.github` and `.gitignore` are included. Review all staged files before pushing.

In the repository Actions tab, confirm Windows CI succeeds. It runs the existing core test suite, publishes the Win32 build and uploads an explicitly unsigned ZIP and checksum without making a public release.

## 3. Build and package locally (Windows)

Install [the .NET 10 SDK](https://dotnet.microsoft.com/download/dotnet/10.0) and PowerShell. From repository root:

```powershell
./build.ps1
./scripts/Package-Release.ps1 -PublishDirectory artifacts/win-x64-framework-dependent
```

The resulting ZIP and separate SHA-256 file appear in `artifacts/release/`. Packaging refuses unexpected binaries, wrong product metadata and pre-existing output files. For a fresh package use a new clean output directory or remove the previous package files intentionally.

Optional developer builds (not supported public release artifacts):

```powershell
./build.ps1 -Runtime win-arm64
./build.ps1 -SelfContained
./build.ps1 -Wpf
```

The prior WPF source requires the Windows Desktop Runtime when framework-dependent. Do not use these optional outputs with the release/signing scripts.

## 4. Prepare a framework-dependent draft GitHub release (legacy / optional signing)

Once main contains the reviewed release source, install and authenticate the [GitHub CLI](https://cli.github.com/) with `gh auth login`. The version in Directory.Build.props and manifests must agree with the intended tag.

```powershell
git checkout main
git pull --ff-only
git tag -a v0.3.4 -m "Desk Space v0.3.4"
git push origin v0.3.4
gh workflow run release.yml --ref v0.3.4 -f sign=false
```

This builds the exact tag on a GitHub Windows runner, tests it, packages the resulting files, and creates a **draft prerelease**. Tagging alone does not publish a release. Watch the run in Actions. In Releases, inspect the draft, test the downloaded ZIP on Windows, verify the checksum, edit release notes with real test findings, and then publish manually.

Use `-f sign=true` only after [SignPath setup](SIGNPATH.md) is complete. A signing failure stops the workflow; there is no silent unsigned fallback. If a draft already exists, GitHub will refuse a second release creation for that tag. Review or delete the unpublished draft before retrying; do not replace publicly released artifacts under an existing version.

## 5. Verify downloaded packages

```powershell
Get-FileHash .\DeskSpace-v0.3.4-win-x64-framework-dependent-unsigned.zip -Algorithm SHA256
```

Compare against the companion .sha256 text. For signed packages, extract all files, then run:

```powershell
Get-AuthenticodeSignature .\DeskSpace\DeskSpace.exe
Get-AuthenticodeSignature .\DeskSpace\DeskSpace.dll
Get-AuthenticodeSignature .\DeskSpace\DeskSpace.Core.dll
```

All should report Valid and the expected project-approved publisher. A checksum protects against corruption or mismatches; it does not independently prove publisher identity. Never call an unsigned build signed.

## Future versions

Change Version in Directory.Build.props, update both Windows application manifests, the README and CHANGELOG, run tests, and create a new matching tag. Repeat the draft-release review. Keep release assets immutable once published.

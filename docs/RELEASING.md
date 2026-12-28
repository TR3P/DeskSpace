# Publish Desk Space on GitHub

## Automated standalone draft release (recommended)

From WSL, with Git, GitHub CLI, Python 3 and Codex signed in to ChatGPT, prepare a version-update PR first (update Cargo.toml, Cargo.lock, assets/app.manifest, README and changelog). Merge it and sync the default branch. For example, for v0.3.10:

```bash
git switch main
git pull --ff-only
./scripts/create-release.sh v0.3.10 --preview
./scripts/create-release.sh v0.3.10
```

The command requires the requested version to match all committed build metadata and the local default branch to match its remote. It compares against the latest published version, proposes release notes using local Codex, and asks before pushing a new tag and starting **Prepare portable draft release**. The workflow builds from the exact tag, verifies all four assets and leaves an unsigned draft prerelease. It never publishes, signs or replaces an existing release. The WSL session can close after successful dispatch. Check Actions and Releases, download and test the executable on Windows, verify its checksum, and manually publish only when satisfied.

If dispatch fails after the tag is pushed, check Actions first; retry with `--resume` only if no release exists and the tag still points to the current reviewed commit. A failed run can be rerun in Actions; if a partial draft exists, inspect it and resolve it manually rather than overwriting it. Do not move or delete a published tag. `--preview` does not push tags or start workflows. The command does not bump versions itself.

## Standalone portable download

Run **Actions > Portable Windows build > Run workflow** on the reviewed branch or matching version tag. It runs core tests, builds and smoke-tests the unsigned, standalone executable, validates version metadata, and uploads one artifact named `DeskSpace-portable-unsigned` containing four versioned files (using v0.3.10 as an example):

- `DeskSpace-v0.3.10.exe`
- `DeskSpace-v0.3.10.exe.sha256`
- `DeskSpace-v0.3.10-NOTICES.txt`
- `DeskSpace-v0.3.10-source-update.zip` (tracked source from the exact checkout commit)

Download the artifact, extract it, verify the executable checksum, test it on Windows, and attach the four files to a draft release manually. Source and packaging PRs also run this workflow without publishing anything. Local compilation requires Rust, the Visual Studio C++ desktop workload and Windows SDK. A local Windows build can use `./scripts/Build-Portable.ps1` followed by `python scripts/package-portable-release.py` (Python 3.11+ and Git required; use a clean committed checkout and fresh output directory). No PowerShell or runtime install is needed for users. It is the only supported public distribution. Signing is not enabled; see [SignPath preparation](SIGNPATH.md).


## Developer build (Windows)

Install Rust and the Visual Studio C++ build tools, then run:

```powershell
./build.ps1
python tests/test_portable_packaging.py
```

`artifacts/win-x64/` is for development and CI. Publish only what the portable workflow packages, with its notices and checksum.

## Verify the public download

```powershell
Get-FileHash .\DeskSpace-v0.3.10.exe -Algorithm SHA256
Get-AuthenticodeSignature .\DeskSpace-v0.3.10.exe
```

Compare the hash against the attached checksum. The current release is unsigned; do not represent it otherwise. Follow [TESTING.md](TESTING.md) before manually publishing the draft.

## Future versions and signing

Bump the version in Cargo.toml, Cargo.lock, assets/app.manifest, README and CHANGELOG. Never modify an existing published tag or its assets. Signing will be a separately reviewed integration into the portable draft workflow once SignPath approves the artifact and configuration; see [SIGNPATH.md](SIGNPATH.md). A requested signed release must fail closed if verification fails.

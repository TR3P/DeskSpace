#!/usr/bin/env python3
"""Assemble the four unsigned portable release assets from a committed checkout."""
from pathlib import Path, PurePosixPath
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET
import zipfile


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root).decode("utf-8").strip()


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def forbidden(name):
    parts = PurePosixPath(name.lower()).parts
    leaf = parts[-1]
    return (
        any(p in {"bin", "obj", "artifacts", ".git", ".vs", ".idea"} for p in parts)
        or leaf in {"layout.json", "original-positions.json", ".env"}
        or leaf.startswith(".env.")
        or PurePosixPath(leaf).suffix in {
            ".exe", ".dll", ".zip", ".pfx", ".p12", ".snk", ".pem", ".key", ".user", ".suo", ".log"
        }
    )


def package(root):
    version = ET.parse(root / "Directory.Build.props").findtext("./PropertyGroup/Version")
    if not version or not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Expected a three-part numeric version in Directory.Build.props.")
    for rel in ("src/DeskSpace.Win32/app.manifest", "src/DeskSpace/app.manifest"):
        identity = ET.parse(root / rel).find("{urn:schemas-microsoft-com:asm.v1}assemblyIdentity")
        if identity is None or identity.get("version") != version + ".0":
            raise ValueError(f"Version mismatch in {rel}.")
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and os.environ.get("GITHUB_REF_NAME") != f"v{version}":
        raise ValueError("Release tag does not match the application version.")
    if subprocess.run(["git", "diff", "--quiet", "HEAD", "--"], cwd=root).returncode:
        raise ValueError("Tracked checkout changes found; package a clean committed build.")
    commit = git(root, "rev-parse", "HEAD")
    if os.environ.get("GITHUB_SHA") and os.environ["GITHUB_SHA"] != commit:
        raise ValueError("Checkout does not match the workflow commit.")

    dist = root / "artifacts/portable-win-x64/distribution"
    expected = {"DeskSpace.exe", "DeskSpace.exe.sha256", "DeskSpace-NOTICES.txt"}
    if {p.name for p in dist.iterdir()} != expected:
        raise ValueError("Expected exactly the executable, checksum and notices from Build-Portable.ps1.")
    for name in expected:
        if not (dist / name).is_file() or (dist / name).stat().st_size == 0:
            raise ValueError(f"Missing or empty build output: {name}")
    original_hash = sha256(dist / "DeskSpace.exe")
    checksum = (dist / "DeskSpace.exe.sha256").read_text(encoding="ascii").split()
    if checksum != [original_hash, "DeskSpace.exe"]:
        raise ValueError("Generated executable does not match the build checksum.")

    output = root / "artifacts/portable-release"
    if output.exists():
        raise FileExistsError("Release output already exists; use a fresh build directory.")
    output.parent.mkdir(parents=True, exist_ok=True)
    stem = f"DeskSpace-v{version}"
    # Create the complete package before exposing the output directory.
    with tempfile.TemporaryDirectory(prefix="package-", dir=output.parent) as temp:
        staging = Path(temp) / "distribution"
        staging.mkdir()
        exe = staging / f"{stem}.exe"
        shutil.copyfile(dist / "DeskSpace.exe", exe)
        if sha256(exe) != original_hash:
            raise ValueError("Copied executable failed checksum verification.")
        (staging / f"{stem}.exe.sha256").write_text(f"{original_hash}  {exe.name}\n", encoding="ascii")
        shutil.copyfile(dist / "DeskSpace-NOTICES.txt", staging / f"{stem}-NOTICES.txt")
        archive = staging / f"{stem}-source-update.zip"
        git(root, "archive", "--format=zip", "--prefix=DeskSpace/", f"--output={archive}", commit)
        with zipfile.ZipFile(archive) as source:
            if source.comment.decode("ascii") != commit or source.testzip() is not None:
                raise ValueError("Source archive is corrupt or does not match the checkout commit.")
            for entry in source.infolist():
                if entry.is_dir():
                    continue
                name = entry.filename
                if not name.startswith("DeskSpace/") or forbidden(name.removeprefix("DeskSpace/")):
                    raise ValueError(f"Unexpected source archive contents: {name}")
            if "DeskSpace/Directory.Build.props" not in source.namelist() or "DeskSpace/LICENSE" not in source.namelist():
                raise ValueError("Source archive lacks required project metadata or license.")
        if output.exists():
            raise FileExistsError("Release output already exists.")
        staging.rename(output)
    print(f"Packaged unsigned portable release v{version} from {commit}:")
    for path in sorted(output.iterdir()):
        print(f"  {path.name} ({path.stat().st_size:,} bytes)")


if __name__ == "__main__":
    try:
        root = Path(git(Path.cwd(), "rev-parse", "--show-toplevel"))
        package(root)
    except (OSError, ValueError, ET.ParseError, subprocess.CalledProcessError, zipfile.BadZipFile) as exc:
        sys.exit(f"Release packaging failed: {exc}")

"""Tests for release packaging without requiring a Windows build."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zipfile

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/package-portable-release.py"


class PackagingTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.invalid")
        self.write("Directory.Build.props", "<Project><PropertyGroup><Version>0.3.6</Version></PropertyGroup></Project>")
        manifest = '<assembly xmlns="urn:schemas-microsoft-com:asm.v1"><assemblyIdentity version="0.3.6.0" name="DeskSpace"/></assembly>'
        self.write("src/DeskSpace.Win32/app.manifest", manifest)
        self.write("src/DeskSpace/app.manifest", manifest)
        self.write("LICENSE", "fixture license")
        self.write("README.md", "fixture source")
        self.git("add", ".")
        self.git("commit", "-qm", "fixture")
        self.dist = self.root / "artifacts/portable-win-x64/distribution"
        self.dist.mkdir(parents=True)
        exe = self.dist / "DeskSpace.exe"
        exe.write_bytes(b"fixture executable")
        self.digest = hashlib.sha256(exe.read_bytes()).hexdigest()
        (self.dist / "DeskSpace.exe.sha256").write_text(f"{self.digest}  DeskSpace.exe\n", encoding="ascii")
        (self.dist / "DeskSpace-NOTICES.txt").write_text("fixture notices", encoding="utf-8")
        self.out = self.root / "artifacts/portable-release"

    def write(self, rel, content):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content, encoding="utf-8")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root).decode().strip()

    def run_package(self, **extra_env):
        env = {k: v for k, v in os.environ.items() if k not in {"GITHUB_SHA", "GITHUB_REF_TYPE", "GITHUB_REF_NAME"}}
        env.update(extra_env)
        return subprocess.run([sys.executable, str(SCRIPT)], cwd=self.root, env=env, capture_output=True, text=True)

    def test_four_assets(self):
        self.write("untracked.txt", "not source")
        run = self.run_package(GITHUB_SHA=self.git("rev-parse", "HEAD"))
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertEqual({p.name for p in self.out.iterdir()}, {
            "DeskSpace-v0.3.6.exe", "DeskSpace-v0.3.6.exe.sha256",
            "DeskSpace-v0.3.6-NOTICES.txt", "DeskSpace-v0.3.6-source-update.zip"})
        self.assertEqual((self.out / "DeskSpace-v0.3.6.exe.sha256").read_text().strip(),
                         f"{self.digest}  DeskSpace-v0.3.6.exe")
        with zipfile.ZipFile(self.out / "DeskSpace-v0.3.6-source-update.zip") as source:
            self.assertEqual(source.comment.decode(), self.git("rev-parse", "HEAD"))
            self.assertIsNone(source.testzip())
            self.assertNotIn("DeskSpace/untracked.txt", source.namelist())
            self.assertFalse(any("/artifacts/" in name for name in source.namelist()))
        self.assertNotEqual(self.run_package().returncode, 0)

    def test_bad_checksum(self):
        (self.dist / "DeskSpace.exe").write_bytes(b"modified")
        self.assertNotEqual(self.run_package().returncode, 0)
        self.assertFalse(self.out.exists())

    def test_tag_mismatch(self):
        self.assertNotEqual(self.run_package(GITHUB_REF_TYPE="tag", GITHUB_REF_NAME="v0.3.7").returncode, 0)
        self.assertFalse(self.out.exists())

    def test_dirty_checkout(self):
        self.write("README.md", "modified")
        self.assertNotEqual(self.run_package().returncode, 0)
        self.assertFalse(self.out.exists())

    def test_tracked_binary_refused(self):
        self.write("old.exe", "not source")
        self.git("add", "old.exe")
        self.git("commit", "-qm", "bad file")
        self.assertNotEqual(self.run_package().returncode, 0)
        self.assertFalse(self.out.exists())

    def test_missing_notices(self):
        (self.dist / "DeskSpace-NOTICES.txt").unlink()
        self.assertNotEqual(self.run_package().returncode, 0)
        self.assertFalse(self.out.exists())

    def test_manifest_mismatch(self):
        rel = "src/DeskSpace.Win32/app.manifest"
        self.write(rel, (self.root / rel).read_text().replace("0.3.6.0", "0.3.5.0"))
        self.git("add", rel)
        self.git("commit", "-qm", "mismatched manifest")
        self.assertNotEqual(self.run_package().returncode, 0)
        self.assertFalse(self.out.exists())


if __name__ == "__main__":
    unittest.main()

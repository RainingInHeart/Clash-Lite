"""Offline tests for what this fork adds to packaging: `X.Y.Z+ui.N` versions and its own URLs."""
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import installer
import package
import verify_release

REPO = "https://github.com/RainingInHeart/Clash-Lite"


class CustomReleaseTests(unittest.TestCase):
    def test_build_metadata_stays_out_of_asset_names(self):
        official = {"CLASHLITE_OFFICIAL_RELEASE": "1"}
        self.assertEqual(verify_release.asset_version("0.6.1+ui.2"), "0.6.1.ui.2")
        self.assertEqual(verify_release.asset_version("0.6.1-fix"), "0.6.1-fix")
        self.assertEqual(
            package.artifact_stem("windows", "x64", env=official, official_version="0.6.1+ui.2"),
            "ClashLite-0.6.1.ui.2-windows-x64",
        )
        # The version shown to people keeps its real spelling.
        self.assertEqual(
            package.artifact_version(env=official, official_version="0.6.1+ui.2"),
            "0.6.1+ui.2",
        )
        self.assertIn(
            "ClashLite-0.6.1.ui.2-windows-x64-setup.exe",
            verify_release.expected_filenames("0.6.1+ui.2"),
        )

    def test_installer_versions_accept_build_metadata(self):
        self.assertEqual(installer.package_version("0.6.1+ui.2"), "0.6.1+ui.2")
        self.assertEqual(installer.file_version("0.6.1+ui.2"), "0.6.1.0")

    def test_installed_copy_points_back_at_this_fork(self):
        iss = (package.ROOT / "scripts/windows.iss").read_text(encoding="utf-8")
        self.assertIn(f"AppUpdatesURL={REPO}/releases", iss)
        self.assertEqual(installer.REPO_URL, REPO)
        cargo = (package.ROOT / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn(f'repository = "{REPO}"', cargo)

    def test_release_with_build_metadata_verifies_end_to_end(self):
        version = "0.6.1+ui.2"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            root.mkdir()
            (root / "Cargo.toml").write_text(
                '[package]\nname = "clashlite"\nversion.workspace = true\n\n'
                f'[workspace.package]\nversion = "{version}"\n',
                encoding="utf-8",
            )
            artifacts = Path(tmp) / "artifacts"
            artifacts.mkdir()
            for name in verify_release.expected_filenames(version):
                path = artifacts / name
                if path.suffix == ".zip":
                    with zipfile.ZipFile(path, "w") as z:
                        z.writestr("dummy.txt", b"hello" * 64)
                else:
                    magic = verify_release.MAGIC_BY_EXT.get(path.suffix.lower(), b"")
                    path.write_bytes(magic + b"x" * 256)
            sums = artifacts / "SHA256SUMS.txt"
            files = verify_release.verify_release(
                artifacts, f"v{version}", root=root, write_sums=sums, min_size=64
            )
            self.assertEqual(len(files), len(verify_release.EXPECTED_SUFFIXES))
            self.assertNotIn("+", sums.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()

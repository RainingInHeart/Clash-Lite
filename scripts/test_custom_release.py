"""Offline tests for what this fork adds: `X.Y.Z+ui.N` versions, its own URLs and release notes."""
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import changelog
import custom_release
import installer
import package
import verify_release

REPO = "RainingInHeart/Clash-Lite"
URL = f"https://github.com/{REPO}"


def write_repo(root, version):
    root.mkdir()
    (root / "Cargo.toml").write_text(
        '[package]\nname = "clashlite"\nversion.workspace = true\n'
        'repository = "https://example.com/upstream"\n\n'
        f'[workspace.package]\nversion = "{version}"\n',
        encoding="utf-8",
    )
    (root / "Cargo.lock").write_text(
        '[[package]]\nname = "clashlite"\n'
        f'version = "{version}"\n\n[[package]]\nname = "other"\nversion = "{version}"\n',
        encoding="utf-8",
    )


class CustomPackagingTests(unittest.TestCase):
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
            package.artifact_version(env=official, official_version="0.6.1+ui.2"), "0.6.1+ui.2"
        )

    def test_installer_versions_accept_build_metadata(self):
        self.assertEqual(installer.package_version("0.6.1+ui.2"), "0.6.1+ui.2")
        self.assertEqual(installer.file_version("0.6.1+ui.2"), "0.6.1.0")

    def test_installed_copy_points_back_at_this_fork(self):
        iss = (package.ROOT / "scripts/windows.iss").read_text(encoding="utf-8")
        self.assertIn(f"AppUpdatesURL={URL}/releases", iss)
        self.assertEqual(installer.REPO_URL, URL)
        cargo = (package.ROOT / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn(f'repository = "{URL}"', cargo)

    def test_release_with_build_metadata_verifies_end_to_end(self):
        version = "0.6.1+ui.2"
        with tempfile.TemporaryDirectory() as tmp:
            write_repo(Path(tmp) / "repo", version)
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
                artifacts, f"v{version}", root=Path(tmp) / "repo", write_sums=sums, min_size=64
            )
            self.assertEqual(len(files), len(verify_release.EXPECTED_SUFFIXES))
            self.assertNotIn("+", sums.read_text(encoding="utf-8"))


class CustomReleaseTests(unittest.TestCase):
    def test_fix_rebuilds_are_the_newest_release_of_the_same_base(self):
        tags = ["v0.6.1", "v0.6.0", "v0.6.1-fix", "v0.6.2-rc.1", "v0.5.1+ui.1", "v0.10.0-beta.1"]
        self.assertEqual(custom_release.latest_stable(tags), "v0.6.1-fix")
        self.assertEqual(custom_release.latest_stable([*tags, "v0.6.2"]), "v0.6.2")
        self.assertEqual(custom_release.base_version("v0.6.1-fix"), "0.6.1")
        with self.assertRaises(ValueError):
            custom_release.latest_stable(["v0.6.2-rc.1"])

    def test_revisions_count_up_per_base(self):
        published = {"v0.6.1+ui.2", "v0.6.1+ui.10", "v0.6.0+ui.30", "v0.6.1"}
        self.assertEqual(custom_release.next_version("0.6.1", published), "0.6.1+ui.11")
        self.assertEqual(custom_release.next_version("0.6.2", published), "0.6.2+ui.1")

    def test_version_and_repository_are_written_together(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "repo"
            write_repo(root, "0.6.1-fix")
            custom_release.set_version(root, "0.6.1+ui.3", URL)
            self.assertEqual(verify_release.check_workspace_versions(root), "0.6.1+ui.3")
            self.assertIn(f'repository = "{URL}"', (root / "Cargo.toml").read_text(encoding="utf-8"))
            self.assertIn(
                'name = "other"\nversion = "0.6.1-fix"', (root / "Cargo.lock").read_text(encoding="utf-8")
            )

    def test_upstream_entries_cover_the_gap_and_skip_other_platforms(self):
        sections = {
            "Unreleased": {"首页·尚未发布": (False, "a")},
            "v0.6.1-fix": {"更新·新弹窗": (False, "b"), "macOS·托盘": (False, "c")},
            "v0.6.1": {"关于·居中": (False, "d"), "关于·撤回": (True, "e")},
            "v0.6.1-rc.1": {"关于·预览": (False, "f")},
            "v0.6.0": {"首页·旧": (False, "g")},
        }
        self.assertEqual(
            custom_release.upstream_entries(sections, "v0.6.0", "v0.6.1-fix"),
            ["- **更新·新弹窗**：b", "- **关于·居中**：d"],
        )
        self.assertEqual(custom_release.upstream_entries(sections, "v0.6.1-fix", "v0.6.1-fix"), [])
        many = {"v0.6.2": {f"首页·{n}": (False, "x") for n in range(20)}}
        entries = custom_release.upstream_entries(many, "v0.6.1", "v0.6.2")
        self.assertEqual(len(entries), custom_release.MAX_UPSTREAM_ENTRIES + 1)
        self.assertIn("8 项", entries[-1])

    def test_notes_link_escaped_tags_and_keep_the_section_the_client_reads(self):
        notes = custom_release.release_notes("0.6.1+ui.2", "v0.6.1-fix", ["- **界面·a**：b"], REPO)
        self.assertIn("/releases/download/v0.6.1%2Bui.2/ClashLite-0.6.1.ui.2-windows-x64-setup.exe", notes)
        shown = notes.split("## 本版更新\n", 1)[1].split("\n## ", 1)[0]
        self.assertEqual(shown.strip(), "- **界面·a**：b")
        self.assertIn("v0.6.1-fix", custom_release.release_notes("0.6.1+ui.2", "v0.6.1-fix", [], REPO))

    def test_custom_log_entries_fit_the_update_dialog(self):
        path = package.ROOT / custom_release.CUSTOM_LOG
        headings = [
            line[3:].split(" - ")[0]
            for line in path.read_text(encoding="utf-8").splitlines() if line.startswith("## ")
        ]
        self.assertTrue(headings)
        for heading in headings:
            entries = custom_release.custom_entries(heading.removeprefix("v"), path)
            self.assertTrue(entries, heading)
            for entry in entries:
                with self.subTest(entry=entry):
                    match = changelog.ENTRY.fullmatch(entry)
                    self.assertIsNotNone(match)
                    self.assertLessEqual(len(match[2]), changelog.MAX_TITLE_LEN)
                    self.assertLessEqual(len(entry), changelog.MAX_LINE_LEN)


if __name__ == "__main__":
    unittest.main()

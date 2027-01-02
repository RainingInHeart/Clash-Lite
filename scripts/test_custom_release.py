"""Offline tests for fork packaging, low-conflict auto-sync, replay attribution & theme guards."""
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import unittest
from unittest import mock
import zipfile

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import changelog
import custom_release
import custom_screenshots
import installer
import package
import sync_replay
import verify_release

REPO = "RainingInHeart/Clash-Lite"
URL = f"https://github.com/{REPO}"

FORBIDDEN_UPSTREAM_BLUES = (
    "146cd6", "1677e6", "53a6ff", "1f87f5", "3695f8",
    "1266c7", "3096ff", "1e84f0", "284e78", "7ebfff",
    "1c334d", "e8f3ff", "233f5e", "d8ebff", "2f63d0",
)
FORBIDDEN_ABOUT_SVG_BLUES = FORBIDDEN_UPSTREAM_BLUES + (
    "d8ecff", "3283ef", "145ccc", "142b50", "2562a9", "6ab5ff",
)


def write_repo(root, version, *, extra_members=(), extra_deps=""):
    root.mkdir(parents=True, exist_ok=True)
    members = ['"."', *(f'"{m}"' for m in extra_members)]
    member_block = ",\n    ".join(members)
    (root / "Cargo.toml").write_text(
        '[package]\nname = "clashlite"\nversion.workspace = true\n'
        'repository = "https://example.com/upstream"\n\n'
        f'[workspace]\nmembers = [\n    {member_block},\n]\n\n'
        f'[workspace.package]\nversion = "{version}"\n\n'
        f"[dependencies]\n{extra_deps}",
        encoding="utf-8",
    )
    lock_blocks = [
        f'[[package]]\nname = "clashlite"\nversion = "{version}"\n',
        f'[[package]]\nname = "other"\nversion = "{version}"\n',
    ]
    for member in extra_members:
        crate_name = Path(member).name
        member_dir = root / member
        member_dir.mkdir(parents=True, exist_ok=True)
        (member_dir / "Cargo.toml").write_text(
            f'[package]\nname = "{crate_name}"\nversion.workspace = true\n',
            encoding="utf-8",
        )
        lock_blocks.append(f'[[package]]\nname = "{crate_name}"\nversion = "{version}"\n')
    (root / "Cargo.lock").write_text("\n".join(lock_blocks), encoding="utf-8")


def _git(repo, *args):
    done = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True, text=True, encoding="utf-8", errors="replace", check=True,
    )
    return done.stdout.strip()


def _init_synthetic_fork(tmp_path):
    """Create a realistic synthetic upstream + fork git repo anchored at v0.7.0."""
    repo = tmp_path / "repo"
    write_repo(repo, "0.7.0", extra_members=("crates/clashlite-android-ffi",))
    (repo / "src" / "ui").mkdir(parents=True)
    (repo / "src" / "ui_shared").mkdir(parents=True)
    (repo / "assets" / "settings").mkdir(parents=True)
    (repo / "assets" / "custom").mkdir(parents=True)
    (repo / "src" / "updater.rs").write_text(
        'const API: &str = "https://api.github.com/repos/ClashLite/Clash-Lite/releases/latest";\n'
        "fn helper() -> usize { 1 }\n",
        encoding="utf-8",
    )
    (repo / "src" / "ui" / "shell.rs").write_text(
        "fn titlebar() {}\nfn sidebar_active() { /* upstream */ }\nfn footer() {}\n",
        encoding="utf-8",
    )
    (repo / "src" / "ui" / "pages.rs").write_text("fn page_body() -> i32 { 1 }\n", encoding="utf-8")
    (repo / "assets" / "settings" / "theme-light.svg").write_text(
        '<svg viewBox="0 0 180 84"><rect fill="#e5e9ef"/></svg>\n', encoding="utf-8"
    )
    (repo / "ChangeLog.md").write_text(
        "# 更新日志\n\n## Unreleased\n\n## v0.7.0 - 2027-01-02\n\n1. **界面·初始**：ok\n",
        encoding="utf-8",
    )

    _git(repo, "init", "-b", "upstream")
    _git(repo, "config", "user.name", "test")
    _git(repo, "config", "user.email", "test@example.invalid")
    _git(repo, "add", "-A")
    _git(repo, "commit", "-m", "Release v0.7.0")
    _git(repo, "tag", "v0.7.0")

    _git(repo, "checkout", "-b", "fork")
    custom_release.set_version(repo, "0.7.0+ui.1", URL)
    (repo / "src" / "updater.rs").write_text(
        'const API: &str = "https://api.github.com/repos/RainingInHeart/Clash-Lite/releases/latest";\n'
        "fn helper() -> usize { 1 }\n",
        encoding="utf-8",
    )
    (repo / "src" / "ui" / "shell.rs").write_text(
        "fn titlebar() {}\nfn sidebar_active() { /* warm terracotta */ }\nfn footer() {}\n",
        encoding="utf-8",
    )
    (repo / "src" / "ui_shared" / "theme_custom.rs").write_text(
        "pub const ACCENT: u32 = 0xbd5635;\n", encoding="utf-8"
    )
    (repo / "assets" / "custom" / "theme-light.svg").write_text(
        '<svg viewBox="0 0 180 84"><rect fill="#f0eee6"/><path stroke="#589dff"/></svg>\n',
        encoding="utf-8",
    )
    _git(repo, "add", "-A")
    _git(repo, "commit", "-m", "feat(fork): minimal seams on v0.7.0")
    return repo


def _strip_rust_test_code_and_comments(text):
    """Strip #[cfg(test)] blocks, #[test] fns, and // comments while preserving line numbers."""
    lines = text.splitlines()
    out = []
    skip_attr = False
    skip_depth = 0
    in_block_comment = False

    for line in lines:
        cleaned = line
        # Handle block comments coarsely on single lines or spans.
        if in_block_comment:
            if "*/" in cleaned:
                cleaned = cleaned.split("*/", 1)[1]
                in_block_comment = False
            else:
                out.append("")
                continue
        while "/*" in cleaned:
            before, after = cleaned.split("/*", 1)
            if "*/" in after:
                cleaned = before + after.split("*/", 1)[1]
            else:
                cleaned = before
                in_block_comment = True
                break
        cleaned = cleaned.split("//", 1)[0]
        stripped = cleaned.strip()

        if skip_depth > 0:
            skip_depth += cleaned.count("{") - cleaned.count("}")
            if skip_depth < 0:
                skip_depth = 0
            out.append("")
            continue

        if re.match(r"#\[\s*cfg\s*\(\s*test\s*\)\s*\]", stripped) or re.match(
            r"#\[\s*(?:core::prelude::v1::)?test\s*\]", stripped
        ):
            skip_attr = True
            out.append("")
            continue

        if skip_attr:
            if stripped.startswith("#[") or not stripped:
                out.append("")
                continue
            opens = cleaned.count("{")
            closes = cleaned.count("}")
            if opens > 0:
                skip_depth = max(0, opens - closes)
                skip_attr = False
                out.append("")
                continue
            if stripped.endswith(";"):
                skip_attr = False
                out.append("")
                continue
            out.append("")
            continue

        out.append(cleaned)
    return out


class CustomPackagingTests(unittest.TestCase):
    def test_build_metadata_stays_out_of_asset_names(self):
        official = {"CLASHLITE_OFFICIAL_RELEASE": "1"}
        self.assertEqual(verify_release.asset_version("0.7.0+ui.1"), "0.7.0.ui.1")
        self.assertEqual(verify_release.asset_version("0.6.1-fix"), "0.6.1-fix")
        self.assertEqual(
            package.artifact_stem("windows", "x64", env=official, official_version="0.7.0+ui.1"),
            "ClashLite-0.7.0.ui.1-windows-x64",
        )
        self.assertEqual(
            package.artifact_version(env=official, official_version="0.7.0+ui.1"), "0.7.0+ui.1"
        )

    def test_installer_versions_accept_build_metadata(self):
        self.assertEqual(installer.package_version("0.7.0+ui.1"), "0.7.0+ui.1")
        self.assertEqual(installer.file_version("0.7.0+ui.1"), "0.7.0.0")

    def test_installed_copy_points_back_at_this_fork(self):
        iss = (package.ROOT / "scripts/windows.iss").read_text(encoding="utf-8")
        self.assertIn(f"AppUpdatesURL={URL}/releases", iss)
        self.assertEqual(installer.REPO_URL, URL)
        cargo = (package.ROOT / "Cargo.toml").read_text(encoding="utf-8")
        self.assertIn(f'repository = "{URL}"', cargo)

    def test_release_with_build_metadata_verifies_end_to_end(self):
        version = "0.7.0+ui.1"
        with tempfile.TemporaryDirectory() as tmp:
            write_repo(Path(tmp) / "repo", version, extra_members=("crates/clashlite-android-ffi",))
            artifacts = Path(tmp) / "artifacts"
            artifacts.mkdir()
            for name in verify_release.expected_filenames(version):
                path = artifacts / name
                if path.suffix == ".zip":
                    with zipfile.ZipFile(path, "w") as z:
                        z.writestr("dummy.txt", b"hello" * 64)
                elif path.suffix == ".apk":
                    abi = path.stem.rsplit("-android-", 1)[-1]
                    with zipfile.ZipFile(path, "w") as z:
                        z.writestr("AndroidManifest.xml", b"manifest")
                        z.writestr("classes.dex", b"dex")
                        z.writestr(f"lib/{abi}/libconcord_mobile.so", b"core")
                else:
                    magic = verify_release.MAGIC_BY_EXT.get(path.suffix.lower(), b"")
                    path.write_bytes(magic + b"x" * 256)
            sums = artifacts / "SHA256SUMS.txt"
            files = verify_release.verify_release(
                artifacts, f"v{version}", root=Path(tmp) / "repo", write_sums=sums, min_size=64
            )
            self.assertEqual(len(files), len(verify_release.EXPECTED_SUFFIXES))
            self.assertNotIn("+", sums.read_text(encoding="utf-8"))

    def test_cpui_screenshot_cli_uses_lowercase_pages(self):
        args = custom_screenshots.cpui_preview_args(
            "Settings", 1100, "dark", Path("out.png"), ("--settings-tab", "5")
        )
        self.assertIn("--ui", args)
        self.assertEqual(args[args.index("--ui") + 1], "cpui")
        self.assertEqual(args[args.index("--page") + 1], "settings")
        self.assertEqual(args[args.index("--out") + 1], "out.png")
        self.assertEqual(args[-2:], ["--settings-tab", "5"])

    def test_custom_workflow_uses_runner_context_only_in_steps(self):
        wf = (package.ROOT / ".github/workflows/custom-sync-release.yml").read_text(encoding="utf-8")
        # GitHub Actions disallows `runner.*` in job-level `env:`; it must appear only inside `steps:`.
        in_steps = False
        for lineno, line in enumerate(wf.splitlines(), 1):
            if re.match(r"^    steps:\s*$", line):
                in_steps = True
            elif re.match(r"^  [a-zA-Z0-9_-]+:\s*$", line):
                in_steps = False
            if "runner." in line:
                self.assertTrue(in_steps, f"Line {lineno} uses runner.* outside steps: {line}")
        self.assertEqual(wf.count("SYNC_REPORT_PATH: ${{ runner.temp }}/sync-fuse-report.md"), 2)
        self.assertEqual(wf.count("SYNC_META_PATH: ${{ runner.temp }}/sync-fuse-meta.json"), 2)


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
            write_repo(root, "0.7.0", extra_members=("crates/clashlite-android-ffi",))
            custom_release.set_version(root, "0.7.0+ui.1", URL)
            self.assertEqual(verify_release.check_workspace_versions(root), "0.7.0+ui.1")
            self.assertIn(f'repository = "{URL}"', (root / "Cargo.toml").read_text(encoding="utf-8"))
            lock = (root / "Cargo.lock").read_text(encoding="utf-8")
            self.assertIn('name = "clashlite-android-ffi"\nversion = "0.7.0+ui.1"', lock)
            self.assertIn('name = "other"\nversion = "0.7.0"', lock)

    def test_upstream_entries_filter_android_and_non_windows_scopes(self):
        sections = {
            "Unreleased": {"Windows·尚未发布": (False, "a")},
            "v0.7.0": {
                "Android·液态玻璃": (False, "android-only"),
                "macOS·托盘": (False, "mac-only"),
                "macOS、Linux·打包": (False, "non-win"),
                "Android、Windows·共享修复": (False, "shared"),
                "桌面端·双引擎": (False, "desktop"),
                "全平台·内存优化": (False, "all"),
                "界面·撤回": (True, "removed"),
                "开发工具·脚本": (False, "dev"),
            },
            "v0.6.3-fix": {"Windows·安装器": (False, "win")},
            "v0.6.1-fix": {"首页·旧": (False, "old")},
        }
        self.assertEqual(
            custom_release.upstream_entries(sections, "v0.6.1-fix", "v0.7.0"),
            [
                "- **Android、Windows·共享修复**：shared",
                "- **桌面端·双引擎**：desktop",
                "- **全平台·内存优化**：all",
                "- **Windows·安装器**：win",
            ],
        )
        self.assertEqual(custom_release.upstream_entries(sections, "v0.7.0", "v0.7.0"), [])
        many = {"v0.7.1": {f"桌面端·{n}": (False, "x") for n in range(20)}}
        entries = custom_release.upstream_entries(many, "v0.7.0", "v0.7.1")
        self.assertEqual(len(entries), custom_release.MAX_UPSTREAM_ENTRIES + 1)
        self.assertIn("8 项", entries[-1])

    def test_notes_link_escaped_tags_and_keep_the_section_the_client_reads(self):
        notes = custom_release.release_notes("0.7.0+ui.1", "v0.7.0", ["- **界面·a**：b"], REPO)
        self.assertIn("/releases/download/v0.7.0%2Bui.1/ClashLite-0.7.0.ui.1-windows-x64-setup.exe", notes)
        shown = notes.split("## 本版更新\n", 1)[1].split("\n## ", 1)[0]
        self.assertEqual(shown.strip(), "- **界面·a**：b")
        self.assertIn("v0.7.0", custom_release.release_notes("0.7.0+ui.1", "v0.7.0", [], REPO))

    def test_custom_log_entries_fit_the_update_dialog(self):
        path = package.ROOT / custom_release.CUSTOM_LOG
        headings = [
            line[3:].split(" - ")[0]
            for line in path.read_text(encoding="utf-8").splitlines() if line.startswith("## ")
        ]
        self.assertIn("v0.7.0+ui.1", headings)
        for heading in headings:
            entries = custom_release.custom_entries(heading.removeprefix("v"), path)
            self.assertTrue(entries, heading)
            for entry in entries:
                with self.subTest(entry=entry):
                    match = changelog.ENTRY.fullmatch(entry)
                    self.assertIsNotNone(match)
                    self.assertLessEqual(len(match[2]), changelog.MAX_TITLE_LEN)
                    self.assertLessEqual(len(entry), changelog.MAX_LINE_LEN)

    def test_concern_classifier_covers_all_phase2_paths(self):
        expected = {
            "Cargo.toml": "manifest-version",
            ".github/workflows/custom-sync-release.yml": "ci-release",
            ".github/actions/rust/action.yml": "ci-release",
            "scripts/custom_release.py": "ci-release",
            "scripts/sync_replay.py": "ci-release",
            "scripts/verify_release.py": "packaging-urls",
            "build/fork.rs": "build-updater",
            "src/updater/fork.rs": "build-updater",
            "src/fork/providers.rs": "proxy-providers",
            "src/ui/pages/library.rs": "proxy-providers",
            "locales/features/fork/zh-CN.json": "proxy-providers",
            "src/ui_shared/theme_custom.rs": "ui-theme-tokens",
            "assets/custom/about-scene-light.svg": "ui-theme-tokens",
            "src/ui/shell.rs": "ui-seams",
            "src/ui_cpui/theme.rs": "ui-seams",
            "random/unknown.txt": "unclassified",
        }
        for path, concern in expected.items():
            with self.subTest(path=path):
                self.assertEqual(custom_release.classify_concern(path), concern)


class SyncStrategyTests(unittest.TestCase):
    """7-case synthetic future-release replay suite proving fail-closed auto-sync behavior."""

    def test_case1_routine_patch_bump_auto_passes(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            _git(repo, "checkout", "upstream")
            write_repo(repo, "0.7.1", extra_members=("crates/clashlite-android-ffi",))
            (repo / "src" / "ui" / "pages.rs").write_text("fn page_body() -> i32 { 2 }\n", encoding="utf-8")
            _git(repo, "add", "-A")
            _git(repo, "commit", "-m", "Release v0.7.1")
            _git(repo, "tag", "v0.7.1")

            _git(repo, "checkout", "fork")
            meta = custom_release.merge("v0.7.1", previous="v0.7.0", cwd=repo, meta_path=Path(tmp) / "m.json")
            self.assertTrue(meta["merge_clean"])
            custom_release.set_version(repo, "0.7.1+ui.1", URL)
            self.assertEqual(verify_release.check_workspace_versions(repo), "0.7.1+ui.1")
            self.assertIn("page_body() -> i32 { 2 }", (repo / "src/ui/pages.rs").read_text(encoding="utf-8"))

    def test_case2_upstream_fix_rebuild_auto_passes_as_next_ui_rev(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            _git(repo, "checkout", "upstream")
            write_repo(repo, "0.7.0-fix", extra_members=("crates/clashlite-android-ffi",))
            _git(repo, "add", "-A")
            _git(repo, "commit", "-m", "Release v0.7.0-fix")
            _git(repo, "tag", "v0.7.0-fix")

            _git(repo, "checkout", "fork")
            custom_release.merge("v0.7.0-fix", previous="v0.7.0", cwd=repo, meta_path=Path(tmp) / "m.json")
            next_ver = custom_release.next_version(custom_release.base_version("v0.7.0-fix"), {"v0.7.0+ui.1"})
            self.assertEqual(next_ver, "0.7.0+ui.2")
            custom_release.set_version(repo, next_ver, URL)
            self.assertEqual(verify_release.check_workspace_versions(repo), "0.7.0+ui.2")

    def test_case3_upstream_adds_dependency_and_workspace_crate_auto_passes(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            _git(repo, "checkout", "upstream")
            write_repo(
                repo, "0.7.2",
                extra_members=("crates/clashlite-android-ffi", "crates/clashlite-new"),
                extra_deps='new_dep = "1.0"\n',
            )
            _git(repo, "add", "-A")
            _git(repo, "commit", "-m", "Release v0.7.2")
            _git(repo, "tag", "v0.7.2")

            _git(repo, "checkout", "fork")
            custom_release.merge("v0.7.2", previous="v0.7.0", cwd=repo, meta_path=Path(tmp) / "m.json")
            custom_release.set_version(repo, "0.7.2+ui.1", URL)
            self.assertEqual(verify_release.check_workspace_versions(repo), "0.7.2+ui.1")
            self.assertIn('new_dep = "1.0"', (repo / "Cargo.toml").read_text(encoding="utf-8"))
            self.assertIn('name = "clashlite-new"\nversion = "0.7.2+ui.1"', (repo / "Cargo.lock").read_text(encoding="utf-8"))

    def test_case4_fork_extra_cargo_dependency_trips_fuse_fail_closed(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            # Fork adds a custom dependency to Cargo.toml — blind --theirs would silently drop it!
            toml = repo / "Cargo.toml"
            toml.write_text(toml.read_text(encoding="utf-8") + 'fork_only_crate = "0.1"\n', encoding="utf-8")
            _git(repo, "add", "Cargo.toml")
            _git(repo, "commit", "-m", "feat: add fork_only_crate")

            _git(repo, "checkout", "upstream")
            write_repo(repo, "0.7.1", extra_members=("crates/clashlite-android-ffi",))
            _git(repo, "add", "-A")
            _git(repo, "commit", "-m", "Release v0.7.1")
            _git(repo, "tag", "v0.7.1")

            _git(repo, "checkout", "fork")
            report = Path(tmp) / "fuse.md"
            with self.assertRaises(SystemExit) as ctx:
                custom_release.merge("v0.7.1", previous="v0.7.0", cwd=repo, report_path=report)
            self.assertIn("Cargo.toml", str(ctx.exception))
            self.assertIn("manifest-version", report.read_text(encoding="utf-8"))
            self.assertEqual(_git(repo, "status", "--porcelain"), "")
            self.assertFalse((repo / ".git" / "MERGE_HEAD").exists())

    def test_case5_seam_conflict_aborts_cleanly_and_attributes_concerns_and_commits(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            _git(repo, "checkout", "upstream")
            write_repo(repo, "0.7.1", extra_members=("crates/clashlite-android-ffi",))
            (repo / "src" / "updater.rs").write_text(
                'const API: &str = "https://api.github.com/repos/ClashLite/Clash-Lite/releases/v2";\n'
                "fn helper() -> usize { 1 }\n",
                encoding="utf-8",
            )
            (repo / "src" / "ui" / "shell.rs").write_text(
                "fn titlebar() {}\nfn sidebar_active() { /* upstream v0.7.1 */ }\nfn footer() {}\n",
                encoding="utf-8",
            )
            _git(repo, "add", "-A")
            _git(repo, "commit", "-m", "feat(upstream): rewrite updater endpoint and sidebar")
            _git(repo, "tag", "v0.7.1")

            _git(repo, "checkout", "fork")
            report = Path(tmp) / "fuse.md"
            with self.assertRaises(SystemExit):
                custom_release.merge("v0.7.1", previous="v0.7.0", cwd=repo, report_path=report)
            text = report.read_text(encoding="utf-8")
            self.assertIn("`build-updater`", text)
            self.assertIn("`ui-seams`", text)
            self.assertIn("src/updater.rs", text)
            self.assertIn("src/ui/shell.rs", text)
            self.assertIn("rewrite updater endpoint and sidebar", text)
            self.assertIn("minimal seams on v0.7.0", text)
            self.assertEqual(_git(repo, "status", "--porcelain"), "")
            self.assertFalse((repo / ".git" / "MERGE_HEAD").exists())

    def test_case6_upstream_svg_and_non_seam_ui_churn_auto_passes(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            _git(repo, "checkout", "upstream")
            write_repo(repo, "0.7.1", extra_members=("crates/clashlite-android-ffi",))
            (repo / "assets" / "settings" / "theme-light.svg").write_text(
                '<svg viewBox="0 0 180 84"><rect fill="#d0e0ff"/></svg>\n', encoding="utf-8"
            )
            (repo / "src" / "ui" / "pages.rs").write_text("fn page_body() -> i32 { 99 }\n", encoding="utf-8")
            _git(repo, "add", "-A")
            _git(repo, "commit", "-m", "style(upstream): tweak upstream svg and page")
            _git(repo, "tag", "v0.7.1")

            _git(repo, "checkout", "fork")
            custom_release.merge("v0.7.1", previous="v0.7.0", cwd=repo, meta_path=Path(tmp) / "m.json")
            # Fork custom SVG stayed untouched while upstream SVG updated cleanly.
            self.assertIn("#f0eee6", (repo / "assets/custom/theme-light.svg").read_text(encoding="utf-8"))
            self.assertIn("#d0e0ff", (repo / "assets/settings/theme-light.svg").read_text(encoding="utf-8"))

    def test_case7_stage2_semantic_alert_dedup_and_title_rollover(self):
        with tempfile.TemporaryDirectory() as tmp:
            meta_path = Path(tmp) / "meta.json"
            meta_path.write_text(
                json.dumps({
                    "upstream": "v0.7.1",
                    "previous": "v0.7.0",
                    "merge_clean": True,
                    "suspects": [{"path": "scripts/verify_release.py", "concern": "packaging-urls"}],
                }),
                encoding="utf-8",
            )
            env = {
                "GH_REPO": REPO,
                "UPSTREAM": "v0.7.1",
                "HEAD_SHA": "abcdef1234567890",
                "PLAN_OUTCOME": "success",
                "LINT_OUTCOME": "failure",
                "RUN_URL": "https://example.invalid/runs/1",
                "SYNC_META_PATH": str(meta_path),
            }
            body, marker, stage = custom_release.build_alert_body(
                env, head_short="abcdef1", meta=json.loads(meta_path.read_text(encoding="utf-8"))
            )
            self.assertEqual(stage, "lint")
            self.assertIn("Stage 2 Post-Merge Verification Failure", body)
            self.assertIn("scripts/verify_release.py", body)
            self.assertIn("packaging-urls", body)

            # Simulate cron retry with identical marker -> updates stale title, suppresses duplicate comment.
            calls = []

            def fake_run(*args, **kwargs):
                calls.append(args)
                if args[:2] == ("gh", "api") and "issues?state=open" in args[2]:
                    return mock.Mock(
                        returncode=0,
                        stdout=json.dumps([{"number": 6, "title": "[Auto-Sync Fuse] v0.7.0", "body": "old"}]),
                    )
                if args[:2] == ("gh", "api") and "/issues/6/comments" in args[2]:
                    return mock.Mock(returncode=0, stdout=json.dumps([{"body": marker + "\nprevious"}]))
                return mock.Mock(returncode=0, stdout="")

            with mock.patch.object(custom_release, "run", side_effect=fake_run):
                custom_release.alert(env)

            self.assertTrue(any(c[:4] == ("gh", "issue", "edit", "6") for c in calls))
            self.assertFalse(any(c[:3] == ("gh", "issue", "comment") for c in calls))

            # New commit SHA -> must post new comment!
            calls.clear()
            env["HEAD_SHA"] = "9999999000000000"
            with mock.patch.object(custom_release, "run", side_effect=fake_run):
                custom_release.alert(env)
            self.assertTrue(any(c[:4] == ("gh", "issue", "comment", "6") for c in calls))


class ThemeInvariantTests(unittest.TestCase):
    """Static G3 guard: zero hardcoded upstream Azure blues in active UI code & custom About SVGs."""

    def test_no_forbidden_upstream_azure_blues_in_active_ui_rust(self):
        root = package.ROOT
        targets = [root / "src" / "preferences.rs"]
        for sub in ("src/ui", "src/ui_shared", "src/ui_cpui"):
            folder = root / sub
            if folder.is_dir():
                targets.extend(sorted(folder.rglob("*.rs")))

        pattern = re.compile(
            r"(?:0x|#)(?:" + "|".join(FORBIDDEN_UPSTREAM_BLUES) + r")\b",
            re.IGNORECASE,
        )
        violations = []
        for path in targets:
            rel = path.relative_to(root).as_posix()
            if path.name == "tests.rs" or "/tests/" in rel:
                continue
            cleaned_lines = _strip_rust_test_code_and_comments(path.read_text(encoding="utf-8"))
            for lineno, line in enumerate(cleaned_lines, 1):
                for match in pattern.finditer(line):
                    violations.append(f"{rel}:{lineno}: {match.group(0)}")
        self.assertEqual(violations, [], "Forbidden upstream Azure blue literals found:\n" + "\n".join(violations))

    def test_custom_svg_artwork_invariants(self):
        custom_dir = package.ROOT / "assets" / "custom"
        if not custom_dir.is_dir():
            self.skipTest("assets/custom/ not present yet")
        about_re = re.compile(
            r"#(?:" + "|".join(FORBIDDEN_ABOUT_SVG_BLUES) + r")\b",
            re.IGNORECASE,
        )
        for name in ("about-scene-light.svg", "about-scene-dark.svg"):
            svg = custom_dir / name
            self.assertTrue(svg.is_file(), f"Missing {svg}")
            hits = about_re.findall(svg.read_text(encoding="utf-8"))
            self.assertEqual(hits, [], f"{name} contains forbidden blue hexes: {hits}")
        for name in ("theme-light.svg", "theme-dark.svg", "theme-system.svg"):
            svg = custom_dir / name
            self.assertTrue(svg.is_file(), f"Missing {svg}")
            self.assertIn("#589dff", svg.read_text(encoding="utf-8"), f"{name} lost #589dff accent placeholder")


class SyncReplaySmokeTests(unittest.TestCase):
    def test_contact_surface_metrics_on_synthetic_repo(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = _init_synthetic_fork(Path(tmp))
            metrics = sync_replay.contact_surface_metrics(repo, base="v0.7.0", head="HEAD")
            self.assertEqual(metrics["fork_only_files"], 2)
            self.assertEqual(metrics["non_manifest_upstream_files"], 2)
            self.assertEqual(metrics["unclassified_files"], [])
            md = sync_replay.format_markdown({"metrics": metrics})
            self.assertIn("Contact Surface", md)


if __name__ == "__main__":
    unittest.main()

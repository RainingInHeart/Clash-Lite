"""Offline auto-sync replay & contact-surface metrics harness (zero cargo, zero main-repo mutation).

Uses read-only `git merge-tree` for fast conflict matrices and `git clone --shared`
into a `TemporaryDirectory` to run the real `custom_release.merge()` + `set_version()`
across historical upstream releases (`v0.6.1-fix -> v0.6.2 -> v0.6.3 -> v0.6.3-fix -> v0.7.0`).
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import custom_release

ROOT = SCRIPTS_DIR.parent
DEFAULT_HOPS = ("v0.6.2", "v0.6.3", "v0.6.3-fix", "v0.7.0")
HUNK_RE = re.compile(r"^@@ ", re.M)
HIGH_CHURN_LAYOUT_FILES = (
    "src/ui/pages/groups.rs",
    "src/ui/pages/groups/node_card.rs",
    "src/ui/pages/probes.rs",
    "src/ui/pages/library.rs",
    "src/ui/pages/library/quota.rs",
    "src/ui/pages/home.rs",
    "src/ui/dashboard.rs",
)


def _git(repo, *args, check=True):
    done = subprocess.run(
        ["git", "-C", str(repo), "--no-pager", *args],
        capture_output=True, text=True, encoding="utf-8", errors="replace",
    )
    if check and done.returncode:
        raise RuntimeError(f"git {' '.join(args[:3])} failed: {done.stderr.strip() or done.stdout.strip()}")
    return done


def contact_surface_metrics(repo=ROOT, base="v0.7.0", head="WORKTREE"):
    """Measure fork contact surface against `base` (supports committed refs or live WORKTREE)."""
    repo = Path(repo).resolve()
    is_worktree = head == "WORKTREE"
    diff_range = [base] if is_worktree else [f"{base}..{head}"]

    status_lines = _git(repo, "diff", "--name-status", *diff_range).stdout.splitlines()
    file_status = {}
    for line in status_lines:
        if not line.strip():
            continue
        parts = line.split("\t")
        code = parts[0][0]
        path = parts[-1]
        file_status[path] = code

    if is_worktree:
        untracked = _git(repo, "ls-files", "--others", "--exclude-standard").stdout.splitlines()
        for path in untracked:
            if path.strip():
                file_status[path.strip()] = "A"

    numstat = {}
    for line in _git(repo, "diff", "--numstat", *diff_range).stdout.splitlines():
        parts = line.split("\t")
        if len(parts) == 3:
            ins = int(parts[0]) if parts[0].isdigit() else 0
            dels = int(parts[1]) if parts[1].isdigit() else 0
            numstat[parts[2]] = (ins, dels)

    per_file = []
    by_concern = {}
    fork_only = []
    upstream_touched = []
    non_manifest_upstream = []
    ui_upstream = []
    total_nm_hunks = 0
    ui_hunks = 0
    nm_ins = 0
    nm_del = 0

    for path in sorted(file_status):
        status = file_status[path]
        concern = custom_release.classify_concern(path)
        is_new = status == "A"
        is_manifest = path in custom_release.MANIFESTS
        if is_new:
            fork_only.append(path)
            hunks = 0
            ins, dels = numstat.get(path, (0, 0))
            if is_worktree and ins == 0 and (repo / path).is_file():
                ins = len((repo / path).read_text(encoding="utf-8", errors="replace").splitlines())
        else:
            upstream_touched.append(path)
            patch = _git(repo, "diff", "-U0", *diff_range, "--", path).stdout
            hunks = len(HUNK_RE.findall(patch))
            ins, dels = numstat.get(path, (0, 0))
            if not is_manifest:
                non_manifest_upstream.append(path)
                total_nm_hunks += hunks
                nm_ins += ins
                nm_del += dels
                if path.startswith(("src/ui/", "src/ui_shared/", "src/ui_cpui/", "assets/")) or path == "src/preferences.rs":
                    ui_upstream.append(path)
                    ui_hunks += hunks

        entry = {
            "path": path,
            "status": status,
            "concern": concern,
            "hunks": hunks,
            "insertions": ins,
            "deletions": dels,
        }
        per_file.append(entry)
        bucket = by_concern.setdefault(concern, {"files": 0, "upstream_files": 0, "hunks": 0, "churn": 0})
        bucket["files"] += 1
        if not is_new:
            bucket["upstream_files"] += 1
            bucket["hunks"] += hunks
            bucket["churn"] += ins + dels

    return {
        "base": base,
        "head": head,
        "total_files": len(file_status),
        "fork_only_files": len(fork_only),
        "upstream_files_touched": len(upstream_touched),
        "non_manifest_upstream_files": len(non_manifest_upstream),
        "ui_upstream_files": len(ui_upstream),
        "non_manifest_hunks": total_nm_hunks,
        "ui_hunks": ui_hunks,
        "non_manifest_insertions": nm_ins,
        "non_manifest_deletions": nm_del,
        "non_manifest_churn": nm_ins + nm_del,
        "high_churn_touched": [p for p in HIGH_CHURN_LAYOUT_FILES if p in non_manifest_upstream],
        "unclassified_files": [e["path"] for e in per_file if e["concern"] == "unclassified"],
        "by_concern": by_concern,
        "per_file": per_file,
    }


def merge_tree_matrix(repo=ROOT, start_ref="v0.6.1+ui.1", hops=DEFAULT_HOPS):
    """Non-mutating direct 3-way `git merge-tree` check from `start_ref` to each tag."""
    repo = Path(repo).resolve()
    results = []
    for tag in hops:
        done = _git(repo, "merge-tree", "--write-tree", "--name-only", "--no-messages", start_ref, tag, check=False)
        lines = [line.strip() for line in done.stdout.splitlines() if line.strip()]
        conflicts = lines[1:] if done.returncode != 0 and len(lines) > 1 else []
        non_manifest = [p for p in conflicts if p not in custom_release.MANIFESTS]
        results.append({
            "target": tag,
            "clean": len(non_manifest) == 0,
            "manifest_conflicts": [p for p in conflicts if p in custom_release.MANIFESTS],
            "non_manifest_conflicts": [
                {"path": p, "concern": custom_release.classify_concern(p)} for p in non_manifest
            ],
        })
    return results


def _clone_sandbox(repo, start_ref, dest):
    """Create an isolated temp clone sharing objects without touching main repo metadata."""
    _git(repo, "clone", "--shared", "--no-checkout", str(repo), str(dest))
    _git(dest, "config", "user.name", "sync-replay")
    _git(dest, "config", "user.email", "sync-replay@example.invalid")
    _git(dest, "checkout", "--detach", start_ref)
    return dest


def replay_chain(repo=ROOT, start_ref="v0.6.1+ui.1", hops=DEFAULT_HOPS, *, run_tests=False):
    """Replay `custom_release.merge()` + `set_version()` chained across hops in a temp clone."""
    repo = Path(repo).resolve()
    url = "https://github.com/RainingInHeart/Clash-Lite"
    hop_results = []
    with tempfile.TemporaryDirectory(prefix="clashlite-replay-") as tmp:
        tmp_path = Path(tmp)
        sandbox = _clone_sandbox(repo, start_ref, tmp_path / "repo")
        previous = custom_release.latest_stable(
            _git(sandbox, "tag", "--merged", "HEAD").stdout.splitlines()
        )
        for tag in hops:
            report_file = tmp_path / f"report-{tag}.md"
            meta_file = tmp_path / f"meta-{tag}.json"
            record = {"from": previous, "to": tag, "status": "AUTO_PASS", "conflicts": [], "aborted_cleanly": True}
            try:
                custom_release.merge(
                    tag, previous=previous, cwd=sandbox,
                    report_path=report_file, meta_path=meta_file,
                )
            except SystemExit as exc:
                record["status"] = "FUSE_TRIP"
                record["error"] = str(exc)
                record["report"] = report_file.read_text(encoding="utf-8") if report_file.is_file() else ""
                dirty = _git(sandbox, "status", "--porcelain").stdout.strip()
                merge_head = (sandbox / ".git" / "MERGE_HEAD").exists()
                record["aborted_cleanly"] = (dirty == "" and not merge_head)
                hop_results.append(record)
                break

            version = f"{custom_release.base_version(tag)}+ui.1"
            custom_release.set_version(sandbox, version, url)
            _git(sandbox, "add", *custom_release.MANIFESTS)
            _git(sandbox, "commit", "-m", f"chore(sync): replay merge {tag} as v{version}")
            if run_tests:
                test_run = subprocess.run(
                    [sys.executable, "-m", "unittest", "scripts/test_packaging.py", "scripts/test_custom_release.py"],
                    cwd=sandbox, capture_output=True, text=True, encoding="utf-8", errors="replace",
                )
                if test_run.returncode != 0:
                    record["status"] = "SEMANTIC_FAIL"
                    record["test_output"] = (test_run.stderr or test_run.stdout)[-1200:]
            hop_results.append(record)
            previous = tag

    passed = sum(1 for r in hop_results if r["status"] == "AUTO_PASS")
    return {
        "start_ref": start_ref,
        "hops": list(hops),
        "auto_pass": passed,
        "total_hops": len(hops),
        "pass_rate": round(passed / len(hops), 4) if hops else 1.0,
        "results": hop_results,
    }


def replay_fork_only_and_packaging_backport(repo=ROOT, base_tag="v0.6.1-fix", hops=DEFAULT_HOPS):
    """Anchor the current fork-only & packaging files onto `base_tag` and replay all hops."""
    repo = Path(repo).resolve()
    fork_only_files = [
        ".github/actions/rust/action.yml",
        ".github/workflows/custom-sync-release.yml",
        "docs/CUSTOM_CHANGELOG.md",
        "scripts/custom_release.py",
        "scripts/custom_screenshots.py",
        "scripts/sync_replay.py",
        "scripts/test_custom_release.py",
    ]
    with tempfile.TemporaryDirectory(prefix="clashlite-backport-") as tmp:
        tmp_path = Path(tmp)
        sandbox = _clone_sandbox(repo, base_tag, tmp_path / "repo")
        for rel in fork_only_files:
            src = repo / rel
            if src.is_file():
                dest = sandbox / rel
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(src.read_bytes())
        # Apply minimal packaging seams (installer.py, windows.iss, package.py, verify_release.py)
        # and +ui.N version on base_tag.
        iss = sandbox / "scripts/windows.iss"
        iss.write_text(
            iss.read_text(encoding="utf-8").replace(
                "https://github.com/ClashLite/Clash-Lite",
                "https://github.com/RainingInHeart/Clash-Lite",
            ),
            encoding="utf-8",
        )
        inst = sandbox / "scripts/installer.py"
        inst.write_text(
            inst.read_text(encoding="utf-8").replace(
                'REPO_URL = "https://github.com/ClashLite/Clash-Lite"',
                'REPO_URL = "https://github.com/RainingInHeart/Clash-Lite"',
            ),
            encoding="utf-8",
        )
        pkg = sandbox / "scripts/package.py"
        pkg.write_text(
            pkg.read_text(encoding="utf-8")
            .replace("from verify_release import cargo_version", "from verify_release import asset_version, cargo_version")
            .replace(
                'return f"ClashLite-{official_version}-{os_name}-{arch_name}"',
                'return f"ClashLite-{asset_version(official_version)}-{os_name}-{arch_name}"',
            ),
            encoding="utf-8",
        )
        vr = sandbox / "scripts/verify_release.py"
        vr.write_text(
            vr.read_text(encoding="utf-8").replace(
                'def expected_filenames(version):\n    return [f"ClashLite-{version}-{suffix}" for suffix in EXPECTED_SUFFIXES]',
                'def asset_version(version):\n    return version.replace("+", ".")\n\n\n'
                'def expected_filenames(version):\n    return [f"ClashLite-{asset_version(version)}-{suffix}" for suffix in EXPECTED_SUFFIXES]',
            ),
            encoding="utf-8",
        )
        custom_release.set_version(sandbox, "0.6.1+ui.1", "https://github.com/RainingInHeart/Clash-Lite")
        _git(sandbox, "add", "-A")
        _git(sandbox, "commit", "-m", "chore(replay): minimal fork-only + packaging seams on base")
        start_sha = _git(sandbox, "rev-parse", "HEAD").stdout.strip()
        return replay_chain(sandbox, start_sha, hops, run_tests=False)


def format_markdown(payload):
    lines = ["## Auto-Sync Contact Surface & Replay Scorecard", ""]
    if "metrics" in payload:
        m = payload["metrics"]
        lines.extend([
            f"### Contact Surface (`{m['base']}..{m['head']}`)",
            "",
            f"- Fork-only files: **{m['fork_only_files']}**",
            f"- Non-manifest upstream files touched: **{m['non_manifest_upstream_files']}** "
            f"(UI: **{m['ui_upstream_files']}**)",
            f"- Non-manifest hunks: **{m['non_manifest_hunks']}** (UI: **{m['ui_hunks']}**)",
            f"- Non-manifest line churn: **{m['non_manifest_churn']}** "
            f"(+{m['non_manifest_insertions']}/-{m['non_manifest_deletions']})",
            f"- Unclassified files: `{m['unclassified_files']}`",
            "",
            "| Concern | Files | Upstream Files | Hunks | Churn |",
            "| --- | ---: | ---: | ---: | ---: |",
        ])
        for concern, stats in sorted(m["by_concern"].items()):
            lines.append(
                f"| `{concern}` | {stats['files']} | {stats['upstream_files']} | "
                f"{stats['hunks']} | {stats['churn']} |"
            )
        lines.append("")
    if "merge_tree" in payload:
        lines.extend([
            "### Direct `git merge-tree` Matrix",
            "",
            "| Target | Clean | Non-Manifest Conflicts |",
            "| --- | :---: | --- |",
        ])
        for row in payload["merge_tree"]:
            badge = "PASS" if row["clean"] else "CONFLICT"
            conf = ", ".join(f"`{c['path']}` ({c['concern']})" for c in row["non_manifest_conflicts"]) or "—"
            lines.append(f"| `{row['target']}` | {badge} | {conf} |")
        lines.append("")
    for key, title in (
        ("baseline_replay", "Chained Historical Replay (Baseline)"),
        ("backport_replay", "Chained Historical Replay (Fork-Only + Packaging Backport)"),
    ):
        if key in payload:
            r = payload[key]
            lines.extend([
                f"### {title} — {r['auto_pass']}/{r['total_hops']} AUTO_PASS",
                "",
                "| Hop | Status | Clean Abort |",
                "| --- | --- | :---: |",
            ])
            for item in r["results"]:
                lines.append(
                    f"| `{item['from']} -> {item['to']}` | `{item['status']}` | "
                    f"{'yes' if item['aborted_cleanly'] else 'NO'} |"
                )
            lines.append("")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", type=Path, default=ROOT)
    parser.add_argument("--mode", choices=("metrics", "merge-tree", "replay", "all"), default="all")
    parser.add_argument("--base", default="v0.7.0")
    parser.add_argument("--head", default="WORKTREE")
    parser.add_argument("--start-ref", default="v0.6.1+ui.1")
    parser.add_argument("--hops", nargs="+", default=list(DEFAULT_HOPS))
    parser.add_argument("--run-tests", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    payload = {}
    if args.mode in ("metrics", "all"):
        payload["metrics"] = contact_surface_metrics(args.repo, base=args.base, head=args.head)
    if args.mode in ("merge-tree", "all"):
        payload["merge_tree"] = merge_tree_matrix(args.repo, start_ref=args.start_ref, hops=args.hops)
    if args.mode in ("replay", "all"):
        payload["baseline_replay"] = replay_chain(
            args.repo, start_ref=args.start_ref, hops=args.hops, run_tests=args.run_tests
        )
        payload["backport_replay"] = replay_fork_only_and_packaging_backport(
            args.repo, hops=args.hops
        )

    if args.json:
        print(json.dumps(payload, indent=2, ensure_ascii=False))
    else:
        print(format_markdown(payload))


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main()

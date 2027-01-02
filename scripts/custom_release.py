"""Keep this fork on upstream's latest stable release and publish its Windows build.

Versions read ``X.Y.Z+ui.N``: upstream's release, then this fork's revision of it.
Upstream's ``X.Y.Z-fix`` rebuilds count as another revision of ``X.Y.Z``. Installed
copies skip versions with a pre-release part, so ``X.Y.Z-fix+ui.N`` would reach nobody.

``plan`` merges upstream and picks the version, ``publish`` uploads what the job built,
``alert`` opens or updates an attributed fuse issue when either failed. Nothing is
pushed before ``publish``.
"""
import argparse
import fnmatch
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
from urllib.parse import quote

import changelog
from verify_release import (
    _parse_section_version,
    _section_span,
    asset_version,
    cargo_version,
    check_workspace_versions,
    replace_section_version,
    sha256_file,
    verify_artifact_file,
    workspace_package_names,
)

UPSTREAM = "https://github.com/ClashLite/Clash-Lite"
STABLE = re.compile(r"v(\d+)\.(\d+)\.(\d+)(-fix)?")
# Git cannot merge two version bumps; the version is rewritten afterwards anyway,
# provided the fork did not alter Cargo.toml beyond repository and version.
MANIFESTS = ("Cargo.toml", "Cargo.lock")
CUSTOM_LOG = Path("docs/CUSTOM_CHANGELOG.md")
ALERT = "[Auto-Sync Fuse]"
# Legacy (unscoped) upstream categories that change nothing in a Windows build.
UNRELATED = ("开发工具", "构建", "发布", "macOS", "Linux", "Android")
MAX_UPSTREAM_ENTRIES = 12
FUSE_MARKER_RE = re.compile(r"<!--\s*sync-fuse:\s*([^\n>]+?)\s*-->")

# Declarative ownership registry mapping every fork-touched path to a logical concern.
# Order matters: more specific paths must precede broader directory globs.
FORK_CONCERNS = (
    (
        "manifest-version",
        "Workspace version & repository metadata (re-applied after upstream merge)",
        ("Cargo.toml", "Cargo.lock"),
    ),
    (
        "ci-release",
        "Fork auto-sync workflow, release planner, dual-engine screenshots & replay tools",
        (
            ".github/workflows/custom-sync-release.yml",
            ".github/actions/rust/action.yml",
            "scripts/custom_release.py",
            "scripts/custom_screenshots.py",
            "scripts/sync_replay.py",
            "scripts/test_custom_release.py",
            "docs/CUSTOM_CHANGELOG.md",
        ),
    ),
    (
        "packaging-urls",
        "Fork asset naming (+ui.N -> .ui.N) & installer/release URLs",
        (
            "scripts/package.py",
            "scripts/installer.py",
            "scripts/verify_release.py",
            "scripts/test_packaging.py",
            "scripts/windows.iss",
        ),
    ),
    (
        "build-updater",
        "Fork update endpoint, +ui.N revision comparison & Windows build version",
        (
            "build.rs",
            "build/fork.rs",
            "src/updater.rs",
            "src/updater/fork.rs",
            "src/updater/tests.rs",
            "src/updater/tests/ui_revisions.rs",
        ),
    ),
    (
        "proxy-providers",
        "Inline/remote proxy-providers node count & fork i18n bundle",
        (
            "src/lib.rs",
            "src/fork/**",
            "src/core.rs",
            "src/proxy.rs",
            "src/subscriptions.rs",
            "src/service/status.rs",
            "src/ui/dashboard.rs",
            "src/ui/pages/library.rs",
            "locales/features/fork/**",
            "locales/*.json",
        ),
    ),
    (
        "ui-theme-tokens",
        "Fork-owned warm paper & terracotta token module and custom SVG artwork",
        (
            "src/ui_shared/theme_custom.rs",
            "assets/custom/**",
        ),
    ),
    (
        "ui-seams",
        "Minimal UI seams wiring NSH & CPUI to shared warm paper & terracotta tokens",
        (
            "src/ui/**",
            "src/ui_shared/**",
            "src/ui_cpui/**",
            "src/preferences.rs",
            "assets/settings/*.svg",
        ),
    ),
)

CONCERN_DESCRIPTIONS = {name: desc for name, desc, _ in FORK_CONCERNS}


def _matches_pattern(path, pattern):
    norm = str(path).replace("\\", "/")
    while norm.startswith("./"):
        norm = norm[2:]
    if pattern.endswith("/**"):
        prefix = pattern[:-2]
        return norm.startswith(prefix)
    return fnmatch.fnmatchcase(norm, pattern)


def classify_concern(path):
    """Map a repo-relative path to its declared fork concern, or 'unclassified'."""
    for name, _, patterns in FORK_CONCERNS:
        if any(_matches_pattern(path, pattern) for pattern in patterns):
            return name
    return "unclassified"


def stable_key(tag):
    match = STABLE.fullmatch(tag)
    return (int(match[1]), int(match[2]), int(match[3]), bool(match[4])) if match else None


def latest_stable(tags):
    stable = [tag for tag in tags if stable_key(tag)]
    if not stable:
        raise ValueError("No stable vX.Y.Z tag found")
    return max(stable, key=stable_key)


def base_version(tag):
    return tag[1:].removesuffix("-fix")


def next_version(base, tags):
    taken = re.compile(rf"v{re.escape(base)}\+ui\.(\d+)")
    revisions = [int(match[1]) for tag in tags if (match := taken.fullmatch(tag))]
    return f"{base}+ui.{max(revisions, default=0) + 1}"


def set_version(root, version, repository):
    """Write one version into the workspace manifest and every member's lock entry."""
    root = Path(root)
    manifest = root / "Cargo.toml"
    text = replace_section_version(
        manifest.read_text(encoding="utf-8"), "workspace.package", cargo_version(root), version
    )
    text, count = re.subn(
        r'^repository = "[^"]+"', f'repository = "{repository}"', text, count=1, flags=re.M
    )
    if count != 1:
        raise ValueError("Missing repository in Cargo.toml")
    manifest.write_text(text, encoding="utf-8")
    lock = root / "Cargo.lock"
    text = lock.read_text(encoding="utf-8")
    for name in workspace_package_names(root):
        entry = re.compile(rf'^(name = "{re.escape(name)}"\nversion = ")[^"]+"', re.M)
        text, count = entry.subn(lambda match: f'{match[1]}{version}"', text)
        if count != 1:
            raise ValueError(f"Expected one {name} entry in Cargo.lock")
    lock.write_text(text, encoding="utf-8")
    check_workspace_versions(root)


def _normalize_manifest(text):
    """Blank out only [package].repository and [workspace.package].version for invariant checks."""
    ws = _parse_section_version(text, "workspace.package")
    if ws is None or ws[0] != "literal":
        raise ValueError("Could not parse [workspace.package].version from Cargo.toml")
    normalized = replace_section_version(text, "workspace.package", ws[1], "<VERSION>")
    lines = normalized.splitlines(keepends=True)
    span = _section_span(lines, "package")
    if span is None:
        raise ValueError("Missing [package] section in Cargo.toml")
    start, end = span
    repo_re = re.compile(r'^(repository\s*=\s*")[^"]+("(?:\s*(?:#.*)?)?\r?\n?)$')
    for idx in range(start, end):
        if match := repo_re.match(lines[idx]):
            lines[idx] = f"{match.group(1)}<REPO>{match.group(2)}"
            break
    return "".join(lines)


def verify_manifest_only_version_and_repo(base, *, cwd=None):
    """Fail closed unless HEAD's Cargo.toml diff vs base touches ONLY version and repository."""
    try:
        base_text = git("show", f"{base}:Cargo.toml", cwd=cwd)
        head_text = git("show", "HEAD:Cargo.toml", cwd=cwd)
        if _normalize_manifest(base_text) != _normalize_manifest(head_text):
            return (
                False,
                "Fork modified Cargo.toml beyond [package].repository and "
                "[workspace.package].version; refusing automatic --theirs",
            )
    except (RuntimeError, ValueError) as exc:
        return False, f"Could not verify Cargo.toml manifest invariant: {exc}"
    return True, None


def custom_entries(version, path=CUSTOM_LOG):
    """The hand-written entries for exactly this version, if there are any."""
    for section in re.split(r"^## ", Path(path).read_text(encoding="utf-8"), flags=re.M)[1:]:
        heading, _, body = section.partition("\n")
        if heading.split(" - ")[0].strip() == f"v{version}":
            return [line for line in body.splitlines() if line.strip()]
    return []


def is_windows_entry(title):
    """Return True if a ChangeLog entry applies to Windows users."""
    prefix = title.split("·", 1)[0]
    targets = changelog.scope_targets(prefix)
    if targets:
        return "windows" in targets
    return prefix not in UNRELATED


def upstream_entries(sections, previous, upstream):
    """What Windows users gain between two stable upstream tags, newest release first."""
    low, high = stable_key(previous), stable_key(upstream)
    tags = [tag for tag in sections if (key := stable_key(tag)) and low < key <= high]
    entries = [
        f"- **{title}**：{description}"
        for tag in sorted(tags, key=stable_key, reverse=True)
        for title, (removed, description) in sections[tag].items()
        if not removed and is_windows_entry(title)
    ]
    rest = len(entries) - MAX_UPSTREAM_ENTRIES
    if rest > 0:
        entries = entries[:MAX_UPSTREAM_ENTRIES]
        entries.append(f"- **上游·其余更新**：另有 {rest} 项，见上游更新日志。")
    return entries


def release_notes(version, upstream, entries, repo):
    tag = f"v{version}"
    files = f"https://github.com/{repo}/releases/download/{quote(tag, safe='')}"
    stem = f"ClashLite-{asset_version(version)}-windows-x64"
    entries = entries or [f"- **上游·同步 {upstream}**：界面沿用定制版样式，其余与上游一致。"]
    return "\n".join([
        f"## 下载 Clash Lite {tag}",
        "",
        "| 平台 | 架构 | 安装包 |",
        "| --- | --- | --- |",
        f"| Windows 10 / 11 | x64 | [安装程序 EXE]({files}/{stem}-setup.exe) · "
        f"[便携版 ZIP]({files}/{stem}.zip) |",
        "",
        "## 本版更新",
        "",
        *entries,
        "",
        "## 安装与升级",
        "",
        "- **应用内更新**：已安装定制版的客户端在「设置 → 关于」检查更新，"
        "校验 SHA-256 后打开安装向导。",
        f"- **覆盖安装**：运行 `{stem}-setup.exe`，会保留原有的订阅、规则与设置。",
        "",
        f"基于上游 [Clash Lite {upstream}]({UPSTREAM}/releases/tag/{upstream})，"
        f"[上游更新日志]({UPSTREAM}/blob/{upstream}/ChangeLog.md) · "
        f"[SHA-256 校验文件]({files}/SHA256SUMS.txt)",
        "",
    ])


def run(*args, check=True, cwd=None):
    done = subprocess.run(
        args, cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace"
    )
    if check and done.returncode:
        raise RuntimeError(f"{' '.join(args[:3])} failed: {done.stderr.strip() or done.stdout.strip()}")
    return done


def git(*args, cwd=None):
    return run("git", *args, cwd=cwd).stdout.strip()


def emit(**values):
    target = os.environ.get("GITHUB_OUTPUT")
    for key, value in values.items():
        line = f"{key}={' '.join(str(value).split())}"
        print(line)
        if target:
            with open(target, "a", encoding="utf-8") as output:
                print(line, file=output)


def published_tags(repo):
    releases = json.loads(run("gh", "api", f"repos/{repo}/releases?per_page=100").stdout)
    return {release["tag_name"] for release in releases if not release["draft"]}


def _conflict_hunk_stats(file_path):
    """Count conflict blocks and capture a short preview near the first conflict marker."""
    try:
        lines = Path(file_path).read_text(encoding="utf-8", errors="replace").splitlines()
    except OSError:
        return 0, ""
    starts = [idx for idx, line in enumerate(lines) if line.startswith("<<<<<<<")]
    if not starts:
        return 0, ""
    first = starts[0]
    lo = max(0, first - 2)
    hi = min(len(lines), first + 6)
    snippet = "\n".join(lines[lo:hi]).strip()
    return len(starts), snippet


def _recent_commits(rev_range, path, *, cwd=None, limit=5):
    done = run(
        "git", "log", "--no-merges", "--oneline", f"-n{limit}", rev_range, "--", path,
        check=False, cwd=cwd,
    )
    if done.returncode:
        return []
    return [line.strip() for line in done.stdout.splitlines() if line.strip()]


def collect_conflict_attribution(paths, base, upstream, root, *, manifest_error=None):
    """Inspect conflicted files before `git merge --abort` to attribute concern & commits."""
    items = []
    for path in sorted(paths):
        hunks, snippet = _conflict_hunk_stats(Path(root) / path)
        items.append({
            "path": path,
            "concern": classify_concern(path),
            "hunks": hunks,
            "snippet": snippet,
            "upstream_commits": _recent_commits(f"{base}..{upstream}", path, cwd=root),
            "fork_commits": _recent_commits(f"{base}..HEAD", path, cwd=root),
            "note": manifest_error if path in MANIFESTS and manifest_error else "",
        })
    return items


def render_conflict_report(upstream, base, items, *, raw_error=""):
    """Format a structured Markdown conflict attribution report for the fuse alert issue."""
    lines = [
        f"### Stage 1 Merge Fuse Tripped (`{base}` → `{upstream}`)",
        "",
        "Automated `git merge --no-commit --no-ff -X diff-algorithm=histogram` aborted cleanly "
        "(fail-closed; no commits or tags were pushed).",
        "",
    ]
    if items:
        lines.extend([
            "| Fork Concern | Conflicted File | Hunks | Upstream Commits | Fork Commits |",
            "| --- | --- | ---: | --- | --- |",
        ])
        for item in items:
            up = "<br>".join(f"`{c}`" for c in item["upstream_commits"][:3]) or "—"
            fk = "<br>".join(f"`{c}`" for c in item["fork_commits"][:3]) or "—"
            lines.append(
                f"| `{item['concern']}` | `{item['path']}` | {item['hunks']} | {up} | {fk} |"
            )
        notes = [item for item in items if item.get("note")]
        if notes:
            lines.extend(["", "**Guard Notes:**"])
            for item in notes:
                lines.append(f"- `{item['path']}`: {item['note']}")
        snippets = [item for item in items if item.get("snippet")][:4]
        if snippets:
            lines.extend(["", "<details><summary>First conflict snippets</summary>", ""])
            for item in snippets:
                lines.extend([
                    f"**`{item['path']}`** (`{item['concern']}`):",
                    "```diff",
                    item["snippet"],
                    "```",
                ])
            lines.append("</details>")
    elif raw_error:
        lines.extend(["```", raw_error, "```"])
    lines.extend([
        "",
        "**Local Reproduction:**",
        "```bash",
        "git fetch upstream --tags",
        f"git merge --no-ff -X diff-algorithm=histogram {upstream}",
        "```",
    ])
    return "\n".join(lines) + "\n"


def _default_report_path(root, env_key, filename):
    configured = os.environ.get(env_key, "").strip()
    if configured:
        return Path(configured)
    runner_temp = os.environ.get("RUNNER_TEMP", "").strip()
    if runner_temp:
        return Path(runner_temp) / filename
    return Path(root) / "target" / filename


def merge(upstream, previous=None, *, cwd=None, report_path=None, meta_path=None):
    """Fail-closed histogram merge with manifest invariant guard and rich conflict attribution."""
    root = Path(cwd).resolve() if cwd else Path.cwd()
    base = previous or git("merge-base", "HEAD", upstream, cwd=root)
    done = run(
        "git", "merge", "--no-commit", "--no-ff", "-X", "diff-algorithm=histogram", upstream,
        check=False, cwd=root,
    )
    conflicts = [
        path for path in git("diff", "--name-only", "--diff-filter=U", cwd=root).splitlines() if path
    ]
    allowlisted = set(MANIFESTS)
    manifest_error = None
    if any(path in MANIFESTS for path in conflicts):
        ok, manifest_error = verify_manifest_only_version_and_repo(base, cwd=root)
        if not ok:
            allowlisted.clear()

    ours = [path for path in conflicts if path not in allowlisted]
    if ours or (done.returncode and not conflicts):
        items = collect_conflict_attribution(
            ours, base, upstream, root, manifest_error=manifest_error
        )
        raw_error = (done.stderr or done.stdout).strip()
        report_md = render_conflict_report(upstream, base, items, raw_error=raw_error)
        run("git", "merge", "--abort", check=False, cwd=root)
        dest = Path(report_path) if report_path else _default_report_path(
            root, "SYNC_REPORT_PATH", "sync-fuse-report.md"
        )
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(report_md, encoding="utf-8")
        if ours:
            tagged = ", ".join(f"{item['path']} [{item['concern']}]" for item in items)
            reason = f"conflicts in {tagged}"
            if manifest_error:
                reason = f"{manifest_error} ({tagged})"
        else:
            reason = raw_error or "git merge failed"
        emit(detail=f"Merging {upstream}: {reason}", stage="merge", report_path=str(dest))
        raise SystemExit(f"::error::Merging {upstream}: {reason}")

    if conflicts:
        git("checkout", "--theirs", "--", *conflicts, cwd=root)

    upstream_files = set(git("diff", "--name-only", f"{base}..{upstream}", cwd=root).splitlines())
    fork_files = set(git("diff", "--name-only", f"{base}..HEAD", cwd=root).splitlines())
    suspects = sorted((upstream_files & fork_files) - set(MANIFESTS))
    meta = {
        "upstream": upstream,
        "previous": base,
        "merge_clean": True,
        "suspects": [{"path": p, "concern": classify_concern(p)} for p in suspects],
    }
    meta_dest = Path(meta_path) if meta_path else _default_report_path(
        root, "SYNC_META_PATH", "sync-fuse-meta.json"
    )
    meta_dest.parent.mkdir(parents=True, exist_ok=True)
    meta_dest.write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    return meta


def plan(env):
    root = Path.cwd()
    if env.get("MODE") == "preview":
        version = cargo_version(root)
        emit(build="true", publish="false", version=version, asset=asset_version(version))
        return
    repo = env["GH_REPO"]
    git("config", "user.name", "github-actions[bot]")
    git("config", "user.email", "41898282+github-actions[bot]@users.noreply.github.com")
    git("fetch", "--force", "--tags", UPSTREAM)
    refs = git("ls-remote", "--tags", "--refs", UPSTREAM).splitlines()
    upstream = latest_stable(ref.split("refs/tags/")[1] for ref in refs)
    previous = latest_stable(git("tag", "--merged", "HEAD").splitlines())
    emit(upstream=upstream, previous=previous)

    base = base_version(upstream)
    published = published_tags(repo)
    merging = stable_key(upstream) > stable_key(previous)
    current = cargo_version(root)
    revision = env.get("UI_REV", "").strip()
    if revision:
        if not re.fullmatch(r"[1-9]\d*", revision):
            raise ValueError(f"Invalid interface revision: {revision}")
        version = f"{base}+ui.{revision}"
        if f"v{version}" in published:
            raise ValueError(f"v{version} is already published; leave the revision empty")
    elif not merging and current.startswith(f"{base}+ui.") and f"v{current}" not in published:
        version = current
    elif merging or env.get("FORCE") == "true":
        version = next_version(base, published)
    else:
        print(f"v{current} on {upstream} is already published.")
        emit(build="false", publish="false")
        return

    if merging:
        merge(upstream, previous=previous)
    set_version(root, version, f"https://github.com/{repo}")
    git("add", *MANIFESTS)
    if merging:
        git("commit", "-m", f"chore(sync): merge upstream {upstream} as v{version}")
    elif run("git", "diff", "--cached", "--quiet", check=False).returncode:
        git("commit", "-m", f"chore(release): set version to v{version}")
    emit(build="true", publish="true", version=version, asset=asset_version(version))


def publish(env):
    repo, version, upstream = env["GH_REPO"], env["VERSION"], env["UPSTREAM"]
    tag, folder = f"v{version}", Path("target")
    stem = f"ClashLite-{asset_version(version)}-windows-x64"
    files = [verify_artifact_file(folder / f"{stem}{end}") for end in ("-setup.exe", ".zip")]
    hashes = {path.name: sha256_file(path) for path in files}
    sums = folder / "SHA256SUMS.txt"
    sums.write_text("".join(f"{sha}  {name}\n" for name, sha in hashes.items()), encoding="utf-8")
    entries = custom_entries(version)
    entries += upstream_entries(changelog.read_log(), env["PREVIOUS"], upstream)
    notes = folder / "release-notes.md"
    notes.write_text(release_notes(version, upstream, entries, repo), encoding="utf-8")

    known = run("gh", "release", "view", tag, "--json", "isDraft", check=False)
    if known.returncode == 0:
        if not json.loads(known.stdout)["isDraft"]:
            raise SystemExit(f"::error::{tag} is already published")
        run("gh", "release", "delete", tag, "--yes")
    git("push", "origin", f"HEAD:refs/heads/{env['BRANCH']}")
    git("tag", "--force", tag, "HEAD")
    git("push", "--force", "origin", f"refs/tags/{tag}")
    run("gh", "release", "create", tag, *map(str, [*files, sums]), "--verify-tag", "--latest",
        "--title", f"Clash Lite {tag}", "--notes-file", str(notes))

    # Installed copies compare downloads with the digests GitHub reports, so check those.
    wanted = {name: f"sha256:{sha}" for name, sha in hashes.items()}
    for _ in range(10):
        release = json.loads(run("gh", "api", f"repos/{repo}/releases/latest").stdout)
        served = {asset["name"]: asset.get("digest") for asset in release["assets"]}
        if release["tag_name"] == tag and all(served.get(name) for name in wanted):
            break
        time.sleep(3)
    else:
        raise RuntimeError(f"GitHub does not serve {tag} as the latest release with digests")
    wrong = [name for name, digest in wanted.items() if served[name] != digest]
    if wrong:
        raise RuntimeError(f"GitHub reports other digests for {', '.join(wrong)}")

    for issue in open_alerts(repo):
        run("gh", "issue", "close", str(issue["number"]),
            "--comment", f"Published {tag} on upstream {upstream}.")
    with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        print(f"### Published `{tag}`\n\n| File | MiB | SHA-256 |\n| --- | ---: | --- |", file=summary)
        for path in files:
            size = path.stat().st_size / (1024 * 1024)
            print(f"| `{path.name}` | {size:.2f} | `{hashes[path.name]}` |", file=summary)
    print(f"Published {tag}")


def open_alerts(repo):
    issues = json.loads(run("gh", "api", f"repos/{repo}/issues?state=open&per_page=100").stdout)
    return [
        issue for issue in issues
        if "pull_request" not in issue and issue["title"].startswith(ALERT)
    ]


def detect_failed_stage(env, *, has_merge_report=False):
    if has_merge_report:
        return "merge"
    for stage, key in (
        ("plan", "PLAN_OUTCOME"),
        ("lint", "LINT_OUTCOME"),
        ("test", "TEST_OUTCOME"),
        ("package", "PACKAGE_OUTCOME"),
        ("installer", "INSTALLER_OUTCOME"),
        ("publish", "PUBLISH_OUTCOME"),
    ):
        if env.get(key) == "failure":
            if stage == "plan" and str(env.get("DETAIL", "")).startswith("Merging "):
                return "merge"
            return stage
    if str(env.get("DETAIL", "")).startswith("Merging "):
        return "merge"
    return "unknown"


def fuse_marker(upstream, head_short, stage):
    return f"<!-- sync-fuse: upstream={upstream} head={head_short} stage={stage} -->"


def latest_fuse_marker(issue_body, comments=()):
    """Return the last sync-fuse marker seen across the issue body and its comments."""
    found = None
    for text in [issue_body or "", *(c.get("body", "") for c in comments)]:
        for match in FUSE_MARKER_RE.finditer(text):
            found = f"<!-- sync-fuse: {match.group(1)} -->"
    return found


def build_alert_body(env, *, head_short="", report_text="", meta=None):
    upstream = env.get("UPSTREAM") or "the latest release"
    stage = detect_failed_stage(env, has_merge_report=bool(report_text.strip()))
    head = (head_short or env.get("HEAD_SHA", "")[:7] or "unknown")
    detail = env.get("DETAIL") or f"Step `{stage}` failed before publish."
    marker = fuse_marker(upstream, head, stage)
    lines = [
        marker,
        f"Keeping up with upstream `{upstream}` failed during `{stage}`, so nothing was published.",
        "",
        f"- **Stage**: `{stage}`",
        f"- **Commit**: `{head}`",
        f"- **Reason**: {detail}",
        f"- **Run**: {env.get('RUN_URL', 'N/A')}",
    ]
    if report_text.strip():
        lines.extend(["", report_text.strip()])
    elif meta and meta.get("merge_clean"):
        lines.extend([
            "",
            f"### Stage 2 Post-Merge Verification Failure (`{stage}`)",
            "",
            f"`git merge {upstream}` completed with **0 textual conflicts**, then failed in "
            f"`{stage}`. Nothing was pushed to the default branch.",
        ])
        suspects = meta.get("suspects") or []
        if suspects:
            lines.extend([
                "",
                "**Semantic-Collision Suspects (modified by both upstream and fork):**",
                "",
                "| Fork Concern | File |",
                "| --- | --- |",
                *(f"| `{item['concern']}` | `{item['path']}` |" for item in suspects),
            ])
    lines.extend([
        "",
        "Fix it on the default branch, then run `Custom UI Sync & Windows Release` again.",
    ])
    return "\n".join(lines), marker, stage


def alert(env):
    upstream = env.get("UPSTREAM") or "the latest release"
    report_path = env.get("SYNC_REPORT_PATH", "").strip()
    if not report_path and env.get("RUNNER_TEMP", "").strip():
        report_path = str(Path(env["RUNNER_TEMP"]) / "sync-fuse-report.md")
    meta_path = env.get("SYNC_META_PATH", "").strip()
    if not meta_path and env.get("RUNNER_TEMP", "").strip():
        meta_path = str(Path(env["RUNNER_TEMP"]) / "sync-fuse-meta.json")
    report_text = ""
    if report_path and Path(report_path).is_file():
        report_text = Path(report_path).read_text(encoding="utf-8", errors="replace")
    meta = None
    if meta_path and Path(meta_path).is_file():
        try:
            meta = json.loads(Path(meta_path).read_text(encoding="utf-8"))
        except ValueError:
            meta = None

    head_short = env.get("HEAD_SHA", "")[:7]
    if not head_short:
        done = run("git", "rev-parse", "--short", "HEAD", check=False)
        head_short = done.stdout.strip() if done.returncode == 0 else "unknown"

    body, marker, stage = build_alert_body(
        env, head_short=head_short, report_text=report_text, meta=meta
    )
    desired_title = f"{ALERT} {upstream}"
    repo = env["GH_REPO"]
    known = open_alerts(repo)
    if known:
        issue = known[0]
        number = str(issue["number"])
        if issue.get("title") != desired_title:
            run("gh", "issue", "edit", number, "--title", desired_title)
        comments = json.loads(
            run("gh", "api", f"repos/{repo}/issues/{number}/comments?per_page=100").stdout
        )
        if latest_fuse_marker(issue.get("body", ""), comments) == marker:
            print(f"Duplicate fuse alert suppressed for {upstream} ({head_short}, {stage}).")
            return
        run("gh", "issue", "comment", number, "--body", body)
    else:
        run("gh", "issue", "create", "--title", desired_title, "--body", body)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    parser.add_argument("command", choices=("plan", "publish", "alert"))
    command = parser.parse_args().command
    sys.stdout.reconfigure(encoding="utf-8")
    {"plan": plan, "publish": publish, "alert": alert}[command](os.environ)

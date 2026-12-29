"""Keep this fork on upstream's latest stable release and publish its Windows build.

Versions read ``X.Y.Z+ui.N``: upstream's release, then this fork's revision of it.
Upstream's ``X.Y.Z-fix`` rebuilds count as another revision of ``X.Y.Z``. Installed
copies skip versions with a pre-release part, so ``X.Y.Z-fix+ui.N`` would reach nobody.

``plan`` merges upstream and picks the version, ``publish`` uploads what the job built,
``alert`` opens an issue when either failed. Nothing is pushed before ``publish``.
"""
import argparse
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
# Git cannot merge two version bumps; the version is rewritten afterwards anyway.
MANIFESTS = ("Cargo.toml", "Cargo.lock")
CUSTOM_LOG = Path("docs/CUSTOM_CHANGELOG.md")
ALERT = "[Auto-Sync Fuse]"
# Upstream entries that change nothing in a Windows build.
UNRELATED = ("开发工具", "构建", "发布", "macOS", "Linux")
MAX_UPSTREAM_ENTRIES = 12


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


def custom_entries(version, path=CUSTOM_LOG):
    """The hand-written entries for exactly this version, if there are any."""
    for section in re.split(r"^## ", Path(path).read_text(encoding="utf-8"), flags=re.M)[1:]:
        heading, _, body = section.partition("\n")
        if heading.split(" - ")[0].strip() == f"v{version}":
            return [line for line in body.splitlines() if line.strip()]
    return []


def upstream_entries(sections, previous, upstream):
    """What Windows users gain between two stable upstream tags, newest release first."""
    low, high = stable_key(previous), stable_key(upstream)
    tags = [tag for tag in sections if (key := stable_key(tag)) and low < key <= high]
    entries = [
        f"- **{title}**：{description}"
        for tag in sorted(tags, key=stable_key, reverse=True)
        for title, (removed, description) in sections[tag].items()
        if not removed and title.split("·")[0] not in UNRELATED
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


def run(*args, check=True):
    done = subprocess.run(args, capture_output=True, text=True, encoding="utf-8", errors="replace")
    if check and done.returncode:
        raise RuntimeError(f"{' '.join(args[:3])} failed: {done.stderr.strip() or done.stdout.strip()}")
    return done


def git(*args):
    return run("git", *args).stdout.strip()


def emit(**values):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
        for key, value in values.items():
            line = f"{key}={' '.join(str(value).split())}"
            print(line)
            print(line, file=output)


def published_tags(repo):
    releases = json.loads(run("gh", "api", f"repos/{repo}/releases?per_page=100").stdout)
    return {release["tag_name"] for release in releases if not release["draft"]}


def merge(upstream):
    done = run("git", "merge", "--no-commit", "--no-ff", upstream, check=False)
    conflicts = git("diff", "--name-only", "--diff-filter=U").splitlines()
    ours = [path for path in conflicts if path not in MANIFESTS]
    if ours or (done.returncode and not conflicts):
        reason = f"conflicts in {', '.join(ours)}" if ours else done.stderr or done.stdout
        run("git", "merge", "--abort", check=False)
        emit(detail=f"Merging {upstream}: {reason}")
        raise SystemExit(f"::error::Merging {upstream}: {reason}")
    if conflicts:
        git("checkout", "--theirs", "--", *conflicts)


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
        merge(upstream)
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

    for number in open_alerts(repo):
        run("gh", "issue", "close", number, "--comment", f"Published {tag} on upstream {upstream}.")
    with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
        print(f"### Published `{tag}`\n\n| File | MiB | SHA-256 |\n| --- | ---: | --- |", file=summary)
        for path in files:
            size = path.stat().st_size / (1024 * 1024)
            print(f"| `{path.name}` | {size:.2f} | `{hashes[path.name]}` |", file=summary)
    print(f"Published {tag}")


def open_alerts(repo):
    issues = json.loads(run("gh", "api", f"repos/{repo}/issues?state=open&per_page=100").stdout)
    return [
        str(issue["number"]) for issue in issues
        if "pull_request" not in issue and issue["title"].startswith(ALERT)
    ]


def alert(env):
    upstream = env.get("UPSTREAM") or "the latest release"
    detail = env.get("DETAIL") or "A build, test or release step failed."
    body = (
        f"Keeping up with upstream `{upstream}` failed, so nothing was published.\n\n"
        f"- **Reason**: {detail}\n- **Run**: {env['RUN_URL']}\n\n"
        "Fix it on the default branch, then run `Custom UI Sync & Windows Release` again."
    )
    known = open_alerts(env["GH_REPO"])
    if known:
        run("gh", "issue", "comment", known[0], "--body", body)
    else:
        run("gh", "issue", "create", "--title", f"{ALERT} {upstream}", "--body", body)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    parser.add_argument("command", choices=("plan", "publish", "alert"))
    command = parser.parse_args().command
    sys.stdout.reconfigure(encoding="utf-8")
    {"plan": plan, "publish": publish, "alert": alert}[command](os.environ)

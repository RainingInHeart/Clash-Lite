"""Capture NSH and CPUI interfaces from synthetic data on a Windows runner.

Upstream's bench/screenshots.py builds NSH in a throwaway folder and covers every page
in its normal state. This script reuses the compiled binary (which includes both NSH and
CPUI by default in v0.7.0), adds NSH edge-case fixtures & v0.7.0 views, and captures
native offscreen CPUI previews (`--preview --ui cpui`) for dual-engine visual parity.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

SCRIPTS = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS / "bench"))

import screenshots

ROOT = SCRIPTS.parent
WIDTH = 1100

NSH_FIXTURE_STATES = (
    ("Home", "empty"),
    ("Home", "loading"),
    ("Home", "error"),
    ("Home", "dialog"),
    ("Proxy", "empty"),
    ("Proxy", "large"),
    ("Proxy", "long-text"),
    ("Files", "empty"),
    ("Files", "long-text"),
)

NSH_V070_STATES = (
    ("Proxy", "groups-list", ("--state", "groups-list")),
    ("Settings", "tab-0-general", ("--settings-tab", "0")),
    ("Settings", "tab-2-dns", ("--settings-tab", "2", "--state", "dns-secure")),
    ("Settings", "tab-5-about", ("--settings-tab", "5")),
)

# (Page, width, label_prefix_or_none, extra_cli_args)
CPUI_SPECS = (
    ("Home", 1100, None, ()),
    ("Home", 640, None, ()),
    ("Proxy", 1100, None, ()),
    ("Proxy", 1100, "groups-list", ("--state", "groups-list")),
    ("Files", 1100, None, ()),
    ("Settings", 1100, "tab-0-general", ("--settings-tab", "0")),
    ("Settings", 1100, "tab-2-dns", ("--settings-tab", "2", "--state", "dns-secure")),
    ("Settings", 1100, "tab-5-about", ("--settings-tab", "5")),
    ("Links", 1100, None, ()),
    ("Rules", 1100, None, ()),
    ("Logs", 1100, None, ()),
    ("Test", 1100, None, ()),
)


def cpui_preview_args(page, width, theme, out_path, extra_args=(), language="zh-CN"):
    """Build CLI args for v0.7.0 native offscreen CPUI preview (lowercase page ids)."""
    return [
        "--preview",
        "--ui", "cpui",
        "--page", page.lower(),
        "--width", str(width),
        "--theme", theme,
        "--language", language,
        "--out", str(out_path),
        *extra_args,
    ]


def capture_nsh_states(exe, tree, pages, folder):
    captured = []
    for page, state in NSH_FIXTURE_STATES:
        if page not in pages:
            continue
        for theme in ("light", "dark"):
            dest = tree / f"nsh-{page}-{state}-{theme}"
            dest.mkdir()
            env = dict(os.environ, SHOT_DIR=str(dest), SHOT_WIDTH=str(WIDTH),
                       TMP=str(dest), TEMP=str(dest))
            args = screenshots.preview_args(page, WIDTH, theme, "zh-CN")
            subprocess.run([exe, *args, "--fixture", state],
                           cwd=tree, env=env, check=True, timeout=30)
            shot = dest / "2x.png"
            screenshots.check_png(shot, WIDTH * 2, screenshots.HEIGHT * 2)
            path = folder / page / f"{state}-{theme}.png"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(shot.read_bytes())
            rel = path.relative_to(folder).as_posix()
            captured.append((page, f"{screenshots.PAGES[page]} · {state} · {theme}", rel))
            print(path.relative_to(ROOT), flush=True)

    for page, label, extra_args in NSH_V070_STATES:
        if page not in pages:
            continue
        for theme in ("light", "dark"):
            dest = tree / f"nsh-{page}-{label}-{theme}"
            dest.mkdir()
            env = dict(os.environ, SHOT_DIR=str(dest), SHOT_WIDTH=str(WIDTH),
                       TMP=str(dest), TEMP=str(dest))
            args = screenshots.preview_args(page, WIDTH, theme, "zh-CN")
            subprocess.run([exe, *args, *extra_args],
                           cwd=tree, env=env, check=True, timeout=30)
            shot = dest / "2x.png"
            screenshots.check_png(shot, WIDTH * 2, screenshots.HEIGHT * 2)
            path = folder / page / f"{label}-{theme}.png"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(shot.read_bytes())
            rel = path.relative_to(folder).as_posix()
            captured.append((page, f"{screenshots.PAGES[page]} · {label} · {theme}", rel))
            print(path.relative_to(ROOT), flush=True)
    return captured


def capture_cpui(exe, tree, pages, folder):
    captured = []
    for page, width, label, extra_args in CPUI_SPECS:
        if page not in pages:
            continue
        for theme in ("light", "dark"):
            name = f"{label}-{theme}.png" if label else f"{theme}-{width}-2x.png"
            path = folder / "cpui" / page / name
            path.parent.mkdir(parents=True, exist_ok=True)
            dest = tree / f"cpui-{page}-{label or width}-{theme}"
            dest.mkdir()
            env = dict(os.environ, TMP=str(dest), TEMP=str(dest))
            args = cpui_preview_args(page, width, theme, path, extra_args)
            subprocess.run([exe, *args], cwd=tree, env=env, check=True, timeout=30)
            screenshots.check_png(path, width * 2, screenshots.HEIGHT * 2)
            rel = path.relative_to(folder).as_posix()
            tag = label or f"{width} · 2×"
            captured.append((page, f"CPUI · {screenshots.PAGES[page]} · {tag} · {theme}", rel))
            print(path.relative_to(ROOT), flush=True)
    return captured


def write_gallery(folder, pages, nsh_extras, cpui_entries, *, include_nsh=True):
    html = ['''<!doctype html><html lang="zh-CN"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Clash Lite · 双引擎界面核对</title>
<style>
body{margin:auto;max-width:1600px;background:#171614;color:#eeece7;font:15px system-ui;padding:2vw}
nav{position:sticky;top:0;background:#171614f5;padding:14px 0;display:flex;flex-wrap:wrap;gap:14px}
nav a{color:#e88c69;text-decoration:none}h2{scroll-margin-top:84px}p{color:#a8a49c}
section{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(520px,100%),1fr));gap:22px}
figure{margin:0}img{display:block;width:100%;border-radius:8px;margin-top:8px}
</style><h1>Clash Lite · 双引擎界面核对（NSH + CPUI）</h1>
<p>合成数据 · 高度 720 · 点击查看原图</p><nav>''']
    if include_nsh:
        html.extend(f'<a href="#{page}">NSH · {screenshots.PAGES[page]}</a>' for page in pages)
    if cpui_entries:
        html.append('<a href="#cpui">CPUI 双引擎核对</a>')
    html.append("</nav>")

    if include_nsh:
        by_page = {}
        for page, caption, src in nsh_extras:
            by_page.setdefault(page, []).append((caption, src))
        for page in pages:
            html.append(f'<h2 id="{page}">NSH · {screenshots.PAGES[page]}</h2><section>')
            for theme, label in (("light", "浅色"), ("dark", "深色")):
                for width in screenshots.WIDTHS:
                    for scale in (1, 2):
                        src = f"{page}/{theme}-{width}-{scale}x.png"
                        if (folder / src).is_file():
                            caption = f"{screenshots.PAGES[page]} · {label} · {width} · {scale}×"
                            html.append(
                                f'<figure>{caption}<a href="{src}"><img loading="lazy" '
                                f'src="{src}" alt="{caption}"></a></figure>'
                            )
            for caption, src in by_page.get(page, ()):
                html.append(
                    f'<figure>{caption}<a href="{src}"><img loading="lazy" '
                    f'src="{src}" alt="{caption}"></a></figure>'
                )
            html.append("</section>")

    if cpui_entries:
        html.append('<h2 id="cpui">CPUI 双引擎核对</h2><section>')
        for _, caption, src in cpui_entries:
            html.append(
                f'<figure>{caption}<a href="{src}"><img loading="lazy" '
                f'src="{src}" alt="{caption}"></a></figure>'
            )
        html.append("</section>")

    path = folder / "index.html"
    path.write_text("\n".join(html) + "</html>", encoding="utf-8")
    print(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    parser.add_argument("--page", nargs="+", choices=screenshots.PAGES, default=list(screenshots.PAGES))
    parser.add_argument("--engine", choices=("both", "nsh", "cpui"), default="both")
    args = parser.parse_args()
    pages = dict.fromkeys(args.page)
    target = ROOT / "target"
    folder = target / "screenshots"
    nsh_extras = []
    cpui_entries = []
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        tree = Path(tmp)
        screenshots.prepare(tree)
        subprocess.run(
            ["cargo", "build", "--locked", "--features", "ui-preview",
             "--bin", "clashlite", "--target-dir", str(target)],
            cwd=tree, check=True,
        )
        exe = target / "debug" / screenshots.exe_name()
        if args.engine in ("both", "nsh"):
            screenshots.capture_windows(exe, tree, pages, "zh-CN", folder)
            nsh_extras = capture_nsh_states(exe, tree, pages, folder)
        if args.engine in ("both", "cpui"):
            cpui_entries = capture_cpui(exe, tree, pages, folder)
    write_gallery(folder, pages, nsh_extras, cpui_entries, include_nsh=args.engine != "cpui")


if __name__ == "__main__":
    main()

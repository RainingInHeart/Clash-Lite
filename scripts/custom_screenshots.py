"""Capture the interface from synthetic data on a Windows runner (see bench/screenshots.py).

Upstream's script builds in a throwaway folder and covers every page in its normal state.
This one reuses the job's compiled dependencies and adds the states a restyle can break:
no data, a loading service, an error, long names, a large group and an open dialog.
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
STATES = [
    ("Home", "empty"), ("Home", "loading"), ("Home", "error"), ("Home", "dialog"),
    ("Proxy", "empty"), ("Proxy", "large"), ("Proxy", "long-text"),
    ("Files", "empty"), ("Files", "long-text"),
]
WIDTH = 1100


def capture_states(exe, tree, folder):
    for page, state in STATES:
        for theme in ("light", "dark"):
            dest = tree / f"{page}-{state}-{theme}"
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
            print(path.relative_to(ROOT), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    parser.add_argument("--page", nargs="+", choices=screenshots.PAGES, default=screenshots.PAGES)
    pages = dict.fromkeys(parser.parse_args().page)
    target = ROOT / "target"
    folder = target / "screenshots"
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        tree = Path(tmp)
        screenshots.prepare(tree)
        subprocess.run(["cargo", "build", "--locked", "--features", "ui-preview",
                        "--bin", "clashlite", "--target-dir", str(target)], cwd=tree, check=True)
        exe = target / "debug" / screenshots.exe_name()
        screenshots.capture_windows(exe, tree, pages, "zh-CN", folder)
        capture_states(exe, tree, folder)
    screenshots.gallery(folder, pages)


if __name__ == "__main__":
    main()

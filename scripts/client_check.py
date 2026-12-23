#!/usr/bin/env python3
"""`just client-check`: what only a client can show, in one game session (docs/client-test.md).

Extra arguments go to `vsferris play`, such as `--dry-run`.
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODS = [
    "examples/clientcheck",
    "examples/pincer",
    "examples/bugtracker",
    "crates/vsferris-cli/tests/enginecheck",
]
# The game's own libraries, which `enginecheck` binds. They are copied, never committed.
LIBRARIES = [
    "OpenTK.Graphics.dll",
    "OpenTK.Audio.OpenAL.dll",
    "OpenTK.Windowing.GraphicsLibraryFramework.dll",
]


def main() -> None:
    game = Path(os.environ.get("VINTAGE_STORY") or Path.home() / "Games/VintageStory/installed")
    libs = ROOT / "crates/vsferris-cli/tests/enginecheck/libs"
    libs.mkdir(exist_ok=True)
    for name in LIBRARIES:
        shutil.copy2(game / "Lib" / name, libs / name)
    command = ["cargo", "run", "--quiet", "--package", "vsferris-cli", "--", "play", *MODS]
    subprocess.run([*command, "--world", "vsferris-check", *sys.argv[1:]], cwd=ROOT, check=True)


if __name__ == "__main__":
    main()

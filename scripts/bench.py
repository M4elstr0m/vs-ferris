#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
# Copyright (c) 2026 M4elstr0m
"""`just bench`: the same operations in a C# mod and in a Rust mod, timed on one local server.

The server stops by itself. The table is printed and written to target/bench.md.
"""

import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "target/vsferris-bench"
BUILT = ROOT / "target/bench-cs"
CSHARP = ROOT / "examples/bench/csharp"


def build_csharp(game: Path) -> None:
    command = ["dotnet", "build", "-c", "Release", "--nologo", "-v", "quiet"]
    command += ["--artifacts-path", str(BUILT), f"-p:VintageStory={game}"]
    subprocess.run([*command, str(CSHARP / "BenchCs.csproj")], check=True)
    mods = DATA / "Mods"
    shutil.rmtree(mods, ignore_errors=True)
    mods.mkdir(parents=True)
    with zipfile.ZipFile(mods / "benchcs_0.1.0.zip", "w") as package:
        package.write(CSHARP / "modinfo.json", "modinfo.json")
        package.write(BUILT / "bin/BenchCs/release/BenchCs.dll", "BenchCs.dll")


def serve() -> list[list[str]]:
    command = ["cargo", "run", "--quiet", "--package", "vsferris-cli", "--", "serve", "--once"]
    command += ["examples/bench", "--port", "42498", "--data-path", str(DATA)]
    # Makes .NET optimise hot code at once, as a server that has settled has done.
    environment = {**os.environ, "DOTNET_TC_CallCountingDelayMs": "0"}
    rows, done, failures = [], False, []
    with subprocess.Popen(
        command, cwd=ROOT, env=environment, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, text=True,
    ) as server:
        for line in server.stdout:
            if "BENCH|" in line:
                rows.append(line.strip().split("BENCH|", 1)[1].split("|"))
                print(line.strip().split("BENCH|", 1)[1], file=sys.stderr)
            elif "BENCH done" in line:
                done = True
            elif "[Server Error]" in line or "Exception" in line:
                failures.append(line.rstrip())
    if not done or failures:
        sys.exit("\n".join(["bench: the run failed", *failures[:30]]))
    return rows


def nanoseconds(value: float) -> str:
    return f"{value:,.1f} ns" if value < 100 else f"{value:,.0f} ns"


def table(rows: list[list[str]]) -> str:
    lines = ["| Operation | C# | Rust | Rust / C# | Difference per call |", "|---|--:|--:|--:|--:|"]
    group = None
    for where, name, csharp, rust in rows:
        if where != group:
            group = where
            lines.append(f"| **{group}** | | | | |")
        ours, theirs = float(rust), float(csharp)
        ratio = f"{ours / theirs:.1f}x" if theirs >= 0.5 else "n/a"
        difference = ours - theirs
        sign = "+" if difference >= 0 else "-"
        lines.append(
            f"| {name} | {nanoseconds(theirs)} | {nanoseconds(ours)} | {ratio} "
            f"| {sign}{nanoseconds(abs(difference))} |"
        )
    return "\n".join(lines) + "\n"


def main() -> None:
    if len(sys.argv) > 1:
        os.environ["BENCH_ONLY"] = sys.argv[1]
    game = Path(os.environ.get("VINTAGE_STORY") or Path.home() / "Games/VintageStory/installed")
    # A fresh world, so that what an earlier run spawned is not counted.
    shutil.rmtree(DATA / "Saves", ignore_errors=True)
    build_csharp(game)
    result = table(serve())
    if len(sys.argv) == 1:
        (ROOT / "target/bench.md").write_text(result)
    print(result)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# SPDX-License-Identifier: MPL-2.0
# Copyright (c) 2026 M4elstr0m
"""Releases vsferris from this machine: builds it for every platform, packages it with checksums and
notes, and hands it to `gh`. Nothing leaves the machine without --draft or --publish."""

import argparse
import hashlib
import io
import os
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACKAGE = "vsferris-cli"
PROGRAM = "vsferris"
REPOSITORY = "M4elstr0m/vs-ferris"

# Rust target, and the platform in the name of its package.
TARGETS = [
    ("x86_64-unknown-linux-musl", "linux_amd64"),
    ("aarch64-unknown-linux-musl", "linux_arm64"),
    ("x86_64-pc-windows-gnu", "windows_amd64"),
    ("x86_64-apple-darwin", "darwin_amd64"),
    ("aarch64-apple-darwin", "darwin_arm64"),
]

# The files that name the workspace version: its own, and the path dependencies between its crates.
VERSIONED = ["Cargo.toml", "crates/vsferris/Cargo.toml", "crates/vsferris-cli/Cargo.toml"]

SECTIONS = [
    ("feat", "New"),
    ("fix", "Fixes"),
    ("perf", "Performance"),
    ("refactor", "Refactoring"),
    ("docs", "Documentation"),
    ("test", "Tests"),
    ("build", "Build"),
    ("chore", "Chores"),
]


def fail(why):
    sys.exit(f"release: {why}")


def run(*command, env=None):
    print("$ " + " ".join(str(part) for part in command), flush=True)
    if subprocess.run(command, cwd=ROOT, env=env).returncode != 0:
        fail(f"`{command[0]} {command[1]}` failed")


def read(*command):
    done = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 else None


def numbers(version):
    found = re.fullmatch(r"v?(\d+)\.(\d+)\.(\d+)", version or "")
    return tuple(int(part) for part in found.groups()) if found else None


def workspace_version():
    text = (ROOT / "Cargo.toml").read_text()
    return re.search(r'^\[workspace\.package\][^\[]*?^version = "([^"]+)"', text, re.M | re.S)[1]


def set_version(old, new):
    """Writes the new version wherever the old one names a crate of the workspace."""
    before = {path: (ROOT / path).read_text() for path in VERSIONED + ["Cargo.lock"]}
    for path in VERSIONED:
        text = re.sub(
            rf'^(version = |vsferris[\w-]* = \{{ version = )"{re.escape(old)}"',
            rf'\g<1>"{new}"',
            before[path],
            flags=re.M,
        )
        (ROOT / path).write_text(text)
    run("cargo", "update", "--workspace", "--offline", "--quiet")
    return before


def restore(before):
    for path, text in before.items():
        (ROOT / path).write_text(text)


def released_versions():
    tags = (read("git", "tag", "--list", "v*") or "").split()
    return sorted((tag for tag in tags if numbers(tag)), key=numbers)


def preflight(tag, publishing):
    missing = [tool for tool in ("cargo", "git", "zig", "cargo-zigbuild") if not shutil.which(tool)]
    if missing:
        fail(f"install {', '.join(missing)} first")
    installed = (read("rustup", "target", "list", "--installed") or "").split()
    absent = [target for target, _ in TARGETS if target not in installed]
    if absent:
        fail(f"run `rustup target add {' '.join(absent)}` first")
    if not publishing:
        return
    if not shutil.which("gh") or read("gh", "auth", "status") is None:
        fail("`gh` has to be installed and logged in")
    if read("git", "branch", "--show-current") != "main":
        fail("releases are made from main")
    if read("git", "status", "--porcelain"):
        fail("the working tree has changes; commit or remove them")
    run("git", "fetch", "--quiet", "--tags", "origin")
    if read("git", "rev-list", "--count", "HEAD..origin/main") != "0":
        fail("origin/main is ahead; pull first")
    if read("gh", "release", "view", tag, "--repo", REPOSITORY) is not None:
        fail(f"{tag} is already released")
    tagged = read("git", "rev-parse", "--verify", "--quiet", f"{tag}^{{commit}}")
    # A tag on this commit without a release is what a run that stopped half way leaves.
    if tagged and tagged != read("git", "rev-parse", "HEAD"):
        fail(f"the tag {tag} is already on another commit")
    newer = [other for other in released_versions() if numbers(other) > numbers(tag)]
    if newer:
        fail(f"{tag} is older than {newer[-1]}")


def build(commit):
    """Builds the program for every target, naming no folder of this machine in it."""
    environment = dict(os.environ)
    environment.setdefault("CARGO_BUILD_JOBS", "4")
    environment["CARGO_TARGET_DIR"] = str(ROOT / "target/release-build")
    environment["CARGO_PROFILE_RELEASE_STRIP"] = "symbols"
    environment["VSFERRIS_RELEASE_COMMIT"] = commit
    environment["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
        f"--remap-path-prefix={folder}={name}"
        for folder, name in ((Path.home(), "~"), (ROOT, "vs-ferris"))
    )
    programs = {}
    for target, platform in TARGETS:
        run(
            "cargo", "zigbuild", "--release", "--locked",
            "--package", PACKAGE, "--target", target,
            env=environment,
        )  # fmt: skip
        name = PROGRAM + (".exe" if "windows" in target else "")
        program = ROOT / "target/release-build" / target / "release" / name
        if str(Path.home()).encode() in program.read_bytes():
            fail(f"{program} names your home folder")
        programs[platform] = program
    return programs


def package(tag, programs, dist):
    extras = [ROOT / "README.md", ROOT / "LICENSE"]
    archives = []
    for platform, program in programs.items():
        name = f"{PROGRAM}_{tag}_{platform}"
        files = [(program, program.name, 0o755)] + [(path, path.name, 0o644) for path in extras]
        if platform.startswith("windows"):
            archive = dist / f"{name}.zip"
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zipped:
                for path, inside, _ in files:
                    zipped.write(path, f"{name}/{inside}")
        else:
            archive = dist / f"{name}.tar.gz"
            with tarfile.open(archive, "w:gz") as tarred:
                for path, inside, mode in files:
                    content = path.read_bytes()
                    entry = tarfile.TarInfo(f"{name}/{inside}")
                    entry.size, entry.mode = len(content), mode
                    tarred.addfile(entry, io.BytesIO(content))
        archives.append(archive)
    checksums = dist / "checksums.txt"
    checksums.write_text(
        "".join(f"{hashlib.sha256(a.read_bytes()).hexdigest()}  {a.name}\n" for a in archives)
    )
    return archives + [checksums]


def changelog(since):
    """The commits since a tag, grouped by their Conventional Commit type."""
    log = read("git", "log", "--no-merges", "--format=%s", f"{since}..HEAD" if since else "HEAD")
    parsed = [re.fullmatch(r"(\w+)(?:\(([^)]*)\))?!?: (.*)", line) for line in (log or "").split("\n")]
    text = ""
    for kind, title in SECTIONS:
        lines = [
            f"- **{found[2]}**: {found[3]}" if found[2] else f"- {found[3]}"
            for found in parsed
            if found and found[1] == kind and not found[3].startswith("release ")
        ]
        if lines:
            text += f"## {title}\n\n" + "\n".join(lines) + "\n\n"
    return text


def notes(tag):
    earlier = [other for other in released_versions() if numbers(other) < numbers(tag)]
    previous = earlier[-1] if earlier else None
    written = ROOT / "docs/release-notes" / f"{tag}.md"
    body = written.read_text().strip() + "\n\n" if written.is_file() else changelog(previous)
    link = f"https://github.com/{REPOSITORY}"
    compare = f"**Full Changelog**: {link}/compare/{previous}...{tag}\n\n##\n\n" if previous else ""
    return f"""# **vs-ferris - {tag}**

**Write Vintage Story mods entirely in Rust.**

_Unofficial, free and open source (MPL 2.0). Not affiliated with Anego Studios._

{body}## Install

With Rust installed, which building a mod needs anyway:

```
cargo install --git {link} --tag {tag} vsferris-cli
```

Or take the package for your system below, and put `{PROGRAM}` in a `bin` folder on your `PATH`, such as `~/.cargo/bin`, so that `{PROGRAM} upgrade` can replace it. `checksums.txt` holds the SHA-256 of each package.

The Windows and macOS builds are cross-compiled on Linux and have **never been run**.

##

{compare}Please refer to the [README]({link}#readme) for requirements and further information.

Do not hesitate to reach me, by creating an [issue]({link}/issues) or a [discussion]({link}/discussions) on this repository.
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="the version to release, such as v0.2.0")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--dry-run", action="store_true", help="build into dist/ only (the default)")
    mode.add_argument("--draft", action="store_true", help="tag, push and create a draft release")
    mode.add_argument("--publish", action="store_true", help="tag, push and publish the release")
    parser.add_argument("--skip-tests", action="store_true", help="do not run `just check` and `just smoke`")
    options = parser.parse_args()
    if not numbers(options.version) or not options.version.startswith("v"):
        fail("a version looks like v1.2.3")
    tag, version = options.version, options.version[1:]
    publishing = options.draft or options.publish
    preflight(tag, publishing)

    old = workspace_version()
    before = set_version(old, version) if old != version else None
    committed = False
    try:
        if publishing and not options.skip_tests:
            run("just", "check")
            run("just", "smoke")
        if publishing and before:
            run("git", "commit", "--quiet", "--all", "--message", f"chore: release {tag}")
            committed = True
        commit = read("git", "rev-parse", "--short=10", "HEAD")
        programs = build(commit)

        dist = ROOT / "dist" / tag
        shutil.rmtree(dist, ignore_errors=True)
        dist.mkdir(parents=True)
        assets = package(tag, programs, dist)
        (dist / "RELEASE_NOTES.md").write_text(notes(tag))
    finally:
        # A dry run, or a run that stopped before its commit, leaves the version as it was.
        if before and not committed:
            restore(before)

    print(f"\n{dist.relative_to(ROOT)}/")
    for path in sorted(dist.iterdir()):
        print(f"  {path.name}  ({path.stat().st_size:,} bytes)")
    if not publishing:
        print("\nDry run: nothing was committed, tagged or uploaded.")
        return

    if read("git", "rev-parse", "--verify", "--quiet", f"refs/tags/{tag}") is None:
        run("git", "tag", "--annotate", tag, "--message", tag)
    run("git", "push", "--quiet", "origin", "main", f"refs/tags/{tag}")
    draft = ["--draft"] if options.draft else []
    run(
        "gh", "release", "create", tag, "--repo", REPOSITORY, "--verify-tag",
        "--title", f"vs-ferris {tag}", "--notes-file", dist / "RELEASE_NOTES.md",
        *draft, *assets,
    )  # fmt: skip


if __name__ == "__main__":
    main()

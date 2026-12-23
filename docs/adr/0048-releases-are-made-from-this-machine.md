# 0048. Releases are made from the maintainer's machine

- Status: accepted
- Date: 2026-12-23

## Context

A release was a tag made by hand, after setting the version in four files. There is no CI, and no API key should be kept. The maintainer releases another project with a local script and `gh`, in the manner of GoReleaser.

## Decision

- `just release vX.Y.Z` runs `scripts/release.py`. It is a dry run unless `--draft` or `--publish` is given.
- It sets the version, runs the checks, cross-builds `vsferris` with `cargo-zigbuild` for Linux, Windows and macOS, packages it with checksums and notes, tags, and creates the release with `gh`.
- A released program carries the commit it was built from (`VSFERRIS_RELEASE_COMMIT`) in place of the folder, so new mods are pinned to it. Builds remap the home and project folders, and the script refuses a program that still names the home folder.
- `upgrade` stays a `cargo install` from the tag, for a released program too: whoever builds mods has cargo, and it needs no unpacking or verification code. It therefore wants the program in a `bin` folder.

## Consequences

Releasing needs `zig`, `cargo-zigbuild` and five Rust targets. The Windows and macOS programs are built and never run, and the notes say so. Upgrading a downloaded program compiles it from source. Packages are not signed.

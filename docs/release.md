# Releasing

Releases are made from the maintainer's machine with `gh`. There is no CI and no token to keep.

```bash
just release v0.2.0             # dry run: builds and packages into dist/v0.2.0
just release v0.2.0 --draft     # tags, pushes and creates a draft release
just release v0.2.0 --publish   # the public release
```

It needs `gh` (logged in), `zig`, `cargo-zigbuild` and the Rust targets listed at the top of `scripts/release.py`; it says which are missing.

## What a release does

1. With `--draft` or `--publish`, refuses unless on a clean `main` that is not behind `origin`, with no release of that version and nothing newer.
2. Sets the workspace version, if it differs.
3. With `--draft` or `--publish`, runs `just check` and `just smoke`, then commits the version as `chore: release vX.Y.Z`. `--skip-tests` leaves the tests out.
4. Builds `vsferris` for Linux (x86_64, arm64), Windows (x86_64) and macOS (x86_64, arm64), and packages each with the README and the licence. `checksums.txt` holds their SHA-256.
5. Writes `dist/vX.Y.Z/RELEASE_NOTES.md` from `docs/release-notes/vX.Y.Z.md`, or, without that file, from the commits since the last tag.
6. Tags, pushes `main` and the tag, and creates the release with the packages.

A dry run does steps 2, 4 and 5, and puts the version back. To write the notes by hand, add the file before releasing and commit it. A run that stops after its commit can be run again.

## A released program

It records the commit it was built from, not a folder, so the mods it creates are pinned to that commit. `vsferris upgrade` builds the next release with cargo and puts it where the program is, which has to be a `bin` folder.

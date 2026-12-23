# 0043. A mod is pinned to the API its tool was built with

- Status: accepted
- Date: 2026-12-23

## Context

A mod made by a tool installed from git depended on the repository's latest commit. The tool writes the C# that runs the mod, so a newer API than the tool knows may not build.

## Decision

- `new` and `init` pin `vsferris` to the commit the tool was built from (`rev`), or to its exact version from crates.io.
- When a mod's pin differs from the tool's commit, building it says so and gives the line to change. The tool does not edit the mod.

## Consequences

A mod keeps building as `main` moves. Moving it to a newer API is a change to one line, which replaces the `cargo update -p vsferris` of [0038](0038-updates-from-github-releases.md).

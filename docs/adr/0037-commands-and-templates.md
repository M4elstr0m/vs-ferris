# 0037. Commands for daily work, renamed, and project templates

- Status: accepted
- Date: 2026-12-23

## Context

`server` needed `--watch` to be useful, `client` did not say what it was for, a test was picked with a flag, and there was no quick way to see mistakes. `new` wrote one kind of project.

## Decision

- `vsferris serve` watches and restarts, `--once` runs without. `vsferris play` starts the game.
- `vsferris test [NAME]` runs the tests whose name contains `NAME`; `--mod FOLDER` picks mods, and may be repeated.
- `vsferris check` compiles the mod and its tests, validates the overrides and reads the asset files, without compiling C# or writing a zip.
- `vsferris new` and `init` take `--template hello|item|block|creature|screen` and ask in a terminal. Every template has a test that passes.

This replaces the command names of ADR 0027.

## Consequences

`check` does not compile the C#, so an error there still shows only in `build`.

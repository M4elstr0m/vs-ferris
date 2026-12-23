# 0027. Tests that run inside the game, and commands for daily work

- Status: accepted, superseded in part by 0037 for command names
- Date: 2026-12-22

## Context

`cargo test` cannot call the game, so nothing a mod did with the game could be checked without starting it and looking. Trying a change meant building and restarting by hand.

## Decision

- `#[vsferris::test]` marks a function that takes nothing or an `ICoreServerAPI`. It is always type checked and exported only when the crate is compiled with `--cfg vsferris_test`, so shipped mods hold no tests.
- `vsferris test` compiles that way (`cargo rustc`), builds a zip outside `dist/`, starts a headless server on a free port with an empty world, and reads the results from its output. A test fails on a panic or on a failed game call outside `try_call`. Errors logged outside the tests, such as a broken asset, fail the run too.
- `vsferris server --watch` rebuilds on change and restarts only if the build succeeds. It asks the server to stop, so the world is saved.
- `vsferris client` builds and starts the game on the mods with `--addModPath`, in the player's own data folder so that they are signed in. It is the one command that opens a window; no test runs it.
- `vsferris doctor` reports whether the game, .NET and the Rust target are there.

## Consequences

Tests run one after another on the server's main thread and share a world: they cannot wait for later ticks, and there is no player in them.

# 0030. End to end tests: tests that wait, and players of their own

- Status: accepted
- Date: 2026-12-23
- Extends: [0027](0027-in-game-tests-and-dev-commands.md)

## Context

Tests ran to completion inside one server tick and had no player. Timers, block entities and creatures could not be watched, and nothing a player does could be checked. The client cannot take part: it opens a window and needs an account.

## Decision

- A test may be `async`. The guest keeps its future and the host polls it once a tick, with a waker that does nothing. Waiting is just being pending, so no executor or runtime crate is needed, and a test reads as ordinary Rust.
- Each test has a time limit, checked in Rust so that the failure says what was being waited for. The command also stops a server that stops answering, as after an endless loop.
- A test player is a real TCP client inside the server process, using the game's own network and packet classes. The alternative, faking a player object in the server, would skip the code the server runs for players and break whenever a mod asked something the fake did not have.
- The test server is started with player verification, advertising and UPnP off, listening on `127.0.0.1` only, with a flat world, and is thrown away afterwards.
- Every action is followed by a mark on a private channel and returns when the server has seen the mark. Tests therefore need no sleeps after actions.
- `--filter`, `--isolated` and `--standard-world` select tests, give each its own server, and change the world.

## Consequences

- The server half of a mod can be tested end to end. Screens, keys, rendering and the client half stay with `just client-check`.
- Test players do not move by walking and spend no time mining.
- The protocol is the game's private business. A game update can break `host/Players.cs`; the example tests, which `just smoke` runs, show it.
- Writing this showed that two host imports declared in one Rust function were merged into one. `import!` now wraps each declaration in a closure of its own.

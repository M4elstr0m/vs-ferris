# 0029. Examples that test themselves, and a self-check for the client

- Status: accepted
- Date: 2026-12-22

## Context

The only examples were test mods and snippets without assets. A game client cannot be run by the project's tests: it opens a window and needs a signed-in account.

## Decision

- Four small, complete mods with assets: `warhorn` (item), `watchfire` (block and block entity), `sentinel` (creature with AI), `journal` (screen, hot key, network, save). Each has `#[vsferris::test]` checks, run by `just examples-test` and as part of `just smoke`. Models and textures are referenced from the game, never copied.
- `clientcheck` exercises what needs a client or a player and writes `CLIENTCHECK` lines. A person runs it with `just client-check`.
- The generated shim calls an override through the author's own identifier, so a wrong signature also notes the method. The error's first line still points at the attribute.

## Consequences

The examples' screens, rendering and player behaviour stay unproven until a person has run the client check.

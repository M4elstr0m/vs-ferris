# 0041. The reference is searched from a terminal, and new mods say how

- Status: accepted
- Date: 2026-12-23

## Context

An assistant asked to write a mod has no browser open on the reference, and the generated source is too large to read. Left to memory it invents names.

## Decision

- `vsferris api <words>` searches the API the mod builds against, by Rust or C# name, and shows a type whole when its name is the only word. It reads the generated source, so it needs no index and no documentation build.
- `vsferris guide [words]` prints sections of the guide, which the tool carries.
- `new` and `init` write a `CLAUDE.md` with the commands, the shape of a mod, how to look the API up and what costs time in the game. An existing one is kept.

## Consequences

A search takes about a second. The reading is line by line and relies on the generator's layout. The notes are only as current as the tool that wrote them: they are not updated in existing mods.

# 0044. Rust names are recorded

- Status: accepted
- Date: 2026-12-23

## Context

Rust has no overloading, so each C# overload gets a name of its own, chosen among all of its overloads ([0033](0033-rust-names.md)). A game update that adds or deprecates one could move a plain name to another method, and a mod would then fail to compile, or call something else.

## Decision

- `crates/vsferris/bindgen/names.txt` records the Rust name of every type and member, by C# signature. It is seeded from 1.22.7.
- A recorded signature keeps its name. A new one gets a name that no recorded signature of that type is waiting for.
- A signature is the member and the parameters Rust passes to it, so a method that gains an optional parameter keeps the name of its shorter form.
- A signature that is gone holds nothing: what replaces it may take its name, and the compiler checks the new types.
- A class leaves to its descendants the names they already have, and takes over the name of a member moved up to it.
- `just names` records what a new game adds. `just check` fails until it has been run.

## Consequences

- A method moved by an update keeps its name without anyone doing anything. Its diff in `names.txt` says what was added.
- The file is about 4 MB (600 kB in git).
- A mod built against a game newer than the file gets derived names for what is new, which may still change when they are recorded.
- What other mods' DLLs bind is not recorded.

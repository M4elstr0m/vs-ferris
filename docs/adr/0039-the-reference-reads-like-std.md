# 0039. The reference reads like the standard library's

- Status: accepted
- Date: 2026-12-23

## Context

Every item carried the game's one paragraph of documentation and nothing else. A modder who knows C# could not tell what a Rust name stands for, and one who does not had no example to start from.

## Decision

- A generated item is documented as: the game's summary and remarks, `# Arguments`, `# Returns`, `# Examples`, `# C# equivalent` with the declaration, and a link to the official reference for the API assembly.
- Examples are files in `crates/vsferris/bindgen/examples`, named after the C# member they show. `cargo test --doc` compiles them, and the generator fails on one that documents nothing.
- Hand-written modules are documented as `std::fmt` is: what it is for, how to use it, and examples that compile.

## Consequences

The generated file grows from 44 to 60 MB. A mod builds in the same time, since comments cost the compiler next to nothing (34 s after an API change, before and after); `cargo doc` takes as long and as much memory as before, and writes 779 MB instead of 634. Examples are written by hand, so only the members a mod reaches for first have one. The official reference documents a newer pre-release of the game, so a link may name what the installed version does not have.

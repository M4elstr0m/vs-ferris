# 0014. Imports describe themselves, and each mod gets only the C# it uses

- Status: accepted
- Date: 2026-12-22
- Supersedes: 0010

## Context

53,000 host functions cannot go into every mod, and a numbered operation list would tie a mod to one exact build of the generator.

## Decision

- Every generated Rust binding declares its own WebAssembly import in module `cs`, whose name describes the call: kind, C# type, member, parameter and result types.
- The Rust compiler drops unused imports. `vsferris build` reads those that are left and writes the matching C# (`Glue.g.cs`), then compiles it against the game.
- Classes derived in Rust are exports described the same way.
- Imports in module `rt` are a small hand-written runtime (`crates/vsferris-cli/host`), called through a guard that logs exceptions.
- Values cross directly: primitives as WebAssembly values, vectors and nullables as short slot sequences, strings as pointer and length, objects as handles. Only mod data (`serde`) is JSON.

## Consequences

- A mod DLL contains only what it calls, and calls are direct and typed: the C# compiler checks them.
- A binding nobody uses is never compiled for a mod, so `just bindings` compiles all of them.
- Crates that import other modules cannot be used.

# 0018. Compile every binding, and measure the boundary

- Status: accepted
- Date: 2026-12-22
- Adds to: 0011, 0012

## Decision

- `just bindings` asks the tool to write the C# for every import and every class the generator offers, and compiles it against the game. It is part of `just check`.
- `just smoke` exercises a representative of each mechanism on a real server: values, strings, collections, overrides, interfaces to the game's registries, AI, patching, reflection, failures.
- `just bench` times the boundary. Benchmarks stay small: a few seconds, so that they are safe to run on a laptop.
- Reference docs are rustdoc (0012), with the text taken from the game's XML documentation.

## Consequences

Compiling is not running: a binding can still fail at run time (non-public members are bound through `UnsafeAccessor`, which .NET resolves on first use). Client-side behaviour is still untested.

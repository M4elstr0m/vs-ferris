# 0052. The benchmark has a C# twin

- Status: accepted
- Date: 2026-12-23

## Context

`just bench` timed calls from Rust only, which says what they cost and not how much slower they are than the same mod in C#.

## Decision

- `examples/bench` is a Rust mod and, in `csharp/`, a C# mod against the official API. Each operation exists in both under one name.
- The C# mod drives: for each operation it times itself, then asks the Rust mod over the event bus, in one server process. It calls both mods' overrides itself, as the game does.
- Each timing is the best of 15 passes, after a discarded round. `scripts/bench.py` builds both, runs the server and writes `target/bench.md`.
- The Rust loops are never inlined into one another, as C# lambdas are separate methods.

## Consequences

The numbers compare one call in a tight loop on one machine, not a whole mod. Rows under 2 ns in C# mean little as ratios: the runtime inlines them away.

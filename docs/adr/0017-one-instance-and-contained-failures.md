# 0017. One instance per mod behind one lock, failures contained at the boundary

- Status: accepted
- Date: 2026-12-22
- Supersedes: 0009

## Context

With subclassing, the game calls into Rust from several threads and expects an answer at once, so queuing re-entrant events (ADR 0009) is impossible.

## Decision

- A mod is one translated module. Client and server in single player share it, and so its statics.
- One re-entrant lock serialises all calls into Rust. Nested calls (game to Rust to game to Rust) run immediately.
- A Rust panic traps. The host restores the guest's stack pointer and call depth, logs the panic, and answers: the base implementation for an override, a default for a closure, an error result for a chat command.
- A C# exception during a call from Rust is caught there and logged; Rust receives a default value, so no Rust frame is unwound.
- Recursion stays capped at 2048 frames.

## Consequences

- Mod code needs no `Send` or `Sync` and has no data races.
- Worldgen and physics threads that call into Rust wait for each other: heavy work there costs tick time.
- Calling back into a method that holds a `RefCell` borrow panics, and is contained.
- After a panic, state can be half updated, as after an exception in C#.

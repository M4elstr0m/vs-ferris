# 0009. One instance per side, queued re-entrancy, contained panics

- Status: superseded by 0017
- Date: 2026-12-22

## Context

Single player runs client and server in one process on different threads. Game events can fire synchronously while a handler is running. A Rust panic with `panic=abort` runs no destructors.

## Decision

- Each side creates its own translated module, so the two sides share no Rust memory. The host locks per side, so guest code is never concurrent.
- The mod value is guarded by a busy flag. An event raised while it is busy is queued and runs right after the current handler. Events that need an answer get the default answer in that case. After 10,000 queued events the queue is dropped, to stop feedback loops.
- On any exception from guest code, the host restores the module's globals (including the Rust stack pointer), releases the busy flags taken since the call began, and logs the error. The game keeps running.
- Recursion is capped at 2048 frames, because a .NET stack overflow cannot be caught and would kill the game.

## Consequences

- Nothing is `Send` or threaded in mod code.
- Spawning an entity and then expecting its spawn handler to have run already does not work.
- After a panic, state may be half updated, as after a caught exception in C#.
- Worldgen runs on other threads in the game; exposing it needs its own decision.

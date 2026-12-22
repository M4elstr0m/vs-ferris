# 0020. Heavy work runs in module instances of its own

- Status: accepted
- Date: 2026-12-22
- Amends: 0017

## Context

One instance behind one lock (0017) keeps mods free of data races, but a long computation stalls every other call. WebAssembly here has no threads.

## Decision

- `background(api, input, work, done)` runs `work: fn(I) -> O` in a further instance of the translated module, with its own memory, on the .NET thread pool. At most half the machine's cores are used.
- Input and result cross as JSON bytes. `done` runs on the game's main thread.
- Such an instance may log and draw random numbers. Every other host call throws, so it cannot reach the game.

## Consequences

- Parallel work without locks or `Send`: a job shares nothing.
- A job sees none of the mod's state, only its input.
- Serialising costs time: a job is worth it for work measured in milliseconds.

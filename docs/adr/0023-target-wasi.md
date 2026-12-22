# 0023. Mods compile for `wasm32-wasip1`, and the host is their operating system

- Status: accepted
- Date: 2026-12-22
- Changes: 0002, 0021

## Context

Under `wasm32-unknown-unknown` the standard library has no files, clock or console: `std::fs` failed, `Instant::now` panicked, `println!` did nothing. A C# mod has all of .NET.

## Decision

The build target is `wasm32-wasip1`, and the host implements WASI preview 1 in C# (`host/Wasi.cs`).

- Files are the machine's own, with the game process's rights: the preopened directory is `/`, and the working directory is the game's.
- `println!` and `eprintln!` go to the game's log. `process::exit` fails the current call and leaves the game running.
- `_initialize` runs once per module instance.
- `getrandom` has its own WASI backend, so the custom one of 0021 is gone.

## Consequences

- Mod authors need `rustup target add wasm32-wasip1`.
- Threads and sockets are not part of WASI preview 1: `std::thread::spawn` and `std::net` do not work. `background` replaces the first; .NET's networking types are reached by reflection.
- A mod can touch any file the game can, exactly as a C# mod can.

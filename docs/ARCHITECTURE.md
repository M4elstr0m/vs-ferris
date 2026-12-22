# Architecture

## Building the API

```
game DLLs + XML docs ──crates/vsferris/bindgen (.NET, run by build.rs)──▶ OUT_DIR/
    bindings.rs   the Rust API
    imports.txt, exports.txt, check.rs   everything that can be bound, for `just bindings`
    coverage.md   what is bound and what is not, with reasons
```

`build.rs` finds the game (`locate.rs`, shared with the tool) and reruns the generator when the game or the generator changes.

## Building a mod

```
mod/src/*.rs ──cargo (wasm32-wasip1)──▶ mod.wasm
mod.wasm ──vsferris-translate──▶ GuestModule.g.cs
mod.wasm imports and exports ──vsferris-cli/src/glue──▶ Glue.g.cs
GuestModule.g.cs + Glue.g.cs + host/*.cs ──dotnet build──▶ {modid}.dll
{modid}.dll + modinfo.json + modicon.png + assets/ ──zip──▶ dist/{modid}_{version}.zip
```

The intermediate C# project is left in `target/vsferris/{modid}/` for debugging.

## The boundary

The names of imports and exports are descriptions (ADR 0014):

- Import `cs.{kind}|{C# type}|{member}|{parameters}|{result}|{flags}`: a call into the game. `glue/imports.rs` writes the method.
- Import `rt.{name}`: a function of the hand-written runtime in `host/`.
- `rt.invoke`: a generic method, a member of a generic type or one naming a non-public type (ADR 0022). Rust passes the type, member, signature and type arguments as static strings; `host/Invoke.cs` finds the member once per call site and caches it.
- Module `wasi_snapshot_preview1`: what Rust's standard library asks of an operating system, answered by `host/Wasi.cs` (ADR 0023).
- Export `n|..`: a Rust type that is a C# class. `o|..`: one of its overrides. `i|..`: an interface it implements. `glue/classes.rs` writes the class.

An array argument's length carries a bit saying that Rust lent it as writable, so that the host copies it back. Bindings from other mods' DLLs travel as a list in a custom section of the module, which the tool turns into C# references.

Type codes and value layouts are defined twice and must agree: `bindgen/Lowering.cs` with `rt/slot.rs` on the Rust side, `glue/spec.rs`, `glue/types.rs` and `host/Marshal.cs` on the C# side.

Values cross as WebAssembly values or as 8-byte slots: a vector takes five, a nullable two. Strings are a pointer and a length. Objects are handles into a table in `host/Runtime.cs`.

## Run time

```
game ──▶ Rs_MyType (generated subclass) ──lock, Vsf.Begin──▶ GuestModule (translated Rust)
                                                                  │
game ◀── Glue.g.cs method or host/*.cs  ◀────── import ───────────┘
```

- One `GuestModule` per mod DLL, behind the re-entrant lock `Vsf.Gate`; background jobs run in further instances that may only log, draw random numbers and use the standard library (ADR 0020).
- Rust state of a class lives in a table in `rt/callbacks.rs`; the C# object holds its index. Closures are held the same way, released when .NET collects the delegate.
- Failures stop at the boundary (ADR 0017).

## Guest side (`crates/vsferris`)

| Path | What |
|---|---|
| `bindgen/` | The generator |
| `src/rt/` | Handles, slots, closures, instances, logging |
| `src/collections.rs`, `math.rs`, `reflect.rs`, `patch.rs`, `network.rs`, `storage.rs`, `task.rs`, `errors.rs`, `conveniences.rs`, `microblock.rs`, `rt/dynamic.rs`, `rt/native.rs` | Hand-written parts of the API |
| `src/prelude.rs` | What `use vsferris::prelude::*` brings |

## Cost

Measured with `just bench` on the development laptop, after the runtime has optimised hot code:

| Call | About |
|---|---|
| Rust arithmetic and memory access, one loop turn | 1 ns |
| Reading a game property | under 5 ns |
| An object returned and dropped | 10 ns |
| Block id at a position | 40 ns |
| The game calling a Rust override | 30 ns |
| A list element read | 30 ns |
| A method of a generic type | 80 ns |
| A string returned (`ItemStack.GetName`, including the game's lookup) | 150 ns |

In the first seconds of a server, before .NET has recompiled hot code, the same calls cost up to ten times more.

## Debugging

- C# stack traces name Rust functions.
- Panic messages are written to the game log before the trap.
- A C# build error after changing the host or glue shows the path of the generated project.

## Tests inside the game

`#[vsferris::test]` compiles to an export named `t|limit|path` only under `--cfg vsferris_test`. The export advances the test by one step: the guest keeps the test's future and polls it (`testing::step`), and every wait is pending for one tick. The glue turns those exports into a `ModSystem` whose tick listener calls them until they are done (`host/Testing.cs`); mods loaded together take turns. `vsferris test` (`src/run.rs`) reads the results from the server's output, and stops a server that a test does not give back.

Test players are clients inside the server process (`host/Players.cs`): each opens a TCP connection to `127.0.0.1` with the game's own network and packet classes. Actions are followed by a mark on a channel of its own; the server handles a player's packets in order, so the mark's arrival means the action is done. `Players.cs` and `Testing.cs` are only compiled into mods that have tests.

## Builds

A mod that is its own workspace compiles into the user's cache, shared with the user's other mods (ADR 0025). The C# project and the zip stay in the mod.

# Architecture

## Building the API

```
game DLLs + XML docs ──crates/vsferris/bindgen (.NET, run by build.rs)──▶ OUT_DIR/
    bindings.rs   the Rust API (its code is in bindings/*.rs, ADR 0059)
    imports.txt, exports.txt, check.rs   everything that can be bound, for `just bindings`
    coverage.md   what is bound and what is not, with reasons
    members.txt   each import and export with its Rust name, and what is obsolete (ADR 0045)
    names.txt     bindgen/names.txt with what this game adds (ADR 0044)
```

`build.rs` finds the game (`locate.rs`, shared with the tool) and reruns the generator when the game or the generator changes. `Docs.cs` writes each item's documentation from the game's XML, its declaration (`CSharpSyntax.cs`) and the examples in `bindgen/examples`.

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
- `rt.invoke|{type}|{member}|{signature}|{operation}`: a generic method, a member of a generic type or one naming a non-public type (ADR 0022). Rust passes the type, member, signature and type arguments as static strings; `host/Invoke.cs` finds the member once per call site and caches it. What follows `invoke` in the name is only for the update report (ADR 0045).
- Module `wasi_snapshot_preview1`: what Rust's standard library asks of an operating system, answered by `host/Wasi.cs` (ADR 0023).
- Export `n|..`: a Rust type that is a C# class. `o|..`: one of its overrides. `i|..`: an interface it implements. `g|..`: the name to register it under. `s|..`: what `#[derive(Saved)]` wrote. `glue/classes.rs` writes the class.
- Export `x|name` and import `ev.{name}`: what the mod offers other mods, a function they call and an event it fires. Their signatures travel in a `vsferris.exports` section of the module, from which `glue/exports.rs` writes the public `{Modid}Api` class (ADR 0050). The mod's own classes are public in `VsFerris.{modid}.Classes`.
- Export `e|when|class|name|..`: something to call once, at the start (`#[on]`, `#[command]`, `#[on_message]`, a message's channel, a screen). `r|milliseconds|class|name`: something to call repeatedly (`#[every]`). No class means a free function.

An array argument's length carries a bit saying that Rust lent it as writable, so that the host copies it back. Bindings from other mods' DLLs travel as a list in a custom section of the module, which the tool turns into C# references.

Type codes and value layouts are defined twice and must agree: `bindgen/Lowering.cs` with `rt/slot.rs` on the Rust side, `glue/spec.rs`, `glue/types.rs` and `host/Marshal.cs` on the C# side.

Values cross as WebAssembly values or as 8-byte slots: a vector takes five, a nullable two. Strings are a pointer and a length. Objects are handles into a table in `host/Runtime.cs`.

## What no mod writes by hand

The glue adds one `ModSystem`, `VsfAuto`, ahead of the mod's own, so that what a mod registers by hand replaces what it did. Entity behaviors are the exception: the game keeps the first name a behavior class gets, so `VsfAuto` registers those later, in `AssetsFinalize`. It registers every class with the game under its name, registers message channels, runs the `e|` exports on their side and starts the `r|` timers. A block entity starts its own timers when it is initialised. Saved fields are written and read by wrapping the game's `ToTreeAttributes` and `FromTreeAttributes`, `Initialize` and `ToBytes`, or the save game's events, around whatever the mod overrides (ADR 0034, 0035).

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
| `src/collections.rs`, `math.rs`, `reflect.rs`, `patch.rs`, `network.rs`, `messages.rs`, `commands.rs`, `saved.rs`, `screens.rs`, `ui.rs`, `storage.rs`, `task.rs`, `errors.rs`, `conveniences.rs`, `microblock.rs`, `rt/dynamic.rs`, `rt/native.rs` | Hand-written parts of the API |
| `src/prelude.rs` | What `use vsferris::prelude::*` brings |

## Cost

`just bench` times the same operations in a C# mod and a Rust mod on one server (ADR 0052). On one Linux machine, after the runtime has optimised hot code, one call costs about:

| Operation | C# | Rust |
|---|--:|--:|
| One turn of an arithmetic loop | 1 ns | 1 ns |
| `sin` and `cos` | 10 ns | 10 ns |
| Reading a game property | 4 ns | 4 ns |
| Block id at a position | 27 ns | 33 ns |
| An object returned and dropped | 3 ns | 6 ns |
| A position returned | 6 ns | 14 ns |
| 8 characters read from the game | 40 ns | 60 ns |
| 8 characters passed to the game | 5 ns | 15 ns |
| `format!` of a short string | 20 ns | 75 ns |
| `HashMap` insert and look up | 5 ns | 17 ns |
| The same with `FastMap` (ADR 0054) | 5 ns | 8 ns |
| The game calling an override | 2 ns | 25 ns |
| One element of a game list | 2 ns | 27 ns |
| Ten entities found and looped over | 180 ns | 370 ns |
| A generic method, such as `behavior_as` | 12 ns | 50 ns |
| A method of a generic type | 2 ns | 80 ns |

Text and arrays cost more the longer they are, since they are copied, and C# often passes a reference. A very large function runs several times slower than the same code split up: .NET optimises a huge method less, and a Rust function with much inlined into it translates to one. In the first seconds of a server, before .NET has recompiled hot code, the same calls cost up to ten times more. What was done to get here is in ADR 0053.

A saved number, `bool` or `String` costs about 10 ns; a saved field of another type travels as JSON, 230 ns for ten short strings.

## Debugging

- C# stack traces name Rust functions.
- Panic messages are written to the game log before the trap.
- A C# build error after changing the host or glue shows the path of the generated project.

## Tests inside the game

`#[vsferris::test]` compiles to an export named `t|limit|path` only under `--cfg vsferris_test`. The export advances the test by one step: the guest keeps the test's future and polls it (`testing::step`), and every wait is pending for one tick. The glue turns those exports into a `ModSystem` whose tick listener calls them until they are done (`host/Testing.cs`); mods loaded together take turns. `vsferris test` (`src/run.rs`) reads the results from the server's output, and stops a server that a test does not give back.

Test players are clients inside the server process (`host/Players.cs`): each opens a TCP connection to `127.0.0.1` with the game's own network and packet classes. Actions are followed by a mark on a channel of its own; the server handles a player's packets in order, so the mark's arrival means the action is done. `Players.cs` and `Testing.cs` are only compiled into mods that have tests.

## Builds

`vsferris check` stops after the glue: cargo, the translator and the glue generator, plus a reading of the asset files with the looseness the game's JSON reader has (`assets.rs`). Project templates are plain files in `crates/vsferris-cli/templates`.

A mod that is its own workspace compiles into the user's cache, shared with the user's other mods (ADR 0025). The C# project and the zip stay in the mod.

# Architecture

## Build

```
mod/src/*.rs ──cargo (wasm32-unknown-unknown)──▶ mod.wasm
mod.wasm ──vsferris-translate──▶ GuestModule.g.cs
GuestModule.g.cs + host/*.cs + Protocol.g.cs ──dotnet build──▶ {modid}.dll
{modid}.dll + modinfo.json + modicon.png + assets/ ──zip──▶ dist/{modid}_{version}.zip
```

The intermediate C# project is left in `target/vsferris/{modid}/` for debugging.

## Run time

```
game ──▶ ModEntry (ModSystem) ──▶ ModHost ──▶ GuestModule (the translated Rust)
                                    ▲                │
                                    └── vsferris.call(op, bytes)
```

- `ModHost`: one per side. Loads the guest, contains panics, routes events.
- `GuestModule`: the translated Rust. Its memory is a byte array, its imports are methods in `host/Guest.cs`.
- Events: the host calls `vsferris_dispatch(handler id)` after writing the payload into a buffer obtained from `vsferris_input`.
- Behaviors: the game needs one class per behavior name, so `host/Behaviors.cs` instantiates generic classes over distinct marker types.

## Guest side (`crates/vsferris`)

- `runtime.rs`: handler table, busy flags, the re-entrancy queue, exported entry points.
- `host.rs`: the two imports. Natively they do nothing, so mods can be unit tested.
- One module per topic: `system`, `events`, `command`, `behavior`, `network`, `entity`, `player`, `world`, `data`, `math`.

## Debugging

- C# stack traces name Rust functions, for example `f12_vsferris_runtime_dispatch`.
- Panic messages are written to the game log before the trap.
- A C# build error after changing the host shows the path of the generated project.

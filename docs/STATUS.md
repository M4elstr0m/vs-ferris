# Status

Last updated: 2026-12-22. Game 1.22.7, Linux only.

## Coverage

Every public and protected member the generator counts is bound (40,352 of 40,352), generic methods and types included. Every virtual method can be overridden, and every class with a public or protected constructor can be derived from (the 20 others cannot be derived from C# either). Not counted: compiler-generated members, explicit interface implementations and members the game marks unusable. The generator writes its report to `coverage.md` in its output folder (`target/*/*/build/vsferris/*/out/`).

Mods compile for `wasm32-wasip1`, so `std::fs`, `std::time`, `println!` and the environment work. A mod can also bind other mods' DLLs, run work on other cores, catch game failures, patch with Harmony (prefix, postfix, finalizer, transpiler) and use `rand`.

`vsferris new` and `vsferris init` write a hello world with translated strings.

## Verified

- Translator: native-versus-translated comparisons match.
- Every binding and every overridable member compiles to C# against the game (`just bindings`).
- On a real dedicated server (`just smoke`), from Rust: storage, config, JSON assets, collections, reflection and generic calls, chat commands with arguments, ticks and callbacks, events, block read and write, spawning, health, damage and attributes, subclasses of block, collectible and entity behaviors, a block entity that saves and loads, an interface the game calls into, an AI task that pathfinds, an entity class, a world map layer, world generation on the game's thread, background jobs and their isolation, `try_call`, `rand`, the standard library (files, directories, clock, sleep, environment, printing), generic methods and types with closures and arrays written back, a generic virtual method, native memory, all four kinds of Harmony patch (constructors included), recovery from a panic. The project `vsferris init` writes builds, loads and answers its command.
- Against a C# mod built for the test (`crates/vsferris-cli/tests/otherlib`): deriving from its class, its events, arrays and spans it fills, a constructor taking a callback, a generic base class.

## Not verified (needs a person in the game)

- **A client at all**: single player start-up, joining, GUI dialogs, HUD, hotkeys, renderers, particles, shaders.
- Sting itself: the variant swap, the blue light, the tooltip.
- Anything with a connected player: messages, held items, player events.
- Network message delivery.
- `microblock::generate_cuboid_mesh`, which needs a client.
- Bindings not exercised by the tests compile but have not run. Non-public members bind through `UnsafeAccessor`, which .NET resolves on first use.
- Windows and macOS.

First thing to do: `just install examples/sting`, create a creative world, run `/giveitem sting:sting-dull`, hold it, and spawn a drifter nearby. Then `just install examples/tour` and press `K`.

## Known limits

- One lock per mod: calls from several game threads are serialised.
- What C# writes into an array passed to a Rust override is not copied back.
- `std::thread::spawn` and `std::net` do not work: WASI preview 1 has neither. `background` and reflection replace them.
- A call to a generic method or type costs about 80 ns, and a type argument the game rejects is only reported when the call runs.
- A handle held by Rust keeps its C# object alive; a C# object held by the state of its own Rust class is never collected.
- Some overload names are long.
- The first build of the API takes about a minute; `engine` adds more and is off by default.
- A mod built with `vsferris new` or `init` points at this checkout by path.
- Licensed MPL 2.0 (ADR 0024). Nothing is published to crates.io.

## Next

1. Play-test on a client; fix what it shows.
2. Friendlier helpers over the generated API where LOTR work proves it verbose (GUI composing, entity spawning, sounds).
3. Better names for the longest overloads.
4. Worldgen from Rust, tried for real.

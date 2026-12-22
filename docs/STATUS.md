# Status

Last updated: 2026-12-22. Game 1.22.7, Linux only.

## Coverage

99.1% of the public and protected members of the game's assemblies are bound (39,436 of 39,794), on 3,468 classes, structs and interfaces and 299 enums. The generator writes the full list of exceptions to `coverage.md` in its output folder (`target/*/build/vsferris-*/out/`).

Not bound: native pointers (146), `Span` parameters (115, most with an array twin), open generic methods (82, callable with `call_generic`), generic types (40), a handful of others.

## Verified

- Translator: native-versus-translated comparisons match.
- Every binding and every overridable member compiles to C# against the game (`just bindings`).
- On a real dedicated server (`just smoke`), from Rust: storage, config, JSON assets, collections, reflection and generic calls, chat commands with arguments, ticks and callbacks, events, block read and write, spawning, health, damage and attributes, subclasses of block, collectible and entity behaviors, a block entity that saves and loads, an interface the game calls into, an AI task that pathfinds, Harmony patching, recovery from a panic.

## Not verified (needs a person in the game)

- **A client at all**: single player start-up, joining, GUI dialogs, HUD, hotkeys, renderers, particles, shaders.
- Sting itself: the variant swap, the blue light, the tooltip.
- Anything with a connected player: messages, held items, player events.
- Network message delivery.
- Bindings not exercised by the tests compile but have not run. Non-public members bind through `UnsafeAccessor`, which .NET resolves on first use.
- Windows and macOS.

First thing to do: `just install examples/sting`, create a creative world, run `/giveitem sting:sting-dull`, hold it, and spawn a drifter nearby. Then `just install examples/tour` and press `K`.

## Known limits

- One lock per mod: calls from several game threads are serialised.
- When C# fills an array passed by Rust, Rust does not see the change.
- A handle held by Rust keeps its C# object alive; a C# object held by the state of its own Rust class is never collected.
- Some overload names are long.
- The first build of the API takes about a minute; `engine` adds more and is off by default.
- A mod built with `vsferris new` points at this checkout by path.
- No licence chosen (ADR 0004).

## Next

1. Play-test on a client; fix what it shows.
2. Friendlier helpers over the generated API where LOTR work proves it verbose (GUI composing, entity spawning, sounds).
3. Better names for the longest overloads.
4. Worldgen from Rust, tried for real.

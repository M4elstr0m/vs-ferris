# Status

Last updated: 2026-12-31. Game 1.23.0-rc.1 (ADR 0066), Linux only.

## 1.23

`main` follows 1.23 and still builds against 1.22.7 (ADRs 0066, 0067). The latest release is v0.2.0, the first for both.

- Verified on both 1.23.0-rc.1 and 1.22.7: `just check` and `just smoke`.
- Not run on 1.23: a client (none is installed, so screens, hotkeys, sounds and rendering are untried) and the benchmarks.
- No test calls or overrides the new `SerializedData` packet handlers inside the game; they are only compiled. The `byte[]` ones, which the game now marks obsolete, are not tested there either.
- The rc.1 dedicated server package lacks the client's libraries, so the API was generated with those of a 1.22.7 install linked into its `Lib/`, chosen with `VINTAGE_STORY`.
- The website was rebuilt for 0.2.0, with the reference generated from 1.23.0-rc.1.

## Coverage

On 1.23.0-rc.1, 44,413 of 44,423 public and protected members the generator counts are bound (on 1.22.7, all 40,352), generic methods and types included. Every virtual method can be overridden, and every class with a public or protected constructor can be derived from (the 20 others cannot be derived from C# either). Not counted: compiler-generated members, explicit interface implementations and members the game marks unusable. The generator writes its report to `coverage.md` in its output folder (`target/*/*/build/vsferris/*/out/`).

Mods compile for `wasm32-wasip1`, so `std::fs`, `std::time`, `println!` and the environment work. A mod can also bind other mods' DLLs, run work on other cores, catch game failures, patch with Harmony (prefix, postfix, finalizer, transpiler) and use `rand`.

`vsferris new` and `vsferris init` write one of five projects (hello, item, block, creature, screen), each with a test that passes (ADR 0037).

The game's libraries (OpenGL, OpenAL, GLFW, SQLite, protobuf, Harmony) bind through `libs/`: 136,487 of 136,498 with all of them, the rest returning a reference or a `Span`.

A mod can be a library: `#[vsferris::export]` gives the built DLL a public C# method and `#[vsferris::event]` a C# event, which C# mods reference and Rust mods bind through `libs/` (ADR 0050).

## Reference documentation

Every generated item shows its C# declaration and, for the API assembly, links the official page. 38 generated items and the hand-written modules have compiled examples (`cargo test --doc -p vsferris`). Add an example as a file in `bindgen/examples`, named after the C# member.

## The shape of a mod

- Names are Rust's, chosen by the generator, with the game's as search aliases (ADR 0033).
- Names are recorded in `bindgen/names.txt`, so a game update cannot move one (ADR 0044). After updating the game: `just names`, read the diff, then `just check`.
- Nothing is registered by hand: classes, events, commands, timers (ADR 0034), messages and saved state (ADR 0035), screens (ADR 0036). `crates/vsferris-cli/tests/features` tests these inside the game.

## Around the API

- `vsferris test` runs `#[vsferris::test]` functions on a headless server; `check`, `serve`, `play` and `doctor` serve daily work (ADR 0027, 0037).
- Tests are end to end (ADR 0030): they can wait, have a time limit, and bring in players who join over the network, chat, use items and blocks, hit creatures and send the mod's messages. `test NAME`, `--isolated`, `--standard-world`.
- `vsferris api` and `vsferris guide` search the reference from a terminal; new mods get a `CLAUDE.md` that says so (ADR 0041). For a person they open a viewer and other commands show colour; piped output is plain (ADR 0062; tried in a pseudo terminal on Linux only).
- Shortcuts for items, players, spawning, sounds, settings and simple screens (ADR 0028).
- Examples with assets and tests, themed on Rust: `conch`, `borrowck`, `ferris`, `bugtracker`, `pincer` (ADR 0029, 0031).
- A `&self` method of a `#[class]` block that the class does not have is an error, naming the nearest one if it looks misspelled. Overrides name only the parameters they use (ADR 0047).
- `check` catches unknown own-domain text keys (at compile time) and class names in asset types that match nothing.
- A command's description and a screen's key name are text keys (ADR 0049).
- `vsferris check` and builds say what a game update removed, changed or deprecated, from the `vsferris.lock` a release build keeps (ADR 0045). Tried with `otherlib` as the updated game (`tests/update.rs`), not across two real game versions.
- Mods share one compiled API (ADR 0025): the first mod's first build takes about a minute, the next a few seconds.
- MPL 2.0, and the four crates package for crates.io. Nothing is published there (ADR 0024).

## Website

`site/` builds a book (what, why, how, six tutorials, the guide) and the reference for the game's API and ours (ADR 0046): `just site`, `just site-publish`. It goes live when the repository is public and Pages is enabled. Five tutorials were built from their pages alone and passed their tests (2026-12-23).

About half of the main API's items have a description, because the game documents no more; the game's content mods and libraries have almost none.

## Verified

- Translator: native-versus-translated comparisons match.
- Every binding and every overridable member compiles to C# against the game (`just bindings`).
- The example mods' end to end tests (`just examples-test`): a player blows an item, places and reads a block, sends and receives on a channel, kills a creature; a creature's AI walks; a blade in hand changes.
- A failing assertion, a time limit, a test that loops forever, choosing tests by name and `--isolated` (tried by hand with temporary tests).
- Every project template, `vsferris check` on a good and a broken mod, `serve` restarting after a change, `play --dry-run`.
- Watch mode restarts a running server after a change; a failing test, a failing game call and a passing one are told apart.
- On a real dedicated server (`just smoke`), from Rust: storage, config, JSON assets, collections, reflection and generic calls, chat commands with arguments, ticks and callbacks, events, block read and write, spawning, health, damage and attributes, subclasses of block, collectible and entity behaviors, a block entity that saves and loads, an interface the game calls into, an AI task that pathfinds, an entity class, a world map layer, world generation on the game's thread, background jobs and their isolation, `try_call`, `rand`, the standard library (files, directories, clock, sleep, environment, printing), generic methods and types with closures and arrays written back, a generic virtual method, native memory, all four kinds of Harmony patch (constructors included), recovery from a panic. The project `vsferris init` writes builds, loads and answers its command.
- A C# mod (`tests/caller`) and a Rust one (`tests/bridge`) call what the library mod `tests/rockpool` exports, and the C# one subscribes to its events, inside the server (`just smoke`).
- Against a C# mod built for the test (`crates/vsferris-cli/tests/otherlib`): deriving from its class, its events, arrays and spans it fills, a constructor taking a callback, a generic base class, a generic method taking a pointer.
- A fresh `cargo install --git` from GitHub, then `init`, `test`, `api` and `guide` (2026-12-23). A mod it creates is pinned to the tool's commit and warns when the two differ (ADR 0043).
- In a real client on Linux (`just client-check`, 12 of 12, 2026-12-23): a renderer receives frames, a HUD element and screens with and without a key open, redraw and close, a sound is played, messages go to the server and back, and the server writes to chat, gives an item and reads the held one. A person watching confirmed the panels, the sound and the keys.
- In VSCodium's rust-analyzer 0.3.3025, driven over its protocol on a fresh mod (2026-12-23): ready in 7 s once built, about 2 GB of memory (about 6 GB at most while it builds the API), completion and hover, errors on save inside tests too. No window was opened, so how it looks on screen was not checked.
- The same server on the split API (ADR 0059): going to a definition lands in a file under 1 MB, which highlights in about a second, with hover and further jumps. Every example of the documentation compiles (`just bindings`).
- In the same server: hovering a name inside `class(..)` or `implements(..)` lists its methods, a letter typed there completes the names, and a mod using the attributes shows no false errors (ADR 0063).
- In the same server: typing `fn` in a `class(..)` or `implements(..)` block offers the base's methods, and all 399 offered for six bases compiled as written (ADR 0064). Hovering such a method's name shows the game's description.
- A mod that depends on `vsferris` but uses nothing of it builds, and says it does nothing (ADR 0065; tried once with `vsferris test` on 1.22.7). Up to 0.1.4 it fails to build.

## Not verified

- `microblock::generate_cuboid_mesh`, which needs a chiselled block built by hand.
- Bindings not exercised by the tests compile but have not run. Non-public members bind through `UnsafeAccessor`, which .NET resolves on first use.
- Windows and macOS: the tool type-checks for both (`just cross`) and has never run on either.
- Game 1.22.8: nothing has been built or tested against it.
- Game 1.23: see the top of this file.

What a person checks at the game, step by step: [client-test.md](client-test.md).

## Known limits

- One lock per mod: calls from several game threads are serialised.
- What C# writes into an array passed to a Rust override is not copied back.
- A renamed `Saved` field starts from its default.
- `std::thread::spawn` and `std::net` do not work: WASI preview 1 has neither. `background` and reflection replace them.
- A call to a generic method costs about 50 ns (4 times C#). A member of a generic class goes through reflection with its values boxed: about 80 ns, 40 times C#. A type argument the game rejects is only reported when the call runs.
- A very large function, inlining included, runs up to 5 times slower than the same code split up.
- Entering an override or listener costs 20 to 30 ns where C# pays next to nothing. Text and arrays are copied (`just bench`, ADRs 0052 and 0053).
- A game list being looped over is read eight elements at a time, so a change made to it during the loop may not be seen.
- A handle held by Rust keeps its C# object alive; a C# object held by the state of its own Rust class is never collected.
- Some overload names are long.
- The first build of the API takes about a minute; `engine` adds more and is off by default.
- A mod made by a tool installed from this checkout depends on it by path; by `cargo install --git`, on the repository at the commit the tool was built from.
- A daily update check and `vsferris upgrade` follow GitHub releases tagged `vX.Y.Z` (ADR 0038). v0.1.0 to v0.2.0 were released from 2026-12-23 to 2026-12-31 with `just release` (docs/release.md, ADR 0048); a fresh `cargo install --git --tag`, `new` and `test` were tried from the first two, and `upgrade` from 0.1.1 to 0.1.2, from 0.1.2 to 0.1.3 and from 0.1.2 to 0.1.4, each followed by moving a mod to the new API, on Linux only. A copy of an outside mod pinned to an older commit passed `vsferris check` with the v0.2.0 Linux package on 1.22.7 and 1.23.0-rc.1. Rehearsed on 2026-12-23 with two throwaway releases, since deleted: install from a tag, the notice, `upgrade` into a `--root` install and the pin warning all worked, on Linux only.
- Test players send no movement or mining progress, run no client code, and depend on the game's protocol.
- Licensed MPL 2.0 (ADR 0024). Nothing is published to crates.io.

## Next

1. Run [client-test.md](client-test.md) and fix what it shows.
2. Publish to crates.io, when the author wants to.
3. Run it on Windows and macOS.
4. Worldgen from Rust, tried for real.

# 0013. Generate the whole API from the game's assemblies

- Status: accepted, superseded in part by 0033 for names
- Date: 2026-12-22
- Supersedes: 0007, 0010

## Context

The author wants mods of any complexity written only in Rust: "100% coverage". The hand-written API (ADR 0007) reached a few percent of the game after real effort, and every new function touched three places (ADR 0010). The game has about 40,000 public and protected members and changes with each release.

## Options considered

- **Keep writing by hand.** Good ergonomics where it exists, but coverage would follow requests forever.
- **Reflection only.** Complete on day one, but stringly typed, slow and unsafe to write.
- **Generate typed bindings from the installed game.** Complete, typed, documented from the game's own XML files, and updated by rebuilding.

## Decision

- `crates/vsferris/bindgen`, a .NET program, reads the game's assemblies and writes the Rust API. `build.rs` runs it into `OUT_DIR`, so nothing generated is committed and no game code is redistributed.
- It covers `VintagestoryAPI`, `VintagestoryLib`, `VSEssentials`, `VSSurvivalMod`, `VSCreativeMod`, `cairo-sharp` and the parts of Newtonsoft, OpenTK, SkiaSharp and .NET that the game's signatures use. Cargo features `essentials`, `survival` and `creative` (default) and `engine` choose what is compiled.
- Names and structure are the game's own, in Rust casing: C# namespaces are modules, `IWorldAccessor.GetEntitiesAround` is `get_entities_around`.
- What cannot be expressed is listed with its reason in the generated `coverage.md`, and stays reachable through reflection where C# reflection can reach it.

## Consequences

- At the time of writing, 99.1% of members are bound. The rest are native pointers, `Span` parameters (most have an array twin), and open generics (callable through `call_generic`).
- Building a mod needs the game installed, including to run `cargo test`.
- A game update can rename things; mods find out at compile time.
- Overloads need distinct names (`set_pos`, `set_pos_of_vec3d`), chosen by fixed rules, so some are long.
- The C# shape carries over: the API is faithful rather than designed. Ergonomic helpers are hand-written on top.

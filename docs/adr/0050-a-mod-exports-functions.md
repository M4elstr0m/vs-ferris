# 0050. A mod offers ordinary C# methods and events

- Status: accepted
- Date: 2026-12-23

## Context

A library mod written in Rust could give other mods its classes and nothing else: neither a C# mod nor a Rust one could call it. Its classes were also named `Rs_Name` in C#.

## Decision

- `#[vsferris::export]` marks a free function. The built DLL has `public static class {Modid}Api` with a method for each, in C#'s spelling, with the function's doc comment and nullable annotations. The zip carries the XML documentation.
- `#[vsferris::event]` marks a struct with a `fire()` method: a C# `event` of the same class, with a delegate `{Name}Handler` whose parameters are the fields.
- Exports and events are two attributes: one is a call into the mod and the other a call out of it, and a struct marked `export` would be the natural way to share a data type later.
- The macro writes each signature into a `vsferris.exports` section of the module, as type codes taken from the `Argument` and `Returned` traits, so the Rust compiler rejects what cannot cross. The build writes the C# from that section.
- Numbers, `bool`, text, game objects and enums, positions and vectors, `Option`s of them and `Vec`s of numbers or text cross. A `Result`'s error, a panic and a missing argument reach the caller as `InvalidOperationException`.
- A mod's own classes are in the namespace `VsFerris.{modid}.Classes` under their own names.

Subscribers only listen: cancelling or changing what an event says is not offered. One that throws is logged and the rest still run.

Exports are free functions only: in a single player game a `ModSystem` exists once per side, and a static method could not say which it means.

## Consequences

C# mods reference the DLL like any library. Rust mods bind it through `libs/`, which ignores nullable annotations: a null string arrives empty and a null position fails the call. Generic types, lists of game objects and the mod's own Rust types do not cross. Renaming the mod id, an exported function, an event or one of its fields breaks the mods that call it. A class cannot be named `Vsf`, `IVsfObject`, `GuestModule`, `Delegates` or `Construct`.

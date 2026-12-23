# 0033. The API is named the way Rust names things

- Status: accepted
- Date: 2026-12-23

## Context

ADR 0013 kept the game's names in Rust casing: `ICoreServerAPI`, `EnumAppSide`, `get_name`, `collObj`, `on_did_break_block`. A Rust developer who has not modded the game cannot guess them, and the author asked for clearer, idiomatic names.

## Decision

The generator renames by rules (`bindgen/Naming.cs`), so that a game update keeps working:

- No `I` or `Enum` prefix. The types mods use most have short names: `Api`, `ServerApi`, `ClientApi`, `World`, `ServerPlayer`.
- Where two types would share a name, the one of the API keeps it, then the one of the game's mods; an engine type is prefixed `Engine`, and `ITreeAttribute` and `IChatCommand` keep their `I`.
- No `get_` on a getter unless the short name is taken. Abbreviations are written out. Conversions are `from_x` and `to_x`, operators `sum`, `difference`, `product`, `quotient`.
- The events of a player joining are `player_first_join`, `player_connecting`, `player_loaded` and `player_ready`; those of blocks are `block_breaking`, `block_broken`, `block_placed` and `block_used`; `GameWorldSave` is `world_save`.
- Every renamed item has `#[doc(alias)]` with the game's name, and `#[on]` with an old name says what it is called here.
- What the game always sets is no longer an `Option`: an AI task's or a behavior's entity, a block entity's block.

This replaces the naming rule of ADR 0013; the rest of that decision stands.

## Consequences

The C# documentation no longer matches letter for letter; the guide has a table and the docs search knows both names. Mods written before this do not compile. Nothing changes at run time: the same 54,334 bindings are generated.

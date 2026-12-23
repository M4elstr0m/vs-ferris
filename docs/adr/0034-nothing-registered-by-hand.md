# 0034. Nothing is registered by hand

- Status: accepted
- Date: 2026-12-23

## Context

A hello world needed an empty struct, a `ModSystem`, two subscriptions and a command built from five calls. A class was named three times: the type, `register_item_class("Horn", &class_of::<Horn>())` and the JSON.

## Decision

- A class written in Rust registers itself under its type's name; `#[class(Base, name = "x")]` picks another. A registration by hand still wins.
- `#[on(event)]`, `#[command]` and `#[every]` mark free functions or methods of a `ModSystem` (`every` also of a `BlockEntity`). Each exports an entry point and one generated `ModSystem`, `VsfAuto`, calls it at the right moment.
- A command's parameters are the arguments the player types, chosen by type.
- An override's signature is checked against the game's, so the error shows both. A method whose name is close to a member of the game's is reported as a typo; other methods are the mod's own, and `#[helper]` marks one that is close.
- `T::of(&object)`, `world.block_entity::<T>(at)` and `api.system::<T>()` replace chains through `rust_state`.
- `t!("key", ..)` is a translation, with the mod id read from `modinfo.json` when the mod is built.

This replaces the registration and `on(Self::method)` parts of ADR 0016. `on()` still works.

## Consequences

Two mods with a class of the same name clash, as two C# mods would; `name = ".."` settles it. Methods still take `&self`. Nothing is added to calls between Rust and the game.

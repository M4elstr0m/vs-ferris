# 0035. Messages and saved state are types

- Status: accepted
- Date: 2026-12-23

## Context

A message took a `serde` dependency, two derives, a channel constant, a registration on both sides and a subscription. State took a load, a save and an event, or two tree overrides.

## Decision

- `#[vsferris::message]` makes a struct a message on the channel `modid:TypeName`, registered on both sides. `#[on_message]` handles it: with a `ServerPlayer` on the server, without on the client.
- `#[derive(Saved)]` keeps the `Cell` and `RefCell` fields of a block entity, an entity behavior or a mod system, each under its own name. `bool`, `i32`, `i64`, `f32`, `f64` and `String` are the game's own attributes; other types are JSON.
- The game's methods are wrapped, not replaced: the mod may override them too.

## Consequences

A renamed field starts from its default. A saved number costs 10 ns, as when written by hand; a JSON value from 40 ns, and ten short strings 250 ns, once per save of the chunk, entity or world.

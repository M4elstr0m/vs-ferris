# 0007. The API follows Vintage Story's shape, not an entity component system

- Status: superseded by 0013 and 0016
- Date: 2026-12-22

## Context

The author wants an API that is idiomatic both as Rust and as Vintage Story, without boilerplate, and accepts a Bevy-like design if it comes to that.

## Options considered

- **Bevy-style ECS** (systems with typed parameters, components, resources). Idiomatic in Bevy, but the game is not an ECS: we would have to invent a model, keep it in step with the real world, and every Vintage Story concept and tutorial would need translating.
- **A literal port of the C# API.** Familiar to C# modders, but object graphs, casts and nulls do not map to Rust.
- **The game's concepts expressed as Rust traits and handles.**

## Decision

- A mod is a struct implementing `ModSystem`, with `start`, `start_server_side` and so on. Entry point: `vsferris::mod_system!(MyMod);`.
- Event handlers are methods taking `&mut self` and one typed event: `api.event().player_join(Self::greet)`. State lives in ordinary fields, with no `Rc`, `RefCell` or lifetimes in mod code.
- Inside a handler, `Self::server_api()` plays the role of a stored `sapi`.
- Behaviors are traits with default methods, registered by the names JSON assets use.
- World access is free functions in `world`; game objects are handles with methods.
- Names follow the C# API where Rust naming allows.

## Consequences

C# tutorials translate almost line for line. An ECS layer could later be built on top; the reverse would not be true.

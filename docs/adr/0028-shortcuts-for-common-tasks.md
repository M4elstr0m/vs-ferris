# 0028. A few shortcuts over the generated API

- Status: accepted
- Date: 2026-12-22

## Context

The generated API says what C# says. Some everyday things took a chain of optional values or an overload name such as `play_sound_at_with_location_posx_posy`.

## Decision

Hand-written methods on the game's own types (`conveniences.rs`): `ItemStack::code`, `IWorldAccessor::{item_stack, drop_stack, spawn_creature, sound_at}`, `IPlayer::{held_stack, give}`, `IServerPlayer::tell`; `storage::config_or_default`; and `ui::Panel` for a dialog of text and buttons. Each is short, built only on the generated API, and added when real mod code needed it. ADR 0007 stands: the game's names remain, and the shortcuts sit beside them.

## Consequences

A shortcut has to be checked against names the game may add. `give`, `held_stack`, `tell` and `Panel` need a player or a client and have not run.

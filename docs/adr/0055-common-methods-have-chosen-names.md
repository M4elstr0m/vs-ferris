# 0055. Common methods have chosen names

- Status: accepted
- Date: 2026-12-23

## Context

The rules of [0033](0033-rust-names.md) name an overload after the parameters it adds. For methods mods call often, this gave names such as `start_track_with_sound_location_priority` or `play_sound_at_by_location_at_player_and_dual_call_by_player_randomize_pitch`, and the plain name often belonged to a rarer overload. Names are kept from the first release on ([0044](0044-names-are-recorded.md)), so 0.1.0 was the last point where renaming cost nothing.

## Decision

- The sounds, tracks, ray traces, tick listeners, particles, block entities and chat methods have names chosen by hand, written into `bindgen/names.txt`. One C# signature has one name on every type.
- Sounds are named after where they play: `play_sound_at_xyz`, `_at_block`, `_at_entity`, `_at_player`, then `_pitched` and `_with`. Those taking the game's `SoundAttributes` start with `play_sound_attributes`.
- `play_track` starts a track by its asset name, `start_track` a `MusicTrack`.
- `AssetLocation::parse` reads "domain:path", `new_with_domain_and_path` takes the two apart.
- The rules still name everything else.

## Consequences

- `#[doc(alias)]` keeps the game's names searchable.
- A better name after the release is a breaking change, so it waits for one.

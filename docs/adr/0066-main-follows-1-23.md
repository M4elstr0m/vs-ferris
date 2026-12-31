# 0066. Main follows 1.23 from its release candidates

- Status: accepted
- Date: 2026-12-31

## Context

1.23.0-rc.1 is out and no date is given for the stable version. The mods this project is for must work with the newest game, so waiting would leave them behind.

1.23 reads packets and saved bytes through two new stack-only types: `SerializedData` in new packet handlers, which leave the `byte[]` ones obsolete, and `ref BinarySpanReader` in every `FromBytes`, which replaces the `BinaryReader` ones.

## Decision

- `main` targets the newest 1.23 build and moves with each one until the stable version.
- `SerializedData` crosses as its bytes. The host builds one for a call and reads one for an override.
- `ref BinarySpanReader` crosses as a `BinaryReader` over the same bytes, through the game's own `UnsafeActAsBinarySpanReader` and `ActAsBinaryReader`. The names file spells such a parameter as a `BinaryReader`, so `from_bytes` keeps its name and its signature in Rust.

## Consequences

- A mod's code using `from_bytes` or the `byte[]` packet handlers compiles on both 1.22 and 1.23.
- The API is still generated from the installed game. A mod built against one minor version of the game is not promised to load on another.
- The dedicated server package of a release candidate lacks the client's libraries (OpenTK and the decoders). Generating needs the client install, or those files beside the server's.

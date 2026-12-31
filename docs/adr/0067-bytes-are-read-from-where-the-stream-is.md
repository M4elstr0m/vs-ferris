# 0067. Bytes are read from where the stream is

- Status: accepted
- Date: 2026-12-31

## Context

ADR 0066 hands a `BinaryReader` to the game's `ref BinarySpanReader` methods through `BinarySpanReaderExtensions.UnsafeActAsBinarySpanReader`. Tested against 1.23.0-rc.1, that method reads a `MemoryStream` from its start and leaves its position alone, so a mod that called the game's `from_bytes` and then read its own fields got the wrong bytes.

## Decision

- The host has its own adapter, `Vsf.ReadSpan`: the game reads from the stream's position, and the position then moves by what was read.
- A stream that cannot seek is refused by .NET when its position is asked for.
- `ActAsBinaryReader`, used for overrides, does both already and stays.

## Consequences

- `from_bytes` behaves in Rust as it did with a `BinaryReader` on 1.22.
- If a later build of the game fixes its method, the adapter can go.

# 0011. Test the translator by comparison and the API on a real server

- Status: accepted
- Date: 2026-12-22

## Decision

- **Translator:** `crates/vsferris-translate/tests/differential.rs` runs the same Rust natively and translated, and requires identical results. Extend `tests/guest/src/cases.rs` when a new instruction shows up.
- **API and host:** `just smoke` builds `examples/smoke` and `examples/sting`, starts a dedicated server bound to 127.0.0.1 with a throwaway data folder, and checks what the mods log.
- **Logic:** mods build natively, so pure functions are unit tested with `cargo test`. Host calls return nothing outside the game.
- The author's game data folder is never used by tests.

## Consequences

Anything needing a connected player or a client is **not covered**: player operations, player events, collectible behavior hooks, network delivery, and client start-up. These need a person in the game, or a future fake client.

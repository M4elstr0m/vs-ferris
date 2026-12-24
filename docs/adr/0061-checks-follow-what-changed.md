# 0061. Checks follow what changed

- Status: accepted
- Date: 2026-12-24

## Context

Every merge ran `just check`, about ten minutes of work for the machine, even for a change that nothing in it reads, such as a note or the text of a release.

## Decision

- `just check` before merging a change to what it builds or tests: `crates/`, `examples/`, `Cargo.toml`, `Cargo.lock`, the `justfile`.
- `just smoke` as before, after touching the host, translator or API.
- A change to `docs/guide.md` runs `cargo test --package vsferris-cli`, which compares it with the tool's copy.
- Anything else is pushed once what changed has been tried.
- `just release` still runs `just check` and `just smoke` before publishing.

## Consequences

Most changes to docs and scripts are pushed at once. A file that a test starts to read has to be added to the list.

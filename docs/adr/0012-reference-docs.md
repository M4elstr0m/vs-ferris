# 0012. The API reference is rustdoc

- Status: accepted
- Date: 2026-12-22

## Decision

The reference, the counterpart of the C# API docs, is generated from doc comments with `just docs`. The crate denies missing docs through `just lint`. Conceptual material and a C# to Rust table live in `docs/guide.md`. Generated HTML is not committed.

## Consequences

The reference cannot drift from the code, and editors show it on hover.

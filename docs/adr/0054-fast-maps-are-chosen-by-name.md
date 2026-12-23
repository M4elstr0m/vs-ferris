# 0054. Fast maps are chosen by name

- Status: accepted
- Date: 2026-12-23

## Context

A `HashMap` insert and look up cost 17 ns in a mod against 5 ns for a C# `Dictionary` (ADR 0052). About 10 ns of the difference is Rust's default hash, which is built so that someone choosing the keys cannot make them collide.

## Decision

- `FastMap` and `FastSet`, in the prelude, are `HashMap` and `HashSet` with the hash of the `rustc-hash` crate. A lookup costs about 8 ns.
- The standard types keep their hash. A mod gives up the protection only where it writes `FastMap` or `FastSet`, because a multiplayer server takes keys from its players.

## Consequences

They are made with `default()`, since `new()` exists only for the standard hash. The API depends on one more small crate.

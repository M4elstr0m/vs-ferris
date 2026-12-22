# 0021. Writable arrays, `try_call` and `rand`

- Status: accepted
- Date: 2026-12-22
- Adds to: 0014, 0017

## Decision

- An array argument is `impl ArrayArg<T>`: shared data is copied in; a `&mut` slice or `Vec` is also copied back after the call. A length bit says which. Spans are bound the same way, as the arrays C# converts to them.
- `try_call` runs a closure inside a C# `try`. It reports a trapped panic, or any game call that failed during it.
- The API defines `getrandom`'s custom backend and the tool selects it, so that `rand` works.
- Members of a generic base class are bound on each class that closes it. A constructor taking a delegate takes a closure.

## Consequences

- Arrays a C# caller passes to a Rust override are still copies.
- A `RefCell` borrowed inside `try_call` when it panics stays borrowed.
- Only public members of generic base classes are bound.

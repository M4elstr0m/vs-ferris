# 0022. Every member is bound, through a late route where C# cannot name it

- Status: accepted
- Date: 2026-12-22
- Adds to: 0013, 0016; changes 0021

## Context

What remained unbound could not be written as a fixed call in compiled C#: generic methods and types (the type argument is chosen by the mod), members naming non-public types, pointers, spans, and two stack-only structs.

## Decision

- Generic methods and types are typed in Rust (`T: Value`) and reach C# through one invoker that finds the member by reflection, closes it over the chosen types and caches it. Members naming a non-public type go the same way.
- A pointer is a `NativePtr`. A span is a slice, copied; a writable one is copied back.
- A generic virtual method is overridden by passing its type argument as a `Type`, and its base is called non-virtually through a small emitted method.
- Harmony finalizers and transpilers are offered, as to any C# mod.
- `GenCuboidMesh`, the one member taking stack-only structs, is written by hand on both sides.

## Consequences

- A call through the invoker costs a reflection call and boxes its arguments. Ordinary members are unaffected.
- A type argument the game constrains is only checked at run time.
- A class with no public or protected constructor still cannot be derived, which C# cannot do either.

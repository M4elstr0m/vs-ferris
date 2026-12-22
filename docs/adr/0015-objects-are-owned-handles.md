# 0015. Game objects are owned handles

- Status: accepted
- Date: 2026-12-22
- Supersedes: 0008

## Context

A complete API has to hold any C# object: inventories, item stacks, tree attributes, GUI elements. Ids and copies (ADR 0008) cannot express that.

## Decision

- An object in Rust is a handle into a table in the host. `Clone` adds a handle, `Drop` frees it. C# identity decides `==` and hashing.
- Each C# type is a Rust struct that derefs to its base class, so inherited members are just there. `cast` and `upcast` move along the hierarchy, `Arg<T>` accepts anything assignable.
- `Vec3d`, `Vec3f`, `Vec3i` and `BlockPos` are plain Rust values, because they are used constantly and copied in C# anyway.
- `null` is `Option`, except where the game never returns it (its services, builders, `GetBlock` by position). Missing collections read as empty.

## Consequences

- No lifetimes in mod code, and nothing dangles.
- A handle keeps its object alive. A mod that stores many entities keeps them from being collected until it drops them.
- Handles are not `Send`.

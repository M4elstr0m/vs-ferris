# 0008. Game objects are handles and copied values

- Status: superseded by 0015
- Date: 2026-12-22

## Decision

No reference to a .NET object ever reaches Rust.

- `Entity` is the game's entity id, `Player` an index into a table of player uids. Both are `Copy`.
- `ItemStack`, `BlockPos` and `Vec3` are plain copied values.
- Blocks, items and entity types are named by asset code strings.
- Queries on something that no longer exists return `None`; actions do nothing.

## Consequences

No lifetimes, no leaks, no dangling objects. An `ItemStack` is a snapshot, so changing the inventory goes through `Player` methods. Item attributes are not yet accessible from Rust.

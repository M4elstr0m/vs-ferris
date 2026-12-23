# 3. A block that remembers

A borrow checker that stands watch. It remembers the most drifters it has seen at once, keeps that number in the save, and tells whoever right-clicks it.

The finished mod is [`examples/borrowck`](https://github.com/M4elstr0m/vs-ferris/tree/main/examples/borrowck).

```bash
vsferris new borrowck --template hello
```

## Block and block entity

A **block** is one object shared by every placed copy. What differs from one copy to another lives in a **block entity** at its position. The JSON names both. `assets/borrowck/blocktypes/borrowck.json`:

```json
{{#include ROOT/examples/borrowck/assets/borrowck/blocktypes/borrowck.json}}
```

`assets/borrowck/lang/en.json`:

```json
{{#include ROOT/examples/borrowck/assets/borrowck/lang/en.json}}
```

`assets/borrowck/recipes/grid/borrowck.json`:

```json
{{#include ROOT/examples/borrowck/assets/borrowck/recipes/grid/borrowck.json}}
```

## The block

`src/lib.rs` starts with:

```rust,ignore
use std::cell::Cell;

use vsferris::prelude::*;

const REACH: f32 = 12.0;

{{#include ROOT/examples/borrowck/src/lib.rs:block}}
```

- `this: &Block` is the C# object. Ask for it when you need it.
- `world.block_entity::<Watch>(..)` returns your own Rust value at that position, if there is one.
- `this.base().on_block_interact_start(..)` calls the behaviour you are overriding.

## The block entity

```rust,ignore
{{#include ROOT/examples/borrowck/src/lib.rs:entity}}
```

- `#[derive(Saved)]` keeps `most` in the save, under its own name. It survives leaving and reloading the world.
- The game calls into your objects whenever it likes, so methods take `&self` and fields that change are in a `Cell` or `RefCell`.
- `#[every(500ms)]` runs for as long as the block entity is loaded.
- `name = "Borrowck"` registers it under the name the JSON's `entityClass` uses.

## Prove it

```rust,ignore
{{#include ROOT/examples/borrowck/src/lib.rs:test}}
```

`test.until(..)` lets the server tick until the condition holds, so the timer has a chance to run. The last lines check that the number is written to the save.

```bash
vsferris test
```

Next: [a creature with its own AI](creature.md).

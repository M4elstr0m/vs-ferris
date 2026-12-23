# 2. An item

A conch: blow it, and every creature around hears it.

The finished mod is [`examples/conch`](https://github.com/M4elstr0m/vs-ferris/tree/main/examples/conch).

```bash
vsferris new conch --template hello
```

Replace `src/lib.rs` and `assets/conch/lang/en.json` with what follows, and add the two new files.

## The item is data

An item is a JSON file, as in any mod. `assets/conch/itemtypes/conch.json`:

```json
{{#include ROOT/examples/conch/assets/conch/itemtypes/conch.json}}
```

The line that matters here is `"class": "Conch"`: it asks the game to run a class called `Conch` for this item. It borrows the game's conch shell for its shape.

Its name, `assets/conch/lang/en.json`:

```json
{{#include ROOT/examples/conch/assets/conch/lang/en.json}}
```

And a recipe, `assets/conch/recipes/grid/conch.json`:

```json
{{#include ROOT/examples/conch/assets/conch/recipes/grid/conch.json}}
```

## The class is Rust

At the top of `src/lib.rs`:

```rust,ignore
use vsferris::prelude::*;

const REACH: f32 = 30.0;
const HEARD: &str = "conch:heard";
const CALL: &str = "game:sounds/creature/drifter-aggro";

{{#include ROOT/examples/conch/src/lib.rs:item}}
```

- `#[vsferris::class(Item)]` makes `Conch` a subclass of the game's `Item`, registered under its name.
- `on_held_interact_start` has the name of a method of `Item`, so it **overrides** it. It names the parameters it uses; the game passes more, which the [reference](reference.md) lists.
- The game calls it on the client and on the server. The effect belongs to the server, hence the `side()` check.
- `HandHandling::PreventDefault` tells the game the click has been dealt with.

## What blowing it does

```rust,ignore
{{#include ROOT/examples/conch/src/lib.rs:blow}}
```

`watched_attributes` are the values an entity shares with clients. Here the conch leaves a mark that a test, or another part of your mod, can read.

## Prove it

```rust,ignore
{{#include ROOT/examples/conch/src/lib.rs:test}}
```

The test puts a conch in a player's hand, spawns a drifter nearby, right-clicks, and looks at the drifter.

```bash
vsferris test
```

To try it yourself, run `vsferris play --world trial` and type `/giveitem conch:conch`.

Next: [a block that remembers](block.md).

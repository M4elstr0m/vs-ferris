# 6. An item that reacts

A crab claw blade that glows rust orange while a drifter is near.

The finished mod is [`examples/pincer`](https://github.com/M4elstr0m/vs-ferris/tree/main/examples/pincer).

```bash
vsferris new pincer --template hello
```

## The glow is data

The blade has two variants, `dull` and `glowing`, and only one gives off light. The code never touches rendering: it swaps one variant for the other, which is how the game itself lights a lantern you hold. `assets/pincer/itemtypes/pincer.json`:

```json
{{#include ROOT/examples/pincer/assets/pincer/itemtypes/pincer.json}}
```

`assets/pincer/lang/en.json`:

```json
{{#include ROOT/examples/pincer/assets/pincer/lang/en.json}}
```

## Swapping it

`src/lib.rs` starts with:

```rust,ignore
use vsferris::prelude::*;

const BUGS: [&str; 3] = ["game:drifter-", "game:shiver-", "game:bowtorn-"];
const RANGE: f32 = 20.0;
const DULL: &str = "pincer:pincer-dull";
const GLOWING: &str = "pincer:pincer-glowing";

{{#include ROOT/examples/pincer/src/lib.rs:glow}}
```

`set_attributes` carries the blade's wear over to its replacement, and `mark_dirty` tells the client the slot changed.

## A line in the tooltip

A **collectible behavior** adds to an item without replacing its class. The JSON asked for it with `"behaviors": [{ "name": "PincerInfo" }]`.

```rust,ignore
{{#include ROOT/examples/pincer/src/lib.rs:info}}
```

## Prove it

```rust,ignore
{{#include ROOT/examples/pincer/src/lib.rs:test}}
```

```bash
vsferris test
```

In a game, `/giveitem pincer:pincer-dull`, hold it, and spawn a drifter.

That is the last tutorial. The [guide](guide/start.md) goes through each feature, and the [API reference](reference.md) lists everything.

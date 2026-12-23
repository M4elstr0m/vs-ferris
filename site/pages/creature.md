# 4. A creature with its own AI

Ferris, a crab that walks up to any drifter it notices.

The finished mod is [`examples/ferris`](https://github.com/M4elstr0m/vs-ferris/tree/main/examples/ferris).

```bash
vsferris new ferris --template hello
```

## The creature is data

An entity is a JSON file. Its `server.behaviors` say what it can do, and the `taskai` behavior lists what it decides to do. `assets/ferris/entities/crab.json`:

```json
{{#include ROOT/examples/ferris/assets/ferris/entities/crab.json}}
```

`huntbugs` is the task we are about to write.

`assets/ferris/lang/en.json`:

```json
{{#include ROOT/examples/ferris/assets/ferris/lang/en.json}}
```

The crab's shape is an ordinary model file: copy [`shapes/entity/crab.json`](https://github.com/M4elstr0m/vs-ferris/blob/main/examples/ferris/assets/ferris/shapes/entity/crab.json) into `assets/ferris/shapes/entity/`, or draw your own.

## The task is Rust

`src/lib.rs` starts with:

```rust,ignore
use std::cell::Cell;

use vsferris::prelude::*;

const SIGHT: f32 = 24.0;
const SPEED: f32 = 0.03;

{{#include ROOT/examples/ferris/src/lib.rs:task}}
```

The game drives a task through four methods:

| Method | The game asks or says |
|---|---|
| `should_execute` | Is there something to do? |
| `start_execute` | You have been chosen. |
| `continue_execute` | Another tick: carry on? |
| `finish_execute` | You are done, or interrupted. |

The path is recomputed once a second, not every tick, which is kinder to the server.

Finding the target is plain Rust iterator code:

```rust,ignore
{{#include ROOT/examples/ferris/src/lib.rs:nearest}}
```

## Prove it

```rust,ignore
{{#include ROOT/examples/ferris/src/lib.rs:test}}
```

The game only runs a creature's AI when a player is near, which is why the test brings one.

```bash
vsferris test
```

In a game, `/entity spawn ferris:crab 1` gives you a crab.

Next: [a screen and a hot key](screen.md).

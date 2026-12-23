# 5. A screen and a hot key

The server counts the drifters players kill. Press `J`, and a screen shows the tally.

This is the first mod with both halves: the server knows the number, the client draws it.

The finished mod is [`examples/bugtracker`](https://github.com/M4elstr0m/vs-ferris/tree/main/examples/bugtracker).

```bash
vsferris new bugtracker --template hello
```

`assets/bugtracker/lang/en.json`:

```json
{{#include ROOT/examples/bugtracker/assets/bugtracker/lang/en.json}}
```

## Messages

The two sides talk with messages. A message is a struct. `src/lib.rs` starts with:

```rust,ignore
use std::cell::Cell;

use vsferris::prelude::*;

{{#include ROOT/examples/bugtracker/src/lib.rs:messages}}
```

## The server side

```rust,ignore
{{#include ROOT/examples/bugtracker/src/lib.rs:state}}
```

- A type marked `#[vsferris::class(ModSystem)]` is where a mod keeps what it knows. With `Saved`, it lasts with the world.
- `#[on(entity_death)]` counts.
- `#[on_message]` with a `ServerPlayer` receives what a client sends, and `send_to` answers that player.

## The client side

```rust,ignore
{{#include ROOT/examples/bugtracker/src/lib.rs:screen}}
```

- `view` says what the screen shows. `#[vsferris::screen]` writes the dialog, registers the `J` key and names it in the controls settings.
- `opened` asks the server for the current number.
- When the answer arrives, `Tracker::update` changes the screen's state and redraws it.

## Prove it

```rust,ignore
{{#include ROOT/examples/bugtracker/src/lib.rs:test}}
```

A test player is not a game client, so it cannot see the screen. It does what your client code would: it sends `Ask` and reads `Tally`. Look at the screen itself with `vsferris play --world trial`.

Next: [an item that reacts](blade.md).

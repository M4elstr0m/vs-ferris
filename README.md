# vs-ferris

Write Vintage Story mods in Rust. No C# needed.

```rust
use vsferris::prelude::*;

#[derive(Default)]
struct Greeter;

impl ModSystem for Greeter {
    fn start_server_side(&mut self, api: &mut ServerApi<Self>) {
        api.event().player_now_playing(Self::greet);
    }
}

impl Greeter {
    fn greet(&mut self, player: Player) {
        player.send_message(&format!("Hello, {}!", player.name()));
    }
}

vsferris::mod_system!(Greeter);
```

The result is an ordinary mod zip that runs wherever the game does.

**Status: early.** See [what works and what is untested](docs/STATUS.md).

## Requirements

- Vintage Story 1.22.7
- Rust, with `rustup target add wasm32-unknown-unknown`
- .NET 10 SDK
- [just](https://github.com/casey/just) (optional)

Set `VINTAGE_STORY` to the game's install folder if it is not found automatically.

## Use

```bash
just install-cli
vsferris new mymod
vsferris install mymod
```

## Documentation

- [Guide](docs/guide.md)
- API reference: `just docs-open`
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/adr/)

No licence has been chosen yet.

# vs-ferris

Write Vintage Story mods in Rust. No C# needed.

```rust
use vsferris::prelude::*;

#[derive(Default)]
struct Greeter;

#[vsferris::class(ModSystem)]
impl Greeter {
    fn start_server_side(&self, api: ICoreServerAPI) {
        api.event().on_player_now_playing(on(Self::greet));
    }
}

impl Greeter {
    fn greet(&self, player: IServerPlayer) {
        player.send_message(
            GlobalConstants::general_chat_group(),
            &format!("Hello, {}!", player.player_name()),
            EnumChatType::Notification,
        );
    }
}
```

The result is an ordinary mod zip that runs wherever the game does.

- **The whole game API**, generated from your installed game: 99% of its public and protected members, typed and documented.
- **Other mods too:** drop one in `libs/` and use it as typed Rust.
- **Fast where it counts:** heavy work runs on other cores with `background`.
- **Derive from any game class** in Rust: AI tasks, behaviors, blocks, items, block entities, GUI dialogs, renderers.
- Events, commands, networking, `serde` storage and assets, reflection, Harmony patching.

**Status: verified on a dedicated server, not yet on a client.** See [what works and what is untested](docs/STATUS.md).

## Requirements

- Vintage Story 1.22.7
- Rust, with `rustup target add wasm32-wasip1`
- .NET 10 SDK
- [just](https://github.com/casey/just) (optional)

Set `VINTAGE_STORY` to the game's install folder if it is not found automatically. The API is generated from that install, so the game is needed to build.

## Use

```bash
just install-cli
vsferris new mymod      # or, inside a folder of your own: vsferris init
vsferris server mymod   # try it on a throwaway server
vsferris install mymod  # put it in the game
```

## Documentation

- [Guide](docs/guide.md)
- API reference: `just docs-open`
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/adr/)

No licence has been chosen yet.

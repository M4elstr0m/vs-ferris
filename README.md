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
        player.tell(&format!("Hello, {}!", player.player_name()));
    }
}
```

The result is an ordinary mod zip that runs wherever the game does.

- **The whole game API**, generated from your installed game: every public and protected member the generator counts, typed and documented.
- **Derive from any game class** in Rust: AI tasks, behaviors, blocks, items, block entities, GUI dialogs, renderers.
- **Tests that run inside the game** on a headless server: `vsferris test`.
- **Other mods too:** drop one in `libs/` and use it as typed Rust.
- **Fast where it counts:** heavy work runs on other cores with `background`.
- Events, commands, networking, `serde` storage and assets, reflection, Harmony patching, and Rust's standard library.

**Status: verified on a dedicated server, not yet on a client.** See [what works and what is untested](docs/STATUS.md).

## Requirements

- Vintage Story 1.22.7
- Rust, with `rustup target add wasm32-wasip1`
- .NET 10 SDK
- [just](https://github.com/casey/just) (optional)

Set `VINTAGE_STORY` to the game's install folder if it is not found automatically. The API is generated from that install, so the game is needed to build.

## Install

```bash
cargo install --git https://github.com/M4elstr0m/vs-ferris vsferris-cli
```

From a checkout, `just install-cli` does the same, and new mods then use that checkout. While the repository is private, the first command needs your GitHub credentials (`CARGO_NET_GIT_FETCH_WITH_CLI=true`).

## Use

```bash
vsferris doctor          # is this machine ready?
vsferris new mymod       # or, inside a folder of your own: vsferris init
cd mymod
vsferris test            # run its tests inside a headless game server
vsferris server --watch  # a throwaway server that restarts as you save
vsferris client          # the game itself, with your mod
vsferris install         # put it in the game
```

## Examples

| Folder | Shows |
|---|---|
| [warhorn](examples/warhorn) | An item, its recipe and a test |
| [watchfire](examples/watchfire) | A block with a block entity that ticks and saves |
| [sentinel](examples/sentinel) | A creature with an AI task written in Rust |
| [journal](examples/journal) | A screen, a hot key, the network and the save game |
| [sting](examples/sting) | A sword that glows when foes are near |

## Documentation

- [Guide](docs/guide.md)
- API reference: `just docs-open`
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/adr/)

## Licence

[Mozilla Public License 2.0](LICENSE), Copyright (c) 2026 M4elstr0m.

- Your mods are yours, under any licence you like.
- If you change a vs-ferris file and pass it on, publish that change and keep the notices. Each built mod says where the source is (`vsferris.txt`).
- What `vsferris new` and `init` write belongs to you, without conditions.

Not affiliated with Anego Studios. Vintage Story is theirs.

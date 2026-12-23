# vs-ferris

Write Vintage Story mods in Rust. No C# needed.

```rust
use vsferris::prelude::*;

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("greeting", player.name()));
}

#[vsferris::command("hello", "Says hello")]
fn hello() -> String {
    t!("hello-world")
}
```

That is the whole mod: nothing to register, no class to write, and the texts are in its language file.

The result is an ordinary mod zip that runs wherever the game does.

- **The whole game API**, generated from your installed game: every public and protected member the generator counts, typed and documented.
- **Derive from any game class** in Rust: AI tasks, behaviors, blocks, items, block entities, GUI dialogs, renderers.
- **Tests that run inside the game** on a headless server: `vsferris test`.
- **Other mods too:** drop one in `libs/` and use it as typed Rust.
- **Fast where it counts:** heavy work runs on other cores with `background`.
- **Little to write:** `#[on]`, `#[command]`, `#[every]`, typed messages, `#[derive(Saved)]` for state, screens described by what they show.
- **Rust's names:** `ServerPlayer`, `world.entities_around(..)`; the game's names still find them in the docs.
- `serde` storage and assets, reflection, Harmony patching, and Rust's standard library.

**Status: young, with no release yet. Tested on a dedicated server and in a game client, on Linux.** See [what works and what is untested](docs/STATUS.md).

## Tests with players

```rust
#[vsferris::test]
async fn a_player_is_greeted_and_says_hello(test: Test) {
    let ferris = test.join("Ferris").await;
    ferris.hears("Hello, Ferris!").await;
    ferris.say("/hello").await;
    ferris.hears("Hello, world!").await;
}
```

`vsferris test` runs this on a headless server, where the player joins over the network. See [Testing](docs/guide.md#testing).

## Requirements

- Vintage Story 1.22.7
- Rust, with `rustup target add wasm32-wasip1`
- .NET 10 SDK
- [just](https://github.com/casey/just) (optional)

Developed and tested on Linux. Windows and macOS are untested.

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
vsferris check           # errors only, fast
vsferris api set block   # search the API by Rust or C# name
vsferris test            # run its tests inside a headless game server
vsferris serve           # a throwaway server that restarts as you save
vsferris play            # the game itself, with your mod
vsferris install         # put it in the game
vsferris upgrade         # install the latest release
```

A new mod comes with a `CLAUDE.md` that tells an assistant how to write it: look names up with `vsferris api` and `vsferris guide`, then prove the feature with `vsferris test`.

Once a day `vsferris` asks GitHub for the latest release, in the background, and says when there is a newer one. Set `VSFERRIS_NO_UPDATE_CHECK` to turn that off. While the repository is private, this needs a `gh` login.

## Examples

| Folder | Shows |
|---|---|
| [conch](examples/conch) | An item and its recipe |
| [borrowck](examples/borrowck) | A block with a block entity that ticks and saves |
| [ferris](examples/ferris) | A crab with an AI task written in Rust, hunting bugs |
| [bugtracker](examples/bugtracker) | A screen with a hot key, messages and saved state |
| [pincer](examples/pincer) | A blade that glows when bugs are near |

Each is tested end to end by players of its tests: `just examples-test`.

## Documentation

- [Website](https://m4elstr0m.github.io/vs-ferris/) with tutorials and the API reference (live once the repository is public)
- [Guide](docs/guide.md)
- API reference: `just docs-open`
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/adr/)

## Licence

[Mozilla Public License 2.0](LICENSE), Copyright (c) 2026 M4elstr0m.

- Your mods are yours, under any licence you like.
- If you change a vs-ferris file and pass it on, publish that change and keep the notices. Each built mod says where the source is (`vsferris.txt`).
- What `vsferris new` and `init` write belongs to you, without conditions.

Not affiliated with Anego Studios. Vintage Story is theirs.

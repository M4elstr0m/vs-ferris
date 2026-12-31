<!-- markdownlint-disable MD033 -->
<!-- markdownlint-disable MD041 -->

<a id="top"></a>

<!-- Logo to come, before the name: <img src="assets/vs-ferris.png" alt="vs-ferris logo" width="64" height="64" align="middle"> -->
<h1 align="center">vs-ferris</h1>

<p align="center">Write Vintage Story mods entirely in Rust, no C# needed 🦀</p>

<div align="center">

![Stars Badge](https://img.shields.io/github/stars/M4elstr0m/vs-ferris?style=flat&color=yellow&label=Stars)
![License Badge](https://img.shields.io/badge/License-MPL--2.0-lightgrey)
![Vintage Story Badge](https://img.shields.io/badge/Vintage_Story-1.23.0--rc.1-green)

</div>

---

## <p align="center">Please [star](https://github.com/M4elstr0m/vs-ferris/stargazers) this repository if you find it useful ⭐</p>

<!-- Banner to come: <p align="center"><img width="100%" alt="vs-ferris banner" src="assets/banner.gif" /></p> -->

<h6>

**vs-ferris** is a Rust modding API and tool for [Vintage Story](https://www.vintagestory.at/): you write a mod in Rust, `vsferris` builds it into an ordinary mod zip, and it runs wherever the game does. The [website](https://m4elstr0m.github.io/vs-ferris/) has tutorials and the API reference.

</h6>

> [!warning]
> vs-ferris is young and **unofficial**. It is not affiliated with, endorsed by or connected to Anego Studios. Vintage Story is theirs.
>
> It is developed and tested on Linux. See [what works](docs/STATUS.md).

## Table of Contents

- [Features](#features-jigsaw)
- [Installation](#installation-package)
- [Usage](#usage-books)
- [Examples](#examples-crab)
- [Documentation](#documentation-open_book)
- [Platforms](#platforms-computer)
- [Roadmap](#roadmap-world_map)
- [Contributing](#contributing-handshake)
- [Credits](#credits-newspaper)
- [License](#license-balance_scale)

## Features :jigsaw:

- **The whole game API**, generated from your installed game: every public and protected member the generator counts, typed and documented.
- **Derive from any game class** in Rust: AI tasks, behaviors, blocks, items, block entities, GUI dialogs, renderers.
- **Little to write**: `#[on]`, `#[command]`, `#[every]`, typed messages, `#[derive(Saved)]` for state, screens described by what they show.
- **Mistakes found while compiling**: misspelled overrides, unknown text keys and class names that match nothing.
- **Tests that run inside the game** on a headless server, with simulated players: `vsferris test`.
- **Other mods too**: drop one in `libs/` and use it as typed Rust.
- **Libraries**: other mods, C# ones included, call your `#[vsferris::export]` functions and subscribe to your `#[vsferris::event]`s.
- **Fast where it counts**: heavy work runs on other cores with `background`.
- **Rust's names**: `ServerPlayer`, `world.entities_around(..)`; the game's names still find them in the docs.
- `serde` storage and assets, reflection, Harmony patching, and Rust's standard library.

## Installation :package:

You need:

- Vintage Story 1.23.0-rc.1 (1.23 is not final yet) or 1.22.7
- Rust, with `rustup target add wasm32-wasip1`
- The .NET 10 SDK
- [just](https://github.com/casey/just) (optional)

Then:

```bash
cargo install --git https://github.com/M4elstr0m/vs-ferris vsferris-cli
```

Each [release](https://github.com/M4elstr0m/vs-ferris/releases) also has a package per system; put `vsferris` in a `bin` folder on your `PATH`, such as `~/.cargo/bin`. From a checkout, `just install-cli` does the same, and new mods then use that checkout.

Check that the machine is ready:

```bash
vsferris doctor
```

The API is generated from your installed game, so the game is needed to build. Set `VINTAGE_STORY` to its install folder if it is not found automatically.

## Usage :books:

```bash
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

A whole mod can be this short. There is nothing to register and no class to write, and the texts are in its language file:

```rust
use vsferris::prelude::*;

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("greeting", player.name()));
}

#[vsferris::command("hello", "hello-cmd-desc")]
fn hello() -> String {
    t!("hello-world")
}
```

Its `assets/<modid>/lang/en.json` holds those keys, and one that is missing is a compile error:

```json
{
  "greeting": "Hello, {0}!",
  "hello-world": "Hello, world!",
  "hello-cmd-desc": "Says hello"
}
```

And this tests it, with a player who joins over the network:

```rust
#[vsferris::test]
async fn a_player_is_greeted_and_says_hello(test: Test) {
    let ferris = test.join("Ferris").await;
    ferris.hears("Hello, Ferris!").await;
    ferris.say("/hello").await;
    ferris.hears("Hello, world!").await;
}
```

A new mod comes with a `CLAUDE.md` that tells an assistant how to write it: look names up with `vsferris api` and `vsferris guide`, then prove the feature with `vsferris test`.

Once a day `vsferris` asks GitHub for the latest release, in the background, and says when there is a newer one. Set `VSFERRIS_NO_UPDATE_CHECK` to turn that off.

## Examples :crab:

| Folder | Shows |
|---|---|
| [conch](examples/conch) | An item and its recipe |
| [borrowck](examples/borrowck) | A block with a block entity that ticks and saves |
| [ferris](examples/ferris) | A crab with an AI task written in Rust, hunting bugs |
| [bugtracker](examples/bugtracker) | A screen with a hot key, messages and saved state |
| [pincer](examples/pincer) | A blade that glows when bugs are near |

Each is tested end to end by the players of its tests: `just examples-test`.

## Documentation :open_book:

- [Website](https://m4elstr0m.github.io/vs-ferris/) with tutorials and the API reference
- [Guide](docs/guide.md), with a section on [testing](docs/guide.md#testing)
- API reference from a checkout: `just docs-open`
- [Architecture](docs/ARCHITECTURE.md) and [decisions](docs/adr/)

## Platforms :computer:

Linux is the first-class target and the only one tested. Windows and macOS programs are cross-compiled for releases but have never been run.

## Roadmap :world_map:

See [docs/STATUS.md](docs/STATUS.md) for the current state.

- [x] The whole game API from Rust, and deriving from game classes
- [x] The `vsferris` tool, project templates and tests inside the game
- [x] Website, tutorials and API reference
- [x] Stable names across game updates, and a report of what an update broke
- [ ] Windows and macOS tried on real machines
- [ ] Automated tests of what runs on the client
- [ ] Newer game versions

## Contributing :handshake:

Contributions are welcome. Open an [issue](https://github.com/M4elstr0m/vs-ferris/issues) before a large change, and run `just check` before sending one (it needs the game).

## Credits :newspaper:

- [Vintage Story](https://www.vintagestory.at/) by Anego Studios: the game this is for
- [Harmony](https://github.com/pardeike/Harmony): the patching library the game ships
- [Ratatui](https://ratatui.rs/): the terminal interface of `vsferris new`
- [mdBook](https://github.com/rust-lang/mdBook): the website
- Ferris, the unofficial mascot of Rust, by Karen Rustad Tölva

## License :balance_scale:

[Mozilla Public License 2.0](LICENSE), Copyright (c) 2026 M4elstr0m.

- Your mods are yours, under any licence you like.
- If you change a vs-ferris file and pass it on, publish that change and keep the notices. Each built mod says where the source is (`vsferris.txt`).
- What `vsferris new` and `init` write belongs to you, without conditions.

<div align="center"><b>By the power of Rust.</b></div>

---

[Go back to top :arrow_up:](#top)

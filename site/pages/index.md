# What is vs-ferris?

vs-ferris lets you write [Vintage Story](https://www.vintagestory.at/) mods entirely in Rust. It is two things:

- **An API** (the `vsferris` crate): the game's classes, methods and events as Rust types, generated from the copy of the game installed on your machine.
- **A tool** (the `vsferris` command): it creates mod projects, checks them, tests them inside the game and packs them into mod zips.

This is a whole mod:

```rust,ignore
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

There is nothing to register and no class to write. Texts are keys of the mod's `assets/<modid>/lang/en.json`, as in any Vintage Story mod, and a missing key is a compile error:

```json
{
  "greeting": "Hello, {0}!",
  "hello-world": "Hello, world!",
  "hello-cmd-desc": "Says hello"
}
```

What you build is an **ordinary mod zip**. Players put it in their `Mods` folder like any other; they need neither Rust nor vs-ferris.

## What you can do with it

- Derive from the game's classes: items, blocks, block entities, entity behaviors, AI tasks, GUI dialogs, renderers. Override a method by writing a method.
- React to events, add chat commands and run timers with one attribute each.
- Keep state in the save by adding `#[derive(Saved)]`.
- Send typed messages between server and client, and describe screens by what they show.
- Test your mod inside a real headless server, with players that join, chat, place blocks and fight.
- Call other mods, patch the game with Harmony, run heavy work on other cores, and use crates such as `serde` and `rand`.

Your JSON assets, textures, shapes, sounds and recipes are exactly what they are in any other mod. Rust replaces the C#, and nothing else.

## Where to go

| You want to | Read |
|---|---|
| Know whether this is for you | [Why mod in Rust?](why.md) |
| Understand what happens to your code | [How it works](how.md) |
| Get going | [Install](install.md), then [Your first mod](first-mod.md) |
| Learn by building | the [tutorials](item.md) |
| Look something up | the [guide](guide/start.md) and the [API reference](reference.md) |

## State of the project

vs-ferris targets Vintage Story 1.23, from its release candidate 1.23.0-rc.1, and still builds for 1.22.7. It is developed and tested on Linux; **Windows and macOS are untested**. It is young. [Questions and limits](faq.md) lists what it cannot do.

vs-ferris is free software under the Mozilla Public License 2.0. It is not affiliated with Anego Studios; Vintage Story is theirs.

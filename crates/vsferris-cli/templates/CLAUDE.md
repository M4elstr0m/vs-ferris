# $id

A Vintage Story mod written in Rust with [vsferris](https://github.com/M4elstr0m/vs-ferris). There is no C# here and none is needed.

## Commands

| Command | What it does |
|---|---|
| `vsferris check` | Compiles, checks overrides and asset files. Run it after every change. |
| `vsferris test [NAME]` | Runs the `#[vsferris::test]` functions on a headless game server. |
| `vsferris serve` | A test server that rebuilds as files change. It runs until stopped. |
| `vsferris build`, `install` | The mod zip in `dist/`, or into the game's Mods folder. |
| `vsferris play` | Opens the game on the desktop. Only run it when asked to. |

## Look the API up, do not guess it

The API is generated from the installed game and has over 40,000 members. Never read the generated file; search it.

```bash
vsferris api set block               # every word must appear in the Rust or C# name or signature
vsferris api OnBlockInteractStart    # the C# name finds the Rust one
vsferris api Block                   # one type: its docs, the methods to override as written, its members
vsferris guide                       # the sections of the guide
vsferris guide events                # one of them
```

Each result shows the C# it stands for, so knowledge of the C# modding API carries over: search by the C# name. In a signature, `impl Arg<T>` takes a `&T`.

## How a mod is shaped

```rust
use vsferris::prelude::*;

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("greeting", player.name()));
}

#[vsferris::command("heal", "heal-cmd-desc")]
fn heal(player: ServerPlayer, amount: Option<i32>) -> String {
    t!("healed", player.name(), amount.unwrap_or(1))
}

// A game class written in Rust. An override names the parameters it uses, as the game names them.
#[derive(Default)]
struct Horn;

#[vsferris::class(Item)]
impl Horn {
    fn on_held_interact_start(&self, handling: &mut HandHandling) {
        *handling = HandHandling::PreventDefault;
    }
}
```

- In a `#[class]` block, every `&self` method overrides one of the game's; your own are marked `#[helper]` or go in a plain `impl`. A type that overrides nothing is `#[vsferris::class(BlockEntity)] struct Name { .. }`.
- Nothing is registered by hand: classes go by their type's name (`"class": "Horn"` in the JSON), and `#[on]`, `#[command]`, `#[every]`, `#[on_message]` and `#[screen]` are found by the build.
- To offer something to other mods, C# ones included: `#[vsferris::export]` on a free function, `#[vsferris::event]` on a struct you then `fire()`. A mod's own code needs neither.
- Names are Rust's: `Api`, `ServerApi`, `World`, `ServerPlayer`, no `I` or `Enum` prefix, no `get_`.
- There is no null. What may be missing is an `Option`.
- State of a class goes in `Cell` or `RefCell` fields; `#[derive(Saved)]` keeps them in the save.
- Assets are in `assets/$id/`. Texts go in `assets/$id/lang/en.json` and are read with `t!("key", values)`; a key that is not there does not compile. A command description or hot key name without spaces is a key too.
- The standard library works, except threads and sockets; use `vsferris::background` for heavy work.
- `FastMap` and `FastSet` are `HashMap` and `HashSet` with a much faster hash, made with `::default()`. Use them for ids and positions; keep `HashMap` for keys a player can type.

## Working method

1. Look up each game call with `vsferris api` before writing it.
2. Run `vsferris check`.
3. Write a `#[vsferris::test]` that plays the feature (join a player, use, place, hit, say) and run `vsferris test`. A feature is not done until such a test passes.
4. A headless server cannot run client code: screens, rendering, sounds, hot keys. Say that they are untested and ask the user to try them with `vsferris play`.

After the game is updated, `vsferris check` lists what the mod used that is gone, changed or deprecated, with what to use instead. Keep `vsferris.lock` in git: the list comes from it.

## Game facts that cost time

- Entity behaviors run in the order the JSON lists them. To change damage, a behavior has to come before `health`.
- Entity AI only runs near a player, so a test that expects it has to `test.join` one.
- An entity type's JSON needs `client.behaviors`, even empty.
- The survival mod's assets are in the `game` domain (`game:rock-granite`, `game:entities/...`).
- Timers set during start-up all fire on the first tick if loading took longer than their delay.
- Server and client are separate programs even in single player: what one computes reaches the other through watched attributes or a `#[vsferris::message]`.

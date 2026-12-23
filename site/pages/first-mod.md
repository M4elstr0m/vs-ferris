# 1. Your first mod

In a few minutes you will have a mod that greets players, answers a chat command and has a test.

## Create it

```bash
vsferris new hello --template hello
```

```bash
cd hello
```

You now have:

```text
hello/
  Cargo.toml                    an ordinary Rust library
  modinfo.json                  the mod's name and version, as in any mod
  assets/hello/lang/en.json     its texts
  src/lib.rs                    your code
  CLAUDE.md                     notes for an AI assistant, if you use one
```

## Read the code

`src/lib.rs`:

```rust,ignore
{{#include ROOT/crates/vsferris-cli/templates/hello/src/lib.rs id=hello}}
```

- `#[vsferris::on(player_loaded)]` runs the function when a player arrives. There is nothing else to hook up.
- `#[vsferris::command(..)]` adds `/hello`. What the function returns is the answer the player sees.
- `t!("greeting", player.name())` is a text from the language file, with `{0}` filled in:

```json
{{#include ROOT/crates/vsferris-cli/templates/hello/assets/lang/en.json}}
```

## Check, test, play

```bash
vsferris check
```

Reports errors in your code and your asset files, without building the zip. The first run builds the API, which takes about a minute.

```bash
vsferris test
```

Starts a headless server, brings in a player called Ferris, and runs the function marked `#[vsferris::test]`: join, read the greeting, type `/hello`, read the answer.

```bash
vsferris play --world trial
```

Starts the game with your mod in a creative world called `trial`.

```bash
vsferris install
```

Builds the zip and puts it in your `Mods` folder.

Change the text in `en.json`, or add a second command, and run `vsferris test` again. To have a server rebuild and restart each time you save, use `vsferris serve`.

Next: [an item](item.md).

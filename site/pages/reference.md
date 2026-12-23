# API reference

The reference is Rust's own documentation, with a search box. Every generated item shows the C# it stands for and links its page in the [official API docs](https://apidocs.vintagestory.at/), which also apply.

**[Open the API reference](api/vsferris/index.html)**

## The game's API

| Module | What is in it |
|---|---|
| [`api::common`](api/vsferris/api/common/index.html) | What both sides share: blocks, items, entities, inventories, the world |
| [`api::server`](api/vsferris/api/server/index.html) | The server: players, events, world generation, saving |
| [`api::client`](api/vsferris/api/client/index.html) | The client: input, rendering, GUI, sounds |
| [`api::config`](api/vsferris/api/config/index.html) | Game constants, translation, settings |
| [`api::datastructures`](api/vsferris/api/datastructures/index.html) | Attribute trees, asset locations, pools |
| [`api::math_tools`](api/vsferris/api/math_tools/index.html) | Matrices, boxes, noise, colors |
| [`api::net`](api/vsferris/api/net/index.html) | Packet helpers |
| [`api::util`](api/vsferris/api/util/index.html) | JSON objects and other helpers |

## What vs-ferris adds

| To | Look at |
|---|---|
| Make a game class | [`#[class]`](api/vsferris/attr.class.html), [`#[implements]`](api/vsferris/attr.implements.html) |
| React to things | [`#[on]`](api/vsferris/attr.on.html), [`#[every]`](api/vsferris/attr.every.html), [`#[command]`](api/vsferris/attr.command.html) |
| Talk between server and client | [`#[message]`](api/vsferris/attr.message.html), [`#[on_message]`](api/vsferris/attr.on_message.html), [`network`](api/vsferris/network/index.html) |
| Show a screen | [`#[screen]`](api/vsferris/attr.screen.html), [`screens`](api/vsferris/screens/index.html), [`ui`](api/vsferris/ui/index.html) |
| Keep data | [`Saved`](api/vsferris/derive.Saved.html), [`storage`](api/vsferris/storage/index.html) |
| Translate texts | [`t!`](api/vsferris/macro.t.html) |
| Test | [`#[test]`](api/vsferris/attr.test.html), [`testing`](api/vsferris/testing/index.html) |
| Use lists and vectors | [`collections`](api/vsferris/collections/index.html), [`math`](api/vsferris/math/index.html) |
| Reach the rest | [`reflect`](api/vsferris/reflect/index.html), [`patch`](api/vsferris/patch/index.html), [`commands`](api/vsferris/commands/index.html), [`background`](api/vsferris/fn.background.html), [`try_call`](api/vsferris/fn.try_call.html) |
| Import the everyday names | [`prelude`](api/vsferris/prelude/index.html) |

## What is not online

The game's own content mods (`game_content`, the survival and creative classes) and the engine are several times larger than the API itself, so they are not published here. Everything is available on your machine:

```bash
cargo doc --open
```

run in your mod's folder, or search from the terminal:

```bash
vsferris api OnBlockInteractStart
```

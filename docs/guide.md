# Writing a mod

## Start

```bash
vsferris new mymod
vsferris install mymod
```

A project is laid out like any Vintage Story mod:

```
mymod/
  modinfo.json    required; "modid" is lowercase letters and digits
  modicon.png     optional
  assets/         JSON, textures, shapes, sounds, exactly as in any mod
  src/lib.rs      your code
  Cargo.toml      crate-type = ["cdylib"]
```

JSON assets work as they always have. Rust only replaces the C#.

## The shape of a mod

A mod is a struct that implements `ModSystem`. Its fields are your state.

```rust
use vsferris::prelude::*;

#[derive(Default)]
struct Counter {
    broken: u32,
}

impl ModSystem for Counter {
    fn start_server_side(&mut self, api: &mut ServerApi<Self>) {
        api.event().did_break_block(Self::count);
        api.chat_command("broken")
            .with_description("How many blocks were broken")
            .handle_with(Self::report);
    }
}

impl Counter {
    fn count(&mut self, _change: BlockChange) {
        self.broken += 1;
    }

    fn report(&mut self, _call: CommandCall) -> TextCommandResult {
        TextCommandResult::success(format!("{} blocks", self.broken))
    }
}

vsferris::mod_system!(Counter);
```

## Scheduling from a handler

`api` is only passed to the start methods. Inside a handler, ask for it:

```rust,ignore
Self::server_api().event().register_callback(Duration::from_secs(2), Self::later);
```

## Behaviors

Register a behavior in `start` (both sides), then list its name in JSON.

```rust,ignore
api.register_collectible_behavior("Horn", Horn::default());
api.register_entity_behavior::<Morale>("Morale");
```

```json
{ "code": "horn", "behaviors": [{ "name": "Horn" }] }
```

Entities get their behaviors in `server.behaviors` (and `client.behaviors`) of the entity JSON, or through a JSON patch. **Order matters:** to alter damage, put yours before `health`.

## Talking between server and client

```rust,ignore
#[derive(serde::Serialize, serde::Deserialize)]
struct Warning { distance: f64 }

const WARNINGS: Channel<Warning> = Channel::new("mymod:warnings");

// start:              api.network().register_channel(WARNINGS);
// start_client_side:  api.network().on_server_message(WARNINGS, Self::warned);
// on the server:      WARNINGS.send_to(player, &Warning { distance: 4.0 });
```

`serde` with the `derive` feature must be a dependency of your mod.

## Coming from C#

| C# | Rust |
|---|---|
| `class M : ModSystem` | `impl ModSystem for M` |
| `override void StartServerSide(ICoreServerAPI api)` | `fn start_server_side(&mut self, api: &mut ServerApi<Self>)` |
| `sapi` field | `Self::server_api()` |
| `api.Event.PlayerJoin += OnJoin` | `api.event().player_join(Self::on_join)` |
| `api.Event.RegisterGameTickListener(OnTick, 500)` | `api.event().register_game_tick_listener(Duration::from_millis(500), Self::on_tick)` |
| `api.ChatCommands.Create("x")...HandleWith(F)` | `api.chat_command("x")...handle_with(Self::f)` |
| `TextCommandResult.Success("ok")` | `TextCommandResult::success("ok")` |
| `api.RegisterCollectibleBehaviorClass("n", typeof(T))` | `api.register_collectible_behavior("n", value)` |
| `api.World.BlockAccessor.GetBlock(pos).Code` | `world::block_at(pos)` |
| `api.World.GetEntitiesAround(...)` | `world::entities_around(position, radius)` |
| `entity.WatchedAttributes` | `entity.attribute(key)`, `entity.set_attribute(key, &value)` |
| `api.LoadModConfig<T>(file)` | `api.load_mod_config::<T>(file)` |
| `api.WorldManager.SaveGame.StoreData` | `api.store_data(key, &value)` |
| `api.Logger.Notification(...)` | `info!(...)` |

## Rules of the sandbox

- No threads, files or sockets from Rust. Use config, save data and the API.
- Crates that are pure Rust and need no operating system work.
- A panic is logged and contained; state may be left half updated.
- Events raised while one of your handlers runs are delivered after it returns.

## Testing your logic

Mods also build natively, so plain functions can be unit tested with `cargo test`. Outside the game every query returns nothing.

# Writing a mod

Every snippet here comes from [`examples/tour`](../examples/tour/src/lib.rs), which `just lint` compiles.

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

A mod is a type that derives from the game's `ModSystem`. You override what you need.

```rust
use std::cell::Cell;

use vsferris::prelude::*;

#[derive(Default)]
struct Tour {
    broken: Cell<u32>,
}

#[vsferris::class(ModSystem)]
impl Tour {
    fn start_server_side(&self, api: ICoreServerAPI) {
        api.event().on_did_break_block(on(Self::count));
        api.chat_commands()
            .create_with_name("broken")
            .with_description("How many blocks were broken")
            .requires_privilege("chat")
            .handle_with(on(Self::report));
    }
}

impl Tour {
    fn count(&self, _player: IServerPlayer, _old_block: i32, _selection: BlockSelection) {
        self.broken.set(self.broken.get() + 1);
    }

    fn report(&self, _call: TextCommandCallingArgs) -> TextCommandResult {
        TextCommandResult::success_with(&format!("{} blocks", self.broken.get()), null)
    }
}
```

- Methods in the `#[class]` block that take `&self` override the C# member of the same name. Helpers go in a plain `impl` block.
- They take `&self` because the game calls back into objects while they run. Keep changing state in `Cell` or `RefCell`.
- `on(Self::method)` turns a method into a closure for any event or callback. An ordinary closure works too.

## Finding things in the API

The API is the game's own, so the [official API docs](https://apidocs.vintagestory.at/) and C# tutorials apply. `just docs-open` builds the Rust reference, with the game's documentation on every item.

| C# | Rust |
|---|---|
| `Vintagestory.API.Common.Block` | `vsferris::api::common::Block` (common ones are in the prelude) |
| `Vintagestory.GameContent.ItemSpear` | `vsferris::game_content::ItemSpear` |
| `entity.WatchedAttributes` | `entity.watched_attributes()` |
| `health.Health = 5` | `health.set_health(5.0)` |
| `EnumDamageSource.Internal` | `EnumDamageSource::Internal` |
| `GlobalConstants.GeneralChatGroup` | `GlobalConstants::general_chat_group()` |
| `api.Event.PlayerJoin += OnJoin` | `api.event().on_player_join(on(Self::on_join))` |
| `new ItemStack(item, 3)` | `ItemStack::new_with_by_item(&item, 3)` |
| `null` | `null`, or `None` |
| `x is EntityPlayer` / `x as EntityPlayer` | `x.is::<EntityPlayer>()` / `x.cast::<EntityPlayer>()` |
| `entity.GetBehavior<EntityBehaviorHealth>()` | `entity.get_behavior_as::<EntityBehaviorHealth>()` |
| `List<T>`, `Dictionary<K, V>` | `List<T>`, `Map<K, V>`, or a slice or `Vec` as an argument |

**Overloads** get distinct names. The one with fewest parameters keeps the plain name; the others add what differs: `set_block`, `set_block_with_layer`, `set_pos_of_vec3d`. Parameters with C# defaults give a short form and a `_with` form that takes them all. Your editor's completion is the quickest way to find the one you want.

**Objects** are handles: cloning one is cheap and refers to the same C# object. `Vec3d`, `Vec3f`, `Vec3i` and `BlockPos` are plain Rust values.

## Deriving from game classes

Any overridable class: behaviors, blocks, items, block entities, entities, AI tasks, GUI dialogs, renderers. Register it with the game exactly where C# would.

```rust,ignore
api.register_item_class("Horn", &class_of::<Horn>());
api.register_entity_behavior_class("Morale", &class_of::<Morale>());
api.register_block_entity_class("Watchfire", &class_of::<Watchfire>());
AiTaskRegistry::register::<Stalk>("stalk");
```

- Declare `this: &Base` as the first argument to receive the C# object, or leave it out.
- `this.base().method(..)` calls what you override.
- `fn new(..)` receives the constructor's arguments; without it the type implements `Default`.
- `#[vsferris::implements(IRenderer)]` adds an interface.
- `object.rust_state::<T>()` gets your Rust value back from a game object.

### An entity behavior

```rust
#[derive(Default)]
struct Morale {
    fear: Cell<f32>,
}

#[vsferris::class(EntityBehavior)]
impl Morale {
    fn property_name(&self) -> String {
        "Morale".to_owned()
    }

    fn on_game_tick(&self, delta_time: f32) {
        self.fear.set((self.fear.get() - delta_time / 30.0).max(0.0));
    }

    fn on_entity_receive_damage(&self, _source: Option<DamageSource>, damage: &mut f32) {
        *damage *= 1.0 + self.fear.get();
    }
}
```

```rust,ignore
let morale = entity
    .get_behavior("Morale")
    .and_then(|behavior| behavior.rust_state::<Morale>());
```

Entities get behaviors in `server.behaviors` of the entity JSON, or through a JSON patch. **Order matters:** to alter damage, put yours before `health`.

### An AI task

Add it to an entity's `taskai` behavior: `{ "code": "stalk", "priority": 2 }` under `aitasks`.

```rust
#[derive(Default)]
struct Stalk {
    cooldown: Cell<f32>,
}

#[vsferris::class(AiTaskBase)]
impl Stalk {
    fn should_execute(&self, this: &AiTaskBase) -> bool {
        prey(this).is_some()
    }

    fn continue_execute(&self, this: &AiTaskBase, delta_time: f32) -> bool {
        let (Some(prey), Some(path)) = (prey(this), this.path_traverser()) else {
            return false;
        };
        self.cooldown.set(self.cooldown.get() - delta_time);
        if self.cooldown.get() <= 0.0 {
            self.cooldown.set(1.0);
            path.navigate_to(prey.pos().xyz(), 0.02, || {}, || {});
        }
        true
    }
}
```

The game only runs AI for creatures near a player.

## Keeping data

```rust,ignore
use vsferris::storage;

storage::save("broken", &count);                 // in the save game, any serde type
let count: u32 = storage::load("broken").unwrap_or_default();
storage::save_config("mymod.json", &settings);   // in ModConfig
let settings: Option<Settings> = storage::load_config("mymod.json");
```

Data-driven content lives in assets, which any other mod or patch can extend:

```rust,ignore
for (file, quest) in storage::load_assets::<Quest>(&api, "config/tour/quests/") { .. }
let attributes: Option<Smithing> = block.attributes().and_then(|json| json.to());
```

## Server and client

```rust,ignore
const WARNINGS: Channel<Warning> = Channel::new("tour:warnings");

// start:              WARNINGS.register(&api);
// start_client_side:  WARNINGS.on_server_message(&api, |warning| ..);
// on the server:      WARNINGS.send_to(&player, &Warning { distance: 4.0 });
```

`serde` with the `derive` feature must be a dependency of your mod. In single player both sides run in the same Rust instance; on a server they do not.

## Screens and keys

A dialog or HUD derives from `GuiDialog` or `HudElement` and builds itself with the game's composer; see `Compass` in the tour. Keys are registered as in C#:

```rust,ignore
api.input().register_hot_key("compass", "Show the compass", GlKeys::K);
api.input().set_hot_key_handler("compass", move |_| hud.try_open());
```

## When nothing else will do

**Reflection** reaches anything the typed API cannot, including private members:

```rust,ignore
entity.get_dynamic("secretField").and_then(|value| value.unbox::<f32>());
object.call_dynamic("Method", &["text".into()]);
Type::named("Some.Mod.Type").and_then(|class| class.construct(&[]));
```

This is also how you talk to another mod, such as a race or armour mod, without depending on it at build time.

**Harmony** changes what existing methods do:

```rust,ignore
patch::method("Vintagestory.API.Common.EntityAgent", "ReceiveDamage").prefix(|call| {
    let who = call.instance();
    true // false skips the original
});
```

## Rules of the sandbox

- No threads, files or sockets from Rust. Use storage, assets and the API.
- Crates that are pure Rust and need no operating system work.
- One lock guards your mod: calls from the game's other threads wait their turn.
- A panic is logged and contained, and the game carries on with the base behaviour. State may be left half updated.
- Borrowing a `RefCell` across a call into the game can panic if the game calls you back. Take what you need, drop the borrow, then call.

## Testing your logic

Mods also build natively, so functions that do not touch the game can be unit tested with `cargo test`. Calling the game from a test panics.

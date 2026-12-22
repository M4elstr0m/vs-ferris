# Writing a mod

Every snippet here comes from [`examples/tour`](../examples/tour/src/lib.rs), which `just lint` compiles.

## Start

```bash
vsferris doctor
vsferris new mymod
cd mymod
vsferris test
vsferris install
```

`vsferris new <folder>` creates a folder; `vsferris init [folder]` sets up the current one (or the one given), keeps the files already there, and takes `--id` when the folder's name should not be the mod id. Both write a hello world: a greeting for whoever joins, a `/hello` command and its strings in `assets/<modid>/lang/en.json`.

A project is laid out like any Vintage Story mod:

```
mymod/
  modinfo.json    required; "modid" is lowercase letters and digits
  modicon.png     optional
  assets/         JSON, textures, shapes, sounds, lang files, exactly as in any mod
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
| `new ItemStack(item, 3)` | `ItemStack::new_with_item_and_stacksize(&item, 3)` |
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
api.register_block_entity_class("Borrowck", &class_of::<Borrowck>());
AiTaskRegistry::register::<Stalk>("stalk");
```

- Declare `this: &Base` as the first argument to receive the C# object, or leave it out.
- `this.base().method(..)` calls what you override.
- `fn new(..)` receives the constructor's arguments; without it the type implements `Default`.
- `#[vsferris::implements(IRenderer)]` adds an interface.
- `object.rust_state::<T>()` gets your Rust value back from a game object.
- A constructor that takes a callback takes a closure: a `GuiElementSwitch` of yours is made with `Toggle.instantiate(api, |on| .., Some(bounds), 30.0, 4.0)`. `vsferris::delegates` turns a closure into a C# delegate for reflection.
- Types that C# chooses by generic parameter accept your classes: `maps.register_map_layer::<Realms>("realms", 0.6)`.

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

## Heavy work

A long path search or a simulation on the game's thread makes the server stutter. `background` runs a plain function on another core and hands the result back on the main thread:

```rust
let world = api.world();
background(api, costs, cheapest, move |total| {
    info!("the route costs {total}, on day {}", world.calendar().total_days());
});
```

The function captures nothing and cannot touch the game: read what it needs first, pass it in (any `serde` type), and act on the world when it is done. Several jobs run at once, on up to half of the machine's cores.

## Other mods

Put a mod's zip (or DLL) in a `libs/` folder of your project and its whole public API is typed Rust under `vsferris::mods`, exactly like the game's: call it, derive from its classes, subscribe to its events.

```rust,ignore
// libs/otherlib_1.0.0.zip
use vsferris::mods::otherlib::{Race, Races};

#[derive(Default)]
struct Crab;

#[vsferris::class(Race)]
impl Crab {
    fn strength(&self, level: i32) -> i32 {
        level * 7
    }
}

Races::register(&Crab.instantiate("crab".to_owned()));
```

Also name the mod under `dependencies` in your `modinfo.json`, so that the game loads it first. `vsferris build` finds `libs/` by itself; so that your editor does too, add to `.cargo/config.toml`:

```toml
[env]
VSFERRIS_BIND = { value = "libs", relative = true }
```

## Arrays

Where C# fills an array you pass, pass it `&mut`: `Races::fill(&mut values)`. A shared one (`&values`, `&[1.0, 2.0]`) is only copied in.

## When something fails

A game call that throws is logged and answers with a default; a panic ends the callback. To find out and carry on:

```rust
let outcome = try_call(|| {
    api.mod_loader()
        .get_mod_system("Other.ModSystem")
        .and_then(|system| system.call_dynamic("Greet", &["hello".into()]))
});
if let Err(error) = outcome {
    warn!("the other mod refused: {error}");
}
```

## When nothing else will do

**Reflection** reaches anything the typed API cannot, including private members:

```rust,ignore
entity.get_dynamic("secretField").and_then(|value| value.unbox::<f32>());
object.call_dynamic("Method", &["text".into()]);
Type::named("Some.Mod.Type").and_then(|class| class.construct(&[]));
```

This is also how you talk to a mod that may or may not be installed. For one you depend on, see "Other mods" above.

**Harmony** changes what existing methods do:

```rust,ignore
patch::method("Vintagestory.API.Common.EntityAgent", "ReceiveDamage").prefix(|call| {
    let who = call.instance();
    true // false skips the original
});
patch::constructor("Vintagestory.API.Common.DamageSource").postfix(|call| ..);
```

`finalizer` runs even when the method threw, and may swallow or replace the exception. `transpiler` receives Harmony's `CodeInstruction` list and edits it.

## Generics, pointers and the rest of C#

A generic type or method takes its type from Rust:

```rust
let seen = FastSmallDictionary::<String, i32>::new(4);
seen.add_with_key_value(&"bug".to_owned(), &3);
let sorted = ArrayExtensions::contains_as(&[1, 2, 3], &2);
```

These go through reflection, so a call costs about 80 ns instead of a few, and a type the game does not accept is reported when the call runs.

- A generic virtual method is overridden with its type argument as a `Type`: answer only for the types you mean to, because the game asks too.
- C# pointers and `IntPtr` are `NativePtr`. `NativeBuffer` is native memory of your own to lend to a call. Reading and writing through a pointer is `unsafe`, as it is in C#.
- Codes compare with text (`stack_code == "game:stick"`), enums print their names, lists work in `for` loops, and a command handler may answer `"done".into()`.

## The standard library

Mods compile for `wasm32-wasip1`, and the host answers what it asks of an operating system:

```rust
let folder = std::path::PathBuf::from(api.get_or_create_data_path("tour"));
std::fs::write(folder.join("ledger.txt"), "opened\n")?;
```

`std::fs`, `std::time`, `std::thread::sleep`, `std::env::var`, `println!` and `eprintln!` (to the game's log) behave as their .NET counterparts do, with the game's own rights: a mod can touch any file the game can. Crates that stick to these work.

`std::thread::spawn` and `std::net` do not: use `background` for work on other cores, and reflection for .NET's networking.

## Rules to know

- One lock guards your mod: calls from the game's other threads wait their turn.
- A panic is logged and contained, and the game carries on with the base behaviour. State may be left half updated.
- Borrowing a `RefCell` across a call into the game can panic if the game calls you back. Take what you need, drop the borrow, then call.

## Testing

Functions that do not touch the game can be unit tested with `cargo test`. For the rest, mark a function `#[vsferris::test]` and run `vsferris test`: a headless server loads the mod into a flat world, runs each test there and reports.

```rust,ignore
#[vsferris::test]
async fn a_player_blows_it_and_creatures_hear(test: Test) {
    let player = test.join("Ferris").await;
    let world = test.api().world();
    player.hold(&world.item_stack("conch:conch", 1).expect("the conch"));
    let listener = world
        .spawn_creature("game:drifter-normal", player.position() + Vec3d::new(6.0, 0.0, 0.0))
        .expect("a drifter");

    player.use_item().await;

    assert!(listener.watched_attributes().get_bool("conch:heard"));
}
```

A test is a function of nothing, an `ICoreServerAPI` or a [`Test`](#waiting), `async` if it needs to wait. It fails when it panics, returns an `Err`, lets a call into the game throw outside `try_call`, or runs past its time limit: 30 seconds, or what `#[vsferris::test(timeout = 60)]` says. Errors logged outside the tests, such as a broken asset, fail the run too.

### Waiting

The server keeps ticking while a test waits, so that timers fire, block entities update and creatures think.

| Call | Waits for |
|---|---|
| `test.wait(Duration::from_secs(2)).await` | time to pass |
| `test.ticks(20).await` | that many ticks |
| `test.until(\|\| bug.alive()).await` | a condition, looked at once a tick |

### Players

`test.join("Ferris").await` connects a player to the server, in survival mode, standing at `test.origin()`. It speaks the game's own protocol over the network, as a person's game does, so your mod cannot tell the difference on the server.

| Call | Does |
|---|---|
| `say("/greet")`, `hears("Hello")`, `heard()` | chat and commands, and what comes back |
| `hold(&stack)`, `select_slot(2)` | what is in hand |
| `use_item()`, `use_item_on(at)`, `use_item_for(time)` | right-click with it |
| `place_block(at)`, `break_block(at)`, `use_block(at)` | blocks |
| `attack(&entity)`, `interact(&entity)` | creatures within reach |
| `send(CHANNEL, &message)`, `receive(CHANNEL)` | your mod's network channels |
| `move_to(position)`, `respawn()`, `leave()` | coming and going |
| `server()`, `entity()`, `position()` | the player as the server has it |

Each action returns once the server has handled it. A creature only thinks with a player near, so join one before expecting it to act.

### What a test cannot see

A player of a test is not the game. Screens, the HUD, hot keys, rendering, sound and the client half of your mod do not run: `send` stands in for what your client code would send. Moving is a teleport, and breaking a block takes no mining time.

### Running them

| Command | Does |
|---|---|
| `vsferris test` | builds, starts one server, runs every test |
| `vsferris test --filter conch` | only tests with `conch` in their name |
| `vsferris test --isolated` | a fresh server and world for each test |
| `vsferris test --standard-world` | ordinary world generation instead of flat |
| `vsferris test --verbose` | everything the server says |

Tests run one at a time and share the server and its world unless `--isolated`. Each gets ground of its own at `test.origin()`, for the first 49. When a test ends its players leave and creatures and dropped items are removed; blocks and whatever your mod keeps in memory or in the save stay. Test builds are kept out of `dist/`, and a shipped mod holds no tests.

The test server does not check who players are, so that test players can join without accounts. It listens on `127.0.0.1` only and is thrown away afterwards.

## While working

| Command | Does |
|---|---|
| `vsferris server --watch` | a local server that rebuilds and restarts when a file changes; what you type goes to its console |
| `vsferris client --world trial` | starts the game with the mod and opens that world, creating it in creative mode |
| `vsferris doctor` | checks the game, .NET and the Rust target |

The compiled API is shared by all your mods, in `~/.cache/vsferris` (safe to delete), so only the first one takes long.

## Shortcuts

The API keeps the game's names. A few everyday things have short forms:

| Short | For |
|---|---|
| `stack.code()` | the `"game:stick"` of an `ItemStack` |
| `world.item_stack("game:stick", 4)` | a stack of an item or block by code |
| `world.spawn_creature("game:drifter-normal", at)` | creating, placing and spawning an entity |
| `world.drop_stack(&stack, at)`, `world.sound_at(sound, at)` | dropping and sounding |
| `player.tell("..")`, `player.give(&stack)`, `player.held_stack()` | chat and inventory |
| `storage::config_or_default("mymod.json")` | settings, written out for players the first time |
| `Panel::new("mymod:x").title("..").text("..").button("..", ..)` | a simple dialog or HUD |

## Complete examples

[`conch`](../examples/conch) is an item, [`borrowck`](../examples/borrowck) a block with a block entity, [`ferris`](../examples/ferris) a creature with AI and [`bugtracker`](../examples/bugtracker) a screen with networking. Each has its assets and end to end tests.

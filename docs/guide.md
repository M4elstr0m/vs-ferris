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

`vsferris new <folder>` creates a folder; `vsferris init [folder]` sets up the current one, or the one given, creating it if needed, keeps the files already there, and takes `--id` when the folder's name should not be the mod id. As `cargo new` does, both start a git repository unless the folder is already in one. Both ask what to start with, showing each template's code (arrows or a number, then Enter), or take `--template`:

| Template | What it writes |
|---|---|
| `hello` | a greeting for whoever joins and a `/hello` command |
| `item` | an item with code of its own |
| `block` | a block that counts and remembers |
| `creature` | a creature with a behavior |
| `screen` | a screen with a button, and the server behind it |

Each comes with its assets and a test that passes, and a `CLAUDE.md` with what an assistant such as Claude Code needs to write the mod.

A new mod is pinned to the API your `vsferris` was built with, so it keeps building while vs-ferris changes. After `vsferris upgrade`, `vsferris check` in an older mod prints the line to change in its `Cargo.toml` to move it.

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

A mod is made of functions the game calls. Mark one and it is called: nothing is registered by hand.

```rust
use vsferris::prelude::*;

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("welcome", player.name()));
}

#[vsferris::command("where", "where-cmd-desc")]
fn whereabouts(caller: ServerPlayer) -> String {
    match caller.entity() {
        Some(entity) => format!("{:?}", entity.pos().xyz()),
        None => "nowhere".into(),
    }
}

#[vsferris::every(30s)]
fn heartbeat() {
    debug!("still here");
}
```

`t!("welcome", name)` is the text `welcome` of your mod's `assets/<modid>/lang/en.json`, with `{0}` filled in.

## Events

In an editor with rust-analyzer, the names complete inside `#[vsferris::on(..)]`, and hovering one shows what it does and what the handler takes.

`#[on(event)]` takes the name of one of `api.event()`'s events without its `on_`, such as `block_placed`, `entity_death` or `save_game_loaded`. It is a server event unless written `client::level_finalize`. The arguments are those the event gives, and a wrong list is a compile error that shows the right one.

The moments of a player joining are:

| Event | When | The game's name |
|---|---|---|
| `player_first_join` | the first time ever on this world | `PlayerCreate` |
| `player_connecting` | connecting, not yet in the world | `PlayerJoin` |
| `player_loaded` | in the world, loading done on the server | `PlayerNowPlaying` |
| `player_ready` | the client says it is ready | `PlayerReady` |

`api.event().on_player_loaded(closure)` still works when a subscription depends on something known only while running.

## Commands

The parameters of a `#[command]` are what the player types:

| Parameter | The player types |
|---|---|
| `String` | a word; all that is left when the parameter is named `rest` |
| `i32`, `i64`, `f32`, `f64`, `bool` | a value of that kind |
| `Option<..>` of one of those | the same, or nothing |

A `ServerPlayer` is whoever typed it, and a `TextCommandCallingArgs` the whole call. The answer is a `String`, a `Result<String, String>` whose error shows as a failure, a `TextCommandResult`, or nothing. The privilege is `chat` unless `privilege = ".."` says otherwise, and the description is a key of the language file, never the text itself.

## State

What a mod keeps lives in a type that derives from the game's `ModSystem`. Its methods take the same attributes, with `&self`.

```rust
#[derive(Default, Saved)]
struct Tour {
    broken: Cell<u32>,
}

#[vsferris::class(ModSystem)]
impl Tour {
    #[on(block_broken)]
    fn count(&self, _player: ServerPlayer, _old_block: i32, _selection: BlockSelection) {
        self.broken.set(self.broken.get() + 1);
    }

    #[command("broken", "broken-cmd-desc")]
    fn report(&self) -> String {
        t!("broken", self.broken.get())
    }
}
```

`#[derive(Saved)]` keeps the fields in the save: of a `ModSystem` with the world, of a `BlockEntity` with its block, of an `EntityBehavior` with its entity. Each field is a `Cell` or a `RefCell`, saved under its own name; `#[saved(skip)]` leaves one out. Numbers, `bool` and `String` are the game's own attributes; other `serde` types are saved as JSON. Methods take `&self` because the game calls back into objects while they run.

- Methods in a `#[class]` block that take `&self` override the member of the game's of the same name. A name the class does not have is an error.
- Your own methods go in a plain `impl` block, or in the same one marked `#[helper]`.
- `api.system::<Tour>()` gets your mod system from anywhere.

## Finding things in the API

The API is the game's own, so the [official API docs](https://apidocs.vintagestory.at/) and C# tutorials apply. `just docs-open` builds the Rust reference, with the game's documentation on every item.

Each item shows the C# it stands for and, for the API assembly, links its page in the official docs. In a mod's folder, `vsferris api OnBlockInteractStart` searches the same from a terminal.

In a terminal, `api` and `guide` open a viewer: type to search, the arrows choose, Tab reads the text, Enter prints it and leaves, Esc leaves. With `--print`, or when the output goes to a pipe or a script, they print plain text instead. `NO_COLOR` turns the colours off.

Names are Rust's: no `I` or `Enum` prefix, no `get_` on a getter, words written out. Every renamed item can still be searched by the game's name.

| C# | Rust |
|---|---|
| `Vintagestory.API.Common.Block` | `vsferris::api::common::Block` (common ones are in the prelude) |
| `ICoreAPI`, `ICoreServerAPI`, `IWorldAccessor` | `Api`, `ServerApi`, `World` |
| `Vintagestory.GameContent.ItemSpear` | `vsferris::game_content::ItemSpear` |
| `entity.WatchedAttributes` | `entity.watched_attributes()` |
| `health.Health = 5` | `health.set_health(5.0)` |
| `EnumDamageSource.Internal` | `EnumDamageSource::Internal` |
| `GlobalConstants.GeneralChatGroup` | `GlobalConstants::general_chat_group()` |
| `api.Event.PlayerNowPlaying += OnJoin` | `#[on(player_loaded)]` |
| `new ItemStack(item, 3)` | `ItemStack::new_with_item_and_stacksize(&item, 3)` |
| `null` | `null`, or `None` |
| `x is EntityPlayer` / `x as EntityPlayer` | `x.is::<EntityPlayer>()` / `x.cast::<EntityPlayer>()` |
| `entity.GetBehavior<EntityBehaviorHealth>()` | `entity.behavior_as::<EntityBehaviorHealth>()` |
| `List<T>`, `Dictionary<K, V>` | `List<T>`, `Map<K, V>`, or a slice or `Vec` as an argument |

**Overloads** get distinct names. The one with fewest parameters keeps the plain name; the others add what differs: `set_block`, `set_block_with_layer`. Parameters with C# defaults give a short form and a `_with` form that takes them all. Your editor's completion is the quickest way to find the one you want.

**Objects** are handles: cloning one is cheap and refers to the same C# object. `Vec3d`, `Vec3f`, `Vec3i` and `BlockPos` are plain Rust values.

## Deriving from game classes

In an editor with rust-analyzer, the class names complete inside `#[vsferris::class(..)]`, hovering one lists every method you can write, inherited ones included, with when the game calls it, and typing `fn` inside the block offers them and writes their parameters. `#[vsferris::implements(..)]` does the same for interfaces.

Any overridable class: behaviors, blocks, items, block entities, entities, AI tasks, GUI dialogs, renderers. The mod registers each with the game under its type's name, which is what the JSON asset says; `#[vsferris::class(Base, name = "other")]` picks another.

- Declare `this: &Base` as the first argument to receive the C# object, or leave it out.
- An override takes the parameters it uses, by the names the game gives them (`first_event`, `handling`), or all of them in order under any names.
- A type that overrides nothing carries the attribute itself: `#[vsferris::class(BlockEntity)] struct Counter { .. }`.
- `this.base().method(..)` calls what you override.
- `fn new(..)` receives the constructor's arguments; without it the type implements `Default`.
- `#[vsferris::implements(Renderer)]` adds an interface.
- Your Rust value from a game object: `Morale::of(&behavior)`, `world.block_entity::<Campfire>(at)`.
- A constructor that takes a callback takes a closure: a `GuiElementSwitch` of yours is made with `Toggle.instantiate(api, |on| .., Some(bounds), 30.0, 4.0)`. `vsferris::delegates` turns a closure into a C# delegate for reflection.
- Types that C# chooses by generic parameter accept your classes: `maps.register_map_layer::<Realms>("realms", 0.6)`.

### An entity behavior

```rust
#[derive(Default, Saved)]
struct Morale {
    fear: Cell<f32>,
}

#[vsferris::class(EntityBehavior)]
impl Morale {
    fn on_game_tick(&self, delta_time: f32) {
        self.fear
            .set((self.fear.get() - delta_time / 30.0).max(0.0));
    }

    fn on_entity_receive_damage(&self, damage: &mut f32) {
        *damage *= 1.0 + self.fear.get();
    }

    #[helper]
    fn frighten(&self) {
        self.fear.set(1.0);
    }
}
```

Entities get behaviors in `server.behaviors` of the entity JSON (`{ "code": "Morale" }`), or through a JSON patch. **Order matters:** to alter damage, put yours before `health`.

### A block entity

```rust
#[derive(Default, Saved)]
struct Campfire {
    most_seen: Cell<i32>,
}

#[vsferris::class(BlockEntity)]
impl Campfire {
    #[every(1s)]
    fn watch(&self, this: &BlockEntity) {
        let near = this
            .api()
            .world()
            .entities_around(this.pos().center(), 16.0, 8.0)
            .len();
        if near as i32 > self.most_seen.get() {
            self.most_seen.set(near as i32);
            this.mark_dirty();
        }
    }
}
```

The block's JSON says `"entityClass": "Campfire"`. `#[every]` runs on the server for as long as the block entity is loaded.

### An AI task

Add it to an entity's `taskai` behavior: `{ "code": "stalk", "priority": 2 }` under `aitasks`.

```rust
#[derive(Default)]
struct Stalk {
    cooldown: Cell<f32>,
}

#[vsferris::class(AiTaskBase, name = "stalk")]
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

A struct marked `#[vsferris::message]` travels between them, on a channel of its own that both sides register.

```rust
#[vsferris::message]
struct LookAround {}

#[vsferris::message]
struct Warning {
    distance: f64,
}

#[vsferris::on_message]
fn look_around(player: ServerPlayer, _request: LookAround) {
    Warning { distance: 4.0 }.send_to(&player);
}
```

A handler with a `ServerPlayer` receives what clients send the server; one with the message alone, what the server sends a client. `send_to_server()`, `send_to(&player)` and `broadcast()` send. `vsferris::network::Channel` declares a channel by hand when a name of your choosing matters.

In single player both sides run in the same Rust instance; on a server they do not.

## Sounds and music

A sound is an `.ogg` file in your assets, named without the folder's `assets/<modid>/` part or the extension. Play it where it happens:

| Where | Method of `World` |
|---|---|
| at a point | `play_sound_at_xyz(sound, x, y, z)` |
| at a block | `play_sound_at_block(sound, &pos, 0.0)` |
| from an entity | `play_sound_at_entity(sound, &entity)` |
| where a player is | `play_sound_at_player(sound, &player)` |
| for one player only | `play_sound_for(sound, &player)` |

The forms ending in `_with` or `_pitched` also take the pitch, range and volume.

Music is for the client. A track lives in `assets/<modid>/music/`, and `play_track("mymod:battle", priority, SoundType::Music)` starts it. It replaces a track of a lower priority, the game's own included, and answers `None` while a higher one plays. A track plays once: to loop it, start it again when it is no longer active. It is loaded in the background, so give it a few seconds before judging that.

## Screens and keys

A screen is a type and what it shows. `#[vsferris::screen]` writes the dialog.

```rust
#[derive(Default)]
struct Journal {
    lines: RefCell<Vec<String>>,
}

#[vsferris::screen(key = J, name = "hotkey-journal")]
impl Journal {
    fn view(&self) -> Panel {
        let mut panel = Panel::new().title(t!("journal-title"));
        for line in self.lines.borrow().iter() {
            panel = panel.text(line.clone());
        }
        panel
            .button(t!("journal-ask"), || LookAround {}.send_to_server())
            .button(t!("journal-close"), Self::close)
    }
}

#[vsferris::on_message]
fn warned(warning: Warning) {
    let line = t!("journal-warning", warning.distance.round());
    Journal::update(|journal| journal.lines.borrow_mut().push(line));
}
```

`key` opens and closes it, and `name` is what the controls settings call that key. `opened` and `closed` may be written beside `view`. From anywhere on the client, `Journal::open()`, `close()`, `toggle()`, `is_open()` and `update(..)`, which redraws.

A `Panel` is text and buttons. For anything finer, derive from `GuiDialog` or `HudElement` and build it with the game's composer, as in C#; see `Compass` in the tour. Keys are then registered by hand:

```rust,ignore
api.input().register_hot_key("compass", &t!("hotkey-compass"), GlKeys::K);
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

### The game's own libraries

`libs/` takes any DLL, so what the game ships in its `Lib` folder is bound the same way: copy in `OpenTK.Graphics.dll` (OpenGL), `OpenTK.Audio.OpenAL.dll`, `OpenTK.Windowing.GraphicsLibraryFramework.dll` (GLFW), `Microsoft.Data.Sqlite.dll`, `protobuf-net.dll` or `0Harmony.dll`. Nothing goes under `dependencies`, since the game already loads them. Copy only what you use: binding all six takes the first build to about a minute and a half.

```rust,ignore
use vsferris::mods::microsoft_data_sqlite::microsoft::data::sqlite::SqliteConnection;

let database = SqliteConnection::new_with_connection_string("Data Source=:memory:");
database.open();
```

A colour, a rectangle or another struct that is not a position or a vector is an object here, so the overload that takes numbers is often the handy one (`Gl::clear_color_with_red_green(r, g, b, a)`). OpenGL only answers on the client's main thread, as in C#.

## Libraries for other mods

A mod can offer functions and events to other mods, C# ones included. Mark a free function `#[vsferris::export]`:

```rust,ignore
thread_local! {
    static CRABS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Puts a crab in the pool and says how many live there.
#[vsferris::export]
fn add_crab(name: &str) -> i32 {
    CRABS.with_borrow_mut(|crabs| {
        crabs.push(name.to_owned());
        crabs.len() as i32
    })
}
```

The built DLL then has `public static int AddCrab(string name)`, with the doc comment, in a class named after the mod id. A C# mod references the DLL from your zip, names your mod under `dependencies`, and calls it:

```csharp
int living = VsFerris.rockpool.RockpoolApi.AddCrab("Ferris");
```

Numbers, `bool`, text, game objects and enums, positions and vectors, `Option`s of them and `Vec`s of numbers or text cross. A `Result`'s error, or a panic, reaches the caller as an `InvalidOperationException`. The `vsferris::exports` module has the table. Call from `StartServerSide`, `StartClientSide` or later.

### Events

An export is a call into your mod. For your mod to tell others that something happened, mark a struct `#[vsferris::event]` and `fire()` it:

```rust,ignore
/// A crab arrived in the pool.
#[vsferris::event]
struct CrabAdded {
    name: String,
    total: i32,
}

CrabAdded { name, total }.fire();
```

C# sees an ordinary event, and names the values as the fields:

```csharp
VsFerris.rockpool.RockpoolApi.CrabAdded += (name, total) => { /* .. */ };
```

Every subscriber runs before `fire` returns, and may call back into your mod, so let go of any `RefCell` borrow first. They only listen: they cannot change or cancel anything. Inside your own mod you need no event, just call a function.

### From another Rust mod

It puts your zip in its `libs/` and uses the same class:

```rust,ignore
use vsferris::mods::rockpool::vs_ferris::rockpool::RockpoolApi;

RockpoolApi::add_crab("Corro");
```

It sees the C# signatures as it does any mod's, so a text that may be null arrives empty, and a position that may be null fails the call.

Your `#[class]` types are public C# classes too, in `VsFerris.<modid>.Classes`: any mod's JSON can name them.

## Arrays

Where C# fills an array you pass, pass it `&mut`: `Races::fill(&mut values)`. A shared one (`&values`, `&[1.0, 2.0]`) is only copied in.

## When something fails

A game call that throws is logged and answers with a default; a panic ends the callback. To find out and carry on:

```rust
let outcome = try_call(|| {
    api.mod_loader()
        .mod_system("Other.ModSystem")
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

### Maps and sets

`HashMap` and `HashSet` work as in any Rust program. Their hash is slow on purpose, so that someone choosing the keys cannot make them all land in the same place and stall your server. Where nobody can choose them, `FastMap` and `FastSet` are the same types with a cheap hash, at less than half the time per lookup:

```rust
let mut hits: FastMap<i64, u32> = FastMap::default();
*hits.entry(entity.entity_id()).or_default() += 1;

let mut visited: FastSet<BlockPos> = FastSet::default();
visited.insert(BlockPos::new(1, 2, 3));
```

| Keys | Use |
|---|---|
| Entity ids, block positions, codes from your own files | `FastMap`, `FastSet` |
| Chat words, command arguments, names players give things, anything a client sends | `HashMap`, `HashSet` |
| A dictionary or set the game reads or writes | `Map`, `Set`, which are the C# ones |

`FastMap` and `FastSet` are made with `default()`, not `new()`. Like any Rust map they do not keep an order; `BTreeMap` keeps keys sorted.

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

A test is a function of nothing, a `ServerApi` or a [`Test`](#waiting), `async` if it needs to wait. It fails when it panics, returns an `Err`, lets a call into the game throw outside `try_call`, or runs past its time limit: 30 seconds, or what `#[vsferris::test(timeout = 60)]` says. Errors logged outside the tests, such as a broken asset, fail the run too.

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
| `send(&message)`, `receive::<Reply>()` | your mod's messages |
| `move_to(position)`, `respawn()`, `leave()` | coming and going |
| `server()`, `entity()`, `position()` | the player as the server has it |

Each action returns once the server has handled it. A creature only thinks with a player near, so join one before expecting it to act.

### What a test cannot see

A player of a test is not the game. Screens, the HUD, hot keys, rendering, sound and the client half of your mod do not run: `send` stands in for what your client code would send. Moving is a teleport, and breaking a block takes no mining time.

### Running them

| Command | Does |
|---|---|
| `vsferris test` | builds, starts one server, runs every test |
| `vsferris test conch` | only tests with `conch` in their name |
| `vsferris test --mod path` | the tests of the mod in `path`; repeat for several |
| `vsferris test --isolated` | a fresh server and world for each test |
| `vsferris test --standard-world` | ordinary world generation instead of flat |
| `vsferris test --verbose` | everything the server says |

Tests run one at a time and share the server and its world unless `--isolated`. Each gets ground of its own at `test.origin()`, for the first 49. When a test ends its players leave and creatures and dropped items are removed; blocks and whatever your mod keeps in memory or in the save stay. Test builds are kept out of `dist/`, and a shipped mod holds no tests.

The test server does not check who players are, so that test players can join without accounts. It listens on `127.0.0.1` only and is thrown away afterwards.

## While working

| Command | Does |
|---|---|
| `vsferris check` | errors only, without building the zip: the code, the overrides and the asset files |
| `vsferris serve` | a local server that rebuilds and restarts when a file changes (`--once` not to); what you type goes to its console |
| `vsferris play --world trial` | starts the game with the mod and opens that world, creating it in creative mode |
| `vsferris api <words>` | searches the API by Rust or C# name; a type's name alone shows the type |
| `vsferris guide [words]` | prints a section of this guide, or lists them |
| `vsferris doctor` | checks the game, .NET and the Rust target |

The compiled API is shared by all your mods, in `~/.cache/vsferris` (safe to delete), so only the first one takes long.

An editor with rust-analyzer (VS Code, VSCodium and others) needs no settings: open the mod's folder. The first time, it takes about half a minute to build the API. Keys given to `t!` and `#[command]` are checked each time a Rust file is saved, not while typing.

## After a game update

Update the game, then run:

```sh
vsferris check
```

Names stay: a method keeps its Rust name when the game adds overloads around it. What the update did remove or change is listed, with the game's own `[Obsolete]` message or the closest members:

```text
Vintage Story changed since this mod was last built: 1.22.7 then, 1.23.0 now.

Gone or changed (1):
  Races::negate  (C# Races.Negate(int[]))
      now: Races::negate  (C# Races.Negate(long[]))
```

The comparison is with `vsferris.lock`, which each `vsferris build` writes beside `Cargo.toml`: what the mod used of the game, and which version that was. Commit it, so that the list survives a fresh clone. Members reached by name at run time (`call_dynamic`, patches) are not in it.

## Shortcuts

A few everyday things have short forms:

| Short | For |
|---|---|
| `stack.code()` | the `"game:stick"` of an `ItemStack` |
| `world.item_stack("game:stick", 4)` | a stack of an item or block by code |
| `world.spawn_creature("game:drifter-normal", at)` | creating, placing and spawning an entity |
| `world.drop_stack(&stack, at)`, `world.sound_at(sound, at)` | dropping and sounding |
| `player.name()`, `player.tell("..")`, `player.give(&stack)`, `player.held_stack()` | the player, chat and inventory |
| `entity.matches("game:drifter-*")`, `entity.server_player()` | what an entity is |
| `storage::config_or_default("mymod.json")` | settings, written out for players the first time |

## Complete examples

[`conch`](../examples/conch) is an item, [`borrowck`](../examples/borrowck) a block with a block entity, [`ferris`](../examples/ferris) a creature with AI and [`bugtracker`](../examples/bugtracker) a screen with messages and saved state. Each has its assets and end to end tests.

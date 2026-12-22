# Plan: make vs-ferris obvious to a Rust developer

Status: waiting for your approval. No API or CLI code has been changed.

## What the audit found

I wrote eight small mods the way a Rust developer would guess the API, and compiled them. All eight failed. The errors, grouped:

| Guess | What happens today |
|---|---|
| `player.name()` | no such method (it is `player_name()`), and the compiler suggests `ne` |
| `player.send_message("hi")` | wants a chat group number and a chat type as well |
| `on_block_break` | no such method, no suggestion (it is `on_break_block`) |
| `&mut self` in an override | "types differ in mutability", pointing at the attribute |
| a wrong override signature | "this function takes 2 arguments but 7 arguments were supplied" |
| a helper method beside overrides | rejected |
| `commands.create("give5")`, `args[0]` | builder, argument parser objects, `Option` around things that are never missing |
| `creature.world()` in an AI task | `this.entity()` is an `Option` although a task always has one |
| a message struct | fails until the mod adds `serde` and derives two traits |
| `self.broken = storage::load(..)` | `Option`, `&self` and a separate save event, three things to learn |
| `GlKeys` | not in the prelude |

Also: every mod needs an empty struct just to register classes, class names are typed three times (`struct`, `register(..)`, JSON), three of the examples repeat `code.to_string().starts_with("game:drifter-")`, and translations need `Lang::get("modid:key", &[x.into()])`.

Smaller things: `new` suggests starting a server rather than running the test, and the generated API docs keep the game's C# wording (`sapi.Event..`), which I would leave as it is, with a name map at the top.

What already works well: a missing required method is reported clearly (but only by `build`, not by the editor), and failures are contained and logged.

## Before and after

### Hello world

Before (the template, without its test):

```rust
use vsferris::api::config::Lang;
use vsferris::prelude::*;

#[derive(Default)]
struct MyMod;

#[vsferris::class(ModSystem)]
impl MyMod {
    fn start_server_side(&self, api: ICoreServerAPI) {
        api.event().on_player_now_playing(on(Self::greet));
        api.chat_commands()
            .create_with_name("hello")
            .with_description(&Lang::get("mymod:command-hello", &[]))
            .requires_privilege("chat")
            .handle_with(on(Self::hello));
    }
}

impl MyMod {
    fn greet(&self, player: IServerPlayer) {
        let greeting = Lang::get("mymod:greeting", &[player.player_name().into()]);
        player.send_message(
            GlobalConstants::general_chat_group(),
            &greeting,
            EnumChatType::Notification,
        );
    }

    fn hello(&self, _: TextCommandCallingArgs) -> TextCommandResult {
        TextCommandResult::success_with(&Lang::get("mymod:hello-world", &[]), null)
    }
}
```

After:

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

### A block and its block entity (`borrowck`)

Before (the parts that change):

```rust
#[vsferris::class(ModSystem)]
impl BorrowckMod {
    fn start(&self, api: ICoreAPI) {
        api.register_block_class("Borrowck", &class_of::<Checker>());
        api.register_block_entity_class("Borrowck", &class_of::<Watch>());
    }
}

#[vsferris::class(BlockEntity)]
impl Watch {
    fn initialize(&self, this: &BlockEntity, api: ICoreAPI) {
        this.base().initialize(api.clone());
        if api.side() != EnumAppSide::Server {
            return;
        }
        let checker = this.clone();
        this.register_game_tick_listener(
            move |_| {
                if let Some(watch) = checker.rust_state::<Watch>() {
                    watch.look(&checker.api().world(), checker.pos().center());
                }
            },
            500,
        );
    }

    fn to_tree_attributes(&self, this: &BlockEntity, tree: Option<ITreeAttribute>) {
        this.base().to_tree_attributes(tree.clone());
        if let Some(tree) = tree {
            tree.set_int("most", self.most.get());
        }
    }

    fn from_tree_attributes(&self, this: &BlockEntity, tree: Option<ITreeAttribute>, world: IWorldAccessor) {
        this.base().from_tree_attributes(tree.clone(), world);
        if let Some(tree) = tree {
            self.most.set(tree.get_int("most"));
        }
    }
}

// and in the block:
let watch = selection
    .as_ref()
    .and_then(|at| world.block_accessor().get_block_entity(at.position()))
    .and_then(|entity| entity.rust_state::<Watch>());
```

After:

```rust
#[derive(Default, Saved)]
struct Watch {              // JSON: "entityClass": "Watch"
    most: Cell<i32>,
}

#[vsferris::class(BlockEntity)]
impl Watch {
    #[every(500ms)]
    fn look(&self, this: &BlockEntity) {
        let bugs = this.api().world()
            .entities_around(this.pos().center(), REACH, REACH)
            .iter()
            .filter(|entity| entity.alive() && entity.matches("game:drifter-*"))
            .count();
        self.most.set(self.most.get().max(bugs as i32));
    }
}

// and in the block:
let watch = selection.and_then(|at| world.block_entity::<Watch>(at.position()));
```

No mod system, no registration, no tree code. `Saved` writes each field under its own name, the same way the hand-written code did. The block's JSON becomes `"class": "Checker", "entityClass": "Watch"`, or keeps `Borrowck` with `name = "Borrowck"`.

### Messages (`bugtracker`)

Before:

```rust
const ASK: Channel<Ask> = Channel::new("bugtracker:ask");
const TALLY: Channel<Tally> = Channel::new("bugtracker:tally");

#[derive(Serialize, Deserialize)]
struct Ask;

#[derive(Serialize, Deserialize, Default, Clone, Copy)]
struct Tally { squashed: u32 }

// in start:             ASK.register(&api); TALLY.register(&api);
// in start_server_side: let tally = Rc::clone(&self.tally);
//                       ASK.on_client_message(&api, move |player, Ask| TALLY.send_to(&player, &tally.get()));
// on the client:        ASK.send_to_server(&Ask);
```

After:

```rust
#[vsferris::message]
struct Ask;

#[vsferris::message]
struct Tally { squashed: u32 }

#[vsferris::class(ModSystem)]
impl BugTracker {
    #[on_message]
    fn asked(&self, player: ServerPlayer, _: Ask) {
        Tally { squashed: self.squashed.get() }.send_to(&player);
    }
}

// on the client: Ask.send_to_server();
```

### State, typed commands and errors

```rust
#[derive(Default, Saved)]
struct Ledger {
    broken: Cell<u32>,            // kept with the world, no load or save calls
}

#[vsferris::class(ModSystem)]
impl Ledger {
    #[on(did_break_block)]
    fn count(&self, _: ServerPlayer, _: i32, _: BlockSelection) {
        self.broken.update(|n| n + 1);
    }

    #[command("give5", "Five of an item", privilege = "give")]
    fn give_five(&self, player: ServerPlayer, item: String) -> Result<String, String> {
        ..
    }
}
```

Errors, before and after. The signature message is real compiler output from a probe, shortened; a wrong event handler gives the same kind of message.

```
before: this function takes 2 arguments but 7 arguments were supplied
after:  expected fn pointer `fn(&Morale, Option<DamageSource>, &mut f32)`
           found fn item    `fn(&Morale, DamageSource, f32)`

before: types differ in mutability
after:  overrides take `&self`: the game calls back while they run. Keep changing state in `Cell` or `RefCell`.
```

## The changes

Cost "none" means nothing extra at run time.

| # | Change | Cost |
|---|---|---|
| 1 | `#[on(event)]` on free functions or mod methods; server events by default, `client::` for the others | none; one subscription at start |
| 2 | Helpers allowed beside overrides. A name close to an overridable one is still an error; other typos show as Rust's "never used" warning | none |
| 3 | Signature checks on overrides, and a message for `&mut self` | none; expanded only for methods you write |
| 4 | Classes register themselves under their type name (`name = ".."` to change it); behaviors get their property name too | none |
| 5 | `T::of(&object)`, `entity.behavior::<T>()`, `world.block_entity::<T>(pos)`, `api.system::<T>()` replace `rust_state` chains | none |
| 6 | `#[every(500ms)]` | same as today's tick listener |
| 7 | `#[derive(Saved)]` for block entities, entity behaviors and mod systems | numbers, strings and booleans: as hand-written. Other types go through JSON: not yet measured, I will report `just bench` numbers |
| 8 | `#[command]` with typed arguments | as the hand-written builder |
| 9 | `#[message]` types instead of declaring and registering channels; no `serde` dependency needed | as `Channel` today |
| 10 | `t!("key", args..)`, with the mod id added from `modinfo.json` | none |
| 11 | Naming, by generator rules: no `I` or `Enum` prefix, `API` becomes `Api`, no `get_` | none |
| 12 | Player events: `player_first_join`, `player_connecting`, `player_loaded`, `player_ready`; writing a game name gives "is called .. here" | none |
| 13 | Fewer needless `Option`s; `api.server()` for side checks; `entity.matches("game:drifter-*")`; `player.name()` | none |
| 14 | CLI: `serve` watches (`--once` not to), `play`, `new --template hello\|item\|block\|creature\|screen` (asks in a terminal), `test [NAME]` with `--mod <path>`, `check` (compiles and validates, no .NET build, no zip) | none |

Naming details for 11:

- Exceptions, so that nothing collides: the `I` stays on 13 types that share a namespace with a class of the same name (`ITreeAttribute`, `IItemStack`, ..), `Enum` on 6, and `get_` on the roughly 340 of 3,200 getters whose short name is taken.
- Short names for the ones every mod types: `Api`, `ServerApi`, `ClientApi`, `World`, `ServerPlayer`.
- Every renamed item carries `#[doc(alias)]` with the C# name, so searching the docs for `ICoreServerAPI` or `GetBlock` still works.

`this` and `this.base()` stay as they are: they are what a VS modder knows. With 6 and 7 they are needed much less.

## One more, separate: screens

A `#[screen(key = J)]` type with `fn view(&self) -> Panel`, replacing the dialog subclass, hot key registration and open/close code. It is the biggest saving in `bugtracker`, but **I cannot test it**: screens need the client, which I will not open. It would stay unverified until you run `just client-check`. My suggestion is to do it last, so you can drop it without affecting the rest.

## Rejected

| Idea | Why not |
|---|---|
| Axum style extractors (`State<T>` as a handler argument) | every game event has its own argument list; extractors on top would replace the clear signature errors with trait errors. State lives in the mod struct |
| `&mut self` overrides | the game calls back while they run; unsound (ADR 0016) |
| Bevy style systems and queries | the game is not an ECS (ADR 0007, 0016) |
| Calling `base` automatically | whether and when to call it matters, and nothing in the game says which |
| A `rsx!` style screen language | a large macro to maintain, for a part I cannot test |
| One overloaded name through generic traits (`new(a, b)` for every C# overload) | unreadable errors. I will add a few hand-written short forms instead |

## Order and checks

1. Generator: naming, event names, optional values (11 to 13).
2. Macros and runtime: 1 to 10, each with a check in `examples/smoke` or an example's end to end test.
3. CLI and templates (14).
4. Screens, if you want them.
5. Examples, guide, README, website, `STATUS.md`, and ADRs that supersede parts of 0013 (names), 0016 (registration) and 0027 (commands).

`just check` and `just smoke` must pass, one heavy job at a time. Build times are measured before and after, since the generator changes. Nothing is pushed.

## Your call

1. **Registration:** automatic (my recommendation: nothing to write, no empty struct), or explicit `api.register::<Watch>()` (visible, but the empty struct stays)?
2. **Player event names:** rename as in 12 (my recommendation, the game's names stay searchable), or keep the game's?
3. **Screens:** include them although I cannot test them (my recommendation: yes, last), or leave them out?

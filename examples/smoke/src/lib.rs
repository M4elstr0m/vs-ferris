//! A server-side test mod: it uses the API against a real world and logs `SMOKE ok:` or
//! `SMOKE FAIL:` for every expectation. Run it with `just smoke`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use vsferris::api::common::InteractMode;
use vsferris::api::datastructures::{FastSmallDictionary, JsonObject};
use vsferris::api::math_tools::IRandom;
use vsferris::api::server::{TreeGenParams, TreeGenerator, WorldGenPass};
use vsferris::api::util::{ArrayExtensions, ObjectCacheUtil};
use vsferris::game_content::RefList;
use vsferris::game_content::{IWorldMapManager, MapAppSide, WorldMapManager};
use vsferris::prelude::*;
use vsferris::rt::NativeBuffer;
use vsferris::system::io::{BinaryReader, BinaryWriter, MemoryStream};
use vsferris::{patch, storage};

const DRIFTER: &str = "game:drifter-normal";
const BEACON: &str = "smoke:beacon";
const NUMBERS: Channel<u32> = Channel::new("smoke:numbers");

fn check(name: &str, passed: bool) {
    if passed {
        info!("SMOKE ok: {name}");
    } else {
        error!("SMOKE FAIL: {name}");
    }
}

#[derive(Serialize, Deserialize, PartialEq, Debug, Clone)]
struct Record {
    name: String,
    values: Vec<f32>,
}

#[derive(Default)]
struct Smoke {
    ticks: Cell<u32>,
    jobs: Rc<Cell<u32>>,
    // The first chunk column generated after the mod started, and a block put in it.
    generated: Rc<Cell<Option<(i32, i32)>>>,
    ticks_when_unregistered: Cell<u32>,
    listener: Cell<i64>,
    spawned: RefCell<Vec<Entity>>,
    drifter: RefCell<Option<Entity>>,
    walker: RefCell<Option<Entity>>,
    renamed: RefCell<Option<ItemStack>>,
}

#[vsferris::class(ModSystem)]
impl Smoke {
    fn start(&self, api: Api) {
        api.register_collectible_behavior_class("SmokeInfo", &class_of::<Info>());
        api.register_block_behavior_class("SmokeBeacon", &class_of::<Beacon>());
        api.register_entity_behavior_class("SmokeTracker", &class_of::<Tracker>());
        api.register_block_entity_class("SmokeWatch", &class_of::<Watch>());
        AiTaskRegistry::register::<Patrol>("smokepatrol");
        api.register_entity("SmokeNpc", &class_of::<Npc>());
        api.register_item_class("SmokeThing", &class_of::<Thing>());
        // A layer of the world map, chosen by type as C# does.
        api.mod_loader()
            .mod_system_as::<WorldMapManager>()
            .expect("the world map")
            .register_map_layer::<Realms>("smokerealms", 2.0);
        NUMBERS.register(&api);
    }

    fn start_server_side(&self, api: ServerApi) {
        api.event().on_entity_spawn(on(Self::saw_spawn));
        self.listener
            .set(api.event().register_game_tick_listener(on(Self::tick), 100));
        api.event().register_callback(on(Self::run_checks), 3000);

        // Several at once, each in an instance of the module of its own.
        for (limit, expected) in [
            (10_000, 1229),
            (20_000, 2262),
            (30_000, 3245),
            (40_000, 4203),
        ] {
            let jobs = self.jobs.clone();
            let world = api.world();
            background(&api, limit, primes_below, move |count| {
                // The result arrives where the game can be used again.
                if count == expected && world.seed() != i32::MIN {
                    jobs.set(jobs.get() + 1);
                }
            });
        }
        self.generate_something(&api);
        check_storage();
        check_assets(&api);
        check_collections();
        check_reflection();
        check_std(&api);
        check_idioms();
        check_fast_collections();
        check_generics(&api);
        check_native_memory();
        check_patch_kinds();

        let commands = api.chat_commands();
        commands
            .create_with_name("smokepanic")
            .requires_privilege("controlserver")
            .handle_with(|_| -> TextCommandResult {
                panic!("deliberate panic from the smoke mod")
            });
        let parsers = commands.parsers().expect("command parsers");
        commands
            .create_with_name("smokecheck")
            .with_description("Reports whether the mod survived")
            .requires_privilege("controlserver")
            .with_args((&parsers.all("rest"),))
            .handle_with(on(Self::smoke_check));
    }
}

impl Smoke {
    fn tick(&self, delta_time: f32) {
        if self.ticks.get() == 0 {
            check("tick listener", delta_time > 0.0);
        }
        self.ticks.set(self.ticks.get() + 1);
    }

    fn saw_spawn(&self, entity: Entity) {
        self.spawned.borrow_mut().push(entity);
    }

    fn smoke_check(&self, call: TextCommandCallingArgs) -> TextCommandResult {
        let rest = call.get_at(0).map(|r| r.to_string()).unwrap_or_default();
        let words: Vec<&str> = rest.split_whitespace().collect();
        let message = format!(
            "SMOKE ok: command after panic, {} ticks, args {words:?}",
            self.ticks.get()
        );
        info!("{message}");
        TextCommandResult::success_with(&message, null)
    }

    fn run_checks(&self, _: f32) {
        let api = server_api().expect("the server API");
        let world = api.world();
        let blocks = world.block_accessor();
        let spawn = world.default_spawn_position().xyz();
        let above = spawn.block_pos().offset(0, 3, 0);

        let rock = world.block("game:rock-granite").expect("granite");
        blocks.set_block(rock.block_id(), above);
        check("set and read block", blocks.block_by_pos(above) == rock);
        check("unknown block", world.block("game:nonsense").is_none());

        let beacon = world.block(BEACON).expect("the beacon block");
        blocks.set_block(beacon.block_id(), above);
        check_block_entity(&world, above);
        blocks.set_block(0, above);
        check_interface(&world, above);

        check_helpers(&world, spawn);

        let kind = world.entity_type(DRIFTER).expect("the drifter type");
        let drifter = world.class_registry().create_entity(&kind);
        drifter.pos().set_pos_vec3d(spawn);
        world.spawn_entity(&drifter);
        // The AI task is on a creature of the mod's own: where a game creature keeps its tasks
        // moves with the game's updates.
        let walker = world.entity_type("smoke:npc").expect("the npc type");
        let walker = world.class_registry().create_entity(&walker);
        walker.pos().set_pos_vec3d(spawn);
        world.spawn_entity(&walker);
        *self.walker.borrow_mut() = Some(walker);
        check(
            "entity code",
            drifter.code().is_some_and(|code| code == DRIFTER),
        );
        check(
            "entity position",
            drifter.pos().xyz().distance_to(spawn) < 2.0,
        );
        check("entity alive", drifter.alive());

        let health = drifter
            .behavior_as::<EntityBehaviorHealth>()
            .expect("the health behavior");
        check("entity health", health.health() > 0.0);
        health.set_health(8.0);
        check("set health", health.health() == 8.0);
        let blow = DamageSource::new();
        blow.set_source(EnumDamageSource::Internal);
        // Unlike blunt blows since 1.23, a drifter takes piercing ones in full.
        blow.set_type(DamageType::PiercingAttack);
        drifter.receive_damage(&blow, 4.0);
        check("damage altered by entity behavior", health.health() == 6.0);

        drifter.watched_attributes().set_int("mood", 42);
        check(
            "entity attribute",
            drifter.watched_attributes().get_int("mood") == 42,
        );

        let tracker = drifter
            .behavior("SmokeTracker")
            .and_then(|behavior| behavior.rust_state::<Tracker>());
        check(
            "state of a behavior written in Rust",
            tracker.is_some_and(|tracker| tracker.hits.get() == 1),
        );

        check(
            "entities around",
            world
                .entities_around(spawn, 5.0, 5.0)
                .iter()
                .any(|found| found == drifter),
        );

        let stick = world.item("game:stick").expect("the stick item");
        let stack = ItemStack::new_with_item_and_stacksize(&stick, 3);
        check(
            "spawn item",
            world.spawn_item_entity_at(&stack, spawn).is_some(),
        );
        check(
            "hour of day",
            (0.0..48.0).contains(&world.calendar().hour_of_day()),
        );
        check("no players online", world.all_online_players().is_empty());
        check_generic_override(&world);
        check_patching(&stack);
        keep_patching();
        *self.renamed.borrow_mut() = Some(stack);
        NUMBERS.broadcast(&7);

        *self.drifter.borrow_mut() = Some(drifter);
        api.event().register_callback(on(Self::check_events), 2000);
    }

    fn check_events(&self, _: f32) {
        let api = server_api().expect("the server API");
        check(
            "a patch outlives its dropped subscription",
            self.renamed
                .borrow()
                .as_ref()
                .is_some_and(|stack| stack.name() == "Clawblade"),
        );
        if let Some(drifter) = self.drifter.borrow().as_ref() {
            check("spawn event", self.spawned.borrow().contains(drifter));
            let patrol = self.walker.borrow().as_ref().and_then(|walker| {
                walker
                    .behavior_as::<EntityBehaviorTaskAi>()
                    .and_then(|ai| ai.task_manager())
            });
            check(
                "AI task written in Rust is installed",
                patrol.as_ref().is_some_and(|tasks| {
                    tasks
                        .all_tasks()
                        .iter()
                        .any(|task| task.rust_state::<Patrol>().is_some())
                }),
            );
            // The game only thinks for creatures near a player, and there is none here.
            if let Some(tasks) = patrol {
                for _ in 0..3 {
                    tasks.on_game_tick(0.05);
                }
            }
            drifter.die();
            check("entity dies", !drifter.alive());
        }
        check("ticks keep coming", self.ticks.get() > 10);

        api.event()
            .unregister_game_tick_listener(self.listener.get());
        self.ticks_when_unregistered.set(self.ticks.get());
        api.event().register_callback(on(Self::finish), 1000);
    }

    fn finish(&self, _: f32) {
        check(
            "unregistered listener stops",
            self.ticks.get() == self.ticks_when_unregistered.get(),
        );
        check("background jobs", self.jobs.get() == 4);
        self.check_world();
        info!("SMOKE done");
        // What follows fails on purpose and is logged, so it comes after the clean log.
        let api = server_api().expect("the server");
        check_failures(&api);
        background(
            &api,
            (),
            |()| server_api().is_some(),
            |_| error!("SMOKE FAIL: a background job was let into the game"),
        );
    }
}

fn check_storage() {
    let record = Record {
        name: "épée".to_owned(),
        values: vec![1.5, -2.0],
    };
    storage::save("record", &record);
    check(
        "save data",
        storage::load::<Record>("record") == Some(record.clone()),
    );
    storage::save_config("vsferris-smoke.json", &record);
    check(
        "mod config",
        storage::load_config::<Record>("vsferris-smoke.json") == Some(record),
    );
    check(
        "missing config is none",
        storage::load_config::<Record>("vsferris-absent.json").is_none(),
    );
}

#[derive(Deserialize)]
struct Quest {
    title: String,
    reward: u32,
}

fn check_assets(api: &Api) {
    check(
        "JSON asset",
        storage::load_asset::<Quest>(api, "smoke:config/quests/borrow.json")
            .is_some_and(|quest| quest.title == "The Borrow" && quest.reward == 9),
    );
    check(
        "JSON assets under a path",
        storage::load_assets::<Quest>(api, "config/quests/").len() == 1,
    );
}

fn check_collections() {
    let names: List<String> = ["Ferris", "Corro"].into_iter().map(String::from).collect();
    check(
        "list",
        names.len() == 2 && names.to_vec() == ["Ferris", "Corro"],
    );
    let ages: Map<String, i32> = Map::new();
    ages.insert(&"Ferris".to_owned(), &50);
    check("map", ages.get(&"Ferris".to_owned()) == Some(50));

    // Longer than what an iterator reads at once, with gaps to skip.
    let crabs: List<String> = (0..21).map(|i| format!("crab {i}")).collect();
    crabs.set_null(1);
    crabs.set_null(9);
    let expected: Vec<String> = (0..21)
        .filter(|i| ![1, 9].contains(i))
        .map(|i| format!("crab {i}"))
        .collect();
    check("a long list in order", crabs.to_vec() == expected);
    check(
        "a list left early",
        crabs.iter().nth(3) == Some("crab 4".to_owned()),
    );

    // The same memory, passed again with other letters in it.
    let mut name = String::from("Ferris");
    let kept: List<String> = List::new();
    kept.push(&name);
    name.replace_range(.., "Corros");
    kept.push(&name);
    name.replace_range(.., "Cr\u{e9}pe");
    kept.push(&name);
    check(
        "text changed in place",
        kept.to_vec() == ["Ferris", "Corros", "Cr\u{e9}pe"],
    );
}

fn check_fast_collections() {
    let mut hits: FastMap<BlockPos, i32> = FastMap::default();
    for x in 0..200 {
        *hits.entry(BlockPos::new(x * 32, 0, 0)).or_default() += x;
    }
    check(
        "a fast map",
        hits.len() == 200 && hits[&BlockPos::new(64, 0, 0)] == 2,
    );
    let names: FastSet<String> = ["Ferris", "Corro", "Ferris"]
        .into_iter()
        .map(String::from)
        .collect();
    check("a fast set", names.len() == 2 && names.contains("Corro"));
    let shared: Map<String, i32> = Map::new();
    let ages: FastMap<String, i32> = [("Ferris".to_owned(), 50)].into_iter().collect();
    for (name, age) in &ages {
        shared.insert(name, age);
    }
    check("a fast map copied to the game", shared.len() == 1);
}

// What a C# mod does with .NET, a Rust mod does with its standard library.
fn check_std(api: &Api) {
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    println!("SMOKE ok: println reaches the log");
    eprintln!("standard error arrives too");

    let folder = std::path::PathBuf::from(api.get_or_create_data_path("smoke"));
    let file = folder.join("notes.txt");
    let written = std::fs::write(&file, "one two").and_then(|()| {
        let mut more = std::fs::OpenOptions::new().append(true).open(&file)?;
        more.write_all(b" three")?;
        let mut text = String::new();
        let mut reader = std::fs::File::open(&file)?;
        reader.seek(SeekFrom::Start(4))?;
        reader.read_to_string(&mut text)?;
        Ok(text)
    });
    check(
        "std::fs reads and writes",
        written.as_deref().ok() == Some("two three"),
    );
    check(
        "std::fs metadata",
        std::fs::metadata(&file).is_ok_and(|m| m.len() == 13 && m.is_file()),
    );
    let nested = folder.join("a/b");
    let listed = std::fs::create_dir_all(&nested)
        .and_then(|()| std::fs::rename(&file, nested.join("moved.txt")))
        .and_then(|()| {
            std::fs::read_dir(&nested)?
                .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
                .collect::<std::io::Result<Vec<_>>>()
        });
    check(
        "std::fs directories",
        listed.as_ref().is_ok_and(|names| names == &["moved.txt"]),
    );
    check(
        "std::fs removes",
        std::fs::remove_dir_all(folder.join("a")).is_ok() && !nested.exists(),
    );
    check(
        "a missing file is an error",
        std::fs::read(folder.join("none")).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound),
    );

    let before = Instant::now();
    std::thread::sleep(Duration::from_millis(15));
    check(
        "std::time::Instant",
        before.elapsed() >= Duration::from_millis(10),
    );
    check(
        "std::time::SystemTime",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .is_ok_and(|since| since.as_secs() > 1_700_000_000),
    );
    check(
        "std::env",
        std::env::var("PWD").is_ok_and(|dir| !dir.is_empty()),
    );
    let set: std::collections::HashSet<u32> = (0..100).collect();
    check("std's random hasher", set.len() == 100);
}

// The conversions and printing that make the API read like C#.
fn check_idioms() {
    let code = AssetLocation::new_with_domain_and_path("game", "stick");
    check(
        "a code compares with text",
        code == "game:stick" && code == "stick",
    );
    check(
        "an enum prints its name",
        format!("{:?}", ChatType::Notification) == "ChatType::Notification",
    );
    let names: List<String> = ["Claw", "Shell"].into_iter().map(String::from).collect();
    let mut joined = String::new();
    for name in &names {
        joined.push_str(&name);
    }
    check("a list in a for loop", joined == "ClawShell");
    check(
        "a message is a command result",
        TextCommandResult::from("done").status_message() == "done",
    );
}

// What needs a type argument chosen in Rust.
fn check_generics(api: &Api) {
    let small = FastSmallDictionary::<String, i32>::new(2);
    let one = "one".to_owned();
    small.add_with_key_value(&one, &1);
    check(
        "a generic type",
        small.count() == 1 && small.get_at(&one) == Some(1),
    );

    let list = RefList::<i32>::new(2);
    list.add(&7);
    check(
        "a generic type returning references",
        list.get_at(0) == Some(7),
    );

    check(
        "a generic method",
        ArrayExtensions::contains_as(&[1, 2, 3], &2) && !ArrayExtensions::contains_as(&[1], &2),
    );
    let mut values = [0, 0, 0];
    ArrayExtensions::fill(&mut values, &7);
    check("a generic method writes back", values == [7, 7, 7]);

    let made = Rc::new(Cell::new(0));
    let answers: Vec<Option<String>> = (0..2)
        .map(|_| {
            let made = made.clone();
            ObjectCacheUtil::get_or_create(api, "smoke:cached", move || {
                made.set(made.get() + 1);
                "cached".to_owned()
            })
        })
        .collect();
    check(
        "a generic method taking a closure",
        made.get() == 1 && answers.iter().all(|a| a.as_deref() == Some("cached")),
    );
}

fn check_native_memory() {
    let buffer = NativeBuffer::from_slice(&[1i32, 2, 3]);
    let mut tail = [0i32; 2];
    // SAFETY: the last two of the three numbers just written.
    unsafe { buffer.ptr().offset(4).read(&mut tail) };
    check(
        "native memory",
        tail == [2, 3] && buffer.to_vec() == [1, 2, 3],
    );
}

fn check_patch_kinds() {
    let failed = Rc::new(Cell::new(false));
    let seen = failed.clone();
    let parse = "Vintagestory.API.Datastructures.JsonObject";
    let finalizer = patch::method(parse, "FromJson").finalizer(move |call| {
        if call.exception().is_some() {
            seen.set(true);
            call.set_exception(None);
            call.set_result(JsonObject::from_json("{}").into_object());
        }
    });
    let outcome = try_call(|| JsonObject::from_json("{"));
    check(
        "a finalizer swallows an exception",
        outcome.is_ok() && failed.get(),
    );
    finalizer.cancel();

    let instructions = Rc::new(Cell::new(0));
    let count = instructions.clone();
    let transpiler = patch::method(parse, "FromJson").transpiler(move |code| count.set(code.len()));
    check("a transpiler sees the instructions", instructions.get() > 0);
    check(
        "a transpiled method still works",
        try_call(|| JsonObject::from_json("{}")).is_ok(),
    );
    transpiler.cancel();
}

fn check_generic_override(world: &World) {
    let thing = world.item("smoke:thing").expect("the thing");
    let found = thing.collectible_interface::<Item>();
    check(
        "a generic virtual method written in Rust",
        found.is_some_and(|found| found.item_id() == thing.item_id()),
    );
}

/// An item that answers for whatever interface is asked of it.
#[derive(Default)]
struct Thing;

#[vsferris::class(Item)]
impl Thing {
    fn collectible_interface(&self, this: &Item, asked: Type) -> Option<Object> {
        // The game asks for its own interfaces while it loads; only answer for what this is.
        asked
            .to_string()
            .ends_with("Common.Item")
            .then(|| this.clone().into_object())
    }
}

fn check_reflection() {
    let strings = Type::named("System.String").expect("string");
    let empty = Type::named("System.Array")
        .and_then(|array| array.call_static_generic("Empty", &[strings], &[]));
    check("call a generic method by name", empty.is_some());
    let builder = Type::named("System.Text.StringBuilder")
        .and_then(|class| class.construct(&[]))
        .expect("a StringBuilder");
    builder.call_dynamic("Append", &["mellon".into()]);
    check("call a method by name", builder.to_string() == "mellon");
    check(
        "read a property by name",
        builder
            .get_dynamic("Length")
            .and_then(|length| length.unbox::<i32>())
            == Some(6),
    );
}

fn check_block_entity(world: &World, position: BlockPos) {
    let entity = world.block_accessor().block_entity(position);
    let Some((entity, watch)) =
        entity.and_then(|entity| Some((entity.clone(), entity.rust_state::<Watch>()?)))
    else {
        return check("block entity written in Rust", false);
    };
    check("block entity written in Rust", watch.initialized.get());

    watch.seen.set(7);
    let tree = TreeAttribute::new();
    entity.to_tree_attributes(&tree);
    check(
        "block entity saves",
        tree.get_int("seen") == 7 && tree.get_int("posx") == position.x,
    );
    tree.set_int("seen", 9);
    entity.from_tree_attributes(&tree, world);
    check("block entity loads", watch.seen.get() == 9);
}

fn check_interface(world: &World, position: BlockPos) {
    let grower = Grower::default().instantiate();
    let generator = grower.cast::<TreeGenerator>();
    check("class implements an interface", generator.is_some());
    if let Some(generator) = generator {
        generator.grow_tree(
            &world.block_accessor(),
            position,
            &TreeGenParams::new(),
            null,
        );
        check(
            "the game calls an interface method written in Rust",
            grower
                .rust_state::<Grower>()
                .is_some_and(|grower| grower.grown.get() == Some(position)),
        );
    }
}

#[derive(Default)]
#[vsferris::class]
struct Grower {
    grown: Cell<Option<BlockPos>>,
}

#[vsferris::implements(TreeGenerator)]
impl Grower {
    fn grow_tree(
        &self,
        _blocks: BlockAccessor,
        position: BlockPos,
        _parameters: Option<TreeGenParams>,
        _random: Option<IRandom>,
    ) {
        self.grown.set(Some(position));
    }
}

#[derive(Default)]
struct Watch {
    initialized: Cell<bool>,
    seen: Cell<i32>,
}

#[vsferris::class(BlockEntity)]
impl Watch {
    fn initialize(&self, this: &BlockEntity, api: Api) {
        this.base().initialize(api);
        self.initialized.set(true);
    }

    fn to_tree_attributes(&self, this: &BlockEntity, tree: Option<ITreeAttribute>) {
        this.base().to_tree_attributes(tree.clone());
        if let Some(tree) = tree {
            tree.set_int("seen", self.seen.get());
        }
    }

    fn from_tree_attributes(&self, this: &BlockEntity, tree: Option<ITreeAttribute>, world: World) {
        this.base().from_tree_attributes(tree.clone(), world);
        if let Some(tree) = tree {
            self.seen.set(tree.get_int("seen"));
        }
    }
}

fn check_patching(stack: &ItemStack) {
    let patched = patch::method("Vintagestory.API.Common.ItemStack", "GetName")
        .postfix(|call| call.set_result(Object::from("Pincer")));
    check("Harmony patch", stack.name() == "Pincer");
    patched.cancel();
    check("patch removed", stack.name() != "Pincer");
}

// Drops the subscription and makes .NET collect garbage: the patch must survive both.
fn keep_patching() {
    let _ = patch::method("Vintagestory.API.Common.ItemStack", "GetName")
        .postfix(|call| call.set_result(Object::from("Clawblade")));
    let collector = Type::named("System.GC").expect("the garbage collector");
    collector.call_static("Collect", &[]);
    collector.call_static("WaitForPendingFinalizers", &[]);
}

#[derive(Default)]
#[vsferris::class(CollectibleBehavior)]
struct Info;

#[derive(Default)]
struct Beacon;

#[vsferris::class(BlockBehavior)]
impl Beacon {
    fn on_block_placed(&self, _: World, _: BlockPos, _: &mut Handling) {
        check("block behavior placed", true);
    }

    fn on_block_removed(&self, _: World, _: BlockPos, _: &mut Handling) {
        check("block behavior removed", true);
    }
}

#[derive(Default)]
struct Tracker {
    ticked: Cell<bool>,
    hits: Cell<u32>,
}

#[vsferris::class(EntityBehavior)]
impl Tracker {
    fn property_name(&self) -> String {
        "SmokeTracker".to_owned()
    }

    fn on_entity_spawn(&self) {
        check("entity behavior spawn", true);
    }

    fn on_game_tick(&self, _delta_time: f32) {
        if !self.ticked.replace(true) {
            check("entity behavior tick", true);
        }
    }

    fn on_entity_receive_damage(&self, _source: Option<DamageSource>, damage: &mut f32) {
        self.hits.set(self.hits.get() + 1);
        *damage /= 2.0;
    }

    fn on_entity_death(&self, _source: Option<DamageSource>) {
        check("entity behavior death", true);
    }
}

#[derive(Default)]
struct Patrol {
    started: Cell<bool>,
    continued: Cell<bool>,
}

#[vsferris::class(AiTaskBase)]
impl Patrol {
    fn should_execute(&self) -> bool {
        !self.started.get()
    }

    fn start_execute(&self, this: &AiTaskBase) {
        self.started.set(true);
        check("AI task starts", true);
        let (entity, Some(path)) = (this.entity(), this.path_traverser()) else {
            return check("AI task sees its entity", false);
        };
        let goal = entity.pos().xyz() + Vec3d::new(3.0, 0.0, 0.0);
        let accepted = path.walk_towards(goal, 0.03, 0.5, || {}, || {});
        check("AI task sets off along a path", accepted);
    }

    fn continue_execute(&self, _delta_time: f32) -> bool {
        if !self.continued.replace(true) {
            check("AI task keeps running", true);
        }
        true
    }
}

fn primes_below(limit: u32) -> usize {
    (2..limit)
        .filter(|n| (2..).take_while(|d| d * d <= *n).all(|d| n % d != 0))
        .count()
}

// What fails inside `try_call` comes back as an error and the mod carries on.
fn check_failures(api: &ServerApi) {
    let constructed = Rc::new(Cell::new(0));
    let count = constructed.clone();
    patch::constructor("Vintagestory.API.Common.DamageSource")
        .postfix(move |_| count.set(count.get() + 1));
    DamageSource::new();
    check("a patched constructor", constructed.get() == 1);

    check(
        "a panic is caught",
        try_call(|| -> u32 { panic!("expected by the smoke test") }).is_err(),
    );
    check(
        "a sound call passes",
        try_call(|| api.world().seed()).is_ok(),
    );
    let missing = try_call(|| {
        api.world()
            .block_accessor()
            .call_dynamic("NoSuchMethod", &[])
    });
    check("a C# failure is caught", missing.is_err());

    let rolls: Vec<u8> = (0..32).map(|_| rand::random_range(1..=6)).collect();
    check(
        "the rand crate works",
        rolls.iter().all(|r| (1..=6).contains(r)) && rolls.iter().any(|r| *r != rolls[0]),
    );
}

/// A creature class of the mod's own, for NPCs.
#[derive(Default)]
struct Npc {
    greeted: Cell<u32>,
    read: Cell<u32>,
}

#[vsferris::class(EntityAgent)]
impl Npc {
    fn on_interact(
        &self,
        by: Option<EntityAgent>,
        slot: Option<ItemSlot>,
        hit: Vec3d,
        mode: InteractMode,
    ) {
        let _ = (by, slot, hit, mode);
        self.greeted.set(self.greeted.get() + 1);
    }

    fn info_text(&self) -> String {
        "A traveller".to_owned()
    }

    fn from_bytes(&self, this: &EntityAgent, reader: Option<BinaryReader>, is_sync: bool) {
        self.read.set(self.read.get() + 1);
        this.base().from_bytes(reader, is_sync);
    }
}

/// A world map layer of the mod's own.
struct Realms;

#[vsferris::class(MapLayer)]
impl Realms {
    fn new(_api: Api, _sink: IWorldMapManager) -> Self {
        Self
    }

    fn title(&self) -> String {
        "Realms".to_owned()
    }

    fn data_side(&self) -> MapAppSide {
        MapAppSide::Server
    }

    fn layer_group_code(&self) -> String {
        "smokerealms".to_owned()
    }

    fn on_loaded(&self) {
        info!("SMOKE ok: map layer loaded");
    }
}

const PLANTED: &str = "game:glass-plain";
const DEPTH: i32 = 3;

impl Smoke {
    // Adds to chunks as they are generated, on the game's world generation thread.
    fn generate_something(&self, api: &ServerApi) {
        let planted = api
            .world()
            .block(PLANTED)
            .expect("the block to plant")
            .block_id();
        let generated = self.generated.clone();
        api.event().chunk_column_generation(
            move |request| {
                let Some(request) = request else { return };
                if generated.get().is_some() {
                    return;
                }
                let chunk = request.chunks().get(0).expect("the lowest chunk");
                chunk
                    .data()
                    .expect("blocks")
                    .set_at(DEPTH * 32 * 32, planted);
                generated.set(Some((request.chunk_x(), request.chunk_z())));
            },
            WorldGenPass::TerrainFeatures,
            "standard",
        );
        // More of the world, so that generation happens after the handler is in place.
        api.world_manager().load_chunk_column_priority(1000, 1000);
    }

    fn check_world(&self) {
        let api = server_api().expect("the server");
        let world = api.world();
        let found = self.generated.get().is_some_and(|(x, z)| {
            let pos = BlockPos::new(x * 32, DEPTH, z * 32);
            let block = world.block_accessor().block_by_pos(pos);
            block.code().is_some_and(|code| code == PLANTED)
        });
        check("world generation from rust", found);

        let kind = world.entity_type("smoke:npc");
        let npc = world
            .class_registry()
            .create_entity(&kind.expect("the npc type"));
        npc.pos()
            .set_pos_vec3d(world.default_spawn_position().xyz());
        world.spawn_entity(&npc);
        let hit = npc.pos().xyz();
        npc.on_interact(null, null, hit, InteractMode::Interact);
        check(
            "an entity class of the mod",
            npc.rust_state::<Npc>()
                .is_some_and(|npc| npc.greeted.get() == 1),
        );
        check(
            "its override answers the game",
            npc.info_text() == "A traveller",
        );
        check(
            "its attributes",
            npc.properties()
                .and_then(|properties| properties.attributes())
                .is_some_and(|a| a.get_at("greeting").as_string() == "well met"),
        );
        check_reading(&npc);
    }
}

// The game reads bytes its own way since 1.23: an override gets them, and hands them on.
fn check_reading(npc: &Entity) {
    let attributes = npc.watched_attributes();
    attributes.set_int("seen", 7);
    let bytes = MemoryStream::new();
    let writer = BinaryWriter::new(&bytes);
    writer.write_i32(123);
    npc.to_bytes(&writer, false);
    writer.write_i32(456);
    attributes.set_int("seen", 0);
    bytes.set_position(0);
    let reader = BinaryReader::new(&bytes);
    let before = reader.read_int32();
    npc.from_bytes(&reader, false);
    check(
        "an override reads the game's bytes",
        npc.rust_state::<Npc>()
            .is_some_and(|npc| npc.read.get() == 1),
    );
    check(
        "and hands them on to the game",
        before == 123 && attributes.get_int("seen") == 7 && reader.read_int32() == 456,
    );
}

// The hand-written shortcuts that need no player.
fn check_helpers(world: &World, at: Vec3d) {
    let sticks = world.item_stack("game:stick", 3);
    check(
        "an item stack by code",
        sticks
            .as_ref()
            .is_some_and(|stack| stack.code() == "game:stick" && stack.stacksize() == 3),
    );
    check(
        "a block stack by code",
        world
            .item_stack("game:soil-medium-none", 1)
            .is_some_and(|stack| stack.code() == "game:soil-medium-none"),
    );
    check(
        "no stack of nothing",
        world.item_stack("game:no-such-thing", 1).is_none(),
    );
    if let Some(sticks) = sticks {
        world.drop_stack(&sticks, at);
    }
    world.sound_at("game:sounds/creature/drifter-aggro", at);
    let creature = world.spawn_creature(DRIFTER, at);
    check(
        "a creature spawned by code",
        creature.is_some_and(|creature| {
            let found = creature.code().is_some_and(|code| code == DRIFTER);
            creature.die();
            found
        }),
    );
    #[derive(Default, Serialize, Deserialize)]
    struct Settings {
        range: u32,
    }
    let first: Settings = storage::config_or_default("smoke-defaults.json");
    storage::save_config("smoke-defaults.json", &Settings { range: 7 });
    let second: Settings = storage::config_or_default("smoke-defaults.json");
    check(
        "settings with defaults",
        first.range == 0 && second.range == 7,
    );
}

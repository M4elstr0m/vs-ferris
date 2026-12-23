//! What a mod gets without asking: registration, event handlers and lookups. Run by
//! `just examples-test`.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use vsferris::system::io::{BinaryReader, BinaryWriter, MemoryStream};

use vsferris::prelude::*;

#[derive(Default, Saved)]
struct Features {
    loaded: Cell<u32>,
    #[saved(skip)]
    placed: RefCell<Vec<BlockPos>>,
    #[saved(skip)]
    beats: Cell<u32>,
}

thread_local! {
    static FREE_BEATS: Cell<u32> = const { Cell::new(0) };
}

#[vsferris::class(ModSystem)]
impl Features {
    #[on(player_loaded)]
    fn count(&self, _player: ServerPlayer) {
        self.note();
    }

    #[on(block_placed)]
    fn remember(
        &self,
        _player: ServerPlayer,
        _replaced: i32,
        at: BlockSelection,
        _stack: Option<ItemStack>,
    ) {
        self.placed.borrow_mut().push(at.position());
    }

    #[every(100ms)]
    fn beat(&self) {
        self.beats.set(self.beats.get() + 1);
    }

    #[command("features-count", "features-count-cmd-desc")]
    fn words(&self, rest: String) -> Result<String, String> {
        match rest.split_whitespace().count() {
            _ if rest == "nothing" => Err("nothing to count".into()),
            count => Ok(format!(
                "{count} words, {} loaded",
                self.loaded.get().min(1)
            )),
        }
    }

    #[on_message]
    fn asked(&self, player: ServerPlayer, ask: Ask) {
        Answer {
            number: ask.number + 1,
        }
        .send_to(&player);
    }

    #[helper]
    fn note(&self) {
        self.loaded.set(self.loaded.get() + 1);
    }
}

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&t!("greeting", player.name()));
}

static LOADED_SAVE: AtomicBool = AtomicBool::new(false);

// The same event, subscribed at the same time, fills a mod system's saved fields.
#[vsferris::on(save_game_loaded)]
fn save_loaded() {
    LOADED_SAVE.store(true, Ordering::Relaxed);
}

#[vsferris::every(0.1s)]
fn free_beat() {
    FREE_BEATS.set(FREE_BEATS.get() + 1);
}

#[vsferris::command("features-echo", "features-echo-cmd-desc")]
fn echo(caller: ServerPlayer, word: String, times: Option<i32>) -> String {
    let said = word.repeat(times.unwrap_or(1).max(0) as usize);
    t!("echoed", caller.name(), said)
}

#[vsferris::message]
struct Ask {
    number: u32,
}

#[vsferris::message]
struct Answer {
    number: u32,
}

#[derive(Default)]
struct Lever;

#[vsferris::class(Block, name = "FeaturesLever")]
impl Lever {
    fn on_block_interact_start(
        &self,
        _this: &Block,
        world: World,
        _by_player: Option<Player>,
        block_selection: Option<BlockSelection>,
    ) -> bool {
        self.pull(&world, block_selection);
        true
    }

    #[helper]
    fn pull(&self, world: &World, selection: Option<BlockSelection>) {
        let counter = selection.and_then(|at| world.block_entity::<Counter>(at.position()));
        if let Some(counter) = counter {
            counter.pulled.set(counter.pulled.get() + 1);
        }
    }
}

#[derive(Default, Saved)]
struct Counter {
    pulled: Cell<i32>,
    ratio: Cell<f32>,
    owner: RefCell<String>,
    pullers: RefCell<Vec<String>>,
    #[saved(skip)]
    ticks: Cell<u32>,
}

#[vsferris::class(BlockEntity)]
impl Counter {
    #[every(100ms)]
    fn tick(&self) {
        self.ticks.set(self.ticks.get() + 1);
    }
}

#[derive(Default, Saved)]
struct Mood {
    anger: Cell<i32>,
}

#[vsferris::class(EntityBehavior)]
impl Mood {}

#[vsferris::test]
async fn handlers_run_without_being_subscribed_by_hand(test: Test) {
    let player = test.join("Ferris").await;
    player.hears("welcome, Ferris").await;
    let features = test.api().system::<Features>().expect("the mod system");
    test.until(|| features.loaded.get() > 0).await;
}

#[vsferris::test]
async fn classes_register_themselves(test: Test) {
    let player = test.join("Crab").await;
    let world = test.api().world();
    let at = test.origin().offset(2, 0, 0);
    player.hold(&world.item_stack("features:lever", 1).expect("the lever"));
    player.place_block(at).await;
    let counter = world
        .block_entity::<Counter>(at)
        .expect("registered under its type name");
    player.use_block(at).await;
    test.until(|| counter.pulled.get() == 1).await;

    let features = test.api().system::<Features>().expect("the mod system");
    assert!(features.placed.borrow().contains(&at));
}

#[vsferris::test]
fn an_entity_behavior_names_itself(test: Test) {
    let world = test.api().world();
    let drifter = world
        .spawn_creature(
            "game:drifter-normal",
            test.origin().offset(4, 1, 0).center(),
        )
        .expect("a drifter");
    let registry = world.class_registry();
    let kind = registry.entity_behavior_class("Mood").expect("registered");
    drifter.add_behavior(&registry.create_entity_behavior(&drifter, "Mood"));
    let behavior = drifter.behavior("Mood").expect("found by its name");
    let mood = Mood::of(&behavior).unwrap_or_else(|| panic!("{kind:?} is ours"));

    mood.anger.set(3);
    let bytes = MemoryStream::new();
    drifter.to_bytes(&BinaryWriter::new(&bytes), false);
    mood.anger.set(0);
    bytes.set_position(0);
    drifter.from_bytes(&BinaryReader::new(&bytes), false);
    behavior.initialize(&drifter.properties(), vsferris::null);
    assert_eq!(mood.anger.get(), 3);
    assert!(drifter.matches("game:drifter-*"));
    assert!(!drifter.matches("game:wolf-*"));
    assert!(test.api().as_server().is_some());
}

#[vsferris::test]
async fn repeated_functions_run(test: Test) {
    let features = test.api().system::<Features>().expect("the mod system");
    let at = test.origin().offset(6, 0, 0);
    let world = test.api().world();
    let lever = world.block("features:lever").expect("the lever");
    world.block_accessor().set_block(lever.block_id(), at);
    let counter = world.block_entity::<Counter>(at).expect("a counter");
    let beats = (features.beats.get(), FREE_BEATS.get());
    test.until(|| counter.ticks.get() > 2).await;
    test.until(|| features.beats.get() > beats.0 + 2 && FREE_BEATS.get() > beats.1 + 2)
        .await;
}

#[vsferris::test]
fn saved_fields_come_back(test: Test) {
    let at = test.origin().offset(8, 0, 0);
    let world = test.api().world();
    let lever = world.block("features:lever").expect("the lever");
    world.block_accessor().set_block(lever.block_id(), at);
    let counter = world.block_entity::<Counter>(at).expect("a counter");
    let entity = world
        .block_accessor()
        .block_entity(at)
        .expect("the block entity");
    counter.pulled.set(7);
    counter.ratio.set(0.5);
    *counter.owner.borrow_mut() = "Ferris".into();
    counter.pullers.borrow_mut().push("Crab".into());

    let saved = TreeAttribute::new();
    entity.to_tree_attributes(&saved);
    assert_eq!(saved.get_int("pulled"), 7);

    counter.pulled.set(0);
    counter.ratio.set(0.0);
    counter.owner.borrow_mut().clear();
    counter.pullers.borrow_mut().clear();
    entity.from_tree_attributes(&saved, &world);
    assert_eq!((counter.pulled.get(), counter.ratio.get()), (7, 0.5));
    assert_eq!(*counter.owner.borrow(), "Ferris");
    assert_eq!(*counter.pullers.borrow(), ["Crab"]);
}

#[vsferris::test]
async fn a_mod_systems_fields_go_with_the_world(test: Test) {
    assert!(LOADED_SAVE.load(Ordering::Relaxed));
    let features = test.api().system::<Features>().expect("the mod system");
    let player = test.join("Keeper").await;
    test.until(|| features.loaded.get() > 0).await;
    test.api()
        .permissions()
        .set_role_by_role_code(&player.server(), "admin");
    player.say("/autosavenow").await;
    let save = test.api().world_manager().save_game().expect("a save game");
    test.until(|| !save.data("features:saved:Features").is_empty())
        .await;
}

#[vsferris::test]
async fn commands_read_what_is_typed(test: Test) {
    let player = test.join("Typist").await;
    player.say("/features-echo crab 2").await;
    player.hears("Typist says crabcrab").await;
    player.say("/features-echo crab").await;
    player.hears("Typist says crab").await;
    player.say("/features-count one two three").await;
    player.hears("3 words, 1 loaded").await;
    player.say("/features-count nothing").await;
    player.hears("nothing to count").await;
}

#[vsferris::test]
async fn a_message_is_answered(test: Test) {
    let player = test.join("Asker").await;
    player.send(&Ask { number: 41 }).await;
    assert_eq!(player.receive::<Answer>().await.number, 42);
}

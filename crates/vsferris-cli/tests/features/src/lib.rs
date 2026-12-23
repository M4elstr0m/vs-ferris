//! What a mod gets without asking: registration, event handlers and lookups. Run by
//! `just examples-test`.

use std::cell::{Cell, RefCell};

use vsferris::prelude::*;

#[derive(Default)]
struct Features {
    loaded: Cell<u32>,
    placed: RefCell<Vec<BlockPos>>,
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

    #[helper]
    fn note(&self) {
        self.loaded.set(self.loaded.get() + 1);
    }
}

#[vsferris::on(player_loaded)]
fn greet(player: ServerPlayer) {
    player.tell(&format!("welcome, {}", player.name()));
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

    fn pull(&self, world: &World, selection: Option<BlockSelection>) {
        let counter = selection.and_then(|at| world.block_entity::<Counter>(at.position()));
        if let Some(counter) = counter {
            counter.pulled.set(counter.pulled.get() + 1);
        }
    }
}

#[derive(Default)]
struct Counter {
    pulled: Cell<u32>,
}

#[vsferris::class(BlockEntity)]
impl Counter {}

#[derive(Default)]
struct Mood;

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
    assert!(Mood::of(&behavior).is_some(), "{kind:?} is ours");
    assert!(drifter.matches("game:drifter-*"));
    assert!(!drifter.matches("game:wolf-*"));
    assert!(test.api().as_server().is_some());
}

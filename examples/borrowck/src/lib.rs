//! A block with a block entity: a borrow checker that stands watch, remembers the most bugs it
//! has seen at once, and reports it to whoever pokes it. The game's drifters stand in for bugs.

use std::cell::Cell;

use vsferris::api::config::Lang;
use vsferris::prelude::*;

const REACH: f32 = 12.0;

#[derive(Default)]
struct BorrowckMod;

#[vsferris::class(ModSystem)]
impl BorrowckMod {
    fn start(&self, api: ICoreAPI) {
        api.register_block_class("Borrowck", &class_of::<Checker>());
        api.register_block_entity_class("Borrowck", &class_of::<Watch>());
    }
}

/// The block: it only passes the poke on to what is kept at its position.
#[derive(Default)]
struct Checker;

#[vsferris::class(Block)]
impl Checker {
    fn on_block_interact_start(
        &self,
        this: &Block,
        world: IWorldAccessor,
        by_player: Option<IPlayer>,
        selection: Option<BlockSelection>,
    ) -> bool {
        let watch = selection
            .as_ref()
            .and_then(|at| world.block_accessor().get_block_entity(at.position()))
            .and_then(|entity| entity.rust_state::<Watch>());
        let Some(watch) = watch else {
            return this
                .base()
                .on_block_interact_start(world, by_player, selection);
        };
        if let Some(player) = by_player.and_then(|player| player.cast::<IServerPlayer>()) {
            let most = watch.most.get();
            player.tell(&Lang::get("borrowck:report", &[most.into()]));
        }
        true
    }
}

/// What the game keeps for each borrow checker in the world.
#[derive(Default)]
struct Watch {
    most: Cell<i32>,
}

impl Watch {
    fn look(&self, world: &IWorldAccessor, from: Vec3d) {
        let bugs = world
            .get_entities_around(from, REACH, REACH)
            .iter()
            .filter(|entity| entity.alive())
            .filter_map(|entity| entity.code())
            .filter(|code| code.to_string().starts_with("game:drifter-"))
            .count();
        self.most.set(self.most.get().max(bugs as i32));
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

    fn from_tree_attributes(
        &self,
        this: &BlockEntity,
        tree: Option<ITreeAttribute>,
        world: IWorldAccessor,
    ) {
        this.base().from_tree_attributes(tree.clone(), world);
        if let Some(tree) = tree {
            self.most.set(tree.get_int("most"));
        }
    }
}

#[vsferris::test]
async fn a_player_places_it_and_reads_its_report(test: Test) {
    let player = test.join("Ferris").await;
    let world = test.api().world();
    let at = test.origin().offset(2, 0, 0);
    player.hold(&world.item_stack("borrowck:borrowck", 1).expect("the block"));
    player.place_block(at).await;
    let entity = world
        .block_accessor()
        .get_block_entity(at)
        .expect("a block entity");
    let watch = entity.rust_state::<Watch>().expect("ours");

    world
        .spawn_creature("game:drifter-normal", at.offset(3, 0, 0).center())
        .expect("a drifter");
    test.until(|| watch.most.get() == 1).await;

    player.use_block(at).await;
    player.hears("error[E0499]: 1 bug(s)").await;

    let saved = TreeAttribute::new();
    entity.to_tree_attributes(&saved);
    assert_eq!(saved.get_int("most"), 1);
}

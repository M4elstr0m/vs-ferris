//! A block with a block entity: a fire that counts the foes around it, remembers the most it
//! has seen, and tells whoever pokes it.

use std::cell::Cell;

use vsferris::api::config::Lang;
use vsferris::prelude::*;

const REACH: f32 = 20.0;

#[derive(Default)]
struct WatchfireMod;

#[vsferris::class(ModSystem)]
impl WatchfireMod {
    fn start(&self, api: ICoreAPI) {
        api.register_block_class("Watchfire", &class_of::<Pyre>());
        api.register_block_entity_class("Watchfire", &class_of::<Watch>());
    }
}

/// The block: it only passes the poke on to what is kept at its position.
#[derive(Default)]
struct Pyre;

#[vsferris::class(Block)]
impl Pyre {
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
            player.tell(&Lang::get("watchfire:report", &[most.into()]));
        }
        true
    }
}

/// What the game keeps for each watchfire in the world.
#[derive(Default)]
struct Watch {
    most: Cell<i32>,
}

impl Watch {
    fn look(&self, world: &IWorldAccessor, from: Vec3d) {
        let foes = world
            .get_entities_around(from, REACH, REACH)
            .iter()
            .filter(|entity| entity.alive())
            .filter_map(|entity| entity.code())
            .filter(|code| code.to_string().starts_with("game:drifter-"))
            .count();
        self.most.set(self.most.get().max(foes as i32));
    }
}

#[vsferris::class(BlockEntity)]
impl Watch {
    fn initialize(&self, this: &BlockEntity, api: ICoreAPI) {
        this.base().initialize(api.clone());
        if api.side() != EnumAppSide::Server {
            return;
        }
        let fire = this.clone();
        this.register_game_tick_listener(
            move |_| {
                if let Some(watch) = fire.rust_state::<Watch>() {
                    watch.look(&fire.api().world(), fire.pos().center());
                }
            },
            1000,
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
fn a_placed_watchfire_sees_foes_and_saves_them(api: ICoreServerAPI) {
    let world = api.world();
    let at = (world.default_spawn_position().xyz() + Vec3d::new(0.0, 5.0, 0.0)).block_pos();
    let block = world.get_block("watchfire:watchfire").expect("the block");
    world.block_accessor().set_block(block.block_id(), at);

    let entity = world
        .block_accessor()
        .get_block_entity(at)
        .expect("a block entity");
    let watch = entity.rust_state::<Watch>().expect("ours");
    let drifter = world
        .spawn_creature("game:drifter-normal", at.up().center())
        .expect("a drifter");
    watch.look(&world, at.center());
    assert!(watch.most.get() >= 1);

    let saved = TreeAttribute::new();
    entity.to_tree_attributes(&saved);
    assert_eq!(saved.get_int("most"), watch.most.get());

    drifter.die();
    world.block_accessor().set_block(0, at);
}

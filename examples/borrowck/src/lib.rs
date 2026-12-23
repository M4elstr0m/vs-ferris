//! A block with a block entity: a borrow checker that stands watch, remembers the most bugs it
//! has seen at once, and reports it to whoever pokes it. The game's drifters stand in for bugs.

use std::cell::Cell;

use vsferris::prelude::*;

const REACH: f32 = 12.0;

// ANCHOR: block
/// The block: it only passes the poke on to what is kept at its position.
#[derive(Default)]
struct Borrowck;

#[vsferris::class(Block)]
impl Borrowck {
    fn on_block_interact_start(
        &self,
        this: &Block,
        world: World,
        by_player: Option<Player>,
        selection: Option<BlockSelection>,
    ) -> bool {
        let watch = selection
            .as_ref()
            .and_then(|at| world.block_entity::<Watch>(at.position()));
        let Some(watch) = watch else {
            return this
                .base()
                .on_block_interact_start(world, by_player, selection);
        };
        if let Some(player) = by_player.and_then(|player| player.cast::<ServerPlayer>()) {
            player.tell(&t!("report", watch.most.get()));
        }
        true
    }
}
// ANCHOR_END: block

// ANCHOR: entity
/// What the game keeps for each borrow checker in the world.
#[derive(Default, Saved)]
struct Watch {
    most: Cell<i32>,
}

#[vsferris::class(BlockEntity, name = "Borrowck")]
impl Watch {
    #[every(500ms)]
    fn look(&self, this: &BlockEntity) {
        let bugs = this
            .api()
            .world()
            .entities_around(this.pos().center(), REACH, REACH)
            .iter()
            .filter(|entity| entity.alive() && entity.matches("game:drifter-*"))
            .count();
        self.most.set(self.most.get().max(bugs as i32));
    }
}
// ANCHOR_END: entity

// ANCHOR: test
#[vsferris::test]
async fn a_player_places_it_and_reads_its_report(test: Test) {
    let player = test.join("Ferris").await;
    let world = test.api().world();
    let at = test.origin().offset(2, 0, 0);
    player.hold(&world.item_stack("borrowck:borrowck", 1).expect("the block"));
    player.place_block(at).await;
    let entity = world
        .block_accessor()
        .block_entity(at)
        .expect("a block entity");
    let watch = Watch::of(&entity).expect("ours");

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
// ANCHOR_END: test

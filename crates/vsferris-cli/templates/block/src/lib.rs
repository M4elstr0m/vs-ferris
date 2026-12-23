use std::cell::Cell;

use vsferris::prelude::*;

/// The block of `assets/$id/blocktypes/counter.json`, which says `"class": "Counter"`.
#[derive(Default)]
struct Counter;

#[vsferris::class(Block)]
impl Counter {
    fn on_block_interact_start(
        &self,
        world: World,
        player: Option<Player>,
        selection: Option<BlockSelection>,
    ) -> bool {
        let Some(at) = selection.map(|selection| selection.position()) else {
            return false;
        };
        // The client asks too: only the server counts.
        let Some(player) = player.and_then(|player| player.cast::<ServerPlayer>()) else {
            return true;
        };
        if let Some(count) = world.block_entity::<Count>(at) {
            count.presses.set(count.presses.get() + 1);
            player.tell(&t!("pressed", count.presses.get()));
        }
        true
    }
}

/// What each placed block remembers, kept in the save.
#[derive(Default, Saved)]
struct Count {
    presses: Cell<i32>,
}

#[vsferris::class(BlockEntity)]
impl Count {}

#[vsferris::test]
async fn each_press_is_counted(test: Test) {
    let player = test.join("Ferris").await;
    let world = test.api().world();
    let at = player.position().block_pos().offset(2, 0, 0);
    let counter = world.block("$id:counter").expect("the counter");
    world.block_accessor().set_block(counter.block_id(), at);
    player.use_block(at).await;
    player.hears("Pressed 1 times").await;
    player.use_block(at).await;
    player.hears("Pressed 2 times").await;
}

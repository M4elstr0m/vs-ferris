use std::cell::Cell;

use vsferris::prelude::*;

/// What `assets/$id/entities/critter.json` asks for with `"code": "Friendly"`.
#[derive(Default, Saved)]
struct Friendly {
    pats: Cell<i32>,
}

#[vsferris::class(EntityBehavior)]
impl Friendly {
    fn on_interact(
        &self, by_entity: Option<EntityAgent>) {
        if let Some(player) = by_entity.and_then(|entity| entity.server_player()) {
            self.pats.set(self.pats.get() + 1);
            player.tell(&t!("patted", self.pats.get()));
        }
    }
}

#[vsferris::test]
async fn a_player_pats_it(test: Test) {
    let player = test.join("Ferris").await;
    let critter = test
        .api()
        .world()
        .spawn_creature("$id:critter", player.position() + Vec3d::new(1.0, 0.0, 0.0))
        .expect("a critter");
    player.interact(&critter).await;
    player.hears("Patted 1 times").await;
}

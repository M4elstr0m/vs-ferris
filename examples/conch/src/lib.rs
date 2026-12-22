//! An item: a conch that every creature around hears when a player blows it.

use vsferris::prelude::*;

const REACH: f32 = 30.0;
const HEARD: &str = "conch:heard";
const CALL: &str = "game:sounds/creature/drifter-aggro";

#[derive(Default)]
struct ConchMod;

#[vsferris::class(ModSystem)]
impl ConchMod {
    fn start(&self, api: ICoreAPI) {
        api.register_item_class("Conch", &class_of::<Conch>());
    }
}

/// The item whose JSON says `"class": "Conch"`.
#[derive(Default)]
struct Conch;

#[vsferris::class(Item)]
impl Conch {
    fn on_held_interact_start(
        &self,
        _slot: Option<ItemSlot>,
        by_entity: Option<EntityAgent>,
        _block: Option<BlockSelection>,
        _entity: Option<EntitySelection>,
        first: bool,
        handling: &mut EnumHandHandling,
    ) {
        let Some(blower) = by_entity else { return };
        if first && blower.world().side() == EnumAppSide::Server {
            blow(&blower.world(), blower.pos().xyz());
        }
        *handling = EnumHandHandling::PreventDefault;
    }
}

/// Sounds the conch, and marks the creatures that hear it.
fn blow(world: &IWorldAccessor, at: Vec3d) {
    world.sound_at(CALL, at);
    for creature in world.get_entities_around(at, REACH, REACH).iter() {
        creature.watched_attributes().set_bool(HEARD, true);
    }
}

#[vsferris::test]
async fn a_player_blows_it_and_creatures_hear(test: Test) {
    let player = test.join("Ferris").await;
    let world = test.api().world();
    player.hold(&world.item_stack("conch:conch", 1).expect("the conch"));
    let listener = world
        .spawn_creature(
            "game:drifter-normal",
            player.position() + Vec3d::new(6.0, 0.0, 0.0),
        )
        .expect("a drifter");
    assert!(!listener.watched_attributes().get_bool(HEARD));

    player.use_item().await;

    assert!(listener.watched_attributes().get_bool(HEARD));
}

//! An item: a war horn that the creatures around whoever blows it hear.

use vsferris::prelude::*;

const REACH: f32 = 30.0;
const HEARD: &str = "warhorn:heard";
const CALL: &str = "game:sounds/creature/drifter-aggro";

#[derive(Default)]
struct Warhorn;

#[vsferris::class(ModSystem)]
impl Warhorn {
    fn start(&self, api: ICoreAPI) {
        api.register_item_class("Warhorn", &class_of::<Horn>());
    }
}

/// The item whose JSON says `"class": "Warhorn"`.
#[derive(Default)]
struct Horn;

#[vsferris::class(Item)]
impl Horn {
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

/// Sounds the horn, and marks and counts the creatures that hear it.
fn blow(world: &IWorldAccessor, at: Vec3d) -> usize {
    world.sound_at(CALL, at);
    let listeners = world.get_entities_around(at, REACH, REACH);
    for creature in listeners.iter() {
        creature.watched_attributes().set_bool(HEARD, true);
    }
    listeners.len()
}

#[vsferris::test]
fn the_horn_is_an_item_of_ours(api: ICoreServerAPI) {
    let horn = api.world().get_item("warhorn:warhorn").expect("the horn");
    assert!(horn.rust_state::<Horn>().is_some());
}

#[vsferris::test]
fn creatures_near_hear_it(api: ICoreServerAPI) {
    let world = api.world();
    let at = world.default_spawn_position().xyz() + Vec3d::new(0.0, 2.0, 0.0);
    let drifter = world
        .spawn_creature("game:drifter-normal", at)
        .expect("a drifter");
    assert!(blow(&world, at) >= 1);
    assert!(drifter.watched_attributes().get_bool(HEARD));
    drifter.die();
}

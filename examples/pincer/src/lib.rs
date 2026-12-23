//! Pincer: a crab claw blade that glows rust orange while a bug is near. The game's drifters and
//! their kin stand in for bugs.
//!
//! The glow is data: two item variants, one of which emits light. The code only picks which
//! one the player is holding, which is also how the game itself lights lanterns and torches.

use vsferris::prelude::*;

const BUGS: [&str; 3] = ["game:drifter-", "game:shiver-", "game:bowtorn-"];
const RANGE: f32 = 20.0;
const DULL: &str = "pincer:pincer-dull";
const GLOWING: &str = "pincer:pincer-glowing";

// ANCHOR: glow
#[vsferris::every(500ms)]
fn update_glow() {
    let Some(api) = server_api() else { return };
    let world = api.world();
    for player in world.all_online_players().iter() {
        let Some(slot) = player.inventory_manager().active_hotbar_slot() else {
            continue;
        };
        let Some(held) = slot.itemstack() else {
            continue;
        };
        let code = held.code();
        if code != DULL && code != GLOWING {
            continue;
        }
        let Some(entity) = player.entity() else {
            continue;
        };
        let wanted = if bug_near(&world, entity.pos().xyz()) {
            GLOWING
        } else {
            DULL
        };
        if code != wanted
            && let Some(replacement) = world.item_stack(wanted, 1)
        {
            replacement.set_attributes(&held.attributes());
            slot.set_itemstack(&replacement);
            slot.mark_dirty();
        }
    }
}

fn is_bug(code: &str) -> bool {
    BUGS.iter().any(|bug| code.starts_with(bug))
}

fn bug_near(world: &World, position: Vec3d) -> bool {
    world
        .entities_around(position, RANGE, RANGE)
        .iter()
        .filter(|entity| entity.alive())
        .filter_map(|entity| entity.code())
        .any(|code| is_bug(&code.to_string()))
}
// ANCHOR_END: glow

// ANCHOR: info
#[derive(Default)]
struct PincerInfo;

#[vsferris::class(CollectibleBehavior)]
impl PincerInfo {
    fn held_item_info(
        &self,
        slot: Option<ItemSlot>,
        description: Option<StringBuilder>,
        _world: World,
        _with_debug_info: bool,
    ) {
        let (Some(stack), Some(description)) =
            (slot.and_then(|slot| slot.itemstack()), description)
        else {
            return;
        };
        let line = if stack.code() == GLOWING {
            t!("glowing")
        } else {
            t!("dull")
        };
        description.append_line_with_value(&line);
    }
}
// ANCHOR_END: info

// ANCHOR: test
#[vsferris::test]
async fn it_glows_only_while_a_bug_is_near(test: Test) {
    let player = test.join("Ferris").await;
    let world = test.api().world();
    let holds = |code: &str| {
        player
            .server()
            .held_stack()
            .is_some_and(|stack| stack.code() == code)
    };
    player.hold(&world.item_stack(DULL, 1).expect("the pincer"));

    let bug = world
        .spawn_creature(
            "game:drifter-normal",
            player.position() + Vec3d::new(8.0, 0.0, 0.0),
        )
        .expect("a drifter");
    test.until(|| holds(GLOWING)).await;

    bug.die();
    test.until(|| holds(DULL)).await;
}
// ANCHOR_END: test

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drifters_are_bugs_and_hens_are_not() {
        assert!(is_bug("game:drifter-deep"));
        assert!(!is_bug("game:chicken-hen"));
    }
}

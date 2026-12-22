//! Sting: a sword that glows blue while a drifter (standing in for orcs) is near.
//!
//! The glow is data: two item variants, one of which emits light. The code only picks which
//! one the player is holding, which is also how the game itself lights lanterns and torches.

use vsferris::prelude::*;

const ENEMIES: [&str; 3] = ["game:drifter-", "game:shiver-", "game:bowtorn-"];
const RANGE: f32 = 20.0;
const DULL: &str = "sting:sting-dull";
const GLOWING: &str = "sting:sting-glowing";

#[derive(Default)]
struct Sting;

#[vsferris::class(ModSystem)]
impl Sting {
    fn start(&self, api: ICoreAPI) {
        api.register_collectible_behavior_class("StingInfo", &class_of::<StingInfo>());
    }

    fn start_server_side(&self, api: ICoreServerAPI) {
        api.event()
            .register_game_tick_listener(on(Self::update_glow), 500);
    }
}

impl Sting {
    fn update_glow(&self, _delta_time: f32) {
        let Some(api) = server_api() else { return };
        let world = api.world();
        for player in world.all_online_players().iter() {
            let Some(slot) = player.inventory_manager().active_hotbar_slot() else {
                continue;
            };
            let Some(held) = slot.itemstack() else {
                continue;
            };
            let code = code_of(&held);
            if code != DULL && code != GLOWING {
                continue;
            }
            let Some(entity) = player.entity() else {
                continue;
            };
            let wanted = if enemy_near(&world, entity.pos().xyz()) {
                GLOWING
            } else {
                DULL
            };
            if code != wanted
                && let Some(item) = world.get_item(wanted)
            {
                let replacement = ItemStack::new_with_item(&item);
                replacement.set_attributes(&held.attributes());
                slot.set_itemstack(&replacement);
                slot.mark_dirty();
            }
        }
    }
}

fn code_of(stack: &ItemStack) -> String {
    stack
        .collectible()
        .and_then(|collectible| collectible.code())
        .map(|code| code.to_string())
        .unwrap_or_default()
}

fn is_enemy(code: &str) -> bool {
    ENEMIES.iter().any(|enemy| code.starts_with(enemy))
}

fn enemy_near(world: &IWorldAccessor, position: Vec3d) -> bool {
    world
        .get_entities_around(position, RANGE, RANGE)
        .iter()
        .filter(|entity| entity.alive())
        .filter_map(|entity| entity.code())
        .any(|code| is_enemy(&code.to_string()))
}

#[derive(Default)]
struct StingInfo;

#[vsferris::class(CollectibleBehavior)]
impl StingInfo {
    fn get_held_item_info(
        &self,
        slot: Option<ItemSlot>,
        description: Option<StringBuilder>,
        _world: IWorldAccessor,
        _with_debug_info: bool,
    ) {
        let (Some(stack), Some(description)) =
            (slot.and_then(|slot| slot.itemstack()), description)
        else {
            return;
        };
        description.append_line_with_value(if code_of(&stack) == GLOWING {
            "It shines with a cold blue light. Something is close."
        } else {
            "An elven blade. It glows when foes are near."
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drifters_are_enemies_and_friends_are_not() {
        assert!(is_enemy("game:drifter-deep"));
        assert!(!is_enemy("game:chicken-hen"));
    }
}

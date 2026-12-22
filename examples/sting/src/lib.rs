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

impl ModSystem for Sting {
    fn start(&mut self, api: &mut Api<Self>) {
        api.register_collectible_behavior("StingInfo", StingInfo);
    }

    fn start_server_side(&mut self, api: &mut ServerApi<Self>) {
        api.event()
            .register_game_tick_listener(Duration::from_millis(500), Self::update_glow);
    }
}

impl Sting {
    fn update_glow(&mut self, _delta_time: f32) {
        for player in world::all_online_players() {
            let (Some(held), Some(position)) = (player.held_item(), player.position()) else {
                continue;
            };
            if held.code != DULL && held.code != GLOWING {
                continue;
            }
            let wanted = if enemy_near(position) { GLOWING } else { DULL };
            if held.code != wanted {
                player.replace_held_item(wanted);
            }
        }
    }
}

fn is_enemy(code: &str) -> bool {
    ENEMIES.iter().any(|enemy| code.starts_with(enemy))
}

fn enemy_near(position: Vec3) -> bool {
    world::entities_around(position, RANGE)
        .into_iter()
        .filter(|entity| entity.is_alive())
        .filter_map(Entity::code)
        .any(|code| is_enemy(&code))
}

struct StingInfo;

impl CollectibleBehavior for StingInfo {
    fn held_item_info(&mut self, stack: &ItemStack) -> Option<String> {
        let line = if stack.code == GLOWING {
            "It shines with a cold blue light. Something is close."
        } else {
            "An elven blade. It glows when foes are near."
        };
        Some(line.to_owned())
    }
}

vsferris::mod_system!(Sting);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drifters_are_enemies_and_friends_are_not() {
        assert!(is_enemy("game:drifter-deep"));
        assert!(!is_enemy("game:chicken-hen"));
    }
}
